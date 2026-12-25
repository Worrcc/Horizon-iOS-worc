use super::{
    Audio, Game, Options, Progress, Screen, Settings, event_loop::EventLoopCtl, load_resources,
};
use horizon_client::{
    first_person::Hand,
    hud::HudBatch,
    mod_api::NativeScreenView,
    options_ui::Page,
    osk,
    text::Text,
    title::{Mode, Title},
};
use horizon_mods::{Package, Status, manifest::componentize};
use std::{fs, sync::Arc};
use winit::{
    event::{DeviceId, ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent},
    event_loop::ControlFlow,
    keyboard::{KeyCode, ModifiersState},
    window::WindowId,
};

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
    load_mod_with(game, "");
}

/// The fixture with one more (experimental) capability.
fn load_mod_with(game: &mut Game<'static>, capability: &str) {
    // The tests run in parallel: a file of its own for each load.
    static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let fixture = "fixtures/ports/client-screen-input";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml"))
            .unwrap()
            .replace("[\"", &format!("[{capability}\""));
    let path = std::env::temp_dir().join(format!(
        "client-screen-input-{}-{}.hmod",
        std::process::id(),
        LOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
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
    assert!(matches!(
        &game.mods.mods.entries()[0].status,
        Status::Failed(_)
    ));
    assert!(!game.mods.mods.wants_client_screen_input());
    canceled = false;
    game.native_screen_key_pressed_pre(&view, "key.keyboard.x", false, 0, &mut canceled);
    assert!(!canceled);
    let mut batch = HudBatch::new([800, 600]);
    let out = game.gui_layer("minecraft:crosshair", &mut batch, |_, _| 7);
    assert_eq!(out, Some(7));
}

struct TestLoop;
impl EventLoopCtl for TestLoop {
    fn exit(&self) {}
    fn set_control_flow(&self, _: ControlFlow) {}
}

/// `client_game` with no window or renderer, as `--headless` runs it, and the
/// fixture mod.
fn headless_game() -> Game<'static> {
    let mut game = client_game();
    game.options.headless = true;
    load_mod(&mut game);
    game
}

fn running(game: &Game<'_>) -> bool {
    game.mods.mods.entries()[0].status == Status::Running
}

fn new_world_screen(game: &mut Game<'_>) {
    let mut title = Title::new(
        std::env::temp_dir().join("t42-no-saves"),
        &game.options.resources,
    );
    title.mode = Mode::Create {
        name: String::new(),
        seed: String::new(),
        creative: false,
        focus: 0,
        options: Default::default(),
    };
    game.title = Some(title);
}

fn world_name(game: &Game<'_>) -> String {
    match &game.title.as_ref().unwrap().mode {
        Mode::Create { name, .. } => name.clone(),
        mode => panic!("{}", mode.id()),
    }
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn screen_input108_hears_the_title_text_boxes() {
    let mut game = headless_game();
    new_world_screen(&mut game);
    // The window's key text, which the title's key path types in place.
    assert_eq!(game.key_text_in_place(Some("q")), None);
    assert_eq!(game.key_text_in_place(Some("w")).as_deref(), Some("w"));
    assert_eq!(
        game.key_text_in_place(Some("\u{8}")).as_deref(),
        Some("\u{8}")
    );
    assert_eq!(game.key_text_in_place(None), None);
    // The on-screen keyboard and the input method into the world's name.
    game.osk_output(osk::Output::Text("aqb".into()));
    assert_eq!(world_name(&game), "ab");
    game.osk_output(osk::Output::Backspace);
    assert_eq!(world_name(&game), "a");
    // A cancelled press's characters still type.
    game.type_chars_into_screen("c").unwrap();
    assert_eq!(world_name(&game), "ac");
    assert!(running(&game));
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn screen_input108_hears_the_control_sockets_key_releases() {
    let mut game = headless_game();
    game.screen = Screen::Paused;
    game.replay_line("key x tap", &TestLoop);
    game.replay_line("key x up", &TestLoop);
    game.replay_line("key k down", &TestLoop);
    assert!(running(&game), "a press of K is allowed");
    game.replay_line("key k up", &TestLoop);
    assert!(!running(&game), "the release of K was delivered");

    load_mod(&mut game);
    game.replay_line("key k tap", &TestLoop);
    assert!(!running(&game), "a tap's release too");
    assert!(game.keys.is_empty() && game.physical_keys.is_empty());
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn screen_input108_hears_the_controller_but_not_the_keyboards_focus() {
    let click = |state| WindowEvent::MouseInput {
        device_id: DeviceId::dummy(),
        state,
        button: MouseButton::Left,
    };
    let wheel = || WindowEvent::MouseWheel {
        device_id: DeviceId::dummy(),
        delta: MouseScrollDelta::LineDelta(0.0, -1.0),
        phase: TouchPhase::Moved,
    };
    let mut game = headless_game();
    game.screen = Screen::Paused;
    let events = [click(ElementState::Pressed), click(ElementState::Released)];
    for event in events {
        game.modifiers = ModifiersState::ALT | ModifiersState::SUPER;
        // A click the keyboard's focus makes: its key was heard already.
        game.pad.menu.keyboard = true;
        game.pad_synthetic_event(&TestLoop, WindowId::dummy(), event.clone());
        assert!(running(&game), "{event:?}");
        game.pad.menu.keyboard = false;
        game.pad_synthetic_event(&TestLoop, WindowId::dummy(), event.clone());
        assert!(!running(&game), "{event:?}");
        load_mod(&mut game);
        game.screen = Screen::Paused;
    }
    // The stick's scroll is heard after the keyboard's focus too; a focus
    // step that scrolls its list is not.
    game.modifiers = ModifiersState::ALT | ModifiersState::SUPER;
    game.pad.menu.keyboard = true;
    game.pad.menu.step_scroll = true;
    game.pad_synthetic_event(&TestLoop, WindowId::dummy(), wheel());
    assert!(running(&game));
    game.pad.menu.step_scroll = false;
    game.pad_synthetic_event(&TestLoop, WindowId::dummy(), wheel());
    assert!(!running(&game));
    load_mod(&mut game);
    game.pad.menu.keyboard = false;
    game.modifiers = ModifiersState::empty();

    // A drag with the pad's A held, on a screen where a cancel counts.
    game.screen = Screen::Stats;
    game.cursor = (30.0, 30.0);
    game.pad.menu.synthetic = true;
    assert!(!game.screen_mouse_dragged((20.0, 20.0)), "nothing held");
    game.pad.menu.held = [true, false];
    assert!(game.screen_mouse_dragged((20.0, 20.0)));
    game.pad.menu.synthetic = false;
    game.pad.menu.held = [false; 2];

    // B does what Escape does, so a cancelled Escape stops it.
    game.pad_back().unwrap();
    assert!(game.screen == Screen::Stats);
    game.mods.mods = Default::default();
    game.pad_back().unwrap();
    assert!(game.screen == Screen::Paused);
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn screen_input108_a_paused_worlds_frames_keep_the_hud() {
    let mut game = headless_game();
    // The game tick stands still while paused, but frames go on: before, some
    // twenty of them spent the layer budget and hid the HUD.
    let mut batch = HudBatch::new([1280, 720]);
    for frame in 0..300 {
        game.hud([1280, 720]);
        let hotbar = game.gui_layer("minecraft:hotbar", &mut batch, |_, _| ());
        assert!(hotbar.is_some(), "frame {frame}");
    }
    assert!(running(&game));
}

/// The fixture cancels all of these on any other screen.
fn assert_input_passes(game: &mut Game<'_>, id: &str) {
    let owned = game.owned_screen_view_now().unwrap();
    let view = owned.view();
    assert_eq!(view.id, id);
    let mut canceled = false;
    game.native_screen_key_released_pre(&view, "key.keyboard.x", 0, &mut canceled);
    game.native_screen_mouse_button_pressed_pre(&view, 1, 0, &mut canceled);
    game.native_screen_mouse_button_released_pre(&view, 1, 0, &mut canceled);
    game.native_screen_mouse_dragged_pre(&view, 0, [1.0, 1.0], 0, &mut canceled);
    game.native_screen_mouse_scrolled_pre(&view, [0.0, 1.0], 0, &mut canceled);
    // The controller's own route.
    game.mod_screen_mouse_button_pressed(&view, 1, 0, &mut canceled);
    game.mod_screen_mouse_button_released(&view, 1, 0, &mut canceled);
    game.mod_screen_mouse_scrolled(&view, [0.0, 1.0], 0, &mut canceled);
    assert!(!canceled, "{id}");
    for key in [KeyCode::KeyX, KeyCode::Escape] {
        assert!(!game.screen_key_pressed(key, false), "{id} {key:?}");
    }
    assert_eq!(game.screen_text_typed("q").as_deref(), Some("q"), "{id}");
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn screen_input108_cannot_block_the_way_to_the_mods_page() {
    let mut game = headless_game();
    // From the pause menu, and back out with the controller and the socket.
    game.screen = Screen::Paused;
    assert_input_passes(&mut game, "paused");
    game.open_options(false);
    assert_input_passes(&mut game, "options");
    game.ui.options.show(Page::Mods);
    assert_input_passes(&mut game, "options");
    game.screen = Screen::Mod;
    assert_input_passes(&mut game, "mod");
    game.screen = Screen::Paused;
    game.pad_back().unwrap();
    assert!(game.screen == Screen::Playing, "B leaves the pause menu");
    game.screen = Screen::Paused;
    game.replay_line("key escape tap", &TestLoop);
    assert!(game.screen == Screen::Playing, "Escape leaves it too");

    // From the title screen.
    new_world_screen(&mut game);
    assert!(
        game.screen_key_pressed(KeyCode::KeyX, false),
        "not on the way"
    );
    game.title.as_mut().unwrap().mode = Mode::Main;
    assert_input_passes(&mut game, "title");
    game.open_options(true);
    game.ui.options.show(Page::Mods);
    assert_input_passes(&mut game, "options");

    // The mod still hears it all: this release traps.
    assert!(running(&game));
    game.screen_key_released(KeyCode::KeyK);
    assert!(!running(&game));
}

/// API 83's close and press are Escape and a click: they must not reach the
/// Mods page either, nor what leads to it from the title.
#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn screens83_cannot_close_or_press_the_mods_page() {
    use super::mods::PendingModScreen;
    let mut game = headless_game();
    load_mod_with(&mut game, "\"screens\", ");
    let close = |game: &mut Game<'static>| {
        game.mods.screen_actions = vec![
            PendingModScreen::Press {
                screen: "options".into(),
                widget: 0,
            },
            PendingModScreen::Close {
                screen: "options".into(),
            },
        ];
        game.apply_mod_screen_actions(&TestLoop);
    };
    // Over the title: Options' first page and Mods.
    new_world_screen(&mut game);
    game.title.as_mut().unwrap().mode = Mode::Main;
    game.open_options(true);
    assert!(game.mod_screen_snapshot().is_none());
    close(&mut game);
    assert!(game.screen == Screen::Options);
    game.ui.options.show(Page::Mods);
    close(&mut game);
    assert!(game.screen == Screen::Options && game.ui.options.page() == Page::Mods);

    // In a world the Mods page stays too, and mods still see the other pages.
    game.title = None;
    game.open_options(false);
    game.ui.options.show(Page::Mods);
    assert!(game.mod_screen_snapshot().is_none());
    close(&mut game);
    assert!(game.screen == Screen::Options && game.ui.options.page() == Page::Mods);
    game.open_options(false);
    assert_eq!(game.mod_screen_snapshot().unwrap().id, "options");
    // Mods read the pause and Options menus but cannot close them.
    close(&mut game);
    assert!(game.screen == Screen::Options);
    game.screen = Screen::Paused;
    close(&mut game);
    assert!(game.screen == Screen::Paused);
}
