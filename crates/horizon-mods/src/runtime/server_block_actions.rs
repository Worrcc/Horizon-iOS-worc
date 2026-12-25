//! API 121. Only server components granted server-block-actions bind this
//! world. Players drive both events, so each player has a budget per tick;
//! past it the mod keeps running and the block stays as it is.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "server-block-actions-host",
});

use exports::horizon::mods::server_block_actions::ToolDecision;
pub use exports::horizon::mods::server_block_actions::{ToolAction, ToolUse, Trample};

impl Mods {
    /// Whether any mod hears these: the game builds no arguments otherwise.
    pub fn wants_block_actions(&self) -> bool {
        self.entries.iter().any(|entry| {
            matches!(
                entry.run.as_ref().map(|r| &r.hooks),
                Some(Hooks::Server(m, _)) if m.block_actions.is_some()
            )
        })
    }

    /// None: not a listener. Some(false): past the budget.
    fn block_listener(
        &mut self,
        i: usize,
        callback: &'static str,
        player: &str,
        limit: usize,
    ) -> Option<bool> {
        let tick = self.snapshot.tick;
        let Some(Hooks::Server(m, _)) = self.entries[i].run.as_mut().map(|r| &mut r.hooks) else {
            return None;
        };
        m.block_actions.as_ref()?;
        let budget = &mut m.block_actions_budget;
        Some(channel_host::player_allowance(
            budget, callback, player, tick, limit,
        ))
    }

    /// NeoForge FarmlandTrampleEvent: whether the farmland turns to dirt.
    pub fn farmland_trample(&mut self, event: &Trample) -> bool {
        // Mobs share an allowance of their own, no player's.
        let (callback, player, limit) = match &event.player {
            Some(player) => ("trample", player.as_str(), 16),
            None => ("mob-trample", "", 256),
        };
        for i in 0..self.entries.len() {
            match self.block_listener(i, callback, player, limit) {
                None => continue,
                Some(false) => return false,
                Some(true) => {}
            }
            let answer = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    unreachable!()
                };
                m.block_actions
                    .as_ref()
                    .unwrap()
                    .horizon_mods_server_block_actions()
                    .call_farmland_trample(&mut run.store, event)
            });
            if answer == Some(false) {
                return false;
            }
        }
        true
    }

    /// NeoForge BlockToolModificationEvent: the state the block becomes, None
    /// when the tool does nothing. `known` says whether the game has a state.
    pub fn tool_modification(
        &mut self,
        mut event: ToolUse,
        known: impl Fn(&str) -> bool,
    ) -> Option<String> {
        for i in 0..self.entries.len() {
            match self.block_listener(i, "tool", &event.player, 64) {
                None => continue,
                Some(false) => return None,
                Some(true) => {}
            }
            let answer = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    unreachable!()
                };
                m.block_actions
                    .as_ref()
                    .unwrap()
                    .horizon_mods_server_block_actions()
                    .call_tool_modification(&mut run.store, &event)
            });
            match answer {
                Some(ToolDecision::Cancel) => return None,
                Some(ToolDecision::Replace(state)) if known(&state) => event.becomes = state,
                _ => {}
            }
        }
        Some(event.becomes)
    }
}
