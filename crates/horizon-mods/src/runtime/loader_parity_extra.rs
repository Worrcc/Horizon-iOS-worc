//! API 116. Only server components granted server-loader-parity-extra bind
//! this world. A client drives digs and respawns, so each player has a budget
//! per tick; past it the mod keeps running and the game refuses.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "server-loader-parity-extra-host",
});

pub use exports::horizon::mods::server_loader_parity_extra::RespawnTarget;

/// Which harvest question: each has its own budget, so a flood of dig packets
/// cannot use up the one a real break asks.
#[derive(Clone, Copy, PartialEq)]
pub enum HarvestAsk {
    Dig,
    Break,
}

fn placed(t: &RespawnTarget) -> bool {
    let (x, y, z) = t.pos;
    [x, y, z].iter().all(|v| v.is_finite())
        && x.abs() <= 3.0e7
        && y.abs() <= 2.0e7
        && z.abs() <= 3.0e7
        && t.yaw.is_finite()
        && t.pitch.is_finite()
}

impl Mods {
    /// Whether any mod hears these: the game builds no arguments otherwise.
    pub fn wants_loader_extra(&self) -> bool {
        self.entries.iter().any(|entry| {
            matches!(
                entry.run.as_ref().map(|r| &r.hooks),
                Some(Hooks::Server(m, _)) if m.loader_extra.is_some()
            )
        })
    }

    // As `loader_listener`, for this export.
    fn extra_listener(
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
        m.loader_extra.as_ref()?;
        let budget = &mut m.loader_extra_budget;
        Some(channel_host::player_allowance(
            budget, callback, player, tick, limit,
        ))
    }

    /// NeoForge PlayerRespawnPositionEvent, before the clone: where a mod
    /// sends the player instead; None keeps the game's flow. Each listener
    /// sees the destination accepted so far. `known` says whether the game has
    /// that dimension.
    pub fn loader_respawn_transition(
        &mut self,
        player: &str,
        intended: (&str, [f64; 3], f32, f32),
        from_end_fight: bool,
        known: impl Fn(&str) -> bool,
    ) -> Option<(String, [f64; 3], f32, f32)> {
        let (dimension, [x, y, z], yaw, pitch) = intended;
        let mut at = RespawnTarget {
            dimension: dimension.into(),
            pos: (x, y, z),
            yaw,
            pitch,
        };
        let mut moved = false;
        for i in 0..self.entries.len() {
            if self.extra_listener(i, "respawn-transition", player, 4) != Some(true) {
                continue;
            }
            let answer = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    unreachable!()
                };
                m.loader_extra
                    .as_ref()
                    .unwrap()
                    .horizon_mods_server_loader_parity_extra()
                    .call_respawn_transition(&mut run.store, player, &at, from_end_fight)
            });
            if let Some(Some(next)) = answer
                && placed(&next)
                && known(&next.dimension)
            {
                at = next;
                moved = true;
            }
        }
        let (x, y, z) = at.pos;
        moved.then(|| (at.dimension, [x, y, z], at.yaw, at.pitch.clamp(-90.0, 90.0)))
    }

    /// NeoForge PlayerEvent.BreakSpeed: the speed to dig with, 0 to stop.
    pub fn loader_break_speed(
        &mut self,
        player: &str,
        item: &str,
        block: &str,
        pos: [i32; 3],
        mut speed: f32,
    ) -> f32 {
        let at = (pos[0], pos[1], pos[2]);
        for i in 0..self.entries.len() {
            match self.extra_listener(i, "break-speed", player, 64) {
                None => continue,
                Some(false) => return 0.0,
                Some(true) => {}
            }
            let answer = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    unreachable!()
                };
                m.loader_extra
                    .as_ref()
                    .unwrap()
                    .horizon_mods_server_loader_parity_extra()
                    .call_break_speed(&mut run.store, player, item, block, at, speed)
            });
            if let Some(next) = answer {
                speed = if next.is_finite() { next.max(0.0) } else { 0.0 };
                if speed == 0.0 {
                    break;
                }
            }
        }
        speed
    }

    /// NeoForge PlayerEvent.HarvestCheck.
    pub fn loader_harvest_check(
        &mut self,
        kind: HarvestAsk,
        player: &str,
        item: &str,
        block: &str,
        pos: [i32; 3],
        mut can: bool,
    ) -> bool {
        let at = (pos[0], pos[1], pos[2]);
        let callback = match kind {
            HarvestAsk::Dig => "harvest-dig",
            HarvestAsk::Break => "harvest-break",
        };
        for i in 0..self.entries.len() {
            match self.extra_listener(i, callback, player, 64) {
                None => continue,
                Some(false) => return false,
                Some(true) => {}
            }
            let answer = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    unreachable!()
                };
                m.loader_extra
                    .as_ref()
                    .unwrap()
                    .horizon_mods_server_loader_parity_extra()
                    .call_harvest_check(&mut run.store, player, item, block, at, can)
            });
            can = answer.unwrap_or(can);
        }
        can
    }
}
