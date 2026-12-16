//! `server-hooks.set-lifecycle-hooks` (nothing fires before the opt-in;
//! afterwards tick-start/tick-end/before-save/after-save in call order) and
//! `server-events.player-left` against `player-joined`.
use horizon_mod_sdk::server::{
    Args, LifecycleConfig, Player, Registration, ServerMod, players, server_hooks,
};

const ID: &str = "gap_lifecycle";

struct Port;

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        // Joins are on from the registration record; the lifecycle hooks stay
        // off until a command calls `set-lifecycle-hooks`.
        Ok((Self, Registration::new().on_joins().command(ID)))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "on" => server_hooks::set_lifecycle_hooks(LifecycleConfig {
                server_tick: true,
                player_respawned: false,
                save: true,
            }),
            "off" => server_hooks::set_lifecycle_hooks(LifecycleConfig {
                server_tick: false,
                player_respawned: false,
                save: false,
            }),
            _ => return Err("unknown fixture command".into()),
        }
        Ok(Some(format!("{ID} ok")))
    }

    fn server_tick_start(&mut self, tick: u64) {
        players::broadcast(&format!("start {tick}"));
    }

    fn server_tick_end(&mut self, tick: u64) {
        players::broadcast(&format!("end {tick}"));
    }

    fn before_save(&mut self) {
        players::broadcast("before-save");
    }

    fn after_save(&mut self, saved: bool) {
        players::broadcast(&format!("after-save {saved}"));
    }

    fn player_joined(&mut self, player: &Player) {
        // They are in `players.online` already.
        players::broadcast(&format!(
            "joined {} online {}",
            player.name,
            players::online().len()
        ));
    }

    fn player_left(&mut self, player: &Player) {
        // They are no longer in `players.online`.
        players::broadcast(&format!(
            "left {} online {}",
            player.name,
            players::online().len()
        ));
    }
}

horizon_mod_sdk::export_server_mod!(Port);
