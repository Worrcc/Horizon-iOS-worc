#![cfg(all(feature = "runtime", feature = "pack"))]

use horizon_mods::{
    MiscDecision as D, MiscEvent::*, Mods, Output, Package, Runs, Status, api_level,
    manifest::componentize,
};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const DIM: &str = "minecraft:the_end";

fn unique() -> usize {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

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
        let guest = GUEST.get_or_init(|| build("server-world-misc"));
        let imports = api_level::imports(guest).unwrap();
        assert_eq!(api_level::needed(imports.iter().map(String::as_str)).0, 96);
        (
            guest.clone(),
            include_str!("../../../fixtures/ports/server-world-misc/horizon-mod.toml"),
        )
    };
    let manifest = if denied {
        manifest.replace(", \"server-world-misc\"", "")
    } else {
        manifest.to_owned()
    };
    let dir = std::env::temp_dir().join(format!(
        "horizon-world96-{}-{name}-{}",
        std::process::id(),
        unique()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("test.hmod");
    fs::write(&path, Package::write(&manifest, &component).unwrap()).unwrap();
    #[cfg(feature = "index")]
    if name == "events" {
        use horizon_mods::{Capability, index};
        let facts = index::inspect(&index::Kind::Mod, &path).unwrap();
        assert_eq!(facts.api_level, Some(96));
        assert!(facts.capabilities.contains(&Capability::ServerWorldMisc));
    }
    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    fs::remove_dir_all(dir).unwrap();
    mods
}

#[test]
fn misc_events_deliver_context_and_validate_decisions() {
    let mut mods = load("events", false);
    let pos = (-1, 64, 3);
    let at = (1.5, 2., 3.);
    for event in [
        ChunkWatch((42, -1, 3)),
        ChunkUnwatch((42, -1, 3)),
        ChunkTicketLevel((-1, 3, 32, 31)),
        LootTableContext(("minecraft:blocks/stone".into(), at)),
    ] {
        assert!(matches!(mods.world_misc(0, DIM, event), D::Allow));
    }
    for event in [
        VanillaGameEvent((pos, "minecraft:step".into())),
        LevelSoundPlay((pos, "minecraft:block.stone.hit".into(), 0.5, 1.)),
        ExplosionKnockback((42, at, (0., 1., -0.25))),
        CreateFluidSource((pos, "minecraft:water".into())),
        AlterGround((pos, "minecraft:podzol".into())),
        BlockGrowFeature((pos, "minecraft:oak".into())),
    ] {
        assert!(matches!(mods.world_misc(0, DIM, event), D::Cancel));
    }
    let stat = |n| StatAward((42, "minecraft:custom".into(), "minecraft:jump".into(), n));
    assert!(matches!(
        mods.world_misc(0, DIM, stat(3)),
        D::ReplaceStat(6)
    ));
    assert!(matches!(mods.world_misc(0, DIM, stat(-1)), D::Allow));
    let lines: Vec<_> = mods
        .drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 12);
    for (line, value) in lines.iter().zip([
        "42, -1, 3",
        "42, -1, 3",
        "32, 31",
        "minecraft:blocks/stone",
        "minecraft:step",
        "minecraft:block.stone.hit",
        "-0.25",
        "minecraft:water",
        "minecraft:podzol",
        "minecraft:oak",
        "minecraft:jump",
        "minecraft:jump",
    ]) {
        assert!(line.contains(DIM) && line.contains(value), "{line}");
    }
    mods.world_misc(0, DIM, VanillaGameEvent((pos, "off".into())));
    assert!(matches!(mods.world_misc(0, DIM, stat(3)), D::Allow));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn world_misc_budget_recovers_next_tick() {
    let mut mods = load("budget", false);
    for _ in 0..256 {
        assert!(matches!(
            mods.world_misc(0, DIM, AlterGround(((1, 2, 3), "minecraft:dirt".into()))),
            D::Cancel
        ));
    }
    assert!(matches!(
        mods.world_misc(0, DIM, AlterGround(((1, 2, 3), "minecraft:dirt".into()))),
        D::Allow
    ));
    assert!(matches!(
        mods.world_misc(1, DIM, AlterGround(((1, 2, 3), "minecraft:dirt".into()))),
        D::Cancel
    ));
}

#[test]
fn noisy_events_cannot_exhaust_the_veto_budget() {
    let mut mods = load("budget", false);
    // 256 observations fill the observation budget at tick 0.
    for _ in 0..256 {
        assert!(matches!(
            mods.world_misc(0, DIM, ChunkWatch((1, 2, 3))),
            D::Allow
        ));
    }
    // A veto still reaches the mod: the budgets are separate. Under one
    // shared budget this call was silently allowed instead.
    assert!(matches!(
        mods.world_misc(0, DIM, AlterGround(((1, 2, 3), "minecraft:dirt".into()))),
        D::Cancel
    ));
    // ...and the veto budget has its own 256 per tick.
    for _ in 0..255 {
        assert!(matches!(
            mods.world_misc(0, DIM, AlterGround(((1, 2, 3), "minecraft:dirt".into()))),
            D::Cancel
        ));
    }
    assert!(matches!(
        mods.world_misc(0, DIM, AlterGround(((1, 2, 3), "minecraft:dirt".into()))),
        D::Allow
    ));
    assert!(matches!(
        mods.world_misc(1, DIM, AlterGround(((1, 2, 3), "minecraft:dirt".into()))),
        D::Cancel
    ));
}

#[test]
fn world_misc_trap_discards_broadcast_and_stops_guest() {
    let mut mods = load("trap", false);
    assert!(matches!(
        mods.world_misc(0, DIM, VanillaGameEvent(((1, 2, 3), "trap".into()))),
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
}

#[test]
fn world_misc_import_requires_capability() {
    let mods = load("denied", true);
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(s) if s.contains("uses capability server-world-misc, missing from horizon-mod.toml"))
    );
}

#[test]
fn old_server_without_world_misc_still_runs() {
    let mut mods = load("legacy", false);
    assert!(matches!(
        mods.world_misc(0, DIM, AlterGround(((1, 2, 3), "minecraft:dirt".into()))),
        D::Allow
    ));
    assert_eq!(mods.entries()[0].status, Status::Running);
}
