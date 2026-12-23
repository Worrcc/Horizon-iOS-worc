//! Optional API 102 exports. Only commit a decision after Mods::call succeeds.
use super::*;
use std::collections::HashSet;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "client-world-events-host",
});

/// The resident columns, and what each subscriber has been told about them.
#[derive(Default)]
pub(super) struct ChunkFeeds {
    dimension: String,
    resident: HashSet<(i32, i32)>,
    /// A subscriber joined: the next diff reports every resident column.
    backlog: bool,
    /// One per mod entry, by index (entries are never reordered).
    seen: Vec<HashSet<(i32, i32)>>,
}

impl ChunkFeeds {
    /// Entry `index` now subscribes and has seen no column.
    pub(super) fn subscribe(&mut self, index: usize) {
        if self.seen.len() <= index {
            self.seen.resize_with(index + 1, HashSet::new);
        }
        self.seen[index].clear();
        self.backlog = true;
    }
}

macro_rules! dispatch {
    ($mods:ident, $method:ident($($arg:expr),*) => $result:pat => $body:block) => {
        for i in 0..$mods.entries.len() {
            if !$mods.entries[i].run.as_ref().is_some_and(|r| r.client_world_events.is_some()) {
                continue;
            }
            if let Some($result) = $mods.call(i, FUEL_FRAME, |run| {
                run.client_world_events.as_ref().unwrap().horizon_mods_client_world_events()
                    .$method(&mut run.store, $($arg),*)
            }) $body
        }
    };
}

impl Mods {
    pub fn wants_client_world_events(&self) -> bool {
        self.entries.iter().any(|e| {
            e.run
                .as_ref()
                .is_some_and(|r| r.client_world_events.is_some())
        })
    }

    /// The slot the wheel selects after every subscriber had its say.
    pub fn hotbar_scroll(&mut self, current: u32, mut next: u32) -> u32 {
        dispatch!(self, call_hotbar_scroll(current, next) => slot => {
            if slot <= 8 {
                next = slot;
                if slot == current {
                    break;
                }
            }
        });
        next
    }

    pub fn window_resize(&mut self, width: u32, height: u32) {
        dispatch!(self, call_window_resize(width, height) => () => {});
    }

    /// The columns (loaded, unloaded) since the last call, given all that are
    /// resident now. Another dimension unloads everything first.
    // shortcut: one pass over the resident columns per frame; hook the chunk
    // inserts and removals instead if it shows in a profile.
    pub fn client_chunk_changes(
        &mut self,
        dimension: &str,
        resident: impl Iterator<Item = (i32, i32)> + Clone,
    ) -> (Vec<(i32, i32)>, Vec<(i32, i32)>) {
        if !self.wants_client_world_events() {
            self.chunk_feeds = ChunkFeeds::default();
            return Default::default();
        }
        let feeds = &mut self.chunk_feeds;
        let mut unloaded = Vec::new();
        if feeds.dimension != dimension {
            unloaded.extend(feeds.resident.drain());
            dimension.clone_into(&mut feeds.dimension);
        }
        let mut count = 0;
        let loaded: Vec<_> = resident
            .clone()
            .inspect(|_| count += 1)
            .filter(|c| feeds.resident.insert(*c) || feeds.backlog)
            .collect();
        feeds.backlog = false;
        if feeds.resident.len() > count {
            let now: HashSet<_> = resident.collect();
            feeds.resident.retain(|c| {
                let keep = now.contains(c);
                if !keep {
                    unloaded.push(*c);
                }
                keep
            });
        }
        (loaded, unloaded)
    }

    /// Unloads before loads, one call each. A subscriber is told of a load
    /// once, so a late one gets the backlog without replaying the others.
    pub fn client_chunks(&mut self, loaded: &[(i32, i32)], unloaded: &[(i32, i32)]) {
        for i in 0..self.entries.len() {
            let Some(seen) = self.chunk_feeds.seen.get_mut(i) else {
                continue;
            };
            let gone: Vec<_> = unloaded.iter().copied().filter(|c| seen.remove(c)).collect();
            let new: Vec<_> = loaded.iter().copied().filter(|c| seen.insert(*c)).collect();
            if !gone.is_empty() {
                self.chunk_call(i, |events, store| events.call_chunk_unload(store, &gone));
            }
            if !new.is_empty() {
                self.chunk_call(i, |events, store| events.call_chunk_load(store, &new));
            }
        }
    }

    fn chunk_call(
        &mut self,
        i: usize,
        call: impl FnOnce(
            &exports::horizon::mods::client_world_events::Guest,
            &mut Store<State>,
        ) -> wasmtime::Result<()>,
    ) {
        if self.entries[i]
            .run
            .as_ref()
            .is_some_and(|r| r.client_world_events.is_some())
        {
            let _ = self.call(i, FUEL_FRAME, |run| {
                call(
                    run.client_world_events
                        .as_ref()
                        .unwrap()
                        .horizon_mods_client_world_events(),
                    &mut run.store,
                )
            });
        }
    }
}
