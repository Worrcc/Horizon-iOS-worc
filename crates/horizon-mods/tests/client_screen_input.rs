//! API 108: client screen, input and HUD layer callbacks (`client-screen-input`)
//! through real SDK components and the runtime host.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    Mods, Output, Runs, SCREEN_INPUT_NO_CANCEL, SCREEN_INPUT_NOISY_CALLS_PER_PLAYER_TICK,
    SCREEN_INPUT_VETO_CALLS_PER_PLAYER_TICK, ScreenInputView, Status, api_level,
    manifest::componentize,
};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const FIXTURE: &str = "fixtures/ports/client-screen-input";

fn components() -> &'static [Vec<u8>; 2] {
    static BUILT: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    BUILT.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join("target"));
        let target = std::path::absolute(target).unwrap();
        let output = Command::new(env!("CARGO"))
            .current_dir(root.join(FIXTURE))
            .env("CARGO_TARGET_DIR", &target)
            .args([
                "build",
                "--offline",
                "--release",
                "--target",
                "wasm32-unknown-unknown",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let core = fs::read(
            target.join("wasm32-unknown-unknown/release/port_client_screen_input.wasm"),
        )
        .unwrap();
        // Re-encode the same guest without the client-screen-input export.
        let (module, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world]
            .exports
            .retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-screen-input"))
            });
        let mut old = module.unwrap();
        wit_component::embed_component_metadata(
            &mut old,
            &metadata.resolve,
            metadata.world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        [componentize(&core).unwrap(), componentize(&old).unwrap()]
    })
}

fn load(old: bool, allowed: bool) -> Mods {
    static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "horizon-screen-input108-{}-{}",
        std::process::id(),
        LOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    let manifest = include_str!("../../../fixtures/ports/client-screen-input/horizon-mod.toml");
    let manifest = if allowed {
        manifest.to_owned()
    } else {
        format!(
            "{}capabilities = []\n",
            manifest.split_once("capabilities").unwrap().0
        )
    };
    fs::write(dir.join("horizon-mod.toml"), manifest).unwrap();
    fs::write(dir.join("mod.wasm"), &components()[usize::from(old)]).unwrap();
    let mods = Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&dir),
        |_| true,
        |_| false,
    );
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods
}

fn view() -> ScreenInputView {
    ScreenInputView {
        id: "inventory".into(),
        menu: Some("minecraft:generic_9x3".into()),
        title: Some("Chest".into()),
        rect: [10.0, 20.0, 176.0, 166.0],
        slots: 27,
        mouse: [42.0, 84.0],
        partial_tick: 0.25,
    }
}

#[test]
fn screen_input_callbacks_deliver_payloads_and_decisions() {
    let mut mods = load(false, true);
    assert!(mods.wants_client_screen_input());
    let v = view();
    let p = "00000000-0000-0000-0000-000000000001";
    assert!(mods.screen_key_pressed(0, p, &v, "key.keyboard.x", false, 1));
    assert!(!mods.screen_key_pressed(0, p, &v, "key.keyboard.y", false, 1));
    // The whole view reaches the guest.
    assert!(mods.screen_key_pressed(0, p, &v, "key.keyboard.v", false, 0));
    let mut other = v.clone();
    other.title = None;
    assert!(!mods.screen_key_pressed(0, p, &other, "key.keyboard.v", false, 0));
    assert!(mods.screen_key_released(0, p, &v, "key.keyboard.x", 1));
    assert!(!mods.screen_key_released(0, p, &v, "key.keyboard.y", 1));
    assert!(mods.screen_char_typed(0, p, &v, 'q', 1));
    assert!(!mods.screen_char_typed(0, p, &v, 'w', 1));
    assert!(mods.screen_mouse_button_pressed(0, p, &v, 1, 1));
    assert!(!mods.screen_mouse_button_pressed(0, p, &v, 0, 1));
    assert!(mods.screen_mouse_button_released(0, p, &v, 1, 1));
    assert!(!mods.screen_mouse_button_released(0, p, &v, 0, 1));
    assert!(mods.screen_mouse_dragged(0, p, &v, 0, [2.0, -3.0], 1));
    assert!(!mods.screen_mouse_dragged(0, p, &v, 1, [2.0, -3.0], 1));
    assert!(mods.screen_mouse_scrolled(0, p, &v, [0.0, 1.0], 1));
    assert!(!mods.screen_mouse_scrolled(0, p, &v, [0.0, -1.0], 1));

    let mut swing = true;
    assert!(mods.interaction_key(0, p, 0, "key.attack", "main", &mut swing));
    assert!(!swing);
    let mut swing = true;
    assert!(mods.interaction_key(0, p, 1, "key.use", "main", &mut swing));
    assert!(swing);
    let mut swing = true;
    assert!(!mods.interaction_key(0, p, 2, "key.pickItem", "main", &mut swing));
    assert!(swing);

    assert!(mods.gui_layer_pre(0, p, "minecraft:crosshair"));
    assert!(!mods.gui_layer_pre(0, p, "minecraft:hotbar"));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn noisy_events_and_vetoes_have_separate_per_player_budgets() {
    let mut mods = load(false, true);
    let v = view();
    let p = "00000000-0000-0000-0000-000000000001";
    let q = "00000000-0000-0000-0000-000000000002";
    let limit = SCREEN_INPUT_NOISY_CALLS_PER_PLAYER_TICK;
    for _ in 0..limit {
        assert!(mods.screen_key_pressed(10, p, &v, "key.keyboard.x", false, 0));
    }
    // Past the noisy budget this event is skipped: vanilla proceeds.
    assert!(!mods.screen_key_pressed(10, p, &v, "key.keyboard.x", false, 0));
    // Another noisy event kind and the veto budget still work for the same
    // player and tick: the budgets are per event kind and vetoes apart.
    assert!(mods.screen_char_typed(10, p, &v, 'q', 0));
    assert!(!mods.gui_layer_pre(10, p, "minecraft:hotbar"));
    // Another player has their own budget, and the next tick resets it.
    assert!(mods.screen_key_pressed(10, q, &v, "key.keyboard.x", false, 0));
    assert!(mods.screen_key_pressed(11, p, &v, "key.keyboard.x", false, 0));

    let veto = SCREEN_INPUT_VETO_CALLS_PER_PLAYER_TICK;
    // Exhaust interaction pick (the fixture allows it): past the veto budget
    // the veto is refused, so picking is cancelled, and the mod keeps running.
    for _ in 0..veto {
        let mut swing = true;
        assert!(!mods.interaction_key(12, p, 2, "key.pickItem", "main", &mut swing));
    }
    let mut swing = true;
    assert!(mods.interaction_key(12, p, 2, "key.pickItem", "main", &mut swing));
    assert_eq!(mods.entries()[0].status, Status::Running);
    // attack's CancelNoSwing is not applied past the budget: refused Cancel
    // keeps the hand swinging.
    for _ in 0..veto {
        let mut swing = true;
        assert!(mods.interaction_key(13, p, 0, "key.attack", "main", &mut swing));
        assert!(!swing);
    }
    let mut swing = true;
    assert!(mods.interaction_key(13, p, 0, "key.attack", "main", &mut swing));
    assert!(swing);
    assert_eq!(mods.entries()[0].status, Status::Running);
    // HUD layer vetoes have their own budget: hotbar would be allowed, but
    // past the budget the layer is hidden (refused) and the mod stays running.
    for _ in 0..veto {
        assert!(!mods.gui_layer_pre(14, p, "minecraft:hotbar"));
    }
    assert!(mods.gui_layer_pre(14, p, "minecraft:hotbar"));
    assert_eq!(mods.entries()[0].status, Status::Running);
    // A noisy event for the same player and tick still works (the exhausted
    // veto budget did not touch it), another player has its own budget, and
    // the next tick restores both vetoes.
    assert!(mods.screen_char_typed(14, p, &v, 'q', 0));
    assert!(mods.screen_char_typed(14, q, &v, 'q', 0));
    assert!(!mods.gui_layer_pre(15, p, "minecraft:hotbar"));
    let mut swing = true;
    assert!(!mods.interaction_key(15, p, 2, "key.pickItem", "main", &mut swing));
}

#[test]
fn a_trap_stops_the_mod_and_keeps_vanilla_running() {
    let mut mods = load(false, true);
    let v = view();
    let p = "00000000-0000-0000-0000-000000000001";
    assert!(!mods.screen_key_pressed(0, p, &v, "key.keyboard.z", false, 0));
    assert!(matches!(&mods.entries()[0].status, Status::Failed(_)));
    assert!(!mods.wants_client_screen_input());
    assert!(matches!(
        mods.drain().as_slice(),
        [Output::Stopped { .. }]
    ));
    assert!(!mods.screen_key_pressed(0, p, &v, "key.keyboard.x", false, 0));
    assert!(!mods.gui_layer_pre(0, p, "minecraft:crosshair"));
}

#[test]
fn denied_and_legacy_guests_load_without_callbacks() {
    let imports = api_level::imports(&components()[0]).unwrap();
    assert!(
        imports.iter().any(|s| s == "client-screen-input.on-event"),
        "{imports:?}"
    );
    assert_eq!(
        api_level::needed(imports.iter().map(String::as_str)).0,
        108
    );
    let mut denied = load(false, false);
    assert!(!denied.wants_client_screen_input());
    let v = view();
    let p = "00000000-0000-0000-0000-000000000001";
    assert!(!denied.screen_key_pressed(0, p, &v, "key.keyboard.x", false, 0));
    assert!(!denied.gui_layer_pre(0, p, "minecraft:crosshair"));
    assert_eq!(denied.entries()[0].status, Status::Running);

    let old_imports = api_level::imports(&components()[1]).unwrap();
    assert!(!old_imports.iter().any(|s| s.starts_with("client-screen-input.")));
    assert!(api_level::needed(old_imports.iter().map(String::as_str)).0 < 108);
    let mut old = load(true, true);
    assert!(!old.wants_client_screen_input());
    assert!(!old.screen_key_pressed(0, p, &v, "key.keyboard.x", false, 0));
    assert_eq!(old.entries()[0].status, Status::Running);
}

/// The game tick stands still on the title screen and while paused, where
/// screens still take input and the HUD still draws.
#[test]
fn budgets_start_over_while_the_game_tick_stands_still() {
    let mut mods = load(false, true);
    let v = view();
    let p = "00000000-0000-0000-0000-000000000001";
    let mut swing = true;
    for _ in 0..=SCREEN_INPUT_NOISY_CALLS_PER_PLAYER_TICK {
        mods.screen_key_pressed(0, p, &v, "key.keyboard.x", false, 0);
        mods.interaction_key(0, p, 2, "key.pickItem", "main", &mut swing);
        mods.gui_layer_pre(0, p, "minecraft:hotbar");
    }
    assert!(!mods.screen_key_pressed(0, p, &v, "key.keyboard.x", false, 0));
    assert!(mods.interaction_key(0, p, 2, "key.pickItem", "main", &mut swing));
    assert!(mods.gui_layer_pre(0, p, "minecraft:hotbar"));
    // A HUD frame gives back the layers' allowance only.
    mods.begin_gui_layers();
    assert!(!mods.gui_layer_pre(0, p, "minecraft:hotbar"));
    assert!(mods.gui_layer_pre(0, p, "minecraft:crosshair"));
    assert!(mods.interaction_key(0, p, 2, "key.pickItem", "main", &mut swing));
    assert!(!mods.screen_key_pressed(0, p, &v, "key.keyboard.x", false, 0));
    // A client step, with the same game tick, gives back the rest.
    mods.client_start_tick(0);
    assert!(mods.screen_key_pressed(0, p, &v, "key.keyboard.x", false, 0));
    assert!(!mods.interaction_key(0, p, 2, "key.pickItem", "main", &mut swing));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn a_hud_layer_call_has_a_frame_hooks_allowance() {
    let mut mods = load(false, true);
    let p = "00000000-0000-0000-0000-000000000001";
    assert!(!mods.gui_layer_pre(0, p, "test:spin"));
    assert_eq!(mods.last_fuel_used(0), Some(10_000_000));
    assert!(matches!(&mods.entries()[0].status, Status::Failed(_)));
}

#[test]
fn screens_that_turn_a_mod_off_are_observe_only() {
    let mut mods = load(false, true);
    let p = "00000000-0000-0000-0000-000000000001";
    let on = |id: &str| ScreenInputView {
        id: id.into(),
        ..view()
    };
    for id in ["title", "paused", "options"] {
        assert!(SCREEN_INPUT_NO_CANCEL.contains(&id));
    }
    for id in SCREEN_INPUT_NO_CANCEL {
        assert!(!mods.screen_key_pressed(0, p, &on(id), "key.keyboard.x", false, 0), "{id}");
        // cancel-no-swing is a cancel here too, and gets past no guard.
        assert!(!mods.screen_key_pressed(0, p, &on(id), "key.keyboard.n", false, 0), "{id}");
        assert!(!mods.screen_char_typed(0, p, &on(id), 'q', 0), "{id}");
    }
    assert!(mods.screen_key_pressed(0, p, &on("world_select"), "key.keyboard.x", false, 0));
    assert!(mods.screen_key_pressed(0, p, &on("world_select"), "key.keyboard.n", false, 0));
    // Still delivered: key Z traps.
    mods.screen_key_pressed(0, p, &on("title"), "key.keyboard.z", false, 0);
    assert!(matches!(&mods.entries()[0].status, Status::Failed(_)));
}
