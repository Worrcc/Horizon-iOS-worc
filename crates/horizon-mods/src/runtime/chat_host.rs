//! API 55: opt-in client chat decisions before the vanilla display path.
use super::*;

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "chat-host",
    });
}

pub use bindings::exports::horizon::mods::chat_events::{
    Decision as IncomingChatDecision, Incoming as IncomingChat,
};

#[derive(Default)]
pub(super) struct ChatCallbacks {
    filter: Option<TypedFunc<(IncomingChat,), (IncomingChatDecision,)>>,
}

impl ChatCallbacks {
    pub fn new(store: &mut Store<State>, instance: &Instance) -> Self {
        let filter = instance
            .get_export_index(&mut *store, None, "horizon:mods/chat-events@0.1.0")
            .and_then(|interface| {
                instance.get_export_index(&mut *store, Some(&interface), "filter")
            })
            .and_then(|index| instance.get_typed_func(&mut *store, index).ok());
        Self { filter }
    }
}

impl Mods {
    /// Whether any running client mod both exported the callback and opted in.
    pub fn wants_incoming_chat(&self) -> bool {
        self.entries.iter().any(|entry| {
            entry
                .run
                .as_ref()
                .is_some_and(|run| run.chat.filter.is_some() && run.store.data().incoming_filter)
        })
    }

    /// Compose filters in load order. A replacement is plain literal text and
    /// becomes the next callback's text and JSON component; suppression is final.
    /// A trapped/stopped mod allows the current message, as other event hooks do.
    pub fn incoming_chat(&mut self, mut message: IncomingChat) -> IncomingChatDecision {
        let mut replaced = false;
        for i in 0..self.entries.len() {
            let Some(filter) = self.entries[i].run.as_ref().and_then(|run| {
                if run.store.data().incoming_filter {
                    run.chat.filter
                } else {
                    None
                }
            }) else {
                continue;
            };
            let call = self.call(i, FUEL_EVENT, |run| {
                filter.call(&mut run.store, (message.clone(),))
            });
            match call {
                Some((IncomingChatDecision::Suppress,)) => {
                    return IncomingChatDecision::Suppress;
                }
                Some((IncomingChatDecision::Replace(replacement),)) => {
                    replaced = true;
                    message.component = horizon_client_core::text::Text::literal(&replacement)
                        .component()
                        .to_string();
                    message.text = replacement;
                }
                Some((IncomingChatDecision::Allow,)) | None => {}
            }
        }
        if replaced {
            IncomingChatDecision::Replace(message.text)
        } else {
            IncomingChatDecision::Allow
        }
    }
}
