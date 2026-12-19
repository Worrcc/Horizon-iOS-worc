//! API 85: client side of the extra-slot sync protocol and the inventory
//! screen's extra-slot UI model. The server host sends a
//! [`horizon_mods::wearables_sync::WearablesSync`] payload over the
//! `horizon:wearables` channel; the client keeps the latest validated snapshot
//! and lays its slots out beside the vanilla inventory panel.
use crate::items::ItemStack;
use horizon_mods::wearables_sync::{self, SyncedModifier, SyncedStack, WearablesSync};

/// A slot cell positioned on the inventory screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtraSlotCell {
    pub mod_id: String,
    pub name: String,
    pub kind: u32,
    pub index: u32,
    pub stack: Option<ItemStack>,
    pub raw_stack: Option<SyncedStack>,
    pub modifiers: Vec<SyncedModifier>,
    /// Top-left of the 16x16 item box in GUI pixels.
    pub x: f32,
    pub y: f32,
}

/// The client's latest synced extra-slot view.
#[derive(Clone, Debug, Default)]
pub struct WearablesUi {
    sync: Option<WearablesSync>,
}

/// Columns of extra slot kinds placed beside the inventory before wrapping.
pub const PANEL_COLUMNS: usize = 2;
/// Pixel gap between the vanilla inventory panel and the extra-slot panel.
pub const PANEL_GAP: f32 = 8.0;
/// Vanilla inventory panel width.
pub const INVENTORY_WIDTH: f32 = 176.0;
/// One slot cell's stride, matching the inventory slot grid.
pub const SLOT_STRIDE: f32 = 18.0;
/// Hit box padding around a 16x16 slot, as `AbstractContainerScreen.isHovering`.
pub const SLOT_HOVER_PAD: f32 = 1.0;

impl WearablesUi {
    /// Replace the snapshot with one received on the sync channel after
    /// validating it against the protocol contract.
    pub fn apply_payload(&mut self, bytes: &[u8]) -> Result<(), String> {
        let sync = wearables_sync::decode(bytes)?;
        self.sync = Some(sync);
        Ok(())
    }

    /// Replace the snapshot directly (a local server's view).
    pub fn set(&mut self, sync: WearablesSync) -> Result<(), String> {
        wearables_sync::validate(&sync)?;
        self.sync = Some(sync);
        Ok(())
    }

    /// Drop the synced view, e.g. when leaving a world or the mod stops.
    pub fn clear(&mut self) {
        self.sync = None;
    }

    pub fn sync(&self) -> Option<&WearablesSync> {
        self.sync.as_ref()
    }

    /// Lay out the current snapshot's slots beside the inventory panel whose
    /// top-left corner is `(ox, oy)`. Kinds keep their sync order; slots of
    /// one kind stack vertically, and kinds wrap after [`PANEL_COLUMNS`].
    pub fn cells(&self, ox: f32, oy: f32) -> Vec<ExtraSlotCell> {
        let Some(sync) = &self.sync else {
            return Vec::new();
        };
        let mut kinds: Vec<(String, u32, String)> = Vec::new();
        for slot in &sync.slots {
            let key = (slot.mod_id.clone(), slot.kind);
            if !kinds.iter().any(|(m, k, _)| m == &key.0 && *k == key.1) {
                kinds.push((key.0, key.1, slot.name.clone()));
            }
        }
        let mut cells = Vec::new();
        for slot in &sync.slots {
            let Some(col) = kinds
                .iter()
                .position(|(m, k, _)| m == &slot.mod_id && *k == slot.kind)
            else {
                continue;
            };
            let block = col / PANEL_COLUMNS;
            let column = col % PANEL_COLUMNS;
            let kind_rows = sync
                .slots
                .iter()
                .filter(|s| s.mod_id == slot.mod_id && s.kind == slot.kind)
                .map(|s| s.index)
                .max()
                .unwrap_or(0)
                + 1;
            let x = ox + INVENTORY_WIDTH + PANEL_GAP + column as f32 * SLOT_STRIDE;
            let y = oy + 8.0 + (block as f32 * kind_rows as f32 + slot.index as f32) * SLOT_STRIDE;
            cells.push(ExtraSlotCell {
                mod_id: slot.mod_id.clone(),
                name: slot.name.clone(),
                kind: slot.kind,
                index: slot.index,
                stack: slot.stack.as_ref().and_then(synced_stack_item),
                raw_stack: slot.stack.clone(),
                modifiers: slot.modifiers.clone(),
                x,
                y,
            });
        }
        cells.sort_by(|a, b| {
            a.y.partial_cmp(&b.y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
        });
        cells
    }

    /// The cell under `(x, y)` for an inventory screen at `(ox, oy)`.
    pub fn hit_test(&self, ox: f32, oy: f32, x: f32, y: f32) -> Option<ExtraSlotCell> {
        self.cells(ox, oy).into_iter().find(|cell| {
            x >= cell.x - SLOT_HOVER_PAD
                && x < cell.x + 16.0 + SLOT_HOVER_PAD
                && y >= cell.y - SLOT_HOVER_PAD
                && y < cell.y + 16.0 + SLOT_HOVER_PAD
        })
    }
}

/// Decode a synced stack into the client's item form (components included).
/// Invalid stacks draw nothing rather than failing the whole UI.
pub fn synced_stack_item(stack: &SyncedStack) -> Option<ItemStack> {
    let components = match &stack.components {
        Some(bytes) => {
            let (tag, used) = horizon_world::nbt::read_network(bytes, Default::default()).ok()?;
            if used != bytes.len() {
                return None;
            }
            Some(tag)
        }
        None => None,
    };
    let mut entries = vec![
        ("id", horizon_client_core::nbt_value::string(&stack.item)),
        ("count", horizon_world::nbt::Tag::Int(stack.count as i32)),
    ];
    if let Some(tag) = components {
        entries.push(("components", tag));
    }
    horizon_items::item_nbt::item_from_nbt(&horizon_world::nbt::Tag::compound(entries))
        .filter(|item| item.count > 0)
}

/// Encode a carried `ItemStack` for storing in an extra slot through the UI.
pub fn item_synced_stack(stack: &ItemStack) -> Option<SyncedStack> {
    let components = crate::item_data::encode_components(stack).map(|tag| {
        horizon_world::nbt::write_network(
            &tag,
            horizon_world::nbt::Limits {
                max_bytes: 65536,
                ..Default::default()
            },
        )
        .ok()
    });
    let components = match components {
        Some(Some(bytes)) => Some(bytes),
        Some(None) => return None,
        None => None,
    };
    Some(SyncedStack {
        item: stack.item.to_string(),
        count: stack.count,
        components,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_mods::wearables_sync::SyncedSlot;

    fn sync() -> WearablesSync {
        WearablesSync {
            player: "alice".into(),
            slots: vec![
                SyncedSlot {
                    mod_id: "demo".into(),
                    kind: 1,
                    name: "demo:charm".into(),
                    index: 0,
                    stack: Some(SyncedStack {
                        item: "minecraft:diamond_helmet".into(),
                        count: 1,
                        components: None,
                    }),
                    modifiers: vec![SyncedModifier {
                        attribute: "minecraft:armor".into(),
                        amount: 4.0,
                        operation: "add_value".into(),
                    }],
                },
                SyncedSlot {
                    mod_id: "demo".into(),
                    kind: 1,
                    name: "demo:charm".into(),
                    index: 1,
                    stack: None,
                    modifiers: Vec::new(),
                },
                SyncedSlot {
                    mod_id: "other".into(),
                    kind: 7,
                    name: "other:ring".into(),
                    index: 0,
                    stack: None,
                    modifiers: Vec::new(),
                },
            ],
        }
    }

    #[test]
    fn client_sync_payload_lays_out_and_hits_extra_slots() {
        let bytes = wearables_sync::encode(&sync()).unwrap();
        let mut ui = WearablesUi::default();
        assert!(ui.cells(10.0, 20.0).is_empty());
        ui.apply_payload(&bytes).unwrap();
        assert_eq!(ui.sync().unwrap().player, "alice");

        let cells = ui.cells(10.0, 20.0);
        assert_eq!(cells.len(), 3);
        // First kind: slots 0 and 1 stacked vertically to the right of 176px.
        let slot0 = cells
            .iter()
            .find(|c| c.mod_id == "demo" && c.index == 0)
            .unwrap();
        let slot1 = cells
            .iter()
            .find(|c| c.mod_id == "demo" && c.index == 1)
            .unwrap();
        let ring = cells.iter().find(|c| c.mod_id == "other").unwrap();
        assert_eq!((slot0.x, slot0.y), (10.0 + 176.0 + 8.0, 20.0 + 8.0));
        assert_eq!((slot1.x, slot1.y), (slot0.x, slot0.y + 18.0));
        assert_eq!((ring.x, ring.y), (slot0.x + 18.0, slot0.y));
        assert_eq!(
            &*slot0.stack.as_ref().unwrap().item,
            "minecraft:diamond_helmet"
        );
        assert_eq!(slot0.modifiers[0].attribute, "minecraft:armor");
        assert!(slot1.stack.is_none());

        let hit = ui
            .hit_test(10.0, 20.0, slot1.x + 15.0, slot1.y + 15.0)
            .unwrap();
        assert_eq!((hit.mod_id.as_str(), hit.index), ("demo", 1));
        assert!(ui.hit_test(10.0, 20.0, slot1.x - 2.0, slot1.y).is_none());

        // A rejected update leaves the last valid snapshot untouched.
        let before = ui.sync().cloned();
        assert!(ui.apply_payload(b"garbage").is_err());
        assert_eq!(ui.sync().cloned(), before);
        ui.clear();
        assert!(ui.sync().is_none());
        assert!(ui.cells(0.0, 0.0).is_empty());
    }

    #[test]
    fn client_rejects_snapshot_with_attributes_on_empty_slot() {
        let mut bad = sync();
        bad.slots[1].modifiers = vec![SyncedModifier {
            attribute: "minecraft:armor".into(),
            amount: 1.0,
            operation: "add_value".into(),
        }];
        let mut ui = WearablesUi::default();
        assert!(ui.set(bad).is_err());
        assert!(ui.sync().is_none());
    }

    #[test]
    fn synced_stacks_decode_components_for_drawing() {
        use horizon_world::nbt::{Tag, write_network};
        let plain = SyncedStack {
            item: "minecraft:stick".into(),
            count: 3,
            components: None,
        };
        let item = synced_stack_item(&plain).unwrap();
        assert_eq!(&*item.item, "minecraft:stick");
        assert_eq!(item.count, 3);

        let patch = Tag::compound([("minecraft:damage", Tag::Int(7))]);
        let bytes = write_network(&patch, Default::default()).unwrap();
        let damaged = SyncedStack {
            item: "minecraft:diamond_helmet".into(),
            count: 1,
            components: Some(bytes),
        };
        let item = synced_stack_item(&damaged).unwrap();
        assert_eq!(&*item.item, "minecraft:diamond_helmet");
        assert_eq!(item.damage, 7);
        let invalid = SyncedStack {
            components: Some(vec![1, 2, 3]),
            ..damaged
        };
        assert!(synced_stack_item(&invalid).is_none());
    }
}
