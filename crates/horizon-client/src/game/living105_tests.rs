use crate::game::{
    execution_role::ExecutionRole, server_mods::engine_test_support::server_game_with,
};
use horizon_client::{
    chunk::Chunk,
    items::ItemStack,
    mobs::{Damage, Mob, Who},
    motion::PlayerMotion,
    server_damage,
};
use horizon_core::geometry::Vec3;
use horizon_mods::{Output, Package, manifest::componentize};
use std::{fs, sync::Arc};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn living105_engine_call_sites_apply_mod_decisions() {
    let fixture = "fixtures/ports/server-living-extra";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("living105-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.options.dedicated = Some(Vec::new());
    let _tick = server_damage::tick_scope(true);
    let pos = Vec3::new(0.5, 64., 0.5);
    let mut player = PlayerMotion::new(game.motion, pos).unwrap();
    player.entity_id = 7;
    player.client_side = false;
    game.player = Some(player);
    game.previous_position = pos;
    game.creative = false;
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    game.update_chunk_tickets();
    let held = |game: &mut super::Game, item: &str| {
        game.using = None;
        game.inventory[game.selected] = Some(ItemStack::new(item, 1));
    };

    // Use start, tick and stop.
    held(&mut game, "minecraft:shield");
    assert!(!game.start_using_item());
    assert!(game.using.is_none());
    held(&mut game, "minecraft:golden_apple");
    assert!(game.start_using_item());
    assert_eq!(game.use_duration, 40);
    let apple = ItemStack::new("minecraft:golden_apple", 1);
    assert!(game.use_item_ticked(&apple, 10));
    assert_eq!(game.use_duration, 13);
    assert!(!game.use_item_stopped(&ItemStack::new("minecraft:bow", 1), 5));
    game.using = None;

    // Projectiles, for the player and a pillager.
    game.inventory[9] = Some(ItemStack::new("minecraft:arrow", 3));
    let ammo = game
        .get_projectile(&ItemStack::new("minecraft:bow", 1))
        .unwrap();
    assert_eq!(&*ammo.stack.item, "minecraft:spectral_arrow");
    assert!(ammo.slot.is_none(), "a replaced stack is not taken");
    let mob = |game: &super::Game, id: u32, kind: &str| {
        let kind = game.res.mob_types().get(kind).unwrap().clone();
        Mob::new(id, kind, Vec3::new(0.5, 64., 2.5), 0.)
    };
    let mut pillager = mob(&game, 20, "minecraft:pillager");
    pillager
        .extra
        .set_main_hand_stack(Some(ItemStack::new("minecraft:crossbow", 1)));
    game.mobs.push(pillager);
    let crossbow = ItemStack::new("minecraft:crossbow", 1);
    assert!(game.mob_crossbow_ammo(20, &crossbow));
    let loaded = game.mobs[0].extra.main_hand_stack().unwrap();
    assert!(
        format!("{loaded:?}").contains("spectral_arrow"),
        "{loaded:?}"
    );
    game.mobs.clear();

    // The effect veto, for the player and through a mob's damage scope.
    assert!(
        !game.add_player_effect(horizon_client::effects::EffectInstance::new(
            "poison", 100, 0
        ))
    );
    assert!(game.potions.effects.get("poison").is_none());
    assert!(
        game.add_player_effect(horizon_client::effects::EffectInstance::new(
            "speed", 100, 0
        ))
    );
    // A refused re-application leaves the effect and its hearts alone.
    let absorption = |a| horizon_client::effects::EffectInstance::new("absorption", 100, a);
    assert!(game.add_player_effect(absorption(0)));
    let hearts = |game: &super::Game| game.player.as_ref().unwrap().health.absorption();
    let _ = game.player.as_mut().unwrap().set_health(0., true);
    assert!(!game.add_player_effect(absorption(1)));
    assert_eq!(hearts(&game), 0.);
    assert_eq!(game.potions.effects.amplifier("absorption"), Some(0));
    let mut zombie = mob(&game, 17, "minecraft:zombie");
    crate::game::server_world_events::damage_call(
        &mut game.mods,
        game.dim.id(),
        game.ticks,
        || {
            zombie.add_effect("minecraft:poison", 100, 0);
            zombie.add_effect("minecraft:speed", 100, 0);
        },
    );
    assert!(!zombie.has_effect("minecraft:poison"));
    assert!(zombie.has_effect("minecraft:speed"));

    // The death veto, then a kill that is not a melee blow.
    let mut cow = mob(&game, 18, "minecraft:cow");
    cow.health = 0.;
    game.mobs.push(cow.clone());
    game.mob_died(&cow);
    assert_eq!(game.mobs[0].health, 1.);
    game.mobs.clear();
    game.mobs.push(zombie.clone());
    let mut pig = mob(&game, 19, "minecraft:pig");
    let mut blow = Damage::fall();
    blow.attacker = Some(Who::Mob(17));
    assert!(pig.damage(1000., blow));
    game.mob_died(&pig);

    // A mob's jump, from the ticking of the level.
    game.mobs.clear();
    let stone = game
        .pack
        .assets
        .registry
        .default_state("minecraft:stone")
        .unwrap();
    for x in 0..16 {
        for z in 0..16 {
            game.world.set(x, 63, z, stone).unwrap();
        }
    }
    let slime = mob(&game, 21, "minecraft:slime");
    game.mobs.push(slime);
    let mut lines = Vec::new();
    for _ in 0..400 {
        game.ticks += 1;
        game.tick_creatures().unwrap();
        lines.extend(game.mods.mods.drain().into_iter().filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            Output::Stopped { .. } => panic!("fixture stopped"),
            _ => None,
        }));
        if lines.iter().any(|l| l.contains("Jump(")) {
            break;
        }
    }
    for event in [
        "UseStart",
        "UseTick",
        "UseStop",
        "GetProjectile",
        "EffectApplicable",
        "Death",
        "KilledOther",
        "Jump",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(event)),
            "{event} in {lines:?}"
        );
    }
}
