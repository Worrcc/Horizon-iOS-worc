//! API 106: server world and block events.
use super::*;

/// Callbacks a mod hears of each kind, per player and tick.
const LIMIT: usize = 256;

impl server_world_extra_bindings::horizon::mods::server_world_extra::Host for State {
    fn subscribe(&mut self, enabled: bool) {
        if let Some(active) = &mut self.world_extra_enabled {
            *active = enabled;
        }
    }
}

impl Mods {
    pub fn wants_world_extra(&self) -> bool {
        self.entries
            .iter()
            .filter_map(|entry| entry.run.as_ref())
            .any(|run| run.store.data().world_extra_enabled == Some(true))
    }

    /// Cancel wins at once; replacements chain. `exists` says whether a
    /// replacement's block id (fluid-place-block) or entity id
    /// (potential-spawns) is registered; an invalid decision changes nothing.
    /// `player` is the acting player's id, empty when the world acted.
    pub fn world_extra_event(
        &mut self,
        tick: u64,
        dimension: &str,
        player: &str,
        mut event: WorldExtraEvent,
        exists: &dyn Fn(&str) -> bool,
    ) -> WorldExtraDecision {
        use WorldExtraDecision as D;
        use WorldExtraEvent as E;
        let (kind, veto) = match event {
            E::ExplosionStart(_) => ("explosion-start", true),
            E::FluidPlaceBlock(_) => ("fluid-place-block", true),
            E::PortalSpawn(_) => ("portal-spawn", true),
            E::LevelLoad(_) => ("level-load", false),
            E::LevelUnload(_) => ("level-unload", false),
            E::PotentialSpawns(_) => ("potential-spawns", false),
            E::PotionBrewPre(_) => ("potion-brew-pre", true),
        };
        let mut replaced = D::Allow;
        for i in 0..self.entries.len() {
            let Some(run) = self.entries[i].run.as_mut() else {
                continue;
            };
            let Hooks::Server(callbacks, _) = &run.hooks else {
                continue;
            };
            let Some(callback) = callbacks.world_extra else {
                continue;
            };
            let state = run.store.data_mut();
            if state.world_extra_enabled != Some(true) {
                continue;
            }
            if !channel_host::player_allowance(
                &mut state.world_extra_budget,
                kind,
                player,
                tick,
                LIMIT,
            ) {
                if veto {
                    return D::Cancel;
                }
                continue;
            }
            self.set_event_tick(tick);
            let decision = self.call(i, FUEL_EVENT, |run| {
                let (decision,) =
                    callback.call(&mut run.store, (dimension.to_owned(), event.clone()))?;
                Ok(decision)
            });
            match (&mut event, decision) {
                (E::LevelLoad(_) | E::LevelUnload(_), _) => {}
                (_, Some(D::Cancel)) => return D::Cancel,
                (E::FluidPlaceBlock((_, _, new, _)), Some(D::ReplaceBlock(id))) if exists(&id) => {
                    new.clone_from(&id);
                    replaced = D::ReplaceBlock(id);
                }
                (E::PotentialSpawns((_, _, list)), Some(D::ReplaceSpawns(entries)))
                    if entries.len() <= 256
                        && entries.iter().all(|e| {
                            (1..=1_000_000).contains(&e.weight)
                                && e.min <= e.max
                                && e.max <= 1000
                                && exists(&e.entity)
                        }) =>
                {
                    list.clone_from(&entries);
                    replaced = D::ReplaceSpawns(entries);
                }
                _ => {}
            }
        }
        replaced
    }
}
