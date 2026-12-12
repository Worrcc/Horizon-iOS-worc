//! API 58: extra tooltip lines for a hovered item, from `tooltip-events.lines`
//! of each client mod that called `set-tooltip-hook`. Answers are cached per
//! item for [`TOOLTIP_TTL`] ticks, so a warm hover makes no guest call.
use super::*;

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "tooltip-host",
    });
}

/// The export's copy of `game.item-info` (see horizon.wit `tooltip-events`).
use bindings::exports::horizon::mods::tooltip_events::TooltipItem as GuestItem;

/// Ticks a cached answer is reused for (one second at 20 TPS).
const TOOLTIP_TTL: u64 = 20;
/// Cached items kept; the cache is cleared when it fills.
/// shortcut: a full clear, not LRU, when more than 64 items are hovered in a second; upgrade to LRU if a hot loop shows up.
const TOOLTIP_CACHE: usize = 64;
/// Lines kept per mod, and characters kept per line.
const MAX_LINES: usize = 8;
const MAX_LINE_CHARS: usize = 256;

#[derive(Default)]
pub(super) struct TooltipCallbacks {
    lines: Option<TypedFunc<(GuestItem,), (Vec<String>,)>>,
}

impl TooltipCallbacks {
    pub fn new(store: &mut Store<State>, instance: &Instance) -> Self {
        let lines = instance
            .get_export_index(&mut *store, None, "horizon:mods/tooltip-events@0.1.0")
            .and_then(|interface| {
                instance.get_export_index(&mut *store, Some(&interface), "lines")
            })
            .and_then(|index| instance.get_typed_func(&mut *store, index).ok());
        Self { lines }
    }
}

/// The item's identity for the cache: every field the mods can see.
pub(super) type TooltipKey = (String, u32, String, Vec<String>, String);

impl Mods {
    /// Some running client mod exported `lines` and opted in.
    pub fn wants_tooltips(&self) -> bool {
        self.entries.iter().any(|entry| {
            entry.run.as_ref().is_some_and(|run| {
                run.tooltip.lines.is_some() && run.store.data().tooltip_hook
            })
        })
    }

    /// Extra lines under the vanilla tooltip, in mod load order. A trapped
    /// mod adds nothing, as other event hooks do.
    pub fn tooltip_lines(&mut self, item: &ItemInfo) -> Vec<String> {
        let key: TooltipKey = (
            item.item.clone(),
            item.count,
            item.display_name.clone(),
            item.lore.clone(),
            item.components.clone(),
        );
        if let Some((_, lines)) = self
            .tooltip_cache
            .get(&key)
            .filter(|c| self.tooltip_now.saturating_sub(c.0) < TOOLTIP_TTL)
        {
            return lines.clone();
        }
        let mut out = Vec::new();
        for i in 0..self.entries.len() {
            let Some(lines) = self.entries[i].run.as_ref().and_then(|run| {
                if run.store.data().tooltip_hook {
                    run.tooltip.lines
                } else {
                    None
                }
            }) else {
                continue;
            };
            let guest = GuestItem {
                item: item.item.clone(),
                count: item.count,
                display_name: item.display_name.clone(),
                lore: item.lore.clone(),
                components: item.components.clone(),
            };
            let answer = self.call(i, FUEL_EVENT, |run| lines.call(&mut run.store, (guest,)));
            if let Some((lines,)) = answer {
                out.extend(
                    lines
                        .into_iter()
                        .take(MAX_LINES)
                        .map(|line| line.chars().take(MAX_LINE_CHARS).collect::<String>()),
                );
            }
        }
        if self.tooltip_cache.len() >= TOOLTIP_CACHE {
            self.tooltip_cache.clear();
        }
        self.tooltip_cache
            .insert(key, (self.tooltip_now, out.clone()));
        out
    }
}
