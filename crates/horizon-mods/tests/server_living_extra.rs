#![cfg(all(feature = "runtime", feature = "pack"))]

use horizon_mods::{
    LivingActor, LivingExtraDecision as D, LivingExtraEvent as E, LivingStack, Mods, Output,
    Package, Runs, Status, api_level, manifest::componentize,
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
        let guest = GUEST.get_or_init(|| build("server-living-extra"));
        let imports = api_level::imports(guest).unwrap();
        assert_eq!(api_level::needed(imports.iter().map(String::as_str)).0, 105);
        (
            guest.clone(),
            include_str!("../../../fixtures/ports/server-living-extra/horizon-mod.toml"),
        )
    };
    let manifest = if denied {
        manifest.replace(", \"server-living-extra\"", "")
    } else {
        manifest.to_owned()
    };
    static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "horizon-extra105-{}-{name}-{}",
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
        assert_eq!(facts.api_level, Some(105));
        assert!(facts.capabilities.contains(&Capability::ServerLivingExtra));
    }
    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    fs::remove_dir_all(dir).unwrap();
    mods
}

fn actor(kind: &str, player: Option<&str>) -> LivingActor {
    LivingActor {
        id: 7,
        kind: kind.into(),
        player: player.map(str::to_owned),
    }
}

fn stack(item: &str) -> LivingStack {
    LivingStack {
        item: item.into(),
        count: 1,
        components: None,
    }
}

fn effect(player: Option<&str>, id: &str) -> E {
    E::EffectApplicable((actor("minecraft:player", player), id.into(), 100, 0))
}

#[test]
fn living_events_deliver_payloads_and_apply_only_fitting_decisions() {
    let mut mods = load("events", false);
    assert!(mods.wants_living_extra());
    let a = || actor("minecraft:player", Some("alex"));
    let start = |item: &str| E::UseStart((a(), stack(item), 32));
    assert!(matches!(
        mods.living_extra(DIM, start("minecraft:shield")),
        D::Cancel
    ));
    assert!(matches!(
        mods.living_extra(DIM, start("minecraft:golden_apple")),
        D::Duration(40)
    ));
    let tick = E::UseTick((a(), stack("minecraft:golden_apple"), 30));
    assert!(matches!(mods.living_extra(DIM, tick), D::Duration(3)));
    let stop = E::UseStop((a(), stack("minecraft:bow"), 5));
    assert!(matches!(mods.living_extra(DIM, stop), D::Cancel));
    let ammo = E::GetProjectile((a(), stack("minecraft:bow"), None));
    assert!(matches!(
        mods.living_extra(DIM, ammo),
        D::Projectile(s) if s.item == "minecraft:spectral_arrow"
    ));
    assert!(matches!(mods.living_extra(DIM, E::Jump(a())), D::Allow));
    let kill = E::KilledOther((a(), actor("minecraft:cow", None), "minecraft:arrow".into()));
    assert!(matches!(mods.living_extra(DIM, kill), D::Allow));
    assert!(matches!(
        mods.living_extra(DIM, effect(None, "minecraft:poison")),
        D::Cancel
    ));
    assert!(matches!(
        mods.living_extra(DIM, effect(None, "minecraft:speed")),
        D::Allow
    ));
    let death = E::Death((actor("minecraft:cow", None), "minecraft:generic".into(), 0));
    assert!(matches!(mods.living_extra(DIM, death), D::Cancel));
    let lines: Vec<_> = mods
        .drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 10);
    assert!(lines[0].contains("minecraft:the_end") && lines[0].contains("alex"));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn each_players_budget_is_their_own_and_recovers_next_tick() {
    let mut mods = load("budget", false);
    mods.set_event_tick(1);
    let poison = |mods: &mut Mods, who| mods.living_extra(DIM, effect(who, "minecraft:poison"));
    for _ in 0..64 {
        assert!(matches!(poison(&mut mods, Some("alex")), D::Cancel));
    }
    assert!(matches!(poison(&mut mods, Some("alex")), D::Allow));
    assert!(matches!(poison(&mut mods, Some("steve")), D::Cancel));
    // Each event spends its own allowance.
    let steve = || actor("minecraft:player", Some("steve"));
    for _ in 0..300 {
        mods.living_extra(DIM, E::Jump(steve()));
    }
    let tick = E::UseTick((steve(), stack("minecraft:golden_apple"), 30));
    assert!(matches!(mods.living_extra(DIM, tick), D::Duration(3)));
    let start = || E::UseStart((steve(), stack("minecraft:apple"), 32));
    for _ in 0..64 {
        assert!(matches!(mods.living_extra(DIM, start()), D::Allow));
    }
    // A flooded use start is refused.
    assert!(matches!(mods.living_extra(DIM, start()), D::Cancel));
    assert!(matches!(poison(&mut mods, Some("steve")), D::Cancel));
    for _ in 0..256 {
        assert!(matches!(poison(&mut mods, None), D::Cancel));
    }
    assert!(matches!(poison(&mut mods, None), D::Allow));
    mods.set_event_tick(2);
    assert!(matches!(poison(&mut mods, Some("alex")), D::Cancel));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn living_event_trap_discards_broadcast_and_stops_guest() {
    let mut mods = load("trap", false);
    assert!(matches!(
        mods.living_extra(DIM, effect(None, "minecraft:levitation")),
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
    assert!(!mods.wants_living_extra());
}

#[test]
fn living_extra_import_requires_capability() {
    let mods = load("denied", true);
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(s) if s.contains("uses capability server-living-extra, missing from horizon-mod.toml"))
    );
}

#[test]
fn old_server_without_living_extra_hooks_still_runs() {
    let mut mods = load("legacy", false);
    assert!(matches!(
        mods.living_extra(DIM, effect(None, "minecraft:poison")),
        D::Allow
    ));
    assert_eq!(mods.entries()[0].status, Status::Running);
}
