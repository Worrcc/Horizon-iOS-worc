//! API 49: a server mod's own block entity data (slots, a blob, a tick flag)
//! on content blocks, read from the lent world and written after hooks.
use super::*;
use server_bindings::horizon::mods::block_entities;

pub use block_entities::{AnimationLoop, BlockEntityAnimation, BlockEntityState};
pub const API49_CALLS: usize = 64;
pub const API49_TICKS: usize = 32;
pub const BLOCK_ENTITY_SLOTS: usize = 8;
pub const BLOCK_ENTITY_DATA: usize = 4096;
/// API 51: distinct models one mod may bind (`set-model`).
pub const BLOCK_ENTITY_MODELS: usize = 64;
/// API 54: distinct animation names one mod may play (`set-animation`).
pub const BLOCK_ENTITY_ANIMATIONS: usize = 64;

/// What a lent world knows of one attachment: its owner and contents.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockEntityImage {
    pub owner: String,
    pub state: BlockEntityState,
}
#[derive(Clone, Debug, PartialEq)]
pub enum BlockEntityOp {
    Attach {
        ticking: bool,
    },
    Detach,
    Slots(Vec<i32>),
    Data(Vec<u8>),
    /// How many slots the block's container menu shows as its data; 0 none.
    Menu(u32),
    /// API 51: the geometry and texture ids drawn at the block; None stops.
    Model(Option<(String, String)>),
    /// API 54: the animation the bound model plays; None stops.
    Animation(Option<BlockEntityAnimation>),
}
/// Applied after hooks; the game rechecks owner, version and the block.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockEntityWrite {
    pub mod_id: String,
    pub dimension: String,
    pub pos: BlockChangePos,
    pub op: BlockEntityOp,
}
/// One loaded attachment with `ticking` set, for [`Mods::block_entity_ticks`].
#[derive(Clone, Debug, PartialEq)]
pub struct BlockEntityTick {
    pub dimension: String,
    pub pos: (i32, i32, i32),
    pub state: String,
    pub owner: String,
}

impl Mods {
    fn has_block_entities(e: &Entry) -> bool {
        e.status == Status::Running
            && e.manifest
                .as_ref()
                .is_some_and(|m| m.capabilities.contains(&crate::Capability::BlockEntities))
    }
    /// Some running mod has capability `block-entities`: lend its snapshot.
    pub fn wants_block_entities(&self) -> bool {
        self.entries.iter().any(Self::has_block_entities)
    }
    /// Some running mod with the capability exports the tick callback.
    pub fn wants_block_entity_ticks(&self) -> bool {
        self.entries.iter().any(|e| {
            Self::has_block_entities(e)
                && e.run.as_ref().is_some_and(
                    |r| matches!(&r.hooks, Hooks::Server(m, _) if m.block_entity_ticked.is_some()),
                )
        })
    }
    /// Each mod's own ticking attachments, at most 32 calls per mod per tick,
    /// resuming where the last tick stopped. A trap stops the mod (`call`).
    pub fn block_entity_ticks(&mut self, mut ticks: Vec<BlockEntityTick>) {
        ticks.sort_by(|a, b| (&a.dimension, a.pos).cmp(&(&b.dimension, b.pos)));
        for i in 0..self.entries.len() {
            if !Self::has_block_entities(&self.entries[i]) {
                continue;
            }
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            let Hooks::Server(m, _) = &r.hooks else {
                continue;
            };
            let Some(f) = m.block_entity_ticked else {
                continue;
            };
            let id = r.store.data().id.clone();
            let cursor = r.store.data().block_entity_cursor;
            let mine: Vec<&BlockEntityTick> = ticks.iter().filter(|t| t.owner == id).collect();
            if mine.is_empty() {
                continue;
            }
            let mut used = 0;
            for t in mine
                .iter()
                .cycle()
                .skip(cursor % mine.len())
                .take(mine.len().min(API49_TICKS))
            {
                let pos = BlockPos {
                    x: t.pos.0,
                    y: t.pos.1,
                    z: t.pos.2,
                };
                let args = (t.dimension.clone(), pos, t.state.clone());
                if self
                    .call(i, FUEL_EVENT, |r| f.call(&mut r.store, args))
                    .is_none()
                {
                    break;
                }
                used += 1;
            }
            if let Some(run) = self.entries[i].run.as_mut() {
                let cursor = &mut run.store.data_mut().block_entity_cursor;
                *cursor = cursor.wrapping_add(used);
            }
        }
    }
}

pub fn validate_block_entity(op: &BlockEntityOp) -> Result<(), String> {
    match op {
        BlockEntityOp::Slots(s) if s.len() > BLOCK_ENTITY_SLOTS => {
            Err("at most 8 block entity slots".into())
        }
        BlockEntityOp::Data(d) if d.len() > BLOCK_ENTITY_DATA => {
            Err("block entity data exceeds 4096 bytes".into())
        }
        BlockEntityOp::Menu(n) if *n as usize > BLOCK_ENTITY_SLOTS => {
            Err("at most 8 menu data slots".into())
        }
        BlockEntityOp::Model(Some((model, _))) if !model_id(model, "geo", ".geo.json") => {
            Err("model is <namespace>:<path> of a content mod's geo/<path>.geo.json".into())
        }
        BlockEntityOp::Model(Some((_, texture))) if !model_id(texture, "textures", ".png") => {
            Err("texture is <namespace>:<path> of textures/<path>.png".into())
        }
        BlockEntityOp::Animation(Some(a)) if a.name.is_empty() || a.name.len() > 256 => {
            Err("animation name is 1..=256 characters".into())
        }
        BlockEntityOp::Animation(Some(a)) if !(0.0..=16.0).contains(&a.speed) => {
            Err("animation speed is 0..=16".into())
        }
        _ => Ok(()),
    }
}

/// A `<namespace>:<path>` id of a mod's (not `minecraft`) file under
/// `assets/<namespace>/<dir>/`, at most 256 characters.
fn model_id(id: &str, dir: &str, ext: &str) -> bool {
    id.len() <= 256
        && id.split_once(':').is_some_and(|(ns, path)| {
            !ns.is_empty()
                && ns != "minecraft"
                && crate::content::check_path(&format!("assets/{ns}/{dir}/{path}{ext}")).is_ok()
        })
}

impl State {
    /// Budget, bounds and loaded checks, then this mod's attachment (if any).
    pub(super) fn block_entity_image(
        &mut self,
        dimension: &str,
        pos: BlockChangePos,
    ) -> Result<Option<BlockEntityImage>, String> {
        if !self.server {
            return Err("server only".into());
        }
        if !channel_host::allowance(
            &mut self.block_entity_budget,
            self.snapshot.tick,
            API49_CALLS,
        ) {
            return Err("at most 64 block entity calls per mod per tick".into());
        }
        self.machine_position(dimension, pos)?;
        let image = self
            .world
            .lock()
            .map_err(|_| "world unavailable")?
            .as_ref()
            .ok_or("world unavailable")?
            .block_entity(dimension, pos)?;
        match image {
            Some(i) if i.owner != self.id => Err("block entity attached by another mod".into()),
            image => Ok(image),
        }
    }
    fn block_entity_write(
        &mut self,
        dimension: String,
        pos: block_entities::BlockEntityPos,
        op: BlockEntityOp,
    ) -> Result<(), String> {
        validate_block_entity(&op)?;
        let pos = BlockChangePos {
            x: pos.x,
            y: pos.y,
            z: pos.z,
        };
        let attached = self.block_entity_image(&dimension, pos)?.is_some()
            || self.out.iter().any(|o| {
                matches!(o, Output::BlockEntityWrite(w) if w.dimension == dimension && w.pos == pos
                    && matches!(w.op, BlockEntityOp::Attach { .. }))
            });
        match op {
            BlockEntityOp::Attach { .. } => {
                let world = self.world.lock().map_err(|_| "world unavailable")?;
                let block = world
                    .as_ref()
                    .ok_or("world unavailable")?
                    .block(&dimension, pos.x, pos.y, pos.z)
                    .unwrap_or_default();
                if block.starts_with("minecraft:") {
                    return Err("only content mod blocks take block entities".into());
                }
            }
            _ if !attached => return Err("no block entity attached by this mod".into()),
            BlockEntityOp::Model(Some((ref model, _))) => {
                let models = &mut self.block_entity_models;
                if !models.contains(model) {
                    if models.len() >= BLOCK_ENTITY_MODELS {
                        return Err("at most 64 distinct block entity models per mod".into());
                    }
                    models.insert(model.clone());
                }
            }
            BlockEntityOp::Animation(Some(ref a)) => {
                let names = &mut self.block_entity_animations;
                if !names.contains(&a.name) {
                    if names.len() >= BLOCK_ENTITY_ANIMATIONS {
                        return Err("at most 64 distinct block entity animations per mod".into());
                    }
                    names.insert(a.name.clone());
                }
            }
            _ => {}
        }
        self.out.push(Output::BlockEntityWrite(BlockEntityWrite {
            mod_id: self.id.clone(),
            dimension,
            pos,
            op,
        }));
        Ok(())
    }
}

impl block_entities::Host for State {
    fn attach(
        &mut self,
        dimension: String,
        pos: block_entities::BlockEntityPos,
        ticking: bool,
    ) -> Result<(), String> {
        self.block_entity_write(dimension, pos, BlockEntityOp::Attach { ticking })
    }
    fn detach(
        &mut self,
        dimension: String,
        pos: block_entities::BlockEntityPos,
    ) -> Result<(), String> {
        self.block_entity_write(dimension, pos, BlockEntityOp::Detach)
    }
    fn get(
        &mut self,
        dimension: String,
        pos: block_entities::BlockEntityPos,
    ) -> Result<Option<BlockEntityState>, String> {
        let pos = BlockChangePos {
            x: pos.x,
            y: pos.y,
            z: pos.z,
        };
        Ok(self.block_entity_image(&dimension, pos)?.map(|i| i.state))
    }
    fn set_slots(
        &mut self,
        dimension: String,
        pos: block_entities::BlockEntityPos,
        slots: Vec<i32>,
    ) -> Result<(), String> {
        self.block_entity_write(dimension, pos, BlockEntityOp::Slots(slots))
    }
    fn set_data(
        &mut self,
        dimension: String,
        pos: block_entities::BlockEntityPos,
        data: Vec<u8>,
    ) -> Result<(), String> {
        self.block_entity_write(dimension, pos, BlockEntityOp::Data(data))
    }
    fn bind_menu(
        &mut self,
        dimension: String,
        pos: block_entities::BlockEntityPos,
        data_slots: u32,
    ) -> Result<(), String> {
        self.block_entity_write(dimension, pos, BlockEntityOp::Menu(data_slots))
    }
    fn set_model(
        &mut self,
        dimension: String,
        pos: block_entities::BlockEntityPos,
        model: Option<block_entities::BlockEntityModel>,
    ) -> Result<(), String> {
        let op = BlockEntityOp::Model(model.map(|m| (m.model, m.texture)));
        self.block_entity_write(dimension, pos, op)
    }
    fn set_animation(
        &mut self,
        dimension: String,
        pos: block_entities::BlockEntityPos,
        animation: Option<BlockEntityAnimation>,
    ) -> Result<(), String> {
        self.block_entity_write(dimension, pos, BlockEntityOp::Animation(animation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn api49_bounds_and_call_caps() {
        assert!(validate_block_entity(&BlockEntityOp::Slots(vec![0; 8])).is_ok());
        assert!(validate_block_entity(&BlockEntityOp::Slots(vec![0; 9])).is_err());
        assert!(validate_block_entity(&BlockEntityOp::Data(vec![0; 4096])).is_ok());
        assert!(validate_block_entity(&BlockEntityOp::Data(vec![0; 4097])).is_err());
        assert!(validate_block_entity(&BlockEntityOp::Menu(8)).is_ok());
        assert!(validate_block_entity(&BlockEntityOp::Menu(9)).is_err());
        let model = |m: &str, t: &str| BlockEntityOp::Model(Some((m.into(), t.into())));
        assert!(validate_block_entity(&model("ruby:forge", "ruby:entity/forge")).is_ok());
        assert!(validate_block_entity(&BlockEntityOp::Model(None)).is_ok());
        let anim = |name: &str, speed: f32| {
            BlockEntityOp::Animation(Some(BlockEntityAnimation {
                name: name.into(),
                speed,
                loop_mode: None,
            }))
        };
        assert!(validate_block_entity(&anim("animation.forge.spin", 0.0)).is_ok());
        assert!(validate_block_entity(&anim("a", 16.0)).is_ok());
        assert!(validate_block_entity(&BlockEntityOp::Animation(None)).is_ok());
        for bad in [
            anim("", 1.0),
            anim(&"a".repeat(257), 1.0),
            anim("a", -0.5),
            anim("a", 16.5),
            anim("a", f32::NAN),
            anim("a", f32::INFINITY),
        ] {
            assert!(validate_block_entity(&bad).is_err(), "{bad:?}");
        }
        for (m, t) in [
            ("minecraft:forge", "ruby:entity/forge"),
            ("forge", "ruby:entity/forge"),
            ("ruby:../forge", "ruby:entity/forge"),
            ("ruby:Forge", "ruby:entity/forge"),
            ("ruby:forge", "ruby"),
            ("ruby:forge", "ruby:a/../../b"),
        ] {
            assert!(validate_block_entity(&model(m, t)).is_err(), "{m} {t}");
        }
        let mut state = super::super::entity_tests::state();
        let pos = BlockChangePos { x: 0, y: 64, z: 0 };
        assert_eq!(
            state
                .block_entity_image("minecraft:overworld", pos)
                .unwrap_err(),
            "server only"
        );
        state.server = true;
        // No world lent: every call errors, and still counts.
        for _ in 0..API49_CALLS {
            assert!(
                state
                    .block_entity_image("minecraft:overworld", pos)
                    .is_err_and(|e| e != "at most 64 block entity calls per mod per tick")
            );
        }
        assert_eq!(
            state
                .block_entity_image("minecraft:overworld", pos)
                .unwrap_err(),
            "at most 64 block entity calls per mod per tick"
        );
    }
}
