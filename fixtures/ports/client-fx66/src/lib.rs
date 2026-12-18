//! `client-fx` (API 76): registers and uses resources from the mod's own pack;
//! the host rejects a loaded vanilla sound too. Each command reports what the
//! host answered in chat.
use horizon_mod_sdk::{Mod, Registration, chat, client_fx, client_fx_burst};

fn line(text: String) {
    chat::show(&text);
}

impl Mod for ClientFx66 {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new().command("fx66")))
    }

    fn command(&mut self, name: &str, args: &str) -> Result<Option<String>, String> {
        let mode = args.trim();
        // `register` reports each registration's answer, ok or error.
        let mut out = format!("register {name}");
        let answers = [
            client_fx::register_particle("sparkle", &client_fx_burst::kind("client_fx66:spark")),
            client_fx::register_sound("ping", &client_fx_burst::sound("client_fx66:ping", 0.5, 1.0)),
            client_fx::register_sound("note", &client_fx_burst::sound("minecraft:block.note_block.pling", 1.0, 1.0)),
            client_fx::register_sound("loud", &client_fx_burst::sound("client_fx66:ping", 4.0, 1.0)),
        ];
        for answer in answers {
            match answer {
                Ok(id) => out.push_str(&format!(" ok{id}")),
                Err(_) => out.push_str(" err"),
            }
        }
        line(out);
        // A valid burst then a play, reported by ok or error.
        let burst = client_fx_burst::cloud((4.0, 70.0, 4.0), (0.5, 0.5, 0.5), 3, 0.1);
        let spawn = client_fx::spawn_particle("sparkle", burst).is_ok();
        let play = client_fx::play_sound("ping", Some((4.0, 70.0, 4.0))).is_ok();
        let near = client_fx::play_sound("ping", None).is_ok();
        let ambient = client_fx::set_ambient(Some("ping"), 0.25).is_ok();
        line(format!(
            "fx spawn {spawn} play {play} near {near} ambient {ambient}"
        ));
        // Unknown names and out-of-range values are errors, never traps.
        let unknown = client_fx::spawn_particle("nope", burst).is_err()
            && client_fx::play_sound("nope", None).is_err()
            && client_fx::set_ambient(Some("nope"), 0.1).is_err();
        line(format!("refused {unknown}"));
        // The trap mode: a real spawn queued, then the export panics.
        if mode == "trap" {
            client_fx::spawn_particle("sparkle", burst).unwrap();
            panic!("fx66 trap");
        }
        Ok(None)
    }
}

pub struct ClientFx66;

horizon_mod_sdk::export_mod!(ClientFx66);
