//! API 64: the crafting-result hook and the loot edit order. The host test's
//! registries have the table `minecraft:chests/a` and items `minecraft:diamond`
//! (64) and `minecraft:saddle` (1).
use horizon_mod_sdk::server::{
    Args, DeathStack, Decision, EventConfig, Player, loot_tables, loot_tables::LootAddition,
    loot_tables::LootEdit, players, server_hooks,
};
const TABLE: &str = "minecraft:chests/a";

fn edit() -> LootEdit {
    LootEdit {
        remove: vec!["minecraft:bone".into()],
        add: vec![LootAddition {
            item: "minecraft:diamond".into(),
            count: 1,
            chance: 1.0,
        }],
    }
}

pub fn enable(on: bool) {
    server_hooks::set_event_hooks(EventConfig {
        craft_executing: on,
        ..Default::default()
    });
}

pub fn run(args: &Args) -> Result<Option<String>, String> {
    match args.text().trim() {
        "enable" => enable(true),
        "loot" => {
            loot_tables::set_table_edit(TABLE, Some(&edit()))?;
            loot_tables::set_table_order(TABLE, 10)?;
            players::broadcast("loot 10");
        }
        "loot-default" => {
            loot_tables::set_table_edit(TABLE, Some(&edit()))?;
            players::broadcast("loot default");
        }
        "loot-no-edit" => {
            assert!(loot_tables::set_table_order(TABLE, 3).is_err());
            loot_tables::set_table_edit(TABLE, Some(&edit()))?;
            loot_tables::set_table_order(TABLE, -5)?;
            players::broadcast("loot -5");
        }
        "loot-clear" => loot_tables::set_table_edit(TABLE, None)?,
        "loot-order-cap" => {
            // A rejected order without an edit still spends one of the tick's 64 calls.
            assert!(loot_tables::set_table_order(TABLE, 3).is_err());
            loot_tables::set_table_edit(TABLE, Some(&edit()))?;
        }
        _ => return Err(format!("unknown api64 mode {}", args.text())),
    }
    Ok(Some("api64 ok".into()))
}

pub fn craft(player: &Player, recipe: &str, grid: &[Option<DeathStack>]) -> Decision {
    if recipe == "test:trap" {
        panic!("craft hook trap");
    }
    if recipe == "test:spin" {
        loop {
            std::hint::spin_loop();
        }
    }
    let slots: Vec<String> = (grid.iter())
        .map(|s| match s {
            Some(s) => format!("{}x{}", s.item, s.count),
            None => "-".into(),
        })
        .collect();
    players::broadcast(&format!("craft {recipe} {} {}", player.id, slots.join(",")));
    if recipe == "test:cancel" {
        Decision::Cancel
    } else {
        Decision::Allow
    }
}
