//! API 77: host-owned extra equipment slots for server mods.
//!
//! Each mod registers its own slot kinds. The host keeps each player's stored
//! stacks, preserves their full component patches, and moves items to and from
//! the game's authoritative inventory through [`PlayerInventories`]. The state
//! is saved beside the mod's storage and survives reloads.
use super::player_world;
use super::{MachineStack, Mods, State, Status, resource_id};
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
}

impl State {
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
}
