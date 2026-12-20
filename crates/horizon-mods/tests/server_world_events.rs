#![cfg(all(feature = "runtime", feature = "pack"))]

use horizon_mods::{
    Mods, Output, Package, Runs, Status, WorldDecision as D, WorldEvent::*, api_level,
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
        let guest = GUEST.get_or_init(|| build("server-world-events"));
        let imports = api_level::imports(guest).unwrap();
        assert_eq!(api_level::needed(imports.iter().map(String::as_str)).0, 89);
        (
            guest.clone(),
            include_str!("../../../fixtures/ports/server-world-events/horizon-mod.toml"),
        )
    };
    let manifest = if denied {
        manifest.replace(", \"server-world-events\"", "")
    } else {
        manifest.to_owned()
    };
    let dir = std::env::temp_dir().join(format!("horizon-world89-{}-{name}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("test.hmod");
    fs::write(&path, Package::write(&manifest, &component).unwrap()).unwrap();
    #[cfg(feature = "index")]
    if name == "events" {
        use horizon_mods::{Capability, index};
        let facts = index::inspect(&index::Kind::Mod, &path).unwrap();
        assert_eq!(facts.api_level, Some(89));
        assert!(facts.capabilities.contains(&Capability::ServerWorldEvents));
    }
    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    fs::remove_dir_all(dir).unwrap();
    mods
}

#[test]
fn world_events_deliver_payloads_and_apply_only_valid_decisions() {
    let mut mods = load("events", false);
    let pos = (-1, 64, 3);
    let at = (1.5, 2., 3.);
    for event in [
        ExplosionDetonate((at, 3.)),
        ExplosionAffectBlocks((at, 3., 20)),
        PistonExtend(pos),
        PistonRetract(pos),
        CropGrowth((pos, "minecraft:wheat".into())),
        Bonemeal((pos, "minecraft:oak_sapling".into())),
        NotePlay((pos, "harp".into(), 10)),
        EntityTeleport((42, at, (8., 9., 10.))),
        EntityMount((42, 43, true)),
        EntityLightning((42, at)),
    ] {
        assert!(matches!(mods.world_event(0, DIM, event), D::Cancel));
    }
    assert!(matches!(
        mods.world_event(0, DIM, EntityMount((42, 43, false))),
        D::Allow
    ));
    assert!(matches!(
        mods.world_event(0, DIM, NoteTune((pos, "harp".into(), 10))),
        D::Replace(11)
    ));
    assert!(matches!(
        mods.world_event(0, DIM, NoteTune((pos, "harp".into(), 24))),
        D::Allow
    ));
    assert!(matches!(
        mods.world_event(0, DIM, SleepFinished((50, 24000))),
        D::Replace(23990)
    ));
    assert!(matches!(
        mods.world_event(0, DIM, SleepFinished((50, 55))),
        D::Allow
    ));
    assert!(matches!(
        mods.world_event(
            0,
            DIM,
            GameRuleChanged(("advance_time".into(), "true".into()))
        ),
        D::Allow
    ));
    let lines: Vec<_> = mods
        .drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 16);
    assert!(lines[0].contains("minecraft:the_end") && lines[0].contains("1.5"));
    assert!(lines[4].contains("minecraft:wheat"));
    assert!(lines[15].contains("advance_time"));
    mods.world_event(0, DIM, GameRuleChanged(("off".into(), "true".into())));
    assert!(matches!(
        mods.world_event(0, DIM, PistonExtend(pos)),
        D::Allow
    ));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn world_event_budget_recovers_next_tick() {
    let mut mods = load("budget", false);
    for _ in 0..256 {
        assert!(matches!(
            mods.world_event(0, DIM, PistonExtend((1, 2, 3))),
            D::Cancel
        ));
    }
    assert!(matches!(
        mods.world_event(0, DIM, PistonRetract((1, 2, 3))),
        D::Allow
    ));
    assert!(matches!(
        mods.world_event(1, DIM, PistonRetract((1, 2, 3))),
        D::Cancel
    ));
}

#[test]
fn world_event_trap_discards_broadcast_and_stops_guest() {
    let mut mods = load("trap", false);
    assert!(matches!(
        mods.world_event(0, DIM, GameRuleChanged(("trap".into(), "true".into()))),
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
fn world_event_import_requires_capability() {
    let mods = load("denied", true);
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(s) if s.contains("uses capability server-world-events, missing from horizon-mod.toml"))
    );
}

#[test]
fn old_server_without_world_hooks_still_runs() {
    let mut mods = load("legacy", false);
    assert!(matches!(
        mods.world_event(0, DIM, PistonExtend((1, 2, 3))),
        D::Allow
    ));
    assert_eq!(mods.entries()[0].status, Status::Running);
}
