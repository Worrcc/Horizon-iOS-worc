use horizon_mod_sdk::{
    server::{Registration, ServerMod, players},
    server_player_items,
};
struct Fixture;
impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

type Pos = (i32, i32, i32);
impl server_player_items::Guest for Fixture {
    fn anvil_update(player: String, pos: Pos, item: String, cost: i32) -> Option<i32> {
        players::broadcast(&format!("update {player} {pos:?} {item} {cost}"));
        if player == "trap" {
            core::arch::wasm32::unreachable();
        }
        Some(cost - 1)
    }
    fn anvil_craft(player: String, pos: Pos, item: String) -> bool {
        player == "Alex" && pos.1 == 64 && item == "minecraft:bow"
    }
    fn grindstone(player: String, pos: Pos, item: String) -> bool {
        player == "Alex" && pos.0 == 3 && item == "minecraft:bow"
    }
    fn enchant_item(player: String, pos: Pos, item: String, levels: i32) {
        players::broadcast(&format!("enchant {player} {pos:?} {item} {levels}"));
    }
    fn villager_trade(player: String, merchant: u32, kind: String, item: String, count: u32) {
        players::broadcast(&format!("trade {player} {merchant} {kind} {item} {count}"));
    }
    fn item_fished(player: String, item: String, count: u32) -> bool {
        player == "Alex" && item == "minecraft:cod" && count == 2
    }
    fn set_spawn(player: String, dimension: String, pos: Pos, cause: String) -> bool {
        player == "Alex" && dimension == "minecraft:overworld" && pos.2 == -2 && cause == "bed"
    }
    fn wake_up(player: String, pos: Pos) {
        players::broadcast(&format!("wake {player} {pos:?}"));
    }
    fn can_sleep(player: String, pos: Pos) -> bool {
        player == "Alex" && pos.1 == 64
    }
    fn hotbar_slot_switch(player: String, previous: i32, requested: i32) -> bool {
        player == "Alex" && previous == 1 && requested == 8
    }
    fn item_stacked_on_other(
        player: String,
        carried: String,
        target: String,
        secondary: bool,
    ) -> bool {
        player == "Alex"
            && carried == "minecraft:stone"
            && target == "minecraft:bundle"
            && secondary
    }
}
horizon_mod_sdk::export_server_mod!(Fixture);
server_player_items::export!(Fixture);
