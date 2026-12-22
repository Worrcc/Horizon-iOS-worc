//! Behavioural tests for API 68 raw server-use callbacks, subscriptions,
//! decisions, trap isolation, budgets, capability denial and legacy mods.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    GameMode, Mods, Output, Package, Runs, ServerPlayer, ServerUseContext, ServerUseDecision,
    Snapshot, Status, manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const FIXTURE: &str = "fixtures/ports/server-use";
const LEGACY: &str = "fixtures/ports/server-use-legacy";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target"))
        .join("server-use-fixture")
}

fn build_wasm(dir: &str, features: Option<&str>) -> Vec<u8> {
    let root = root();
    let target = target_dir();
    let mut cmd = Command::new(env!("CARGO"));
    cmd.current_dir(&root)
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TARGET_DIR", &target)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(root.join(dir).join("Cargo.toml"));
    if let Some(features) = features {
        cmd.args(["--features", features]);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "building {dir} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let crate_name = format!(
        "port_{}.wasm",
        dir.rsplit('/').next().unwrap().replace('-', "_")
    );
    let path = target
        .join("wasm32-unknown-unknown/release")
        .join(crate_name);
    fs::read(path).unwrap()
}

struct Packages {
    normal: Vec<u8>,
    second: Vec<u8>,
    trap: Vec<u8>,
    denied: Vec<u8>,
    legacy: Vec<u8>,
}

fn packages() -> &'static Packages {
    static PACKAGES: OnceLock<Packages> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let root = root();
        let manifest = fs::read_to_string(root.join(FIXTURE).join("horizon-mod.toml")).unwrap();
        let core = build_wasm(FIXTURE, None);
        let wasm = componentize(&core).unwrap();
        let normal = Package::write(&manifest, &wasm).unwrap();
        let second_manifest =
            manifest.replace("id = \"server_use_fixture\"", "id = \"server_use_second\"");
        let second = Package::write(&second_manifest, &wasm).unwrap();
        let denied_manifest = manifest
            .replace(
                "capabilities = [\"players\", \"server-use\"]",
                "capabilities = [\"players\"]",
            )
            .replace(
                "experimental = [\"players\", \"server-use\"]",
                "experimental = [\"players\"]",
            );
        let denied = Package::write(&denied_manifest, &wasm).unwrap();
        let trap_core = build_wasm(FIXTURE, Some("trap"));
        let trap_manifest =
            manifest.replace("id = \"server_use_fixture\"", "id = \"server_use_trap\"");
        let trap = Package::write(&trap_manifest, &componentize(&trap_core).unwrap()).unwrap();
        let legacy_manifest =
            fs::read_to_string(root.join(LEGACY).join("horizon-mod.toml")).unwrap();
        let legacy_core = build_wasm(LEGACY, None);
        let legacy =
            Package::write(&legacy_manifest, &componentize(&legacy_core).unwrap()).unwrap();
        Packages {
            normal,
            second,
            trap,
            denied,
            legacy,
        }
    })
}

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-server-use-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, id: &str) -> PathBuf {
        self.0.join(format!("{id}.hmod"))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: "minecraft:overworld".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

fn load(temp: &Temp, packages: &[(&str, &[u8])], tick: u64) -> Mods {
    let mut paths = Vec::new();
    for (name, bytes) in packages {
        let path = temp.path(name);
        fs::write(&path, bytes).unwrap();
        paths.push(path);
    }
    let mut mods = Mods::load_for(Runs::Server, &paths, |_| true, |_| false);
    assert!(
        mods.entries().iter().all(|e| e.status == Status::Running),
        "{:?}",
        mods.entries()
            .iter()
            .map(|e| (e.manifest.as_ref().map(|m| m.id.clone()), &e.status))
            .collect::<Vec<_>>()
    );
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    });
    mods.drain();
    mods
}

fn broadcasts(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

fn ctx() -> ServerUseContext {
    ServerUseContext {
        hand: 1,
        sneaking: true,
        hit: Some((0.5, 1.0, 2.5)),
        face: 3,
    }
}

#[test]
fn all_callbacks_deliver_exact_arguments_and_decisions() {
    let temp = Temp::new("callbacks");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 1);

    assert_eq!(
        mods.before_use(
            "alice",
            "minecraft:stone",
            Some(("minecraft:stone", 1, 64, 2)),
            None,
            &ctx(),
        ),
        ServerUseDecision::Allow
    );
    assert_eq!(
        broadcasts(&mut mods),
        ["before-use alice minecraft:stone minecraft:stone@1,64,2 - 1 true 0.5,1,2.5 3"]
    );

    assert_eq!(
        mods.before_use("alice", "minecraft:apple", None, Some(42), &ctx()),
        ServerUseDecision::Allow
    );
    assert_eq!(
        broadcasts(&mut mods),
        ["before-use alice minecraft:apple - 42 1 true 0.5,1,2.5 3"]
    );

    assert_eq!(
        mods.before_use("alice", "minecraft:cancel", None, None, &ctx()),
        ServerUseDecision::Cancel
    );
    assert_eq!(
        mods.before_use("alice", "minecraft:finish", None, None, &ctx()),
        ServerUseDecision::Finish
    );
    mods.drain();

    assert_eq!(
        mods.before_attack("alice", 77, "minecraft:iron_sword"),
        ServerUseDecision::Allow
    );
    assert_eq!(
        broadcasts(&mut mods),
        ["before-attack alice 77 minecraft:iron_sword"]
    );
    assert_eq!(
        mods.before_attack("alice", 77, "minecraft:cancel"),
        ServerUseDecision::Cancel
    );
    assert_eq!(
        mods.before_attack("alice", 77, "minecraft:finish"),
        ServerUseDecision::Finish
    );
    mods.drain();

    mods.after_use("alice", "minecraft:apple", true);
    assert_eq!(
        broadcasts(&mut mods),
        ["after-use alice minecraft:apple true"]
    );
    mods.after_interact("alice", ("minecraft:lever", 4, 65, -2), true);
    assert_eq!(
        broadcasts(&mut mods),
        ["after-interact alice minecraft:lever@4,65,-2 true"]
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn subscriptions_filter_families_and_short_circuit_decisions() {
    let temp = Temp::new("subscriptions");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 1);

    assert!(mods.server_command(&player(), "su none"));
    mods.drain();
    assert_eq!(
        mods.before_use("alice", "minecraft:stone", None, None, &ctx()),
        ServerUseDecision::Allow
    );
    assert_eq!(
        mods.before_attack("alice", 1, "minecraft:stone"),
        ServerUseDecision::Allow
    );
    mods.after_use("alice", "minecraft:stone", false);
    mods.after_interact("alice", ("minecraft:stone", 0, 64, 0), false);
    assert!(broadcasts(&mut mods).is_empty());

    assert!(mods.server_command(&player(), "su use"));
    mods.drain();
    mods.before_use("alice", "minecraft:stone", None, None, &ctx());
    mods.after_use("alice", "minecraft:stone", false);
    assert_eq!(broadcasts(&mut mods).len(), 2);
    mods.before_attack("alice", 1, "minecraft:stone");
    mods.after_interact("alice", ("minecraft:stone", 0, 64, 0), false);
    assert!(broadcasts(&mut mods).is_empty());

    assert!(mods.server_command(&player(), "su interact"));
    mods.drain();
    mods.after_interact("alice", ("minecraft:stone", 0, 64, 0), false);
    assert_eq!(
        broadcasts(&mut mods),
        ["after-interact alice minecraft:stone@0,64,0 false"]
    );
    mods.before_use("alice", "minecraft:stone", None, None, &ctx());
    assert!(broadcasts(&mut mods).is_empty());

    assert!(mods.server_command(&player(), "su attack"));
    mods.drain();
    mods.before_attack("alice", 2, "minecraft:stone");
    assert_eq!(
        broadcasts(&mut mods),
        ["before-attack alice 2 minecraft:stone"]
    );
    mods.after_interact("alice", ("minecraft:stone", 0, 64, 0), false);
    assert!(broadcasts(&mut mods).is_empty());

    // Load order: cancel short-circuits, finish allows without later mods,
    // allow reaches both mods.
    let temp2 = Temp::new("order");
    let mut mods = load(&temp2, &[("first", &p.normal), ("second", &p.second)], 1);
    assert_eq!(
        mods.before_use("alice", "minecraft:cancel", None, None, &ctx()),
        ServerUseDecision::Cancel
    );
    assert_eq!(broadcasts(&mut mods).len(), 1);
    assert_eq!(
        mods.before_use("alice", "minecraft:finish", None, None, &ctx()),
        ServerUseDecision::Finish
    );
    assert_eq!(broadcasts(&mut mods).len(), 1);
    assert_eq!(
        mods.before_use("alice", "minecraft:stone", None, None, &ctx()),
        ServerUseDecision::Allow
    );
    assert_eq!(broadcasts(&mut mods).len(), 2);
    assert_eq!(
        mods.before_attack("alice", 1, "minecraft:cancel"),
        ServerUseDecision::Cancel
    );
    assert_eq!(broadcasts(&mut mods).len(), 1);
    assert_eq!(
        mods.before_attack("alice", 1, "minecraft:stone"),
        ServerUseDecision::Allow
    );
    assert_eq!(broadcasts(&mut mods).len(), 2);
}

fn trapped(case: &str) {
    let temp = Temp::new(case);
    let p = packages();
    let mut mods = load(&temp, &[("trap", &p.trap), ("normal", &p.normal)], 1);
    match case {
        "before-use" => {
            assert_eq!(
                mods.before_use("alice", "minecraft:stone", None, None, &ctx()),
                ServerUseDecision::Allow
            );
        }
        "after-use" => mods.after_use("alice", "minecraft:stone", true),
        "before-attack" => {
            assert_eq!(
                mods.before_attack("alice", 9, "minecraft:stone"),
                ServerUseDecision::Allow
            );
        }
        "after-interact" => {
            mods.after_interact("alice", ("minecraft:stone", 1, 2, 3), false);
        }
        _ => unreachable!(),
    }
    let entries = mods.entries();
    assert!(
        matches!(entries[0].status, Status::Failed(_)),
        "{:?}",
        entries[0].status
    );
    assert_eq!(entries[1].status, Status::Running);
    let outputs = mods.drain();
    assert!(
        outputs.iter().any(|o| matches!(o, Output::Stopped { .. })),
        "{outputs:?}"
    );
    assert!(
        !outputs.iter().any(|o| matches!(
            o,
            Output::Broadcast { text, .. } if text.contains("trap output")
        )),
        "trapped output must be discarded: {outputs:?}"
    );
    let lines: Vec<_> = outputs
        .iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    match case {
        "before-use" => assert_eq!(
            lines,
            ["before-use alice minecraft:stone - - 1 true 0.5,1,2.5 3"]
        ),
        "after-use" => assert_eq!(lines, ["after-use alice minecraft:stone true"]),
        "before-attack" => assert_eq!(lines, ["before-attack alice 9 minecraft:stone"]),
        "after-interact" => assert_eq!(lines, ["after-interact alice minecraft:stone@1,2,3 false"]),
        _ => unreachable!(),
    }
}

#[test]
fn before_use_trap_allows_action_stops_only_that_mod_and_discards_outputs() {
    trapped("before-use");
}

#[test]
fn after_use_trap_stops_only_that_mod_and_discards_outputs() {
    trapped("after-use");
}

#[test]
fn before_attack_trap_allows_action_stops_only_that_mod_and_discards_outputs() {
    trapped("before-attack");
}

#[test]
fn after_interact_trap_stops_only_that_mod_and_discards_outputs() {
    trapped("after-interact");
}

#[test]
fn budget_overrun_keeps_the_mod_and_cancels_only_the_flooding_player() {
    let temp = Temp::new("budget");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 1);
    let quiet = |mods: &mut Mods, player: &str| {
        mods.before_use(player, "minecraft:quiet", None, None, &ctx())
    };
    for _ in 0..horizon_mods::SERVER_USE_CALLS_PER_TICK {
        assert_eq!(quiet(&mut mods, "alice"), ServerUseDecision::Allow);
    }
    assert_eq!(quiet(&mut mods, "alice"), ServerUseDecision::Cancel);
    assert_eq!(
        mods.before_attack("alice", 1, "minecraft:stick"),
        ServerUseDecision::Cancel
    );
    mods.after_use("alice", "minecraft:stick", true);
    assert!(mods.drain().is_empty(), "past the budget nothing is told");
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert_eq!(quiet(&mut mods, "bob"), ServerUseDecision::Allow);
    assert_eq!(
        mods.before_use("bob", "minecraft:cancel", None, None, &ctx()),
        ServerUseDecision::Cancel
    );
    mods.set_snapshot(Snapshot {
        tick: 2,
        ..Default::default()
    });
    assert_eq!(quiet(&mut mods, "alice"), ServerUseDecision::Allow);
}

#[test]
fn missing_server_use_capability_is_refused_at_load() {
    let temp = Temp::new("denied");
    let p = packages();
    let path = temp.path("denied");
    fs::write(&path, &p.denied).unwrap();
    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    let status = &mods.entries()[0].status;
    assert!(
        matches!(status, Status::Failed(reason) if reason.contains("uses capability server-use, missing from horizon-mod.toml")),
        "{status:?}"
    );
}

#[test]
fn legacy_component_still_instantiates_and_runs_alongside_server_use() {
    let temp = Temp::new("legacy");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal), ("legacy", &p.legacy)], 1);
    assert_eq!(mods.entries().len(), 2);
    assert!(
        mods.before_use("alice", "minecraft:stone", None, None, &ctx()) == ServerUseDecision::Allow
    );
    let lines = broadcasts(&mut mods);
    assert_eq!(
        lines,
        ["before-use alice minecraft:stone - - 1 true 0.5,1,2.5 3"]
    );
    assert!(mods.server_command(&player(), "legacy ping"));
    let outputs = mods.drain();
    assert!(
        outputs
            .iter()
            .any(|o| matches!(o, Output::Reply { text, .. } if text == "pong")),
        "{outputs:?}"
    );
    assert!(
        outputs
            .iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. } if text == "legacy ok")),
        "{outputs:?}"
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert_eq!(mods.entries()[1].status, Status::Running);
}
