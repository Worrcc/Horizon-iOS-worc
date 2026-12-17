//! API 66: layered HUD shapes for capability `client-hud`: six draw stages,
//! a per-stage `frame` callback, and the layers the game's own HUD renderer
//! draws (`render`'s set-hud shapes, repeated in WIT so this interface never
//! makes a mod import `render`). A stopped mod's layers are its store's, so
//! they vanish with it: a trap or overrun leaves the frame drawing nothing
//! of that mod, exactly as `runtime.rs::call` discards its outputs.
use super::*;

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "hud-host",
    });
}

pub(super) use bindings::horizon::mods::client_hud;
pub use bindings::horizon::mods::client_hud::Stage as HudStage;
// The same WIT records as `render`'s, generated again for this world: the
// aliases keep them apart from the render bindings' types in scope.
use bindings::horizon::mods::client_hud::{Point as HudPoint, Rect as HudRect, Shape as HudShape};

/// The stages, in the order the game draws them.
pub(super) const STAGES: usize = 6;

/// The stage's position in draw order ([`STAGES`]).
pub(super) fn stage_index(stage: HudStage) -> usize {
    match stage {
        HudStage::UnderWorld => 0,
        HudStage::World => 1,
        HudStage::UnderHud => 2,
        HudStage::Hud => 3,
        HudStage::Screen => 4,
        HudStage::Overlay => 5,
    }
}

/// Layers a mod may keep per stage.
pub(super) const LAYER_MAX: u32 = 16;
/// Shapes per layer, and per stage and mod across its layers.
pub(super) const SHAPE_MAX: usize = 64;

/// One mod's layers, dirty flags and subscriptions. Lives in the mod's own
/// store state, so a stopped mod's layers go with its run.
#[derive(Default)]
pub(super) struct HudState {
    subscribed: [bool; STAGES],
    dirty: [bool; STAGES],
    layers: [std::collections::BTreeMap<u32, Vec<Shape>>; STAGES],
}

/// A mod's `client-hud-events.frame` export; absent for a mod built before
/// API 66, without the export, or without the capability.
#[derive(Default)]
pub(super) struct HudCallbacks {
    frame: Option<TypedFunc<(HudStage,), ()>>,
}

impl HudCallbacks {
    pub fn new(store: &mut Store<State>, instance: &Instance) -> Self {
        let frame = instance
            .get_export_index(&mut *store, None, "horizon:mods/client-hud-events@0.1.0")
            .and_then(|interface| instance.get_export_index(&mut *store, Some(&interface), "frame"))
            .and_then(|index| instance.get_typed_func(&mut *store, index).ok());
        Self { frame }
    }
}

/// `client-hud`'s shapes into `render`'s, which the game's `draw_shapes`
/// already draws. Coordinates and names are clipped as `render.set-hud`'s
/// are; a shape that would show nothing (an unknown sprite or item) is
/// dropped at draw time by the game.
fn shape(shape: HudShape) -> Shape {
    let rect = |r: HudRect| RenderRect {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
    };
    let point = |p: HudPoint| RenderPoint { x: p.x, y: p.y };
    match shape {
        HudShape::Fill(f) => Shape::Fill(FillShape {
            rect: rect(f.rect),
            color: f.color,
        }),
        HudShape::Quad(q) => {
            let (a, b, c, d) = q.corners;
            Shape::Quad(QuadShape {
                corners: (point(a), point(b), point(c), point(d)),
                color: q.color,
            })
        }
        HudShape::Sprite(s) => Shape::Sprite(SpriteShape {
            sprite: clip(s.sprite),
            rect: rect(s.rect),
            color: s.color,
        }),
        HudShape::Item(i) => Shape::Item(ItemShape {
            item: clip(i.item),
            at: point(i.at),
            scale: if i.scale.is_finite() {
                i.scale.clamp(0.0, 16.0)
            } else {
                1.0
            },
        }),
        HudShape::Text(t) => Shape::Text(TextShape {
            text: clip(t.text),
            at: point(t.at),
            color: t.color & 0xFF_FFFF,
            centered: t.centered,
            shadow: t.shadow,
        }),
    }
}

impl client_hud::Host for State {
    fn subscribe(&mut self, stages: Vec<client_hud::Stage>) -> Result<(), String> {
        if !self.client_hud_allowed {
            return Err("client-hud capability required".into());
        }
        let mut want = [false; STAGES];
        for stage in stages {
            want[stage_index(stage)] = true;
        }
        let hud = &mut self.hud;
        for s in 0..STAGES {
            if want[s] && !hud.subscribed[s] {
                hud.dirty[s] = true;
            }
            hud.subscribed[s] = want[s];
        }
        Ok(())
    }

    fn set_layer(
        &mut self,
        stage: client_hud::Stage,
        layer: u32,
        shapes: Vec<client_hud::Shape>,
    ) -> Result<(), String> {
        if !self.client_hud_allowed {
            return Err("client-hud capability required".into());
        }
        let s = stage_index(stage);
        if layer >= LAYER_MAX {
            return Err(format!("at most {LAYER_MAX} layers per stage"));
        }
        let hud = &mut self.hud;
        // Over budget: the mod loses this stage whole (its other stages and
        // the other mods keep theirs), as designD's rules say.
        let drop_stage = |layers: &mut [std::collections::BTreeMap<u32, Vec<Shape>>; STAGES],
                          s: usize,
                          why: String| {
            layers[s].clear();
            Err(why)
        };
        if shapes.len() > SHAPE_MAX {
            return drop_stage(
                &mut hud.layers,
                s,
                format!("at most {SHAPE_MAX} shapes per stage: the stage's layers are dropped"),
            );
        }
        let old = hud.layers[s].get(&layer).map_or(0, Vec::len);
        let total: usize = hud.layers[s].values().map(Vec::len).sum::<usize>() + shapes.len() - old;
        if total > SHAPE_MAX {
            return drop_stage(
                &mut hud.layers,
                s,
                format!("at most {SHAPE_MAX} shapes per stage: the stage's layers are dropped"),
            );
        }
        if shapes.is_empty() {
            hud.layers[s].remove(&layer);
        } else {
            hud.layers[s].insert(layer, shapes.into_iter().map(shape).collect());
        }
        hud.dirty[s] = true;
        Ok(())
    }
}

impl Mods {
    /// Whether any running client mod exports `client-hud-events.frame`
    /// (capability `client-hud`, opted in): the game skips the hook
    /// otherwise.
    pub fn wants_client_hud(&self) -> bool {
        self.entries.iter().any(|entry| {
            entry
                .run
                .as_ref()
                .is_some_and(|run| run.hud.frame.is_some())
        })
    }

    /// One stage's shapes, each layer in layer order and each mod's in load
    /// order, as the game draws them. A stopped mod's layers went with its
    /// run; a mod over the shape budget lost only that stage's.
    pub fn hud_stage_layers(&self, stage: HudStage) -> impl Iterator<Item = &Shape> {
        let s = stage_index(stage);
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref())
            .flat_map(move |r| r.store.data().hud.layers[s].values())
            .flat_map(|shapes| shapes.iter())
    }

    /// The game's per-frame stage pass: for each running mod in load order
    /// that subscribed to `stage` and whose stage is dirty, exactly one
    /// `client-hud-events.frame` call (the dirty flag clears before the
    /// call, so a mod that refreshes its layers in the callback is called
    /// once per frame per stage whatever it does). The mod's own work limit
    /// bounds the call; a trap or overrun stops it there and its layers go
    /// with its run (`call` discards a stopped mod's outputs), while the
    /// other mods and the frame's draw carry on.
    pub fn hud_frame(&mut self, stage: HudStage) {
        let s = stage_index(stage);
        for i in 0..self.entries.len() {
            let dirty = self.entries[i]
                .run
                .as_ref()
                .is_some_and(|run| run.hud.frame.is_some() && run.store.data().hud.dirty[s]);
            if !dirty {
                continue;
            }
            self.entries[i]
                .run
                .as_mut()
                .expect("checked above")
                .store
                .data_mut()
                .hud
                .dirty[s] = false;
            let call = self.call(i, FUEL_FRAME, |run| match run.hud.frame {
                Some(frame) => frame.call(&mut run.store, (stage,)),
                None => Ok(()),
            });
            if call.is_none() {
                debug_assert!(
                    !matches!(self.entries[i].status, Status::Running),
                    "a stopped mod's run is gone"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bindings::horizon::mods::client_hud::{
        FillShape as HudFill, ItemShape as HudItem, QuadShape as HudQuad, SpriteShape as HudSprite,
        TextShape as HudText,
    };

    fn fill(x: f32, color: u32) -> HudShape {
        HudShape::Fill(HudFill {
            rect: HudRect {
                x,
                y: 0.0,
                w: 8.0,
                h: 8.0,
            },
            color,
        })
    }

    #[test]
    fn the_stage_order_matches_the_draw_order() {
        let order: Vec<_> = [
            HudStage::UnderWorld,
            HudStage::World,
            HudStage::UnderHud,
            HudStage::Hud,
            HudStage::Screen,
            HudStage::Overlay,
        ]
        .iter()
        .map(|s| stage_index(*s))
        .collect();
        assert_eq!(order, (0..STAGES).collect::<Vec<_>>());
    }

    #[test]
    fn layers_and_stages_need_the_capability_and_their_budgets() {
        let mut state = crate::runtime::entity_tests::state();
        let stage = HudStage::Hud;
        assert_eq!(
            client_hud::Host::subscribe(&mut state, vec![stage]),
            Err("client-hud capability required".into())
        );
        assert_eq!(
            client_hud::Host::set_layer(&mut state, stage, 0, Vec::new()),
            Err("client-hud capability required".into())
        );
        state.client_hud_allowed = true;
        // Sixteen layers fit, a seventeenth does not, and a refused layer
        // costs nothing.
        for layer in 0..LAYER_MAX {
            client_hud::Host::set_layer(&mut state, stage, layer, vec![fill(0.0, 1)]).unwrap();
        }
        assert!(
            client_hud::Host::set_layer(&mut state, stage, LAYER_MAX, vec![fill(0.0, 1)]).is_err()
        );
        assert_eq!(
            state.hud.layers[stage_index(stage)].len(),
            LAYER_MAX as usize
        );
        // 65 shapes in one call: the mod loses the whole stage.
        let flood: Vec<_> = (0..SHAPE_MAX + 1).map(|i| fill(i as f32, 1)).collect();
        assert!(client_hud::Host::set_layer(&mut state, stage, 0, flood).is_err());
        assert!(state.hud.layers[stage_index(stage)].is_empty());
        // The other stages kept nothing because they had nothing: give one
        // shapes, then overfill a second layer and lose only that stage.
        client_hud::Host::set_layer(&mut state, HudStage::World, 0, vec![fill(0.0, 2)]).unwrap();
        client_hud::Host::set_layer(&mut state, stage, 0, vec![fill(0.0, 1)]).unwrap();
        assert!(
            client_hud::Host::set_layer(
                &mut state,
                stage,
                1,
                (0..SHAPE_MAX).map(|i| fill(i as f32, 3)).collect()
            )
            .is_err(),
            "65 across the stage's layers is over budget"
        );
        assert!(state.hud.layers[stage_index(stage)].is_empty());
        assert_eq!(
            state.hud.layers[stage_index(HudStage::World)].len(),
            1,
            "only the overdrawn stage is lost"
        );
        // 64 shapes across the stage's layers fit.
        client_hud::Host::set_layer(&mut state, stage, 0, vec![fill(0.0, 1)]).unwrap();
        client_hud::Host::set_layer(
            &mut state,
            stage,
            1,
            (0..SHAPE_MAX - 1).map(|i| fill(i as f32, 3)).collect(),
        )
        .unwrap();
        assert_eq!(state.hud.layers[stage_index(stage)].len(), 2);
        // An empty layer removes it.
        client_hud::Host::set_layer(&mut state, stage, 0, Vec::new()).unwrap();
        assert_eq!(state.hud.layers[stage_index(stage)].len(), 1);
    }

    #[test]
    fn shapes_arrive_sanitised_as_render_set_hud_draws_them() {
        let mut state = crate::runtime::entity_tests::state();
        state.client_hud_allowed = true;
        client_hud::Host::set_layer(
            &mut state,
            HudStage::Overlay,
            0,
            vec![
                HudShape::Sprite(HudSprite {
                    sprite: "x".repeat(500),
                    rect: HudRect {
                        x: 0.0,
                        y: 0.0,
                        w: 8.0,
                        h: 8.0,
                    },
                    color: 0xFFFF_FFFF,
                }),
                HudShape::Text(HudText {
                    text: "hello".into(),
                    at: HudPoint { x: 1.0, y: 2.0 },
                    color: 0xFF00_0000 | 0x00FF_FF00,
                    centered: true,
                    shadow: true,
                }),
                HudShape::Item(HudItem {
                    item: "minecraft:diamond".into(),
                    at: HudPoint { x: 3.0, y: 4.0 },
                    scale: f32::NAN,
                }),
            ],
        )
        .unwrap();
        let drawn: Vec<_> = state.hud.layers[stage_index(HudStage::Overlay)]
            .get(&0)
            .unwrap()
            .iter()
            .cloned()
            .collect();
        assert_eq!(drawn.len(), 3);
        assert!(matches!(&drawn[0], Shape::Sprite(s) if s.sprite.len() <= 256));
        assert!(matches!(&drawn[1], Shape::Text(t) if t.color == 0x00FF_FF00));
        assert!(matches!(&drawn[2], Shape::Item(i) if i.scale == 1.0));
    }
}
