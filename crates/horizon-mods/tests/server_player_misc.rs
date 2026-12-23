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

fn build(port: &str) -> (String, Vec<u8>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("fixtures/ports").join(port);
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
        .join("player-misc-fixture");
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
        legacy = build("server-player-misc-legacy");
        &legacy
    } else {
        FIXTURE.get_or_init(|| build("server-player-misc"))
    };
    let manifest = if test == "denied" {
        manifest.replace(", \"server-player-misc\"", "")
    } else {
        manifest.clone()
    };
    let symbols = api_level::imports(wasm).unwrap();
    let level = api_level::needed(symbols.iter().map(String::as_str)).0;
    assert_eq!(level == 97, test != "legacy");
    let dir = std::env::temp_dir().join(format!("player-misc-{test}-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("fixture.hmod");
    fs::write(&path, Package::write(&manifest, wasm).unwrap()).unwrap();
    let mut paths = vec![path];
    if test == "pair" {
        let second = dir.join("second.hmod");
        let manifest = manifest.replace("server_player_misc_fixture", "second_fixture");
        fs::write(&second, Package::write(&manifest, wasm).unwrap()).unwrap();
        paths.push(second);
    }
    let mut mods = Mods::load_for(Runs::Server, &paths, |_| true, |_| false);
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
fn permissions_phantom_destroy_and_respawn_can_veto() {
    let mut mods = load("veto");
    assert!(mods.permissions_changed("trap", 0, 2));
    assert!(!mods.permissions_changed("Alex", 0, 2));
    assert_eq!(messages(&mut mods), ["permissions trap 0 2", "permissions Alex 0 2"]);
    assert!(mods.phantom_spawn("Alex", POS, 3));
    assert!(!mods.phantom_spawn("Alex", POS, 2));
    assert!(mods.destroy_item("Alex", "minecraft:elytra", "chest"));
    assert!(!mods.destroy_item("Alex", "minecraft:bow", "mainhand"));
    assert_eq!(
        messages(&mut mods),
        [
            "phantom Alex (3, 64, -2) 3",
            "phantom Alex (3, 64, -2) 2",
            "destroy Alex minecraft:elytra chest",
            "destroy Alex minecraft:bow mainhand",
        ]
    );
    assert!(mods.respawn_position("Alex", "minecraft:overworld", POS, "command"));
    assert!(!mods.respawn_position("Alex", "minecraft:overworld", POS, "bed"));
    assert!(mods.custom_click_action("Alex", "attack", "minecraft:stick"));
    assert!(!mods.custom_click_action("Alex", "use", "minecraft:stick"));
}

#[test]
fn modifiers_replace_values_and_ignore_invalid_answers() {
    let mut mods = load("modify");
    assert_eq!(mods.item_attribute_modifier("Alex", "minecraft:max_health", 20.0), 22.0);
    // NaN is rejected and the original amount stays.
    assert_eq!(mods.item_attribute_modifier("Alex", "minecraft:scale", 0.0), 0.0);
    assert_eq!(mods.flyable_fall("Alex", 10.0), 7.0);
    assert_eq!(mods.flyable_fall("Alex", 2.0), 2.0);
    // An infinite fall distance is rejected; the original stays.
    assert_eq!(mods.flyable_fall("trap", 4.0), 4.0);
    assert_eq!(mods.reduced_fall("trap", 4.0, 1.0), 1.0);
    assert_eq!(mods.reduced_fall("Alex", 10.0, 0.0), 7.0);
    assert_eq!(mods.xp_change("Alex", 5, "command"), 10);
    assert_eq!(mods.xp_change("Alex", 5, "orb"), 5);
    assert_eq!(mods.enchantment_level("Alex", "minecraft:sword", "minecraft:sharpness", 3), 4);
    assert_eq!(mods.enchantment_level("Alex", "minecraft:sword", "minecraft:sharpness", 4), 0);
    assert_eq!(mods.enchantment_level("Alex", "minecraft:sword", "minecraft:sharpness", 255), 255);
}

#[test]
fn observations_deliver_payloads_in_order() {
    let mut mods = load("observe");
    mods.client_information_updated("Alex", "en_us", 12, "main");
    mods.negotiation("Alex", 2);
    mods.brewed_potion("Alex", POS, "minecraft:potion");
    assert!(mods.enchanted_loot("Alex", "minecraft:golden_sword", 1, "true"));
    assert!(!mods.enchanted_loot("Alex", "minecraft:golden_sword", 1, "false"));
    assert_eq!(
        messages(&mut mods),
        [
            "info Alex en_us 12 main",
            "negotiated Alex 2",
            "brewed Alex (3, 64, -2) minecraft:potion",
            "loot Alex minecraft:golden_sword 1 true",
            "loot Alex minecraft:golden_sword 1 false",
        ]
    );
}

#[test]
fn observers_fan_out_modifiers_compose_and_first_veto_stops_dispatch() {
    let mut mods = load("pair");
    mods.client_information_updated("Alex", "fr_fr", 8, "left");
    assert_eq!(messages(&mut mods), ["info Alex fr_fr 8 left"; 2]);
    assert_eq!(mods.xp_change("Alex", 3, "command"), 12);
    assert!(!mods.enchanted_loot("Alex", "minecraft:book", 1, "false"));
    assert_eq!(messages(&mut mods), ["loot Alex minecraft:book 1 false"]);
}

#[test]
fn trapping_loot_listener_preserves_stack_and_discards_broadcast() {
    let mut mods = load("loot-trap");
    assert!(mods.enchanted_loot("trap", "minecraft:bow", 1, "true"));
    assert!(messages(&mut mods).is_empty());
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
}

#[test]
fn trap_discards_outputs_and_stops_only_that_mod() {
    let mut mods = load("trap");
    assert_eq!(mods.xp_change("trap", 5, "command"), 5);
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(messages(&mut mods).is_empty());
    assert!(!mods.permissions_changed("Alex", 0, 1));
}

#[test]
fn denied_and_legacy_mods_load_without_callbacks() {
    for case in ["denied", "legacy"] {
        let mut mods = load(case);
        assert!(!mods.wants_player_misc());
        assert!(!mods.phantom_spawn("Alex", POS, 3));
        assert!(mods.enchanted_loot("Alex", "minecraft:bow", 1, "false"));
        assert_eq!(mods.xp_change("Alex", 5, "command"), 5);
        assert!(messages(&mut mods).is_empty());
        assert_eq!(mods.entries()[0].status, Status::Running);
    }
}

#[test]
fn missing_server_player_misc_capability_is_refused_at_load() {
    static BASE: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    let (manifest, wasm) = BASE.get_or_init(|| build("server-player-misc"));
    let denied = manifest.replace(", \"server-player-misc\"", "");
    let m = horizon_mods::manifest::Manifest::parse(&denied).unwrap();
    let symbols = api_level::imports(wasm).unwrap();
    let err = m
        .check_imports(symbols.iter().map(String::as_str))
        .unwrap_err();
    assert!(err.contains("server-player-misc"), "{err}");
}

#[test]
fn denied_component_with_export_stays_silent_and_running() {
    // A manifest without the capability keeps loading and running even when
    // the component still carries the export: it receives no callbacks.
    static BASE: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    let (manifest, wasm) = BASE.get_or_init(|| build("server-player-misc"));
    let denied = manifest.replace(", \"server-player-misc\"", "");
    let dir = std::env::temp_dir().join(format!(
        "player-misc-denied-export-{}",
        std::process::id()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("fixture.hmod");
    fs::write(&path, Package::write(&denied, wasm).unwrap()).unwrap();
    let mut mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.drain();
    assert!(!mods.wants_player_misc());
    assert!(!mods.phantom_spawn("Alex", POS, 3));
    assert_eq!(mods.xp_change("Alex", 5, "command"), 5);
    assert!(messages(&mut mods).is_empty());
    assert_eq!(mods.entries()[0].status, Status::Running);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_flood_gains_nothing_and_leaves_the_mod_running() {
    let mut mods = load("flood");
    for _ in 0..256 {
        assert!(!mods.custom_click_action("Steve", "use", "minecraft:stick"));
        assert!(!mods.respawn_position("Steve", "minecraft:overworld", POS, "bed"));
        assert_eq!(mods.item_attribute_modifier("Steve", "minecraft:max_health", 1.0), 3.0);
        assert!(!mods.phantom_spawn("Steve", POS, 3));
    }
    messages(&mut mods);
    assert!(mods.custom_click_action("Steve", "use", "minecraft:stick"));
    assert!(mods.respawn_position("Steve", "minecraft:overworld", POS, "bed"));
    assert_eq!(mods.item_attribute_modifier("Steve", "minecraft:max_health", 1.0), 0.0);
    assert_eq!(mods.item_attribute_modifier("Steve", "minecraft:attack_speed", -2.0), -2.0);
    assert!(!mods.phantom_spawn("Steve", POS, 3), "the world's doing: skipped");
    assert!(messages(&mut mods).is_empty());
    // Other callbacks and other players are as before.
    assert_eq!(mods.xp_change("Steve", 5, "command"), 10);
    assert!(!mods.custom_click_action("Alex", "use", "minecraft:stick"));
    assert!(mods.custom_click_action("Alex", "attack", "minecraft:stick"));
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.set_snapshot(horizon_mods::Snapshot { tick: 1, ..Default::default() });
    assert!(!mods.custom_click_action("Steve", "use", "minecraft:stick"));
}
