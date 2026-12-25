//! API 116 and 121: what mods say about digs, respawn destinations and tools
//! that change a block.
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

    /// NeoForge BlockToolModificationEvent: the state the acting player's tool
    /// leaves, None when it does nothing.
    pub(super) fn mod_tool_modification(
        &mut self,
        stack: &horizon_client::items::ItemStack,
        pos: [i32; 3],
        new: BlockStateId,
        particle: &str,
    ) -> Option<BlockStateId> {
        use horizon_mods::ToolAction as A;
        if !self.hears_players() || !self.mods.mods.wants_block_actions() {
            return Some(new);
        }
        // The per-tick budgets count against this tick.
        self.mods.mods.set_event_tick(self.ticks);
        let transformer = self
            .res
            .items()
            .get(&stack.item)
            .and_then(|i| i.block_transformer.as_deref());
        let action = match (transformer, particle) {
            (Some("minecraft:axe"), "scrape") => A::AxeScrape,
            (Some("minecraft:axe"), "wax_off") => A::AxeWaxOff,
            (Some("minecraft:axe"), _) => A::AxeStrip,
            (Some("minecraft:shovel"), _) => A::ShovelFlatten,
            (Some("minecraft:hoe"), _) => A::HoeTill,
            _ => A::Other,
        };
        let registry = self.pack.assets.registry;
        let parse = |text: &str| super::render_control::parse_state(registry, text).ok();
        let becomes = self.state_string(new);
        let event = horizon_mods::ToolUse {
            player: self.acting_player_name().to_owned(),
            dimension: self.dim.id().into(),
            pos: pos.into(),
            item: stack.item.to_string(),
            action,
            block: self.state_string(self.world.block(pos[0], pos[1], pos[2])),
            becomes: becomes.clone(),
        };
        let state = self
            .mods
            .mods
            .tool_modification(event, |text| parse(text).is_some())?;
        if state == becomes {
            return Some(new);
        }
        parse(&state)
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
    pub(super) fn mod_tool_modification(
        &mut self,
        _: &horizon_client::items::ItemStack,
        _: [i32; 3],
        new: BlockStateId,
        _: &str,
    ) -> Option<BlockStateId> {
        Some(new)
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

#[cfg(all(test, feature = "mods"))]
#[path = "block_actions_tests.rs"]
mod block_actions_tests;
