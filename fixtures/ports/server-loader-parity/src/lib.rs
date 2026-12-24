use horizon_mod_sdk::{
    server::{Registration, ServerMod, players},
    server_loader_parity,
};
struct Fixture;
impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

type At = (f64, f64, f64);
impl server_loader_parity::Guest for Fixture {
    fn custom_click_action(player: String, id: String, payload: Option<String>) -> bool {
        players::broadcast(&format!("click {player} {id} {payload:?}"));
        id == "fixture:refuse"
    }
    fn respawn_position(player: String, dimension: String, pos: At, from_end_fight: bool) -> At {
        players::broadcast(&format!(
            "respawn {player} {dimension} {pos:?} {from_end_fight}"
        ));
        match player.as_str() {
            "trap" => core::arch::wasm32::unreachable(),
            "bad" => (f64::NAN, pos.1, pos.2),
            "far" => (pos.0, pos.1, 4.0e7),
            _ => (pos.0 + 3.0, pos.1 + 1.0, pos.2),
        }
    }
}
horizon_mod_sdk::export_server_mod!(Fixture);
server_loader_parity::export!(Fixture);
