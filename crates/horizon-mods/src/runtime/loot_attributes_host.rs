//! API 50: loot table edits the game applies on each roll, and mob attribute
//! reads plus the mod's own modifiers (`<mod id>:<id>`), applied after hooks.
use super::*;
use server_bindings::horizon::mods::{entity_attributes, loot_tables};

pub use entity_attributes::{AttributeModifier, Operation as AttributeOperation};
pub use loot_tables::{LootAddition, LootEdit};
/// Calls per mod per tick, for each of the two interfaces.
pub const API50_CALLS: usize = 64;
pub const LOOT_TABLES: usize = 64;
pub const LOOT_REMOVES: usize = 16;
pub const LOOT_ADDS: usize = 8;
/// API 64: the order a table edit applies in unless the mod sets one, and
/// the range it may set.
pub const LOOT_ORDER_DEFAULT: i32 = 0;
pub const LOOT_ORDER_LIMIT: i32 = 1_000_000;
/// One mod's modifiers on one mob, at most.
pub const ATTRIBUTE_MODIFIERS: usize = 16;
/// The attributes a mod reads and modifies (armor has its own store).
pub const MOB_ATTRIBUTES: [&str; 13] = [
    "max_health",
    "movement_speed",
    "follow_range",
    "attack_damage",
    "knockback_resistance",
    "spawn_reinforcements",
    "jump_strength",
    "burning_time",
    "scale",
    "flying_speed",
    "attack_knockback",
    "armor_toughness",
    "step_height",
];

/// One loaded mob as `entity-attributes` reads it; modifier ids are full.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MobAttributes {
    pub mob: u32,
    pub values: Vec<(String, f64)>,
    pub modifiers: Vec<AttributeModifier>,
}

fn check_loot_edit(edit: &LootEdit, registries: &ServerRegistries) -> Result<(), String> {
    if edit.remove.len() > LOOT_REMOVES || edit.add.len() > LOOT_ADDS {
        return Err(format!(
            "at most {LOOT_REMOVES} removals and {LOOT_ADDS} additions"
        ));
    }
    for item in edit.remove.iter().chain(edit.add.iter().map(|a| &a.item)) {
        if !registries.max_stacks.contains_key(item) {
            return Err(format!("unknown item {item}"));
        }
    }
    for a in &edit.add {
        let max = registries.max_stacks[&a.item];
        if !(1..=max).contains(&a.count) {
            return Err(format!("{} count is 1 to {max}", a.item));
        }
        if !(0.0..=1.0).contains(&a.chance) {
            return Err("chance is 0 to 1".into());
        }
    }
    Ok(())
}

impl loot_tables::Host for State {
    fn set_table_edit(&mut self, table: String, edit: Option<LootEdit>) -> Result<(), String> {
        if !self.server {
            return Err("server only".into());
        }
        if !channel_host::allowance(&mut self.loot_budget, self.snapshot.tick, API50_CALLS) {
            return Err("at most 64 loot-tables calls per mod per tick".into());
        }
        let registries = self
            .registries
            .lock()
            .map_err(|_| "registries unavailable")?
            .clone()
            .ok_or("registries unavailable")?;
        if !registries.loot_tables.contains(&table) {
            return Err(format!("unknown loot table {table}"));
        }
        match edit {
            Some(edit) => {
                check_loot_edit(&edit, &registries)?;
                if !self.loot_edits.contains_key(&table) && self.loot_edits.len() >= LOOT_TABLES {
                    return Err(format!("at most {LOOT_TABLES} edited tables per mod"));
                }
                self.loot_edits.insert(table, edit);
            }
            None => {
                self.loot_edits.remove(&table);
            }
        }
        self.loot_generation += 1;
        Ok(())
    }

    fn set_table_order(&mut self, table: String, order: i32) -> Result<(), String> {
        if !self.server {
            return Err("server only".into());
        }
        if !channel_host::allowance(&mut self.loot_budget, self.snapshot.tick, API50_CALLS) {
            return Err("at most 64 loot-tables calls per mod per tick".into());
        }
        if !(-LOOT_ORDER_LIMIT..=LOOT_ORDER_LIMIT).contains(&order) {
            return Err(format!(
                "order must be -{LOOT_ORDER_LIMIT} to {LOOT_ORDER_LIMIT}"
            ));
        }
        if self.loot_edits.contains_key(&table) {
            self.loot_orders.insert(table, order);
        } else {
            self.loot_orders.remove(&table);
            return Err(format!("this mod has no edit on {table}"));
        }
        self.loot_generation += 1;
        Ok(())
    }
}

/// One mod's edit of a table, as a loot roll applies it.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderedLootEdit {
    /// The manifest id of the mod that made the edit.
    pub mod_id: String,
    pub order: i32,
    pub edit: LootEdit,
}

/// A modifier id after the mod's prefix: 1 to 64 of a-z 0-9 _ - . /
pub(super) fn modifier_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-./".contains(&b))
}

impl State {
    /// Budget, then the mob as at the start of the tick.
    fn api50_mob(&mut self, mob: u32) -> Result<&MobAttributes, String> {
        if !self.server {
            return Err("server only".into());
        }
        if !channel_host::allowance(&mut self.attribute_budget, self.snapshot.tick, API50_CALLS) {
            return Err("at most 64 entity-attributes calls per mod per tick".into());
        }
        self.snapshot
            .mob_attributes
            .iter()
            .find(|m| m.mob == mob)
            .ok_or_else(|| format!("no mob {mob} is loaded"))
    }
    /// This mod's modifier keys on `mob`, with this hook's queued changes.
    fn own_modifiers(&self, mob: u32, start: &MobAttributes) -> Vec<(String, String)> {
        let prefix = format!("{}:", self.id);
        let mut keys: Vec<(String, String)> = (start.modifiers.iter())
            .filter(|m| m.id.starts_with(&prefix))
            .map(|m| (m.attribute.clone(), m.id.clone()))
            .collect();
        for o in self.out.iter() {
            if let Output::AttributeModifier {
                mob: m,
                attribute,
                id,
                change,
            } = o
                && *m == mob
            {
                keys.retain(|k| (&k.0, &k.1) != (attribute, id));
                if change.is_some() {
                    keys.push((attribute.clone(), id.clone()));
                }
            }
        }
        keys
    }
}

impl entity_attributes::Host for State {
    fn value(&mut self, mob: u32, attribute: String) -> Result<f64, String> {
        let m = self.api50_mob(mob)?;
        m.values
            .iter()
            .find(|(a, _)| *a == attribute)
            .map(|(_, v)| *v)
            .ok_or_else(|| format!("unknown attribute {attribute}"))
    }
    fn modifiers(&mut self, mob: u32) -> Result<Vec<AttributeModifier>, String> {
        let prefix = format!("{}:", self.id);
        let m = self.api50_mob(mob)?;
        Ok(m.modifiers
            .iter()
            .filter_map(|x| {
                Some(AttributeModifier {
                    id: x.id.strip_prefix(&prefix)?.to_owned(),
                    ..x.clone()
                })
            })
            .collect())
    }
    fn add_modifier(&mut self, mob: u32, modifier: AttributeModifier) -> Result<(), String> {
        let start = self.api50_mob(mob)?.clone();
        if !MOB_ATTRIBUTES.contains(&modifier.attribute.as_str()) {
            return Err(format!("unknown attribute {}", modifier.attribute));
        }
        if !modifier_id(&modifier.id) {
            return Err("modifier id is 1 to 64 of a-z 0-9 _ - . /".into());
        }
        if !(-1024.0..=1024.0).contains(&modifier.amount) {
            return Err("amount is finite, -1024 to 1024".into());
        }
        let id = format!("{}:{}", self.id, modifier.id);
        let keys = self.own_modifiers(mob, &start);
        let key = (modifier.attribute.clone(), id.clone());
        if !keys.contains(&key) && keys.len() >= ATTRIBUTE_MODIFIERS {
            return Err(format!(
                "at most {ATTRIBUTE_MODIFIERS} modifiers per mod per mob"
            ));
        }
        self.out.push(Output::AttributeModifier {
            mob,
            attribute: modifier.attribute,
            id,
            change: Some((modifier.amount, modifier.operation)),
        });
        Ok(())
    }
    fn remove_modifier(&mut self, mob: u32, attribute: String, id: String) -> Result<(), String> {
        self.api50_mob(mob)?;
        if !MOB_ATTRIBUTES.contains(&attribute.as_str()) {
            return Err(format!("unknown attribute {attribute}"));
        }
        if !modifier_id(&id) {
            return Err("modifier id is 1 to 64 of a-z 0-9 _ - . /".into());
        }
        let id = format!("{}:{id}", self.id);
        self.out.push(Output::AttributeModifier {
            mob,
            attribute,
            id,
            change: None,
        });
        Ok(())
    }
}

impl Mods {
    fn has(e: &Entry, capability: crate::Capability) -> bool {
        e.status == Status::Running
            && e.manifest
                .as_ref()
                .is_some_and(|m| m.capabilities.contains(&capability))
    }
    /// Some running mod has `entity-attributes`: fill [`Snapshot::mob_attributes`].
    pub fn wants_attributes(&self) -> bool {
        self.entries
            .iter()
            .any(|e| Self::has(e, crate::Capability::EntityAttributes))
    }
    /// Running mods with `entity-attributes`: modifiers of any other mod id
    /// the game removes from loaded mobs once that mod stops.
    pub fn attribute_owners(&self) -> Vec<String> {
        (self.entries.iter())
            .filter(|e| Self::has(e, crate::Capability::EntityAttributes))
            .filter_map(|e| Some(e.run.as_ref()?.store.data().id.clone()))
            .collect()
    }
    /// The running mods' loot edits by table, in load order, when they
    /// changed since the last call (a fresh `Mods` always answers).
    pub fn take_loot_edits(&mut self) -> Option<Vec<(String, LootEdit)>> {
        let running = || {
            (self.entries.iter())
                .filter(|e| Self::has(e, crate::Capability::LootTables))
                .filter_map(|e| Some(e.run.as_ref()?.store.data()))
        };
        let key = (
            self.generation,
            running().map(|s| s.loot_generation).sum::<u64>(),
        );
        if self.loot_seen == Some(key) {
            return None;
        }
        let edits = running()
            .flat_map(|s| s.loot_edits.iter().map(|(t, e)| (t.clone(), e.clone())))
            .collect();
        self.loot_seen = Some(key);
        Some(edits)
    }
    /// API 64: the running mods' edits by table, each table's edits in
    /// apply order (their `set-table-order`, then mod id), when they changed
    /// since the last call; a fresh `Mods` always answers.
    pub fn take_ordered_loot_edits(&mut self) -> Option<Vec<(String, Vec<OrderedLootEdit>)>> {
        let running = || {
            (self.entries.iter())
                .filter(|e| Self::has(e, crate::Capability::LootTables))
                .filter_map(|e| Some(e.run.as_ref()?.store.data()))
        };
        let key = (
            self.generation,
            running().map(|s| s.loot_generation).sum::<u64>(),
        );
        if self.loot_seen == Some(key) {
            return None;
        }
        let mut tables: std::collections::BTreeMap<String, Vec<OrderedLootEdit>> =
            Default::default();
        for s in running() {
            for (table, edit) in &s.loot_edits {
                let order = s
                    .loot_orders
                    .get(table)
                    .copied()
                    .unwrap_or(LOOT_ORDER_DEFAULT);
                tables
                    .entry(table.clone())
                    .or_default()
                    .push(OrderedLootEdit {
                        mod_id: s.id.clone(),
                        order,
                        edit: edit.clone(),
                    });
            }
        }
        let mut edits: Vec<_> = tables.into_iter().collect();
        for (_, list) in &mut edits {
            // Stable: equal orders and ids (never two, one edit per mod) keep load order.
            list.sort_by(|a, b| (a.order, &a.mod_id).cmp(&(b.order, &b.mod_id)));
        }
        self.loot_seen = Some(key);
        Some(edits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registries() -> ServerRegistries {
        ServerRegistries {
            loot_tables: ["minecraft:chests/a".to_owned()].into(),
            max_stacks: [
                ("minecraft:diamond".to_owned(), 64),
                ("minecraft:saddle".to_owned(), 1),
            ]
            .into(),
            ..Default::default()
        }
    }
    fn edit(item: &str, count: u32, chance: f32) -> LootEdit {
        LootEdit {
            remove: vec![],
            add: vec![LootAddition {
                item: item.into(),
                count,
                chance,
            }],
        }
    }

    #[test]
    fn api50_loot_edits_check_tables_items_counts_and_caps() {
        let mut s = super::super::entity_tests::state();
        let table = || "minecraft:chests/a".to_owned();
        assert_eq!(
            loot_tables::Host::set_table_edit(&mut s, table(), None).unwrap_err(),
            "server only"
        );
        s.server = true;
        *s.registries.lock().unwrap() = Some(Arc::new(registries()));
        let set = |s: &mut State, t: &str, e| loot_tables::Host::set_table_edit(s, t.into(), e);
        assert!(set(&mut s, "minecraft:chests/b", None).is_err());
        assert!(
            set(
                &mut s,
                "minecraft:chests/a",
                Some(edit("minecraft:nope", 1, 1.0))
            )
            .is_err()
        );
        assert!(
            set(
                &mut s,
                "minecraft:chests/a",
                Some(edit("minecraft:saddle", 2, 1.0))
            )
            .is_err()
        );
        assert!(
            set(
                &mut s,
                "minecraft:chests/a",
                Some(edit("minecraft:diamond", 0, 1.0))
            )
            .is_err()
        );
        assert!(
            set(
                &mut s,
                "minecraft:chests/a",
                Some(edit("minecraft:diamond", 1, 1.5))
            )
            .is_err()
        );
        assert!(
            set(
                &mut s,
                "minecraft:chests/a",
                Some(edit("minecraft:diamond", 1, f32::NAN))
            )
            .is_err()
        );
        let mut many = edit("minecraft:diamond", 1, 1.0);
        many.add = vec![many.add[0].clone(); LOOT_ADDS + 1];
        assert!(set(&mut s, "minecraft:chests/a", Some(many)).is_err());
        let mut many = edit("minecraft:diamond", 1, 1.0);
        many.remove = vec!["minecraft:diamond".into(); LOOT_REMOVES + 1];
        assert!(set(&mut s, "minecraft:chests/a", Some(many)).is_err());
        set(
            &mut s,
            "minecraft:chests/a",
            Some(edit("minecraft:diamond", 64, 0.5)),
        )
        .unwrap();
        assert_eq!(s.loot_edits.len(), 1);
        set(&mut s, "minecraft:chests/a", None).unwrap();
        assert!(s.loot_edits.is_empty());
        // 10 counted calls so far (invalid ones count); the tick's rest, then an error.
        for _ in 10..API50_CALLS {
            set(&mut s, "minecraft:chests/a", None).unwrap();
        }
        assert!(set(&mut s, "minecraft:chests/a", None).is_err());
    }

    #[test]
    fn api64_loot_order_needs_an_edit_and_is_bounded() {
        let mut s = super::super::entity_tests::state();
        let table = || "minecraft:chests/a".to_owned();
        let order = |s: &mut State, o| loot_tables::Host::set_table_order(s, table(), o);
        assert_eq!(order(&mut s, 3).unwrap_err(), "server only");
        s.server = true;
        *s.registries.lock().unwrap() = Some(Arc::new(registries()));
        // No edit on the table yet: refused, and nothing is kept.
        assert!(order(&mut s, 3).unwrap_err().contains("no edit"));
        assert!(s.loot_orders.is_empty());
        loot_tables::Host::set_table_edit(&mut s, table(), Some(edit("minecraft:diamond", 1, 1.0)))
            .unwrap();
        assert!(order(&mut s, LOOT_ORDER_LIMIT + 1).is_err());
        assert!(order(&mut s, -LOOT_ORDER_LIMIT - 1).is_err());
        order(&mut s, -LOOT_ORDER_LIMIT).unwrap();
        assert_eq!(s.loot_orders[&table()], -LOOT_ORDER_LIMIT);
        order(&mut s, 7).unwrap();
        assert_eq!(s.loot_orders[&table()], 7);
        // The order stays through a removed edit but only counts again with one.
        loot_tables::Host::set_table_edit(&mut s, table(), None).unwrap();
        assert_eq!(s.loot_orders[&table()], 7);
        assert!(order(&mut s, 1).unwrap_err().contains("no edit"));
        assert!(s.loot_orders.is_empty());
        // Orders and edits share the 64 calls a tick. The calls above spent
        // part of this tick's budget; a new tick starts a fresh one.
        s.snapshot = Arc::new(Snapshot {
            tick: s.snapshot.tick + 1,
            ..(*s.snapshot).clone()
        });
        loot_tables::Host::set_table_edit(&mut s, table(), Some(edit("minecraft:diamond", 1, 1.0)))
            .unwrap();
        for _ in 1..API50_CALLS {
            order(&mut s, 0).unwrap();
        }
        assert!(order(&mut s, 0).unwrap_err().contains("64"));
    }

    fn modifier(attribute: &str, id: &str, amount: f64) -> AttributeModifier {
        AttributeModifier {
            attribute: attribute.into(),
            id: id.into(),
            amount,
            operation: AttributeOperation::AddValue,
        }
    }

    #[test]
    fn api50_attribute_reads_ids_and_per_mob_cap() {
        let mut s = super::super::entity_tests::state();
        s.server = true;
        let prefix = format!("{}:", s.id);
        let mine: Vec<_> = (0..ATTRIBUTE_MODIFIERS - 1)
            .map(|i| modifier("max_health", &format!("{prefix}m{i}"), 1.0))
            .chain([modifier("max_health", "other:x", 2.0)])
            .collect();
        Arc::make_mut(&mut s.snapshot).mob_attributes = vec![MobAttributes {
            mob: 7,
            values: vec![("max_health".into(), 20.0)],
            modifiers: mine,
        }]
        .into();
        use entity_attributes::Host as H;
        assert_eq!(H::value(&mut s, 7, "max_health".into()), Ok(20.0));
        assert!(H::value(&mut s, 7, "armor".into()).is_err());
        assert!(H::value(&mut s, 8, "max_health".into()).is_err());
        let own = H::modifiers(&mut s, 7).unwrap();
        assert_eq!(own.len(), ATTRIBUTE_MODIFIERS - 1);
        assert_eq!(own[0].id, "m0");
        assert!(H::add_modifier(&mut s, 7, modifier("armor", "a", 1.0)).is_err());
        assert!(H::add_modifier(&mut s, 7, modifier("max_health", "Bad", 1.0)).is_err());
        assert!(H::add_modifier(&mut s, 7, modifier("max_health", "a", f64::NAN)).is_err());
        assert!(H::add_modifier(&mut s, 7, modifier("max_health", "a", 2048.0)).is_err());
        H::add_modifier(&mut s, 7, modifier("max_health", "new", 1.0)).unwrap();
        // The 16th is taken; replacing one is still allowed, a 17th is not.
        assert!(H::add_modifier(&mut s, 7, modifier("max_health", "newer", 1.0)).is_err());
        H::add_modifier(&mut s, 7, modifier("max_health", "m0", 3.0)).unwrap();
        H::remove_modifier(&mut s, 7, "max_health".into(), "m1".into()).unwrap();
        H::add_modifier(&mut s, 7, modifier("max_health", "newer", 1.0)).unwrap();
        assert!(matches!(
            &s.out[0],
            Output::AttributeModifier { mob: 7, id, change: Some((1.0, _)), .. }
                if *id == format!("{prefix}new")
        ));
        assert!(
            matches!(&s.out[2], Output::AttributeModifier { change: None, id, .. } if *id == format!("{prefix}m1"))
        );
    }
}
