use super::*;
use horizon_client_core::scoreboard::{Visibility, literal};
use horizon_mods::ServerDisplays;
const BAR: &str = "horizon_mod:test_api20_server/bar";
const OBJECTIVE: &str = "horizon_mod:test_api20_server/obj";
const TEAM: &str = "horizon_mod:test_api20_server/team";
fn call(op: &str) -> ServerDisplays {
    let path = mods_dir().join("horizon_mods_test_api20_server_guest.hmod");
    let mut mods = Mods::default();
    mods.lend_server_displays(ServerDisplays::default());
    mods.load_into(Runs::Server, &[path], |_| true, |_| false);
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    let player = ServerPlayer {
        id: "00000000-0000-0000-0000-000000000001".into(),
        name: "Alice".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.,
    };
    mods.set_snapshot(Snapshot {
        players: vec![player.clone()],
        ..Default::default()
    });
    mods.drain();
    assert!(mods.server_command(&player, &format!("displays46 {op}")));
    let output = mods.drain();
    assert!(
        output.iter().any(
            |o| matches!(o, Output::Reply { text, error: false, .. } if text == "displays46 ok")
        ),
        "{op}: {output:?}"
    );
    assert!(mods.is_running());
    mods.take_server_displays().unwrap()
}
macro_rules! check {
    ($name:ident, $op:literal, |$data:ident| $body:block) => {
        #[test]
        fn $name() {
            let $data = call($op);
            $body
        }
    };
}
check!(api46_boss_create, "boss-create", |data| {
    let bar = data.bars.get(BAR).unwrap();
    assert_eq!(bar.name, literal("Title"));
    assert_eq!(bar.color, "pink");
    assert_eq!(bar.style, "progress");
});
check!(api46_boss_set_progress, "boss-progress", |data| {
    assert_eq!(data.bars.get(BAR).unwrap().progress(), 0.25);
});
check!(api46_boss_set_title, "boss-title", |data| {
    assert_eq!(data.bars.get(BAR).unwrap().name, literal("New title"));
});
check!(api46_boss_set_colour, "boss-colour", |data| {
    assert_eq!(data.bars.get(BAR).unwrap().color, "blue");
});
check!(api46_boss_add_player, "boss-add-player", |data| {
    assert_eq!(data.bars.get(BAR).unwrap().players, [[0, 0, 0, 1]]);
});
check!(api46_boss_remove_player, "boss-remove-player", |data| {
    assert!(data.bars.get(BAR).unwrap().players.is_empty());
});
check!(api46_boss_remove, "boss-remove", |data| {
    assert!(data.bars.get(BAR).is_none());
});
check!(api46_score_create_objective, "score-create", |data| {
    let objective = data.board.objective(OBJECTIVE).unwrap();
    assert_eq!(objective.criteria, "dummy");
    assert_eq!(objective.display_name, literal("Title"));
});
check!(api46_score_remove_objective, "score-remove", |data| {
    assert!(data.board.objective(OBJECTIVE).is_none());
});
check!(api46_score_set_display_slot, "score-display", |data| {
    assert_eq!(
        data.board.display.get("sidebar").map(String::as_str),
        Some(OBJECTIVE)
    );
});
check!(api46_score_set_score, "score-set", |data| {
    assert_eq!(data.board.score("Alice", OBJECTIVE).unwrap().value, 7);
});
check!(api46_score_add_score, "score-add", |data| {
    assert_eq!(data.board.score("Alice", OBJECTIVE).unwrap().value, 5);
});
check!(api46_score_reset_score, "score-reset", |data| {
    assert!(data.board.score("Alice", OBJECTIVE).is_none());
    assert!(data.board.tracked().is_empty());
});
check!(api46_team_create, "team-create", |data| {
    assert!(data.board.team(TEAM).is_some());
});
check!(api46_team_remove, "team-remove", |data| {
    assert!(data.board.team(TEAM).is_none());
});
check!(api46_team_add_member, "team-add", |data| {
    assert_eq!(data.board.players_team("Alice").unwrap().name, TEAM);
});
check!(api46_team_remove_member, "team-remove-member", |data| {
    assert!(data.board.players_team("Alice").is_none());
});
check!(api46_team_set_colour, "team-colour", |data| {
    assert_eq!(data.board.team(TEAM).unwrap().color.as_deref(), Some("red"));
});
check!(api46_team_set_friendly_fire, "team-fire", |data| {
    assert!(!data.board.team(TEAM).unwrap().allow_friendly_fire);
});
check!(
    api46_team_set_name_tag_visibility,
    "team-visibility",
    |data| {
        assert_eq!(
            data.board.team(TEAM).unwrap().nametag_visibility,
            Visibility::HideForOtherTeams
        );
    }
);

#[test]
fn api46_capabilities_and_experimental_opt_in_are_required() {
    let package =
        Package::read(&mods_dir().join("horizon_mods_test_api20_server_guest.hmod")).unwrap();
    let all: Vec<_> = package
        .manifest
        .capabilities
        .iter()
        .map(ToString::to_string)
        .collect();
    for cap in ["bossbars", "scoreboard", "teams"] {
        let without: Vec<_> = all.iter().filter(|c| c.as_str() != cap).collect();
        let base = "id = \"api46_gating\"\nname = \"Gating\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\n";
        let manifest = format!(
            "{base}capabilities = {}\nexperimental = {}\n",
            serde_json::to_string(&without).unwrap(),
            serde_json::to_string(&all).unwrap()
        );
        let path = mods_dir().join(format!("api46_without_{cap}.hmod"));
        std::fs::write(
            &path,
            Package::write(&manifest, package.wasm.as_ref().unwrap()).unwrap(),
        )
        .unwrap();
        let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
        assert_eq!(
            mods.entries()[0].status,
            Status::Failed(format!(
                "uses capability {cap}, missing from horizon-mod.toml"
            ))
        );
        let manifest = format!(
            "{base}capabilities = {}\nexperimental = {}\n",
            serde_json::to_string(&all).unwrap(),
            serde_json::to_string(&without).unwrap()
        );
        let error = horizon_mods::Manifest::parse(&manifest).unwrap_err();
        assert_eq!(
            error,
            format!(
                "horizon-mod.toml: capability {cap} is experimental and may change in any release: add experimental = [\"{cap}\"] to use it"
            )
        );
    }
}

#[test]
fn api46_guest_trap_removes_bars_scores_slots_and_teams() {
    let mut mods = Mods::default();
    mods.lend_server_displays(ServerDisplays::default());
    mods.load_into(
        Runs::Server,
        &[mods_dir().join("horizon_mods_test_api20_server_guest.hmod")],
        |_| true,
        |_| false,
    );
    assert!(mods.is_running());
    let player = ServerPlayer {
        id: "00000000-0000-0000-0000-000000000001".into(),
        name: "Alice".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.,
    };
    assert!(mods.server_command(&player, "displays46 trap"));
    assert!(!mods.is_running());
    let data = mods.take_server_displays().unwrap();
    assert!(data.bars.bars.is_empty());
    assert!(data.board.objectives.is_empty());
    assert!(data.board.display.is_empty());
    assert!(data.board.scores.is_empty());
    assert!(data.board.teams.is_empty());
}
