//! API 47: loaded registry identities and resolved world tags, without chunk loans.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[cfg(feature = "mods")]
fn apply_tag_snapshot(
    base: &HashMap<String, HashSet<String>>,
    edit: &horizon_mods::RegistryEditSnapshot,
) -> HashMap<String, HashSet<String>> {
    let mut tags = base.clone();
    for (tag, members) in &edit.tag_members {
        for (id, present) in members {
            if *present {
                tags.entry(tag.clone()).or_default().insert(id.clone());
            } else {
                tags.entry(tag.clone()).or_default().remove(id);
            }
        }
    }
    tags
}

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
            loot_tables: items.loot_table_ids().map(str::to_owned).collect(),
            max_stacks: (items.items.iter())
                .map(|(id, info)| (id.to_string(), info.max_stack))
                .collect(),
            data_maps: (self.world_tables.as_ref())
                .map(|t| std::sync::Arc::new(t.data_maps.values()))
                .unwrap_or_default(),
        };
        self.mods.mods.set_server_registries(data);
        self.apply_mod_registry_overlay();
    }

    /// API 79: rebuild the mod-visible item and block tag caches from the
    /// game's base tags plus the running mods' runtime overlay.
    pub(super) fn apply_mod_registry_overlay(&mut self) {
        let snapshot = self.mods.mods.registry_overlay_snapshot();
        let items = self.res.items();
        self.mods.item_tags = Some(std::sync::Arc::new(apply_tag_snapshot(
            &items.item_tags,
            &snapshot.items,
        )));
        self.mods.block_tags = Some(std::sync::Arc::new(apply_tag_snapshot(
            &items.block_tags,
            &snapshot.blocks,
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// API 50: a mod edit removes and adds stacks on every top-level roll of
    /// its table; other tables roll as before and draw nothing more.
    #[test]
    fn server_mod_loot_edits_apply_to_rolls_of_their_table() {
        use horizon_core::random::{LegacyRandom, RandomSource};
        use horizon_world::loot::{ModLootEdit, PackOverlay, set_mod_loot_edits};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("api50-loot-{}", std::process::id()));
        let tables = root.join("data/minecraft/loot_table/chests");
        std::fs::create_dir_all(&tables).unwrap();
        std::fs::write(root.join("items.json"), "{}").unwrap();
        let bone = r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:bone"}]}]}"#;
        std::fs::write(tables.join("a.json"), bone).unwrap();
        std::fs::write(tables.join("b.json"), bone).unwrap();
        let items = horizon_client::items::Items::catalog(&root, &PackOverlay::NONE).unwrap();
        let ids: BTreeSet<_> = items.loot_table_ids().collect();
        assert_eq!(
            ids,
            BTreeSet::from(["minecraft:chests/a", "minecraft:chests/b"])
        );
        set_mod_loot_edits(HashMap::from([(
            "minecraft:chests/a".to_owned(),
            vec![ModLootEdit {
                remove: vec!["minecraft:bone".into()],
                add: vec![
                    ("minecraft:diamond".into(), 2, 1.0),
                    ("minecraft:emerald".into(), 1, 0.0),
                ],
            }],
        )]));
        let roll = |table: &str, random: &mut LegacyRandom| {
            (items.loot_table(table, false, None, random).iter())
                .map(|s| (s.item.to_string(), s.count))
                .collect::<Vec<_>>()
        };
        let mut edited = LegacyRandom::new(3);
        assert_eq!(
            roll("minecraft:chests/a", &mut edited),
            [("minecraft:diamond".to_owned(), 2)]
        );
        // The main engine (chests, mob deaths, fishing) applies the same edits.
        let data = horizon_world::loot::LootData::load(&root, &PackOverlay::NONE).unwrap();
        let split = data.roll_split("minecraft:chests/a", &mut LegacyRandom::new(3));
        let split: Vec<_> = split.iter().map(|s| (s.item.as_str(), s.count)).collect();
        assert_eq!(split, [("minecraft:diamond", 2)]);
        let filled = data.fill("minecraft:chests/a", 3, 27, None);
        // The container fill spreads the stack over empty slots, as vanilla does.
        let filled = filled.iter().flatten();
        assert!(filled.clone().all(|s| s.item == "minecraft:diamond"));
        assert_eq!(filled.map(|s| s.count).sum::<i32>(), 2);
        let (mut with, mut without) = (LegacyRandom::new(3), LegacyRandom::new(3));
        let b = roll("minecraft:chests/b", &mut with);
        set_mod_loot_edits(HashMap::new());
        assert_eq!(b, roll("minecraft:chests/b", &mut without));
        assert_eq!(b, [("minecraft:bone".to_owned(), 1)]);
        assert_eq!(with.next_long(), without.next_long());
        let _ = std::fs::remove_dir_all(&root);
    }
    #[cfg(feature = "mods")]
    #[test]
    fn api79_tag_overlay_applies_adds_and_removals_without_mutating_base() {
        let base = HashMap::from([(
            "minecraft:test".into(),
            HashSet::from(["minecraft:stone".into()]),
        )]);
        let edit = horizon_mods::RegistryEditSnapshot {
            ids: BTreeSet::from(["example:new".into()]),
            tag_members: BTreeMap::from([
                (
                    "minecraft:test".into(),
                    BTreeMap::from([
                        ("example:new".into(), true),
                        ("minecraft:stone".into(), false),
                    ]),
                ),
                (
                    "example:new_tag".into(),
                    BTreeMap::from([("example:new".into(), true)]),
                ),
            ]),
        };
        let tags = apply_tag_snapshot(&base, &edit);
        assert_eq!(
            tags["minecraft:test"],
            HashSet::from(["example:new".to_string()])
        );
        assert_eq!(
            tags["example:new_tag"],
            HashSet::from(["example:new".to_string()])
        );
        assert_eq!(
            base["minecraft:test"],
            HashSet::from(["minecraft:stone".to_string()])
        );
        let empty = apply_tag_snapshot(&base, &Default::default());
        assert_eq!(empty, base);
    }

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
