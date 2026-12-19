//! Server mod inventory calls: lend real stacks, restore them, then sync changed guests.
use super::{Game, lan::LanHost, server_mods::run::uuid_string};
use horizon_client::{
    items::ItemStack,
    mod_players::{Inventories, Inventory},
};
use std::{collections::HashMap, sync::Arc};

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
        self.mods.mods.lend_inventories(Box::new(Inventories {
            items,
            item_tags,
            players,
        }));
    }
    pub(super) fn return_mod_inventories(&mut self, host: Option<&mut LanHost>) {
        let Some(loan) = self.mods.mods.take_inventories() else {
            return;
        };
        let loan: Box<dyn std::any::Any> = loan;
        let Ok(mut loan) = loan.downcast::<Inventories>() else {
            return;
        };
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
    /// API 85: keep the local player's extra-slot UI and each LAN guest's
    /// client sync up to date with the running `wearables` mods.
    pub(super) fn sync_mod_wearables(&mut self) {
        self.refresh_local_wearables_ui();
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

    /// API 85: draw the synced extra slots beside the vanilla inventory panel.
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

    /// API 85: the local host's extra-slot UI click: take a worn stack to the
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
