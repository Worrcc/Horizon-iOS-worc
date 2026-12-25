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
    dig_at(game, host, action, AT);
}

fn dig_at(game: &mut crate::game::Game<'_>, host: &mut LanHost, action: i32, pos: [i32; 3]) {
    let packet = S::PlayerAction(play::PlayerAction {
        action,
        pos,
        direction: 1,
        sequence: 1,
    });
    game.lan_guest_packet(host, 1, packet);
}

fn run(game: &mut crate::game::Game<'_>, host: &mut LanHost, ticks: u64) {
    for _ in 0..ticks {
        host.hub.ticks += 1;
        game.ticks += 1;
        game.tick_guests(host);
    }
}

/// START, `ticks` server ticks, STOP, then as many ticks again; whether the
/// block is still there.
fn survives(game: &mut crate::game::Game<'_>, host: &mut LanHost, item: &str, ticks: u64) -> bool {
    let placed = stone(game);
    hold(game, host, item);
    dig(game, host, 0);
    run(game, host, ticks);
    dig(game, host, 3);
    run(game, host, ticks);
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
    // The slowed dig above was left to finish alone; it must not break this one.
    assert!(host.play.get_mut(&1).unwrap().delayed.take().is_some());
    let placed = stone(&mut game);
    hold(&mut game, &mut host, "minecraft:feather");
    game.audio.capture = Some(Vec::new());
    game.lan_events.clear();
    dig(&mut game, &mut host, 0);
    run(&mut game, &mut host, 200);
    assert_ne!(game.world.block(AT[0], AT[1], AT[2]), placed);
    // The digger's client did not predict it, so it is told of the break.
    let told: Vec<_> = game
        .lan_events
        .iter()
        .filter(|e| e.0 == 2001 && e.1 == AT)
        .map(|e| e.3)
        .collect();
    assert_eq!(told, [None]);
    // A held client digs what refills the place and sends only the STOP.
    let placed = stone(&mut game);
    run(&mut game, &mut host, 150);
    assert_eq!(game.world.block(AT[0], AT[1], AT[2]), placed);
    dig(&mut game, &mut host, 3);
    assert_ne!(game.world.block(AT[0], AT[1], AT[2]), placed);
    // A break the client predicted leaves it out of the event.
    hold(&mut game, &mut host, "minecraft:iron_pickaxe");
    stone(&mut game);
    game.lan_events.clear();
    dig(&mut game, &mut host, 0);
    // Off the ground: 38 ticks.
    run(&mut game, &mut host, 40);
    dig(&mut game, &mut host, 3);
    let told = game.lan_events.iter().find(|e| e.0 == 2001 && e.1 == AT);
    assert_eq!(told.map(|e| e.3), Some(Some(1)));
    // A STOP still on its way does not take the refill at once.
    hold(&mut game, &mut host, "minecraft:feather");
    stone(&mut game);
    dig(&mut game, &mut host, 0);
    while game.world.block(AT[0], AT[1], AT[2]) == placed {
        run(&mut game, &mut host, 1);
    }
    stone(&mut game);
    dig(&mut game, &mut host, 3);
    assert_eq!(game.world.block(AT[0], AT[1], AT[2]), placed);
    run(&mut game, &mut host, 160);
    stone(&mut game);

    // The server breaks nothing alone for a digger who has gone out of reach.
    dig(&mut game, &mut host, 0);
    host.hub.guests[0].position = [30.5, 64.0, 0.5];
    run(&mut game, &mut host, 200);
    assert_eq!(game.world.block(AT[0], AT[1], AT[2]), placed);
    assert!(host.play[&1].digging.is_none());
    host.hub.guests[0].position = [0.5, 64.0, 0.5];

    // A refused dig is not left to finish with another tool.
    hold(&mut game, &mut host, "minecraft:netherite_pickaxe");
    dig(&mut game, &mut host, 0);
    dig(&mut game, &mut host, 3);
    assert!(host.play[&1].delayed.is_none());
    hold(&mut game, &mut host, "minecraft:iron_pickaxe");
    run(&mut game, &mut host, 40);
    assert_eq!(game.world.block(AT[0], AT[1], AT[2]), placed);

    // With haste the client breaks it at once and sends only STARTs, one each
    // time the block comes back: a slowed dig still ends, a refused one stops.
    game.as_guest(&mut host, 1, |g| {
        let haste = horizon_client::effects::EffectInstance::new("haste", 10_000, 400);
        g.potions.effects.add(haste);
        assert!(g.destroy_paces(AT).1 >= 1.0);
    });
    hold(&mut game, &mut host, "minecraft:netherite_pickaxe");
    dig(&mut game, &mut host, 0);
    run(&mut game, &mut host, 2);
    assert!(host.play[&1].digging.is_none());
    assert_eq!(game.world.block(AT[0], AT[1], AT[2]), placed);
    hold(&mut game, &mut host, "minecraft:diamond_pickaxe");
    dig(&mut game, &mut host, 0);
    run(&mut game, &mut host, 1);
    assert_eq!(game.world.block(AT[0], AT[1], AT[2]), placed);
    for _ in 0..20 {
        dig(&mut game, &mut host, 0);
        run(&mut game, &mut host, 1);
    }
    assert_ne!(game.world.block(AT[0], AT[1], AT[2]), placed);
    // Another item halfway: no STOP will come, so the dig still ends. Beside
    // the last block, whose own dig left its clock.
    let beside = [AT[0], AT[1], AT[2] + 1];
    game.world
        .set(beside[0], beside[1], beside[2], placed)
        .unwrap();
    dig_at(&mut game, &mut host, 0, beside);
    run(&mut game, &mut host, 1);
    hold(&mut game, &mut host, "minecraft:stick");
    run(&mut game, &mut host, 200);
    assert!(host.play[&1].digging.is_none());
    game.as_guest(&mut host, 1, |g| g.potions.effects.clear());
    game.audio.capture = None;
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
