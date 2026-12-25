use super::{
    Audio, Game, Hit, Options, Progress, Settings, client_view::FRAME_ITEMS_ASKED, load_resources,
};
use horizon_client::{chunk::Chunk, entities::ItemFrame, hud::HudBatch, items::ItemStack};
use horizon_mods::{Package, manifest::componentize};
use std::{fs, sync::Arc};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

/// A client game with the real UI atlas and item models: a server's are empty.
pub(super) fn client_game() -> Game<'static> {
    let root = std::path::PathBuf::from(
        std::env::var_os("HORIZON_TEST_RESOURCES").expect("prepared resources"),
    );
    let settings = Settings::default();
    let loaded = load_resources(
        root.clone(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        false,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    let res: &'static Arc<_> = Box::leak(Box::new(loaded.resources.clone()));
    let mut game = Game::new(
        res,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&root),
        None,
    )
    .unwrap();
    game.title = None;
    game
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn client_view_engine_call_sites_apply_mod_decisions() {
    let fixture = "fixtures/ports/client-view-events";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!("client-view-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = client_game();
    game.mods.mods = horizon_mods::Mods::load_for(
        horizon_mods::Runs::Client,
        std::slice::from_ref(&path),
        |_| true,
        |_| false,
    );
    fs::remove_file(path).unwrap();
    assert!(game.mods.mods.wants_client_view());
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));

    // Camera: mods turn it before the third-person pull-back, so it orbits. In
    // the open above the chunk, nothing shortens the pull-back.
    let at = horizon_core::geometry::Vec3::new(8.5, 200.0, 8.5);
    game.player = Some(super::PlayerMotion::new(game.motion, at).unwrap());
    game.camera_type = super::perspective::CameraType::ThirdPersonBack;
    game.yaw = 0.0;
    game.pitch = 0.0;
    let (turned, yaw, pitch) = game.camera_view(1.0).unwrap();
    assert_eq!(game.mod_camera_roll, Some(30.0));
    assert_eq!(game.view.eye_rotation[0] + 10.0, yaw);
    assert_eq!(game.view.eye_rotation[1] + 5.0, pitch);
    let back = turned - glam::DVec3::from_array(game.view.eye);
    let look = glam::DVec3::new(
        -f64::from(yaw.to_radians().sin() * pitch.to_radians().cos()),
        -f64::from(pitch.to_radians().sin()),
        f64::from(yaw.to_radians().cos() * pitch.to_radians().cos()),
    );
    assert!(back.normalize().abs_diff_eq(-look, 1e-3), "{back} {look}");

    // Fog.
    let environment = game.dim_environment();
    let sky = environment.sample(game.view_day_time(), None, None);
    let atmosphere = game.atmosphere_blend();
    let fog = game.frame_fog(
        glam::DVec3::new(0.5, 80.0, 0.5),
        &sky,
        0,
        [0.0; 3],
        &atmosphere,
    );
    assert_eq!(fog.color[..3], [0.25, 0.5, 0.75]);
    assert_eq!(
        (
            fog.environmental_start,
            fog.render_distance_end,
            fog.cloud_end
        ),
        (1.0, 4.0, 6.0)
    );

    // Block outline.
    game.ui.hide_gui = false;
    let pos = [1, 64, 1];
    game.forced_hit = Some(Hit {
        pos,
        face: [0, 1, 0],
        point: [1.5, 65.0, 1.5],
    });
    for (block, shown) in [("minecraft:stone", false), ("minecraft:dirt", true)] {
        let state = game.pack.assets.registry.default_state(block).unwrap();
        game.world.set(pos[0], pos[1], pos[2], state).unwrap();
        assert_eq!(game.outline_hit(0.5).is_some(), shown, "{block}");
    }

    // Item frames: the diamond is hidden, the frame is not; past the cap the
    // game stops asking and draws as vanilla.
    let frame = |item: Option<&str>| ItemFrame {
        pos: [1, 80, 1],
        facing: 2,
        item: item.map(|i| ItemStack::new(i, 1)),
        id: 7,
        glow: false,
        rotation: 0,
        drop_chance: 1.0,
        fixed: false,
        invisible: false,
        check_interval: 0,
        custom_name: None,
    };
    let mut drawn = |frames: Vec<ItemFrame>| {
        game.item_frames = frames;
        let mut out = Vec::new();
        game.frame_geometry(glam::DVec3::new(1.5, 80.5, -2.0), &mut out);
        out.len()
    };
    let empty = drawn(vec![frame(None)]);
    assert!(empty > 0);
    assert_eq!(drawn(vec![frame(Some("minecraft:diamond"))]), empty);
    let stick = drawn(vec![frame(Some("minecraft:stick"))]);
    assert!(stick > empty);
    let many = vec![frame(Some("minecraft:diamond")); FRAME_ITEMS_ASKED + 1];
    assert!(drawn(many) > empty * (FRAME_ITEMS_ASKED + 1));

    // Tooltips: stack and text paths.
    let tooltip = |item: &str| ItemStack::new(item, 1);
    let mut batch = HudBatch::new([800, 600]);
    game.draw_stack_tooltip(&mut batch, &tooltip("minecraft:diamond"), 100.0, 100.0);
    assert!(batch.vertices.is_empty());
    game.draw_stack_tooltip(&mut batch, &tooltip("minecraft:stick"), 100.0, 100.0);
    assert!(!batch.vertices.is_empty());
    let mut batch = HudBatch::new([800, 600]);
    game.draw_tooltip_lines(&mut batch, &[("text", u32::MAX)], 100.0, 100.0);
    let background = horizon_client::hud::rgba(0x11, 0x22, 0x33, 0xff);
    assert!(batch.vertices.iter().any(|v| v.color == background));

    // A widget's tooltip (F3+F6's Text Scale button), through the frame's own
    // drawing: recoloured, then hidden with the pointer in the top left pixels
    // of the screen, which this fixture vetoes.
    game.toggle_debug_options();
    let size = [800, 600];
    let mut asked = 0;
    for y in 0..38 {
        for x in 0..50 {
            game.cursor = (x as f32 * 8.0, y as f32 * 8.0);
            let batch = game.hud(size);
            assert!(batch.held_tooltips.is_some_and(|held| held.is_empty()));
            asked += usize::from(batch.vertices.iter().any(|v| v.color == background));
        }
    }
    assert!(
        asked > 0,
        "the hovered button's tooltip took the mod's colour"
    );
    let tip = [horizon_client::text::Text::literal("tip")];
    for (at, shown) in [((100.0, 100.0), true), ((1.0, 1.0), false)] {
        let mut batch = game.gui_batch(size);
        horizon_client::ui::tooltip(&mut batch, &game.gui.atlas, &tip, at);
        assert!(batch.vertices.is_empty(), "held for the mods");
        game.draw_held_tooltips(&mut batch);
        assert_eq!(!batch.vertices.is_empty(), shown, "{at:?}");
    }
    // Without a listening mod it draws at once, in vanilla's own sprites.
    game.mods.mods = Default::default();
    let mut batch = game.gui_batch(size);
    horizon_client::ui::tooltip(&mut batch, &game.gui.atlas, &tip, (1.0, 1.0));
    assert!(!batch.vertices.is_empty());
    assert!(!batch.vertices.iter().any(|v| v.color == background));
}
