//! API 81: schema-version negotiation, bounded raw payloads and server action
//! cancellation, additive to the API 67 messaging transport.
use super::*;
mod bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "messaging-ext-host" });
}
use bindings::horizon::mods::messaging_ext;

/// Mod id -> announced `(peer, schema version)` pairs; a client's server peer
/// uses the empty string and a server's players use their UUIDs.
pub type MessagingVersions = HashMap<String, Vec<(String, u32)>>;

pub(super) fn raw_callback(
    store: &mut Store<State>,
    instance: &Instance,
) -> Option<TypedFunc<(u64, String, Vec<u8>), ()>> {
    let interface = instance.get_export_index(
        &mut *store,
        None,
        "horizon:mods/messaging-ext-events@0.1.0",
    )?;
    let function = instance.get_export_index(&mut *store, Some(&interface), "raw")?;
    instance.get_typed_func(store, function).ok()
}

pub(super) fn action_callback(
    store: &mut Store<State>,
    instance: &Instance,
) -> Option<TypedFunc<(u64, String, String), (bool,)>> {
    let interface = instance.get_export_index(
        &mut *store,
        None,
        "horizon:mods/messaging-ext-events@0.1.0",
    )?;
    let function = instance.get_export_index(&mut *store, Some(&interface), "action")?;
    instance.get_typed_func(store, function).ok()
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    messaging_ext::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

/// The peer's explicitly announced version for this mod id, if any.
pub(super) fn peer_schema_version(snapshot: &Snapshot, id: &str, peer: &str) -> Option<u32> {
    snapshot
        .messaging_versions
        .get(id)
        .and_then(|peers| peers.iter().find(|(p, _)| p == peer).map(|(_, v)| *v))
}

/// A peer that predates API 81 announced no version; the default schema is 1.
pub(super) fn effective_peer_version(snapshot: &Snapshot, id: &str, peer: &str) -> u32 {
    peer_schema_version(snapshot, id, peer).unwrap_or(1)
}

impl State {
    pub(super) fn require_schema_version(&self, peer: &str) -> Result<(), String> {
        let peer_version = effective_peer_version(&self.snapshot, &self.id, peer);
        if peer_version != self.messaging_schema_version {
            return Err(format!(
                "schema version mismatch: local {}, peer {peer_version} for {peer}; negotiate matching schema versions",
                self.messaging_schema_version
            ));
        }
        Ok(())
    }
    pub(super) fn channel_send_raw(
        &mut self,
        player: Option<String>,
        name: String,
        data: Vec<u8>,
    ) -> Result<(), String> {
        if !channel_host::name_ok(&name) {
            return Err("channel name must be [a-z0-9_./-]{1,64}".into());
        }
        if data.len() > channel_host::CHANNEL_DATA {
            return Err("raw payload exceeds 65536 bytes".into());
        }
        self.channel_send(player, name, data)
    }
}

impl messaging_ext::Host for State {
    fn set_schema_version(&mut self, version: u32) -> Result<(), String> {
        if !(1..=65535).contains(&version) {
            return Err("schema version must be between 1 and 65535".into());
        }
        self.messaging_schema_version = version;
        Ok(())
    }

    fn server_schema_version(&mut self) -> Option<u32> {
        if self.server {
            return None;
        }
        peer_schema_version(&self.snapshot, &self.id, "")
    }

    fn player_schema_version(&mut self, player: String) -> Option<u32> {
        if !self.server {
            return None;
        }
        let id = self
            .snapshot
            .players
            .iter()
            .find(|p| p.id == player || p.name == player)?
            .id
            .clone();
        peer_schema_version(&self.snapshot, &self.id, &id)
    }

    fn send_raw(&mut self, name: String, data: Vec<u8>) -> Result<(), String> {
        if self.server {
            for player in self
                .snapshot
                .players
                .iter()
                .map(|p| p.id.clone())
                .collect::<Vec<_>>()
            {
                self.channel_send_raw(Some(player), name.clone(), data.clone())?;
            }
            return Ok(());
        }
        self.channel_send_raw(None, name, data)
    }

    fn send_raw_to(
        &mut self,
        player: String,
        name: String,
        data: Vec<u8>,
    ) -> Result<(), String> {
        if !self.server {
            return Err("server only".into());
        }
        let player = self
            .snapshot
            .players
            .iter()
            .find(|p| p.id == player || p.name == player)
            .ok_or("unknown or offline player")?
            .id
            .clone();
        self.channel_send_raw(Some(player), name, data)
    }

    fn subscribe_raw(&mut self, names: Vec<String>) -> Result<(), String> {
        if names.len() > 16 || names.iter().any(|n| !channel_host::name_ok(n)) {
            return Err(
                "subscribe-raw accepts at most 16 channel names [a-z0-9_./-]{1,64}".into(),
            );
        }
        self.messaging_raw_subscriptions = names.into_iter().collect();
        Ok(())
    }
}

impl Mods {
    /// Running channel-transport mods with the schema version each announces.
    pub fn channel_versions(&self) -> Vec<(String, u32)> {
        self.entries
            .iter()
            .filter_map(|e| {
                let run = e.run.as_ref()?;
                let manifest = e.manifest.as_ref()?;
                let channel = manifest
                    .capabilities
                    .contains(&crate::Capability::Channel)
                    || manifest
                        .capabilities
                        .contains(&crate::Capability::SharedMessaging);
                if !channel {
                    return None;
                }
                let version = if manifest
                    .capabilities
                    .contains(&crate::Capability::SharedMessaging)
                {
                    run.store.data().messaging_schema_version
                } else {
                    1
                };
                Some((manifest.id.clone(), version))
            })
            .collect()
    }

    /// Ask opted-in server mods whether a server action should be cancelled.
    /// A trap allows the action, stops that mod and discards its outputs; a
    /// later mod can still cancel. Past 32 actions of one player in a tick the
    /// mod is not asked and the action is cancelled, so a flood of packets
    /// neither stops the mod nor slips past it.
    pub fn server_action(&mut self, player: &str, name: &str, packet: u64) -> bool {
        if !super::messaging_host::action_name_ok(name) {
            return false;
        }
        let tick = self.snapshot.tick;
        for i in 0..self.entries.len() {
            if !self.entries[i]
                .manifest
                .as_ref()
                .is_some_and(|m| m.capabilities.contains(&crate::Capability::SharedMessaging))
            {
                continue;
            }
            let Some(r) = self.entries[i].run.as_mut() else {
                continue;
            };
            if r.hooks.server().is_none()
                || r.store.data().messaging_action_callback.is_none()
            {
                continue;
            }
            let callback = r.store.data().messaging_action_callback.unwrap();
            if !channel_host::player_allowance(
                &mut r.store.data_mut().messaging_action_budget,
                "action",
                player,
                tick,
                32,
            ) {
                return true;
            }
            if self.call(i, FUEL_EVENT, |r| {
                r.store.data_mut().active_action = Some((packet, false));
                let (returned,) = callback.call(
                    &mut r.store,
                    (packet, player.to_owned(), name.to_owned()),
                )?;
                let cancelled = r
                    .store
                    .data_mut()
                    .active_action
                    .take()
                    .is_some_and(|(_, cancelled)| cancelled);
                Ok(returned || cancelled)
            }) == Some(true)
            {
                return true;
            }
        }
        false
    }
}
