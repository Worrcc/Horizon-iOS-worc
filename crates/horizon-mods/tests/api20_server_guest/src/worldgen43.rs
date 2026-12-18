//! API 43 guest checks: register deterministic features and query generated chunks.
use horizon_mod_sdk::server::{Args, Player, players, world, worldgen};

pub fn run(player: &Player, args: &Args) -> Result<Option<String>, String> {
    match args.text().trim() {
        "register" => worldgen::register_feature("test:ruin", "test:temple", 4, 7)?,
        "unregister" => worldgen::unregister_feature("test:ruin")?,
        "spacing" => {
            let zero =
                worldgen::register_feature("test:spacing-zero", "test:temple", 0, 0).is_err();
            let min = worldgen::register_feature("test:spacing-min", "test:temple", 1, 0).is_ok();
            let max =
                worldgen::register_feature("test:spacing-max", "test:temple", 1024, 0).is_ok();
            let over =
                worldgen::register_feature("test:spacing-over", "test:temple", 1025, 0).is_err();
            players::tell(&player.id, &format!("spacing {zero} {min} {max} {over}"));
        }
        "capacity" => {
            let registered = (0..64)
                .filter(|n| {
                    worldgen::register_feature(&format!("test:feature-{n}"), "test:temple", 4, 0)
                        .is_ok()
                })
                .count();
            let over = worldgen::register_feature("test:feature-64", "test:temple", 4, 0).is_err();
            players::tell(&player.id, &format!("capacity {registered} {over}"));
        }
        "place" => {
            world::place_structure("minecraft:overworld", "test:temple", 10, 70, -4, 2, true)?
        }
        "query" => {
            let rejected = worldgen::site_for_chunk("minecraft:overworld", 3, -2, "test:ruin");
            let site = worldgen::site_for_chunk("minecraft:overworld", 2, -4, "test:ruin");
            let text = site.map_or_else(
                || "none".into(),
                |s| format!("{}:{}:{}:{}", s.x, s.z, s.rotation, s.mirror),
            );
            let rejected = rejected.map_or_else(|| String::from("none"), |_| String::from("site"));
            players::tell(
                &player.id,
                &format!("worldgen [{text}] nonselected [{rejected}]"),
            );
            players::tell(&player.id, &format!("seed {}", world::world_seed()));
        }
        other => {
            return Err(format!(
                "usage: worldgen43 register|unregister|spacing|capacity|query ({other})"
            ));
        }
    }
    Ok(Some("worldgen checked".into()))
}
