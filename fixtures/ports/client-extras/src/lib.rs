//! `client-extras` (API 103): F3 debug entries and dimension loading
//! backdrops. Each command reports what the host answered in chat.
use horizon_mod_sdk::{Mod, Registration, chat, client_extras};

struct Extras;

fn answer(result: Result<(), String>) -> &'static str {
    match result {
        Ok(()) => " ok",
        Err(_) => " err",
    }
}

fn entry(id: &str, lines: &[String], reduced: bool) -> &'static str {
    answer(client_extras::set_debug_entry(id, lines, reduced))
}

impl Mod for Extras {
    fn init() -> Result<(Self, Registration), String> {
        // Held by every loaded copy, so a test can watch one survive another.
        client_extras::set_transition_backdrop(
            "minecraft:overworld",
            Some(client_extras::Backdrop::EndPortal),
        )?;
        Ok((Self, Registration::new().command("extras")))
    }

    fn command(&mut self, _name: &str, args: &str) -> Result<Option<String>, String> {
        let (mode, id) = args.trim().split_once(' ').unwrap_or((args.trim(), ""));
        let line = |s: &str| vec![format!("{id} {s}")];
        let mut out = String::from(mode);
        match mode {
            "set" => {
                out += entry(&format!("{id}:b"), &line("second"), false);
                out += entry(&format!("{id}:a"), &line("first"), true);
                out += answer(client_extras::set_transition_backdrop(
                    "minecraft:the_nether",
                    Some(client_extras::Backdrop::Color(0xff10_2030)),
                ));
                out += answer(client_extras::set_transition_backdrop(
                    "minecraft:the_end",
                    Some(client_extras::Backdrop::NetherPortal),
                ));
            }
            "replace" => {
                out += entry(&format!("{id}:a"), &line("again"), true);
                out += entry(&format!("{id}:b"), &[], false);
                out += answer(client_extras::set_transition_backdrop(
                    "minecraft:the_nether",
                    None,
                ));
            }
            "bad" => {
                out += entry("minecraft:fps", &line("x"), false);
                out += entry("noseparator", &line("x"), false);
                out += entry(&format!("{id}:c"), &vec!["x".into(); 9], false);
                out += entry(&format!("{id}:c"), &["x".repeat(161)], false);
                out += entry(&format!("{id}:c"), &["a\nb".into()], false);
                out += answer(client_extras::set_transition_backdrop(
                    "Bad Dimension",
                    Some(client_extras::Backdrop::EndPortal),
                ));
                // `a` and `b` are held: six more fit, the ninth does not.
                for n in 0..7 {
                    out += entry(&format!("{id}:n{n}"), &line("n"), false);
                }
                for n in 0..16 {
                    out += answer(client_extras::set_transition_backdrop(
                        &format!("{id}:d{n}"),
                        Some(client_extras::Backdrop::EndPortal),
                    ));
                }
            }
            "trap" => panic!("trap"),
            _ => return Err("unknown mode".into()),
        }
        chat::show(&out);
        Ok(None)
    }
}

horizon_mod_sdk::export_mod!(Extras);
