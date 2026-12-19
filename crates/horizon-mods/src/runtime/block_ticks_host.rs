//! API 68: capability-gated server block tick subscriptions.
use super::*;
use server_block_ticks_bindings::horizon::mods::server_block_ticks;

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    server_block_ticks::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl server_block_ticks::Host for State {
    fn watch(&mut self, ids: Vec<String>) -> Result<(), String> {
        if !self.server || !self.server_block_ticks_allowed {
            return Err("server-block-ticks capability required on server".into());
        }
        super::validate_watches(&ids)?;
        self.server_block_tick_watches = ids;
        Ok(())
    }

    fn reschedule(&mut self, _pos: (String, i32, i32, i32), delay: u32) -> Result<(), String> {
        if !self.server || !self.server_block_ticks_allowed {
            return Err("server-block-ticks capability required on server".into());
        }
        if !(1..=72000).contains(&delay) {
            return Err("delay must be 1..=72000".into());
        }
        Err("no pending block tick at that position".into())
    }

    fn subscribe(&mut self, ticks: bool, neighbours: bool, random: bool) {
        if self.server && self.server_block_ticks_allowed {
            self.server_block_tick_subscriptions = (ticks, neighbours, random);
        }
    }
}
