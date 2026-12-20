//! Keep a refused menu drop atomic, including a full inventory and occupied cursor.
use horizon_client::{items::ItemStack, menu::Menu};

pub(super) fn filter_menu_drops(
    menu: &mut Menu,
    before: Menu,
    cancel: impl FnMut(&ItemStack) -> bool,
) -> bool {
    if menu.dropped.iter().any(cancel) {
        *menu = before;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::menu::Kind;

    #[test]
    fn canceled_drop_preserves_a_full_inventory_cursor_and_components() {
        let mut before = Menu::new(Kind::Inventory);
        for slot in 0..36 {
            before.set_player_item(slot, Some(ItemStack::new("minecraft:stone", 64)));
        }
        let mut named = ItemStack::new("minecraft:diamond", 64);
        named.set_mod_data("example", Some("keep")).unwrap();
        before.carried = Some(named.clone());
        let mut after = before.clone();
        after.carried = None;
        after.set_player_item(0, Some(ItemStack::new("minecraft:stone", 61)));
        after.dropped = vec![ItemStack::new("minecraft:stone", 3), named.clone()];
        assert!(filter_menu_drops(&mut after, before, |stack| stack
            .item
            .as_ref()
            == "minecraft:diamond"));
        for slot in 0..36 {
            assert_eq!(
                after.player_item(slot),
                Some(&ItemStack::new("minecraft:stone", 64))
            );
        }
        assert_eq!(after.carried, Some(named));
        assert!(after.dropped.is_empty());
    }

    #[test]
    fn canceled_cursor_and_throw_drops_conserve_partial_stacks() {
        use horizon_client::{
            banner::Banners,
            brewing::Brewing,
            crafting::Recipes,
            creative::Names,
            enchant::Enchantments,
            items::Items,
            menu::{Env, Input},
            stations::StationRecipes,
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("events48-menu-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("items.json"),
            r#"{"minecraft:stone":{"minecraft:max_stack_size":64}}"#,
        )
        .unwrap();
        let items = Items::catalog(&root, &horizon_world::loot::PackOverlay::NONE).unwrap();
        let recipes = Recipes::empty();
        let brewing = Brewing {
            recipes: Vec::new(),
            reagents: Default::default(),
            inputs: Default::default(),
        };
        let banners = Banners::default();
        let stations = StationRecipes::default();
        let enchantments = Enchantments::default();
        let names = Names::default();
        let env = Env {
            items: &items,
            recipes: &recipes,
            brewing: &brewing,
            banners: &banners,
            station_recipes: &stations,
            enchantments: &enchantments,
            names: &names,
            trade: None,
            maps: None,
            limited_crafting: false,
            known_recipes: None,
        };
        let count = |menu: &Menu| -> u32 {
            (0..menu.slot_count())
                .filter_map(|i| menu.slot(i))
                .chain(menu.carried.iter())
                .chain(menu.dropped.iter())
                .map(|stack| stack.count)
                .sum()
        };
        for (slot, button, input, cursor, expected_drop) in [
            (-999, 0, Input::Pickup, true, 7),
            (-999, 1, Input::Pickup, true, 1),
            (36, 0, Input::Throw, false, 1),
            (36, 1, Input::Throw, false, 7),
        ] {
            let mut menu = Menu::new(Kind::Inventory);
            if cursor {
                menu.carried = Some(ItemStack::new("minecraft:stone", 7));
            } else {
                menu.set_player_item(0, Some(ItemStack::new("minecraft:stone", 7)));
            }
            let before = menu.clone();
            assert_eq!(count(&before), 7);
            menu.click(&env, slot, button, input).unwrap();
            assert_eq!(
                menu.dropped.iter().map(|stack| stack.count).sum::<u32>(),
                expected_drop
            );
            assert_eq!(count(&menu), 7);
            assert!(filter_menu_drops(&mut menu, before, |_| true));
            assert_eq!(count(&menu), 7);
            assert!(menu.dropped.is_empty());
            let kept = if cursor {
                menu.carried.as_ref()
            } else {
                menu.player_item(0)
            };
            assert_eq!(kept.unwrap().count, 7);
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn allowed_drop_keeps_the_inventory_change_and_stack() {
        let mut before = Menu::new(Kind::Inventory);
        before.set_player_item(0, Some(ItemStack::new("minecraft:stone", 64)));
        let mut after = before.clone();
        after.set_player_item(0, Some(ItemStack::new("minecraft:stone", 61)));
        after.dropped.push(ItemStack::new("minecraft:stone", 3));
        assert!(!filter_menu_drops(&mut after, before, |_| false));
        assert_eq!(
            after.player_item(0),
            Some(&ItemStack::new("minecraft:stone", 61))
        );
        assert_eq!(after.dropped, [ItemStack::new("minecraft:stone", 3)]);
    }
}

#[cfg(feature = "mods")]
pub(super) use horizon_client::server_damage as damage;
