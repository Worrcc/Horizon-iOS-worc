//! Real SDK components through the registry scanner, manifest and server runtime.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Package, Runs, Status, api_level, manifest::componentize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const POS: [i32; 3] = [3, 64, -2];
const BOW: &str = "minecraft:bow";

fn build(port: &str) -> (String, Vec<u8>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("fixtures/ports").join(port);
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
        .join("player-items-fixture");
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
        FIXTURE.get_or_init(|| build("server-player-items"))
    };
    let manifest = if test == "denied" {
        manifest.replace(", \"server-player-items\"", "")
    } else {
        manifest.clone()
    };
    let symbols = api_level::imports(wasm).unwrap();
    let level = api_level::needed(symbols.iter().map(String::as_str)).0;
    assert_eq!(level == 90, test != "legacy");
    let dir = std::env::temp_dir().join(format!("player-items-{test}-{}", std::process::id()));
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

#[test]
fn anvil_update_craft_and_grindstone() {
    let mut mods = load("stations");
    assert_eq!(mods.anvil_update("Alex", POS, BOW, 4), Some(3));
    assert_eq!(
        messages(&mut mods),
        ["update Alex (3, 64, -2) minecraft:bow 4"]
    );
    assert_eq!(mods.anvil_update("Alex", POS, BOW, 1), Some(0));
    assert_eq!(mods.anvil_update("Alex", POS, BOW, 41), None);
    assert!(mods.anvil_craft("Alex", POS, BOW));
    assert!(!mods.anvil_craft("Steve", POS, BOW));
    assert!(mods.grindstone("Alex", POS, BOW));
    assert!(!mods.grindstone("Alex", POS, "minecraft:book"));
}

#[test]
fn enchant_item_villager_trade_and_item_fished() {
    let mut mods = load("rewards");
    mods.enchant_item("Alex", POS, BOW, 3);
    mods.villager_trade("Alex", 42, "minecraft:villager", "minecraft:bread", 5);
    assert_eq!(
        messages(&mut mods),
        [
            "enchant Alex (3, 64, -2) minecraft:bow 3",
            "trade Alex 42 minecraft:villager minecraft:bread 5"
        ]
    );
    assert!(mods.item_fished("Alex", "minecraft:cod", 2));
    assert!(!mods.item_fished("Alex", "minecraft:cod", 1));
}

#[test]
fn set_spawn_can_sleep_and_wake_up() {
    let mut mods = load("sleep");
    assert!(mods.set_spawn("Alex", "minecraft:overworld", POS, "bed"));
    assert!(!mods.set_spawn("Alex", "minecraft:overworld", POS, "command"));
    assert!(mods.can_sleep("Alex", POS));
    assert!(!mods.can_sleep("Alex", [1, 65, 3]));
    mods.wake_up("Alex", POS);
    assert_eq!(messages(&mut mods), ["wake Alex (3, 64, -2)"]);
}

#[test]
fn hotbar_slot_switch_and_item_stacked_on_other() {
    let mut mods = load("click");
    assert!(mods.hotbar_slot_switch("Alex", 1, 8));
    assert!(!mods.hotbar_slot_switch("Alex", 8, 1));
    assert!(mods.item_stacked_on_other("Alex", "minecraft:stone", "minecraft:bundle", true));
    assert!(!mods.item_stacked_on_other("Alex", "minecraft:stone", "minecraft:bundle", false));
}

#[test]
fn trap_discards_broadcast_and_cost_edit() {
    let mut mods = load("trap");
    assert_eq!(mods.anvil_update("trap", POS, BOW, 4), None);
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(messages(&mut mods).is_empty());
    assert!(!mods.anvil_craft("Alex", POS, BOW));
}

#[test]
fn denied_and_legacy_mods_load_without_callbacks() {
    for case in ["denied", "legacy"] {
        let mut mods = load(case);
        assert!(!mods.wants_player_items());
        assert!(!mods.can_sleep("Alex", POS));
        assert_eq!(mods.anvil_update("Alex", POS, BOW, 4), None);
        assert!(messages(&mut mods).is_empty());
        assert_eq!(mods.entries()[0].status, Status::Running);
    }
}

#[test]
fn a_flood_is_refused_for_that_player_and_callback_only() {
    let mut mods = load("flood");
    for _ in 0..256 {
        assert!(!mods.hotbar_slot_switch("Steve", 1, 2));
        assert_eq!(mods.anvil_update("Steve", POS, "minecraft:bow", 5), Some(4));
        mods.wake_up("Steve", POS);
    }
    mods.drain();
    assert!(mods.hotbar_slot_switch("Steve", 1, 2), "refused past the budget");
    // Cost 0 leaves no result, so the flood cannot get vanilla's price.
    assert_eq!(mods.anvil_update("Steve", POS, "minecraft:bow", 5), Some(0));
    mods.wake_up("Steve", POS);
    assert!(messages(&mut mods).is_empty());
    assert!(!mods.anvil_craft("Steve", POS, "minecraft:bow"));
    assert!(!mods.hotbar_slot_switch("Alex", 8, 1));
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.set_snapshot(horizon_mods::Snapshot { tick: 1, ..Default::default() });
    assert!(!mods.hotbar_slot_switch("Steve", 1, 2));
}
