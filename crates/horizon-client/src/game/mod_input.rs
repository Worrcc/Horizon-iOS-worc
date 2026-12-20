//! Capability `input` (docs/mods.md): the use button on items a mod claims,
//! the mod's own keys and the mouse wheel; and `render`'s zoom. With no mod
//! claiming items, keys or the wheel, each hook here returns after one
//! check.
use super::Game;
use winit::{event::MouseButton, keyboard::KeyCode};
#[cfg(feature = "mods")]
use {super::Screen, horizon_mods::HeldItem};

/// A claimed item's use while the button is down.
#[cfg(feature = "mods")]
pub(super) struct ModUse {
    item: HeldItem,
    /// `Game::ticks` when it started.
    since: u64,
}

/// The window state that decides whether gameplay, not a screen or overlay,
/// owns input for capability `input` (API 77).
#[cfg(feature = "mods")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct ModInputFocus {
    pub(super) screen: Screen,
    pub(super) title: bool,
    pub(super) over_playing: bool,
    pub(super) player: bool,
}

#[cfg(feature = "mods")]
impl ModInputFocus {
    /// Gameplay owns input: the playing screen is bare, with a player.
    pub(super) fn playing(self) -> bool {
        self.screen == Screen::Playing && !self.title && !self.over_playing && self.player
    }
}

/// The Game-window adapters into capability `input`: every press (keyboard,
/// mouse, touch button, controller binding, wheel and claimed item use) is
/// routed only while gameplay owns focus. Releases still pass so held keys
/// cannot stick when a screen opens.
#[cfg(feature = "mods")]
pub(super) struct ModInput<'a> {
    mods: &'a mut horizon_mods::Mods,
    playing: bool,
}

#[cfg(feature = "mods")]
impl<'a> ModInput<'a> {
    pub(super) fn new(focus: ModInputFocus, mods: &'a mut horizon_mods::Mods) -> Self {
        Self {
            mods,
            playing: focus.playing(),
        }
    }

    pub(super) fn key(&mut self, name: &str, pressed: bool) {
        if !pressed || self.playing {
            self.mods.key(name, pressed);
        }
    }

    pub(super) fn mouse_key(&mut self, name: &str, pressed: bool) {
        if !pressed || self.playing {
            self.mods.key(name, pressed);
        }
    }

    pub(super) fn touch_key(&mut self, owner: usize, name: &str, pressed: bool) {
        if !pressed || self.playing {
            self.mods.registered_touch_key(owner, name, pressed);
        }
    }

    pub(super) fn pad_key(&mut self, owner: usize, name: &str, down: bool) {
        if !down || self.playing {
            self.mods.controller_key(owner, name, down);
        }
    }

    pub(super) fn wheel(&mut self, steps: f32) -> bool {
        if !self.playing {
            return false;
        }
        self.mods.wheel(steps)
    }

    /// A claimed item's use button only starts (or continues) while gameplay
    /// owns focus; its release always stops the use.
    pub(super) fn allows_use(&self, pressed: bool) -> bool {
        !pressed || self.playing
    }

    /// A frame where gameplay stopped owning focus lets every held key up.
    pub(super) fn release_if_focus_lost(&mut self, was_playing: bool) {
        if was_playing && !self.playing {
            self.mods.release_keys();
        }
    }
}

#[cfg(not(feature = "mods"))]
impl Game<'_> {
    pub(super) fn wasm_mod_use(&mut self, _button: MouseButton, _pressed: bool) -> bool {
        false
    }
    pub(super) fn mod_key(&mut self, _key: KeyCode, _pressed: bool, _repeat: bool) {}
    pub(super) fn mod_mouse_key(&mut self, _button: MouseButton, _pressed: bool) {}
    pub(super) fn mod_wheel(&mut self, _steps: f32) -> bool {
        false
    }
    pub(super) fn mod_zoom(&self) -> Option<ModZoom> {
        None
    }
    pub(super) fn mod_minimap(&self) -> Option<ModMinimap> {
        None
    }
    pub(super) fn mod_far_terrain(&self) -> Option<ModFarTerrain> {
        None
    }
}

/// A mod's zoom (`render.set-zoom`), clamped by the runtime.
#[derive(Clone, Copy)]
pub(super) struct ModZoom {
    pub(super) factor: f32,
    pub(super) smooth: bool,
    pub(super) turn: f32,
}

/// A mod's minimap (`render.set-minimap`), clamped by the runtime.
#[derive(Clone, Copy)]
pub(super) struct ModMinimap {
    pub(super) corner: horizon_client::extras::Corner,
    pub(super) size: f32,
    pub(super) blocks_per_pixel: f32,
    pub(super) rotate: bool,
    pub(super) round: bool,
}

/// A mod's far terrain (`render.set-far-terrain`), clamped by the runtime.
#[derive(Clone, Copy)]
pub(super) struct ModFarTerrain {
    pub(super) distance: u32,
    pub(super) reduced: bool,
}

#[cfg(feature = "mods")]
impl Game<'_> {
    /// The main hand's stack as `input` shows it; none when it is empty.
    pub(super) fn wasm_held(&self) -> Option<HeldItem> {
        let stack = self.inventory.get(self.selected)?.as_ref()?;
        Some(HeldItem {
            id: stack.item.to_string(),
            count: stack.count,
            slot: self.selected as u32,
        })
    }
    /// API 55: the same live main-hand stack with its tooltip and components.
    pub(super) fn wasm_held_details(&self) -> Option<horizon_mods::ItemInfo> {
        if self.title.is_some() || self.player.is_none() {
            return None;
        }
        let stack = self.inventory.get(self.selected)?.as_ref()?;
        Some(self.mod_item_info(stack))
    }
    /// The use button while playing: true when a mod claimed the held item,
    /// so the game does nothing else with it (no placing, eating, swing).
    pub(super) fn wasm_mod_use(&mut self, button: MouseButton, pressed: bool) -> bool {
        if button != MouseButton::Right || !self.mods.mods.claims_any() {
            return false;
        }
        if !pressed {
            return self.stop_mod_use();
        }
        let focus = self.mod_input_focus();
        if !ModInput::new(focus, &mut self.mods.mods).allows_use(pressed) {
            return false;
        }
        let Some(item) = self.wasm_held().filter(|h| self.mods.mods.claims(&h.id)) else {
            return false;
        };
        self.mods.mods.use_start(&item);
        self.mods.using = Some(ModUse {
            item,
            since: self.ticks,
        });
        true
    }
    /// Ends a claimed use: the button came up, the player switched slots,
    /// or a screen opened. False when none was going.
    pub(super) fn stop_mod_use(&mut self) -> bool {
        let Some(u) = self.mods.using.take() else {
            return false;
        };
        let ticks = self.ticks.saturating_sub(u.since).min(u64::from(u32::MAX)) as u32;
        self.mods.mods.use_stop(&u.item, ticks);
        true
    }
    /// Once a tick: a claimed use stops when its item leaves the hand or a
    /// screen opens, as vanilla's `releaseUsingItem`.
    pub(super) fn tick_wasm_mod_use(&mut self) {
        let Some(u) = &self.mods.using else {
            return;
        };
        let still = self
            .wasm_held()
            .is_some_and(|h| h.id == u.item.id && h.slot == u.item.slot);
        if !still || !self.mod_playing() {
            self.stop_mod_use();
        }
    }
    /// A key went down or up: a mod's registered key while playing (no
    /// screen) is its `key-down` / `key-up`. Vanilla's mapping on the same
    /// key still runs.
    pub(super) fn mod_key(&mut self, key: KeyCode, pressed: bool, repeat: bool) {
        if repeat || !self.mods.mods.has_keys() {
            return;
        }
        // Over an item on a container screen, the mods' keys are `browser`
        // events (a recipe viewer's R and U).
        if pressed
            && self.screen == Screen::Inventory
            && self.title.is_none()
            && !self.screen_over_playing()
            && !self.mod_browser_typing()
            && let Some(name) = horizon_client::keybinds::key_name(key)
            && let Some(stack) = self.mod_browser_pointed()
        {
            let stack = super::mod_panel::browser_stack(stack);
            self.mods.mods.browser_key(name, &stack);
            return;
        }
        if let Some(name) = horizon_client::keybinds::key_name(key) {
            let focus = self.mod_input_focus();
            ModInput::new(focus, &mut self.mods.mods).key(name, pressed);
        }
    }
    /// A mouse button while playing: a mod's key bound to it
    /// (`key.mouse.4`...), as `mod_key`.
    pub(super) fn mod_mouse_key(&mut self, button: MouseButton, pressed: bool) {
        if self.mods.mods.has_keys() {
            let name = horizon_client::keybinds::mouse_name(button);
            let focus = self.mod_input_focus();
            ModInput::new(focus, &mut self.mods.mods).mouse_key(&name, pressed);
        }
    }
    /// A mod's touch button went down or up; presses route only while
    /// gameplay owns focus, releases always let go.
    pub(super) fn mod_touch_key(&mut self, owner: usize, name: &str, pressed: bool) {
        let focus = self.mod_input_focus();
        ModInput::new(focus, &mut self.mods.mods).touch_key(owner, name, pressed);
    }
    /// Wheel steps while playing: true when a mod holds the wheel, so the
    /// hotbar doesn't move.
    pub(super) fn mod_wheel(&mut self, steps: f32) -> bool {
        let focus = self.mod_input_focus();
        ModInput::new(focus, &mut self.mods.mods).wheel(steps)
    }
    /// The window's focus state for capability `input`.
    fn mod_input_focus(&self) -> ModInputFocus {
        ModInputFocus {
            screen: self.screen,
            title: self.title.is_some(),
            over_playing: self.screen_over_playing(),
            player: self.player.is_some(),
        }
    }
    /// Playing, with nothing over the world: mods' keys and zoom apply.
    pub(super) fn mod_playing(&self) -> bool {
        self.mod_input_focus().playing()
    }
    /// Once a frame, before the mods run: a screen that opened lets their
    /// held keys up.
    pub(super) fn mod_input_frame(&mut self) {
        if self.player.is_none() || self.title.is_some() {
            self.mods.mods.clear_world_lines();
            self.mods.mods.clear_render_stages();
        }
        let playing = self.mod_playing();
        let was_playing = self.mods.playing;
        let focus = self.mod_input_focus();
        ModInput::new(focus, &mut self.mods.mods).release_if_focus_lost(was_playing);
        self.mods.playing = playing;
    }
    /// The strongest zoom a mod asks for, while playing; the spyglass's
    /// own view wins.
    pub(super) fn mod_zoom(&self) -> Option<ModZoom> {
        if !self.mod_playing() || self.scoping() {
            return None;
        }
        let z = self.mods.mods.zoom()?;
        Some(ModZoom {
            factor: z.factor,
            smooth: z.smooth,
            turn: z.turn,
        })
    }
    /// The minimap the first mod showing one asks for.
    pub(super) fn mod_minimap(&self) -> Option<ModMinimap> {
        use horizon_client::extras::Corner;
        use horizon_mods::RenderCorner;
        let m = self.mods.mods.minimap()?;
        Some(ModMinimap {
            corner: match m.corner {
                RenderCorner::TopLeft => Corner::TopLeft,
                RenderCorner::TopRight => Corner::TopRight,
                RenderCorner::BottomLeft => Corner::BottomLeft,
                RenderCorner::BottomRight => Corner::BottomRight,
            },
            size: m.size,
            blocks_per_pixel: m.blocks_per_pixel,
            rotate: m.rotate,
            round: m.round,
        })
    }
    /// The far terrain the first mod drawing one asks for.
    pub(super) fn mod_far_terrain(&self) -> Option<ModFarTerrain> {
        let f = self.mods.mods.far_terrain()?;
        Some(ModFarTerrain {
            distance: f.distance,
            reduced: f.reduced,
        })
    }
}

impl Game<'_> {
    /// Registered keys only, in mod load/key registration order. The stable id is stored in
    /// this instance's controller settings, separately from each key's keyboard binding.
    pub(super) fn mod_pad_bindings(&self) -> Vec<horizon_client::controller_ui::ModBinding> {
        #[cfg(feature = "mods")]
        {
            self.mods
                .mods
                .entries()
                .iter()
                .enumerate()
                .flat_map(|(owner, entry)| {
                    let Some(manifest) = &entry.manifest else {
                        return Vec::new();
                    };
                    self.mods
                        .mods
                        .keys_of(owner)
                        .iter()
                        .map(|key| horizon_client::controller_ui::ModBinding {
                            action: horizon_client::gamepad::mod_action(&manifest.id, &key.name),
                            label: format!("{}: {}", manifest.name, key.label),
                        })
                        .collect::<Vec<_>>()
                })
                .collect()
        }
        #[cfg(not(feature = "mods"))]
        {
            Vec::new()
        }
    }
    pub(super) fn mod_pad_key(&mut self, action: &str, down: bool) {
        #[cfg(feature = "mods")]
        {
            let target = self
                .mods
                .mods
                .entries()
                .iter()
                .enumerate()
                .find_map(|(owner, entry)| {
                    let manifest = entry.manifest.as_ref()?;
                    self.mods
                        .mods
                        .keys_of(owner)
                        .iter()
                        .find(|key| {
                            horizon_client::gamepad::mod_action(&manifest.id, &key.name) == action
                        })
                        .map(|k| (owner, k.name.clone()))
                });
            if let Some((owner, name)) = target {
                let focus = self.mod_input_focus();
                ModInput::new(focus, &mut self.mods.mods).pad_key(owner, &name, down);
            }
        }
        #[cfg(not(feature = "mods"))]
        let _ = (action, down);
    }
}

#[cfg(all(test, feature = "mods"))]
mod window_tests {
    use super::*;
    use horizon_mods::{Mods, Output, Status};
    use std::{
        path::{Path, PathBuf},
        process::Command,
        sync::OnceLock,
    };

    /// Builds the client port fixture once: it registers keyboard/mouse keys,
    /// a touch button and claims the wheel, and reports polled events in chat.
    fn fixture() -> &'static Path {
        static HMOD: OnceLock<PathBuf> = OnceLock::new();
        HMOD.get_or_init(|| {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let target = std::env::var_os("CARGO_TARGET_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| root.join("target"));
            let output = Command::new(env!("CARGO"))
                .current_dir(root.join("fixtures/ports/client"))
                .args(["run", "--offline", "--quiet", "--manifest-path"])
                .arg(root.join("Cargo.toml"))
                .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
                .env("CARGO_NET_OFFLINE", "true")
                .env("CARGO_TARGET_DIR", &target)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            target.join("horizon-mod/client.hmod")
        })
    }

    fn load() -> Mods {
        let path = fixture().to_path_buf();
        let mut mods = Mods::load(&[path], |_| true, |_| false);
        assert_eq!(mods.entries().len(), 1);
        assert_eq!(mods.entries()[0].status, Status::Running);
        assert!(mods.drain().is_empty());
        assert!(mods.command("client_claim_wheel"));
        mods
    }

    fn poll(mods: &mut Mods) -> Vec<String> {
        assert!(mods.command("client_poll"));
        mods.drain()
            .into_iter()
            .map(|out| match out {
                Output::Chat { text, .. } => text,
                other => panic!("unexpected output: {other:?}"),
            })
            .collect()
    }

    fn playing() -> ModInputFocus {
        ModInputFocus {
            screen: Screen::Playing,
            title: false,
            over_playing: false,
            player: true,
        }
    }

    /// The four Game-window input adapters (keyboard, mouse, touch button and
    /// controller binding), the wheel and claimed item use all reach capability
    /// `input` while gameplay owns focus, and none deliver a press while a
    /// screen, title, overlay or player-less window owns focus. Opening a
    /// screen releases keys already held; the next press needs gameplay again.
    #[test]
    fn game_window_adapters_suppress_presses_while_a_screen_owns_focus() {
        let mut mods = load();
        let focus = playing();
        assert!(focus.playing());

        // Keyboard (registered `focus` on key.keyboard.r).
        for (pressed, expected) in [(true, "down focus"), (false, "up focus")] {
            ModInput::new(focus, &mut mods).key("key.keyboard.r", pressed);
            assert_eq!(poll(&mut mods), [expected]);
        }
        // Mouse button (registered `click` on key.mouse.right).
        for (pressed, expected) in [(true, "down click"), (false, "up click")] {
            ModInput::new(focus, &mut mods).mouse_key("key.mouse.right", pressed);
            assert_eq!(poll(&mut mods), [expected]);
        }
        // Touch button.
        for (pressed, expected) in [(true, "down focus"), (false, "up focus")] {
            ModInput::new(focus, &mut mods).touch_key(0, "focus", pressed);
            assert_eq!(poll(&mut mods), [expected]);
        }
        // Controller binding.
        for (down, expected) in [(true, "down focus"), (false, "up focus")] {
            ModInput::new(focus, &mut mods).pad_key(0, "focus", down);
            assert_eq!(poll(&mut mods), [expected]);
        }
        // Wheel and claimed item use, while playing.
        assert!(ModInput::new(focus, &mut mods).allows_use(true));
        assert!(ModInput::new(focus, &mut mods).allows_use(false));
        assert!(ModInput::new(focus, &mut mods).wheel(1.0));
        assert_eq!(poll(&mut mods), ["wheel 1"]);

        // Screens, title, overlays and a window without a player all own focus.
        let blocked = [
            Screen::Paused,
            Screen::Options,
            Screen::Chat,
            Screen::Creative,
            Screen::Inventory,
            Screen::Dead,
            Screen::Mod,
        ]
        .into_iter()
        .map(|screen| ModInputFocus { screen, ..focus })
        .chain([
            ModInputFocus {
                title: true,
                ..focus
            },
            ModInputFocus {
                over_playing: true,
                ..focus
            },
            ModInputFocus {
                player: false,
                ..focus
            },
        ]);
        for focus in blocked {
            assert!(!focus.playing());
            {
                let mut input = ModInput::new(focus, &mut mods);
                input.key("key.keyboard.r", true);
                input.mouse_key("key.mouse.right", true);
                input.touch_key(0, "focus", true);
                input.pad_key(0, "focus", true);
                assert!(!input.allows_use(true));
                assert!(input.allows_use(false));
                assert!(!input.wheel(1.0));
                // Releases are harmless with nothing held.
                input.key("key.keyboard.r", false);
                input.mouse_key("key.mouse.right", false);
                input.touch_key(0, "focus", false);
                input.pad_key(0, "focus", false);
            }
            assert!(poll(&mut mods).is_empty());
        }

        // Losing focus releases held keys once; presses stay suppressed until
        // gameplay owns focus again.
        let opened = ModInputFocus {
            screen: Screen::Paused,
            ..focus
        };
        ModInput::new(focus, &mut mods).key("key.keyboard.r", true);
        assert_eq!(poll(&mut mods), ["down focus"]);
        ModInput::new(opened, &mut mods).release_if_focus_lost(true);
        assert_eq!(poll(&mut mods), ["up focus"]);
        ModInput::new(opened, &mut mods).key("key.keyboard.r", true);
        assert!(poll(&mut mods).is_empty());
        ModInput::new(focus, &mut mods).key("key.keyboard.r", true);
        assert_eq!(poll(&mut mods), ["down focus"]);
        ModInput::new(focus, &mut mods).key("key.keyboard.r", false);
        assert_eq!(poll(&mut mods), ["up focus"]);
    }
}
