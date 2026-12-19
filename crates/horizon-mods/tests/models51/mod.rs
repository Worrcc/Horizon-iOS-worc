use super::*;
use horizon_mods::{
    BlockChangePos, BlockEntityImage, BlockEntityOp as Op, BlockEntityState, BlockEntityWrite,
    WorldView,
};

const ID: &str = "test_api20_server";
/// blockentities49's world: (0,64,0) attached by this mod, (2,64,0) by
/// another, (3,64,0) a content block with nothing.
pub(super) struct View;
impl WorldView for View {
    fn block(&self, dim: &str, x: i32, y: i32, z: i32) -> Option<String> {
        if !self.has_dimension(dim) || y != 64 || z != 0 {
            return None;
        }
        Some(
            match x {
                0 => "demo:machine",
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
                slots: vec![],
                data: vec![],
                ticking: false,
            },
        }))
    }
}
pub(super) fn player() -> ServerPlayer {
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
/// Run one mode; it must reply ok and leave the mod running. Its writes.
fn command(mode: &str) -> Vec<BlockEntityWrite> {
    let mut mods = load("models51.hmod");
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    run(&mut mods, 1, mode)
}
fn run(mods: &mut Mods, tick: u64, mode: &str) -> Vec<BlockEntityWrite> {
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    });
    mods.lend_world(Box::new(View));
    mods.drain();
    assert!(mods.server_command(&player(), &format!("models51 {mode}")));
    let out = mods.drain();
    assert!(
        out.iter().any(
            |o| matches!(o, Output::Reply { text, error: false, .. } if text == "models51 ok")
        ),
        "{mode}: {out:?}"
    );
    assert!(mods.is_running());
    out.into_iter()
        .filter_map(|o| match o {
            Output::BlockEntityWrite(w) => Some(w),
            _ => None,
        })
        .inspect(|w| assert_eq!((w.mod_id.as_str(), w.pos.x), (ID, 0)))
        .collect()
}

#[test]
fn api51_set_model_binds_and_clears() {
    let ops: Vec<Op> = command("set").into_iter().map(|w| w.op).collect();
    assert_eq!(
        ops,
        [
            Op::Model(Some(("demo:forge".into(), "demo:entity/forge".into()))),
            Op::Model(None),
        ]
    );
}
#[test]
fn api51_at_most_64_distinct_models_per_mod() {
    let mut mods = load("models51.hmod");
    assert_eq!(run(&mut mods, 1, "cap 0").len(), 32);
    // The 65th distinct model is refused; rebinding the first is not.
    assert_eq!(run(&mut mods, 2, "cap 32").len(), 33);
}
#[test]
fn api51_set_model_is_level_51() {
    let wasm = Package::read(&mods_dir().join("models51.hmod"))
        .unwrap()
        .wasm
        .unwrap();
    let imports = horizon_mods::api_level::imports(&wasm).unwrap();
    assert!(imports.iter().any(|i| i == "block-entities.set-model"));
    assert_eq!(
        horizon_mods::api_level::level_of("block-entities.set-model"),
        Some(51)
    );
    assert_eq!(
        horizon_mods::api_level::needed(imports.iter().map(String::as_str)).0,
        51
    );
}

#[test]
fn api51_model_writes_require_capability_and_trap_discards_them() {
    // Without capability `block-entities` the component is refused.
    let denied = load("models51_denied.hmod");
    assert!(
        matches!(&denied.entries()[0].status, Status::Failed(why) if why.contains("capability block-entities")),
        "{:?}",
        denied.entries()[0].status
    );
    // A trap after set-model discards the queued binding, leaving only the stop.
    let mut mods = load("models51.hmod");
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player()],
        ..Default::default()
    });
    mods.lend_world(Box::new(View));
    mods.drain();
    assert!(mods.server_command(&player(), "models51 trap"));
    let out = mods.drain();
    assert!(
        out.iter().any(|o| matches!(o, Output::Stopped { .. })),
        "{out:?}"
    );
    assert!(
        !out.iter().any(|o| matches!(o, Output::BlockEntityWrite(_))),
        "trapped model writes must be discarded: {out:?}"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
}

#[test]
fn api51_old_mod_without_model_imports_still_loads_and_runs() {
    let mut old = load("blockentities49.hmod");
    assert_eq!(old.entries()[0].status, Status::Running);
    let wasm = Package::read(&mods_dir().join("blockentities49.hmod"))
        .unwrap()
        .wasm
        .unwrap();
    let imports = horizon_mods::api_level::imports(&wasm).unwrap();
    assert!(
        !imports.iter().any(|i| i == "block-entities.set-model"),
        "{imports:?}"
    );
    old.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player()],
        ..Default::default()
    });
    old.lend_world(Box::new(View));
    old.drain();
    assert!(old.server_command(&player(), "blockentities49 detach"));
    let out = old.drain();
    assert!(
        out.iter().any(
            |o| matches!(o, Output::Reply { text, error: false, .. } if text == "blockentities49 ok")
        ),
        "{out:?}"
    );
    assert_eq!(old.entries()[0].status, Status::Running);
}
