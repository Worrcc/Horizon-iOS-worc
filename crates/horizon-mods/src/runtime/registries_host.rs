//! API 47/79: sorted ids and resolved tags supplied by the loaded game, with
//! capability-gated, mod-owned runtime edits layered over the immutable base.
use super::*;
pub use registries_read::RegistryKind;
use server_bindings::horizon::mods::registries_read;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default)]
pub struct RegistryReadData {
    pub ids: BTreeSet<String>,
    pub tags: BTreeMap<String, BTreeSet<String>>,
}

/// API 79: one registry kind's effective overlay edits for the game's caches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistryEditSnapshot {
    pub ids: BTreeSet<String>,
    /// tag -> id -> present (true added, false removed), in manifest-id order.
    pub tag_members: BTreeMap<String, BTreeMap<String, bool>>,
}
impl RegistryEditSnapshot {
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty() && self.tag_members.is_empty()
    }
}

/// API 79: all running mods' runtime registry edits, folded in manifest-id
/// order for the game to rebuild its mod-visible tag caches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistryOverlaySnapshot {
    pub blocks: RegistryEditSnapshot,
    pub items: RegistryEditSnapshot,
    pub entities: RegistryEditSnapshot,
}
impl RegistryOverlaySnapshot {
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty() && self.items.is_empty() && self.entities.is_empty()
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum EditKind {
    Block,
    Item,
    Entity,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct KindEdits {
    pub ids: BTreeSet<String>,
    /// tag -> id -> present (true added, false removed).
    pub members: BTreeMap<String, BTreeMap<String, bool>>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ModRegistryEdits {
    pub blocks: KindEdits,
    pub items: KindEdits,
    pub entities: KindEdits,
}
impl ModRegistryEdits {
    fn kind(&self, kind: EditKind) -> &KindEdits {
        match kind {
            EditKind::Block => &self.blocks,
            EditKind::Item => &self.items,
            EditKind::Entity => &self.entities,
        }
    }
    fn kind_mut(&mut self, kind: EditKind) -> &mut KindEdits {
        match kind {
            EditKind::Block => &mut self.blocks,
            EditKind::Item => &mut self.items,
            EditKind::Entity => &mut self.entities,
        }
    }
    fn id_count(&self) -> usize {
        self.blocks.ids.len() + self.items.ids.len() + self.entities.ids.len()
    }
    fn member_count(&self) -> usize {
        let count = |k: &KindEdits| k.members.values().map(BTreeMap::len).sum::<usize>();
        count(&self.blocks) + count(&self.items) + count(&self.entities)
    }
    fn is_empty(&self) -> bool {
        self.id_count() == 0 && self.member_count() == 0
    }
    fn remove_id(&mut self, kind: EditKind, id: &str) -> bool {
        let edits = self.kind_mut(kind);
        if !edits.ids.remove(id) {
            return false;
        }
        edits.members.retain(|_, members| {
            members.remove(id);
            !members.is_empty()
        });
        true
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct RegistryOverlay {
    /// Sorted by manifest id: the deterministic overlay order.
    pub mods: BTreeMap<String, ModRegistryEdits>,
}
impl RegistryOverlay {
    fn snapshot(&self, base: Option<&ServerRegistries>) -> RegistryOverlaySnapshot {
        let mut out = RegistryOverlaySnapshot::default();
        for edits in self.mods.values() {
            out.blocks.ids.extend(edits.blocks.ids.iter().cloned());
            out.items.ids.extend(edits.items.ids.iter().cloned());
            out.entities.ids.extend(edits.entities.ids.iter().cloned());
        }
        for (kind, dst) in [
            (EditKind::Block, &mut out.blocks),
            (EditKind::Item, &mut out.items),
            (EditKind::Entity, &mut out.entities),
        ] {
            let mut effective = dst.ids.clone();
            if let Some(base) = base {
                let data = match kind {
                    EditKind::Block => &base.blocks,
                    EditKind::Item => &base.items,
                    EditKind::Entity => &base.entities,
                };
                effective.extend(data.ids.iter().cloned());
            }
            for edits in self.mods.values() {
                for (tag, members) in &edits.kind(kind).members {
                    for (id, present) in members {
                        if !effective.contains(id) {
                            continue;
                        }
                        dst.tag_members
                            .entry(tag.clone())
                            .or_default()
                            .insert(id.clone(), *present);
                    }
                }
            }
        }
        out
    }
}

impl RegistryReadData {
    fn apply_edit_snapshot(&mut self, edit: &RegistryEditSnapshot) {
        self.ids.extend(edit.ids.iter().cloned());
        for (tag, members) in &edit.tag_members {
            for (id, present) in members {
                if !self.ids.contains(id) {
                    continue;
                }
                let set = self.tags.entry(tag.clone()).or_default();
                if *present {
                    set.insert(id.clone());
                } else {
                    set.remove(id);
                }
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct ServerRegistries {
    pub blocks: RegistryReadData,
    pub items: RegistryReadData,
    pub entities: RegistryReadData,
    /// API 50: loaded loot table ids, for `loot-tables`.
    pub loot_tables: BTreeSet<String>,
    /// API 50: each item's maximum stack size, for `loot-tables`.
    pub max_stacks: BTreeMap<String, u32>,
    /// API 120: `(registry, map id)` to each entry's JSON value.
    pub data_maps: Arc<DataMapValues>,
}
pub type DataMapValues = BTreeMap<(String, String), BTreeMap<String, String>>;
impl ServerRegistries {
    fn get(&self, kind: RegistryKind) -> &RegistryReadData {
        match kind {
            RegistryKind::Block => &self.blocks,
            RegistryKind::Item => &self.items,
            RegistryKind::Entity => &self.entities,
        }
    }
    fn apply_overlay(&mut self, overlay: &RegistryOverlaySnapshot) {
        self.blocks.apply_edit_snapshot(&overlay.blocks);
        self.items.apply_edit_snapshot(&overlay.items);
        self.entities.apply_edit_snapshot(&overlay.entities);
    }
}
pub(super) type RegistrySlot = Arc<Mutex<Option<Arc<ServerRegistries>>>>;
pub(super) type RegistryEditSlot = Arc<Mutex<RegistryOverlay>>;

pub const REGISTRY_EDIT_CALLS: usize = 64;
pub const REGISTRY_EDIT_IDS: usize = 256;
pub const REGISTRY_EDIT_TAG_MEMBERS: usize = 1024;

impl Mods {
    pub fn set_server_registries(&mut self, data: ServerRegistries) {
        *self
            .registries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(data));
    }
    /// API 79: drop `mod_id`'s runtime registry edits (on stop, trap or
    /// reload). Returns true and queues a cache refresh when it had any.
    pub fn clear_registry_edits(&mut self, mod_id: &str) -> bool {
        let had = self
            .registry_edits
            .lock()
            .map(|mut overlay| overlay.mods.remove(mod_id).is_some())
            .unwrap_or(false);
        if had {
            self.out.push(Output::RegistryEditsChanged);
        }
        had
    }
    /// API 79: the current combined overlay, for the game's tag caches.
    pub fn registry_overlay_snapshot(&self) -> RegistryOverlaySnapshot {
        let base = self.registries.lock().ok().and_then(|slot| slot.clone());
        self.registry_edits
            .lock()
            .map(|overlay| overlay.snapshot(base.as_deref()))
            .unwrap_or_default()
    }
}

impl State {
    fn registry_data(&mut self) -> Result<Arc<ServerRegistries>, String> {
        self.api47_call(false)?;
        let base = self
            .registries
            .lock()
            .map_err(|_| "registries unavailable")?
            .clone()
            .ok_or_else(|| "registries unavailable".to_string())?;
        let mut data = (*base).clone();
        let overlay = self
            .registry_edits
            .lock()
            .map_err(|_| "registries unavailable")?
            .snapshot(Some(&base));
        data.apply_overlay(&overlay);
        Ok(Arc::new(data))
    }
    fn registry_base(&self) -> Option<Arc<ServerRegistries>> {
        self.registries.lock().ok().and_then(|slot| slot.clone())
    }
    fn registry_edit_call(&mut self) -> Result<(), String> {
        if !self.server || !self.registry_edit_allowed {
            return Err("registries-edit needs capability registries-edit".into());
        }
        if !channel_host::allowance(
            &mut self.registry_edit_budget,
            self.snapshot.tick,
            REGISTRY_EDIT_CALLS,
        ) {
            return Err("at most 64 calls per interface per mod per tick".into());
        }
        Ok(())
    }
    fn own_registry_id(&self, id: &str) -> bool {
        resource_id(id)
            && id
                .split_once(':')
                .is_some_and(|(namespace, _)| namespace == self.id)
    }
    pub(super) fn registry_edit_register(
        &mut self,
        kind: EditKind,
        id: String,
    ) -> Result<(), String> {
        self.registry_edit_call()?;
        if !resource_id(&id) {
            return Err("registry id must be a resource id".into());
        }
        if !self.own_registry_id(&id) {
            return Err(format!(
                "mod {} may only register ids in namespace {}:",
                self.id, self.id
            ));
        }
        let base = self.registry_base();
        if base.as_ref().is_some_and(|data| {
            let data = match kind {
                EditKind::Block => &data.blocks,
                EditKind::Item => &data.items,
                EditKind::Entity => &data.entities,
            };
            data.ids.contains(&id)
        }) {
            return Err("registry id already exists".into());
        }
        let changed = {
            let mut overlay = self
                .registry_edits
                .lock()
                .map_err(|_| "registries unavailable")?;
            if overlay
                .mods
                .values()
                .any(|edits| edits.kind(kind).ids.contains(&id))
            {
                return Err("registry id already exists".into());
            }
            let edits = overlay.mods.entry(self.id.clone()).or_default();
            if edits.id_count() >= REGISTRY_EDIT_IDS {
                return Err(format!(
                    "at most {REGISTRY_EDIT_IDS} registered ids per mod"
                ));
            }
            edits.kind_mut(kind).ids.insert(id);
            true
        };
        if changed {
            self.out.push(Output::RegistryEditsChanged);
        }
        Ok(())
    }
    pub(super) fn registry_edit_unregister(
        &mut self,
        kind: EditKind,
        id: String,
    ) -> Result<(), String> {
        self.registry_edit_call()?;
        if !resource_id(&id) {
            return Err("registry id must be a resource id".into());
        }
        if !self.own_registry_id(&id) {
            return Err("can only unregister an id this mod registered".into());
        }
        let removed = {
            let mut overlay = self
                .registry_edits
                .lock()
                .map_err(|_| "registries unavailable")?;
            let Some(edits) = overlay.mods.get_mut(&self.id) else {
                return Err("id was not registered by this mod".into());
            };
            if !edits.remove_id(kind, &id) {
                return Err("id was not registered by this mod".into());
            }
            if edits.is_empty() {
                overlay.mods.remove(&self.id);
            }
            true
        };
        if removed {
            self.out.push(Output::RegistryEditsChanged);
        }
        Ok(())
    }
    pub(super) fn registry_edit_set_tag_member(
        &mut self,
        kind: EditKind,
        tag: String,
        id: String,
        present: bool,
    ) -> Result<bool, String> {
        self.registry_edit_call()?;
        if !resource_id(&tag) || !resource_id(&id) {
            return Err("invalid tag or registry id".into());
        }
        let base = self.registry_base();
        let mut overlay = self
            .registry_edits
            .lock()
            .map_err(|_| "registries unavailable")?;
        let exists_base = base.as_ref().is_some_and(|data| {
            let data = match kind {
                EditKind::Block => &data.blocks,
                EditKind::Item => &data.items,
                EditKind::Entity => &data.entities,
            };
            data.ids.contains(&id)
        });
        let exists_overlay = overlay
            .mods
            .values()
            .any(|edits| edits.kind(kind).ids.contains(&id));
        if !exists_base && !exists_overlay {
            return Err("unknown registry id".into());
        }
        let tag_base_known = base.as_ref().is_some_and(|data| {
            let data = match kind {
                EditKind::Block => &data.blocks,
                EditKind::Item => &data.items,
                EditKind::Entity => &data.entities,
            };
            data.tags.contains_key(&tag)
        });
        let tag_overlay_known = overlay
            .mods
            .values()
            .any(|edits| edits.kind(kind).members.contains_key(&tag));
        if !present && !tag_base_known && !tag_overlay_known {
            return Err("unknown tag".into());
        }
        let mut current = base.as_ref().is_some_and(|data| {
            let data = match kind {
                EditKind::Block => &data.blocks,
                EditKind::Item => &data.items,
                EditKind::Entity => &data.entities,
            };
            data.tags.get(&tag).is_some_and(|set| set.contains(&id))
        });
        for edits in overlay.mods.values() {
            if let Some(&value) = edits
                .kind(kind)
                .members
                .get(&tag)
                .and_then(|members| members.get(&id))
            {
                current = value;
            }
        }
        if current == present {
            return Ok(false);
        }
        let mod_id = self.id.clone();
        let already = overlay.mods.get(&mod_id).is_some_and(|edits| {
            edits
                .kind(kind)
                .members
                .get(&tag)
                .is_some_and(|members| members.contains_key(&id))
        });
        if !already {
            let count = overlay
                .mods
                .get(&mod_id)
                .map_or(0, ModRegistryEdits::member_count);
            if count >= REGISTRY_EDIT_TAG_MEMBERS {
                return Err(format!(
                    "at most {REGISTRY_EDIT_TAG_MEMBERS} tag membership edits per mod"
                ));
            }
        }
        overlay
            .mods
            .entry(mod_id)
            .or_default()
            .kind_mut(kind)
            .members
            .entry(tag)
            .or_default()
            .insert(id, present);
        drop(overlay);
        self.out.push(Output::RegistryEditsChanged);
        Ok(true)
    }
    pub(super) fn registry_edit_clear(&mut self) -> Result<bool, String> {
        self.registry_edit_call()?;
        let had = self
            .registry_edits
            .lock()
            .map_err(|_| "registries unavailable")?
            .mods
            .remove(&self.id)
            .is_some();
        if had {
            self.out.push(Output::RegistryEditsChanged);
        }
        Ok(had)
    }
}
impl registries_read::Host for State {
    fn list_ids(
        &mut self,
        kind: RegistryKind,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<String>, String> {
        let data = self.registry_data()?;
        advancements_host::page_limit(limit)?;
        Ok(data
            .get(kind)
            .ids
            .iter()
            .skip(offset as usize)
            .take(limit as usize)
            .cloned()
            .collect())
    }
    fn tag_contains(
        &mut self,
        kind: RegistryKind,
        tag: String,
        id: String,
    ) -> Result<bool, String> {
        let data = self.registry_data()?;
        if !resource_id(&tag) || !resource_id(&id) {
            return Err("invalid tag or registry id".into());
        }
        let data = data.get(kind);
        if !data.ids.contains(&id) {
            return Err("unknown registry id".into());
        }
        Ok(data.tags.get(&tag).ok_or("unknown tag")?.contains(&id))
    }
    fn tag_members(
        &mut self,
        kind: RegistryKind,
        tag: String,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<String>, String> {
        let data = self.registry_data()?;
        advancements_host::page_limit(limit)?;
        if !resource_id(&tag) {
            return Err("invalid tag id".into());
        }
        Ok(data
            .get(kind)
            .tags
            .get(&tag)
            .ok_or("unknown tag")?
            .iter()
            .skip(offset as usize)
            .take(limit as usize)
            .cloned()
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn api47_registry_pages_and_missing_ids() {
        let mut state = super::super::entity_tests::state();
        state.server = true;
        assert!(registries_read::Host::list_ids(&mut state, RegistryKind::Block, 0, 1).is_err());
        let ids: BTreeSet<_> = (0..130).map(|i| format!("example:item{i:03}")).collect();
        *state.registries.lock().unwrap() = Some(Arc::new(ServerRegistries {
            items: RegistryReadData {
                ids: ids.clone(),
                tags: [("example:all".into(), ids)].into(),
            },
            ..Default::default()
        }));
        let page = registries_read::Host::list_ids(&mut state, RegistryKind::Item, 0, 128).unwrap();
        assert_eq!(page.len(), 128);
        assert_eq!(page[0], "example:item000");
        assert_eq!(page[127], "example:item127");
        assert_eq!(
            registries_read::Host::tag_members(
                &mut state,
                RegistryKind::Item,
                "example:all".into(),
                128,
                128
            )
            .unwrap(),
            ["example:item128", "example:item129"]
        );
        assert!(
            registries_read::Host::tag_contains(
                &mut state,
                RegistryKind::Item,
                "example:all".into(),
                "example:item001".into()
            )
            .unwrap()
        );
        assert!(
            registries_read::Host::tag_contains(
                &mut state,
                RegistryKind::Item,
                "example:all".into(),
                "example:missing".into()
            )
            .is_err()
        );
        assert!(
            registries_read::Host::tag_members(
                &mut state,
                RegistryKind::Item,
                "example:missing".into(),
                0,
                1
            )
            .is_err()
        );
        assert!(
            registries_read::Host::list_ids(&mut state, RegistryKind::Item, u32::MAX, 1)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn api79_overlay_edits_apply_and_clear_with_limits() {
        let mut state = super::super::entity_tests::state();
        state.server = true;
        state.registry_edit_allowed = true;
        state.id = "example".into();
        let ids: BTreeSet<_> = ["example:base".to_string()].into();
        *state.registries.lock().unwrap() = Some(Arc::new(ServerRegistries {
            items: RegistryReadData {
                ids: ids.clone(),
                tags: [("example:tag".into(), ids)].into(),
            },
            ..Default::default()
        }));
        // Registration is own-namespace only, and visible to reads.
        assert!(
            state
                .registry_edit_register(EditKind::Item, "other:no".into())
                .is_err()
        );
        state
            .registry_edit_register(EditKind::Item, "example:new".into())
            .unwrap();
        assert!(
            state
                .registry_edit_register(EditKind::Item, "example:new".into())
                .is_err()
        );
        assert!(
            state
                .registry_edit_set_tag_member(
                    EditKind::Item,
                    "example:new_tag".into(),
                    "example:new".into(),
                    true,
                )
                .unwrap()
        );
        assert_eq!(
            registries_read::Host::tag_members(
                &mut state,
                RegistryKind::Item,
                "example:new_tag".into(),
                0,
                8
            )
            .unwrap(),
            ["example:new"]
        );
        assert!(
            registries_read::Host::tag_contains(
                &mut state,
                RegistryKind::Item,
                "example:new_tag".into(),
                "example:new".into()
            )
            .unwrap()
        );
        assert!(
            !state
                .registry_edit_set_tag_member(
                    EditKind::Item,
                    "example:new_tag".into(),
                    "example:new".into(),
                    true,
                )
                .unwrap()
        );
        assert!(
            state
                .registry_edit_set_tag_member(
                    EditKind::Item,
                    "example:tag".into(),
                    "example:base".into(),
                    false,
                )
                .unwrap()
        );
        // Unregister removes the id and its tag membership, dropping the tag.
        state
            .registry_edit_unregister(EditKind::Item, "example:new".into())
            .unwrap();
        assert!(
            registries_read::Host::tag_contains(
                &mut state,
                RegistryKind::Item,
                "example:new_tag".into(),
                "example:new".into()
            )
            .is_err()
        );
        assert!(state.registry_edit_clear().unwrap());
        assert!(!state.registry_edit_clear().unwrap());
        // Capability denial is checked before budgets and edits.
        state.registry_edit_allowed = false;
        assert!(state.registry_edit_clear().is_err());
    }
}
