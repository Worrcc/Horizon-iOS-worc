//! API 121 through a guest's packets and the server's player and mob ticks.
use crate::game::{
    execution_role::ExecutionRole,
    lan::LanHost,
    server_mods::engine_test_support::{packets, server_game_with},
};
use horizon_client::lan::Out;
use horizon_client::{chunk::Chunk, items::ItemStack, mobs::Mob, server_damage};
use horizon_core::geometry::Vec3;
use horizon_mods::{Output, Package, manifest::componentize};
use horizon_protocol::packets::play::{self, Serverbound as S};
use std::{fs, sync::mpsc::Receiver};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

/// What the fixture has broadcast since the last look: still queued in the
/// runtime, or sent to the guest already. Packet dumps print text as bytes.
struct Heard(Vec<String>);
impl Heard {
    fn since(game: &mut crate::game::Game<'_>, rx: &Receiver<Out>) -> Self {
        let mut heard = packets(rx);
        for output in game.mods.mods.drain() {
            match output {
                Output::Broadcast { text, .. } => heard.push(format!("{:?}", text.as_bytes())),
                Output::Stopped { .. } => panic!("fixture stopped"),
                _ => {}
            }
        }
        Self(heard)
    }
    fn count(&self, text: &str) -> usize {
        let bytes = format!("{:?}", text.as_bytes());
        let bytes = bytes.trim_matches(['[', ']']);
        self.0.iter().filter(|line| line.contains(bytes)).count()
    }
}

fn put(game: &mut crate::game::Game<'_>, pos: [i32; 3], name: &str) {
    let state = game.pack.assets.registry.default_state(name).unwrap();
    game.world.set(pos[0], pos[1], pos[2], state).unwrap();
}

fn at(game: &crate::game::Game<'_>, pos: [i32; 3]) -> String {
    game.state_string(game.world.block(pos[0], pos[1], pos[2]))
}

/// The guest right clicks the top of `block` at `pos` with `item`; what is
/// there afterwards.
fn click(
    game: &mut crate::game::Game<'_>,
    host: &mut LanHost,
    block: &str,
    item: &str,
    pos: [i32; 3],
) -> String {
    put(game, pos, block);
    game.as_guest(host, 1, |g| {
        g.inventory[g.selected] = Some(ItemStack::new(item, 1));
    });
    let packet = S::UseItemOn(play::UseItemOn {
        hand: 0,
        pos,
        face: 1,
        cursor: [0.5, 1.0, 0.5],
        inside: false,
        world_border: false,
        sequence: 1,
    });
    game.lan_guest_packet(host, 1, packet);
    at(game, pos)
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn tools_and_landings_ask_mods_before_the_block_changes() {
    let fixture = "fixtures/ports/server-block-actions";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("block-actions-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.options.dedicated = Some(Vec::new());
    let _tick = server_damage::tick_scope(true);
    let mut host = LanHost::engine_test_host(true);
    let rx = host.connect_engine_test_guest(1, "Alex", 2);
    for x in -2..=2 {
        for z in -2..=2 {
            game.streaming
                .insert_remote(&mut game.world, Chunk::empty(x, z));
        }
    }
    let g = &mut host.hub.guests[0];
    (g.position, g.loaded) = ([0.5, 64.0, 0.5], true);
    Heard::since(&mut game, &rx);

    let log = "minecraft:oak_log";
    let pos = [1, 64, 0];
    for (block, item, left) in [
        (
            log,
            "minecraft:diamond_axe",
            "minecraft:stripped_oak_log[axis=y]",
        ),
        (log, "minecraft:golden_axe", "minecraft:oak_log[axis=y]"),
        (log, "minecraft:iron_axe", "minecraft:birch_log[axis=x]"),
        // A state the game does not know: the game's own result.
        (
            log,
            "minecraft:stone_axe",
            "minecraft:stripped_oak_log[axis=y]",
        ),
        ("minecraft:dirt", "minecraft:iron_hoe", "minecraft:clay"),
        (
            "minecraft:dirt",
            "minecraft:iron_shovel",
            "minecraft:dirt_path",
        ),
        ("minecraft:stone", "minecraft:iron_axe", "minecraft:stone"),
    ] {
        game.ticks += 1;
        assert_eq!(
            click(&mut game, &mut host, block, item, pos),
            left,
            "{item}"
        );
    }
    let heard = Heard::since(&mut game, &rx);
    for line in [
        "tool Alex ToolAction::AxeStrip minecraft:oak_log[axis=y] -> minecraft:stripped_oak_log[axis=y]",
        "tool Alex ToolAction::ShovelFlatten minecraft:dirt -> minecraft:dirt_path",
    ] {
        assert!(heard.count(line) > 0, "{line}");
    }
    // Only real changes ask: the axe on stone did not.
    assert_eq!(heard.count("tool Alex"), 6);

    // A four block fall always tramples. The fixture lets x = 3 through.
    let dirt = "minecraft:dirt";
    let farmland = "minecraft:farmland[moisture=0]";
    for (x, left) in [(1, farmland), (3, dirt)] {
        game.ticks += 1;
        host.hub.ticks += 1;
        put(&mut game, [x, 64, 0], "minecraft:farmland");
        let g = &mut host.hub.guests[0];
        g.position = [f64::from(x) + 0.5, 64.9375, 0.5];
        g.motion = None;
        g.moves = vec![([0.0, -4.0, 0.0], true)];
        game.tick_guests(&mut host);
        assert_eq!(at(&game, [x, 64, 0]), left, "player at {x}");
        let heard = Heard::since(&mut game, &rx);
        let line = format!(
            "trample minecraft:player Some(\"Alex\") minecraft:overworld minecraft:farmland ({x}, 64, 0) 4"
        );
        assert!(heard.count(&line) > 0, "{line}");
    }

    // Mobs, through the server's mob tick.
    for (x, left) in [(1, farmland), (3, dirt)] {
        put(&mut game, [x, 64, 0], "minecraft:farmland");
        let kind = game
            .res
            .mob_types()
            .get("minecraft:zombie")
            .unwrap()
            .clone();
        let mut zombie = Mob::new(40, kind, Vec3::new(f64::from(x) + 0.5, 69.0, 0.5), 0.);
        zombie.invulnerable_flag = true;
        game.mobs.clear();
        game.mobs.push(zombie);
        for _ in 0..40 {
            game.ticks += 1;
            game.tick_creatures().unwrap();
        }
        assert_eq!(at(&game, [x, 64, 0]), left, "zombie at {x}");
        assert!(
            Heard::since(&mut game, &rx).count("trample minecraft:zombie None minecraft:overworld")
                > 0,
            "zombie at {x}"
        );
    }
}
