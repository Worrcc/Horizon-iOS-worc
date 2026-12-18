use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod, players};

struct Legacy;

impl ServerMod for Legacy {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new().command("legacy")))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "ping" => {
                players::broadcast("legacy ok");
                Ok(Some("pong".into()))
            }
            _ => Err("unknown command".into()),
        }
    }
}

horizon_mod_sdk::export_server_mod!(Legacy);
