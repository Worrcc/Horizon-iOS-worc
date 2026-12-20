use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::server_world_events::{Decision, WorldEvent, subscribe};

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        Ok((Self, Registration::new()))
    }

    fn world_event(&mut self, dimension: &str, event: WorldEvent) -> Decision {
        use WorldEvent::*;
        players::broadcast(&format!("{dimension} {event:?}"));
        match event {
            NoteTune((_, _, pitch)) => Decision::Replace(i64::from(pitch + 1)),
            SleepFinished((_, wake)) => Decision::Replace(wake - 10),
            GameRuleChanged((key, _)) if key == "trap" => panic!("after broadcast"),
            GameRuleChanged((key, _)) if key == "off" => {
                subscribe(false);
                Decision::Allow
            }
            EntityMount((_, _, false)) => Decision::Allow,
            _ => Decision::Cancel,
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture, world_events);
