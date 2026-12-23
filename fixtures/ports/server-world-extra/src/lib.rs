use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::server_world_extra::{ExtraDecision, ExtraEvent, SpawnEntry, subscribe};

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        Ok((Self, Registration::new()))
    }

    fn world_extra_event(&mut self, dimension: &str, event: ExtraEvent) -> ExtraDecision {
        use ExtraDecision::{Allow, Cancel, ReplaceBlock, ReplaceSpawns};
        use ExtraEvent::*;
        players::broadcast(&format!("{dimension} {event:?}"));
        match event {
            ExplosionStart((_, radius)) if radius == 9.0 => panic!("after broadcast"),
            ExplosionStart((_, radius)) if radius == 4.0 => Cancel,
            FluidPlaceBlock((_, _, new, _)) => match new.as_str() {
                "minecraft:obsidian" => ReplaceBlock("minecraft:glass".into()),
                "minecraft:basalt" => ReplaceBlock("minecraft:no_such_block".into()),
                "minecraft:cobblestone" | "minecraft:fire" => Cancel,
                _ => Allow,
            },
            PortalSpawn((_, (_, y, _))) if y >= 100 => Cancel,
            LevelLoad(_) | LevelUnload(_) => Cancel,
            PotentialSpawns((category, _, _)) if category == "monster" => {
                ReplaceSpawns(vec![SpawnEntry {
                    entity: "minecraft:pig".into(),
                    weight: 1,
                    min: 1,
                    max: 1,
                    constant: true,
                }])
            }
            PotentialSpawns((category, _, _)) if category == "creature" => Cancel,
            PotionBrewPre((_, _, ingredient)) if ingredient == "minecraft:gunpowder" => Cancel,
            _ => Allow,
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture, extra_world_events);
