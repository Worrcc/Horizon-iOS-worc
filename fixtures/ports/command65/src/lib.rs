//! API 65: the structured `command-dispatching` hook. `command65 <mode>`
//! sets this mod's mode; the hook broadcasts what it saw and decides by the
//! dispatched command's name.
use horizon_mod_sdk::server::*;

struct Port {
    mode: String,
}

impl Port {
    fn event(&self, text: String) {
        players::broadcast(&format!("dispatch {text}"));
        if self.mode == "trap" {
            panic!("fixture trap");
        }
    }
}

fn dispatch_decision(dispatch: &CommandDispatch) -> DispatchDecision {
    match dispatch.name.as_str() {
        "cancel65" => DispatchDecision::Cancel,
        "reply65" => DispatchDecision::Reply(Some("fixture reply".into())),
        "large65" => DispatchDecision::Reply(Some("x".repeat(257))),
        "control65" => DispatchDecision::Reply(Some("bad\nreply".into())),
        _ => DispatchDecision::Allow,
    }
}

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        server_hooks::set_event_hooks(EventConfig {
            command_dispatching: true,
            ..Default::default()
        });
        Ok((
            Self {
                mode: String::new(),
            },
            Registration::new().command("command65"),
        ))
    }
    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        self.mode = args.text().trim().into();
        if self.mode == "off" {
            server_hooks::set_event_hooks(EventConfig::default());
        }
        Ok(None)
    }
    fn command_dispatching(&mut self, dispatch: &CommandDispatch) -> DispatchDecision {
        if self.mode == "cancel" {
            // No broadcast: a later mod hearing nothing of this dispatch is
            // the observable.
            return DispatchDecision::Cancel;
        }
        if let Some(name) = self.mode.strip_prefix("only:") {
            // One command's gate: it is cancelled silently (the engine path
            // must then run nothing), every other dispatch is heard as
            // usual.
            if dispatch.name == name {
                return DispatchDecision::Cancel;
            }
        }
        if let Some(name) = self.mode.strip_prefix("reply:") {
            // One command answered instead of run.
            if dispatch.name == name {
                return DispatchDecision::Reply(Some("fixture reply".into()));
            }
        }
        let who = if dispatch.source.console {
            "console".to_string()
        } else if let Some(player) = &dispatch.source.player {
            format!("player {}", player.id)
        } else {
            format!(
                "mod {}",
                dispatch.source.mod_id.as_deref().unwrap_or("unknown")
            )
        };
        self.event(format!(
            "{} {} {who} mod-registered {}",
            dispatch.name, dispatch.args, dispatch.mod_registered
        ));
        dispatch_decision(dispatch)
    }
}

horizon_mod_sdk::export_server_mod!(Port);
