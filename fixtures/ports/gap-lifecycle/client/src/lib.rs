//! `client-world.dimension`: the player's dimension as the lent view reports
//! it, none on the title screen (no view lent).
use horizon_mod_sdk::{Mod, Registration, chat, client_world, game};

struct Client {
    mode: String,
}

impl Client {
    fn emit(&self, name: &str, detail: impl std::fmt::Display) {
        assert_ne!(self.mode, name, "fixture trap");
        if self.mode == format!("spin-{name}") {
            loop {
                std::hint::black_box(0);
            }
        }
        chat::show(&format!("{name} {detail}"));
    }
}

impl Mod for Client {
    fn init() -> Result<(Self, Registration), String> {
        Ok((
            Self {
                mode: String::new(),
            },
            Registration::new().command("gap_dim").on_tick(),
        ))
    }

    fn start_tick(&mut self, tick: u64) {
        self.emit("start", tick);
    }
    fn tick(&mut self, tick: u64) {
        self.emit("tick", tick);
    }
    fn end_tick(&mut self, tick: u64) {
        self.emit("end", tick);
    }
    fn shutdown(&mut self) {
        self.emit("shutdown", "done");
    }
    fn connect(&mut self, id: &str) {
        assert_eq!(game::world_id().as_deref(), Some(id));
        self.emit("connect", id);
    }
    fn disconnect(&mut self, id: &str) {
        self.emit("disconnect", id);
    }
    fn world_unload(&mut self, id: &str) {
        self.emit("unload", id);
    }
    fn reloaded(&mut self, version: u64) {
        self.emit("reload", version);
    }

    fn command(&mut self, name: &str, _args: &str) -> Result<Option<String>, String> {
        if name == "gap_dim" && _args.starts_with("mode ") {
            self.mode = _args[5..].into();
            return Ok(None);
        }
        if name == "gap_dim" {
            let line = match client_world::dimension() {
                Some(info) => {
                    format!(
                        "dim {} {} {} {}",
                        info.id, info.min_y, info.height, info.ceiling
                    )
                }
                None => "dim none".into(),
            };
            chat::show(&line);
        }
        Ok(None)
    }
}

horizon_mod_sdk::export_mod!(Client);
