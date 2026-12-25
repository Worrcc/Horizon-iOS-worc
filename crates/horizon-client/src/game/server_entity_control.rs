//! API 122: the engine side of `server-entity-control`.
use super::{Game, lan::LanHost, server_mods::run::uuid_string};
use horizon_client::{
    entities::ItemEntity,
    mobs::{Damage, Who},
};
use horizon_core::geometry::Vec3;
use horizon_mods::{ControlPoint, DroppedItem, FoodEaten, Output, PlayerState, Snapshot};
use winit::keyboard::KeyCode;

/// Foods kept for the next tick, and dropped items listed in a snapshot.
const MAX_FOODS: usize = 256;
const MAX_ITEMS: usize = 4096;
/// The ids of the modifiers `Mods::player_modifiers` and `worn_modifiers` give.
const MODIFIERS: [&str; 2] = ["horizon:mod_modifier/", "horizon:wearables/"];

fn dropped_item(i: &ItemEntity) -> DroppedItem {
    let point = |v: Vec3| ControlPoint {
        x: v.x,
        y: v.y,
        z: v.z,
    };
    DroppedItem {
        id: i.id,
        item: i.stack.item.to_string(),
        count: i.stack.count,
        at: point(i.position),
        velocity: point(i.velocity),
        pickup_delay: i.pickup_delay.clamp(0, 32767) as u32,
        thrower: (i.thrower).map(|id| uuid_string(horizon_client::lan::playerdata::ints_uuid(id))),
    }
}

impl Game<'_> {
    /// The end of the acting server player's tick: what mods keep on them is
    /// put on their body, and what they are doing is noted for the next snapshot.
    pub(super) fn tick_entity_control(&mut self) {
        let Some(uuid) = self.lan_acting_uuid.map(uuid_string) else {
            return;
        };
        let mut wanted = self.mods.mods.player_modifiers(&uuid);
        if self.mods.mods.wants_wearables() {
            wanted.extend(self.mods.mods.worn_modifiers(&uuid));
        }
        let wants = self.mods.mods.wants_entity_control();
        let bonus = self.mods.mods.invulnerability_bonus(&uuid) as i32;
        let sneaking = self.keys.contains(&KeyCode::ShiftLeft);
        let (using_item, mount) = (self.using.is_some(), self.riding);
        let Some(p) = self.player.as_mut() else {
            return;
        };
        p.health.cooldown_bonus = bonus;
        // The body is the truth: a respawned one has none of them, and one a
        // stopped mod left is not wanted any more.
        let stale: Vec<(String, String)> = (p.attributes.instances())
            .flat_map(|(_, key, instance)| {
                (instance.modifiers().iter())
                    .filter(|m| MODIFIERS.iter().any(|p| m.id().starts_with(p)))
                    .map(|m| (key.name().to_owned(), m.id().to_owned()))
            })
            .filter(|(attribute, id)| {
                !(wanted.iter()).any(|w| w.attribute == *attribute && w.id == *id)
            })
            .collect();
        for (attribute, id) in stale {
            let _ = p.set_modifier(&attribute, &id, 0.0, "add_value", false);
        }
        for w in &wanted {
            let operation = horizon_client::lan::attributes::operation_named(w.operation);
            // Setting it again would send it again.
            let there = p.attributes.instances().any(|(_, key, instance)| {
                key.name() == w.attribute
                    && (instance.modifier(&w.id)).is_some_and(|m| {
                        m.amount() == w.amount && m.operation() as i32 == operation
                    })
            });
            if !there {
                let _ = p.set_modifier(&w.attribute, &w.id, w.amount, w.operation, true);
            }
        }
        if !wants {
            return;
        }
        let state = PlayerState {
            on_ground: p.ground.on_ground,
            sneaking,
            sprinting: p.sprinting,
            swimming: p.swimming,
            gliding: p.fall_flying,
            using_item,
            in_water: p.fluids.was_touching_water,
            under_water: p.fluids.was_eye_in_water,
            in_lava: p.is_in_lava(),
            air: p.air,
            riding: p.is_passenger || mount.is_some(),
            mount: mount.filter(|id| self.mobs.iter().any(|m| m.id == *id)),
        };
        self.mods.player_states.insert(uuid, state);
    }

    /// The acting player finished `item`, a food.
    pub(super) fn mod_food_eaten(&mut self, item: &str, nutrition: i32, saturation: f32) {
        if !self.mods.server
            || self.mods.foods_eaten.len() >= MAX_FOODS
            || !self.mods.mods.wants_entity_control()
        {
            return;
        }
        let Some(uuid) = self.lan_acting_uuid else {
            return;
        };
        self.mods.foods_eaten.push(FoodEaten {
            player: uuid_string(uuid),
            item: item.to_owned(),
            nutrition: nutrition.max(0) as u32,
            saturation,
        });
    }

    pub(super) fn entity_control_snapshot(&mut self, snapshot: &mut Snapshot) {
        (self.mods.player_states).retain(|id, _| snapshot.players.iter().any(|p| p.id == *id));
        snapshot.player_states = (self.mods.player_states.iter())
            .map(|(id, state)| (id.clone(), *state))
            .collect();
        let here = self.dim.id();
        snapshot.dropped_items = (self.dropped.iter())
            .map(|i| (here, i))
            .chain((self.levels.all_parked_items()).map(|(d, i)| (d.id(), i)))
            .take(MAX_ITEMS)
            .map(|(dimension, i)| (dimension.to_owned(), dropped_item(i)))
            .collect();
        let catalog = &self.motion.attributes;
        let names = (catalog.attributes())
            .filter(|(id, _)| catalog.default_base("minecraft:player", *id).is_some())
            .map(|(_, a)| a.name.to_string())
            .collect();
        snapshot.player_attributes = std::sync::Arc::new(names);
    }

    pub(super) fn apply_entity_control(&mut self, mut host: Option<&mut LanHost>, op: Output) {
        match op {
            Output::HurtMobAs {
                player,
                mob,
                amount,
                damage_type,
            } => {
                let mut hit = None;
                self.with_mod_player(host.as_deref_mut(), &player, |g| {
                    if g.mod_hurt_mob_as(&player, mob, amount, &damage_type) {
                        hit = g.lan_acting;
                    }
                });
                // As a guest's melee hit does: whom the mob fights back.
                if let Some(conn) = hit
                    && let Some(host) = host.or(self.lan.as_mut())
                {
                    host.mob_players.insert(mob, conn);
                }
            }
            Output::IgniteMob { mob, ticks } => {
                let mob = (self.mobs.iter_mut())
                    .chain(self.levels.all_parked_mobs_mut())
                    .find(|m| m.id == mob && m.alive() && !m.removed);
                if let Some(m) = mob.filter(|m| !m.kind.flags.fire_immune) {
                    m.ignite_for_ticks(ticks as i32);
                }
            }
            Output::PlayerLightning { player, at } => {
                self.with_mod_player(host, &player, |g| {
                    let block = at.map(|v| v.floor() as i32);
                    if !g.world.loaded(block[0], block[2])
                        || !g.lightning_strike_allowed(g.lan_acting_uuid, block, "command")
                    {
                        return;
                    }
                    g.spawn_bolt(at, false);
                    if let Some(bolt) = g.bolts.last_mut() {
                        bolt.cause = Some(g.lan_acting);
                    }
                });
            }
            Output::PushItem { item, velocity } => {
                let item = (self.dropped.iter_mut())
                    .chain(self.levels.all_parked_items_mut())
                    .find(|i| i.id == item);
                if let Some(i) = item {
                    i.velocity = Vec3::new(velocity[0], velocity[1], velocity[2]);
                    i.needs_sync = true;
                }
            }
            _ => {}
        }
    }

    /// `/damage <mob> <amount> <type> by <player>` for the player in place.
    fn mod_hurt_mob_as(&mut self, player: &str, mob: u32, amount: f32, ty: &str) -> bool {
        if self.health_resources.damage.id(ty).is_none() {
            log::warn!("Horizon: server mod hurt a mob with unknown damage type {ty}");
            return false;
        }
        let damage = Damage {
            kind: Self::damage_kind(ty),
            attacker: Some(Who::Player),
            from: (self.player.as_ref()).map(|p| [p.position.x, p.position.y, p.position.z]),
            attacker_species: None,
        };
        let hurt = self.command_damage_mob(mob, amount, damage);
        if hurt && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mob) {
            m.credit_last_mod_hurt(player);
        }
        hurt
    }
}

#[cfg(test)]
#[path = "server_entity_control_tests.rs"]
mod tests;
