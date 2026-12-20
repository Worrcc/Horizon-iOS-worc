#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    GameMode, Mods, Output, Runs, ServerPlayer, Snapshot, Status, WorldView, manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const DIM: &str = "minecraft:overworld";

struct View;
impl WorldView for View {
    fn block(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
        None
    }
    fn biome(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
        None
    }
    fn has_dimension(&self, dim: &str) -> bool {
        dim == DIM
    }
    fn check_state(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn check_structure(&self, id: &str) -> Result<(), String> {
        if id == "test:temple" {
            Ok(())
        } else {
            Err(format!("no structure template {id}"))
        }
    }
}

fn components() -> &'static [Vec<u8>; 2] {
    static WASM: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    WASM.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("target"));
        let cores = [
            ("worldgen86", "port_worldgen86"),
            ("world-events60", "port_world_events60"),
        ]
        .map(|(dir, name)| {
            let result = Command::new(env!("CARGO"))
                .current_dir(&root)
                .args([
                    "build",
                    "--offline",
                    "--target",
                    "wasm32-unknown-unknown",
                    "--release",
                    "--manifest-path",
                ])
                .arg(root.join(format!("fixtures/ports/{dir}/Cargo.toml")))
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            fs::read(target.join(format!("wasm32-unknown-unknown/release/{name}.wasm"))).unwrap()
        });
        cores.map(|core| componentize(&core).unwrap())
    })
}

const MAIN_MANIFEST: &str = "id='worldgen86'\nname='worldgen86'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['players','world','worldgen']\nexperimental=['players','world','worldgen']\n";
const LEGACY_MANIFEST: &str = "id='world60'\nname='legacy'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['players','world']\nexperimental=['players','world']\n";

struct Fixture {
    dir: PathBuf,
    paths: Vec<PathBuf>,
    world: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-worldgen86-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let mut paths = Vec::new();
        let main = dir.join("worldgen86");
        fs::create_dir(&main).unwrap();
        fs::write(main.join("horizon-mod.toml"), MAIN_MANIFEST).unwrap();
        fs::write(main.join("mod.wasm"), &components()[0]).unwrap();
        paths.push(main);
        let legacy = dir.join("legacy");
        fs::create_dir(&legacy).unwrap();
        fs::write(legacy.join("horizon-mod.toml"), LEGACY_MANIFEST).unwrap();
        fs::write(legacy.join("mod.wasm"), &components()[1]).unwrap();
        paths.push(legacy);
        let world = dir.join("world");
        Self { dir, paths, world }
    }
    fn file(&self) -> PathBuf {
        self.world.join(horizon_mods::WORLDGEN_FILE)
    }
    fn load(&self) -> Mods {
        let mut mods = Mods::default();
        mods.set_worldgen_save_path(Some(self.file()));
        mods.load_into(Runs::Server, &self.paths, |_| true, |_| false);
        assert!(
            mods.entries().iter().all(|e| e.status == Status::Running),
            "{:?}",
            mods.entries()
                .iter()
                .map(|e| (&e.status, e.manifest.as_ref().map(|m| &m.id)))
                .collect::<Vec<_>>()
        );
        mods
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}
fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: DIM.into(),
        x: 1.,
        y: 64.,
        z: 2.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}
fn state_at(tick: u64) -> Snapshot {
    Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    }
}
fn command(mods: &mut Mods, text: &str) -> Vec<Output> {
    let _ = mods.server_command(&player(), text);
    mods.drain()
}
fn reply_text(out: &[Output]) -> String {
    out.iter()
        .filter_map(|o| match o {
            Output::Reply { text, .. } if !text.is_empty() => Some(text.clone()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn api86_worldgen_registrations_are_saved_reloaded_and_enter_registry_snapshot() {
    let fixture = Fixture::new();
    let mut mods = fixture.load();
    mods.drain();

    let saved = horizon_mods::WorldgenFile::read(&fixture.file()).expect("worldgen file saved");
    assert_eq!(saved.version, horizon_mods::WORLDGEN_SAVE_VERSION);
    assert_eq!(saved.entries.len(), 5, "{saved:?}");
    assert!(saved.entries.iter().all(|e| e.owner == "worldgen86"));
    let kinds: Vec<_> = saved.entries.iter().map(|e| e.kind).collect();
    for kind in horizon_mods::WorldgenKind::ALL {
        assert!(kinds.contains(&kind), "missing {kind:?}: {saved:?}");
    }
    let expected_ids = [
        "worldgen86:glow_forest",
        "worldgen86:glow_feature",
        "worldgen86:glow_placed",
        "worldgen86:glow_dimension",
        "worldgen86:glow_type",
    ];
    for id in expected_ids {
        assert!(
            saved.entries.iter().any(|e| e.id == id),
            "missing {id}: {saved:?}"
        );
    }
    for entry in &saved.entries {
        let value: serde_json::Value =
            serde_json::from_str(&entry.json).expect("saved JSON object");
        assert!(value.is_object(), "{entry:?}");
    }

    let snap = mods.worldgen_snapshot();
    assert!(snap.biomes.contains_key("worldgen86:glow_forest"));
    assert!(
        snap.configured_features
            .contains_key("worldgen86:glow_feature")
    );
    assert!(snap.placed_features.contains_key("worldgen86:glow_placed"));
    assert!(snap.dimensions.contains_key("worldgen86:glow_dimension"));
    assert!(snap.dimension_types.contains_key("worldgen86:glow_type"));

    // Guest-side validation: own namespace, resource id, JSON object, errors.
    mods.set_snapshot(state_at(1));
    let out = command(&mut mods, "wg86 errors");
    assert_eq!(reply_text(&out), "errors ok", "{out:?}");
    assert_eq!(mods.entries()[0].status, Status::Running);

    // Feature sites share the same world-owned file.
    mods.lend_world(Box::new(View));
    let out = command(&mut mods, "wg86 site");
    assert_eq!(reply_text(&out), "site ok", "{out:?}");
    let saved = horizon_mods::WorldgenFile::read(&fixture.file()).unwrap();
    assert_eq!(saved.sites.len(), 1, "{saved:?}");
    assert_eq!(saved.sites[0].id, "worldgen86:ruin");
    assert_eq!(saved.sites[0].structure, "test:temple");
    assert_eq!((saved.sites[0].spacing, saved.sites[0].salt), (4, 7));
    assert_eq!(saved.sites[0].owner, "worldgen86");

    // A fresh runtime with the same world file but no mod loaded still sees
    // every world-owned registration.
    let mut world_only = Mods::default();
    world_only.set_worldgen_save_path(Some(fixture.file()));
    let snap = world_only.worldgen_snapshot();
    assert_eq!(snap.biomes.len(), 1);
    assert_eq!(snap.dimension_types.len(), 1);
    assert_eq!(snap.sites["worldgen86:ruin"].structure, "test:temple");

    // Reopening the world with the mod again picks up the saved site and
    // lets the mod clear its own entries, updating the world file.
    let mut reopened = fixture.load();
    assert!(
        reopened
            .worldgen_snapshot()
            .sites
            .contains_key("worldgen86:ruin")
    );
    reopened.set_snapshot(state_at(2));
    let out = command(&mut reopened, "wg86 budget");
    assert_eq!(reply_text(&out), "budget 64", "{out:?}");
    reopened.set_snapshot(state_at(3));
    let out = command(&mut reopened, "wg86 clear");
    assert_eq!(reply_text(&out), "clear 5 0", "{out:?}");
    assert!(reopened.worldgen_snapshot().biomes.is_empty());
    assert!(reopened.worldgen_snapshot().sites.is_empty());
    let saved = horizon_mods::WorldgenFile::read(&fixture.file()).unwrap();
    assert!(
        saved.entries.is_empty() && saved.sites.is_empty(),
        "{saved:?}"
    );
}

#[test]
fn api86_trap_discards_output_and_removes_only_the_failing_mods_entries() {
    let fixture = Fixture::new();
    let mut mods = fixture.load();
    mods.drain();
    mods.set_snapshot(state_at(1));
    mods.lend_world(Box::new(View));
    let out = command(&mut mods, "wg86 trap");
    assert!(
        !out.iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. } if text.contains("trap"))),
        "trap output discarded: {out:?}"
    );
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Stopped { name, .. } if name == "worldgen86")),
        "{out:?}"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);

    let snap = mods.worldgen_snapshot();
    assert!(
        !snap.biomes.contains_key("worldgen86:trap_biome")
            && !snap.biomes.contains_key("worldgen86:glow_forest"),
        "all entries of the stopped mod removed: {snap:?}"
    );
    assert!(!snap.sites.contains_key("worldgen86:trap_site"));
    let saved = horizon_mods::WorldgenFile::read(&fixture.file()).unwrap();
    assert!(
        saved.entries.is_empty() && saved.sites.is_empty(),
        "{saved:?}"
    );

    // The other mod keeps working after the first mod's trap.
    mods.set_snapshot(state_at(2));
    assert!(mods.server_command(&player(), "world60 slim"));
    mods.drain();
    assert_eq!(mods.entries()[1].status, Status::Running);
}

#[test]
fn api86_capability_denied_foreign_ownership_and_old_mod_instantiate() {
    let fixture = Fixture::new();
    let imports = horizon_mods::api_level::imports(&components()[0]).unwrap();
    assert!(
        imports.iter().any(|f| f.starts_with("worldgen.register")),
        "{imports:?}"
    );
    let denied_dir = fixture.dir.join("denied");
    fs::create_dir(&denied_dir).unwrap();
    fs::write(
        denied_dir.join("horizon-mod.toml"),
        "id='denied'\nname='denied'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['players','world']\nexperimental=['players','world']\n",
    )
    .unwrap();
    fs::write(denied_dir.join("mod.wasm"), &components()[0]).unwrap();
    let denied = Mods::load_for(
        Runs::Server,
        &[denied_dir, fixture.paths[1].clone()],
        |_| true,
        |_| false,
    );
    let entries = denied.entries();
    assert!(
        matches!(&entries[0].status, Status::Failed(reason) if reason.contains("worldgen")),
        "{:?}",
        entries[0].status
    );
    assert_eq!(entries[1].status, Status::Running);

    // A second mod cannot take over an id already owned by a running mod.
    let other = fixture.dir.join("other");
    fs::create_dir(&other).unwrap();
    fs::write(
        other.join("horizon-mod.toml"),
        "id='worldgen86b'\nname='other'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['players','world','worldgen']\nexperimental=['players','world','worldgen']\n",
    )
    .unwrap();
    fs::write(other.join("mod.wasm"), &components()[0]).unwrap();
    let mut pair = Mods::default();
    pair.set_worldgen_save_path(Some(fixture.file()));
    pair.load_into(
        Runs::Server,
        &[fixture.paths[0].clone(), other],
        |_| true,
        |_| false,
    );
    assert_eq!(pair.entries()[0].status, Status::Running);
    assert!(
        matches!(&pair.entries()[1].status, Status::Failed(reason) if reason.contains("owned by another mod")),
        "{:?}",
        pair.entries()[1].status
    );

    // Old mod built before API 86 does not import the new functions and
    // still instantiates and runs.
    let old_imports = horizon_mods::api_level::imports(&components()[1]).unwrap();
    assert!(
        !old_imports.iter().any(|f| f.starts_with("worldgen.")),
        "{old_imports:?}"
    );
    assert!(
        old_imports
            .iter()
            .all(|f| horizon_mods::api_level::level_of(f).is_some_and(|l| l < 86))
    );
    let mut old_mods = Mods::load_for(
        Runs::Server,
        &[fixture.paths[1].clone()],
        |_| true,
        |_| false,
    );
    assert_eq!(old_mods.entries()[0].status, Status::Running);
    old_mods.set_snapshot(state_at(1));
    assert!(old_mods.server_command(&player(), "world60 slim"));
    old_mods.drain();
    assert_eq!(old_mods.entries()[0].status, Status::Running);
}
