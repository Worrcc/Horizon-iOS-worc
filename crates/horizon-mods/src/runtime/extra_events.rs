//! API 101: server events no other row carries.
use super::*;

impl server_extra_bindings::horizon::mods::server_extra_events::Host for State {
    fn subscribe(&mut self, enabled: bool) {
        if let Some(active) = &mut self.extra_events_enabled {
            *active = enabled;
        }
    }
}

impl Mods {
    pub fn wants_extra_events(&self) -> bool {
        self.entries
            .iter()
            .filter_map(|entry| entry.run.as_ref())
            .any(|run| run.store.data().extra_events_enabled == Some(true))
    }

    /// First cancel wins; experience replacements chain. A trap or an invalid
    /// decision changes nothing, and each mod hears 256 events of each kind a tick at most.
    pub fn extra_event(
        &mut self,
        tick: u64,
        dimension: &str,
        mut event: ExtraEvent,
    ) -> ExtraDecision {
        let mut replaced = None;
        for i in 0..self.entries.len() {
            let Some(run) = self.entries[i].run.as_mut() else {
                continue;
            };
            let Hooks::Server(callbacks, _) = &run.hooks else {
                continue;
            };
            let Some(callback) = callbacks.extra_event else {
                continue;
            };
            let state = run.store.data_mut();
            let kind = match event {
                ExtraEvent::SwapHands(_) => 0,
                ExtraEvent::DifficultyChanged(_) => 1,
                ExtraEvent::ExperienceDrop(_) => 2,
                ExtraEvent::FluidFlow(_) => 3,
            };
            if state.extra_events_enabled != Some(true)
                || !channel_host::allowance(&mut state.extra_events_budget[kind], tick, 256)
            {
                continue;
            }
            self.set_event_tick(tick);
            let decision = self.call(i, FUEL_EVENT, |run| {
                let (decision,) =
                    callback.call(&mut run.store, (dimension.to_owned(), event.clone()))?;
                Ok(decision)
            });
            match (&mut event, decision) {
                (ExtraEvent::DifficultyChanged(_), _) => {}
                (_, Some(ExtraDecision::Cancel)) => return ExtraDecision::Cancel,
                (ExtraEvent::ExperienceDrop((_, _, amount)), Some(ExtraDecision::Replace(n)))
                    if (0..=32767).contains(&n) =>
                {
                    *amount = n;
                    replaced = Some(n);
                }
                _ => {}
            }
        }
        replaced.map_or(ExtraDecision::Allow, ExtraDecision::Replace)
    }
}
