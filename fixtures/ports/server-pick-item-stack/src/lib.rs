//! `server-pick-item-stack` (API 115). Every pick is replaced by a damaged
//! sword; the player's name picks a fault. A block picked at y 65 is cancelled.
use horizon_mod_sdk::server::{Registration, ServerMod};
use horizon_mod_sdk::server_pick_item::{
    self, PickDecision, PickEvent, PickTarget, set_components, subscribe,
};

struct Fixture;

/// Network NBT of `{"minecraft:damage": 5}`.
const DAMAGED: &[u8] = b"\x0a\x03\x00\x10minecraft:damage\x00\x00\x00\x05\x00";

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        // Only a pick may set components.
        assert!(set_components(DAMAGED).is_err());
        subscribe(true);
        Ok((Self, Registration::new()))
    }
}

impl server_pick_item::Guest for Fixture {
    fn on_pick(event: PickEvent) -> PickDecision {
        if matches!(event.target, PickTarget::Block((_, (_, 65, _)))) {
            return PickDecision::Cancel;
        }
        match event.player_name.as_str() {
            "plain" => {}
            "garbage" => set_components(&[1, 2, 3]).unwrap(),
            "huge" => {
                assert!(set_components(&vec![0; 65537]).is_err());
            }
            _ => set_components(DAMAGED).unwrap(),
        }
        PickDecision::Replace(("minecraft:diamond_sword".into(), 1))
    }
}

horizon_mod_sdk::export_server_mod!(Fixture);
#[cfg(target_arch = "wasm32")]
server_pick_item::export!(Fixture);
