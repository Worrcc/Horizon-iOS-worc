//! API 85: engine render-stage callbacks and world/camera-pass layered drawing
//! for capability `client-render-stages`. Each mod may keep world-space layers
//! per engine stage and camera-space layers for the camera pass; a stopped
//! mod's layers live in its store and vanish with it, exactly as a trap or
//! overrun discards its outputs.
use super::*;

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "render-stages-host",
    });
}

pub(super) use bindings::horizon::mods::client_render_stages;
pub use bindings::horizon::mods::client_render_stages::RenderStage;

/// The engine stages, in the frame's draw order.
pub(super) const STAGES: usize = 6;

pub(super) fn stage_index(stage: RenderStage) -> usize {
    match stage {
        RenderStage::Sky => 0,
        RenderStage::Terrain => 1,
        RenderStage::Entities => 2,
        RenderStage::World => 3,
        RenderStage::Hand => 4,
        RenderStage::Camera => 5,
    }
}

/// Layers a mod may keep per stage (world) or for the camera pass.
pub(super) const LAYER_MAX: u32 = 16;
/// Shapes per layer, and per stage and mod across its layers.
pub(super) const SHAPE_MAX: usize = 64;

/// One world-space shape a mod asks the renderer to draw in an engine stage.
#[derive(Clone, Debug, PartialEq)]
pub enum WorldShape {
    Line {
        from: [f64; 3],
        to: [f64; 3],
        color: u32,
        width: f32,
        through_walls: bool,
    },
    BoxOutline {
        min: [f64; 3],
        max: [f64; 3],
        color: u32,
        width: f32,
        through_walls: bool,
    },
    FilledBox {
        min: [f64; 3],
        max: [f64; 3],
        color: u32,
        through_walls: bool,
    },
    Beam {
        base: [f64; 3],
        height: u32,
        color: u32,
        through_walls: bool,
    },
    Text {
        at: [f64; 3],
        text: String,
        color: u32,
        scale: f32,
        scale_with_distance: bool,
        background: bool,
        through_walls: bool,
    },
}

/// One mod's engine render-stage subscriptions, dirty flags and layers. Lives
/// in the mod's own store state, so a stopped mod's layers go with its run.
#[derive(Default)]
pub(super) struct RenderStagesState {
    subscribed: [bool; STAGES],
    dirty: [bool; STAGES],
    world_layers: [std::collections::BTreeMap<u32, Vec<WorldShape>>; STAGES],
    camera_layers: std::collections::BTreeMap<u32, Vec<Shape>>,
}

/// A mod's `client-render-stages-events.frame` export; absent for a mod built
/// before API 85, without the export, or without the capability.
#[derive(Default)]
pub(super) struct RenderStageCallbacks {
    frame: Option<TypedFunc<(RenderStage,), ()>>,
}

impl RenderStageCallbacks {
    pub fn new(store: &mut Store<State>, instance: &Instance) -> Self {
        let frame = instance
            .get_export_index(
                &mut *store,
                None,
                "horizon:mods/client-render-stages-events@0.1.0",
            )
            .and_then(|interface| instance.get_export_index(&mut *store, Some(&interface), "frame"))
            .and_then(|index| instance.get_typed_func(&mut *store, index).ok());
        Self { frame }
    }
}

fn finite3(p: client_render_stages::Point3) -> Option<[f64; 3]> {
    [p.x, p.y, p.z]
        .iter()
        .all(|v| v.is_finite())
        .then_some([p.x, p.y, p.z])
}

fn world_shape(shape: client_render_stages::WorldShape) -> Option<WorldShape> {
    use client_render_stages::WorldShape as Raw;
    match shape {
        Raw::Line(l) => {
            let (from, to) = (finite3(l.from)?, finite3(l.to)?);
            l.width.is_finite().then(|| WorldShape::Line {
                from,
                to,
                color: l.color,
                width: l.width.clamp(0.5, 16.0),
                through_walls: l.through_walls,
            })
        }
        Raw::BoxOutline(b) => {
            let (min, max) = (finite3(b.min)?, finite3(b.max)?);
            b.width.is_finite().then(|| WorldShape::BoxOutline {
                min,
                max,
                color: b.color,
                width: b.width.clamp(0.5, 16.0),
                through_walls: b.through_walls,
            })
        }
        Raw::FilledBox(b) => Some(WorldShape::FilledBox {
            min: finite3(b.min)?,
            max: finite3(b.max)?,
            color: b.color,
            through_walls: b.through_walls,
        }),
        Raw::Beam(b) => Some(WorldShape::Beam {
            base: finite3(b.base)?,
            height: b.height.min(2048),
            color: b.color,
            through_walls: b.through_walls,
        }),
        Raw::Text(t) => Some(WorldShape::Text {
            at: finite3(t.at)?,
            text: clip(t.text),
            color: t.color,
            scale: if t.scale.is_finite() {
                t.scale.clamp(0.0, 16.0)
            } else {
                0.0
            },
            scale_with_distance: t.scale_with_distance,
            background: t.background,
            through_walls: t.through_walls,
        }),
    }
}

fn camera_shape(shape: client_render_stages::CameraShape) -> Shape {
    use client_render_stages::CameraShape as Raw;
    let rect = |r: client_render_stages::Rect| RenderRect {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
    };
    let point = |p: client_render_stages::Point| RenderPoint { x: p.x, y: p.y };
    match shape {
        Raw::Fill(f) => Shape::Fill(FillShape {
            rect: rect(f.rect),
            color: f.color,
        }),
        Raw::Quad(q) => {
            let (a, b, c, d) = q.corners;
            Shape::Quad(QuadShape {
                corners: (point(a), point(b), point(c), point(d)),
                color: q.color,
            })
        }
        Raw::Sprite(s) => Shape::Sprite(SpriteShape {
            sprite: clip(s.sprite),
            rect: rect(s.rect),
            color: s.color,
        }),
        Raw::Item(i) => Shape::Item(ItemShape {
            item: clip(i.item),
            at: point(i.at),
            scale: if i.scale.is_finite() {
                i.scale.clamp(0.0, 16.0)
            } else {
                1.0
            },
        }),
        Raw::Text(t) => Shape::Text(TextShape {
            text: clip(t.text),
            at: point(t.at),
            color: t.color & 0xFF_FFFF,
            centered: t.centered,
            shadow: t.shadow,
        }),
    }
}

impl client_render_stages::Host for State {
    fn subscribe(&mut self, stages: Vec<RenderStage>) -> Result<(), String> {
        if !self.client_render_stages_allowed {
            return Err("client-render-stages capability required".into());
        }
        let mut want = [false; STAGES];
        for stage in stages {
            want[stage_index(stage)] = true;
        }
        let state = &mut self.render_stages;
        for s in 0..STAGES {
            if want[s] && !state.subscribed[s] {
                state.dirty[s] = true;
            }
            state.subscribed[s] = want[s];
        }
        Ok(())
    }

    fn set_world_layer(
        &mut self,
        stage: RenderStage,
        layer: u32,
        shapes: Vec<client_render_stages::WorldShape>,
    ) -> Result<(), String> {
        if !self.client_render_stages_allowed {
            return Err("client-render-stages capability required".into());
        }
        let s = stage_index(stage);
        if layer >= LAYER_MAX {
            return Err(format!("at most {LAYER_MAX} layers per stage"));
        }
        let state = &mut self.render_stages;
        let drop_stage = |layers: &mut [std::collections::BTreeMap<u32, Vec<WorldShape>>;
                                   STAGES],
                          s: usize,
                          why: String| {
            layers[s].clear();
            Err(why)
        };
        if shapes.len() > SHAPE_MAX {
            return drop_stage(
                &mut state.world_layers,
                s,
                format!("at most {SHAPE_MAX} shapes per stage: the stage's layers are dropped"),
            );
        }
        let old = state.world_layers[s].get(&layer).map_or(0, Vec::len);
        let total: usize =
            state.world_layers[s].values().map(Vec::len).sum::<usize>() + shapes.len() - old;
        if total > SHAPE_MAX {
            return drop_stage(
                &mut state.world_layers,
                s,
                format!("at most {SHAPE_MAX} shapes per stage: the stage's layers are dropped"),
            );
        }
        let shapes: Vec<WorldShape> = shapes.into_iter().filter_map(world_shape).collect();
        if shapes.is_empty() {
            state.world_layers[s].remove(&layer);
        } else {
            state.world_layers[s].insert(layer, shapes);
        }
        state.dirty[s] = true;
        Ok(())
    }

    fn set_camera_layer(
        &mut self,
        layer: u32,
        shapes: Vec<client_render_stages::CameraShape>,
    ) -> Result<(), String> {
        if !self.client_render_stages_allowed {
            return Err("client-render-stages capability required".into());
        }
        if layer >= LAYER_MAX {
            return Err(format!("at most {LAYER_MAX} camera layers"));
        }
        let state = &mut self.render_stages;
        let drop_all = |layers: &mut std::collections::BTreeMap<u32, Vec<Shape>>, why: String| {
            layers.clear();
            Err(why)
        };
        if shapes.len() > SHAPE_MAX {
            return drop_all(
                &mut state.camera_layers,
                format!("at most {SHAPE_MAX} camera shapes: the camera layers are dropped"),
            );
        }
        let old = state.camera_layers.get(&layer).map_or(0, Vec::len);
        let total: usize =
            state.camera_layers.values().map(Vec::len).sum::<usize>() + shapes.len() - old;
        if total > SHAPE_MAX {
            return drop_all(
                &mut state.camera_layers,
                format!("at most {SHAPE_MAX} camera shapes: the camera layers are dropped"),
            );
        }
        if shapes.is_empty() {
            state.camera_layers.remove(&layer);
        } else {
            state
                .camera_layers
                .insert(layer, shapes.into_iter().map(camera_shape).collect());
        }
        state.dirty[stage_index(RenderStage::Camera)] = true;
        Ok(())
    }
}

impl Mods {
    /// Whether any running client mod exports `client-render-stages-events.frame`
    /// (capability `client-render-stages`, opted in).
    pub fn wants_render_stages(&self) -> bool {
        self.entries.iter().any(|entry| {
            entry
                .run
                .as_ref()
                .is_some_and(|run| run.render_stages.frame.is_some())
        })
    }

    /// One engine stage's world layers, each layer in layer order and each
    /// mod's in load order, as the renderer draws them.
    pub fn render_stage_world_layers(
        &self,
        stage: RenderStage,
    ) -> impl Iterator<Item = &WorldShape> {
        let s = stage_index(stage);
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref())
            .flat_map(move |r| r.store.data().render_stages.world_layers[s].values())
            .flat_map(|shapes| shapes.iter())
    }

    /// The camera-pass layers, each layer in layer order and each mod's in
    /// load order.
    pub fn render_stage_camera_layers(&self) -> impl Iterator<Item = &Shape> {
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref())
            .flat_map(|r| r.store.data().render_stages.camera_layers.values())
            .flat_map(|shapes| shapes.iter())
    }

    /// The game's per-stage engine pass: for each running mod in load order
    /// that subscribed to `stage` and whose stage is dirty, exactly one
    /// `client-render-stages-events.frame` call. The mod's work limit bounds
    /// the call; a trap or overrun stops only it and its layers go with it.
    pub fn render_stage_frame(&mut self, stage: RenderStage) {
        let s = stage_index(stage);
        for i in 0..self.entries.len() {
            let dirty = self.entries[i].run.as_ref().is_some_and(|run| {
                run.render_stages.frame.is_some() && run.store.data().render_stages.dirty[s]
            });
            if !dirty {
                continue;
            }
            self.entries[i]
                .run
                .as_mut()
                .expect("checked above")
                .store
                .data_mut()
                .render_stages
                .dirty[s] = false;
            let call = self.call(i, FUEL_FRAME, |run| match run.render_stages.frame {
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

    /// Drops every running mod's world and camera render-stage layers (when
    /// the player leaves the world). Subscriptions stay.
    pub fn clear_render_stages(&mut self) {
        for entry in &mut self.entries {
            if let Some(run) = &mut entry.run {
                let state = &mut run.store.data_mut().render_stages;
                for layers in &mut state.world_layers {
                    layers.clear();
                }
                state.camera_layers.clear();
                state.dirty = [false; STAGES];
            }
        }
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> Result<(), String> {
    client_render_stages::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(x: f64, color: u32) -> client_render_stages::WorldShape {
        client_render_stages::WorldShape::Line(client_render_stages::WorldLine {
            from: client_render_stages::Point3 { x, y: 0.0, z: 0.0 },
            to: client_render_stages::Point3 {
                x: x + 1.0,
                y: 1.0,
                z: 1.0,
            },
            color,
            width: 2.0,
            through_walls: false,
        })
    }

    fn fill(x: f32, color: u32) -> client_render_stages::CameraShape {
        client_render_stages::CameraShape::Fill(client_render_stages::FillShape {
            rect: client_render_stages::Rect {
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
            RenderStage::Sky,
            RenderStage::Terrain,
            RenderStage::Entities,
            RenderStage::World,
            RenderStage::Hand,
            RenderStage::Camera,
        ]
        .iter()
        .map(|s| stage_index(*s))
        .collect();
        assert_eq!(order, (0..STAGES).collect::<Vec<_>>());
    }

    #[test]
    fn world_and_camera_layers_need_the_capability_and_their_budgets() {
        let mut state = crate::runtime::entity_tests::state();
        assert_eq!(
            client_render_stages::Host::subscribe(&mut state, vec![RenderStage::World]),
            Err("client-render-stages capability required".into())
        );
        assert_eq!(
            client_render_stages::Host::set_world_layer(
                &mut state,
                RenderStage::World,
                0,
                Vec::new()
            ),
            Err("client-render-stages capability required".into())
        );
        assert_eq!(
            client_render_stages::Host::set_camera_layer(&mut state, 0, Vec::new()),
            Err("client-render-stages capability required".into())
        );
        state.client_render_stages_allowed = true;
        let stage = RenderStage::World;
        for layer in 0..LAYER_MAX {
            client_render_stages::Host::set_world_layer(
                &mut state,
                stage,
                layer,
                vec![line(0.0, 1)],
            )
            .unwrap();
        }
        assert!(
            client_render_stages::Host::set_world_layer(
                &mut state,
                stage,
                LAYER_MAX,
                vec![line(0.0, 1)]
            )
            .is_err()
        );
        let flood: Vec<_> = (0..SHAPE_MAX + 1).map(|i| line(i as f64, 1)).collect();
        assert!(client_render_stages::Host::set_world_layer(&mut state, stage, 0, flood).is_err());
        assert!(state.render_stages.world_layers[stage_index(stage)].is_empty());
        assert!(
            client_render_stages::Host::set_camera_layer(&mut state, 0, vec![fill(0.0, 1)]).is_ok()
        );
        assert!(
            client_render_stages::Host::set_camera_layer(
                &mut state,
                1,
                (0..SHAPE_MAX).map(|i| fill(i as f32, 2)).collect()
            )
            .is_err()
        );
        assert!(state.render_stages.camera_layers.is_empty());
        assert_eq!(
            client_render_stages::Host::subscribe(&mut state, vec![RenderStage::World]),
            Ok(())
        );
        assert!(state.render_stages.dirty[stage_index(RenderStage::World)]);
        client_render_stages::Host::set_camera_layer(&mut state, 0, vec![fill(0.0, 1)]).unwrap();
        assert!(state.render_stages.dirty[stage_index(RenderStage::Camera)]);
    }

    #[test]
    fn invalid_world_shapes_are_skipped_and_names_are_clipped() {
        let mut state = crate::runtime::entity_tests::state();
        state.client_render_stages_allowed = true;
        let bad = client_render_stages::WorldShape::Line(client_render_stages::WorldLine {
            from: client_render_stages::Point3 {
                x: f64::NAN,
                y: 0.0,
                z: 0.0,
            },
            to: client_render_stages::Point3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            color: 0xFFFF_FFFF,
            width: 2.0,
            through_walls: false,
        });
        let text = client_render_stages::WorldShape::Text(client_render_stages::WorldText {
            at: client_render_stages::Point3 {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            },
            text: "x".repeat(500),
            color: 0x80FF_2010,
            scale: f32::NAN,
            scale_with_distance: true,
            background: true,
            through_walls: true,
        });
        client_render_stages::Host::set_world_layer(
            &mut state,
            RenderStage::Entities,
            0,
            vec![bad, text],
        )
        .unwrap();
        let layers = &state.render_stages.world_layers[stage_index(RenderStage::Entities)];
        let shapes = layers.get(&0).unwrap();
        assert_eq!(shapes.len(), 1);
        assert!(
            matches!(&shapes[0], WorldShape::Text { text, scale, .. } if text.len() <= 256 && *scale == 0.0)
        );
    }
}
