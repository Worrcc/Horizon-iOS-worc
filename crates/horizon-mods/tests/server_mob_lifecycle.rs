//! Real SDK components through the registry scanner, manifest and server runtime.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Package, Runs, Snapshot, Status, api_level, manifest::componentize};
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
        .join("mob-lifecycle-fixture");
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
        FIXTURE.get_or_init(|| build("server-mob-lifecycle"))
    };
    let manifest = if test == "denied" {
        manifest.replace(", \"server-mob-lifecycle\"", "")
    } else {
        manifest.clone()
    };
    let symbols = api_level::imports(wasm).unwrap();
    let level = api_level::needed(symbols.iter().map(String::as_str)).0;
    assert_eq!(level == 95, test != "legacy");
    static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "mob-lifecycle-{test}-{}-{}",
        std::process::id(),
        LOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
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

#[test]
fn conversion_split_despawn_spawn_cluster_and_baby_spawn() {
    let mut mods = load("spawning");
    assert!(mods.conversion(1, "minecraft:zombie", "minecraft:drowned"));
    assert!(!mods.conversion(1, "minecraft:pig", "minecraft:piglin"));
    assert_eq!(mods.split(2, "minecraft:slime", 4, 2, 2), Some(3));
    assert_eq!(mods.split(2, "minecraft:slime", 4, 2, 3), None);
    assert_eq!(mods.split(2, "minecraft:slime", 4, 2, 77), Some(0));
    assert_eq!(mods.split(2, "minecraft:slime", 4, 2, 99), None);
    assert!(mods.despawn(7, "minecraft:cow"));
    assert!(!mods.despawn(8, "minecraft:cow"));
    assert_eq!(mods.spawn_cluster_size("minecraft:bat", POS, 4), Some(6));
    assert_eq!(mods.spawn_cluster_size("minecraft:bat", POS, 99), None);
    assert_eq!(mods.spawn_cluster_size("minecraft:cow", POS, 4), None);
    assert!(mods.baby_spawn(10, 11, "", "minecraft:mule"));
    assert!(!mods.baby_spawn(10, 11, "Alex", "minecraft:mule"));
    assert_eq!(
        messages(&mut mods),
        [
            "convert 1 minecraft:zombie -> minecraft:drowned",
            "convert 1 minecraft:pig -> minecraft:piglin",
            "split 2 minecraft:slime 4 2 2",
            "split 2 minecraft:slime 4 2 3",
            "split 2 minecraft:slime 4 2 77",
            "split 2 minecraft:slime 4 2 99",
        ]
    );
}

#[test]
fn animal_tame_enderman_anger_armor_and_equipment() {
    let mut mods = load("combat");
    assert!(mods.animal_tame("Alex", 12, "minecraft:wolf", "minecraft:bone"));
    assert!(!mods.animal_tame("Steve", 12, "minecraft:wolf", "minecraft:bone"));
    assert!(mods.enderman_anger(13, "Steve"));
    assert!(!mods.enderman_anger(13, "Alex"));
    assert_eq!(
        mods.armor_hurt(
            14,
            "minecraft:zombie",
            "chest",
            "minecraft:iron_chestplate",
            5
        ),
        Some(4)
    );
    assert_eq!(
        mods.armor_hurt(
            14,
            "minecraft:zombie",
            "chest",
            "minecraft:iron_chestplate",
            0
        ),
        None
    );
    assert_eq!(
        mods.equipment_drop_chance(
            15,
            "minecraft:zombie",
            "mainhand",
            "minecraft:iron_sword",
            0.085
        ),
        Some(0.585)
    );
    assert_eq!(
        mods.equipment_drop_chance(
            15,
            "minecraft:zombie",
            "mainhand",
            "minecraft:iron_sword",
            -1.0
        ),
        None
    );
}

#[test]
fn village_siege_custom_spawners_griefing_invulnerability_and_item_expire() {
    let mut mods = load("world");
    assert!(mods.village_siege("minecraft:overworld", "Alex", [1.0, 64.0, 2.0]));
    assert!(!mods.village_siege("minecraft:the_nether", "Alex", [1.0, 64.0, 2.0]));
    assert_eq!(mods.custom_spawners("minecraft:zombie", POS, 3), Some(4));
    assert_eq!(mods.custom_spawners("minecraft:zombie", POS, 99), None);
    assert!(mods.mob_griefing(16, "minecraft:zombie", POS, "break"));
    assert!(!mods.mob_griefing(16, "minecraft:zombie", POS, "place"));
    assert!(mods.invulnerability_check(17, "minecraft:zombie", "minecraft:fall", 4.0));
    assert!(!mods.invulnerability_check(17, "minecraft:zombie", "minecraft:fall", 0.0));
    assert_eq!(mods.item_expire(18, "minecraft:stone", 2, 0), Some(100));
    assert_eq!(mods.item_expire(18, "minecraft:stone", 2, 32766), None);
    assert_eq!(mods.item_expire(18, "minecraft:dirt", 2, 0), None);
}

#[test]
fn budget_overrun_skips_calls_but_never_stops_the_mod() {
    let mut mods = load("world");
    // Mob-griefing is asked per block: fill its budget (256 calls per tick).
    for _ in 0..256 {
        assert!(mods.mob_griefing(16, "minecraft:zombie", POS, "break"));
    }
    // The next ask is skipped and answers the default instead of stopping the mod.
    assert!(!mods.mob_griefing(16, "minecraft:zombie", POS, "break"));
    assert_eq!(mods.entries()[0].status, Status::Running);
    // Other kinds keep their own budget, so a veto still reaches the mod.
    assert!(mods.despawn(7, "minecraft:cow"));
    assert_eq!(mods.entries()[0].status, Status::Running);
    // A new tick refills every budget.
    mods.set_snapshot(Snapshot {
        tick: 1,
        ..Snapshot::default()
    });
    assert!(mods.mob_griefing(16, "minecraft:zombie", POS, "break"));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn trap_discards_broadcast_and_stops_only_that_mod() {
    let mut mods = load("trap");
    assert!(!mods.conversion(1, "trap", "minecraft:drowned"));
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(messages(&mut mods).is_empty());
    assert!(!mods.conversion(1, "minecraft:zombie", "minecraft:drowned"));
    assert!(!mods.despawn(7, "minecraft:cow"));
}

#[test]
fn denied_and_legacy_mods_load_without_callbacks() {
    for case in ["denied", "legacy"] {
        let mut mods = load(case);
        assert!(!mods.wants_mob_lifecycle());
        assert!(!mods.conversion(1, "minecraft:zombie", "minecraft:drowned"));
        assert_eq!(mods.split(2, "minecraft:slime", 4, 2, 2), None);
        assert!(!mods.despawn(7, "minecraft:cow"));
        assert_eq!(mods.item_expire(18, "minecraft:stone", 2, 0), None);
        assert!(messages(&mut mods).is_empty());
        assert_eq!(mods.entries()[0].status, Status::Running);
    }
}
