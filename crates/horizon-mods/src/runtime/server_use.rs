//! API 68: capability-gated raw server-use subscriptions and callbacks.
//!
//! `server-use.subscribe(use, interact, attack)` selects the use,
//! block-interaction and attack families. `before-use` and `before-attack`
//! run in load order: `cancel` stops the action and later mods, `finish`
//! allows the action and stops consulting later mods, and `allow` continues.
//! A trap, fuel overrun or per-tick budget overrun allows the action, stops
//! only that mod and discards its outputs. `after-use` and `after-interact`
//! observe completed vanilla effects; a trap stops only that mod.
use super::*;
use server_use_bindings::exports::horizon::mods::server_use_events::{
    Decision as UseDecision, UseContext as WitUseContext,
};

/// Callbacks accepted per mod per tick across all four server-use callbacks.
pub const SERVER_USE_CALLS_PER_TICK: usize = 256;

/// Context for a raw use action.
#[derive(Clone, Debug, PartialEq)]
pub struct ServerUseContext {
    /// 0 for the main hand, 1 for the off hand.
    pub hand: u8,
    pub sneaking: bool,
    /// Exact hit point of a block interaction, when there was one.
    pub hit: Option<(f64, f64, f64)>,
    /// 0 down, 1 up, 2 north, 3 south, 4 west, 5 east.
    pub face: i32,
}

/// Result of consulting subscribed mods before a use or attack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerUseDecision {
    Allow,
    Cancel,
    Finish,
}

impl ServerUseContext {
    fn to_wit(&self) -> WitUseContext {
        WitUseContext {
            hand: self.hand,
            sneaking: self.sneaking,
            hit: self.hit,
            face: self.face,
        }
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    server_use_bindings::horizon::mods::server_use::add_to_linker::<State, HasSelf<State>>(
        linker,
        |s| s,
    )
}

impl server_use_bindings::horizon::mods::server_use::Host for State {
    fn subscribe(&mut self, r#use: bool, interact: bool, attack: bool) {
        if self.server && self.server_use_allowed {
            self.server_use_subscriptions = (r#use, interact, attack);
        }
    }
}

impl Mods {
    fn server_use_eligible(run: &Running, family: usize) -> bool {
        let s = run.store.data();
        if !s.server || !s.server_use_allowed {
            return false;
        }
        let subscribed = match family {
            0 => s.server_use_subscriptions.0,
            1 => s.server_use_subscriptions.1,
            2 => s.server_use_subscriptions.2,
            _ => false,
        };
        if !subscribed {
            return false;
        }
        let Hooks::Server(m, _) = &run.hooks else {
            return false;
        };
        match family {
            0 => m.before_use.is_some() || m.after_use.is_some(),
            1 => m.after_interact.is_some(),
            2 => m.before_attack.is_some(),
            _ => false,
        }
    }

    fn take_use_stopped_only(&mut self, output_start: usize) {
        let stopped = self
            .out
            .drain(output_start..)
            .filter(|o| matches!(o, Output::Stopped { .. }))
            .collect::<Vec<_>>();
        self.out.extend(stopped);
    }

    /// Consume one callback from the mod's per-tick budget. On exhaustion the
    /// mod is stopped (its outputs discarded) and false returned: the action
    /// is allowed and later mods still run.
    fn server_use_budget_ok(&mut self, i: usize, output_start: usize) -> bool {
        let tick = self.snapshot.tick;
        let allowance = self.entries[i].run.as_mut().is_some_and(|run| {
            channel_host::allowance(
                &mut run.store.data_mut().server_use_budget,
                tick,
                SERVER_USE_CALLS_PER_TICK,
            )
        });
        if allowance {
            return true;
        }
        let _: Option<()> = self.call(i, FUEL_EVENT, |_| {
            Err(wasmtime::Error::msg("server-use budget exceeded"))
        });
        self.take_use_stopped_only(output_start);
        false
    }

    /// A player is about to use `item`, optionally on `block` or `entity`.
    /// Returns the decision from the first subscribed mod that cancels or
    /// finishes; trapped/budget-exhausted mods are stopped and fail open.
    pub fn before_use(
        &mut self,
        player: &str,
        item: &str,
        block: Option<(&str, i32, i32, i32)>,
        entity: Option<i32>,
        ctx: &ServerUseContext,
    ) -> ServerUseDecision {
        let block = block.map(|(state, x, y, z)| (state.to_owned(), x, y, z));
        let wit_ctx = ctx.to_wit();
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::server_use_eligible(r, 0) {
                continue;
            }
            let output_start = self.out.len();
            if !self.server_use_budget_ok(i, output_start) {
                continue;
            }
            let block = block.clone();
            let wit_ctx = wit_ctx.clone();
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(UseDecision::Allow);
                };
                let Some(f) = m.before_use else {
                    return Ok(UseDecision::Allow);
                };
                let (decision,) = f.call(
                    &mut run.store,
                    (player.to_owned(), item.to_owned(), block, entity, wit_ctx),
                )?;
                Ok(decision)
            });
            match result {
                None => {
                    self.take_use_stopped_only(output_start);
                }
                Some(UseDecision::Allow) => {}
                Some(UseDecision::Cancel) => return ServerUseDecision::Cancel,
                Some(UseDecision::Finish) => return ServerUseDecision::Finish,
            }
        }
        ServerUseDecision::Allow
    }

    /// Observe a completed item use after vanilla applied its effects.
    pub fn after_use(&mut self, player: &str, item: &str, consumed: bool) {
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::server_use_eligible(r, 0) {
                continue;
            }
            let output_start = self.out.len();
            if !self.server_use_budget_ok(i, output_start) {
                continue;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(());
                };
                if let Some(f) = m.after_use {
                    f.call(
                        &mut run.store,
                        (player.to_owned(), item.to_owned(), consumed),
                    )?;
                }
                Ok(())
            });
            if result.is_none() {
                self.take_use_stopped_only(output_start);
            }
        }
    }

    /// A player is about to attack `entity` holding `item`.
    pub fn before_attack(&mut self, player: &str, entity: i32, item: &str) -> ServerUseDecision {
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::server_use_eligible(r, 2) {
                continue;
            }
            let output_start = self.out.len();
            if !self.server_use_budget_ok(i, output_start) {
                continue;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(UseDecision::Allow);
                };
                let Some(f) = m.before_attack else {
                    return Ok(UseDecision::Allow);
                };
                let (decision,) =
                    f.call(&mut run.store, (player.to_owned(), entity, item.to_owned()))?;
                Ok(decision)
            });
            match result {
                None => {
                    self.take_use_stopped_only(output_start);
                }
                Some(UseDecision::Allow) => {}
                Some(UseDecision::Cancel) => return ServerUseDecision::Cancel,
                Some(UseDecision::Finish) => return ServerUseDecision::Finish,
            }
        }
        ServerUseDecision::Allow
    }

    /// Observe a block interaction after vanilla applied its effects.
    pub fn after_interact(&mut self, player: &str, block: (&str, i32, i32, i32), changed: bool) {
        let block = (block.0.to_owned(), block.1, block.2, block.3);
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::server_use_eligible(r, 1) {
                continue;
            }
            let output_start = self.out.len();
            if !self.server_use_budget_ok(i, output_start) {
                continue;
            }
            let block = block.clone();
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(());
                };
                if let Some(f) = m.after_interact {
                    f.call(&mut run.store, (player.to_owned(), block, changed))?;
                }
                Ok(())
            });
            if result.is_none() {
                self.take_use_stopped_only(output_start);
            }
        }
    }

    /// Forget per-tick server-use budgets (called when leaving a world).
    pub fn clear_server_use(&mut self) {
        for entry in &mut self.entries {
            if let Some(run) = entry.run.as_mut() {
                run.store.data_mut().server_use_budget = (None, 0);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn server_use_host_test_state() -> State {
        entity_tests::state()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscribe_requires_server_capability_and_server() {
        use server_use_bindings::horizon::mods::server_use::Host;

        let mut s = Mods::server_use_host_test_state();
        Host::subscribe(&mut s, true, true, true);
        assert_eq!(s.server_use_subscriptions, (false, false, false));
        s.server = true;
        Host::subscribe(&mut s, true, true, true);
        assert_eq!(s.server_use_subscriptions, (false, false, false));
        s.server_use_allowed = true;
        Host::subscribe(&mut s, true, false, true);
        assert_eq!(s.server_use_subscriptions, (true, false, true));
    }
}
