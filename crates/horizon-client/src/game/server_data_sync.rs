#![cfg_attr(not(feature = "mods"), allow(unused_variables))]
//! API 109 adapters for server data and network events: datapack sync to a
//! player, data map type registration, chat message decoration and updated
//! tags (NeoForge OnDatapackSync/RegisterDataMapTypes/TagsUpdatedEvent and
//! Fabric ServerMessageDecoratorEvent).
use super::Game;

use super::native_data_maps::NativeDataMapType;
#[cfg(feature = "mods")]
use horizon_mods::{DataMapType, DataSyncDecision, DataSyncEvent};

impl Game<'_> {
    /// API 109: data map types registered by running server mods, merged with
    /// the native mods' types each time the server's tables are built. Invalid
    /// or foreign entries are left out by the runtime.
    pub(super) fn wasm_data_map_types(&mut self, types: &mut Vec<NativeDataMapType>) {
        #[cfg(feature = "mods")]
        if self.mods.server && self.remote.is_none() && self.mods.mods.wants_data_sync() {
            let decision =
                self.mods
                    .mods
                    .data_sync_event(self.ticks, "", DataSyncEvent::RegisterDataMapTypes);
            if let DataSyncDecision::RegisterDataMaps(list) = decision {
                for ty in list {
                    if !types
                        .iter()
                        .any(|t| t.id == ty.id && t.registry == ty.registry)
                    {
                        types.push(NativeDataMapType {
                            id: ty.id,
                            registry: ty.registry,
                        });
                    }
                }
            }
        }
    }

    /// API 109: the server's data (tags and recipes) was sent to a joining
    /// player, or to each placed player after `/reload`.
    pub(super) fn wasm_datapack_sync(&mut self, uuid: &str, name: &str) {
        #[cfg(feature = "mods")]
        if self.mods.server && self.remote.is_none() && self.mods.mods.wants_data_sync() {
            self.mods.mods.data_sync_event(
                self.ticks,
                uuid,
                DataSyncEvent::DatapackSync((uuid.to_owned(), name.to_owned())),
            );
        }
    }

    /// API 109: let server mods decorate a chat message before it is shown.
    /// Signed chat bodies stay intact; only the displayed text changes.
    pub(super) fn wasm_chat_decoration(
        &mut self,
        // None: the server console or RCON.
        sender: Option<u128>,
        name: &str,
        kind: &str,
        text: &str,
    ) -> Option<String> {
        #[cfg(feature = "mods")]
        if self.mods.server && self.remote.is_none() && self.mods.mods.wants_data_sync() {
            let uuid = sender
                .map(horizon_protocol::crypto::uuid_string)
                .unwrap_or_default();
            let event = DataSyncEvent::ChatDecoration((
                uuid.clone(),
                name.to_owned(),
                kind.to_owned(),
                text.to_owned(),
            ));
            if let DataSyncDecision::Replace(replacement) =
                self.mods.mods.data_sync_event(self.ticks, &uuid, event)
                && replacement != text
            {
                return Some(replacement);
            }
        }
        None
    }

    /// API 109: the server's data tables were built (`false` on a world's
    /// first open, `true` after `/reload`).
    pub(super) fn wasm_tags_updated(&mut self, reload: bool) {
        #[cfg(feature = "mods")]
        if self.mods.server && self.remote.is_none() && self.mods.mods.wants_data_sync() {
            self.mods
                .mods
                .data_sync_event(self.ticks, "", DataSyncEvent::TagsUpdated(reload));
        }
    }

    /// API 109: a world whose first tables were built before the server mods
    /// started (single player's prepared-world path) lets them register data
    /// map types and hear tags updated when they start.
    pub(super) fn wasm_replay_server_data_sync(&mut self) {
        #[cfg(feature = "mods")]
        if self.mods.server && self.remote.is_none() && self.mods.mods.wants_data_sync() {
            let features = self.level.enabled_features.clone();
            match self.build_world_tables(false, &features) {
                Ok((tables, health)) => {
                    self.world_tables = tables;
                    self.health_resources = health;
                    // The data maps registered just now, for `server-data-maps`.
                    self.refresh_mod_registries();
                }
                Err(e) => {
                    log::warn!("Horizon: the world's data packs are not applied: {e}");
                }
            }
            self.wasm_tags_updated(false);
        }
    }
}
