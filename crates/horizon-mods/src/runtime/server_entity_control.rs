//! API 122: actions on any mob for a player, and what a mod keeps on a player
//! (attribute modifiers, enchantment and invulnerability bonuses). What is kept
//! lives in the mod's own state, so a stopped or trapped mod's is gone at once;
//! the engine reads it when it needs it.
use super::*;
use server_entity_control_bindings::horizon::mods::server_entity_control as wit;

/// Calls per mod and tick.
const CALLS: usize = 1024;
const MODIFIERS_PER_PLAYER: usize = 64;
const ENCHANTMENTS: [&str; 4] = [
    "minecraft:fortune",
    "minecraft:looting",
    "minecraft:lure",
    "minecraft:luck_of_the_sea",
];
const MAX_INVULNERABILITY: u32 = 200;

/// One attribute modifier a mod keeps on a player.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerModifier {
    /// `minecraft:movement_speed`.
    pub attribute: String,
    /// `horizon:mod_modifier/<mod>/<id>`: never an item's or a command's own.
    pub id: String,
    pub amount: f64,
    /// `add_value`, `add_multiplied_base` or `add_multiplied_total`.
    pub operation: &'static str,
}

#[derive(Default)]
struct Kept {
    modifiers: Vec<PlayerModifier>,
    enchantments: HashMap<String, u32>,
    invulnerability: u32,
}

#[derive(Default)]
pub(super) struct EntityControl {
    calls: (Option<u64>, usize),
    players: HashMap<String, Kept>,
}

fn namespaced(id: String) -> String {
    if id.contains(':') {
        id
    } else {
        format!("minecraft:{id}")
    }
}

fn check_velocity(v: &wit::Point) -> Result<[f64; 3], String> {
    let v = [v.x, v.y, v.z];
    if v.iter().all(|c| (-4.0..=4.0).contains(c)) {
        Ok(v)
    } else {
        Err("velocity is finite, -4 to 4 on each axis".into())
    }
}

impl State {
    fn control(&mut self) -> Result<&mut EntityControl, String> {
        let tick = self.snapshot.tick;
        let control = self
            .entity_control
            .as_mut()
            .ok_or("server-entity-control needs its capability on a server mod")?;
        if !channel_host::allowance(&mut control.calls, tick, CALLS) {
            return Err(format!("at most {CALLS} calls per mod per tick"));
        }
        Ok(control)
    }
    fn control_player(&mut self, player: &str) -> Result<&mut Kept, String> {
        self.control()?;
        self.online_player(player)?;
        let control = self.entity_control.as_mut().ok_or("no capability")?;
        Ok(control.players.entry(player.to_owned()).or_default())
    }
    fn control_mob(&mut self, mob: u32) -> Result<(), String> {
        self.control()?;
        if self.snapshot.entities.iter().any(|e| e.id == mob) {
            Ok(())
        } else {
            Err(format!("no mob {mob} is loaded"))
        }
    }
    fn modifier_key(&self, attribute: String, id: &str) -> Result<(String, String), String> {
        let attribute = namespaced(attribute);
        if !self.snapshot.player_attributes.contains(&attribute) {
            return Err(format!("players have no attribute {attribute}"));
        }
        if !loot_attributes_host::modifier_id(id) {
            return Err("modifier id is 1 to 64 of a-z 0-9 _ - . /".into());
        }
        Ok((attribute, format!("horizon:mod_modifier/{}/{id}", self.id)))
    }
}

impl wit::Host for State {
    fn hurt_mob(
        &mut self,
        player: String,
        mob: u32,
        amount: f32,
        damage_type: String,
    ) -> Result<(), String> {
        self.control_mob(mob)?;
        self.online_player(&player)?;
        player_world::check_hurt(amount, &damage_type)?;
        self.out.push(Output::HurtMobAs {
            player,
            mob,
            amount,
            damage_type,
        });
        Ok(())
    }
    fn ignite_mob(&mut self, mob: u32, ticks: u32) -> Result<(), String> {
        self.control_mob(mob)?;
        if !(1..=600).contains(&ticks) {
            return Err("ignite takes 1 to 600 ticks".into());
        }
        self.out.push(Output::IgniteMob { mob, ticks });
        Ok(())
    }
    fn lightning(&mut self, player: String, at: wit::Point) -> Result<(), String> {
        self.control()?;
        let from = (self.snapshot.players.iter())
            .find(|p| p.id == player)
            .ok_or_else(|| format!("no online player {player}"))?;
        let away = (from.x - at.x).powi(2) + (from.y - at.y).powi(2) + (from.z - at.z).powi(2);
        // Also refuses a coordinate that is not finite.
        if !(away <= 64.0 * 64.0) {
            return Err("lightning strikes at most 64 blocks from the player".into());
        }
        self.out.push(Output::PlayerLightning {
            player,
            at: [at.x, at.y, at.z],
        });
        Ok(())
    }
    fn items_near(
        &mut self,
        dimension: String,
        at: wit::Point,
        radius: f64,
    ) -> Vec<wit::DroppedItem> {
        if self.control().is_err() {
            return vec![];
        }
        // A radius that is not a number reaches nothing.
        let reach = radius.clamp(0.0, 64.0).powi(2);
        let mut near: Vec<_> = (self.snapshot.dropped_items.iter())
            .filter(|(d, _)| *d == dimension)
            .map(|(_, i)| {
                let d = (i.at.x - at.x).powi(2) + (i.at.y - at.y).powi(2) + (i.at.z - at.z).powi(2);
                (d, i)
            })
            .filter(|(d, _)| *d <= reach)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().take(256).map(|(_, i)| i.clone()).collect()
    }
    fn push_item(&mut self, item: u32, velocity: wit::Point) -> Result<(), String> {
        self.control()?;
        let velocity = check_velocity(&velocity)?;
        if !(self.snapshot.dropped_items.iter()).any(|(_, i)| i.id == item) {
            return Err(format!("no dropped item {item} is loaded"));
        }
        self.out.push(Output::PushItem { item, velocity });
        Ok(())
    }
    fn state(&mut self, player: String) -> Option<wit::PlayerState> {
        self.control().ok()?;
        (self.snapshot.player_states.iter())
            .find(|(id, _)| *id == player)
            .map(|(_, state)| *state)
    }
    fn set_modifier(
        &mut self,
        player: String,
        attribute: String,
        id: String,
        amount: f64,
        operation: wit::ModifierOperation,
    ) -> Result<(), String> {
        let (attribute, id) = self.modifier_key(attribute, &id)?;
        if !(-1024.0..=1024.0).contains(&amount) {
            return Err("amount is finite, -1024 to 1024".into());
        }
        let kept = self.control_player(&player)?;
        let new = PlayerModifier {
            attribute,
            id,
            amount,
            operation: match operation {
                wit::ModifierOperation::AddValue => "add_value",
                wit::ModifierOperation::AddMultipliedBase => "add_multiplied_base",
                wit::ModifierOperation::AddMultipliedTotal => "add_multiplied_total",
            },
        };
        let same = |m: &&mut PlayerModifier| m.attribute == new.attribute && m.id == new.id;
        if let Some(old) = kept.modifiers.iter_mut().find(same) {
            *old = new;
        } else if kept.modifiers.len() < MODIFIERS_PER_PLAYER {
            kept.modifiers.push(new);
        } else {
            return Err(format!(
                "at most {MODIFIERS_PER_PLAYER} modifiers per mod and player"
            ));
        }
        Ok(())
    }
    fn remove_modifier(
        &mut self,
        player: String,
        attribute: String,
        id: String,
    ) -> Result<(), String> {
        let (attribute, id) = self.modifier_key(attribute, &id)?;
        let kept = self.control_player(&player)?;
        kept.modifiers
            .retain(|m| m.attribute != attribute || m.id != id);
        Ok(())
    }
    fn set_enchantment_bonus(
        &mut self,
        player: String,
        enchantment: String,
        levels: u32,
    ) -> Result<(), String> {
        let enchantment = namespaced(enchantment);
        if !ENCHANTMENTS.contains(&enchantment.as_str()) {
            return Err(format!("the bonus is for one of {ENCHANTMENTS:?}"));
        }
        if levels > 10 {
            return Err("levels are 0 to 10".into());
        }
        let kept = self.control_player(&player)?;
        kept.enchantments.insert(enchantment, levels);
        Ok(())
    }
    fn set_invulnerability_bonus(&mut self, player: String, ticks: u32) -> Result<(), String> {
        if ticks > MAX_INVULNERABILITY {
            return Err(format!("ticks are 0 to {MAX_INVULNERABILITY}"));
        }
        self.control_player(&player)?.invulnerability = ticks;
        Ok(())
    }
    fn foods_eaten(&mut self) -> Vec<wit::FoodEaten> {
        if self.control().is_err() {
            return vec![];
        }
        self.snapshot.foods_eaten.to_vec()
    }
    fn consume_worn(
        &mut self,
        player: String,
        kind: String,
        index: u32,
        count: u32,
    ) -> Result<u32, String> {
        self.control()?;
        self.wearables_consume(&player, &kind, index, count)
    }
}

impl Mods {
    fn controls(&self) -> impl Iterator<Item = &EntityControl> {
        (self.entries.iter()).filter_map(|e| e.run.as_ref()?.store.data().entity_control.as_ref())
    }
    pub fn wants_entity_control(&self) -> bool {
        self.controls().next().is_some()
    }
    fn kept<'a>(&'a self, player: &'a str) -> impl Iterator<Item = &'a Kept> {
        self.controls().filter_map(move |c| c.players.get(player))
    }
    /// Every running mod's attribute modifiers on `player`.
    pub fn player_modifiers(&self, player: &str) -> Vec<PlayerModifier> {
        (self.kept(player))
            .flat_map(|k| k.modifiers.iter().cloned())
            .collect()
    }
    /// The levels mods add to `enchantment` for `player`.
    pub fn enchantment_bonus(&self, player: &str, enchantment: &str) -> u32 {
        (self.kept(player))
            .filter_map(|k| k.enchantments.get(enchantment))
            .sum()
    }
    /// The ticks mods add to `player`'s invulnerability after a fresh hit.
    pub fn invulnerability_bonus(&self, player: &str) -> u32 {
        let ticks: u32 = self.kept(player).map(|k| k.invulnerability).sum();
        ticks.min(MAX_INVULNERABILITY)
    }
    /// What mods kept on a player goes with them; None when the world closes.
    pub fn forget_kept(&mut self, player: Option<&str>) {
        for run in self.entries.iter_mut().filter_map(|e| e.run.as_mut()) {
            if let Some(control) = &mut run.store.data_mut().entity_control {
                (control.players).retain(|id, _| player.is_some_and(|p| p != id));
            }
        }
    }
}
