//! API 105: the engine side of `server-living-extra`, for server players and,
//! where the site has them, mobs. Every call is a no-op off the server.
use super::Game;
use horizon_client::items::ItemStack;
#[cfg(feature = "mods")]
use horizon_client::mobs::Mob;

impl Game<'_> {
    pub(super) fn hears_wasm_mods(&self) -> bool {
        #[cfg(feature = "mods")]
        return self.hears_players();
        #[cfg(not(feature = "mods"))]
        false
    }

    /// `LivingEvent.LivingJumpEvent` for the guest `uuid` (mobs tell from `Mob`).
    pub(super) fn wasm_player_jump(&mut self, _entity: i32, _uuid: u128) {
        #[cfg(feature = "mods")]
        {
            use horizon_mods::LivingExtraEvent as E;
            let actor = player_actor(_entity, super::server_mods::run::uuid_string(_uuid));
            self.living_event(|mods, dim| mods.living_extra(dim, E::Jump(actor)));
        }
    }

    /// `LivingGetProjectileEvent`. A replacement the weapon cannot shoot is ignored.
    pub(super) fn wasm_projectile(
        &mut self,
        _mob: Option<u32>,
        _weapon: &ItemStack,
        _projectile: &mut Option<ItemStack>,
    ) {
        #[cfg(feature = "mods")]
        {
            use super::server_mod_machines::decode_machine_stack;
            use horizon_mods::{LivingExtraDecision as D, LivingExtraEvent as E};
            if !self.hears_players() {
                return;
            }
            let actor = match _mob {
                Some(id) => self.mobs.iter().find(|m| m.id == id).map(mob_actor),
                None => self.wasm_player_actor(),
            };
            let Some((actor, weapon)) = actor.zip(wit_stack(_weapon)) else {
                return;
            };
            let ammo = _projectile.as_ref().and_then(wit_stack);
            let decision = self.living_event(|mods, dim| {
                mods.living_extra(dim, E::GetProjectile((actor, weapon, ammo)))
            });
            match decision {
                Some(D::Cancel) => *_projectile = None,
                Some(D::Projectile(s)) => {
                    let decoded = decode_machine_stack(&horizon_mods::MachineStack {
                        item: s.item,
                        count: s.count,
                        components: s.components,
                    });
                    if let Ok(stack) = decoded
                        && (super::crossbow::is_arrow(&stack)
                            || &*_weapon.item == "minecraft:crossbow"
                                && &*stack.item == "minecraft:firework_rocket")
                        && self
                            .items()
                            .get(&stack.item)
                            .is_some_and(|i| stack.count <= i.max_stack)
                    {
                        *_projectile = Some(stack);
                    }
                }
                _ => {}
            }
        }
    }

    /// `LivingEntityUseItemEvent.Start`, `Tick` and `Stop` (`phase` 0, 1, 2)
    /// for the acting player: `ticks` is the duration or what is left.
    pub(super) fn wasm_item_use_event(
        &mut self,
        _phase: u8,
        _stack: &ItemStack,
        _ticks: &mut i32,
        _canceled: &mut bool,
    ) {
        #[cfg(feature = "mods")]
        {
            use horizon_mods::{LivingExtraDecision as D, LivingExtraEvent as E};
            if *_canceled || !self.hears_players() {
                return;
            }
            let Some((actor, stack)) = self.wasm_player_actor().zip(wit_stack(_stack)) else {
                return;
            };
            let payload = (actor, stack, *_ticks);
            let event = match _phase {
                0 => E::UseStart(payload),
                1 => E::UseTick(payload),
                _ => E::UseStop(payload),
            };
            match self.living_event(|mods, dim| mods.living_extra(dim, event)) {
                Some(D::Cancel) => *_canceled = true,
                Some(D::Duration(n)) => *_ticks = n,
                _ => {}
            }
        }
    }

    /// Whether a mod keeps `effect` off the player (`MobEffectEvent.Applicable`).
    pub(super) fn wasm_effect_refused(
        &mut self,
        _effect: &str,
        _ticks: i32,
        _amplifier: i32,
    ) -> bool {
        #[cfg(feature = "mods")]
        {
            use horizon_mods::{LivingExtraDecision as D, LivingExtraEvent as E};
            if !self.hears_players() {
                return false;
            }
            let Some(actor) = self.wasm_player_actor() else {
                return false;
            };
            let effect = if _effect.contains(':') {
                _effect.to_owned()
            } else {
                format!("minecraft:{_effect}")
            };
            let event = E::EffectApplicable((actor, effect, _ticks, _amplifier));
            return matches!(
                self.living_event(|mods, dim| mods.living_extra(dim, event)),
                Some(D::Cancel)
            );
        }
        #[allow(unreachable_code)]
        false
    }

    #[cfg(feature = "mods")]
    fn wasm_player_actor(&self) -> Option<horizon_mods::LivingActor> {
        let uuid = self.lan_acting_uuid.map_or_else(
            || self.player_uuid_string(),
            super::server_mods::run::uuid_string,
        );
        Some(player_actor(self.player.as_ref()?.entity_id, uuid))
    }

    /// `LivingDeathEvent`: true keeps `victim` alive.
    #[cfg(feature = "mods")]
    pub(super) fn wasm_death_canceled(
        &mut self,
        victim: horizon_mods::LivingActor,
        damage_type: &str,
        attacker: u32,
    ) -> bool {
        use horizon_mods::{LivingExtraDecision as D, LivingExtraEvent as E};
        let event = E::Death((victim, damage_type.to_owned(), attacker as i32));
        matches!(
            self.living_event(|mods, dim| mods.living_extra(dim, event)),
            Some(D::Cancel)
        )
    }

    /// `LivingEntity.die`: the death veto, then the killer's event. True keeps
    /// `victim` alive.
    #[cfg(feature = "mods")]
    pub(super) fn wasm_dies(
        &mut self,
        victim: horizon_mods::LivingActor,
        damage_type: &str,
        attacker: u32,
    ) -> bool {
        if self.wasm_death_canceled(victim.clone(), damage_type, attacker) {
            return true;
        }
        let guests: Vec<_> = self.lan.as_ref().map_or_else(Vec::new, |host| {
            host.hub
                .guests
                .iter()
                .map(|g| (g.entity_id, g.uuid))
                .collect()
        });
        self.wasm_killed_other(attacker, &guests, victim, damage_type);
        false
    }

    /// NeoForge's `LivingEntity.killedEntity` side of a death, after the veto.
    /// `guests` are the server's players, `(entity id, uuid)`.
    #[cfg(feature = "mods")]
    pub(super) fn wasm_killed_other(
        &mut self,
        attacker: u32,
        guests: &[(i32, u128)],
        victim: horizon_mods::LivingActor,
        damage_type: &str,
    ) {
        use horizon_mods::LivingExtraEvent as E;
        if attacker == 0 {
            return;
        }
        let killer = self
            .mobs
            .iter()
            .find(|m| m.id == attacker)
            .map(mob_actor)
            .or_else(|| {
                let (id, uuid) = guests.iter().find(|g| g.0 as u32 == attacker)?;
                Some(player_actor(
                    *id,
                    super::server_mods::run::uuid_string(*uuid),
                ))
            })
            .or_else(|| self.wasm_player_actor().filter(|a| a.id as u32 == attacker));
        if let Some(killer) = killer {
            let event = E::KilledOther((killer, victim, damage_type.to_owned()));
            self.living_event(|mods, dim| mods.living_extra(dim, event));
        }
    }
}

#[cfg(feature = "mods")]
pub(super) fn player_actor(id: i32, uuid: String) -> horizon_mods::LivingActor {
    horizon_mods::LivingActor {
        id,
        kind: "minecraft:player".into(),
        player: Some(uuid),
    }
}

#[cfg(feature = "mods")]
pub(super) fn mob_actor(m: &Mob) -> horizon_mods::LivingActor {
    horizon_mods::LivingActor {
        id: m.id as i32,
        kind: super::native_hooks::mob_kind(m),
        player: None,
    }
}

#[cfg(feature = "mods")]
fn wit_stack(stack: &ItemStack) -> Option<horizon_mods::LivingStack> {
    let s = super::server_mod_world::encode_machine_stack(stack)?;
    Some(horizon_mods::LivingStack {
        item: s.item,
        count: s.count,
        components: s.components,
    })
}
