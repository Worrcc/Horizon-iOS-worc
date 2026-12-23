//! API 60: optional server events, sharing behaviour opt-ins, fuel and family budgets.
use super::*;

/// Which `server-world-misc` event families a mod subscribed to.
/// `subscribe` sets them wholesale today; the mask keeps the families apart
/// so each can be gated and reported on its own.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct MiscFamilies {
    pub chunks: bool,
    pub game_events: bool,
    pub sounds: bool,
    pub loot: bool,
    pub stats: bool,
    pub knockback: bool,
    pub fluid_sources: bool,
    pub ground: bool,
    pub growth: bool,
}

impl MiscFamilies {
    pub const ALL: Self = Self {
        chunks: true,
        game_events: true,
        sounds: true,
        loot: true,
        stats: true,
        knockback: true,
        fluid_sources: true,
        ground: true,
        growth: true,
    };
    pub const STATS: Self = Self {
        chunks: false,
        game_events: false,
        sounds: false,
        loot: false,
        stats: true,
        knockback: false,
        fluid_sources: false,
        ground: false,
        growth: false,
    };
    pub const KNOCKBACK: Self = Self {
        chunks: false,
        game_events: false,
        sounds: false,
        loot: false,
        stats: false,
        knockback: true,
        fluid_sources: false,
        ground: false,
        growth: false,
    };
    pub const LOOT: Self = Self {
        chunks: false,
        game_events: false,
        sounds: false,
        loot: true,
        stats: false,
        knockback: false,
        fluid_sources: false,
        ground: false,
        growth: false,
    };
    pub const fn any(self) -> bool {
        self.chunks
            || self.game_events
            || self.sounds
            || self.loot
            || self.stats
            || self.knockback
            || self.fluid_sources
            || self.ground
            || self.growth
    }
    pub const fn contains(self, other: Self) -> bool {
        (self.chunks || !other.chunks)
            && (self.game_events || !other.game_events)
            && (self.sounds || !other.sounds)
            && (self.loot || !other.loot)
            && (self.stats || !other.stats)
            && (self.knockback || !other.knockback)
            && (self.fluid_sources || !other.fluid_sources)
            && (self.ground || !other.ground)
            && (self.growth || !other.growth)
    }
}

impl MiscEvent {
    /// The family this event belongs to.
    pub fn family(&self) -> MiscFamilies {
        match self {
            MiscEvent::ChunkWatch(_)
            | MiscEvent::ChunkUnwatch(_)
            | MiscEvent::ChunkTicketLevel(_) => MiscFamilies {
                chunks: true,
                ..Default::default()
            },
            MiscEvent::VanillaGameEvent(_) => MiscFamilies {
                game_events: true,
                ..Default::default()
            },
            MiscEvent::LevelSoundPlay(_) => MiscFamilies {
                sounds: true,
                ..Default::default()
            },
            MiscEvent::LootTableContext(_) => MiscFamilies {
                loot: true,
                ..Default::default()
            },
            MiscEvent::StatAward(_) => MiscFamilies {
                stats: true,
                ..Default::default()
            },
            MiscEvent::ExplosionKnockback(_) => MiscFamilies {
                knockback: true,
                ..Default::default()
            },
            MiscEvent::CreateFluidSource(_) => MiscFamilies {
                fluid_sources: true,
                ..Default::default()
            },
            MiscEvent::AlterGround(_) => MiscFamilies {
                ground: true,
                ..Default::default()
            },
            MiscEvent::BlockGrowFeature(_) => MiscFamilies {
                growth: true,
                ..Default::default()
            },
        }
    }
    /// Whether decisions on this event never take effect, so it shares the
    /// observation budget rather than the veto budget.
    pub fn is_observation(&self) -> bool {
        matches!(
            self,
            MiscEvent::ChunkWatch(_)
                | MiscEvent::ChunkUnwatch(_)
                | MiscEvent::ChunkTicketLevel(_)
                | MiscEvent::VanillaGameEvent(_)
                | MiscEvent::LevelSoundPlay(_)
                | MiscEvent::LootTableContext(_)
        )
    }
}

impl misc_bindings::horizon::mods::server_world_misc::Host for State {
    fn subscribe(&mut self, enabled: bool) {
        if let Some(active) = &mut self.world_misc_enabled {
            *active = enabled;
            self.world_misc_families = if enabled {
                MiscFamilies::ALL
            } else {
                MiscFamilies::default()
            };
        }
    }
}

impl Mods {
    pub fn wants_world_misc(&self) -> bool {
        self.entries.iter().filter_map(|e| e.run.as_ref()).any(|r| {
            r.store.data().world_misc_enabled == Some(true)
                && r.store.data().world_misc_families.any()
        })
    }

    /// Whether any loaded mod subscribed to all of `wanted`.
    pub fn wants_world_misc_families(&self, wanted: MiscFamilies) -> bool {
        self.entries.iter().filter_map(|e| e.run.as_ref()).any(|r| {
            r.store.data().world_misc_enabled == Some(true)
                && r.store.data().world_misc_families.contains(wanted)
        })
    }

    pub fn world_misc(&mut self, tick: u64, dimension: &str, event: MiscEvent) -> MiscDecision {
        use MiscDecision::*;
        use MiscEvent::*;
        let family = event.family();
        let observation = event.is_observation();
        for i in 0..self.entries.len() {
            let Some(run) = self.entries[i].run.as_mut() else {
                continue;
            };
            let Hooks::Server(callbacks, _) = &run.hooks else {
                continue;
            };
            let Some(callback) = callbacks.world_misc else {
                continue;
            };
            let state = run.store.data_mut();
            if state.world_misc_enabled != Some(true) || !state.world_misc_families.contains(family)
            {
                continue;
            }
            // Observations (chunk watches, tickets, game events, sounds and
            // loot contexts) and vetoes are budgeted apart: noisy events
            // never silence a veto, on either side.
            let budget = if observation {
                &mut state.world_misc_budget
            } else {
                &mut state.world_misc_veto_budget
            };
            if !channel_host::allowance(budget, tick, 256) {
                continue;
            }
            self.set_event_tick(tick);
            let decision = self.call(i, FUEL_EVENT, |run| {
                let (decision,) =
                    callback.call(&mut run.store, (dimension.to_owned(), event.clone()))?;
                Ok(decision)
            });
            match (&event, decision) {
                (
                    ChunkWatch(_) | ChunkUnwatch(_) | ChunkTicketLevel(_) | LootTableContext(_),
                    _,
                ) => {}
                (_, Some(Cancel)) => return Cancel,
                (StatAward(_), Some(ReplaceStat(n @ 0..))) => return ReplaceStat(n),
                _ => {}
            }
        }
        Allow
    }
}

#[allow(clippy::derivable_impls)]
impl server_world_bindings::horizon::mods::server_world_events::Host for State {
    fn subscribe(&mut self, enabled: bool) {
        if let Some(active) = &mut self.world_events_enabled {
            *active = enabled;
        }
    }
}

impl Mods {
    pub fn wants_world_events(&self) -> bool {
        self.entries
            .iter()
            .filter_map(|entry| entry.run.as_ref())
            .any(|run| run.store.data().world_events_enabled == Some(true))
    }

    /// API 89. Only committed decisions take effect. Excess events pass through
    /// until the next tick, so a redstone clock cannot exhaust the server.
    pub fn world_event(&mut self, tick: u64, dimension: &str, event: WorldEvent) -> WorldDecision {
        use WorldDecision::{Allow, Cancel, Replace};
        for i in 0..self.entries.len() {
            let Some(run) = self.entries[i].run.as_mut() else {
                continue;
            };
            let Hooks::Server(callbacks, _) = &run.hooks else {
                continue;
            };
            let Some(callback) = callbacks.world_event else {
                continue;
            };
            let state = run.store.data_mut();
            if state.world_events_enabled != Some(true)
                || !channel_host::allowance(&mut state.world_events_budget, tick, 256)
            {
                continue;
            }
            self.set_event_tick(tick);
            let decision = self.call(i, FUEL_EVENT, |run| {
                let (decision,) =
                    callback.call(&mut run.store, (dimension.to_owned(), event.clone()))?;
                Ok(decision)
            });
            match (&event, decision) {
                (WorldEvent::GameRuleChanged(_), _) => {}
                (_, Some(Cancel)) => return Cancel,
                (WorldEvent::NoteTune(_), Some(Replace(n @ 0..=24))) => return Replace(n),
                (WorldEvent::SleepFinished((now, _)), Some(Replace(n)))
                    if n >= *now && n <= i64::MAX - 24000 =>
                {
                    return Replace(n);
                }
                _ => {}
            }
        }
        Allow
    }
}

#[allow(clippy::derivable_impls)] // generated bindings type: cannot derive here
impl Default for WorldEventConfig {
    fn default() -> Self {
        Self {
            player_logging_in: false,
            player_changed_dimension: false,
            chunk_loaded: false,
            chunk_unloaded: false,
            entity_spawned: false,
            entity_untracked: false,
            living_damage: false,
            living_damaged: false,
            entity_loot: false,
            tnt: false,
            falling_blocks: false,
            projectiles: false,
        }
    }
}

impl Mods {
    fn entity_family_enabled(config: &WorldEventConfig, kind: &str, spawned: bool) -> bool {
        if (spawned && config.entity_spawned) || (!spawned && config.entity_untracked) {
            return true;
        }
        match kind {
            "minecraft:tnt" => config.tnt,
            "minecraft:falling_block" => config.falling_blocks,
            k if k.contains("arrow")
                || matches!(
                    k,
                    "minecraft:snowball"
                        | "minecraft:egg"
                        | "minecraft:ender_pearl"
                        | "minecraft:trident"
                        | "minecraft:potion"
                        | "minecraft:experience_bottle"
                        | "minecraft:firework_rocket"
                        | "minecraft:fireball"
                        | "minecraft:small_fireball"
                        | "minecraft:dragon_fireball"
                        | "minecraft:wither_skull"
                        | "minecraft:llama_spit"
                        | "minecraft:shulker_bullet"
                        | "minecraft:wind_charge"
                        | "minecraft:breeze_wind_charge"
                ) =>
            {
                config.projectiles
            }
            _ => false,
        }
    }
    /// Refresh the event clock before a borrowed living entity is damaged.
    pub fn set_event_tick(&mut self, tick: u64) {
        if self.snapshot.tick != tick {
            Arc::make_mut(&mut self.snapshot).tick = tick;
        }
    }
    /// First explicit deny wins. Invalid reasons retain the veto with a translation key.
    pub fn player_logging_in(&mut self, name: &str, address: &str) -> Option<String> {
        let mut denied = None;
        let refused = self.behaviour_decision(BehaviourFamily::LoggingIn, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.player_logging_in
            {
                let (answer,) = f.call(&mut r.store, (name.into(), address.into()))?;
                if let LoginDecision::Deny(reason) = answer {
                    denied = Some(
                        if reason.is_empty()
                            || reason.chars().take(257).count() > 256
                            || reason.chars().any(char::is_control)
                        {
                            String::new()
                        } else {
                            reason
                        },
                    );
                    return Ok(true);
                }
            }
            Ok(false)
        });
        // Past the allowance a mod is not asked, so the login is refused.
        denied.or(refused.then(String::new))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn player_changed_dimension(
        &mut self,
        player: &ServerPlayer,
        from: &str,
        to: &str,
        at: DeathPoint,
    ) {
        self.behaviour_decision(BehaviourFamily::DimensionChanged, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.player_changed_dimension
            {
                f.call(&mut r.store, (player.clone(), from.into(), to.into(), at))?;
            }
            Ok(false)
        });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn chunk_loaded(&mut self, dimension: &str, chunk: [i32; 2], generated: bool) {
        self.behaviour_decision(BehaviourFamily::ChunkLoaded, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.chunk_loaded
            {
                f.call(
                    &mut r.store,
                    (
                        dimension.into(),
                        ChunkCoord {
                            x: chunk[0],
                            z: chunk[1],
                        },
                        generated,
                    ),
                )?;
            }
            Ok(false)
        });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn chunk_unloaded(&mut self, dimension: &str, chunk: [i32; 2]) {
        self.behaviour_chunk_unloaded(dimension, chunk);
        self.behaviour_decision(BehaviourFamily::ChunkUnloaded, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.chunk_unloaded
            {
                f.call(
                    &mut r.store,
                    (
                        dimension.into(),
                        ChunkCoord {
                            x: chunk[0],
                            z: chunk[1],
                        },
                    ),
                )?;
            }
            Ok(false)
        });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn entity_spawned(&mut self, dimension: &str, id: i32, kind: &str, loaded_from_disk: bool) {
        self.behaviour_decision(BehaviourFamily::EntitySpawned, "", |r| {
            if Self::entity_family_enabled(&r.store.data().behaviour.world, kind, true)
                && let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.entity_spawned
            {
                f.call(
                    &mut r.store,
                    (dimension.into(), id, kind.into(), loaded_from_disk),
                )?;
            }
            Ok(false)
        });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn entity_untracked(&mut self, dimension: &str, id: i32, kind: &str) {
        self.behaviour_decision(BehaviourFamily::EntityUntracked, "", |r| {
            if Self::entity_family_enabled(&r.store.data().behaviour.world, kind, false)
                && let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.entity_untracked
            {
                f.call(&mut r.store, (dimension.into(), id, kind.into()))?;
            }
            Ok(false)
        });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn living_damaged(
        &mut self,
        dimension: &str,
        id: i32,
        kind: &str,
        attacker: Option<i32>,
        amount: f32,
        damage_type: &str,
    ) {
        if !amount.is_finite() || amount <= 0.0 {
            return;
        }
        self.behaviour_decision(BehaviourFamily::LivingDamaged, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.living_damaged
            {
                f.call(
                    &mut r.store,
                    (
                        dimension.into(),
                        id,
                        kind.into(),
                        attacker,
                        amount,
                        damage_type.into(),
                    ),
                )?;
            }
            Ok(false)
        });
    }
    /// Replacements chain in listener order. Cancel skips later mods.
    #[allow(clippy::too_many_arguments)]
    pub fn living_damage(
        &mut self,
        dimension: &str,
        id: i32,
        kind: &str,
        attacker: Option<i32>,
        amount: f32,
        damage_type: &str,
    ) -> Option<f32> {
        let mut amount = amount;
        let canceled = self.behaviour_decision(BehaviourFamily::LivingDamage, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.living_damage
            {
                let (decision,) = f.call(
                    &mut r.store,
                    (
                        dimension.into(),
                        id,
                        kind.into(),
                        attacker,
                        amount,
                        damage_type.into(),
                    ),
                )?;
                match decision {
                    DamageDecision::Cancel => return Ok(true),
                    DamageDecision::Replace(v) if v.is_finite() && v >= 0.0 => amount = v,
                    _ => {}
                }
            }
            Ok(false)
        });
        (!canceled).then_some(amount)
    }
    /// Edit the list in place; large vanilla inventories bypass the bounded guest ABI.
    pub fn entity_loot(
        &mut self,
        dimension: &str,
        id: i32,
        kind: &str,
        drops: &mut Vec<DeathStack>,
    ) {
        self.entity_loot_checked(dimension, id, kind, drops, |_| true);
    }
    /// The owning host validates registry membership and decodes component patches per edit.
    pub fn entity_loot_checked(
        &mut self,
        dimension: &str,
        id: i32,
        kind: &str,
        drops: &mut Vec<DeathStack>,
        valid_stack: impl Fn(&DeathStack) -> bool,
    ) {
        if drops.len() > 256 {
            return;
        }
        self.behaviour_decision(BehaviourFamily::EntityLoot, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.entity_loot
            {
                let (decision,) = f.call(
                    &mut r.store,
                    (dimension.into(), id, kind.into(), drops.clone()),
                )?;
                match decision {
                    LootDecision::Cancel => {
                        drops.clear();
                        return Ok(true);
                    }
                    LootDecision::Edit(edit) => {
                        apply_loot_edit(drops, edit, &valid_stack);
                    }
                    LootDecision::Allow => {}
                }
            }
            Ok(false)
        });
    }
}

fn apply_loot_edit(
    drops: &mut Vec<DeathStack>,
    edit: EntityLootEdit,
    valid_stack: &impl Fn(&DeathStack) -> bool,
) -> bool {
    if edit.removed.len() > 256
        || edit.appended.len() > 256
        || edit.appended.iter().any(|s| {
            !resource_id(&s.item)
                || !(1..=99).contains(&s.count)
                || s.components.as_ref().is_some_and(|c| c.len() > 512)
                || !valid_stack(s)
        })
    {
        return false;
    }
    let mut removed = [false; 256];
    for i in edit.removed {
        if let Some(slot) = removed.get_mut(i as usize) {
            *slot = true;
        }
    }
    let retained = drops
        .iter()
        .enumerate()
        .filter(|(i, _)| !removed[*i])
        .count();
    if retained + edit.appended.len() > 256 {
        return false;
    }
    let mut i = 0;
    drops.retain(|_| {
        let keep = !removed[i];
        i += 1;
        keep
    });
    drops.extend(edit.appended);
    true
}

#[cfg(test)]
mod entity_family_tests {
    use super::*;

    #[test]
    fn entity_families_require_their_own_opt_in_and_report_leave() {
        let mut config = WorldEventConfig::default();
        assert!(!Mods::entity_family_enabled(&config, "minecraft:tnt", true));
        config.tnt = true;
        assert!(Mods::entity_family_enabled(&config, "minecraft:tnt", true));
        assert!(Mods::entity_family_enabled(&config, "minecraft:tnt", false));
        assert!(!Mods::entity_family_enabled(
            &config,
            "minecraft:zombie",
            true
        ));
        config.projectiles = true;
        assert!(Mods::entity_family_enabled(
            &config,
            "minecraft:arrow",
            true
        ));
        assert!(!Mods::entity_family_enabled(
            &config,
            "minecraft:zombie",
            true
        ));
    }
}
