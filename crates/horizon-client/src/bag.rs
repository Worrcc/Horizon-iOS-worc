//! Bags: content items declared with the component `horizon:bag` keep their
//! contents on their own stack (`minecraft:container`), so a bag moves, drops,
//! saves and upgrades as one item. Slots 0.. are storage, `UPGRADES`.. the
//! installed upgrades. Counts may pass the item's stack size with stack upgrades.
use crate::items::{ItemStack, Items};
use std::sync::Arc;

/// Component slot of the first upgrade.
const UPGRADES: usize = 200;
/// Storage cells of one menu page.
const PAGE: usize = 45;
/// Most encoded bytes a bag may grow to: it travels whole in inventory packets.
const MAX_BYTES: usize = 64 * 1024;
/// Most stack upgrades that count in one bag.
const MAX_STACK_UPGRADES: usize = 3;

/// Where a bag is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// Main inventory, hotbar first (0..36).
    Inventory(usize),
    Offhand,
    /// The chest armour slot.
    Worn,
    /// Slot 0 of a content block's container.
    Block((i32, i32, i32)),
}

/// A bag's open menu, kept by the guest; the items stay on the bag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub place: Place,
    /// The bag's item id: another item there closes the menu.
    pub item: Arc<str>,
    pub slots: usize,
    pub upgrades: usize,
    pub page: usize,
}

/// What a menu cell is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Storage(usize),
    Upgrade(usize),
    Previous,
    Next,
    Blank,
}

impl Open {
    pub fn new(items: &Items, place: Place, bag: &ItemStack) -> Option<Self> {
        let (slots, upgrades) = items.get(&bag.item)?.bag?;
        (bag.count == 1).then(|| Self {
            place,
            item: bag.item.clone(),
            slots,
            upgrades,
            page: 0,
        })
    }
    fn pages(&self) -> usize {
        self.slots.div_ceil(PAGE)
    }
    /// Storage rows plus the row of upgrades and page buttons.
    pub fn rows(&self) -> usize {
        self.slots.min(PAGE).div_ceil(9) + 1
    }
    pub fn size(&self) -> usize {
        self.rows() * 9
    }
    pub fn cell(&self, i: usize) -> Cell {
        let storage = (self.rows() - 1) * 9;
        let slot = self.page * PAGE + i;
        match i.checked_sub(storage) {
            None if slot < self.slots => Cell::Storage(slot),
            Some(k) if k < self.upgrades => Cell::Upgrade(k),
            Some(7) if self.pages() > 1 => Cell::Previous,
            Some(8) if self.pages() > 1 => Cell::Next,
            _ => Cell::Blank,
        }
    }
    /// Turns the page a click on cell `i` asks for; false for any other cell.
    pub fn turn(&mut self, i: usize) -> bool {
        self.page = match self.cell(i) {
            Cell::Previous => self.page.checked_sub(1).unwrap_or(self.pages() - 1),
            Cell::Next => (self.page + 1) % self.pages(),
            _ => return false,
        };
        true
    }
    /// The bag's stacks as the page shows them, with the row's buttons.
    pub fn view(&self, bag: &ItemStack) -> Vec<Option<ItemStack>> {
        let button = |item: &str, name: &str| {
            let mut stack = ItemStack::new(item, 1);
            stack.data_mut().custom_name = Some(crate::lan::data::component_nbt(
                &crate::text::Text::tr(name, &[]).component(),
            ));
            Some(stack)
        };
        (0..self.size())
            .map(|i| match self.cell(i) {
                Cell::Storage(n) => get(bag, n).cloned(),
                Cell::Upgrade(n) => get(bag, UPGRADES + n).cloned(),
                Cell::Previous => button("minecraft:arrow", "spectatorMenu.previous_page"),
                Cell::Next => button("minecraft:arrow", "spectatorMenu.next_page"),
                Cell::Blank => button("minecraft:gray_stained_glass_pane", ""),
            })
            .collect()
    }
    /// Puts a page back on the bag; buttons are left out.
    pub fn store(&self, bag: &mut ItemStack, cells: Vec<Option<ItemStack>>) {
        for (i, stack) in cells.into_iter().enumerate().take(self.size()) {
            match self.cell(i) {
                Cell::Storage(n) => set(bag, n, stack),
                Cell::Upgrade(n) => set(bag, UPGRADES + n, stack),
                _ => {}
            }
        }
    }
}

fn get(bag: &ItemStack, slot: usize) -> Option<&ItemStack> {
    let held = &bag.data()?.container;
    held.iter()
        .find(|(n, _)| usize::from(*n) == slot)
        .map(|(_, s)| s)
}

fn set(bag: &mut ItemStack, slot: usize, stack: Option<ItemStack>) {
    if get(bag, slot) == stack.as_ref() {
        return;
    }
    let held = &mut bag.data_mut().container;
    held.retain(|(n, _)| usize::from(*n) != slot);
    if let Some(stack) = stack.filter(|s| s.count > 0) {
        let at = held.partition_point(|(n, _)| usize::from(*n) < slot);
        held.insert(at, (slot as u8, stack));
    }
    bag.tidy();
}

pub fn is_bag(items: &Items, stack: &ItemStack) -> bool {
    items.get(&stack.item).is_some_and(|i| i.bag.is_some())
}

/// The installed upgrades, by upgrade slot.
pub fn upgrades(bag: &ItemStack) -> impl Iterator<Item = (usize, &ItemStack)> {
    let held = bag.data().map_or(&[][..], |d| &d.container);
    held.iter()
        .filter_map(|(n, s)| Some((usize::from(*n).checked_sub(UPGRADES)?, s)))
}

/// Every storage slot the bag's item has.
pub fn storage<'a>(items: &Items, bag: &'a ItemStack) -> Vec<Option<&'a ItemStack>> {
    let slots = items.get(&bag.item).and_then(|i| i.bag).map_or(0, |b| b.0);
    (0..slots).map(|n| get(bag, n)).collect()
}

/// What the installed stack upgrades multiply stack sizes by.
pub fn multiplier(items: &Items, bag: &ItemStack) -> u32 {
    upgrades(bag)
        .filter_map(|(_, s)| items.get(&s.item)?.bag_upgrade)
        .filter(|n| *n > 1)
        .take(MAX_STACK_UPGRADES)
        .product()
}

fn item_max(items: &Items, stack: &ItemStack) -> u32 {
    items.get(&stack.item).map_or(64, |i| i.max_stack).max(1)
}

/// Most of `stack` one storage slot holds; unstackable items stay single.
pub fn slot_max(items: &Items, multiplier: u32, stack: &ItemStack) -> u32 {
    match item_max(items, stack) {
        1 => 1,
        max => max.saturating_mul(multiplier),
    }
}

/// Bags, and boxes holding one, never go inside a bag.
pub fn accepts(items: &Items, stack: &ItemStack) -> bool {
    !is_bag(items, stack)
        && stack.data().is_none_or(|d| {
            (d.container.iter().map(|(_, s)| s))
                .chain(d.bundle_contents.iter())
                .all(|s| accepts(items, s))
        })
}

/// Whether a changed bag may be kept: what it holds fits its slots, its stack
/// upgrades and the size limit. A bag that was already too large may shrink.
pub fn allowed(items: &Items, before: &ItemStack, after: &ItemStack) -> bool {
    let multiplier = multiplier(items, after);
    let stack_upgrades = upgrades(after)
        .filter(|(_, s)| (items.get(&s.item).and_then(|i| i.bag_upgrade)).is_some_and(|n| n > 1))
        .count();
    let grown = |slot: usize, s: &ItemStack| get(before, slot).is_none_or(|b| s.count > b.count);
    let shrunk_limit = multiplier < self::multiplier(items, before);
    stack_upgrades <= MAX_STACK_UPGRADES
        && storage(items, after).iter().enumerate().all(|(n, s)| {
            s.is_none_or(|s| {
                s.count <= slot_max(items, multiplier, s) || !(shrunk_limit || grown(n, s))
            })
        })
        && {
            let size = bytes(after);
            size <= MAX_BYTES || size <= bytes(before)
        }
}

fn bytes(bag: &ItemStack) -> usize {
    crate::item_data::encode_components(bag).map_or(0, |tag| {
        horizon_world::nbt::write_network(&tag, Default::default()).map_or(usize::MAX, |b| b.len())
    })
}

/// Moves as much of `stack` as fits into the bag, matching stacks first; what
/// is left stays in `stack`. Returns how many went in.
pub fn insert(items: &Items, bag: &mut ItemStack, stack: &mut ItemStack) -> u32 {
    if stack.count == 0 || !accepts(items, stack) {
        return 0;
    }
    let (before, held) = (bag.clone(), stack.count);
    let max = slot_max(items, multiplier(items, bag), stack);
    let slots = storage(items, bag).len();
    for empty in [false, true] {
        for n in 0..slots {
            let have = match get(bag, n) {
                None if empty => 0,
                Some(s) if !empty && s.same_item_same_components(stack) => s.count,
                _ => continue,
            };
            let moved = stack.count.min(max.saturating_sub(have));
            if moved > 0 {
                let count = have + moved;
                set(bag, n, Some(ItemStack { count, ..stack.clone() }));
                stack.count -= moved;
            }
            if stack.count == 0 {
                break;
            }
        }
    }
    if !allowed(items, &before, bag) {
        *bag = before;
        stack.count = held;
    }
    held - stack.count
}

/// Takes up to `count` of storage slot `n`, at most one normal stack.
pub fn take(items: &Items, bag: &mut ItemStack, n: usize, count: u32) -> Option<ItemStack> {
    let mut stack = get(bag, n).filter(|_| n < UPGRADES)?.clone();
    let count = count.min(stack.count).min(item_max(items, &stack));
    if count == 0 {
        return None;
    }
    stack.count -= count;
    let taken = ItemStack { count, ..stack.clone() };
    set(bag, n, Some(stack));
    Some(taken)
}
