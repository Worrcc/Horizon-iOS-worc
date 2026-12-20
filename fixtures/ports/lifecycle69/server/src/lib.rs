//! API 69: `server-lifecycle.set-save-begin` opts in to one `save-begin`
//! before each level save, then the API 40 `before-save`/`after-save`.
use horizon_mod_sdk::server::{
    Args, LifecycleConfig, Player, Registration, ServerMod, players, server_hooks, server_lifecycle,
};

const ID: &str = "lifecycle69";

struct Port {
    trap_save_begin: bool,
    spin_save_begin: bool,
    log: Vec<String>,
}

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((
            Self {
                trap_save_begin: false,
                spin_save_begin: false,
                log: Vec::new(),
            },
            Registration::new().command(ID),
        ))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "on" => {
                server_hooks::set_lifecycle_hooks(LifecycleConfig {
                    server_tick: true,
                    player_respawned: false,
                    save: true,
                });
                server_lifecycle::set_save_begin(true);
            }
            // API 40's record again alone: it must not turn save-begin on.
            "save-only" => {
                server_hooks::set_lifecycle_hooks(LifecycleConfig {
                    server_tick: false,
                    player_respawned: false,
                    save: true,
                });
                server_lifecycle::set_save_begin(false);
            }
            "off" => {
                server_hooks::set_lifecycle_hooks(LifecycleConfig {
                    server_tick: false,
                    player_respawned: false,
                    save: false,
                });
                server_lifecycle::set_save_begin(false);
            }
            "log" => return Ok(Some(format!("{ID} log {}", self.log.join("|")))),
            "reset-log" => self.log.clear(),
            "trap-save-begin" => self.trap_save_begin = true,
            "spin-save-begin" => self.spin_save_begin = true,
            _ => return Err("unknown fixture command".into()),
        }
        Ok(Some(format!("{ID} ok")))
    }

    fn server_tick_start(&mut self, tick: u64) {
        self.log.push(format!("start {tick}"));
        players::broadcast(&format!("start {tick}"));
    }

    fn server_tick_end(&mut self, tick: u64) {
        self.log.push(format!("end {tick}"));
        players::broadcast(&format!("end {tick}"));
    }

    fn save_begin(&mut self) {
        self.log.push("save-begin".into());
        // The output before a trap must not reach the game.
        players::broadcast("save-begin");
        assert!(!self.trap_save_begin, "fixture save-begin trap");
        if self.spin_save_begin {
            loop {
                std::hint::black_box(0);
            }
        }
    }

    fn before_save(&mut self) {
        self.log.push("before-save".into());
        players::broadcast("before-save");
    }

    fn after_save(&mut self, saved: bool) {
        self.log.push(format!("after-save {saved}"));
        players::broadcast(&format!("after-save {saved}"));
    }
}

horizon_mod_sdk::export_server_mod!(Port);
