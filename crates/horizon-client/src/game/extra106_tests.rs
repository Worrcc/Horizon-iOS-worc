use crate::game::{
    Dim, execution_role::ExecutionRole, explosion::BlockInteraction,
    server_mods::engine_test_support::server_game_with,
};
use horizon_client::{
    brewing::BrewingStand,
    chunk::Chunk,
    containers::BlockEntity,
    items::ItemStack,
    mobs::spawn_selection::{self, Category},
    server_damage,
};
use horizon_mods::{Output, Package, manifest::componentize};
use std::{fs, sync::Arc};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn extra106_engine_call_sites_apply_mod_decisions() {
    let fixture = "fixtures/ports/server-world-extra";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("world-extra-server-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.options.dedicated = Some(Vec::new());
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let registry = game.pack.assets.registry;
    let id = |name: &str| registry.default_state(name).unwrap();
    let set = |game: &mut super::Game<'_>, pos: [i32; 3], state| {
        game.level_set_with_flags(pos, state, 3).unwrap();
    };
    let at = |game: &super::Game<'_>, [x, y, z]: [i32; 3]| game.world.block(x, y, z);

    // Level load and unload.
    game.native_level_opened(Dim::Overworld);
    game.native_levels_closing();

    // Explosion start: radius 4 is vetoed before any effect, also while a
    // damage scope holds the runtime; radius 2 goes off.
    let stone = [8, 64, 8];
    set(&mut game, stone, id("minecraft:stone"));
    let center = [9.5, 64.5, 8.5];
    game.server_explode(center, 4.0, BlockInteraction::Destroy, false)
        .unwrap();
    assert_eq!(at(&game, stone), id("minecraft:stone"));
    {
        let _tick = server_damage::tick_scope(true);
        let scope = server_damage::enter(
            std::mem::take(&mut game.mods.mods),
            "minecraft:overworld".into(),
            None,
        );
        game.server_explode(center, 4.0, BlockInteraction::Destroy, false)
            .unwrap();
        game.mods.mods = scope.finish();
    }
    assert_eq!(at(&game, stone), id("minecraft:stone"));
    game.wind_burst(center, 4.0, 1.0, false, true).unwrap();
    game.server_explode(center, 2.0, BlockInteraction::Destroy, false)
        .unwrap();
    assert_eq!(at(&game, stone), id("minecraft:air"));

    // Fluid places block: lava source beside water is replaced with glass;
    // flowing lava's cobblestone is refused.
    set(&mut game, [2, 70, 2], id("minecraft:water"));
    set(&mut game, [1, 70, 2], id("minecraft:lava"));
    assert_eq!(at(&game, [1, 70, 2]), id("minecraft:glass"));
    let mut flowing = registry.state(id("minecraft:lava")).unwrap().clone();
    flowing.properties.insert("level".into(), "2".into());
    let flowing = registry.resolve(&flowing).unwrap();
    set(&mut game, [2, 70, 6], id("minecraft:water"));
    set(&mut game, [1, 70, 6], flowing);
    assert_eq!(at(&game, [1, 70, 6]), flowing);

    // Portal spawn: a frame lights below y 100 and is refused at it.
    for (base, lit) in [(63, true), (99, false)] {
        for x in 3..=6 {
            for y in base..=base + 4 {
                if x == 3 || x == 6 || y == base || y == base + 4 {
                    set(&mut game, [x, y, 12], id("minecraft:obsidian"));
                }
            }
        }
        set(&mut game, [4, base + 1, 12], id("minecraft:fire"));
        let name = &registry.state(at(&game, [4, base + 1, 12])).unwrap().name;
        assert_eq!(name.to_string() == "minecraft:nether_portal", lit, "{name}");
    }

    // A fire lit while a damage scope holds the runtime is still vetoed.
    set(&mut game, [4, 100, 12], id("minecraft:air"));
    {
        let _tick = server_damage::tick_scope(true);
        let scope = server_damage::enter(
            std::mem::take(&mut game.mods.mods),
            "minecraft:overworld".into(),
            None,
        );
        set(&mut game, [4, 100, 12], id("minecraft:fire"));
        game.mods.mods = scope.finish();
    }
    let lit = registry.state(at(&game, [4, 100, 12])).unwrap();
    assert_eq!(lit.name.to_string(), "minecraft:fire");

    // Potential spawns: the lookup natural spawning makes, under its scope.
    {
        let _tick = server_damage::tick_scope(true);
        let scope = game.begin_spawn_scope();
        assert!(scope.is_some());
        {
            let level = game.natural_level();
            let monsters = spawn_selection::mobs_at(&level, Category::Monster, 1, 64, 1);
            assert_eq!(monsters.len(), 1);
            assert_eq!(monsters[0].entity, "minecraft:pig");
            assert!(spawn_selection::mobs_at(&level, Category::Creature, 1, 64, 1).is_empty());
        }
        game.end_player_damage(scope);
    }

    // Potion brew pre: gunpowder is held back, dragon breath converts.
    let stand = [12, 64, 12];
    for (bottle, ingredient, result) in [
        (
            "minecraft:potion",
            "minecraft:gunpowder",
            "minecraft:potion",
        ),
        (
            "minecraft:splash_potion",
            "minecraft:dragon_breath",
            "minecraft:lingering_potion",
        ),
    ] {
        set(&mut game, stand, id("minecraft:brewing_stand"));
        let mut brewing = BrewingStand::new();
        brewing.items[0] = Some(ItemStack::new(bottle, 1).with_potion("minecraft:water"));
        brewing.items[3] = Some(ItemStack::new(ingredient, 1));
        brewing.ingredient = Some(ingredient.into());
        brewing.brew_time = 1;
        let pos = (stand[0], stand[1], stand[2]);
        game.world
            .block_entities
            .insert(pos, BlockEntity::Brewing(Box::new(brewing)));
        game.tick_brewing_stand(pos).unwrap();
        let Some(BlockEntity::Brewing(b)) = game.world.block_entities.get(&pos) else {
            panic!("no brewing stand");
        };
        assert_eq!(&*b.items[0].as_ref().unwrap().item, result);
        assert_eq!(b.items[3].is_some(), result == bottle);
        assert_eq!(b.brew_time, 0);
    }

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
    let count = |event: &str| lines.iter().filter(|l| l.contains(event)).count();
    assert_eq!(count("LevelLoad"), 1, "{lines:?}");
    assert_eq!(count("LevelUnload"), 1, "{lines:?}");
    // Twice from the explosion, once inside the scope, once from the wind burst.
    assert_eq!(count("ExplosionStart"), 4, "{lines:?}");
    for event in [
        "FluidPlaceBlock",
        "PortalSpawn",
        "PotentialSpawns",
        "PotionBrewPre",
    ] {
        assert!(count(event) >= 2, "{event} in {lines:?}");
    }
}
