//! `server-pick-item` (API 111). The player's name picks the decision; each
//! call is broadcast.
use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::server_pick_item::{self, PickDecision, PickEvent, subscribe};

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        Ok((Self, Registration::new()))
    }
}

impl server_pick_item::Guest for Fixture {
    fn on_pick(event: PickEvent) -> PickDecision {
        players::broadcast(&format!("{event:?}"));
        match event.player_name.as_str() {
            "cancel" => PickDecision::Cancel,
            "replace" => PickDecision::Replace(("minecraft:diamond".into(), 3)),
            "unknown" => PickDecision::Replace(("minecraft:no_such_item".into(), 1)),
            "trap" => panic!("trap"),
            _ => PickDecision::Allow,
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture);
#[cfg(target_arch = "wasm32")]
server_pick_item::export!(Fixture);
