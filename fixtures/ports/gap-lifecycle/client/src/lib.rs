//! `client-world.dimension`: the player's dimension as the lent view reports
//! it, none on the title screen (no view lent).
use horizon_mod_sdk::{Mod, Registration, chat, client_world};

struct Client;

impl Mod for Client {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new().command("gap_dim")))
    }

    fn command(&mut self, name: &str, _args: &str) -> Result<Option<String>, String> {
        if name == "gap_dim" {
            let line = match client_world::dimension() {
                Some(info) => {
                    format!(
                        "dim {} {} {} {}",
                        info.id, info.min_y, info.height, info.ceiling
                    )
                }
                None => "dim none".into(),
            };
            chat::show(&line);
        }
        Ok(None)
    }
}

horizon_mod_sdk::export_mod!(Client);
