use super::{Audio, Game, Options, Progress, Settings, load_resources};
use horizon_client::{
    first_person::Hand,
    hud::HudBatch,
    mod_api::NativeScreenView,
    text::Text,
};
use horizon_mods::{Package, Status, manifest::componentize};
use std::{fs, sync::Arc};

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

/// A client game with the real UI atlas and item models (needs
/// HORIZON_TEST_RESOURCES).
fn client_game() -> Game<'static> {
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

fn load_mod(game: &mut Game<'static>) {
    let fixture = "fixtures/ports/client-screen-input";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path = std::env::temp_dir().join(format!(
        "client-screen-input-{}.hmod",
        std::process::id()
    ));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    game.mods.mods = horizon_mods::Mods::load_for(
        horizon_mods::Runs::Client,
        std::slice::from_ref(&path),
        |_| true,
        |_| false,
    );
    fs::remove_file(path).unwrap();
    assert_eq!(game.mods.mods.entries()[0].status, Status::Running);
    assert!(game.mods.mods.wants_client_screen_input());
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn screen_input108_engine_call_sites_deliver_and_cancel() {
    let mut game = client_game();
    load_mod(&mut game);
    let title = Text::literal("Chest");
    let view = NativeScreenView {
        id: "inventory",
        menu: Some("minecraft:generic_9x3"),
        title: Some(&title),
        rect: [10.0, 20.0, 176.0, 166.0],
        slots: 27,
        mouse: [42.0, 84.0],
        partial_tick: 0.25,
    };

    // Key pressed at the engine hook: cancelled X, allowed Y, full view for V.
    let mut canceled = false;
    game.native_screen_key_pressed_pre(&view, "key.keyboard.x", false, 1, &mut canceled);
    assert!(canceled);
    canceled = false;
    game.native_screen_key_pressed_pre(&view, "key.keyboard.y", false, 1, &mut canceled);
    assert!(!canceled);
    canceled = false;
    game.native_screen_key_pressed_pre(&view, "key.keyboard.v", false, 0, &mut canceled);
    assert!(canceled);
    let mut wrong = view;
    wrong.title = None;
    canceled = false;
    game.native_screen_key_pressed_pre(&wrong, "key.keyboard.v", false, 0, &mut canceled);
    assert!(!canceled);

    // Key released.
    canceled = false;
    game.native_screen_key_released_pre(&view, "key.keyboard.x", 1, &mut canceled);
    assert!(canceled);
    canceled = false;
    game.native_screen_key_released_pre(&view, "key.keyboard.y", 1, &mut canceled);
    assert!(!canceled);

    // Character typed.
    canceled = false;
    game.native_screen_char_typed_pre(&view, 'q', 1, &mut canceled);
    assert!(canceled);
    canceled = false;
    game.native_screen_char_typed_pre(&view, 'w', 1, &mut canceled);
    assert!(!canceled);

    // Mouse press and release.
    canceled = false;
    game.native_screen_mouse_button_pressed_pre(&view, 1, 1, &mut canceled);
    assert!(canceled);
    canceled = false;
    game.native_screen_mouse_button_pressed_pre(&view, 0, 1, &mut canceled);
    assert!(!canceled);
    canceled = false;
    game.native_screen_mouse_button_released_pre(&view, 1, 1, &mut canceled);
    assert!(canceled);
    canceled = false;
    game.native_screen_mouse_button_released_pre(&view, 0, 1, &mut canceled);
    assert!(!canceled);

    // Mouse drag and scroll.
    canceled = false;
    game.native_screen_mouse_dragged_pre(&view, 0, [2.0, -3.0], 1, &mut canceled);
    assert!(canceled);
    canceled = false;
    game.native_screen_mouse_dragged_pre(&view, 1, [2.0, -3.0], 1, &mut canceled);
    assert!(!canceled);
    canceled = false;
    game.native_screen_mouse_scrolled_pre(&view, [0.0, 1.0], 1, &mut canceled);
    assert!(canceled);
    canceled = false;
    game.native_screen_mouse_scrolled_pre(&view, [0.0, -1.0], 1, &mut canceled);
    assert!(!canceled);

    // Interaction key: attack cancelled without swing, use cancelled with
    // swing, pick allowed. Through the engine `native_interaction` site.
    assert_eq!(game.native_interaction(0, Hand::Main), Some(false));
    assert_eq!(game.native_interaction(1, Hand::Main), Some(true));
    assert_eq!(game.native_interaction(2, Hand::Main), None);

    // HUD layer cancel through the engine's `gui_layer` wrapper: the hidden
    // layer does not draw, an allowed one draws.
    let mut batch = HudBatch::new([800, 600]);
    let mut drawn = false;
    let out = game.gui_layer("minecraft:crosshair", &mut batch, |_, _| {
        drawn = true;
        7
    });
    assert_eq!(out, None);
    assert!(!drawn);
    let out = game.gui_layer("minecraft:hotbar", &mut batch, |_, _| {
        drawn = true;
        7
    });
    assert_eq!(out, Some(7));
    assert!(drawn);

    // A trap stops the mod through the stop path; vanilla continues and
    // later events reach no callback.
    canceled = false;
    game.native_screen_key_pressed_pre(&view, "key.keyboard.z", false, 0, &mut canceled);
    assert!(!canceled);
    assert!(matches!(&game.mods.mods.entries()[0].status, Status::Failed(_)));
    assert!(!game.mods.mods.wants_client_screen_input());
    canceled = false;
    game.native_screen_key_pressed_pre(&view, "key.keyboard.x", false, 0, &mut canceled);
    assert!(!canceled);
    let mut batch = HudBatch::new([800, 600]);
    let out = game.gui_layer("minecraft:crosshair", &mut batch, |_, _| 7);
    assert_eq!(out, Some(7));
}
