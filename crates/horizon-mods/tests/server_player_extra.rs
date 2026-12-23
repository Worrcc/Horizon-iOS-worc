//! Real SDK components for API 104 server player events through the runtime.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    Mods, Output, Package, PlayerDecision as D, PlayerEvent::*, Runs, Status, api_level,
    manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const UUID: &str = "00000000-0000-0000-0000-000000000001";

fn build(port: &str) -> (String, Vec<u8>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("fixtures/ports").join(port);
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
        .join("player-extra-fixture");
    let status = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(dir.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", &target)
        .status()
        .unwrap();
    assert!(status.success());
    let file = format!("port_{}.wasm", port.replace('-', "_"));
    let core = fs::read(target.join("wasm32-unknown-unknown/release").join(file)).unwrap();
    (
        fs::read_to_string(dir.join("horizon-mod.toml")).unwrap(),
        componentize(&core).unwrap(),
    )
}

fn load(test: &str) -> Mods {
    static FIXTURE: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    let legacy;
    let (manifest, wasm) = if test == "legacy" {
        legacy = build("server-use-legacy");
        &legacy
    } else {
        FIXTURE.get_or_init(|| build("server-player-extra"))
    };
    let manifest = if test == "denied" {
        manifest.replace(", \"server-player-extra\"", "")
    } else {
        manifest.clone()
    };
    let symbols = api_level::imports(wasm).unwrap();
    if test != "legacy" {
        assert!(
            symbols
                .iter()
                .any(|s| s == "server-player-extra.subscribe"),
            "{symbols:?}"
        );
        assert!(
            symbols
                .iter()
                .any(|s| s == "server-player-extra-hooks.on-event"),
            "{symbols:?}"
        );
    }
    let level = api_level::needed(symbols.iter().map(String::as_str)).0;
    assert_eq!(level == 104, test != "legacy");
    static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "player-extra-{test}-{}-{}",
        std::process::id(),
        LOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    let path = dir.join("fixture.hmod");
    fs::write(&path, Package::write(&manifest, wasm).unwrap()).unwrap();
    let mut mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    if test != "denied" {
        assert_eq!(mods.entries()[0].status, Status::Running);
    }
    mods.drain();
    fs::remove_dir_all(dir).unwrap();
    mods
}

fn messages(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

fn smelted(name: &str, item: &str, count: u32) -> horizon_mods::PlayerEvent {
    ItemSmelted((UUID.into(), name.into(), item.into(), count))
}
fn smithed(name: &str, item: &str, count: u32) -> horizon_mods::PlayerEvent {
    ItemSmithed((UUID.into(), name.into(), item.into(), count))
}
fn start(name: &str, id: u32, kind: &str) -> horizon_mods::PlayerEvent {
    StartTracking((
        UUID.into(),
        name.into(),
        id,
        "00000000-0000-0000-0000-0000000000aa".into(),
        kind.into(),
    ))
}
fn stop(name: &str, id: u32, kind: &str) -> horizon_mods::PlayerEvent {
    StopTracking((
        UUID.into(),
        name.into(),
        id,
        "00000000-0000-0000-0000-0000000000aa".into(),
        kind.into(),
    ))
}
fn mode(name: &str, from: i32, to: i32) -> horizon_mods::PlayerEvent {
    GameModeChange((UUID.into(), name.into(), from, to))
}
fn clone(name: &str, was_death: bool) -> horizon_mods::PlayerEvent {
    PlayerClone((UUID.into(), name.into(), was_death))
}
fn orb(name: &str, id: i32, value: u32, count: u32) -> horizon_mods::PlayerEvent {
    ExperienceOrbPickup((UUID.into(), name.into(), id, value, count))
}
fn xp(name: &str, amount: i32, reason: &str) -> horizon_mods::PlayerEvent {
    XpChange((UUID.into(), name.into(), amount, reason.into()))
}
fn level(name: &str, from: i32, to: i32) -> horizon_mods::PlayerEvent {
    LevelChange((UUID.into(), name.into(), from, to))
}
fn save(name: &str) -> horizon_mods::PlayerEvent {
    SaveToFile((UUID.into(), name.into(), "/tmp/players/data".into()))
}
fn load_event(name: &str) -> horizon_mods::PlayerEvent {
    LoadFromFile((UUID.into(), name.into(), "/tmp/players/data".into()))
}

#[test]
fn player_events_deliver_payloads_and_apply_only_valid_decisions() {
    let mut mods = load("events");
    assert!(mods.wants_player_extra());
    assert!(matches!(
        mods.player_event(0, smelted("Alex", "minecraft:iron_ingot", 3)),
        D::Allow
    ));
    assert!(matches!(
        mods.player_event(0, smithed("Alex", "minecraft:diamond_pickaxe", 1)),
        D::Allow
    ));
    assert!(matches!(
        mods.player_event(0, start("Alex", 44, "minecraft:zombie")),
        D::Allow
    ));
    assert!(matches!(
        mods.player_event(0, stop("Alex", 44, "minecraft:zombie")),
        D::Allow
    ));
    // Cancellable events honour Cancel, ignore Replace.
    assert!(matches!(
        mods.player_event(0, mode("refuse", 0, 1)),
        D::Cancel
    ));
    assert!(matches!(mods.player_event(0, mode("replace", 0, 1)), D::Allow));
    assert!(matches!(mods.player_event(0, mode("Alex", 0, 1)), D::Allow));
    // Observations ignore Cancel.
    assert!(matches!(mods.player_event(0, clone("Alex", true)), D::Allow));
    assert!(matches!(
        mods.player_event(0, clone("cancel", true)),
        D::Allow
    ));
    assert!(matches!(
        mods.player_event(0, orb("refuse", 12, 5, 2)),
        D::Cancel
    ));
    assert!(matches!(
        mods.player_event(0, orb("Alex", 12, 5, 2)),
        D::Allow
    ));
    assert!(matches!(
        mods.player_event(0, xp("double", 5, "double")),
        D::Replace(10)
    ));
    assert!(matches!(
        mods.player_event(0, xp("refuse", 5, "orb")),
        D::Cancel
    ));
    assert!(matches!(
        mods.player_event(0, xp("Alex", 5, "orb")),
        D::Allow
    ));
    assert!(matches!(
        mods.player_event(0, level("Alex", 0, 1)),
        D::Allow
    ));
    assert!(matches!(mods.player_event(0, save("Alex")), D::Allow));
    assert!(matches!(
        mods.player_event(0, load_event("Alex")),
        D::Allow
    ));
    let lines = messages(&mut mods);
    assert_eq!(lines.len(), 17, "{lines:?}");
    for event in [
        "ItemSmelted",
        "ItemSmithed",
        "StartTracking",
        "StopTracking",
        "GameModeChange",
        "PlayerClone",
        "ExperienceOrbPickup",
        "XpChange",
        "LevelChange",
        "SaveToFile",
        "LoadFromFile",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(event)),
            "{event} in {lines:?}"
        );
    }
    assert!(lines.iter().any(|line| line.contains("minecraft:iron_ingot") && line.contains('3')));
    assert!(lines.iter().any(|line| line.contains("minecraft:zombie")));
    assert!(lines.iter().any(|line| line.contains("/tmp/players/data")));
    // Unsubscribing stops delivery; the mod stays running.
    assert!(matches!(
        mods.player_event(0, smelted("off", "minecraft:stone", 1)),
        D::Allow
    ));
    assert!(!mods.wants_player_extra());
    assert!(matches!(mods.player_event(0, xp("Alex", 1, "orb")), D::Allow));
    assert_eq!(messages(&mut mods).len(), 1);
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn observation_budget_overrun_skips_and_keeps_veto_budget_separate() {
    let mut mods = load("budget");
    // 300 observations for Alex at tick 0: 256 reach the mod, the rest skip.
    for _ in 0..300 {
        assert!(matches!(
            mods.player_event(0, start("Alex", 7, "minecraft:zombie")),
            D::Allow
        ));
    }
    assert_eq!(messages(&mut mods).len(), 256);
    // Vetoes keep their own per-player budget at the same tick.
    for _ in 0..256 {
        assert!(matches!(
            mods.player_event(0, mode("Alex", 0, 1)),
            D::Allow
        ));
    }
    // Past the veto budget the change is refused, without stopping the mod.
    assert!(matches!(
        mods.player_event(0, mode("Alex", 0, 1)),
        D::Cancel
    ));
    // Another player still has their own budget.
    assert!(matches!(
        mods.player_event(0, mode("Bob", 0, 1)),
        D::Allow
    ));
    // The budget recovers next tick.
    assert!(matches!(
        mods.player_event(1, mode("Alex", 0, 1)),
        D::Allow
    ));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn xp_budget_overrun_refuses_and_observations_still_skip() {
    let mut mods = load("budget");
    for _ in 0..256 {
        assert!(matches!(
            mods.player_event(0, xp("double", 5, "double")),
            D::Replace(10)
        ));
    }
    assert!(matches!(
        mods.player_event(0, xp("double", 5, "double")),
        D::Cancel
    ));
    for _ in 0..300 {
        assert!(matches!(
            mods.player_event(0, level("Alex", 0, 1)),
            D::Allow
        ));
    }
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn trap_discards_broadcast_and_stops_guest() {
    let mut mods = load("trap");
    assert!(matches!(
        mods.player_event(0, level("trap", 0, 1)),
        D::Allow
    ));
    let outputs = mods.drain();
    assert!(outputs.iter().any(|o| matches!(o, Output::Stopped { .. })));
    assert!(
        !outputs
            .iter()
            .any(|o| matches!(o, Output::Broadcast { .. }))
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(matches!(mods.player_event(0, level("Alex", 0, 1)), D::Allow));
}

#[test]
fn player_extra_import_requires_capability() {
    let mods = load("denied");
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(s)
            if s.contains("uses capability server-player-extra, missing from horizon-mod.toml")),
        "{}",
        match &mods.entries()[0].status {
            Status::Failed(s) => s.clone(),
            other => format!("{other:?}"),
        }
    );
}

#[test]
fn old_server_without_player_extra_hooks_still_runs() {
    let mut mods = load("legacy");
    assert!(!mods.wants_player_extra());
    assert!(matches!(
        mods.player_event(0, mode("Alex", 0, 1)),
        D::Allow
    ));
    assert!(matches!(
        mods.player_event(0, xp("Alex", 5, "orb")),
        D::Allow
    ));
    assert!(messages(&mut mods).is_empty());
    assert_eq!(mods.entries()[0].status, Status::Running);
}
