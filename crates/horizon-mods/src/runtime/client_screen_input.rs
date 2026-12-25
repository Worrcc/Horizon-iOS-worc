//! API 108: optional client screen, input and HUD layer callbacks
//! (capability `client-screen-input`).
//!
//! The mod exports `client-screen-input` itself; no host import gates it.
//! Callbacks hear vanilla screens (and the title's own screens) before the
//! screen acts, the attack, use and pick interaction keys before they act,
//! and each vanilla HUD layer before it draws. Mods compose in load order and
//! the first cancel wins; a trap discards that call's answer, stops only that
//! mod and lets vanilla continue.
//!
//! Noisy client-triggerable screen input callbacks and vetoes have separate
//! per-player budgets per tick. Each event kind is budgeted on its own, at
//! 256 calls per player and client step (steps go on while the game is paused
//! or on the title screen); HUD layers start over each frame. Past the noisy budget that event is skipped
//! and vanilla proceeds; past a veto budget the veto is refused (the action is
//! cancelled or the layer hidden) and the mod keeps running.
//!
//! A cancel has no effect on [`SCREEN_INPUT_NO_CANCEL`]: whatever a mod does,
//! the player can reach the Mods page and turn it off.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "client-screen-input-host",
});

use exports::horizon::mods::client_screen_input::{ScreenDecision, ScreenEvent, ScreenView};

/// Calls per player and tick for each noisy screen input event.
pub const SCREEN_INPUT_NOISY_CALLS_PER_PLAYER_TICK: usize = 256;
/// Calls per player and tick for each veto event (interaction key, HUD layer).
pub const SCREEN_INPUT_VETO_CALLS_PER_PLAYER_TICK: usize = 256;

/// Screens (`ScreenView.id`) a player goes through to turn a mod off, from the
/// title or the pause menu: the first-start screens before the title, Options
/// with its Mods page, and a mod's settings page. Mods hear their input but
/// can't cancel it.
pub const SCREEN_INPUT_NO_CANCEL: [&str; 6] =
    ["onboarding", "ban_notice", "title", "paused", "options", "mod"];

/// The open screen as the engine hands it to the host: bounded owned copy of
/// the screen view a native hook also receives.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenInputView {
    pub id: String,
    pub menu: Option<String>,
    pub title: Option<String>,
    pub rect: [f32; 4],
    pub slots: u32,
    pub mouse: [f32; 2],
    pub partial_tick: f32,
}

fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn finite(v: f32, default: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        default
    }
}

impl ScreenInputView {
    fn to_wit(&self) -> ScreenView {
        let rect = self.rect.map(|v| finite(v, 0.0));
        let mouse = self.mouse.map(|v| finite(v, 0.0));
        ScreenView {
            id: clip(&self.id, 64),
            menu: self.menu.as_deref().map(|s| clip(s, 256)),
            title: self.title.as_deref().map(|s| clip(s, 256)),
            rect: (rect[0], rect[1], rect[2], rect[3]),
            slots: self.slots,
            mouse: (mouse[0], mouse[1]),
            partial_tick: finite(self.partial_tick, 0.0).clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    KeyPressed,
    KeyReleased,
    CharTyped,
    MouseButtonPressed,
    MouseButtonReleased,
    MouseDragged,
    MouseScrolled,
    InteractionKey,
    GuiLayerPre,
}

impl Kind {
    fn callback(self) -> &'static str {
        match self {
            Kind::KeyPressed => "screen-key-pressed",
            Kind::KeyReleased => "screen-key-released",
            Kind::CharTyped => "screen-char-typed",
            Kind::MouseButtonPressed => "screen-mouse-button-pressed",
            Kind::MouseButtonReleased => "screen-mouse-button-released",
            Kind::MouseDragged => "screen-mouse-dragged",
            Kind::MouseScrolled => "screen-mouse-scrolled",
            Kind::InteractionKey => "screen-interaction-key",
            Kind::GuiLayerPre => "screen-gui-layer-pre",
        }
    }

    /// Interaction key and HUD layer are vetoes; the rest are noisy input.
    fn veto(self) -> bool {
        matches!(self, Kind::InteractionKey | Kind::GuiLayerPre)
    }
}

impl Mods {
    /// Whether any mod exports `client-screen-input`: the game skips building
    /// screen views and event payloads otherwise.
    pub fn wants_client_screen_input(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.client_screen_input.is_some()))
    }

    /// API 108 clean-up through `clear_mod_edits`: a stopped or failed mod
    /// loses its callback budgets. Its export disappears with its store.
    pub fn clear_client_screen_input_edits(&mut self, mod_id: &str) {
        for entry in &mut self.entries {
            if !entry
                .manifest
                .as_ref()
                .is_some_and(|manifest| manifest.id == mod_id)
            {
                continue;
            }
            let Some(run) = entry.run.as_mut() else {
                continue;
            };
            let state = run.store.data_mut();
            state.client_screen_input_noisy_budget = Default::default();
            state.client_screen_input_veto_budget = Default::default();
        }
    }

    /// A client step began: every mod's callback budgets start over, also on
    /// the title screen and while paused, where the game tick stands still.
    pub(super) fn reset_screen_input_budgets(&mut self) {
        for run in self.entries.iter_mut().filter_map(|e| e.run.as_mut()) {
            let state = run.store.data_mut();
            state.client_screen_input_noisy_budget = Default::default();
            state.client_screen_input_veto_budget = Default::default();
        }
    }

    /// A HUD frame began: the layer budget starts over. A frame asks once a
    /// layer, so a high frame rate must not spend it and hide the HUD.
    pub fn begin_gui_layers(&mut self) {
        for run in self.entries.iter_mut().filter_map(|e| e.run.as_mut()) {
            run.store
                .data_mut()
                .client_screen_input_veto_budget
                .1
                .retain(|(callback, _), _| *callback != Kind::GuiLayerPre.callback());
        }
    }

    fn screen_input_dispatch(
        &mut self,
        tick: u64,
        player: &str,
        view: Option<&ScreenInputView>,
        event: ScreenEvent,
        kind: Kind,
    ) -> ScreenDecision {
        let veto = kind.veto();
        let callback = kind.callback();
        let limit = if veto {
            SCREEN_INPUT_VETO_CALLS_PER_PLAYER_TICK
        } else {
            SCREEN_INPUT_NOISY_CALLS_PER_PLAYER_TICK
        };
        let no_cancel = view.is_some_and(|v| SCREEN_INPUT_NO_CANCEL.contains(&v.id.as_str()));
        let view = view.map(ScreenInputView::to_wit);
        let mut decision = ScreenDecision::Allow;
        for i in 0..self.entries.len() {
            let eligible = self.entries[i]
                .run
                .as_ref()
                .is_some_and(|r| r.client_screen_input.is_some());
            if !eligible {
                continue;
            }
            let allowed = {
                let Some(run) = self.entries[i].run.as_mut() else {
                    continue;
                };
                let state = run.store.data_mut();
                if veto {
                    channel_host::player_allowance(
                        &mut state.client_screen_input_veto_budget,
                        callback,
                        player,
                        tick,
                        limit,
                    )
                } else {
                    channel_host::player_allowance(
                        &mut state.client_screen_input_noisy_budget,
                        callback,
                        player,
                        tick,
                        limit,
                    )
                }
            };
            if !allowed {
                if veto {
                    return ScreenDecision::Cancel;
                }
                continue;
            }
            self.set_event_tick(tick);
            let event_for_call = event.clone();
            let view_for_call = view.clone();
            // Layers run every frame, as the other frame hooks do.
            let fuel = if kind == Kind::GuiLayerPre {
                FUEL_FRAME
            } else {
                FUEL_EVENT
            };
            let outcome = self.call(i, fuel, |run| {
                run.client_screen_input
                    .as_ref()
                    .unwrap()
                    .horizon_mods_client_screen_input()
                    .call_on_event(&mut run.store, view_for_call.as_ref(), &event_for_call)
            });
            let next = match outcome {
                // The next mod hears it too, as after an allow.
                Some(_) if no_cancel => continue,
                Some(ScreenDecision::CancelNoSwing) if kind != Kind::InteractionKey => {
                    ScreenDecision::Cancel
                }
                Some(d) => d,
                None => continue,
            };
            match next {
                ScreenDecision::Allow => {}
                d @ (ScreenDecision::Cancel | ScreenDecision::CancelNoSwing) => {
                    decision = d;
                    break;
                }
            }
        }
        decision
    }

    /// A key went down over the open screen. True cancels the press.
    pub fn screen_key_pressed(
        &mut self,
        tick: u64,
        player: &str,
        view: &ScreenInputView,
        key: &str,
        repeat: bool,
        modifiers: u32,
    ) -> bool {
        let decision = self.screen_input_dispatch(
            tick,
            player,
            Some(view),
            ScreenEvent::KeyPressed((clip(key, 64), repeat, modifiers)),
            Kind::KeyPressed,
        );
        !matches!(decision, ScreenDecision::Allow)
    }

    /// A key went up over the open screen. True cancels the release.
    pub fn screen_key_released(
        &mut self,
        tick: u64,
        player: &str,
        view: &ScreenInputView,
        key: &str,
        modifiers: u32,
    ) -> bool {
        let decision = self.screen_input_dispatch(
            tick,
            player,
            Some(view),
            ScreenEvent::KeyReleased((clip(key, 64), modifiers)),
            Kind::KeyReleased,
        );
        !matches!(decision, ScreenDecision::Allow)
    }

    /// A printable character is on its way to a text box. True drops it.
    pub fn screen_char_typed(
        &mut self,
        tick: u64,
        player: &str,
        view: &ScreenInputView,
        c: char,
        modifiers: u32,
    ) -> bool {
        let decision = self.screen_input_dispatch(
            tick,
            player,
            Some(view),
            ScreenEvent::CharTyped((c, modifiers)),
            Kind::CharTyped,
        );
        !matches!(decision, ScreenDecision::Allow)
    }

    /// A mouse button went down over the open screen. True cancels the press.
    pub fn screen_mouse_button_pressed(
        &mut self,
        tick: u64,
        player: &str,
        view: &ScreenInputView,
        button: i32,
        modifiers: u32,
    ) -> bool {
        let decision = self.screen_input_dispatch(
            tick,
            player,
            Some(view),
            ScreenEvent::MouseButtonPressed((button, modifiers)),
            Kind::MouseButtonPressed,
        );
        !matches!(decision, ScreenDecision::Allow)
    }

    /// A mouse button went up over the open screen. True cancels the release.
    pub fn screen_mouse_button_released(
        &mut self,
        tick: u64,
        player: &str,
        view: &ScreenInputView,
        button: i32,
        modifiers: u32,
    ) -> bool {
        let decision = self.screen_input_dispatch(
            tick,
            player,
            Some(view),
            ScreenEvent::MouseButtonReleased((button, modifiers)),
            Kind::MouseButtonReleased,
        );
        !matches!(decision, ScreenDecision::Allow)
    }

    /// A held mouse button moved over the open screen. True cancels the drag.
    pub fn screen_mouse_dragged(
        &mut self,
        tick: u64,
        player: &str,
        view: &ScreenInputView,
        button: i32,
        delta: [f32; 2],
        modifiers: u32,
    ) -> bool {
        let decision = self.screen_input_dispatch(
            tick,
            player,
            Some(view),
            ScreenEvent::MouseDragged((
                button,
                finite(delta[0], 0.0),
                finite(delta[1], 0.0),
                modifiers,
            )),
            Kind::MouseDragged,
        );
        !matches!(decision, ScreenDecision::Allow)
    }

    /// The wheel turned over the open screen. True cancels the scroll.
    pub fn screen_mouse_scrolled(
        &mut self,
        tick: u64,
        player: &str,
        view: &ScreenInputView,
        scroll: [f64; 2],
        modifiers: u32,
    ) -> bool {
        let scroll = [
            if scroll[0].is_finite() { scroll[0] } else { 0.0 },
            if scroll[1].is_finite() { scroll[1] } else { 0.0 },
        ];
        let decision = self.screen_input_dispatch(
            tick,
            player,
            Some(view),
            ScreenEvent::MouseScrolled((scroll[0], scroll[1], modifiers)),
            Kind::MouseScrolled,
        );
        !matches!(decision, ScreenDecision::Allow)
    }

    /// An attack, use or pick interaction key is about to act. True cancels
    /// it; `swing_hand` is cleared on `cancel-no-swing`.
    pub fn interaction_key(
        &mut self,
        tick: u64,
        player: &str,
        button: i32,
        key_mapping: &str,
        hand: &str,
        swing_hand: &mut bool,
    ) -> bool {
        let decision = self.screen_input_dispatch(
            tick,
            player,
            None,
            ScreenEvent::InteractionKey((
                button,
                clip(key_mapping, 64),
                clip(hand, 16),
            )),
            Kind::InteractionKey,
        );
        match decision {
            ScreenDecision::Allow => false,
            ScreenDecision::Cancel => true,
            ScreenDecision::CancelNoSwing => {
                *swing_hand = false;
                true
            }
        }
    }

    /// Before a vanilla HUD layer draws. True hides the layer.
    pub fn gui_layer_pre(&mut self, tick: u64, player: &str, layer: &str) -> bool {
        let decision = self.screen_input_dispatch(
            tick,
            player,
            None,
            ScreenEvent::GuiLayerPre(clip(layer, 128)),
            Kind::GuiLayerPre,
        );
        !matches!(decision, ScreenDecision::Allow)
    }
}
