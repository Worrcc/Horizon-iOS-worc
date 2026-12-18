//! API 68: capability-gated server block tick watches, subscriptions,
//! shortening requests and event delivery.
use super::*;
use server_block_ticks_bindings::horizon::mods::server_block_ticks;

/// Maximum queued shortening requests a running mod may hold at once.
pub const BLOCK_TICK_RESCHEDULES: usize = 256;
/// Event callbacks delivered per mod per tick across all four families.
pub const BLOCK_TICK_EVENTS: usize = 32;
/// `reschedule` calls accepted per mod per tick.
pub const BLOCK_TICK_RESCHEDULE_CALLS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockTickKind {
    Scheduled,
    Random,
    Neighbour,
    Ticked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockTickEvent {
    Scheduled {
        dimension: String,
        x: i32,
        y: i32,
        z: i32,
        state: String,
        due: u64,
    },
    Random {
        dimension: String,
        x: i32,
        y: i32,
        z: i32,
        state: String,
    },
    Neighbour {
        dimension: String,
        x: i32,
        y: i32,
        z: i32,
        state: String,
        from: String,
    },
    Ticked {
        dimension: String,
        x: i32,
        y: i32,
        z: i32,
        state: String,
        late: u32,
    },
}
impl BlockTickEvent {
    pub fn kind(&self) -> BlockTickKind {
        match self {
            Self::Scheduled { .. } => BlockTickKind::Scheduled,
            Self::Random { .. } => BlockTickKind::Random,
            Self::Neighbour { .. } => BlockTickKind::Neighbour,
            Self::Ticked { .. } => BlockTickKind::Ticked,
        }
    }
    pub fn state(&self) -> &str {
        match self {
            Self::Scheduled { state, .. }
            | Self::Random { state, .. }
            | Self::Neighbour { state, .. }
            | Self::Ticked { state, .. } => state,
        }
    }
}

/// A validated request to move a pending vanilla block tick earlier. The game
/// applies these after the callback returns; a trapped call discards them.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockTickReschedule {
    pub dimension: String,
    pub pos: BlockChangePos,
    pub due: u64,
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    server_block_ticks::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

fn watches(ids: &[String], state: &str) -> bool {
    let id = state.split('[').next().unwrap_or(state);
    ids.iter()
        .any(|p| p == id || p.strip_suffix('*').is_some_and(|ns| id.starts_with(ns)))
}

fn take_budget(budget: &mut (Option<u64>, usize), tick: u64, limit: usize) -> bool {
    if budget.0 != Some(tick) {
        *budget = (Some(tick), 0);
    }
    if budget.1 >= limit {
        return false;
    }
    budget.1 += 1;
    true
}

impl State {
    fn server_block_ticks_enabled(&self) -> bool {
        self.server && self.server_block_ticks_allowed
    }
    pub(super) fn observe_server_block_tick(&self, event: BlockTickEvent, tick: u64) {
        if !self.server_block_ticks_enabled() {
            return;
        }
        let kind = event.kind();
        let subscribed = match kind {
            BlockTickKind::Scheduled | BlockTickKind::Ticked => {
                self.server_block_tick_subscriptions.0
            }
            BlockTickKind::Neighbour => self.server_block_tick_subscriptions.1,
            BlockTickKind::Random => self.server_block_tick_subscriptions.2,
        };
        if !subscribed || !watches(&self.server_block_tick_watches, event.state()) {
            return;
        }
        if !take_budget(
            &mut self.server_block_tick_budget.borrow_mut(),
            tick,
            BLOCK_TICK_EVENTS,
        ) {
            return;
        }
        self.server_block_tick_observations.borrow_mut().push(event);
    }
}

impl server_block_ticks::Host for State {
    fn watch(&mut self, ids: Vec<String>) -> Result<(), String> {
        if !self.server_block_ticks_enabled() {
            return Err("server-block-ticks capability required on server".into());
        }
        super::validate_watches(&ids)?;
        self.server_block_tick_watches = ids;
        Ok(())
    }

    fn reschedule(&mut self, pos: (String, i32, i32, i32), delay: u32) -> Result<(), String> {
        if !self.server_block_ticks_enabled() {
            return Err("server-block-ticks capability required on server".into());
        }
        if !(1..=72000).contains(&delay) {
            return Err("delay must be 1..=72000".into());
        }
        let (dimension, x, y, z) = pos;
        if dimension.is_empty()
            || x.unsigned_abs() > 30_000_000
            || y.unsigned_abs() > 20_000_000
            || z.unsigned_abs() > 30_000_000
        {
            return Err("reschedule position outside world bounds".into());
        }
        if !take_budget(
            &mut self.server_block_tick_reschedule_budget.borrow_mut(),
            self.snapshot.tick,
            BLOCK_TICK_RESCHEDULE_CALLS,
        ) {
            return Err("at most 64 reschedules per tick".into());
        }
        let current = {
            let view = self.world.lock().map_err(|_| "world unavailable")?;
            let view = view.as_ref().ok_or("world unavailable")?;
            if !view.has_dimension(&dimension) {
                return Err("unknown dimension".into());
            }
            view.pending_block_tick(&dimension, x, y, z)
                .ok_or("no pending block tick at that position")?
        };
        let due = self
            .snapshot
            .tick
            .checked_add(u64::from(delay))
            .ok_or("tick overflow")?;
        let pos = BlockChangePos { x, y, z };
        // A second request against the same pending tick must shorten the
        // first one too, never undo it.
        let earlier = self
            .server_block_tick_reschedules
            .iter()
            .find(|r| r.dimension == dimension && r.pos == pos)
            .map_or(current, |r| r.due.min(current));
        if due >= earlier {
            return Err("reschedule can only shorten a pending tick".into());
        }
        if let Some(existing) = self
            .server_block_tick_reschedules
            .iter_mut()
            .find(|r| r.dimension == dimension && r.pos == pos)
        {
            existing.due = due;
            return Ok(());
        }
        if self.server_block_tick_reschedules.len() >= BLOCK_TICK_RESCHEDULES {
            return Err("at most 256 pending reschedules per mod".into());
        }
        self.server_block_tick_reschedules
            .push(BlockTickReschedule {
                dimension,
                pos,
                due,
            });
        Ok(())
    }

    fn subscribe(&mut self, ticks: bool, neighbours: bool, random: bool) {
        if self.server_block_ticks_enabled() {
            self.server_block_tick_subscriptions = (ticks, neighbours, random);
        }
    }
}

impl Mods {
    /// Whether a running server mod would hear `kind` for `state`. A cheap
    /// filter before queueing observations at the engine hook points.
    pub fn wants_server_block_tick(&self, kind: BlockTickKind, state: &str) -> bool {
        self.entries.iter().any(|e| {
            let Some(r) = &e.run else { return false };
            let s = r.store.data();
            if !s.server_block_ticks_enabled() {
                return false;
            }
            let subscribed = match kind {
                BlockTickKind::Scheduled | BlockTickKind::Ticked => {
                    s.server_block_tick_subscriptions.0
                }
                BlockTickKind::Neighbour => s.server_block_tick_subscriptions.1,
                BlockTickKind::Random => s.server_block_tick_subscriptions.2,
            };
            subscribed && watches(&s.server_block_tick_watches, state)
        })
    }

    /// Queue one engine observation without calling into any mod yet. The
    /// per-tick 32-event budget is reserved here, before allocating, so a
    /// busy hook cannot grow unbounded queues. Deliver with
    /// [`Mods::flush_server_block_ticks`].
    pub fn observe_server_block_tick(&self, tick: u64, event: BlockTickEvent) {
        for entry in &self.entries {
            if let Some(r) = &entry.run {
                r.store
                    .data()
                    .observe_server_block_tick(event.clone(), tick);
            }
        }
    }

    /// Deliver queued block tick callbacks in load order. A trap discards
    /// the failing call's output and pending reschedules and stops that mod;
    /// the other mods still receive their observations.
    pub fn flush_server_block_ticks(&mut self) {
        for i in 0..self.entries.len() {
            let events = {
                let Some(r) = self.entries[i].run.as_ref() else {
                    continue;
                };
                std::mem::take(&mut *r.store.data().server_block_tick_observations.borrow_mut())
            };
            for event in events {
                let still_running = self.entries[i]
                    .run
                    .as_ref()
                    .is_some_and(|r| matches!(&r.hooks, Hooks::Server(..)));
                if !still_running {
                    break;
                }
                let event_for_call = event.clone();
                let result = self.call(i, FUEL_EVENT, |r| {
                    let Hooks::Server(m, _) = &r.hooks else {
                        return Ok(());
                    };
                    match event_for_call {
                        BlockTickEvent::Scheduled {
                            dimension,
                            x,
                            y,
                            z,
                            state,
                            due,
                        } => {
                            if let Some(f) = m.block_tick_scheduled {
                                f.call(&mut r.store, ((dimension, x, y, z), state, due))?;
                            }
                        }
                        BlockTickEvent::Random {
                            dimension,
                            x,
                            y,
                            z,
                            state,
                        } => {
                            if let Some(f) = m.block_tick_random {
                                f.call(&mut r.store, (dimension, x, y, z, state))?;
                            }
                        }
                        BlockTickEvent::Neighbour {
                            dimension,
                            x,
                            y,
                            z,
                            state,
                            from,
                        } => {
                            if let Some(f) = m.block_tick_neighbour {
                                f.call(&mut r.store, (dimension, x, y, z, state, from))?;
                            }
                        }
                        BlockTickEvent::Ticked {
                            dimension,
                            x,
                            y,
                            z,
                            state,
                            late,
                        } => {
                            if let Some(f) = m.block_tick_ticked {
                                f.call(&mut r.store, (dimension, x, y, z, state, late))?;
                            }
                        }
                    }
                    Ok(())
                });
                if result.is_none() {
                    break;
                }
            }
        }
    }

    /// Take the shortening requests a successful callback or command left.
    /// The game applies them to its real `Ticks` scheduler.
    pub fn take_server_block_tick_reschedules(&mut self) -> Vec<BlockTickReschedule> {
        let mut out = Vec::new();
        for entry in &mut self.entries {
            if let Some(r) = entry.run.as_mut() {
                out.append(&mut r.store.data_mut().server_block_tick_reschedules);
            }
        }
        out
    }

    pub fn clear_server_block_ticks(&mut self) {
        for entry in &mut self.entries {
            if let Some(r) = entry.run.as_mut() {
                let s = r.store.data_mut();
                s.server_block_tick_observations.get_mut().clear();
                s.server_block_tick_reschedules.clear();
                *s.server_block_tick_budget.get_mut() = (None, 0);
                *s.server_block_tick_reschedule_budget.get_mut() = (None, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watches_and_budgets_are_bounded() {
        assert!(watches(
            &["minecraft:stone".into()],
            "minecraft:stone[waterlogged=false]"
        ));
        assert!(watches(&["minecraft:*".into()], "minecraft:stone"));
        assert!(!watches(&["minecraft:stone".into()], "minecraft:dirt"));
        let mut b = (None, 0);
        for _ in 0..BLOCK_TICK_EVENTS {
            assert!(take_budget(&mut b, 7, BLOCK_TICK_EVENTS));
        }
        assert!(!take_budget(&mut b, 7, BLOCK_TICK_EVENTS));
        assert!(take_budget(&mut b, 8, BLOCK_TICK_EVENTS));
    }

    #[test]
    fn host_calls_require_capability_and_server() {
        let mut s = crate::runtime::entity_tests::state();
        assert_eq!(
            server_block_ticks::Host::watch(&mut s, vec!["minecraft:stone".into()]),
            Err("server-block-ticks capability required on server".into())
        );
        assert_eq!(
            server_block_ticks::Host::reschedule(
                &mut s,
                ("minecraft:overworld".into(), 0, 64, 0),
                1
            ),
            Err("server-block-ticks capability required on server".into())
        );
        s.server = true;
        assert!(server_block_ticks::Host::watch(&mut s, vec![]).is_err());
        s.server_block_ticks_allowed = true;
        assert!(server_block_ticks::Host::watch(&mut s, vec!["minecraft:stone".into()]).is_ok());
        assert_eq!(
            server_block_ticks::Host::reschedule(
                &mut s,
                ("minecraft:overworld".into(), 0, 64, 0),
                0
            ),
            Err("delay must be 1..=72000".into())
        );
    }
}
