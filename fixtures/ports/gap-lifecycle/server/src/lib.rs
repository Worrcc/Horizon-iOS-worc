//! `server-hooks.set-lifecycle-hooks` (nothing fires before the opt-in;
//! afterwards tick-start/tick-end/before-save/after-save in call order),
//! traps and fuel exhaustion for every optional callback, and
//! `server-events.player-left` against `player-joined`.
use horizon_mod_sdk::server::{
    Args, LifecycleConfig, Player, Registration, ServerMod, players, server_hooks,
};

const ID: &str = "gap_lifecycle";

struct Port {
    failure: Option<(String, bool)>,
    log: Vec<String>,
}

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        // Joins are on from the registration record; the lifecycle hooks stay
        // off until a command calls `set-lifecycle-hooks`.
        Ok((
            Self {
                failure: None,
                log: Vec::new(),
            },
            Registration::new().on_joins().command(ID),
        ))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "log" => return Ok(Some(format!("{ID} log {}", self.log.join("|")))),
            "reset-log" => self.log.clear(),
            "on" => server_hooks::set_lifecycle_hooks(LifecycleConfig {
                server_tick: true,
                player_respawned: false,
                save: true,
            }),
            mode if mode.starts_with("trap-") || mode.starts_with("spin-") => {
                self.failure = Some((mode[5..].to_owned(), mode.starts_with("spin-")));
            }
            "off" => server_hooks::set_lifecycle_hooks(LifecycleConfig {
                server_tick: false,
                player_respawned: false,
                save: false,
            }),
            _ => return Err("unknown fixture command".into()),
        }
        Ok(Some(format!("{ID} ok")))
    }

    fn reloaded(&mut self, version: u64) {
        self.fail("reload");
        players::broadcast(&format!("reload {version}"));
    }

    fn server_tick_start(&mut self, tick: u64) {
        self.log.push(format!("start {tick}"));
        self.fail("start");
        players::broadcast(&format!("start {tick}"));
    }

    fn server_tick_end(&mut self, tick: u64) {
        self.log.push(format!("end {tick}"));
        self.fail("end");
        players::broadcast(&format!("end {tick}"));
    }

    fn before_save(&mut self) {
        self.log.push("before-save".into());
        self.fail("before-save");
        players::broadcast("before-save");
    }

    fn after_save(&mut self, saved: bool) {
        self.log.push(format!("after-save {saved}"));
        self.fail("after-save");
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

impl Port {
    fn fail(&self, callback: &str) {
        if let Some((target, spin)) = &self.failure
            && target == callback
        {
            players::broadcast(&format!("discard me: {callback}"));
            if *spin {
                loop {
                    std::hint::black_box(0);
                }
            }
            panic!("fixture {callback} trap");
        }
    }
}

horizon_mod_sdk::export_server_mod!(Port);
