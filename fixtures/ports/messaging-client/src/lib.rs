//! API 67/81 client fixture (`mc81 <command>`).
use horizon_mod_sdk::{
    Mod, Registration, chat, messaging, messaging_ext,
};

fn encoded_text(text: &str) -> Vec<u8> {
    let mut data = (text.len() as u32).to_be_bytes().to_vec();
    data.extend_from_slice(text.as_bytes());
    data
}

fn decoded_text(data: &[u8]) -> String {
    data.get(4..)
        .map(|value| String::from_utf8_lossy(value).into_owned())
        .unwrap_or_else(|| String::from_utf8_lossy(data).into_owned())
}

struct Port {
    outgoing_cancel: bool,
    incoming: Vec<String>,
}

impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        messaging::define_packet(
            "ping",
            messaging::Side::Server,
            &[messaging::PacketField {
                name: "text".into(),
                kind: messaging::FieldKind::Text,
                repeated: false,
                optional: false,
            }],
        )?;
        messaging::define_packet(
            "pong",
            messaging::Side::Client,
            &[messaging::PacketField {
                name: "text".into(),
                kind: messaging::FieldKind::Text,
                repeated: false,
                optional: false,
            }],
        )?;
        messaging::subscribe(&["ping".into()])?;
        messaging_ext::subscribe_raw(&["raw-rx".into()])?;
        Ok((
            Self {
                outgoing_cancel: false,
                incoming: Vec::new(),
            },
            Registration::new()
                .command("mc81ver")
                .command("mc81send")
                .command("mc81raw")
                .command("mc81cancel")
                .command("mc81check")
                .command("mc81outgoing")
                .on_tick(),
        ))
    }

    fn command(&mut self, name: &str, args: &str) -> Result<Option<String>, String> {
        let text = args.trim();
        match name {
            "mc81ver" => match messaging_ext::set_schema_version(text.parse().unwrap_or(0)) {
                Ok(()) => Ok(Some("schema set".into())),
                Err(e) => Ok(Some(format!("error {e}"))),
            },
            "mc81send" => {
                let mut split = text.splitn(2, ' ');
                let packet = split.next().unwrap_or("");
                let payload = encoded_text(split.next().unwrap_or(""));
                match messaging::send(packet, &payload) {
                    Ok(()) => Ok(Some("sent".into())),
                    Err(e) => Ok(Some(format!("error {e}"))),
                }
            }
            "mc81raw" => {
                let mut split = text.splitn(2, ' ');
                let channel = split.next().unwrap_or("");
                let payload = split.next().unwrap_or("").as_bytes().to_vec();
                match messaging_ext::send_raw(channel, &payload) {
                    Ok(()) => Ok(Some("raw sent".into())),
                    Err(e) => Ok(Some(format!("error {e}"))),
                }
            }
            "mc81cancel" => match messaging::cancel(u64::MAX) {
                Ok(()) => Ok(Some("cancel ok".into())),
                Err(e) => Ok(Some(format!("error {e}"))),
            },
            "mc81outgoing" => {
                self.outgoing_cancel = text == "on";
                Ok(Some(format!("outgoing {}", text)))
            }
            "mc81check" => {
                let server = messaging_ext::server_schema_version()
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "none".into());
                Ok(Some(format!(
                    "server-version {server} incoming {} {}",
                    self.incoming.len(),
                    self.incoming.join(",")
                )))
            }
            _ => Ok(Some("unknown".into())),
        }
    }

    fn tick(&mut self, _tick: u64) {}

    fn messaging_message(&mut self, _packet: u64, name: &str, data: &[u8]) {
        let text = decoded_text(data);
        self.incoming.push(format!("{name}:{text}"));
        chat::show(&format!("message {name} {text}"));
    }

    fn messaging_raw(&mut self, _packet: u64, name: &str, data: &[u8]) {
        self.incoming.push(format!("raw:{name}:{}", data.len()));
        chat::show(&format!("raw {} {}", name, data.len()));
    }

    fn messaging_outgoing(&mut self, _name: &str) -> bool {
        self.outgoing_cancel
    }
}

horizon_mod_sdk::export_mod!(Port);
