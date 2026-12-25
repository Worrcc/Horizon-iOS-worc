use crate::game::{
    execution_role::ExecutionRole, server_mods::engine_test_support::server_game_with,
};
use horizon_client::{
    chunk::Chunk,
    items::ItemStack,
    mobs::{Damage, DamageKind, Mob, Who},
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

    // Mobs' uses: refused, shortened, stopped by a tick and let go of.
    let mut user = mob(&game, 22, "minecraft:zombie");
    let mut held_by_mob = |item: &str, uses: &mut dyn FnMut(&mut Mob)| {
        user.extra.set_main_hand(Some(item.into()));
        crate::game::server_world_events::damage_call(
            &mut game.mods,
            game.dim.id(),
            game.ticks,
            || uses(&mut user),
        );
    };
    use horizon_client::mobs::spear_use;
    held_by_mob("minecraft:shield", &mut |m| {
        spear_use::start_using_item(m, false);
        assert!(!spear_use::is_using_item(m));
    });
    held_by_mob("minecraft:golden_apple", &mut |m| {
        spear_use::start_using_item(m, false);
        assert_eq!(m.extra.use_left, Some(40));
        spear_use::stop_using_item(m);
    });
    held_by_mob("minecraft:bow", &mut |m| {
        spear_use::start_using_item(m, false);
        assert_eq!(m.extra.use_left, Some(72_000));
        assert!(!spear_use::release_using_item(m), "the release is skipped");
        assert!(!spear_use::is_using_item(m));
    });

    // The dragon: a vetoed killing blow leaves it flying on 1 health, the
    // next one kills it.
    let part = crate::game::dragon::SPECIAL;
    game.spawn_remote_dragon(500, [0.5, 90., 0.5], 0.);
    // Strafing: in the air, where a killing blow starts the death flight.
    let strafing = horizon_protocol::entity_data::Value::Int(1);
    game.remote_dragon_data(500, &[(16, 0, strafing)]);
    let state = |game: &super::Game| {
        let dragon = game.dragon_status()["dragon"].clone();
        (dragon["health"].as_f64(), dragon["phase"].as_i64())
    };
    let flying = state(&game).1;
    game.hit_special(part, 1000., true, DamageKind::Explosion, None);
    assert_eq!(state(&game), (Some(1.), flying));
    let mut lines = broadcasts(&mut game);
    let dragon_lines = |lines: &[String], event: &str| {
        let of = |l: &&String| l.contains(event) && l.contains("minecraft:ender_dragon");
        lines.iter().filter(of).count()
    };
    assert_eq!(dragon_lines(&lines, "Death("), 1);
    assert_eq!(dragon_lines(&lines, "KilledOther("), 0);
    // Past the first hit's cooldown (more than it did gets through).
    game.hit_special(part, 2000., true, DamageKind::PlayerAttack, None);
    assert_ne!(state(&game).1, flying, "the death flight");
    lines.extend(broadcasts(&mut game));
    assert_eq!(dragon_lines(&lines, "Death("), 2);
    assert_eq!(dragon_lines(&lines, "KilledOther("), 1);
    game.remove_remote_dragon(500);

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
    for _ in 0..400 {
        game.ticks += 1;
        game.tick_creatures().unwrap();
        lines.extend(broadcasts(&mut game));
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

    // Mobs' own AI: a pillager loads its crossbow at a villager (start, ticks
    // and release), a wandering trader drinks (no release, as in Java), and a
    // witch's drink is no `startUsingItem`.
    game.mobs.clear();
    let mut pillager = mob(&game, 31, "minecraft:pillager");
    pillager
        .extra
        .set_main_hand_stack(Some(ItemStack::new("minecraft:crossbow", 1)));
    let mut villager = mob(&game, 32, "minecraft:villager");
    villager.position = Vec3::new(8.5, 64., 8.5);
    let mut trader = mob(&game, 33, "minecraft:wandering_trader");
    trader.position = Vec3::new(14.5, 64., 1.5);
    // By day an invisible one drinks milk.
    trader.add_effect("minecraft:invisibility", 6000, 0);
    let mut witch = mob(&game, 34, "minecraft:witch");
    witch.position = Vec3::new(1.5, 64., 14.5);
    witch.health = 1.;
    game.mobs.extend([pillager, villager, trader, witch]);
    let mut lines = Vec::new();
    let mut drank = false;
    let uses = |lines: &[String], event: &str, kind: &str| {
        let kind = format!("\"minecraft:{kind}\"");
        let of = |l: &&String| l.contains(event) && l.contains(&kind);
        lines.iter().filter(of).count()
    };
    for _ in 0..1200 {
        game.ticks += 1;
        game.tick_creatures().unwrap();
        lines.extend(broadcasts(&mut game));
        drank |= game.mobs.iter().any(|m| m.id == 34 && m.extra.flag);
        let visible = |m: &Mob| m.id == 33 && !m.has_effect("minecraft:invisibility");
        if drank && game.mobs.iter().any(visible) && uses(&lines, "UseStop(", "pillager") > 0 {
            break;
        }
    }
    for event in ["UseStart(", "UseTick(", "UseStop("] {
        assert!(uses(&lines, event, "pillager") > 0, "{event}");
        assert_eq!(uses(&lines, event, "witch"), 0, "{event}");
    }
    assert!(drank, "the witch drank");
    assert_eq!(uses(&lines, "UseStart(", "wandering_trader"), 1);
    assert_eq!(uses(&lines, "UseTick(", "wandering_trader"), 32);
    assert_eq!(uses(&lines, "UseStop(", "wandering_trader"), 0);
}

fn broadcasts(game: &mut super::Game) -> Vec<String> {
    let outputs = game.mods.mods.drain().into_iter();
    outputs
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            Output::Stopped { .. } => panic!("fixture stopped"),
            _ => None,
        })
        .collect()
}
