//! API 43/86: deterministic worldgen feature sites and world-owned worldgen
//! registry entries.
use super::*;
use crate::worldgen_registry::{
    WORLDGEN_FILE, WORLDGEN_SAVE_VERSION, WorldgenEntry, WorldgenFile, WorldgenKind,
    WorldgenRegistrySnapshot, WorldgenSite,
};
use server_bindings::horizon::mods::worldgen::{
    self, FeatureSite, WorldgenKind as WitWorldgenKind,
};
use server_bindings::horizon::mods::worldgen_events::{self, ChunkCoord};
use std::collections::BTreeMap;
use std::path::PathBuf;

const MAX_ENTRIES_PER_MOD: usize = 64;
const MAX_JSON_BYTES: usize = 64 * 1024;
const MAX_TOTAL_JSON_BYTES: usize = 512 * 1024;
const MAX_WORLDGEN_CALLS: usize = 64;

/// The shared, world-owned registry. Every running mod sees the same maps;
/// each entry remembers the mod that owns it so trap/stop/reload and
/// `unregister` only remove that mod's entries.
#[derive(Clone, Debug, Default)]
pub(super) struct WorldgenRegistryState {
    entries: BTreeMap<(WorldgenKind, String), (String, String)>,
    sites: BTreeMap<String, (String, WorldFeature)>,
    pub(super) path: Option<PathBuf>,
    pub(super) loaded_from: Option<PathBuf>,
    corrupt_file: bool,
}

pub(super) type WorldgenRegistrySlot = Arc<Mutex<WorldgenRegistryState>>;

impl WorldgenRegistryState {
    fn file(&self) -> WorldgenFile {
        let entries = self
            .entries
            .iter()
            .map(|((kind, id), (owner, json))| WorldgenEntry {
                kind: *kind,
                id: id.clone(),
                json: json.clone(),
                owner: owner.clone(),
            })
            .collect();
        let sites = self
            .sites
            .iter()
            .map(|(id, (owner, feature))| WorldgenSite {
                id: id.clone(),
                structure: feature.structure.clone(),
                spacing: feature.spacing,
                salt: feature.salt,
                owner: owner.clone(),
            })
            .collect();
        WorldgenFile {
            version: WORLDGEN_SAVE_VERSION,
            entries,
            sites,
        }
    }

    pub(super) fn snapshot(&self) -> WorldgenRegistrySnapshot {
        self.file().snapshot()
    }

    fn load_existing(&mut self, path: &std::path::Path) {
        if self.loaded_from.as_deref() == Some(path) {
            return;
        }
        self.loaded_from = Some(path.to_path_buf());
        let Some(file) = WorldgenFile::read(path) else {
            if path.exists() {
                let _ = std::fs::copy(path, path.with_extension("corrupt"));
                self.corrupt_file = true;
            }
            return;
        };
        for entry in file.entries {
            self.entries
                .entry((entry.kind, entry.id))
                .or_insert((entry.owner, entry.json));
        }
        for site in file.sites {
            self.sites.entry(site.id).or_insert((
                site.owner,
                WorldFeature {
                    structure: site.structure,
                    spacing: site.spacing,
                    salt: site.salt,
                },
            ));
        }
    }

    pub(super) fn persist(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if self.corrupt_file {
            return Err(
                "cannot save worldgen registry: existing file is corrupt (backup kept)".into(),
            );
        }
        self.file()
            .write(path)
            .map_err(|e| format!("cannot save worldgen registry: {e}"))
    }

    fn remove_owner(&mut self, owner: &str) -> usize {
        let before_entries = self.entries.len();
        let before_sites = self.sites.len();
        self.entries.retain(|_, (o, _)| o != owner);
        self.sites.retain(|_, (o, _)| o != owner);
        (before_entries - self.entries.len()) + (before_sites - self.sites.len())
    }

    fn owner_entries(&self, owner: &str) -> (usize, usize) {
        self.entries
            .iter()
            .filter(|(_, (o, _))| o == owner)
            .fold((0, 0), |(count, bytes), (_, (_, json))| {
                (count + 1, bytes + json.len())
            })
    }
}

/// splitmix64: a small, stable mixer. Not vanilla's RNG, but deterministic
/// across reloads and platforms for the same seed, chunk and salt.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn site(seed: u64, cx: i32, cz: i32, salt: u32) -> FeatureSite {
    let base = mix(seed
        ^ (salt as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (cx as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
        ^ (cz as u64).wrapping_mul(0x94d0_49bb_1331_11eb));
    let rotation = (mix(base) % 4) as u32;
    let mirror = mix(base ^ 1) & 1 == 1;
    let ox = (mix(base ^ 2) % 16) as i32;
    let oz = (mix(base ^ 3) % 16) as i32;
    FeatureSite {
        x: cx * 16 + ox,
        z: cz * 16 + oz,
        rotation,
        mirror,
    }
}

fn wit_kind(kind: WitWorldgenKind) -> WorldgenKind {
    match kind {
        WitWorldgenKind::Biome => WorldgenKind::Biome,
        WitWorldgenKind::ConfiguredFeature => WorldgenKind::ConfiguredFeature,
        WitWorldgenKind::PlacedFeature => WorldgenKind::PlacedFeature,
        WitWorldgenKind::Dimension => WorldgenKind::Dimension,
        WitWorldgenKind::DimensionType => WorldgenKind::DimensionType,
    }
}

impl State {
    fn check_own_worldgen_id(id: &str) -> Result<(), String> {
        if !resource_id(id) {
            return Err("worldgen ids must be resource ids".into());
        }
        let namespace = id.split_once(':').map_or("", |(ns, _)| ns);
        if namespace == "minecraft" || namespace == "horizon" {
            return Err("worldgen entries must use the mod's own namespace".into());
        }
        Ok(())
    }

    fn check_worldgen_call(&mut self) -> Result<(), String> {
        if !self.worldgen_allowed {
            return Err("worldgen capability required on server".into());
        }
        let tick = self.snapshot.tick;
        let (at, used) = &mut self.worldgen_budget;
        if *at != Some(tick) {
            *at = Some(tick);
            *used = 0;
        }
        if *used >= MAX_WORLDGEN_CALLS {
            return Err("at most 64 worldgen registry calls per tick".into());
        }
        *used += 1;
        Ok(())
    }
}

impl worldgen::Host for State {
    fn register_feature(
        &mut self,
        id: String,
        structure: String,
        spacing: u32,
        salt: u32,
    ) -> Result<(), String> {
        self.check_worldgen_call()?;
        if !self.server {
            return Err("server only".into());
        }
        if !resource_id(&id) || !resource_id(&structure) {
            return Err("worldgen ids must be resource ids".into());
        }
        if !(1..=1024).contains(&spacing) {
            return Err("feature spacing must be 1..1024 chunks".into());
        }
        self.world
            .lock()
            .map_err(|_| "world unavailable")?
            .as_ref()
            .ok_or("world unavailable")?
            .check_structure(&structure)?;
        let mut registry = self.worldgen.lock().map_err(|_| "worldgen unavailable")?;
        let own_sites = registry
            .sites
            .values()
            .filter(|(owner, _)| owner == &self.id)
            .count();
        if let Some((owner, _)) = registry.sites.get(&id) {
            if owner != &self.id {
                return Err(format!("feature {id} is registered by another mod"));
            }
        } else if own_sites >= 64 {
            return Err("at most 64 features per mod".into());
        }
        registry.sites.insert(
            id,
            (
                self.id.clone(),
                WorldFeature {
                    structure,
                    spacing,
                    salt,
                },
            ),
        );
        registry.persist()
    }

    fn unregister_feature(&mut self, id: String) -> Result<(), String> {
        self.check_worldgen_call()?;
        let mut registry = self.worldgen.lock().map_err(|_| "worldgen unavailable")?;
        if registry
            .sites
            .get(&id)
            .is_some_and(|(owner, _)| owner == &self.id)
        {
            registry.sites.remove(&id);
            registry.persist()?;
        }
        Ok(())
    }

    fn site_for_chunk(
        &mut self,
        dimension: String,
        chunk_x: i32,
        chunk_z: i32,
        feature: String,
    ) -> Option<FeatureSite> {
        if !self.server || !resource_id(&dimension) {
            return None;
        }
        // Only answer for chunks generated during the current tick. This
        // prevents a mod from racing chunk generation or placing in unloaded
        // terrain; set-blocks/place-structure remains the write path.
        if !self
            .snapshot
            .generated_chunks
            .iter()
            .any(|c| c.dimension == dimension && c.x == chunk_x && c.z == chunk_z)
        {
            return None;
        }
        let (spacing, salt) = {
            let registry = self.worldgen.lock().ok()?;
            let (_, feature) = registry.sites.get(&feature)?;
            (feature.spacing, feature.salt)
        };
        let spacing = spacing as i32;
        let region_x = chunk_x.div_euclid(spacing);
        let region_z = chunk_z.div_euclid(spacing);
        let region_hash = mix(self.snapshot.world_seed
            ^ (salt as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ (region_x as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
            ^ (region_z as u64).wrapping_mul(0x94d0_49bb_1331_11eb));
        let chosen_x = region_x * spacing + (region_hash % spacing as u64) as i32;
        let chosen_z = region_z * spacing + (mix(region_hash) % spacing as u64) as i32;
        if chunk_x != chosen_x || chunk_z != chosen_z {
            return None;
        }
        Some(site(self.snapshot.world_seed, chunk_x, chunk_z, salt))
    }

    fn register(&mut self, kind: WitWorldgenKind, id: String, json: String) -> Result<(), String> {
        self.check_worldgen_call()?;
        let kind = wit_kind(kind);
        Self::check_own_worldgen_id(&id)?;
        if json.len() > MAX_JSON_BYTES {
            return Err("worldgen definition JSON is larger than 64 KiB".into());
        }
        let parsed: serde_json::Value =
            serde_json::from_str(&json).map_err(|e| format!("invalid worldgen JSON: {e}"))?;
        if !parsed.is_object() {
            return Err("worldgen definition must be a JSON object".into());
        }
        let mut registry = self.worldgen.lock().map_err(|_| "worldgen unavailable")?;
        if let Some((owner, _)) = registry.entries.get(&(kind, id.clone()))
            && owner != &self.id
        {
            return Err(format!("worldgen entry {id} is owned by another mod"));
        }
        let (count, bytes) = registry.owner_entries(&self.id);
        let existing = registry.entries.get(&(kind, id.clone()));
        let old_bytes = existing.map_or(0, |(_, old)| old.len());
        if count >= MAX_ENTRIES_PER_MOD && existing.is_none() {
            return Err("at most 64 worldgen entries per mod".into());
        }
        if bytes - old_bytes + json.len() > MAX_TOTAL_JSON_BYTES {
            return Err("at most 512 KiB of worldgen definitions per mod".into());
        }
        registry.entries.insert((kind, id), (self.id.clone(), json));
        registry.persist()
    }

    fn unregister(&mut self, kind: WitWorldgenKind, id: String) -> Result<(), String> {
        self.check_worldgen_call()?;
        let kind = wit_kind(kind);
        Self::check_own_worldgen_id(&id)?;
        let mut registry = self.worldgen.lock().map_err(|_| "worldgen unavailable")?;
        match registry.entries.get(&(kind, id.clone())) {
            Some((owner, _)) if owner == &self.id => {
                registry.entries.remove(&(kind, id));
                registry.persist()
            }
            Some(_) => Err(format!("worldgen entry {id} is owned by another mod")),
            None => Err(format!("worldgen entry {id} is not registered by this mod")),
        }
    }

    fn clear(&mut self) -> Result<u32, String> {
        self.check_worldgen_call()?;
        let mut registry = self.worldgen.lock().map_err(|_| "worldgen unavailable")?;
        let mut count = 0;
        registry.entries.retain(|_, (owner, _)| {
            if owner == &self.id {
                count += 1;
                false
            } else {
                true
            }
        });
        registry.sites.retain(|_, (owner, _)| owner != &self.id);
        registry.persist()?;
        Ok(count as u32)
    }
}

impl worldgen_events::Host for State {
    fn new_chunks(&mut self) -> Vec<ChunkCoord> {
        if !self.server {
            return Vec::new();
        }
        let players = &self.snapshot.players;
        let mut chunks: Vec<_> = self.snapshot.generated_chunks.iter().cloned().collect();
        chunks.sort_by_key(|chunk| {
            players
                .iter()
                .filter(|player| player.dimension == chunk.dimension)
                .map(|player| {
                    let dx =
                        i128::from((player.x.floor() as i32).div_euclid(16)) - i128::from(chunk.x);
                    let dz =
                        i128::from((player.z.floor() as i32).div_euclid(16)) - i128::from(chunk.z);
                    dx * dx + dz * dz
                })
                .min()
                .unwrap_or(i128::MAX)
        });
        chunks
            .into_iter()
            .take(NEW_GENERATED_CHUNKS)
            .map(|chunk| ChunkCoord {
                dimension: chunk.dimension,
                x: chunk.x,
                z: chunk.z,
            })
            .collect()
    }
}

impl Mods {
    /// Point the shared registry at a world's save file, loading any entries
    /// saved in that world. `None` (or an empty path) detaches it, leaving
    /// the entries in memory only.
    pub fn set_worldgen_save_path(&mut self, path: Option<PathBuf>) {
        if let Ok(mut registry) = self.worldgen.lock() {
            match path {
                Some(path) if !path.as_os_str().is_empty() => {
                    if registry.path.as_deref() != Some(path.as_path()) {
                        registry.corrupt_file = false;
                    }
                    registry.path = Some(path.clone());
                    registry.load_existing(&path);
                }
                _ => {
                    registry.path = None;
                    registry.loaded_from = None;
                }
            }
        }
    }

    /// Bind to a world root's `data/horizon_worldgen.json`. An empty root
    /// detaches the registry (client startup before a world is chosen).
    pub fn bind_worldgen_world(&mut self, world_root: &std::path::Path) {
        if world_root.as_os_str().is_empty() {
            self.set_worldgen_save_path(None);
        } else {
            self.set_worldgen_save_path(Some(world_root.join(WORLDGEN_FILE)));
        }
    }

    /// Save the current worldgen registrations to the bound world file.
    pub fn save_worldgen(&mut self) -> Result<(), String> {
        self.worldgen
            .lock()
            .map_err(|_| "worldgen unavailable".to_string())?
            .persist()
    }

    /// A view of the live (and loaded saved) registrations, grouped by kind.
    pub fn worldgen_snapshot(&self) -> WorldgenRegistrySnapshot {
        self.worldgen
            .lock()
            .map(|registry| registry.snapshot())
            .unwrap_or_default()
    }

    /// API 86: remove every registration owned by a mod that stopped,
    /// trapped or failed to start/reload. World-owned entries from other
    /// mods (and saved entries whose mod is absent) stay.
    pub(super) fn clear_worldgen_edits(&mut self, owner: &str) {
        if let Ok(mut registry) = self.worldgen.lock() {
            let _ = registry.remove_owner(owner);
            let _ = registry.persist();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_are_stable_and_differ_by_seed_and_salt() {
        let a = site(42, 3, -2, 7);
        assert_eq!(a, site(42, 3, -2, 7));
        assert_ne!(a, site(43, 3, -2, 7));
        assert_ne!(a, site(42, 3, -2, 8));
        assert!((0..16).contains(&(a.x & 15)));
        assert!((0..16).contains(&(a.z & 15)));
    }

    #[test]
    fn corrupt_worldgen_file_is_preserved_on_persist() {
        let path = std::env::temp_dir().join(format!(
            "horizon-worldgen-corrupt-{}.json",
            std::process::id()
        ));
        let corrupt = path.with_extension("corrupt");
        let raw = b"not json";
        std::fs::write(&path, raw).unwrap();
        let mut registry = WorldgenRegistryState {
            path: Some(path.clone()),
            ..Default::default()
        };
        registry.load_existing(&path);
        assert!(registry.persist().is_err());
        assert_eq!(std::fs::read(&path).unwrap(), raw);
        assert_eq!(std::fs::read(&corrupt).unwrap(), raw);
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(corrupt);
    }
}
