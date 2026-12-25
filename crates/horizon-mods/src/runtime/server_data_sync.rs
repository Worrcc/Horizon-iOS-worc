//! API 109: server data and network events.
//!
//! Observations (`datapack-sync` and `tags-updated`) and modifications
//! (`register-data-map-types` and `chat-decoration`) keep separate per-player
//! call budgets of 256 calls a tick. A noisy event stream cannot silence
//! modifications and a flooding client cannot silence observations; past a
//! budget that mod's call is skipped (observations) or its replacement or
//! registration is refused (modifications) and the mod keeps running. A trap
//! discards the failing call's outputs and stops only that mod.
use super::*;

/// Calls per player per tick for observations (datapack sync and tags updated).
pub const DATA_SYNC_OBSERVE_CALLS_PER_PLAYER_TICK: usize = 256;
/// Calls per player per tick for modifications (data map registration and chat decoration).
pub const DATA_SYNC_MODIFY_CALLS_PER_PLAYER_TICK: usize = 256;
/// Longest chat replacement, in characters.
const MAX_CHAT_REPLACE: usize = 1024;
/// Most data map types one successful call may add.
const MAX_DATA_MAP_TYPES_PER_CALL: usize = 64;
/// Most data map types all mods together may add in one event.
const MAX_DATA_MAP_TYPES_TOTAL: usize = 256;

fn valid_data_map_type(ty: &DataMapType) -> bool {
    if !matches!(
        ty.registry.as_str(),
        "minecraft:item"
            | "minecraft:block"
            | "minecraft:entity_type"
            | "minecraft:worldgen/biome"
            | "minecraft:damage_type"
    ) {
        return false;
    }
    let valid = |s: &str| {
        !s.is_empty()
            && s.len() <= 128
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-./".contains(c))
    };
    ty.id
        .split_once(':')
        .is_some_and(|(ns, path)| ns != "minecraft" && valid(ns) && valid(path))
}

fn valid_chat_replacement(text: &str) -> bool {
    text.chars().count() <= MAX_CHAT_REPLACE && text.chars().all(|c| c >= ' ' && c != '\u{7f}')
}

impl server_data_sync_bindings::horizon::mods::server_data_sync::Host for State {
    fn subscribe(&mut self, enabled: bool) {
        if let Some(active) = &mut self.data_sync_enabled {
            *active = enabled;
        }
    }
}

/// API 120: `server-data-maps` calls per mod and tick.
pub const DATA_MAP_CALLS: usize = 4096;
/// A page of entries ends once its values pass this many bytes.
const DATA_MAP_PAGE_BYTES: usize = 1 << 20;

/// `minecraft:` for an id written without a namespace.
fn map_id(id: String) -> Result<String, String> {
    let id = if id.contains(':') {
        id
    } else {
        format!("minecraft:{id}")
    };
    resource_id(&id)
        .then_some(id)
        .ok_or_else(|| "invalid id".into())
}

impl State {
    /// The loaded values and the key of one map, spending one call.
    fn data_map(
        &mut self,
        registry: String,
        map: String,
    ) -> Result<(Arc<DataMapValues>, (String, String)), String> {
        // None: the mod does not have the capability.
        if self.data_sync_enabled.is_none() {
            return Err("server-data-maps needs capability server-data-sync".into());
        }
        if !channel_host::allowance(&mut self.data_map_calls, self.snapshot.tick, DATA_MAP_CALLS) {
            return Err("at most 4096 data map calls per mod per tick".into());
        }
        let maps = self
            .registries
            .lock()
            .map_err(|_| "data maps unavailable")?
            .as_ref()
            .map(|data| data.data_maps.clone())
            .unwrap_or_default();
        Ok((maps, (map_id(registry)?, map_id(map)?)))
    }
}

impl server_data_sync_bindings::horizon::mods::server_data_maps::Host for State {
    fn get(
        &mut self,
        registry: String,
        map: String,
        entry: String,
    ) -> Result<Option<String>, String> {
        let (maps, key) = self.data_map(registry, map)?;
        let entry = map_id(entry)?;
        Ok(maps.get(&key).and_then(|map| map.get(&entry)).cloned())
    }
    fn entries(
        &mut self,
        registry: String,
        map: String,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<(String, String)>, String> {
        let (maps, key) = self.data_map(registry, map)?;
        advancements_host::page_limit(limit)?;
        let mut bytes = 0;
        Ok(maps
            .get(&key)
            .into_iter()
            .flatten()
            .skip(offset as usize)
            .take(limit as usize)
            .take_while(|(_, value)| {
                let more = bytes <= DATA_MAP_PAGE_BYTES;
                bytes += value.len();
                more
            })
            .map(|(id, value)| (id.clone(), value.clone()))
            .collect())
    }
}

impl Mods {
    pub fn wants_data_sync(&self) -> bool {
        self.entries.iter().any(|entry| {
            let Some(run) = entry.run.as_ref() else {
                return false;
            };
            run.store.data().data_sync_enabled == Some(true)
                && matches!(
                    &run.hooks,
                    Hooks::Server(callbacks, _) if callbacks.data_sync.is_some()
                )
        })
    }

    /// Mods hear events in load order; chat replacements and data map
    /// registrations chain. A trap or invalid answer changes nothing for that
    /// mod. `player` is the player the event belongs to, empty for
    /// server-wide events. Observations have their own per-player budget;
    /// overrun skips them. Modifications have a separate per-player budget;
    /// overrun refuses that mod's change, never stopping it.
    pub fn data_sync_event(
        &mut self,
        tick: u64,
        player: &str,
        mut event: DataSyncEvent,
    ) -> DataSyncDecision {
        let modify = matches!(
            &event,
            DataSyncEvent::RegisterDataMapTypes | DataSyncEvent::ChatDecoration(_)
        );
        // The console's `say` has its own allowance: registration also has no
        // player, and a console flood must not refuse it.
        let console = player.is_empty() && matches!(&event, DataSyncEvent::ChatDecoration(_));
        let callback_name = if console {
            "data-sync-console"
        } else if modify {
            "data-sync-modify"
        } else {
            "data-sync-observe"
        };
        let mut added: Vec<DataMapType> = Vec::new();
        let mut replaced = false;
        for i in 0..self.entries.len() {
            let Some(run) = self.entries[i].run.as_mut() else {
                continue;
            };
            let Hooks::Server(callbacks, _) = &run.hooks else {
                continue;
            };
            let Some(callback) = callbacks.data_sync else {
                continue;
            };
            let state = run.store.data_mut();
            if state.data_sync_enabled != Some(true) {
                continue;
            }
            let allowed = if modify {
                channel_host::player_allowance(
                    &mut state.data_sync_modify_budget,
                    callback_name,
                    player,
                    tick,
                    DATA_SYNC_MODIFY_CALLS_PER_PLAYER_TICK,
                )
            } else {
                channel_host::player_allowance(
                    &mut state.data_sync_observe_budget,
                    callback_name,
                    player,
                    tick,
                    DATA_SYNC_OBSERVE_CALLS_PER_PLAYER_TICK,
                )
            };
            if !allowed {
                // Observation: skip. Modification: refuse this mod's change.
                continue;
            }
            self.set_event_tick(tick);
            let decision = self.call(i, FUEL_EVENT, |run| {
                let (decision,) = callback.call(&mut run.store, (event.clone(),))?;
                Ok(decision)
            });
            match (&mut event, decision) {
                (
                    DataSyncEvent::ChatDecoration((_, _, _, text)),
                    Some(DataSyncDecision::Replace(s)),
                ) if valid_chat_replacement(&s) => {
                    *text = s;
                    replaced = true;
                }
                (
                    DataSyncEvent::RegisterDataMapTypes,
                    Some(DataSyncDecision::RegisterDataMaps(list)),
                ) if list.len() <= MAX_DATA_MAP_TYPES_PER_CALL => {
                    // No mod registers under another installed mod's name.
                    let others: Vec<&str> = (self.entries.iter().enumerate())
                        .filter(|&(j, _)| j != i)
                        .filter_map(|(_, e)| e.manifest.as_ref().map(|m| m.id.as_str()))
                        .collect();
                    for ty in list {
                        if added.len() >= MAX_DATA_MAP_TYPES_TOTAL {
                            break;
                        }
                        // A repeat must not use up the shared total.
                        if valid_data_map_type(&ty)
                            && !(ty.id.split_once(':'))
                                .is_some_and(|(ns, _)| others.contains(&ns))
                            && !added
                                .iter()
                                .any(|a| a.id == ty.id && a.registry == ty.registry)
                        {
                            added.push(ty);
                        }
                    }
                }
                _ => {}
            }
        }
        match event {
            DataSyncEvent::ChatDecoration((_, _, _, text)) if replaced => {
                DataSyncDecision::Replace(text)
            }
            DataSyncEvent::RegisterDataMapTypes if !added.is_empty() => {
                DataSyncDecision::RegisterDataMaps(added)
            }
            _ => DataSyncDecision::Allow,
        }
    }

    /// Forget per-tick data-sync budgets when leaving a world.
    pub fn clear_data_sync(&mut self) {
        for entry in &mut self.entries {
            let Some(run) = entry.run.as_mut() else {
                continue;
            };
            let state = run.store.data_mut();
            state.data_sync_observe_budget = Default::default();
            state.data_sync_modify_budget = Default::default();
        }
    }

    /// API 109 clean-up through `clear_mod_edits`: unsubscribe a stopped or
    /// failed mod and drop its budgets.
    pub fn clear_data_sync_edits(&mut self, mod_id: &str) {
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
            state.data_sync_enabled = state.data_sync_enabled.map(|_| false);
            state.data_sync_observe_budget = Default::default();
            state.data_sync_modify_budget = Default::default();
        }
    }
}
