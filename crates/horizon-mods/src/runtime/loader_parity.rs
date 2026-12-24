//! API 110. Only server components granted server-loader-parity bind this
//! world. A client can send clicks and respawn requests, so each player has a
//! budget per tick; past it the mod keeps running, clicks are refused and
//! respawns keep the game's position.
use super::*;
use std::cell::LazyCell;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "server-loader-parity-host",
});

impl Mods {
    /// Whether any mod hears these: the game builds no arguments otherwise.
    pub fn wants_loader_parity(&self) -> bool {
        self.entries.iter().any(|entry| {
            matches!(
                entry.run.as_ref().map(|r| &r.hooks),
                Some(Hooks::Server(m, _)) if m.loader_parity.is_some()
            )
        })
    }

    // The listener at `i`, if it has one and `player` is within `limit` calls
    // of `callback` this tick.
    fn loader_listener(
        &mut self,
        i: usize,
        callback: &'static str,
        player: &str,
        limit: usize,
    ) -> Option<bool> {
        let tick = self.snapshot.tick;
        let Some(Hooks::Server(m, _)) = self.entries[i].run.as_mut().map(|r| &mut r.hooks) else {
            return None;
        };
        m.loader_parity.as_ref()?;
        let budget = &mut m.loader_parity_budget;
        Some(channel_host::player_allowance(
            budget, callback, player, tick, limit,
        ))
    }

    /// NeoForge CustomClickActionEvent; true when a mod cancels it. `payload`
    /// is only encoded when a listener is within budget.
    pub fn loader_custom_click(
        &mut self,
        player: &str,
        id: &str,
        payload: impl FnOnce() -> Option<String>,
    ) -> bool {
        let payload = LazyCell::new(payload);
        for i in 0..self.entries.len() {
            match self.loader_listener(i, "custom-click-action", player, 32) {
                None => continue,
                Some(false) => return true,
                Some(true) => {}
            }
            let cancel = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    unreachable!()
                };
                m.loader_parity
                    .as_ref()
                    .unwrap()
                    .horizon_mods_server_loader_parity()
                    .call_custom_click_action(&mut run.store, player, id, payload.as_deref())
            });
            if cancel == Some(true) {
                return true;
            }
        }
        false
    }

    /// NeoForge PlayerRespawnPositionEvent: where the player arrives. Each
    /// listener sees the position accepted so far.
    pub fn loader_respawn_position(
        &mut self,
        player: &str,
        dimension: &str,
        mut pos: [f64; 3],
        from_end_fight: bool,
    ) -> [f64; 3] {
        for i in 0..self.entries.len() {
            if self.loader_listener(i, "respawn-position", player, 4) != Some(true) {
                continue;
            }
            let at = (pos[0], pos[1], pos[2]);
            if let Some((x, y, z)) = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    unreachable!()
                };
                m.loader_parity
                    .as_ref()
                    .unwrap()
                    .horizon_mods_server_loader_parity()
                    .call_respawn_position(&mut run.store, player, dimension, at, from_end_fight)
            }) && [x, y, z].iter().all(|v| v.is_finite())
                && x.abs() <= 3.0e7
                && y.abs() <= 2.0e7
                && z.abs() <= 3.0e7
            {
                pos = [x, y, z];
            }
        }
        pos
    }
}
