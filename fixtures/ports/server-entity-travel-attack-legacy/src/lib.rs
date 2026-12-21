use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod, players};

struct Legacy;

impl ServerMod for Legacy {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new().command("eta-legacy")))
    }
    fn command(&mut self, _: &Player, name: &str, _args: &Args) -> Result<Option<String>, String> {
        if name == "eta-legacy" {
            players::broadcast("legacy ok");
            Ok(Some("pong".into()))
        } else {
            Ok(None)
        }
    }
}

horizon_mod_sdk::export_server_mod!(Legacy);
