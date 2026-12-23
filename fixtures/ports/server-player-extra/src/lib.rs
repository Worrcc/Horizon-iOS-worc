use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::server_player_extra::{PlayerDecision, PlayerEvent, subscribe};

struct Fixture;

fn player_name(event: &PlayerEvent) -> &str {
    use PlayerEvent::*;
    match event {
        ItemSmelted((_, name, _, _))
        | ItemSmithed((_, name, _, _))
        | StartTracking((_, name, _, _, _))
        | StopTracking((_, name, _, _, _))
        | GameModeChange((_, name, _, _))
        | PlayerClone((_, name, _))
        | ExperienceOrbPickup((_, name, _, _, _))
        | XpChange((_, name, _, _))
        | LevelChange((_, name, _, _))
        | SaveToFile((_, name, _))
        | LoadFromFile((_, name, _)) => name,
    }
}

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        Ok((Self, Registration::new()))
    }

    fn player_event(&mut self, event: PlayerEvent) -> PlayerDecision {
        use PlayerEvent::*;
        let name = player_name(&event).to_owned();
        players::broadcast(&format!("{event:?}"));
        if name == "trap" {
            panic!("after broadcast");
        }
        match event {
            ItemSmelted((_, name, _, _)) if name == "off" => {
                subscribe(false);
                PlayerDecision::Allow
            }
            GameModeChange((_, name, _, _)) if name == "refuse" => PlayerDecision::Cancel,
            GameModeChange((_, name, _, _)) if name == "replace" => PlayerDecision::Replace(7),
            PlayerClone((_, name, _)) if name == "cancel" => PlayerDecision::Cancel,
            ExperienceOrbPickup((_, name, _, _, _)) if name == "refuse" => {
                PlayerDecision::Cancel
            }
            XpChange((_, name, _, _)) if name == "refuse" => PlayerDecision::Cancel,
            XpChange((_, name, amount, reason))
                if name == "double" && reason == "double" =>
            {
                PlayerDecision::Replace(amount * 2)
            }
            _ => PlayerDecision::Allow,
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture, player_extra);
