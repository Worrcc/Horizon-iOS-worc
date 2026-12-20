//! API 95. Only server components granted server-mob-lifecycle bind this world.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "server-mob-lifecycle-host",
});
use exports::horizon::mods::server_mob_lifecycle::Guest;

impl Mods {
    pub fn wants_mob_lifecycle(&self) -> bool {
        self.entries.iter().any(|entry| {
            matches!(
                entry.run.as_ref().map(|r| &r.hooks),
                Some(Hooks::Server(m, _)) if m.mob_lifecycle.is_some()
            )
        })
    }

    // false, None and () all continue to the next listener.
    fn mob_lifecycle<T: Default + PartialEq>(
        &mut self,
        event: impl Fn(&Guest, &mut Store<State>) -> wasmtime::Result<T>,
    ) -> T {
        for i in 0..self.entries.len() {
            if !matches!(self.entries[i].run.as_ref().map(|r| &r.hooks),
                Some(Hooks::Server(m, _)) if m.mob_lifecycle.is_some())
            {
                continue;
            }
            let tick = self.snapshot.tick;
            if let Some(answer) = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &mut run.hooks else {
                    unreachable!()
                };
                if !channel_host::allowance(&mut m.mob_lifecycle_budget, tick, 256) {
                    return Err(wasmtime::Error::msg("server-mob-lifecycle budget exceeded"));
                }
                let hooks = m.mob_lifecycle.as_ref().unwrap();
                event(hooks.horizon_mods_server_mob_lifecycle(), &mut run.store)
            }) && answer != T::default()
            {
                return answer;
            }
        }
        T::default()
    }

    pub fn conversion(&mut self, entity: u32, from: &str, to: &str) -> bool {
        self.mob_lifecycle(|g, s| g.call_conversion(s, entity, from, to))
    }

    pub fn split(
        &mut self,
        entity: u32,
        kind: &str,
        size: i32,
        child_size: i32,
        count: u32,
    ) -> Option<u32> {
        self.mob_lifecycle(|g, s| {
            Ok(g.call_split(s, entity, kind, size, child_size, count)?
                .filter(|count| *count <= 64))
        })
    }

    pub fn despawn(&mut self, entity: u32, kind: &str) -> bool {
        self.mob_lifecycle(|g, s| g.call_despawn(s, entity, kind))
    }

    pub fn spawn_cluster_size(&mut self, kind: &str, pos: [i32; 3], proposed: u32) -> Option<u32> {
        self.mob_lifecycle(|g, s| {
            Ok(g.call_spawn_cluster_size(s, kind, pos.into(), proposed)?
                .filter(|count| *count <= 64))
        })
    }

    pub fn baby_spawn(&mut self, parent: u32, partner: u32, player: &str, kind: &str) -> bool {
        self.mob_lifecycle(|g, s| g.call_baby_spawn(s, parent, partner, player, kind))
    }

    pub fn animal_tame(&mut self, player: &str, entity: u32, kind: &str, item: &str) -> bool {
        self.mob_lifecycle(|g, s| g.call_animal_tame(s, player, entity, kind, item))
    }

    pub fn enderman_anger(&mut self, entity: u32, player: &str) -> bool {
        self.mob_lifecycle(|g, s| g.call_enderman_anger(s, entity, player))
    }

    pub fn armor_hurt(
        &mut self,
        entity: u32,
        kind: &str,
        slot: &str,
        item: &str,
        damage: i32,
    ) -> Option<i32> {
        self.mob_lifecycle(|g, s| {
            Ok(g.call_armor_hurt(s, entity, kind, slot, item, damage)?
                .filter(|damage| (0..=10_000).contains(damage)))
        })
    }

    pub fn equipment_drop_chance(
        &mut self,
        entity: u32,
        kind: &str,
        slot: &str,
        item: &str,
        chance: f32,
    ) -> Option<f32> {
        self.mob_lifecycle(|g, s| {
            Ok(
                g.call_equipment_drop_chance(s, entity, kind, slot, item, chance)?
                    .filter(|chance| chance.is_finite() && (0.0..=2.0).contains(chance)),
            )
        })
    }

    pub fn village_siege(&mut self, dimension: &str, player: &str, pos: [f64; 3]) -> bool {
        self.mob_lifecycle(|g, s| {
            g.call_village_siege(s, dimension, player, (pos[0], pos[1], pos[2]).into())
        })
    }

    pub fn custom_spawners(&mut self, kind: &str, pos: [i32; 3], count: i32) -> Option<i32> {
        self.mob_lifecycle(|g, s| {
            Ok(g.call_custom_spawners(s, kind, pos.into(), count)?
                .filter(|count| (0..=64).contains(count)))
        })
    }

    pub fn mob_griefing(&mut self, entity: u32, kind: &str, pos: [i32; 3], action: &str) -> bool {
        self.mob_lifecycle(|g, s| g.call_mob_griefing(s, entity, kind, pos.into(), action))
    }

    pub fn invulnerability_check(
        &mut self,
        entity: u32,
        kind: &str,
        source: &str,
        amount: f32,
    ) -> bool {
        self.mob_lifecycle(|g, s| g.call_invulnerability_check(s, entity, kind, source, amount))
    }

    pub fn item_expire(
        &mut self,
        entity: u32,
        item: &str,
        count: u32,
        extra_life: i32,
    ) -> Option<i32> {
        self.mob_lifecycle(|g, s| {
            Ok(g.call_item_expire(s, entity, item, count, extra_life)?
                .filter(|extra| (0..=32_766).contains(extra)))
        })
    }
}
