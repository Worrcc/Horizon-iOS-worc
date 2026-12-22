//! API 68: capability-gated server-state callbacks (`server-state-mod`).
//!
//! Callbacks are only bound for server mods whose manifest grants
//! `server-state`, and each family is delivered only after the guest selected
//! it with `server-state.subscribe`. Advancement and team decisions run in
//! load order and stop at the first refusal. A trap or fuel overrun allows
//! the action, stops only that mod (discarding its outputs through
//! [`Mods::call`]), and later mods still hear the event. Score changes are
//! observe-only and queued until the next server tick.
use super::*;

pub(super) type ScoreChange = (String, String, Option<String>, Option<i32>);

/// Advancement decisions per player, and team decisions, per mod and tick.
const DECISIONS_PER_TICK: usize = 256;
const SCORES_PER_TICK: usize = 256;
const PENDING_SCORES: usize = 1024;

impl Mods {
    /// Whether a running mod hears of advancements (0), teams (1) or scores (2).
    pub fn wants_server_state(&self, family: usize) -> bool {
        self.entries.iter().any(|entry| {
            entry
                .run
                .as_ref()
                .is_some_and(|run| Self::server_state_eligible(run, family))
        })
    }

    fn server_state_eligible(run: &Running, family: usize) -> bool {
        let s = run.store.data();
        let subscribed = match family {
            0 => s.server_state_subscriptions.0,
            1 => s.server_state_subscriptions.1,
            2 => s.server_state_subscriptions.2,
            _ => false,
        };
        if !s.server || !s.server_state_allowed || !subscribed {
            return false;
        }
        let Hooks::Server(m, _) = &run.hooks else {
            return false;
        };
        match family {
            0 => m.advancement_added.is_some(),
            1 => m.team_changed.is_some(),
            2 => m.score_changed.is_some(),
            _ => false,
        }
    }

    fn take_stopped_only(&mut self, output_start: usize) {
        let stopped = self
            .out
            .drain(output_start..)
            .filter(|o| matches!(o, Output::Stopped { .. }))
            .collect::<Vec<_>>();
        self.out.extend(stopped);
    }

    /// A player's advancement gained `criteria`. Returns true when the grant
    /// may proceed; false refuses it (first subscribed mod to return true
    /// from `advancement-added` wins). A trap allows the grant and stops only
    /// that mod; past the player's budget the grant is refused.
    pub fn advancement_added(
        &mut self,
        player: &str,
        advancement: &str,
        criteria: &[String],
    ) -> bool {
        let tick = self.snapshot.tick;
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::server_state_eligible(r, 0) {
                continue;
            }
            {
                let run = self.entries[i].run.as_mut().unwrap();
                let data = run.store.data_mut();
                if !channel_host::player_allowance(
                    &mut data.server_state_budget,
                    "advancement-added",
                    player,
                    tick,
                    DECISIONS_PER_TICK,
                ) {
                    return false;
                }
            }
            let output_start = self.out.len();
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(false);
                };
                let Some(f) = m.advancement_added else {
                    return Ok(false);
                };
                let (refuse,) = f.call(
                    &mut run.store,
                    (player.into(), advancement.into(), criteria.to_vec()),
                )?;
                Ok(refuse)
            });
            if result.is_none() {
                self.take_stopped_only(output_start);
            }
            if result == Some(true) {
                return false;
            }
        }
        true
    }

    /// A team changed. Returns true when the mutation may proceed; false
    /// refuses it (first subscribed mod to return false from `team-changed`
    /// wins). A trap allows the mutation and stops only that mod; past the
    /// budget the mutation is refused.
    pub fn team_changed(
        &mut self,
        team: &Team,
        action: &str,
        members: &[String],
        state_changed: bool,
    ) -> bool {
        let tick = self.snapshot.tick;
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::server_state_eligible(r, 1) {
                continue;
            }
            {
                let run = self.entries[i].run.as_mut().unwrap();
                let data = run.store.data_mut();
                if !channel_host::player_allowance(
                    &mut data.server_state_budget,
                    "team-changed",
                    "",
                    tick,
                    DECISIONS_PER_TICK,
                ) {
                    return false;
                }
            }
            let output_start = self.out.len();
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(true);
                };
                let Some(f) = m.team_changed else {
                    return Ok(true);
                };
                let (allowed,) = f.call(
                    &mut run.store,
                    (
                        team.clone(),
                        action.into(),
                        members.to_vec(),
                        state_changed,
                    ),
                )?;
                Ok(allowed)
            });
            if result.is_none() {
                self.take_stopped_only(output_start);
            }
            if result == Some(false) {
                return false;
            }
        }
        true
    }

    /// Queue an observe-only score change for subscribed mods. Delivery waits
    /// for the next [`Mods::server_tick`] (or an explicit
    /// [`Mods::flush_server_state_scores`]).
    pub fn score_changed(
        &mut self,
        objective: &str,
        holder: &str,
        owner: Option<&str>,
        value: Option<i32>,
    ) {
        for entry in &mut self.entries {
            let Some(run) = entry.run.as_mut() else {
                continue;
            };
            if !Self::server_state_eligible(run, 2) {
                continue;
            }
            let queue = &mut run.store.data_mut().server_state_scores;
            if queue.len() >= PENDING_SCORES {
                continue;
            }
            queue.push((
                objective.to_owned(),
                holder.to_owned(),
                owner.map(str::to_owned),
                value,
            ));
        }
    }

    /// Deliver queued score callbacks in event order, at most
    /// `SCORES_PER_TICK` per mod. A trap stops only that mod.
    pub fn flush_server_state_scores(&mut self) {
        let tick = self.snapshot.tick;
        for i in 0..self.entries.len() {
            let events = {
                let Some(run) = self.entries[i].run.as_mut() else {
                    continue;
                };
                if !Self::server_state_eligible(run, 2) {
                    run.store.data_mut().server_state_scores.clear();
                    continue;
                }
                // What is over the budget waits for the next tick.
                let queue = &mut run.store.data_mut().server_state_scores;
                let now = queue.len().min(SCORES_PER_TICK);
                queue.drain(..now).collect::<Vec<_>>()
            };
            for event in events {
                let Some(run) = self.entries[i].run.as_mut() else {
                    break;
                };
                if !channel_host::allowance(
                    &mut run.store.data_mut().server_state_score_budget,
                    tick,
                    SCORES_PER_TICK,
                ) {
                    break;
                }
                let output_start = self.out.len();
                let result = self.call(i, FUEL_EVENT, |run| {
                    let Hooks::Server(m, _) = &run.hooks else {
                        return Ok(());
                    };
                    let Some(f) = m.score_changed else {
                        return Ok(());
                    };
                    f.call(
                        &mut run.store,
                        (event.0.clone(), event.1.clone(), event.2.clone(), event.3),
                    )?;
                    Ok(())
                });
                if result.is_none() {
                    self.take_stopped_only(output_start);
                    break;
                }
            }
        }
    }
}
