//! A server mod built before API 97: it imports no player-misc callback and
//! must keep instantiating and running beside mods that opt in.
use horizon_mod_sdk::server::{Registration, ServerMod, players};

struct Legacy;

impl ServerMod for Legacy {
    fn init() -> Result<(Self, Registration), String> {
        players::broadcast("legacy ready");
        Ok((Self, Registration::new()))
    }
}

horizon_mod_sdk::export_server_mod!(Legacy);
