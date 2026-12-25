//! `client-screen-input` (API 108). Cancels key X, character q, right mouse
//! buttons, left drags, positive wheel scrolls and the crosshair layer;
//! cancels attacks without a swing, use with a swing and allows pick. Key V
//! cancels only for the exact screen view the tests pass, and key Z traps.
//! Escape is cancelled too; key N answers cancel-no-swing. A release of key K
//! and a mouse press, release or scroll with the modifiers 12 (alt and super)
//! trap: a test sees that an event it can't cancel was delivered. The layer
//! `test:spin` never returns.
use horizon_mod_sdk::{
    Mod, Registration,
    client_screen_input::{self, ScreenDecision, ScreenEvent, ScreenView},
};

struct Port;
impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

impl client_screen_input::Guest for Port {
    fn on_event(view: Option<ScreenView>, event: ScreenEvent) -> ScreenDecision {
        use ScreenDecision::{Allow, Cancel, CancelNoSwing};
        use ScreenEvent::*;
        match event {
            KeyPressed((key, _repeat, _modifiers)) => {
                if key == "key.keyboard.z" {
                    panic!("trap");
                }
                if key == "key.keyboard.n" {
                    return CancelNoSwing;
                }
                if key == "key.keyboard.v" {
                    return match view {
                        Some(v)
                            if v.id == "inventory"
                                && v.menu.as_deref() == Some("minecraft:generic_9x3")
                                && v.title.as_deref() == Some("Chest")
                                && v.rect == (10.0, 20.0, 176.0, 166.0)
                                && v.slots == 27
                                && v.mouse == (42.0, 84.0)
                                && (v.partial_tick - 0.25).abs() < 1e-6 =>
                        {
                            Cancel
                        }
                        _ => Allow,
                    };
                }
                if matches!(key.as_str(), "key.keyboard.x" | "key.keyboard.escape") {
                    Cancel
                } else {
                    Allow
                }
            }
            KeyReleased((key, _modifiers)) => {
                if key == "key.keyboard.k" {
                    panic!("trap");
                }
                if key == "key.keyboard.x" { Cancel } else { Allow }
            }
            CharTyped((c, _modifiers)) => {
                if c == 'q' { Cancel } else { Allow }
            }
            MouseButtonPressed((_, 12))
            | MouseButtonReleased((_, 12))
            | MouseScrolled((_, _, 12)) => panic!("trap"),
            MouseButtonPressed((button, _modifiers)) => {
                if button == 1 { Cancel } else { Allow }
            }
            MouseButtonReleased((button, _modifiers)) => {
                if button == 1 { Cancel } else { Allow }
            }
            MouseDragged((button, _dx, _dy, _modifiers)) => {
                if button == 0 { Cancel } else { Allow }
            }
            MouseScrolled((_x, y, _modifiers)) => {
                if y > 0.0 { Cancel } else { Allow }
            }
            InteractionKey((button, mapping, hand)) => {
                if button == 0 && mapping == "key.attack" && hand == "main" {
                    CancelNoSwing
                } else if button == 1 && mapping == "key.use" {
                    Cancel
                } else {
                    Allow
                }
            }
            GuiLayerPre(layer) => {
                while layer == "test:spin" {
                    std::hint::spin_loop();
                }
                if layer == "minecraft:crosshair" { Cancel } else { Allow }
            }
        }
    }
}

horizon_mod_sdk::export_mod!(Port);
#[cfg(target_arch = "wasm32")]
client_screen_input::export!(Port);
