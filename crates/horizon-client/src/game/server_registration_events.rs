//! API 92. Rebuild server-local lookups from the surviving mods after dispatch.
use super::{Game, test_instances::TestDef};
use horizon_client::{
    command::Registries,
    containers::{BlockEntity, FurnaceKind},
    creative::{MAX_TAB_ADDITIONS, TAB_CHANNEL},
    datapack::{DataPack, ModPackRef},
    mobs::{spawn_rules::SpawnPlacements, spawn_selection::Heightmap},
};
use horizon_mods::{RegistrationKind as Kind, ServerRegistrationSnapshot};
use horizon_world::nbt::Tag;
use std::{collections::{HashMap, HashSet}, sync::Arc};

#[derive(Default)]
pub(super) struct Registrations {
    pub(super) tests: HashMap<String, TestDef>,
    pub(super) placements: SpawnPlacements,
    creative_tabs: Option<Arc<[u8]>>,
    cauldrons: HashMap<String, HashMap<String, String>>,
    pois: HashMap<String, String>,
    defaults: HashMap<String, HashMap<String, Tag>>,
    pub(super) packs: Vec<(i64, String, bool)>,
    added_ids: Vec<(&'static str, String)>,
    added_blocks: Vec<String>,
    bindings: HashMap<String, (String, bool)>,
    pub(super) entity_types: Arc<HashMap<u32, String>>,
    pub(super) ticking: Arc<HashSet<u32>>,
}

impl Registrations {
    pub(super) fn reset(&mut self, reg: &mut Registries) {
        for (registry, id) in &self.added_ids {
            if let Some(entry) = reg.by_registry.get_mut(*registry) {
                entry.ids.retain(|key| key != id);
            }
        }
        for block in &self.added_blocks {
            reg.block_entities.remove(block);
        }
        *self = Self::default();
    }

    pub(super) fn apply(&mut self, snapshot: ServerRegistrationSnapshot, reg: &mut Registries) {
        self.reset(reg);
        let mut tabs = Vec::new();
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
                    self.pois.insert(entry.id.clone(), field("block"));
                    "minecraft:point_of_interest_type"
                }
                Kind::CauldronInteraction => {
                    self.cauldrons
                        .entry(field("cauldron"))
                        .or_default()
                        .insert(field("item"), field("output"));
                    continue;
                }
                Kind::SpawnPlacement => {
                    let heightmap = match data["heightmap"].as_str() {
                        Some("motion-blocking") => Heightmap::MotionBlocking,
                        Some("world-surface") => Heightmap::WorldSurface,
                        Some("ocean-floor") => Heightmap::OceanFloor,
                        _ => continue,
                    };
                    self.placements
                        .insert(field("entity"), (field("block"), heightmap));
                    continue;
                }
                Kind::DefaultDataComponent => {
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
                            && block.split_once(':').is_some_and(|(ns, _)| ns == entry.owner && ns != "minecraft")
                            && (kind == "minecraft:chest" || furnace)
                        {
                            self.bindings.insert(block, (kind, furnace && data["ticking"] == true));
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
                _ => continue,
            };
            let ids = &mut reg.by_registry.entry(registry.into()).or_default().ids;
            if let Err(i) = ids.binary_search(&entry.id) {
                ids.insert(i, entry.id.clone());
                self.added_ids.push((registry, entry.id));
            }
        }
        self.packs.sort_by_key(|p| p.0);
        if !tabs.is_empty() {
            self.creative_tabs = serde_json::to_vec(&tabs).ok().map(Arc::from);
        }
    }

    pub(super) fn new_entity(&self, block: &str) -> Option<BlockEntity> {
        BlockEntity::for_block(&self.bindings.get(block)?.0)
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

    pub(super) fn default_component(&self, item: &str, component: &str) -> Option<&Tag> {
        self.defaults.get(item)?.get(component)
    }

    pub(super) fn poi(&self, block: &str, wanted: &[String]) -> Option<&str> {
        wanted.iter().find_map(|id| {
            let (key, registered) = self.pois.get_key_value(id)?;
            (registered == block).then_some(key.as_str())
        })
    }

    // Only open packs checked by register_mod_datapacks. Never resolve a guest path.
    pub(super) fn discover(
        &self,
        refs: &[ModPackRef],
        packs: &mut Vec<DataPack>,
        features: &[String],
    ) {
        for (_, id, _) in &self.packs {
            if !packs.iter().any(|p| &p.id == id)
                && let Some(r) = refs
                    .iter()
                    .find(|r| format!("mod/{}/{}", r.mod_id, r.pack) == *id)
                && let Some(pack) = DataPack::from_mod(r)
                && pack.features().iter().all(|f| features.contains(f))
            {
                packs.push(pack);
            }
        }
    }

    pub(super) fn enable_required(&self, packs: &[DataPack], enabled: &mut Vec<String>) {
        for (_, id, required) in &self.packs {
            if *required && packs.iter().any(|p| &p.id == id) && !enabled.contains(id) {
                enabled.push(id.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_mods::ServerRegistrationEntry;
    use serde_json::json;

    fn entry(kind: Kind, id: &str, data: serde_json::Value) -> ServerRegistrationEntry {
        ServerRegistrationEntry {
            kind,
            id: format!("example:{id}"),
            owner: "example".into(),
            data: data.to_string(),
        }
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
        let mut packs = vec![];
        live.discover(&refs, &mut packs, &[]);
        assert_eq!(
            packs.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            [
                "mod/example/first",
                "mod/example/optional",
                "mod/example/last"
            ]
        );
        let mut enabled = vec![];
        live.enable_required(&packs, &mut enabled);
        assert_eq!(enabled, ["mod/example/first", "mod/example/last"]);
        std::fs::remove_dir_all(archive).unwrap();
    }
}
