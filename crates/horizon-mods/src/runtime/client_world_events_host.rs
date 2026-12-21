//! Optional API 102 exports. Only commit a decision after Mods::call succeeds.
use super::*;
use std::collections::HashSet;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "client-world-events-host",
});

#[derive(Default)]
pub(super) struct SeenChunks {
    dimension: String,
    chunks: HashSet<(i32, i32)>,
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
            self.seen_chunks = SeenChunks::default();
            return Default::default();
        }
        let seen = &mut self.seen_chunks;
        let mut unloaded = Vec::new();
        if seen.dimension != dimension {
            unloaded.extend(seen.chunks.drain());
            dimension.clone_into(&mut seen.dimension);
        }
        let mut count = 0;
        let loaded: Vec<_> = resident
            .clone()
            .inspect(|_| count += 1)
            .filter(|c| seen.chunks.insert(*c))
            .collect();
        if seen.chunks.len() > count {
            let now: HashSet<_> = resident.collect();
            seen.chunks.retain(|c| {
                let keep = now.contains(c);
                if !keep {
                    unloaded.push(*c);
                }
                keep
            });
        }
        (loaded, unloaded)
    }

    /// Unloads before loads, one call each.
    pub fn client_chunks(&mut self, loaded: &[(i32, i32)], unloaded: &[(i32, i32)]) {
        if !unloaded.is_empty() {
            dispatch!(self, call_chunk_unload(unloaded) => () => {});
        }
        if !loaded.is_empty() {
            dispatch!(self, call_chunk_load(loaded) => () => {});
        }
    }
}
