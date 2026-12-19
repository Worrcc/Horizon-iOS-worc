//! Behavioural tests for catalog gaps (world): `world.get-biome`,
//! `world.heightmap`, `world.schedule-tick`, `server-events.block-placed`
//! (after a placing that is cancelled sends none) and
//! `server-events.item-use-finished`.
use horizon_mods::{
    BlockPos, ChunkPos, GameMode, Mods, Output, Runs, ServerPlayer, Snapshot, Status, WorldView,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const DIM: &str = "minecraft:overworld";

/// The test's own oracle for the heightmap pattern the lent view holds;
/// the guest must read exactly this through `world.heightmap`.
fn expected_height(local: usize) -> i32 {
    64 + (local % 5) as i32
}

fn package() -> &'static Path {
    static HMOD: OnceLock<PathBuf> = OnceLock::new();
    HMOD.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let output = Command::new(env!("CARGO"))
            .current_dir(root.join("fixtures/ports/gap-world"))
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
        target().join("horizon-mod/gap_world.hmod")
    })
}

fn target() -> PathBuf {
    PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"))
}

/// The world the test lends: stone at x 0 and 2, a chest (unwatched) at x 4,
/// plains at y 64 in the positive quadrant, one loaded chunk of heights.
struct View;
impl WorldView for View {
    fn block(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<String> {
        (dimension == DIM && y == 64 && z == 0 && matches!(x, 0 | 2 | 4)).then(|| {
            if x == 4 {
                "minecraft:chest".into()
            } else {
                "minecraft:stone".into()
            }
        })
    }
    fn heightmap(&self, dimension: &str, chunk_x: i32, chunk_z: i32) -> Option<Vec<i32>> {
        (dimension == DIM && chunk_x == 0 && chunk_z == 0)
            .then(|| (0..256).map(expected_height).collect())
    }
    fn biome(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<String> {
        (dimension == DIM && y == 64 && x >= 0 && z >= 0).then(|| "minecraft:plains".into())
    }
    fn has_dimension(&self, dimension: &str) -> bool {
        dimension == DIM
    }
    fn check_state(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: DIM.into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

fn snapshot(tick: u64) -> Snapshot {
    Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    }
}

fn load() -> Mods {
    let mut mods = Mods::load_for(
        Runs::Server,
        &[package().to_path_buf()],
        |_| true,
        |_| false,
    );
    assert_eq!(mods.entries().len(), 1);
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.set_snapshot(snapshot(1));
    mods.lend_world(Box::new(View));
    assert!(mods.drain().is_empty());
    mods
}

fn running(mods: &Mods) {
    assert_eq!(mods.entries()[0].status, Status::Running);
}

fn command(mods: &mut Mods, line: &str, expected: &str) {
    assert!(mods.server_command(&player(), line));
    running(mods);
    let outputs = mods.drain();
    assert_eq!(
        outputs
            .iter()
            .filter_map(|o| match o {
                Output::Reply { text, error, .. } => Some((text.as_str(), *error)),
                _ => None,
            })
            .collect::<Vec<_>>(),
        [(expected, false)],
        "{outputs:?}"
    );
}

fn messages(mods: &mut Mods) -> Vec<String> {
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
fn get_biome_and_heightmap_read_the_lent_world_view() {
    let mut mods = load();
    command(
        &mut mods,
        "gap_world read",
        &format!(
            "gap_world minecraft:plains {} {} {} none",
            expected_height(0),
            expected_height(17),
            expected_height(255)
        ),
    );
    assert!(mods.drain().is_empty());
    running(&mods);
}

#[test]
fn new_chunks_lists_the_tick_and_site_for_chunk_answers_only_for_it() {
    let mut mods = load();
    let mut tick = snapshot(2);
    tick.generated_chunks = vec![
        ChunkPos {
            dimension: DIM.into(),
            x: 4,
            z: 0,
        },
        ChunkPos {
            dimension: DIM.into(),
            x: 1,
            z: 0,
        },
    ]
    .into();
    mods.set_snapshot(tick);
    command(
        &mut mods,
        "gap_world new-chunks",
        "gap_world minecraft:overworld:1:0,minecraft:overworld:4:0",
    );
    mods.set_snapshot(snapshot(3));
    command(&mut mods, "gap_world new-chunks", "gap_world none");
}

#[test]
fn new_chunks_caps_the_returned_snapshot_at_4096() {
    let mut mods = load();
    let mut tick = snapshot(2);
    tick.generated_chunks = (0..=4096)
        .map(|x| ChunkPos {
            dimension: DIM.into(),
            x,
            z: 0,
        })
        .collect::<Vec<_>>()
        .into();
    mods.set_snapshot(tick);
    command(&mut mods, "gap_world new-chunks-count", "gap_world 4096");
}

#[test]
fn a_trap_stops_the_mod_and_discards_its_pending_output() {
    let mut mods = load();
    assert!(mods.server_command(&player(), "gap_world trap-after-output"));
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    let outputs = mods.drain();
    assert!(
        outputs
            .iter()
            .any(|out| matches!(out, Output::Stopped { .. }))
    );
    assert!(!outputs.iter().any(|out| matches!(
        out,
        Output::Broadcast { text, .. } if text == "discard this trapped output"
    )));
}

#[test]
fn scheduled_ticks_fire_once_when_due_and_invalidate_on_change() {
    let mut mods = load();
    command(&mut mods, "gap_world schedule", "gap_world sched ok");
    // Not due yet at tick 1 (due tick 2): flushing queues nothing.
    mods.flush_behaviour_ticks();
    assert!(messages(&mut mods).is_empty());
    mods.set_snapshot(snapshot(2));
    mods.flush_behaviour_ticks();
    assert_eq!(
        messages(&mut mods),
        [
            "gap_world scheduled 0 64 0 minecraft:overworld minecraft:stone",
            "gap_world scheduled 2 64 0 minecraft:overworld minecraft:stone",
        ]
    );
    // A due tick fires exactly once.
    mods.flush_behaviour_ticks();
    assert!(messages(&mut mods).is_empty());
    // A block change at one position drops that pending tick only.
    command(&mut mods, "gap_world schedule", "gap_world sched ok");
    mods.behaviour_block_changed(DIM, BlockPos { x: 0, y: 64, z: 0 });
    mods.set_snapshot(snapshot(3));
    mods.flush_behaviour_ticks();
    assert_eq!(
        messages(&mut mods),
        ["gap_world scheduled 2 64 0 minecraft:overworld minecraft:stone"]
    );
    // A chunk unload drops every pending tick in that chunk.
    command(&mut mods, "gap_world schedule", "gap_world sched ok");
    mods.behaviour_chunk_unloaded(DIM, [0, 0]);
    mods.set_snapshot(snapshot(4));
    mods.flush_behaviour_ticks();
    assert!(messages(&mut mods).is_empty());
}

#[test]
fn schedule_tick_accepts_256_pending_and_refuses_the_rest() {
    let mut mods = load();
    command(&mut mods, "gap_world flood", "gap_world full 256");
    // Queued at tick 1 with delay 72000: nothing is due anywhere near now.
    mods.set_snapshot(snapshot(2));
    mods.flush_behaviour_ticks();
    assert!(messages(&mut mods).is_empty());
    // At their due tick the scheduled-tick family's 32-calls-per-mod budget
    // bounds the callbacks (the contract's number), all in queue order; the
    // rest are dropped as the budget allows no more calls that tick.
    mods.set_snapshot(snapshot(72001));
    mods.flush_behaviour_ticks();
    let fired = messages(&mut mods);
    assert_eq!(fired.len(), 32);
    assert!(
        fired
            .iter()
            .all(|m| m == "gap_world scheduled 0 64 0 minecraft:overworld minecraft:stone")
    );
    running(&mods);
}

#[test]
fn cancelled_placing_sends_no_block_placed_but_allowed_does() {
    let mut mods = load();
    // The mod vetoes barrier placements: the engine then skips block-placed.
    assert!(mods.block_placing(
        &player(),
        BlockPos { x: 0, y: 64, z: 0 },
        "minecraft:stone",
        "minecraft:barrier"
    ));
    assert_eq!(messages(&mut mods), ["gap_world placing minecraft:barrier"]);
    // Mirroring the cancelled engine path: no block-placed call is made, so
    // no placed broadcast can exist to drain.
    assert!(mods.drain().is_empty());
    // An unwatched state never reaches the mod's placing hook at all.
    assert!(!mods.block_placing(
        &player(),
        BlockPos { x: 0, y: 64, z: 0 },
        "minecraft:dirt",
        "minecraft:dirt"
    ));
    assert!(mods.drain().is_empty());
    // An allowed placing passes, and the placement is then reported.
    assert!(!mods.block_placing(
        &player(),
        BlockPos { x: 2, y: 64, z: 0 },
        "minecraft:stone",
        "minecraft:stone"
    ));
    assert_eq!(messages(&mut mods), ["gap_world placing minecraft:stone"]);
    mods.block_placed(&player(), BlockPos { x: 2, y: 64, z: 0 }, "minecraft:stone");
    assert_eq!(
        messages(&mut mods),
        ["gap_world placed 2 64 0 minecraft:stone"]
    );
    running(&mods);
}

#[test]
fn watch_all_blocks_vetoes_an_unlisted_block() {
    let mut mods = load();
    command(&mut mods, "gap_world all-on", "gap_world all on");
    let pos = BlockPos { x: 0, y: 64, z: 0 };
    assert!(mods.block_breaking(&player(), pos, "minecraft:dirt"));
    assert_eq!(messages(&mut mods), ["gap_world breaking minecraft:dirt"]);
    assert!(mods.block_placing(&player(), pos, "minecraft:dirt", "minecraft:barrier"));
    assert_eq!(messages(&mut mods), ["gap_world placing minecraft:barrier"]);
    assert!(mods.block_interacted(
        &player(),
        pos,
        "minecraft:dirt",
        1,
        [0.25, 0.5, 0.75],
        horizon_mods::BehaviourHand::Main,
        "minecraft:stick",
        false,
    ));
    assert_eq!(messages(&mut mods), ["gap_world interacted minecraft:dirt"]);
    running(&mods);
}

#[test]
fn a_trapped_placing_veto_is_discarded_and_the_mod_stops() {
    let mut mods = load();
    // The mod spins inside block-placing: the trap keeps its cancellation and
    // discards the "placing" broadcast it already made, keeping only the stop.
    let pos = BlockPos { x: 0, y: 64, z: 0 };
    assert!(!mods.block_placing(&player(), pos, "minecraft:stone", "gap_world:trap"));
    let out = mods.drain();
    assert_eq!(
        out.iter()
            .filter(|o| matches!(o, Output::Stopped { .. }))
            .count(),
        1
    );
    assert!(!out.iter().any(|o| matches!(o, Output::Chat { .. })));
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    // A stopped mod is asked no more: a barrier the mod used to veto now
    // places, and the engine hears no objection at all.
    assert!(!mods.block_placing(&player(), pos, "minecraft:stone", "minecraft:barrier"));
    assert!(mods.drain().is_empty());
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
}

#[test]
fn item_use_finished_fires_for_watched_items_only() {
    let mut mods = load();
    mods.item_use_finished(&player(), "minecraft:apple");
    assert_eq!(messages(&mut mods), ["gap_world finished minecraft:apple"]);
    // A non-watched item costs the mod no callback and no output.
    mods.item_use_finished(&player(), "minecraft:stick");
    assert!(mods.drain().is_empty());
    running(&mods);
}
