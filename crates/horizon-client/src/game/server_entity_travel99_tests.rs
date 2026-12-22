//! API 99 through the engine's own paths, with the real fixture mod: travel,
//! spawn, attack and tick vetoes, villager roles and item prototypes.
use super::*;
use crate::game::{
    boats::Boat, execution_role::ExecutionRole, lan::LanHost,
    server_mods::engine_test_support::server_game_with,
};
use horizon_client::{
    chunk::Chunk,
    containers::BlockEntity,
    entity_nbt,
    items::ItemStack,
    mobs::{Mob, villager, villager_roles},
    motion::PlayerMotion,
};
use horizon_mods::{GameMode, Mods, Output, Package, Runs, ServerPlayer, manifest::componentize};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
};

#[path = "../../../../fixtures/ports/server-entity-travel-attack/test_support.rs"]
mod test_support;

const ARCHER: &str = "server_entity_travel_attack_fixture:archer";
const WORN_PICK: &str = "server_entity_travel_attack_fixture:worn_pick";

fn package() -> PathBuf {
    static HMOD: OnceLock<PathBuf> = OnceLock::new();
    HMOD.get_or_init(|| {
        let fixture = "fixtures/ports/server-entity-travel-attack";
        let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
        let manifest = test_support::root().join(fixture).join("horizon-mod.toml");
        let manifest = fs::read_to_string(manifest).unwrap();
        let path = std::env::temp_dir().join(format!("eta-server-{}.hmod", std::process::id()));
        fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
        path
    })
    .clone()
}

/// A dedicated server with the fixture, a player in the loaded chunk (0, 0)
/// and a stone floor under y 64. Roles and prototypes are the process's, so
/// the tests take turns.
fn server() -> (Game<'static>, MutexGuard<'static, ()>) {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut game = server_game_with(ExecutionRole::DedicatedServer, &[package()]);
    game.options.dedicated = Some(Vec::new());
    let at = Vec3::new(0.5, 64.0, 0.5);
    let mut player = PlayerMotion::new(game.motion, at).unwrap();
    player.entity_id = 7;
    player.client_side = false;
    game.player = Some(player);
    for x in -1..=1 {
        for z in -1..=1 {
            game.world
                .chunks
                .insert((x, z), Arc::new(Chunk::empty(x, z)));
        }
    }
    game.update_chunk_tickets();
    for x in 0..16 {
        for z in 0..16 {
            put(&mut game, [x, 63, z], "minecraft:stone");
        }
    }
    game.sync_mod_loot_and_attributes();
    (game, turn)
}

fn put(game: &mut Game<'_>, [x, y, z]: [i32; 3], block: &str) {
    let state = game.pack.assets.registry.default_state(block).unwrap();
    game.world.set(x, y, z, state).unwrap();
}

/// The fixture's reply to `eta <text>`.
fn eta(game: &mut Game<'_>, text: &str) -> String {
    let player = ServerPlayer {
        id: "u1".into(),
        name: "Alice".into(),
        dimension: "minecraft:overworld".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    };
    assert!(
        game.mods
            .mods
            .server_command(&player, &format!("eta {text}"))
    );
    let replies = game.mods.mods.drain().into_iter().filter_map(|o| match o {
        Output::Reply {
            text, error: false, ..
        } => Some(text),
        _ => None,
    });
    let replies: Vec<_> = replies.collect();
    assert_eq!(replies.len(), 1, "eta {text}: {replies:?}");
    replies.into_iter().next().unwrap()
}

fn mob(game: &mut Game<'_>, id: u32, kind: &str, at: [f64; 3]) {
    let kind = game.res.mob_types().get(kind).unwrap().clone();
    let at = Vec3::new(at[0], at[1], at[2]);
    game.mobs.push(Mob::new(id, kind, at, 0.0));
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_registered_prototype_is_what_new_stacks_of_its_id_are() {
    let (mut game, _turn) = server();
    // The fixture's first prototype has a malformed patch: it makes nothing.
    let broken = "server_entity_travel_attack_fixture:ruby_pick";
    assert_eq!(&*ItemStack::new(broken, 1).item, broken);
    assert_eq!(&*ItemStack::new(WORN_PICK, 1).item, WORN_PICK);
    eta(&mut game, "register");
    game.sync_mod_loot_and_attributes();

    // Alex acts: their state is the one in place.
    game.lan_acting_uuid = Some(42);
    let uuid = crate::game::server_mods::run::uuid_string(42);
    game.apply_mod_give_data(&uuid, WORN_PICK, 1, "", None, None)
        .unwrap();
    let given: Vec<_> = game.inventory.iter().flatten().collect();
    assert_eq!(given.len(), 1);
    assert_eq!(&*given[0].item, "minecraft:diamond_pickaxe");
    assert_eq!((given[0].count, given[0].damage), (1, 7));
    assert!(
        game.apply_mod_give_data(&uuid, broken, 1, "", None, None)
            .is_err()
    );

    // Loot tables can name it too.
    let loot = horizon_world::loot::LootStack {
        item: WORN_PICK.into(),
        count: 2,
        damage: 0,
        enchantments: Vec::new(),
        potion: None,
        map: false,
        exploration: None,
        ominous_amplifier: None,
        stew_effects: Vec::new(),
        names: Vec::new(),
        components: Vec::new(),
    };
    let looted = horizon_client::structure_blocks::loot_item_with_components(&loot);
    assert_eq!(&*looted.item, "minecraft:diamond_pickaxe");
    assert_eq!((looted.count, looted.damage), (2, 7));

    // The prototype goes with its mod.
    game.mods.mods = Mods::load_for(Runs::Server, &[], |_| true, |_| false);
    game.sync_mod_loot_and_attributes();
    assert_eq!(&*ItemStack::new(WORN_PICK, 1).item, WORN_PICK);
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_villager_takes_up_a_registered_role_and_keeps_it_without_the_mod() {
    let (mut game, _turn) = server();
    put(&mut game, [4, 64, 4], "minecraft:target");
    mob(&mut game, 50, "minecraft:villager", [6.5, 64.0, 4.5]);
    let tick = |game: &mut Game<'_>, ticks: u32, until: &str| {
        for _ in 0..ticks {
            game.world.game_time += 1;
            game.tick_creature_entities().unwrap();
            if villager_roles::id(game.mobs[0].extra.variant2) == until {
                return true;
            }
        }
        false
    };
    // No role works at a target yet; its section is searched and cached.
    assert!(!tick(&mut game, 200, ARCHER));
    assert_eq!(game.mobs[0].extra.variant2, villager::NONE);
    eta(&mut game, "register");
    game.sync_mod_loot_and_attributes();
    assert!(
        tick(&mut game, 1200, ARCHER),
        "no villager became an archer"
    );

    let archer = &game.mobs[0];
    assert_eq!(archer.command_name().plain(), "Fixture Archer");
    assert_eq!(
        villager::gift_table(archer),
        "minecraft:gameplay/hero_of_the_village/unemployed_gift"
    );
    let saved = entity_nbt::mob_to_nbt(archer, [0; 4], None, None);
    let profession = |tag: &Tag| tag.get("VillagerData").unwrap().get("profession").cloned();
    assert_eq!(profession(&saved), Some(Tag::String(ARCHER.into())));

    // A save names the role, so it survives the mod being away.
    game.mods.mods = Mods::load_for(Runs::Server, &[], |_| true, |_| false);
    game.sync_mod_loot_and_attributes();
    let loaded = entity_nbt::mob_from_nbt(&saved, game.res.mob_types(), 51, None).unwrap();
    game.mobs = vec![loaded].into();
    assert!(!tick(&mut game, 200, "minecraft:none"));
    let saved = entity_nbt::mob_to_nbt(&game.mobs[0], [0; 4], None, None);
    assert_eq!(profession(&saved), Some(Tag::String(ARCHER.into())));
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn vetoes_stop_attacks_spawns_and_ticks() {
    let (mut game, _turn) = server();
    let attacked = |game: &mut Game<'_>| {
        let mut canceled = false;
        game.native_attack_entity(9, "minecraft:cow", [0.0; 3], &mut canceled);
        canceled
    };
    assert!(!attacked(&mut game));
    eta(&mut game, "veto:attack");
    assert!(attacked(&mut game));

    let spawn = |game: &mut Game<'_>| {
        let before = game.mobs.len();
        let id = game.spawn_mob_for("minecraft:cow", [8.5, 64.0, 8.5], true, true);
        assert_eq!(game.mobs.len() - before, usize::from(id.is_some()));
        id
    };
    for family in ["finalize-spawn", "mob-spawn"] {
        eta(&mut game, &format!("veto:{family}"));
        assert_eq!(spawn(&mut game), None, "{family}");
    }
    eta(&mut game, "veto:");
    assert!(spawn(&mut game).is_some());
    game.mobs.clear();

    // A mob in the air falls, unless a mod stops its tick.
    mob(&mut game, 60, "minecraft:cow", [8.5, 80.0, 8.5]);
    eta(&mut game, "veto:tick-pre");
    eta(&mut game, "log");
    for _ in 0..3 {
        game.tick_creature_entities().unwrap();
    }
    assert_eq!(game.mobs[0].position.y, 80.0);
    assert!(!eta(&mut game, "log").contains("tick-post"));
    eta(&mut game, "veto:");
    for _ in 0..3 {
        game.tick_creature_entities().unwrap();
    }
    assert!(game.mobs[0].position.y < 80.0);
    let post = "eta tick-post minecraft:overworld 60 minecraft:cow";
    assert_eq!(eta(&mut game, "log").matches(post).count(), 3);

    // With no one subscribed nothing is asked.
    eta(&mut game, "none");
    game.tick_creature_entities().unwrap();
    assert!(spawn(&mut game).is_some());
    assert_eq!(eta(&mut game, "log"), "");
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_mod_block_entity_ticks_through_the_callback() {
    let (mut game, _turn) = server();
    put(&mut game, [3, 64, 3], "minecraft:stone");
    let entity = BlockEntity::Mod(Box::new(
        horizon_client::containers::ModBlockEntityFields {
            id: "test:machine".into(),
            ..Default::default()
        }
        .into(),
    ));
    game.world.block_entities.insert((3, 64, 3), entity);
    for veto in ["", "block-entity-tick"] {
        eta(&mut game, &format!("veto:{veto}"));
        eta(&mut game, "log");
        game.tick_mod_block_entity((3, 64, 3));
        assert_eq!(
            eta(&mut game, "log"),
            "eta block-entity-tick minecraft:overworld 3 64 3 minecraft:stone"
        );
        // Taken out for the call, it is back either way.
        let kept = game.world.block_entities.get(&(3, 64, 3));
        assert!(matches!(kept, Some(BlockEntity::Mod(m)) if m.id == "test:machine"));
    }
}

const PORTAL: [i32; 3] = [8, 64, 8];

fn drop_in_portal(game: &mut Game<'_>) -> u32 {
    game.dropped.clear();
    let at = [8.5, 64.0, 8.5];
    game.spawn_item(ItemStack::new("minecraft:stick", 1), at, [0.0; 3], 10);
    let e = &mut game.dropped[0];
    if e.id == 0 {
        e.id = 900;
    }
    e.id
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn entities_are_vetoed_and_redirected_at_portals() {
    let (mut game, _turn) = server();
    game.portals.loaded = true;
    put(&mut game, PORTAL, "minecraft:end_portal");
    let entry = BlockPos::new(PORTAL[0], PORTAL[1], PORTAL[2]);
    let send = |game: &mut Game<'_>| {
        game.portals.arrivals.clear();
        let id = drop_in_portal(game);
        game.send_through_portal(id, entry);
        assert_eq!(game.dropped.len() + game.portals.arrivals.len(), 1);
        game.portals.arrivals.first().map(|a| a.plan)
    };
    eta(&mut game, "log");
    let plan = send(&mut game).unwrap();
    assert!(plan.dim == Dim::End && plan.end);
    let log = eta(&mut game, "log");
    assert!(log.starts_with("eta travel minecraft:overworld "), "{log}");
    assert!(log.ends_with(" minecraft:item minecraft:the_end"), "{log}");

    eta(&mut game, "veto:travel");
    assert!(send(&mut game).is_none());
    eta(&mut game, "veto:");

    // Into the Nether it goes as through a Nether portal: scaled by 8.
    eta(&mut game, "redirect:minecraft:the_nether");
    let plan = send(&mut game).unwrap();
    assert!(plan.dim == Dim::Nether && !plan.end);
    assert_eq!((plan.approximate.x, plan.approximate.z), (1, 1));
    // Not while the rule keeps the Nether shut.
    use horizon_client::gamerules::Value as RuleValue;
    let rule = "allow_entering_nether_using_portals";
    game.ui.rules.set(rule, RuleValue::Bool(false));
    assert!(send(&mut game).unwrap().dim == Dim::End);
    game.ui.rules.set(rule, RuleValue::Bool(true));

    // From a Nether portal to the End: its own fixed place, not a scaled one.
    put(&mut game, PORTAL, "minecraft:nether_portal");
    eta(&mut game, "redirect:minecraft:the_end");
    let plan = send(&mut game).unwrap();
    let [x, y, z] = crate::game::end::END_SPAWN;
    assert!(plan.dim == Dim::End && plan.end);
    assert_eq!(plan.approximate, BlockPos::new(x, y, z));
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn players_and_their_vehicles_are_vetoed_and_redirected_at_portals() {
    let (mut game, _turn) = server();
    game.portals.loaded = true;
    put(&mut game, PORTAL, "minecraft:end_portal");
    // Where a player who steps into the End portal, on foot or in a boat, goes.
    let step = |game: &mut Game<'_>, ride: bool| {
        let mut host = LanHost::engine_test_host(false);
        let _rx = host.connect_engine_test_guest(1, "Alex", 0);
        let at = [8.5, 64.4, 8.5];
        game.boats.clear();
        host.hub.guests[0].loaded = true;
        host.hub.guests[0].position = at;
        if ride {
            let at = Vec3::new(at[0], at[1], at[2]);
            game.boats.push(Boat::new(70, "oak".into(), at, 0.0));
            host.hub.guests[0].vehicle = Some(70);
            let entry = BlockPos::new(PORTAL[0], PORTAL[1], PORTAL[2]);
            game.portals.carrying.push((Dim::Overworld, 70, entry));
        }
        game.tick_server_travel(&mut host);
        assert!(game.dim == Dim::Overworld);
        assert_eq!(
            game.on_server_trip(1),
            host.hub.guests[0].dimension != "minecraft:overworld"
        );
        game.server_trips.clear();
        host.hub.guests[0].dimension.to_string()
    };
    use horizon_client::gamerules::Value as RuleValue;
    let rule = "allow_entering_nether_using_portals";
    for ride in [false, true] {
        eta(&mut game, "redirect:");
        assert_eq!(step(&mut game, ride), "minecraft:the_end", "ride {ride}");
        eta(&mut game, "veto:travel");
        assert_eq!(step(&mut game, ride), "minecraft:overworld", "ride {ride}");
        eta(&mut game, "veto:");
        eta(&mut game, "redirect:minecraft:the_nether");
        assert_eq!(step(&mut game, ride), "minecraft:the_nether", "ride {ride}");
        game.ui.rules.set(rule, RuleValue::Bool(false));
        assert_eq!(step(&mut game, ride), "minecraft:the_end", "ride {ride}");
        game.ui.rules.set(rule, RuleValue::Bool(true));
    }
}
