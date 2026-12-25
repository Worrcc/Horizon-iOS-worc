//! API 124: `server-container-upgrade` through the server runtime.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    GameMode, Mods, Output, Package, Runs, ServerPlayer, Snapshot, Status, WorldView, api_level,
    manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const DIM: &str = "minecraft:overworld";

struct View;
impl WorldView for View {
    fn block(&self, dim: &str, x: i32, _: i32, _: i32) -> Option<String> {
        // x = 15 is not loaded.
        (dim == DIM && x != 15).then(|| "minecraft:chest".into())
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
}

#[test]
fn upgrades_are_queued_bounded_and_need_the_world_capability() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("fixtures/ports/server-container-upgrade");
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
        .join("container-upgrade-fixture");
    let status = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args(["build", "--offline", "--release"])
        .args(["--target", "wasm32-unknown-unknown", "--manifest-path"])
        .arg(dir.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", &target)
        .status()
        .unwrap();
    assert!(status.success());
    let core = target.join("wasm32-unknown-unknown/release/port_server_container_upgrade.wasm");
    let wasm = componentize(&fs::read(core).unwrap()).unwrap();
    let manifest = fs::read_to_string(dir.join("horizon-mod.toml")).unwrap();
    let symbols = api_level::imports(&wasm).unwrap();
    assert_eq!(
        api_level::needed(symbols.iter().map(String::as_str)),
        (124, Some("server-container-upgrade.upgrade-container"))
    );

    let path = std::env::temp_dir().join(format!("container-upgrade-{}.hmod", std::process::id()));
    let denied = manifest.replace("\"world\", ", "");
    assert!(
        Package::write(&denied, &wasm).is_err() || {
            fs::write(&path, Package::write(&denied, &wasm).unwrap()).unwrap();
            let mods = Mods::load_for(
                Runs::Server,
                std::slice::from_ref(&path),
                |_| true,
                |_| false,
            );
            mods.entries()[0].status != Status::Running
        }
    );

    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut mods = Mods::load_for(
        Runs::Server,
        std::slice::from_ref(&path),
        |_| true,
        |_| false,
    );
    fs::remove_file(path).unwrap();
    let player = ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: DIM.into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    };
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player.clone()],
        ..Default::default()
    });
    mods.lend_world(Box::new(View));
    mods.drain();
    assert!(mods.server_command(&player, "upgrade"));
    assert_eq!(mods.entries()[0].status, Status::Running);
    let out = mods.drain();
    let reply = out.iter().find_map(|o| match o {
        Output::Reply { text, .. } => Some(text.as_str()),
        _ => None,
    });
    assert_eq!(
        reply,
        Some("unknown dimension or unloaded position|at most 16 upgrades per mod per tick")
    );
    let queued: Vec<_> = out
        .iter()
        .filter_map(|o| match o {
            Output::ContainerUpgrade(u) => Some(u),
            _ => None,
        })
        .collect();
    assert_eq!(queued.len(), 15);
    let first = queued[0];
    assert_eq!(
        (first.player.as_str(), first.item.as_str()),
        ("alice", "ruby:upgrade")
    );
    assert_eq!((first.pos.x, first.pos.y, first.pos.z), (0, 64, 0));
    assert_eq!(first.from_state, "minecraft:chest");
    assert_eq!(first.to_state, "ruby:big_chest[facing=north]");
}
