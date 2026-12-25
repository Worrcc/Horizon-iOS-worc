use horizon_mod_sdk::{
    server::{Registration, ServerMod, players},
    server_loader_parity_extra::{self, RespawnTarget},
};
struct Fixture;
impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

type At = (i32, i32, i32);
impl server_loader_parity_extra::Guest for Fixture {
    fn respawn_transition(
        player: String,
        intended: RespawnTarget,
        from_end_fight: bool,
    ) -> Option<RespawnTarget> {
        players::broadcast(&format!(
            "respawn {player} {} {:?} {from_end_fight}",
            intended.dimension, intended.pos
        ));
        let to = |dimension: &str, x| {
            Some(RespawnTarget {
                dimension: dimension.into(),
                pos: (x, 70.0, -3.5),
                yaw: 90.0,
                pitch: 200.0,
            })
        };
        match player.as_str() {
            "trap" => core::arch::wasm32::unreachable(),
            "Alex" => to("minecraft:the_nether", 10.5),
            "bad" => to("minecraft:overworld", f64::NAN),
            "far" => to("minecraft:overworld", 4.0e7),
            "nowhere" => to("fixture:nowhere", 10.5),
            _ => None,
        }
    }
    // The held item picks the answer.
    fn break_speed(player: String, item: String, block: String, _: At, speed: f32) -> f32 {
        players::broadcast(&format!("speed {player} {item} {block}"));
        match item.as_str() {
            "minecraft:netherite_pickaxe" => 0.0,
            "minecraft:blaze_rod" => f32::NAN,
            "minecraft:feather" => speed * 5.0,
            "minecraft:diamond_pickaxe" => speed * 0.1,
            _ => speed,
        }
    }
    fn harvest_check(player: String, item: String, block: String, _: At, can: bool) -> bool {
        players::broadcast(&format!("harvest {player} {item} {block} {can}"));
        match item.as_str() {
            "minecraft:bone" => !can,
            "minecraft:golden_pickaxe" => false,
            _ => can,
        }
    }
}
horizon_mod_sdk::export_server_mod!(Fixture);
server_loader_parity_extra::export!(Fixture);
