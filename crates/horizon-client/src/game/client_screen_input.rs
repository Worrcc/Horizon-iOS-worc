//! API 108 (`client-screen-input`): the engine's side of the screen, input
//! and HUD layer callbacks. Each hook asks nothing and copies nothing while no
//! mod exports `client-screen-input`; a canceled result composes with native
//! mods (either cancelling stops the action).
use super::{Game, Result, native_hooks::NativeScreenView};
use horizon_client::{first_person::Hand, keybinds};
use winit::keyboard::KeyCode;

impl Game<'_> {
    #[cfg(feature = "mods")]
    fn screen_input_view(screen: &NativeScreenView<'_>) -> horizon_mods::ScreenInputView {
        horizon_mods::ScreenInputView {
            id: screen.id.to_owned(),
            menu: screen.menu.map(str::to_owned),
            title: screen.title.map(|title| title.plain()),
            rect: screen.rect,
            slots: u32::try_from(screen.slots).unwrap_or(u32::MAX),
            mouse: screen.mouse,
            partial_tick: screen.partial_tick,
        }
    }

    /// A controller button (or an on-screen keyboard key) that does what
    /// `key` does: the Wasm callbacks hear the press before `act` and the
    /// release after it. Native mods' key hooks are the keyboard's only.
    pub(super) fn pad_screen_key(
        &mut self,
        key: KeyCode,
        act: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        let name = keybinds::key_name(key).unwrap_or_default();
        let modifiers = super::glfw_modifiers(self.modifiers);
        let mut canceled = false;
        if let Some(owned) = self.owned_screen_view_now() {
            self.mod_screen_key_pressed(&owned.view(), name, false, modifiers, &mut canceled);
        }
        let result = if canceled { Ok(()) } else { act(self) };
        // On the screen open now; nothing is held, so a cancel stops nothing.
        if let Some(owned) = self.owned_screen_view_now() {
            self.mod_screen_key_released(&owned.view(), name, modifiers, &mut false);
        }
        result
    }

    /// `ScreenEvent.KeyPressed.Pre` on the open vanilla screen (API 108).
    pub(super) fn mod_screen_key_pressed(
        &mut self,
        screen: &NativeScreenView<'_>,
        key: &str,
        repeat: bool,
        modifiers: u32,
        canceled: &mut bool,
    ) {
        #[cfg(feature = "mods")]
        if !*canceled && self.mods.mods.wants_client_screen_input() {
            let view = Self::screen_input_view(screen);
            let player = self.player_uuid_string();
            if self
                .mods
                .mods
                .screen_key_pressed(self.ticks, &player, &view, key, repeat, modifiers)
            {
                *canceled = true;
            }
        }
        let _ = (screen, key, repeat, modifiers, canceled);
    }

    /// `ScreenEvent.KeyReleased.Pre` on the open vanilla screen (API 108).
    pub(super) fn mod_screen_key_released(
        &mut self,
        screen: &NativeScreenView<'_>,
        key: &str,
        modifiers: u32,
        canceled: &mut bool,
    ) {
        #[cfg(feature = "mods")]
        if !*canceled && self.mods.mods.wants_client_screen_input() {
            let view = Self::screen_input_view(screen);
            let player = self.player_uuid_string();
            if self
                .mods
                .mods
                .screen_key_released(self.ticks, &player, &view, key, modifiers)
            {
                *canceled = true;
            }
        }
        let _ = (screen, key, modifiers, canceled);
    }

    /// `ScreenEvent.CharacterTyped.Pre` on the open vanilla screen (API 108).
    pub(super) fn mod_screen_char_typed(
        &mut self,
        screen: &NativeScreenView<'_>,
        c: char,
        modifiers: u32,
        canceled: &mut bool,
    ) {
        #[cfg(feature = "mods")]
        if !*canceled && self.mods.mods.wants_client_screen_input() {
            let view = Self::screen_input_view(screen);
            let player = self.player_uuid_string();
            if self
                .mods
                .mods
                .screen_char_typed(self.ticks, &player, &view, c, modifiers)
            {
                *canceled = true;
            }
        }
        let _ = (screen, c, modifiers, canceled);
    }

    /// `ScreenEvent.MouseButtonPressed.Pre` on the open vanilla screen (API 108).
    pub(super) fn mod_screen_mouse_button_pressed(
        &mut self,
        screen: &NativeScreenView<'_>,
        button: i32,
        modifiers: u32,
        canceled: &mut bool,
    ) {
        #[cfg(feature = "mods")]
        if !*canceled && self.mods.mods.wants_client_screen_input() {
            let view = Self::screen_input_view(screen);
            let player = self.player_uuid_string();
            if self
                .mods
                .mods
                .screen_mouse_button_pressed(self.ticks, &player, &view, button, modifiers)
            {
                *canceled = true;
            }
        }
        let _ = (screen, button, modifiers, canceled);
    }

    /// `ScreenEvent.MouseButtonReleased.Pre` on the open vanilla screen (API 108).
    pub(super) fn mod_screen_mouse_button_released(
        &mut self,
        screen: &NativeScreenView<'_>,
        button: i32,
        modifiers: u32,
        canceled: &mut bool,
    ) {
        #[cfg(feature = "mods")]
        if !*canceled && self.mods.mods.wants_client_screen_input() {
            let view = Self::screen_input_view(screen);
            let player = self.player_uuid_string();
            if self
                .mods
                .mods
                .screen_mouse_button_released(self.ticks, &player, &view, button, modifiers)
            {
                *canceled = true;
            }
        }
        let _ = (screen, button, modifiers, canceled);
    }

    /// `ScreenEvent.MouseDragged.Pre` on the open vanilla screen (API 108).
    pub(super) fn mod_screen_mouse_dragged(
        &mut self,
        screen: &NativeScreenView<'_>,
        button: i32,
        delta: [f32; 2],
        modifiers: u32,
        canceled: &mut bool,
    ) {
        #[cfg(feature = "mods")]
        if !*canceled && self.mods.mods.wants_client_screen_input() {
            let view = Self::screen_input_view(screen);
            let player = self.player_uuid_string();
            if self.mods.mods.screen_mouse_dragged(
                self.ticks,
                &player,
                &view,
                button,
                delta,
                modifiers,
            ) {
                *canceled = true;
            }
        }
        let _ = (screen, button, delta, modifiers, canceled);
    }

    /// `ScreenEvent.MouseScrolled.Pre` on the open vanilla screen (API 108).
    pub(super) fn mod_screen_mouse_scrolled(
        &mut self,
        screen: &NativeScreenView<'_>,
        scroll: [f64; 2],
        modifiers: u32,
        canceled: &mut bool,
    ) {
        #[cfg(feature = "mods")]
        if !*canceled && self.mods.mods.wants_client_screen_input() {
            let view = Self::screen_input_view(screen);
            let player = self.player_uuid_string();
            if self
                .mods
                .mods
                .screen_mouse_scrolled(self.ticks, &player, &view, scroll, modifiers)
            {
                *canceled = true;
            }
        }
        let _ = (screen, scroll, modifiers, canceled);
    }

    /// `InputEvent.InteractionKeyMappingTriggered` (attack, use or pick) (API 108).
    pub(super) fn mod_interaction_key(
        &mut self,
        button: i32,
        key_mapping: &str,
        hand: Hand,
        swing_hand: &mut bool,
        canceled: &mut bool,
    ) {
        #[cfg(feature = "mods")]
        if !*canceled && self.mods.mods.wants_client_screen_input() {
            let player = self.player_uuid_string();
            let hand = match hand {
                Hand::Main => "main",
                Hand::Off => "off",
            };
            if self.mods.mods.interaction_key(
                self.ticks,
                &player,
                button,
                key_mapping,
                hand,
                swing_hand,
            ) {
                *canceled = true;
            }
        }
        let _ = (button, key_mapping, hand, swing_hand, canceled);
    }

    /// `RenderGuiLayerEvent.Pre` for a vanilla HUD layer (API 108).
    pub(super) fn mod_gui_layer_pre(&mut self, layer: &str, canceled: &mut bool) {
        #[cfg(feature = "mods")]
        if !*canceled && self.mods.mods.wants_client_screen_input() {
            let player = self.player_uuid_string();
            if self.mods.mods.gui_layer_pre(self.ticks, &player, layer) {
                *canceled = true;
            }
        }
        let _ = (layer, canceled);
    }
}
