//! API 46: bounded mod-owned objects in the engine's existing saved stores.
use super::*;
use horizon_client_core::{
    bossbar::{self, BossBar, BossBars},
    scoreboard::{self as sb, RenderType, Scoreboard, Team, Visibility},
    uuid::uuid_from_text,
};
use server_bindings::horizon::mods::{bossbars, scoreboard, teams};
use std::collections::HashSet;

pub const MOD_BOSS_BARS: usize = 16;
pub const BOSS_BAR_PLAYERS: usize = 64;
pub const DISPLAY_TITLE_CHARS: usize = 256;
pub const MOD_OBJECTIVES: usize = 32;
pub const MOD_SCORES: usize = 1024;
pub const MOD_TEAMS: usize = 32;
pub const TEAM_MEMBERS: usize = 256;
pub const DISPLAY_NAME_BYTES: usize = 32;
pub const SCORE_HOLDER_CHARS: usize = 40;
const NAMESPACE: &str = "horizon_mod:";

/// The game lends these stores while a server world is open. No copy or new save format.
#[derive(Default)]
pub struct ServerDisplays {
    pub board: Scoreboard,
    pub bars: BossBars,
}
#[derive(Default)]
pub(super) struct Displays {
    data: Option<ServerDisplays>,
    unloaded: HashSet<String>,
}
pub(super) type DisplaySlot = Arc<Mutex<Displays>>;

fn prefix(id: &str) -> String {
    format!("{NAMESPACE}{id}/")
}
fn local_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > DISPLAY_NAME_BYTES
        || !name.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-')
        })
    {
        return Err("local name must be [a-z0-9_.-]{1,32}".into());
    }
    Ok(())
}
fn title(text: &str) -> Result<(), String> {
    if text.chars().take(DISPLAY_TITLE_CHARS + 1).count() > DISPLAY_TITLE_CHARS
        || text.chars().any(char::is_control)
    {
        return Err("title must be at most 256 characters without controls".into());
    }
    Ok(())
}
fn holder(text: &str) -> Result<(), String> {
    if text.is_empty()
        || text.chars().take(SCORE_HOLDER_CHARS + 1).count() > SCORE_HOLDER_CHARS
        || text.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("holder must be 1..40 characters without whitespace or controls".into());
    }
    Ok(())
}
fn player_uuid(text: &str) -> Result<[i32; 4], String> {
    if text.len() != 36
        || !text.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
    {
        return Err("player must be a hyphenated UUID".into());
    }
    uuid_from_text(text).ok_or_else(|| "invalid player UUID".into())
}
fn bar<'a>(data: &'a mut ServerDisplays, name: &str) -> Result<&'a mut BossBar, String> {
    data.bars
        .get_mut(name)
        .ok_or_else(|| "unknown owned boss bar".into())
}
fn team<'a>(data: &'a mut ServerDisplays, name: &str) -> Result<&'a mut Team, String> {
    data.board
        .team_mut(name)
        .ok_or_else(|| "unknown owned team".into())
}
fn objective(data: &ServerDisplays, name: &str) -> Result<(), String> {
    data.board
        .objective(name)
        .ok_or("unknown owned objective")?;
    Ok(())
}
fn remove_objective(board: &mut Scoreboard, name: &str) {
    // remove_objective alone keeps empty tracked holders; repeated create/remove must stay bounded.
    let scores = board.list_scores(name);
    for score in scores {
        board.reset_one(&score.owner, name);
    }
    board.remove_objective(name);
}
impl ServerDisplays {
    /// Removes only objects carrying this mod's reserved namespace.
    pub fn remove_mod(&mut self, id: &str) {
        let prefix = prefix(id);
        self.remove_matching(|name| name.starts_with(&prefix));
    }
    fn remove_matching(&mut self, remove: impl Fn(&str) -> bool) {
        self.bars.bars.retain(|bar| !remove(&bar.id));
        let names: Vec<_> = self
            .board
            .objectives
            .iter()
            .filter(|o| remove(&o.name))
            .map(|o| o.name.clone())
            .collect();
        for name in names {
            remove_objective(&mut self.board, &name);
        }
        let names: Vec<_> = self
            .board
            .teams
            .iter()
            .filter(|t| remove(&t.name))
            .map(|t| t.name.clone())
            .collect();
        for name in names {
            self.board.remove_team(&name);
        }
    }
}
/// A temporary engine loan, also returned while a synchronous machine request runs.
#[derive(Clone)]
pub struct ServerDisplayLoan(DisplaySlot);
impl ServerDisplayLoan {
    pub fn take(&self) -> Option<ServerDisplays> {
        let mut slot = match self.0.lock() {
            Ok(slot) => slot,
            Err(e) => e.into_inner(),
        };
        slot.data.take()
    }
    pub fn lend(&self, mut data: ServerDisplays) {
        let mut slot = match self.0.lock() {
            Ok(slot) => slot,
            Err(e) => e.into_inner(),
        };
        for id in slot.unloaded.drain() {
            data.remove_mod(&id);
        }
        slot.data = Some(data);
    }
    pub fn is_lent(&self) -> bool {
        match self.0.lock() {
            Ok(slot) => slot.data.is_some(),
            Err(e) => e.into_inner().data.is_some(),
        }
    }
}
impl Mods {
    pub fn wants_server_displays(&self) -> bool {
        self.entries.iter().any(|e| {
            e.status == Status::Running
                && e.manifest.as_ref().is_some_and(|m| {
                    m.capabilities.iter().any(|c| {
                        matches!(
                            c,
                            crate::Capability::Bossbars
                                | crate::Capability::Scoreboard
                                | crate::Capability::Teams
                        )
                    })
                })
        })
    }
    pub fn server_display_loan(&self) -> ServerDisplayLoan {
        ServerDisplayLoan(self.displays.clone())
    }
    pub fn lend_server_displays(&mut self, data: ServerDisplays) {
        self.server_display_loan().lend(data);
    }
    pub fn take_server_displays(&mut self) -> Option<ServerDisplays> {
        let mut data = self.server_display_loan().take()?;
        let active: HashSet<_> = self
            .entries
            .iter()
            .filter(|e| e.status == Status::Running)
            .filter_map(|e| e.run.as_ref())
            .filter(|r| r.store.data().server)
            .map(|r| prefix(&r.store.data().id))
            .collect();
        // Namespaces encode ownership in the vanilla files, including across restarts.
        data.remove_matching(|name| {
            name.starts_with(NAMESPACE) && !active.iter().any(|p| name.starts_with(p))
        });
        Some(data)
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.displays.lock() {
            if let Some(data) = slot.data.as_mut() {
                data.remove_mod(&self.id);
            } else {
                slot.unloaded.insert(self.id.clone());
            }
        }
    }
}
impl State {
    fn display_name(&self, name: &str) -> Result<String, String> {
        local_name(name)?;
        Ok(format!("{}{name}", prefix(&self.id)))
    }
    fn with_displays<T>(
        &self,
        f: impl FnOnce(&mut ServerDisplays, &str) -> Result<T, String>,
    ) -> Result<T, String> {
        if !self.server {
            return Err("server only".into());
        }
        let mut slot = self
            .displays
            .lock()
            .map_err(|_| "display host unavailable")?;
        f(
            slot.data
                .as_mut()
                .ok_or("display host unavailable in this hook")?,
            &prefix(&self.id),
        )
    }
    fn write_score(
        &self,
        name: String,
        owner: String,
        value: i32,
        add: bool,
    ) -> Result<(), String> {
        let name = self.display_name(&name)?;
        holder(&owner)?;
        self.with_displays(|data, prefix| {
            objective(data, &name)?;
            let old = data.board.score(&owner, &name);
            if old.is_none()
                && data
                    .board
                    .scores
                    .values()
                    .map(|s| s.keys().filter(|n| n.starts_with(prefix)).count())
                    .sum::<usize>()
                    >= MOD_SCORES
            {
                return Err("at most 1024 scores per mod".into());
            }
            let value = if add {
                old.map_or(0, |s| s.value)
                    .checked_add(value)
                    .ok_or("score overflow")?
            } else {
                value
            };
            data.board.set(&owner, &name, value);
            Ok(())
        })
    }
}
impl bossbars::Host for State {
    fn create(
        &mut self,
        id: String,
        text: String,
        colour: String,
        style: String,
    ) -> Result<(), String> {
        let id = self.display_name(&id)?;
        title(&text)?;
        if !bossbar::COLORS.contains(&colour.as_str()) || !bossbar::STYLES.contains(&style.as_str())
        {
            return Err("invalid boss bar colour or style".into());
        }
        self.with_displays(|data, prefix| {
            if data.bars.get(&id).is_some() {
                return Err("boss bar already exists".into());
            }
            if data
                .bars
                .bars
                .iter()
                .filter(|b| b.id.starts_with(prefix))
                .count()
                >= MOD_BOSS_BARS
            {
                return Err("at most 16 boss bars per mod".into());
            }
            data.bars.add(&id, sb::literal(&text));
            let bar = bar(data, &id)?;
            bar.color = colour;
            bar.style = style;
            Ok(())
        })
    }
    fn set_progress(&mut self, id: String, progress: f32) -> Result<(), String> {
        let id = self.display_name(&id)?;
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err("progress must be finite and in [0,1]".into());
        }
        self.with_displays(|data, _| {
            let bar = bar(data, &id)?;
            bar.max = 1_000_000;
            bar.value = (progress * 1_000_000.0).round() as i32;
            Ok(())
        })
    }
    fn set_title(&mut self, id: String, text: String) -> Result<(), String> {
        let id = self.display_name(&id)?;
        title(&text)?;
        self.with_displays(|data, _| {
            bar(data, &id)?.name = sb::literal(&text);
            Ok(())
        })
    }
    fn set_colour(&mut self, id: String, colour: String) -> Result<(), String> {
        let id = self.display_name(&id)?;
        if !bossbar::COLORS.contains(&colour.as_str()) {
            return Err("invalid boss bar colour".into());
        }
        self.with_displays(|data, _| {
            bar(data, &id)?.color = colour;
            Ok(())
        })
    }
    fn add_player(&mut self, id: String, player: String) -> Result<(), String> {
        let id = self.display_name(&id)?;
        let player = player_uuid(&player)?;
        self.with_displays(|data, _| {
            let bar = bar(data, &id)?;
            if !bar.players.contains(&player) {
                if bar.players.len() >= BOSS_BAR_PLAYERS {
                    return Err("at most 64 players per bar".into());
                }
                bar.players.push(player);
            }
            Ok(())
        })
    }
    fn remove_player(&mut self, id: String, player: String) -> Result<(), String> {
        let id = self.display_name(&id)?;
        let player = player_uuid(&player)?;
        self.with_displays(|data, _| {
            bar(data, &id)?.players.retain(|p| *p != player);
            Ok(())
        })
    }
    fn remove(&mut self, id: String) -> Result<(), String> {
        let id = self.display_name(&id)?;
        self.with_displays(|data, _| {
            bar(data, &id)?;
            data.bars.remove(&id);
            Ok(())
        })
    }
}
impl scoreboard::Host for State {
    fn create_objective(&mut self, name: String, text: String) -> Result<(), String> {
        let name = self.display_name(&name)?;
        title(&text)?;
        self.with_displays(|data, prefix| {
            if data.board.objective(&name).is_some() {
                return Err("objective already exists".into());
            }
            if data
                .board
                .objectives
                .iter()
                .filter(|o| o.name.starts_with(prefix))
                .count()
                >= MOD_OBJECTIVES
            {
                return Err("at most 32 objectives per mod".into());
            }
            data.board.add_objective(
                &name,
                "dummy",
                sb::literal(&text),
                RenderType::Integer,
                false,
                None,
            );
            Ok(())
        })
    }
    fn remove_objective(&mut self, name: String) -> Result<(), String> {
        let name = self.display_name(&name)?;
        self.with_displays(|data, _| {
            objective(data, &name)?;
            remove_objective(&mut data.board, &name);
            Ok(())
        })
    }
    fn set_display_slot(&mut self, slot: String, name: Option<String>) -> Result<(), String> {
        if !sb::display_slot_valid(&slot) {
            return Err("invalid display slot".into());
        }
        let name = name.as_deref().map(|n| self.display_name(n)).transpose()?;
        self.with_displays(|data, prefix| {
            if let Some(name) = &name {
                objective(data, name)?;
            }
            if data
                .board
                .display
                .get(&slot)
                .is_some_and(|n| !n.starts_with(prefix))
            {
                return Err("display slot belongs to another owner".into());
            }
            data.board.set_display_objective(&slot, name.as_deref());
            Ok(())
        })
    }
    fn set_score(&mut self, name: String, owner: String, value: i32) -> Result<(), String> {
        self.write_score(name, owner, value, false)
    }
    fn add_score(&mut self, name: String, owner: String, amount: i32) -> Result<(), String> {
        self.write_score(name, owner, amount, true)
    }
    fn reset_score(&mut self, name: String, owner: String) -> Result<(), String> {
        let name = self.display_name(&name)?;
        holder(&owner)?;
        self.with_displays(|data, _| {
            objective(data, &name)?;
            data.board.reset_one(&owner, &name);
            Ok(())
        })
    }
}
impl teams::Host for State {
    fn create(&mut self, name: String) -> Result<(), String> {
        let name = self.display_name(&name)?;
        self.with_displays(|data, prefix| {
            if data.board.team(&name).is_some() {
                return Err("team already exists".into());
            }
            if data
                .board
                .teams
                .iter()
                .filter(|t| t.name.starts_with(prefix))
                .count()
                >= MOD_TEAMS
            {
                return Err("at most 32 teams per mod".into());
            }
            data.board.add_team(&name);
            Ok(())
        })
    }
    fn remove(&mut self, name: String) -> Result<(), String> {
        let name = self.display_name(&name)?;
        self.with_displays(|data, _| {
            team(data, &name)?;
            data.board.remove_team(&name);
            Ok(())
        })
    }
    fn add_member(&mut self, name: String, member: String) -> Result<(), String> {
        let name = self.display_name(&name)?;
        holder(&member)?;
        self.with_displays(|data, prefix| {
            let target = team(data, &name)?;
            if !target.players.iter().any(|p| p == &member) && target.players.len() >= TEAM_MEMBERS
            {
                return Err("at most 256 members per team".into());
            }
            if data
                .board
                .players_team(&member)
                .is_some_and(|t| !t.name.starts_with(prefix))
            {
                return Err("member belongs to another owner's team".into());
            }
            data.board.add_to_team(&member, &name);
            Ok(())
        })
    }
    fn remove_member(&mut self, name: String, member: String) -> Result<(), String> {
        let name = self.display_name(&name)?;
        holder(&member)?;
        self.with_displays(|data, _| {
            team(data, &name)?;
            if data
                .board
                .players_team(&member)
                .is_some_and(|t| t.name != name)
            {
                return Err("member belongs to a different team".into());
            }
            data.board.remove_from_team(&member);
            Ok(())
        })
    }
    fn set_colour(&mut self, name: String, colour: Option<String>) -> Result<(), String> {
        let name = self.display_name(&name)?;
        if colour
            .as_ref()
            .is_some_and(|c| !sb::team_colors().any(|v| v == c))
        {
            return Err("invalid team colour".into());
        }
        self.with_displays(|data, _| {
            team(data, &name)?.color = colour;
            Ok(())
        })
    }
    fn set_friendly_fire(&mut self, name: String, enabled: bool) -> Result<(), String> {
        let name = self.display_name(&name)?;
        self.with_displays(|data, _| {
            team(data, &name)?.allow_friendly_fire = enabled;
            Ok(())
        })
    }
    fn set_name_tag_visibility(&mut self, name: String, visibility: String) -> Result<(), String> {
        let name = self.display_name(&name)?;
        let visibility = Visibility::by_name(&visibility).ok_or("invalid name tag visibility")?;
        self.with_displays(|data, _| {
            team(data, &name)?.nametag_visibility = visibility;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn guest(id: &str) -> State {
        let mut state = super::super::entity_tests::state();
        state.id = id.into();
        state.server = true;
        state.displays.lock().unwrap().data = Some(ServerDisplays::default());
        state
    }
    fn create_bar(state: &mut State, id: &str) -> Result<(), String> {
        bossbars::Host::create(
            state,
            id.into(),
            "Title".into(),
            "pink".into(),
            "progress".into(),
        )
    }
    fn create_objective(state: &mut State, name: &str) -> Result<(), String> {
        scoreboard::Host::create_objective(state, name.into(), "Title".into())
    }
    #[test]
    fn api46_validators_bound_unicode_ids_holders_and_uuids() {
        for name in ["", "other:bar", "a/b", "UPPER", "é", &"a".repeat(33)] {
            assert!(local_name(name).is_err(), "{name}");
        }
        assert!(local_name(&"a".repeat(32)).is_ok());
        assert!(title(&"é".repeat(256)).is_ok());
        assert!(title(&"é".repeat(257)).is_err());
        assert!(title("line\nline").is_err());
        assert!(holder(&"é".repeat(40)).is_ok());
        for name in ["", "a b", "a\t", &"é".repeat(41)] {
            assert!(holder(name).is_err());
        }
        assert_eq!(
            player_uuid("00000000-0000-0000-0000-000000000001"),
            Ok([0, 0, 0, 1])
        );
        for name in [
            "",
            "alice",
            "00000000000000000000000000000001",
            "00000000-0000-0000-0000-00000000000g",
            "é0000000-0000-0000-0000-000000000001",
        ] {
            assert!(player_uuid(name).is_err());
        }
    }
    #[test]
    fn api46_boss_caps_and_invalid_writes_are_atomic() {
        let mut state = guest("one");
        for i in 0..MOD_BOSS_BARS {
            create_bar(&mut state, &format!("bar{i}")).unwrap();
        }
        assert!(create_bar(&mut state, "overflow").is_err());
        assert!(create_bar(&mut state, "bar0").is_err());
        for i in 0..BOSS_BAR_PLAYERS {
            bossbars::Host::add_player(
                &mut state,
                "bar0".into(),
                format!("00000000-0000-0000-0000-{i:012x}"),
            )
            .unwrap();
        }
        bossbars::Host::add_player(
            &mut state,
            "bar0".into(),
            "00000000-0000-0000-0000-000000000000".into(),
        )
        .unwrap();
        assert!(
            bossbars::Host::add_player(
                &mut state,
                "bar0".into(),
                "00000000-0000-0000-0000-ffffffffffff".into()
            )
            .is_err()
        );
        for progress in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.1, 1.1] {
            assert!(bossbars::Host::set_progress(&mut state, "bar0".into(), progress).is_err());
        }
        assert!(bossbars::Host::set_colour(&mut state, "bar0".into(), "orange".into()).is_err());
        assert!(bossbars::Host::set_title(&mut state, "bar0".into(), "x".repeat(257)).is_err());
        state
            .with_displays(|data, _| {
                let b = bar(data, "horizon_mod:one/bar0")?;
                assert_eq!(b.value, 0);
                assert_eq!(b.color, "pink");
                assert_eq!(b.name, sb::literal("Title"));
                assert_eq!(b.players.len(), 64);
                Ok(())
            })
            .unwrap();
        bossbars::Host::remove(&mut state, "bar1".into()).unwrap();
        create_bar(&mut state, "replacement").unwrap();
        let mut other = guest("two");
        other.displays = state.displays.clone();
        create_bar(&mut other, "bar0").unwrap();
    }
    #[test]
    fn api46_score_caps_overflow_and_reset_release_capacity() {
        let mut state = guest("one");
        for i in 0..MOD_OBJECTIVES {
            create_objective(&mut state, &format!("obj{i}")).unwrap();
        }
        assert!(create_objective(&mut state, "overflow").is_err());
        for i in 0..MOD_SCORES {
            scoreboard::Host::set_score(&mut state, "obj0".into(), format!("holder{i}"), 0)
                .unwrap();
        }
        assert!(scoreboard::Host::set_score(&mut state, "obj1".into(), "extra".into(), 1).is_err());
        scoreboard::Host::set_score(&mut state, "obj0".into(), "holder0".into(), i32::MAX).unwrap();
        assert!(
            scoreboard::Host::add_score(&mut state, "obj0".into(), "holder0".into(), 1).is_err()
        );
        state
            .with_displays(|data, _| {
                assert_eq!(
                    data.board
                        .score("holder0", "horizon_mod:one/obj0")
                        .unwrap()
                        .value,
                    i32::MAX
                );
                Ok(())
            })
            .unwrap();
        scoreboard::Host::set_score(&mut state, "obj0".into(), "holder0".into(), i32::MIN).unwrap();
        assert!(
            scoreboard::Host::add_score(&mut state, "obj0".into(), "holder0".into(), -1).is_err()
        );
        scoreboard::Host::reset_score(&mut state, "obj0".into(), "holder0".into()).unwrap();
        scoreboard::Host::add_score(&mut state, "obj1".into(), "extra".into(), 1).unwrap();
        scoreboard::Host::remove_objective(&mut state, "obj0".into()).unwrap();
        state
            .with_displays(|data, _| {
                assert_eq!(data.board.tracked(), ["extra"]);
                Ok(())
            })
            .unwrap();
        create_objective(&mut state, "replacement").unwrap();
    }
    #[test]
    fn api46_team_caps_and_ownership_protect_other_teams_and_slots() {
        let mut state = guest("one");
        for i in 0..MOD_TEAMS {
            teams::Host::create(&mut state, format!("team{i}")).unwrap();
        }
        assert!(teams::Host::create(&mut state, "overflow".into()).is_err());
        for i in 0..TEAM_MEMBERS {
            teams::Host::add_member(&mut state, "team0".into(), format!("member{i}")).unwrap();
        }
        teams::Host::add_member(&mut state, "team0".into(), "member0".into()).unwrap();
        assert!(teams::Host::add_member(&mut state, "team0".into(), "extra".into()).is_err());
        teams::Host::remove_member(&mut state, "team0".into(), "member0".into()).unwrap();
        teams::Host::add_member(&mut state, "team0".into(), "extra".into()).unwrap();
        state
            .with_displays(|data, _| {
                data.board.add_team("vanilla");
                data.board.add_team("horizon_mod:two/team");
                data.board.add_to_team("Alice", "vanilla");
                data.board.add_to_team("Bob", "horizon_mod:two/team");
                data.board.add_objective(
                    "vanilla",
                    "dummy",
                    sb::literal("V"),
                    RenderType::Integer,
                    false,
                    None,
                );
                data.board.set_display_objective("sidebar", Some("vanilla"));
                Ok(())
            })
            .unwrap();
        for member in ["Alice", "Bob"] {
            assert!(teams::Host::add_member(&mut state, "team1".into(), member.into()).is_err());
            assert!(teams::Host::remove_member(&mut state, "team1".into(), member.into()).is_err());
        }
        assert!(teams::Host::remove(&mut state, "two/team".into()).is_err());
        assert!(teams::Host::set_colour(&mut state, "team1".into(), Some("pink".into())).is_err());
        assert!(
            teams::Host::set_name_tag_visibility(&mut state, "team1".into(), "sometimes".into())
                .is_err()
        );
        create_objective(&mut state, "own").unwrap();
        assert!(
            scoreboard::Host::set_display_slot(&mut state, "sidebar".into(), Some("own".into()))
                .is_err()
        );
        assert!(scoreboard::Host::set_display_slot(&mut state, "sidebar".into(), None).is_err());
        assert!(scoreboard::Host::set_display_slot(&mut state, "invalid".into(), None).is_err());
        scoreboard::Host::set_display_slot(
            &mut state,
            "sidebar.team.red".into(),
            Some("own".into()),
        )
        .unwrap();
        teams::Host::remove(&mut state, "team1".into()).unwrap();
        teams::Host::create(&mut state, "replacement".into()).unwrap();
    }
    #[test]
    fn api46_unload_cleans_own_objects_and_preserves_other_mods() {
        let mut one = guest("one");
        let mut two = guest("two");
        two.displays = one.displays.clone();
        for state in [&mut one, &mut two] {
            create_bar(state, "bar").unwrap();
            create_objective(state, "obj").unwrap();
            teams::Host::create(state, "team".into()).unwrap();
            let holder = state.id.clone();
            scoreboard::Host::set_score(state, "obj".into(), holder.clone(), 7).unwrap();
            teams::Host::add_member(state, "team".into(), holder).unwrap();
            scoreboard::Host::set_score(state, "obj".into(), "shared".into(), 9).unwrap();
        }
        assert!(bossbars::Host::remove(&mut two, "one/bar".into()).is_err());
        assert!(scoreboard::Host::remove_objective(&mut two, "one/obj".into()).is_err());
        assert!(bossbars::Host::remove(&mut two, "missing".into()).is_err());
        assert!(
            scoreboard::Host::set_score(&mut two, "missing".into(), "Alice".into(), 1).is_err()
        );
        let loan = ServerDisplayLoan(one.displays.clone());
        drop(one);
        two.with_displays(|data, _| {
            assert_eq!(data.bars.bars.len(), 1);
            assert!(data.bars.get("horizon_mod:two/bar").is_some());
            assert_eq!(data.board.objectives.len(), 1);
            assert!(data.board.objective("horizon_mod:two/obj").is_some());
            assert_eq!(data.board.teams.len(), 1);
            assert!(data.board.players_team("one").is_none());
            assert_eq!(data.board.tracked().len(), 2);
            assert_eq!(
                data.board
                    .score("shared", "horizon_mod:two/obj")
                    .unwrap()
                    .value,
                9
            );
            Ok(())
        })
        .unwrap();
        // Unloading between loans is applied before the next guest call.
        let data = loan.take().unwrap();
        drop(two);
        loan.lend(data);
        let data = loan.take().unwrap();
        assert!(data.bars.bars.is_empty());
        assert!(data.board.objectives.is_empty());
        assert!(data.board.teams.is_empty());
    }
    #[test]
    fn api46_no_world_and_client_calls_return_errors() {
        let mut state = guest("one");
        state.server = false;
        assert!(create_bar(&mut state, "bar").is_err());
        state.server = true;
        state.displays.lock().unwrap().data = None;
        assert!(create_bar(&mut state, "bar").is_err());
    }
}
