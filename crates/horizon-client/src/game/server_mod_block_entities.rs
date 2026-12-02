//! API 49: server mods' block entity attachments on content blocks. The data
//! lives in the mod block entity's saved compound (`ModBlockEntity::attachment`),
//! so chunk saves, unloads and loads carry it with the block's items.
use super::{Game, lan::LanHost, server_mods::run::state_string};
use horizon_client::{
    containers::{BlockEntity, ModAttachment, ModBlockEntityFields},
    items::ItemStack,
    mod_api::NativeUseTarget,
    world::World,
};
use horizon_core::geometry::Direction;
use horizon_mods::{
    BlockChangePos, BlockEntityImage, BlockEntityOp, BlockEntityState, BlockEntityTick, FakeFace,
    FakePlayerAction, FakePlayerRequest,
};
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
        if let BlockEntityOp::Menu(n) = write.op
            && n as usize > menu_data_slots(block)
        {
            return Err(format!("{block}'s menu has fewer than {n} data slots"));
        }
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

impl Game<'_> {
    /// API 49: a machine's fake player use or break, on the server's thread
    /// while the guest waits. Never while a player acts: the fake player
    /// borrows the server's player state (`native_use_as_player`).
    pub(super) fn wasm_fake_player(
        &mut self,
        request: FakePlayerRequest,
        mut host: Option<&mut LanHost>,
    ) -> Result<bool, String> {
        if self.player.is_some() || self.lan_acting.is_some() {
            return Err("a player is acting: use the fake player from block-entity-ticked".into());
        }
        let old = self.dim;
        self.enter_level(host.as_deref_mut(), super::Dim::from_id(&request.dimension))
            .map_err(|e| format!("{e:?}"))?;
        let result = self.fake_player_here(request);
        self.enter_level(host, old).map_err(|e| format!("{e:?}"))?;
        result
    }
    fn fake_player_here(&mut self, r: FakePlayerRequest) -> Result<bool, String> {
        let (m, p) = (r.machine, r.pos);
        let key = (m.x, m.y, m.z);
        if !self.world.loaded(m.x, m.z) || !self.world.loaded(p.x, p.z) {
            return Err("unloaded position".into());
        }
        let Some(BlockEntity::Mod(e)) = self.world.block_entities.get(&key) else {
            return Err("no machine block entity".into());
        };
        if !matches!(e.attachment(), Ok(Some(a)) if a.owner == r.mod_id) {
            return Err("no block entity attached by this mod at the machine".into());
        }
        let slots = e.items.len();
        let slot = |s: u32| {
            (s as usize)
                .lt(&slots)
                .then_some(s as usize)
                .ok_or_else(|| "slot out of range".to_owned())
        };
        let toward = toward(m, p);
        let target = [p.x, p.y, p.z];
        match r.action {
            FakePlayerAction::Use { slot: s, face } => {
                let s = slot(s)?;
                let face = direction(face);
                let Some(BlockEntity::Mod(e)) = self.world.block_entities.get_mut(&key) else {
                    unreachable!("checked above");
                };
                let stack = e.items[s].take().ok_or("empty slot")?;
                self.container_changed(key);
                let (eye, yaw, pitch, point) = fake_view(target, face);
                let used = self.native_use_as_player(
                    stack.clone(),
                    eye,
                    yaw,
                    pitch,
                    NativeUseTarget::Block {
                        pos: target,
                        face,
                        point,
                    },
                    false,
                );
                // Nothing used: the whole stack goes back.
                let (held, other, consumed) = match &used {
                    Some(u) => (u.held.clone(), u.other.clone(), Ok(u.consumed)),
                    None => (
                        Some(stack),
                        Vec::new(),
                        Err("fake player unavailable here".into()),
                    ),
                };
                let entity = match self.world.block_entities.get_mut(&key) {
                    Some(BlockEntity::Mod(e)) => Some(&mut e.items),
                    _ => None,
                };
                let rest = put_back(entity, s, held, other);
                self.container_changed(key);
                self.store_or_drop(key, toward, rest, [m.x, m.y, m.z]);
                consumed
            }
            FakePlayerAction::Break { tool_slot } => {
                let tool: Option<ItemStack> = match tool_slot {
                    Some(s) => e.items[slot(s)?].clone(),
                    None => None,
                };
                if self
                    .res
                    .facts()
                    .get(self.world.block(p.x, p.y, p.z))
                    .hardness
                    < 0.
                {
                    return Err("unbreakable block".into());
                }
                let drops = self
                    .native_machine_destroy_block(target, tool.as_ref(), true)
                    .ok_or("air or unavailable block")?;
                self.store_or_drop(key, toward, drops, target);
                Ok(true)
            }
        }
    }
    /// Into the machine through its side `face` as a hopper would, else
    /// dropped at `spill` (`pop_resource`, the destroy path's own).
    fn store_or_drop(
        &mut self,
        machine: (i32, i32, i32),
        face: Direction,
        stacks: Vec<ItemStack>,
        spill: [i32; 3],
    ) {
        for stack in stacks {
            if let Some(rest) =
                self.insert_stack_through([machine.0, machine.1, machine.2], face, stack)
            {
                self.pop_resource(spill, rest);
            }
        }
    }
}

/// What a fake use leaves: `held` back into its emptied slot when that slot is
/// still there and empty; the rest (with `other`) for the caller to store or
/// drop. Every stack given comes back once, in the slot or in the list.
fn put_back(
    items: Option<&mut Vec<Option<ItemStack>>>,
    slot: usize,
    held: Option<ItemStack>,
    mut other: Vec<ItemStack>,
) -> Vec<ItemStack> {
    let held = held.filter(|s| s.count > 0);
    match (items.and_then(|i| i.get_mut(slot)), held) {
        (Some(place @ None), Some(held)) => *place = Some(held),
        (_, Some(held)) => other.insert(0, held),
        (_, None) => {}
    }
    other.retain(|s| s.count > 0);
    other
}
fn direction(face: FakeFace) -> Direction {
    match face {
        FakeFace::Down => Direction::Down,
        FakeFace::Up => Direction::Up,
        FakeFace::North => Direction::North,
        FakeFace::South => Direction::South,
        FakeFace::West => Direction::West,
        FakeFace::East => Direction::East,
    }
}
/// The machine's side facing `to`, along the longest axis.
fn toward(from: BlockChangePos, to: BlockChangePos) -> Direction {
    let d = [to.x - from.x, to.y - from.y, to.z - from.z];
    let axis = (0..3).max_by_key(|&i| (d[i].abs(), 2 - i)).unwrap_or(1);
    match (axis, d[axis] > 0) {
        (0, true) => Direction::East,
        (0, false) => Direction::West,
        (1, true) => Direction::Up,
        (1, false) => Direction::Down,
        (_, true) => Direction::South,
        (_, false) => Direction::North,
    }
}
/// Where a fake player clicks block `pos` on `face`: that face's centre, its
/// eyes out along the face far enough that its body (0.6 wide, 1.8 tall, eyes
/// at 1.62) keeps clear of the block a placement fills, looking straight at
/// it (Minecraft yaw: 0 south, 90 west; pitch 90 down). Within 4.5 reach.
fn fake_view(pos: [i32; 3], face: Direction) -> ([f64; 3], f32, f32, [f64; 3]) {
    let n = face.normal();
    let point = [0, 1, 2].map(|i| f64::from(pos[i]) + 0.5 + f64::from(n[i]) * 0.5);
    let out = match face {
        Direction::Up => 2.7,
        Direction::Down => 1.3,
        _ => 1.5,
    };
    let eye = [0, 1, 2].map(|i| point[i] + f64::from(n[i]) * out);
    let (yaw, pitch) = match face {
        Direction::Down => (0., -90.),
        Direction::Up => (0., 90.),
        Direction::North => (0., 0.),
        Direction::South => (180., 0.),
        Direction::West => (-90., 0.),
        Direction::East => (90., 0.),
    };
    (eye, yaw, pitch, point)
}

/// How many data slots the menu of content block `block`'s container takes:
/// a furnace menu's 4, a content menu type's own count, else none. More would
/// reach a client's menu past its `ContainerData` and fail there.
fn menu_data_slots(block: &str) -> usize {
    let Some(menu) = horizon_client::containers::content_container(block)
        .and_then(|c| c.container.menu.as_deref())
    else {
        return 0;
    };
    match menu {
        "minecraft:furnace" | "minecraft:blast_furnace" | "minecraft:smoker" => 4,
        menu => horizon_client::containers::mod_menu_type(menu).map_or(0, |t| t.data_slots),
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
        BlockEntityOp::Menu(n) => a.menu = n,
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
    fn api49_a_bound_menu_follows_the_slots_through_save_and_load() {
        let mut w = world();
        container(&mut w);
        let op = |w: &mut World, op| apply(w, KEY, "demo:crusher", "a", op);
        assert!(op(&mut w, BlockEntityOp::Menu(4)).is_err());
        op(&mut w, BlockEntityOp::Attach { ticking: false }).unwrap();
        op(&mut w, BlockEntityOp::Slots(vec![10, 20, 30, 40])).unwrap();
        assert!(get(&w).unwrap().data.is_empty());
        op(&mut w, BlockEntityOp::Menu(4)).unwrap();
        assert_eq!(get(&w).unwrap().data, [10, 20, 30, 40]);
        // What `sync_container_data` sends next tick follows each write.
        op(&mut w, BlockEntityOp::Slots(vec![11])).unwrap();
        assert_eq!(get(&w).unwrap().data, [11, 0, 0, 0]);
        assert!(apply(&mut w, KEY, "demo:crusher", "b", BlockEntityOp::Menu(1)).is_err());
        // A load rebuilds the unsaved menu data from the saved binding.
        let back = save_and_load(w.block_entities.get(&KEY).unwrap());
        let BlockEntity::Mod(m) = &back else {
            panic!("not a mod block entity")
        };
        assert_eq!(
            (m.data.as_slice(), &m.items),
            ([11, 0, 0, 0].as_slice(), &items())
        );
        w.block_entities.insert(KEY, back);
        op(&mut w, BlockEntityOp::Detach).unwrap();
        let m = get(&w).unwrap();
        assert!(m.data.is_empty());
        assert_eq!(m.items, items());
        // A block with no registered container menu takes no data slots.
        assert_eq!(menu_data_slots("demo:crusher"), 0);
    }

    fn count(stacks: impl IntoIterator<Item = Option<ItemStack>>) -> u32 {
        stacks.into_iter().flatten().map(|s| s.count).sum()
    }
    /// A fake use takes the slot's stack and hands back what the hand and the
    /// inventory hold: whatever the world kept (a placed block) is the only
    /// difference, and nothing is doubled whatever became of the machine.
    #[test]
    fn api49_fake_use_leftovers_are_conserved() {
        let bowl = |n| ItemStack::new("minecraft:bowl", n);
        let stew = ItemStack::new("minecraft:mushroom_stew", 1);
        // The slot was emptied for the use: the rest of the stack goes back.
        let mut slots = items();
        slots[1] = None;
        let before = count(slots.clone()) + 5;
        let rest = put_back(Some(&mut slots), 1, Some(bowl(4)), vec![stew.clone()]);
        assert_eq!(slots[1], Some(bowl(4)));
        assert_eq!(rest, [stew.clone()]);
        // One bowl became one stew: as many items as before.
        assert_eq!(
            count(slots.clone()) + count(rest.into_iter().map(Some)),
            before
        );
        // Something filled the slot meanwhile, or the machine went: nothing
        // is overwritten or lost, it all comes back to store or drop.
        let mut full = items();
        let rest = put_back(Some(&mut full), 0, Some(bowl(4)), vec![stew.clone()]);
        assert_eq!(full, items());
        assert_eq!(rest, [bowl(4), stew.clone()]);
        assert_eq!(put_back(None, 0, Some(bowl(2)), vec![]), [bowl(2)]);
        let mut short = vec![None];
        assert_eq!(
            put_back(Some(&mut short), 3, Some(bowl(1)), vec![]),
            [bowl(1)]
        );
        // A used-up stack leaves nothing, and empty stacks are not handed on.
        let mut slots = vec![None; 3];
        assert!(put_back(Some(&mut slots), 0, Some(bowl(0)), vec![bowl(0)]).is_empty());
        assert_eq!(slots, [None, None, None]);
    }
    #[test]
    fn api49_fake_view_faces_the_clicked_side_within_reach() {
        let p = |x, y, z| BlockChangePos { x, y, z };
        assert_eq!(toward(p(0, 0, 0), p(3, 1, 0)), Direction::East);
        assert_eq!(toward(p(0, 0, 0), p(0, -2, 1)), Direction::Down);
        assert_eq!(toward(p(0, 0, 0), p(1, 0, -4)), Direction::North);
        for face in Direction::ALL {
            let (eye, yaw, pitch, point) = fake_view([10, 64, -3], face);
            let n = face.normal();
            for i in 0..3 {
                // The clicked point is on the face, the eye in front of it.
                assert_eq!(point[i], [10.5, 64.5, -2.5][i] + f64::from(n[i]) * 0.5);
                assert_eq!(
                    (eye[i] - point[i]).signum() * f64::from(n[i]).abs(),
                    f64::from(n[i])
                );
            }
            let reach = (0..3)
                .map(|i| (eye[i] - point[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(reach < 4.5, "{face:?}");
            // The look runs from the eye into the face.
            let (y, x) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
            let look = [-y.sin() * x.cos(), -x.sin(), y.cos() * x.cos()];
            for i in 0..3 {
                assert!((look[i] + f64::from(n[i])).abs() < 1e-9, "{face:?}");
            }
            // Clear of the block a placement against this face fills.
            let cell = [0, 1, 2].map(|i| f64::from([10, 64, -3][i] + n[i]));
            let body = [
                (eye[0] - 0.3, eye[0] + 0.3),
                (eye[1] - 1.62, eye[1] + 0.18),
                (eye[2] - 0.3, eye[2] + 0.3),
            ];
            assert!(
                (0..3).any(|i| body[i].1 <= cell[i] || body[i].0 >= cell[i] + 1.),
                "{face:?}"
            );
        }
        assert_eq!(direction(FakeFace::West), Direction::West);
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
