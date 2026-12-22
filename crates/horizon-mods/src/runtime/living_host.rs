//! API 88: capability-gated living-entity combat events.
//!
//! `living-hooks.subscribe(config)` selects the knockback, fall, heal,
//! breathe, shield, totem, equipment, mob-effect, critical, sweep, arrow,
//! projectile and target families. Veto callbacks (`knockback`, `falling`,
//! `healing`, `shield-block`, `critical-hit`, `sweep-attack`,
//! `projectile-impact`, `target-changed`) run in load order: the first
//! `cancel` stops the combat step and later mods, and `replace(f32)` rewrites
//! the fall distance or heal amount. A trap or fuel overrun fails open: the
//! step proceeds as vanilla, only that mod stops and its outputs are discarded.
//! Observe callbacks are trap-isolated the same way.
//!
//! Each family has its own per-tick budget, and the mod keeps running past it.
//! The world decides how many calls most families get: the rest are skipped.
//! Players can flood `knockback`, `critical-hit`, `sweep-attack` and
//! `projectile-impact`, so those are cancelled past the budget instead.
use super::server_callbacks::ServerCallbacks;
use super::*;
use living_bindings::exports::horizon::mods::living_events::{
    AmountDecision, Decision as LivingDecision,
};

/// Callbacks accepted per mod per tick, by family.
pub const LIVING_CALLS_PER_TICK: usize = 256;
/// `breathe` runs for every loaded living entity every tick.
pub const BREATHE_CALLS_PER_TICK: usize = 8192;
/// The `breathe` family's index in [`LivingConfig::family`].
const BREATHE: usize = 3;
/// One mod's calls so far this tick, by family.
pub(super) type LivingBudgets = [(Option<u64>, usize); 13];

/// The selected living-event families.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LivingConfig {
    pub knockback: bool,
    pub falling: bool,
    pub healing: bool,
    pub breathe: bool,
    pub shield: bool,
    pub totem: bool,
    pub equipment: bool,
    pub mob_effects: bool,
    pub critical: bool,
    pub sweep: bool,
    pub arrows: bool,
    pub projectiles: bool,
    pub target: bool,
}

impl LivingConfig {
    /// Whether the callback family `i` (see [`Self::selected`]) is subscribed.
    fn family(&self, i: usize) -> bool {
        match i {
            0 => self.knockback,
            1 => self.falling,
            2 => self.healing,
            3 => self.breathe,
            4 => self.shield,
            5 => self.totem,
            6 => self.equipment,
            7 => self.mob_effects,
            8 => self.critical,
            9 => self.sweep,
            10 => self.arrows,
            11 => self.projectiles,
            12 => self.target,
            _ => false,
        }
    }
    /// Whether any of the families is subscribed; missing exports stay silent.
    fn subscribed(&self, families: &[usize]) -> bool {
        families.iter().any(|&f| self.family(f))
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    living_bindings::horizon::mods::living_hooks::add_to_linker::<State, HasSelf<State>>(
        linker,
        |s| s,
    )
}

impl living_bindings::horizon::mods::living_hooks::Host for State {
    fn subscribe(&mut self, config: living_bindings::horizon::mods::living_hooks::LivingConfig) {
        if self.server && self.living_allowed {
            self.living_subscriptions = LivingConfig {
                knockback: config.knockback,
                falling: config.falling,
                healing: config.healing,
                breathe: config.breathe,
                shield: config.shield,
                totem: config.totem,
                equipment: config.equipment,
                mob_effects: config.mob_effects,
                critical: config.critical,
                sweep: config.sweep,
                arrows: config.arrows,
                projectiles: config.projectiles,
                target: config.target,
            };
        }
    }
}

impl Mods {
    /// Avoid collecting engine state when no running server mod requested it.
    pub fn wants_living(&self, selected: impl Fn(&LivingConfig) -> bool) -> bool {
        self.entries.iter().any(|entry| {
            entry.run.as_ref().is_some_and(|run| {
                let state = run.store.data();
                state.server && state.living_allowed && selected(&state.living_subscriptions)
            })
        })
    }

    fn living_eligible(run: &Running, families: &[usize]) -> bool {
        let s = run.store.data();
        if !s.server || !s.living_allowed {
            return false;
        }
        if !s.living_subscriptions.subscribed(families) {
            return false;
        }
        let Hooks::Server(m, _) = &run.hooks else {
            return false;
        };
        m.living_knockback.is_some()
            || m.living_falling.is_some()
            || m.living_healing.is_some()
            || m.living_breathe.is_some()
            || m.living_shield_block.is_some()
            || m.living_totem_used.is_some()
            || m.living_equipment_changed.is_some()
            || m.living_mob_effect_changed.is_some()
            || m.living_critical_hit.is_some()
            || m.living_sweep_attack.is_some()
            || m.living_arrow_nocked.is_some()
            || m.living_arrow_loosed.is_some()
            || m.living_projectile_impact.is_some()
            || m.living_target_changed.is_some()
    }

    fn take_living_stopped_only(&mut self, output_start: usize) {
        let stopped = self
            .out
            .drain(output_start..)
            .filter(|o| matches!(o, Output::Stopped { .. }))
            .collect::<Vec<_>>();
        self.out.extend(stopped);
    }

    /// Consume one callback from the mod's per-tick budget for `family`.
    fn living_budget_ok(&mut self, i: usize, family: usize) -> bool {
        let tick = self.snapshot.tick;
        let limit = if family == BREATHE {
            BREATHE_CALLS_PER_TICK
        } else {
            LIVING_CALLS_PER_TICK
        };
        self.entries[i].run.as_mut().is_some_and(|run| {
            let budget = &mut run.store.data_mut().living_budget[family];
            channel_host::allowance(budget, tick, limit)
        })
    }

    /// Forget per-tick living budgets (called when leaving a world).
    pub fn clear_living(&mut self) {
        for entry in &mut self.entries {
            if let Some(run) = entry.run.as_mut() {
                run.store.data_mut().living_budget = Default::default();
            }
        }
    }

    /// A living entity is about to take its hurt knockback. Returns false
    /// when a subscribed mod cancelled it (no knockback this hit).
    pub fn living_knockback(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        attacker: Option<i32>,
        strength: f32,
    ) -> bool {
        let families = [0];
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::living_eligible(r, &families) {
                continue;
            }
            let output_start = self.out.len();
            if !self.living_budget_ok(i, families[0]) {
                return false;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(LivingDecision::Allow);
                };
                let Some(f) = m.living_knockback else {
                    return Ok(LivingDecision::Allow);
                };
                let (decision,) = f.call(
                    &mut run.store,
                    (
                        dimension.to_owned(),
                        entity,
                        kind.to_owned(),
                        attacker,
                        strength,
                    ),
                )?;
                Ok(decision)
            });
            match result {
                None => {
                    self.take_living_stopped_only(output_start);
                }
                Some(LivingDecision::Allow) => {}
                Some(LivingDecision::Cancel) => return false,
            }
        }
        true
    }

    /// A living entity is about to take fall damage. None cancels the damage;
    /// Some holds the (possibly replaced) distance. Invalid replacements allow.
    pub fn living_falling(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        distance: f32,
    ) -> Option<f32> {
        let families = [1];
        let mut distance = distance;
        let canceled = self.family_walk(&families, |m, store| {
            let Some(f) = m.living_falling else {
                return Ok(LivingStep::Allow);
            };
            let (decision,) = f.call(
                store,
                (dimension.to_owned(), entity, kind.to_owned(), distance),
            )?;
            match decision {
                AmountDecision::Cancel => return Ok(LivingStep::Cancel),
                AmountDecision::Replace(v) if v.is_finite() && v >= 0.0 => distance = v,
                _ => {}
            }
            Ok(LivingStep::Allow)
        });
        (!canceled).then_some(distance)
    }

    /// A living entity is about to heal. Same contract as [`Self::living_falling`].
    pub fn living_healing(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        amount: f32,
    ) -> Option<f32> {
        let families = [2];
        let mut amount = amount;
        let canceled = self.family_walk(&families, |m, store| {
            let Some(f) = m.living_healing else {
                return Ok(LivingStep::Allow);
            };
            let (decision,) = f.call(
                store,
                (dimension.to_owned(), entity, kind.to_owned(), amount),
            )?;
            match decision {
                AmountDecision::Cancel => return Ok(LivingStep::Cancel),
                AmountDecision::Replace(v) if v.is_finite() && v >= 0.0 => amount = v,
                _ => {}
            }
            Ok(LivingStep::Allow)
        });
        (!canceled).then_some(amount)
    }

    /// Observe a living entity's air supply tick.
    pub fn living_breathe(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        air: i32,
        max_air: i32,
        drowning: bool,
    ) {
        let families = [3];
        self.family_observe(&families, |m, store| {
            if let Some(f) = m.living_breathe {
                f.call(
                    store,
                    (
                        dimension.to_owned(),
                        entity,
                        kind.to_owned(),
                        air,
                        max_air,
                        drowning,
                    ),
                )?;
            }
            Ok(())
        });
    }

    /// A shield absorbed `blocked` damage. Returns false when a mod pierced
    /// the block (vanilla continues without the block's effects).
    pub fn living_shield_block(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        attacker: Option<i32>,
        blocked: f32,
    ) -> bool {
        let families = [4];
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::living_eligible(r, &families) {
                continue;
            }
            let output_start = self.out.len();
            if !self.living_budget_ok(i, families[0]) {
                continue;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(LivingDecision::Allow);
                };
                let Some(f) = m.living_shield_block else {
                    return Ok(LivingDecision::Allow);
                };
                let (decision,) = f.call(
                    &mut run.store,
                    (
                        dimension.to_owned(),
                        entity,
                        kind.to_owned(),
                        attacker,
                        blocked,
                    ),
                )?;
                Ok(decision)
            });
            match result {
                None => {
                    self.take_living_stopped_only(output_start);
                }
                Some(LivingDecision::Allow) => {}
                Some(LivingDecision::Cancel) => return false,
            }
        }
        true
    }

    /// Observe a totem of undying saving a dying entity.
    pub fn living_totem_used(&mut self, dimension: &str, entity: i32, kind: &str, item: &str) {
        let families = [5];
        self.family_observe(&families, |m, store| {
            if let Some(f) = m.living_totem_used {
                f.call(
                    store,
                    (
                        dimension.to_owned(),
                        entity,
                        kind.to_owned(),
                        item.to_owned(),
                    ),
                )?;
            }
            Ok(())
        });
    }

    /// Observe a living entity's equipment slot change.
    pub fn living_equipment_changed(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        slot: &str,
        previous: &str,
        current: &str,
    ) {
        let families = [6];
        self.family_observe(&families, |m, store| {
            if let Some(f) = m.living_equipment_changed {
                f.call(
                    store,
                    (
                        dimension.to_owned(),
                        entity,
                        kind.to_owned(),
                        slot.to_owned(),
                        previous.to_owned(),
                        current.to_owned(),
                    ),
                )?;
            }
            Ok(())
        });
    }

    /// Observe a mob effect being added to, or expiring or being removed
    /// from, a living entity.
    pub fn living_mob_effect_changed(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        effect: &str,
        added: bool,
    ) {
        let families = [7];
        self.family_observe(&families, |m, store| {
            if let Some(f) = m.living_mob_effect_changed {
                f.call(
                    store,
                    (
                        dimension.to_owned(),
                        entity,
                        kind.to_owned(),
                        effect.to_owned(),
                        added,
                    ),
                )?;
            }
            Ok(())
        });
    }

    /// A hit is about to become a critical hit. Returns false when a mod
    /// made it a normal hit.
    pub fn living_critical_hit(
        &mut self,
        dimension: &str,
        attacker: Option<i32>,
        entity: i32,
        kind: &str,
    ) -> bool {
        let families = [8];
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::living_eligible(r, &families) {
                continue;
            }
            let output_start = self.out.len();
            if !self.living_budget_ok(i, families[0]) {
                return false;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(LivingDecision::Allow);
                };
                let Some(f) = m.living_critical_hit else {
                    return Ok(LivingDecision::Allow);
                };
                let (decision,) = f.call(
                    &mut run.store,
                    (dimension.to_owned(), attacker, entity, kind.to_owned()),
                )?;
                Ok(decision)
            });
            match result {
                None => {
                    self.take_living_stopped_only(output_start);
                }
                Some(LivingDecision::Allow) => {}
                Some(LivingDecision::Cancel) => return false,
            }
        }
        true
    }

    /// A hit is about to sweep. Returns false when a mod suppressed the sweep.
    pub fn living_sweep_attack(
        &mut self,
        dimension: &str,
        attacker: Option<i32>,
        entity: i32,
        kind: &str,
    ) -> bool {
        let families = [9];
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::living_eligible(r, &families) {
                continue;
            }
            let output_start = self.out.len();
            if !self.living_budget_ok(i, families[0]) {
                return false;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(LivingDecision::Allow);
                };
                let Some(f) = m.living_sweep_attack else {
                    return Ok(LivingDecision::Allow);
                };
                let (decision,) = f.call(
                    &mut run.store,
                    (dimension.to_owned(), attacker, entity, kind.to_owned()),
                )?;
                Ok(decision)
            });
            match result {
                None => {
                    self.take_living_stopped_only(output_start);
                }
                Some(LivingDecision::Allow) => {}
                Some(LivingDecision::Cancel) => return false,
            }
        }
        true
    }

    /// Observe a player drawing a bow (or crossbow loading).
    pub fn living_arrow_nocked(&mut self, player: &str, item: &str) {
        let families = [10];
        self.family_observe(&families, |m, store| {
            if let Some(f) = m.living_arrow_nocked {
                f.call(store, (player.to_owned(), item.to_owned()))?;
            }
            Ok(())
        });
    }

    /// Observe a released bow shot; `power` is 0..1 of the charged shot.
    pub fn living_arrow_loosed(&mut self, player: &str, item: &str, power: f32) {
        let families = [10];
        self.family_observe(&families, |m, store| {
            if let Some(f) = m.living_arrow_loosed {
                f.call(store, (player.to_owned(), item.to_owned(), power))?;
            }
            Ok(())
        });
    }

    /// A projectile is about to hit an entity or a block. Returns false when
    /// a mod ignored the hit (the projectile keeps flying).
    pub fn living_projectile_impact(
        &mut self,
        dimension: &str,
        projectile: i32,
        kind: &str,
        hit_entity: Option<i32>,
        hit_block: Option<(i32, i32, i32)>,
    ) -> bool {
        let families = [11];
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::living_eligible(r, &families) {
                continue;
            }
            let output_start = self.out.len();
            if !self.living_budget_ok(i, families[0]) {
                return false;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(LivingDecision::Allow);
                };
                let Some(f) = m.living_projectile_impact else {
                    return Ok(LivingDecision::Allow);
                };
                let (decision,) = f.call(
                    &mut run.store,
                    (
                        dimension.to_owned(),
                        projectile,
                        kind.to_owned(),
                        hit_entity,
                        hit_block,
                    ),
                )?;
                Ok(decision)
            });
            match result {
                None => {
                    self.take_living_stopped_only(output_start);
                }
                Some(LivingDecision::Allow) => {}
                Some(LivingDecision::Cancel) => return false,
            }
        }
        true
    }

    /// A mob's attack target changed. Returns false when a mod kept the
    /// previous target.
    pub fn living_target_changed(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        previous: Option<i32>,
        to: Option<i32>,
    ) -> bool {
        let families = [12];
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::living_eligible(r, &families) {
                continue;
            }
            let output_start = self.out.len();
            if !self.living_budget_ok(i, families[0]) {
                continue;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(LivingDecision::Allow);
                };
                let Some(f) = m.living_target_changed else {
                    return Ok(LivingDecision::Allow);
                };
                let (decision,) = f.call(
                    &mut run.store,
                    (dimension.to_owned(), entity, kind.to_owned(), previous, to),
                )?;
                Ok(decision)
            });
            match result {
                None => {
                    self.take_living_stopped_only(output_start);
                }
                Some(LivingDecision::Allow) => {}
                Some(LivingDecision::Cancel) => return false,
            }
        }
        true
    }

    /// One veto step over every mod subscribed to `families`.
    fn family_walk(
        &mut self,
        families: &[usize],
        mut step: impl FnMut(&ServerCallbacks, &mut Store<State>) -> wasmtime::Result<LivingStep>,
    ) -> bool {
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::living_eligible(r, families) {
                continue;
            }
            let output_start = self.out.len();
            if !self.living_budget_ok(i, families[0]) {
                continue;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(LivingStep::Allow);
                };
                step(m, &mut run.store)
            });
            match result {
                None => {
                    self.take_living_stopped_only(output_start);
                }
                Some(LivingStep::Cancel) => return true,
                Some(LivingStep::Allow) => {}
            }
        }
        false
    }

    /// Observe over every mod subscribed to `families`; a trap stops only
    /// that mod and discards its outputs.
    fn family_observe(
        &mut self,
        families: &[usize],
        observe: impl Fn(&ServerCallbacks, &mut Store<State>) -> wasmtime::Result<()>,
    ) {
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::living_eligible(r, families) {
                continue;
            }
            let output_start = self.out.len();
            if !self.living_budget_ok(i, families[0]) {
                continue;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(());
                };
                observe(m, &mut run.store)
            });
            if result.is_none() {
                self.take_living_stopped_only(output_start);
            }
        }
    }
}

enum LivingStep {
    Allow,
    Cancel,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_lookup_covers_every_subscription_flag() {
        let all = LivingConfig {
            knockback: true,
            falling: true,
            healing: true,
            breathe: true,
            shield: true,
            totem: true,
            equipment: true,
            mob_effects: true,
            critical: true,
            sweep: true,
            arrows: true,
            projectiles: true,
            target: true,
        };
        for i in 0..13 {
            assert!(all.family(i), "family {i} not mapped");
        }
        assert!(!LivingConfig::default().family(0));
    }

    #[test]
    fn subscribe_requires_server_capability_and_server() {
        let mut s = super::entity_tests::state();
        use living_bindings::horizon::mods::living_hooks::Host;
        let empty = living_bindings::horizon::mods::living_hooks::LivingConfig {
            knockback: false,
            falling: false,
            healing: false,
            breathe: false,
            shield: false,
            totem: false,
            equipment: false,
            mob_effects: false,
            critical: false,
            sweep: false,
            arrows: false,
            projectiles: false,
            target: false,
        };
        let full = living_bindings::horizon::mods::living_hooks::LivingConfig {
            knockback: true,
            falling: true,
            healing: true,
            breathe: true,
            shield: true,
            totem: true,
            equipment: true,
            mob_effects: true,
            critical: true,
            sweep: true,
            arrows: true,
            projectiles: true,
            target: true,
        };
        Host::subscribe(&mut s, full);
        assert_eq!(s.living_subscriptions, LivingConfig::default());
        s.server = true;
        Host::subscribe(&mut s, full);
        assert_eq!(s.living_subscriptions, LivingConfig::default());
        s.living_allowed = true;
        let two = living_bindings::horizon::mods::living_hooks::LivingConfig {
            knockback: true,
            falling: true,
            ..empty
        };
        Host::subscribe(&mut s, two);
        assert_eq!(
            s.living_subscriptions,
            LivingConfig {
                knockback: true,
                falling: true,
                ..LivingConfig::default()
            }
        );
        Host::subscribe(&mut s, full);
        assert_eq!(
            s.living_subscriptions,
            LivingConfig {
                knockback: true,
                falling: true,
                healing: true,
                breathe: true,
                shield: true,
                totem: true,
                equipment: true,
                mob_effects: true,
                critical: true,
                sweep: true,
                arrows: true,
                projectiles: true,
                target: true,
            }
        );
    }
}
