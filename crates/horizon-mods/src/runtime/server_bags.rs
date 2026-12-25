//! API 125: `server-bags`. Reads come from the tick's snapshot; every move is
//! queued and the engine checks it again when it applies it.
use super::*;
use server_bags_bindings::horizon::mods::server_bags as wit;

const CALLS: usize = 64;
const READS: usize = 256;
/// Item ids in one filter, and stacks in one exchange.
const MAX_FILTER: usize = 256;
const MAX_EXCHANGE: usize = 16;

/// Where a bag is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BagPlace {
    MainHand,
    OffHand,
    Inventory(usize),
    Worn,
    Block((i32, i32, i32)),
}

#[derive(Clone, Debug, PartialEq)]
pub struct BagStack {
    pub slot: u32,
    pub item: String,
    pub count: u32,
    pub plain: bool,
}

/// One bag in a snapshot.
#[derive(Clone, Debug)]
pub struct CarriedBag {
    pub place: BagPlace,
    pub held: bool,
    pub item: String,
    pub multiplier: u32,
    pub slots: u32,
    /// Slot, item and each capable mod's own data.
    pub upgrades: Vec<(u32, String, HashMap<String, String>)>,
    pub stacks: Vec<BagStack>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BagFilter {
    pub items: std::collections::HashSet<String>,
    pub deny: bool,
}

impl BagFilter {
    pub fn accepts(&self, item: &str) -> bool {
        self.items.contains(item) != self.deny
    }
}

/// One queued change of a bag.
#[derive(Clone, Debug, PartialEq)]
pub struct BagOp {
    pub player: String,
    pub place: BagPlace,
    pub action: BagAction,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BagAction {
    Open {
        title: String,
    },
    Collect {
        radius: f64,
        accept: BagFilter,
        destroy: std::collections::HashSet<String>,
    },
    Exchange {
        take: Vec<(String, u32)>,
        give: Vec<(String, u32)>,
    },
    Take {
        slot: usize,
        accept: BagFilter,
        max: u32,
    },
    Store {
        slot: usize,
        max: u32,
    },
    MoveBlock {
        pos: (i32, i32, i32),
        into_bag: bool,
        accept: BagFilter,
    },
    Eat {
        slot: usize,
    },
}

fn place(p: wit::Place) -> Result<BagPlace, String> {
    Ok(match p {
        wit::Place::MainHand => BagPlace::MainHand,
        wit::Place::OffHand => BagPlace::OffHand,
        wit::Place::Inventory(n) if n < 36 => BagPlace::Inventory(n as usize),
        wit::Place::Inventory(_) => return Err("inventory slots are 0 to 35".into()),
        wit::Place::Worn => BagPlace::Worn,
        wit::Place::Block(p) => BagPlace::Block(p),
    })
}
fn wit_place(p: BagPlace) -> wit::Place {
    match p {
        BagPlace::MainHand => wit::Place::MainHand,
        BagPlace::OffHand => wit::Place::OffHand,
        BagPlace::Inventory(n) => wit::Place::Inventory(n as u32),
        BagPlace::Worn => wit::Place::Worn,
        BagPlace::Block(p) => wit::Place::Block(p),
    }
}
fn filter(f: wit::Filter) -> Result<BagFilter, String> {
    if f.items.len() > MAX_FILTER {
        return Err(format!("a filter lists at most {MAX_FILTER} items"));
    }
    Ok(BagFilter {
        items: f.items.into_iter().collect(),
        deny: f.deny,
    })
}
fn inventory_slot(slot: u32) -> Result<usize, String> {
    (slot < 36)
        .then_some(slot as usize)
        .ok_or_else(|| "inventory slots are 0 to 35".into())
}

impl State {
    fn bag_call(&mut self, player: &str, kind: &'static str, limit: usize) -> Result<(), String> {
        if !self.bags_enabled {
            return Err("server-bags needs its capability on a server mod".into());
        }
        self.online_player(player)?;
        let tick = self.snapshot.tick;
        if !channel_host::player_allowance(&mut self.bag_budget, kind, player, tick, limit) {
            return Err(format!("at most {limit} calls per mod, player and tick"));
        }
        Ok(())
    }
    fn bag_op(&mut self, player: String, at: wit::Place, action: BagAction) -> Result<(), String> {
        self.bag_call(&player, "bag-moves", CALLS)?;
        let place = place(at)?;
        self.out.push(Output::Bag(BagOp {
            player,
            place,
            action,
        }));
        Ok(())
    }
    fn bags_of(&self, player: &str) -> &[CarriedBag] {
        (self.snapshot.bags.iter())
            .find(|(id, _)| id == player)
            .map_or(&[], |(_, bags)| bags)
    }
}

impl wit::Host for State {
    fn carried(&mut self, player: String) -> Result<Vec<wit::Bag>, String> {
        self.bag_call(&player, "bag-reads", READS)?;
        let bag = |b: &CarriedBag| wit::Bag {
            place: wit_place(b.place),
            held: b.held,
            item: b.item.clone(),
            slots: b.slots,
            multiplier: b.multiplier,
            upgrades: (b.upgrades.iter())
                .map(|(slot, item, data)| wit::Upgrade {
                    slot: *slot,
                    item: item.clone(),
                    data: data.get(&self.id).cloned(),
                })
                .collect(),
        };
        Ok(self.bags_of(&player).iter().map(bag).collect())
    }
    fn stacks(&mut self, player: String, at: wit::Place) -> Result<Vec<wit::BagStack>, String> {
        self.bag_call(&player, "bag-reads", READS)?;
        let place = place(at)?;
        let bag = (self.bags_of(&player).iter())
            .find(|b| b.place == place)
            .ok_or("no bag there")?;
        Ok((bag.stacks.iter())
            .map(|s| wit::BagStack {
                slot: s.slot,
                item: s.item.clone(),
                count: s.count,
                plain: s.plain,
            })
            .collect())
    }
    fn open(&mut self, player: String, at: wit::Place, title: String) -> Result<(), String> {
        if title.len() > 256 {
            return Err("a title is at most 256 bytes".into());
        }
        self.bag_op(player, at, BagAction::Open { title })
    }
    fn collect(
        &mut self,
        player: String,
        at: wit::Place,
        radius: f32,
        accept: wit::Filter,
        destroy: Vec<String>,
    ) -> Result<(), String> {
        if !(0.0..=16.0).contains(&radius) {
            return Err("radius is 0 to 16".into());
        }
        if destroy.len() > MAX_FILTER {
            return Err(format!("destroy lists at most {MAX_FILTER} items"));
        }
        let action = BagAction::Collect {
            radius: f64::from(radius),
            accept: filter(accept)?,
            destroy: destroy.into_iter().collect(),
        };
        self.bag_op(player, at, action)
    }
    fn exchange(
        &mut self,
        player: String,
        at: wit::Place,
        take: Vec<wit::Amount>,
        give: Vec<wit::Amount>,
    ) -> Result<(), String> {
        let list = |amounts: Vec<wit::Amount>| {
            if amounts.len() > MAX_EXCHANGE
                || amounts.iter().any(|a| !(1..=65536).contains(&a.count))
            {
                return Err(format!(
                    "an exchange lists at most {MAX_EXCHANGE} items, 1 to 65536 of each"
                ));
            }
            Ok(amounts.into_iter().map(|a| (a.item, a.count)).collect())
        };
        let action = BagAction::Exchange {
            take: list(take)?,
            give: list(give)?,
        };
        self.bag_op(player, at, action)
    }
    fn take(
        &mut self,
        player: String,
        at: wit::Place,
        slot: u32,
        accept: wit::Filter,
        max: u32,
    ) -> Result<(), String> {
        let action = BagAction::Take {
            slot: inventory_slot(slot)?,
            accept: filter(accept)?,
            max,
        };
        self.bag_op(player, at, action)
    }
    fn store(&mut self, player: String, at: wit::Place, slot: u32, max: u32) -> Result<(), String> {
        let slot = inventory_slot(slot)?;
        self.bag_op(player, at, BagAction::Store { slot, max })
    }
    fn move_block(
        &mut self,
        player: String,
        at: wit::Place,
        pos: (i32, i32, i32),
        into_bag: bool,
        accept: wit::Filter,
    ) -> Result<(), String> {
        let action = BagAction::MoveBlock {
            pos,
            into_bag,
            accept: filter(accept)?,
        };
        self.bag_op(player, at, action)
    }
    fn eat(&mut self, player: String, at: wit::Place, slot: u32) -> Result<(), String> {
        let slot = slot as usize;
        self.bag_op(player, at, BagAction::Eat { slot })
    }
}

impl Mods {
    /// The running mods with capability `server-bags`.
    pub fn bag_mods(&self) -> Vec<String> {
        (self.entries.iter())
            .filter(|e| e.status == Status::Running)
            .filter_map(|e| e.manifest.as_ref())
            .filter(|m| m.capabilities.contains(&crate::Capability::ServerBags))
            .map(|m| m.id.clone())
            .collect()
    }
}
