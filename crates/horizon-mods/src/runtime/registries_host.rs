//! API 47: immutable sorted ids and resolved tags supplied by the loaded game.
use super::*;
pub use registries_read::RegistryKind;
use server_bindings::horizon::mods::registries_read;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct RegistryReadData {
    pub ids: BTreeSet<String>,
    pub tags: BTreeMap<String, BTreeSet<String>>,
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
}
#[derive(Default)]
pub struct ServerRegistries {
    pub blocks: RegistryReadData,
    pub items: RegistryReadData,
    pub entities: RegistryReadData,
    /// API 50: loaded loot table ids, for `loot-tables`.
    pub loot_tables: BTreeSet<String>,
    /// API 50: each item's maximum stack size, for `loot-tables`.
    pub max_stacks: BTreeMap<String, u32>,
}
impl ServerRegistries {
    fn get(&self, kind: RegistryKind) -> &RegistryReadData {
        match kind {
            RegistryKind::Block => &self.blocks,
            RegistryKind::Item => &self.items,
            RegistryKind::Entity => &self.entities,
        }
    }
}
pub(super) type RegistrySlot = Arc<Mutex<Option<Arc<ServerRegistries>>>>;
impl Mods {
    pub fn set_server_registries(&mut self, data: ServerRegistries) {
        *self
            .registries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(data));
    }
}
impl State {
    fn registry_data(&mut self) -> Result<Arc<ServerRegistries>, String> {
        self.api47_call(false)?;
        self.registries
            .lock()
            .map_err(|_| "registries unavailable")?
            .clone()
            .ok_or_else(|| "registries unavailable".into())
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
