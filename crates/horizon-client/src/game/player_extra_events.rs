#![cfg_attr(not(feature = "mods"), allow(unused_variables))]
//! API 104 server player event adapters.
//!
//! These wrappers are the engine side of the `server-player-extra` interface:
//! the call sites record what the game actually did (item taken, tracking
//! started, mode changed, experience granted, player saved or loaded) and the
//! mods may observe it or veto the cancellable events.
use super::Game;
use std::path::Path;
#[cfg(feature = "mods")]
use horizon_mods::{PlayerDecision, PlayerEvent};

impl Game<'_> {
    #[cfg(feature = "mods")]
    fn wasm_player_extra_event(&mut self, event: PlayerEvent) -> PlayerDecision {
        if !self.mods.server || self.remote.is_some() || !self.mods.mods.wants_player_extra() {
            return PlayerDecision::Allow;
        }
        self.mods.mods.player_event(self.ticks, event)
    }

    /// A player took the result from a furnace output slot.
    pub(super) fn wasm_player_item_smelted(
        &mut self,
        uuid: u128,
        name: &str,
        item: &str,
        count: u32,
    ) {
        #[cfg(feature = "mods")]
        {
            self.wasm_player_extra_event(PlayerEvent::ItemSmelted((
                super::server_mods::run::uuid_string(uuid),
                name.into(),
                item.into(),
                count,
            )));
        }
    }

    /// A player took the result from a smithing table output slot.
    pub(super) fn wasm_player_item_smithed(
        &mut self,
        uuid: u128,
        name: &str,
        item: &str,
        count: u32,
    ) {
        #[cfg(feature = "mods")]
        {
            self.wasm_player_extra_event(PlayerEvent::ItemSmithed((
                super::server_mods::run::uuid_string(uuid),
                name.into(),
                item.into(),
                count,
            )));
        }
    }

    /// A player started tracking an entity.
    pub(super) fn wasm_player_start_tracking(
        &mut self,
        player: u128,
        name: &str,
        entity_id: u32,
        entity_uuid: u128,
        kind: &str,
    ) {
        #[cfg(feature = "mods")]
        {
            self.wasm_player_extra_event(PlayerEvent::StartTracking((
                super::server_mods::run::uuid_string(player),
                name.into(),
                entity_id,
                super::server_mods::run::uuid_string(entity_uuid),
                kind.into(),
            )));
        }
    }

    /// A player stopped tracking an entity.
    pub(super) fn wasm_player_stop_tracking(
        &mut self,
        player: u128,
        name: &str,
        entity_id: u32,
        entity_uuid: u128,
        kind: &str,
    ) {
        #[cfg(feature = "mods")]
        {
            self.wasm_player_extra_event(PlayerEvent::StopTracking((
                super::server_mods::run::uuid_string(player),
                name.into(),
                entity_id,
                super::server_mods::run::uuid_string(entity_uuid),
                kind.into(),
            )));
        }
    }

    /// Whether the player's game mode may change from `from` to `to`.
    pub(super) fn wasm_player_game_mode_changed(
        &mut self,
        uuid: u128,
        name: &str,
        from: i32,
        to: i32,
    ) -> bool {
        #[cfg(feature = "mods")]
        {
            return !matches!(
                self.wasm_player_extra_event(PlayerEvent::GameModeChange((
                    super::server_mods::run::uuid_string(uuid),
                    name.into(),
                    from,
                    to,
                ))),
                PlayerDecision::Cancel
            );
        }
        true
    }

    /// A player's data was copied to a new player (death respawn or End exit).
    pub(super) fn wasm_player_clone(
        &mut self,
        uuid: u128,
        name: &str,
        was_death: bool,
    ) {
        #[cfg(feature = "mods")]
        {
            self.wasm_player_extra_event(PlayerEvent::PlayerClone((
                super::server_mods::run::uuid_string(uuid),
                name.into(),
                was_death,
            )));
        }
    }

    /// Whether `player` may pick up the experience orb.
    pub(super) fn wasm_experience_orb_pickup(
        &mut self,
        uuid: u128,
        name: &str,
        orb: u32,
        value: u32,
        count: u32,
    ) -> bool {
        #[cfg(feature = "mods")]
        {
            return !matches!(
                self.wasm_player_extra_event(PlayerEvent::ExperienceOrbPickup((
                    super::server_mods::run::uuid_string(uuid),
                    name.into(),
                    orb as i32,
                    value,
                    count,
                ))),
                PlayerDecision::Cancel
            );
        }
        true
    }

    /// The experience points to give `player`, or `None` when cancelled.
    pub(super) fn wasm_player_xp_change(
        &mut self,
        uuid: u128,
        name: &str,
        amount: i32,
        reason: &str,
    ) -> Option<i32> {
        #[cfg(feature = "mods")]
        {
            return match self.wasm_player_extra_event(PlayerEvent::XpChange((
                super::server_mods::run::uuid_string(uuid),
                name.into(),
                amount,
                reason.into(),
            ))) {
                PlayerDecision::Cancel => None,
                PlayerDecision::Replace(n) => Some(n),
                PlayerDecision::Allow => Some(amount),
            };
        }
        Some(amount)
    }

    /// A player's experience level changed from `from` to `to`.
    pub(super) fn wasm_player_level_changed(
        &mut self,
        uuid: u128,
        name: &str,
        from: i32,
        to: i32,
    ) {
        #[cfg(feature = "mods")]
        {
            self.wasm_player_extra_event(PlayerEvent::LevelChange((
                super::server_mods::run::uuid_string(uuid),
                name.into(),
                from,
                to,
            )));
        }
    }

    /// A player was saved to their file in `directory`.
    pub(super) fn wasm_player_save_to_file(
        &mut self,
        uuid: u128,
        name: &str,
        directory: &Path,
    ) {
        #[cfg(feature = "mods")]
        {
            self.wasm_player_extra_event(PlayerEvent::SaveToFile((
                super::server_mods::run::uuid_string(uuid),
                name.into(),
                directory.to_string_lossy().into_owned(),
            )));
        }
    }

    /// A player was loaded from their file in `directory`.
    pub(super) fn wasm_player_load_from_file(
        &mut self,
        uuid: u128,
        name: &str,
        directory: &Path,
    ) {
        #[cfg(feature = "mods")]
        {
            self.wasm_player_extra_event(PlayerEvent::LoadFromFile((
                super::server_mods::run::uuid_string(uuid),
                name.into(),
                directory.to_string_lossy().into_owned(),
            )));
        }
    }
}
