//! API 97. Only server components granted server-player-misc bind this world.
//!
//! Veto callbacks return `true` to refuse; the first veto wins in load order.
//! Modifiers (item attribute amounts, fall distances, experience amounts and
//! enchantment levels) compose in load order and a failing mod's answer is
//! ignored. A trap or fuel overrun stops only that mod and discards its queued
//! outputs.
//!
//! A mod hears 256 calls of each callback per player per tick and keeps running
//! past that. A client can flood clicks, respawn points and equipment changes,
//! so what is past the budget gains it nothing: those vetoes refuse, and
//! experience, attribute bonuses and enchantment levels are withheld. The
//! remaining callbacks are skipped.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "server-player-misc-host",
});
use exports::horizon::mods::server_player_misc::Guest;

impl Mods {
    pub fn wants_player_misc(&self) -> bool {
        self.entries.iter().any(|entry| {
            matches!(
                entry.run.as_ref().map(|r| &r.hooks),
                Some(Hooks::Server(m, _)) if m.player_misc.is_some()
            )
        })
    }

    // Returns the first non-default answer in load order; `overrun` is the
    // answer of a listener past its budget.
    fn player_misc<T: Default + PartialEq>(
        &mut self,
        callback: &'static str,
        player: &str,
        overrun: T,
        event: impl Fn(&Guest, &mut Store<State>) -> wasmtime::Result<T>,
    ) -> T {
        for i in 0..self.entries.len() {
            let Some(Hooks::Server(m, _)) = self.entries[i].run.as_mut().map(|r| &mut r.hooks)
            else {
                continue;
            };
            if m.player_misc.is_none() {
                continue;
            }
            let tick = self.snapshot.tick;
            let budget = &mut m.player_misc_budget;
            if !channel_host::player_allowance(budget, callback, player, tick, 256) {
                if overrun != T::default() {
                    return overrun;
                }
                continue;
            }
            if let Some(answer) = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    unreachable!()
                };
                let hooks = m.player_misc.as_ref().unwrap();
                event(hooks.horizon_mods_server_player_misc(), &mut run.store)
            }) && answer != T::default()
            {
                return answer;
            }
        }
        T::default()
    }

    // Feeds each listener the value accepted so far; a listener's answer
    // replaces it only when `valid` accepts it. `overrun` answers for a
    // listener past its budget.
    fn player_misc_modify<T: Copy>(
        &mut self,
        callback: &'static str,
        player: &str,
        start: T,
        overrun: impl Fn(T) -> T,
        valid: impl Fn(T) -> bool,
        event: impl Fn(&Guest, &mut Store<State>, T) -> wasmtime::Result<T>,
    ) -> T {
        let mut value = start;
        for i in 0..self.entries.len() {
            let Some(Hooks::Server(m, _)) = self.entries[i].run.as_mut().map(|r| &mut r.hooks)
            else {
                continue;
            };
            if m.player_misc.is_none() {
                continue;
            }
            let tick = self.snapshot.tick;
            let budget = &mut m.player_misc_budget;
            if !channel_host::player_allowance(budget, callback, player, tick, 256) {
                value = overrun(value);
                continue;
            }
            if let Some(answer) = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    unreachable!()
                };
                let hooks = m.player_misc.as_ref().unwrap();
                event(
                    hooks.horizon_mods_server_player_misc(),
                    &mut run.store,
                    value,
                )
            }) && valid(answer)
            {
                value = answer;
            }
        }
        value
    }

    /// Forget per-tick player-misc budgets (called when leaving a world).
    pub fn clear_player_misc(&mut self) {
        for entry in &mut self.entries {
            if let Some(Hooks::Server(m, _)) = entry.run.as_mut().map(|r| &mut r.hooks) {
                m.player_misc_budget = Default::default();
            }
        }
    }

    pub fn permissions_changed(&mut self, player: &str, before: u8, after: u8) -> bool {
        self.player_misc("permissions-changed", player, true, |g, s| {
            g.call_permissions_changed(s, player, before, after)
        })
    }

    pub fn phantom_spawn(&mut self, player: &str, pos: [i32; 3], difficulty: u8) -> bool {
        self.player_misc("phantom-spawn", player, false, |g, s| {
            g.call_phantom_spawn(s, player, pos.into(), difficulty)
        })
    }

    pub fn item_attribute_modifier(&mut self, player: &str, attribute: &str, amount: f64) -> f64 {
        self.player_misc_modify(
            "item-attribute-modifier",
            player,
            amount,
            |a| a.min(0.0),
            f64::is_finite,
            |g, s, value| g.call_item_attribute_modifier(s, player, attribute, value),
        )
    }

    pub fn destroy_item(&mut self, player: &str, item: &str, slot: &str) -> bool {
        self.player_misc("destroy-item", player, false, |g, s| {
            g.call_destroy_item(s, player, item, slot)
        })
    }

    pub fn flyable_fall(&mut self, player: &str, distance: f64) -> f64 {
        self.player_misc_modify(
            "flyable-fall",
            player,
            distance,
            |d| d,
            |d| d.is_finite() && d >= 0.0,
            |g, s, d| g.call_flyable_fall(s, player, d),
        )
    }

    /// Keep the vanilla reduction unless a listener changed the incoming distance.
    pub fn reduced_fall(&mut self, player: &str, distance: f64, vanilla: f64) -> f64 {
        let edited = self.flyable_fall(player, distance);
        if edited == distance { vanilla } else { edited }
    }

    pub fn xp_change(&mut self, player: &str, amount: i32, reason: &str) -> i32 {
        self.player_misc_modify(
            "xp-change",
            player,
            amount,
            |a| a.min(0),
            |_| true,
            |g, s, a| g.call_xp_change(s, player, a, reason),
        )
    }

    pub fn client_information_updated(
        &mut self,
        player: &str,
        locale: &str,
        view_distance: i32,
        main_hand: &str,
    ) {
        self.player_misc(
            "client-information-updated",
            player,
            Default::default(),
            |g, s| {
                g.call_client_information_updated(s, player, locale, view_distance, main_hand)
                    .map(|_| ())
            },
        );
    }

    pub fn negotiation(&mut self, player: &str, schema_version: u32) {
        self.player_misc("negotiation", player, Default::default(), |g, s| {
            g.call_negotiation(s, player, schema_version)
        });
    }

    pub fn custom_click_action(&mut self, player: &str, action: &str, item: &str) -> bool {
        self.player_misc("custom-click-action", player, true, |g, s| {
            g.call_custom_click_action(s, player, action, item)
        })
    }

    pub fn respawn_position(
        &mut self,
        player: &str,
        dimension: &str,
        pos: [i32; 3],
        cause: &str,
    ) -> bool {
        self.player_misc("respawn-position", player, true, |g, s| {
            g.call_respawn_position(s, player, dimension, pos.into(), cause)
        })
    }

    pub fn brewed_potion(&mut self, player: &str, pos: [i32; 3], item: &str) {
        self.player_misc("brewed-potion", player, Default::default(), |g, s| {
            g.call_brewed_potion(s, player, pos.into(), item)
        });
    }

    pub fn enchanted_loot(
        &mut self,
        player: &str,
        item: &str,
        count: u32,
        enchanted: &str,
    ) -> bool {
        // This export returns keep, so only a successful false is a veto.
        !self.player_misc("enchanted-loot", player, false, |g, s| {
            g.call_enchanted_loot(s, player, item, count, enchanted)
                .map(|keep| !keep)
        })
    }

    pub fn enchantment_level(
        &mut self,
        player: &str,
        item: &str,
        enchantment: &str,
        level: u32,
    ) -> u32 {
        self.player_misc_modify(
            "enchantment-level",
            player,
            level,
            |_| 0,
            |l| l <= 255,
            |g, s, l| g.call_enchantment_level(s, player, item, enchantment, l),
        )
    }
}
