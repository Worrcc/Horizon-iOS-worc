use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::server_extra_events::{ExtraDecision, ExtraEvent, subscribe};

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        Ok((Self, Registration::new()))
    }

    fn extra_event(&mut self, dimension: &str, event: ExtraEvent) -> ExtraDecision {
        use ExtraEvent::*;
        players::broadcast(&format!("{dimension} {event:?}"));
        match event {
            SwapHands((_, name)) if name == "trap" => panic!("after broadcast"),
            SwapHands((_, name)) if name == "off" => {
                subscribe(false);
                ExtraDecision::Allow
            }
            ExperienceDrop((_, _, amount)) => ExtraDecision::Replace(amount * 2),
            FluidFlow((_, fluid, _, _)) if fluid == "lava" => ExtraDecision::Allow,
            _ => ExtraDecision::Cancel,
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture, extra_events);
