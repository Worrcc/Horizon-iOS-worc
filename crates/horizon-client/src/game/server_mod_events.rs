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
pub(super) mod damage {
    use horizon_mods::{Mods, ServerPlayer};
    use std::cell::{Cell, RefCell};

    thread_local! {
        static TICK: Cell<bool> = const { Cell::new(false) };
        static CURRENT: RefCell<Option<(Mods, String, Option<(i32, ServerPlayer)>)>> = const { RefCell::new(None) };
    }
    pub struct TickScope(bool);
    pub fn tick_scope(enabled: bool) -> TickScope {
        TickScope(TICK.replace(enabled))
    }
    impl Drop for TickScope {
        fn drop(&mut self) {
            TICK.set(self.0);
        }
    }
    pub fn available() -> bool {
        TICK.get() && CURRENT.with(|slot| slot.try_borrow().is_ok_and(|current| current.is_none()))
    }
    /// Mob AI borrows the game immutably while the tick owns the mod runtime here.
    pub fn world_event(tick: u64, event: horizon_mods::WorldEvent) -> horizon_mods::WorldDecision {
        CURRENT.with(|slot| {
            if let Ok(mut current) = slot.try_borrow_mut()
                && let Some((mods, dimension, _)) = current.as_mut()
            {
                return mods.world_event(tick, dimension, event);
            }
            horizon_mods::WorldDecision::Allow
        })
    }
    pub struct Scope(bool);
    pub fn enter(mods: Mods, dimension: String, player: Option<(i32, ServerPlayer)>) -> Scope {
        CURRENT.with(|slot| *slot.borrow_mut() = Some((mods, dimension, player)));
        Scope(true)
    }
    impl Scope {
        pub fn finish(mut self) -> Mods {
            self.0 = false;
            CURRENT.with(|slot| {
                slot.borrow_mut()
                    .take()
                    .map(|(mods, _, _)| mods)
                    .unwrap_or_default()
            })
        }
    }
    impl Drop for Scope {
        fn drop(&mut self) {
            if self.0 {
                CURRENT.with(|slot| {
                    slot.borrow_mut().take();
                });
            }
        }
    }
    pub fn apply(amount: &mut f32, decision: Option<f32>) -> bool {
        match decision {
            Some(value) => {
                *amount = value;
                false
            }
            None => true,
        }
    }
    pub fn hurt(entity: i32, kind: &str, causing: i32, source: &str, amount: &mut f32) -> bool {
        if !TICK.get() {
            return false;
        }
        CURRENT.with(|slot| {
            let Ok(mut current) = slot.try_borrow_mut() else {
                log::warn!("Horizon: recursive WASM player-damage hook; allowing");
                return false;
            };
            let Some((mods, dimension, player)) = current.as_mut() else {
                return false;
            };
            let attacker = (causing != 0).then_some(causing);
            if let Some((target, player)) = player
                && *target == entity
            {
                let decision = mods.player_damage(player, attacker, *amount, source);
                if apply(amount, decision) {
                    return true;
                }
            }
            let decision = mods.living_damage(dimension, entity, kind, attacker, *amount, source);
            apply(amount, decision)
        })
    }
    pub fn damaged(entity: i32, kind: &str, causing: i32, source: &str, amount: f32) {
        if !TICK.get() || amount <= 0.0 {
            return;
        }
        CURRENT.with(|slot| {
            if let Ok(mut current) = slot.try_borrow_mut()
                && let Some((mods, dimension, _)) = current.as_mut()
            {
                mods.living_damaged(
                    dimension,
                    entity,
                    kind,
                    (causing != 0).then_some(causing),
                    amount,
                    source,
                );
            }
        });
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn server_mod_damage_maps_allow_cancel_and_replace() {
            let mut amount = 8.;
            assert!(!apply(&mut amount, Some(8.)));
            assert_eq!(amount, 8.);
            assert!(apply(&mut amount, None));
            assert_eq!(amount, 8.);
            assert!(!apply(&mut amount, Some(3.)));
            assert_eq!(amount, 3.);
        }
        #[test]
        fn server_mod_damage_reentrant_access_fails_open() {
            let _tick = tick_scope(true);
            let mut amount = 8.;
            CURRENT.with(|slot| {
                let _held = slot.borrow_mut();
                assert!(!available());
                assert!(!hurt(
                    42,
                    "minecraft:player",
                    7,
                    "minecraft:magic",
                    &mut amount
                ));
            });
            assert_eq!(amount, 8.);
        }
        #[test]
        fn server_mod_damage_unset_scope_allows_and_tick_scope_restores() {
            let mut amount = 8.;
            assert!(!hurt(
                42,
                "minecraft:player",
                0,
                "minecraft:fall",
                &mut amount
            ));
            {
                let _tick = tick_scope(true);
                assert!(available());
                assert!(!hurt(
                    42,
                    "minecraft:player",
                    7,
                    "minecraft:magic",
                    &mut amount
                ));
            }
            assert!(!available());
            assert_eq!(amount, 8.);
        }
    }
}
