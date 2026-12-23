//! API 92: registration-time entries, capability `server-registration-events`.
//!
//! Entries are validated data owned by the calling mod's manifest-id
//! namespace and kept in a host-owned overlay. Its own host world keeps the
//! import additive: legacy server components never mention
//! `server-registration-events` and keep instantiating unchanged. A trap,
//! stop, reload or failed start removes that mod's entries and discards its
//! outputs.
use super::*;
use std::{collections::BTreeMap, fmt};

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "server-registration-events-host",
});
use horizon::mods::server_registration_events as wit;

/// Calls accepted per mod per server tick across all registration functions,
/// invalid calls included.
pub const REGISTRATION_CALLS_PER_TICK: usize = 64;
/// Entries one mod may own across all registration kinds.
pub const REGISTRATION_ENTRIES_PER_MOD: usize = 128;
/// Longest default data component value accepted, in bytes.
pub const REGISTRATION_VALUE_BYTES: usize = 4096;

/// A registration kind, in the same order as the WIT enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegistrationKind {
    GameTest,
    LootContextParam,
    RecipeProperty,
    CauldronInteraction,
    SpawnPlacement,
    PoiType,
    StructureConversion,
    CreativeTabContent,
    PackFinder,
    DefaultDataComponent,
    BlockEntityBlock,
}
impl RegistrationKind {
    pub const ALL: [RegistrationKind; 11] = [
        RegistrationKind::GameTest,
        RegistrationKind::LootContextParam,
        RegistrationKind::RecipeProperty,
        RegistrationKind::CauldronInteraction,
        RegistrationKind::SpawnPlacement,
        RegistrationKind::PoiType,
        RegistrationKind::StructureConversion,
        RegistrationKind::CreativeTabContent,
        RegistrationKind::PackFinder,
        RegistrationKind::DefaultDataComponent,
        RegistrationKind::BlockEntityBlock,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GameTest => "game-test",
            Self::LootContextParam => "loot-context-param",
            Self::RecipeProperty => "recipe-property",
            Self::CauldronInteraction => "cauldron-interaction",
            Self::SpawnPlacement => "spawn-placement",
            Self::PoiType => "poi-type",
            Self::StructureConversion => "structure-conversion",
            Self::CreativeTabContent => "creative-tab-content",
            Self::PackFinder => "pack-finder",
            Self::DefaultDataComponent => "default-data-component",
            Self::BlockEntityBlock => "block-entity-block",
        }
    }
}
impl fmt::Display for RegistrationKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One effective registration entry, folded from all running mods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerRegistrationEntry {
    pub kind: RegistrationKind,
    pub id: String,
    pub owner: String,
    /// Canonical JSON object of the kind-specific fields.
    pub data: String,
}
/// API 92: all running mods' registration-time entries, sorted by kind then id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerRegistrationSnapshot {
    pub entries: Vec<ServerRegistrationEntry>,
}
impl ServerRegistrationSnapshot {
    pub fn get(&self, kind: RegistrationKind, id: &str) -> Option<&ServerRegistrationEntry> {
        self.entries
            .iter()
            .find(|entry| entry.kind == kind && entry.id == id)
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct RegistrationOverlay {
    changed: bool,
    /// Manifest id -> (kind, id) -> canonical JSON data.
    mods: BTreeMap<String, BTreeMap<(RegistrationKind, String), String>>,
}
pub(super) type RegistrationSlot = Arc<Mutex<RegistrationOverlay>>;

#[cfg(test)]
impl RegistrationOverlay {
    pub(super) fn seed_for_test(&mut self, owner: &str, id: &str) {
        self.mods
            .entry(owner.into())
            .or_default()
            .insert((RegistrationKind::GameTest, id.into()), "{}".into());
    }
}

fn registration_kind(kind: wit::RegistrationKind) -> RegistrationKind {
    match kind {
        wit::RegistrationKind::GameTest => RegistrationKind::GameTest,
        wit::RegistrationKind::LootContextParam => RegistrationKind::LootContextParam,
        wit::RegistrationKind::RecipeProperty => RegistrationKind::RecipeProperty,
        wit::RegistrationKind::CauldronInteraction => RegistrationKind::CauldronInteraction,
        wit::RegistrationKind::SpawnPlacement => RegistrationKind::SpawnPlacement,
        wit::RegistrationKind::PoiType => RegistrationKind::PoiType,
        wit::RegistrationKind::StructureConversion => RegistrationKind::StructureConversion,
        wit::RegistrationKind::CreativeTabContent => RegistrationKind::CreativeTabContent,
        wit::RegistrationKind::PackFinder => RegistrationKind::PackFinder,
        wit::RegistrationKind::DefaultDataComponent => RegistrationKind::DefaultDataComponent,
        wit::RegistrationKind::BlockEntityBlock => RegistrationKind::BlockEntityBlock,
    }
}
fn context_kind(kind: wit::ContextKind) -> &'static str {
    match kind {
        wit::ContextKind::Number => "number",
        wit::ContextKind::Flag => "flag",
        wit::ContextKind::Text => "text",
        wit::ContextKind::Entity => "entity",
        wit::ContextKind::Item => "item",
        wit::ContextKind::Block => "block",
    }
}
fn value_kind(kind: wit::ValueKind) -> &'static str {
    match kind {
        wit::ValueKind::Number => "number",
        wit::ValueKind::Flag => "flag",
        wit::ValueKind::Text => "text",
    }
}
fn heightmap(kind: wit::Heightmap) -> &'static str {
    match kind {
        wit::Heightmap::MotionBlocking => "motion-blocking",
        wit::Heightmap::WorldSurface => "world-surface",
        wit::Heightmap::OceanFloor => "ocean-floor",
    }
}

fn check_ref(value: &str, field: &str) -> Result<(), String> {
    if resource_id(value) {
        Ok(())
    } else {
        Err(format!("{field} must be a resource id"))
    }
}

impl State {
    fn check_registration_call(&mut self) -> Result<(), String> {
        if !self.server || !self.registration_allowed {
            return Err("server-registration-events capability required on server".into());
        }
        let tick = self.snapshot.tick;
        if !channel_host::allowance(
            &mut self.registration_budget,
            tick,
            REGISTRATION_CALLS_PER_TICK,
        ) {
            return Err(format!(
                "at most {REGISTRATION_CALLS_PER_TICK} server-registration-events calls per tick"
            ));
        }
        Ok(())
    }
    fn check_registration_id(&self, id: &str) -> Result<(), String> {
        if !resource_id(id) {
            return Err("registration ids must be resource ids".into());
        }
        let namespace = id.split_once(':').map_or("", |(namespace, _)| namespace);
        if namespace != self.id {
            return Err(format!(
                "registration id {id} must be in the mod's own namespace {}",
                self.id
            ));
        }
        Ok(())
    }
    fn store_registration(
        &mut self,
        kind: RegistrationKind,
        id: &str,
        data: String,
    ) -> Result<u32, String> {
        let mod_id = self.id.clone();
        let mut overlay = self
            .registrations
            .lock()
            .map_err(|_| "registrations unavailable".to_string())?;
        for (owner, entries) in &overlay.mods {
            if owner != &mod_id && entries.contains_key(&(kind, id.to_owned())) {
                return Err(format!(
                    "{} {id} is already registered by another mod",
                    kind.as_str()
                ));
            }
        }
        let entries = overlay.mods.entry(mod_id).or_default();
        let key = (kind, id.to_owned());
        if !entries.contains_key(&key) && entries.len() >= REGISTRATION_ENTRIES_PER_MOD {
            return Err(format!(
                "at most {REGISTRATION_ENTRIES_PER_MOD} registrations per mod"
            ));
        }
        entries.insert(key, data);
        let count = entries.len() as u32;
        overlay.changed = true;
        Ok(count)
    }
}

impl wit::Host for State {
    fn register_game_test(&mut self, test: wit::GameTest) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&test.id)?;
        check_ref(&test.structure, "structure")?;
        if !(1..=100_000).contains(&test.max_ticks) {
            return Err("max-ticks must be 1..=100000".into());
        }
        if test.required_successes == 0
            || test.required_successes > 1000
            || test.required_successes > test.max_ticks
        {
            return Err("required-successes must be 1..=1000 and at most max-ticks".into());
        }
        let data = serde_json::json!({
            "id": test.id,
            "structure": test.structure,
            "max_ticks": test.max_ticks,
            "required_successes": test.required_successes,
        })
        .to_string();
        self.store_registration(RegistrationKind::GameTest, &test.id, data)
    }

    fn register_loot_context_param(&mut self, param: wit::LootContextParam) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&param.id)?;
        let data = serde_json::json!({
            "id": param.id,
            "kind": context_kind(param.kind),
        })
        .to_string();
        self.store_registration(RegistrationKind::LootContextParam, &param.id, data)
    }

    fn register_recipe_property(&mut self, property: wit::RecipeProperty) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&property.id)?;
        let data = serde_json::json!({
            "id": property.id,
            "value_kind": value_kind(property.value_kind),
        })
        .to_string();
        self.store_registration(RegistrationKind::RecipeProperty, &property.id, data)
    }

    fn register_cauldron_interaction(
        &mut self,
        interaction: wit::CauldronInteraction,
    ) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&interaction.id)?;
        check_ref(&interaction.cauldron, "cauldron")?;
        check_ref(&interaction.item, "item")?;
        check_ref(&interaction.output, "output")?;
        let data = serde_json::json!({
            "id": interaction.id,
            "cauldron": interaction.cauldron,
            "item": interaction.item,
            "output": interaction.output,
        })
        .to_string();
        self.store_registration(RegistrationKind::CauldronInteraction, &interaction.id, data)
    }

    fn register_spawn_placement(&mut self, placement: wit::SpawnPlacement) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&placement.id)?;
        check_ref(&placement.entity, "entity")?;
        check_ref(&placement.block, "block")?;
        let data = serde_json::json!({
            "id": placement.id,
            "entity": placement.entity,
            "block": placement.block,
            "heightmap": heightmap(placement.heightmap),
        })
        .to_string();
        self.store_registration(RegistrationKind::SpawnPlacement, &placement.id, data)
    }

    fn register_poi_type(&mut self, poi: wit::PoiType) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&poi.id)?;
        check_ref(&poi.block, "block")?;
        if poi.ticket_count > 64 {
            return Err("ticket-count must be 0..=64".into());
        }
        if !(1..=128).contains(&poi.search_radius) {
            return Err("search-radius must be 1..=128".into());
        }
        let data = serde_json::json!({
            "id": poi.id,
            "block": poi.block,
            "ticket_count": poi.ticket_count,
            "search_radius": poi.search_radius,
        })
        .to_string();
        self.store_registration(RegistrationKind::PoiType, &poi.id, data)
    }

    fn register_structure_conversion(
        &mut self,
        conversion: wit::StructureConversion,
    ) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&conversion.id)?;
        check_ref(&conversion.source, "source")?;
        check_ref(&conversion.target, "target")?;
        let data = serde_json::json!({
            "id": conversion.id,
            "source": conversion.source,
            "target": conversion.target,
        })
        .to_string();
        self.store_registration(RegistrationKind::StructureConversion, &conversion.id, data)
    }

    fn add_creative_tab_contents(
        &mut self,
        content: wit::CreativeTabContent,
    ) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&content.id)?;
        check_ref(&content.tab, "tab")?;
        check_ref(&content.item, "item")?;
        if content.position > 1024 {
            return Err("position must be 0..=1024".into());
        }
        let data = serde_json::json!({
            "id": content.id,
            "tab": content.tab,
            "item": content.item,
            "position": content.position,
        })
        .to_string();
        self.store_registration(RegistrationKind::CreativeTabContent, &content.id, data)
    }

    fn register_pack_finder(&mut self, finder: wit::PackFinder) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&finder.id)?;
        check_ref(&finder.pack, "pack")?;
        if !(-1000..=1000).contains(&finder.priority) {
            return Err("priority must be -1000..=1000".into());
        }
        let data = serde_json::json!({
            "id": finder.id,
            "pack": finder.pack,
            "priority": finder.priority,
            "required": finder.required,
        })
        .to_string();
        self.store_registration(RegistrationKind::PackFinder, &finder.id, data)
    }

    fn set_default_data_component(
        &mut self,
        component: wit::DefaultDataComponent,
    ) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&component.id)?;
        check_ref(&component.item, "item")?;
        check_ref(&component.component, "component")?;
        if component.value.is_empty()
            || component.value.len() > REGISTRATION_VALUE_BYTES
            || component.value.contains('\0')
        {
            return Err(format!(
                "value must be 1..={REGISTRATION_VALUE_BYTES} bytes without NUL"
            ));
        }
        let data = serde_json::json!({
            "id": component.id,
            "item": component.item,
            "component": component.component,
            "value": component.value,
        })
        .to_string();
        self.store_registration(RegistrationKind::DefaultDataComponent, &component.id, data)
    }

    fn register_block_entity_block(&mut self, block: wit::BlockEntityBlock) -> Result<u32, String> {
        self.check_registration_call()?;
        self.check_registration_id(&block.id)?;
        check_ref(&block.block, "block")?;
        check_ref(&block.entity_type, "entity-type")?;
        let data = serde_json::json!({
            "id": block.id,
            "block": block.block,
            "entity_type": block.entity_type,
            "ticking": block.ticking,
        })
        .to_string();
        self.store_registration(RegistrationKind::BlockEntityBlock, &block.id, data)
    }

    fn unregister(&mut self, kind: wit::RegistrationKind, id: String) -> Result<bool, String> {
        self.check_registration_call()?;
        if !resource_id(&id) {
            return Err("registration ids must be resource ids".into());
        }
        let kind = registration_kind(kind);
        let mod_id = self.id.clone();
        let mut overlay = self
            .registrations
            .lock()
            .map_err(|_| "registrations unavailable".to_string())?;
        for (owner, entries) in &overlay.mods {
            if owner != &mod_id && entries.contains_key(&(kind, id.clone())) {
                return Err(format!("{} {id} is owned by another mod", kind.as_str()));
            }
        }
        let removed = overlay
            .mods
            .get_mut(&mod_id)
            .is_some_and(|entries| entries.remove(&(kind, id)).is_some());
        overlay.changed |= removed;
        Ok(removed)
    }

    fn clear(&mut self) -> Result<u32, String> {
        self.check_registration_call()?;
        let mod_id = self.id.clone();
        let mut overlay = self
            .registrations
            .lock()
            .map_err(|_| "registrations unavailable".to_string())?;
        Ok(overlay.remove_mod(&mod_id))
    }
}

impl RegistrationOverlay {
    fn remove_mod(&mut self, id: &str) -> u32 {
        let count = self
            .mods
            .remove(id)
            .map_or(0, |entries| entries.len() as u32);
        self.changed |= count != 0;
        count
    }
}

impl Mods {
    /// API 92: drop `mod_id`'s registration-time entries (on stop, trap,
    /// reload or failed start). Returns true when it had any.
    pub fn clear_server_registrations(&mut self, mod_id: &str) -> bool {
        self.registrations
            .lock()
            .map(|mut overlay| overlay.remove_mod(mod_id) != 0)
            .unwrap_or(false)
    }
    /// Drain once after dispatch, including when a trap discarded all outputs.
    pub fn take_server_registration_changes(&mut self) -> Option<ServerRegistrationSnapshot> {
        let mut overlay = self.registrations.lock().unwrap_or_else(|e| e.into_inner());
        if !std::mem::take(&mut overlay.changed) {
            return None;
        }
        drop(overlay);
        Some(self.server_registration_snapshot())
    }
    /// API 92: the combined registration-time entries of every running mod,
    /// sorted by kind then id.
    pub fn server_registration_snapshot(&self) -> ServerRegistrationSnapshot {
        let overlay = match self.registrations.lock() {
            Ok(overlay) => overlay,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut combined = BTreeMap::new();
        for (owner, entries) in &overlay.mods {
            for ((kind, id), data) in entries {
                combined.insert(
                    (*kind, id.clone()),
                    ServerRegistrationEntry {
                        kind: *kind,
                        id: id.clone(),
                        owner: owner.clone(),
                        data: data.clone(),
                    },
                );
            }
        }
        ServerRegistrationSnapshot {
            entries: combined.into_values().collect(),
        }
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    wit::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}
