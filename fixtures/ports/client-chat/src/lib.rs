//! API 66: the `client-chat` hook and the player's own sends. `cc66 <mode>`
//! sets this mod's mode (tick mode cleared for the others); `incoming`
//! decides by the line's text, or by the mode, and chats what it saw; a
//! `rate66-zap` line also sends past this mod's budgets.
use horizon_mod_sdk::{
    Mod, Registration, chat,
    client_chat::{self, ClientChatDecision, ClientChatMessage},
};

struct Port {
    mode: String,
}

fn decision(plain: &str, mode: &str) -> ClientChatDecision {
    match plain {
        "cancel66" => ClientChatDecision::Cancel,
        "replace66" => ClientChatDecision::Replace("replaced66".into()),
        _ if mode == "cancel" => ClientChatDecision::Cancel,
        _ if mode == "replace" => ClientChatDecision::Replace("replaced66".into()),
        _ => ClientChatDecision::Allow,
    }
}

impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((
            Self {
                mode: String::new(),
            },
            Registration::new().command("cc66"),
        ))
    }

    fn command(&mut self, _name: &str, args: &str) -> Result<Option<String>, String> {
        self.mode = args.trim().into();
        Ok(None)
    }

    fn tick(&mut self, _tick: u64) {
        // One call per tick: the next tick sees an unchanged mode.
        if self.mode != "hold" {
            self.mode.clear();
        }
    }

    fn incoming_client_chat(&mut self, message: &ClientChatMessage) -> ClientChatDecision {
        if self.mode == "trap" {
            chat::show("before trap66");
            panic!("fixture trap");
        }
        if self.mode == "trap_send" {
            let _ = client_chat::send("trap66 sent");
            chat::show("before trap66");
            panic!("fixture trap");
        }
        if self.mode == "spin" {
            loop {
                std::hint::black_box(0);
            }
        }
        // The sends ride the same hook: five messages (the fourth and fifth
        // past the budget) and two commands (the second past its own).
        if message.plain.starts_with("rate66") {
            chat::show("before sends66");
            for i in 0..5 {
                let sent = client_chat::send(&format!("cc {i}")).is_ok();
                chat::show(&format!("send {i} {}", if sent { "ok" } else { "refused" }));
            }
            for i in 0..2 {
                let sent = client_chat::send_command("help").is_ok();
                chat::show(&format!("cmd {i} {}", if sent { "ok" } else { "refused" }));
            }
        }
        chat::show(&format!(
            "incoming {} kind={} signed={} secure={} sender={} narration={}",
            message.plain,
            message.kind,
            message.signed,
            message.secure.as_deref().unwrap_or("none"),
            message.sender,
            message.narration,
        ));
        decision(&message.plain, &self.mode)
    }
}

horizon_mod_sdk::export_mod!(Port);
