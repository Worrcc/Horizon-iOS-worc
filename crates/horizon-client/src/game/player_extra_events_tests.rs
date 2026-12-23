use crate::game::{execution_role::ExecutionRole, server_mods::engine_test_support::server_game_with};
use horizon_client::command::args::GameMode;
use horizon_mods::{Output, Package, manifest::componentize};
use std::fs;

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn player_extra_engine_call_sites_deliver_and_veto() {
    let fixture = "fixtures/ports/server-player-extra";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("player-extra-server-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.options.dedicated = Some(Vec::new());
    let uuid = 42u128;
    let uuid_string = crate::game::server_mods::run::uuid_string(uuid);
    game.lan_acting_uuid = Some(uuid);
    game.lan_acting_name = Some("Alex".into());
    game.mode = GameMode::Survival;

    // Real /gamemode path: allow and veto.
    assert!(game.set_game_mode(GameMode::Creative));
    assert_eq!(game.mode, GameMode::Creative);
    game.lan_acting_name = Some("refuse".into());
    assert!(!game.set_game_mode(GameMode::Adventure));
    assert_eq!(game.mode, GameMode::Creative);

    // Real experience path: replacement, veto, and level change through
    // give_orb_points.
    game.lan_acting_name = Some("double".into());
    assert_eq!(game.xp_change(5, "double"), Some(10));
    game.lan_acting_name = Some("refuse".into());
    assert_eq!(game.xp_change(5, "orb"), None);
    game.lan_acting_name = Some("Alex".into());
    assert_eq!(game.xp_change(5, "orb"), Some(5));
    game.experience.level = 0;
    game.experience.progress = 0.99;
    game.experience.total = 0;
    game.give_orb_points(5);
    assert_eq!(game.experience.level, 1);

    // Real tracking flush path: queued pairing events reach the mod.
    let mut host = crate::game::lan::LanHost::engine_test_host(true);
    let _rx = host.connect_engine_test_guest(1, "Alex", 2);
    let tracked = |start| horizon_client::lan::entity::TrackEvent {
        start,
        entity: 44,
        tracked: std::sync::Arc::new(horizon_client::lan::entity::Tracked {
            uuid: 0xaa,
            kind: "minecraft:zombie".into(),
        }),
    };
    host.hub.native_tracking.push(horizon_client::lan::hub::TrackingBatch {
        player: uuid,
        name: "Alex".into(),
        events: vec![tracked(true), tracked(false)],
    });
    game.lan = Some(host);
    game.run_native_tracking();

    // Real save path: a placed guest saved when they leave.
    let mut host = game.lan.take().unwrap();
    let mut guest = host.hub.guests.remove(0);
    game.save_guest(&host, &mut guest);
    host.hub.guests.insert(0, guest);
    game.lan = Some(host);

    // Engine dispatch methods used by the remaining call sites.
    game.wasm_player_item_smelted(uuid, "Alex", "minecraft:iron_ingot", 3);
    game.wasm_player_item_smithed(uuid, "Alex", "minecraft:diamond_pickaxe", 1);
    game.wasm_player_clone(uuid, "Alex", true);
    assert!(game.wasm_experience_orb_pickup(uuid, "Alex", 7, 5, 2));
    assert!(!game.wasm_experience_orb_pickup(uuid, "refuse", 7, 5, 2));
    let directory = std::env::temp_dir().join("player-extra-engine-data");
    game.wasm_player_load_from_file(uuid, "Alex", &directory);
    let saved_dir = horizon_client::lan::playerdata::directory(&game.world_root)
        .to_string_lossy()
        .into_owned();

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
    for event in [
        "ItemSmelted",
        "ItemSmithed",
        "StartTracking",
        "StopTracking",
        "GameModeChange",
        "PlayerClone",
        "ExperienceOrbPickup",
        "XpChange",
        "LevelChange",
        "SaveToFile",
        "LoadFromFile",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(event)),
            "{event} in {lines:?}"
        );
    }
    assert!(
        lines
            .iter()
            .any(|line| line.contains("ItemSmelted") && line.contains(&uuid_string)),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("ItemSmithed") && line.contains("minecraft:diamond_pickaxe")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("SaveToFile") && line.contains(&saved_dir)),
        "{lines:?}"
    );
}
