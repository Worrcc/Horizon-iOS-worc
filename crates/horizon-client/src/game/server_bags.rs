//! API 125: the engine side of `server-bags`. Work waits until the guests'
//! turn, when nobody's state is borrowed, and is checked again there.
use super::{Game, lan::LanHost, server_mods::run::uuid_string};
use horizon_client::{
    bag::{self, Place},
    containers::BlockEntity,
    items::ItemStack,
    lan::{
        guest::Guest,
        menu::{bag_at, bag_at_mut},
        playerdata::uuid_ints,
    },
    text::Text,
};
use horizon_mods::{BagAction, BagFilter, BagOp, BagPlace, BagStack, CarriedBag, Snapshot};
use std::collections::HashSet;

/// Work waiting for players whose level has not had its turn.
const MAX_WAITING: usize = 4096;

fn place(at: BagPlace, g: &Guest) -> Place {
    match at {
        BagPlace::MainHand => Place::Inventory(g.selected),
        BagPlace::OffHand => Place::Offhand,
        BagPlace::Inventory(n) => Place::Inventory(n),
        BagPlace::Worn => Place::Worn,
        BagPlace::Block(p) => Place::Block(p),
    }
}

fn plain(item: &str, count: u32) -> ItemStack {
    ItemStack {
        item: item.into(),
        count,
        damage: 0,
        extra: None,
    }
}
fn is_plain(s: &ItemStack) -> bool {
    s.damage == 0 && s.extra.is_none()
}

impl Game<'_> {
    pub(super) fn bags_snapshot(&self, snapshot: &mut Snapshot, host: Option<&LanHost>) {
        let mods = self.mods.mods.bag_mods();
        if mods.is_empty() {
            return;
        }
        let items = self.res.items();
        let describe = |at: BagPlace, held: bool, bag: &ItemStack| {
            let (slots, _) = items.get(&bag.item)?.bag?;
            Some(CarriedBag {
                place: at,
                held,
                item: bag.item.to_string(),
                multiplier: bag::multiplier(items, bag),
                slots: slots as u32,
                upgrades: bag::upgrades(bag)
                    .map(|(n, s)| {
                        let data = (mods.iter())
                            .filter_map(|id| Some((id.clone(), s.mod_data(id).ok()??)))
                            .collect();
                        (n as u32, s.item.to_string(), data)
                    })
                    .collect(),
                stacks: (bag::storage(items, bag).into_iter().enumerate())
                    .filter_map(|(n, s)| {
                        let s = s?;
                        Some(BagStack {
                            slot: n as u32,
                            item: s.item.to_string(),
                            count: s.count,
                            plain: is_plain(s),
                        })
                    })
                    .collect(),
            })
        };
        let carried = |inventory: &[Option<ItemStack>],
                       offhand: Option<&ItemStack>,
                       worn: Option<&ItemStack>,
                       selected: usize| {
            (inventory.iter().take(36).enumerate())
                .map(|(n, s)| (BagPlace::Inventory(n), s.as_ref()))
                .chain([(BagPlace::OffHand, offhand), (BagPlace::Worn, worn)])
                .filter_map(|(at, s)| describe(at, at == BagPlace::Inventory(selected), s?))
                .collect::<Vec<_>>()
        };
        // In a player's own hook their things are in the game, not on the guest.
        let acting = self.lan_acting_uuid;
        let own = acting.map(|uuid| {
            let (offhand, worn) = (self.offhand.as_ref(), self.armor[1].as_ref());
            (uuid_string(uuid), carried(&self.inventory, offhand, worn, self.selected))
        });
        snapshot.bags = (host.iter().flat_map(|h| &h.hub.guests))
            .filter(|g| g.placed && Some(g.uuid) != acting)
            .map(|g| {
                let (offhand, worn) = (g.offhand.as_ref(), g.armor[1].as_ref());
                (uuid_string(g.uuid), carried(&g.inventory, offhand, worn, g.selected))
            })
            .chain(own)
            .collect();
    }

    pub(super) fn queue_bag_op(&mut self, op: BagOp) {
        if self.mods.bag_ops.len() < MAX_WAITING {
            self.mods.bag_ops.push(op);
        }
    }

    /// Carries out the work for the players of the level in place.
    pub(super) fn run_bag_ops(&mut self, host: &mut LanHost) {
        for op in std::mem::take(&mut self.mods.bag_ops) {
            let Some(gi) = (host.hub.guests.iter())
                .position(|g| g.placed && !g.dead && uuid_string(g.uuid) == op.player)
            else {
                continue;
            };
            if !host.hub.here(&host.hub.guests[gi]) {
                self.queue_bag_op(op);
                continue;
            }
            let g = &host.hub.guests[gi];
            let at = place(op.place, g);
            let reach = |p: (i32, i32, i32)| g.within_block_range([p.0, p.1, p.2], 4.0);
            let near = match (at, &op.action) {
                (_, BagAction::MoveBlock { pos, .. }) if !reach(*pos) => false,
                (Place::Block(p), _) => reach(p),
                _ => true,
            };
            if near
                && !g.spectator()
                && bag_at(at, &self.world, g)
                    .is_some_and(|b| b.count == 1 && bag::is_bag(self.res.items(), b))
            {
                self.run_bag_op(host, gi, at, op.action);
            }
        }
    }

    /// Changes a copy of the bag and keeps it when `f` says so.
    fn edit_bag(
        &mut self,
        host: &mut LanHost,
        gi: usize,
        at: Place,
        f: impl FnOnce(&horizon_client::items::Items, &mut ItemStack, &mut Guest) -> bool,
    ) -> bool {
        let guest = &mut host.hub.guests[gi];
        let Some(mut bag) = bag_at(at, &self.world, guest).cloned() else {
            return false;
        };
        let kept = f(self.res.items(), &mut bag, guest);
        if kept
            && let Some(real) = bag_at_mut(at, &mut self.world, guest)
        {
            *real = bag;
            if let Place::Block(key) = at {
                self.container_changed(key);
            }
        }
        kept
    }

    fn run_bag_op(&mut self, host: &mut LanHost, gi: usize, at: Place, action: BagAction) {
        match action {
            BagAction::Open { title } => {
                let conn = host.hub.guests[gi].conn;
                // ServerPlayer.openMenu closes the menu that was open.
                self.guest_close_all(host, conn);
                let title =
                    horizon_client::lan::data::component_nbt(&Text::tr(&title, &[]).component());
                (host.hub).open_bag(conn, at, title, &self.world, self.res.items());
            }
            BagAction::Collect {
                radius,
                accept,
                destroy,
            } => self.bag_collect(host, gi, at, radius, &accept, &destroy),
            BagAction::Exchange { take, give } => {
                self.edit_bag(host, gi, at, |items, bag, _| {
                    let taken = take.iter().all(|(item, count)| {
                        let mut left = *count;
                        while left > 0 {
                            let slot = bag::storage(items, bag).iter().position(|s| {
                                s.is_some_and(|s| *s.item == **item && is_plain(s))
                            });
                            match slot.and_then(|n| bag::take(items, bag, n, left)) {
                                Some(s) => left -= s.count,
                                None => return false,
                            }
                        }
                        true
                    });
                    taken
                        && give.iter().all(|(item, count)| {
                            let mut stack = plain(item, *count);
                            items.get(item).is_some()
                                && bag::insert(items, bag, &mut stack) == *count
                        })
                });
            }
            BagAction::Take { slot, accept, max } => {
                if at == Place::Inventory(slot) {
                    return;
                }
                self.edit_bag(host, gi, at, |items, bag, guest| {
                    let Some(cell) = guest.inventory.get_mut(slot) else {
                        return false;
                    };
                    let mut left = max;
                    for n in 0..bag::storage(items, bag).len() {
                        let stored = bag::storage(items, bag)[n].cloned();
                        let Some(s) = stored.filter(|s| accept.accepts(&s.item)) else {
                            continue;
                        };
                        let have = match cell {
                            None => 0,
                            Some(c) if c.same_item_same_components(&s) => c.count,
                            Some(_) => continue,
                        };
                        let room = bag::slot_max(items, 1, &s).saturating_sub(have);
                        if let Some(taken) = bag::take(items, bag, n, left.min(room)) {
                            left -= taken.count;
                            *cell = Some(ItemStack {
                                count: have + taken.count,
                                ..taken
                            });
                        }
                    }
                    left < max
                });
            }
            BagAction::Store { slot, max } => {
                if at == Place::Inventory(slot) {
                    return;
                }
                self.edit_bag(host, gi, at, |items, bag, guest| {
                    let Some(cell) = guest.inventory.get_mut(slot) else {
                        return false;
                    };
                    let Some(stack) = cell.as_mut() else {
                        return false;
                    };
                    let mut moving = ItemStack {
                        count: max.min(stack.count),
                        ..stack.clone()
                    };
                    let moved = bag::insert(items, bag, &mut moving);
                    stack.count -= moved;
                    if stack.count == 0 {
                        *cell = None;
                    }
                    moved > 0
                });
            }
            BagAction::MoveBlock {
                pos,
                into_bag,
                accept,
            } => self.bag_move_block(host, gi, at, pos, into_bag, &accept),
            BagAction::Eat { slot } => self.bag_eat(host, gi, at, slot),
        }
    }

    fn bag_collect(
        &mut self,
        host: &mut LanHost,
        gi: usize,
        at: Place,
        radius: f64,
        accept: &BagFilter,
        destroy: &HashSet<String>,
    ) {
        let g = &host.hub.guests[gi];
        let (conn, id, from) = (g.conn, g.entity_id, g.position);
        let uuid = uuid_ints(g.uuid);
        let near: Vec<u32> = (self.dropped.iter())
            .filter(|d| {
                let p = d.position;
                d.pickup_delay == 0
                    && d.target.is_none_or(|t| t == uuid)
                    && accept.accepts(&d.stack.item)
                    && (p.x - from[0]).abs() <= radius
                    && (p.y - from[1]).abs() <= radius
                    && (p.z - from[2]).abs() <= radius
            })
            .map(|d| d.id)
            .collect();
        for item in near {
            let Some(stack) = (self.dropped.iter())
                .find(|d| d.id == item)
                .map(|d| d.stack.clone())
            else {
                continue;
            };
            // What cannot go in is not asked about: the pickup hooks hear real pickups.
            let void = destroy.contains(&*stack.item);
            let fits = (bag_at(at, &self.world, &host.hub.guests[gi]).cloned()).is_some_and(
                |mut bag| bag::insert(self.res.items(), &mut bag, &mut stack.clone()) > 0,
            );
            if !fits && !void {
                continue;
            }
            if self.as_guest(host, conn, |g| g.native_pickup_refused(&stack)) == Some(true) {
                continue;
            }
            // The hook can remove or change any item entity.
            let Some(i) = self.dropped.iter().position(|d| d.id == item) else {
                continue;
            };
            let mut stack = self.dropped[i].stack.clone();
            let before = stack.count;
            self.edit_bag(host, gi, at, |items, bag, _| {
                bag::insert(items, bag, &mut stack) > 0
            });
            if void {
                stack.count = 0;
            }
            let moved = before - stack.count;
            if stack.count == 0 {
                self.remove_dropped(i);
            } else {
                self.dropped[i].stack = stack;
            }
            if moved > 0 {
                (host.hub).take_item(item as i32, id, moved as i32, from);
            }
        }
    }

    fn bag_move_block(
        &mut self,
        host: &mut LanHost,
        gi: usize,
        at: Place,
        pos: (i32, i32, i32),
        into_bag: bool,
        accept: &BagFilter,
    ) {
        let hand = host.hub.guests[gi].inventory.get(host.hub.guests[gi].selected);
        let hand = hand.cloned().flatten();
        if at == Place::Block(pos)
            || self.container_locked_for(pos, false, hand.as_ref())
            || !(self.world.block_entities.get(&pos))
                .is_some_and(super::server_mod_storage::transferable)
        {
            return;
        }
        let Some(mut cells) =
            (self.world.block_entities.get(&pos)).map(|e: &BlockEntity| e.slots().to_vec())
        else {
            return;
        };
        let moved = self.edit_bag(host, gi, at, |items, bag, _| {
            let mut moved = 0;
            if into_bag {
                for cell in &mut cells {
                    if let Some(s) = cell.as_mut().filter(|s| accept.accepts(&s.item)) {
                        moved += bag::insert(items, bag, s);
                    }
                    if cell.as_ref().is_some_and(|s| s.count == 0) {
                        *cell = None;
                    }
                }
                return moved > 0;
            }
            for n in 0..bag::storage(items, bag).len() {
                for merge in [true, false] {
                    for cell in &mut cells {
                        let stored = bag::storage(items, bag)[n].cloned();
                        let Some(s) = stored.filter(|s| accept.accepts(&s.item)) else {
                            break;
                        };
                        let have = match cell {
                            None if !merge => 0,
                            Some(c) if merge && c.same_item_same_components(&s) => c.count,
                            _ => continue,
                        };
                        let room = bag::slot_max(items, 1, &s).saturating_sub(have);
                        if let Some(taken) = bag::take(items, bag, n, room) {
                            moved += taken.count;
                            *cell = Some(ItemStack {
                                count: have + taken.count,
                                ..taken
                            });
                        }
                    }
                }
            }
            moved > 0
        });
        if moved {
            if let Some(e) = self.world.block_entities.get_mut(&pos) {
                e.slots_mut().clone_from_slice(&cells);
            }
            self.storage_changed(&horizon_mods::StorageLocation::Container {
                dimension: self.dim.id().into(),
                pos,
            });
        }
    }

    fn bag_eat(&mut self, host: &mut LanHost, gi: usize, at: Place, slot: usize) {
        let mut food = None;
        self.edit_bag(host, gi, at, |items, bag, _| {
            food = bag::take(items, bag, slot, 1);
            food.is_some()
        });
        let Some(food) = food else {
            return;
        };
        let conn = host.hub.guests[gi].conn;
        let mut left = Some(food.clone());
        self.as_guest(host, conn, |g| {
            let info = g.res.items().get(&food.item).cloned();
            if let Some(info) = info
                && let Some(consumable) = info.consumable.clone()
                && let Some((_, _)) = info.food
                && g.can_eat(&food, info.can_always_eat)
            {
                // Eaten from the hand as always, then the hand gets its own back.
                let held = std::mem::replace(g.held_mut(), Some(food.clone()));
                g.finish_consuming(&info, &consumable, &food);
                left = std::mem::replace(g.held_mut(), held);
            }
        });
        if let Some(mut left) = left.filter(|s| s.count > 0) {
            self.edit_bag(host, gi, at, |items, bag, _| {
                bag::insert(items, bag, &mut left) > 0
            });
            if left.count > 0
                && let Some(rest) = self.as_guest(host, conn, |g| g.give(left)).flatten()
            {
                self.drop_guest_items(host, gi, vec![rest]);
            }
        }
    }
}

#[cfg(test)]
#[path = "server_bags_tests.rs"]
mod tests;
