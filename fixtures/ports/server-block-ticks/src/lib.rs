//! API 68 server block tick fixture: watches stone, subscribes to all three
//! families and reports callbacks through broadcast lines. Commands configure
//! watch/subscription and test reschedule replies and trapping.
use horizon_mod_sdk::{
    server::{Args, BlockPos, Player, Registration, ServerMod, players},
    server_block_ticks,
};

const ID: &str = "sbt68";

struct Port {
    mode: String,
    next_x: i32,
}

impl Port {
    fn event(&self, line: String) {
        if self.mode == "trap" {
            let _ = server_block_ticks::reschedule(("minecraft:overworld", 0, 64, 0), 1);
            players::broadcast("discard this trapped output");
            panic!("fixture trap");
        }
        if self.mode == "spin" {
            loop {
                std::hint::black_box(0);
            }
        }
        if self.mode == "resched" {
            if let Some(rest) = line.strip_prefix("scheduled ") {
                let mut parts = rest.split_whitespace();
                if let (Some(x), Some(y), Some(z)) = (parts.next(), parts.next(), parts.next())
                    && let (Ok(x), Ok(y), Ok(z)) =
                        (x.parse::<i32>(), y.parse::<i32>(), z.parse::<i32>())
                {
                    let _ = server_block_ticks::reschedule(("minecraft:overworld", x, y, z), 1);
                }
            }
        }
        players::broadcast(&format!("{ID} {line}"));
    }
}

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        server_block_ticks::watch(&["minecraft:stone".to_string()])?;
        server_block_ticks::subscribe(true, true, true);
        Ok((
            Self {
                mode: String::new(),
                next_x: 1,
            },
            Registration::new().command(ID),
        ))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        let text = args.text().trim();
        match text {
            "watch-none" => {
                server_block_ticks::watch(&[])?;
                Ok(Some(format!("{ID} ok")))
            }
            "watch-stone" => {
                server_block_ticks::watch(&["minecraft:stone".to_string()])?;
                Ok(Some(format!("{ID} ok")))
            }
            "watch-bad" => {
                let err = server_block_ticks::watch(&["not an id".to_string()]).unwrap_err();
                Ok(Some(format!("{ID} err {err}")))
            }
            "sub-none" => {
                server_block_ticks::subscribe(false, false, false);
                Ok(Some(format!("{ID} ok")))
            }
            "sub-all" => {
                server_block_ticks::subscribe(true, true, true);
                Ok(Some(format!("{ID} ok")))
            }
            "resched-large" => {
                let err = server_block_ticks::reschedule(("minecraft:overworld", 0, 64, 0), 72001)
                    .unwrap_err();
                Ok(Some(format!("{ID} err {err}")))
            }
            "resched-burst" => {
                let mut ok = 0;
                let mut err = String::new();
                for _ in 0..64 {
                    let x = self.next_x;
                    self.next_x += 1;
                    match server_block_ticks::reschedule(("minecraft:overworld", x, 64, 0), 3) {
                        Ok(()) => ok += 1,
                        Err(e) => {
                            if err.is_empty() {
                                err = e;
                            }
                        }
                    }
                }
                Ok(Some(format!("{ID} burst {ok} {err}")))
            }
            "delay-zero" => {
                let err = server_block_ticks::reschedule(("minecraft:overworld", 0, 64, 0), 0)
                    .unwrap_err();
                Ok(Some(format!("{ID} err {err}")))
            }
            "resched-present" => {
                let result = server_block_ticks::reschedule(("minecraft:overworld", 0, 64, 0), 3);
                Ok(Some(match result {
                    Ok(()) => format!("{ID} resched ok"),
                    Err(e) => format!("{ID} resched err {e}"),
                }))
            }
            "resched-none" => {
                let result =
                    server_block_ticks::reschedule(("minecraft:overworld", 9999, 64, 0), 3);
                Ok(Some(match result {
                    Ok(()) => format!("{ID} resched ok"),
                    Err(e) => format!("{ID} resched err {e}"),
                }))
            }
            "trap-command" => {
                players::broadcast("discard this trapped output");
                panic!("fixture trap");
            }
            other => {
                self.mode = other.to_owned();
                Ok(Some(format!("{ID} mode {other}")))
            }
        }
    }

    fn block_tick_scheduled(&mut self, pos: BlockPos, state: &str, due: u64) {
        self.event(format!(
            "scheduled {} {} {} {state} {due}",
            pos.x, pos.y, pos.z
        ));
    }

    fn block_tick_random(&mut self, dimension: &str, x: i32, y: i32, z: i32, state: &str) {
        self.event(format!("random {dimension} {x} {y} {z} {state}"));
    }

    fn block_tick_neighbour(
        &mut self,
        dimension: &str,
        x: i32,
        y: i32,
        z: i32,
        state: &str,
        from: &str,
    ) {
        self.event(format!("neighbour {dimension} {x} {y} {z} {state} {from}"));
    }

    fn block_tick_ticked(
        &mut self,
        dimension: &str,
        x: i32,
        y: i32,
        z: i32,
        state: &str,
        late: u32,
    ) {
        self.event(format!("ticked {dimension} {x} {y} {z} {state} {late}"));
    }
}

horizon_mod_sdk::export_server_mod!(Port);
