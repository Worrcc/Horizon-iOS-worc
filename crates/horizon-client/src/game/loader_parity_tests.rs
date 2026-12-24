//! API 110 through the server's packet handler and respawn.
use crate::game::{execution_role::ExecutionRole, server_mods::engine_test_support::server_game_with};
use horizon_client::chunk::Chunk;
use horizon_mods::{Output, Package, manifest::componentize};
use horizon_protocol::packets::play::{self, Serverbound as S};
use horizon_world::nbt::Tag;
use std::fs;

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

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

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn custom_clicks_and_respawns_reach_mods_from_the_server() {
    let fixture = "fixtures/ports/server-loader-parity";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("loader-parity-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.options.dedicated = Some(Vec::new());
    let mut host = crate::game::lan::LanHost::engine_test_host(true);
    let _rx = host.connect_engine_test_guest(1, "Alex", 2);
    lines(&mut game);

    // A dialog's answer, with and without a payload, dead or alive.
    let click = |id: &str, payload| {
        S::CustomClickAction(horizon_protocol::packets::configuration::CustomClickAction {
            id: id.into(),
            payload,
        })
    };
    game.lan_guest_packet(&mut host, 1, click("fixture:ok", Some(Tag::Int(7))));
    host.hub.guests[0].dead = true;
    game.lan_guest_packet(&mut host, 1, click("fixture:refuse", None));
    assert_eq!(
        lines(&mut game),
        [
            "click Alex fixture:ok Some(\"7\")",
            "click Alex fixture:refuse None"
        ]
    );

    // Respawn with a point of its own: placed at once, then moved by the mod.
    let respawn = || S::ClientCommand(play::ClientCommand { action: 0 });
    host.hub.guests[0].spawn = Some([0.5, 80.0, 0.5]);
    game.lan_guest_packet(&mut host, 1, respawn());
    assert!(!host.hub.guests[0].dead);
    assert_eq!(host.hub.guests[0].position, [3.5, 81.0, 0.5]);
    assert_eq!(
        lines(&mut game),
        ["respawn Alex minecraft:overworld (0.5, 80.0, 0.5) false"]
    );

    // Without one, the world spawn's trip asks once, when it arrives.
    game.level.world_spawn = Some([0, 80, 0]);
    host.hub.guests[0].dead = true;
    host.hub.guests[0].spawn = None;
    game.lan_guest_packet(&mut host, 1, respawn());
    assert_eq!(lines(&mut game), Vec::<String>::new());
    // The trip waits for the chunks around the world spawn.
    for x in -2..=2 {
        for z in -2..=2 {
            game.streaming
                .insert_remote(&mut game.world, Chunk::empty(x, z));
        }
    }
    // The spawn search may need several passes.
    let mut heard = Vec::new();
    for _ in 0..100 {
        game.tick_server_travel(&mut host);
        heard.extend(lines(&mut game));
    }
    assert_eq!(heard.len(), 1, "{heard:?}");
    // The arrival path applies the mod's answer (the position heard, moved
    // by the fixture).
    let at: Vec<f64> = heard[0]
        .strip_prefix("respawn Alex minecraft:overworld (")
        .and_then(|s| s.strip_suffix(") false"))
        .unwrap_or_else(|| panic!("{heard:?}"))
        .split(", ")
        .map(|v| v.parse().unwrap())
        .collect();
    assert_eq!(
        host.hub.guests[0].position,
        [at[0] + 3.0, at[1] + 1.0, at[2]]
    );
}
