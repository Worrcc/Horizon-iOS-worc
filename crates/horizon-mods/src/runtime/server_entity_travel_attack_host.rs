//! API 99: capability-gated server entity travel, attack, tick, spawn and
//! block-entity tick hooks, plus mod-owned villager roles and shared item
//! prototypes. Decisions run in load order with a per-mod per-tick budget
//! (per player for attacks, which a client can trigger); a trap or overrun
//! discards that mod's outputs and fails open, and an attack past its player's
//! allowance is refused while the mod keeps running.
use super::server_callbacks::ServerCallbacks;
use super::*;
use std::collections::BTreeMap;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "server-entity-travel-attack-host",
});

pub use exports::horizon::mods::server_entity_travel_attack_events::{
    Decision as EntityDecision, TravelDecision,
};
use horizon::mods::server_entity_travel_attack as wit;

/// Attack callbacks accepted per mod per tick and per player: attacking is a
/// client's doing, so one player's flood spends only their own allowance and
/// the call past it is refused, the mod keeps running.
pub const ENTITY_TRAVEL_ATTACK_CALLS_PER_TICK: usize = 256;
/// Travel and spawn callbacks accepted per mod per tick, each counted alone.
/// The world, not a player, decides how many there are: the rest are skipped.
pub const ENTITY_TRAVEL_SPAWN_CALLS_PER_TICK: usize = 1024;
/// Entity tick (pre and post together) and block-entity tick callbacks
/// accepted per mod per tick, each counted alone: the rest are skipped.
pub const ENTITY_TICK_CALLS_PER_TICK: usize = 8192;

/// The callbacks that share one per-tick budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Budget {
    Attack,
    Travel,
    Spawn,
    EntityTick,
    BlockEntityTick,
}

impl Budget {
    fn limit(self) -> usize {
        match self {
            Self::Attack => ENTITY_TRAVEL_ATTACK_CALLS_PER_TICK,
            Self::Travel | Self::Spawn => ENTITY_TRAVEL_SPAWN_CALLS_PER_TICK,
            Self::EntityTick | Self::BlockEntityTick => ENTITY_TICK_CALLS_PER_TICK,
        }
    }
}

/// One mod's calls so far this tick, by [`Budget`].
pub(super) type EntityBudgets = [(Option<u64>, usize); 5];
/// Callbacks so far this tick, by callback and player: one player's flood
/// spends only that player's own allowance.
pub(super) type PlayerBudget = (Option<u64>, HashMap<(&'static str, String), usize>);
pub(super) fn player_allowance(
    budget: &mut PlayerBudget,
    callback: &'static str,
    player: &str,
    tick: u64,
    limit: usize,
) -> bool {
    if budget.0 != Some(tick) {
        budget.0 = Some(tick);
        budget.1.clear();
    }
    let used = budget.1.entry((callback, player.to_owned())).or_default();
    *used += 1;
    *used <= limit
}
/// Most villager roles one mod may register.
pub const ENTITY_TRAVEL_ATTACK_ROLES: usize = 64;
/// Most item prototypes one mod may register.
pub const ENTITY_TRAVEL_ATTACK_PROTOTYPES: usize = 256;
/// Largest optional component patch carried by one prototype.
pub const ENTITY_TRAVEL_ATTACK_COMPONENTS: usize = 4096;

/// The selected event families.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EntitySubscriptions {
    pub attack: bool,
    pub travel: bool,
    pub tick_pre: bool,
    pub tick_post: bool,
    pub finalize_spawn: bool,
    pub mob_spawn: bool,
    pub block_entity_tick: bool,
}

/// A registered custom villager role with its owning mod.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VillagerRoleInfo {
    pub owner: String,
    pub id: String,
    pub name: String,
    pub work_block: String,
    pub biome: String,
}

/// A registered shared item prototype with its owning mod.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemPrototypeInfo {
    pub owner: String,
    pub id: String,
    pub item: String,
    pub components: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct EntityTravelAttackRegistry {
    roles: BTreeMap<String, (String, VillagerRoleInfo)>,
    prototypes: BTreeMap<String, (String, ItemPrototypeInfo)>,
    /// The engine has the registrations as they are now.
    taken: bool,
}

pub(super) type EntityTravelAttackRegistrySlot = Arc<Mutex<EntityTravelAttackRegistry>>;

#[cfg(test)]
impl EntityTravelAttackRegistry {
    pub(super) fn seed_for_test(&mut self, owner: &str, id: &str) {
        let role = VillagerRoleInfo {
            owner: owner.into(),
            id: id.into(),
            name: "role".into(),
            work_block: "minecraft:barrel".into(),
            biome: "minecraft:plains".into(),
        };
        self.insert_role(owner, role).unwrap();
    }
}

impl EntityTravelAttackRegistry {
    fn insert_role(&mut self, owner: &str, role: VillagerRoleInfo) -> Result<(), String> {
        if self
            .roles
            .get(&role.id)
            .is_some_and(|(other, _)| other != owner)
        {
            return Err("villager role id is already registered by another mod".into());
        }
        let new = !self.roles.contains_key(&role.id);
        if new
            && self
                .roles
                .values()
                .filter(|(other, _)| other == owner)
                .count()
                >= ENTITY_TRAVEL_ATTACK_ROLES
        {
            return Err(format!(
                "at most {ENTITY_TRAVEL_ATTACK_ROLES} villager roles per mod"
            ));
        }
        self.roles.insert(role.id.clone(), (owner.to_owned(), role));
        self.taken = false;
        Ok(())
    }

    fn insert_prototype(
        &mut self,
        owner: &str,
        prototype: ItemPrototypeInfo,
    ) -> Result<(), String> {
        if self
            .prototypes
            .get(&prototype.id)
            .is_some_and(|(other, _)| other != owner)
        {
            return Err("item prototype id is already registered by another mod".into());
        }
        let new = !self.prototypes.contains_key(&prototype.id);
        if new
            && self
                .prototypes
                .values()
                .filter(|(other, _)| other == owner)
                .count()
                >= ENTITY_TRAVEL_ATTACK_PROTOTYPES
        {
            return Err(format!(
                "at most {ENTITY_TRAVEL_ATTACK_PROTOTYPES} item prototypes per mod"
            ));
        }
        self.prototypes
            .insert(prototype.id.clone(), (owner.to_owned(), prototype));
        self.taken = false;
        Ok(())
    }

    fn remove_owner(&mut self, owner: &str) -> bool {
        let roles = self.roles.len();
        let prototypes = self.prototypes.len();
        self.roles.retain(|_, (o, _)| o != owner);
        self.prototypes.retain(|_, (o, _)| o != owner);
        let removed = roles != self.roles.len() || prototypes != self.prototypes.len();
        self.taken &= !removed;
        removed
    }

    fn roles(&self) -> Vec<VillagerRoleInfo> {
        self.roles.values().map(|(_, r)| r.clone()).collect()
    }

    fn prototypes(&self) -> Vec<ItemPrototypeInfo> {
        self.prototypes.values().map(|(_, p)| p.clone()).collect()
    }
}

fn reserved_namespace(id: &str) -> bool {
    id.split_once(':')
        .is_some_and(|(ns, _)| matches!(ns, "minecraft" | "c" | "horizon"))
}

fn validate_registry_id(id: &str, what: &str) -> Result<(), String> {
    if !resource_id(id) {
        return Err(format!("{what} must be a namespaced resource id"));
    }
    if reserved_namespace(id) {
        return Err(format!("{what} may not use a reserved namespace"));
    }
    Ok(())
}

fn validate_role(role: &wit::VillagerRole) -> Result<(), String> {
    validate_registry_id(&role.id, "villager role id")?;
    if role.name.is_empty()
        || role.name.chars().count() > 128
        || role.name.chars().any(char::is_control)
    {
        return Err("villager role name must be 1..=128 characters without controls".into());
    }
    if !role.work_block.is_empty() && !resource_id(&role.work_block) {
        return Err("villager role work-block must be a resource id or empty".into());
    }
    if !role.biome.is_empty() && !resource_id(&role.biome) {
        return Err("villager role biome must be a resource id or empty".into());
    }
    Ok(())
}

fn validate_prototype(prototype: &wit::ItemPrototype) -> Result<(), String> {
    validate_registry_id(&prototype.id, "item prototype id")?;
    if !resource_id(&prototype.item) {
        return Err("item prototype item must be a resource id".into());
    }
    if prototype
        .components
        .as_ref()
        .is_some_and(|bytes| bytes.len() > ENTITY_TRAVEL_ATTACK_COMPONENTS)
    {
        return Err(format!(
            "item prototype components exceed {ENTITY_TRAVEL_ATTACK_COMPONENTS} bytes"
        ));
    }
    Ok(())
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    wit::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl wit::Host for State {
    fn subscribe(&mut self, config: wit::EntityConfig) {
        if self.server && self.entity_travel_attack_allowed {
            self.entity_travel_attack_subscriptions = EntitySubscriptions {
                attack: config.attack,
                travel: config.travel,
                tick_pre: config.tick_pre,
                tick_post: config.tick_post,
                finalize_spawn: config.finalize_spawn,
                mob_spawn: config.mob_spawn,
                block_entity_tick: config.block_entity_tick,
            };
        }
    }

    fn register_villager_role(&mut self, role: wit::VillagerRole) -> Result<(), String> {
        if !self.server || !self.entity_travel_attack_allowed {
            return Err("server-entity-travel-attack capability required on server".into());
        }
        validate_role(&role)?;
        let info = VillagerRoleInfo {
            owner: self.id.clone(),
            id: role.id,
            name: role.name,
            work_block: role.work_block,
            biome: role.biome,
        };
        self.entity_travel_attack_registry
            .lock()
            .map_err(|_| "entity travel attack registry unavailable")?
            .insert_role(&self.id, info)
    }

    fn register_item_prototype(&mut self, prototype: wit::ItemPrototype) -> Result<(), String> {
        if !self.server || !self.entity_travel_attack_allowed {
            return Err("server-entity-travel-attack capability required on server".into());
        }
        validate_prototype(&prototype)?;
        let info = ItemPrototypeInfo {
            owner: self.id.clone(),
            id: prototype.id,
            item: prototype.item,
            components: prototype.components,
        };
        self.entity_travel_attack_registry
            .lock()
            .map_err(|_| "entity travel attack registry unavailable")?
            .insert_prototype(&self.id, info)
    }
}

impl State {
    fn entity_callback_blocked(&self) -> bool {
        !self.server || !self.entity_travel_attack_allowed
    }
}

impl Mods {
    /// Registered custom villager roles across running mods, in id order.
    pub fn villager_roles(&self) -> Vec<VillagerRoleInfo> {
        self.entity_travel_attack_registry
            .lock()
            .map(|r| r.roles())
            .unwrap_or_default()
    }

    /// Registered shared item prototypes across running mods, in id order.
    pub fn item_prototypes(&self) -> Vec<ItemPrototypeInfo> {
        self.entity_travel_attack_registry
            .lock()
            .map(|p| p.prototypes())
            .unwrap_or_default()
    }

    /// The registered roles and prototypes for the engine to install: at the
    /// first call, then only when a registration came or went.
    pub fn take_entity_registrations(
        &mut self,
    ) -> Option<(Vec<VillagerRoleInfo>, Vec<ItemPrototypeInfo>)> {
        let mut registry = self.entity_travel_attack_registry.lock().ok()?;
        (!std::mem::replace(&mut registry.taken, true))
            .then(|| (registry.roles(), registry.prototypes()))
    }

    /// Remove every villager role and item prototype owned by `mod_id`.
    pub fn clear_entity_travel_attack_edits(&mut self, mod_id: &str) -> bool {
        self.entity_travel_attack_registry
            .lock()
            .map(|mut r| r.remove_owner(mod_id))
            .unwrap_or(false)
    }

    fn eta_subscribed(
        &self,
        select: impl Fn(&EntitySubscriptions) -> bool,
        has: impl Fn(&ServerCallbacks) -> bool,
    ) -> bool {
        self.entries.iter().any(|entry| {
            entry.run.as_ref().is_some_and(|run| {
                let s = run.store.data();
                !s.entity_callback_blocked()
                    && select(&s.entity_travel_attack_subscriptions)
                    && matches!(&run.hooks, Hooks::Server(m, _) if has(m))
            })
        })
    }

    /// Whether any running mod wants callbacks before entities tick.
    pub fn wants_entity_tick_pre_callbacks(&self) -> bool {
        self.eta_subscribed(|s| s.tick_pre, |m| m.eta_tick_pre.is_some())
    }

    /// Whether any running mod wants callbacks after entities ticked.
    pub fn wants_entity_tick_post_callbacks(&self) -> bool {
        self.eta_subscribed(|s| s.tick_post, |m| m.eta_tick_post.is_some())
    }

    /// Whether any running mod wants travel callbacks.
    pub fn wants_entity_travel_callbacks(&self) -> bool {
        self.eta_subscribed(|s| s.travel, |m| m.eta_travel.is_some())
    }

    /// Whether any running mod wants attack callbacks.
    pub fn wants_entity_attack_callbacks(&self) -> bool {
        self.eta_subscribed(|s| s.attack, |m| m.eta_attack.is_some())
    }

    /// Whether any running mod wants finalize-spawn callbacks.
    pub fn wants_finalize_spawn_callbacks(&self) -> bool {
        self.eta_subscribed(|s| s.finalize_spawn, |m| m.eta_finalize_spawn.is_some())
    }

    /// Whether any running mod wants mob-spawn callbacks.
    pub fn wants_mob_spawn_callbacks(&self) -> bool {
        self.eta_subscribed(|s| s.mob_spawn, |m| m.eta_mob_spawn.is_some())
    }

    /// Whether any running mod wants custom block-entity tick callbacks.
    pub fn wants_block_entity_tick_callbacks(&self) -> bool {
        self.eta_subscribed(
            |s| s.block_entity_tick,
            |m| m.eta_block_entity_tick.is_some(),
        )
    }

    fn eta_eligible(
        run: &Running,
        select: impl Fn(&EntitySubscriptions) -> bool,
        has: impl Fn(&ServerCallbacks) -> bool,
    ) -> bool {
        let s = run.store.data();
        if s.entity_callback_blocked() || !select(&s.entity_travel_attack_subscriptions) {
            return false;
        }
        let Hooks::Server(m, _) = &run.hooks else {
            return false;
        };
        has(m)
    }

    fn take_eta_stopped_only(&mut self, output_start: usize) {
        let stopped = self
            .out
            .drain(output_start..)
            .filter(|o| matches!(o, Output::Stopped { .. }))
            .collect::<Vec<_>>();
        self.out.extend(stopped);
    }

    /// The per-tick budget of a world- or entity-triggered callback (every
    /// family but attack): past it the call is skipped, the mod keeps running.
    fn eta_budget_ok(&mut self, i: usize, budget: Budget) -> bool {
        let tick = self.snapshot.tick;
        self.entries[i].run.as_mut().is_some_and(|run| {
            channel_host::allowance(
                &mut run.store.data_mut().entity_travel_attack_budget[budget as usize],
                tick,
                budget.limit(),
            )
        })
    }

    /// The attack allowance: per mod, per player, per tick. Attacks are a
    /// player's doing, so a player who attacks fast spends only their own
    /// share; the attack past it is refused (the caller reads false as
    /// cancel, the vanilla attack's own fail-closed decision) and the mod
    /// keeps running.
    fn attack_budget_ok(&mut self, i: usize, player: Option<&str>) -> bool {
        let tick = self.snapshot.tick;
        let callback = "attack_entity";
        let player = player.unwrap_or("?");
        self.entries[i].run.as_mut().is_some_and(|run| {
            player_allowance(
                &mut run.store.data_mut().entity_travel_attack_players,
                callback,
                player,
                tick,
                ENTITY_TRAVEL_ATTACK_CALLS_PER_TICK,
            )
        })
    }

    /// Forget all per-tick entity travel/attack budgets (leaving a world).
    pub fn clear_entity_travel_attack(&mut self) {
        for entry in &mut self.entries {
            if let Some(run) = entry.run.as_mut() {
                run.store.data_mut().entity_travel_attack_budget = Default::default();
                run.store.data_mut().entity_travel_attack_players = Default::default();
            }
        }
    }

    /// Run one decision callback over every eligible mod in load order.
    /// `step` returns Some(outcome) to stop dispatch; a trap or overrun
    /// returns None for that mod and continues with the next. `player` names
    /// who did the act for [`Budget::Attack`]'s per-player allowance; every
    /// other family is the world's doing and has a single per-tick budget.
    fn eta_decision<T: Clone>(
        &mut self,
        budget: Budget,
        player: Option<&str>,
        // The answer for a call past the allowance; None skips that mod.
        refusal: Option<T>,
        select: impl Fn(&EntitySubscriptions) -> bool,
        has: impl Fn(&ServerCallbacks) -> bool,
        default: T,
        mut step: impl FnMut(&ServerCallbacks, &mut Store<State>) -> wasmtime::Result<(T, bool)>,
    ) -> T {
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::eta_eligible(r, &select, &has) {
                continue;
            }
            let output_start = self.out.len();
            let allowed = if budget == Budget::Attack {
                self.attack_budget_ok(i, player)
            } else {
                self.eta_budget_ok(i, budget)
            };
            if !allowed {
                if let Some(refusal) = &refusal {
                    return refusal.clone();
                }
                continue;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok((default.clone(), false));
                };
                step(m, &mut run.store)
            });
            match result {
                None => self.take_eta_stopped_only(output_start),
                Some((outcome, stop)) if stop => return outcome,
                Some(_) => {}
            }
        }
        default
    }

    /// Observe callback over every eligible mod in load order.
    fn eta_observe(
        &mut self,
        budget: Budget,
        select: impl Fn(&EntitySubscriptions) -> bool,
        has: impl Fn(&ServerCallbacks) -> bool,
        mut observe: impl FnMut(&ServerCallbacks, &mut Store<State>) -> wasmtime::Result<()>,
    ) {
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_ref() else {
                continue;
            };
            if !Self::eta_eligible(r, &select, &has) {
                continue;
            }
            let output_start = self.out.len();
            if !self.eta_budget_ok(i, budget) {
                continue;
            }
            let result = self.call(i, FUEL_EVENT, |run| {
                let Hooks::Server(m, _) = &run.hooks else {
                    return Ok(());
                };
                observe(m, &mut run.store)
            });
            if result.is_none() {
                self.take_eta_stopped_only(output_start);
            }
        }
    }

    /// An entity is about to attack `target`. Returns false when a mod
    /// cancelled the attack, or when `player` has used up their attack
    /// allowance for this tick (refused, the mod keeps running).
    pub fn attack_entity(
        &mut self,
        dimension: &str,
        attacker: Option<i32>,
        target: i32,
        target_kind: &str,
        item: &str,
    ) -> bool {
        self.attack_entity_for(None, dimension, attacker, target, target_kind, item)
    }

    /// [`Mods::attack_entity`] with the player whose attack it is (their id,
    /// as in the snapshot's players): the attack allowance is per player per
    /// tick, so one player's flood neither stops the mod nor spends another
    /// player's share.
    pub fn attack_entity_for(
        &mut self,
        player: Option<&str>,
        dimension: &str,
        attacker: Option<i32>,
        target: i32,
        target_kind: &str,
        item: &str,
    ) -> bool {
        let outcome = self.eta_decision(
            Budget::Attack,
            player,
            Some(EntityDecision::Cancel),
            |s| s.attack,
            |m| m.eta_attack.is_some(),
            EntityDecision::Allow,
            |m, store| {
                let Some(f) = m.eta_attack else {
                    return Ok((EntityDecision::Allow, false));
                };
                let (decision,) = f.call(
                    store,
                    (
                        dimension.to_owned(),
                        attacker,
                        target,
                        target_kind.to_owned(),
                        item.to_owned(),
                    ),
                )?;
                let stop = matches!(decision, EntityDecision::Cancel);
                Ok((decision, stop))
            },
        );
        !matches!(outcome, EntityDecision::Cancel)
    }

    /// An entity is about to travel to `to`. Returns allow, cancel or a
    /// validated redirect target; malformed redirects are ignored.
    pub fn travel_to_dimension(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        to: &str,
    ) -> TravelDecision {
        self.eta_decision(
            Budget::Travel,
            None,
            None,
            |s| s.travel,
            |m| m.eta_travel.is_some(),
            TravelDecision::Allow,
            |m, store| {
                let Some(f) = m.eta_travel else {
                    return Ok((TravelDecision::Allow, false));
                };
                let (decision,) = f.call(
                    store,
                    (dimension.to_owned(), entity, kind.to_owned(), to.to_owned()),
                )?;
                match decision {
                    TravelDecision::Allow => Ok((TravelDecision::Allow, false)),
                    TravelDecision::Cancel => Ok((TravelDecision::Cancel, true)),
                    TravelDecision::Redirect(next) if resource_id(&next) => {
                        Ok((TravelDecision::Redirect(next), true))
                    }
                    TravelDecision::Redirect(_) => Ok((TravelDecision::Allow, false)),
                }
            },
        )
    }

    /// An entity is about to tick. Returns false when a mod cancelled it.
    pub fn entity_tick_pre(&mut self, dimension: &str, entity: i32, kind: &str) -> bool {
        let outcome = self.eta_decision(
            Budget::EntityTick,
            None,
            None,
            |s| s.tick_pre,
            |m| m.eta_tick_pre.is_some(),
            EntityDecision::Allow,
            |m, store| {
                let Some(f) = m.eta_tick_pre else {
                    return Ok((EntityDecision::Allow, false));
                };
                let (decision,) = f.call(store, (dimension.to_owned(), entity, kind.to_owned()))?;
                let stop = matches!(decision, EntityDecision::Cancel);
                Ok((decision, stop))
            },
        );
        !matches!(outcome, EntityDecision::Cancel)
    }

    /// Observe an entity after it ticked.
    pub fn entity_tick_post(&mut self, dimension: &str, entity: i32, kind: &str) {
        self.eta_observe(
            Budget::EntityTick,
            |s| s.tick_post,
            |m| m.eta_tick_post.is_some(),
            |m, store| {
                if let Some(f) = m.eta_tick_post {
                    f.call(store, (dimension.to_owned(), entity, kind.to_owned()))?;
                }
                Ok(())
            },
        )
    }

    /// A mob is about to be finalized as it spawns. Returns false to refuse.
    pub fn finalize_spawn(
        &mut self,
        dimension: &str,
        kind: &str,
        pos: [f64; 3],
        reason: &str,
    ) -> bool {
        let outcome = self.eta_decision(
            Budget::Spawn,
            None,
            None,
            |s| s.finalize_spawn,
            |m| m.eta_finalize_spawn.is_some(),
            EntityDecision::Allow,
            |m, store| {
                let Some(f) = m.eta_finalize_spawn else {
                    return Ok((EntityDecision::Allow, false));
                };
                let (decision,) = f.call(
                    store,
                    (
                        dimension.to_owned(),
                        kind.to_owned(),
                        (pos[0], pos[1], pos[2]),
                        reason.to_owned(),
                    ),
                )?;
                let stop = matches!(decision, EntityDecision::Cancel);
                Ok((decision, stop))
            },
        );
        !matches!(outcome, EntityDecision::Cancel)
    }

    /// A mob is about to be added to the level. Returns false to refuse.
    pub fn mob_spawn(&mut self, dimension: &str, kind: &str, pos: [f64; 3], reason: &str) -> bool {
        let outcome = self.eta_decision(
            Budget::Spawn,
            None,
            None,
            |s| s.mob_spawn,
            |m| m.eta_mob_spawn.is_some(),
            EntityDecision::Allow,
            |m, store| {
                let Some(f) = m.eta_mob_spawn else {
                    return Ok((EntityDecision::Allow, false));
                };
                let (decision,) = f.call(
                    store,
                    (
                        dimension.to_owned(),
                        kind.to_owned(),
                        (pos[0], pos[1], pos[2]),
                        reason.to_owned(),
                    ),
                )?;
                let stop = matches!(decision, EntityDecision::Cancel);
                Ok((decision, stop))
            },
        );
        !matches!(outcome, EntityDecision::Cancel)
    }

    /// A mod-owned block entity is about to tick. Returns false to skip it.
    pub fn block_entity_tick(&mut self, dimension: &str, pos: [i32; 3], block: &str) -> bool {
        let outcome = self.eta_decision(
            Budget::BlockEntityTick,
            None,
            None,
            |s| s.block_entity_tick,
            |m| m.eta_block_entity_tick.is_some(),
            EntityDecision::Allow,
            |m, store| {
                let Some(f) = m.eta_block_entity_tick else {
                    return Ok((EntityDecision::Allow, false));
                };
                let (decision,) = f.call(
                    store,
                    (
                        dimension.to_owned(),
                        pos[0],
                        pos[1],
                        pos[2],
                        block.to_owned(),
                    ),
                )?;
                let stop = matches!(decision, EntityDecision::Cancel);
                Ok((decision, stop))
            },
        );
        !matches!(outcome, EntityDecision::Cancel)
    }
}
