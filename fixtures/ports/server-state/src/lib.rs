use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod, players};
use horizon_mod_sdk::server_state;

struct Fixture {
    scores: Vec<String>,
}

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        server_state::subscribe(true, true, true);
        Ok((Self { scores: Vec::new() }, Registration::new().command("state")))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "scores" => Ok(Some(self.scores.join(";"))),
            "off" => {
                server_state::subscribe(false, false, false);
                Ok(Some("off".into()))
            }
            "on" => {
                server_state::subscribe(true, true, true);
                Ok(Some("on".into()))
            }
            _ => Err("unknown command".into()),
        }
    }

    fn advancement_added(&mut self, _player: &str, advancement: &str, criteria: &[String]) -> bool {
        if cfg!(feature = "trap") || advancement.contains("trap") {
            players::broadcast("trap output");
            panic!("advancement trap");
        }
        if advancement.contains("refuse") {
            return true;
        }
        self.scores.push(format!("adv:{advancement}:{}", criteria.join(",")));
        self.save();
        false
    }

    fn team_changed(
        &mut self,
        team: &server_state::Team,
        action: &str,
        members: &[String],
        state_changed: bool,
    ) -> bool {
        if cfg!(feature = "trap") || action.contains("trap") || members.iter().any(|m| m.contains("trap")) {
            players::broadcast("trap output");
            panic!("team trap");
        }
        if action.contains("refuse") || members.iter().any(|m| m.contains("refuse")) {
            return false;
        }
        self.scores.push(format!(
            "team:{}:{action}:{}:{state_changed}:{}:{}:{}:{}",
            team.name,
            members.join(","),
            team.color,
            team.friendly_fire,
            team.name_tag,
            team.members.join(",")
        ));
        self.save();
        true
    }

    fn score_changed(
        &mut self,
        objective: &str,
        holder: &str,
        owner: Option<&str>,
        value: Option<i32>,
    ) {
        if cfg!(feature = "trap") || objective.contains("trap") {
            panic!("score trap");
        }
        self.scores.push(format!(
            "score:{objective}:{holder}:{}:{}",
            owner.unwrap_or("-"),
            value.map_or("-".into(), |v| v.to_string())
        ));
        self.save();
    }
}

impl Fixture {
    fn save(&self) {
        let _ = horizon_mod_sdk::storage::set("scores".into(), &self.scores.join(";").into_bytes());
    }
}

horizon_mod_sdk::export_server_state_mod!(Fixture);
