#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    GameMode, Mods, Output, RegistryReadData, Runs, ServerPlayer, ServerRegistries, Snapshot,
    Status, manifest::componentize,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const DIM: &str = "minecraft:overworld";

fn components() -> &'static [Vec<u8>; 2] {
    static WASM: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    WASM.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("shared CARGO_TARGET_DIR"));
        let cores = [
            ("registries78", "port_registries78"),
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

fn base_registries() -> ServerRegistries {
    ServerRegistries {
        blocks: RegistryReadData {
            ids: BTreeSet::from(["minecraft:stone".into()]),
            tags: BTreeMap::from([(
                "minecraft:test".into(),
                BTreeSet::from(["minecraft:stone".into()]),
            )]),
        },
        items: RegistryReadData {
            ids: BTreeSet::from(["example:a".into(), "example:z".into()]),
            tags: BTreeMap::from([(
                "example:tag".into(),
                BTreeSet::from(["example:a".into(), "example:z".into()]),
            )]),
        },
        entities: RegistryReadData {
            ids: BTreeSet::from(["minecraft:zombie".into()]),
            tags: BTreeMap::from([(
                "minecraft:test".into(),
                BTreeSet::from(["minecraft:zombie".into()]),
            )]),
        },
        ..Default::default()
    }
}

struct Fixture {
    dir: PathBuf,
    paths: Vec<PathBuf>,
}
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-registries78-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let mut paths = Vec::new();
        let main = dir.join("registry78");
        fs::create_dir(&main).unwrap();
        fs::write(
            main.join("horizon-mod.toml"),
            "id='registry78'\nname='registry78'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['players','registries-read','registries-edit']\nexperimental=['players','registries-read','registries-edit']\n",
        )
        .unwrap();
        fs::write(main.join("mod.wasm"), &components()[0]).unwrap();
        paths.push(main);
        let old = dir.join("legacy");
        fs::create_dir(&old).unwrap();
        fs::write(
            old.join("horizon-mod.toml"),
            "id='world60'\nname='legacy'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['players','world']\nexperimental=['players','world']\n",
        )
        .unwrap();
        fs::write(old.join("mod.wasm"), &components()[1]).unwrap();
        paths.push(old);
        Self { dir, paths }
    }
    fn load(&self) -> Mods {
        let mut mods = Mods::load_for(Runs::Server, &self.paths, |_| true, |_| false);
        assert!(
            mods.entries().iter().all(|e| e.status == Status::Running),
            "{:?}",
            mods.entries()
                .iter()
                .map(|e| (&e.status, e.manifest.as_ref().map(|m| &m.id)))
                .collect::<Vec<_>>()
        );
        mods.set_server_registries(base_registries());
        mods
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).unwrap();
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
fn broadcast_line(out: &[Output]) -> Vec<(String, String)> {
    out.iter()
        .filter_map(|o| match o {
            Output::Broadcast { name, text } => Some((name.clone(), text.clone())),
            _ => None,
        })
        .collect()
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
fn changes(out: &[Output]) -> usize {
    out.iter()
        .filter(|o| matches!(o, Output::RegistryEditsChanged))
        .count()
}

#[test]
fn api78_registry_edit_adds_removes_and_tags_round_trip() {
    let fixture = Fixture::new();
    let mut mods = fixture.load();
    let loaded = mods.drain();
    assert_eq!(changes(&loaded), 2, "{loaded:?}");
    let snapshot = mods.registry_overlay_snapshot();
    assert!(snapshot.items.ids.contains("registry78:ruby_item"));
    assert_eq!(
        snapshot.items.tag_members["registry78:gems"]["registry78:ruby_item"],
        true
    );

    // Init edits are visible to the API 47 read symbols in the same runtime.
    let out = command(&mut mods, "reg78 show");
    assert_eq!(reply_text(&out), "show ok", "{out:?}");

    mods.set_snapshot(state_at(1));
    let out = command(&mut mods, "reg78 add");
    assert_eq!(reply_text(&out), "add ok", "{out:?}");
    assert_eq!(changes(&out), 3, "register, two tag changes: {out:?}");
    let snap = mods.registry_overlay_snapshot();
    assert!(snap.items.ids.contains("registry78:extra_item"));
    assert_eq!(
        snap.items.tag_members["example:tag"]["registry78:extra_item"],
        true
    );
    assert_eq!(snap.items.tag_members["example:tag"]["example:a"], false);

    mods.set_snapshot(state_at(2));
    let out = command(&mut mods, "reg78 remove");
    assert_eq!(reply_text(&out), "remove ok", "{out:?}");
    assert_eq!(changes(&out), 1, "{out:?}");
    let snap = mods.registry_overlay_snapshot();
    assert!(!snap.items.ids.contains("registry78:extra_item"));
    assert!(
        !snap
            .items
            .tag_members
            .get("example:tag")
            .is_some_and(|members| members.contains_key("registry78:extra_item"))
    );
    assert_eq!(snap.items.tag_members["example:tag"]["example:a"], false);

    mods.set_snapshot(state_at(3));
    let out = command(&mut mods, "reg78 clear");
    assert_eq!(reply_text(&out), "clear ok", "{out:?}");
    assert_eq!(changes(&out), 1, "{out:?}");
    assert!(mods.registry_overlay_snapshot().is_empty());

    // Capability granted: 64 edit calls per tick, invalid calls included.
    mods.set_snapshot(state_at(4));
    let out = command(&mut mods, "reg78 caps");
    assert_eq!(reply_text(&out), "caps ok", "{out:?}");
    assert_eq!(changes(&out), 0, "{out:?}");
}

#[test]
fn api78_trap_rolls_back_edits_and_keeps_other_mods_running() {
    let fixture = Fixture::new();
    let mut mods = fixture.load();
    mods.drain();
    mods.set_snapshot(state_at(1));
    let out = command(&mut mods, "reg78 trap");
    assert!(
        broadcast_line(&out).is_empty(),
        "trap output discarded: {out:?}"
    );
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Stopped { name, .. } if name == "registry78")),
        "{out:?}"
    );
    assert_eq!(changes(&out), 1, "cleanup refresh: {out:?}");
    assert!(mods.registry_overlay_snapshot().is_empty());
    let entries = mods.entries();
    assert!(
        matches!(entries[0].status, Status::Failed(_)),
        "{:?}",
        entries[0].status
    );
    assert_eq!(
        entries[1].status,
        Status::Running,
        "{:?}",
        entries[1].status
    );

    // The other mod keeps working after the first mod's trap.
    mods.set_snapshot(state_at(2));
    assert!(mods.server_command(&player(), "world60 slim"));
    let out = mods.drain();
    assert!(changes(&out) == 0, "{out:?}");
    assert_eq!(mods.entries()[1].status, Status::Running);
}

#[test]
fn api78_capability_denied_and_old_mod_instantiate() {
    let fixture = Fixture::new();
    let imports = horizon_mods::api_level::imports(&components()[0]).unwrap();
    assert!(
        imports.iter().any(|f| f.starts_with("registries-edit.")),
        "{imports:?}"
    );
    let denied_dir = fixture.dir.join("denied");
    fs::create_dir(&denied_dir).unwrap();
    fs::write(
        denied_dir.join("horizon-mod.toml"),
        "id='denied'\nname='denied'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['players','registries-read']\nexperimental=['players','registries-read']\n",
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
        matches!(&entries[0].status, Status::Failed(reason) if reason.contains("registries-edit")),
        "{:?}",
        entries[0].status
    );
    assert_eq!(entries[1].status, Status::Running);

    // Old mod built before API 78 still loads without the new import.
    let old_imports = horizon_mods::api_level::imports(&components()[1]).unwrap();
    assert!(
        !old_imports
            .iter()
            .any(|f| f.starts_with("registries-edit.")),
        "{old_imports:?}"
    );
    assert!(
        old_imports
            .iter()
            .all(|f| horizon_mods::api_level::level_of(f).is_some_and(|l| l <= 77))
    );
    let mut old_mods = Mods::load_for(
        Runs::Server,
        &[fixture.paths[1].clone()],
        |_| true,
        |_| false,
    );
    assert_eq!(old_mods.entries()[0].status, Status::Running);
    old_mods.set_snapshot(state_at(2));
    assert!(old_mods.server_command(&player(), "world60 slim"));
    old_mods.drain();
    assert_eq!(old_mods.entries()[0].status, Status::Running);
}
