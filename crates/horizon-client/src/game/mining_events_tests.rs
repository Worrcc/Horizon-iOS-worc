//! API 116 through the server's dig packets, ticks and respawn.
use crate::game::{
    execution_role::ExecutionRole, lan::LanHost, server_mods::engine_test_support::server_game_with,
};
use horizon_client::chunk::Chunk;
use horizon_mods::{Output, Package, manifest::componentize};
use horizon_protocol::packets::play::{self, Serverbound as S};
use std::fs;

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

const AT: [i32; 3] = [1, 64, 0];

fn lines(game: &mut crate::game::Game<'_>) -> Vec<String> {
    game.mods
        .mods
        .drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            Output::Stopped { .. } => panic!("fixture stopped"),
            _ => None,
        })
        .collect()
}

fn hold(game: &mut crate::game::Game<'_>, host: &mut LanHost, item: &str) {
    game.as_guest(host, 1, |g| {
        g.inventory[g.selected] = Some(horizon_client::items::ItemStack::new(item, 1));
    });
}

fn stone(game: &mut crate::game::Game<'_>) -> crate::game::BlockStateId {
    let stone = game
        .pack
        .assets
        .registry
        .default_state("minecraft:stone")
        .unwrap();
    game.world.set(AT[0], AT[1], AT[2], stone).unwrap();
    stone
}

fn dig(game: &mut crate::game::Game<'_>, host: &mut LanHost, action: i32) {
    let packet = S::PlayerAction(play::PlayerAction {
        action,
        pos: AT,
        direction: 1,
        sequence: 1,
    });
    game.lan_guest_packet(host, 1, packet);
}

/// START, `ticks` server ticks, STOP, then as many ticks again; whether the
/// block is still there.
fn survives(game: &mut crate::game::Game<'_>, host: &mut LanHost, item: &str, ticks: u64) -> bool {
    let placed = stone(game);
    hold(game, host, item);
    dig(game, host, 0);
    for _ in 0..ticks {
        host.hub.ticks += 1;
        game.ticks += 1;
        game.tick_guests(host);
    }
    dig(game, host, 3);
    for _ in 0..ticks {
        host.hub.ticks += 1;
        game.ticks += 1;
        game.tick_guests(host);
    }
    let left = game.world.block(AT[0], AT[1], AT[2]) == placed;
    dig(game, host, 1);
    left
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn digs_and_respawns_ask_mods_from_the_server() {
    let fixture = "fixtures/ports/server-loader-parity-extra";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("loader-extra-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.options.dedicated = Some(Vec::new());
    let mut host = LanHost::engine_test_host(true);
    let _rx = host.connect_engine_test_guest(1, "Alex", 2);
    for x in -2..=2 {
        for z in -2..=2 {
            game.streaming
                .insert_remote(&mut game.world, Chunk::empty(x, z));
        }
    }
    let g = &mut host.hub.guests[0];
    (g.position, g.loaded) = ([0.5, 64.0, 0.5], true);
    lines(&mut game);

    // Ticks deliver the fixture's broadcasts, so hear a START on its own.
    stone(&mut game);
    hold(&mut game, &mut host, "minecraft:iron_pickaxe");
    dig(&mut game, &mut host, 0);
    let heard = lines(&mut game);
    assert!(
        heard.contains(&"speed Alex minecraft:iron_pickaxe minecraft:stone".into()),
        "{heard:?}"
    );
    dig(&mut game, &mut host, 1);
    // Untouched, an iron pickaxe breaks stone in 8 ticks.
    assert!(!survives(
        &mut game,
        &mut host,
        "minecraft:iron_pickaxe",
        20
    ));
    // Cancelled: STOP and the delayed destroy never finish it, nor does a
    // flood of START and STOP past the budget.
    assert!(survives(
        &mut game,
        &mut host,
        "minecraft:netherite_pickaxe",
        20
    ));
    for _ in 0..200 {
        dig(&mut game, &mut host, 0);
        dig(&mut game, &mut host, 3);
    }
    assert_eq!(game.world.block(AT[0], AT[1], AT[2]), stone(&mut game));
    dig(&mut game, &mut host, 1);
    game.ticks += 1;
    // Slowed tenfold: a diamond pickaxe's 6 ticks become 57.
    assert!(survives(
        &mut game,
        &mut host,
        "minecraft:diamond_pickaxe",
        20
    ));
    // Sped up fivefold: 150 ticks of bare hand become 30, and the server
    // breaks the block itself, with no STOP.
    let placed = stone(&mut game);
    hold(&mut game, &mut host, "minecraft:feather");
    dig(&mut game, &mut host, 0);
    for _ in 0..200 {
        host.hub.ticks += 1;
        game.ticks += 1;
        game.tick_guests(&mut host);
    }
    assert_ne!(game.world.block(AT[0], AT[1], AT[2]), placed,);
    lines(&mut game);

    // HarvestCheck decides the drops, asked once per real break.
    for (item, drops) in [
        ("minecraft:iron_pickaxe", true),
        ("minecraft:golden_pickaxe", false),
        ("minecraft:bone", true),
    ] {
        stone(&mut game);
        hold(&mut game, &mut host, item);
        game.ticks += 1;
        let before = game.dropped.len();
        game.as_guest(&mut host, 1, |g| g.break_block(AT).unwrap());
        assert_eq!(game.dropped.len() > before, drops, "{item}");
        let asked: Vec<_> = lines(&mut game)
            .into_iter()
            .filter(|l| l.starts_with("harvest"))
            .collect();
        assert_eq!(asked.len(), 1, "{asked:?}");
    }

    // The respawn is asked before the clone, and its answer stands: another
    // dimension, position and angles, with no world spawn trip after it.
    game.level.world_spawn = Some([0, 80, 0]);
    host.hub.guests[0].dead = true;
    host.hub.guests[0].spawn = None;
    game.lan_guest_packet(
        &mut host,
        1,
        S::ClientCommand(play::ClientCommand { action: 0 }),
    );
    for _ in 0..20 {
        game.tick_server_travel(&mut host);
    }
    let g = &host.hub.guests[0];
    assert!(!g.dead);
    assert_eq!(g.dimension, "minecraft:the_nether");
    assert_eq!(g.position, [10.5, 70.0, -3.5]);
    assert_eq!((g.yaw, g.pitch), (90.0, 90.0));
    assert!(
        lines(&mut game)
            .contains(&"respawn Alex minecraft:overworld (0.5, 80.0, 0.5) false".into())
    );
}
