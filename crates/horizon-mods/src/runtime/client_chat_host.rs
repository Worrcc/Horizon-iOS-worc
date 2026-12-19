//! API 66: the player's own chat for capability `client-chat`: send lines
//! and commands as the player, and optional pre-display `incoming` decisions
//! after the API-55 filters (`chat_host`).
use super::*;

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "client-chat-host",
    });
}

pub use bindings::exports::horizon::mods::client_chat_events::{
    ChatDecision as ClientChatDecision, ChatMessage as ClientChatMessage,
};
pub(super) use bindings::horizon::mods::client_chat;

/// A mod's send budget: a token bucket in host time, refilled per second up
/// to the burst size, starting with one second's paying (four messages, one
/// command). The first four messages in a second pass and the fifth is
/// refused, while a mod idle for two seconds has the full burst of 8 again.
#[derive(Default)]
pub(super) struct ChatRate {
    last: Option<Instant>,
    tokens: f32,
}
impl ChatRate {
    pub(super) fn new(initial: f32) -> Self {
        Self {
            last: None,
            tokens: initial,
        }
    }
    /// Time since the last call, for [`ChatRate::take`].
    fn idle(&self) -> Duration {
        self.last.map_or(Duration::ZERO, |last| last.elapsed())
    }
    /// Refills for `elapsed` and takes one token if there is one.
    fn take(&mut self, per_second: f32, burst: f32, elapsed: Duration) -> bool {
        self.refill(per_second, burst, elapsed);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
    /// `elapsed` since the last call is worth `per_second` tokens, up to `burst`.
    fn refill(&mut self, per_second: f32, burst: f32, elapsed: Duration) {
        if self.last.is_some() {
            self.tokens = (self.tokens + elapsed.as_secs_f32() * per_second).min(burst);
        }
        self.last = Some(Instant::now());
    }
}

/// Text the game would not send: empty, over the packet's 256 UTF-16 units,
/// or with control characters (a multi-line paste collapses them before it
/// is sent; a mod's line does not, so it is refused rather than rewritten).
fn text_ok(text: &str) -> bool {
    !text.is_empty() && text.encode_utf16().count() <= 256 && !text.chars().any(char::is_control)
}

#[derive(Default)]
pub(super) struct ClientChatCallbacks {
    incoming: Option<TypedFunc<(ClientChatMessage,), (ClientChatDecision,)>>,
}

impl ClientChatCallbacks {
    pub fn new(store: &mut Store<State>, instance: &Instance) -> Self {
        let incoming = instance
            .get_export_index(&mut *store, None, "horizon:mods/client-chat-events@0.1.0")
            .and_then(|interface| {
                instance.get_export_index(&mut *store, Some(&interface), "incoming")
            })
            .and_then(|index| instance.get_typed_func(&mut *store, index).ok());
        Self { incoming }
    }
}

impl client_chat::Host for State {
    fn send(&mut self, text: String) -> Result<(), String> {
        self.client_chat_send(text)
    }

    fn send_command(&mut self, line: String) -> Result<(), String> {
        self.client_chat_send_command(line)
    }
}

impl State {
    fn client_chat_send(&mut self, text: String) -> Result<(), String> {
        if !self.client_chat_allowed {
            return Err("client-chat capability required".into());
        }
        let text = text.trim();
        if !text_ok(text) {
            return Err("chat text must be 1..=256 characters without control characters".into());
        }
        let idle = self.client_chat_sends.idle();
        if !self.client_chat_sends.take(4.0, 8.0, idle) {
            return Err("at most 4 chat messages per second (burst of 8)".into());
        }
        self.out.push(Output::ClientChatSend {
            mod_id: self.id.clone(),
            text: text.to_owned(),
        });
        Ok(())
    }

    fn client_chat_send_command(&mut self, line: String) -> Result<(), String> {
        if !self.client_chat_allowed {
            return Err("client-chat capability required".into());
        }
        let line = line.trim();
        if line.starts_with('/') {
            return Err("send-command takes the line without its slash".into());
        }
        if !text_ok(&line) {
            return Err(
                "a command line must be 1..=256 characters without control characters".into(),
            );
        }
        let idle = self.client_chat_commands.idle();
        if !self.client_chat_commands.take(1.0, 8.0, idle) {
            return Err("at most 1 command per second (burst of 8)".into());
        }
        self.out.push(Output::ClientChatSendCommand {
            mod_id: self.id.clone(),
            line: line.to_owned(),
        });
        Ok(())
    }
}

impl Mods {
    /// Whether any running client mod exports `client-chat-events.incoming`
    /// (capability `client-chat`, opted in): the game skips the hook
    /// otherwise. A component with the capability but without the export
    /// (it only sends) is skipped like an inactive opt-in.
    pub fn wants_client_chat(&self) -> bool {
        self.entries.iter().any(|entry| {
            entry
                .run
                .as_ref()
                .is_some_and(|run| run.client_chat.incoming.is_some())
        })
    }

    /// `client-chat-events.incoming` over the running mods that export it, in
    /// load order, after the API-55 filters. A replacement becomes the next
    /// mod's plain text and a literal JSON component; the walk stops at the
    /// first `cancel`, which the game obeys for this line only. A mod that
    /// traps or overruns its work limit is stopped by `call` (with its
    /// outputs) and took no part in the decision; the other mods still run.
    pub fn client_incoming_chat(&mut self, mut message: ClientChatMessage) -> ClientChatDecision {
        let original = message.plain.clone();
        let mut cancelled = false;
        for i in 0..self.entries.len() {
            if self.entries[i]
                .run
                .as_ref()
                .is_none_or(|run| run.client_chat.incoming.is_none())
            {
                continue;
            }
            let sent = message.clone();
            let call = self.call(i, FUEL_EVENT, |run| match run.client_chat.incoming {
                Some(incoming) => incoming.call(&mut run.store, (sent.clone(),)),
                None => Ok((ClientChatDecision::Allow,)),
            });
            match call {
                None => {}
                Some((ClientChatDecision::Cancel,)) => {
                    cancelled = true;
                    break;
                }
                Some((ClientChatDecision::Replace(text),)) => {
                    message.component = horizon_client_core::text::Text::literal(&text)
                        .component()
                        .to_string();
                    message.narration = message.narration.replace(&message.plain, &text);
                    message.plain = text;
                }
                Some((ClientChatDecision::Allow,)) => {}
            }
        }
        if cancelled {
            ClientChatDecision::Cancel
        } else if message.plain != original {
            ClientChatDecision::Replace(message.plain)
        } else {
            ClientChatDecision::Allow
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_text_bounds() {
        assert!(text_ok("hello"));
        assert!(!text_ok(""));
        assert!(!text_ok(&"x".repeat(257)));
        assert!(text_ok(&"x".repeat(256)));
        assert!(!text_ok("bad\nline"));
        // The packet counts UTF-16 units: 128 emoji fill it, 129 do not.
        assert!(text_ok(&"\u{1F600}".repeat(128)));
        assert!(!text_ok(&"\u{1F600}".repeat(129)));
    }

    #[test]
    fn a_chat_rate_starts_with_one_seconds_credit_and_refills() {
        let mut rate = ChatRate::new(4.0);
        for _ in 0..4 {
            assert!(rate.take(4.0, 8.0, rate.idle()));
        }
        assert!(
            !rate.take(4.0, 8.0, rate.idle()),
            "the fifth send in a second is refused"
        );
        // An idle mod gets its burst back, never more: two seconds refill 8
        // even though the bucket holds 0, and longer idles cap at the burst.
        let two = std::time::Duration::from_secs(2);
        assert!(rate.take(4.0, 8.0, two));
        for _ in 0..7 {
            assert!(rate.take(4.0, 8.0, std::time::Duration::ZERO));
        }
        assert!(!rate.take(4.0, 8.0, std::time::Duration::ZERO));
        rate.refill(4.0, 8.0, std::time::Duration::from_secs(600));
        assert_eq!(rate.tokens, 8.0, "a long idle caps at the burst");
    }

    #[test]
    fn sends_are_refused_without_the_capability_or_by_their_bounds() {
        // In debug builds the host functions are plain Rust, callable directly.
        let mut state = crate::runtime::entity_tests::state();
        assert_eq!(
            client_chat::Host::send(&mut state, "hi".into()),
            Err("client-chat capability required".into())
        );
        assert_eq!(
            client_chat::Host::send_command(&mut state, "help".into()),
            Err("client-chat capability required".into())
        );
        state.client_chat_allowed = true;
        for bad in ["", "\n", &"x".repeat(257)] {
            assert!(
                client_chat::Host::send(&mut state, bad.into()).is_err(),
                "{bad:?}"
            );
        }
        assert!(client_chat::Host::send(&mut state, "   ".into()).is_err());
        // The slash belongs to the game, not the mod.
        assert_eq!(
            client_chat::Host::send_command(&mut state, "/help".into()),
            Err("send-command takes the line without its slash".into())
        );
        assert_eq!(
            client_chat::Host::send_command(&mut state, " /help ".into()),
            Err("send-command takes the line without its slash".into())
        );
        assert!(state.out.is_empty(), "refused inputs must not queue sends");
        state.out.clear();
        assert!(client_chat::Host::send(&mut state, "  hello  ".into()).is_ok());
        assert!(client_chat::Host::send_command(&mut state, " help ".into()).is_ok());
        assert!(matches!(
            state.out.as_slice(),
            [Output::ClientChatSend { text, .. }, Output::ClientChatSendCommand { line, .. }]
                if text == "hello" && line == "help"
        ));
    }

    #[test]
    fn a_mod_without_the_capability_never_gets_the_budgets() {
        let mut state = crate::runtime::entity_tests::state();
        state.client_chat_allowed = false;
        for _ in 0..4 {
            let _ = client_chat::Host::send_command(&mut state, "help".into());
        }
        state.client_chat_allowed = true;
        // The refusals spent nothing: the first real command passes.
        assert!(client_chat::Host::send_command(&mut state, "help".into()).is_ok());
    }
}
