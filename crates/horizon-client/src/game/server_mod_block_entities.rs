//! API 49: server mods' block entity attachments on content blocks. The data
//! lives in the mod block entity's saved compound (`ModBlockEntity::attachment`),
//! so chunk saves, unloads and loads carry it with the block's items.
use super::{Game, server_mods::run::state_string};
use horizon_client::{
    containers::{BlockEntity, ModAttachment, ModBlockEntityFields},
    world::World,
};
use horizon_mods::{BlockEntityImage, BlockEntityOp, BlockEntityState, BlockEntityTick};
use std::collections::HashMap;

pub(super) type BlockEntitySnapshot =
    HashMap<(String, (i32, i32, i32)), Result<BlockEntityImage, String>>;

/// Every loaded attachment of `world`, readable or not (a newer version
/// errors for every mod, so none can overwrite it).
fn attachments(
    world: &World,
) -> impl Iterator<Item = ((i32, i32, i32), Result<ModAttachment, String>)> + '_ {
    world.block_entities.iter().filter_map(|(&pos, entity)| {
        let BlockEntity::Mod(m) = entity else {
            return None;
        };
        if !world.loaded(pos.0, pos.2) {
            return None;
        }
        m.attachment().transpose().map(|a| (pos, a))
    })
}

impl Game<'_> {
    pub(super) fn mod_block_entity_snapshot(&self) -> BlockEntitySnapshot {
        let mut out = HashMap::new();
        let mut add = |dimension: &str, world: &World| {
            for (pos, a) in attachments(world) {
                let image = a.map(|a| BlockEntityImage {
                    owner: a.owner,
                    state: BlockEntityState {
                        slots: a.slots,
                        data: a.data,
                        ticking: a.ticking,
                    },
                });
                out.insert((dimension.to_owned(), pos), image);
            }
        };
        add(self.dim.id(), &self.world);
        for (dimension, world) in self.levels.all_parked_worlds() {
            add(dimension.id(), world);
        }
        out
    }
    pub(super) fn mod_block_entity_tick_snapshot(&self) -> Vec<BlockEntityTick> {
        let mut out = Vec::new();
        let mut add = |dimension: &str, world: &World| {
            for (pos, a) in attachments(world) {
                if let Ok(a) = a
                    && a.ticking
                {
                    out.push(BlockEntityTick {
                        dimension: dimension.to_owned(),
                        pos,
                        state: state_string(
                            self.pack.assets.registry,
                            world.block(pos.0, pos.1, pos.2),
                        ),
                        owner: a.owner,
                    });
                }
            }
        };
        add(self.dim.id(), &self.world);
        for (dimension, world) in self.levels.all_parked_worlds() {
            add(dimension.id(), world);
        }
        out
    }
    /// Recheck and apply one queued change in the current level.
    pub(super) fn apply_mod_block_entity(
        &mut self,
        write: horizon_mods::BlockEntityWrite,
    ) -> Result<(), String> {
        let p = write.pos;
        if !self.world.loaded(p.x, p.z) {
            return Err("block entity unloaded".into());
        }
        let state = state_string(self.pack.assets.registry, self.world.block(p.x, p.y, p.z));
        let block = state.split('[').next().unwrap_or(&state);
        apply(
            &mut self.world,
            (p.x, p.y, p.z),
            block,
            &write.mod_id,
            write.op,
        )?;
        self.world.modified.insert((p.x >> 4, p.z >> 4));
        Ok(())
    }
}

/// The world-side rules, apart from `Game` so tests can run them.
fn apply(
    world: &mut World,
    key: (i32, i32, i32),
    block: &str,
    owner: &str,
    op: BlockEntityOp,
) -> Result<(), String> {
    let made = match world.block_entities.get(&key) {
        _ if block.starts_with("minecraft:") || block.is_empty() => {
            return Err("not a content mod block".into());
        }
        None if matches!(op, BlockEntityOp::Attach { .. }) => {
            let fields = ModBlockEntityFields {
                id: block.to_owned(),
                ..Default::default()
            };
            world
                .block_entities
                .insert(key, BlockEntity::Mod(Box::new(fields.into())));
            true
        }
        Some(BlockEntity::Mod(_)) => false,
        None => return Err("no block entity".into()),
        Some(_) => return Err("block has another kind of block entity".into()),
    };
    let Some(BlockEntity::Mod(m)) = world.block_entities.get_mut(&key) else {
        unreachable!("checked above");
    };
    let old = match m.attachment() {
        Ok(Some(a)) if a.owner != owner => Err("block entity attached by another mod".to_owned()),
        Ok(None) if !made && !matches!(op, BlockEntityOp::Attach { .. }) => {
            Err("no block entity attached by this mod".to_owned())
        }
        old => old,
    };
    let old = match old {
        Ok(old) => old,
        Err(e) => {
            if made {
                world.block_entities.remove(&key);
            }
            return Err(e);
        }
    };
    let mut a = old.unwrap_or_else(|| ModAttachment {
        owner: owner.to_owned(),
        made,
        ..Default::default()
    });
    match op {
        BlockEntityOp::Attach { ticking } => a.ticking = ticking,
        BlockEntityOp::Slots(slots) => a.slots = slots,
        BlockEntityOp::Data(data) => a.data = data,
        BlockEntityOp::Detach => {
            m.set_attachment(None)?;
            // Only an entity made for this attachment and left empty goes.
            if a.made && m.nbt.is_empty() && m.items.iter().all(Option::is_none) {
                world.block_entities.remove(&key);
            }
            return Ok(());
        }
    }
    m.set_attachment(Some(&a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::{
        items::ItemStack,
        save::{decode_block_entity, encode_block_entity},
    };
    use horizon_world::nbt::Tag;

    const KEY: (i32, i32, i32) = (1, 64, 2);
    fn world() -> World {
        World::new(horizon_world::registry::BlockStateId(0), 0)
    }
    fn items() -> Vec<Option<ItemStack>> {
        vec![
            Some(ItemStack::new("minecraft:diamond", 7)),
            None,
            Some(ItemStack::new("minecraft:iron_ingot", 64)),
        ]
    }
    fn container(world: &mut World) {
        let fields = ModBlockEntityFields {
            id: "demo:crusher".into(),
            items: items(),
            ..Default::default()
        };
        world
            .block_entities
            .insert(KEY, BlockEntity::Mod(Box::new(fields.into())));
    }
    fn get(world: &World) -> Option<&horizon_client::containers::ModBlockEntity> {
        match world.block_entities.get(&KEY) {
            Some(BlockEntity::Mod(m)) => Some(m),
            _ => None,
        }
    }
    /// Through the chunk save codec and the network NBT bytes and back.
    fn save_and_load(entity: &BlockEntity) -> BlockEntity {
        let saved = encode_block_entity(KEY, entity, "demo:crusher");
        let bytes = horizon_world::nbt::write_network(&saved, Default::default()).unwrap();
        let (tag, _) = horizon_world::nbt::read_network(&bytes, Default::default()).unwrap();
        let (pos, back) = decode_block_entity(&tag).unwrap();
        assert_eq!(pos, KEY);
        back
    }

    #[test]
    fn api49_attach_write_detach_on_a_plain_content_block() {
        let mut w = world();
        let op = |w: &mut World, owner: &str, op| apply(w, KEY, "demo:lamp", owner, op);
        assert!(op(&mut w, "a", BlockEntityOp::Slots(vec![1])).is_err());
        assert!(
            apply(
                &mut w,
                KEY,
                "minecraft:stone",
                "a",
                BlockEntityOp::Attach { ticking: true }
            )
            .is_err()
        );
        op(&mut w, "a", BlockEntityOp::Attach { ticking: true }).unwrap();
        assert_eq!(get(&w).unwrap().id, "demo:lamp");
        // Nothing to drop when it breaks: no items appear from nowhere.
        assert!(w.block_entities.get(&KEY).unwrap().slots().is_empty());
        op(&mut w, "a", BlockEntityOp::Slots(vec![3, 4])).unwrap();
        op(&mut w, "a", BlockEntityOp::Data(vec![1, 2, 3])).unwrap();
        assert!(op(&mut w, "b", BlockEntityOp::Slots(vec![9])).is_err());
        assert!(op(&mut w, "b", BlockEntityOp::Attach { ticking: false }).is_err());
        let a = get(&w).unwrap().attachment().unwrap().unwrap();
        assert_eq!(
            (a.owner.as_str(), a.slots, a.data, a.ticking, a.made),
            ("a", vec![3, 4], vec![1, 2, 3], true, true)
        );
        // Re-attaching changes only the tick flag.
        op(&mut w, "a", BlockEntityOp::Attach { ticking: false }).unwrap();
        let a = get(&w).unwrap().attachment().unwrap().unwrap();
        assert_eq!((a.slots, a.ticking), (vec![3, 4], false));
        // The entity made for it goes with it.
        op(&mut w, "a", BlockEntityOp::Detach).unwrap();
        assert!(w.block_entities.get(&KEY).is_none());
        assert!(op(&mut w, "a", BlockEntityOp::Detach).is_err());
    }

    #[test]
    fn api49_items_are_conserved_across_attach_save_load_and_detach() {
        let mut w = world();
        container(&mut w);
        let op = |w: &mut World, op| apply(w, KEY, "demo:crusher", "a", op);
        op(&mut w, BlockEntityOp::Attach { ticking: true }).unwrap();
        op(&mut w, BlockEntityOp::Slots(vec![50, 200])).unwrap();
        op(&mut w, BlockEntityOp::Data(vec![7; 4096])).unwrap();
        // What a break drops (`remove_entity` spills `BlockEntity::slots`).
        assert_eq!(w.block_entities.get(&KEY).unwrap().slots(), items());
        // Save then load (a chunk unload and reload uses the same codec).
        let entity = w.block_entities.get(&KEY).unwrap().clone();
        let back = save_and_load(&entity);
        let BlockEntity::Mod(m) = &back else {
            panic!("not a mod block entity")
        };
        assert_eq!(m.items, items());
        let a = m.attachment().unwrap().unwrap();
        assert_eq!(
            (a.slots, a.data.len(), a.made),
            (vec![50, 200], 4096, false)
        );
        // Twice over: nothing grows or shrinks.
        let BlockEntity::Mod(again) = save_and_load(&back) else {
            panic!("not a mod block entity")
        };
        assert_eq!(&again, m);
        // Detaching keeps the container and every item.
        w.block_entities.insert(KEY, back);
        op(&mut w, BlockEntityOp::Detach).unwrap();
        let m = get(&w).unwrap();
        assert_eq!(m.items, items());
        assert_eq!(m.attachment(), Ok(None));
    }

    #[test]
    fn api49_a_newer_version_survives_save_load_and_every_write() {
        let mut w = world();
        container(&mut w);
        let newer = Tag::compound([("version", Tag::Int(2)), ("future", Tag::Long(9))]);
        if let Some(BlockEntity::Mod(m)) = w.block_entities.get_mut(&KEY) {
            m.nbt.insert("horizon:block_entity".into(), newer.clone());
        }
        for op in [
            BlockEntityOp::Attach { ticking: true },
            BlockEntityOp::Slots(vec![1]),
            BlockEntityOp::Data(vec![1]),
            BlockEntityOp::Detach,
        ] {
            assert!(apply(&mut w, KEY, "demo:crusher", "a", op).is_err());
        }
        let back = save_and_load(w.block_entities.get(&KEY).unwrap());
        let BlockEntity::Mod(m) = &back else {
            panic!("not a mod block entity")
        };
        assert_eq!(m.nbt.get(&"horizon:block_entity".into()), Some(&newer));
        assert_eq!(m.items, items());
        assert!(m.attachment().is_err());
    }
}
