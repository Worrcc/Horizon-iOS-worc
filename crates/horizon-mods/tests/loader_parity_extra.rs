//! API 116: the server-loader-parity-extra export through the server runtime.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    HarvestAsk, Mods, Output, Package, Runs, Status, api_level, manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

fn build(port: &str) -> (String, Vec<u8>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("fixtures/ports").join(port);
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
        .join("loader-parity-extra-fixture");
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

fn load(denied: bool) -> Mods {
    static FIXTURE: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    let (manifest, wasm) = FIXTURE.get_or_init(|| build("server-loader-parity-extra"));
    let manifest = if denied {
        manifest.replace(", \"server-loader-parity-extra\"", "")
    } else {
        manifest.clone()
    };
    let symbols = api_level::imports(wasm).unwrap();
    assert_eq!(api_level::needed(symbols.iter().map(String::as_str)).0, 116);
    let dir = std::env::temp_dir().join(format!(
        "loader-parity-extra-{denied}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("fixture.hmod");
    fs::write(&path, Package::write(&manifest, wasm).unwrap()).unwrap();
    let mut mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    assert_eq!(mods.entries()[0].status, Status::Running);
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

const AT: [f64; 3] = [1.5, 64.0, -2.5];
const POS: [i32; 3] = [1, 64, -3];
const NETHER: &str = "minecraft:the_nether";

fn respawn(mods: &mut Mods, player: &str) -> Option<(String, [f64; 3], f32, f32)> {
    mods.loader_respawn_transition(player, ("minecraft:overworld", AT, 0.0, 0.0), true, |d| {
        d.starts_with("minecraft:")
    })
}

fn speed(mods: &mut Mods, player: &str, item: &str) -> f32 {
    mods.loader_break_speed(player, item, "minecraft:stone", POS, 2.0)
}

fn harvest(mods: &mut Mods, kind: HarvestAsk, player: &str, item: &str) -> bool {
    mods.loader_harvest_check(kind, player, item, "minecraft:stone", POS, true)
}

#[test]
fn respawns_and_digs_deliver_and_answer() {
    let mut mods = load(false);
    assert!(mods.wants_loader_extra());
    assert_eq!(
        respawn(&mut mods, "Alex"),
        Some((NETHER.into(), [10.5, 70.0, -3.5], 90.0, 90.0))
    );
    assert_eq!(
        messages(&mut mods),
        ["respawn Alex minecraft:overworld (1.5, 64.0, -2.5) true"]
    );
    for ignored in ["Steve", "bad", "far", "nowhere"] {
        assert_eq!(respawn(&mut mods, ignored), None);
    }
    messages(&mut mods);
    assert_eq!(speed(&mut mods, "Alex", ""), 2.0);
    assert_eq!(speed(&mut mods, "Alex", "minecraft:feather"), 10.0);
    assert_eq!(speed(&mut mods, "Alex", "minecraft:netherite_pickaxe"), 0.0);
    assert_eq!(speed(&mut mods, "Alex", "minecraft:blaze_rod"), 0.0);
    assert!(harvest(&mut mods, HarvestAsk::Dig, "Alex", ""));
    assert!(!harvest(
        &mut mods,
        HarvestAsk::Break,
        "Alex",
        "minecraft:bone"
    ));
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert_eq!(respawn(&mut mods, "trap"), None);
    assert_ne!(mods.entries()[0].status, Status::Running);
    assert!(!mods.wants_loader_extra());
    assert_eq!(speed(&mut mods, "Alex", "minecraft:netherite_pickaxe"), 2.0);
}

#[test]
fn a_flood_refuses_without_stopping_the_mod() {
    let mut mods = load(false);
    for _ in 0..4 {
        assert!(respawn(&mut mods, "Alex").is_some());
    }
    for _ in 0..64 {
        assert_eq!(speed(&mut mods, "Steve", ""), 2.0);
        assert!(harvest(&mut mods, HarvestAsk::Dig, "Steve", ""));
    }
    messages(&mut mods);
    assert_eq!(respawn(&mut mods, "Alex"), None);
    assert_eq!(speed(&mut mods, "Steve", ""), 0.0);
    assert!(!harvest(&mut mods, HarvestAsk::Dig, "Steve", ""));
    assert!(messages(&mut mods).is_empty());
    // A dig flood leaves the real break's question alone, and other players.
    assert!(harvest(&mut mods, HarvestAsk::Break, "Steve", ""));
    assert_eq!(speed(&mut mods, "Alex", ""), 2.0);
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.set_snapshot(horizon_mods::Snapshot {
        tick: 1,
        ..Default::default()
    });
    assert_eq!(speed(&mut mods, "Steve", ""), 2.0);
}

#[test]
fn a_component_without_the_capability_hears_nothing() {
    let mut mods = load(true);
    assert!(!mods.wants_loader_extra());
    assert_eq!(respawn(&mut mods, "Alex"), None);
    assert_eq!(speed(&mut mods, "Alex", "minecraft:netherite_pickaxe"), 2.0);
    assert!(harvest(
        &mut mods,
        HarvestAsk::Break,
        "Alex",
        "minecraft:bone"
    ));
    assert!(messages(&mut mods).is_empty());
}
