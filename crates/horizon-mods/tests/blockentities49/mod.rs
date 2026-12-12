use super::*;
use horizon_mods::{
    BlockChangePos, BlockEntityImage, BlockEntityOp as Op, BlockEntityState, BlockEntityTick,
    BlockEntityWrite, FakeFace, FakePlayerAction, FakePlayerRequest, ServerReply, ServerRequest,
    WorldView,
};

const ID: &str = "test_api20_server";
struct View;
impl WorldView for View {
    fn block(&self, dim: &str, x: i32, y: i32, z: i32) -> Option<String> {
        if !self.has_dimension(dim) || y != 64 || z != 0 {
            return None;
        }
        Some(
            match x {
                0 => "demo:machine",
                1 => "minecraft:stone",
                2 => "demo:other",
                3 => "demo:fresh",
                _ => return None,
            }
            .into(),
        )
    }
    fn biome(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
        None
    }
    fn has_dimension(&self, dim: &str) -> bool {
        dim == "minecraft:overworld"
    }
    fn check_state(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn block_entity(
        &self,
        _: &str,
        pos: BlockChangePos,
    ) -> Result<Option<BlockEntityImage>, String> {
        let owner = match pos.x {
            0 => ID,
            2 => "someone_else",
            _ => return Ok(None),
        };
        Ok(Some(BlockEntityImage {
            owner: owner.into(),
            state: BlockEntityState {
                slots: vec![1, 2],
                data: vec![9],
                ticking: true,
            },
        }))
    }
}
fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.,
    }
}
fn setup(tick: u64) -> Mods {
    let mut mods = load("blockentities49.hmod");
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    });
    mods.lend_world(Box::new(View));
    mods.drain();
    mods
}
/// Run one mode; it must reply ok and leave the mod running. Its writes.
fn command(mode: &str) -> Vec<BlockEntityWrite> {
    let mut mods = setup(1);
    run(&mut mods, mode)
}
fn run(mods: &mut Mods, mode: &str) -> Vec<BlockEntityWrite> {
    assert!(mods.server_command(&player(), &format!("blockentities49 {mode}")));
    let out = mods.drain();
    assert!(
        out.iter().any(
            |o| matches!(o, Output::Reply { text, error: false, .. } if text == "blockentities49 ok")
        ),
        "{mode}: {out:?}"
    );
    assert!(mods.is_running());
    out.into_iter()
        .filter_map(|o| match o {
            Output::BlockEntityWrite(w) => Some(w),
            _ => None,
        })
        .collect()
}
fn ops(writes: &[BlockEntityWrite]) -> Vec<(i32, Op)> {
    for w in writes {
        assert_eq!(
            (w.mod_id.as_str(), w.dimension.as_str()),
            (ID, "minecraft:overworld")
        );
    }
    writes.iter().map(|w| (w.pos.x, w.op.clone())).collect()
}

#[test]
fn api49_attach() {
    assert_eq!(
        ops(&command("attach")),
        [
            (3, Op::Attach { ticking: true }),
            (3, Op::Slots(vec![1])),
            (0, Op::Attach { ticking: false }),
        ]
    );
}
#[test]
fn api49_detach() {
    assert_eq!(ops(&command("detach")), [(0, Op::Detach)]);
}
#[test]
fn api49_get() {
    assert!(command("get").is_empty());
}
#[test]
fn api49_set_slots() {
    assert_eq!(ops(&command("slots")), [(0, Op::Slots(vec![5; 8]))]);
}
#[test]
fn api49_set_data() {
    assert_eq!(ops(&command("data")), [(0, Op::Data(vec![7; 4096]))]);
}
#[test]
fn api49_bind_menu() {
    assert_eq!(ops(&command("bind")), [(0, Op::Menu(4)), (0, Op::Menu(0))]);
}
/// Run a fake player mode with the game's side answering every request.
fn fake(mode: &str) -> Vec<FakePlayerRequest> {
    let mut mods = setup(1);
    assert!(mods.wants_machines());
    let mut requests = Vec::new();
    let writes = mods.with_server_requests(
        |request, _| {
            let ServerRequest::FakePlayer(request) = request else {
                panic!("unexpected request")
            };
            requests.push(request);
            Ok(ServerReply::FakePlayer(true))
        },
        |mods| run(mods, mode),
    );
    assert!(writes.is_empty());
    for r in &requests {
        assert_eq!(
            (r.mod_id.as_str(), r.dimension.as_str(), r.machine),
            (
                ID,
                "minecraft:overworld",
                BlockChangePos { x: 0, y: 64, z: 0 }
            )
        );
    }
    requests
}
#[test]
fn api49_use_item_as() {
    let r = fake("use");
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].pos, BlockChangePos { x: 1, y: 64, z: 0 });
    assert_eq!(
        r[0].action,
        FakePlayerAction::Use {
            slot: 2,
            face: FakeFace::Up
        }
    );
}
#[test]
fn api49_break_with() {
    let r = fake("break");
    let got: Vec<_> = r.iter().map(|r| (r.pos.x, r.action.clone())).collect();
    assert_eq!(
        got,
        [
            (1, FakePlayerAction::Break { tool_slot: Some(1) }),
            (3, FakePlayerAction::Break { tool_slot: None }),
        ]
    );
}
#[test]
fn api49_fake_player_caps() {
    assert_eq!(fake("use-cap").len(), 16);
    assert_eq!(fake("break-cap").len(), 64);
    // Outside the request loop: an error, not a trap.
    let mut mods = setup(1);
    assert!(mods.server_command(&player(), "blockentities49 use"));
    assert!(
        mods.drain()
            .iter()
            .any(|o| matches!(o, Output::Reply { error: true, .. }))
    );
    assert!(mods.is_running());
}
#[test]
fn api49_errors_and_call_cap() {
    assert!(command("errors").is_empty());
    assert!(command("budget").is_empty());
}
#[test]
fn api49_imports_are_level_49_and_opt_in() {
    let wasm = Package::read(&mods_dir().join("blockentities49.hmod"))
        .unwrap()
        .wasm
        .unwrap();
    let imports = horizon_mods::api_level::imports(&wasm).unwrap();
    for name in [
        "block-entities.attach",
        "block-entities.detach",
        "block-entities.get",
        "block-entities.set-slots",
        "block-entities.set-data",
        "block-entities.bind-menu",
        "fake-player.use-item-as",
        "fake-player.break-with",
    ] {
        assert!(imports.iter().any(|i| i == name), "{name}");
        assert_eq!(horizon_mods::api_level::level_of(name), Some(49));
    }
    assert_eq!(
        horizon_mods::api_level::needed(imports.iter().map(String::as_str)).0,
        49
    );
    // The base guest exports the tick too (every SDK mod does) but has no
    // capability: no tick scan, no world for it.
    let base = load("horizon_mods_test_api20_server_guest.hmod");
    assert!(!base.wants_block_entities() && !base.wants_block_entity_ticks());
    let mods = setup(1);
    assert!(mods.wants_block_entities() && mods.wants_block_entity_ticks() && mods.wants_world());
}
fn tick(x: i32, owner: &str, state: &str) -> BlockEntityTick {
    BlockEntityTick {
        dimension: "minecraft:overworld".into(),
        pos: (x, 64, 0),
        state: state.into(),
        owner: owner.into(),
    }
}
fn ticked(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}
#[test]
fn api49_ticks_are_owned_capped_and_rotate() {
    let mut mods = setup(1);
    let mut ticks: Vec<_> = (0..40).map(|x| tick(x, ID, "demo:machine")).collect();
    ticks.push(tick(100, "someone_else", "demo:machine"));
    mods.block_entity_ticks(ticks.clone());
    let first = ticked(&mut mods);
    assert_eq!(first.len(), 32);
    assert_eq!(first[0], "be minecraft:overworld 0 demo:machine");
    assert!(!first.iter().any(|t| t.contains(" 100 ")));
    mods.block_entity_ticks(ticks);
    let second = ticked(&mut mods);
    assert_eq!(second.len(), 32);
    // Resumes at the 33rd and wraps: every machine ticked within two ticks.
    assert_eq!(second[0], "be minecraft:overworld 32 demo:machine");
    assert_eq!(second[8], "be minecraft:overworld 0 demo:machine");
    assert!(mods.is_running());
}
#[test]
fn api49_a_tick_out_of_fuel_stops_the_mod_and_fails_open() {
    let mut mods = setup(1);
    mods.block_entity_ticks(vec![tick(0, ID, "demo:spin")]);
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(!mods.wants_block_entity_ticks());
}
#[test]
fn api49_a_trapping_tick_stops_only_that_mod_and_fails_open() {
    let mut mods = setup(1);
    mods.block_entity_ticks(vec![tick(0, ID, "demo:trap"), tick(1, ID, "demo:machine")]);
    assert!(!mods.is_running());
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(!mods.wants_block_entity_ticks());
    // Nothing more is called; the game goes on.
    mods.block_entity_ticks(vec![tick(1, ID, "demo:machine")]);
    assert!(ticked(&mut mods).is_empty());
}
