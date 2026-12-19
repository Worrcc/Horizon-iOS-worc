use horizon_mod_sdk::server::worldgen::{self, WorldgenKind};
use horizon_mod_sdk::server::*;

struct Port;

const BIOME: &str = "worldgen85:glow_forest";
const FEATURE: &str = "worldgen85:glow_feature";
const PLACED: &str = "worldgen85:glow_placed";
const DIMENSION: &str = "worldgen85:glow_dimension";
const DIMENSION_TYPE: &str = "worldgen85:glow_type";
const SITE: &str = "worldgen85:ruin";

const BIOME_JSON: &str = r#"{"has_precipitation":true,"temperature":0.5,"downfall":0.4,"effects":{"fog_color":12638463,"sky_color":7842047,"water_color":4159204}}"#;
const FEATURE_JSON: &str = r#"{"type":"minecraft:no_op","config":{}}"#;
const PLACED_JSON: &str = r#"{"feature":"worldgen85:glow_feature","placement":[]}"#;
const DIMENSION_JSON: &str = r#"{"type":"worldgen85:glow_type","generator":{"type":"minecraft:flat","settings":{"biome":"worldgen85:glow_forest"}}}"#;
const DIMENSION_TYPE_JSON: &str = r#"{"ultrawarm":false,"natural":true,"coordinate_scale":1.0,"has_skylight":true,"has_ceiling":false,"ambient_light":0.0,"min_y":0,"height":256,"logical_height":256,"infiniburst":false}"#;

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        worldgen::register(WorldgenKind::Biome, BIOME, BIOME_JSON)?;
        worldgen::register(WorldgenKind::ConfiguredFeature, FEATURE, FEATURE_JSON)?;
        worldgen::register(WorldgenKind::PlacedFeature, PLACED, PLACED_JSON)?;
        worldgen::register(WorldgenKind::Dimension, DIMENSION, DIMENSION_JSON)?;
        worldgen::register(
            WorldgenKind::DimensionType,
            DIMENSION_TYPE,
            DIMENSION_TYPE_JSON,
        )?;
        Ok((Self, Registration::new().command("wg85")))
    }

    fn command(
        &mut self,
        _player: &Player,
        _name: &str,
        args: &Args,
    ) -> Result<Option<String>, String> {
        match args.text().trim() {
            "errors" => {
                assert!(
                    worldgen::register(WorldgenKind::Biome, "minecraft:plains", BIOME_JSON)
                        .is_err(),
                    "vanilla namespace"
                );
                assert!(
                    worldgen::register(WorldgenKind::Biome, "worldgen85:bad id", BIOME_JSON)
                        .is_err(),
                    "invalid id"
                );
                assert!(
                    worldgen::register(WorldgenKind::Biome, "worldgen85:bad_json", "{not json")
                        .is_err(),
                    "malformed JSON"
                );
                assert!(
                    worldgen::register(WorldgenKind::Biome, "worldgen85:array", "[1,2]").is_err(),
                    "non-object JSON"
                );
                assert!(
                    worldgen::unregister(WorldgenKind::Biome, "worldgen85:missing").is_err(),
                    "unknown unregister"
                );
                worldgen::register(WorldgenKind::Biome, "worldgen85:temp", BIOME_JSON)?;
                worldgen::unregister(WorldgenKind::Biome, "worldgen85:temp")?;
                assert!(
                    worldgen::unregister(WorldgenKind::Biome, "worldgen85:temp").is_err(),
                    "double unregister"
                );
                // Same mod may replace its own entries.
                worldgen::register(WorldgenKind::Biome, BIOME, BIOME_JSON)?;
                Ok(Some("errors ok".into()))
            }
            "site" => {
                worldgen::register_feature(SITE, "test:temple", 4, 7)?;
                Ok(Some("site ok".into()))
            }
            "budget" => {
                let ok = (0..65)
                    .filter(|_| worldgen::register(WorldgenKind::Biome, BIOME, BIOME_JSON).is_ok())
                    .count();
                Ok(Some(format!("budget {ok}")))
            }
            "clear" => {
                let first = worldgen::clear()?;
                let second = worldgen::clear()?;
                Ok(Some(format!("clear {first} {second}")))
            }
            "trap" => {
                worldgen::register(WorldgenKind::Biome, "worldgen85:trap_biome", BIOME_JSON)?;
                worldgen::register(
                    WorldgenKind::ConfiguredFeature,
                    "worldgen85:trap_feature",
                    FEATURE_JSON,
                )?;
                worldgen::register_feature("worldgen85:trap_site", "test:temple", 4, 9)?;
                players::broadcast("from worldgen trap");
                panic!("fixture worldgen trap");
            }
            other => Err(format!("unknown API 85 operation: {other}")),
        }
    }
}

horizon_mod_sdk::export_server_mod!(Port);
