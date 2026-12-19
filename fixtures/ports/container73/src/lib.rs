//! API 73: the optional server container click veto. `container73 <mode>`
//! sets this mod's mode: `veto` refuses Alex's clicks, `trap` panics in the
//! callback, `overrun` spins past its fuel budget, and anything else allows.
use horizon_mod_sdk::server::*;

struct Port {
    mode: String,
}

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((
            Self {
                mode: String::new(),
            },
            Registration::new().command("container73"),
        ))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        self.mode = args.text().trim().into();
        Ok(None)
    }

    fn container_click_veto(
        &mut self,
        player: &str,
        _container_id: u32,
        _slot: u32,
        _button: u32,
        _mode: i32,
    ) -> bool {
        match self.mode.as_str() {
            "trap" => {
                players::tell("alex", "container veto trapped output");
                panic!("container veto trapped");
            }
            "overrun" => {
                players::tell("alex", "container veto overrun output");
                loop {
                    std::hint::black_box(0);
                }
            }
            "veto" => player == "Alex",
            _ => false,
        }
    }
}

horizon_mod_sdk::export_server_mod!(Port);
