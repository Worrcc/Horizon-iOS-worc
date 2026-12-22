use crate::game::{execution_role::ExecutionRole, server_mods::engine_test_support::server_game_with};
use horizon_client::{chunk::Chunk, mobs::Mob};
use horizon_core::{geometry::Vec3, position::BlockPos};
use horizon_mods::{Output, Package, manifest::componentize};
use horizon_world::level::LevelAccess;
use std::{fs, sync::Arc};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn extra101_engine_call_sites_apply_mod_decisions() {
    let fixture = "fixtures/ports/server-extra-events";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("extra-server-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.options.dedicated = Some(Vec::new());
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));

    assert!(!game.wasm_own_swap_allowed());
    game.set_difficulty_forced(3);
    assert!(!game.with_level(|_, level, _| level.allow_fluid_level_change(
        BlockPos { x: 1, y: 64, z: 1 },
        "water",
        8,
        7
    )));

    let zombie = game
        .res
        .mob_types()
        .get("minecraft:zombie")
        .unwrap()
        .clone();
    let mut mob = Mob::new(17, zombie, Vec3::new(0.5, 64., 0.5), 0.);
    mob.ai.last_hurt_by_player = 100;
    game.mob_died(&mob);
    // A zombie's 5 experience, doubled by the fixture.
    assert_eq!(game.orbs.iter().map(|o| o.value * o.count).sum::<u32>(), 10);

    let lines: Vec<_> = game
        .mods
        .mods
        .drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            Output::Stopped { .. } => panic!("fixture stopped"),
            _ => None,
        })
        .collect();
    for event in ["SwapHands", "DifficultyChanged", "FluidFlow", "ExperienceDrop"] {
        assert_eq!(
            lines.iter().filter(|l| l.contains(event)).count(),
            1,
            "{event} in {lines:?}"
        );
    }
}
