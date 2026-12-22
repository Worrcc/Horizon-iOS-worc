//! API 92. Rebuild server-local lookups from the surviving mods after dispatch.
use super::{Game, test_instances::TestDef};
use horizon_client::{
    command::Registries,
    containers::{BlockEntity, FurnaceKind},
    creative::{MAX_TAB_ADDITIONS, TAB_CHANNEL},
    datapack::ModPackRef,
    items::ItemStack,
    mobs::{spawn_rules::SpawnPlacements, spawn_selection::Heightmap, villager_brain::Poi},
    poi_sections::PoiLimits,
    world::World,
};
use horizon_mods::{RegistrationKind as Kind, ServerRegistrationSnapshot};
use horizon_world::{
    loot::{ContextKind, PackOverlay},
    nbt::Tag,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[derive(serde::Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum ValueKind {
    Number,
    Flag,
    Text,
}

#[derive(Default)]
pub(super) struct Registrations {
    pub(super) loot_params: Arc<HashMap<String, ContextKind>>,
    recipe_properties: HashMap<String, ValueKind>,
    pub(super) tables_dirty: bool,
    pub(super) tables_reload_after: Option<std::time::Instant>,
    /// The pack finders changed: `Game::apply_worldgen_changes` is due.
    pub(super) worldgen_dirty: bool,
    pub(super) conversions: Arc<HashMap<String, String>>,
    pub(super) tests: HashMap<String, TestDef>,
    pub(super) placements: SpawnPlacements,
    creative_tabs: Option<Arc<[u8]>>,
    cauldrons: HashMap<String, HashMap<String, String>>,
    pois: HashMap<String, String>,
    /// Block id -> registered POI type (job sites take the profession a
    /// registered POI names; other blocks become a job site of their own).
    poi_kinds: HashMap<String, Poi>,
    poi_limits: Arc<PoiLimits>,
    defaults: HashMap<String, HashMap<String, Tag>>,
    pub(super) packs: Vec<(i64, String, bool)>,
    added_ids: Vec<(&'static str, String)>,
    added_blocks: Vec<String>,
    bindings: HashMap<String, (String, bool)>,
    pub(super) entity_types: Arc<HashMap<u32, String>>,
    pub(super) ticking: Arc<HashSet<u32>>,
}

impl Registrations {
    pub(super) fn tables_reload_due(&self, now: std::time::Instant) -> bool {
        self.tables_dirty && self.tables_reload_after.is_none_or(|after| now >= after)
    }

    pub(super) fn tables_reloaded(&mut self, now: std::time::Instant) {
        self.tables_reload_after = Some(now + std::time::Duration::from_secs(1));
    }

    pub(super) fn reset(&mut self, reg: &mut Registries) {
        for (registry, id) in &self.added_ids {
            if let Some(entry) = reg.by_registry.get_mut(*registry) {
                entry.ids.retain(|key| key != id);
            }
        }
        for block in &self.added_blocks {
            reg.block_entities.remove(block);
        }
        self.poi_kinds.clear();
        *self = Self {
            tables_dirty: self.tables_dirty || self.changes_pack_tables(),
            worldgen_dirty: self.worldgen_dirty,
            ..Self::default()
        };
    }

    pub(super) fn apply(&mut self, snapshot: ServerRegistrationSnapshot, reg: &mut Registries) {
        let recipes = std::mem::take(&mut self.recipe_properties);
        self.reset(reg);
        let mut tabs = Vec::new();
        let mut claimed_targets = HashSet::new();
        let mut limits = PoiLimits::default();
        for entry in snapshot.entries {
            let Ok(mut data) = serde_json::from_str::<serde_json::Value>(&entry.data) else {
                continue;
            };
            let field = |key: &str| data[key].as_str().unwrap_or_default().to_owned();
            let registry = match entry.kind {
                Kind::GameTest => {
                    data["type"] = "minecraft:block_based".into();
                    data["environment"] = "minecraft:default".into();
                    data["max_attempts"] = data["required_successes"].clone();
                    let Some(test) = Game::parse_test_def(&data) else {
                        continue;
                    };
                    self.tests.insert(entry.id.clone(), test);
                    "minecraft:test_instance"
                }
                Kind::PoiType => {
                    if let (Some(tickets @ 0..=64), Some(radius @ 1..=128)) = (
                        data["ticket_count"].as_u64(),
                        data["search_radius"].as_i64(),
                    ) {
                        limits.register(field("block"), tickets as usize, radius as i32);
                    }
                    let block = field("block");
                    // Vanilla job site blocks keep their profession; a new
                    // block of the mod's own becomes a job site of its own.
                    let kind = Poi::Job(
                        horizon_client::mobs::villager::job_site_profession(&block)
                            .unwrap_or(registration_job_index()),
                    );
                    self.poi_kinds.insert(block.clone(), kind);
                    self.pois.insert(entry.id.clone(), block);
                    "minecraft:point_of_interest_type"
                }
                Kind::CauldronInteraction => {
                    let target = format!("{}|{}", field("cauldron"), field("item"));
                    if !target_allowed(&entry.owner, &field("cauldron"))
                        || !claimed_targets.insert((Kind::CauldronInteraction, target))
                    {
                        continue;
                    }
                    self.cauldrons
                        .entry(field("cauldron"))
                        .or_default()
                        .insert(field("item"), field("output"));
                    continue;
                }
                Kind::SpawnPlacement => {
                    let target = field("entity");
                    if !target_allowed(&entry.owner, &target)
                        || !claimed_targets.insert((Kind::SpawnPlacement, target.clone()))
                    {
                        continue;
                    }
                    let heightmap = match data["heightmap"].as_str() {
                        Some("motion-blocking") => Heightmap::MotionBlocking,
                        Some("world-surface") => Heightmap::WorldSurface,
                        Some("ocean-floor") => Heightmap::OceanFloor,
                        _ => continue,
                    };
                    self.placements
                        .insert(target, (field("block"), heightmap));
                    continue;
                }
                Kind::DefaultDataComponent => {
                    let target = format!("{}|{}", field("item"), field("component"));
                    if !target_allowed(&entry.owner, &field("item"))
                        || !claimed_targets.insert((Kind::DefaultDataComponent, target))
                    {
                        continue;
                    }
                    let Ok(value) = serde_json::from_str(&field("value")) else {
                        continue;
                    };
                    let tag = horizon_client::scoreboard::json_to_tag(&value);
                    if horizon_protocol::item::custom::validate(&tag).is_ok() {
                        self.defaults
                            .entry(field("item"))
                            .or_default()
                            .insert(field("component"), tag);
                    }
                    continue;
                }
                Kind::BlockEntityBlock => {
                    let block = field("block");
                    if reg.blocks.contains_key(&block)
                        && reg
                            .ids("minecraft:block_entity_type")
                            .contains(&field("entity_type"))
                    {
                        if reg.block_entities.insert(block.clone()) {
                            self.added_blocks.push(block.clone());
                        }
                        let kind = field("entity_type");
                        let furnace = FurnaceKind::from_block(&kind).is_some();
                        if self.added_blocks.contains(&block)
                            && block
                                .split_once(':')
                                .is_some_and(|(ns, _)| ns == entry.owner && ns != "minecraft")
                            && (kind == "minecraft:chest" || furnace)
                        {
                            self.bindings
                                .insert(block, (kind, furnace && data["ticking"] == true));
                        }
                    }
                    continue;
                }
                Kind::CreativeTabContent => {
                    if tabs.len() < MAX_TAB_ADDITIONS
                        && let Some(position @ 0..=1024) = data["position"].as_u64()
                    {
                        tabs.push((field("tab"), field("item"), position));
                    }
                    continue;
                }
                Kind::PackFinder => {
                    let pack = field("pack");
                    if let Some((owner, name)) = pack.split_once(':')
                        && owner == entry.owner
                    {
                        self.packs.push((
                            data["priority"].as_i64().unwrap_or_default(),
                            format!("mod/{owner}/{name}"),
                            data["required"] == true,
                        ));
                    }
                    continue;
                }
                Kind::LootContextParam => {
                    if let Ok(kind) = serde_json::from_value(data["kind"].take()) {
                        Arc::make_mut(&mut self.loot_params).insert(entry.id, kind);
                    }
                    continue;
                }
                Kind::RecipeProperty => {
                    if let Ok(kind) = serde_json::from_value(data["value_kind"].take()) {
                        self.recipe_properties.insert(entry.id, kind);
                    }
                    continue;
                }
                Kind::StructureConversion => {
                    let source = field("source");
                    if target_allowed(&entry.owner, &source) && claimed_targets.insert((Kind::StructureConversion, source.clone())) {
                        Arc::make_mut(&mut self.conversions).insert(source, field("target"));
                    }
                    continue;
                }
            };
            let ids = &mut reg.by_registry.entry(registry.into()).or_default().ids;
            if let Err(i) = ids.binary_search(&entry.id) {
                ids.insert(i, entry.id.clone());
                self.added_ids.push((registry, entry.id));
            }
        }
        self.poi_limits = Arc::new(limits);
        self.packs.sort_by_key(|p| p.0);
        self.tables_dirty |= recipes != self.recipe_properties;
        if !tabs.is_empty() {
            self.creative_tabs = serde_json::to_vec(&tabs).ok().map(Arc::from);
        }
    }

    pub(super) fn changes_pack_tables(&self) -> bool {
        !self.recipe_properties.is_empty() || !self.packs.is_empty()
    }

    /// Validate the winning recipe, including resource roots without any packs.
    pub(super) fn filter_recipes(
        &self,
        root: &std::path::Path,
        files: &mut Vec<(String, Vec<Vec<u8>>)>,
    ) -> horizon_client::Result<()> {
        use horizon_client::crafting::{Recipes, recipe_id};
        if self.recipe_properties.is_empty() {
            return Ok(());
        }
        for (name, recipe) in Recipes::sources(root, &PackOverlay { files })? {
            let Some(properties) = recipe.get("horizon:properties") else {
                continue;
            };
            let valid = properties.as_object().is_some_and(|fields| {
                fields
                    .iter()
                    .all(|(id, value)| match self.recipe_properties.get(id) {
                        Some(ValueKind::Number) => value.is_number(),
                        Some(ValueKind::Flag) => value.is_boolean(),
                        Some(ValueKind::Text) => value.is_string(),
                        None => true,
                    })
            });
            if !valid {
                // All recipe readers honor a false load condition. Removing the
                // pack file instead would expose the overridden root recipe.
                let key = format!("recipe/{}", recipe_id(&name));
                let disabled =
                    br#"{"neoforge:conditions":[{"type":"neoforge:or","values":[]}]}"#.to_vec();
                if let Some((_, versions)) = files.iter_mut().find(|(path, _)| path == &key) {
                    versions.push(disabled);
                } else {
                    files.push((key, vec![disabled]));
                }
            }
        }
        Ok(())
    }

    pub(super) fn new_entity(&self, block: &str) -> Option<BlockEntity> {
        BlockEntity::for_block(&self.bindings.get(block)?.0)
    }

    pub(super) fn bind_tickers(&self, world: &mut World) {
        world
            .block_entities
            .set_registered_tickers(&self.ticking, |(x, y, z)| {
                world
                    .chunks
                    .get(&(x >> 4, z >> 4))
                    .map_or(world.air, |chunk| chunk.block(x & 15, y, z & 15))
                    .0
            });
    }

    pub(super) fn bind_states<'a>(&mut self, names: impl Iterator<Item = &'a str>) {
        if self.bindings.is_empty() {
            return;
        }
        for (state, name) in names.enumerate() {
            if let Some((kind, ticking)) = self.bindings.get(name) {
                Arc::make_mut(&mut self.entity_types).insert(state as u32, kind.clone());
                if *ticking {
                    Arc::make_mut(&mut self.ticking).insert(state as u32);
                }
            }
        }
    }

    pub(super) fn sync(&self, host: &mut super::lan::LanHost) {
        use horizon_protocol::packets::{configuration::CustomPayload, play::Clientbound};
        host.hub.bind_registered_entities(&self.entity_types);
        for guest in &mut host.hub.guests {
            if guest.reads_attachment_sync() && guest.creative_tabs != self.creative_tabs {
                guest.send(&Clientbound::CustomPayload(CustomPayload {
                    channel: TAB_CHANNEL.into(),
                    data: self.creative_tabs.as_deref().unwrap_or(b"[]").to_vec(),
                }));
                guest.creative_tabs.clone_from(&self.creative_tabs);
            }
        }
    }

    pub(super) fn cauldron(&self, block: &str, item: &str) -> Option<&str> {
        self.cauldrons.get(block)?.get(item).map(String::as_str)
    }

    /// A registered cauldron exchange that the item registry can resolve to a
    /// non-air output, ready for `cauldron::filled`.
    #[cfg(any(feature = "mods", test))]
    pub(super) fn cauldron_output<'a>(
        &'a self,
        block: &str,
        item: &str,
        items: &horizon_client::items::Items,
    ) -> Option<&'a str> {
        let output = self.cauldron(block, item)?;
        (output != "minecraft:air" && items.get(output).is_some()).then_some(output)
    }

    pub(super) fn default_component(&self, item: &str, component: &str) -> Option<&Tag> {
        self.defaults.get(item)?.get(component)
    }

    pub(super) fn name_component<'a>(&'a self, stack: &'a ItemStack, id: &str) -> Option<&'a Tag> {
        let data = stack.data();
        if let Some(value) = data.and_then(|d| d.other(id)) {
            return Some(value);
        }
        let value = self.default_component(&stack.item, id)?;
        if data.is_some_and(|d| d.other(&format!("!{id}")).is_some()) {
            return None;
        }
        match value {
            Tag::String(_) | Tag::Compound(_) | Tag::List(_) => Some(value),
            _ => None,
        }
    }

    pub(super) fn sync_pois(&self, data: &horizon_client::mobs::MobData) {
        data.registered_pois.replace(self.poi_kinds.clone());
    }

    pub(super) fn bind_pois(&self, world: &mut World) {
        if !Arc::ptr_eq(&world.poi_limits, &self.poi_limits) {
            // An unchanged section can gain or lose job sites after registration.
            if world.poi_limits != self.poi_limits {
                world.pois = Default::default();
            }
            world.poi_limits.clone_from(&self.poi_limits);
        }
    }

    pub(super) fn clear_pois(&self, data: &horizon_client::mobs::MobData) {
        data.registered_pois.replace(HashMap::new());
    }

    pub(super) fn poi(&self, block: &str, wanted: &[String]) -> Option<&str> {
        wanted.iter().find_map(|id| {
            let (key, registered) = self.pois.get_key_value(id)?;
            (registered == block).then_some(key.as_str())
        })
    }

    // Only open packs checked by register_mod_datapacks. Never resolve a guest path.
    pub(super) fn pack_finders(&self, refs: &[ModPackRef]) -> Vec<(ModPackRef, bool)> {
        self.packs
            .iter()
            .filter_map(|(_, id, required)| {
                let source = refs
                    .iter()
                    .find(|r| format!("mod/{}/{}", r.mod_id, r.pack) == *id)?;
                Some((source.clone(), *required))
            })
            .collect()
    }
}

fn target_allowed(owner: &str, target: &str) -> bool {
    target.split_once(':').is_none_or(|(namespace, _)| namespace == "minecraft" || namespace == owner)
}

/// A job-site profession index for a block that is not a vanilla job site:
/// the last vanilla slot, so a registered POI for a new block still gives a
/// villager a job (`Poi::Job`).
fn registration_job_index() -> u8 {
    horizon_client::mobs::villager::last_profession_index()
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_mods::ServerRegistrationEntry;
    use serde_json::json;

    #[test]
    fn table_reload_budget_keeps_dirty_changes_pending_for_one_second() {
        let now = std::time::Instant::now();
        let mut registrations = Registrations { tables_dirty: true, ..Default::default() };
        assert!(registrations.tables_reload_due(now));
        registrations.tables_reloaded(now);
        assert!(!registrations.tables_reload_due(now + std::time::Duration::from_millis(999)));
        assert!(registrations.tables_reload_due(now + std::time::Duration::from_secs(1)));
    }

    #[test]
    fn registration_targets_reject_foreign_namespaces_and_keep_first_vanilla_target() {
        assert!(!target_allowed("alpha", "beta:custom"));
        assert!(target_allowed("alpha", "minecraft:cauldron"));
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let mut first = entry(Kind::StructureConversion, "first", json!({"source":"minecraft:village_plains", "target":"alpha:target"}));
        first.owner = "alpha".into();
        let mut second = entry(Kind::StructureConversion, "second", json!({"source":"minecraft:village_plains", "target":"beta:target"}));
        second.owner = "beta".into();
        live.apply(ServerRegistrationSnapshot { entries: vec![first, second] }, &mut reg);
        assert_eq!(live.conversions.get("minecraft:village_plains").map(String::as_str), Some("alpha:target"));
    }

    fn entry(kind: Kind, id: &str, data: serde_json::Value) -> ServerRegistrationEntry {
        ServerRegistrationEntry {
            kind,
            id: format!("example:{id}"),
            owner: "example".into(),
            data: data.to_string(),
        }
    }

    #[test]
    fn registration_events_loot_param_checks_roll_kind_and_removal() {
        use horizon_world::loot::{LootData, LootRoll};
        let root = std::env::temp_dir().join(format!("horizon-reg-loot-{}", std::process::id()));
        let dir = root.join("data/minecraft/loot_table");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(root.join("items.json"), "{}").unwrap();
        std::fs::write(
            dir.join("test.json"),
            r#"{"pools":[{"rolls":1,
            "condition":{"type":"horizon:context_param","param":"example:luck","value":2},
            "entries":[{"type":"minecraft:item","name":"minecraft:stone"}]}]}"#,
        )
        .unwrap();
        let data = LootData::load(&root, &PackOverlay::NONE).unwrap();
        std::fs::remove_dir_all(root).unwrap();
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let drops = |live: &Registrations, luck| {
            let mut random = horizon_core::random::LegacyRandom::new(42);
            LootRoll {
                place: Default::default(),
                params: Some(live.loot_params.clone()),
            }
            .run(|| data.roll("minecraft:test", &mut random, luck, None, None))
        };
        for (kind, count) in [("number", 1), ("flag", 0), ("number", 1)] {
            let entries = vec![entry(Kind::LootContextParam, "luck", json!({"kind":kind}))];
            live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
            assert_eq!(drops(&live, 2.0).len(), count);
            assert!(drops(&live, 1.0).is_empty());
        }
        live.reset(&mut reg);
        assert!(drops(&live, 2.0).is_empty());

        use horizon_world::loot::{
            LootEntity, NativeLootContext, NativeLootLevel, NativeLootPlace, NativeLootTool,
            native_loot_condition,
        };
        let cases = [
            ("flag", json!(true)),
            ("text", json!("minecraft:overworld")),
            ("block", json!("minecraft:stone")),
            ("item", json!("minecraft:diamond_pickaxe")),
            ("entity", json!("minecraft:cow")),
        ];
        let entries = cases
            .iter()
            .map(|(kind, _)| entry(Kind::LootContextParam, kind, json!({"kind":kind})))
            .collect();
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        let place = NativeLootPlace {
            level: Some(NativeLootLevel {
                dimension: "minecraft:overworld".into(),
                raining: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        LootRoll {
            place: place.into(),
            params: Some(live.loot_params),
        }
        .run(|| {
            let cow = LootEntity::new("minecraft:cow");
            let ctx = NativeLootContext {
                entity: Some(&cow),
                tool: Some(NativeLootTool {
                    item: "minecraft:diamond_pickaxe".into(),
                    enchantments: vec![],
                }),
                block: Some("minecraft:stone"),
                place: horizon_world::loot::current_native_loot_place(),
                damage: None,
                player: None,
                luck: 0.0,
                biome: None,
                seed: 0,
            };
            for (kind, value) in cases {
                let mut condition = json!({"param":format!("example:{kind}"), "value":value});
                let mut holds = false;
                native_loot_condition("horizon:context_param", &condition, &ctx, &mut holds);
                assert!(holds, "{kind}");
                condition["value"] = json!(42);
                native_loot_condition("horizon:context_param", &condition, &ctx, &mut holds);
                assert!(!holds, "{kind}");
            }
        });
    }

    #[test]
    fn registration_events_loot_params_follow_server_level_and_registry() {
        use horizon_world::loot::{LootData, NativeLootLevel, bind_server_loot};
        let root = std::env::temp_dir().join(format!("horizon-reg-level-{}", std::process::id()));
        let dir = root.join("data/minecraft/loot_table");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(root.join("items.json"), "{}").unwrap();
        let table = json!({"pools":[{"rolls":1,
            "condition":{"type":"horizon:context_param","param":"example:dim","value":"minecraft:the_nether"},
            "entries":[{"type":"minecraft:item","name":"minecraft:stone"}]}]});
        std::fs::write(dir.join("test.json"), table.to_string()).unwrap();
        let data = LootData::load(&root, &PackOverlay::NONE).unwrap();
        std::fs::remove_dir_all(root).unwrap();
        let items = horizon_items::enchant::tests::sample_items();
        let drops = || {
            let mut random = horizon_core::random::LegacyRandom::new(42);
            (
                data.roll_split("minecraft:test", &mut random).len(),
                items.inline_loot_table(&table, &mut random).len(),
            )
        };
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let entries = vec![entry(Kind::LootContextParam, "dim", json!({"kind":"text"}))];
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        for (dimension, count) in [("minecraft:overworld", 0), ("minecraft:the_nether", 1)] {
            bind_server_loot(
                &live.loot_params,
                NativeLootLevel {
                    dimension: dimension.into(),
                    ..Default::default()
                },
            );
            assert_eq!(drops(), (count, count));
            assert_eq!(
                std::thread::scope(|s| s.spawn(drops).join().unwrap()),
                (0, 0)
            );
        }
        live.reset(&mut reg);
        assert_eq!(drops(), (0, 0));
    }

    #[test]
    fn registration_events_worker_container_rolls_restore_scope_and_expire() {
        use horizon_world::loot::{LootData, NativeLootLevel, ServerLoot};
        let root = std::env::temp_dir().join(format!("horizon-reg-worker-{}", std::process::id()));
        let dir = root.join("data/minecraft/loot_table");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(root.join("items.json"), "{}").unwrap();
        let table = json!({"pools":[{"rolls":1,
            "condition":{"type":"horizon:context_param","param":"example:rain","value":true},
            "entries":[{"type":"minecraft:item","name":"minecraft:stone"}]}]});
        std::fs::write(dir.join("test.json"), table.to_string()).unwrap();
        let data = LootData::load(&root, &PackOverlay::NONE).unwrap();
        std::fs::remove_dir_all(root).unwrap();
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let entries = vec![entry(
            Kind::LootContextParam,
            "rain",
            json!({"kind":"flag"}),
        )];
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        let wet = ServerLoot::new(
            &live.loot_params,
            NativeLootLevel {
                raining: true,
                ..Default::default()
            },
        );
        let dry = ServerLoot::new(&live.loot_params, NativeLootLevel::default());
        let roll = || {
            let mut slots = [None];
            horizon_client::structure_blocks::roll_container(
                &mut slots,
                Some(&data),
                "minecraft:test".into(),
                Some(42),
                (0, 64, 0),
                "minecraft:plains",
            );
            slots[0].is_some()
        };
        std::thread::scope(|s| {
            s.spawn(|| {
                assert!(!roll());
                wet.clone().run(|| {
                    assert!(roll());
                    assert!(!dry.run(roll));
                    assert!(roll());
                });
                assert!(!roll());
            })
            .join()
            .unwrap()
        });
        live.reset(&mut reg);
        assert!(!wet.run(roll));
    }

    #[test]
    fn registration_events_recipe_changes_refresh_only_changed_tables() {
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let snapshot = |kind: &str| ServerRegistrationSnapshot {
            entries: vec![entry(
                Kind::RecipeProperty,
                "hot",
                json!({"value_kind":kind}),
            )],
        };
        let root = std::env::temp_dir().join(format!("horizon-reg-refresh-{}", std::process::id()));
        let dir = root.join("data/minecraft/recipe");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("test.json"),
            r#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:stone"],"result":{"id":"minecraft:stone_slab"},"horizon:properties":{"example:hot":true}}"#,
        ).unwrap();
        let mut refresh = |snapshot| {
            live.apply(snapshot, &mut reg);
            if !std::mem::take(&mut live.tables_dirty) {
                return None;
            }
            let mut files = Vec::new();
            live.filter_recipes(&root, &mut files).unwrap();
            Some(
                horizon_client::crafting::Recipes::sources(&root, &PackOverlay { files: &files })
                    .unwrap()
                    .len(),
            )
        };
        assert_eq!(refresh(snapshot("flag")), Some(1));
        assert_eq!(refresh(snapshot("flag")), None);
        assert_eq!(refresh(snapshot("number")), Some(0));
        assert_eq!(refresh(ServerRegistrationSnapshot::default()), Some(1));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn registration_events_recipe_properties_gate_station_and_campfire_recipes() {
        use horizon_client::{crafting::Recipes, items::ItemStack, stations::StationRecipes};
        let root = std::env::temp_dir().join(format!("horizon-reg-recipe-{}", std::process::id()));
        std::fs::create_dir_all(root.join("data/minecraft/recipe")).unwrap();
        let items = horizon_items::enchant::tests::sample_items();
        let input = ItemStack::new("minecraft:stone", 1);
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let entries = ["number", "text", "flag"]
            .into_iter()
            .map(|kind| entry(Kind::RecipeProperty, kind, json!({"value_kind":kind})))
            .collect();
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        assert!(live.changes_pack_tables());
        let available = |live: &Registrations, properties| {
            let mut files = ["stonecutting", "campfire_cooking"].map(|kind| {
                let recipe = json!({"type":format!("minecraft:{kind}"),"ingredient":"minecraft:stone",
                    "result":{"id":"minecraft:stone_slab"},"horizon:properties":properties});
                (format!("recipe/example:{kind}"), vec![recipe.to_string().into_bytes()])
            }).to_vec();
            live.filter_recipes(&root, &mut files).unwrap();
            let overlay = PackOverlay { files: &files };
            let stations = StationRecipes::load(&root, &items, &overlay);
            let recipes = Recipes::load(&root, &items, &overlay).unwrap();
            (
                stations.stonecutter(&input).len(),
                recipes.cook("minecraft:campfire_cooking", &input).is_some(),
            )
        };
        assert_eq!(
            available(
                &live,
                json!({"example:number":2,"example:text":"hot","example:flag":true})
            ),
            (1, true)
        );
        for bad in [
            json!({"example:number":"2"}),
            json!({"example:text":3}),
            json!({"example:flag":1}),
        ] {
            assert_eq!(available(&live, bad), (0, false));
        }
        live.reset(&mut reg);
        assert!(!live.changes_pack_tables());
        assert_eq!(available(&live, json!({"example:flag":1})), (1, true));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn registration_events_recipe_properties_validate_root_and_winning_override() {
        use horizon_client::{
            crafting::Recipes, items::ItemStack, recipe_book::RecipeIndex, stations::StationRecipes,
        };
        let root = std::env::temp_dir().join(format!("horizon-reg-root-{}", std::process::id()));
        let dir = root.join("data/minecraft/recipe");
        std::fs::create_dir_all(&dir).unwrap();
        let items = horizon_items::enchant::tests::sample_items();
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let entries = vec![entry(
            Kind::RecipeProperty,
            "hot",
            json!({"value_kind":"flag"}),
        )];
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        let recipes = |hot: serde_json::Value| {
            ["crafting_shapeless", "stonecutting"].map(|kind| {
                let recipe = json!({"type":format!("minecraft:{kind}"),"ingredient":"minecraft:stone",
                    "ingredients":["minecraft:stone"],"result":{"id":"minecraft:stone_slab"},
                    "horizon:properties":{"example:hot":hot}});
                (kind, recipe.to_string().into_bytes())
            })
        };
        let check = |live: &Registrations, pack: Option<serde_json::Value>, expected| {
            let mut files = pack
                .into_iter()
                .flat_map(recipes)
                .map(|(name, data)| (format!("recipe/minecraft:{name}"), vec![data]))
                .collect();
            live.filter_recipes(&root, &mut files).unwrap();
            let overlay = PackOverlay { files: &files };
            let input = ItemStack::new("minecraft:stone", 1);
            let stations = StationRecipes::load(&root, &items, &overlay);
            assert_eq!(!stations.stonecutter(&input).is_empty(), expected);
            let grid = [Some(input), None, None, None];
            let crafting = Recipes::load(&root, &items, &overlay).unwrap();
            assert_eq!(crafting.craft(&grid, 2).is_some(), expected);
            assert_eq!(
                RecipeIndex::load(&root, &overlay).contains("minecraft:crafting_shapeless"),
                expected
            );
        };
        for (name, data) in recipes(json!(1)) {
            std::fs::write(dir.join(format!("{name}.json")), data).unwrap();
        }
        check(&live, None, false);
        check(&live, Some(json!(true)), true);
        for (name, data) in recipes(json!(false)) {
            std::fs::write(dir.join(format!("{name}.json")), data).unwrap();
        }
        check(&live, None, true);
        check(&live, Some(json!("false")), false);
        live.reset(&mut reg);
        check(&live, Some(json!("false")), true);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn registration_events_bulk_upgrade_persists_registered_structure() {
        use horizon_core::position::ChunkPos;
        use horizon_world::{
            compression::Compression,
            datafix::{CURRENT, files::write_dat, progress::UpgradeProgress},
            nbt::{Limits, NamedTag},
            region::{ChunkRecord, RegionFile, RegionWriter},
        };
        let root = std::env::temp_dir().join(format!("horizon-reg-upgrade-{}", std::process::id()));
        let region = root.join("dimensions/minecraft/overworld/region");
        std::fs::create_dir_all(&region).unwrap();
        let level = Tag::compound([("DataVersion", Tag::Int(CURRENT - 1))]);
        write_dat(&root.join("level.dat"), &Tag::compound([("Data", level)])).unwrap();
        let path = region.join("r.0.0.mca");
        let pos = ChunkPos::new(0, 0);
        let start = Tag::compound([("id", Tag::String("Village".into()))]);
        let starts = Tag::compound([("Village", start)]);
        let chunk = NamedTag {
            name: Default::default(),
            tag: Tag::compound([
                ("DataVersion", Tag::Int(2969)),
                ("structures", Tag::compound([("starts", starts)])),
            ]),
        };
        let record =
            ChunkRecord::from_nbt(&chunk, Compression::Zlib, 0, Limits::default()).unwrap();
        let mut writer = RegionWriter::create(&path).unwrap();
        writer.write(pos, &record).unwrap();
        writer.finish().unwrap();
        let mut live = Registrations::default();
        let entries = vec![entry(
            Kind::StructureConversion,
            "village",
            json!({"source":"minecraft:village","target":"example:town"}),
        )];
        live.apply(
            ServerRegistrationSnapshot { entries },
            &mut Registries::default(),
        );
        assert_eq!(
            horizon_client::save::older_world_version(&root),
            Some(i64::from(CURRENT - 1))
        );
        horizon_client::save::upgrade_older_world_with_conversions(
            &root,
            &UpgradeProgress::new(),
            &live.conversions,
        )
        .unwrap();
        assert_eq!(horizon_client::save::older_world_version(&root), None);
        let record = RegionFile::open(path).unwrap().read(pos).unwrap().unwrap();
        let saved = record.nbt(Limits::default()).unwrap().tag;
        assert_eq!(saved.get("DataVersion"), Some(&Tag::Int(CURRENT)));
        assert!(
            saved
                .get("structures")
                .unwrap()
                .get("starts")
                .unwrap()
                .get("example:town")
                .is_some()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn registration_events_convert_structure_starts_and_references_only_on_upgrade() {
        use horizon_world::{datafix::update_chunk_with_conversions, nbt::parse_snbt};
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let entries = vec![entry(
            Kind::StructureConversion,
            "village",
            json!({"source":"minecraft:village","target":"example:town"}),
        )];
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        let upgrade = |live: &Registrations, version| {
            let (mut chunk, _) = parse_snbt(r#"{DataVersion:2969,structures:{starts:{Village:{id:"Village"}},References:{Village:[L;5L]}}}"#).unwrap();
            *chunk.get_mut("DataVersion").unwrap() = Tag::Int(version);
            update_chunk_with_conversions(
                &mut chunk,
                "minecraft:overworld",
                None,
                2970,
                &live.conversions,
            );
            chunk.get("structures").unwrap().clone()
        };
        let result = upgrade(&live, 2969);
        assert_eq!(
            result
                .get("starts")
                .unwrap()
                .get("example:town")
                .unwrap()
                .get("id"),
            Some(&Tag::String("example:town".into()))
        );
        assert_eq!(
            result.get("References").unwrap().get("example:town"),
            Some(&Tag::LongArray(vec![5]))
        );
        assert!(
            upgrade(&live, 2970)
                .get("starts")
                .unwrap()
                .get("Village")
                .is_some()
        );
        live.reset(&mut reg);
        assert!(
            upgrade(&live, 2969)
                .get("starts")
                .unwrap()
                .get("minecraft:village_plains")
                .is_some()
        );
    }

    #[test]
    fn registration_events_update_server_lookups_and_restore_builtins() {
        let mut reg = Registries::default();
        let tests = "minecraft:test_instance";
        reg.by_registry
            .entry(tests.into())
            .or_default()
            .ids
            .push("minecraft:base".into());
        reg.blocks.insert("example:box".into(), vec![]);
        reg.by_registry
            .entry("minecraft:block_entity_type".into())
            .or_default()
            .ids
            .push("minecraft:chest".into());
        let mut live = Registrations::default();
        let entries = vec![
            entry(
                Kind::GameTest,
                "run",
                json!({"structure":"example:room","max_ticks":70,"required_successes":3}),
            ),
            entry(Kind::PoiType, "shop", json!({"block":"minecraft:stone"})),
            entry(
                Kind::CauldronInteraction,
                "wash",
                json!({"cauldron":"minecraft:cauldron","item":"minecraft:dirt","output":"minecraft:clay"}),
            ),
            entry(
                Kind::SpawnPlacement,
                "spawn",
                json!({"entity":"minecraft:cow","block":"minecraft:stone","heightmap":"ocean-floor"}),
            ),
            entry(
                Kind::BlockEntityBlock,
                "box",
                json!({"block":"example:box","entity_type":"minecraft:chest"}),
            ),
            entry(
                Kind::DefaultDataComponent,
                "item",
                json!({"item":"minecraft:stone","component":"example:color","value":"42"}),
            ),
        ];
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        assert_eq!(reg.ids(tests), ["example:run", "minecraft:base"]);
        let test = &live.tests["example:run"];
        assert!(test.block_based);
        assert_eq!(test.structure, "example:room");
        assert_eq!(
            (test.max_ticks, test.max_attempts, test.required_successes),
            (70, 3, 3)
        );
        let wanted = reg.ids("minecraft:point_of_interest_type");
        assert_eq!(live.poi("minecraft:stone", wanted), Some("example:shop"));
        assert_eq!(live.poi("minecraft:dirt", wanted), None);
        assert_eq!(
            live.cauldron("minecraft:cauldron", "minecraft:dirt"),
            Some("minecraft:clay")
        );
        assert_eq!(live.cauldron("minecraft:cauldron", "minecraft:stone"), None);
        assert_eq!(
            live.placements["minecraft:cow"],
            ("minecraft:stone".into(), Heightmap::OceanFloor)
        );
        assert!(reg.block_entities.contains("example:box"));
        assert!(
            live.default_component("minecraft:stone", "example:color")
                .is_some()
        );

        live.apply(ServerRegistrationSnapshot::default(), &mut reg);
        assert_eq!(reg.ids(tests), ["minecraft:base"]);
        assert!(!reg.block_entities.contains("example:box"));
        assert!(live.tests.is_empty() && live.placements.is_empty());
        assert_eq!(live.cauldron("minecraft:cauldron", "minecraft:dirt"), None);
        assert!(
            live.default_component("minecraft:stone", "example:color")
                .is_none()
        );
    }

    /// API 92: registered cauldron exchanges resolve only tray-known non-air
    /// outputs, and removal restores vanilla cauldron behavior.
    #[test]
    fn registration_events_cauldron_exchange_filters_outputs_and_removal_restores() {
        let root =
            std::env::temp_dir().join(format!("horizon-reg-cauldron-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("items.json"), r#"{"minecraft:clay":{}}"#).unwrap();
        let items = horizon_client::items::Items::catalog(&root, &PackOverlay::NONE).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let entries = vec![
            entry(
                Kind::CauldronInteraction,
                "clay",
                json!({"cauldron":"minecraft:cauldron","item":"minecraft:dirt","output":"minecraft:clay"}),
            ),
            entry(
                Kind::CauldronInteraction,
                "air",
                json!({"cauldron":"minecraft:water_cauldron","item":"minecraft:dirt","output":"minecraft:air"}),
            ),
            entry(
                Kind::CauldronInteraction,
                "unknown",
                json!({"cauldron":"minecraft:lava_cauldron","item":"minecraft:dirt","output":"example:no_such_item"}),
            ),
        ];
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        assert_eq!(
            live.cauldron_output("minecraft:cauldron", "minecraft:dirt", &items),
            Some("minecraft:clay")
        );
        assert_eq!(
            live.cauldron_output("minecraft:water_cauldron", "minecraft:dirt", &items),
            None
        );
        assert_eq!(
            live.cauldron_output("minecraft:lava_cauldron", "minecraft:dirt", &items),
            None
        );
        assert_eq!(
            live.cauldron_output("minecraft:cauldron", "minecraft:stone", &items),
            None
        );
        live.apply(ServerRegistrationSnapshot::default(), &mut reg);
        assert_eq!(
            live.cauldron_output("minecraft:cauldron", "minecraft:dirt", &items),
            None
        );
    }

    #[test]
    fn registration_events_display_names_follow_stack_patches_and_removal() {
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        for id in ["minecraft:custom_name", "minecraft:item_name"] {
            let mut stack = ItemStack::new("minecraft:stone", 1);
            let name = |live: &Registrations, stack: &ItemStack| {
                live.name_component(stack, id)
                    .map(|tag| horizon_client::component::name_text(tag).plain())
            };
            let snapshot = |value: &str| ServerRegistrationSnapshot {
                entries: vec![entry(
                    Kind::DefaultDataComponent,
                    "name",
                    json!({"item":"minecraft:stone","component":id,"value":value}),
                )],
            };
            live.apply(snapshot(r#"{"text":"registered"}"#), &mut reg);
            assert_eq!(name(&live, &stack).as_deref(), Some("registered"));
            assert!(stack.data().is_none());
            stack
                .data_mut()
                .set_other(id, Some(Tag::String("patch".into())));
            live.apply(snapshot(r#""replacement""#), &mut reg);
            assert_eq!(name(&live, &stack).as_deref(), Some("patch"));
            stack.data_mut().set_other(id, None);
            assert_eq!(name(&live, &stack).as_deref(), Some("replacement"));
            stack
                .data_mut()
                .set_other(&format!("!{id}"), Some(Tag::Byte(1)));
            assert_eq!(name(&live, &stack), None);
            stack.data_mut().set_other(&format!("!{id}"), None);
            live.apply(snapshot("42"), &mut reg);
            assert_eq!(name(&live, &stack), None);
            live.apply(snapshot(r#""back""#), &mut reg);
            live.reset(&mut reg);
            assert_eq!(name(&live, &stack), None);
        }
    }

    #[test]
    fn registration_events_refresh_cached_pois_in_each_level() {
        use crate::mobs::{MobData, villager_brain};
        use horizon_client::chunk::{Chunk, MIN_Y};
        use horizon_world::registry::BlockStateId;

        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let data = MobData::default();
        let mut chunk = Chunk::empty(0, 0);
        chunk.set(1, MIN_Y, 0, 1);
        let scan = |world: &World| {
            world.pois.get((0, 0, 0), &chunk.sections[0], |state| {
                let block = if state == 1 {
                    "example:bench"
                } else {
                    "minecraft:air"
                };
                villager_brain::classify_poi(block, None, &data)
            })
        };
        let mut levels = [
            World::new(BlockStateId(0), 0),
            World::new(BlockStateId(0), 0),
        ];
        for world in &levels {
            assert!(scan(world).is_empty());
        }
        let entries = vec![entry(
            Kind::PoiType,
            "work",
            json!({"block":"example:bench","ticket_count":1,"search_radius":16}),
        )];
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        live.sync_pois(&data);
        for world in &mut levels {
            live.bind_pois(world);
            assert!(matches!(&*scan(world), [(1, Poi::Job(_))]));
        }
        live.reset(&mut reg);
        live.clear_pois(&data);
        for world in &mut levels {
            live.bind_pois(world);
            assert!(scan(world).is_empty());
        }
    }

    #[test]
    fn registration_events_poi_capacity_radius_and_removal() {
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        let bell = || "minecraft:bell";
        let vanilla = (32, 48);
        for (tickets, radius) in [(2, 64), (0, 8)] {
            let entries = vec![entry(
                Kind::PoiType,
                "meeting",
                json!({"block":bell(),"ticket_count":tickets,"search_radius":radius}),
            )];
            live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
            let limits = &live.poi_limits;
            assert_eq!(limits.search_radius(48), radius.max(48));
            assert_eq!(limits.has_space(bell, vanilla, 1, 64 * 64), tickets == 2);
            assert!(!limits.has_space(bell, vanilla, 2, 1));
            assert!(!limits.has_space(bell, vanilla, 0, 65 * 65));
            assert!(!limits.has_space(|| "minecraft:barrel", (1, 48), 0, 49 * 49));
            assert_eq!(limits.has_space(bell, vanilla, 0, 1), tickets > 0);
        }
        live.apply(ServerRegistrationSnapshot::default(), &mut reg);
        assert!(live.poi_limits.has_space(bell, vanilla, 31, 48 * 48));
    }

    /// API 92: a registered POI type is what villager brains see for its
    /// block: a vanilla job site keeps its profession, a new block becomes a
    /// job site of its own, a registered bell overrides the built-in meeting
    /// point, and removal restores the built-in table.
    #[test]
    fn registration_events_poi_types_reach_villager_brain_and_removal_restores_builtin() {
        use crate::mobs::{MobData, villager, villager_brain};
        let mut reg = Registries::default();
        let mut live = Registrations::default();
        let data = MobData::default();
        let last = villager::last_profession_index();
        let entries = vec![
            entry(
                Kind::PoiType,
                "bench",
                json!({"block":"example:poi_bench","ticket_count":2,"search_radius":16}),
            ),
            entry(
                Kind::PoiType,
                "composter",
                json!({"block":"minecraft:composter","ticket_count":4,"search_radius":16}),
            ),
            entry(
                Kind::PoiType,
                "bell",
                json!({"block":"minecraft:bell","ticket_count":1,"search_radius":8}),
            ),
        ];
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        live.sync_pois(&data);
        use villager_brain::Poi;
        // A mod block is a job site of its own: a villager assigned there
        // takes a real profession (the registered POI's job).
        assert_eq!(
            villager_brain::classify_poi("example:poi_bench", None, &data),
            Some(Poi::Job(last))
        );
        // A vanilla job site keeps its profession even when registered.
        assert_eq!(
            villager_brain::classify_poi("minecraft:composter", None, &data),
            Some(Poi::Job(5))
        );
        // The registered type overrides the built-in type for its block.
        assert_eq!(
            villager_brain::classify_poi("minecraft:bell", None, &data),
            Some(Poi::Job(last))
        );
        // Built-ins without a registration still classify as before.
        assert_eq!(
            villager_brain::classify_poi("minecraft:red_bed", Some("head"), &data),
            Some(Poi::Home)
        );
        assert_eq!(
            villager_brain::classify_poi("minecraft:red_bed", Some("foot"), &data),
            None
        );
        assert_eq!(
            villager_brain::classify_poi("minecraft:barrel", None, &data),
            Some(Poi::Job(6))
        );
        assert_eq!(
            villager_brain::classify_poi("minecraft:stone", None, &data),
            None
        );
        // Removal restores the built-in table.
        live.apply(ServerRegistrationSnapshot::default(), &mut reg);
        live.sync_pois(&data);
        assert_eq!(
            villager_brain::classify_poi("example:poi_bench", None, &data),
            None
        );
        assert_eq!(
            villager_brain::classify_poi("minecraft:bell", None, &data),
            Some(Poi::Meeting)
        );
        assert_eq!(
            villager_brain::classify_poi("minecraft:composter", None, &data),
            Some(Poi::Job(5))
        );
    }

    #[test]
    fn registration_events_rebind_loaded_furnace_tickers() {
        use horizon_client::{block_entities::Ticking, chunk::Chunk};
        use horizon_world::registry::BlockStateId;
        let mut reg = Registries::default();
        let block = "example:kiln";
        reg.blocks.insert(block.into(), vec![]);
        reg.by_registry
            .entry("minecraft:block_entity_type".into())
            .or_default()
            .ids
            .push("minecraft:furnace".into());
        let mut live = Registrations::default();
        let mut world = World::new(BlockStateId(0), 0);
        let mut chunk = Chunk::empty(0, 0);
        chunk.set(1, 2, 3, 1);
        chunk.set(2, 2, 3, 2);
        world.chunks.insert((0, 0), Arc::new(chunk));
        world
            .block_entities
            .set_states(vec![Ticking::No, Ticking::No, Ticking::Yes]);
        let vanilla = (2, 2, 3);
        let kiln = (1, 2, 3);
        world.block_entities.insert(
            vanilla,
            BlockEntity::for_block("minecraft:furnace").unwrap(),
        );
        for ticking in [false, true, false, true] {
            let entries = vec![entry(
                Kind::BlockEntityBlock,
                "kiln",
                json!({"block":block,"entity_type":"minecraft:furnace","ticking":ticking}),
            )];
            live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
            live.bind_states(["minecraft:air", block, "minecraft:furnace"].into_iter());
            if world.block_entities.get(&kiln).is_none() {
                world
                    .block_entities
                    .insert(kiln, live.new_entity(block).unwrap());
            }
            live.bind_tickers(&mut world);
            let slots = world.block_entity_tickers();
            assert_eq!(slots[0].0, vanilla);
            assert_eq!(slots.iter().any(|s| s.0 == kiln), ticking);
        }
        live.apply(ServerRegistrationSnapshot::default(), &mut reg);
        live.bind_tickers(&mut world);
        assert!(live.new_entity(block).is_none());
        assert_eq!(world.block_entity_tickers().len(), 1);
        assert!(matches!(
            world.block_entities.get(&kiln),
            Some(BlockEntity::Furnace(_))
        ));
    }

    #[test]
    fn registration_events_pack_finders_control_worldgen_at_open() {
        use super::super::{
            functions::pack_stack,
            world_loading::{level_shapes, worldgen_overrides_of},
        };
        use horizon_client::chunk::LevelShape;
        let archive =
            std::env::temp_dir().join(format!("horizon-worldgen92-{}", std::process::id()));
        let world = archive.join("world");
        let refs = [("low", 256), ("high", 512), ("gated", 768)].map(|(name, height)| {
            let root = archive.join("datapacks").join(name);
            let types = root.join("data/minecraft/dimension_type");
            std::fs::create_dir_all(&types).unwrap();
            let meta = if name == "gated" {
                json!({"features":{"enabled":["example:experimental"]}})
            } else {
                json!({})
            };
            std::fs::write(root.join("pack.mcmeta"), meta.to_string()).unwrap();
            std::fs::write(
                types.join(if name == "gated" {
                    "the_end.json"
                } else {
                    "overworld.json"
                }),
                json!({"min_y":0,"height":height,"logical_height":height,"has_skylight":true})
                    .to_string(),
            )
            .unwrap();
            ModPackRef {
                mod_id: "example".into(),
                pack: name.into(),
                archive: archive.clone(),
            }
        });
        let mut live = Registrations::default();
        let entries =
            [("high", 2), ("low", 1), ("gated", 3), ("undeclared", 4)].map(|(id, priority)| {
                entry(
                    Kind::PackFinder,
                    id,
                    json!({"pack":format!("example:{id}"),"priority":priority,"required":true}),
                )
            });
        let mut reg = Registries::default();
        live.apply(
            ServerRegistrationSnapshot {
                entries: entries.into(),
            },
            &mut reg,
        );
        let open = |live: &Registrations, features: &[String]| {
            let stack = pack_stack(&world, &world, true, features, &live.pack_finders(&refs));
            let (overrides, warnings) = worldgen_overrides_of(&world, &stack);
            assert!(warnings.is_empty(), "{warnings:?}");
            level_shapes(&overrides)
        };
        let shapes = open(&live, &[]);
        assert_eq!(shapes.get("minecraft:overworld").height, 512);
        assert_eq!(shapes.get("minecraft:the_end"), LevelShape::END);
        assert_eq!(
            open(&live, &["example:experimental".into()])
                .get("minecraft:the_end")
                .height,
            768
        );
        live.reset(&mut reg);
        assert_eq!(
            open(&live, &[]).get("minecraft:overworld"),
            LevelShape::OVERWORLD
        );
        std::fs::remove_dir_all(archive).unwrap();
    }

    /// The API 92 fixture in an open world, through the server's own path: its
    /// pack reaches only chunks not generated yet. Taking the finder back
    /// (`remove`) restores vanilla for later chunks; a crash (`trap`) doesn't.
    #[cfg(feature = "mods")]
    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn registration_events_pack_finders_reach_new_chunks_of_an_open_world() {
        use super::super::{
            Dim, execution_role::ExecutionRole, server_mods::engine_test_support::server_game_with,
            world_loading::WorldRequest,
        };
        use horizon_client::{chunk::Chunk, datapack::set_mod_packs};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let built = std::process::Command::new(env!("CARGO"))
            .current_dir(root.join("fixtures/ports/server-registration-events"))
            .args(["run", "--offline", "--quiet", "--manifest-path"])
            .arg(root.join("Cargo.toml"))
            .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
            .output()
            .unwrap();
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let package = std::path::PathBuf::from(
            std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()),
        )
        .join("horizon-mod/registration92.hmod");
        let resources =
            std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
        let scratch = std::env::temp_dir().join(format!("horizon-finder92-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        // The vanilla noise settings with diamond blocks for stone.
        let bundle = std::fs::read(resources.join("worldgen/settings.json")).unwrap();
        let bundle: serde_json::Value = serde_json::from_slice(&bundle).unwrap();
        let mut noise = bundle["minecraft:overworld"].clone();
        if let Some(text) = noise.as_str() {
            noise = serde_json::from_str(text).unwrap();
        }
        noise["default_block"] = "minecraft:diamond_block".into();
        let pack = scratch.join("datapacks/default_pack");
        let folder = pack.join("data/minecraft/worldgen/noise_settings");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(pack.join("pack.mcmeta"), "{}").unwrap();
        std::fs::write(folder.join("overworld.json"), noise.to_string()).unwrap();

        for ending in ["remove", "trap"] {
            let world = scratch.join(ending);
            std::fs::create_dir_all(&world).unwrap();
            // The fixture's finder is optional: the world has its pack on.
            std::fs::write(
                world.join("datapacks.json"),
                json!({"enabled":["mod/registration92/default_pack"]}).to_string(),
            )
            .unwrap();
            let mut game = server_game_with(
                ExecutionRole::IntegratedServer,
                std::slice::from_ref(&package),
            );
            set_mod_packs(Vec::new());
            let mut request = WorldRequest::new(ending, None, Some(92), true, None).unwrap();
            request.save_root = world;
            game.load_world(request).unwrap();
            let diamond = game.pack.assets.registry;
            let diamond = diamond.default_state("minecraft:diamond_block").unwrap().0;
            let diamonds = |chunk: &Chunk| {
                (0..4096)
                    .filter(|i| chunk.get(i & 15, 16 + (i >> 8), (i >> 4) & 15) == diamond)
                    .count()
            };
            let generate = |game: &mut Game, center: (i32, i32)| {
                game.streaming.radius = 1;
                game.streaming.center = center;
                let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
                while !game.world.chunks.contains_key(&center) {
                    assert!(std::time::Instant::now() < until, "{center:?} never came");
                    game.streaming.update(&mut game.world);
                    game.streaming.wait(std::time::Duration::from_millis(5));
                }
                game.world.chunks[&center].clone()
            };
            let before = generate(&mut game, (0, 0));
            assert_eq!(diamonds(&before), 0);
            // A second level, open beside the one in place.
            let back = game.enter_command_level(Dim::Nether).unwrap();
            let nether = game.end.locator().unwrap();
            game.enter_command_level(back).unwrap();

            set_mod_packs(vec![ModPackRef {
                mod_id: "registration92".into(),
                pack: "default_pack".into(),
                archive: scratch.clone(),
            }]);
            // The mod's registrations arrive with the world open.
            game.show_mod_output();
            assert!(game.mods.registrations.worldgen_dirty);
            let save = game.save.clone();
            game.apply_worldgen_changes();
            assert!(!game.mods.registrations.worldgen_dirty);
            assert!(Arc::ptr_eq(&save, &game.save), "one save for each level");
            let after = game.world.chunks[&(0, 0)].clone();
            assert!(Arc::ptr_eq(&before, &after), "a loaded chunk was replaced");
            // Beside the old chunks, whose border was decorated before, then past them.
            generate(&mut game, (2, 0));
            let kept = &game.world.chunks[&(1, 0)];
            assert_eq!(diamonds(kept), 0, "an old chunk changed");
            assert!(diamonds(&generate(&mut game, (40, 0))) > 1000);
            game.enter_command_level(Dim::Nether).unwrap();
            assert!(!Arc::ptr_eq(&nether, &game.end.locator().unwrap()));
            game.enter_command_level(back).unwrap();

            let player = horizon_mods::ServerPlayer {
                id: "engine".into(),
                name: "Engine".into(),
                dimension: "minecraft:overworld".into(),
                x: 0.,
                y: 64.,
                z: 0.,
                game_mode: horizon_mods::GameMode::Survival,
                health: 20.,
            };
            game.mods
                .mods
                .server_command(&player, &format!("reg92 {ending}"));
            game.show_mod_output();
            assert!(game.mods.registrations.packs.is_empty());
            assert!(game.mods.registrations.worldgen_dirty);
            game.apply_worldgen_changes();
            let last = diamonds(&generate(&mut game, (80, 0)));
            if ending == "remove" {
                assert_eq!(last, 0, "the pack outlived its finder");
            } else {
                assert!(last > 1000, "a crash changed the world's terrain");
            }
        }
        set_mod_packs(Vec::new());
        std::fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn registration_events_pack_finders_respect_owner_priority_and_required() {
        let mut live = Registrations::default();
        let finder = |id, pack: &str, priority, required| {
            entry(
                Kind::PackFinder,
                id,
                json!({"pack":pack,"priority":priority,"required":required}),
            )
        };
        let entries = vec![
            finder("a", "example:last", 5, true),
            finder("b", "foreign:other", 0, true),
            finder("c", "example:first", -1, true),
            finder("d", "example:optional", 1, false),
        ];
        live.apply(
            ServerRegistrationSnapshot { entries },
            &mut Registries::default(),
        );
        let archive = std::env::temp_dir().join(format!("horizon-pack92-{}", std::process::id()));
        let refs = ["first", "last", "optional", "other"].map(|name| {
            let root = archive.join("datapacks").join(name);
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join("pack.mcmeta"), "{}").unwrap();
            ModPackRef {
                mod_id: if name == "other" {
                    "foreign"
                } else {
                    "example"
                }
                .into(),
                pack: name.into(),
                archive: archive.clone(),
            }
        });
        let world = archive.join("world");
        let stack = super::super::functions::pack_stack(
            &world,
            &world,
            true,
            &[],
            &live.pack_finders(&refs),
        );
        assert_eq!(
            stack
                .packs
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>(),
            [
                "mod/example/first",
                "mod/example/optional",
                "mod/example/last"
            ]
        );
        assert_eq!(stack.enabled, ["mod/example/first", "mod/example/last"]);
        std::fs::remove_dir_all(archive).unwrap();
    }

    /// API 92: a registered spawn placement changes what
    /// `SpawnPlacements.isSpawnPositionOk` accepts for its entity type,
    /// without affecting other types, and removal restores built-in checks.
    #[test]
    fn registration_events_spawn_placement_changes_spawn_check_and_removal_restores() {
        use crate::blocks::{BlockFacts, Fluid, RenderShape, Sounds, StateFacts};
        use crate::mobs::{
            MobData, Species,
            spawn_rules::{Dimension, SpawnLevel, SpawnPlacements, is_spawn_position_ok},
        };
        use horizon_world::registry::BlockStateId;
        use std::sync::Arc;

        fn facts(name: &str, full_collision: bool) -> StateFacts {
            StateFacts {
                name: name.into(),
                emission: 0,
                dampening: 0,
                skylight_down: !full_collision,
                shape_occlusion: full_collision,
                can_occlude: full_collision,
                solid_render: full_collision,
                hardness: 1.0,
                requires_tool: false,
                replaceable: false,
                random_ticks: false,
                block_entity: false,
                render_shape: RenderShape::Model,
                full_collision,
                friction: 0.6,
                explosion_resistance: 1.0,
                item: name.into(),
                sounds: Sounds {
                    volume: 1.0,
                    pitch: 1.0,
                    break_sound: "".into(),
                    step: "".into(),
                    place: "".into(),
                    hit: "".into(),
                    fall: "".into(),
                },
                fluid: Fluid::None,
                fluid_level: 0,
                fluid_falling: false,
                waterlogged: false,
                random_offset: false,
                outline_offset: false,
                legacy_solid: full_collision,
                sturdy_full: if full_collision { 63 } else { 0 },
                classes: Arc::new([]),
                outline: Arc::new([]),
                outline_edges: Arc::new([]),
                map_color: 0,
            }
        }
        let facts = BlockFacts {
            states: vec![
                facts("minecraft:air", false),
                facts("example:pad", true),
                facts("minecraft:stone", true),
            ],
            air: BlockStateId(0),
            woods: Default::default(),
        };
        let data = MobData::fallback(&facts);
        struct Level<'a> {
            facts: &'a BlockFacts,
            data: &'a MobData,
            floor: BlockStateId,
            placements: Option<&'a SpawnPlacements>,
        }
        impl SpawnLevel for Level<'_> {
            fn registered_placements(&self) -> Option<&SpawnPlacements> {
                self.placements
            }
            fn state(&self, _: i32, y: i32, _: i32) -> BlockStateId {
                if y == 0 { self.floor } else { BlockStateId(0) }
            }
            fn facts(&self) -> &BlockFacts {
                self.facts
            }
            fn mob_data(&self) -> &MobData {
                self.data
            }
            fn block_tag(&self, _: &str, _: &str) -> bool {
                false
            }
            fn biome_tag(&self, _: &str, _: i32, _: i32, _: i32) -> bool {
                false
            }
            fn sky_light(&self, _: i32, _: i32, _: i32) -> i32 {
                15
            }
            fn block_light(&self, _: i32, _: i32, _: i32) -> i32 {
                0
            }
            fn sky_darken(&self) -> i32 {
                0
            }
            fn thundering(&self) -> bool {
                false
            }
            fn sea_level(&self) -> i32 {
                63
            }
            fn world_surface(&self, _: i32, _: i32) -> i32 {
                1
            }
            fn peaceful(&self) -> bool {
                false
            }
            fn dimension(&self) -> Dimension {
                Dimension::Overworld
            }
            fn surface_slime_chance(&self, _: i32, _: i32, _: i32) -> f32 {
                0.0
            }
            fn world_seed(&self) -> i64 {
                0
            }
            fn player_near(&self, _: f64, _: f64, _: f64, _: f64) -> bool {
                false
            }
        }
        let mut live = Registrations::default();
        let mut reg = Registries::default();
        // Built-in placement accepts a full-collision pad for both cows and sheep.
        let check = |placements: &SpawnPlacements| {
            let l = Level {
                facts: &facts,
                data: &data,
                floor: BlockStateId(1),
                placements: (!placements.is_empty()).then_some(placements),
            };
            (
                is_spawn_position_ok(Species::Cow, &l, 0, 1, 0),
                is_spawn_position_ok(Species::Sheep, &l, 0, 1, 0),
            )
        };
        assert_eq!(check(&live.placements), (true, true));
        let entries = vec![entry(
            Kind::SpawnPlacement,
            "cow_pad",
            json!({"entity":"minecraft:cow","block":"minecraft:stone","heightmap":"ocean-floor"}),
        )];
        live.apply(ServerRegistrationSnapshot { entries }, &mut reg);
        // Cow now requires stone below; the pad floor fails, a stone floor passes.
        let l = Level {
            facts: &facts,
            data: &data,
            floor: BlockStateId(1),
            placements: Some(&live.placements),
        };
        assert!(!is_spawn_position_ok(Species::Cow, &l, 0, 1, 0));
        assert!(is_spawn_position_ok(Species::Sheep, &l, 0, 1, 0));
        let stone = Level {
            facts: &facts,
            data: &data,
            floor: BlockStateId(2),
            placements: Some(&live.placements),
        };
        assert!(is_spawn_position_ok(Species::Cow, &stone, 0, 1, 0));
        // A second empty block above the floor is still required.
        struct Blocked<'a>(&'a Level<'a>);
        impl SpawnLevel for Blocked<'_> {
            fn registered_placements(&self) -> Option<&SpawnPlacements> {
                self.0.registered_placements()
            }
            fn state(&self, x: i32, y: i32, z: i32) -> BlockStateId {
                if y == 1 {
                    BlockStateId(1)
                } else {
                    self.0.state(x, y, z)
                }
            }
            fn facts(&self) -> &BlockFacts {
                self.0.facts()
            }
            fn mob_data(&self) -> &MobData {
                self.0.mob_data()
            }
            fn block_tag(&self, t: &str, b: &str) -> bool {
                self.0.block_tag(t, b)
            }
            fn biome_tag(&self, t: &str, x: i32, y: i32, z: i32) -> bool {
                self.0.biome_tag(t, x, y, z)
            }
            fn sky_light(&self, x: i32, y: i32, z: i32) -> i32 {
                self.0.sky_light(x, y, z)
            }
            fn block_light(&self, x: i32, y: i32, z: i32) -> i32 {
                self.0.block_light(x, y, z)
            }
            fn sky_darken(&self) -> i32 {
                self.0.sky_darken()
            }
            fn thundering(&self) -> bool {
                self.0.thundering()
            }
            fn sea_level(&self) -> i32 {
                self.0.sea_level()
            }
            fn world_surface(&self, x: i32, z: i32) -> i32 {
                self.0.world_surface(x, z)
            }
            fn peaceful(&self) -> bool {
                self.0.peaceful()
            }
            fn dimension(&self) -> Dimension {
                self.0.dimension()
            }
            fn surface_slime_chance(&self, x: i32, y: i32, z: i32) -> f32 {
                self.0.surface_slime_chance(x, y, z)
            }
            fn world_seed(&self) -> i64 {
                self.0.world_seed()
            }
            fn player_near(&self, x: f64, y: f64, z: f64, d: f64) -> bool {
                self.0.player_near(x, y, z, d)
            }
        }
        assert!(!is_spawn_position_ok(
            Species::Cow,
            &Blocked(&stone),
            0,
            1,
            0
        ));
        // Removal restores the built-in check for the pad floor.
        live.apply(ServerRegistrationSnapshot::default(), &mut reg);
        assert_eq!(check(&live.placements), (true, true));
    }

    #[test]
    fn registration_events_spawn_placement_heightmap_affects_top_non_colliding() {
        use crate::blocks::{BlockFacts, Fluid, RenderShape, Sounds, StateFacts};
        use crate::mobs::{
            MobData,
            spawn_rules::{Dimension, SpawnLevel, SpawnPlacements},
            spawn_selection::{self, Heightmap, NaturalLevel},
        };
        use horizon_world::registry::BlockStateId;
        use std::collections::HashMap;
        use std::sync::Arc;

        fn facts(name: &str, full_collision: bool) -> StateFacts {
            StateFacts {
                name: name.into(),
                emission: 0,
                dampening: 0,
                skylight_down: !full_collision,
                shape_occlusion: full_collision,
                can_occlude: full_collision,
                solid_render: full_collision,
                hardness: 1.0,
                requires_tool: false,
                replaceable: false,
                random_ticks: false,
                block_entity: false,
                render_shape: RenderShape::Model,
                full_collision,
                friction: 0.6,
                explosion_resistance: 1.0,
                item: name.into(),
                sounds: Sounds {
                    volume: 1.0,
                    pitch: 1.0,
                    break_sound: "".into(),
                    step: "".into(),
                    place: "".into(),
                    hit: "".into(),
                    fall: "".into(),
                },
                fluid: Fluid::None,
                fluid_level: 0,
                fluid_falling: false,
                waterlogged: false,
                random_offset: false,
                outline_offset: false,
                legacy_solid: full_collision,
                sturdy_full: if full_collision { 63 } else { 0 },
                classes: Arc::new([]),
                outline: Arc::new([]),
                outline_edges: Arc::new([]),
                map_color: 0,
            }
        }
        let bf = BlockFacts {
            states: vec![facts("minecraft:air", false)],
            air: BlockStateId(0),
            woods: Default::default(),
        };
        let data = MobData::fallback(&bf);

        struct Level<'a> {
            data: &'a MobData,
            facts: &'a BlockFacts,
            placements: Option<&'a SpawnPlacements>,
        }
        impl SpawnLevel for Level<'_> {
            fn registered_placements(&self) -> Option<&SpawnPlacements> {
                self.placements
            }
            fn state(&self, _: i32, _: i32, _: i32) -> BlockStateId {
                BlockStateId(0)
            }
            fn facts(&self) -> &BlockFacts {
                self.facts
            }
            fn mob_data(&self) -> &MobData {
                self.data
            }
            fn block_tag(&self, _: &str, _: &str) -> bool {
                false
            }
            fn biome_tag(&self, _: &str, _: i32, _: i32, _: i32) -> bool {
                false
            }
            fn sky_light(&self, _: i32, _: i32, _: i32) -> i32 {
                15
            }
            fn block_light(&self, _: i32, _: i32, _: i32) -> i32 {
                0
            }
            fn sky_darken(&self) -> i32 {
                0
            }
            fn thundering(&self) -> bool {
                false
            }
            fn sea_level(&self) -> i32 {
                63
            }
            fn world_surface(&self, _: i32, _: i32) -> i32 {
                1
            }
            fn peaceful(&self) -> bool {
                false
            }
            fn dimension(&self) -> Dimension {
                Dimension::Overworld
            }
            fn surface_slime_chance(&self, _: i32, _: i32, _: i32) -> f32 {
                0.0
            }
            fn world_seed(&self) -> i64 {
                0
            }
            fn player_near(&self, _: f64, _: f64, _: f64, _: f64) -> bool {
                false
            }
        }
        impl NaturalLevel for Level<'_> {
            fn min_y(&self) -> i32 {
                0
            }
            fn max_y(&self) -> i32 {
                256
            }
            fn ambient_light(&self) -> f32 {
                0.0
            }
            fn has_ceiling(&self) -> bool {
                false
            }
            fn mob_type(&self, _: &str) -> Option<spawn_selection::MobType> {
                None
            }
            fn biome_spawns(
                &self,
                _: i32,
                _: i32,
                _: i32,
            ) -> Option<&HashMap<String, Vec<crate::biome::SpawnEntry>>> {
                None
            }
            fn spawn_cost(
                &self,
                _: &str,
                _: i32,
                _: i32,
                _: i32,
            ) -> Option<spawn_selection::SpawnCost> {
                None
            }
            fn creature_probability(&self, _: i32, _: i32, _: i32) -> f32 {
                0.0
            }
            fn structures_at(
                &self,
                _: i32,
                _: i32,
                _: i32,
                _: &dyn Fn(&str) -> bool,
            ) -> Vec<spawn_selection::StructureAt> {
                vec![]
            }
            fn structure_spawns(&self) -> &spawn_selection::StructureSpawns {
                Box::leak(Box::new(spawn_selection::StructureSpawns::default()))
            }
            fn nearest_player_positions(&self) -> &[[f64; 3]] {
                &[]
            }
            fn respawn(&self) -> Option<[i32; 3]> {
                None
            }
            fn can_spawn_in_chunk(&self, _: i32, _: i32) -> bool {
                true
            }
            fn no_collision(&self, _: horizon_core::geometry::Aabb) -> bool {
                true
            }
            fn unobstructed(&self, _: horizon_core::geometry::Aabb) -> bool {
                true
            }
            fn spawn_mobs(&self) -> bool {
                true
            }
            fn heightmap(&self, kind: Heightmap, _: i32, _: i32) -> i32 {
                match kind {
                    Heightmap::OceanFloor => 7,
                    _ => 12,
                }
            }
            fn pathfindable_land(&self, _: i32, _: i32, _: i32) -> bool {
                false
            }
        }

        let none_level = Level {
            data: &data,
            facts: &bf,
            placements: None,
        };
        let without = spawn_selection::top_non_colliding(&none_level, "minecraft:cow", 0, 0);

        let mut map: SpawnPlacements = HashMap::new();
        map.insert(
            "minecraft:cow".into(),
            ("minecraft:stone".into(), Heightmap::OceanFloor),
        );
        let with_level = Level {
            data: &data,
            facts: &bf,
            placements: Some(&map),
        };
        let with = spawn_selection::top_non_colliding(&with_level, "minecraft:cow", 0, 0);

        assert_ne!(without, with);
    }
}
