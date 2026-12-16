use horizon_mod_sdk::server::{Registration, ServerMod, net, players};

struct Receiver;
impl ServerMod for Receiver {
    fn init() -> Result<(Self, Registration), String> {
        net::register("gap.payload")?;
        Ok((Self, Registration::new()))
    }
    fn net_message(&mut self, from: &str, name: &str, data: &[u8]) {
        players::broadcast(&format!(
            "received {from} {name} {}",
            data.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
        ));
    }
}

horizon_mod_sdk::export_server_mod!(Receiver);
