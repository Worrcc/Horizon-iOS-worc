//! Optional browser visibility observation (API 72).
use super::*;

#[derive(Default)]
pub(super) struct Callbacks(Option<TypedFunc<(), ()>>);

impl Callbacks {
    pub(super) fn new(store: &mut Store<State>, instance: &Instance, enabled: bool) -> Self {
        let callback = enabled
            .then(|| {
                instance.get_export_index(&mut *store, None, "horizon:mods/browser-events@0.1.0")
            })
            .flatten()
            .and_then(|interface| {
                instance.get_export_index(&mut *store, Some(&interface), "panel-opened")
            })
            .and_then(|index| instance.get_typed_func(&mut *store, index).ok());
        Self(callback)
    }
}

impl Mods {
    /// The UI capability's recipe panel became visible for this mod.
    pub fn browser_panel_opened(&mut self, owner: usize) {
        let Some(callback) = self
            .entries
            .get(owner)
            .and_then(|entry| entry.run.as_ref())
            .and_then(|run| run.browser_events.0.clone())
        else {
            return;
        };
        self.call(owner, FUEL_EVENT, |run| callback.call(&mut run.store, ()));
    }
}
