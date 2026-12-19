use horizon_mod_sdk::server::*;

struct Port {
    mode: String,
}

fn ghoul() -> EntityClass {
    EntityClass {
        name: "ghoul".into(),
        template: "minecraft:zombie".into(),
        width: 0.8,
        height: 2.1,
        eye_height: 1.9,
        category: "monster".into(),
        fire_immune: true,
        max_health: 42.0,
        movement_speed: 0.31,
        attack_damage: 5.5,
        follow_range: 24.0,
    }
}

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        entity_ai::register_class(&ghoul())?;
        entity_ai::set_goals(
            "ghoul",
            &[
                Goal { name: "hunt".into(), priority: 0, flag_bits: 1 },
                Goal { name: "guard".into(), priority: 1, flag_bits: 1 },
                Goal { name: "idle".into(), priority: 2, flag_bits: 0 },
            ],
        )?;
        Ok((
            Self { mode: "stop".into() },
            Registration::new()
                .on_tick()
                .command("entityai")
                .command_with("entityai-spawn", [Argument::text("kind")])
                .command("entityai-query")
                .command("entityai-near"),
        ))
    }

    fn tick(&mut self, _tick: u64) {
        if self.mode == "goal-trap" {
            players::broadcast("from tick before trap");
        }
    }

    fn command(
        &mut self,
        _player: &Player,
        name: &str,
        args: &Args,
    ) -> Result<Option<String>, String> {
        match name {
            "entityai" => {
                let mode = args.text().trim().to_string();
                match mode.as_str() {
                    "one" => {
                        entity_ai::set_goals(
                            "ghoul",
                            &[Goal { name: "hunt".into(), priority: 0, flag_bits: 1 }],
                        )?;
                        self.mode = "keep".into();
                    }
                    "three" => {
                        entity_ai::set_goals(
                            "ghoul",
                            &[
                                Goal { name: "hunt".into(), priority: 0, flag_bits: 1 },
                                Goal { name: "guard".into(), priority: 1, flag_bits: 1 },
                                Goal { name: "idle".into(), priority: 2, flag_bits: 0 },
                            ],
                        )?;
                        self.mode = "keep".into();
                    }
                    "bad" => {
                        let mut bad = ghoul();
                        bad.name = "Bad Name".into();
                        entity_ai::register_class(&bad)?;
                    }
                    "remove" => {
                        entity_ai::remove_class("ghoul")?;
                        self.mode = "stop".into();
                    }
                    "register" => {
                        entity_ai::register_class(&ghoul())?;
                    }
                    "goals-missing" => {
                        entity_ai::goals("missing")?;
                    }
                    _ => self.mode = mode,
                }
                Ok(None)
            }
            "entityai-spawn" => {
                let kind = args.string("kind").unwrap_or_default().to_string();
                entities::spawn(
                    &kind,
                    "minecraft:overworld",
                    Point { x: 1.0, y: 64.0, z: 2.0 },
                    0.0,
                    &[("raised_by".into(), "fixture".into())],
                )?;
                Ok(Some("spawned".into()))
            }
            "entityai-query" => {
                let classes = entity_ai::classes();
                let goals = entity_ai::goals("ghoul").unwrap_or_default();
                let goals: Vec<String> = goals
                    .iter()
                    .map(|g| format!("{}:{}:{}", g.name, g.priority, g.flag_bits))
                    .collect();
                players::broadcast(&format!("classes={} goals={}", classes.join(","), goals.join(",")));
                Ok(None)
            }
            "entityai-near" => {
                let near = entities::near(
                    "minecraft:overworld",
                    Point { x: 1.0, y: 64.0, z: 2.0 },
                    16.0,
                );
                let kinds: Vec<String> = near.iter().map(|e| format!("{}#{}", e.kind, e.id)).collect();
                players::broadcast(&format!("near={}", kinds.join(",")));
                Ok(None)
            }
            _ => Err("unknown command".into()),
        }
    }

    fn goal_tick(&mut self, mob: &Entity, goal: &str, active: bool) -> bool {
        if self.mode == format!("trap-{goal}") {
            players::broadcast("from trapped goal");
            panic!("fixture goal trap");
        }
        if self.mode == format!("spin-{goal}") {
            loop {
                std::hint::black_box(0);
            }
        }
        players::broadcast(&format!(
            "goal mob={} kind={} name={goal} active={active} health={} max={}",
            mob.id, mob.kind, mob.health, mob.max_health
        ));
        if self.mode == "toggle" {
            return !active;
        }
        let keep = self.mode == "keep" || self.mode == format!("keep-{goal}");
        if keep && goal == "hunt" {
            let _ = entities::give_orders(&[(mob.id, Order::Halt)]);
        }
        keep
    }
}

horizon_mod_sdk::export_server_mod!(Port);
