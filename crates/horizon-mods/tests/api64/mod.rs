use super::*;
use horizon_mods::DeathStack;

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        x: 0.0,
        y: 64.0,
        z: 0.0,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.0,
    }
}

fn setup(package: &str) -> (Mods, ServerPlayer) {
    let mut mods = load(package);
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    let player = player();
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player.clone()],
        ..Default::default()
    });
    mods.drain();
    (mods, player)
}

#[test]
fn api64_craft_hook_receives_context_and_can_cancel() {
    let (mut mods, player) = setup("api64.hmod");
    assert!(mods.server_command(&player, "api64 enable"));
    mods.drain();
    assert!(mods.wants_behaviour(horizon_mods::BehaviourFamily::CraftExecuting, ""));
    let grid = [
        Some(DeathStack {
            item: "minecraft:iron_ingot".into(),
            count: 2,
            components: None,
        }),
        None,
    ];
    assert!(!mods.craft_executing(&player, "minecraft:iron_ingot", &grid));
    let output = mods.drain();
    assert!(
        output
            .iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. }
            if text == "craft minecraft:iron_ingot alice minecraft:iron_ingotx2,-")),
        "{output:?}"
    );
    assert!(mods.craft_executing(&player, "test:cancel", &grid));
    assert!(mods.is_running());
}

#[test]
fn api64_craft_trap_and_fuel_overrun_allow_and_stop_only_that_mod() {
    for recipe in ["test:trap", "test:spin"] {
        let (mut mods, player) = setup("api64.hmod");
        assert!(mods.server_command(&player, "api64 enable"));
        mods.drain();
        assert!(!mods.craft_executing(&player, recipe, &[]));
        assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
        assert_eq!(
            mods.drain()
                .iter()
                .filter(|o| matches!(o, Output::Stopped { .. }))
                .count(),
            1
        );
        assert!(!mods.craft_executing(&player, recipe, &[]));
        assert!(mods.drain().is_empty());
    }
}

#[test]
fn api64_old_mod_without_export_keeps_crafting() {
    let (mut mods, player) = setup("api50.hmod");
    assert!(!mods.wants_behaviour(horizon_mods::BehaviourFamily::CraftExecuting, ""));
    assert!(!mods.craft_executing(&player, "test:cancel", &[]));
    assert!(mods.is_running());
    assert!(mods.drain().is_empty());
}
