#![cfg(all(feature = "runtime", feature = "pack"))]

use horizon_mods::{
    ExtraDecision as D, ExtraEvent::*, Mods, Output, Package, Runs, Status, api_level,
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
        let guest = GUEST.get_or_init(|| build("server-extra-events"));
        let imports = api_level::imports(guest).unwrap();
        assert_eq!(api_level::needed(imports.iter().map(String::as_str)).0, 101);
        (
            guest.clone(),
            include_str!("../../../fixtures/ports/server-extra-events/horizon-mod.toml"),
        )
    };
    let manifest = if denied {
        manifest.replace(", \"server-extra-events\"", "")
    } else {
        manifest.to_owned()
    };
    static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "horizon-extra101-{}-{name}-{}",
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
        assert_eq!(facts.api_level, Some(101));
        assert!(facts.capabilities.contains(&Capability::ServerExtraEvents));
    }
    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    fs::remove_dir_all(dir).unwrap();
    mods
}

fn swap(name: &str) -> horizon_mods::ExtraEvent {
    SwapHands(("00000000-0000-0000-0000-000000000001".into(), name.into()))
}

#[test]
fn extra_events_deliver_payloads_and_apply_only_valid_decisions() {
    let mut mods = load("events", false);
    assert!(mods.wants_extra_events());
    assert!(matches!(mods.extra_event(0, DIM, swap("Alex")), D::Cancel));
    assert!(matches!(
        mods.extra_event(0, DIM, DifficultyChanged(("easy".into(), "hard".into()))),
        D::Allow
    ));
    let xp = |n| ExperienceDrop((7, "minecraft:zombie".into(), n));
    assert!(matches!(mods.extra_event(0, DIM, xp(5)), D::Replace(10)));
    assert!(matches!(mods.extra_event(0, DIM, xp(20000)), D::Allow));
    let flow = |f: &str| FluidFlow(((1, 2, 3), f.into(), 0, 1));
    assert!(matches!(mods.extra_event(0, DIM, flow("water")), D::Cancel));
    assert!(matches!(mods.extra_event(0, DIM, flow("lava")), D::Allow));
    let lines: Vec<_> = mods
        .drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 6);
    assert!(lines[0].contains("minecraft:the_end") && lines[0].contains("Alex"));
    assert!(lines[2].contains("minecraft:zombie"));
    mods.extra_event(0, DIM, swap("off"));
    assert!(!mods.wants_extra_events());
    assert!(matches!(mods.extra_event(0, DIM, swap("Alex")), D::Allow));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn extra_event_budget_recovers_next_tick() {
    let mut mods = load("budget", false);
    for _ in 0..256 {
        assert!(matches!(mods.extra_event(0, DIM, swap("a")), D::Cancel));
    }
    assert!(matches!(mods.extra_event(0, DIM, swap("a")), D::Allow));
    assert!(matches!(mods.extra_event(1, DIM, swap("a")), D::Cancel));
}

#[test]
fn fluid_events_do_not_exhaust_swap_hands_budget() {
    let mut mods = load("events", false);
    for _ in 0..300 {
        mods.extra_event(0, DIM, FluidFlow(((1, 2, 3), "water".into(), 0, 1)));
    }
    assert!(matches!(mods.extra_event(0, DIM, swap("Alex")), D::Cancel));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn extra_event_trap_discards_broadcast_and_stops_guest() {
    let mut mods = load("trap", false);
    assert!(matches!(mods.extra_event(0, DIM, swap("trap")), D::Allow));
    let outputs = mods.drain();
    assert!(outputs.iter().any(|o| matches!(o, Output::Stopped { .. })));
    assert!(
        !outputs
            .iter()
            .any(|o| matches!(o, Output::Broadcast { .. }))
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
}

#[test]
fn extra_event_import_requires_capability() {
    let mods = load("denied", true);
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(s) if s.contains("uses capability server-extra-events, missing from horizon-mod.toml"))
    );
}

#[test]
fn old_server_without_extra_hooks_still_runs() {
    let mut mods = load("legacy", false);
    assert!(matches!(mods.extra_event(0, DIM, swap("a")), D::Allow));
    assert_eq!(mods.entries()[0].status, Status::Running);
}
