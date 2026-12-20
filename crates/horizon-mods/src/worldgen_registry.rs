//! World-owned worldgen definitions registered by mods (API 86).
//!
//! The game's worldgen engine builds its registries from prepared vanilla
//! data plus data-pack overrides and, after that, the entries in this file
//! (`<world>/data/horizon_worldgen.json`). The file belongs to the world, not
//! to a running mod: it survives reloads and the mod being absent, until the
//! owning mod unregisters it, stops or traps, or the world is deleted.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Bumped when the on-disk shape changes incompatibly.
pub const WORLDGEN_SAVE_VERSION: u32 = 1;
/// Relative to a world's root directory.
pub const WORLDGEN_FILE: &str = "data/horizon_worldgen.json";

/// The worldgen registries a mod may add definitions to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorldgenKind {
    Biome,
    ConfiguredFeature,
    PlacedFeature,
    Dimension,
    DimensionType,
}

impl WorldgenKind {
    pub const ALL: [WorldgenKind; 5] = [
        Self::Biome,
        Self::ConfiguredFeature,
        Self::PlacedFeature,
        Self::Dimension,
        Self::DimensionType,
    ];

    /// The name of the generator's override bundle this kind adds to.
    pub fn bundle(self) -> &'static str {
        match self {
            Self::Biome => "biomes",
            Self::ConfiguredFeature => "features",
            Self::PlacedFeature => "placed_features",
            Self::Dimension => "dimensions",
            Self::DimensionType => "dimension_types",
        }
    }
}

/// One registered JSON definition and the mod that owns it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldgenEntry {
    pub kind: WorldgenKind,
    pub id: String,
    pub json: String,
    pub owner: String,
}

/// One registered deterministic structure-site feature and its owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldgenSite {
    pub id: String,
    pub structure: String,
    pub spacing: u32,
    pub salt: u32,
    pub owner: String,
}

/// The world's saved form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldgenFile {
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<WorldgenEntry>,
    #[serde(default)]
    pub sites: Vec<WorldgenSite>,
}

/// A read-only view of the live or saved registry, grouped by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldgenRegistrySnapshot {
    pub biomes: BTreeMap<String, String>,
    pub configured_features: BTreeMap<String, String>,
    pub placed_features: BTreeMap<String, String>,
    pub dimensions: BTreeMap<String, String>,
    pub dimension_types: BTreeMap<String, String>,
    pub sites: BTreeMap<String, WorldgenSite>,
}

impl WorldgenFile {
    /// Read a world's saved registrations; none when absent, unreadable,
    /// malformed or from a newer format.
    pub fn read(path: &Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        let file: Self = serde_json::from_slice(&bytes).ok()?;
        (file.version == WORLDGEN_SAVE_VERSION).then_some(file)
    }

    /// Write the file atomically (temp file in the same directory, then
    /// rename), creating its directory when needed.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let parent = path.parent().ok_or("worldgen save path has no directory")?;
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("invalid worldgen save path")?;
        let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|e| format!("cannot encode worldgen entries: {e}"))?;
        std::fs::write(&tmp, bytes).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("cannot replace {}: {e}", path.display())
        })
    }

    pub fn snapshot(&self) -> WorldgenRegistrySnapshot {
        let mut snapshot = WorldgenRegistrySnapshot::default();
        for entry in &self.entries {
            snapshot
                .map_mut(entry.kind)
                .insert(entry.id.clone(), entry.json.clone());
        }
        for site in &self.sites {
            snapshot.sites.insert(site.id.clone(), site.clone());
        }
        snapshot
    }
}

impl WorldgenRegistrySnapshot {
    fn map_mut(&mut self, kind: WorldgenKind) -> &mut BTreeMap<String, String> {
        match kind {
            WorldgenKind::Biome => &mut self.biomes,
            WorldgenKind::ConfiguredFeature => &mut self.configured_features,
            WorldgenKind::PlacedFeature => &mut self.placed_features,
            WorldgenKind::Dimension => &mut self.dimensions,
            WorldgenKind::DimensionType => &mut self.dimension_types,
        }
    }

    pub fn map(&self, kind: WorldgenKind) -> &BTreeMap<String, String> {
        match kind {
            WorldgenKind::Biome => &self.biomes,
            WorldgenKind::ConfiguredFeature => &self.configured_features,
            WorldgenKind::PlacedFeature => &self.placed_features,
            WorldgenKind::Dimension => &self.dimensions,
            WorldgenKind::DimensionType => &self.dimension_types,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_entries_round_trip_and_group_by_kind() {
        let file = WorldgenFile {
            version: WORLDGEN_SAVE_VERSION,
            entries: vec![
                WorldgenEntry {
                    kind: WorldgenKind::Biome,
                    id: "p:glow".into(),
                    json: r#"{"temperature":0.5}"#.into(),
                    owner: "p".into(),
                },
                WorldgenEntry {
                    kind: WorldgenKind::ConfiguredFeature,
                    id: "p:ore".into(),
                    json: r#"{"type":"minecraft:no_op","config":{}}"#.into(),
                    owner: "p".into(),
                },
                WorldgenEntry {
                    kind: WorldgenKind::PlacedFeature,
                    id: "p:ore_placed".into(),
                    json: r#"{"feature":"p:ore","placement":[]}"#.into(),
                    owner: "p".into(),
                },
                WorldgenEntry {
                    kind: WorldgenKind::Dimension,
                    id: "p:dim".into(),
                    json: r#"{"type":"p:type"}"#.into(),
                    owner: "p".into(),
                },
                WorldgenEntry {
                    kind: WorldgenKind::DimensionType,
                    id: "p:type".into(),
                    json: r#"{"height":256}"#.into(),
                    owner: "p".into(),
                },
            ],
            sites: vec![WorldgenSite {
                id: "p:site".into(),
                structure: "p:temple".into(),
                spacing: 16,
                salt: 3,
                owner: "p".into(),
            }],
        };
        let dir = std::env::temp_dir().join(format!(
            "horizon-worldgen-registry-test-{}",
            std::process::id()
        ));
        let path = dir.join(WORLDGEN_FILE);
        let _ = std::fs::remove_dir_all(&dir);
        file.write(&path).unwrap();
        let read = WorldgenFile::read(&path).unwrap();
        assert_eq!(read, file);
        let snapshot = read.snapshot();
        assert_eq!(snapshot.biomes["p:glow"], r#"{"temperature":0.5}"#);
        assert!(snapshot.configured_features.contains_key("p:ore"));
        assert!(snapshot.placed_features.contains_key("p:ore_placed"));
        assert!(snapshot.dimensions.contains_key("p:dim"));
        assert!(snapshot.dimension_types.contains_key("p:type"));
        assert_eq!(snapshot.sites["p:site"].spacing, 16);
        assert_eq!(WorldgenKind::Biome.bundle(), "biomes");
        assert_eq!(WorldgenKind::PlacedFeature.bundle(), "placed_features");
        assert_eq!(WorldgenKind::DimensionType.bundle(), "dimension_types");
        // Wrong version is ignored rather than misread.
        let mut newer = file.clone();
        newer.version = WORLDGEN_SAVE_VERSION + 1;
        newer.write(&path).unwrap();
        assert!(WorldgenFile::read(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
