use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::server_living_extra::{
    LivingExtraDecision as D, LivingExtraEvent as E, Stack, subscribe,
};

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        Ok((Self, Registration::new()))
    }

    fn living_extra(&mut self, dimension: &str, event: E) -> D {
        players::broadcast(&format!("{dimension} {event:?}"));
        match event {
            E::GetProjectile(_) => D::Projectile(Stack {
                item: "minecraft:spectral_arrow".into(),
                count: 1,
                components: None,
            }),
            E::UseStart((_, stack, _)) if stack.item == "minecraft:shield" => D::Cancel,
            E::UseStart((_, stack, _)) if stack.item == "minecraft:golden_apple" => D::Duration(40),
            E::UseTick((_, stack, _)) if stack.item == "minecraft:golden_apple" => D::Duration(3),
            E::UseStop((_, stack, _)) if stack.item == "minecraft:bow" => D::Cancel,
            E::EffectApplicable((_, effect, _, _)) if effect == "minecraft:levitation" => {
                panic!("after broadcast")
            }
            E::EffectApplicable((_, effect, _, _)) if effect == "minecraft:poison" => D::Cancel,
            E::EffectApplicable((_, effect, _, 1)) if effect == "minecraft:absorption" => D::Cancel,
            E::Death((victim, _, _)) if victim.kind == "minecraft:cow" => D::Cancel,
            E::Death((victim, kind, _))
                if victim.kind == "minecraft:ender_dragon"
                    && kind == "minecraft:player_explosion" =>
            {
                D::Cancel
            }
            _ => D::Allow,
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture, living_extra);
