//! Behavioural tests for catalog gaps (lifecycle): `client-world.dimension`,
//! `server-hooks.set-lifecycle-hooks` (opt-in, then tick-start/tick-end/
//! before-save/after-save in order) and `server-events.player-left` against
//! `player-joined`.
use horizon_mods::{
    ClientDimension, ClientWorldView, GameMode, Mods, Output, Package, Runs, ServerPlayer,
    Snapshot, Status, manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

fn packages() -> &'static [PathBuf; 2] {
    static PACKAGES: OnceLock<[PathBuf; 2]> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"));
        [("client", "gap_client"), ("server", "gap_server")].map(|(dir, id)| {
            let result = Command::new(env!("CARGO"))
                .current_dir(root.join(format!("fixtures/ports/gap-lifecycle/{dir}")))
                .env("CARGO_NET_OFFLINE", "true")
                .args(["run", "--offline", "--manifest-path"])
                .arg(root.join("Cargo.toml"))
                .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let path = target.join(format!("horizon-mod/{id}.hmod"));
            assert!(path.is_file(), "{}", path.display());
            path
        })
    })
}

struct DimView {
    id: &'static str,
    min_y: i32,
    height: u32,
    ceiling: bool,
}

impl ClientWorldView for DimView {
    fn dimension(&self) -> Option<ClientDimension> {
        Some(ClientDimension {
            id: self.id.into(),
            min_y: self.min_y,
            height: self.height,
            ceiling: self.ceiling,
        })
    }
    fn block_table(&mut self) -> horizon_mods::BlockTable {
        horizon_mods::BlockTable {
            version: 0,
            blocks: vec![],
            sprites: vec![],
            state_block: vec![],
            state_flags: vec![],
            state_top: vec![],
            state_side: vec![],
            constant_tint: vec![],
            map_color: vec![],
        }
    }
    fn texture(&mut self, _: &str) -> Option<horizon_mods::ClientTexture> {
        None
    }
    fn columns(
        &mut self,
        _: (i32, i32),
        _: horizon_mods::ColumnLayer,
        _: u8,
    ) -> Option<horizon_mods::ChunkColumns> {
        None
    }
    fn changes(&mut self, _: u64) -> (u64, Vec<(i32, i32)>) {
        (0, vec![])
    }
    fn light(&self, _: i32, _: i32, _: i32) -> Option<u8> {
        None
    }
    fn biome(&self, _: i32, _: i32, _: i32) -> Option<String> {
        None
    }
}

fn chat_lines(mods: &mut Mods) -> Vec<String> {
    assert_eq!(mods.entries()[0].status, Status::Running);
    let lines = mods
        .drain()
        .into_iter()
        .map(|o| match o {
            Output::Chat { text, .. } => text,
            other => panic!("unexpected output: {other:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(mods.entries()[0].status, Status::Running);
    lines
}

#[test]
fn client_dimension_reports_the_lent_view_and_none_without_one() {
    let mut mods = Mods::load(&[packages()[0].clone()], |_| true, |_| false);
    assert_eq!(mods.entries().len(), 1);
    assert_eq!(mods.entries()[0].status, Status::Running);
    // No view lent: the title screen, `dimension` is none.
    assert!(mods.command("gap_dim"));
    assert_eq!(chat_lines(&mut mods), ["dim none"]);
    // A lent view's dimension info comes through unchanged.
    mods.lend_client_world(Box::new(DimView {
        id: "minecraft:overworld",
        min_y: -64,
        height: 384,
        ceiling: false,
    }));
    assert!(mods.command("gap_dim"));
    assert_eq!(
        chat_lines(&mut mods),
        ["dim minecraft:overworld -64 384 false"]
    );
    mods.lend_client_world(Box::new(DimView {
        id: "minecraft:the_nether",
        min_y: 0,
        height: 256,
        ceiling: true,
    }));
    assert!(mods.command("gap_dim"));
    assert_eq!(
        chat_lines(&mut mods),
        ["dim minecraft:the_nether 0 256 true"]
    );
    assert!(mods.drain().is_empty());
    assert_eq!(mods.entries()[0].status, Status::Running);
}

fn player(id: &str, name: &str) -> ServerPlayer {
    ServerPlayer {
        id: id.into(),
        name: name.into(),
        dimension: "minecraft:overworld".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

fn running(mods: &Mods) {
    assert_eq!(mods.entries().len(), 1);
    assert_eq!(mods.entries()[0].status, Status::Running);
}

fn broadcasts(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .map(|o| match o {
            Output::Broadcast { text, .. } => text,
            other => panic!("unexpected output: {other:?}"),
        })
        .collect()
}

#[test]
fn lifecycle_hooks_fire_only_after_opt_in_in_tick_and_save_order() {
    let mut mods = Mods::load_for(Runs::Server, &[packages()[1].clone()], |_| true, |_| false);
    running(&mods);
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player("u1", "Alice")],
        ..Default::default()
    });
    assert!(mods.drain().is_empty());
    // Before the opt-in nothing fires, whatever the engine calls.
    mods.lifecycle_tick(true, 7);
    mods.lifecycle_tick(false, 7);
    mods.server_save(true, true);
    mods.server_save(false, true);
    assert!(broadcasts(&mut mods).is_empty());
    // Opt in from a command.
    assert!(mods.server_command(&player("u1", "Alice"), "gap_lifecycle on"));
    running(&mods);
    assert!(mods.drain().iter().any(
        |o| matches!(o, Output::Reply { text, error: false, .. } if text == "gap_lifecycle ok")
    ));
    // One engine pass: tick start, tick end, then around the save, in order.
    mods.lifecycle_tick(true, 42);
    mods.lifecycle_tick(false, 42);
    mods.server_save(true, true);
    mods.server_save(false, true);
    assert_eq!(
        broadcasts(&mut mods),
        ["start 42", "end 42", "before-save", "after-save true"]
    );
    // A failed save is reported as such.
    mods.server_save(false, false);
    assert_eq!(broadcasts(&mut mods), ["after-save false"]);
    // Opting out silences every lifecycle callback again.
    assert!(mods.server_command(&player("u1", "Alice"), "gap_lifecycle off"));
    running(&mods);
    mods.drain();
    mods.lifecycle_tick(true, 43);
    mods.lifecycle_tick(false, 43);
    mods.server_save(true, true);
    mods.server_save(false, true);
    assert!(broadcasts(&mut mods).is_empty());
}

#[test]
fn lifecycle_traps_and_fuel_overruns_stop_the_mod_and_discard_outputs() {
    for callback in ["start", "end", "before-save", "after-save"] {
        for spin in [false, true] {
            let mut mods =
                Mods::load_for(Runs::Server, &[packages()[1].clone()], |_| true, |_| false);
            assert!(mods.server_command(&player("u1", "Alice"), "gap_lifecycle on"));
            mods.drain();
            assert!(mods.server_command(
                &player("u1", "Alice"),
                &format!(
                    "gap_lifecycle {}-{callback}",
                    if spin { "spin" } else { "trap" }
                ),
            ));
            mods.drain();
            match callback {
                "start" => mods.lifecycle_tick(true, 9),
                "end" => mods.lifecycle_tick(false, 9),
                "before-save" => mods.server_save(true, true),
                "after-save" => mods.server_save(false, true),
                _ => unreachable!(),
            }
            assert!(
                matches!(mods.entries()[0].status, Status::Failed(_)),
                "{callback} spin={spin}"
            );
            assert!(
                mods.drain()
                    .iter()
                    .all(|o| matches!(o, Output::Stopped { .. }))
            );
        }
    }
}

#[test]
fn player_left_follows_player_joined_and_sees_membership() {
    let mut mods = Mods::load_for(Runs::Server, &[packages()[1].clone()], |_| true, |_| false);
    running(&mods);
    mods.set_snapshot(Snapshot {
        players: vec![
            player("u1", "Alice"),
            player("u2", "Bob"),
            player("u3", "Carol"),
        ],
        ..Default::default()
    });
    // Joined: the player is in `online` already (the game added Carol before
    // the hook ran; Alice and Bob were there).
    mods.player_joined(&player("u3", "Carol"));
    // Left: Carol is gone from the snapshot, so the mod sees two online.
    mods.set_snapshot(Snapshot {
        players: vec![player("u1", "Alice"), player("u2", "Bob")],
        ..Default::default()
    });
    mods.player_left(&player("u3", "Carol"));
    // The leave follows the join in one drain, in call order.
    assert_eq!(
        broadcasts(&mut mods),
        ["joined Carol online 3", "left Carol online 2"]
    );
    // A second leave of the same player still fires (hooks are per call,
    // not per membership); the snapshot is unchanged.
    mods.player_left(&player("u3", "Carol"));
    assert_eq!(broadcasts(&mut mods), ["left Carol online 2"]);
}

#[path = "lifecycle59/mod.rs"]
mod lifecycle59;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The fixture's `.hmod`, built by the same `cargo-horizon-mod build` a player
/// runs; the tests below copy it into throwaway folders to edit them.
fn save_begin_source() -> &'static PathBuf {
    static PACKAGE: OnceLock<PathBuf> = OnceLock::new();
    PACKAGE.get_or_init(|| {
        let root = root();
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"));
        let result = Command::new(env!("CARGO"))
            .current_dir(root.join("fixtures/ports/lifecycle69/server"))
            .env("CARGO_NET_OFFLINE", "true")
            .args(["run", "--offline", "--manifest-path"])
            .arg(root.join("Cargo.toml"))
            .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let path = target.join("horizon-mod/lifecycle69.hmod");
        assert!(path.is_file(), "{}", path.display());
        path
    })
}

/// A mod folder from `save_begin_source`, with `id` in its manifest.
fn copy_package(dir: &Path, id: &str) -> PathBuf {
    let source = save_begin_source();
    let package = Package::read(source).unwrap();
    let manifest =
        fs::read_to_string(root().join("fixtures/ports/lifecycle69/server/horizon-mod.toml"))
            .unwrap()
            .lines()
            .map(|line| match line.split_once('=') {
                Some(key) if key.0.trim() == "id" => format!("id = \"{id}\""),
                _ => line.to_owned(),
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
    let path = dir.join(id);
    fs::create_dir(&path).unwrap();
    fs::write(path.join("horizon-mod.toml"), manifest).unwrap();
    fs::write(path.join("mod.wasm"), package.wasm.unwrap()).unwrap();
    path
}

fn temp_dir(prefix: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("horizon-{prefix}-{}-{nonce}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    dir
}

fn lifecycle_mods(paths: &[PathBuf]) -> Mods {
    let mut mods = Mods::load_for(Runs::Server, paths, |_| true, |_| false);
    for entry in mods.entries() {
        assert_eq!(entry.status, Status::Running);
    }
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player("u1", "Alice")],
        ..Default::default()
    });
    mods.drain();
    mods
}

/// A command of the only running mod, as an op runs it; its reply names its own
/// id, so tests that copy the package check the fixture's reply text too.
fn opt_in(mods: &mut Mods, command: &str) {
    assert!(mods.server_command(&player("u1", "Alice"), command));
    let replies: Vec<String> = mods
        .drain()
        .into_iter()
        .map(|o| match o {
            Output::Reply {
                text, error: false, ..
            } => text,
            other => panic!("unexpected output: {other:?}"),
        })
        .collect();
    assert_eq!(replies.len(), 1, "{command}");
    assert!(replies[0].ends_with(" ok"), "{command}: {}", replies[0]);
}

#[test]
fn lifecycle_callbacks_follow_tick_and_save_order() {
    let dir = temp_dir("lifecycle69-order");
    let mut mods = lifecycle_mods(&[copy_package(&dir, "lifecycle69")]);
    // Nothing fires before the opt-in, whatever the game calls.
    mods.lifecycle_tick(true, 7);
    mods.server_save_begin();
    mods.server_save(true, false);
    mods.server_save(false, true);
    mods.lifecycle_tick(false, 7);
    assert!(broadcasts(&mut mods).is_empty());
    opt_in(&mut mods, "lifecycle69 on");
    // The order `Game::tick_server` and `Game::save_level` use: the tick
    // brackets the save's start, before-save and after-save.
    mods.lifecycle_tick(true, 7);
    mods.server_save_begin();
    mods.server_save(true, false);
    mods.server_save(false, true);
    mods.lifecycle_tick(false, 7);
    assert_eq!(
        broadcasts(&mut mods),
        [
            "start 7",
            "save-begin",
            "before-save",
            "after-save true",
            "end 7"
        ]
    );
    // An idle level's eviction saves through the same path, without a tick.
    mods.server_save_begin();
    mods.server_save(true, false);
    mods.server_save(false, false);
    assert_eq!(
        broadcasts(&mut mods),
        ["save-begin", "before-save", "after-save false"]
    );
    // Opting out silences the save pass again. It leaves the API 40 save
    // callbacks as they were, so `before-save` alone also turns save-begin off.
    opt_in(&mut mods, "lifecycle69 save-only");
    mods.server_save_begin();
    mods.server_save(true, false);
    mods.server_save(false, true);
    assert_eq!(broadcasts(&mut mods), ["before-save", "after-save true"]);
    opt_in(&mut mods, "lifecycle69 off");
    mods.server_save_begin();
    mods.server_save(true, false);
    mods.server_save(false, true);
    assert!(broadcasts(&mut mods).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn save_begin_traps_and_fuel_overruns_are_isolated_and_discard_output() {
    for (mode, command) in [("trap", "trap-save-begin"), ("fuel", "spin-save-begin")] {
        let dir = temp_dir(&format!("lifecycle69-{mode}"));
        // The API 40 witness before the trapping copy: it opts in through its
        // own command and has no `save-begin` export, so any "save-begin"
        // line after this point could only come from the trapped mod.
        let mut mods = lifecycle_mods(&[packages()[1].clone(), copy_package(&dir, "first")]);
        opt_in(&mut mods, "gap_lifecycle on");
        opt_in(&mut mods, "lifecycle69 on");
        assert!(mods.server_command(&player("u1", "Alice"), &format!("lifecycle69 {command}")));
        mods.drain();
        mods.server_save_begin();
        assert!(
            matches!(mods.entries()[1].status, Status::Failed(_)),
            "{mode}: the trapped mod stops"
        );
        assert_eq!(mods.entries()[0].status, Status::Running, "{mode}");
        // The trapped mod's "save-begin" line never reaches the game.
        assert!(broadcasts(&mut mods).is_empty(), "{mode}");
        mods.server_save(true, false);
        mods.server_save(false, true);
        assert_eq!(
            broadcasts(&mut mods),
            ["before-save", "after-save true"],
            "{mode}: saving carries on"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}

/// The fixture's core module with `server-lifecycle-events` gone from its
/// metadata, and its lifted `save-begin` export stripped: what a package built
/// against the old `horizon-server-mod` world looks like. The core module still
/// imports `server-lifecycle`, so the host links the opt-in and ignores it.
#[test]
fn old_server_mod_without_save_begin_export_stays_running_and_silent() {
    let dir = temp_dir("lifecycle69-legacy");
    let path = copy_package(&dir, "legacy");
    // The `.hmod` holds the component; the metadata lives on the fixture's
    // core module, which the fixture build leaves in the target directory.
    let target = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"));
    let (core, mut metadata) = wit_component::metadata::decode(
        &fs::read(target.join("wasm32-unknown-unknown/release/port_lifecycle69.wasm")).unwrap(),
    )
    .unwrap();
    let interfaces = &metadata.resolve.interfaces;
    metadata.resolve.worlds[metadata.world]
        .exports
        .retain(|_, item| {
            !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("server-lifecycle-events"))
        });
    let mut core = core.unwrap();
    wit_component::embed_component_metadata(
        &mut core,
        &metadata.resolve,
        metadata.world,
        wit_component::StringEncoding::UTF8,
    )
    .unwrap();
    // The world no longer exports `server-lifecycle-events`, so the
    // component gets no lifted `save-begin`; the host skips it silently.
    let wasm = componentize(&core).unwrap();
    assert!(
        !horizon_mods::api_level::imports(&wasm)
            .unwrap()
            .iter()
            .any(|name| name == "worldgen-events.new-chunks")
    );
    fs::write(path.join("mod.wasm"), wasm).unwrap();
    let mut mods = lifecycle_mods(&[path]);
    assert_eq!(mods.entries()[0].status, Status::Running);
    opt_in(&mut mods, "lifecycle69 on");
    mods.lifecycle_tick(true, 3);
    mods.server_save_begin();
    mods.server_save(true, false);
    mods.server_save(false, true);
    mods.lifecycle_tick(false, 3);
    assert_eq!(
        broadcasts(&mut mods),
        ["start 3", "before-save", "after-save true", "end 3"]
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn save_begin_import_is_denied_without_world_capability() {
    let dir = temp_dir("lifecycle69-denied");
    let path = copy_package(&dir, "denied");
    let manifest = fs::read_to_string(path.join("horizon-mod.toml")).unwrap();
    fs::write(
        path.join("horizon-mod.toml"),
        manifest.replace(
            "capabilities = [\"players\", \"world\"]",
            "capabilities = [\"players\"]",
        ),
    )
    .unwrap();

    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    assert_eq!(mods.entries().len(), 1);
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    fs::remove_dir_all(&dir).unwrap();
}
