use super::models51::{View, player};
use super::*;
use horizon_mods::{
    AnimationLoop, BlockEntityAnimation as A, BlockEntityOp as Op, BlockEntityWrite,
};

const ID: &str = "test_api20_server";
/// Run one mode in models51's world; it must reply ok and leave the mod running. Its writes.
fn run(mods: &mut Mods, tick: u64, mode: &str) -> Vec<BlockEntityWrite> {
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    });
    mods.lend_world(Box::new(View));
    mods.drain();
    assert!(mods.server_command(&player(), &format!("anim54 {mode}")));
    let out = mods.drain();
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Reply { text, error: false, .. } if text == "anim54 ok")),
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
fn api54_set_animation_plays_and_stops() {
    let mut mods = load("anim54.hmod");
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    let ops: Vec<Op> = run(&mut mods, 1, "set").into_iter().map(|w| w.op).collect();
    let spin = A {
        name: "animation.forge.spin".into(),
        speed: 1.0,
        loop_mode: Some(AnimationLoop::Repeat),
    };
    assert_eq!(ops, [Op::Animation(Some(spin)), Op::Animation(None)]);
}
#[test]
fn api54_at_most_64_distinct_animations_per_mod() {
    let mut mods = load("anim54.hmod");
    assert_eq!(run(&mut mods, 1, "cap 0").len(), 32);
    // The 65th distinct name is refused; playing the first again is not.
    assert_eq!(run(&mut mods, 2, "cap 32").len(), 33);
}
#[test]
fn api54_set_animation_is_level_54() {
    let wasm = Package::read(&mods_dir().join("anim54.hmod"))
        .unwrap()
        .wasm
        .unwrap();
    let imports = horizon_mods::api_level::imports(&wasm).unwrap();
    assert!(imports.iter().any(|i| i == "block-entities.set-animation"));
    assert_eq!(
        horizon_mods::api_level::level_of("block-entities.set-animation"),
        Some(54)
    );
    assert_eq!(
        horizon_mods::api_level::needed(imports.iter().map(String::as_str)).0,
        54
    );
}

#[test]
fn api54_animation_writes_require_capability_and_trap_discards_them() {
    let denied = load("anim54_denied.hmod");
    assert!(
        matches!(&denied.entries()[0].status, Status::Failed(why) if why.contains("capability block-entities")),
        "{:?}",
        denied.entries()[0].status
    );
    let mut mods = load("anim54.hmod");
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player()],
        ..Default::default()
    });
    mods.lend_world(Box::new(View));
    mods.drain();
    assert!(mods.server_command(&player(), "anim54 trap"));
    let out = mods.drain();
    assert!(
        out.iter().any(|o| matches!(o, Output::Stopped { .. })),
        "{out:?}"
    );
    assert!(
        !out.iter().any(|o| matches!(o, Output::BlockEntityWrite(_))),
        "trapped animation writes must be discarded: {out:?}"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
}

#[test]
fn api54_old_mod_without_animation_imports_still_loads_and_runs() {
    let mut old = load("models51.hmod");
    assert_eq!(old.entries()[0].status, Status::Running);
    let wasm = Package::read(&mods_dir().join("models51.hmod"))
        .unwrap()
        .wasm
        .unwrap();
    let imports = horizon_mods::api_level::imports(&wasm).unwrap();
    assert!(
        !imports.iter().any(|i| i == "block-entities.set-animation"),
        "{imports:?}"
    );
    old.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player()],
        ..Default::default()
    });
    old.lend_world(Box::new(View));
    old.drain();
    assert!(old.server_command(&player(), "models51 set"));
    let out = old.drain();
    assert!(
        out.iter().any(
            |o| matches!(o, Output::Reply { text, error: false, .. } if text == "models51 ok")
        ),
        "{out:?}"
    );
    assert_eq!(old.entries()[0].status, Status::Running);
}
