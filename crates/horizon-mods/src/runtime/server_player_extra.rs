//! API 104. Only server components granted `server-player-extra` bind this
//! world.
//!
//! Observations (item smelted and smithed, entity tracking, player clone,
//! level change, save and load) are watched in load order. Game mode changes,
//! orb pickups and experience changes are vetoes: the first cancel wins, and
//! experience replacements chain in load order.
//!
//! Observations and vetoes keep separate per-player call budgets of 256 calls
//! a tick. A noisy observation stream cannot silence vetoes, and a client
//! that floods vetoable events is refused (the action is cancelled) past the
//! budget; the mod keeps running. A trap discards the failing call's outputs
//! and stops only that mod.
use super::*;

/// Calls per player per tick for observations (smelt, smith, tracking, clone,
/// level change, save and load).
pub const PLAYER_EXTRA_OBSERVE_CALLS_PER_PLAYER_TICK: usize = 256;
/// Calls per player per tick for vetoes (game mode change, orb pickup and
/// experience change).
pub const PLAYER_EXTRA_VETO_CALLS_PER_PLAYER_TICK: usize = 256;

fn player_name(event: &PlayerEvent) -> &str {
    match event {
        PlayerEvent::ItemSmelted((_, name, _, _))
        | PlayerEvent::ItemSmithed((_, name, _, _))
        | PlayerEvent::StartTracking((_, name, _, _, _))
        | PlayerEvent::StopTracking((_, name, _, _, _))
        | PlayerEvent::GameModeChange((_, name, _, _))
        | PlayerEvent::PlayerClone((_, name, _))
        | PlayerEvent::ExperienceOrbPickup((_, name, _, _, _))
        | PlayerEvent::XpChange((_, name, _, _))
        | PlayerEvent::LevelChange((_, name, _, _))
        | PlayerEvent::SaveToFile((_, name, _))
        | PlayerEvent::LoadFromFile((_, name, _)) => name,
    }
}

fn is_veto(event: &PlayerEvent) -> bool {
    matches!(
        event,
        PlayerEvent::GameModeChange(_)
            | PlayerEvent::ExperienceOrbPickup(_)
            | PlayerEvent::XpChange(_)
    )
}

impl server_player_extra_bindings::horizon::mods::server_player_extra::Host for State {
    fn subscribe(&mut self, enabled: bool) {
        if let Some(active) = &mut self.player_extra_enabled {
            *active = enabled;
        }
    }
}

impl Mods {
    pub fn wants_player_extra(&self) -> bool {
        self.entries.iter().any(|entry| {
            let Some(run) = entry.run.as_ref() else {
                return false;
            };
            run.store.data().player_extra_enabled == Some(true)
                && matches!(
                    &run.hooks,
                    Hooks::Server(callbacks, _) if callbacks.player_event.is_some()
                )
        })
    }

    /// First cancel wins; experience replacements chain. A trap or invalid
    /// decision changes nothing. Observations and vetoes have separate
    /// per-player budgets per tick; overrun skips observations and refuses
    /// vetoes without stopping the mod.
    pub fn player_event(&mut self, tick: u64, mut event: PlayerEvent) -> PlayerDecision {
        let veto = is_veto(&event);
        let player = player_name(&event).to_owned();
        let callback_name = if veto {
            "player-extra-veto"
        } else {
            "player-extra-observe"
        };
        let limit = if veto {
            PLAYER_EXTRA_VETO_CALLS_PER_PLAYER_TICK
        } else {
            PLAYER_EXTRA_OBSERVE_CALLS_PER_PLAYER_TICK
        };
        let mut replaced = None;
        for i in 0..self.entries.len() {
            let Some(run) = self.entries[i].run.as_mut() else {
                continue;
            };
            let Hooks::Server(callbacks, _) = &run.hooks else {
                continue;
            };
            let Some(callback) = callbacks.player_event else {
                continue;
            };
            let state = run.store.data_mut();
            if state.player_extra_enabled != Some(true) {
                continue;
            }
            let allowed = if veto {
                channel_host::player_allowance(
                    &mut state.player_extra_veto_budget,
                    callback_name,
                    &player,
                    tick,
                    limit,
                )
            } else {
                channel_host::player_allowance(
                    &mut state.player_extra_observe_budget,
                    callback_name,
                    &player,
                    tick,
                    limit,
                )
            };
            if !allowed {
                if veto {
                    return PlayerDecision::Cancel;
                }
                continue;
            }
            self.set_event_tick(tick);
            let decision = self.call(i, FUEL_EVENT, |run| {
                let (decision,) = callback.call(&mut run.store, (event.clone(),))?;
                Ok(decision)
            });
            match (&mut event, decision) {
                (_, Some(PlayerDecision::Cancel)) if veto => return PlayerDecision::Cancel,
                (PlayerEvent::XpChange((_, _, amount, _)), Some(PlayerDecision::Replace(n))) => {
                    *amount = n;
                    replaced = Some(n);
                }
                _ => {}
            }
        }
        replaced.map_or(PlayerDecision::Allow, PlayerDecision::Replace)
    }

    /// Forget per-tick player-extra budgets when leaving a world.
    pub fn clear_player_extra(&mut self) {
        for entry in &mut self.entries {
            let Some(run) = entry.run.as_mut() else {
                continue;
            };
            let state = run.store.data_mut();
            state.player_extra_observe_budget = Default::default();
            state.player_extra_veto_budget = Default::default();
        }
    }

    /// API 104 clean-up through `clear_mod_edits`: unsubscribe a stopped or
    /// failed mod and drop its budgets.
    pub fn clear_player_extra_edits(&mut self, mod_id: &str) {
        for entry in &mut self.entries {
            if !entry
                .manifest
                .as_ref()
                .is_some_and(|manifest| manifest.id == mod_id)
            {
                continue;
            }
            let Some(run) = entry.run.as_mut() else {
                continue;
            };
            let state = run.store.data_mut();
            state.player_extra_enabled = state.player_extra_enabled.map(|_| false);
            state.player_extra_observe_budget = Default::default();
            state.player_extra_veto_budget = Default::default();
        }
    }
}
