//! API 40/69 through the real server loop: `Game::tick_server` and
//! `Game::save_level` fire the lifecycle callbacks in order, including the
//! save that evicts an idle level, and a paused pass observes nothing.

use super::{Dim, Game, IDLE_TICKS};
use crate::game::execution_role::ExecutionRole;
use crate::game::server_mods::engine_test_support::server_game_with;
use horizon_client::save::{LevelShape, SaveDir, dimension_dir};
use horizon_mods::{GameMode, Mods, Output, Package, Runs, ServerPlayer, Snapshot, Status};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root().join("target"))
}

fn build_package(fixture: &str, hmod: &str) -> PathBuf {
    let root = repo_root();
    let output = Command::new(env!("CARGO"))
        .current_dir(root.join(fixture))
        .args(["run", "--offline", "--quiet", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let path = target_dir().join(format!("horizon-mod/{hmod}"));
    assert!(path.is_file(), "{}", path.display());
    path
}

/// The API 69 fixture (`fixtures/ports/lifecycle69`), built once.
fn lifecycle_package() -> &'static Path {
    static PACKAGE: OnceLock<PathBuf> = OnceLock::new();
    PACKAGE
        .get_or_init(|| build_package("fixtures/ports/lifecycle69/server", "lifecycle69.hmod"))
        .as_path()
}

/// The API 40-only fixture (`fixtures/ports/gap-lifecycle/server`), built
/// once: it has no `server-lifecycle` opt-in or `save-begin` export.
fn old_lifecycle_package() -> &'static Path {
    static PACKAGE: OnceLock<PathBuf> = OnceLock::new();
    PACKAGE
        .get_or_init(|| build_package("fixtures/ports/gap-lifecycle/server", "gap_server.hmod"))
        .as_path()
}

fn unique_path(prefix: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("horizon-{prefix}-{}-{nonce}", std::process::id()))
}

struct Scratch {
    dir: PathBuf,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A dedicated server game with its own scratch world root and the save
/// directory of the level in place under it.
fn dedicated_game(package: &Path) -> (Game<'static>, Scratch) {
    let mut game = server_game_with(ExecutionRole::DedicatedServer, &[package.to_path_buf()]);
    game.options.dedicated = Some(Vec::new());
    let dir = unique_path("lifecycle-engine");
    std::fs::create_dir_all(&dir).unwrap();
    game.world_root = dir.clone();
    game.save = Arc::new(SaveDir::new(
        dimension_dir(&dir, Dim::Overworld.id()),
        LevelShape::OVERWORLD,
    ));
    (game, Scratch { dir })
}

fn test_player() -> ServerPlayer {
    ServerPlayer {
        id: "u1".into(),
        name: "Alice".into(),
        dimension: "minecraft:overworld".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

/// Runs one fixture command and returns its reply, with no other output
/// pending.
fn mod_command(game: &mut Game<'_>, line: &str) -> String {
    let player = test_player();
    game.mods.mods.set_snapshot(Snapshot {
        tick: game.ticks,
        players: vec![player.clone()],
        ..Default::default()
    });
    assert!(
        game.mods.mods.server_command(&player, line),
        "fixture command {line}"
    );
    let mut replies = Vec::new();
    for output in game.mods.mods.drain() {
        match output {
            Output::Reply {
                text, error: false, ..
            } => replies.push(text),
            other => panic!("unexpected output for {line}: {other:?}"),
        }
    }
    assert_eq!(replies.len(), 1, "one reply for {line}: {replies:?}");
    replies.remove(0)
}

/// The fixture's recorded callbacks, in the order its hooks ran.
fn callbacks(game: &mut Game<'_>, id: &str) -> Vec<String> {
    let reply = mod_command(game, &format!("{id} log"));
    let prefix = format!("{id} log");
    let rest = reply
        .strip_prefix(&prefix)
        .unwrap_or_else(|| panic!("unexpected reply {reply:?}"))
        .trim();
    if rest.is_empty() {
        Vec::new()
    } else {
        rest.split('|').map(str::to_owned).collect()
    }
}

fn broadcast_texts(outputs: Vec<Output>) -> Vec<String> {
    outputs
        .into_iter()
        .filter_map(|output| match output {
            Output::Broadcast { text, .. } => Some(text),
            Output::Stopped { .. } => None,
            other => panic!("unexpected output: {other:?}"),
        })
        .collect()
}

fn park_idle_nether(game: &mut Game<'_>) {
    let mut nether = game.open_level(Dim::Nether).unwrap();
    nether.idle = IDLE_TICKS - 1;
    game.levels.parked.insert(Dim::Nether, nether);
}

/// A package of the API 69 fixture whose manifest drops capability `world`,
/// which `server-lifecycle` needs.
fn denied_lifecycle_package() -> PathBuf {
    let source = Package::read(lifecycle_package()).unwrap();
    let manifest = std::fs::read_to_string(
        repo_root().join("fixtures/ports/lifecycle69/server/horizon-mod.toml"),
    )
    .unwrap();
    let denied = manifest.replace(
        "capabilities = [\"players\", \"world\"]",
        "capabilities = [\"players\"]",
    );
    assert_ne!(
        manifest, denied,
        "the fixture declares the world capability"
    );
    let path = unique_path("lifecycle69-denied").with_extension("hmod");
    let bytes = Package::write(&denied, source.wasm.as_deref().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn tick_server_and_save_level_follow_lifecycle_order_and_evict_idle_levels() {
    let (mut game, _scratch) = dedicated_game(lifecycle_package());
    mod_command(&mut game, "lifecycle69 on");
    mod_command(&mut game, "lifecycle69 reset-log");

    // `Game::save_level` brackets one level save: save-begin, before-save,
    // after-save with the outcome.
    game.save_level(true).unwrap();
    assert_eq!(
        broadcast_texts(game.mods.mods.drain()),
        ["save-begin", "before-save", "after-save true"]
    );
    assert_eq!(
        callbacks(&mut game, "lifecycle69"),
        ["save-begin", "before-save", "after-save true"]
    );

    // A paused pass observes nothing.
    mod_command(&mut game, "lifecycle69 reset-log");
    game.tick_server(true).unwrap();
    assert!(
        callbacks(&mut game, "lifecycle69").is_empty(),
        "a paused server tick fired lifecycle callbacks"
    );

    // A parked Nether level one empty tick from eviction is saved by
    // `Game::tick_server`'s idle-level close, inside that tick's start/end
    // brackets, and then removed.
    mod_command(&mut game, "lifecycle69 reset-log");
    park_idle_nether(&mut game);
    let tick = game.ticks + 1;
    game.tick_server(false).unwrap();
    assert_eq!(
        callbacks(&mut game, "lifecycle69"),
        [
            format!("start {tick}"),
            "save-begin".into(),
            "before-save".into(),
            "after-save true".into(),
            format!("end {tick}"),
        ]
    );
    assert!(
        !game.levels.parked.contains_key(&Dim::Nether),
        "the idle Nether level was not evicted"
    );
    assert_eq!(game.mods.mods.entries()[0].status, Status::Running);
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn trapped_save_begin_stops_mod_discards_output_and_save_level_succeeds() {
    let (mut game, _scratch) = dedicated_game(lifecycle_package());
    mod_command(&mut game, "lifecycle69 on");
    mod_command(&mut game, "lifecycle69 reset-log");
    mod_command(&mut game, "lifecycle69 trap-save-begin");
    game.save_level(true).unwrap();

    assert!(matches!(
        game.mods.mods.entries()[0].status,
        Status::Failed(_)
    ));
    let output = game.mods.mods.drain();
    assert!(
        output.iter().any(|o| matches!(o, Output::Stopped { .. })),
        "the stopped mod was not reported: {output:?}"
    );
    assert!(
        output.iter().all(|o| !matches!(o,
            Output::Broadcast { text, .. }
                if text == "save-begin" || text == "before-save" || text == "after-save true")),
        "a trapped mod's outputs leaked: {output:?}"
    );
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn save_begin_without_world_capability_is_denied_and_game_loop_continues() {
    let denied = denied_lifecycle_package();
    let (mut game, _scratch) = dedicated_game(lifecycle_package());
    game.mods.mods = Mods::load_for(Runs::Server, &[denied.clone()], |_| true, |_| false);
    game.mods.server = game.mods.mods.runs_server();
    let _ = std::fs::remove_file(&denied);
    assert_eq!(game.mods.mods.entries().len(), 1);
    assert!(
        matches!(game.mods.mods.entries()[0].status, Status::Failed(_)),
        "a mod without capability world loaded: {:?}",
        game.mods.mods.entries()[0].status
    );
    game.mods.mods.drain();

    game.save_level(true).unwrap();
    assert!(broadcast_texts(game.mods.mods.drain()).is_empty());

    park_idle_nether(&mut game);
    game.tick_server(false).unwrap();
    assert!(
        !game.levels.parked.contains_key(&Dim::Nether),
        "the idle level was not evicted with the denied mod loaded"
    );
    assert!(broadcast_texts(game.mods.mods.drain()).is_empty());
    assert!(matches!(
        game.mods.mods.entries()[0].status,
        Status::Failed(_)
    ));
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn old_server_mod_without_save_begin_runs_through_tick_server_and_save_level() {
    let (mut game, _scratch) = dedicated_game(old_lifecycle_package());
    mod_command(&mut game, "gap_lifecycle on");
    mod_command(&mut game, "gap_lifecycle reset-log");
    let tick = game.ticks + 1;
    game.tick_server(false).unwrap();
    assert_eq!(
        callbacks(&mut game, "gap_lifecycle"),
        [format!("start {tick}"), format!("end {tick}")]
    );

    mod_command(&mut game, "gap_lifecycle reset-log");
    game.save_level(true).unwrap();
    assert_eq!(
        broadcast_texts(game.mods.mods.drain()),
        ["before-save", "after-save true"]
    );
    assert_eq!(
        callbacks(&mut game, "gap_lifecycle"),
        ["before-save", "after-save true"]
    );
    assert_eq!(game.mods.mods.entries()[0].status, Status::Running);
}
