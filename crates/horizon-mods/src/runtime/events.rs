//! API 48 general events, using separate opt-ins and the existing fuel and per-family caps.
use super::*;

#[allow(clippy::derivable_impls)]
impl Default for EventConfig {
    fn default() -> Self {
        Self {
            player_damage: false,
            command_executing: false,
            item_dropped: false,
            entity_died: false,
        }
    }
}

impl Mods {
    /// Compose amounts in load order; cancellation short circuits. Invalid amounts allow.
    pub fn player_damage(
        &mut self,
        player: &ServerPlayer,
        attacker: Option<i32>,
        amount: f32,
        damage_type: &str,
    ) -> Option<f32> {
        let mut amount = amount;
        let canceled = self.behaviour_decision(BehaviourFamily::PlayerDamage, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.player_damage
            {
                let (decision,) = f.call(
                    &mut r.store,
                    (player.clone(), attacker, amount, damage_type.into()),
                )?;
                match decision {
                    DamageDecision::Cancel => return Ok(true),
                    DamageDecision::Replace(value) if value.is_finite() && value >= 0.0 => {
                        amount = value
                    }
                    DamageDecision::Replace(_) => log::warn!(
                        "Horizon: mod {} invalid damage replacement; allowing",
                        r.store.data().id
                    ),
                    DamageDecision::Allow => {}
                }
            }
            Ok(false)
        });
        (!canceled).then_some(amount)
    }

    /// First veto wins. A malformed reply is discarded while retaining the veto.
    pub fn command_executing(
        &mut self,
        player: Option<&ServerPlayer>,
        text: &str,
    ) -> CommandDecision {
        let mut answer = CommandDecision::Allow;
        self.behaviour_decision(BehaviourFamily::CommandExecuting, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.command_executing
            {
                let (decision,) = f.call(&mut r.store, (player.cloned(), text.into()))?;
                if let CommandDecision::Veto(message) = decision {
                    let message = message.filter(|text| {
                        let valid =
                            text.chars().count() <= 256 && !text.chars().any(char::is_control);
                        if !valid {
                            log::warn!(
                                "Horizon: mod {} invalid command veto message; discarding reply",
                                r.store.data().id
                            );
                        }
                        valid
                    });
                    answer = CommandDecision::Veto(message);
                    return Ok(true);
                }
            }
            Ok(false)
        });
        answer
    }

    /// True cancels the drop; the engine retains ownership of the original stack.
    pub fn item_dropped(&mut self, player: &ServerPlayer, stack: &DeathStack) -> bool {
        self.behaviour_decision(BehaviourFamily::ItemDropped, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.item_dropped
            {
                let (decision,) = f.call(&mut r.store, (player.clone(), stack.clone()))?;
                return Ok(decision == Decision::Cancel);
            }
            Ok(false)
        })
    }

    pub fn entity_died(&mut self, dimension: &str, entity_id: i32, entity_kind: &str) {
        self.behaviour_decision(BehaviourFamily::EntityDied, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.entity_died
            {
                f.call(
                    &mut r.store,
                    (dimension.into(), entity_id, entity_kind.into()),
                )?;
            }
            Ok(false)
        });
    }
}
