//! API 67/78 server fixture (`ms78 <command>`). Message names are
//! `ping` (server to client, one text field), `pong` (client to server,
//! one text field) and raw payloads on the same negotiated channel.
use horizon_mod_sdk::{
    messaging, messaging_ext,
    server::{Args, Player, Registration, ServerMod},
};

struct Port {
    trap_action: bool,
    trap_raw: bool,
    cancel_next: bool,
    cancel_wrong: bool,
    last_raw: String,
    last_action: String,
}

fn encoded_text(text: &str) -> Vec<u8> {
    let mut data = (text.len() as u32).to_be_bytes().to_vec();
    data.extend_from_slice(text.as_bytes());
    data
}

fn reply(error: bool, text: impl Into<String>) {
    let text = text.into();
    if error {
        horizon_mod_sdk::server::players::broadcast(&format!("error {text}"));
    } else {
        horizon_mod_sdk::server::players::broadcast(&text);
    }
}

impl ServerMod for Port {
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
        messaging::subscribe(&["pong".into()])?;
        messaging_ext::subscribe_raw(&["raw-rx".into(), "ping".into(), "pong".into()])?;
        Ok((
            Self {
                trap_action: false,
                trap_raw: false,
                cancel_next: false,
                cancel_wrong: false,
                last_raw: String::new(),
                last_action: String::new(),
            },
            Registration::new()
                .command("ms78")
                .command("ms78ver")
                .command("ms78send")
                .command("ms78raw")
                .command("ms78action")
                .command("ms78trap")
                .command("ms78trapr")
                .command("ms78check")
                .command("ms78outgoing")
                .on_tick(),
        ))
    }

    fn command(
        &mut self,
        player: &Player,
        name: &str,
        args: &Args,
    ) -> Result<Option<String>, String> {
        let text = args.text().trim().to_string();
        match name {
            "ms78" => {
                let id = player.id.clone();
                Ok(Some(format!("hello {id}")))
            }
            "ms78ver" => match messaging_ext::set_schema_version(text.parse().unwrap_or(0)) {
                Ok(()) => Ok(Some("schema set".into())),
                Err(e) => Ok(Some(format!("error {e}"))),
            },
            "ms78send" => {
                let mut parts = text.splitn(4, ' ');
                let first = parts.next().unwrap_or("");
                let second = parts.next().unwrap_or("");
                let third = parts.next().unwrap_or("");
                let fourth = parts.next().unwrap_or("");
                let result = if first == "to" {
                    messaging::send_to(second, third, &encoded_text(fourth))
                } else {
                    let rest = if third.is_empty() { second.to_owned() } else { format!("{second} {third}") };
                    messaging::send(first, &encoded_text(&rest))
                };
                match result {
                    Ok(()) => Ok(Some("sent".into())),
                    Err(e) => Ok(Some(format!("error {e}"))),
                }
            }
            "ms78raw" => {
                let mut parts = text.splitn(4, ' ');
                let first = parts.next().unwrap_or("");
                let second = parts.next().unwrap_or("");
                let third = parts.next().unwrap_or("");
                let fourth = parts.next().unwrap_or("");
                let result = if first == "to" {
                    messaging_ext::send_raw_to(second, third, fourth.as_bytes())
                } else {
                    let rest = if third.is_empty() { second.to_owned() } else { format!("{second} {third}") };
                    messaging_ext::send_raw(first, rest.as_bytes())
                };
                match result {
                    Ok(()) => Ok(Some("raw sent".into())),
                    Err(e) => Ok(Some(format!("error {e}"))),
                }
            }
            "ms78action" => {
                self.cancel_next = text == "cancel";
                self.cancel_wrong = text == "wrong";
                Ok(Some(format!("action {text}")))
            }
            "ms78trap" => {
                self.trap_action = text == "on";
                Ok(Some(format!("trap {text}")))
            }
            "ms78trapr" => {
                self.trap_raw = text == "on";
                Ok(Some(format!("trap raw {text}")))
            }
            "ms78check" => {
                let server = messaging_ext::player_schema_version(&text)
                    .or_else(|| messaging_ext::player_schema_version(&player.id))
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "none".into());
                Ok(Some(format!(
                    "player-version {server} last-raw {} last-action {}",
                    self.last_raw,
                    if self.last_action.is_empty() {
                        "none".into()
                    } else {
                        self.last_action.clone()
                    }
                )))
            }
            "ms78outgoing" => Ok(Some("outgoing false".into())),
            _ => Ok(Some("unknown".into())),
        }
    }

    fn tick(&mut self, _tick: u64) {
        self.cancel_next = false;
        self.cancel_wrong = false;
    }

    fn messaging_message(&mut self, _packet: u64, name: &str, data: &[u8]) {
        reply(false, format!("message {} {}", name, data.len()));
    }

    fn messaging_raw(&mut self, _packet: u64, name: &str, data: &[u8]) {
        self.last_raw = format!("{name}:{}", data.len());
        reply(false, format!("raw {} {}", name, data.len()));
        if self.trap_raw && name == "raw-rx" {
            let _ = messaging::send("ping", &encoded_text("trap"));
            panic!("fixture raw trap");
        }
    }

    fn messaging_action(&mut self, packet: u64, _player: &str, name: &str) -> bool {
        self.last_action = format!("{name}:{packet}");
        reply(false, format!("action {name} {packet}"));
        if self.trap_action && name == "use-item" {
            let _ = messaging::send("ping", b"\0\0\0\0ping");
            panic!("fixture action trap");
        }
        if self.cancel_next && name == "player-action" {
            let _ = messaging::cancel(packet);
        }
        if self.cancel_wrong && name == "player-action" {
            let _ = messaging::cancel(packet.wrapping_add(1));
        }
        false
    }
}

horizon_mod_sdk::export_server_mod!(Port);
