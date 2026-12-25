//! API 125 through guests' clicks and a mod's calls: items are only ever
//! moved, never made or lost.
use crate::game::{
    Game, execution_role::ExecutionRole, lan::LanHost,
    server_mods::engine_test_support::server_game_at,
};
use horizon_client::{
    bag::{self, Place},
    chunk::Chunk,
    containers::{self, BlockEntity},
    items::ItemStack,
    lan::Out,
    mod_content::{self, ContentMod},
};
use horizon_core::{
    random::{LegacyRandom, RandomSource},
};
use horizon_mods::{Content, Output, Package, manifest::componentize};
use horizon_protocol::packets::play::{self, Serverbound as S};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{OnceLock, mpsc::Receiver},
};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

const BAG: &str = "bagtest:bag";
const BIG: &str = "bagtest:big";
const STACK: &str = "bagtest:stack";
const PLAIN: &str = "bagtest:plain";

fn resources() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("bags-content-{}", std::process::id()));
        let items = dir.join("mod/data/bagtest/horizon/item");
        fs::create_dir_all(&items).unwrap();
        let toml = "id = \"bagtest\"\nname = \"Bags\"\nversion = \"0.1.0\"\napi = \"0.2\"\n\
                    side = \"both\"\ncapabilities = [\"registries\"]\n";
        fs::write(dir.join("mod/horizon-mod.toml"), toml).unwrap();
        for (name, size, component) in [
            ("bag", 1, r#""horizon:bag": {"slots": 27, "upgrades": 2}"#),
            ("big", 1, r#""horizon:bag": {"slots": 120, "upgrades": 7}"#),
            ("stack", 64, r#""horizon:bag_upgrade": {"stack": 4}"#),
            ("plain", 64, r#""horizon:bag_upgrade": {}"#),
            (
                "craft",
                64,
                r#""horizon:bag_upgrade": {"opens": "minecraft:crafting_table"}"#,
            ),
        ] {
            let json = format!(
                r#"{{"template": "minecraft:stick", "max_stack_size": {size}, "components": {{{component}}}}}"#
            );
            fs::write(items.join(format!("{name}.json")), json).unwrap();
        }
        let block = r#"{"template": "minecraft:stonecutter",
            "container": {"slots": 1, "title": "Pack", "faces": {}},
            "components": {"minecraft:max_stack_size": 1, "horizon:bag": {"slots": 27, "upgrades": 1}}}"#;
        fs::create_dir_all(dir.join("mod/data/bagtest/horizon/block")).unwrap();
        fs::write(dir.join("mod/data/bagtest/horizon/block/pack.json"), block).unwrap();
        let table = dir.join("mod/data/bagtest/loot_table/blocks");
        fs::create_dir_all(&table).unwrap();
        fs::write(table.join("pack.json"), r#"{"type": "minecraft:block", "pools": []}"#).unwrap();
        let base = PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
        let package = Package::read(&dir.join("mod")).unwrap();
        let content = Content::read_declaring(&dir.join("mod"), &package.manifest, &[]).unwrap();
        let mods = [ContentMod {
            id: "bagtest".into(),
            content,
        }];
        mod_content::resource_root(&base, &mods, &dir.join("cache")).unwrap()
    })
    .clone()
}

fn server(test: &str) -> (Game<'static>, LanHost, Receiver<Out>) {
    static WASM: OnceLock<Vec<u8>> = OnceLock::new();
    let fixture = "fixtures/ports/server-bags";
    let wasm =
        WASM.get_or_init(|| componentize(&test_support::build_wasm(fixture, None)).unwrap());
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("bags-{test}-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, wasm).unwrap()).unwrap();
    let role = ExecutionRole::DedicatedServer;
    let mut game = server_game_at(role, resources(), std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.options.dedicated = Some(Vec::new());
    let mut host = LanHost::engine_test_host(true);
    let none = horizon_world::loot::PackOverlay::NONE;
    let sync = horizon_client::lan::data::SyncData::load(&resources(), &none).unwrap();
    host.hub.reload_resources(sync.into());
    // As the content mod's block file says; the first registration stays.
    containers::register_content_containers(vec![containers::ContentContainer {
        block: "bagtest:pack".into(),
        title: "Pack".into(),
        results: vec![],
        screen: None,
        accepts: None,
        chest: None,
        container: containers::ModContainer {
            slots: 1,
            faces: Default::default(),
            inputs: vec![0],
            outputs: vec![0],
            menu: Some("minecraft:generic_9x1".into()),
        },
    }]);
    let kept = game.native_containers();
    game.world.block_entities.set_mod_containers(kept);
    let rx = host.connect_engine_test_guest(1, "Alex", 2);
    for x in -2..=2 {
        for z in -2..=2 {
            (game.streaming).insert_remote(&mut game.world, Chunk::empty(x, z));
        }
    }
    put(&mut game, [0, 63, 0], "minecraft:stone");
    let g = &mut host.hub.guests[0];
    (g.position, g.loaded) = ([0.5, 64.0, 0.5], true);
    g.inventory.resize(36, None);
    (game, host, rx)
}

fn put(game: &mut Game<'_>, pos: [i32; 3], name: &str) {
    let state = game.pack.assets.registry.default_state(name).unwrap();
    game.world.set(pos[0], pos[1], pos[2], state).unwrap();
}

/// `/bag <line>` typed by Alex; its reply.
fn call(game: &mut Game<'_>, host: &mut LanHost, line: &str) -> Result<String, String> {
    let players = game.server_players(Some(host));
    let alex = players[0].clone();
    let snapshot = game.server_snapshot(players, Some(host));
    game.mods.mods.set_snapshot(snapshot);
    game.lend_mod_inventories(Some(host));
    assert!(game.mods.mods.server_command(&alex, &format!("bag {line}")));
    game.return_mod_inventories(Some(host));
    let mut reply = Err("no reply".to_owned());
    for output in game.mods.mods.drain() {
        match output {
            Output::Reply { text, error, .. } => reply = if error { Err(text) } else { Ok(text) },
            output => game.route_server_output(Some(host), output),
        }
    }
    game.run_bag_ops(host);
    reply
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_placed_bag_comes_back_whole() {
    let (mut game, mut host, _rx) = server("placed");
    let (g, h) = (&mut game, &mut host);
    let mut pack = ItemStack::new("bagtest:pack", 1);
    bag::insert(g.res.items(), &mut pack, &mut sword(4));
    bag::insert(g.res.items(), &mut pack, &mut ItemStack::new("minecraft:dirt", 9));
    h.hub.guests[0].selected = 0;
    h.hub.guests[0].inventory[0] = Some(pack.clone());
    put(g, [2, 63, 0], "minecraft:stone");
    let packet = S::UseItemOn(play::UseItemOn {
        hand: 0,
        pos: [2, 63, 0],
        face: 1,
        cursor: [0.5, 1.0, 0.5],
        inside: false,
        world_border: false,
        sequence: 1,
    });
    g.lan_guest_packet(h, 1, packet);
    let key = (2, 64, 0);
    let held = h.hub.guests[0].inventory[0].clone();
    assert_eq!(held, None, "the bag left the hand");
    assert_eq!(g.world.block_entities.get(&key).unwrap().slots(), [Some(pack.clone())]);
    // Its menu, from the block.
    let at = Place::Block(key);
    let title = horizon_world::nbt::Tag::String("Pack".into());
    assert!(h.hub.open_bag(1, at, title, &g.world, g.res.items()));
    click(g, h, 1, 0, 1);
    let after = g.world.block_entities.get(&key).unwrap().slots()[0].clone().unwrap();
    assert_eq!(slots(g, &after)[1], None);
    assert_eq!(g.picked_stack([2, 64, 0], true), Some(after.clone()));
    // Broken: the bag drops once, with what is left in it.
    g.guest_close_all(h, 1);
    let dropped = g.native_machine_destroy_block([2, 64, 0], None, true);
    assert_eq!(dropped, Some(vec![after]));
}

/// Every item there is, bags opened, by id and components.
fn census(game: &Game<'_>, host: &LanHost) -> BTreeMap<String, u32> {
    fn add(all: &mut BTreeMap<String, u32>, stack: &ItemStack) {
        let mut own = stack.clone();
        own.count = 1;
        if let Some(d) = own.extra.as_mut() {
            for (_, s) in std::mem::take(&mut d.container) {
                add(all, &s);
            }
        }
        own.tidy();
        let key = format!("{} {} {:?}", own.item, own.damage, own.extra);
        *all.entry(key).or_default() += stack.count;
    }
    let mut all = BTreeMap::new();
    let g = &host.hub.guests[0];
    let held = (g.inventory.iter().flatten())
        .chain(g.armor.iter().flatten())
        .chain(&g.offhand)
        .chain(&g.carried)
        .chain(game.dropped.iter().map(|d| &d.stack))
        .chain((game.world.block_entities.iter()).flat_map(|(_, e)| e.slots().iter().flatten()));
    for stack in held {
        add(&mut all, stack);
    }
    all
}

fn click(game: &mut Game<'_>, host: &mut LanHost, slot: i32, button: i32, mode: i32) {
    let m = host.hub.guests[0].menu.as_ref().expect("a menu is open");
    let packet = S::ContainerClick(play::ContainerClick {
        container: m.window,
        state: m.state,
        slot: slot as i16,
        button: button as i8,
        input: mode,
        changed: Vec::new(),
        carried: None,
    });
    game.lan_guest_packet(host, 1, packet);
}

fn slots(game: &Game<'_>, bag: &ItemStack) -> Vec<Option<(String, u32)>> {
    (bag::storage(game.res.items(), bag).into_iter())
        .map(|s| s.map(|s| (s.item.to_string(), s.count)))
        .collect()
}

fn sword(damage: u32) -> ItemStack {
    let mut s = ItemStack::new("minecraft:diamond_sword", 1);
    s.damage = damage;
    s.data_mut().enchantments = vec![("minecraft:sharpness".into(), 3)];
    s
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn random_clicks_never_make_or_lose_items() {
    let (mut game, mut host, _rx) = server("clicks");
    let (g, h) = (&mut game, &mut host);
    let mut refused_moves = 0;
    for (seed, (bag, at)) in [(BAG, "main"), (BIG, "main"), (BIG, "off"), (BIG, "worn")]
        .into_iter()
        .cycle()
        .take(12)
        .enumerate()
    {
        let mut random = LegacyRandom::new(seed as i64);
        let mut roll = |n| random.next_int_bound(n).unwrap();
        g.dropped.clear();
        let p = &mut h.hub.guests[0];
        (p.inventory, p.offhand, p.carried) = (vec![None; 36], None, None);
        p.armor[1] = None;
        let pack = Some(ItemStack::new(bag, 1));
        match at {
            "main" => p.inventory[p.selected] = pack,
            "off" => p.offhand = pack,
            _ => p.armor[1] = pack,
        }
        for (n, stack) in [
            ItemStack::new("minecraft:cobblestone", 64),
            ItemStack::new("minecraft:cobblestone", 64),
            ItemStack::new("minecraft:cobblestone", 40),
            ItemStack::new("minecraft:ender_pearl", 16),
            ItemStack::new("minecraft:cooked_beef", 33),
            ItemStack::new(STACK, 5),
            ItemStack::new(PLAIN, 3),
            ItemStack::new(BAG, 1),
            ItemStack::new("minecraft:shulker_box", 1),
            sword(5),
            sword(9),
            ItemStack::new("minecraft:diamond_chestplate", 1),
        ]
        .into_iter()
        .enumerate()
        {
            p.inventory[n + 5] = Some(stack);
        }
        call(g, h, &format!("open {at}")).unwrap();
        let before = census(g, h);
        let size = h.hub.guests[0].menu.as_ref().unwrap().size as i32;
        for step in 0..1500 {
            let mode = roll(7);
            let slot = match roll(20) {
                0 => -999,
                1..=3 => size - 9 + roll(9),
                4..=11 => size + roll(36),
                _ => roll(size),
            };
            let button = match mode {
                2 => [0, 1, 2, 5, 8, 40][roll(6) as usize],
                5 => {
                    // A whole drag: start, a few slots, end.
                    let kind = roll(2) * 4;
                    click(g, h, -999, kind, 5);
                    for _ in 0..roll(5) {
                        let over = roll(size + 36);
                        click(g, h, over, kind + 1, 5);
                    }
                    click(g, h, -999, kind + 2, 5);
                    0
                }
                _ => roll(2),
            };
            let kept = census(g, h);
            assert_eq!(kept, before, "seed {seed} step {step}: a drag");
            if mode != 5 {
                click(g, h, slot, button, mode);
            }
            let after = census(g, h);
            assert_eq!(after, before, "seed {seed} step {step}: {mode} {slot} {button}");
            assert!(h.hub.guests[0].menu.is_some(), "the bag stays in its place");
            let p = &h.hub.guests[0];
            let place = match at {
                "main" => Place::Inventory(p.selected),
                "off" => Place::Offhand,
                _ => Place::Worn,
            };
            let real = horizon_client::lan::menu::bag_at(place, &g.world, p).unwrap();
            assert_eq!(&*real.item, bag);
            let times = bag::multiplier(g.res.items(), real);
            for s in bag::storage(g.res.items(), real).into_iter().flatten() {
                assert!(s.count <= bag::slot_max(g.res.items(), times, s), "{s:?}");
                assert!(!bag::is_bag(g.res.items(), s), "a bag in a bag");
            }
            for s in p.inventory.iter().flatten().chain(&p.carried) {
                assert!(s.count <= 64, "an oversized stack left the bag: {s:?}");
            }
            refused_moves += usize::from(times > 1);
            // Thrown items come back, so the bag keeps being filled.
            if step % 50 == 0 {
                let thrown = std::mem::take(&mut g.dropped);
                for d in thrown {
                    let p = &mut h.hub.guests[0];
                    match p.inventory.iter_mut().find(|s| s.is_none()) {
                        Some(cell) => *cell = Some(d.stack),
                        None => g.dropped.push(d),
                    }
                }
            }
        }
        // Closing gives the cursor back.
        let conn = 1;
        g.guest_close_all(h, conn);
        assert!(h.hub.guests[0].carried.is_none());
        assert_eq!(census(g, h), before, "seed {seed}: closing");
    }
    assert!(refused_moves > 0, "stack upgrades were in play");
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_bag_saves_whole_and_its_menu_follows_it() {
    let (mut game, mut host, _rx) = server("save");
    let (g, h) = (&mut game, &mut host);
    let mut pack = ItemStack::new(BIG, 1);
    let items = g.res.items();
    for mut s in [sword(7), ItemStack::new("minecraft:bread", 5)] {
        assert!(bag::insert(items, &mut pack, &mut s) > 0);
    }
    pack.data_mut().container.push((200, ItemStack::new(STACK, 1)));
    let mut stone = ItemStack::new("minecraft:stone", 1000);
    assert_eq!(bag::insert(items, &mut pack, &mut stone), 1000);
    assert_eq!(slots(g, &pack)[2], Some(("minecraft:stone".into(), 256)));
    // Disk, and the same bytes a second time.
    let tag = horizon_client::save::item_to_nbt(&pack);
    assert_eq!(horizon_client::save::item_from_nbt(&tag), Some(pack.clone()));
    // A bag never enters a bag, not even inside a box.
    let mut shulker = ItemStack::new("minecraft:shulker_box", 1);
    shulker.data_mut().container.push((0, ItemStack::new(BAG, 1)));
    assert_eq!(bag::insert(items, &mut pack, &mut shulker), 0);
    assert_eq!(bag::insert(items, &mut pack, &mut ItemStack::new(BAG, 1)), 0);

    h.hub.guests[0].inventory[0] = Some(pack.clone());
    h.hub.guests[0].selected = 0;
    call(g, h, "open main").unwrap();
    assert!(h.hub.guests[0].menu.is_some());
    // Pages: next, next, next and round again; the buttons give nothing.
    for page in [1, 2, 0] {
        click(g, h, 53, 0, 0);
        assert_eq!(h.hub.guests[0].bag_menu.as_ref().unwrap().page, page);
    }
    click(g, h, 52, 0, 0);
    assert_eq!(h.hub.guests[0].bag_menu.as_ref().unwrap().page, 2);
    assert_eq!(h.hub.guests[0].carried, None);
    click(g, h, 53, 0, 0);
    // Taking the stack upgrade away would leave stacks too large: refused.
    click(g, h, 45, 0, 0);
    assert_eq!(h.hub.guests[0].carried, None);
    assert_eq!(h.hub.guests[0].inventory[0], Some(pack.clone()));
    // An oversized stack comes out a normal stack at a time.
    click(g, h, 2, 0, 0);
    assert_eq!(h.hub.guests[0].carried.as_ref().map(|s| s.count), Some(64));
    // The bag is gone from its slot: the menu closes, the cursor is kept.
    h.hub.guests[0].inventory[0] = None;
    click(g, h, 3, 0, 0);
    g.tick_guests(h);
    assert!(h.hub.guests[0].menu.is_none());
    let p = &h.hub.guests[0];
    let stone: u32 = p.inventory.iter().flatten().map(|s| s.count).sum();
    assert_eq!((stone, p.carried.is_none()), (64, true));
    // A workstation from a bag: open while a bag is carried, its grid given back.
    let mut pack = ItemStack::new(BAG, 1);
    (pack.data_mut().container).push((200, ItemStack::new("bagtest:craft", 1)));
    h.hub.guests[0].inventory = vec![None; 36];
    h.hub.guests[0].inventory[0] = Some(pack);
    h.hub.guests[0].inventory[1] = Some(ItemStack::new("minecraft:oak_log", 2));
    call(g, h, "open main").unwrap();
    click(g, h, 27, 1, 0);
    g.tick_guests(h);
    let window = h.play[&1].crafting.table.as_ref().expect("a crafting menu").0;
    let packet = S::ContainerClick(play::ContainerClick {
        container: window,
        state: 0,
        slot: 38,
        button: 0,
        input: 1,
        changed: Vec::new(),
        carried: None,
    });
    let total = census(g, h);
    g.lan_guest_packet(h, 1, packet);
    h.hub.guests[0].inventory[0] = None;
    g.tick_guests(h);
    assert!(h.play[&1].crafting.table.is_none(), "no bag, no table");
    let logs = "minecraft:oak_log 0 None";
    assert_eq!(census(g, h).get(logs), total.get(logs));
    // Two bags in one slot, or no bag at all, open nothing.
    h.hub.guests[0].inventory[0] = Some(ItemStack::new("minecraft:stick", 1));
    call(g, h, "open main").unwrap();
    assert!(h.hub.guests[0].menu.is_none());
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn a_mods_moves_keep_every_item() {
    let (mut game, mut host, _rx) = server("moves");
    let (g, h) = (&mut game, &mut host);
    let p = &mut h.hub.guests[0];
    p.selected = 0;
    p.inventory[0] = Some(ItemStack::new(BAG, 1));
    p.inventory[4] = Some(ItemStack::new("minecraft:cobblestone", 60));
    p.inventory[5] = Some(sword(3));
    call(g, h, "store 0 4 50").unwrap();
    call(g, h, "store 0 5 1").unwrap();
    call(g, h, "store 0 0 1").unwrap();
    assert_eq!(
        call(g, h, "stacks 0").unwrap(),
        "0:minecraft:cobblestone=50,1:minecraft:diamond_sword=1"
    );
    assert_eq!(call(g, h, "carried").unwrap(), "Place::Inventory(0) x1 []");
    let count = |h: &LanHost, n: usize| h.hub.guests[0].inventory[n].as_ref().map(|s| s.count);
    assert_eq!((count(h, 4), count(h, 5)), (Some(10), None));
    // In the player's own hooks too, where the host is out of reach.
    let seen = g.as_guest(h, 1, |g| g.server_snapshot(Vec::new(), None).bags);
    assert_eq!(seen.map(|b| (b.len(), b[0].1.len(), b[0].1[0].held)), Some((1, 1, true)));
    // Refill: up to a stack, the same item only.
    call(g, h, "take 0 4 minecraft:cobblestone 99").unwrap();
    assert_eq!(count(h, 4), Some(60));
    call(g, h, "take 0 4 * 99").unwrap();
    assert_eq!(count(h, 4), Some(60));
    call(g, h, "take 0 5 * 1").unwrap();
    assert_eq!(h.hub.guests[0].inventory[5], Some(sword(3)));

    // Exchanges are all or nothing.
    call(g, h, "store 0 4 60").unwrap();
    let before = h.hub.guests[0].inventory[0].clone();
    call(g, h, "exchange 0 minecraft:cobblestone=61 minecraft:dirt=1").unwrap();
    call(g, h, "exchange 0 minecraft:cobblestone=9 bagtest:nothing=1").unwrap();
    call(g, h, "exchange 0 minecraft:cobblestone=9 bagtest:bag=1").unwrap();
    assert_eq!(h.hub.guests[0].inventory[0], before);
    call(g, h, "exchange 0 minecraft:cobblestone=9 minecraft:dirt=1").unwrap();
    assert_eq!(
        call(g, h, "stacks 0").unwrap(),
        "0:minecraft:cobblestone=51,1:minecraft:dirt=1"
    );

    // A nearly full bag takes part of a dropped stack; the rest stays.
    let mut pack = ItemStack::new(BAG, 1);
    for _ in 0..26 {
        let mut full = ItemStack::new("minecraft:stone", 64);
        bag::insert(g.res.items(), &mut pack, &mut full);
    }
    bag::insert(g.res.items(), &mut pack, &mut ItemStack::new("minecraft:dirt", 60));
    h.hub.guests[0].inventory[0] = Some(pack);
    for (item, count) in [("minecraft:dirt", 10), ("minecraft:bread", 3)] {
        g.spawn_item(ItemStack::new(item, count), [2.5, 64.0, 0.5], [0.0; 3], 0);
    }
    g.spawn_item(ItemStack::new("minecraft:dirt", 1), [2.5, 64.0, 0.5], [0.0; 3], 20);
    let total = census(g, h);
    call(g, h, "collect 0 1 * -").unwrap();
    assert_eq!(g.dropped.len(), 3, "out of reach");
    call(g, h, "collect 0 5 * -").unwrap();
    assert_eq!(census(g, h), total);
    let mut left: Vec<_> = g.dropped.iter().map(|d| (d.stack.item.to_string(), d.stack.count)).collect();
    left.sort();
    assert_eq!(left, [("minecraft:bread".into(), 3), ("minecraft:dirt".into(), 1), ("minecraft:dirt".into(), 6)]);
    // Void: only what is named goes.
    call(g, h, "collect 0 5 * minecraft:dirt").unwrap();
    assert_eq!(g.dropped.len(), 2);

    // A chest and back.
    put(g, [1, 64, 0], "minecraft:chest");
    let chest = BlockEntity::Chest(vec![None; 27]);
    g.world.block_entities.insert((1, 64, 0), chest);
    g.dropped.clear();
    let total = census(g, h);
    call(g, h, "block 0 1 64 0 out minecraft:stone").unwrap();
    assert_eq!(census(g, h), total);
    let chest = g.world.block_entities.get(&(1, 64, 0)).unwrap();
    assert_eq!(chest.slots().iter().flatten().count(), 26);
    assert_eq!(call(g, h, "stacks 0").unwrap(), "26:minecraft:dirt=64");
    call(g, h, "block 0 1 64 0 in *").unwrap();
    assert_eq!(census(g, h), total);
    let chest = g.world.block_entities.get(&(1, 64, 0)).unwrap();
    assert_eq!(chest.slots().iter().flatten().count(), 0);
    call(g, h, "block 0 9 64 9 out *").unwrap();
    assert_eq!(census(g, h), total);

    // Food: eaten once hungry, with its bowl kept.
    let mut pack = ItemStack::new(BAG, 1);
    bag::insert(g.res.items(), &mut pack, &mut ItemStack::new("minecraft:rabbit_stew", 1));
    h.hub.guests[0].inventory[0] = Some(pack);
    g.as_guest(h, 1, |g| g.player.as_mut().unwrap().health.food.food = 20);
    call(g, h, "eat 0 0").unwrap();
    assert_eq!(call(g, h, "stacks 0").unwrap(), "0:minecraft:rabbit_stew=1");
    g.as_guest(h, 1, |g| g.player.as_mut().unwrap().health.food.food = 5);
    call(g, h, "eat 0 0").unwrap();
    assert_eq!(call(g, h, "stacks 0").unwrap(), "0:minecraft:bowl=1");
    let food = g.as_guest(h, 1, |g| g.player.as_ref().unwrap().health.food.food);
    assert_eq!(food, Some(15));

    // A flood of calls is refused, and the mod runs on.
    let refused = (0..70).filter(|_| call(g, h, "store 0 9 1").is_err()).count();
    assert!(refused > 0);
    g.ticks += 1;
    assert!(call(g, h, "store 0 9 1").is_ok());
}

