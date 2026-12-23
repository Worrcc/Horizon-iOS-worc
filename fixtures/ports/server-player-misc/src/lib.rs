use horizon_mod_sdk::{
    server::{Registration, ServerMod, players},
    server_player_misc,
};
struct Fixture;
impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

type Pos = (i32, i32, i32);
impl server_player_misc::Guest for Fixture {
    fn permissions_changed(player: String, before: u8, after: u8) -> bool {
        players::broadcast(&format!("permissions {player} {before} {after}"));
        player == "trap"
    }
    fn phantom_spawn(player: String, pos: Pos, difficulty: u8) -> bool {
        players::broadcast(&format!("phantom {player} {pos:?} {difficulty}"));
        player == "Alex" && difficulty == 3
    }
    fn item_attribute_modifier(player: String, attribute: String, amount: f64) -> f64 {
        if player == "trap" {
            core::arch::wasm32::unreachable();
        }
        if attribute == "minecraft:scale" && amount == 0.0 {
            return f64::NAN;
        }
        if attribute == "minecraft:max_health" {
            return amount + 2.0;
        }
        amount
    }
    fn destroy_item(player: String, item: String, slot: String) -> bool {
        players::broadcast(&format!("destroy {player} {item} {slot}"));
        item == "minecraft:elytra" && slot == "chest"
    }
    fn flyable_fall(player: String, distance: f64) -> f64 {
        if player == "trap" {
            return f64::INFINITY;
        }
        if distance > 3.0 { distance - 3.0 } else { distance }
    }
    fn xp_change(player: String, amount: i32, reason: String) -> i32 {
        if player == "trap" {
            players::broadcast("discard this before trapping");
            core::arch::wasm32::unreachable();
        }
        if reason == "command" { amount * 2 } else { amount }
    }
    fn client_information_updated(
        player: String,
        locale: String,
        view_distance: i32,
        main_hand: String,
    ) -> bool {
        players::broadcast(&format!("info {player} {locale} {view_distance} {main_hand}"));
        true
    }
    fn negotiation(player: String, schema_version: u32) {
        players::broadcast(&format!("negotiated {player} {schema_version}"));
    }
    fn custom_click_action(player: String, action: String, item: String) -> bool {
        players::broadcast(&format!("click {player} {action} {item}"));
        action == "attack" && item == "minecraft:stick"
    }
    fn respawn_position(player: String, dimension: String, pos: Pos, cause: String) -> bool {
        players::broadcast(&format!("respawn {player} {dimension} {pos:?} {cause}"));
        player == "Alex" && cause == "command"
    }
    fn brewed_potion(player: String, pos: Pos, item: String) {
        players::broadcast(&format!("brewed {player} {pos:?} {item}"));
    }
    fn enchanted_loot(player: String, item: String, count: u32, enchanted: String) -> bool {
        players::broadcast(&format!("loot {player} {item} {count} {enchanted}"));
        if player == "trap" {
            core::arch::wasm32::unreachable();
        }
        player == "Alex" && enchanted == "true"
    }
    fn enchantment_level(player: String, item: String, enchantment: String, level: u32) -> u32 {
        if player == "trap" {
            core::arch::wasm32::unreachable();
        }
        if enchantment == "minecraft:sharpness" && level == 4 {
            0
        } else {
            level + 1
        }
    }
}
horizon_mod_sdk::export_server_mod!(Fixture);
server_player_misc::export!(Fixture);
