//! API 90. Only server components granted server-player-items bind this world.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "server-player-items-host",
});
use exports::horizon::mods::server_player_items::Guest;

impl Mods {
    pub fn wants_player_items(&self) -> bool {
        self.entries.iter().any(|entry| {
            matches!(
                entry.run.as_ref().map(|r| &r.hooks),
                Some(Hooks::Server(m, _)) if m.player_items.is_some()
            )
        })
    }

    // false, None and () all continue to the next listener.
    fn player_items<T: Default + PartialEq>(
        &mut self,
        event: impl Fn(&Guest, &mut Store<State>) -> wasmtime::Result<T>,
    ) -> T {
        for i in 0..self.entries.len() {
            if !matches!(self.entries[i].run.as_ref().map(|r| &r.hooks),
                Some(Hooks::Server(m, _)) if m.player_items.is_some())
            {
                continue;
            }
            let tick = self.snapshot.tick;
            if let Some(answer) = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &mut run.hooks else {
                    unreachable!()
                };
                if !channel_host::allowance(&mut m.player_items_budget, tick, 256) {
                    return Err(wasmtime::Error::msg("server-player-items budget exceeded"));
                }
                let hooks = m.player_items.as_ref().unwrap();
                event(hooks.horizon_mods_server_player_items(), &mut run.store)
            }) && answer != T::default()
            {
                return answer;
            }
        }
        T::default()
    }

    pub fn anvil_update(
        &mut self,
        player: &str,
        pos: [i32; 3],
        item: &str,
        cost: i32,
    ) -> Option<i32> {
        self.player_items(|g, s| {
            Ok(g.call_anvil_update(s, player, pos.into(), item, cost)?
                .filter(|cost| (0..=39).contains(cost)))
        })
    }

    pub fn anvil_craft(&mut self, player: &str, pos: [i32; 3], item: &str) -> bool {
        self.player_items(|g, s| g.call_anvil_craft(s, player, pos.into(), item))
    }

    pub fn grindstone(&mut self, player: &str, pos: [i32; 3], item: &str) -> bool {
        self.player_items(|g, s| g.call_grindstone(s, player, pos.into(), item))
    }

    pub fn enchant_item(&mut self, player: &str, pos: [i32; 3], item: &str, levels: i32) {
        self.player_items(|g, s| g.call_enchant_item(s, player, pos.into(), item, levels))
    }

    pub fn villager_trade(
        &mut self,
        player: &str,
        merchant: u32,
        kind: &str,
        item: &str,
        count: u32,
    ) {
        self.player_items(|g, s| g.call_villager_trade(s, player, merchant, kind, item, count))
    }

    pub fn item_fished(&mut self, player: &str, item: &str, count: u32) -> bool {
        self.player_items(|g, s| g.call_item_fished(s, player, item, count))
    }

    pub fn set_spawn(&mut self, player: &str, dimension: &str, pos: [i32; 3], cause: &str) -> bool {
        self.player_items(|g, s| g.call_set_spawn(s, player, dimension, pos.into(), cause))
    }

    pub fn wake_up(&mut self, player: &str, pos: [i32; 3]) {
        self.player_items(|g, s| g.call_wake_up(s, player, pos.into()))
    }

    pub fn can_sleep(&mut self, player: &str, pos: [i32; 3]) -> bool {
        self.player_items(|g, s| g.call_can_sleep(s, player, pos.into()))
    }

    pub fn hotbar_slot_switch(&mut self, player: &str, previous: i32, requested: i32) -> bool {
        self.player_items(|g, s| g.call_hotbar_slot_switch(s, player, previous, requested))
    }

    pub fn item_stacked_on_other(
        &mut self,
        player: &str,
        carried: &str,
        target: &str,
        secondary: bool,
    ) -> bool {
        self.player_items(|g, s| {
            g.call_item_stacked_on_other(s, player, carried, target, secondary)
        })
    }
}
