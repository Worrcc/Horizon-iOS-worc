//! API 68: server block tick watches, subscriptions, event delivery, budgets,
//! real-scheduler shortening requests, trap rollback, capability denial and
//! compatibility with server mods built before API 68.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    BlockChangePos, BlockTickEvent, BlockTickReschedule, GameMode, Mods, Output, Runs,
    ServerPlayer, Snapshot, Status, manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const NEW_GUEST: &str = "fixtures/ports/server-block-ticks";
const OLD_GUEST: &str = "fixtures/ports/gap-lifecycle/server";

fn components() -> &'static [Vec<u8>; 2] {
    static WASM: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    WASM.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"));
        for dir in [NEW_GUEST, OLD_GUEST] {
            let result = Command::new(env!("CARGO"))
                .current_dir(root.join(dir))
                .env("CARGO_NET_OFFLINE", "true")
                .args([
                    "build",
                    "--offline",
                    "--release",
                    "--target",
                    "wasm32-unknown-unknown",
                ])
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "building {dir} needs `rustup target add wasm32-unknown-unknown`: {}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
        let release = target.join("wasm32-unknown-unknown/release");
        [
            fs::read(release.join("port_server_block_ticks.wasm"))
                .map(|w| componentize(&w).unwrap())
                .unwrap(),
            fs::read(release.join("port_gap_lifecycle_server.wasm"))
                .map(|w| componentize(&w).unwrap())
                .unwrap(),
        ]
    })
}

struct View;
impl horizon_mods::WorldView for View {
    fn block(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<String> {
        (dimension == "minecraft:overworld" && (-64..320).contains(&y) && x != 9999 && z == 0)
            .then(|| "minecraft:stone".to_string())
    }
    fn biome(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
        Some("minecraft:plains".into())
    }
    fn has_dimension(&self, d: &str) -> bool {
        d == "minecraft:overworld"
    }
    fn check_state(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn pending_block_tick(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<u64> {
        (dimension == "minecraft:overworld" && x != 9999 && z == 0 && y == 64).then_some(100)
    }
}

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: "minecraft:overworld".into(),
        x: 1.,
        y: 64.,
        z: 2.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

const NEW_MANIFEST: &str = "id='{id}'\nname='{id}'\nversion='1.0.0'\napi='0.3'\nside='server'\n\
     capabilities=['players','server-block-ticks']\nexperimental=['players','server-block-ticks']\n";
const DENIED_MANIFEST: &str = "id='{id}'\nname='{id}'\nversion='1.0.0'\napi='0.3'\nside='server'\n\
     capabilities=['players']\nexperimental=['players']\n";
const OLD_MANIFEST: &str = "id='{id}'\nname='{id}'\nversion='1.0.0'\napi='0.3'\nside='server'\n\
     capabilities=['players','world']\nexperimental=['players','world']\n";

struct Fixture {
    dir: PathBuf,
    paths: Vec<PathBuf>,
}
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-sbt68-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let mut paths = Vec::new();
        for id in ["first", "second"] {
            let path = dir.join(id);
            fs::create_dir(&path).unwrap();
            fs::write(
                path.join("horizon-mod.toml"),
                NEW_MANIFEST.replace("{id}", id),
            )
            .unwrap();
            fs::write(path.join("mod.wasm"), &components()[0]).unwrap();
            paths.push(path);
        }
        Self { dir, paths }
    }
    fn add(&self, id: &str, manifest: &str, wasm: usize) -> PathBuf {
        let path = self.dir.join(id);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("horizon-mod.toml"), manifest.replace("{id}", id)).unwrap();
        fs::write(path.join("mod.wasm"), &components()[wasm]).unwrap();
        path
    }
    fn load(&self, count: usize, tick: u64) -> Mods {
        let mut mods = Mods::load_for(Runs::Server, &self.paths[..count], |_| true, |_| false);
        assert!(mods.entries().iter().all(|e| e.status == Status::Running));
        mods.set_snapshot(Snapshot {
            tick,
            players: vec![player()],
            ..Default::default()
        });
        assert!(mods.drain().is_empty());
        mods.lend_world(Box::new(View));
        mods
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn broadcasts(mods: &mut Mods) -> Vec<(String, String)> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { name, text } => Some((name, text)),
            _ => None,
        })
        .collect()
}

fn command(mods: &mut Mods, line: &str) -> String {
    assert!(mods.server_command(&player(), &format!("sbt68 {line}")));
    mods.drain()
        .into_iter()
        .find_map(|o| match o {
            Output::Reply { text, .. } => Some(text),
            _ => None,
        })
        .expect("reply")
}

fn scheduled() -> BlockTickEvent {
    BlockTickEvent::Scheduled {
        dimension: "minecraft:overworld".into(),
        x: 0,
        y: 64,
        z: 0,
        state: "minecraft:stone".into(),
        due: 50,
    }
}

#[test]
fn all_four_events_deliver_exact_args_filters_and_subscriptions() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(2, 10);
    mods.observe_server_block_tick(10, scheduled());
    mods.observe_server_block_tick(
        10,
        BlockTickEvent::Random {
            dimension: "minecraft:overworld".into(),
            x: 1,
            y: 2,
            z: 3,
            state: "minecraft:stone".into(),
        },
    );
    mods.observe_server_block_tick(
        10,
        BlockTickEvent::Neighbour {
            dimension: "minecraft:overworld".into(),
            x: 0,
            y: 64,
            z: 0,
            state: "minecraft:stone".into(),
            from: "minecraft:dirt".into(),
        },
    );
    mods.observe_server_block_tick(
        10,
        BlockTickEvent::Ticked {
            dimension: "minecraft:overworld".into(),
            x: 0,
            y: 64,
            z: 0,
            state: "minecraft:stone".into(),
            late: 2,
        },
    );
    // Not watched: no callback and no budget charge.
    mods.observe_server_block_tick(
        10,
        BlockTickEvent::Random {
            dimension: "minecraft:overworld".into(),
            x: 1,
            y: 2,
            z: 3,
            state: "minecraft:dirt".into(),
        },
    );
    mods.flush_server_block_ticks();
    let out = broadcasts(&mut mods);
    let expected = [
        "scheduled 0 64 0 minecraft:stone 50",
        "random minecraft:overworld 1 2 3 minecraft:stone",
        "neighbour minecraft:overworld 0 64 0 minecraft:stone minecraft:dirt",
        "ticked minecraft:overworld 0 64 0 minecraft:stone 2",
    ];
    assert_eq!(out.len(), 8);
    assert_eq!(out[0].0, "first");
    assert_eq!(out[0].1, format!("sbt68 {}", expected[0]));
    assert_eq!(out[3].1, format!("sbt68 {}", expected[3]));
    assert_eq!(out[4].0, "second");

    assert_eq!(command(&mut mods, "watch-none"), "sbt68 ok");
    assert_eq!(command(&mut mods, "sub-all"), "sbt68 ok");
    mods.observe_server_block_tick(11, scheduled());
    mods.flush_server_block_ticks();
    assert_eq!(
        broadcasts(&mut mods)
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>(),
        vec!["second"]
    );

    assert_eq!(command(&mut mods, "watch-stone"), "sbt68 ok");
    assert_eq!(command(&mut mods, "sub-none"), "sbt68 ok");
    mods.observe_server_block_tick(12, scheduled());
    mods.observe_server_block_tick(
        12,
        BlockTickEvent::Random {
            dimension: "minecraft:overworld".into(),
            x: 1,
            y: 2,
            z: 3,
            state: "minecraft:stone".into(),
        },
    );
    mods.flush_server_block_ticks();
    assert_eq!(
        broadcasts(&mut mods)
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>(),
        vec!["second", "second"]
    );
}

#[test]
fn event_budget_caps_at_32_per_mod_per_tick_and_resets_next_tick() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(1, 10);
    for x in 0..40 {
        mods.observe_server_block_tick(
            10,
            BlockTickEvent::Random {
                dimension: "minecraft:overworld".into(),
                x,
                y: 64,
                z: 0,
                state: "minecraft:stone".into(),
            },
        );
    }
    mods.flush_server_block_ticks();
    let out = broadcasts(&mut mods);
    assert_eq!(out.len(), 32);
    assert!(out[31].1.contains(" 31 64 0 "));
    mods.observe_server_block_tick(
        11,
        BlockTickEvent::Random {
            dimension: "minecraft:overworld".into(),
            x: 99,
            y: 64,
            z: 0,
            state: "minecraft:stone".into(),
        },
    );
    mods.flush_server_block_ticks();
    let out = broadcasts(&mut mods);
    assert_eq!(out.len(), 1);
    assert!(out[0].1.contains(" 99 64 0 "));
}

#[test]
fn reschedule_shortens_only_pending_ticks_and_respects_budgets() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(1, 10);
    assert_eq!(command(&mut mods, "resched-present"), "sbt68 resched ok");
    // A second request for the same tick must shorten the first one too,
    // never undo it: 13 is already the earliest.
    assert!(command(&mut mods, "resched-present").contains("only shorten"));
    assert_eq!(
        mods.take_server_block_tick_reschedules(),
        vec![BlockTickReschedule {
            dimension: "minecraft:overworld".into(),
            pos: BlockChangePos { x: 0, y: 64, z: 0 },
            due: 13,
        }]
    );
    assert!(command(&mut mods, "resched-none").contains("no pending block tick"));
    assert!(command(&mut mods, "delay-zero").contains("1..=72000"));
    assert!(command(&mut mods, "resched-large").contains("1..=72000"));
    assert!(mods.take_server_block_tick_reschedules().is_empty());

    // 256 queued shortenings across ticks; the 257th is refused.
    for tick in [20, 21, 22, 23] {
        mods.set_snapshot(Snapshot {
            tick,
            players: vec![player()],
            ..Default::default()
        });
        assert_eq!(command(&mut mods, "resched-burst"), "sbt68 burst 64 ");
    }
    mods.set_snapshot(Snapshot {
        tick: 24,
        players: vec![player()],
        ..Default::default()
    });
    let reply = command(&mut mods, "resched-burst");
    assert!(reply.starts_with("sbt68 burst 0 "), "{reply}");
    assert!(reply.contains("256 pending reschedules"), "{reply}");
    assert_eq!(mods.take_server_block_tick_reschedules().len(), 256);

    // 64 calls per tick, counting rejected ones too.
    mods.set_snapshot(Snapshot {
        tick: 30,
        players: vec![player()],
        ..Default::default()
    });
    assert_eq!(command(&mut mods, "resched-burst"), "sbt68 burst 64 ");
    let reply = command(&mut mods, "resched-burst");
    assert!(reply.starts_with("sbt68 burst 0 "), "{reply}");
    assert!(reply.contains("64 reschedules per tick"), "{reply}");
}

#[test]
fn trapped_callback_discards_output_and_reschedules_and_stops_only_that_mod() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(2, 10);
    assert_eq!(command(&mut mods, "trap"), "sbt68 mode trap");
    mods.observe_server_block_tick(10, scheduled());
    mods.flush_server_block_ticks();
    let out = mods.drain();
    assert!(
        !out.iter().any(|o| matches!(o, Output::Broadcast { text, .. } if text.contains("discard this trapped output"))),
        "{out:?}"
    );
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Stopped { name, .. } if name == "first")),
        "{out:?}"
    );
    assert!(
        out.iter().any(|o| matches!(o, Output::Broadcast { name, text } if name == "second" && text.contains("scheduled 0 64 0"))),
        "{out:?}"
    );
    assert!(mods.take_server_block_tick_reschedules().is_empty());
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);

    // A trapping command also discards its broadcast.
    let single = Fixture::new();
    let mut mods = single.load(1, 10);
    assert_eq!(command(&mut mods, "trap"), "sbt68 mode trap");
    assert!(mods.server_command(&player(), "sbt68 trap-command"));
    let out = mods.drain();
    assert!(
        !out.iter().any(|o| matches!(o, Output::Broadcast { text, .. } if text.contains("discard this trapped output"))),
        "{out:?}"
    );
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Stopped { name, .. } if name == "first"))
    );
}

#[test]
fn capability_denied_and_old_server_mods_still_load_and_run() {
    let fixture = Fixture::new();
    let denied = fixture.add("denied", DENIED_MANIFEST, 0);
    let old = fixture.add("old", OLD_MANIFEST, 1);
    let allowed = fixture.add("allowed", NEW_MANIFEST, 0);

    let mut mods = Mods::load_for(Runs::Server, &[denied, allowed, old], |_| true, |_| false);
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert_eq!(mods.entries()[2].status, Status::Running);
    mods.set_snapshot(Snapshot {
        tick: 10,
        players: vec![player()],
        ..Default::default()
    });
    mods.lend_world(Box::new(View));
    assert!(mods.server_command(&player(), "gap_lifecycle on"));
    let out = mods.drain();
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Reply { text, .. } if text == "gap_lifecycle ok"))
    );
    // The old mod has no API 68 imports; the new APIs are additive.
    assert!(
        horizon_mods::api_level::imports(&components()[1])
            .unwrap()
            .iter()
            .all(|f| horizon_mods::api_level::level_of(f).is_some_and(|l| l < 68))
    );
}
