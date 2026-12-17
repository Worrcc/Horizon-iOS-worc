//! API 62: bounded, shared fluid reservations and live commit rules.
use super::*;
use server_bindings::horizon::mods::fluids::{self, FluidPos};

pub type FluidKey = (String, i32, i32, i32);
#[derive(Clone, Default)]
pub(super) struct Reservations {
    tick: u64,
    stores: HashMap<FluidKey, FluidStats>,
}
pub(super) type Ledger = Arc<Mutex<Reservations>>;

#[derive(Clone, Debug, PartialEq)]
pub enum FluidAction {
    Capacity(u32),
    Insert(String, u32),
    Extract(Option<String>, u32),
    Transfer(String, u32),
}
#[derive(Clone, Debug, PartialEq)]
pub struct FluidChange {
    pub mod_id: String,
    pub from: FluidKey,
    pub to: Option<FluidKey>,
    pub action: FluidAction,
}

fn fluid_id(id: &str) -> bool {
    id.len() <= 256
        && resource_id(id)
        && (matches!(id, "minecraft:water" | "minecraft:lava") || !id.starts_with("minecraft:"))
}
fn valid(s: &FluidStats) -> bool {
    s.capacity <= 1_000_000
        && s.amount <= s.capacity
        && (s.amount > 0) == s.fluid.is_some()
        && s.fluid.as_deref().is_none_or(fluid_id)
}

impl FluidChange {
    /// Recheck both endpoints before publishing either. Used by the live
    /// server and by reservations; errors leave the inputs untouched.
    pub fn apply(&self, from: &mut FluidStats, to: Option<&mut FluidStats>) -> Result<u32, String> {
        if !valid(from) {
            return Err("malformed fluid store".into());
        }
        let mut next = from.clone();
        let moved = match &self.action {
            FluidAction::Capacity(capacity) => {
                if !(1..=1_000_000).contains(capacity) {
                    return Err("fluid capacity must be 1..1,000,000".into());
                }
                if next.capacity != 0 && next.capacity != *capacity {
                    return Err("fluid capacity is already set".into());
                }
                next.capacity = *capacity;
                0
            }
            FluidAction::Insert(fluid, amount) => {
                if !fluid_id(fluid) {
                    return Err("invalid fluid id".into());
                }
                if next.capacity == 0 {
                    return Err("fluid capacity is not initialized".into());
                }
                if next.fluid.as_ref().is_some_and(|f| f != fluid) {
                    return Err("fluid kinds differ".into());
                }
                let moved = (*amount).min(next.capacity - next.amount);
                next.amount += moved;
                if next.amount > 0 {
                    next.fluid = Some(fluid.clone());
                }
                moved
            }
            FluidAction::Extract(fluid, amount) => {
                if fluid.as_deref().is_some_and(|f| !fluid_id(f)) {
                    return Err("invalid fluid id".into());
                }
                let moved = if fluid
                    .as_ref()
                    .is_none_or(|f| Some(f) == next.fluid.as_ref())
                {
                    (*amount).min(next.amount)
                } else {
                    0
                };
                next.amount -= moved;
                moved
            }
            FluidAction::Transfer(fluid, amount) => {
                let target = to.ok_or("fluid destination missing")?;
                if self
                    .to
                    .as_ref()
                    .is_none_or(|to| to == &self.from || to.0 != self.from.0)
                {
                    return Err("fluid transfer requires distinct stores in one dimension".into());
                }
                if !valid(target) || next.capacity == 0 || target.capacity == 0 {
                    return Err("both endpoints must have fluid storage".into());
                }
                if next.fluid.as_ref() != Some(fluid) {
                    return Err("source fluid changed".into());
                }
                if target.fluid.as_ref().is_some_and(|f| f != fluid) {
                    return Err("fluid kinds differ".into());
                }
                let moved = (*amount)
                    .min(next.amount)
                    .min(target.capacity - target.amount);
                next.amount -= moved;
                if moved > 0 {
                    target.fluid = Some(fluid.clone());
                    target.amount += moved;
                }
                moved
            }
        };
        if next.amount == 0 {
            next.fluid = None;
        }
        *from = next;
        Ok(moved)
    }
}

impl State {
    fn fluid_read(&self, key: &FluidKey) -> Result<FluidStats, String> {
        self.machine_position(
            &key.0,
            BlockChangePos {
                x: key.1,
                y: key.2,
                z: key.3,
            },
        )?;
        let saved = self
            .world
            .lock()
            .map_err(|_| "world unavailable")?
            .as_ref()
            .ok_or("world unavailable")?
            .fluid_store(&key.0, key.1, key.2, key.3)
            .ok_or("block has no fluid storage")?;
        if !valid(&saved) {
            return Err("malformed fluid store".into());
        }
        let ledger = self
            .fluid_ledger
            .lock()
            .map_err(|_| "fluid reservations unavailable")?;
        Ok(if ledger.tick == self.snapshot.tick {
            ledger.stores.get(key).cloned().unwrap_or(saved)
        } else {
            saved
        })
    }
    fn fluid_call(&mut self) -> Result<(), String> {
        if !self.server {
            return Err("server only".into());
        }
        if !channel_host::allowance(&mut self.fluid_budget, self.snapshot.tick, 64) {
            return Err("at most 64 fluid calls per mod per tick".into());
        }
        Ok(())
    }
    fn queue_fluid(
        &mut self,
        from: FluidKey,
        to: Option<FluidKey>,
        action: FluidAction,
    ) -> Result<u32, String> {
        let mut source = self.fluid_read(&from)?;
        let mut target = to.as_ref().map(|key| self.fluid_read(key)).transpose()?;
        let plan = FluidChange {
            mod_id: self.id.clone(),
            from,
            to,
            action,
        };
        let moved = plan.apply(&mut source, target.as_mut())?;
        if moved == 0 && !matches!(plan.action, FluidAction::Capacity(_)) {
            return Ok(0);
        }
        let mut ledger = self
            .fluid_ledger
            .lock()
            .map_err(|_| "fluid reservations unavailable")?;
        if ledger.tick != self.snapshot.tick {
            ledger.tick = self.snapshot.tick;
            ledger.stores.clear();
        }
        ledger.stores.insert(plan.from.clone(), source);
        if let Some(key) = &plan.to {
            ledger.stores.insert(key.clone(), target.unwrap());
        }
        self.out.push(Output::FluidChange(plan));
        Ok(moved)
    }
}
fn key(dimension: String, pos: FluidPos) -> FluidKey {
    (dimension, pos.x, pos.y, pos.z)
}
impl fluids::Host for State {
    fn fluid_side(&mut self, dimension: String, pos: FluidPos, _face: i32) -> Option<FluidStats> {
        self.fluid_call().ok()?;
        self.fluid_read(&key(dimension, pos)).ok()
    }
    fn stored_fluid(&mut self, dimension: String, pos: FluidPos) -> Option<String> {
        self.fluid_call().ok()?;
        self.fluid_read(&key(dimension, pos)).ok()?.fluid
    }
    fn set_fluid_capacity(
        &mut self,
        dimension: String,
        pos: FluidPos,
        capacity: u32,
    ) -> Result<(), String> {
        self.fluid_call()?;
        self.queue_fluid(key(dimension, pos), None, FluidAction::Capacity(capacity))
            .map(|_| ())
    }
    fn insert_fluid(
        &mut self,
        dimension: String,
        pos: FluidPos,
        fluid: String,
        amount: u32,
    ) -> Result<u32, String> {
        self.fluid_call()?;
        self.queue_fluid(
            key(dimension, pos),
            None,
            FluidAction::Insert(fluid, amount),
        )
    }
    fn extract_fluid(
        &mut self,
        dimension: String,
        pos: FluidPos,
        fluid: Option<String>,
        amount: u32,
    ) -> Result<u32, String> {
        self.fluid_call()?;
        let from = key(dimension, pos);
        let held = self.fluid_read(&from)?.fluid;
        self.queue_fluid(from, None, FluidAction::Extract(fluid.or(held), amount))
    }
    fn transfer_fluid(
        &mut self,
        dimension: String,
        pos: FluidPos,
        to_dimension: String,
        to: FluidPos,
        amount: u32,
    ) -> Result<u32, String> {
        self.fluid_call()?;
        let from = key(dimension, pos);
        let to = key(to_dimension, to);
        if from == to || from.0 != to.0 {
            return Err("fluid transfer requires distinct stores in one dimension".into());
        }
        let source = self.fluid_read(&from)?;
        let target = self.fluid_read(&to)?;
        if source.capacity == 0 || target.capacity == 0 {
            return Err("both endpoints must have fluid storage".into());
        }
        let Some(fluid) = source.fluid else {
            return Ok(0);
        };
        self.queue_fluid(from, Some(to), FluidAction::Transfer(fluid, amount))
    }
}
impl Mods {
    pub fn wants_fluids(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.fluids_api))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store(fluid: Option<&str>, amount: u32, capacity: u32) -> FluidStats {
        FluidStats {
            fluid: fluid.map(str::to_owned),
            amount,
            capacity,
        }
    }
    fn plan(action: FluidAction) -> FluidChange {
        FluidChange {
            mod_id: "one".into(),
            from: ("dim".into(), 0, 64, 0),
            to: None,
            action,
        }
    }
    #[test]
    fn fluid_commit_rechecks_capacity_kind_and_both_endpoints_without_partial_writes() {
        let mut source = store(None, 0, 0);
        plan(FluidAction::Capacity(10))
            .apply(&mut source, None)
            .unwrap();
        assert!(
            plan(FluidAction::Capacity(11))
                .apply(&mut source, None)
                .is_err()
        );
        assert_eq!(
            plan(FluidAction::Insert("minecraft:water".into(), 20))
                .apply(&mut source, None)
                .unwrap(),
            10
        );
        for id in ["bad id", "minecraft:milk", "minecraft:empty", "x:", ""] {
            let before = source.clone();
            assert!(
                plan(FluidAction::Insert(id.into(), 1))
                    .apply(&mut source, None)
                    .is_err()
            );
            assert_eq!(source, before);
        }
        let mut target = store(None, 0, 8);
        let mut transfer = plan(FluidAction::Transfer("minecraft:water".into(), 9));
        transfer.to = Some(("dim".into(), 1, 64, 0));
        assert_eq!(transfer.apply(&mut source, Some(&mut target)).unwrap(), 8);
        assert_eq!((source.amount, target.amount), (2, 8));
        assert_eq!(transfer.apply(&mut source, Some(&mut target)).unwrap(), 0);
        let before = source.clone();
        assert!(transfer.apply(&mut source, None).is_err());
        assert_eq!(source, before);
        for broken in [
            store(Some("minecraft:lava"), 1, 8),
            store(None, 0, 0),
            store(None, 9, 8),
        ] {
            let mut target = broken.clone();
            assert!(transfer.apply(&mut source, Some(&mut target)).is_err());
            assert_eq!((source.clone(), target), (before.clone(), broken));
        }
        assert_eq!(
            plan(FluidAction::Extract(Some("minecraft:lava".into()), 5))
                .apply(&mut source, None)
                .unwrap(),
            0
        );
        assert_eq!(
            plan(FluidAction::Extract(None, 5))
                .apply(&mut source, None)
                .unwrap(),
            2
        );
        assert_eq!(source.fluid, None);
        assert_eq!(
            plan(FluidAction::Insert("other:sludge".into(), 3))
                .apply(&mut source, None)
                .unwrap(),
            3
        );
        transfer.to = Some(transfer.from.clone());
        let before = (source.clone(), target.clone());
        assert!(transfer.apply(&mut source, Some(&mut target)).is_err());
        assert_eq!((source, target), before);
    }
}
