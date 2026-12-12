//! One command per API 46 import, exercised across the actual sandbox.
use horizon_mod_sdk::server::{Args, bossbars, scoreboard, teams};
const PLAYER: &str = "00000000-0000-0000-0000-000000000001";
pub fn run(args: &Args) -> Result<Option<String>, String> {
    let op = args.text().trim();
    if op == "trap" {
        bossbars::create("bar", "Title", "pink", "progress")?;
        scoreboard::create_objective("obj", "Title")?;
        scoreboard::set_score("obj", "Alice", 1)?;
        scoreboard::set_display_slot("sidebar", Some("obj"))?;
        teams::create("team")?;
        teams::add_member("team", "Alice")?;
        panic!("API 46 unload fixture");
    }

    if op.starts_with("boss-") {
        bossbars::create("bar", "Title", "pink", "progress")?;
        match op {
            "boss-create" => (),
            "boss-progress" => bossbars::set_progress("bar", 0.25)?,
            "boss-title" => bossbars::set_title("bar", "New title")?,
            "boss-colour" => bossbars::set_colour("bar", "blue")?,
            "boss-add-player" => bossbars::add_player("bar", PLAYER)?,
            "boss-remove-player" => {
                bossbars::add_player("bar", PLAYER)?;
                bossbars::remove_player("bar", PLAYER)?;
            }
            "boss-remove" => bossbars::remove("bar")?,
            _ => return Err("unknown boss operation".into()),
        }
    } else if op.starts_with("score-") {
        scoreboard::create_objective("obj", "Title")?;
        match op {
            "score-create" => (),
            "score-remove" => scoreboard::remove_objective("obj")?,
            "score-display" => scoreboard::set_display_slot("sidebar", Some("obj"))?,
            "score-set" => scoreboard::set_score("obj", "Alice", 7)?,
            "score-add" => {
                scoreboard::set_score("obj", "Alice", 7)?;
                scoreboard::add_score("obj", "Alice", -2)?;
            }
            "score-reset" => {
                scoreboard::set_score("obj", "Alice", 7)?;
                scoreboard::reset_score("obj", "Alice")?;
            }
            _ => return Err("unknown score operation".into()),
        }
    } else if op.starts_with("team-") {
        teams::create("team")?;
        match op {
            "team-create" => (),
            "team-remove" => teams::remove("team")?,
            "team-add" => teams::add_member("team", "Alice")?,
            "team-remove-member" => {
                teams::add_member("team", "Alice")?;
                teams::remove_member("team", "Alice")?;
            }
            "team-colour" => teams::set_colour("team", Some("red"))?,
            "team-fire" => teams::set_friendly_fire("team", false)?,
            "team-visibility" => teams::set_name_tag_visibility("team", "hideForOtherTeams")?,
            _ => return Err("unknown team operation".into()),
        }
    } else {
        return Err("unknown display operation".into());
    }
    Ok(Some("displays46 ok".into()))
}
