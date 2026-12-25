//! API 80: host-owned extra equipment slots for server mods.
//!
//! Each mod registers its own slot kinds. The host keeps each player's stored
//! stacks, preserves their full component patches, and moves items to and from
//! the game's authoritative inventory through [`PlayerInventories`]. The state
//! is saved beside the mod's storage and survives reloads.
use super::player_world;
use super::{MachineStack, Mods, State, Status, resource_id};
use crate::wearables_sync::{SyncedModifier, SyncedSlot, SyncedStack};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use wasmtime::component::{HasSelf, Linker};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "wearables-host",
    });
}
use bindings::horizon::mods::wearables;

/// Slot kinds one mod may register.
pub const KINDS_PER_MOD: usize = 16;
/// Slots in one kind.
pub const SLOTS_MAX: u32 = 8;
/// Host calls per mod per tick.
pub const CALLS_PER_TICK: usize = 64;
/// Largest component patch a stored stack may carry.
const MAX_COMPONENTS: usize = 64 << 10;

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    wearables::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct StoredStack {
    item: String,
    count: u32,
    components: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct StoredKind {
    id: u32,
    name: String,
    slots: u32,
    tags: Vec<String>,
    order: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct StoredSlot {
    player: String,
    kind: u32,
    index: u32,
    stack: StoredStack,
}

/// One mod's registered kinds and every player's stored stacks.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct WearablesState {
    next_id: u32,
    kinds: Vec<StoredKind>,
    stored: Vec<StoredSlot>,
}

impl WearablesState {
    pub(super) fn load(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    fn save(&self, path: &Path) -> Result<(), String> {
        let parent = path.parent().ok_or("wearables path has no parent")?;
        std::fs::create_dir_all(parent).map_err(|e| format!("could not save wearables: {e}"))?;
        let bytes =
            serde_json::to_vec(self).map_err(|e| format!("could not save wearables: {e}"))?;
        let pending = path.with_extension("wearables.pending");
        std::fs::write(&pending, bytes).map_err(|e| format!("could not save wearables: {e}"))?;
        std::fs::rename(&pending, path).map_err(|e| format!("could not save wearables: {e}"))
    }

    pub(super) fn path(data_dir: &Path) -> PathBuf {
        data_dir.with_extension("wearables")
    }

    fn kind_by_name(&self, name: &str) -> Option<&StoredKind> {
        self.kinds.iter().find(|k| k.name == name)
    }

    fn has_items(&self, kind: u32) -> bool {
        self.stored.iter().any(|s| s.kind == kind)
    }

    fn slot(&self, player: &str, kind: u32, index: u32) -> Option<&StoredSlot> {
        self.stored
            .iter()
            .find(|s| s.player == player && s.kind == kind && s.index == index)
    }

    fn put(&mut self, player: &str, kind: u32, index: u32, stack: StoredStack) {
        if let Some(slot) = self
            .stored
            .iter_mut()
            .find(|s| s.player == player && s.kind == kind && s.index == index)
        {
            slot.stack = stack;
        } else {
            self.stored.push(StoredSlot {
                player: player.to_owned(),
                kind,
                index,
                stack,
            });
        }
    }

    fn take(&mut self, player: &str, kind: u32, index: u32) -> Option<StoredStack> {
        let i = self
            .stored
            .iter()
            .position(|s| s.player == player && s.kind == kind && s.index == index)?;
        Some(self.stored.remove(i).stack)
    }
}

impl State {
    fn wearables_gate(&mut self) -> Result<(), String> {
        if !self.server {
            return Err("wearables is server only".into());
        }
        if !self.wearables_allowed {
            return Err("wearables requires capability wearables".into());
        }
        if !player_world::spend(
            &mut self.wearables_budget,
            self.snapshot.tick,
            1,
            CALLS_PER_TICK,
        ) {
            self.wearables_overrun = true;
            return Err(format!(
                "at most {CALLS_PER_TICK} wearables calls per mod per tick"
            ));
        }
        Ok(())
    }

    fn wearables_player(&self, player: &str) -> Result<String, String> {
        self.snapshot
            .players
            .iter()
            .find(|p| p.id == player || p.name == player)
            .map(|p| p.id.clone())
            .ok_or_else(|| format!("no online player {player}"))
    }

    fn wearables_save(&self, next: &WearablesState) -> Result<(), String> {
        next.save(&self.wearables_path)
    }

    fn wearables_save_state(&self, next: &WearablesState) -> Result<(), String> {
        next.save(&self.wearables_path)
    }
}

fn wearables_stack_ok(stack: &MachineStack) -> Result<(), String> {
    if !resource_id(&stack.item) {
        return Err(format!("invalid item id {}", stack.item));
    }
    if !(1..=99).contains(&stack.count) {
        return Err("stored stack count must be 1..99".into());
    }
    if stack
        .components
        .as_ref()
        .is_some_and(|c| c.len() > MAX_COMPONENTS)
    {
        return Err(format!(
            "item component patch exceeds {MAX_COMPONENTS} bytes"
        ));
    }
    Ok(())
}

fn to_wit_stack(stack: StoredStack) -> wearables::Stack {
    wearables::Stack {
        item: stack.item,
        count: stack.count,
        components: stack.components,
    }
}

fn modifier_number(tag: &horizon_world::nbt::Tag) -> Option<f64> {
    use horizon_world::nbt::Tag;
    Some(match tag {
        Tag::Double(bits) => f64::from_bits(*bits),
        Tag::Float(bits) => f64::from(f32::from_bits(*bits)),
        Tag::Int(v) => f64::from(*v),
        Tag::Long(v) => *v as f64,
        Tag::Short(v) => f64::from(*v),
        Tag::Byte(v) => f64::from(*v),
        _ => return None,
    })
}

fn modifier_string(tag: &horizon_world::nbt::Tag) -> Option<String> {
    match tag {
        horizon_world::nbt::Tag::String(s) => Some(s.to_string_lossy()),
        _ => None,
    }
}

fn cget<'a>(c: &'a horizon_world::nbt::Compound, key: &str) -> Option<&'a horizon_world::nbt::Tag> {
    c.get(&horizon_world::nbt::JavaString::from(key))
}

/// Decode `minecraft:attribute_modifiers` from an item's network-NBT component
/// patch, or None when the patch leaves the item's own modifiers alone.
/// Invalid patches simply contribute no attributes.
fn decode_modifiers(components: &Option<Vec<u8>>) -> Option<Vec<SyncedModifier>> {
    use horizon_world::nbt::Tag;
    let bytes = components.as_ref()?;
    let Ok((Tag::Compound(root), used)) =
        horizon_world::nbt::read_network(bytes, Default::default())
    else {
        return Some(Vec::new());
    };
    if used != bytes.len() || cget(&root, "!minecraft:attribute_modifiers").is_some() {
        return Some(Vec::new());
    }
    let component = cget(&root, "minecraft:attribute_modifiers")?;
    let list = match component {
        Tag::List(list) => Some(list),
        Tag::Compound(c) => match cget(c, "modifiers") {
            Some(Tag::List(list)) => Some(list),
            _ => None,
        },
        _ => None,
    };
    let Some(list) = list else {
        return Some(Vec::new());
    };
    let mut out = Vec::new();
    for entry in list {
        if out.len() >= crate::wearables_sync::MAX_MODIFIERS {
            break;
        }
        let Tag::Compound(m) = entry else { continue };
        let Some(attribute) = cget(m, "type")
            .or_else(|| cget(m, "attribute"))
            .and_then(modifier_string)
        else {
            continue;
        };
        let Some(amount) = cget(m, "amount").and_then(modifier_number) else {
            continue;
        };
        let operation = cget(m, "operation")
            .and_then(modifier_string)
            .unwrap_or_else(|| "add_value".into());
        if !matches!(
            operation.as_str(),
            "add_value" | "add_multiplied_base" | "add_multiplied_total"
        ) {
            continue;
        }
        if !resource_id(&attribute) || !amount.is_finite() {
            continue;
        }
        out.push(SyncedModifier {
            attribute,
            amount,
            operation,
        });
    }
    Some(out)
}

impl WearablesState {
    /// API 87: this mod's synced slots for `player`, ordered by kind then index.
    /// `defaults` are the modifiers items have without a patch.
    pub(super) fn synced_slots(
        &self,
        mod_id: &str,
        player: &str,
        defaults: &std::collections::HashMap<String, Vec<SyncedModifier>>,
    ) -> Vec<SyncedSlot> {
        let mut kinds: Vec<&StoredKind> = self.kinds.iter().collect();
        kinds.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
        let mut out = Vec::new();
        for kind in kinds {
            for index in 0..kind.slots {
                let stack = self.slot(player, kind.id, index).map(|s| s.stack.clone());
                let modifiers = stack
                    .as_ref()
                    .and_then(|s| {
                        decode_modifiers(&s.components).or_else(|| defaults.get(&s.item).cloned())
                    })
                    .unwrap_or_default();
                out.push(SyncedSlot {
                    mod_id: mod_id.to_owned(),
                    kind: kind.id,
                    name: format!("{mod_id}:{}", kind.name),
                    index,
                    stack: stack.map(|s| SyncedStack {
                        item: s.item,
                        count: s.count,
                        components: s.components,
                    }),
                    modifiers,
                });
            }
        }
        out
    }

    /// Drop a stopped mod's kinds and stacks, returning stored stacks so the
    /// game can give them back to their players.
    fn drain_for_stop(&mut self) -> Vec<(String, MachineStack)> {
        self.kinds.clear();
        self.next_id = 1;
        self.stored
            .drain(..)
            .map(|slot| {
                (
                    slot.player,
                    MachineStack {
                        item: slot.stack.item,
                        count: slot.stack.count,
                        components: slot.stack.components,
                    },
                )
            })
            .collect()
    }
}

/// The host's extra-slot UI takes a stacked item out of a mod's slot for the
/// player to carry. The mod is not called; its slot state, saved file and
/// synced view update together.
pub(super) fn ui_take(
    state: &mut State,
    player: &str,
    kind_id: u32,
    index: u32,
) -> Result<SyncedStack, String> {
    let def = state
        .wearables
        .kinds
        .iter()
        .find(|k| k.id == kind_id)
        .cloned()
        .ok_or_else(|| format!("no slot kind {kind_id}"))?;
    if index >= def.slots {
        return Err(format!("slot index {index} is outside 0..{}", def.slots));
    }
    let stored = state
        .wearables
        .slot(player, kind_id, index)
        .map(|s| s.stack.clone())
        .ok_or_else(|| "that extra slot is empty".to_owned())?;
    let mut next = state.wearables.clone();
    next.take(player, kind_id, index);
    state.wearables_save_state(&next)?;
    state.wearables = next;
    Ok(SyncedStack {
        item: stored.item,
        count: stored.count,
        components: stored.components,
    })
}

/// The host's extra-slot UI stores a carried stack in an empty slot after
/// checking the kind's item tags against the lent authoritative inventory.
pub(super) fn ui_put(
    state: &mut State,
    player: &str,
    kind_id: u32,
    index: u32,
    stack: SyncedStack,
) -> Result<(), String> {
    let def = state
        .wearables
        .kinds
        .iter()
        .find(|k| k.id == kind_id)
        .cloned()
        .ok_or_else(|| format!("no slot kind {kind_id}"))?;
    if index >= def.slots {
        return Err(format!("slot index {index} is outside 0..{}", def.slots));
    }
    if state.wearables.slot(player, kind_id, index).is_some() {
        return Err(format!("slot {kind_id}[{index}] is not empty"));
    }
    if !resource_id(&stack.item) || !(1..=99).contains(&stack.count) {
        return Err("invalid stack for an extra slot".into());
    }
    if stack
        .components
        .as_ref()
        .is_some_and(|c| c.len() > MAX_COMPONENTS)
    {
        return Err(format!(
            "item component patch exceeds {MAX_COMPONENTS} bytes"
        ));
    }
    if !def.tags.is_empty() {
        let guard = state
            .inventories
            .lock()
            .map_err(|_| "inventories unavailable".to_owned())?;
        let inv = guard
            .as_ref()
            .ok_or_else(|| "no player inventories are lent".to_owned())?;
        if !inv.wearable_item_allowed(&stack.item, &def.tags)? {
            return Err(format!(
                "item {} does not fit slot {}",
                stack.item, def.name
            ));
        }
    }
    let mut next = state.wearables.clone();
    next.put(
        player,
        kind_id,
        index,
        StoredStack {
            item: stack.item,
            count: stack.count,
            components: stack.components,
        },
    );
    state.wearables_save_state(&next)?;
    state.wearables = next;
    Ok(())
}

/// On a stopped mod: clear its kinds and items, save the cleared state and
/// return the stacks that were stored so the host can give them back. The
/// mod's extra-slot attributes and client UI entries disappear with it.
pub(super) fn clear_on_stop(state: &mut State) -> Vec<(String, MachineStack)> {
    if state.wearables.kinds.is_empty() && state.wearables.stored.is_empty() {
        return Vec::new();
    }
    let next = WearablesState::default();
    let items = state.wearables.drain_for_stop();
    if let Err(e) = state.wearables_save_state(&next) {
        log::warn!("Horizon: could not clear stopped mod wearables: {e}");
    }
    items
}

impl wearables::Host for State {
    fn register_slot(&mut self, kind: wearables::SlotKind) -> Result<u32, String> {
        self.wearables_gate()?;
        let name_ok = (1..=32).contains(&kind.name.len())
            && kind
                .name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b));
        if !name_ok {
            return Err("slot kind name must be [a-z0-9_.-]{1,32}".into());
        }
        if !(1..=SLOTS_MAX).contains(&kind.slots) {
            return Err(format!("a slot kind has 1..={SLOTS_MAX} slots"));
        }
        if kind.tags.len() > 8 {
            return Err("a slot kind accepts at most 8 item tags".into());
        }
        for tag in &kind.tags {
            if tag.starts_with('#') || !resource_id(tag) {
                return Err(format!("invalid item tag {tag}"));
            }
        }
        if kind
            .tags
            .iter()
            .enumerate()
            .any(|(i, t)| kind.tags[..i].contains(t))
        {
            return Err("slot kind item tags must be distinct".into());
        }
        let mut next = self.wearables.clone();
        let id = if let Some(existing) = next.kind_by_name(&kind.name).cloned() {
            // A mod registers its kinds again each time it starts, worn or not.
            if existing.slots == kind.slots
                && existing.tags == kind.tags
                && existing.order == kind.order
            {
                return Ok(existing.id);
            }
            if next.has_items(existing.id) {
                return Err(format!(
                    "slot kind {} holds items; unequip them before changing it",
                    kind.name
                ));
            }
            let entry = next
                .kinds
                .iter_mut()
                .find(|k| k.id == existing.id)
                .expect("existing kind");
            entry.slots = kind.slots;
            entry.tags = kind.tags.clone();
            entry.order = kind.order;
            existing.id
        } else {
            if next.kinds.len() >= KINDS_PER_MOD {
                return Err(format!("at most {KINDS_PER_MOD} slot kinds per mod"));
            }
            let id = next.next_id.max(1);
            next.next_id = id.checked_add(1).ok_or("too many slot kinds")?;
            next.kinds.push(StoredKind {
                id,
                name: kind.name,
                slots: kind.slots,
                tags: kind.tags,
                order: kind.order,
            });
            id
        };
        self.wearables_save(&next)?;
        self.wearables = next;
        Ok(id)
    }

    fn unregister_slot(&mut self, name: String) -> Result<(), String> {
        self.wearables_gate()?;
        let existing = self
            .wearables
            .kind_by_name(&name)
            .cloned()
            .ok_or_else(|| format!("no slot kind {name}"))?;
        if self.wearables.has_items(existing.id) {
            return Err(format!(
                "slot kind {name} holds items; unequip them before removing it"
            ));
        }
        let mut next = self.wearables.clone();
        next.kinds.retain(|k| k.id != existing.id);
        self.wearables_save(&next)?;
        self.wearables = next;
        Ok(())
    }

    fn slots(&mut self, player: String) -> Result<Vec<wearables::Slot>, String> {
        self.wearables_gate()?;
        let player = self.wearables_player(&player)?;
        let mut kinds: Vec<&StoredKind> = self.wearables.kinds.iter().collect();
        kinds.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
        let mut out = Vec::new();
        for kind in kinds {
            for index in 0..kind.slots {
                let stack = self
                    .wearables
                    .slot(&player, kind.id, index)
                    .map(|s| to_wit_stack(s.stack.clone()));
                out.push(wearables::Slot {
                    kind: kind.id,
                    index,
                    stack,
                });
            }
        }
        Ok(out)
    }

    fn equip(
        &mut self,
        player: String,
        kind: String,
        index: u32,
        item: String,
        count: u32,
    ) -> Result<wearables::Stack, String> {
        self.wearables_gate()?;
        let player = self.wearables_player(&player)?;
        let def = self
            .wearables
            .kind_by_name(&kind)
            .cloned()
            .ok_or_else(|| format!("no slot kind {kind}"))?;
        if index >= def.slots {
            return Err(format!("slot index {index} is outside 0..{}", def.slots));
        }
        if self.wearables.slot(&player, def.id, index).is_some() {
            return Err(format!("slot {kind}[{index}] is not empty"));
        }
        if !resource_id(&item) {
            return Err(format!("invalid item id {item}"));
        }
        if !(1..=99).contains(&count) {
            return Err("equip count must be 1..99".into());
        }
        let taken = {
            let mut guard = self
                .inventories
                .lock()
                .map_err(|_| "inventories unavailable".to_owned())?;
            let inv = guard
                .as_mut()
                .ok_or_else(|| "no player inventories are lent".to_owned())?;
            if !def.tags.is_empty() && !inv.wearable_item_allowed(&item, &def.tags)? {
                return Err(format!("item {item} does not fit slot {kind}"));
            }
            inv.take_wearable_stack(&player, &item, count)?
        };
        let Some(stack) = taken else {
            return Err(format!("no {item} in {player}'s inventory"));
        };
        if stack.item != item || stack.count == 0 || stack.count > count {
            return Err("inventory returned an invalid wearable stack".into());
        }
        if let Err(e) = wearables_stack_ok(&stack) {
            let _ = self.give_wearables_stack(&player, stack);
            return Err(e);
        }
        let mut next = self.wearables.clone();
        next.put(
            &player,
            def.id,
            index,
            StoredStack {
                item: stack.item.clone(),
                count: stack.count,
                components: stack.components.clone(),
            },
        );
        if let Err(e) = self.wearables_save(&next) {
            let _ = self.give_wearables_stack(&player, stack);
            return Err(e);
        }
        self.wearables = next;
        Ok(to_wit_stack(StoredStack {
            item: stack.item,
            count: stack.count,
            components: stack.components,
        }))
    }

    fn unequip(
        &mut self,
        player: String,
        kind: String,
        index: u32,
        count: u32,
    ) -> Result<wearables::Stack, String> {
        self.wearables_gate()?;
        let player = self.wearables_player(&player)?;
        if count == 0 {
            return Err("unequip count must be at least 1".into());
        }
        let def = self
            .wearables
            .kind_by_name(&kind)
            .cloned()
            .ok_or_else(|| format!("no slot kind {kind}"))?;
        if index >= def.slots {
            return Err(format!("slot index {index} is outside 0..{}", def.slots));
        }
        let stored = self
            .wearables
            .slot(&player, def.id, index)
            .cloned()
            .ok_or_else(|| format!("slot {kind}[{index}] is empty"))?;
        let moved = stored.stack.count.min(count);
        let moved_stack = MachineStack {
            item: stored.stack.item.clone(),
            count: moved,
            components: stored.stack.components.clone(),
        };
        {
            let mut guard = self
                .inventories
                .lock()
                .map_err(|_| "inventories unavailable".to_owned())?;
            let inv = guard
                .as_mut()
                .ok_or_else(|| "no player inventories are lent".to_owned())?;
            inv.give_wearable_stack(&player, moved_stack.clone())?;
        }
        let mut next = self.wearables.clone();
        if moved == stored.stack.count {
            next.take(&player, def.id, index);
        } else if let Some(slot) = next
            .stored
            .iter_mut()
            .find(|s| s.player == player && s.kind == def.id && s.index == index)
        {
            slot.stack.count -= moved;
        }
        if let Err(e) = self.wearables_save(&next) {
            // Best effort: put the item back so a failed save loses nothing.
            if let Ok(mut guard) = self.inventories.lock()
                && let Some(inv) = guard.as_mut()
            {
                let _ = inv.take_wearable_stack(&player, &moved_stack.item, moved);
            }
            return Err(e);
        }
        self.wearables = next;
        Ok(to_wit_stack(StoredStack {
            item: stored.stack.item,
            count: moved,
            components: stored.stack.components,
        }))
    }

    fn synced_slots(&mut self, player: String) -> Result<Vec<wearables::SyncedSlot>, String> {
        self.wearables_gate()?;
        let player = self.wearables_player(&player)?;
        let slots = self.wearables.synced_slots(&self.id, &player, &self.snapshot.item_modifiers);
        Ok(slots
            .into_iter()
            .map(|slot| wearables::SyncedSlot {
                kind: slot.kind,
                index: slot.index,
                stack: slot.stack.map(|s| wearables::Stack {
                    item: s.item,
                    count: s.count,
                    components: s.components,
                }),
                modifiers: slot
                    .modifiers
                    .into_iter()
                    .map(|m| wearables::SyncedModifier {
                        attribute: m.attribute,
                        amount: m.amount,
                        operation: m.operation,
                    })
                    .collect(),
            })
            .collect())
    }
}

impl State {
    /// API 122 `consume-worn`: `unequip` with the items destroyed.
    pub(super) fn wearables_consume(
        &mut self,
        player: &str,
        kind: &str,
        index: u32,
        count: u32,
    ) -> Result<u32, String> {
        self.wearables_gate()?;
        let player = self.wearables_player(player)?;
        let def = self
            .wearables
            .kind_by_name(kind)
            .ok_or_else(|| format!("no slot kind {kind}"))?
            .id;
        let mut next = self.wearables.clone();
        let slot = next
            .stored
            .iter_mut()
            .find(|s| s.player == player && s.kind == def && s.index == index)
            .ok_or_else(|| format!("slot {kind}[{index}] is empty"))?;
        let gone = slot.stack.count.min(count);
        slot.stack.count -= gone;
        if slot.stack.count == 0 {
            next.take(&player, def, index);
        }
        self.wearables_save(&next)?;
        self.wearables = next;
        Ok(gone)
    }

    fn give_wearables_stack(&self, player: &str, stack: MachineStack) -> Result<(), String> {
        let mut guard = self
            .inventories
            .lock()
            .map_err(|_| "inventories unavailable".to_owned())?;
        let inv = guard
            .as_mut()
            .ok_or_else(|| "no player inventories are lent".to_owned())?;
        inv.give_wearable_stack(player, stack)
    }
}

impl Mods {
    /// Whether any running server mod uses capability `wearables`: only then
    /// is lending inventories or building wearables state useful.
    pub fn wants_wearables(&self) -> bool {
        self.entries.iter().any(|e| {
            e.status == Status::Running
                && e.manifest
                    .as_ref()
                    .is_some_and(|m| m.capabilities.contains(&crate::Capability::Wearables))
        })
    }

    /// API 87: the host's synced extra-slot view for `player` (by id or name),
    /// merged across every running `wearables` mod and ordered by kind then
    /// index. `None` when that player is not online.
    pub fn wearables_sync_for(&self, player: &str) -> Option<crate::wearables_sync::WearablesSync> {
        let canonical = self
            .snapshot
            .players
            .iter()
            .find(|p| p.id == player || p.name == player)
            .map(|p| p.id.clone())?;
        let mut slots = Vec::new();
        for entry in &self.entries {
            if entry.status != Status::Running {
                continue;
            }
            let Some(m) = entry.manifest.as_ref() else {
                continue;
            };
            if !m.capabilities.contains(&crate::Capability::Wearables) {
                continue;
            }
            let Some(run) = entry.run.as_ref() else {
                continue;
            };
            let state = run.store.data();
            slots.extend((state.wearables).synced_slots(
                &state.id,
                &canonical,
                &self.snapshot.item_modifiers,
            ));
        }
        slots.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.index.cmp(&b.index))
        });
        Some(crate::wearables_sync::WearablesSync {
            player: canonical,
            slots,
        })
    }

    /// The attribute modifiers of what `player` wears in extra slots.
    pub fn worn_modifiers(&self, player: &str) -> Vec<super::PlayerModifier> {
        let slots = self.wearables_sync_for(player).map_or(vec![], |s| s.slots);
        slots
            .iter()
            .filter(|slot| slot.stack.is_some())
            .flat_map(|slot| {
                (slot.modifiers.iter().enumerate()).map(|(i, m)| super::PlayerModifier {
                    attribute: m.attribute.clone(),
                    // As the client names them, so the two are one modifier there.
                    id: format!(
                        "horizon:wearables/{}/{}/{}/{i}",
                        slot.mod_id, slot.kind, slot.index
                    ),
                    amount: m.amount,
                    operation: match m.operation.as_str() {
                        "add_multiplied_base" => "add_multiplied_base",
                        "add_multiplied_total" => "add_multiplied_total",
                        _ => "add_value",
                    },
                })
            })
            .collect()
    }

    /// API 87: every online player's synced extra-slot view.
    pub fn wearables_sync_all(&self) -> Vec<crate::wearables_sync::WearablesSync> {
        self.snapshot
            .players
            .iter()
            .filter_map(|p| self.wearables_sync_for(&p.id))
            .collect()
    }

    fn wearables_entry_mut(&mut self, mod_id: &str) -> Option<&mut State> {
        self.entries
            .iter_mut()
            .find(|e| {
                e.status == Status::Running && e.manifest.as_ref().is_some_and(|m| m.id == mod_id)
            })
            .and_then(|e| e.run.as_mut())
            .map(|r| r.store.data_mut())
    }

    fn wearables_canonical(&self, player: &str) -> Result<String, String> {
        self.snapshot
            .players
            .iter()
            .find(|p| p.id == player || p.name == player)
            .map(|p| p.id.clone())
            .ok_or_else(|| format!("no online player {player}"))
    }

    /// API 87: the extra-slot UI moves a stored stack to the player's cursor.
    pub fn wearables_ui_take(
        &mut self,
        player: &str,
        mod_id: &str,
        kind: u32,
        index: u32,
    ) -> Result<crate::wearables_sync::SyncedStack, String> {
        let player = self.wearables_canonical(player)?;
        let state = self
            .wearables_entry_mut(mod_id)
            .ok_or_else(|| format!("no running wearables mod {mod_id}"))?;
        if !state.wearables_allowed {
            return Err("wearables requires capability wearables".into());
        }
        ui_take(state, &player, kind, index)
    }

    /// API 87: the extra-slot UI puts the carried stack in an empty slot.
    pub fn wearables_ui_put(
        &mut self,
        player: &str,
        mod_id: &str,
        kind: u32,
        index: u32,
        stack: crate::wearables_sync::SyncedStack,
    ) -> Result<(), String> {
        let player = self.wearables_canonical(player)?;
        let state = self
            .wearables_entry_mut(mod_id)
            .ok_or_else(|| format!("no running wearables mod {mod_id}"))?;
        if !state.wearables_allowed {
            return Err("wearables requires capability wearables".into());
        }
        ui_put(state, &player, kind, index, stack)
    }
}
