//! API 124 on the engine's own paths: a content mod's chests opened, clicked, upgraded and
//! saved through a guest.
use super::*;
use crate::game::{
    execution_role::ExecutionRole, lan::LanHost, server_mods::engine_test_support::server_game_at,
};
use horizon_client::{chunk::Chunk, lan::menu::Slots, save};
use horizon_core::geometry::Direction;
use horizon_mods::{BlockChangePos, ContainerUpgrade};
use horizon_protocol::packets::play::{self, Serverbound as S};
use std::{fs, path::PathBuf};

const POS: [i32; 3] = [1, 64, 0];
const KEY: (i32, i32, i32) = (1, 64, 0);
const UPGRADE: &str = "ruby:upgrade";

fn chest(slots: u8, columns: u8, extra: &str) -> String {
    format!(
        r#"{{"template":"minecraft:ender_chest","container":{{"slots":{slots},"title":"Chest",
        "screen":{{"background":"ruby:gui/chest","width":238,"height":276,"columns":{columns},
        "slots_at":[12,18],"inventory_at":[39,194]}}{extra}}}}}"#
    )
}

/// A resource root with a content mod of our own chests, made once: the declared containers are
/// registered once per process.
fn root() -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(build_root).clone()
}

fn build_root() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("content-chest-{}", std::process::id()));
    let look = |trapped: bool, shown: bool| {
        format!(
            r#","chest":{{"texture":"ruby:entity/chest/a","trapped":{trapped},"display_items":{shown}}}"#
        )
    };
    let dirt = format!(r#","accepts":["minecraft:dirt"]{}"#, look(false, false));
    for (file, text) in [
        ("horizon-mod.toml", "id = \"ruby\"\nname = \"Ruby\"\nversion = \"0.1.0\"\napi = \"0.2\"\nside = \"both\"\ncapabilities = [\"registries\"]\n".to_owned()),
        // Its name ends like vanilla's copper chests, which hold 27.
        ("data/ruby/horizon/block/copper_chest.json", chest(45, 9, &look(false, false))),
        ("data/ruby/horizon/block/big_chest.json", chest(108, 12, &look(false, true))),
        ("data/ruby/horizon/block/trapped_chest.json", chest(54, 9, &look(true, false))),
        ("data/ruby/horizon/block/dirt_chest.json", chest(1, 1, &dirt)),
        ("data/ruby/horizon/item/upgrade.json", r#"{"template":"minecraft:stick"}"#.to_owned()),
    ] {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let base =
        PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").expect("prepared resources"));
    let package = horizon_mods::Package::read(&dir).unwrap();
    let mods = [horizon_client::mod_content::ContentMod {
        id: "ruby".into(),
        content: horizon_mods::Content::read(&dir, &package.manifest).unwrap(),
    }];
    let root =
        horizon_client::mod_content::resource_root(&base, &mods, &dir.join("cache")).unwrap();
    crate::game::mods::register_menu_types(&mods);
    root
}

/// A game over that root, with a survival guest beside `POS`.
fn game() -> (Game<'static>, LanHost) {
    let mut game = server_game_at(ExecutionRole::DedicatedServer, root(), &[]);
    game.options.dedicated = Some(Vec::new());
    let containers = game.native_containers();
    game.world.block_entities.set_mod_containers(containers);
    let mut host = LanHost::engine_test_host(true);
    // Kept by the host; the packets are not read here.
    let sync = horizon_client::lan::data::SyncData::load(&root(), &Default::default()).unwrap();
    host.hub.reload_resources(std::sync::Arc::new(sync));
    std::mem::forget(host.connect_engine_test_guest(1, "Alex", 2));
    for x in -2..=2 {
        for z in -2..=2 {
            game.streaming
                .insert_remote(&mut game.world, Chunk::empty(x, z));
        }
    }
    let g = &mut host.hub.guests[0];
    (g.position, g.loaded, g.brand) = ([0.5, 64.0, 0.5], true, "horizon".into());
    (game, host)
}

fn put(game: &mut Game<'_>, name: &str) -> String {
    let state = game.pack.assets.registry.default_state(name).unwrap();
    game.level_set(POS, state).unwrap();
    let entity = game.new_block_entity(name).unwrap();
    game.world.block_entities.insert(KEY, entity);
    game.state_string(state)
}

fn hold(game: &mut Game<'_>, host: &mut LanHost, item: &str, count: u32) {
    game.as_guest(host, 1, |g| {
        g.creative = false;
        g.inventory[g.selected] = Some(ItemStack::new(item, count));
    });
}

fn held(host: &LanHost) -> Option<(String, u32)> {
    let g = &host.hub.guests[0];
    g.inventory[g.selected]
        .as_ref()
        .map(|s| (s.item.to_string(), s.count))
}

fn use_block(game: &mut Game<'_>, host: &mut LanHost) {
    game.ticks += 1;
    let packet = S::UseItemOn(play::UseItemOn {
        hand: 0,
        pos: POS,
        face: 1,
        cursor: [0.5, 0.9, 0.5],
        inside: false,
        world_border: false,
        sequence: 1,
    });
    game.lan_guest_packet(host, 1, packet);
}

fn plan(from: &str, to: &str) -> ContainerUpgrade {
    ContainerUpgrade {
        player: horizon_protocol::crypto::uuid_string(1),
        item: UPGRADE.into(),
        dimension: "minecraft:overworld".into(),
        pos: BlockChangePos {
            x: POS[0],
            y: POS[1],
            z: POS[2],
        },
        from_state: from.into(),
        to_state: to.into(),
    }
}

/// Every slot filled, each with its own name and count.
fn fill(game: &mut Game<'_>) -> Vec<Option<ItemStack>> {
    let slots = game.world.block_entities.get_mut(&KEY).unwrap().slots_mut();
    for (i, slot) in slots.iter_mut().enumerate() {
        let mut stack = ItemStack::new("minecraft:diamond", 1 + i as u32 % 64);
        stack.data_mut().custom_name =
            Some(horizon_client_core::nbt_value::string(&format!("n{i}")));
        *slot = Some(stack);
    }
    // Past the 64 KiB a mod can read of one stack.
    slots[3].as_mut().unwrap().data_mut().custom_name =
        Some(horizon_client_core::nbt_value::string(&"x".repeat(70_000)));
    slots.to_vec()
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_full_chest_upgrades_twice_without_losing_a_stack() {
    let (mut game, mut host) = game();
    let mut from = put(&mut game, "minecraft:chest");
    let kept = fill(&mut game);
    assert_eq!(kept.len(), 27);
    game.world.block_names.insert(KEY, "Loot".into());
    hold(&mut game, &mut host, UPGRADE, 2);
    for (to, size, left) in [
        ("ruby:copper_chest", 45, Some((UPGRADE.to_owned(), 1))),
        ("ruby:big_chest", 108, None),
    ] {
        let to = format!("{to}[facing=west,waterlogged=false]");
        game.apply_mod_container_upgrade(&plan(&from, &to), Some(&mut host))
            .unwrap();
        assert_eq!(
            game.state_string(game.world.block(POS[0], POS[1], POS[2])),
            to
        );
        let slots = game.world.block_entities.get(&KEY).unwrap().slots();
        assert_eq!(slots.len(), size);
        assert_eq!(slots[..27], kept[..]);
        assert!(slots[27..].iter().all(Option::is_none));
        assert_eq!(
            game.world.block_names.get(&KEY).map(String::as_str),
            Some("Loot")
        );
        assert_eq!(held(&host), left);
        from = to;
    }
    assert!(game.dropped.is_empty(), "nothing dropped");
    // The last slot of the biggest chest is saved and read back.
    game.world.block_entities.get_mut(&KEY).unwrap().slots_mut()[107] = kept[5].clone();
    let entity = game.world.block_entities.get(&KEY).unwrap();
    let saved = save::encode_block_entity(KEY, entity, "ruby:big_chest");
    let (_, read) = save::decode_block_entity(&saved).unwrap();
    assert_eq!(read.slots(), entity.slots());
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_refused_upgrade_changes_nothing() {
    let (mut game, mut host) = game();
    let from = put(&mut game, "ruby:copper_chest");
    let kept = fill(&mut game);
    let big = "ruby:big_chest[facing=north,waterlogged=false]";
    let small = "ruby:dirt_chest[facing=north,waterlogged=false]";
    let mut refused =
        |game: &mut Game<'_>, host: &mut LanHost, plan: ContainerUpgrade, item: &str| {
            let before = held(host);
            let why = game
                .apply_mod_container_upgrade(&plan, Some(host))
                .unwrap_err();
            assert!(why.contains(item), "{why}");
            assert_eq!(
                game.state_string(game.world.block(POS[0], POS[1], POS[2])),
                from
            );
            assert_eq!(game.world.block_entities.get(&KEY).unwrap().slots(), kept);
            assert_eq!(held(host), before);
        };
    hold(&mut game, &mut host, "minecraft:stick", 1);
    refused(&mut game, &mut host, plan(&from, big), "does not hold");
    hold(&mut game, &mut host, UPGRADE, 1);
    refused(&mut game, &mut host, plan(&from, small), "too small");
    refused(
        &mut game,
        &mut host,
        plan(&from, "minecraft:barrel"),
        "declares no container",
    );
    refused(
        &mut game,
        &mut host,
        plan("minecraft:chest", big),
        "changed",
    );
    host.hub.guests[0].position = [40.0, 64.0, 0.5];
    refused(&mut game, &mut host, plan(&from, big), "reach");
    host.hub.guests[0].position = [0.5, 64.0, 0.5];
    hold(&mut game, &mut host, "minecraft:air", 0);
    use_block(&mut game, &mut host);
    assert!(host.hub.guests[0].menu.is_some(), "it opens");
    hold(&mut game, &mut host, UPGRADE, 1);
    refused(&mut game, &mut host, plan(&from, big), "open");
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn declared_chests_open_at_their_size_and_a_trapped_one_signals() {
    let (mut game, mut host) = game();
    for (block, size, signal) in [
        ("ruby:dirt_chest", 1, 0),
        ("ruby:copper_chest", 45, 0),
        ("ruby:big_chest", 108, 0),
        ("ruby:trapped_chest", 54, 1),
    ] {
        put(&mut game, block);
        let state = game.world.block(POS[0], POS[1], POS[2]);
        let power = |game: &mut Game<'_>, direct, side| {
            game.with_level(|_, level, _| {
                let at = horizon_core::position::BlockPos::new(POS[0], POS[1], POS[2]);
                horizon_world::level::LevelAccess::adjust_signal(level, at, state, side, direct, 0)
            })
        };
        assert_eq!(
            power(&mut game, false, Direction::North),
            0,
            "{block} closed"
        );
        use_block(&mut game, &mut host);
        let menu = host.hub.guests[0].menu.as_ref().expect(block);
        assert_eq!(
            (menu.size, menu.slots),
            (size, Slots::Block(KEY)),
            "{block}"
        );
        assert_eq!(game.lid_openers.get(&KEY), Some(&1), "{block}");
        assert_eq!(power(&mut game, false, Direction::North), signal, "{block}");
        assert_eq!(power(&mut game, true, Direction::Up), signal, "{block}");
        assert_eq!(power(&mut game, true, Direction::North), 0, "{block}");
        game.guest_close_all(&mut host, 1);
        assert_eq!(game.lid_openers.get(&KEY), None, "{block} closed again");
    }
    // A solid block above keeps it shut, as a chest.
    let stone = game
        .pack
        .assets
        .registry
        .default_state("minecraft:stone")
        .unwrap();
    game.level_set([POS[0], POS[1] + 1, POS[2]], stone).unwrap();
    use_block(&mut game, &mut host);
    assert!(host.hub.guests[0].menu.is_none());
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_filtered_chest_takes_its_items_only() {
    let (mut game, mut host) = game();
    put(&mut game, "ruby:dirt_chest");
    let mut hopper = |item: &str| {
        game.native_insert_item(POS, Direction::Up, ItemStack::new(item, 3))
            .map_or(0, |s| s.count)
    };
    assert_eq!(hopper("minecraft:stone"), 3, "a hopper keeps it");
    assert_eq!(hopper("minecraft:dirt"), 0);
    // Shift-clicks from the hotbar, the menu's last nine slots.
    for (item, left) in [("minecraft:stone", Some(5)), ("minecraft:dirt", None)] {
        hold(&mut game, &mut host, item, 5);
        use_block(&mut game, &mut host);
        let menu = host.hub.guests[0].menu.as_ref().unwrap();
        let (window, state) = (menu.window, menu.state);
        let selected = host.hub.guests[0].selected;
        let slot = (1 + 27 + selected) as i16;
        let packet = S::ContainerClick(play::ContainerClick {
            container: window,
            state,
            slot,
            button: 0,
            input: 1,
            changed: Vec::new(),
            carried: None,
        });
        game.lan_guest_packet(&mut host, 1, packet);
        assert_eq!(held(&host).map(|h| h.1), left, "{item}");
        game.guest_close_all(&mut host, 1);
    }
    let slot = game.world.block_entities.get(&KEY).unwrap().slots()[0]
        .clone()
        .unwrap();
    assert_eq!((&*slot.item, slot.count), ("minecraft:dirt", 8));
}

#[test]
fn the_most_numerous_stacks_are_shown_and_same_ones_count_together() {
    let stack = |item: &str, n| Some(ItemStack::new(item, n));
    let mut items = vec![
        stack("minecraft:stone", 40),
        None,
        stack("minecraft:dirt", 30),
        stack("minecraft:dirt", 30),
    ];
    items.extend((0..9).map(|i| stack(&format!("minecraft:i{i}"), 1)));
    let shown = most_numerous(&items);
    assert_eq!(shown.len(), 8);
    assert_eq!((&*shown[0].item, shown[0].count), ("minecraft:dirt", 60));
    assert_eq!(&*shown[1].item, "minecraft:stone");
    let tag = display_tag(&items);
    assert!(matches!(tag.get(&DISPLAY.into()), Some(Tag::List(l)) if l.len() == 8));
}

#[test]
fn a_declared_screen_places_every_slot_of_a_twelve_wide_chest() {
    let s = ContainerScreen {
        background: "ruby:gui/chest".into(),
        width: 238,
        height: 276,
        columns: 12,
        slots_at: [12, 18],
        inventory_at: [39, 194],
    };
    let screen = layout(&s, 108);
    assert_eq!(screen.slots.len(), 108);
    assert_eq!(screen.slots[11], Some([210.0, 18.0]));
    assert_eq!(screen.slots[107], Some([210.0, 162.0]));
    assert_eq!((screen.inventory_x, screen.inventory_y), (39.0, 194.0));
}
