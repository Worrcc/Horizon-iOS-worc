//! Behavioural tests for catalog gaps (lifecycle): `client-world.dimension`,
//! `server-hooks.set-lifecycle-hooks` (opt-in, then tick-start/tick-end/
//! before-save/after-save in order) and `server-events.player-left` against
//! `player-joined`.
use horizon_mods::{
    ClientDimension, ClientWorldView, GameMode, Mods, Output, Runs, ServerPlayer, Snapshot, Status,
};
use std::{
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
    running(mods);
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
