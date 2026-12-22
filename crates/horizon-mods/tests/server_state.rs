//! Behavioural tests for API 68 server-state callbacks and capability gating.
use horizon_mods::{
    GameMode, Mods, Output, Package, Runs, ServerPlayer, Snapshot, Status, Team,
    manifest::componentize,
};
use std::{fs, path::{Path, PathBuf}, process::Command, sync::OnceLock};

const NORMAL_ID: &str = "server_state_fixture";
const TRAP_ID: &str = "server_state_trap";
const LEGACY_ID: &str = "server_state_legacy";

struct Packages {
    normal: Vec<u8>,
    trap: Vec<u8>,
    denied: Vec<u8>,
    legacy: Vec<u8>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target"))
        .join("server-state-fixture")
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
        .arg(root.join("fixtures/ports").join(dir).join("Cargo.toml"));
    if let Some(features) = features {
        cmd.args(["--features", features]);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "building {dir} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let crate_name = format!("port_{}.wasm", dir.replace('-', "_"));
    fs::read(target.join("wasm32-unknown-unknown/release").join(crate_name)).unwrap()
}

fn packages() -> &'static Packages {
    static PACKAGES: OnceLock<Packages> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let root = root();
        let normal_manifest =
            fs::read_to_string(root.join("fixtures/ports/server-state/horizon-mod.toml")).unwrap();
        let normal_core = build_wasm("server-state", None);
        let normal = Package::write(
            &normal_manifest,
            &componentize(&normal_core).unwrap(),
        )
        .unwrap();
        let denied_manifest = normal_manifest
            .replace(
                "capabilities = [\"server-state\", \"storage\", \"players\", \"channel\"]",
                "capabilities = [\"storage\", \"players\", \"channel\"]",
            )
            .replace(
                "experimental = [\"server-state\", \"storage\", \"players\", \"channel\"]",
                "experimental = [\"storage\", \"players\", \"channel\"]",
            );
        let denied = Package::write(
            &denied_manifest,
            &componentize(&normal_core).unwrap(),
        )
        .unwrap();
        let trap_core = build_wasm("server-state", Some("trap"));
        let trap_manifest = normal_manifest.replace(
            &format!("id = \"{NORMAL_ID}\""),
            &format!("id = \"{TRAP_ID}\""),
        );
        let trap = Package::write(&trap_manifest, &componentize(&trap_core).unwrap()).unwrap();
        let legacy_manifest =
            fs::read_to_string(root.join("fixtures/ports/server-state-legacy/horizon-mod.toml"))
                .unwrap();
        let legacy_core = build_wasm("server-state-legacy", None);
        let legacy = Package::write(
            &legacy_manifest,
            &componentize(&legacy_core).unwrap(),
        )
        .unwrap();
        Packages { normal, trap, denied, legacy }
    })
}

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "horizon-server-state-{name}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, id: &str) -> PathBuf {
        self.0.join(format!("{id}.hmod"))
    }
    fn scores(&self, id: &str) -> Option<String> {
        fs::read_to_string(
            self.0
                .join(".horizon-mod-data")
                .join(id)
                .join("scores"),
        )
        .ok()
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

fn load(temp: &Temp, packages: &[(&str, &[u8])]) -> Mods {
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
        tick: 1,
        players: vec![player()],
        ..Default::default()
    });
    mods.drain();
    mods
}

fn team(name: &str, members: &[&str]) -> Team {
    Team {
        name: name.into(),
        members: members.iter().map(|m| (*m).into()).collect(),
        color: "red".into(),
        friendly_fire: true,
        name_tag: 2,
    }
}

#[test]
fn advancement_team_and_score_callbacks_observe_refuse_and_respect_subscription() {
    let temp = Temp::new("basics");
    let p = packages();
    let mut mods = load(&temp, &[(NORMAL_ID, &p.normal)]);

    assert!(mods.advancement_added("alice", "example:adv", &["c1".into()]));
    assert_eq!(
        temp.scores(NORMAL_ID).as_deref(),
        Some("adv:example:adv:c1")
    );
    assert!(!mods.advancement_added("alice", "example:refuse", &[]));
    assert_eq!(
        temp.scores(NORMAL_ID).as_deref(),
        Some("adv:example:adv:c1")
    );

    let red = team("red", &["alice", "bob"]);
    assert!(mods.team_changed(&red, "add-member", &["bob".into()], true));
    assert_eq!(
        temp.scores(NORMAL_ID).as_deref(),
        Some("adv:example:adv:c1;team:red:add-member:bob:true:red:true:2:alice,bob")
    );
    assert!(!mods.team_changed(&red, "refuse", &[], false));
    assert_eq!(
        temp.scores(NORMAL_ID).as_deref(),
        Some("adv:example:adv:c1;team:red:add-member:bob:true:red:true:2:alice,bob")
    );

    assert!(mods.server_command(&player(), "state off"));
    mods.drain();
    assert!(mods.advancement_added("alice", "example:off", &[]));
    assert!(mods.team_changed(&red, "create", &[], false));
    assert_eq!(
        temp.scores(NORMAL_ID).as_deref(),
        Some("adv:example:adv:c1;team:red:add-member:bob:true:red:true:2:alice,bob")
    );
    assert!(mods.server_command(&player(), "state on"));
    mods.drain();
    assert!(mods.advancement_added("alice", "example:on", &[]));
    assert_eq!(
        temp.scores(NORMAL_ID).as_deref(),
        Some("adv:example:adv:c1;team:red:add-member:bob:true:red:true:2:alice,bob;adv:example:on:")
    );

    // Score changes are observe-only and batched until the next server tick.
    mods.score_changed("obj", "alice", Some("owner"), Some(5));
    mods.score_changed("obj", "bob", None, None);
    assert!(!temp.scores(NORMAL_ID).unwrap().contains("score:"));
    mods.set_snapshot(Snapshot {
        tick: 2,
        players: vec![player()],
        ..Default::default()
    });
    mods.server_tick(2);
    assert_eq!(
        temp.scores(NORMAL_ID).as_deref(),
        Some("adv:example:adv:c1;team:red:add-member:bob:true:red:true:2:alice,bob;adv:example:on:;score:obj:alice:owner:5;score:obj:bob:-:-")
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
}

fn trapped(case: &str) -> bool {
    let temp = Temp::new(case);
    let p = packages();
    let mut mods = load(&temp, &[(TRAP_ID, &p.trap), (NORMAL_ID, &p.normal)]);
    match case {
        "advancement" => {
            assert!(mods.advancement_added("alice", "example:adv", &[]));
        }
        "team" => {
            assert!(mods.team_changed(&team("red", &["alice"]), "create", &[], true));
        }
        "score" => {
            mods.score_changed("obj", "alice", None, Some(3));
            mods.flush_server_state_scores();
        }
        _ => unreachable!(),
    }
    let entries = mods.entries();
    assert!(matches!(entries[0].status, Status::Failed(_)), "{:?}", entries[0].status);
    assert_eq!(entries[1].status, Status::Running);
    let outputs = mods.drain();
    assert!(
        outputs.iter().any(|o| matches!(o, Output::Stopped { .. })),
        "{outputs:?}"
    );
    assert!(
        !outputs
            .iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. } if text.contains("trap output"))),
        "outputs from trapped callback must be discarded: {outputs:?}"
    );
    let scores = temp.scores(NORMAL_ID).unwrap_or_default();
    match case {
        "advancement" => assert_eq!(scores, "adv:example:adv:"),
        "team" => assert_eq!(scores, "team:red:create::true:red:true:2:alice"),
        "score" => assert_eq!(scores, "score:obj:alice:-:3"),
        _ => unreachable!(),
    }
    true
}

#[test]
fn advancement_trap_allows_and_isolates_only_that_mod() {
    assert!(trapped("advancement"));
}

#[test]
fn team_trap_allows_and_isolates_only_that_mod() {
    assert!(trapped("team"));
}

#[test]
fn score_trap_stops_only_that_mod() {
    assert!(trapped("score"));
}

#[test]
fn missing_server_state_capability_is_refused_at_load() {
    let temp = Temp::new("denied");
    let p = packages();
    let path = temp.path(NORMAL_ID);
    fs::write(&path, &p.denied).unwrap();
    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    let status = &mods.entries()[0].status;
    assert!(
        matches!(status, Status::Failed(reason) if reason.contains("uses capability server-state, missing from horizon-mod.toml")),
        "{status:?}"
    );
}

#[test]
fn legacy_component_still_instantiates_and_runs() {
    let temp = Temp::new("legacy");
    let p = packages();
    let mut mods = load(&temp, &[(LEGACY_ID, &p.legacy)]);
    // State callbacks are capability-selected and absent for a legacy package.
    assert!(mods.advancement_added("alice", "example:adv", &[]));
    assert!(mods.team_changed(&team("red", &["alice"]), "create", &[], true));
    mods.score_changed("obj", "alice", None, Some(1));
    mods.flush_server_state_scores();
    assert!(mods.server_command(&player(), "legacy ping"));
    let outputs = mods.drain();
    assert!(outputs.iter().any(|o| matches!(o, Output::Reply { text, .. } if text == "pong")), "{outputs:?}");
    assert!(outputs.iter().any(|o| matches!(o, Output::Broadcast { text, .. } if text == "legacy ok")), "{outputs:?}");
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn a_flood_of_grants_is_refused_for_that_player_only() {
    let temp = Temp::new("flood");
    let p = packages();
    let mut mods = load(&temp, &[(NORMAL_ID, &p.normal)]);
    for _ in 0..256 {
        assert!(!mods.advancement_added("alice", "example:refuse", &[]));
    }
    assert!(!mods.advancement_added("alice", "example:refuse", &[]), "past the budget");
    assert!(!mods.advancement_added("alice", "example:adv", &[]), "past the budget");
    assert!(mods.advancement_added("bob", "example:adv", &[]));
    assert!(mods.team_changed(&team("red", &[]), "create", &[], true));
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.set_snapshot(Snapshot { tick: 2, ..Default::default() });
    assert!(mods.advancement_added("alice", "example:adv", &[]));
}

#[test]
fn scores_past_a_ticks_budget_wait_for_the_next() {
    let temp = Temp::new("score-queue");
    let p = packages();
    let mut mods = load(&temp, &[(NORMAL_ID, &p.normal)]);
    for i in 0..300 {
        mods.score_changed("o", "h", None, Some(i));
    }
    let count = |temp: &Temp| temp.scores(NORMAL_ID).unwrap().split(';').count();
    mods.flush_server_state_scores();
    assert_eq!(count(&temp), 256);
    mods.set_snapshot(Snapshot { tick: 2, ..Default::default() });
    mods.flush_server_state_scores();
    assert_eq!(count(&temp), 300);
    assert!(temp.scores(NORMAL_ID).unwrap().ends_with("score:o:h:-:299"));
}
