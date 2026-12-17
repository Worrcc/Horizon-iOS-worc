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
            craft_executing: false,
            command_dispatching: false,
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

    /// API 65: mods in load order; the first cancel or reply stops the walk
    /// and later mods hear nothing. A reply over 256 characters or with
    /// control characters is discarded while keeping the stop, as a
    /// command-executing veto is; the dispatch then runs no command and
    /// answers nothing. A failure allows and the walk goes on.
    pub fn command_dispatching(&mut self, dispatch: &CommandDispatch) -> DispatchDecision {
        let mut answer = DispatchDecision::Allow;
        let mut stopped = false;
        self.behaviour_decision(BehaviourFamily::CommandDispatch, "", |r| {
            if stopped || !matches!(answer, DispatchDecision::Allow) {
                return Ok(true);
            }
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.command_dispatching
            {
                let (decision,) = f.call(&mut r.store, (dispatch.clone(),))?;
                match decision {
                    DispatchDecision::Allow => {}
                    DispatchDecision::Cancel => {
                        answer = DispatchDecision::Cancel;
                        stopped = true;
                    }
                    DispatchDecision::Reply(message) => {
                        let message = message.filter(|text| {
                            let valid =
                                text.chars().count() <= 256 && !text.chars().any(char::is_control);
                            if !valid {
                                log::warn!(
                                    "Horizon: mod {} invalid command reply; discarding it",
                                    r.store.data().id
                                );
                            }
                            valid
                        });
                        answer = message.map_or(DispatchDecision::Cancel, |text| {
                            DispatchDecision::Reply(Some(text))
                        });
                        stopped = true;
                    }
                }
            }
            Ok(stopped)
        });
        answer
    }

    /// API 64: the first cancel wins; the rest are not called. Load order.
    pub fn craft_executing(
        &mut self,
        player: &ServerPlayer,
        recipe: &str,
        grid: &[Option<DeathStack>],
    ) -> bool {
        self.behaviour_decision(BehaviourFamily::CraftExecuting, "", |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.craft_executing
            {
                let (decision,) =
                    f.call(&mut r.store, (player.clone(), recipe.into(), grid.to_vec()))?;
                return Ok(decision == Decision::Cancel);
            }
            Ok(false)
        })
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
