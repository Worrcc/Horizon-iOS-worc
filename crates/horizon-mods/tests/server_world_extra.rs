#![cfg(all(feature = "runtime", feature = "pack"))]

use horizon_mods::{
    Mods, Output, Package, Runs, Status, WorldExtraDecision as D, WorldExtraEvent::*, api_level,
    manifest::componentize,
};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const DIM: &str = "minecraft:the_end";

fn build(name: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let result = Command::new(env!("CARGO"))
        .current_dir(&root)
        .env("CARGO_TARGET_DIR", &target)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(format!("fixtures/ports/{name}/Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let file = format!("port_{}.wasm", name.replace('-', "_"));
    componentize(&fs::read(target.join("wasm32-unknown-unknown/release").join(file)).unwrap())
        .unwrap()
}

fn load(name: &str, denied: bool) -> Mods {
    static GUEST: OnceLock<Vec<u8>> = OnceLock::new();
    let (component, manifest) = if name == "legacy" {
        (
            build("server-use-legacy"),
            include_str!("../../../fixtures/ports/server-use-legacy/horizon-mod.toml"),
        )
    } else {
        let guest = GUEST.get_or_init(|| build("server-world-extra"));
        let imports = api_level::imports(guest).unwrap();
        assert_eq!(api_level::needed(imports.iter().map(String::as_str)).0, 106);
        (
            guest.clone(),
            include_str!("../../../fixtures/ports/server-world-extra/horizon-mod.toml"),
        )
    };
    let manifest = if denied {
        manifest.replace(", \"server-world-extra\"", "")
    } else {
        manifest.to_owned()
    };
    static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "horizon-extra106-{}-{name}-{}",
        std::process::id(),
        LOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("test.hmod");
    fs::write(&path, Package::write(&manifest, &component).unwrap()).unwrap();
    #[cfg(feature = "index")]
    if name == "events" {
        use horizon_mods::{Capability, index};
        let facts = index::inspect(&index::Kind::Mod, &path).unwrap();
        assert_eq!(facts.api_level, Some(106));
        assert!(facts.capabilities.contains(&Capability::ServerWorldExtra));
    }
    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    fs::remove_dir_all(dir).unwrap();
    mods
}

fn exists(id: &str) -> bool {
    id != "minecraft:no_such_block"
}

fn send(mods: &mut Mods, tick: u64, player: &str, event: horizon_mods::WorldExtraEvent) -> D {
    mods.world_extra_event(tick, DIM, player, event, &exists)
}

fn blast(radius: f32) -> horizon_mods::WorldExtraEvent {
    ExplosionStart(((1.0, 2.0, 3.0), radius))
}

fn fluid(new: &str) -> horizon_mods::WorldExtraEvent {
    FluidPlaceBlock(((1, 2, 3), (1, 2, 4), new.into(), "minecraft:lava".into()))
}

fn spawns(category: &str) -> horizon_mods::WorldExtraEvent {
    PotentialSpawns((category.into(), (1, 2, 3), Vec::new()))
}

#[test]
fn world_extra_events_deliver_payloads_and_apply_only_valid_decisions() {
    let mut mods = load("events", false);
    assert!(mods.wants_world_extra());
    let m = &mut mods;
    assert!(matches!(send(m, 0, "", blast(4.0)), D::Cancel));
    assert!(matches!(send(m, 0, "", blast(2.0)), D::Allow));
    assert!(matches!(
        send(m, 0, "", fluid("minecraft:obsidian")),
        D::ReplaceBlock(id) if id == "minecraft:glass"
    ));
    assert!(matches!(
        send(m, 0, "", fluid("minecraft:basalt")),
        D::Allow
    ));
    assert!(matches!(
        send(m, 0, "", fluid("minecraft:cobblestone")),
        D::Cancel
    ));
    assert!(matches!(
        send(m, 0, "", PortalSpawn((DIM.into(), (0, 100, 0)))),
        D::Cancel
    ));
    assert!(matches!(send(m, 0, "", LevelLoad(DIM.into())), D::Allow));
    assert!(matches!(send(m, 0, "", LevelUnload(DIM.into())), D::Allow));
    assert!(matches!(
        send(m, 0, "", spawns("monster")),
        D::ReplaceSpawns(list) if list.len() == 1 && list[0].entity == "minecraft:pig"
    ));
    assert!(matches!(send(m, 0, "", spawns("creature")), D::Cancel));
    let brew = PotionBrewPre((
        (1, 2, 3),
        vec![String::new(); 3],
        "minecraft:gunpowder".into(),
    ));
    assert!(matches!(send(m, 0, "", brew), D::Cancel));
    let lines: Vec<_> = mods
        .drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 11);
    assert!(lines[0].contains("minecraft:the_end") && lines[0].contains("ExplosionStart"));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn world_extra_budget_is_per_player_and_kind_and_refuses_vetoes() {
    let mut mods = load("budget", false);
    let m = &mut mods;
    for _ in 0..256 {
        assert!(matches!(send(m, 0, "a", blast(2.0)), D::Allow));
        assert!(matches!(
            send(m, 0, "a", spawns("monster")),
            D::ReplaceSpawns(_)
        ));
    }
    // A veto past its limit refuses; a noisy event past its limit is skipped.
    assert!(matches!(send(m, 0, "a", blast(2.0)), D::Cancel));
    assert!(matches!(send(m, 0, "a", spawns("monster")), D::Allow));
    assert!(matches!(send(m, 0, "b", blast(2.0)), D::Allow));
    assert!(matches!(
        send(m, 0, "a", fluid("minecraft:stone")),
        D::Allow
    ));
    assert!(matches!(send(m, 1, "a", blast(2.0)), D::Allow));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn world_extra_trap_discards_broadcast_and_stops_guest() {
    let mut mods = load("trap", false);
    assert!(matches!(send(&mut mods, 0, "", blast(9.0)), D::Allow));
    let outputs = mods.drain();
    assert!(outputs.iter().any(|o| matches!(o, Output::Stopped { .. })));
    assert!(
        !outputs
            .iter()
            .any(|o| matches!(o, Output::Broadcast { .. }))
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(!mods.wants_world_extra());
}

#[test]
fn world_extra_import_requires_capability() {
    let mods = load("denied", true);
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(s) if s.contains("uses capability server-world-extra, missing from horizon-mod.toml"))
    );
}

#[test]
fn old_server_without_world_extra_hooks_still_runs() {
    let mut mods = load("legacy", false);
    assert!(matches!(send(&mut mods, 0, "", blast(4.0)), D::Allow));
    assert_eq!(mods.entries()[0].status, Status::Running);
}
