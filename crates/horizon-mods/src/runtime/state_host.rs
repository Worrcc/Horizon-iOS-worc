//! API 68: subscriptions for the additive server-state event interface.
use super::*;

mod bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-state-host" });
}
use bindings::horizon::mods::server_state;

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    server_state::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl server_state::Host for State {
    fn subscribe(&mut self, advancements: bool, changes: bool, score_values: bool) {
        if self.server && self.server_state_allowed {
            self.server_state_subscriptions = (advancements, changes, score_values);
        }
    }
}
