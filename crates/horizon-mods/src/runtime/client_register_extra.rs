//! API 111: the client's declarative registrations (capability
//! `client-register-extra`) and the server's cancellable pick-item event
//! (capability `server-pick-item`).
//!
//! The registrations are plain data in the mod's store, so a stopped or
//! reloaded mod takes them with it; the game reads them through [`Mods`] each
//! frame without calling a guest. A pick is client triggered, so each mod is
//! asked a bounded number of times per player and tick; past that the pick is
//! refused and the mod keeps running.
use super::{Hooks, Mods, State, channel_host};
use std::collections::BTreeMap;
use wasmtime::component::HasSelf;
use wasmtime::component::Linker;

mod client {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "client-register-extra-host",
    });
}
pub(super) mod server {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "server-pick-item-host",
    });
}
use client::horizon::mods::client_register_extra as wit;
use client::horizon::mods::client_register_extra_faces as faces_wit;
use client::horizon::mods::client_register_extra_motion as motion_wit;
use client::horizon::mods::client_worn_layers as worn_wit;
pub use server::exports::horizon::mods::server_pick_item_hooks::{
    PickDecision, PickEvent, PickTarget,
};

/// Entity types one mod may give a renderer, and as many a layer.
pub const MODEL_TYPES_PER_MOD: usize = 16;
pub const BOXES_PER_MODEL: usize = 32;
/// Items one mod may give a worn layer.
pub const WORN_ITEMS_PER_MOD: usize = 128;
/// Furthest a box corner may be from the feet, in texels.
const BOX_REACH: f32 = 256.0;
pub const DECORATIONS_PER_MOD: usize = 64;
pub const TOOLTIPS_PER_MOD: usize = 64;
pub const TOOLTIP_ELEMENTS: usize = 32;
pub const TOOLTIP_WIDTH: u32 = 256;
pub const TOOLTIP_HEIGHT: u32 = 128;
const ID_CHARS: usize = 128;
/// Times one mod is asked about one player's picks in a tick.
pub const PICK_CALLS_PER_PLAYER_TICK: usize = 16;
/// Largest component patch of a replacement stack.
const PICK_COMPONENT_BYTES: usize = 65536;

/// A box of a registered entity renderer or layer, in texels.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelBox {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub sprite: String,
    pub tint: u32,
    /// API 115: how it moves with the entity, and about which point (texels).
    pub motion: Option<([f32; 3], BoxMotion)>,
    /// API 118: each face's UVs in sixteenths of the sprite, by direction
    /// (down, up, north, south, west, east); `None` for the box's own.
    pub uv: [Option<[f32; 4]>; 6],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoxMotion {
    Head,
    /// Phase and amplitude in degrees.
    Swing(f32, f32),
}

/// What a map decoration type draws instead of vanilla's icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecorationRender {
    Hidden,
    Sprite(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TooltipPaint {
    Sprite(String),
    /// `0xAARRGGBB`.
    Fill(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooltipElement {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub paint: TooltipPaint,
}

/// The image component of an item's tooltip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooltipImage {
    pub width: u32,
    pub height: u32,
    pub elements: Vec<TooltipElement>,
}

#[derive(Default)]
pub(super) struct RegisterState {
    renderers: BTreeMap<String, Vec<ModelBox>>,
    layers: BTreeMap<String, Vec<ModelBox>>,
    /// API 123: by worn item.
    worn: BTreeMap<String, Vec<ModelBox>>,
    decorations: BTreeMap<String, DecorationRender>,
    tooltips: BTreeMap<String, TooltipImage>,
}

fn id(id: &str) -> Result<(), String> {
    let ok = |s: &str, slash: bool| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b"_-.".contains(&b)
                    || (slash && b == b'/')
            })
    };
    match id.split_once(':') {
        Some((ns, path)) if id.len() <= ID_CHARS && ok(ns, false) && ok(path, true) => Ok(()),
        _ => Err("id must be a namespace:path of at most 128 characters".into()),
    }
}

/// The atlas name of a sprite: vanilla's carry no namespace (`block/stone`),
/// so a `minecraft:` prefix is dropped.
fn sprite(name: &str) -> Result<String, String> {
    if name.is_empty() || name.len() > ID_CHARS || name.chars().any(char::is_control) {
        return Err("sprite must be 1 to 128 characters".into());
    }
    Ok(name.strip_prefix("minecraft:").unwrap_or(name).to_owned())
}

fn set_model(
    models: &mut BTreeMap<String, Vec<ModelBox>>,
    entity_type: String,
    boxes: Vec<wit::ModelBox>,
    limit: usize,
) -> Result<(), String> {
    id(&entity_type)?;
    if boxes.is_empty() {
        models.remove(&entity_type);
        return Ok(());
    }
    if boxes.len() > BOXES_PER_MODEL {
        return Err("at most 32 boxes".into());
    }
    if models.len() >= limit && !models.contains_key(&entity_type) {
        return Err(format!("at most {limit} models"));
    }
    let boxes = boxes
        .into_iter()
        .map(|b| {
            let (from, to) = (<[f32; 3]>::from(b.from), <[f32; 3]>::from(b.to));
            let name = sprite(&b.sprite)?;
            if !from
                .iter()
                .chain(&to)
                .all(|v| v.is_finite() && v.abs() <= BOX_REACH)
                || (0..3).any(|i| from[i] > to[i])
            {
                return Err("box corners must be ordered and within 256 texels".into());
            }
            Ok(ModelBox {
                from,
                to,
                sprite: name,
                tint: b.tint & 0xFF_FFFF,
                motion: None,
                uv: [None; 6],
            })
        })
        .collect::<Result<_, String>>()?;
    models.insert(entity_type, boxes);
    Ok(())
}

impl wit::Host for State {
    fn set_entity_renderer(
        &mut self,
        entity_type: String,
        boxes: Vec<wit::ModelBox>,
    ) -> Result<(), String> {
        set_model(
            &mut self.register_extra.renderers,
            entity_type,
            boxes,
            MODEL_TYPES_PER_MOD,
        )
    }

    fn set_entity_layer(
        &mut self,
        entity_type: String,
        boxes: Vec<wit::ModelBox>,
    ) -> Result<(), String> {
        set_model(
            &mut self.register_extra.layers,
            entity_type,
            boxes,
            MODEL_TYPES_PER_MOD,
        )
    }

    fn set_map_decoration_renderer(
        &mut self,
        decoration: String,
        render: wit::DecorationRender,
    ) -> Result<(), String> {
        id(&decoration)?;
        let map = &mut self.register_extra.decorations;
        let render = match render {
            wit::DecorationRender::Vanilla => {
                map.remove(&decoration);
                return Ok(());
            }
            wit::DecorationRender::Hidden => DecorationRender::Hidden,
            wit::DecorationRender::Sprite(name) => {
                DecorationRender::Sprite(sprite(&name)?)
            }
        };
        if map.len() >= DECORATIONS_PER_MOD && !map.contains_key(&decoration) {
            return Err("at most 64 decoration types".into());
        }
        map.insert(decoration, render);
        Ok(())
    }

    fn set_tooltip_component(
        &mut self,
        item: String,
        component: Option<wit::TooltipComponent>,
    ) -> Result<(), String> {
        id(&item)?;
        let map = &mut self.register_extra.tooltips;
        let Some(c) = component else {
            map.remove(&item);
            return Ok(());
        };
        if !(1..=TOOLTIP_WIDTH).contains(&c.width) || !(1..=TOOLTIP_HEIGHT).contains(&c.height) {
            return Err("a component is 1 to 256 wide and 1 to 128 high".into());
        }
        if c.elements.len() > TOOLTIP_ELEMENTS {
            return Err("at most 32 elements".into());
        }
        if map.len() >= TOOLTIPS_PER_MOD && !map.contains_key(&item) {
            return Err("at most 64 items".into());
        }
        let elements = c
            .elements
            .into_iter()
            .map(|e| {
                let inside = |at: u32, size: u32, max: u32| {
                    size > 0 && at.checked_add(size).is_some_and(|end| end <= max)
                };
                if !inside(e.x, e.width, c.width) || !inside(e.y, e.height, c.height) {
                    return Err("elements must lie inside the component".into());
                }
                let paint = match e.paint {
                    wit::TooltipPaint::Fill(argb) => TooltipPaint::Fill(argb),
                    wit::TooltipPaint::Sprite(name) => {
                        TooltipPaint::Sprite(sprite(&name)?)
                    }
                };
                Ok(TooltipElement {
                    x: e.x,
                    y: e.y,
                    width: e.width,
                    height: e.height,
                    paint,
                })
            })
            .collect::<Result<_, String>>()?;
        map.insert(
            item,
            TooltipImage {
                width: c.width,
                height: c.height,
                elements,
            },
        );
        Ok(())
    }
}

fn box_motion(
    pivot: (f32, f32, f32),
    motion: motion_wit::Motion,
) -> Result<([f32; 3], BoxMotion), String> {
    let pivot = <[f32; 3]>::from(pivot);
    if !pivot.iter().all(|v| v.is_finite() && v.abs() <= BOX_REACH) {
        return Err("pivot must be within 256 texels".into());
    }
    let motion = match motion {
        motion_wit::Motion::Head => BoxMotion::Head,
        motion_wit::Motion::Swing((phase, degrees)) => {
            if !(phase.abs() <= 360.0 && degrees.abs() <= 360.0) {
                return Err("swing angles must be within 360 degrees".into());
            }
            BoxMotion::Swing(phase, degrees)
        }
    };
    Ok((pivot, motion))
}

fn face_uv(uv: (f32, f32, f32, f32)) -> Result<[f32; 4], String> {
    let uv = <[f32; 4]>::from(uv);
    if !uv.iter().all(|v| (0.0..=16.0).contains(v)) {
        return Err("uv must be within 0 to 16".into());
    }
    Ok(uv)
}

impl worn_wit::Host for State {
    fn set_worn_layer(
        &mut self,
        item: String,
        boxes: Vec<worn_wit::WornBox>,
    ) -> Result<(), String> {
        if boxes.len() > BOXES_PER_MODEL {
            return Err("at most 32 boxes".into());
        }
        let mut poses = Vec::new();
        let mut plain = Vec::new();
        for b in boxes {
            let motion = b.motion.map(|(p, m)| box_motion(p, m)).transpose()?;
            if b.faces.len() > 6 {
                return Err("at most six faces a box".into());
            }
            let mut uv = [None; 6];
            for (side, face) in b.faces {
                uv[side as usize] = Some(face_uv(face)?);
            }
            poses.push((motion, uv));
            plain.push(b.box_);
        }
        let worn = &mut self.register_extra.worn;
        set_model(worn, item.clone(), plain, WORN_ITEMS_PER_MOD)?;
        for (b, (motion, uv)) in worn.get_mut(&item).into_iter().flatten().zip(poses) {
            b.motion = motion;
            b.uv = uv;
        }
        Ok(())
    }
}

impl motion_wit::Host for State {
    fn set_box_motions(
        &mut self,
        entity_type: String,
        layer: bool,
        motions: Vec<motion_wit::BoxMotion>,
    ) -> Result<(), String> {
        let models = if layer {
            &mut self.register_extra.layers
        } else {
            &mut self.register_extra.renderers
        };
        let boxes = models
            .get_mut(&entity_type)
            .ok_or("set the entity's boxes first")?;
        if motions.len() > boxes.len() {
            return Err("at most one motion a box".into());
        }
        // All or nothing: a refused list leaves the old motions.
        let mut next = boxes.clone();
        next.iter_mut().for_each(|b| b.motion = None);
        for m in motions {
            let motion = box_motion(m.pivot, m.motion)?;
            next.get_mut(m.index as usize)
                .ok_or("no box at that index")?
                .motion = Some(motion);
        }
        *boxes = next;
        Ok(())
    }
}

impl faces_wit::Host for State {
    fn set_box_faces(
        &mut self,
        entity_type: String,
        layer: bool,
        faces: Vec<faces_wit::BoxFace>,
    ) -> Result<(), String> {
        let models = if layer {
            &mut self.register_extra.layers
        } else {
            &mut self.register_extra.renderers
        };
        let boxes = models
            .get_mut(&entity_type)
            .ok_or("set the entity's boxes first")?;
        if faces.len() > boxes.len() * 6 {
            return Err("at most six faces a box".into());
        }
        // All or nothing, as the motions.
        let mut next = boxes.clone();
        next.iter_mut().for_each(|b| b.uv = [None; 6]);
        for f in faces {
            let uv = face_uv(f.uv)?;
            next.get_mut(f.index as usize)
                .ok_or("no box at that index")?
                .uv[f.side as usize] = Some(uv);
        }
        *boxes = next;
        Ok(())
    }
}

impl server::horizon::mods::server_pick_item_stack::Host for State {
    fn set_components(&mut self, components: Vec<u8>) -> Result<(), String> {
        let slot = self.pick_components.as_mut().ok_or("only inside on-pick")?;
        if components.len() > PICK_COMPONENT_BYTES {
            return Err("components are at most 64 KiB".into());
        }
        *slot = Some(components);
        Ok(())
    }
}

impl server::horizon::mods::server_pick_item::Host for State {
    fn subscribe(&mut self, enabled: bool) {
        if let Some(active) = &mut self.pick_item_enabled {
            *active = enabled;
        }
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    wit::add_to_linker::<State, HasSelf<State>>(linker, |s| s)?;
    motion_wit::add_to_linker::<State, HasSelf<State>>(linker, |s| s)?;
    faces_wit::add_to_linker::<State, HasSelf<State>>(linker, |s| s)?;
    worn_wit::add_to_linker::<State, HasSelf<State>>(linker, |s| s)?;
    server::horizon::mods::server_pick_item_stack::add_to_linker::<State, HasSelf<State>>(
        linker,
        |s| s,
    )?;
    server::horizon::mods::server_pick_item::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl Mods {
    fn register_extra(&self) -> impl DoubleEndedIterator<Item = &RegisterState> {
        self.entries
            .iter()
            .filter_map(|e| Some(&e.run.as_ref()?.store.data().register_extra))
    }

    /// Whether any mod replaces or adds to an entity's model.
    pub fn wants_entity_models(&self) -> bool {
        self.register_extra()
            .any(|x| !x.renderers.is_empty() || !x.layers.is_empty() || !x.worn.is_empty())
    }

    /// The boxes drawn instead of `entity_type`; the last mod in load order wins.
    pub fn entity_renderer(&self, entity_type: &str) -> Option<&[ModelBox]> {
        self.register_extra()
            .rev()
            .find_map(|x| x.renderers.get(entity_type))
            .map(Vec::as_slice)
    }

    /// Every mod's layer on `entity_type`, in load order.
    pub fn entity_layers(&self, entity_type: &str) -> impl Iterator<Item = &ModelBox> {
        self.register_extra()
            .filter_map(move |x| x.layers.get(entity_type))
            .flatten()
    }

    /// API 123: every mod's boxes for `item` worn in an extra slot, in load order.
    pub fn worn_layers(&self, item: &str) -> impl Iterator<Item = &ModelBox> {
        self.register_extra()
            .filter_map(move |x| x.worn.get(item))
            .flatten()
    }

    /// Whether any mod changes a map decoration: asked for each one drawn.
    pub fn wants_map_decorations(&self) -> bool {
        self.register_extra().any(|x| !x.decorations.is_empty())
    }

    /// How decoration type `decoration` draws; the last mod in load order wins.
    pub fn decoration_render(&self, decoration: &str) -> Option<&DecorationRender> {
        self.register_extra()
            .rev()
            .find_map(|x| x.decorations.get(decoration))
    }

    /// The image component of `item`'s tooltip; the first mod in load order wins.
    pub fn tooltip_image(&self, item: &str) -> Option<&TooltipImage> {
        self.register_extra().find_map(|x| x.tooltips.get(item))
    }

    pub fn wants_pick_item(&self) -> bool {
        self.entries.iter().any(|e| {
            e.run.as_ref().is_some_and(|run| {
                run.store.data().pick_item_enabled == Some(true)
                    && matches!(&run.hooks, Hooks::Server(c, _) if c.pick_item.is_some())
            })
        })
    }

    /// The first cancel or replacement wins. A trap leaves vanilla's result;
    /// a mod over its budget refuses the pick and keeps running.
    pub fn pick_item(&mut self, tick: u64, event: PickEvent) -> PickDecision {
        self.pick_item_stack(tick, event).0
    }

    /// [`Self::pick_item`] with the component patch of a replacement (API 115).
    pub fn pick_item_stack(
        &mut self,
        tick: u64,
        event: PickEvent,
    ) -> (PickDecision, Option<Vec<u8>>) {
        for i in 0..self.entries.len() {
            let Some(run) = self.entries[i].run.as_mut() else {
                continue;
            };
            let Hooks::Server(callbacks, _) = &run.hooks else {
                continue;
            };
            let Some(callback) = callbacks.pick_item else {
                continue;
            };
            let state = run.store.data_mut();
            if state.pick_item_enabled != Some(true) {
                continue;
            }
            if !channel_host::player_allowance(
                &mut state.pick_item_budget,
                "pick-item",
                &event.player_name,
                tick,
                PICK_CALLS_PER_PLAYER_TICK,
            ) {
                return (PickDecision::Cancel, None);
            }
            state.pick_components = Some(None);
            self.set_event_tick(tick);
            let decision = self.call(i, super::FUEL_EVENT, |run| {
                let (decision,) = callback.call(&mut run.store, (event.clone(),))?;
                Ok(decision)
            });
            let components = self.entries[i]
                .run
                .as_mut()
                .and_then(|run| run.store.data_mut().pick_components.take())
                .flatten();
            match decision {
                None | Some(PickDecision::Allow) => {}
                Some(decided) => return (decided, components),
            }
        }
        (PickDecision::Allow, None)
    }

    /// API 111 clean-up through `clear_mod_edits`: a stopped mod's pick
    /// subscription and budget. Its registrations go with its store.
    pub(super) fn clear_pick_item_edits(&mut self, mod_id: &str) {
        for entry in &mut self.entries {
            if !entry.manifest.as_ref().is_some_and(|m| m.id == mod_id) {
                continue;
            }
            let Some(run) = entry.run.as_mut() else {
                continue;
            };
            let state = run.store.data_mut();
            state.pick_item_enabled = state.pick_item_enabled.map(|_| false);
            state.pick_item_budget = Default::default();
        }
    }
}
