//! API 122 through a guest's ticks: what a mod's calls do in the game.
use crate::game::{
    Game, execution_role::ExecutionRole, lan::LanHost,
    server_mods::engine_test_support::server_game_with,
};
use horizon_client::{chunk::Chunk, items::ItemStack, mobs::Mob};
use horizon_core::geometry::Vec3;
use horizon_mods::{Output, Package, manifest::componentize};
use std::{fs, sync::OnceLock};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

/// The fixture running on a server with one guest, Alex, on a stone floor.
fn server(test: &str) -> (Game<'static>, LanHost) {
    static WASM: OnceLock<Vec<u8>> = OnceLock::new();
    let fixture = "fixtures/ports/server-entity-control";
    let wasm = WASM.get_or_init(|| componentize(&test_support::build_wasm(fixture, None)).unwrap());
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    // Its own folder: the mod's saved extra slots go beside the package.
    let dir = std::env::temp_dir().join(format!("control-{test}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fixture.hmod");
    fs::write(&path, Package::write(&manifest, wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_dir_all(dir).unwrap();
    game.mods.entities = game.mods.mods.wants_entities();
    game.options.dedicated = Some(Vec::new());
    let mut host = LanHost::engine_test_host(true);
    // The receiver is not read; a closed one only drops what is sent.
    drop(host.connect_engine_test_guest(1, "Alex", 2));
    for x in -2..=2 {
        for z in -2..=2 {
            game.streaming
                .insert_remote(&mut game.world, Chunk::empty(x, z));
        }
    }
    let stone = (game.pack.assets.registry)
        .default_state("minecraft:stone")
        .unwrap();
    for x in -8..8 {
        for z in -8..8 {
            game.world.set(x, 63, z, stone).unwrap();
        }
    }
    let g = &mut host.hub.guests[0];
    (g.position, g.loaded, g.load_timeout) = ([0.5, 64.0, 0.5], true, 0);
    run(&mut game, &mut host, 1);
    (game, host)
}

fn run(game: &mut Game<'_>, host: &mut LanHost, ticks: u64) {
    let _tick = horizon_client::server_damage::tick_scope(true);
    for _ in 0..ticks {
        host.hub.ticks += 1;
        game.ticks += 1;
        game.tick_guests(host);
    }
}

/// `/ec <line>` typed by Alex, carried out; its reply.
fn call(game: &mut Game<'_>, host: &mut LanHost, line: &str) -> Result<String, String> {
    let players = game.server_players(Some(host));
    let alex = players[0].clone();
    let snapshot = game.server_snapshot(players, Some(host));
    game.mods.mods.set_snapshot(snapshot);
    game.lend_mod_inventories(Some(host));
    assert!(game.mods.mods.server_command(&alex, &format!("ec {line}")));
    game.return_mod_inventories(Some(host));
    let mut reply = Err("no reply".to_owned());
    for output in game.mods.mods.drain() {
        match output {
            Output::Reply { text, error, .. } => reply = if error { Err(text) } else { Ok(text) },
            output => game.route_server_output(Some(host), output),
        }
    }
    reply
}

fn mob(game: &mut Game<'_>, id: u32, kind: &str) {
    let kind = game.res.mob_types().get(kind).unwrap().clone();
    game.mobs
        .push(Mob::new(id, kind, Vec3::new(2.5, 64., 0.5), 0.));
}

fn alex<T>(game: &mut Game<'_>, host: &mut LanHost, f: impl FnOnce(&mut Game<'_>) -> T) -> T {
    game.as_guest(host, 1, |g| f(g)).unwrap()
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_player_hurts_burns_and_strikes_any_mob() {
    let (mut game, mut host) = server("hurt");
    let (g, h) = (&mut game, &mut host);
    mob(g, 900, "minecraft:zombie");
    mob(g, 901, "minecraft:blaze");
    assert_eq!(call(g, h, "hurt 900 6 minecraft:thorns"), Ok("ok".into()));
    assert!(g.mobs[0].health < 20.0 && g.mobs[0].health >= 14.0);
    // Alex gets the kill credit and the mob's anger.
    assert_eq!(g.last_hurt_by_player.get(&900), Some(&Some(1)));
    assert_eq!(h.mob_players.get(&900), Some(&1));
    assert_eq!(g.mobs[0].ai.last_hurt_by_player, 100);
    let health = g.mobs[0].health;
    g.mobs[0].invulnerable = 0;
    call(g, h, "hurt 900 6 fixture:unknown").unwrap();
    assert_eq!(g.mobs[0].health, health, "an unknown type does nothing");
    assert!(call(g, h, "hurt 77 6 minecraft:thorns").is_err());
    assert!(call(g, h, "hurt 900 NaN minecraft:thorns").is_err());

    call(g, h, "ignite 900 80").unwrap();
    call(g, h, "ignite 900 20").unwrap();
    call(g, h, "ignite 901 80").unwrap();
    assert_eq!((g.mobs[0].fire_ticks, g.mobs[1].fire_ticks), (80, 0));
    assert!(call(g, h, "ignite 900 601").is_err());

    call(g, h, "bolt 2.5 64 0.5").unwrap();
    assert_eq!(g.bolts.len(), 1);
    assert_eq!(g.bolts[0].cause, Some(Some(1)));
    assert!(call(g, h, "bolt 2.5 64 90").is_err());
    assert!(call(g, h, "bolt NaN 64 0").is_err());
    // 40 blocks away nothing is loaded.
    call(g, h, "bolt 60 64 0").unwrap();
    assert_eq!(g.bolts.len(), 1);
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn player_modifiers_last_until_removed_or_the_mod_stops() {
    let (mut game, mut host) = server("modifiers");
    let (g, h) = (&mut game, &mut host);
    let speed = |g: &mut Game<'_>, h: &mut LanHost| {
        alex(g, h, |g| {
            let p = g.player.as_mut().unwrap();
            p.attribute("minecraft:movement_speed").unwrap()
        })
    };
    let normal = speed(g, h);
    call(g, h, "modify movement_speed boots 0.5").unwrap();
    run(g, h, 1);
    assert!((speed(g, h) - normal * 1.5).abs() < 1e-9);
    run(g, h, 5);
    assert!(
        (speed(g, h) - normal * 1.5).abs() < 1e-9,
        "it does not stack"
    );
    call(g, h, "modify minecraft:movement_speed boots 1").unwrap();
    run(g, h, 1);
    assert!((speed(g, h) - normal * 2.0).abs() < 1e-9, "replaced");
    call(g, h, "restore movement_speed boots").unwrap();
    run(g, h, 1);
    assert_eq!(speed(g, h), normal);
    assert!(call(g, h, "modify no_such boots 1").is_err());
    assert!(call(g, h, "modify movement_speed Bad 1").is_err());
    assert!(call(g, h, "modify movement_speed boots inf").is_err());

    call(g, h, "modify movement_speed boots 1").unwrap();
    run(g, h, 1);
    assert!(speed(g, h) > normal);
    let _ = call(g, h, "trap");
    run(g, h, 1);
    assert_eq!(speed(g, h), normal, "a stopped mod's go with it");
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn enchantment_bonuses_reach_blocks_mobs_and_fishing() {
    let (mut game, mut host) = server("enchant");
    let (g, h) = (&mut game, &mut host);
    let ore = (g.pack.assets.registry)
        .default_state("minecraft:diamond_ore")
        .unwrap();
    let diamonds = |g: &mut Game<'_>, h: &mut LanHost| {
        alex(g, h, |g| {
            (0..200)
                .flat_map(|_| g.block_loot_at([1, 64, 1], ore, None, None))
                .map(|s| s.count)
                .sum::<u32>()
        })
    };
    assert_eq!(diamonds(g, h), 200);
    call(g, h, "enchant fortune 3").unwrap();
    assert!(diamonds(g, h) > 300, "Fortune 3 gives 2.2 on average");
    call(g, h, "enchant fortune 0").unwrap();
    assert_eq!(diamonds(g, h), 200);

    let resources = g.options.resources.clone();
    let loot = horizon_client::structure_blocks::loot_data(&resources, &g.pack_files()).unwrap();
    let looting = |g: &mut Game<'_>, h: &mut LanHost| {
        let killer = alex(g, h, |g| g.killer_loot_entity(None));
        loot.enchantment_level("minecraft:looting", &killer)
    };
    assert_eq!(looting(g, h), 0);
    call(g, h, "enchant minecraft:looting 2").unwrap();
    assert_eq!(looting(g, h), 2);

    let cast = |g: &mut Game<'_>, h: &mut LanHost| {
        alex(g, h, |g| {
            let rod = ItemStack::new("minecraft:fishing_rod", 1);
            g.inventory[g.selected] = Some(rod.clone());
            g.hook = None;
            g.use_fishing_rod(&rod);
            let hook = g.hook.take().unwrap();
            (hook.luck, hook.lure)
        })
    };
    assert_eq!(cast(g, h), (0, 0));
    call(g, h, "enchant lure 9").unwrap();
    call(g, h, "enchant luck_of_the_sea 1").unwrap();
    assert_eq!(cast(g, h), (1, 500), "no more than Lure 5");
    assert!(call(g, h, "enchant sharpness 1").is_err());
    assert!(call(g, h, "enchant lure 11").is_err());
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn an_invulnerability_bonus_lengthens_each_fresh_hit() {
    let (mut game, mut host) = server("shield");
    let (g, h) = (&mut game, &mut host);
    let hit = |g: &mut Game<'_>, h: &mut LanHost| {
        alex(g, h, |g| {
            let before = g.player.as_ref().unwrap().health.health();
            g.hurt_player_by("minecraft:generic", 2.0);
            before - g.player.as_ref().unwrap().health.health()
        })
    };
    assert_eq!(hit(g, h), 2.0);
    run(g, h, 12);
    assert_eq!(hit(g, h), 2.0, "vanilla protects 10 ticks");
    run(g, h, 25);
    call(g, h, "shield 20").unwrap();
    run(g, h, 1);
    assert_eq!(hit(g, h), 2.0);
    run(g, h, 25);
    assert_eq!(hit(g, h), 0.0);
    // The refused hit did not lengthen it.
    run(g, h, 6);
    assert_eq!(hit(g, h), 2.0);
    assert!(call(g, h, "shield 201").is_err());
    // Past the budget calls fail, and the mod keeps running.
    g.ticks += 1;
    assert_eq!(call(g, h, "flood"), Ok("1024".into()));
    g.ticks += 1;
    assert_eq!(call(g, h, "shield 0"), Ok("ok".into()));
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn dropped_items_are_listed_and_pushed() {
    let (mut game, mut host) = server("items");
    let (g, h) = (&mut game, &mut host);
    g.dropped.clear();
    g.spawn_item(
        ItemStack::new("minecraft:apple", 3),
        [3.5, 64.0, 0.5],
        [0.0; 3],
        10,
    );
    let id = g.dropped[0].id;
    let listed = call(g, h, "items 5").unwrap();
    assert!(listed.contains(&format!("id: {id}")), "{listed}");
    assert!(listed.contains("minecraft:apple") && listed.contains("count: 3"));
    assert_eq!(call(g, h, "items 2"), Ok("[]".into()));
    assert_eq!(call(g, h, "items NaN"), Ok("[]".into()));
    call(g, h, &format!("push {id} -0.5 0.25 0")).unwrap();
    let v = g.dropped[0].velocity;
    assert_eq!((v.x, v.y, v.z), (-0.5, 0.25, 0.0));
    assert!(g.dropped[0].needs_sync);
    assert!(call(g, h, &format!("push {id} 5 0 0")).is_err());
    assert!(call(g, h, "push 99999 0 0 0").is_err());
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn mods_read_what_a_player_does_and_eats() {
    let (mut game, mut host) = server("state");
    let (g, h) = (&mut game, &mut host);
    let calm = call(g, h, "state").unwrap();
    assert!(calm.contains("air: 300") && calm.contains("sprinting: false"));
    assert!(calm.contains("using-item: false"), "{calm}");
    alex(g, h, |g| {
        g.player.as_mut().unwrap().health.food.food = 10;
        g.inventory[g.selected] = Some(ItemStack::new("minecraft:golden_apple", 1));
        assert!(g.start_using_item());
    });
    run(g, h, 2);
    let eating = call(g, h, "state").unwrap();
    assert!(eating.contains("using-item: true"), "{eating}");
    run(g, h, 40);
    assert_eq!(h.hub.guests[0].food, 14);
    assert_eq!(
        call(g, h, "foods"),
        Ok("[]".into()),
        "not before the tick ends"
    );
    game.lan = Some(host);
    game.tick_server_mods();
    let mut host = game.lan.take().unwrap();
    let foods = call(&mut game, &mut host, "foods").unwrap();
    assert!(
        foods.contains("minecraft:golden_apple") && foods.contains("nutrition: 4"),
        "{foods}"
    );
    assert_eq!(foods.matches("FoodEaten").count(), 1);
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_worn_charm_is_used_up_in_place_of_a_death() {
    let (mut game, mut host) = server("charm");
    let (g, h) = (&mut game, &mut host);
    alex(g, h, |g| {
        g.inventory[g.selected] = Some(ItemStack::new("minecraft:totem_of_undying", 1));
    });
    assert_eq!(
        call(g, h, "equip minecraft:totem_of_undying"),
        Ok("minecraft:totem_of_undying".into())
    );
    assert!(alex(g, h, |g| g.held().is_none()));
    let kill = |g: &mut Game<'_>, h: &mut LanHost| {
        alex(g, h, |g| g.hurt_player_by("minecraft:generic", 1000.0));
        run(g, h, 1);
    };
    kill(g, h);
    assert_eq!((h.hub.guests[0].health, h.hub.guests[0].dead), (1.0, false));
    run(g, h, 30);
    assert!(!h.hub.guests[0].dead);
    kill(g, h);
    assert!(h.hub.guests[0].dead, "the charm is gone");
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn worn_items_give_their_attributes_on_the_server() {
    let (mut game, mut host) = server("worn");
    let (g, h) = (&mut game, &mut host);
    let damage = |g: &mut Game<'_>, h: &mut LanHost| {
        alex(g, h, |g| {
            let p = g.player.as_mut().unwrap();
            p.attribute("minecraft:attack_damage").unwrap()
        })
    };
    let wear = |g: &mut Game<'_>, h: &mut LanHost, stack: ItemStack| {
        alex(g, h, |g| {
            // Not the held slot: a held sword has its own effect.
            g.inventory[20] = Some(stack.clone());
        });
        call(g, h, &format!("equip {}", stack.item)).unwrap();
        run(g, h, 1);
    };
    assert_eq!(damage(g, h), 1.0);
    // The item's own modifiers, with no component patch.
    wear(g, h, ItemStack::new("minecraft:diamond_sword", 1));
    assert_eq!(damage(g, h), 7.0);
    run(g, h, 5);
    assert_eq!(damage(g, h), 7.0, "it does not stack");
    call(g, h, "unequip").unwrap();
    alex(g, h, |g| g.inventory.iter_mut().for_each(|s| *s = None));
    run(g, h, 1);
    assert_eq!(damage(g, h), 1.0);
    // A component patch replaces them.
    let mut patched = ItemStack::new("minecraft:diamond_sword", 1);
    use horizon_world::nbt::Tag;
    let modifier = Tag::compound([
        ("type", Tag::String("minecraft:attack_damage".into())),
        ("id", Tag::String("fixture:glove".into())),
        ("amount", Tag::Double(4.0f64.to_bits())),
        ("operation", Tag::String("add_value".into())),
    ]);
    patched.data_mut().set_other(
        "minecraft:attribute_modifiers",
        Some(Tag::List(vec![modifier])),
    );
    wear(g, h, patched);
    assert_eq!(damage(g, h), 5.0);
}
