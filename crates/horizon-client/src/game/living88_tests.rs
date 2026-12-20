use crate::game::{
    InteractTarget, execution_role::ExecutionRole, mace::Spared,
    server_mods::engine_test_support::server_game_with,
};
use horizon_client::{
    chunk::Chunk,
    items::ItemStack,
    mobs::{
        Mob, Who,
        goals::{Cx, Goal, HurtByTarget},
        monster_brain,
    },
    motion::PlayerMotion,
    server_damage,
};
use horizon_core::{geometry::Vec3, random::LegacyRandom};
use horizon_mods::{Output, Package, manifest::componentize};
use std::{fs, sync::Arc};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn living88_server_combat_and_target_transitions() {
    let fixture = "fixtures/ports/living88";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("living-server-{}.hmod", std::process::id()));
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
    game.yaw = 0.;
    game.pitch = 0.;
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    game.update_chunk_tickets();

    game.inventory[game.selected] = Some(ItemStack::new("minecraft:shield", 1));
    assert!(game.start_using_item());
    game.using.as_mut().unwrap().1 = 10;
    let health = &game.motion.health;
    let source = health.damage.id("minecraft:mob_attack").unwrap();
    for (attacker, blocked) in [(87, 4.), (88, 0.)] {
        let shield = game
            .player_blocking(Some([0.5, 64., 3.]), "minecraft:mob_attack", false)
            .unwrap();
        let scope = game.begin_player_damage();
        let outcome = game
            .player
            .as_mut()
            .unwrap()
            .hurt_caused_by(
                health,
                Default::default(),
                source,
                4.,
                Some(shield),
                true,
                attacker,
            )
            .unwrap();
        game.end_player_damage(scope);
        assert_eq!(outcome.blocked, blocked);
    }
    game.using = None;
    game.inventory[game.selected] = Some(ItemStack::new("minecraft:bow", 1));
    game.inventory[9] = Some(ItemStack::new("minecraft:arrow", 2));
    assert!(game.start_using_item());
    assert!(!game.start_using_item());
    game.using = None;
    game.release_bow(&ItemStack::new("minecraft:bow", 1), 20);
    let arrow = game.creatures.projectiles[0].id;
    // Remove random bow spread so both block impacts are reproducible.
    game.creatures.projectiles[0].velocity = Vec3::new(0., 0., 3.);
    let stone = game
        .pack
        .assets
        .registry
        .default_state("minecraft:stone")
        .unwrap();
    game.world.set(0, 65, 2, stone).unwrap();
    game.tick_projectiles().unwrap();
    assert!(game.creatures.projectiles[0].position.z > 3.);
    game.world.set(0, 65, 5, stone).unwrap();
    game.tick_projectiles().unwrap();
    assert!(game.creatures.projectiles[0].stuck);

    game.inventory[game.selected] = None;
    game.attack_ticks = 100;
    let player = game.player.as_mut().unwrap();
    player.ground.on_ground = false;
    player.fall_distance = 1.;
    let (normal, _, crit, _) = game.melee_damage("minecraft:cancel", Some(17));
    assert!(!crit);
    let (boosted, _, crit, _) = game.melee_damage("minecraft:zombie", Some(17));
    assert!(crit);
    assert_eq!(boosted, normal * 1.5);
    let wolf = game.res.mob_types().get("minecraft:wolf").unwrap().clone();
    game.mobs.push(Mob::new(17, wolf.clone(), pos, 0.));
    game.mobs
        .push(Mob::new(18, wolf, Vec3::new(1., 64., 1.), 0.));
    game.mobs[0].extra.off_hand = Some("minecraft:stick".into());
    game.native_mobs_equipment();
    game.native_mobs_equipment();
    game.mobs[0].extra.off_hand = None;
    game.native_mobs_equipment();
    let area = game.mobs[0].bounds();
    let hp = game.mobs[1].health;
    Arc::make_mut(&mut game.mobs[0].kind).id = "minecraft:cancel".into();
    game.sweep_attack([0.; 3], None, Some((area, Spared::Mob(17))), 1.);
    assert_eq!(game.mobs[1].health, hp);
    assert!(!game.change_mob_target(0, Some(Who::Mob(18)), None));
    assert_eq!(game.mobs[0].ai.target, None);
    Arc::make_mut(&mut game.mobs[0].kind).id = "minecraft:wolf".into();
    game.sweep_attack([0.; 3], None, Some((area, Spared::Mob(17))), 1.);
    assert!(game.mobs[1].health < hp);
    assert!(game.change_mob_target(0, Some(Who::Mob(18)), None));
    game.mobs[0].extra.tame = true;
    game.mobs[0].extra.owner = Some(game.acting_player_uuid());
    assert!(
        game.interact_mob(Some(InteractTarget {
            id: 17,
            location: [0.; 3]
        }))
        .unwrap()
    );
    assert_eq!(game.mobs[0].ai.target, None);

    let bear = game
        .res
        .mob_types()
        .get("minecraft:polar_bear")
        .unwrap()
        .clone();
    let mut cub = Mob::new(19, bear, pos, 0.);
    cub.extra.age = -1;
    cub.ai.last_hurt_by = Some(Who::Mob(18));
    let scope = game.begin_player_damage();
    // This one goal acquires and clears the attacker in the same start call.
    HurtByTarget::new().polar_bear().start(
        &mut cub,
        &mut Cx {
            w: &game.mob_world_base(&[]),
            lr: &mut LegacyRandom::new(1),
            events: &mut Vec::new(),
        },
    );
    assert_eq!(cub.ai.target, None);
    let breeze = game
        .res
        .mob_types()
        .get("minecraft:breeze")
        .unwrap()
        .clone();
    let mut mob = Mob::new(20, breeze, pos, 0.);
    monster_brain::set_attack_target(&mut mob, Some(Who::Mob(18)));
    Arc::make_mut(&mut mob.kind).id = "minecraft:cancel".into();
    monster_brain::set_attack_target(&mut mob, None);
    assert_eq!(mob.ai.target, Some(Who::Mob(18)));
    assert_eq!(monster_brain::attack_target(&mob), mob.ai.target);
    game.end_player_damage(scope);
    game.mobs[0].ai.target = Some(Who::Player);
    game.mobs[0].extra.angry_at = Some(Who::Player);
    Arc::make_mut(&mut game.mobs[0].kind).id = "minecraft:cancel".into();
    game.tell_neutral_mobs_player_died([0., 64., 0.], None, 7, &Default::default());
    assert_eq!(game.mobs[0].ai.target, Some(Who::Player));

    let uuid = game.player_uuid_string();
    let messages: Vec<_> = game
        .mods
        .mods
        .drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            Output::Stopped { .. } => panic!("living fixture stopped"),
            _ => None,
        })
        .collect();
    for expected in [
        format!("arrow-nocked {uuid} minecraft:bow"),
        format!("arrow-loosed {uuid} minecraft:bow 1"),
        format!("projectile-impact minecraft:overworld {arrow} minecraft:arrow -1 0,65,2"),
        format!("projectile-impact minecraft:overworld {arrow} minecraft:arrow -1 0,65,5"),
        "shield-block minecraft:overworld 7 minecraft:player 88 4".into(),
        "critical-hit minecraft:overworld 7 17 minecraft:cancel".into(),
        "sweep-attack minecraft:overworld 7 17 minecraft:cancel".into(),
        "equipment-changed minecraft:overworld 17 minecraft:wolf offhand -->minecraft:stick".into(),
        "equipment-changed minecraft:overworld 17 minecraft:wolf offhand minecraft:stick->-".into(),
        "target-changed minecraft:overworld 17 minecraft:wolf 18 -1".into(),
        "target-changed minecraft:overworld 19 minecraft:polar_bear -1 18".into(),
        "target-changed minecraft:overworld 19 minecraft:polar_bear 18 -1".into(),
        "target-changed minecraft:overworld 17 minecraft:cancel 7 -1".into(),
    ] {
        let line = format!("living88 {expected}");
        assert_eq!(
            messages.iter().filter(|m| **m == line).count(),
            1,
            "{line} in {messages:?}"
        );
    }
}
