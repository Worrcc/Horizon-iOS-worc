//! API 46: lend the real saved stores to server guests; restore before engine work.
use super::Game;
use horizon_mods::ServerDisplays;

impl Game<'_> {
    pub(super) fn with_mod_displays<T>(
        &mut self,
        run: impl FnOnce(&mut horizon_mods::Mods) -> T,
    ) -> T {
        let already_lent = self.mods.mods.server_display_loan().is_lent();
        self.lend_mod_displays();
        let result = run(&mut self.mods.mods);
        if !already_lent {
            self.return_mod_displays();
        }
        result
    }

    pub(super) fn take_mod_displays(&mut self) -> ServerDisplays {
        ServerDisplays {
            board: std::mem::take(&mut self.score.board),
            bars: std::mem::take(&mut self.bosses.bars),
        }
    }
    pub(super) fn restore_mod_displays(&mut self, data: ServerDisplays) {
        self.score.board = data.board;
        self.bosses.bars = data.bars;
        self.bosses.sync_mod_listing();
    }
    pub(super) fn lend_mod_displays(&mut self) {
        if self.mods.mods.wants_server_displays() {
            self.lend_initial_mod_displays();
        }
    }
    pub(super) fn lend_initial_mod_displays(&mut self) {
        if self.options.execution_role.is_client()
            || self.remote.is_some()
            || self.world_root.as_os_str().is_empty()
            || self.mods.mods.server_display_loan().is_lent()
        {
            return;
        }
        self.load_scoreboard();
        self.load_bossbars();
        let data = self.take_mod_displays();
        self.mods.mods.lend_server_displays(data);
    }
    pub(super) fn return_mod_displays(&mut self) {
        if let Some(data) = self.mods.mods.take_server_displays() {
            self.restore_mod_displays(data);
            self.sync_score_registries();
            self.ui.registries.bossbars = self.bosses.bars.ids();
        }
    }
    pub(super) fn clear_mod_displays(&mut self) {
        if self.options.execution_role.is_client() || self.world_root.as_os_str().is_empty() {
            return;
        }
        let mut data = self.take_mod_displays();
        for entry in self.mods.mods.entries() {
            if let Some(manifest) = &entry.manifest {
                data.remove_mod(&manifest.id);
            }
        }
        self.restore_mod_displays(data);
    }
}

#[cfg(test)]
mod tests {
    use horizon_client::{
        bossbar::BossBars,
        save,
        scoreboard::{self as sb, RenderType, Scoreboard, Visibility},
    };
    use horizon_mods::ServerDisplays;
    use horizon_world::nbt::Tag;

    #[test]
    fn api46_displays_round_trip_existing_world_files() {
        let dir = std::env::temp_dir().join(format!(
            "horizon-api46-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let files = dir.join("data/minecraft");
        std::fs::create_dir_all(&files).unwrap();
        let mut data = ServerDisplays::default();
        let name = "horizon_mod:test/owned";
        data.bars.add(name, sb::literal("Title"));
        let bar = data.bars.get_mut(name).unwrap();
        bar.players.push([0, 0, 0, 1]);
        bar.value = 25;
        bar.color = "red".into();
        data.board.add_objective(
            name,
            "dummy",
            sb::literal("Title"),
            RenderType::Integer,
            false,
            None,
        );
        data.board.set("Alice", name, 7);
        data.board.set_display_objective("sidebar", Some(name));
        let team = data.board.add_team(name);
        team.allow_friendly_fire = false;
        team.nametag_visibility = Visibility::HideForOtherTeams;
        team.color = Some("red".into());
        data.board.add_to_team("Alice", name);
        data.board.add_team("vanilla");
        data.bars.add("vanilla:bar", sb::literal("Vanilla"));
        for (file, tag) in [
            ("scoreboard.dat", data.board.pack()),
            ("custom_boss_events.dat", data.bars.pack()),
        ] {
            save::write_dat(
                &files.join(file),
                Tag::compound([
                    ("data", tag),
                    ("DataVersion", Tag::Int(horizon_world::DATA_VERSION)),
                ]),
            )
            .unwrap();
        }
        let saved_board = save::read_dat(&files.join("scoreboard.dat")).unwrap();
        let saved_bars = save::read_dat(&files.join("custom_boss_events.dat")).unwrap();
        let mut loaded = ServerDisplays {
            board: Scoreboard::unpack(saved_board.get("data").unwrap()),
            bars: BossBars::unpack(saved_bars.get("data").unwrap()),
        };
        assert_eq!(loaded.board.score("Alice", name).unwrap().value, 7);
        assert_eq!(
            loaded.board.display_objective("sidebar").unwrap().name,
            name
        );
        let team = loaded.board.players_team("Alice").unwrap();
        assert!(!team.allow_friendly_fire);
        assert_eq!(team.nametag_visibility, Visibility::HideForOtherTeams);
        assert_eq!(team.color.as_deref(), Some("red"));
        let bar = loaded.bars.get(name).unwrap();
        assert_eq!(bar.progress(), 0.25);
        assert_eq!(bar.players, [[0, 0, 0, 1]]);
        assert_eq!(bar.color, "red");
        loaded.remove_mod("test");
        assert!(loaded.board.objective(name).is_none());
        assert!(loaded.board.display_objective("sidebar").is_none());
        assert!(loaded.board.players_team("Alice").is_none());
        assert!(loaded.board.tracked().is_empty());
        assert!(loaded.bars.get(name).is_none());
        assert!(loaded.board.team("vanilla").is_some());
        assert!(loaded.bars.get("vanilla:bar").is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
