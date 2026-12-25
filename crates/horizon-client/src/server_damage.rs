//! Server tick scope shared by gameplay and the lower-level living entity simulation.
use horizon_mods::{Mods, ServerPlayer};
use std::cell::{Cell, RefCell};

thread_local! {
    static TICK: Cell<bool> = const { Cell::new(false) };
    static CURRENT: RefCell<Option<(Mods, String, Option<(i32, ServerPlayer)>)>> = const { RefCell::new(None) };
}
pub struct TickScope(bool);
pub fn tick_scope(enabled: bool) -> TickScope {
    TickScope(TICK.replace(enabled))
}
impl Drop for TickScope {
    fn drop(&mut self) {
        TICK.set(self.0);
    }
}
pub fn available() -> bool {
    TICK.get() && CURRENT.with(|slot| slot.try_borrow().is_ok_and(|current| current.is_none()))
}
/// Mob AI borrows the game immutably while the tick owns the mod runtime here.
pub fn world_event(tick: u64, event: horizon_mods::WorldEvent) -> horizon_mods::WorldDecision {
    CURRENT.with(|slot| {
        if let Ok(mut current) = slot.try_borrow_mut()
            && let Some((mods, dimension, _)) = current.as_mut()
        {
            return mods.world_event(tick, dimension, event);
        }
        horizon_mods::WorldDecision::Allow
    })
}
pub struct Scope(bool);
pub fn enter(mods: Mods, dimension: String, player: Option<(i32, ServerPlayer)>) -> Scope {
    CURRENT.with(|slot| *slot.borrow_mut() = Some((mods, dimension, player)));
    Scope(true)
}
impl Scope {
    pub fn finish(mut self) -> Mods {
        self.0 = false;
        CURRENT.with(|slot| {
            slot.borrow_mut()
                .take()
                .map(|(mods, _, _)| mods)
                .unwrap_or_default()
        })
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        if self.0 {
            CURRENT.with(|slot| {
                slot.borrow_mut().take();
            });
        }
    }
}
pub fn apply(amount: &mut f32, decision: Option<f32>) -> bool {
    match decision {
        Some(value) => {
            *amount = value;
            false
        }
        None => true,
    }
}
pub fn hurt(entity: i32, kind: &str, causing: i32, source: &str, amount: &mut f32) -> bool {
    if !TICK.get() {
        return false;
    }
    CURRENT.with(|slot| {
        let Ok(mut current) = slot.try_borrow_mut() else {
            log::warn!("Horizon: recursive WASM player-damage hook; allowing");
            return false;
        };
        let Some((mods, dimension, player)) = current.as_mut() else {
            return false;
        };
        if mods.invulnerability_check(entity as u32, kind, source, *amount) {
            return true;
        }
        let attacker = (causing != 0).then_some(causing);
        if let Some((target, player)) = player
            && *target == entity
        {
            let decision = mods.player_damage(player, attacker, *amount, source);
            if apply(amount, decision) {
                return true;
            }
        }
        let decision = mods.living_damage(dimension, entity, kind, attacker, *amount, source);
        apply(amount, decision)
    })
}
pub fn damaged(entity: i32, kind: &str, causing: i32, source: &str, amount: f32) {
    if !TICK.get() || amount <= 0.0 {
        return;
    }
    CURRENT.with(|slot| {
        if let Ok(mut current) = slot.try_borrow_mut()
            && let Some((mods, dimension, _)) = current.as_mut()
        {
            mods.living_damaged(
                dimension,
                entity,
                kind,
                (causing != 0).then_some(causing),
                amount,
                source,
            );
        }
    });
}
/// The runtime stays owned by the active server damage scope. Nested calls fail open.
pub fn living<T>(call: impl FnOnce(&mut Mods, &str) -> T) -> Option<T> {
    if !TICK.get() {
        return None;
    }
    CURRENT.with(|slot| {
        let mut current = slot.try_borrow_mut().ok()?;
        let (mods, dimension, _) = current.as_mut()?;
        Some(call(mods, dimension))
    })
}

/// API 121: whether mods let `entity` turn the farmland at `pos` to dirt.
pub fn may_trample(entity: i32, kind: &str, block: &str, pos: [i32; 3], distance: f64) -> bool {
    CURRENT.with(|slot| {
        if let Ok(mut current) = slot.try_borrow_mut()
            && let Some((mods, dimension, player)) = current.as_mut()
            && mods.wants_block_actions()
        {
            let player = player
                .as_ref()
                .filter(|(id, _)| *id == entity)
                .map(|(_, player)| player.name.clone());
            return mods.farmland_trample(&horizon_mods::Trample {
                entity_id: entity,
                entity_type: kind.into(),
                player,
                dimension: dimension.clone(),
                pos: pos.into(),
                block: block.into(),
                fall_distance: distance,
            });
        }
        true
    })
}

pub fn heal(entity: u32, kind: &str, amount: &mut f32) -> bool {
    living(|mods, dim| {
        apply(
            amount,
            mods.living_healing(dim, entity as i32, kind, *amount),
        )
    })
    .unwrap_or(false)
}

pub fn fall(entity: u32, kind: &str, distance: &mut f64) -> bool {
    let original = *distance as f32;
    match living(|mods, dim| mods.living_falling(dim, entity as i32, kind, original)) {
        Some(None) => true,
        Some(Some(value)) if value != original => {
            *distance = f64::from(value);
            false
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "../../../fixtures/ports/living88/test_support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        breathing::{Breath, drown},
        mobs::{Damage, DamageKind, Mob, sensor_scan_tests::kind},
    };
    use horizon_core::geometry::Vec3;
    use horizon_mods::{Output, Package, Runs, Status, manifest::componentize};
    use std::{fs, sync::Arc};

    #[test]
    fn living88_engine_applies_decisions_and_discards_trapped_outputs() {
        let fixture = "fixtures/ports/living88";
        let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
        let manifest =
            fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml"))
                .unwrap();
        let path = std::env::temp_dir().join(format!("living-engine-{}.hmod", std::process::id()));
        fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
        let mut mods = Mods::load_for(
            Runs::Server,
            std::slice::from_ref(&path),
            |_| true,
            |_| false,
        );
        fs::remove_file(path).unwrap();
        assert_eq!(mods.entries()[0].status, Status::Running);
        assert!(mods.wants_living(|c| c.knockback && c.falling && c.healing));
        mods.drain();
        let _tick = tick_scope(true);
        let scope = enter(mods, "minecraft:overworld".into(), None);
        let mut mob = Mob::new(17, kind(), Vec3::ZERO, 0.);
        mob.health = 4.;
        let hit = Damage::of(DamageKind::Generic);
        Arc::make_mut(&mut mob.kind).id = "minecraft:cancel".into();
        mob.knockback(0.4, 1., 0., &hit);
        assert_eq!(mob.velocity, Vec3::ZERO);
        mob.heal(3.);
        assert_eq!(mob.health, 4.);
        Arc::make_mut(&mut mob.kind).id = "minecraft:replace".into();
        mob.heal(3.);
        mob.cause_fall_damage_from(12., 1., &mut Vec::new());
        assert_eq!(mob.health, 5.);
        mob.add_effect("speed", 1, 0);
        crate::mobs::ai::tick_effects(&mut mob, None);
        assert!(!mob.has_effect("minecraft:speed"));
        mob.add_effect("weakness", 60, 0);
        mob.add_effect("slowness", 60, 0);
        assert!(mob.remove_effects(Some("minecraft:weakness")));
        assert!(!mob.remove_effects(Some("minecraft:weakness")));
        assert!(mob.has_effect("minecraft:slowness"));
        assert!(mob.remove_effects(None));
        assert!(!mob.has_effect("minecraft:slowness"));
        mob.extra.off_hand = Some("minecraft:totem_of_undying".into());
        assert!(mob.damage(1000., hit));
        assert_eq!(mob.health, 1.);
        assert!(mob.extra.off_hand.is_none());
        let breath = Breath {
            can_breathe: false,
            consume: 1,
            refill: 0,
        };
        let mut air = -19;
        assert!(drown(17, &mob.kind.id, &mut air, breath, true).is_some());
        assert_eq!(air, 0);
        Arc::make_mut(&mut mob.kind).id = "minecraft:trap".into();
        mob.knockback(0.4, 1., 0., &hit);
        assert!(mob.velocity.x < 0.);
        let outputs = scope.finish().drain();
        let messages: Vec<_> = outputs
            .iter()
            .filter_map(|o| match o {
                Output::Broadcast { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            messages
                .contains(&"living88 breathe minecraft:overworld 17 minecraft:replace 0/300 true")
        );
        assert!(messages.contains(&"living88 mob-effect-changed minecraft:overworld 17 minecraft:replace minecraft:speed true"));
        assert!(messages.contains(&"living88 mob-effect-changed minecraft:overworld 17 minecraft:replace minecraft:speed false"));
        for effect in ["weakness", "slowness"] {
            let removed = format!(
                "living88 mob-effect-changed minecraft:overworld 17 minecraft:replace minecraft:{effect} false"
            );
            assert_eq!(messages.iter().filter(|m| **m == removed).count(), 1);
        }
        assert!(messages.contains(&"living88 totem-used minecraft:overworld 17 minecraft:replace minecraft:totem_of_undying"));
        assert!(!messages.contains(&"trap output"));
        assert!(outputs.iter().any(|o| matches!(o, Output::Stopped { .. })));
    }
    #[test]
    fn server_mod_damage_maps_allow_cancel_and_replace() {
        let mut amount = 8.;
        assert!(!apply(&mut amount, Some(8.)));
        assert_eq!(amount, 8.);
        assert!(apply(&mut amount, None));
        assert_eq!(amount, 8.);
        assert!(!apply(&mut amount, Some(3.)));
        assert_eq!(amount, 3.);
    }
    #[test]
    fn server_mod_damage_reentrant_access_fails_open() {
        let _tick = tick_scope(true);
        let mut amount = 8.;
        CURRENT.with(|slot| {
            let _held = slot.borrow_mut();
            assert!(!available());
            assert!(!hurt(
                42,
                "minecraft:player",
                7,
                "minecraft:magic",
                &mut amount
            ));
        });
        assert_eq!(amount, 8.);
    }
    #[test]
    fn server_mod_damage_unset_scope_allows_and_tick_scope_restores() {
        let mut amount = 8.;
        assert!(!hurt(
            42,
            "minecraft:player",
            0,
            "minecraft:fall",
            &mut amount
        ));
        {
            let _tick = tick_scope(true);
            assert!(available());
            assert!(!hurt(
                42,
                "minecraft:player",
                7,
                "minecraft:magic",
                &mut amount
            ));
        }
        assert!(!available());
        assert_eq!(amount, 8.);
    }
}
