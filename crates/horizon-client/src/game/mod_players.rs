//! Server mod inventory calls: lend real stacks, restore them, then sync changed guests.
use super::{Game, lan::LanHost, server_mods::run::uuid_string};
use horizon_client::{
    items::ItemStack,
    mod_players::{Inventories, Inventory},
};
use horizon_mods::{
    EquipmentSlots, ItemFilter, MachineStack, PlayerInventories,
};
use std::{any::Any, collections::HashMap, sync::Arc};

/// One lent [`Inventories`] with a checkpoint of the players' mutable state,
/// so a call that traps can be rolled back before the loan is returned.
pub(super) struct RollbackInventories(Inventories);

struct SavedInventory {
    main: Vec<Option<ItemStack>>,
    armor: [Option<ItemStack>; 4],
    offhand: Option<ItemStack>,
    selected: usize,
    creative: bool,
    changed: bool,
    drops: Vec<ItemStack>,
}
struct InventorySnapshot {
    players: HashMap<String, SavedInventory>,
}
impl PlayerInventories for RollbackInventories {
    fn equipment(&self, player: &str) -> Option<EquipmentSlots> {
        PlayerInventories::equipment(&self.0, player)
    }
    fn take_item(&mut self, player: &str, item: &str, count: u32) -> Result<u32, String> {
        PlayerInventories::take_item(&mut self.0, player, item, count)
    }
    fn clear_items(
        &mut self,
        player: &str,
        filter: &ItemFilter,
        mod_id: &str,
        max: u32,
    ) -> Result<u32, String> {
        PlayerInventories::clear_items(&mut self.0, player, filter, mod_id, max)
    }
    fn give_item(&mut self, player: &str, item: &str, count: u32) -> Result<(), String> {
        PlayerInventories::give_item(&mut self.0, player, item, count)
    }
    fn give_item_with_data(
        &mut self,
        player: &str,
        item: &str,
        count: u32,
        mod_id: &str,
        data: Option<&str>,
    ) -> Result<(), String> {
        PlayerInventories::give_item_with_data(&mut self.0, player, item, count, mod_id, data)
    }
    fn give_item_with_components(
        &mut self,
        player: &str,
        stack: MachineStack,
    ) -> Result<(), String> {
        PlayerInventories::give_item_with_components(&mut self.0, player, stack)
    }
    fn wearable_item_allowed(&self, item: &str, tags: &[String]) -> Result<bool, String> {
        PlayerInventories::wearable_item_allowed(&self.0, item, tags)
    }
    fn take_wearable_stack(
        &mut self,
        player: &str,
        item: &str,
        count: u32,
    ) -> Result<Option<MachineStack>, String> {
        PlayerInventories::take_wearable_stack(&mut self.0, player, item, count)
    }
    fn give_wearable_stack(
        &mut self,
        player: &str,
        stack: MachineStack,
    ) -> Result<(), String> {
        PlayerInventories::give_wearable_stack(&mut self.0, player, stack)
    }
    fn snapshot(&self) -> Option<Box<dyn Any + Send>> {
        let players = self
            .0
            .players
            .iter()
            .map(|(id, inv)| {
                (
                    id.clone(),
                    SavedInventory {
                        main: inv.main.clone(),
                        armor: inv.armor.clone(),
                        offhand: inv.offhand.clone(),
                        selected: inv.selected,
                        creative: inv.creative,
                        changed: inv.changed,
                        drops: inv.drops.clone(),
                    },
                )
            })
            .collect();
        Some(Box::new(InventorySnapshot { players }))
    }
    fn restore(&mut self, snapshot: Box<dyn Any + Send>) {
        let Ok(snapshot) = snapshot.downcast::<InventorySnapshot>() else {
            return;
        };
        let snapshot = *snapshot;
        self.0
            .players
            .retain(|id, _| snapshot.players.contains_key(id));
        for (id, saved) in snapshot.players {
            if let Some(inv) = self.0.players.get_mut(&id) {
                inv.main = saved.main;
                inv.armor = saved.armor;
                inv.offhand = saved.offhand;
                inv.selected = saved.selected;
                inv.creative = saved.creative;
                inv.changed = saved.changed;
                inv.drops = saved.drops;
            }
        }
    }
}

pub(super) struct ItemDrop {
    dimension: String,
    at: [f64; 3],
    stack: ItemStack,
}
impl Game<'_> {
    pub(super) fn lend_mod_inventories(&mut self, host: Option<&mut LanHost>) {
        if !self.mods.mods.wants_players() && !self.mods.mods.wants_wearables() {
            return;
        }
        let items = self
            .mods
            .item_limits
            .get_or_insert_with(|| {
                Arc::new(
                    self.res
                        .items()
                        .items
                        .iter()
                        .map(|(id, info)| (id.to_string(), info.max_stack))
                        .collect(),
                )
            })
            .clone();
        let item_tags = self
            .mods
            .item_tags
            .get_or_insert_with(|| Arc::new(self.res.items().item_tags.clone()))
            .clone();
        let mut players = HashMap::new();
        if self.options.execution_role.is_client() && self.remote.is_none() && self.player.is_some()
        {
            players.insert(
                self.player_uuid_string(),
                Inventory {
                    main: std::mem::take(&mut self.inventory),
                    armor: std::mem::take(&mut self.armor),
                    offhand: self.offhand.take(),
                    selected: self.selected,
                    creative: self.creative,
                    ..Inventory::default()
                },
            );
        }
        if let Some(host) = host.or(self.lan.as_mut()) {
            for g in host.hub.guests.iter_mut().filter(|g| g.placed) {
                let creative = g.creative();
                players.insert(
                    uuid_string(g.uuid),
                    Inventory {
                        main: std::mem::take(&mut g.inventory),
                        armor: std::mem::take(&mut g.armor),
                        offhand: g.offhand.take(),
                        selected: g.selected,
                        creative,
                        ..Inventory::default()
                    },
                );
            }
        }
        self.mods
            .mods
            .lend_inventories(Box::new(RollbackInventories(Inventories {
                items,
                item_tags,
                players,
            })));
    }
    pub(super) fn return_mod_inventories(&mut self, host: Option<&mut LanHost>) {
        let Some(loan) = self.mods.mods.take_inventories() else {
            return;
        };
        let loan: Box<dyn std::any::Any> = loan;
        let Ok(loan) = loan.downcast::<RollbackInventories>() else {
            return;
        };
        let mut loan = loan.0;
        if self.options.execution_role.is_client()
            && self.remote.is_none()
            && self.player.is_some()
            && let Some(mut inv) = loan.players.remove(&self.player_uuid_string())
        {
            self.inventory = inv.main;
            self.armor = inv.armor;
            self.offhand = inv.offhand;
            let p = self.player.as_ref().unwrap().position;
            self.mods
                .item_drops
                .extend(inv.drops.drain(..).map(|stack| ItemDrop {
                    dimension: self.dim.id().into(),
                    at: [p.x, p.y, p.z],
                    stack,
                }));
        }
        if let Some(host) = host.or(self.lan.as_mut()) {
            for i in 0..host.hub.guests.len() {
                let g = &mut host.hub.guests[i];
                let Some(inv) = loan.players.remove(&uuid_string(g.uuid)) else {
                    continue;
                };
                g.inventory = inv.main;
                g.armor = inv.armor;
                g.offhand = inv.offhand;
                self.mods
                    .item_drops
                    .extend(inv.drops.into_iter().map(|stack| ItemDrop {
                        dimension: g.dimension.clone(),
                        at: g.position,
                        stack,
                    }));
                if inv.changed {
                    host.hub.send_inventory(i);
                }
            }
        }
    }
    pub(super) fn apply_mod_item_drops(&mut self) {
        for drop in std::mem::take(&mut self.mods.item_drops) {
            if drop.dimension == self.dim.id() {
                self.spawn_item(drop.stack, drop.at, [0.0, 0.1, 0.0], 10);
            } else {
                self.mods.item_drops.push(drop);
            }
        }
    }
}

impl Game<'_> {
    /// API 87: keep the local player's extra-slot UI and each LAN guest's
    /// client sync up to date with the running `wearables` mods.
    pub(super) fn sync_mod_wearables(&mut self) {
        self.refresh_local_wearables_ui();
        self.sync_worn_items();
        let guests: Vec<(u32, String)> = self
            .lan
            .as_ref()
            .map(|h| {
                h.hub
                    .guests
                    .iter()
                    .filter(|g| g.reads_attachment_sync())
                    .map(|g| (g.conn, uuid_string(g.uuid)))
                    .collect()
            })
            .unwrap_or_default();
        let mut updates = Vec::new();
        for (conn, id) in guests {
            let Some(sync) = self.mods.mods.wearables_sync_for(&id) else {
                continue;
            };
            let Ok(bytes) = horizon_mods::wearables_sync::encode(&sync) else {
                continue;
            };
            if self.mods.wearables_sent.get(&conn) != Some(&bytes) {
                updates.push((conn, bytes));
            }
        }
        if updates.is_empty() {
            return;
        }
        for (conn, bytes) in updates {
            self.mods.wearables_sent.insert(conn, bytes.clone());
            if let Some(host) = self.lan.as_mut()
                && let Some(g) = host.hub.guests.iter().find(|g| g.conn == conn)
            {
                g.send(
                    &horizon_protocol::packets::play::Clientbound::CustomPayload(
                        horizon_protocol::packets::configuration::CustomPayload {
                            channel: horizon_mods::wearables_sync::CHANNEL.into(),
                            data: bytes,
                        },
                    ),
                );
            }
        }
    }

    /// API 123: what every player wears, for this window's drawing and told
    /// to each guest's client as it changes.
    fn sync_worn_items(&mut self) {
        let mut worn = horizon_mods::wearables_sync::Worn::new();
        if self.mods.mods.wants_wearables() {
            let mut players: Vec<(String, String)> = (self.lan.iter())
                .flat_map(|h| &h.hub.guests)
                .filter(|g| g.placed)
                .map(|g| (uuid_string(g.uuid), g.name.clone()))
                .collect();
            if self.options.execution_role.is_client() && self.player.is_some() {
                players.push((self.player_uuid_string(), self.own_profile_name().to_string()));
            }
            for (id, name) in players {
                let items = (self.mods.mods.wearables_sync_for(&id))
                    .map(|sync| horizon_mods::wearables_sync::worn_items(&sync))
                    .unwrap_or_default();
                if !items.is_empty() {
                    worn.insert(name, items);
                }
            }
        }
        if let Some(host) = &self.lan {
            let sent = &mut self.mods.worn_sent;
            sent.retain(|conn, _| host.hub.guests.iter().any(|g| g.conn == *conn));
            for g in &host.hub.guests {
                if !g.placed || !g.reads_attachment_sync() {
                    continue;
                }
                let told = sent.entry(g.conn).or_default();
                if *told == worn {
                    continue;
                }
                for data in horizon_mods::wearables_sync::worn_changes(told, &worn) {
                    g.send(
                        &horizon_protocol::packets::play::Clientbound::CustomPayload(
                            horizon_protocol::packets::configuration::CustomPayload {
                                channel: horizon_mods::wearables_sync::WORN_CHANNEL.into(),
                                data,
                            },
                        ),
                    );
                }
                told.clone_from(&worn);
            }
        } else {
            self.mods.worn_sent.clear();
        }
        self.mods.worn = worn;
    }

    fn refresh_local_wearables_ui(&mut self) {
        if self.options.execution_role.is_client() && self.remote.is_none() && self.player.is_some()
        {
            let id = self.player_uuid_string();
            if let Some(sync) = self.mods.mods.wearables_sync_for(&id)
                && self.mods.wearables_ui.set(sync).is_ok()
            {
                return;
            }
        }
        self.mods.wearables_ui.clear();
    }

    /// API 87: draw the synced extra slots beside the vanilla inventory panel.
    pub(super) fn draw_wearables_slots(
        &mut self,
        batch: &mut horizon_client::hud::HudBatch,
        ox: f32,
        oy: f32,
    ) {
        let cells = self.mods.wearables_ui.cells(ox, oy);
        if cells.is_empty() {
            return;
        }
        for cell in cells {
            batch.sprite(
                &self.gui.atlas,
                "gui/sprites/container/slot",
                cell.x,
                cell.y,
            );
            if let Some(stack) = cell.stack {
                self.draw_item_model(batch, &stack, cell.x, cell.y);
            }
        }
    }

    /// API 87: the local host's extra-slot UI click: take a worn stack to the
    /// cursor, or put the carried stack into an empty slot through its mod's
    /// tag rules. Remote windows receive server sync only; their clicks are
    /// ignored (the server stays authoritative).
    pub(super) fn click_wearables_extra(
        &mut self,
        batch: &horizon_client::hud::HudBatch,
        _right: bool,
    ) -> bool {
        if self.remote.is_some()
            || self.container.is_some()
            || self.craft_size == 3
            || self.mount_active()
        {
            return false;
        }
        let (ox, oy) = self.inventory_origin(batch);
        let Some(cell) = self
            .mods
            .wearables_ui
            .hit_test(ox, oy, self.cursor.0, self.cursor.1)
        else {
            return false;
        };
        let player = self.player_uuid_string();
        if cell.stack.is_some() {
            if self.carried.is_some() {
                return true;
            }
            match self
                .mods
                .mods
                .wearables_ui_take(&player, &cell.mod_id, cell.kind, cell.index)
            {
                Ok(stack) => {
                    if let Some(item) = horizon_client::mod_wearables::synced_stack_item(&stack) {
                        self.carried = Some(item);
                    }
                }
                Err(e) => log::debug!("Horizon: wearables UI take: {e}"),
            }
            self.refresh_local_wearables_ui();
            return true;
        }
        if let Some(carried) = self.carried.clone() {
            let Some(stack) = horizon_client::mod_wearables::item_synced_stack(&carried) else {
                return true;
            };
            self.lend_mod_inventories(None);
            let result = self.mods.mods.wearables_ui_put(
                &player,
                &cell.mod_id,
                cell.kind,
                cell.index,
                stack,
            );
            self.return_mod_inventories(None);
            match result {
                Ok(()) => self.carried = None,
                Err(e) => log::debug!("Horizon: wearables UI put: {e}"),
            }
            self.refresh_local_wearables_ui();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rollback_inventories_restores_a_trapped_calls_mutations() {
        let mut inventories = RollbackInventories(Inventories {
            items: Arc::new([("minecraft:beef".to_string(), 64)].into()),
            item_tags: Default::default(),
            players: [(
                "alice".to_string(),
                Inventory {
                    main: vec![Some(ItemStack::new("minecraft:beef", 3)), None],
                    selected: 0,
                    ..Default::default()
                },
            )]
            .into(),
        });
        let snapshot = inventories.snapshot().expect("a checkpoint");
        assert_eq!(
            inventories
                .take_item("alice", "minecraft:beef", 2)
                .unwrap(),
            2
        );
        assert_eq!(inventories.0.players["alice"].main[0].as_ref().unwrap().count, 1);
        inventories.restore(snapshot);
        assert_eq!(inventories.0.players["alice"].main[0].as_ref().unwrap().count, 3);
    }
}
