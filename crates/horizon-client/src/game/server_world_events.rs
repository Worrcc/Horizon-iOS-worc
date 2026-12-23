#![cfg_attr(not(feature = "mods"), allow(unused_variables))]
//! API 60 adapters at the existing server lifecycle transitions.
use super::Game;
#[cfg(feature = "mods")]
use horizon_mods::{ExtraDecision, ExtraEvent, WorldDecision, WorldEvent};

#[cfg(feature = "mods")]
impl super::GameLevel<'_> {
    pub(super) fn misc_allowed(&mut self, event: horizon_mods::MiscEvent) -> bool {
        !self.native_authoritative
            || self.client_side
            || !matches!(
                self.behaviour_mods.world_misc(
                    self.behaviour_tick,
                    super::server_mods::run::dimension_id(self.dimension),
                    event,
                ),
                horizon_mods::MiscDecision::Cancel
            )
    }

    pub(super) fn wasm_block_event(&mut self, event: WorldEvent) -> WorldDecision {
        if !self.native_authoritative || self.client_side {
            return WorldDecision::Allow;
        }
        self.behaviour_mods.world_event(
            self.behaviour_tick,
            super::server_mods::run::dimension_id(self.dimension),
            event,
        )
    }

    /// API 101 `fluid-flow`: whether the level may change.
    pub(super) fn wasm_flow_allowed(
        &mut self,
        pos: horizon_core::position::BlockPos,
        fluid: &str,
        from: i32,
        to: i32,
    ) -> bool {
        if !self.native_authoritative || self.client_side || !self.behaviour_mods.wants_extra_events()
        {
            return true;
        }
        let event = ExtraEvent::FluidFlow(((pos.x, pos.y, pos.z), fluid.into(), from, to));
        !matches!(
            self.behaviour_mods.extra_event(
                self.behaviour_tick,
                super::server_mods::run::dimension_id(self.dimension),
                event,
            ),
            ExtraDecision::Cancel
        )
    }

    pub(super) fn wasm_growth_allowed(
        &mut self,
        pos: horizon_core::position::BlockPos,
        state: horizon_world::registry::BlockStateId,
        meal: bool,
    ) -> bool {
        if !self.behaviour_mods.wants_world_events() {
            return true;
        }
        let Some(block) = self.registry.state(state) else {
            return true;
        };
        let payload = ((pos.x, pos.y, pos.z), block.name.clone());
        let event = if meal {
            WorldEvent::Bonemeal(payload)
        } else {
            WorldEvent::CropGrowth(payload)
        };
        !matches!(self.wasm_block_event(event), WorldDecision::Cancel)
    }
}

#[cfg(feature = "mods")]
fn lifecycle_player(uuid: u128) -> String {
    if uuid == 0 {
        String::new()
    } else {
        super::server_mods::run::uuid_string(uuid)
    }
}

impl super::mods::ModsState {
    #[cfg(feature = "mods")]
    fn lifecycle<R: Default>(
        &mut self,
        tick: u64,
        call: impl FnOnce(&mut horizon_mods::Mods) -> R,
    ) -> R {
        use super::server_mod_events::damage;
        if !self.server {
            return R::default();
        }
        if !damage::available() {
            return damage::living(|mods, _| call(mods)).unwrap_or_default();
        }
        if !self.mods.wants_mob_lifecycle() {
            return R::default();
        }
        self.mods.set_event_tick(tick);
        call(&mut self.mods)
    }

    pub(super) fn cancel_conversion(
        &mut self,
        tick: u64,
        id: u32,
        kind: &str,
        outcome: &str,
    ) -> bool {
        #[cfg(feature = "mods")]
        return self.lifecycle(tick, |mods| mods.conversion(id, kind, outcome));
        #[cfg(not(feature = "mods"))]
        false
    }

    pub(super) fn split_count(
        &mut self,
        tick: u64,
        parent: u32,
        kind: &str,
        size: i32,
        child: i32,
        count: u32,
    ) -> u32 {
        #[cfg(feature = "mods")]
        return self
            .lifecycle(tick, |mods| mods.split(parent, kind, size, child, count))
            .unwrap_or(count);
        #[cfg(not(feature = "mods"))]
        count
    }

    pub(super) fn cancel_baby(
        &mut self,
        tick: u64,
        parent: u32,
        partner: u32,
        player: u128,
        kind: &str,
    ) -> bool {
        #[cfg(feature = "mods")]
        return self.lifecycle(tick, |mods| {
            mods.baby_spawn(parent, partner, &lifecycle_player(player), kind)
        });
        #[cfg(not(feature = "mods"))]
        false
    }

    pub(super) fn cancel_siege(
        &mut self,
        tick: u64,
        dimension: &str,
        player: u128,
        pos: [f64; 3],
    ) -> bool {
        #[cfg(feature = "mods")]
        return self.lifecycle(tick, |mods| {
            mods.village_siege(dimension, &lifecycle_player(player), pos)
        });
        #[cfg(not(feature = "mods"))]
        false
    }

    pub(super) fn item_life(
        &mut self,
        tick: u64,
        entity: u32,
        stack: &horizon_client::items::ItemStack,
        life: i32,
    ) -> i32 {
        #[cfg(feature = "mods")]
        return self
            .lifecycle(tick, |mods| {
                mods.item_expire(entity, &stack.item, stack.count.max(1) as u32, life)
            })
            .unwrap_or(life);
        #[cfg(not(feature = "mods"))]
        life
    }

    pub(super) fn griefing_allowed(
        &mut self,
        tick: u64,
        id: u32,
        kind: &str,
        pos: [i32; 3],
        action: &str,
    ) -> bool {
        #[cfg(feature = "mods")]
        return !self.lifecycle(tick, |mods| mods.mob_griefing(id, kind, pos, action));
        #[cfg(not(feature = "mods"))]
        true
    }

    pub(super) fn tame_allowed(
        &mut self,
        tick: u64,
        player: [i32; 4],
        mob: &horizon_client::mobs::Mob,
        item: &str,
    ) -> bool {
        #[cfg(feature = "mods")]
        return !self.lifecycle(tick, |mods| {
            mods.animal_tame(
                &horizon_client::save::uuid_text(player),
                mob.id,
                &mob.kind.id,
                item,
            )
        });
        #[cfg(not(feature = "mods"))]
        true
    }

    pub(super) fn armor_damage(
        &mut self,
        tick: u64,
        entity: u32,
        kind: &str,
        slot: &str,
        item: &str,
        amount: u32,
    ) -> u32 {
        #[cfg(feature = "mods")]
        if let Some(n) = self.lifecycle(tick, |mods| {
            mods.armor_hurt(entity, kind, slot, item, amount.min(i32::MAX as u32) as i32)
        }) {
            return n as u32;
        }
        amount
    }

    pub(super) fn spawner_count(
        &mut self,
        tick: u64,
        kind: &str,
        pos: [i32; 3],
        count: i32,
    ) -> i32 {
        #[cfg(feature = "mods")]
        return self
            .lifecycle(tick, |mods| mods.custom_spawners(kind, pos, count))
            .unwrap_or(count);
        #[cfg(not(feature = "mods"))]
        count
    }
}

impl Game<'_> {
    #[cfg(feature = "mods")]
    pub(super) fn wasm_world_misc(
        &mut self,
        event: horizon_mods::MiscEvent,
    ) -> horizon_mods::MiscDecision {
        if !self.mods.server || self.remote.is_some() {
            return horizon_mods::MiscDecision::Allow;
        }
        self.mods.mods.world_misc(self.ticks, self.dim.id(), event)
    }

    /// Outside `native_hooks` because hook points must stay free of `cfg`.
    pub(super) fn wasm_explosion_knockback(
        &mut self,
        entity: Option<u32>,
        center: [f64; 3],
        velocity: &mut [f64; 3],
    ) {
        #[cfg(feature = "mods")]
        if self
            .mods
            .mods
            .wants_world_misc_families(horizon_mods::MiscFamilies::KNOCKBACK)
            && matches!(
                self.wasm_world_misc(horizon_mods::MiscEvent::ExplosionKnockback((
                    // -1, not 0: with no acting player 0 would be a real
                    // runtime id the mod cannot tell from a target.
                    entity.or(self.lan_acting_entity).map_or(-1, |id| id as i32),
                    center.into(),
                    (*velocity).into(),
                ))),
                horizon_mods::MiscDecision::Cancel
            )
        {
            *velocity = [0.0; 3];
        }
        #[cfg(not(feature = "mods"))]
        let _ = (entity, center, velocity);
    }

    pub(super) fn wasm_rule_changed(
        &mut self,
        name: &str,
        before: Option<horizon_client::gamerules::Value>,
    ) {
        #[cfg(feature = "mods")]
        if let Some(value) = self.ui.rules.get(name)
            && before != Some(value)
        {
            self.wasm_world_event(WorldEvent::GameRuleChanged((
                name.trim_start_matches("minecraft:").into(),
                value.to_string(),
            )));
        }
    }

    #[cfg(feature = "mods")]
    pub(super) fn wasm_world_event(&mut self, event: WorldEvent) -> WorldDecision {
        if !self.mods.server || self.remote.is_some() {
            return WorldDecision::Allow;
        }
        self.mods.mods.world_event(self.ticks, self.dim.id(), event)
    }

    /// API 101. Server only, as `wasm_world_event`.
    #[cfg(feature = "mods")]
    fn wasm_extra_event(&mut self, event: ExtraEvent) -> ExtraDecision {
        if !self.mods.server || self.remote.is_some() || !self.mods.mods.wants_extra_events() {
            return ExtraDecision::Allow;
        }
        self.mods.mods.extra_event(self.ticks, self.dim.id(), event)
    }

    /// Whether the player `uuid` may swap hands.
    pub(super) fn wasm_swap_allowed(&mut self, uuid: u128, name: &str) -> bool {
        #[cfg(feature = "mods")]
        if matches!(
            self.wasm_extra_event(ExtraEvent::SwapHands((
                super::server_mods::run::uuid_string(uuid),
                name.into()
            ))),
            ExtraDecision::Cancel
        ) {
            return false;
        }
        true
    }

    /// `wasm_swap_allowed` for the player at this keyboard.
    pub(super) fn wasm_own_swap_allowed(&mut self) -> bool {
        #[cfg(feature = "mods")]
        {
            let name = self.options.player_name();
            let uuid = self
                .level
                .player_uuid
                .map(horizon_client::lan::playerdata::ints_uuid)
                .unwrap_or_else(|| horizon_protocol::crypto::offline_uuid(&name));
            self.wasm_swap_allowed(uuid, &name)
        }
        #[cfg(not(feature = "mods"))]
        true
    }

    pub(super) fn wasm_difficulty_changed(&mut self, from: &str, to: &str) {
        #[cfg(feature = "mods")]
        self.wasm_extra_event(ExtraEvent::DifficultyChanged((from.into(), to.into())));
    }

    /// The experience a mob death drops after mods, from vanilla's `amount`.
    pub(super) fn wasm_experience_drop(&mut self, id: u32, kind: &str, amount: i32) -> i32 {
        #[cfg(feature = "mods")]
        match self.wasm_extra_event(ExtraEvent::ExperienceDrop((id as i32, kind.into(), amount))) {
            ExtraDecision::Cancel => return 0,
            ExtraDecision::Replace(n) => return n,
            ExtraDecision::Allow => {}
        }
        amount
    }

    pub(super) fn wasm_teleport_allowed(
        &mut self,
        entity: u32,
        from: [f64; 3],
        to: [f64; 3],
    ) -> bool {
        #[cfg(feature = "mods")]
        if matches!(
            self.wasm_world_event(WorldEvent::EntityTeleport((entity, from.into(), to.into()))),
            WorldDecision::Cancel
        ) {
            return false;
        }
        true
    }

    pub(super) fn wasm_lightning_allowed(&mut self, entity: u32, at: [f64; 3]) -> bool {
        #[cfg(feature = "mods")]
        if matches!(
            self.wasm_world_event(WorldEvent::EntityLightning((entity, at.into()))),
            WorldDecision::Cancel
        ) {
            return false;
        }
        true
    }

    #[cfg(feature = "mods")]
    pub(super) fn living_event<R>(
        &mut self,
        call: impl FnOnce(&mut horizon_mods::Mods, &str) -> R,
    ) -> Option<R> {
        if !self.hears_players() {
            return None;
        }
        if !super::server_mod_events::damage::available() {
            return super::server_mod_events::damage::living(call);
        }
        self.mods.mods.set_event_tick(self.ticks);
        Some(call(&mut self.mods.mods, self.dim.id()))
    }

    pub(super) fn wasm_equipment_listened(&self) -> bool {
        #[cfg(feature = "mods")]
        return self.hears_players() && self.mods.mods.wants_living(|c| c.equipment);
        #[cfg(not(feature = "mods"))]
        false
    }

    pub(super) fn wasm_equipment_changed(
        &mut self,
        id: u32,
        kind: &str,
        slot: &str,
        from: Option<&horizon_client::items::ItemStack>,
        to: Option<&horizon_client::items::ItemStack>,
    ) {
        #[cfg(feature = "mods")]
        self.living_event(|mods, dim| {
            mods.living_equipment_changed(
                dim,
                id as i32,
                kind,
                slot,
                from.map_or("-", |s| &*s.item),
                to.map_or("-", |s| &*s.item),
            );
        });
    }

    pub(super) fn wasm_hears_impacts(&self) -> bool {
        #[cfg(feature = "mods")]
        return self.hears_players() && self.mods.mods.wants_living(|c| c.projectiles);
        #[cfg(not(feature = "mods"))]
        false
    }

    pub(super) fn wasm_cancel_impact(
        &mut self,
        id: u32,
        kind: &str,
        entity: Option<u32>,
        block: [i32; 3],
    ) -> bool {
        #[cfg(feature = "mods")]
        return self.living_event(|mods, dim| {
            mods.living_projectile_impact(
                dim,
                id as i32,
                kind,
                entity.map(|id| id as i32),
                entity.is_none().then_some(block.into()),
            )
        }) == Some(false);
        #[cfg(not(feature = "mods"))]
        false
    }

    pub(super) fn wasm_arrow(&mut self, item: &str, power: Option<f32>) {
        #[cfg(feature = "mods")]
        if self.hears_players() {
            let player = self.lan_acting_uuid.map_or_else(
                || self.player_uuid_string(),
                super::server_mods::run::uuid_string,
            );
            self.living_event(|mods, _| match power {
                Some(power) => mods.living_arrow_loosed(&player, item, power),
                None => mods.living_arrow_nocked(&player, item),
            });
        }
    }

    #[cfg(feature = "mods")]
    fn world_mod_event<R: Default + Send>(
        &mut self,
        family: horizon_mods::BehaviourFamily,
        call: impl FnOnce(&mut horizon_mods::Mods) -> R + Send,
    ) -> R {
        if !self.mods.server || self.remote.is_some() || !self.mods.mods.wants_behaviour(family, "")
        {
            return R::default();
        }
        let players = self.server_players(None);
        let snapshot = self.server_snapshot(players, None);
        self.mods.mods.set_snapshot(snapshot);
        self.with_machine_mods(None, call)
    }
    /// A mob event or a server mod order can change the target between AI ticks.
    pub(super) fn change_mob_target(
        &mut self,
        index: usize,
        target: Option<horizon_client::mobs::Who>,
        player: Option<[i32; 4]>,
    ) -> bool {
        let mob = &self.mobs[index];
        #[cfg(feature = "mods")]
        if self.hears_players()
            && (self.mods.mods.wants_living(|c| c.target)
                || super::server_mod_events::damage::living(|mods, _| {
                    mods.wants_living(|c| c.target)
                }) == Some(true))
        {
            use horizon_client::mobs::Who;
            let id = |who, explicit: Option<[i32; 4]>| match who {
                Who::Mob(id) => Some(id as i32),
                Who::Player => self
                    .lan
                    .as_ref()
                    .and_then(|host| {
                        if let Some(uuid) = explicit {
                            host.hub.guests.iter().find(|g| {
                                horizon_client::lan::playerdata::uuid_ints(g.uuid) == uuid
                            })
                        } else {
                            host.hub.guest(*host.mob_players.get(&mob.id)?)
                        }
                    })
                    .map(|g| g.entity_id)
                    .or_else(|| self.player.as_ref().map(|p| p.entity_id)),
            };
            let previous = mob
                .ai
                .target
                .and_then(|who| id(who, mob.orders.target_player));
            let to = target.and_then(|who| id(who, player));
            if mob.ai.target != target || previous != to {
                let (entity, kind) = (mob.id as i32, mob.kind.id.clone());
                if self.living_event(|mods, dim| {
                    mods.living_target_changed(dim, entity, &kind, previous, to)
                }) == Some(false)
                {
                    return false;
                }
            }
        }
        self.mobs[index].ai.target = target;
        true
    }

    pub(super) fn wasm_chunk_loaded(&mut self, dimension: &str, chunk: [i32; 2], generated: bool) {
        #[cfg(feature = "mods")]
        self.world_mod_event(horizon_mods::BehaviourFamily::ChunkLoaded, |mods| {
            mods.chunk_loaded(dimension, chunk, generated)
        });
    }
    pub(super) fn wasm_entity_spawned(
        &mut self,
        dimension: &str,
        id: u32,
        kind: &str,
        loaded: bool,
    ) {
        #[cfg(feature = "mods")]
        self.world_mod_event(horizon_mods::BehaviourFamily::EntitySpawned, |mods| {
            mods.entity_spawned(dimension, id as i32, kind, loaded)
        });
    }
    pub(super) fn wasm_entity_untracked(&mut self, dimension: &str, id: u32, kind: &str) {
        #[cfg(feature = "mods")]
        self.world_mod_event(horizon_mods::BehaviourFamily::EntityUntracked, |mods| {
            mods.entity_untracked(dimension, id as i32, kind)
        });
    }
    pub(super) fn wasm_changed_dimension(&mut self, from: &str, to: &str) {
        #[cfg(feature = "mods")]
        if from != to {
            self.mod_behaviour(
                horizon_mods::BehaviourFamily::DimensionChanged,
                "",
                |mods, player| {
                    let at = horizon_mods::DeathPoint {
                        x: player.x,
                        y: player.y,
                        z: player.z,
                    };
                    mods.player_changed_dimension(player, from, to, at);
                    false
                },
            );
        }
    }
    pub(super) fn wasm_login_enabled(&self) -> bool {
        #[cfg(feature = "mods")]
        return self.mods.server
            && self.remote.is_none()
            && self
                .mods
                .mods
                .wants_behaviour(horizon_mods::BehaviourFamily::LoggingIn, "");
        #[cfg(not(feature = "mods"))]
        false
    }
    pub(super) fn wasm_enable_login(&self, shared: &horizon_client::lan::Shared) {
        shared.set_login_hook(self.wasm_login_enabled());
    }
    pub(super) fn wasm_logging_in(&mut self, name: &str, address: &str) -> Option<String> {
        #[cfg(feature = "mods")]
        return self.world_mod_event(horizon_mods::BehaviourFamily::LoggingIn, |mods| {
            mods.player_logging_in(name, address)
        });
        #[cfg(not(feature = "mods"))]
        None
    }
    pub(super) fn wasm_entity_loot(
        &mut self,
        context: &horizon_client::mod_api::NativeLootDrops<'_>,
        drops: &mut Vec<horizon_client::items::ItemStack>,
    ) {
        #[cfg(feature = "mods")]
        if !context.table.is_empty()
            && self
                .mods
                .mods
                .wants_world_misc_families(horizon_mods::MiscFamilies::LOOT)
        {
            self.wasm_world_misc(horizon_mods::MiscEvent::LootTableContext((
                context.table.into(),
                context.origin.into(),
            )));
        }
        #[cfg(feature = "mods")]
        if !context.used
            && let Some((id, kind)) = context.entity
        {
            use super::server_mod_machines::decode_machine_stack;
            use super::server_mod_world::encode_machine_stack;
            if !self.mods.server
                || self.remote.is_some()
                || drops.len() > 256
                || !self
                    .mods
                    .mods
                    .wants_behaviour(horizon_mods::BehaviourFamily::EntityLoot, "")
            {
                return;
            }
            let resources = self.res.clone();
            let items = resources.items();
            let mut encoded = Vec::with_capacity(drops.len());
            for stack in drops.iter() {
                let Some(s) = encode_machine_stack(stack) else {
                    return;
                };
                encoded.push(horizon_mods::DeathStack {
                    item: s.item,
                    count: s.count,
                    components: s.components,
                });
            }
            let dimension = self.dim.id().to_owned();
            self.world_mod_event(horizon_mods::BehaviourFamily::EntityLoot, |mods| {
                mods.entity_loot_checked(&dimension, id as i32, kind, &mut encoded, |s| {
                    let stack = horizon_mods::MachineStack {
                        item: s.item.clone(),
                        count: s.count,
                        components: s.components.clone(),
                    };
                    decode_machine_stack(&stack).is_ok()
                        && items
                            .get(&s.item)
                            .is_some_and(|item| s.count <= item.max_stack)
                })
            });
            let decoded: Result<Vec<_>, _> = encoded
                .into_iter()
                .map(|s| {
                    decode_machine_stack(&horizon_mods::MachineStack {
                        item: s.item,
                        count: s.count,
                        components: s.components,
                    })
                })
                .collect();
            if let Ok(decoded) = decoded {
                *drops = decoded;
            }
        }
    }
}

/// A damage call may borrow a mob and other Game fields; lend only the runtime.
/// Existing player scopes nest silently, so one hit is never delivered twice.
pub(super) fn damage_call<R>(
    state: &mut super::mods::ModsState,
    dimension: &str,
    tick: u64,
    call: impl FnOnce() -> R,
) -> R {
    #[cfg(feature = "mods")]
    let scope = {
        use super::server_mod_events::damage;
        use horizon_mods::BehaviourFamily as F;
        if damage::available()
            && state.server
            && (state.mods.wants_mob_lifecycle()
                || state.mods.wants_living_extra()
                || state.mods.wants_living(|c| *c != Default::default())
                || [F::LivingDamage, F::LivingDamaged]
                    .iter()
                    .any(|f| state.mods.wants_behaviour(*f, "")))
        {
            state.mods.set_event_tick(tick);
            Some(damage::enter(
                std::mem::take(&mut state.mods),
                dimension.into(),
                None,
            ))
        } else {
            None
        }
    };
    let result = call();
    #[cfg(feature = "mods")]
    if let Some(scope) = scope {
        state.mods = scope.finish();
    }
    result
}
