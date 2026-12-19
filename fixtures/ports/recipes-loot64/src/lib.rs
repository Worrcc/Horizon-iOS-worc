use horizon_mod_sdk::server::*;

// The same table the api64 sandbox guest edits, so the two-mod test sees one
// table's edits from two mods.
const TABLE: &str = "minecraft:chests/a";

struct Port {
    mode: String,
}

impl Port {
    fn event(&self, family: &str, text: String) {
        if self.mode == format!("craft-trap-{family}") {
            panic!("fixture trap");
        }
        if self.mode == format!("craft-spin-{family}") {
            loop {
                std::hint::black_box(0);
            }
        }
        players::broadcast(&format!("{family} {text}"));
    }
}

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        server_hooks::set_event_hooks(EventConfig {
            craft_executing: true,
            ..Default::default()
        });
        Ok((
            Self {
                mode: String::new(),
            },
            Registration::new().command("recipes64"),
        ))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        self.mode = args.text().trim().into();
        let mode = self.mode.clone();
        server_hooks::set_event_hooks(EventConfig {
            craft_executing: !matches!(mode.as_str(), "craft-off" | "craft-trap-off"),
            ..Default::default()
        });
        let edit = loot_tables::LootEdit {
            remove: vec!["minecraft:bone".into()],
            add: vec![loot_tables::LootAddition {
                item: "minecraft:diamond".into(),
                count: 1,
                chance: 1.0,
            }],
        };
        match mode.as_str() {
            "loot-a" => {
                loot_tables::set_table_edit(TABLE, Some(&edit))?;
                loot_tables::set_table_order(TABLE, 10)?;
            }
            "loot-b" => {
                loot_tables::set_table_edit(TABLE, Some(&edit))?;
                loot_tables::set_table_order(TABLE, -5)?;
            }
            "loot-default" => {
                loot_tables::set_table_edit(TABLE, Some(&edit))?;
            }
            "loot-no-edit" => {
                assert!(loot_tables::set_table_order(TABLE, 3).is_err());
                loot_tables::set_table_edit(TABLE, Some(&edit))?;
                loot_tables::set_table_order(TABLE, 3)?;
            }
            "loot-bounds" => {
                loot_tables::set_table_edit(TABLE, Some(&edit))?;
                assert!(loot_tables::set_table_order(TABLE, 1_000_001).is_err());
                assert!(loot_tables::set_table_order(TABLE, -1_000_001).is_err());
                loot_tables::set_table_order(TABLE, -1_000_000)?;
            }
            "loot-cap" => {
                loot_tables::set_table_edit(TABLE, Some(&edit))?;
                for _ in 0..63 {
                    loot_tables::set_table_order(TABLE, 0)?;
                }
                assert!(loot_tables::set_table_order(TABLE, 0).is_err());
            }
            "loot-clear" => loot_tables::set_table_edit(TABLE, None)?,
            "clear" => loot_tables::set_table_edit(TABLE, None)?,
            _ => {}
        }
        Ok(None)
    }

    fn craft_executing(
        &mut self,
        player: &Player,
        recipe: &str,
        grid: &[Option<DeathStack>],
    ) -> Decision {
        let sizes: Vec<String> = (grid.iter())
            .map(|s| match s {
                Some(s) => format!("{}x{}", s.item, s.count),
                None => "-".into(),
            })
            .collect();
        self.event(
            "craft",
            format!("{recipe} {} {}", player.name, sizes.join(",")),
        );
        if self.mode.starts_with("craft-cancel") {
            Decision::Cancel
        } else {
            Decision::Allow
        }
    }
}

horizon_mod_sdk::export_server_mod!(Port);
