//! API 105: living entity events. Each event has its own budget, per player,
//! and every mob shares one. Past it a player's use start, use stop and
//! ammunition search are refused; the rest are skipped and vanilla continues.
use super::*;

/// Callbacks per mod and tick: each player's per class, and all mobs'.
pub const PLAYER_CALLS_PER_TICK: usize = 64;
pub const MOB_CALLS_PER_TICK: usize = 256;

impl living_extra_bindings::horizon::mods::server_living_extra::Host for State {
    fn subscribe(&mut self, enabled: bool) {
        if let Some(active) = &mut self.living_extra_enabled {
            *active = enabled;
        }
    }
}

impl Mods {
    pub fn wants_living_extra(&self) -> bool {
        self.entries
            .iter()
            .filter_map(|entry| entry.run.as_ref())
            .any(|run| run.store.data().living_extra_enabled == Some(true))
    }

    /// First cancel wins; duration and projectile replacements chain. A trap
    /// or a decision the event does not take changes nothing.
    pub fn living_extra(
        &mut self,
        dimension: &str,
        mut event: LivingExtraEvent,
    ) -> LivingExtraDecision {
        use LivingExtraDecision as D;
        use LivingExtraEvent as E;
        // One class an event: flooding one never spends another's allowance.
        let (class, actor) = match &event {
            E::Jump(a) => ("jump", a),
            E::GetProjectile((a, ..)) => ("get-projectile", a),
            E::UseStart((a, ..)) => ("use-start", a),
            E::UseTick((a, ..)) => ("use-tick", a),
            E::UseStop((a, ..)) => ("use-stop", a),
            E::KilledOther((a, ..)) => ("killed-other", a),
            E::EffectApplicable((a, ..)) => ("effect", a),
            E::Death((a, ..)) => ("death", a),
        };
        // A client can flood these, so past the budget they are refused.
        let refused = actor.player.is_some()
            && matches!(event, E::UseStart(_) | E::UseStop(_) | E::GetProjectile(_));
        let player = actor.player.clone().unwrap_or_default();
        let limit = if player.is_empty() {
            MOB_CALLS_PER_TICK
        } else {
            PLAYER_CALLS_PER_TICK
        };
        let tick = self.snapshot.tick;
        let mut replaced = D::Allow;
        for i in 0..self.entries.len() {
            let Some(run) = self.entries[i].run.as_mut() else {
                continue;
            };
            let Hooks::Server(callbacks, _) = &run.hooks else {
                continue;
            };
            let Some(callback) = callbacks.living_extra else {
                continue;
            };
            let state = run.store.data_mut();
            if state.living_extra_enabled != Some(true) {
                continue;
            }
            if !channel_host::player_allowance(
                &mut state.living_extra_budget,
                class,
                &player,
                tick,
                limit,
            ) {
                if refused {
                    return D::Cancel;
                }
                continue;
            }
            let decision = self.call(i, FUEL_EVENT, |run| {
                let (decision,) =
                    callback.call(&mut run.store, (dimension.to_owned(), event.clone()))?;
                Ok(decision)
            });
            match (&mut event, decision) {
                (E::Jump(_) | E::KilledOther(_), _) => {}
                (_, Some(D::Cancel)) => return D::Cancel,
                (E::UseStart((_, _, ticks)) | E::UseTick((_, _, ticks)), Some(D::Duration(n)))
                    if n >= 0 =>
                {
                    *ticks = n;
                    replaced = D::Duration(n);
                }
                (E::GetProjectile((_, _, ammo)), Some(D::Projectile(stack)))
                    if (1..=99).contains(&stack.count) =>
                {
                    *ammo = Some(stack.clone());
                    replaced = D::Projectile(stack);
                }
                _ => {}
            }
        }
        replaced
    }
}
