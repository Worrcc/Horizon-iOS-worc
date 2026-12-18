use horizon_mod_sdk::{Mod, Registration, audio_mix, chat, game, input};

struct Client;

impl Mod for Client {
    fn init() -> Result<(Self, Registration), String> {
        game::set_tooltip_hook(true);
        input::register_key("focus", "Port focus", "key.keyboard.r")?;
        Ok((
            Self,
            Registration::new()
                .command("client_context")
                .command("client_button")
                .command("client_remove")
                .command("client_poll")
                .command("client_touch_active")
                .command("client_audio_mix")
                .command("client_audio_trap"),
        ))
    }

    fn command(&mut self, name: &str, _args: &str) -> Result<Option<String>, String> {
        match name {
            "client_context" => input::set_touch_button_context(
                "focus",
                Some(&input::TouchContext {
                    riding: vec!["minecraft:*".into()],
                    holding: vec!["minecraft:diamond".into()],
                }),
            )?,
            "client_button" => input::set_touch_button(
                "focus",
                Some(&input::TouchButton {
                    label: "Port".into(),
                    icon: None,
                    anchor: input::Corner::BottomRight,
                    dx: 24.0,
                    dy: 24.0,
                    size: 24.0,
                    lit: false,
                }),
            )?,
            "client_remove" => {
                input::set_touch_button("focus", None)?;
                input::set_touch_button_context("focus", None)?;
            }
            "client_touch_active" => {
                chat::show(&format!("touch-active {}", input::touch_active()));
            }
            "client_audio_mix" => match audio_mix::current() {
                Some(mix) => chat::show(&format!(
                    "mix {:.2} {:.2} {:.2} {:.2} {:.2}",
                    mix.master, mix.music, mix.sound, mix.ambient, mix.weather
                )),
                None => chat::show("mix none"),
            },
            "client_audio_trap" => {
                let _ = audio_mix::current();
                chat::show("discard trapped audio output");
                loop {
                    core::hint::spin_loop();
                }
            }
            "client_poll" => {
                for event in input::poll() {
                    match event {
                        input::Event::KeyDown(name) => chat::show(&format!("down {name}")),
                        input::Event::KeyUp(name) => chat::show(&format!("up {name}")),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn tooltip_lines(&mut self, item: &game::ItemInfo) -> Vec<String> {
        match item.item.as_str() {
            "minecraft:diamond" => vec![format!("client diamond x{}", item.count)],
            // Deliberately exceed both host limits, including multibyte text.
            "minecraft:book" => (0..10).map(|i| format!("{i}{}", "é".repeat(300))).collect(),
            _ => vec![],
        }
    }
}

horizon_mod_sdk::export_mod!(Client);
