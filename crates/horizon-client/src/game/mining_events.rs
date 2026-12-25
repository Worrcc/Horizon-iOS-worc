//! API 116: what mods say about digs and respawn destinations.
use super::Dim;
use super::{BlockStateId, Game};

/// Where a mod sends a respawning player.
pub(super) struct RespawnTo {
    pub(super) dim: Dim,
    pub(super) pos: [f64; 3],
    pub(super) yaw: f32,
    pub(super) pitch: f32,
}

#[cfg(feature = "mods")]
impl Game<'_> {
    /// NeoForge PlayerEvent.BreakSpeed for the acting server player.
    pub(super) fn mod_break_speed(
        &mut self,
        pos: [i32; 3],
        state: BlockStateId,
        speed: f32,
    ) -> f32 {
        if !self.mods.mods.wants_loader_extra() {
            return speed;
        }
        // The per-tick budgets count against this tick.
        self.mods.mods.set_event_tick(self.ticks);
        let Some(name) = self.lan_acting_name.clone() else {
            return speed;
        };
        let item = self.held().map_or(String::new(), |s| s.item.to_string());
        let block = self.state_string(state);
        self.mods
            .mods
            .loader_break_speed(&name, &item, &block, pos, speed)
    }

    /// NeoForge PlayerEvent.HarvestCheck; `breaking` for the real break's
    /// question, else the dig's pace.
    pub(super) fn mod_harvest_check(
        &mut self,
        pos: [i32; 3],
        state: BlockStateId,
        can: bool,
        breaking: bool,
    ) -> bool {
        if !self.mods.mods.wants_loader_extra() {
            return can;
        }
        // The per-tick budgets count against this tick.
        self.mods.mods.set_event_tick(self.ticks);
        let Some(name) = self.lan_acting_name.clone() else {
            return can;
        };
        let item = self.held().map_or(String::new(), |s| s.item.to_string());
        let block = self.state_string(state);
        let kind = if breaking {
            horizon_mods::HarvestAsk::Break
        } else {
            horizon_mods::HarvestAsk::Dig
        };
        self.mods
            .mods
            .loader_harvest_check(kind, &name, &item, &block, pos, can)
    }

    /// NeoForge PlayerRespawnPositionEvent, before the clone.
    pub(super) fn mod_respawn_transition(
        &mut self,
        name: &str,
        dim: Dim,
        pos: [f64; 3],
        yaw: f32,
        from_end: bool,
    ) -> Option<RespawnTo> {
        if !self.mods.mods.wants_loader_extra() {
            return None;
        }
        // The per-tick budgets count against this tick.
        self.mods.mods.set_event_tick(self.ticks);
        // A window's own world has one level for its guests.
        let server = self.options.dedicated.is_some();
        let nether = self.may_enter(Dim::Nether);
        let find = |id: &str| {
            [Dim::Overworld, Dim::Nether, Dim::End]
                .into_iter()
                .find(|d| d.id() == id && (server || *d == dim) && (nether || *d != Dim::Nether))
        };
        let (to, pos, yaw, pitch) = self.mods.mods.loader_respawn_transition(
            name,
            (dim.id(), pos, yaw, 0.0),
            from_end,
            |id| find(id).is_some(),
        )?;
        Some(RespawnTo {
            dim: find(&to)?,
            pos,
            yaw,
            pitch,
        })
    }
}

#[cfg(not(feature = "mods"))]
impl Game<'_> {
    pub(super) fn mod_break_speed(&mut self, _: [i32; 3], _: BlockStateId, speed: f32) -> f32 {
        speed
    }
    pub(super) fn mod_harvest_check(
        &mut self,
        _: [i32; 3],
        _: BlockStateId,
        can: bool,
        _: bool,
    ) -> bool {
        can
    }
    pub(super) fn mod_respawn_transition(
        &mut self,
        _: &str,
        _: Dim,
        _: [f64; 3],
        _: f32,
        _: bool,
    ) -> Option<RespawnTo> {
        None
    }
}

#[cfg(all(test, feature = "mods"))]
#[path = "mining_events_tests.rs"]
mod tests;
