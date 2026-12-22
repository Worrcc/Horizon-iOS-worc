//! API 68 through the engine's own paths, with the real fixture mod: it refuses
//! what is named "refuse" and stores what it heard.
use crate::game::{
    Game, execution_role::ExecutionRole, server_mods::engine_test_support::server_game_with,
};
use horizon_client::{
    advancements::{Advancement, Criterion, Rewards, Tree},
    motion::PlayerMotion,
    server_damage,
};
use horizon_core::geometry::Vec3;
use horizon_mods::{Package, manifest::componentize};
use std::{fs, path::PathBuf, sync::Arc};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

fn advancement(id: &str) -> Advancement {
    Advancement {
        id: id.into(),
        parent: None,
        display: None,
        criteria: vec![Criterion {
            name: "first".into(),
            trigger: "minecraft:location".into(),
            conditions: serde_json::Value::Null.into(),
        }],
        requirements: vec![vec!["first".into()]],
        rewards: Rewards::default(),
    }
}

/// What the fixture heard since the last call.
fn heard(dir: &std::path::Path, seen: &mut usize) -> Vec<String> {
    let path = dir.join(".horizon-mod-data/server_state_fixture/scores");
    let all = fs::read_to_string(path).unwrap_or_default();
    let all: Vec<String> = all.split(';').map(str::to_owned).collect();
    let new = all[*seen..].to_vec();
    *seen = all.len();
    new
}

fn done(game: &Game<'_>, id: &str) -> bool {
    game.adv.progress.done(game.adv.tree.get(id).unwrap())
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn server_state68_grants_teams_and_scores_ask_the_mods() {
    let fixture = "fixtures/ports/server-state";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let dir: PathBuf =
        std::env::temp_dir().join(format!("horizon-server-state68-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("server_state.hmod");
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::IntegratedServer, &[path]);
    game.world_root = dir.join("world");
    fs::create_dir_all(&game.world_root).unwrap();
    game.set_allow_commands(true);
    let mut player = PlayerMotion::new(game.motion, Vec3::new(0.5, 64., 0.5)).unwrap();
    player.entity_id = 7;
    player.client_side = false;
    game.player = Some(player);

    // Advancements: by a trigger, by a command's path, and in a damage scope,
    // where the runtime is not in the game.
    game.load_advancements();
    let mut tree = Tree::default();
    for id in ["example:ok", "example:refuse", "example:hurt_refuse", "example:hurt"] {
        let i = tree.list.len();
        tree.list.push(advancement(id));
        tree.by_id.insert(id.into(), i);
    }
    tree.by_trigger
        .insert("minecraft:location".into(), vec![(0, 0), (1, 0)]);
    tree.by_trigger
        .insert("minecraft:hurt".into(), vec![(2, 0), (3, 0)]);
    game.adv.tree = Arc::new(tree);
    game.adv.progress = Default::default();
    let mut seen = 0;
    game.trigger("minecraft:location", |_, _| true);
    assert!(done(&game, "example:ok"));
    assert!(!done(&game, "example:refuse"));
    assert_eq!(heard(&dir, &mut seen), ["adv:example:ok:first"]);
    assert!(!game.grant_advancement(1, None));
    assert!(!done(&game, "example:refuse"));

    let tick = server_damage::tick_scope(true);
    let mods = std::mem::take(&mut game.mods.mods);
    let scope = server_damage::enter(mods, "minecraft:overworld".into(), None);
    game.trigger("minecraft:hurt", |_, _| true);
    game.mods.mods = scope.finish();
    drop(tick);
    assert!(done(&game, "example:hurt"));
    assert!(!done(&game, "example:hurt_refuse"));
    assert_eq!(heard(&dir, &mut seen), ["adv:example:hurt:first"]);

    // Teams.
    for command in [
        "team add red",
        "team add blue",
        "team modify red color red",
        "team join red Bob",
        "team join red refuse_me",
        "team join blue Bob",
    ] {
        game.run_command(command);
    }
    let board = &game.score.board;
    assert_eq!(board.players_team("Bob").unwrap().name, "blue");
    assert!(board.players_team("refuse_me").is_none());
    assert_eq!(
        heard(&dir, &mut seen),
        [
            "team:red:create::true::true:0:",
            "team:blue:create::true::true:0:",
            "team:red:modify::true::true:0:",
            "team:red:add-member:Bob:true:red:true:0:",
            "team:red:remove-member:Bob:true:red:true:0:Bob",
            "team:blue:add-member:Bob:true::true:0:",
        ]
    );

    // Scores: what was there before is no change; then one event a change,
    // whatever changed it.
    game.run_command("scoreboard objectives add points dummy");
    game.run_command("scoreboard players set Bob points 1");
    game.tick_server_mods();
    assert!(heard(&dir, &mut seen).is_empty());
    game.run_command("scoreboard players set Bob points 4");
    game.score.board.set("Ann", "points", 2);
    game.tick_server_mods();
    assert_eq!(
        heard(&dir, &mut seen),
        ["score:points:Ann:-:2", "score:points:Bob:-:4"]
    );
    game.run_command("scoreboard players reset Bob points");
    game.tick_server_mods();
    game.tick_server_mods();
    assert_eq!(heard(&dir, &mut seen), ["score:points:Bob:-:-"]);
    fs::remove_dir_all(dir).unwrap();
}
