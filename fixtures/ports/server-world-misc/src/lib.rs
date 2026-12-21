use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::server_world_misc::{Decision, MiscEvent, subscribe};

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        Ok((Self, Registration::new()))
    }

    fn world_misc(&mut self, dimension: &str, event: MiscEvent) -> Decision {
        use MiscEvent::*;
        players::broadcast(&format!("{dimension} {event:?}"));
        match event {
            StatAward((_, _, _, n)) => Decision::ReplaceStat(n * 2),
            VanillaGameEvent((_, name)) if name == "trap" => panic!("after broadcast"),
            VanillaGameEvent((_, name)) if name == "off" => {
                subscribe(false);
                Decision::Allow
            }
            _ => Decision::Cancel,
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture, world_misc);
