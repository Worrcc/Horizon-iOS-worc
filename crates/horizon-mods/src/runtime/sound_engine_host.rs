//! Sound registrations are scoped to a successful, capability-gated load.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "sound-engine-host",
});

impl horizon::mods::client_sound_engine::Host for State {
    fn bind(&mut self, event: String, source: String) -> bool {
        let Some(pending) = &mut self.sound_bindings else {
            return false;
        };
        if pending.len() >= 64
            || !resource_id(&event)
            || !resource_id(&source)
            || !self.snapshot.sound_events.contains(&source)
        {
            return false;
        }
        pending.push((event, source));
        true
    }
}

impl Mods {
    /// Rebuild direct playback bindings against the unmodified pack registry.
    pub fn sound_engine_load<'a>(
        &mut self,
        reload: bool,
        events: impl Iterator<Item = &'a String>,
    ) -> HashMap<String, String> {
        let mut bindings = HashMap::new();
        let mut events = Some(events);
        for i in 0..self.entries.len() {
            if !self.entries[i]
                .run
                .as_ref()
                .is_some_and(|r| r.sound_engine.is_some())
            {
                continue;
            }
            if let Some(events) = events.take() {
                Arc::make_mut(&mut self.snapshot).sound_events =
                    Arc::new(events.cloned().collect());
            }
            if let Some(batch) = self.call(i, FUEL_FRAME, |run| {
                run.store.data_mut().sound_bindings = Some(Vec::new());
                run.sound_engine
                    .as_ref()
                    .unwrap()
                    .horizon_mods_client_sound_engine_events()
                    .call_load(&mut run.store, reload)?;
                Ok(run.store.data_mut().sound_bindings.take().unwrap())
            }) {
                bindings.extend(batch);
            }
        }
        bindings
    }
}
