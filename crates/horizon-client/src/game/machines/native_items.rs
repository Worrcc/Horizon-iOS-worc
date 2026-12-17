//! Items in a block's container for native server mods (docs/native-mods.md,
//! API 48): read them through a side, take them and move them, by the rules
//! hoppers follow. They act where the world is simulated, never on a client's
//! copy, and only on the level in place, which those that read or take name by
//! its `dimension` (`minecraft:overworld`), as `native_set_block` does.
use super::{Game, Kind, View};
use horizon_client::items::ItemStack;
use horizon_core::geometry::Direction;

/// A slot of a container as a side reaches it (`native_container_slots`).
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NativeContainerSlot {
    /// Its number, for `native_extract_item`.
    pub(crate) slot: usize,
    pub(crate) stack: Option<ItemStack>,
    /// Whether its stack can be taken through this side: not a furnace's fuel
    /// through its bottom, unless it's a bucket, nor a brewing stand's reagent
    /// unless it's a glass bottle, nor a mod's slot outside its `outputs`.
    pub(crate) can_take: bool,
}

/// Whether a mod can take items from this container (`native_item_source`).
fn takes_from(view: &View) -> bool {
    !matches!(view.kind, Kind::Composter(_)) && view.len() > 0
}

// Native mods use these; nothing in Horizon does.
#[allow(dead_code)]
impl Game<'_> {
    /// The level in place (`minecraft:overworld`), for a hook that isn't told
    /// which it runs in. API 48.
    pub(in crate::game) fn native_dimension(&self) -> &'static str {
        self.dim.id()
    }
    /// Whether this game simulates a world, as `native_set_block` asks
    /// (the fluid helpers ask it too).
    pub(super) fn native_simulates(&self) -> bool {
        self.serving.is_some() || self.options.dedicated.is_some()
    }
    /// The container at `pos` in the level in place, `dimension`, if this
    /// level simulates and holds items there. A composter's bone meal is for
    /// hoppers: it empties the block, and a refused move would lose it.
    fn native_item_source(&self, dimension: &str, pos: [i32; 3]) -> Option<View> {
        if !self.native_simulates() || dimension != self.dim.id() {
            return None;
        }
        let view = self.containers().view((pos[0], pos[1], pos[2]), false)?;
        takes_from(&view).then_some(view)
    }
    /// One item into `view` through `face`, trying `slots`, without
    /// `setChanged`: the caller tells the container once it's done. The item,
    /// when nothing took it.
    fn add_one_quietly(
        &mut self,
        view: &View,
        slots: &[usize],
        one: ItemStack,
        face: Direction,
    ) -> Option<ItemStack> {
        if let Kind::Composter(_) = view.kind {
            let (x, y, z) = view.parts[0].0;
            return self.composter_container_insert([x, y, z], one, face == Direction::Up);
        }
        let mut rest = Some(one);
        for &slot in slots {
            let Some(one) = rest.take() else { break };
            rest = self.move_in_item(None, view, one, slot, Some(face)).0;
        }
        rest
    }
    /// API 61: stage only bounded inventory parts; publish notifications
    /// after every leg succeeds. Composters have non-inventory side effects.
    #[cfg(feature = "mods")]
    pub(in crate::game) fn move_item_group(
        &mut self,
        legs: &[horizon_mods::ItemTransfer],
    ) -> Result<(), String> {
        use std::collections::BTreeMap;
        let mut before = BTreeMap::new();
        let mut hoppers = BTreeMap::new();
        for leg in legs {
            for pos in [leg.from, leg.to] {
                let view = self
                    .native_item_source(&leg.dimension, [pos.x, pos.y, pos.z])
                    .ok_or("group endpoint is not a loaded inventory")?;
                for (pos, _) in view.parts {
                    if let std::collections::btree_map::Entry::Vacant(e) = before.entry(pos) {
                        e.insert(
                            self.world
                                .block_entities
                                .get(&pos)
                                .ok_or("group inventory missing")?
                                .clone(),
                        );
                        hoppers.insert(pos, self.hoppers.get(&pos).copied());
                    }
                }
            }
        }
        let success = legs.iter().all(|p| {
            let (Some(&from_face), Some(&to_face)) = (
                Direction::ALL.get(p.from_face as usize),
                Direction::ALL.get(p.to_face as usize),
            ) else {
                return false;
            };
            self.move_items_quiet(
                &p.dimension,
                [p.from.x, p.from.y, p.from.z],
                from_face,
                [p.to.x, p.to.y, p.to.z],
                to_face,
                p.item.as_deref(),
                p.amount,
                false,
            ) > 0
        });
        if !success {
            for (pos, entity) in before {
                self.world.block_entities.insert(pos, entity);
            }
            for (pos, state) in hoppers {
                if let Some(state) = state {
                    self.hoppers.insert(pos, state);
                } else {
                    self.hoppers.remove(&pos);
                }
            }
            return Err("empty transfer leg; group rolled back".into());
        }
        for pos in before.keys() {
            self.container_changed(*pos);
        }
        Ok(())
    }

    /// `native_insert_item`: `tryMoveInItem` puts all it's given in an empty
    /// slot, and a hopper gives it one item, so a bigger stack goes in one by
    /// one or it would pass the slot's limit. The rest.
    pub(in crate::game) fn insert_stack_through(
        &mut self,
        pos: [i32; 3],
        face: Direction,
        stack: ItemStack,
    ) -> Option<ItemStack> {
        if !self.native_simulates() {
            return Some(stack);
        }
        let Some(view) = self.containers().view((pos[0], pos[1], pos[2]), false) else {
            return Some(stack);
        };
        let slots = view.slots_to_add(Some(face));
        let mut left = stack.count;
        while left > 0 {
            let one = ItemStack {
                count: 1,
                ..stack.clone()
            };
            if self.add_one_quietly(&view, &slots, one, face).is_some() {
                break;
            }
            left -= 1;
            // A composter's `InputContainer` holds one item.
            if matches!(view.kind, Kind::Composter(_)) {
                break;
            }
        }
        if left < stack.count {
            self.view_changed(&view);
        }
        (left > 0).then_some(ItemStack {
            count: left,
            ..stack
        })
    }
    /// The slots of the container at `pos` that its side `face` reaches, with
    /// their stacks. None where no container is: another dimension, a chunk
    /// that isn't loaded, a block without slots, a composter, or the mod block
    /// entity ticking now (it's out of the world, and has its items in hand).
    /// A double chest's slots are both halves'. API 48.
    pub(in crate::game) fn native_container_slots(
        &self,
        dimension: &str,
        pos: [i32; 3],
        face: Direction,
    ) -> Option<Vec<NativeContainerSlot>> {
        let view = self.native_item_source(dimension, pos)?;
        let c = self.containers();
        Some(
            view.slots_for_face(Some(face))
                .into_iter()
                .map(|slot| {
                    let stack = c.get(&view, slot);
                    NativeContainerSlot {
                        slot,
                        stack: stack.cloned(),
                        can_take: stack.is_some_and(|s| c.can_take(&view, slot, s, face)),
                    }
                })
                .collect(),
        )
    }
    /// Takes up to `count` items out of slot `slot` of the container at `pos`,
    /// through its side `face`; they're the mod's to place then, as a hopper's
    /// are: to hand them on without losing any, use `native_move_items`. None
    /// when nothing can be taken: see `native_container_slots`. API 48.
    pub(in crate::game) fn native_extract_item(
        &mut self,
        dimension: &str,
        pos: [i32; 3],
        face: Direction,
        slot: usize,
        count: u32,
    ) -> Option<ItemStack> {
        let view = self.native_item_source(dimension, pos)?;
        if count == 0 || !view.slots_for_face(Some(face)).contains(&slot) {
            return None;
        }
        let c = self.containers();
        if !c.can_take(&view, slot, c.get(&view, slot)?, face) {
            return None;
        }
        let target = self.slot_mut_at(&view, slot)?;
        let current = target.as_mut()?;
        let taken = count.min(current.count);
        let out = ItemStack {
            count: taken,
            ..current.clone()
        };
        current.count -= taken;
        if current.count == 0 {
            *target = None;
        }
        self.view_changed(&view);
        Some(out)
    }
    /// Moves up to `max` items from the container at `from`, through its side
    /// `from_face`, into the one at `to`, through its side `to_face`, one by
    /// one as a hopper does: an item the target refuses stays in its slot, so
    /// none is lost. `item` (`minecraft:coal`) takes only that item. How many
    /// moved: 0 where `native_container_slots` is none at `from`, where no
    /// container is at `to`, and within one container. A composter takes one
    /// a call. API 48.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::game) fn native_move_items(
        &mut self,
        dimension: &str,
        from: [i32; 3],
        from_face: Direction,
        to: [i32; 3],
        to_face: Direction,
        item: Option<&str>,
        max: u32,
    ) -> u32 {
        self.move_items_quiet(dimension, from, from_face, to, to_face, item, max, true)
    }

    #[allow(clippy::too_many_arguments)]
    fn move_items_quiet(
        &mut self,
        dimension: &str,
        from: [i32; 3],
        from_face: Direction,
        to: [i32; 3],
        to_face: Direction,
        item: Option<&str>,
        max: u32,
        notify: bool,
    ) -> u32 {
        let Some(source) = self.native_item_source(dimension, from) else {
            return 0;
        };
        let Some(target) = self.containers().view((to[0], to[1], to[2]), false) else {
            return 0;
        };
        // A double chest's halves are one container.
        if source.parts.iter().any(|p| target.parts.contains(p)) {
            return 0;
        }
        let max = if matches!(target.kind, Kind::Composter(_)) {
            max.min(1)
        } else {
            max
        };
        let into = target.slots_to_add(Some(to_face));
        let mut moved = 0;
        for slot in source.slots_for_face(Some(from_face)) {
            while moved < max {
                let c = self.containers();
                let Some(stack) = c.get(&source, slot) else {
                    break;
                };
                if item.is_some_and(|i| i != &*stack.item)
                    || !c.can_take(&source, slot, stack, from_face)
                {
                    break;
                }
                let Some(one) = self.take_one(&source, slot) else {
                    break;
                };
                if let Some(rest) = self.add_one_quietly(&target, &into, one, to_face) {
                    self.put_back(&source, slot, rest);
                    break;
                }
                moved += 1;
            }
        }
        if moved > 0 && notify {
            self.view_changed(&source);
            self.view_changed(&target);
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::containers::ModContainer;
    use std::sync::Arc;

    fn view(kind: Kind, slots: usize) -> View {
        View {
            parts: vec![((0, 0, 0), slots)],
            kind,
            container: (kind == Kind::Mod).then(|| {
                Arc::new(ModContainer {
                    slots,
                    ..Default::default()
                })
            }),
        }
    }

    #[test]
    #[cfg(feature = "mods")]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn api61_live_group_rolls_back_a_failed_second_leg_and_commits_success() {
        use crate::game::{Audio, Options, Progress, Settings, load_resources};
        use horizon_client::{chunk::Chunk, containers::BlockEntity};
        use horizon_mods::{BlockChangePos, ItemTransfer};
        let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
        let settings = Settings::default();
        let loaded = load_resources(
            root.clone(),
            None,
            &root,
            &settings,
            std::time::Instant::now(),
            false,
            true,
            &Progress::new(),
            &mut |_, _| unreachable!(),
        )
        .unwrap();
        let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
        options.resources = root.clone();
        options.execution_role = crate::game::execution_role::ExecutionRole::DedicatedServer;
        options.dedicated = Some(Vec::new());
        let scratch = std::env::temp_dir().join(format!(
            "horizon-group61-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&scratch).unwrap();
        options.game_dir = Some(scratch.clone());
        let mut game = Game::new(
            &loaded.resources,
            loaded.pack,
            loaded.gui.unwrap(),
            options,
            settings,
            Audio::silent(&root),
            None,
        )
        .unwrap();
        game.build_registries();
        let chest = game
            .pack
            .assets
            .registry
            .default_state("minecraft:chest")
            .unwrap();
        let mut chunk = Chunk::empty(0, 0);
        for x in [0, 2, 4] {
            chunk.set(x, 64, 0, chest.0);
            let mut slots = vec![None; 27];
            if x == 0 {
                slots[0] = Some(ItemStack::new("minecraft:stick", 4));
            }
            game.world
                .block_entities
                .insert((x, 64, 0), BlockEntity::Chest(slots));
        }
        game.world.chunks.insert((0, 0), Arc::new(chunk));
        let at = |x| BlockChangePos { x, y: 64, z: 0 };
        let leg = |to, amount| ItemTransfer {
            mod_id: "one".into(),
            dimension: game.dim.id().into(),
            from: at(0),
            from_face: 1,
            to: at(to),
            to_face: 0,
            item: None,
            amount,
        };
        let failed = [leg(2, 4), leg(4, 4)];
        assert!(game.move_item_group(&failed).is_err());
        let counts = |game: &Game<'_>| {
            [0, 2, 4].map(|x| {
                game.world.block_entities[&(x, 64, 0)]
                    .slots()
                    .iter()
                    .flatten()
                    .map(|s| s.count)
                    .sum::<u32>()
            })
        };
        assert_eq!(counts(&game), [4, 0, 0]);
        let success = failed.map(|p| ItemTransfer { amount: 2, ..p });
        game.move_item_group(&success).unwrap();
        assert_eq!(counts(&game), [0, 2, 2]);
        drop(game);
        std::fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn a_composter_and_a_block_without_slots_give_nothing() {
        assert!(takes_from(&view(Kind::Generic, 27)));
        assert!(takes_from(&view(Kind::Mod, 3)));
        assert!(!takes_from(&view(Kind::Generic, 0)));
        assert!(!takes_from(&view(Kind::Composter(8), 1)));
    }

    #[test]
    fn a_face_only_narrows_the_slots_of_a_worldly_container() {
        assert_eq!(
            view(Kind::Furnace, 3).slots_to_add(Some(Direction::Up)),
            [0]
        );
        assert_eq!(
            view(Kind::Generic, 2).slots_to_add(Some(Direction::Up)),
            [0, 1]
        );
        assert_eq!(
            view(Kind::Shulker, 2).slots_to_add(Some(Direction::Up)),
            [0, 1]
        );
        assert_eq!(view(Kind::Furnace, 3).slots_to_add(None), [0, 1, 2]);
    }
}
