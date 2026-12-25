//! API 59 optional observations. Never add these to the required client exports.
use super::*;

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "server-lifecycle-host",
    });
}
use bindings::horizon::mods::server_lifecycle;

/// API 69: link the save-pass opt-in into every guest.
pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    server_lifecycle::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl server_lifecycle::Host for State {
    fn set_save_begin(&mut self, enabled: bool) {
        if self.server {
            self.lifecycle.3 = enabled;
        }
    }
}

#[derive(Default)]
pub(super) struct Callbacks {
    start_tick: Option<TypedFunc<(u64,), ()>>,
    end_tick: Option<TypedFunc<(u64,), ()>>,
    shutdown: Option<TypedFunc<(), ()>>,
    connect: Option<TypedFunc<(String,), ()>>,
    disconnect: Option<TypedFunc<(String,), ()>>,
    world_unload: Option<TypedFunc<(String,), ()>>,
    reloaded: Option<TypedFunc<(u64,), ()>>,
}

impl Callbacks {
    pub(super) fn new(
        store: &mut Store<State>,
        instance: &Instance,
        m: &Manifest,
        server: bool,
    ) -> Self {
        let client = !server && m.capabilities.contains(&crate::Capability::GameRead);
        let reload = m.capabilities.contains(&if server {
            crate::Capability::World
        } else {
            crate::Capability::GameRead
        });
        macro_rules! callback {
            ($enabled:expr, $interface:literal, $name:literal) => {
                if $enabled {
                    instance
                        .get_export_index(
                            &mut *store,
                            None,
                            concat!("horizon:mods/", $interface, "@0.1.0"),
                        )
                        .and_then(|interface| {
                            instance.get_export_index(&mut *store, Some(&interface), $name)
                        })
                        .and_then(|index| instance.get_typed_func(&mut *store, index).ok())
                } else {
                    None
                }
            };
        }
        Self {
            start_tick: callback!(client, "client-events", "start-tick"),
            end_tick: callback!(client, "client-events", "end-tick"),
            shutdown: callback!(client, "client-events", "shutdown"),
            connect: callback!(client, "client-events", "connect"),
            disconnect: callback!(client, "client-events", "disconnect"),
            world_unload: callback!(client, "client-events", "world-unload"),
            reloaded: if server {
                callback!(reload, "server-reload-events", "reloaded")
            } else {
                callback!(reload, "reload-events", "reloaded")
            },
        }
    }
}

impl Mods {
    fn observation<
        P: wasmtime::component::ComponentNamedList + wasmtime::component::Lower + Clone,
    >(
        &mut self,
        callback: impl Fn(&Callbacks) -> Option<TypedFunc<P, ()>>,
        params: P,
    ) {
        for i in 0..self.entries.len() {
            if let Some(func) = self.entries[i]
                .run
                .as_ref()
                .and_then(|r| callback(&r.lifecycle))
            {
                self.call(i, FUEL_EVENT, |run| {
                    func.call(&mut run.store, params.clone())
                });
            }
        }
    }

    /// Before the client tick; no server mods are called.
    pub fn client_start_tick(&mut self, tick: u64) {
        // `tick` stands still on the title screen and while paused; API 108's
        // callbacks run there too, so each client step is their new allowance.
        self.reset_screen_input_budgets();
        self.observation(|c| c.start_tick, (tick,));
    }
    /// After a successful client tick, including the ordinary mod tick.
    pub fn client_end_tick(&mut self, tick: u64) {
        self.observation(|c| c.end_tick, (tick,));
    }
    /// The player's world is ready; dimension changes do not reconnect.
    pub fn client_connected(&mut self, world_id: String) {
        if self.connected_world.as_ref() != Some(&world_id) {
            self.client_disconnected();
            self.connected_world = Some(world_id.clone());
            self.observation(|c| c.connect, (world_id,));
        }
        self.client_world_loaded = true;
    }
    /// Before dropping a client level. Repeated calls without another level are silent.
    pub fn client_world_unload(&mut self) {
        if std::mem::take(&mut self.client_world_loaded)
            && let Some(id) = self.connected_world.clone()
        {
            self.observation(|c| c.world_unload, (id,));
        }
    }
    /// Once per established connection, after unloading its current world.
    pub fn client_disconnected(&mut self) {
        self.client_world_unload();
        if let Some(id) = self.connected_world.take() {
            self.observation(|c| c.disconnect, (id,));
        }
    }
    /// Orderly shutdown is idempotent, including when no world was opened.
    pub fn client_shutdown(&mut self) {
        if !std::mem::replace(&mut self.client_stopped, true) {
            self.client_disconnected();
            self.observation(|c| c.shutdown, ());
        }
    }
    /// API 69: a level save pass started. A trap stops only this mod and its
    /// output for the call is discarded, as for an over-budget call.
    pub fn server_save_begin(&mut self) {
        for i in 0..self.entries.len() {
            let f = match self.entries[i].run.as_ref() {
                Some(r) if r.store.data().lifecycle.3 => match &r.hooks {
                    Hooks::Server(m, _) => m.save_begin,
                    _ => None,
                },
                _ => None,
            };
            if let Some(f) = f {
                let (outputs, shared) = (self.out.len(), self.shared_events.len());
                if self
                    .call(i, FUEL_EVENT, |r| {
                        f.call(&mut r.store, ())?;
                        Ok(())
                    })
                    .is_none()
                {
                    self.out.truncate(outputs);
                    self.shared_events.truncate(shared);
                }
            }
        }
    }
    /// Call only after a resource/datapack reload was successfully applied.
    pub fn resources_reloaded(&mut self) {
        let Some(version) = self.reload_version.checked_add(1) else {
            return;
        };
        self.reload_version = version;
        self.observation(|c| c.reloaded, (version,));
        self.pipeline_client_reload_listener(version, "client-resources");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance(wit: &str) -> (Store<State>, Instance) {
        let mut resolve = wit_parser::Resolve::default();
        let package = resolve.push_str("horizon.wit", wit).unwrap();
        let world = resolve
            .select_world(&[package], Some("lifecycle-host"))
            .unwrap();
        let mut module =
            wit_component::dummy_module(&resolve, world, wit_parser::ManglingAndAbi::Standard32);
        wit_component::embed_component_metadata(
            &mut module,
            &resolve,
            world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        let wasm = wit_component::ComponentEncoder::default()
            .module(&module)
            .unwrap()
            .encode()
            .unwrap();
        let cache = engine::Cache::new(LimitMode::Fuel);
        let compiled = cache.compile_env(&wasm).unwrap();
        let mut store = Store::new(compiled.engine, super::super::entity_tests::state());
        LimitMode::Fuel.start(&mut store, FUEL_INIT).unwrap();
        let instance = compiled
            .linker
            .instantiate(&mut store, &compiled.component)
            .unwrap();
        (store, instance)
    }

    #[test]
    fn api59_wrong_signatures_and_missing_capabilities_are_silent() {
        let wit = include_str!("../../../horizon-mod-sdk/wit/horizon.wit");
        let manifest = Manifest::parse(
            "id='test'\nname='Test'\nversion='1.0.0'\napi='0.1'\ncapabilities=['game-read']\n",
        )
        .unwrap();
        let (mut store, instance) = instance(wit);
        let callbacks = Callbacks::new(&mut store, &instance, &manifest, false);
        assert!(
            callbacks.start_tick.is_some()
                && callbacks.end_tick.is_some()
                && callbacks.shutdown.is_some()
        );
        assert!(
            callbacks.connect.is_some()
                && callbacks.disconnect.is_some()
                && callbacks.world_unload.is_some()
                && callbacks.reloaded.is_some()
        );
        let mut denied = manifest.clone();
        denied.capabilities.clear();
        for server in [false, true] {
            let c = Callbacks::new(&mut store, &instance, &denied, server);
            assert!(c.start_tick.is_none() && c.end_tick.is_none() && c.shutdown.is_none());
            assert!(
                c.connect.is_none()
                    && c.disconnect.is_none()
                    && c.world_unload.is_none()
                    && c.reloaded.is_none()
            );
        }
        denied.capabilities.push(crate::Capability::World);
        let c = Callbacks::new(&mut store, &instance, &denied, true);
        assert!(c.reloaded.is_some() && c.start_tick.is_none() && c.connect.is_none());
        let malformed = wit
            .replace("tick: u64);", "tick: s64);")
            .replace("shutdown: func();", "shutdown: func(unexpected: u64);")
            .replace("world-id: string);", "world-id: list<u8>);")
            .replace("version: u64);", "version: s64);");
        let (mut store, instance) = self::instance(&malformed);
        for (m, server) in [(&manifest, false), (&denied, true)] {
            let c = Callbacks::new(&mut store, &instance, m, server);
            assert!(c.start_tick.is_none() && c.end_tick.is_none() && c.shutdown.is_none());
            assert!(
                c.connect.is_none()
                    && c.disconnect.is_none()
                    && c.world_unload.is_none()
                    && c.reloaded.is_none()
            );
        }
    }
}
