//! API 47: loaded registry identities and resolved world tags, without chunk loans.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

fn resolved_tags(
    base: &HashMap<String, HashSet<String>>,
    world: Option<&HashMap<String, HashSet<String>>>,
) -> BTreeMap<String, BTreeSet<String>> {
    world
        .unwrap_or(base)
        .iter()
        .map(|(tag, ids)| (tag.clone(), ids.iter().cloned().collect()))
        .collect()
}

#[cfg(feature = "mods")]
impl super::Game<'_> {
    pub(super) fn refresh_mod_registries(&mut self) {
        use horizon_mods::{RegistryReadData, ServerRegistries};
        if self.options.execution_role.is_client() || self.remote.is_some() {
            return;
        }
        self.build_registries();
        let tags = |kind| {
            self.world_tables
                .as_ref()
                .and_then(|t| t.pack_tags.get(kind))
        };
        let blocks = self.ui.registries.blocks.keys().cloned().collect();
        let items = self.items();
        let data = ServerRegistries {
            blocks: RegistryReadData {
                ids: blocks,
                tags: resolved_tags(&items.block_tags, tags("block")),
            },
            items: RegistryReadData {
                ids: items.items.keys().map(ToString::to_string).collect(),
                tags: resolved_tags(&items.item_tags, tags("item")),
            },
            entities: RegistryReadData {
                ids: self
                    .ui
                    .registries
                    .entity_types
                    .iter()
                    .cloned()
                    .chain(self.res.mob_types().keys().cloned())
                    .collect(),
                tags: resolved_tags(&self.res.mob_data().entity_tags, tags("entity_type")),
            },
        };
        self.mods.mods.set_server_registries(data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn api47_world_tags_replace_base_and_pages_are_sorted() {
        let base = HashMap::from([(
            "minecraft:test".into(),
            HashSet::from(["minecraft:stone".into()]),
        )]);
        let world = HashMap::from([(
            "minecraft:test".into(),
            HashSet::from(["example:z".into(), "example:a".into()]),
        )]);
        let tags = resolved_tags(&base, Some(&world));
        assert_eq!(
            tags["minecraft:test"]
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["example:a", "example:z"]
        );
        assert!(!tags["minecraft:test"].contains("minecraft:stone"));
        assert_eq!(resolved_tags(&base, None)["minecraft:test"].len(), 1);
    }
}
