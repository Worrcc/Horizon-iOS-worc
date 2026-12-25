use super::{
    Game, client_view107_tests::client_game, execution_role::ExecutionRole,
    maps::{Decoration, Key, MapData},
    server_mods::engine_test_support::server_game_with,
};
use horizon_client::{
    chunk::Chunk, hud::HudBatch, items::ItemStack, mesher::Vertex, mobs::Mob,
};
use horizon_mods::{Output, Package, Runs, manifest::componentize};
use horizon_protocol::packets::play::{self, Serverbound as S};
use std::{fs, path::PathBuf, sync::Arc};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

fn package(fixture: &str, features: Option<&str>) -> PathBuf {
    let dir = format!("fixtures/ports/{fixture}");
    let wasm = componentize(&test_support::build_wasm(&dir, features)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(&dir).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!(
        "{fixture}-engine-{}-{}.hmod",
        features.unwrap_or(""),
        std::process::id()
    ));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    path
}

fn load(game: &mut Game<'static>, features: Option<&str>) {
    let path = package("client-register-extra", features);
    game.mods.mods = horizon_mods::Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&path),
        |_| true,
        |_| false,
    );
    fs::remove_file(path).unwrap();
    assert!(game.mods.mods.wants_entity_models());
}

/// Every drawing call site, before and with the registrations.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn client_register_engine_call_sites_draw_the_mod_registrations() {
    let mut game = client_game();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let at = horizon_core::geometry::Vec3::new(8.5, 200.0, 8.5);
    game.player = Some(super::PlayerMotion::new(game.motion, at).unwrap());
    game.camera_type = super::perspective::CameraType::ThirdPersonBack;
    game.tick_player_model();
    let camera = glam::DVec3::new(8.5, 201.0, 3.5);

    // Entities (`mob_geometry`): vertices of one mob of `kind`.
    let mob = |game: &mut Game<'static>, kind: &str| {
        let kind = game.res.mob_types().get(kind).unwrap().clone();
        game.mobs.clear();
        game.mobs.push(Mob::new(
            7,
            kind,
            horizon_core::geometry::Vec3::new(8.5, 200.0, 8.5),
            0.0,
        ));
        let mut out: Vec<Vertex> = Vec::new();
        game.mob_geometry(camera, 1.0, &mut out);
        game.mobs.clear();
        out.len()
    };
    let player = |game: &mut Game<'static>| {
        let mut out: Vec<Vertex> = Vec::new();
        game.player_model_geometry(camera, 1.0, &mut out);
        out.len()
    };
    let (cow, pig, own) = (
        mob(&mut game, "minecraft:cow"),
        mob(&mut game, "minecraft:pig"),
        player(&mut game),
    );

    // Maps: a red X and a red marker, held or framed, and on a screen.
    let mut map = MapData::fresh(0.0, 0.0, 0, "minecraft:overworld");
    for sprite in ["map/decorations/red_x", "map/decorations/red_marker"] {
        map.decorations.push(Decoration {
            sprite,
            x: 0,
            y: 0,
            rot: 0,
            name: None,
            key: Key::Item,
        });
    }
    game.maps.data.insert(1, map);
    let held = |game: &mut Game<'static>| {
        let mut out: Vec<Vertex> = Vec::new();
        game.map_vertices(1, false, glam::Mat4::IDENTITY, 0, &mut out);
        out
    };
    let screen = |game: &mut Game<'static>| {
        let mut batch = HudBatch::new([320, 240]);
        game.draw_map_decorations(&mut batch, 1, 0.0, 0.0, 1.0);
        batch.vertices.len()
    };
    let tooltip = |game: &mut Game<'static>, item: &str| {
        let mut batch = HudBatch::new([320, 240]);
        game.draw_stack_tooltip_lines(
            &mut batch,
            &ItemStack::new(item, 1),
            10.0,
            100.0,
            vec![(horizon_client::text::Text::literal("x"), u32::MAX)],
        );
        batch.vertices.len()
    };
    let (held_before, screen_before) = (held(&mut game), screen(&mut game));
    let (diamond, stick) = (
        tooltip(&mut game, "minecraft:diamond"),
        tooltip(&mut game, "minecraft:stick"),
    );

    load(&mut game, None);
    // RegisterRenderers: the cow is the one box. AddLayers: the pig and the
    // player keep their model and gain one.
    assert_eq!(mob(&mut game, "minecraft:cow"), 24);
    assert_ne!(cow, 24);
    assert_eq!(mob(&mut game, "minecraft:pig"), pig + 24);
    assert_eq!(player(&mut game), own + 24);
    // Map decoration renderers: the X goes, the marker changes sprite.
    let held_after = held(&mut game);
    assert_eq!(held_after.len(), held_before.len() - 4);
    let banner = game.gui.atlas.sprites["map/decorations/white_banner"];
    assert_eq!(held_after.last().unwrap().uv, [banner.u0, banner.v1]);
    assert_eq!(screen(&mut game), screen_before - 6);
    // Tooltip component: a fill and a sprite, on the registered item only.
    assert!(tooltip(&mut game, "minecraft:diamond") >= diamond + 12);
    assert_eq!(tooltip(&mut game, "minecraft:stick"), stick);

    // RegisterRenderers for the player.
    load(&mut game, Some("player-model"));
    assert_eq!(player(&mut game), 24);
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn pick_item_packets_ask_the_mod() {
    let path = package("server-pick-item", None);
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let stone = game
        .pack
        .assets
        .registry
        .default_state("minecraft:stone")
        .unwrap();
    game.world.set(1, 64, 1, stone).unwrap();

    // One guest, survival or creative, sends one middle click; what it then
    // holds in the selected slot.
    let click = |game: &mut Game<'static>, name: &str, creative: bool, packet: S| {
        let mut host = super::lan::LanHost::engine_test_host(true);
        let _rx = host.connect_engine_test_guest(1, name, 2);
        let guest = &mut host.hub.guests[0];
        guest.position = [1.5, 64.0, 3.0];
        guest.game_mode = i32::from(creative);
        guest.inventory.iter_mut().for_each(|s| *s = None);
        guest.selected = 0;
        game.lan_guest_packet(&mut host, 1, packet);
        let guest = &host.hub.guests[0];
        guest.inventory[guest.selected].clone()
    };
    let block = |pos| {
        S::PickItemFromBlock(play::PickItemFromBlock {
            pos,
            include_data: false,
        })
    };

    let held = click(&mut game, "Alex", true, block([1, 64, 1]));
    assert_eq!(held.unwrap().item.as_ref(), "minecraft:stone");
    assert_eq!(click(&mut game, "cancel", true, block([1, 64, 1])), None);
    let held = click(&mut game, "unknown", true, block([1, 64, 1])).unwrap();
    assert_eq!(held.item.as_ref(), "minecraft:stone");
    // A replacement where vanilla has nothing to pick (air).
    let held = click(&mut game, "replace", true, block([1, 66, 1])).unwrap();
    assert_eq!((held.item.as_ref(), held.count), ("minecraft:diamond", 3));
    // Without infinite materials a replacement gives nothing.
    assert_eq!(click(&mut game, "replace", false, block([1, 64, 1])), None);
    // An entity pick asks too.
    let cow = game.res.mob_types().get("minecraft:cow").unwrap().clone();
    game.mobs.push(Mob::new(
        7,
        cow,
        horizon_core::geometry::Vec3::new(1.5, 64.0, 1.5),
        0.0,
    ));
    let entity = S::PickItemFromEntity(play::PickItemFromEntity {
        id: 7,
        include_data: true,
    });
    assert_eq!(click(&mut game, "cancel", true, entity), None);
    // Past the per-tick budget the pick is refused.
    for _ in 0..horizon_mods::PICK_CALLS_PER_PLAYER_TICK {
        click(&mut game, "Sam", true, block([1, 64, 1]));
    }
    assert_eq!(click(&mut game, "Sam", true, block([1, 64, 1])), None);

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
    assert!(lines[0].contains("minecraft:stone"), "{lines:?}");
    assert!(
        lines.iter().any(|l| l.contains("minecraft:cow")),
        "{lines:?}"
    );
}

/// API 115: the boxes turn with the head and swing with the walk.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn box_motions_move_the_drawn_boxes() {
    let mut game = client_game();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let path = package("client-register-extra-motion", None);
    game.mods.mods = horizon_mods::Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&path),
        |_| true,
        |_| false,
    );
    fs::remove_file(path).unwrap();
    let at = horizon_core::geometry::Vec3::new(8.5, 200.0, 8.5);
    let camera = glam::DVec3::new(8.5, 200.0, 8.5);
    let draw = |game: &mut Game<'static>, yaw: f32, pitch: f32, walk: f32| {
        let kind = game.res.mob_types().get("minecraft:cow").unwrap().clone();
        let mut mob = Mob::new(7, kind, at, 0.0);
        (mob.head_yaw, mob.previous_head_yaw) = (yaw, yaw);
        (mob.head_pitch, mob.previous_head_pitch) = (pitch, pitch);
        (mob.limb_speed, mob.previous_limb_speed) = (walk, walk);
        // The drawn walk position is one speed behind at partial 0.
        mob.limb_position = walk;
        game.mobs.clear();
        game.mobs.push(mob);
        let mut out: Vec<Vertex> = Vec::new();
        game.mob_geometry(camera, 0.0, &mut out);
        // Two boxes of six quads; the centre of each.
        let centre = |v: &[Vertex]| {
            v.iter()
                .map(|v| glam::Vec3::from(v.pos))
                .sum::<glam::Vec3>()
                / v.len() as f32
        };
        let half = out.len() / 2;
        [centre(&out[..half]), centre(&out[half..])]
    };
    let close = |a: glam::Vec3, x: f32, y: f32, z: f32| {
        assert!(a.distance(glam::Vec3::new(x, y, z)) < 1e-3, "{a:?}");
    };
    let [head, leg] = draw(&mut game, 0.0, 0.0, 0.0);
    close(head, 0.0, 0.25, 0.5);
    close(leg, 0.0, 0.25, 0.5);
    // Yaw 90 from a body facing +z looks toward -x, as entity yaw does.
    close(draw(&mut game, 90.0, 0.0, 0.0)[0], -0.5, 0.25, 0.0);
    // Pitch 90 looks down: ahead goes below the pivot, below goes behind it.
    close(draw(&mut game, 0.0, 90.0, 0.0)[0], 0.0, 0.0, -0.25);
    // At walk position 0 the leg is at its full 80 degrees times the speed.
    let [_, leg] = draw(&mut game, 0.0, 0.0, 1.0);
    let (s, c) = 80_f32.to_radians().sin_cos();
    close(leg, 0.0, 0.5 - 0.25 * c, 0.5 - 0.25 * s);
}

/// API 118: a face shows its part of the sprite, and no face the atlas beside it.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn box_faces_pick_their_part_of_the_sprite() {
    let mut game = client_game();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let path = package("client-register-extra-faces", None);
    game.mods.mods = horizon_mods::Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&path),
        |_| true,
        |_| false,
    );
    fs::remove_file(path).unwrap();
    let at = horizon_core::geometry::Vec3::new(8.5, 200.0, 8.5);
    let kind = game.res.mob_types().get("minecraft:cow").unwrap().clone();
    game.mobs.push(Mob::new(7, kind, at, 0.0));
    let mut out: Vec<Vertex> = Vec::new();
    game.mob_geometry(glam::DVec3::new(8.5, 200.0, 8.5), 0.0, &mut out);
    assert_eq!(out.len(), 24);

    let sprite = game.gui.atlas.sprites["block/stone"];
    // The part of the sprite (0 to 1) a vertex shows.
    let part = |v: &Vertex| {
        [
            (v.uv[0] - sprite.u0) / (sprite.u1 - sprite.u0),
            (v.uv[1] - sprite.v0) / (sprite.v1 - sprite.v0),
        ]
    };
    for v in &out {
        let uv = part(v);
        assert!(uv.iter().all(|c| (-1e-4..=1.0001).contains(c)), "{uv:?}");
    }
    let face = |on: &dyn Fn(&Vertex) -> bool| -> Vec<&Vertex> {
        let i = (0..6)
            .find(|i| out[i * 4..i * 4 + 4].iter().all(on))
            .unwrap();
        out[i * 4..i * 4 + 4].iter().collect()
    };
    // South is ahead (+z): seen from there +x is on the right, mirrored to u 0.
    for v in face(&|v| (v.pos[2] - 0.25).abs() < 1e-4) {
        let u = if v.pos[0] > 0.0 { 0.0 } else { 1.0 };
        assert!((part(v)[0] - u).abs() < 1e-3, "{:?} {:?}", v.pos, part(v));
    }
    let up = face(&|v| (v.pos[1] - 1.5).abs() < 1e-4);
    let max = |axis: usize| up.iter().map(|v| part(v)[axis]).fold(0.0, f32::max);
    assert!((max(0) - 0.25).abs() < 1e-3 && (max(1) - 0.5).abs() < 1e-3);
    // North has none: 8 by 24 texels from the top left, no taller than the sprite.
    let north = face(&|v| (v.pos[2] + 0.25).abs() < 1e-4);
    let max = |axis: usize| north.iter().map(|v| part(v)[axis]).fold(0.0, f32::max);
    assert!((max(0) - 0.5).abs() < 1e-3 && (max(1) - 1.0).abs() < 1e-3);
}

/// API 115: a replacement keeps its components.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn pick_replacements_keep_their_components() {
    let path = package("server-pick-item-stack", None);
    let mut game = server_game_with(ExecutionRole::IntegratedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let click = |game: &mut Game<'static>, name: &str, creative: bool, held: Option<ItemStack>| {
        let mut host = super::lan::LanHost::engine_test_host(true);
        let _rx = host.connect_engine_test_guest(1, name, 2);
        let guest = &mut host.hub.guests[0];
        guest.position = [1.5, 64.0, 3.0];
        guest.game_mode = i32::from(creative);
        guest.inventory.iter_mut().for_each(|s| *s = None);
        guest.inventory[3] = held;
        guest.selected = 0;
        let packet = S::PickItemFromBlock(play::PickItemFromBlock {
            pos: [1, 64, 1],
            include_data: false,
        });
        game.lan_guest_packet(&mut host, 1, packet);
        let guest = &host.hub.guests[0];
        guest.inventory[guest.selected].clone()
    };
    let damage = |s: Option<ItemStack>| {
        let s = s.unwrap();
        assert_eq!(s.item.as_ref(), "minecraft:diamond_sword");
        s.damage
    };
    assert_eq!(damage(click(&mut game, "Alex", true, None)), 5);
    assert_eq!(damage(click(&mut game, "plain", true, None)), 0);
    assert_eq!(damage(click(&mut game, "huge", true, None)), 0);
    // Bytes that do not decode leave vanilla's result: nothing for air.
    assert_eq!(click(&mut game, "garbage", true, None), None);
    // Survival selects only a held stack with the same components.
    let plain = ItemStack::new("minecraft:diamond_sword", 1);
    assert_eq!(click(&mut game, "Alex", false, Some(plain.clone())), None);

    let damaged = ItemStack {
        damage: 5,
        ..plain
    };
    assert_eq!(damage(click(&mut game, "Alex", false, Some(damaged))), 5);
}

/// API 123: only a player told to wear the item has its boxes.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn worn_layers_draw_on_their_wearer() {
    let mut game = client_game();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let path = package("client-worn-layers", None);
    game.mods.mods = horizon_mods::Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&path),
        |_| true,
        |_| false,
    );
    fs::remove_file(path).unwrap();
    let at = horizon_core::geometry::Vec3::new(8.5, 200.0, 8.5);
    let kind = game.res.player_type().clone().unwrap();
    let mob = Mob::new(7, kind, at, 0.0);
    let draw = |game: &Game<'static>, name: &str| {
        let who = super::native_mob_draw::NativePlayerRender { name, local: false };
        let mut out: Vec<Vertex> = Vec::new();
        let camera = glam::DVec3::new(8.5, 200.0, 8.5);
        game.mod_mob_layer_geometry(&mob, Some(who), 0.0, camera, 0, &mut out);
        out
    };
    assert!(draw(&game, "Ann").is_empty());
    let now = [("Ann".to_owned(), vec!["minecraft:diamond".to_owned()])].into();
    for bytes in horizon_mods::wearables_sync::worn_changes(&Default::default(), &now) {
        horizon_mods::wearables_sync::apply_worn(&mut game.mods.worn, &bytes).unwrap();
    }
    let out = draw(&game, "Ann");
    assert_eq!(out.len(), 48);
    assert!(out.iter().any(|v| (v.pos[1] - 2.25).abs() < 1e-4), "the hat's top");
    assert!(draw(&game, "Bob").is_empty());
}

/// API 123: a guest's keys reach the server mod, its velocity reaches the
/// guest, and other clients are told what each player wears.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn player_movement_and_worn_items_reach_mods_and_guests() {
    use horizon_client::lan::Out;
    let path = package("server-player-movement", None);
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let mut host = super::lan::LanHost::engine_test_host(true);
    let _ann = host.connect_engine_test_guest(1, "Ann", 2);
    let bob = host.connect_engine_test_guest(2, "Bob", 2);
    for g in &mut host.hub.guests {
        g.brand = "horizon".into();
        g.on_ground = true;
        g.input = 0;
    }
    host.hub.guests[0].inventory[0] = Some(ItemStack::new("minecraft:diamond", 1));
    for conn in [1, 2] {
        game.as_guest(&mut host, conn, |_| ()).unwrap();
    }
    game.lan = Some(host);
    // Ann's keys and ground for one tick; her server velocity after it.
    let tick = |game: &mut Game<'static>, on_ground: bool, input: u8| {
        let g = &mut game.lan.as_mut().unwrap().hub.guests[0];
        g.on_ground = on_ground;
        g.input = input;
        g.known_movement = [0.2, -0.4, 0.1];
        let motion = g.motion.as_mut().unwrap();
        motion.velocity = horizon_core::geometry::Vec3::ZERO;
        motion.health.sync_velocity = false;
        game.tick_server_mods();
        let g = &game.lan.as_ref().unwrap().hub.guests[0];
        let motion = g.motion.as_ref().unwrap();
        let v = motion.velocity;
        (motion.health.sync_velocity, [v.x, v.y, v.z])
    };
    let still = (false, [0.0; 3]);
    assert_eq!(game.mods.mods.entries()[0].status, horizon_mods::Status::Running);
    const JUMP: u8 = 16;
    assert_eq!(tick(&mut game, true, 0), still);
    assert_eq!(tick(&mut game, true, JUMP), still, "a jump from the ground is the game's");
    assert_eq!(tick(&mut game, false, JUMP), still, "still held");
    assert_eq!(tick(&mut game, false, 0), still);
    assert_eq!(tick(&mut game, false, JUMP), (true, [0.2, 0.5, 0.1]), "the second jump");
    assert_eq!(tick(&mut game, false, 0), still);
    assert_eq!(tick(&mut game, false, JUMP), still, "one a flight");

    // Bob was told once that Ann wears the diamond, and that she left.
    let ann_wears = |list: &str| format!("[\"Ann\",[{list}]]");
    let worn = |rx: &std::sync::mpsc::Receiver<Out>| -> Vec<String> {
        rx.try_iter()
            .flat_map(|out| match out {
                Out::Packet(p) => vec![p],
                Out::Packets(list) => list,
                Out::Disconnect(_) => vec![],
            })
            .filter_map(|p| {
                let text = String::from_utf8_lossy(&p).into_owned();
                let (_, message) = text.split_once("horizon:worn")?;
                Some(message.to_owned())
            })
            .collect()
    };
    assert_eq!(worn(&bob), [ann_wears("\"minecraft:diamond\"")]);
    game.lan.as_mut().unwrap().hub.guests.remove(0);
    game.tick_server_mods();
    assert_eq!(worn(&bob), [ann_wears("")]);
}
