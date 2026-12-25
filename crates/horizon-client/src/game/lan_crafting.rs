//! Crafting for LAN guests: the inventory's 2x2 grid (window 0) and the
//! crafting table (`minecraft:crafting`) run the host's menu engine
//! (`horizon_client::menu`, `Kind::Inventory` / `Kind::Crafting`) over the
//! guest's inventory, with vanilla's packets: OpenScreen, container clicks
//! and their corrections, and the grid back into the inventory when the menu
//! closes (`AbstractContainerMenu.clearContainer`).
use super::{Game, lan::LanHost};
use horizon_client::{
    containers::BlockEntity,
    furnace::FurnaceCooking,
    items::ItemStack,
    lan::{guest::Guest, menu::Slots},
    menu::{Env, Input, Kind, Menu},
};
use horizon_protocol::packets::play::{self, Clientbound as C};

/// `AbstractContainerMenu.dropOrPlaceInInventory`: actual network disconnects
/// drop inputs; a live close still returns them to the inventory.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuRemoval {
    Live,
    Disconnected,
}

/// The guest's menus the game runs: kept between clicks, so a drag (quick
/// craft) spans them as in vanilla.
#[derive(Default)]
pub(super) struct GuestCrafting {
    /// The inventory menu; its grid lives in the hub's guest.
    inventory: Option<Box<Menu>>,
    /// The open crafting table: its window, state id, menu and block.
    pub(super) table: Option<(i32, i32, Box<Menu>, [i32; 3])>,
    /// The open furnace's or brewing stand's window and menu (`AbstractFurnaceMenu`,
    /// `BrewingStandMenu`); its slots live in the block entity and the hub's
    /// container menu keeps the client in sync.
    pub(super) machine: Option<(i32, Box<Menu>)>,
}

/// ServerboundContainerClickPacket's input.
pub(super) fn input(id: i32) -> Input {
    match id {
        0 => Input::Pickup,
        1 => Input::QuickMove,
        2 => Input::Swap,
        3 => Input::Clone,
        4 => Input::Throw,
        5 => Input::QuickCraft,
        _ => Input::PickupAll,
    }
}

/// The armor's player-container slots, head to feet (`Inventory` 39..36).
const ARMOR: [usize; 4] = [39, 38, 37, 36];
const OFFHAND: usize = 40;

/// The guest's inventory, armor, off hand, selection and carried stack into `menu`.
fn load_player(menu: &mut Menu, g: &Guest) {
    for i in 0..36 {
        menu.set_player_item(i, g.inventory[i].clone());
    }
    for (k, slot) in ARMOR.into_iter().enumerate() {
        menu.set_player_item(slot, g.armor[k].clone());
    }
    menu.set_player_item(OFFHAND, g.offhand.clone());
    menu.selected = g.selected;
    menu.creative = g.creative();
    menu.levels = g.xp_level;
    menu.carried = g.carried.clone();
}

/// `load_player` back.
fn store_player(menu: &mut Menu, g: &mut Guest) {
    for i in 0..36 {
        g.inventory[i] = menu.player_item(i).cloned();
    }
    for (k, slot) in ARMOR.into_iter().enumerate() {
        g.armor[k] = menu.player_item(slot).cloned();
    }
    g.offhand = menu.player_item(OFFHAND).cloned();
    g.carried = menu.carried.take();
}

/// API 64: puts back what a click changed in `menu` since `before`, and the
/// cursor the guest had before it (`cursor`): a cancelled take leaves the
/// grid, the result and the cursor as they were. The cursor is not a slot, so
/// `before` alone would leave the taken result on it.
fn put_back_take(
    menu: &mut Menu,
    env: &Env,
    before: &[Option<ItemStack>],
    cursor: Option<ItemStack>,
) {
    for (s, stack) in before.iter().enumerate() {
        if menu.slot(s) != stack.as_ref() {
            menu.set_slot(env, s, stack.clone());
        }
    }
    menu.carried = cursor;
}

/// Inventory.placeItemBackInInventory for each stack: what doesn't fit is
/// left for Player.drop (creative players keep it too).
fn place_back(menu: &mut Menu, env: &Env, stacks: Vec<ItemStack>) {
    menu.creative = false;
    for mut stack in stacks {
        menu.give(env, &mut stack);
        if stack.count > 0 {
            menu.dropped.push(stack);
        }
    }
}

impl Game<'_> {
    /// `LocalPlayer.doLimitedCrafting`: whether limited crafting is active.
    pub fn limited_crafting(&self) -> bool {
        self.remote.as_ref().map_or_else(
            || self.ui.rules.bool("limited_crafting"),
            |r| r.do_limited_crafting,
        )
    }

    pub(super) fn menu_env(&self) -> Env<'_> {
        Env {
            items: self.items(),
            recipes: self.recipes(),
            brewing: &self.stations().brewing,
            banners: &self.stations().banners,
            station_recipes: &self.stations().recipes,
            enchantments: &self.stations().enchantments,
            names: &self.pack.names,
            trade: None,
            maps: None,
            limited_crafting: self.limited_crafting(),
            known_recipes: Some(&self.level.recipe_book),
        }
    }

    /// Runs `op` on the guest's menu with their inventory copied in and back.
    pub(super) fn guest_menu_op<R>(
        &mut self,
        host: &mut LanHost,
        gi: usize,
        menu: &mut Menu,
        op: impl FnOnce(&mut Menu, &Env) -> R,
    ) -> R {
        // The cartography table reads and makes the host level's maps.
        let maps = (menu.kind() == Kind::Cartography).then(|| {
            let g = &host.hub.guests[gi];
            let held: Vec<ItemStack> = (0..menu.slot_count())
                .filter_map(|s| menu.slot(s).cloned())
                .chain(g.inventory.iter().flatten().cloned())
                .chain(g.carried.clone())
                .collect();
            self.level_maps(&held)
        });
        let env = Env {
            maps: maps.as_ref().map(|m| m as &dyn horizon_client::menu::Maps),
            limited_crafting: host.hub.limited_crafting,
            known_recipes: Some(&host.hub.guests[gi].recipe_book),
            ..self.menu_env()
        };
        load_player(menu, &host.hub.guests[gi]);
        #[cfg(feature = "mods")]
        let undo = self
            .mods
            .mods
            .wants_behaviour(horizon_mods::BehaviourFamily::ItemDropped, "")
            .then(|| menu.clone());
        let result = op(menu, &env);
        #[cfg(feature = "mods")]
        let canceled = if let Some(undo) = undo {
            let conn = host.hub.guests[gi].conn;
            self.as_guest(host, conn, |game| {
                super::server_mod_events::filter_menu_drops(menu, undo, |stack| {
                    game.mod_item_dropped(stack)
                })
            })
            .unwrap_or(false)
        } else {
            false
        };
        #[cfg(not(feature = "mods"))]
        let canceled = false;
        if let Some(maps) = maps.filter(|_| !canceled) {
            self.register_made_maps(maps);
        }
        // A taken anvil result waits for AnvilCraftEvent.Pre: what the click
        // dropped waits with it (lan_station_op throws it or refuses the take).
        let dropped = if menu.anvil_craft.is_some() {
            Vec::new()
        } else {
            std::mem::take(&mut menu.dropped)
        };
        let equipped = std::mem::take(&mut menu.equipped);
        let brewed = std::mem::take(&mut menu.brewed);
        let crafted = std::mem::take(&mut menu.crafted);
        let item_crafted = std::mem::take(&mut menu.item_crafted);
        menu.drops.clear();
        store_player(menu, &mut host.hub.guests[gi]);
        if !brewed.is_empty() {
            let conn = host.hub.guests[gi].conn;
            self.as_guest(host, conn, |g| {
                for stack in &brewed {
                    g.trigger_brewed_potion(stack);
                }
            });
        }
        self.guest_recipe_crafted(host, gi, crafted, item_crafted);
        if !equipped.is_empty() {
            let conn = host.hub.guests[gi].conn;
            self.as_guest(host, conn, |g| {
                for (slot, stack) in equipped {
                    g.player_equipped(slot, stack.as_ref());
                }
            });
        }
        self.drop_guest_items(host, gi, dropped);
        result
    }

    /// What a guest menu's taken results report (`awardUsedRecipes` and
    /// `RecipeManager.onRecipeCrafted`), once the click's changes are kept.
    pub(super) fn guest_recipe_crafted(
        &mut self,
        host: &mut LanHost,
        gi: usize,
        crafted: Vec<(String, Vec<Option<ItemStack>>)>,
        item_crafted: Vec<(String, ItemStack)>,
    ) {
        if !crafted.is_empty() {
            let conn = host.hub.guests[gi].conn;
            self.as_guest(host, conn, |g| {
                for (recipe, ingredients) in &crafted {
                    g.trigger_recipe_crafted(recipe, ingredients);
                }
            });
        }
        if !item_crafted.is_empty() {
            let conn = host.hub.guests[gi].conn;
            self.as_guest(host, conn, |g| {
                let player = g.native_acting_id();
                for (recipe, stack) in &item_crafted {
                    g.native_item_crafted(player, recipe, stack);
                }
            });
        }
    }

    /// API 64: asks the server mods whether guest `gi` may take the result
    /// menu slot 0 holds after a click. `grid` is that menu's crafting input,
    /// 9 slots for a table and 4 for the inventory. `true` when a mod
    /// cancels: the click's changes are put back and nothing is taken.
    /// Called with the live world lent (the guest's body is not swapped in).
    #[cfg(feature = "mods")]
    pub(super) fn mod_craft_executing(
        &mut self,
        host: Option<&LanHost>,
        gi: usize,
        menu: &Menu,
    ) -> bool {
        use crate::game::server_mod_world::encode_machine_stack;
        use horizon_mods::{BehaviourFamily, DeathStack};
        if !self.hears_players()
            || !self
                .mods
                .mods
                .wants_behaviour(BehaviourFamily::CraftExecuting, "")
        {
            return false;
        }
        let Some(g) = host.and_then(|h| h.hub.guests.get(gi)) else {
            return false;
        };
        let Some(recipe) = menu.crafted.first().map(|(id, _)| id.clone()) else {
            return false;
        };
        let players = self.server_players(host);
        let id = super::server_mods::run::uuid_string(g.uuid);
        let Some(player) = players.iter().find(|p| p.id == id).cloned() else {
            return false;
        };
        let n = if menu.kind() == Kind::Inventory { 4 } else { 9 };
        let grid: Vec<Option<DeathStack>> = (1..=n)
            .map(|s| {
                menu.slot(s).and_then(|stack| {
                    encode_machine_stack(stack).map(|stack| DeathStack {
                        item: stack.item,
                        count: stack.count,
                        components: stack.components,
                    })
                })
            })
            .collect();
        let snapshot = self.server_snapshot(players, host);
        self.mods.mods.set_snapshot(snapshot);
        self.mods.mods.set_event_tick(self.ticks);
        self.lend_world(host);
        let canceled =
            self.with_machine_mods(None, |mods| mods.craft_executing(&player, &recipe, &grid));
        self.return_world();
        self.show_mod_output();
        canceled
    }

    /// Not built with mods: nothing to ask.
    #[cfg(not(feature = "mods"))]
    pub(super) fn mod_craft_executing(
        &mut self,
        _host: Option<&LanHost>,
        _gi: usize,
        _menu: &Menu,
    ) -> bool {
        false
    }

    /// A click on the guest's inventory menu (window 0): `InventoryMenu`,
    /// crafting grid included. False for other windows.
    pub(super) fn lan_inventory_click(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        p: &play::ContainerClick,
    ) -> bool {
        if p.container != 0 {
            return false;
        }
        let Some(gi) = host.hub.guests.iter().position(|g| g.conn == conn) else {
            return true;
        };
        if host.hub.guests[gi].spectator() {
            return true;
        }
        let crafting = host.play.entry(conn).or_default();
        let mut menu = crafting
            .crafting
            .inventory
            .take()
            .unwrap_or_else(|| Box::new(Menu::new(Kind::Inventory)));
        let grid = host.hub.guests[gi].craft_grid.clone();
        let cursor = host.hub.guests[gi].carried.clone();
        let (mut changed, before) = self.guest_menu_op(host, gi, &mut menu, |menu, env| {
            for (k, s) in grid.into_iter().enumerate() {
                menu.set_slot(env, 1 + k, s);
            }
            let before: Vec<_> = (0..menu.slot_count())
                .map(|s| menu.slot(s).cloned())
                .collect();
            let _ = menu.click(env, i32::from(p.slot), i32::from(p.button), input(p.input));
            let changed: Vec<_> = (0..menu.slot_count())
                .filter(|&s| menu.slot(s) != before[s].as_ref())
                .collect();
            (changed, before)
        });
        // API 64: a taken result the mods cancel leaves the menu as it was:
        // the grid, the result and the cursor.
        if changed.contains(&0) && self.mod_craft_executing(Some(&*host), gi, &menu) {
            let env = self.menu_env();
            put_back_take(&mut menu, &env, &before, cursor);
            changed.clear();
        }
        let guest = &host.hub.guests[gi];
        let (uuid, name) = (guest.uuid, guest.name.clone());
        let mut result = menu.slot(0).cloned();
        self.native_prepare_item_craft(uuid, &name, None, &mut result);
        let env = self.menu_env();
        menu.set_slot(&env, 0, result);
        let g = &mut host.hub.guests[gi];
        for k in 0..4 {
            g.craft_grid[k] = menu.slot(1 + k).cloned();
        }
        g.craft_result = menu.slot(0).cloned();
        host.play.entry(conn).or_default().crafting.inventory = Some(menu);
        host.hub.inventory_clicked(conn, p, &self.world, &changed);
        true
    }

    /// A click on the guest's open furnace, blast furnace, smoker or brewing stand:
    /// the host's `AbstractFurnaceMenu` (fuel slot, take-only result, quick moves by
    /// recipe and fuel), `BrewingStandMenu` (one bottle per slot, ingredient and
    /// blaze powder slots) or a content mod's menu type (`Kind::Mod`) over the
    /// block entity's slots. False for other windows.
    pub(super) fn lan_machine_click(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        p: &play::ContainerClick,
    ) -> bool {
        let Some(gi) = host.hub.guests.iter().position(|g| g.conn == conn) else {
            return false;
        };
        let Some((pos, mod_type, hidden)) = host.hub.guests[gi]
            .menu
            .as_ref()
            .filter(|m| p.container != 0 && m.window == p.container)
            .and_then(|m| match m.slots {
                Slots::Block(pos) => Some((pos, m.mod_type, m.hidden.clone())),
                _ => None,
            })
        else {
            return false;
        };
        let (kind, items) = match self.world.block_entities.get(&pos) {
            Some(BlockEntity::Furnace(f)) => {
                let recipe = match f.kind.recipe_type() {
                    "minecraft:blasting" => "blasting",
                    "minecraft:smoking" => "smoking",
                    _ => "smelting",
                };
                (Kind::Furnace(recipe), f.items.to_vec())
            }
            Some(BlockEntity::Brewing(b)) => (Kind::Brewing, b.items.to_vec()),
            Some(BlockEntity::Crafter(c)) => (Kind::CrafterBlock, c.items.to_vec()),
            // A content mod's menu type, with its slots' rules.
            Some(BlockEntity::Mod(m)) => match mod_type {
                Some(t) => {
                    let mut items = m.items.clone();
                    items.resize(t.slots, None);
                    (Kind::Mod(t), items)
                }
                None => return false,
            },
            _ => return false,
        };
        let furnace = matches!(kind, Kind::Furnace(_));
        // CrafterBlockEntity.containerData: the disabled slots, then triggered.
        let crafter_data = match self.world.block_entities.get(&pos) {
            Some(BlockEntity::Crafter(c)) => Some((c.disabled, c.triggered)),
            _ => None,
        };
        if host.hub.guests[gi].spectator() {
            // handleContainerClick: nothing changes, and sendAllDataToRemote
            // takes back what the client predicted.
            host.hub.resend_menu(conn, p.container, &self.world);
            return true;
        }
        let mut menu = host
            .play
            .entry(conn)
            .or_default()
            .crafting
            .machine
            .take()
            .filter(|(window, m)| *window == p.container && m.kind() == kind)
            .map_or_else(|| Box::new(Menu::new(kind)), |(_, m)| m);
        for &slot in &hidden {
            menu.hide_slot(slot);
        }
        let changed = self.guest_menu_op(host, gi, &mut menu, |menu, env| {
            for (k, s) in items.iter().enumerate() {
                menu.set_slot(env, k, s.clone());
            }
            // After the slots: setting a disabled slot (CrafterBlockEntity.setItem) enables it.
            if let Some((disabled, triggered)) = crafter_data {
                for (k, d) in disabled.iter().enumerate() {
                    menu.data[k] = i32::from(*d);
                }
                menu.data[9] = i32::from(triggered);
            }
            let before: Vec<_> = (0..menu.slot_count())
                .map(|s| menu.slot(s).cloned())
                .collect();
            let _ = menu.click(env, i32::from(p.slot), i32::from(p.button), input(p.input));
            (0..menu.slot_count())
                .filter(|&s| menu.slot(s) != before[s].as_ref())
                .collect::<Vec<_>>()
        });
        match self.world.block_entities.get_mut(&pos) {
            Some(BlockEntity::Furnace(f)) => {
                for k in 0..3 {
                    f.items[k] = menu.slot(k).cloned();
                }
                // AbstractFurnaceBlockEntity.setItem: only a new input restarts cooking.
                f.input_clicked(world_recipes!(self), items[0].clone());
            }
            // BrewingStandBlockEntity.serverTick notices a new ingredient itself.
            Some(BlockEntity::Brewing(b)) => {
                for k in 0..5 {
                    b.items[k] = menu.slot(k).cloned();
                }
            }
            // The mod's items past its menu's slots stay as they were.
            Some(BlockEntity::Mod(m)) => {
                let n = items.len();
                if m.items.len() < n {
                    m.items.resize(n, None);
                }
                for (k, slot) in m.items.iter_mut().take(n).enumerate() {
                    *slot = menu.slot(k).cloned();
                }
            }
            // CrafterBlockEntity.setItem: filling a disabled slot enables it.
            Some(BlockEntity::Crafter(c)) => {
                for k in 0..9 {
                    c.items[k] = menu.slot(k).cloned();
                    c.disabled[k] = menu.data[k] == 1;
                }
            }
            _ => {}
        }
        // FurnaceResultSlot.checkTakeAchievements: the guest took from the output.
        let count = |s: Option<&ItemStack>| s.map_or(0, |s| s.count);
        if furnace && count(menu.slot(2)) < count(items[2].as_ref()) {
            let at = host.hub.guests[gi].position;
            let guest = &host.hub.guests[gi];
            let output = items[2].as_ref();
            if let Some(output) = output {
                let taken = output.count - count(menu.slot(2));
                self.native_furnace_extract(
                    guest.uuid,
                    &guest.name,
                    [pos.0, pos.1, pos.2],
                    &output.item,
                    taken,
                );
                self.wasm_player_item_smelted(
                    guest.uuid,
                    &guest.name,
                    &output.item,
                    taken,
                );
            }
            self.award_furnace_recipes(pos, at);
        }
        // Slot.setChanged on a changed container slot: BlockEntity.setChanged,
        // so the chunk is saved and comparators read the block again.
        if changed.iter().any(|&s| s < items.len()) {
            self.container_changed(pos);
        }
        host.play.entry(conn).or_default().crafting.machine = Some((p.container, menu));
        host.hub.inventory_clicked(conn, p, &self.world, &changed);
        true
    }

    /// `ServerGamePacketListenerImpl.handleContainerSlotStateChanged`: a
    /// guest's crafter slot toggle (`CrafterBlockEntity.setSlotState`) in
    /// their open crafter window.
    pub(super) fn lan_crafter_slot_state(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        window: i32,
        slot: i32,
        enabled: bool,
    ) {
        let Some(pos) = host
            .hub
            .guest(conn)
            .filter(|g| !g.spectator())
            .and_then(|g| g.menu.as_ref())
            .filter(|m| window != 0 && m.window == window)
            .and_then(|m| match m.slots {
                Slots::Block(pos) => Some(pos),
                _ => None,
            })
        else {
            return;
        };
        if let (Some(BlockEntity::Crafter(c)), Ok(slot)) = (
            self.world.block_entities.get_mut(&pos),
            usize::try_from(slot),
        ) {
            c.set_slot_state(slot, enabled);
            self.world.modified.insert((pos.0 >> 4, pos.2 >> 4));
        }
    }

    /// ServerGamePacketListenerImpl.handlePlaceRecipe: the guest's recipe
    /// book places a known recipe in their inventory grid or crafting table
    /// (`ServerPlaceRecipe`), and answers with a ghost recipe when the items
    /// are missing.
    pub(super) fn lan_place_recipe(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        p: &horizon_protocol::packets::recipes::PlaceRecipe,
    ) {
        use horizon_client::menu::place::PostPlace;
        let Some(gi) = host.hub.guests.iter().position(|g| g.conn == conn) else {
            return;
        };
        let g = &host.hub.guests[gi];
        if g.spectator() {
            return;
        }
        // The server menu uses the world's active data-pack tables, the same
        // tables used by the guest menu below. The base resources can have a
        // different display registry or placement for an overridden recipe.
        let Some(id) = world_stations!(self)
            .recipe_index
            .recipe_of_display(p.recipe)
            .map(str::to_owned)
        else {
            return;
        };
        // An unknown or impossible recipe is refused outright.
        if !g.recipe_book.knows(&id)
            || world_recipes!(self)
                .placement(&id)
                .is_none_or(|placement| placement.impossible())
        {
            return;
        }
        let (player, name) = (g.uuid, g.name.clone());
        self.native_player_recipe_book_click(player, &name, &id, p.use_max);
        let creative = g.creative();
        let placed = if p.container == 0 {
            let crafting = host.play.entry(conn).or_default();
            let mut menu = crafting
                .crafting
                .inventory
                .take()
                .unwrap_or_else(|| Box::new(Menu::new(Kind::Inventory)));
            let grid = host.hub.guests[gi].craft_grid.clone();
            let placed = self.guest_menu_op(host, gi, &mut menu, |menu, env| {
                for (k, s) in grid.into_iter().enumerate() {
                    menu.set_slot(env, 1 + k, s);
                }
                menu.place_recipe(env, &id, p.use_max, creative, None)
            });
            let g = &mut host.hub.guests[gi];
            for k in 0..4 {
                g.craft_grid[k] = menu.slot(1 + k).cloned();
            }
            g.craft_result = menu.slot(0).cloned();
            host.play.entry(conn).or_default().crafting.inventory = Some(menu);
            host.hub.send_inventory(gi);
            placed
        } else if let Some(placed) =
            self.lan_place_furnace_recipe(host, conn, gi, p.container, &id, p.use_max, creative)
        {
            placed
        } else {
            let Some((window, state, mut menu, pos)) = host
                .play
                .get_mut(&conn)
                .and_then(|play| play.crafting.table.take_if(|(w, ..)| *w == p.container))
            else {
                return;
            };
            let placed = self.guest_menu_op(host, gi, &mut menu, |menu, env| {
                menu.place_recipe(env, &id, p.use_max, creative, None)
            });
            host.play.entry(conn).or_default().crafting.table = Some((window, state, menu, pos));
            self.lan_send_table_content(host, conn);
            placed
        };
        if placed == PostPlace::Ghost {
            host.hub.send_ghost_recipe(conn, p.container, &id);
        }
    }

    /// `AbstractFurnaceMenu.handlePlacement` for the guest's open furnace, blast
    /// furnace or smoker `window` (`ServerPlaceRecipe` over its ingredient slot,
    /// the fuel left alone): the block entity's slots and the guest's inventory
    /// run through the host's menu engine, then go back, as a click on it does
    /// (`lan_machine_click`). None when `window` is not such a furnace. As in
    /// vanilla, the recipe's type is not checked against the furnace's: the
    /// client's book only offers its own.
    #[allow(clippy::too_many_arguments)]
    fn lan_place_furnace_recipe(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        gi: usize,
        window: i32,
        id: &str,
        use_max: bool,
        creative: bool,
    ) -> Option<horizon_client::menu::place::PostPlace> {
        let pos = host.hub.guests[gi]
            .menu
            .as_ref()
            .filter(|m| window != 0 && m.window == window && m.mod_type.is_none())
            .and_then(|m| match m.slots {
                Slots::Block(pos) => Some(pos),
                _ => None,
            })?;
        let Some(BlockEntity::Furnace(f)) = self.world.block_entities.get(&pos) else {
            return None;
        };
        let recipe = match f.kind.recipe_type() {
            "minecraft:blasting" => "blasting",
            "minecraft:smoking" => "smoking",
            _ => "smelting",
        };
        let (kind, items) = (Kind::Furnace(recipe), f.items.to_vec());
        let mut menu = host
            .play
            .entry(conn)
            .or_default()
            .crafting
            .machine
            .take()
            .filter(|(w, m)| *w == window && m.kind() == kind)
            .map_or_else(|| Box::new(Menu::new(kind)), |(_, m)| m);
        let placed = self.guest_menu_op(host, gi, &mut menu, |menu, env| {
            for (k, s) in items.iter().enumerate() {
                menu.set_slot(env, k, s.clone());
            }
            menu.place_recipe(env, id, use_max, creative, None)
        });
        let changed = (0..items.len()).any(|k| menu.slot(k) != items[k].as_ref());
        if let Some(BlockEntity::Furnace(f)) = self.world.block_entities.get_mut(&pos) {
            for k in 0..3 {
                f.items[k] = menu.slot(k).cloned();
            }
            // AbstractFurnaceBlockEntity.setItem: only a new input restarts cooking.
            f.input_clicked(world_recipes!(self), items[0].clone());
        }
        if changed {
            self.container_changed(pos);
        }
        host.play.entry(conn).or_default().crafting.machine = Some((window, menu));
        // The furnace's slots and the guest's inventory as they are now.
        host.hub.resend_menu(conn, window, &self.world);
        Some(placed)
    }

    /// The guest opened a crafting table (`CraftingTableBlock.getMenuProvider`).
    pub(super) fn lan_open_crafting(&mut self, host: &mut LanHost, conn: u32, pos: [i32; 3]) {
        if !self.guest_may_open(host, conn, "minecraft:crafting", Some(pos)) {
            return;
        }
        // ServerPlayer.openMenu closes the menu that was open.
        self.guest_close_all(host, conn);
        let title = horizon_protocol::text::translatable("container.crafting", &[]);
        let Some(window) = host.hub.open_window(conn, "minecraft:crafting", title) else {
            return;
        };
        let menu = Box::new(Menu::new(Kind::Crafting));
        host.play.entry(conn).or_default().crafting.table = Some((window, 0, menu, pos));
        self.lan_send_table_content(host, conn);
    }

    /// A click on the guest's crafting table window; false for other windows.
    pub(super) fn lan_crafting_click(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        p: &play::ContainerClick,
    ) -> bool {
        let Some(play) = host.play.get_mut(&conn) else {
            return false;
        };
        let Some((window, state, mut menu, pos)) = play
            .crafting
            .table
            .take_if(|(window, ..)| *window == p.container)
        else {
            return false;
        };
        // handleContainerClick: broadcastFullState only for a click on an old
        // state, else only what the client got wrong. The whole menu after every
        // click would undo the clicks it has predicted since.
        let mut agreed = false;
        let mut canceled = false;
        // A table that is no longer valid takes no clicks (handleContainerClick).
        if let Some(gi) = host.hub.guests.iter().position(|g| g.conn == conn)
            && !host.hub.guests[gi].spectator()
            && self.lan_table_valid(&host.hub.guests[gi], pos)
        {
            let cursor = host.hub.guests[gi].carried.clone();
            let (mut changed, before) = self.guest_menu_op(host, gi, &mut menu, |menu, env| {
                let before: Vec<_> = (0..menu.slot_count())
                    .map(|s| menu.slot(s).cloned())
                    .collect();
                let _ = menu.click(env, i32::from(p.slot), i32::from(p.button), input(p.input));
                let changed: Vec<_> = (0..menu.slot_count())
                    .filter(|&s| menu.slot(s) != before[s].as_ref())
                    .collect();
                (changed, before)
            });
            let guest = &host.hub.guests[gi];
            let (uuid, name) = (guest.uuid, guest.name.clone());
            let mut result = menu.slot(0).cloned();
            let vanilla = result.clone();
            // API 64: a taken result the mods cancel leaves the table as it
            // was: the grid, the result and the cursor untouched.
            if changed.contains(&0) && self.mod_craft_executing(Some(&*host), gi, &menu) {
                canceled = true;
                let env = self.menu_env();
                put_back_take(&mut menu, &env, &before, cursor);
                changed.clear();
            }
            self.native_prepare_item_craft(uuid, &name, Some(pos), &mut result);
            if result != vanilla && !changed.contains(&0) {
                changed.push(0);
            }
            // A canceled take leaves the cursor as the grid change before it left it.
            if canceled {
                self.guest_menu_op(host, gi, &mut menu, |_, _| ());
            }
            // A canceled take still shows the result the grid makes.
            let result = if canceled { before[0].clone() } else { result };
            let env = self.menu_env();
            menu.set_slot(&env, 0, result);
            agreed = p.state == state
                && host.hub.click_agreed(
                    gi,
                    p,
                    menu.slot_count(),
                    &|s| menu.slot(s).cloned(),
                    &changed,
                );
            if agreed {
                // The inventory menu's sync isn't to send what the click settled.
                let g = &mut host.hub.guests[gi];
                for &s in changed.iter().filter(|&&s| s >= 10) {
                    g.menu_sent[s - 1] = menu.slot(s).cloned();
                }
            }
        }
        host.play.entry(conn).or_default().crafting.table = Some((window, state, menu, pos));
        if !agreed {
            self.lan_send_table_content(host, conn);
        }
        true
    }

    /// `CraftingMenu.stillValid`: the block is still a crafting table and the
    /// guest is within reach of it.
    pub(super) fn lan_table_valid(&self, g: &Guest, pos: [i32; 3]) -> bool {
        if pos == super::lan_stations::BAG_STATION {
            return self.carries_bag(g);
        }
        let name = &self
            .res
            .facts()
            .get(self.world.block(pos[0], pos[1], pos[2]))
            .name;
        &**name == "minecraft:crafting_table" && g.within_block_range(pos, 4.0)
    }

    /// `ServerPlayer.tick`'s `stillValid`: a guest's crafting table closes
    /// once it is gone or out of reach, giving its grid back.
    pub(super) fn lan_tables_tick(&mut self, host: &mut LanHost) {
        let invalid: Vec<(u32, i32)> = host
            .play
            .iter()
            .filter_map(|(c, p)| p.crafting.table.as_ref().map(|t| (*c, t.0, t.3)))
            .filter(|&(c, _, pos)| {
                host.hub
                    .guests
                    .iter()
                    .find(|g| g.conn == c)
                    .is_some_and(|g| host.hub.here(g) && !self.lan_table_valid(g, pos))
            })
            .map(|(c, window, _)| (c, window))
            .collect();
        for (conn, window) in invalid {
            self.lan_crafting_closed(host, conn, Some(window));
            host.hub.send_to(
                conn,
                &C::ContainerClose(play::ContainerClose { container: window }),
            );
            if let Some(gi) = host.hub.guests.iter().position(|g| g.conn == conn) {
                self.guest_carried_back(host, gi);
            }
        }
    }

    /// The whole crafting table menu for the client (`sendAllDataToRemote`).
    pub(super) fn lan_send_table_content(&mut self, host: &mut LanHost, conn: u32) {
        let Some(gi) = host.hub.guests.iter().position(|g| g.conn == conn) else {
            return;
        };
        let Some((window, state, menu, _)) = host
            .play
            .get_mut(&conn)
            .and_then(|p| p.crafting.table.as_mut())
        else {
            return;
        };
        *state = (*state + 1) & 0x7FFF;
        let (window, state) = (*window, *state);
        let mut items: Vec<Option<ItemStack>> = (0..10).map(|s| menu.slot(s).cloned()).collect();
        let g = &host.hub.guests[gi];
        items.extend((9..36).chain(0..9).map(|i| g.inventory[i].clone()));
        let carried = g.carried.clone();
        let items = items.iter().map(|s| host.hub.stack(s)).collect();
        let carried = host.hub.stack(&carried);
        host.hub.send_to(
            conn,
            &C::ContainerSetContent(play::ContainerSetContent {
                container: window,
                state,
                items,
                carried,
            }),
        );
        host.hub.guests[gi].inventory_told();
    }

    /// `AbstractContainerMenu.removed` of a crafting menu: the closed window
    /// (`window`; None closes the table whichever it is, and 0 the inventory
    /// menu) gives its grid back to the inventory, what doesn't fit is
    /// dropped. False when no such window is open.
    /// The open crafting table's own slots (result and grid) before the
    /// player's inventory, if the guest has one open.
    pub(super) fn lan_crafting_table_own_slots(host: &LanHost, conn: u32) -> Option<usize> {
        let (_, _, menu, _) = host.play.get(&conn)?.crafting.table.as_ref()?;
        Some(menu.slot_count() - 36)
    }

    pub(super) fn lan_crafting_closed(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        window: Option<i32>,
    ) -> bool {
        self.lan_crafting_removed(host, conn, window, MenuRemoval::Live)
    }

    /// `AbstractContainerMenu.clearContainer`: only input slots are removed;
    /// `dropOrPlaceInInventory` chooses drops for a disconnected player.
    pub(super) fn lan_crafting_removed(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        window: Option<i32>,
        removal: MenuRemoval,
    ) -> bool {
        let Some(gi) = host.hub.guests.iter().position(|g| g.conn == conn) else {
            return false;
        };
        let crafting = &mut host.play.entry(conn).or_default().crafting;
        let grid: Vec<ItemStack> = if window == Some(0) {
            crafting.inventory = None;
            let g = &mut host.hub.guests[gi];
            g.craft_result = None;
            g.craft_grid.iter_mut().filter_map(Option::take).collect()
        } else {
            match crafting
                .table
                .take_if(|(w, ..)| window.is_none_or(|window| *w == window))
            {
                Some((_, _, menu, _)) => (1..10).filter_map(|s| menu.slot(s).cloned()).collect(),
                None => return false,
            }
        };
        if !grid.is_empty() {
            match removal {
                MenuRemoval::Live => self.lan_place_back(host, gi, grid),
                MenuRemoval::Disconnected => self.drop_guest_items(host, gi, grid),
            }
        }
        true
    }

    /// `Inventory.placeItemBackInInventory` of `stacks` for guest `gi`, what
    /// doesn't fit dropped (`clearContainer`).
    pub(super) fn lan_place_back(&mut self, host: &mut LanHost, gi: usize, stacks: Vec<ItemStack>) {
        let mut menu = Menu::new(Kind::Inventory);
        self.guest_menu_op(host, gi, &mut menu, |menu, env| {
            place_back(menu, env, stacks)
        });
    }

    /// A guest left: what their crafting grids and workstation held goes back into their
    /// inventory before it is saved (dropped where they stood if full).
    pub(super) fn lan_crafting_left(&mut self, host: &mut LanHost, g: &mut Guest) {
        // The guest's play state stays: their statistics are awarded and saved
        // after this (`HostEvent::Left`), which removes it.
        let play = host.play.get_mut(&g.conn);
        let mut grid: Vec<ItemStack> = g.craft_grid.iter_mut().filter_map(Option::take).collect();
        g.craft_result = None;
        if let Some(play) = play {
            if let Some((_, _, menu, _)) = play.crafting.table.take() {
                grid.extend((1..10).filter_map(|s| menu.slot(s).cloned()));
            }
            // A workstation's inputs too.
            if let Some(station) = play.station.take() {
                grid.extend(super::lan_stations::station_inputs(&station));
            }
        }
        if grid.is_empty() {
            return;
        }
        let mut menu = Menu::new(Kind::Inventory);
        load_player(&mut menu, g);
        place_back(&mut menu, &self.menu_env(), grid);
        let dropped = std::mem::take(&mut menu.dropped);
        store_player(&mut menu, g);
        for stack in dropped {
            self.spawn_item(stack, g.position, [0.0, 0.1, 0.0], 40);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::{
        banner::Banners, brewing::Brewing, crafting::Recipes, enchant::Enchantments as Enchants,
        stations::StationRecipes,
    };
    use horizon_world::loot::PackOverlay;

    fn stack(item: &str, count: u32) -> Option<ItemStack> {
        Some(ItemStack {
            item: format!("minecraft:{item}").into(),
            count,
            damage: 0,
            extra: None,
        })
    }

    fn sticks(count: u32) -> Option<ItemStack> {
        stack("stick", count)
    }

    fn same(got: Option<&ItemStack>, want: Option<ItemStack>) -> bool {
        got.cloned() == want
    }

    /// A crafting table's menu over the game's data (`.local/horizon-client`),
    /// its grid making 4 sticks (`minecraft:stick`, 1x2 planks) from 2 oak
    /// planks in slots 1 and 4, as a result pickup takes them; skipped without
    /// that data.
    fn with_table(test: impl FnOnce(&Env, Menu)) -> bool {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/horizon-client")
            .join(horizon_core::VANILLA_VERSION);
        if !root.join("items.json").exists() {
            return false;
        }
        let items = horizon_client::items::Items::catalog(&root, &PackOverlay::NONE).unwrap();
        let recipes = Recipes::load(&root, &items, &PackOverlay::NONE).unwrap();
        let brewing = Brewing::load(&root, &items, &PackOverlay::NONE);
        let banners = Banners::load(&root);
        let station_recipes = StationRecipes::load(&root, &items, &PackOverlay::NONE);
        let enchantments = Enchants::default();
        let names = horizon_client::creative::Names::default();
        let env = Env {
            items: &items,
            recipes: &recipes,
            brewing: &brewing,
            banners: &banners,
            station_recipes: &station_recipes,
            enchantments: &enchantments,
            names: &names,
            trade: None,
            maps: None,
            limited_crafting: false,
            known_recipes: None,
        };
        // 0 result, 1..=9 grid, 10..=45 inventory and hotbar.
        let mut menu = Menu::new(Kind::Crafting);
        menu.creative = false;
        menu.set_slot(&env, 1, stack("oak_planks", 1));
        menu.set_slot(&env, 4, stack("oak_planks", 1));
        test(&env, menu);
        true
    }

    /// The click a cancel judges (slot 0, `PICKUP`) and what it changed.
    fn take(env: &Env, menu: &mut Menu) -> (Vec<Option<ItemStack>>, Vec<usize>) {
        let before: Vec<_> = (0..menu.slot_count())
            .map(|s| menu.slot(s).cloned())
            .collect();
        menu.click(env, 0, 0, Input::Pickup).unwrap();
        let changed: Vec<_> = (0..menu.slot_count())
            .filter(|&s| menu.slot(s) != before[s].as_ref())
            .collect();
        (before, changed)
    }

    /// Vanilla's ResultSlot.onTake took the ingredients: 4 sticks are on the
    /// cursor, which a cancel has to put back too (both click paths). Without
    /// the data the test still fails, so its coverage is never skipped.
    #[test]
    fn a_cancelled_take_leaves_no_result_on_the_cursor() {
        assert!(
            with_table(|env, mut menu| {
                let cursor = menu.carried.clone();
                let (before, changed) = take(env, &mut menu);
                assert_eq!(changed, [0, 1, 4], "the result and both planks");
                assert_eq!(menu.slot(0), None);

                assert_eq!(menu.carried.clone().map(|s| s.count), Some(4));
                // lan_inventory_click / lan_crafting_click on a mod's cancel.
                put_back_take(&mut menu, env, &before, cursor);
                assert!(menu.carried.is_none(), "the cursor is as it was");

                assert!(
                    same(menu.slot(0), sticks(4)),
                    "the grid still makes the result"
                );
                for s in [1, 4] {
                    assert!(same(menu.slot(s), stack("oak_planks", 1)));
                }
                // Nothing left to give: the furniture's own drop is untouched.
                assert_eq!(menu.slot(10), None);
            }),
            "needs .local/horizon-client data"
        );
    }

    /// A cancel with the result already on the cursor keeps it, and one that
    /// changed nothing puts back the cursor it was given.
    #[test]
    fn put_back_take_restores_the_cursor_it_was_given() {
        assert!(
            with_table(|env, mut menu| {
                let (before, _) = take(env, &mut menu);
                put_back_take(&mut menu, env, &before, sticks(4));
                assert!(same(menu.carried.as_ref(), sticks(4)));
                put_back_take(&mut menu, env, &before, None);

                assert!(menu.carried.is_none());

                assert!(same(menu.slot(0), sticks(4)));
            }),
            "needs .local/horizon-client data"
        );
    }
}
