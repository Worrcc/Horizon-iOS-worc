//! API 28: opt-in block use and mod-scoped, bounded messages.
use super::*;
mod bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "channel-host", with: { "horizon:mods/server-hooks": super::server_bindings::horizon::mods::server_hooks } });
}
use bindings::horizon::mods::{channel, server_hooks};
pub const CHANNEL_DATA: usize = 65536;
pub const CHANNEL_MESSAGES: usize = 32;
/// Mod id -> online peer UUIDs; a client's server peer uses the empty string.
pub type ChannelPeers = HashMap<String, Vec<String>>;
fn can_use_channel_transport(capabilities: &[crate::Capability]) -> bool {
    capabilities.contains(&crate::Capability::Channel)
        || capabilities.contains(&crate::Capability::SharedMessaging)
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    channel::add_to_linker::<State, HasSelf<State>>(linker, |s| s)?;
    server_hooks::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}
pub(super) fn callback(
    store: &mut Store<State>,
    instance: &Instance,
) -> Option<TypedFunc<(String, Vec<u8>), ()>> {
    let interface =
        instance.get_export_index(&mut *store, None, "horizon:mods/channel-events@0.1.0")?;
    let function = instance.get_export_index(&mut *store, Some(&interface), "message")?;
    instance.get_typed_func(store, function).ok()
}
pub(super) fn name_ok(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'/' | b'-')
        })
}
pub(super) fn allowance(budget: &mut (Option<u64>, usize), tick: u64, limit: usize) -> bool {
    if budget.0 != Some(tick) {
        *budget = (Some(tick), 0);
    }
    if budget.1 >= limit {
        return false;
    }
    budget.1 += 1;
    true
}
/// Callbacks so far this tick, by callback and player: one player's flood
/// spends only that player's own allowance.
pub(super) type PlayerBudget = (Option<u64>, HashMap<(&'static str, String), usize>);
pub(super) fn player_allowance(
    budget: &mut PlayerBudget,
    callback: &'static str,
    player: &str,
    tick: u64,
    limit: usize,
) -> bool {
    if budget.0 != Some(tick) {
        budget.0 = Some(tick);
        budget.1.clear();
    }
    let used = budget.1.entry((callback, player.to_owned())).or_default();
    *used += 1;
    *used <= limit
}
impl server_hooks::Host for State {
    fn watch_machines(&mut self, ids: Vec<String>) -> Result<(), String> {
        super::validate_watches(&ids)?;
        if self.server {
            self.machine_watches = ids;
        }
        Ok(())
    }
    fn set_lifecycle_hooks(&mut self, config: super::LifecycleConfig) {
        if self.server {
            // API 69's save-begin opt-in is set separately and kept here.
            self.lifecycle = (
                config.server_tick,
                config.player_respawned,
                config.save,
                self.lifecycle.3,
            );
        }
    }
    fn set_death_drops(&mut self, enabled: bool) {
        if self.server {
            self.death_drops = enabled;
        }
    }
    fn set_world_hooks(&mut self, config: WorldEventConfig) {
        if self.server {
            self.behaviour.world = config;
        }
    }
    fn set_event_hooks(&mut self, config: EventConfig) {
        if self.server {
            self.behaviour.events = config;
        }
    }
    fn set_behaviour_hooks(&mut self, config: BehaviourConfig) {
        if self.server {
            self.behaviour.config = config;
        }
    }
    fn watch_blocks(&mut self, ids: Vec<String>) -> Result<(), String> {
        validate_watches(&ids)?;
        if self.server {
            self.behaviour.blocks = ids;
        }
        Ok(())
    }
    fn watch_items(&mut self, ids: Vec<String>) -> Result<(), String> {
        validate_watches(&ids)?;
        if self.server {
            self.behaviour.items = ids;
        }
        Ok(())
    }
    fn watch_shared(&mut self, prefixes: Vec<String>) -> Result<(), String> {
        if prefixes.len() > 16 {
            return Err("at most 16 watched shared prefixes".into());
        }
        for p in &prefixes {
            let ok = !p.is_empty()
                && p.len() <= 64
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b));
            if !ok {
                return Err("watched shared prefixes must be mod ids".into());
            }
        }
        if self.server {
            self.behaviour.shared_watches = prefixes;
        }
        Ok(())
    }
    fn set_block_uses(&mut self, enabled: bool, including_sneaking_item: bool) {
        if self.server {
            self.uses = (enabled, including_sneaking_item);
        }
    }
}
impl State {
    pub(super) fn channel_send(
        &mut self,
        player: Option<String>,
        name: String,
        data: Vec<u8>,
    ) -> Result<(), String> {
        if !name_ok(&name) {
            return Err("channel name must be [a-z0-9_./-]{1,64}".into());
        }
        if data.len() > CHANNEL_DATA {
            return Err("channel payload exceeds 65536 bytes".into());
        }
        let peer = player.as_deref().unwrap_or("");
        if !self
            .snapshot
            .channel_peers
            .get(&self.id)
            .is_some_and(|p| p.iter().any(|p| p == peer))
        {
            return Err("peer has not negotiated this mod's channel".into());
        }
        if !allowance(
            &mut self.channel_budget,
            self.snapshot.tick,
            CHANNEL_MESSAGES,
        ) {
            return Err("at most 32 channel messages per mod per tick".into());
        }
        self.out.push(Output::Channel {
            mod_id: self.id.clone(),
            player,
            name,
            data,
        });
        Ok(())
    }
    /// Send one broadcast to every online peer that negotiated this mod's
    /// channel. It counts once against the send budget; peers that cannot
    /// receive are skipped. The caller checks schema versions.
    pub(super) fn channel_broadcast(&mut self, name: String, data: Vec<u8>) -> Result<(), String> {
        if !name_ok(&name) {
            return Err("channel name must be [a-z0-9_./-]{1,64}".into());
        }
        if data.len() > CHANNEL_DATA {
            return Err("channel payload exceeds 65536 bytes".into());
        }
        if !allowance(
            &mut self.channel_budget,
            self.snapshot.tick,
            CHANNEL_MESSAGES,
        ) {
            return Err("at most 32 channel messages per mod per tick".into());
        }
        let players = self
            .snapshot
            .players
            .iter()
            .map(|p| p.id.clone())
            .collect::<Vec<_>>();
        let listening = self.snapshot.channel_peers.get(&self.id);
        if !players.is_empty()
            && !players
                .iter()
                .any(|p| listening.is_some_and(|peers| peers.contains(p)))
        {
            return Err("peer has not negotiated this mod's channel".into());
        }
        for player in players {
            if !self
                .snapshot
                .channel_peers
                .get(&self.id)
                .is_some_and(|peers| peers.iter().any(|p| p == &player))
            {
                continue;
            }
            self.out.push(Output::Channel {
                mod_id: self.id.clone(),
                player: Some(player),
                name: name.clone(),
                data: data.clone(),
            });
        }
        Ok(())
    }
}
impl channel::Host for State {
    fn send(&mut self, name: String, data: Vec<u8>) -> Result<(), String> {
        if self.server {
            return Err("channel.send is client only".into());
        }
        self.channel_send(None, name, data)
    }
    fn send_to_player(
        &mut self,
        player: String,
        name: String,
        data: Vec<u8>,
    ) -> Result<(), String> {
        if !self.server {
            return Err("channel.send-to-player is server only".into());
        }
        let player = self
            .snapshot
            .players
            .iter()
            .find(|p| p.id == player || p.name == player)
            .ok_or("unknown or offline player")?
            .id
            .clone();
        self.channel_send(Some(player), name, data)
    }
}
impl Mods {
    /// Ask opted-in client mods whether this local action should be refused.
    /// Past 32 a tick a mod is not asked and the action is refused.
    pub fn messaging_outgoing(&mut self, name: &str) -> bool {
        if !super::messaging_host::action_name_ok(name) {
            return false;
        }
        let tick = self.snapshot.tick;
        for i in 0..self.entries.len() {
            if !self.entries[i]
                .manifest
                .as_ref()
                .is_some_and(|m| m.capabilities.contains(&crate::Capability::SharedMessaging))
            {
                continue;
            }
            let Some(r) = self.entries[i].run.as_mut() else {
                continue;
            };
            if r.hooks.server().is_some() || r.store.data().messaging_outgoing.is_none() {
                continue;
            }
            let callback = r.store.data().messaging_outgoing.unwrap();
            if !allowance(&mut r.store.data_mut().messaging_outgoing_budget, tick, 32) {
                return true;
            }
            if self.call(i, FUEL_EVENT, |r| {
                let (cancel,) = callback.call(&mut r.store, (name.to_owned(),))?;
                Ok(cancel)
            }) == Some(true)
            {
                return true;
            }
        }
        false
    }

    /// Running mods that can receive channels; used for peer negotiation.
    pub fn channel_mods(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| {
                e.run.is_some()
                    && e.manifest
                        .as_ref()
                        .is_some_and(|m| can_use_channel_transport(&m.capabilities))
            })
            .filter_map(|e| e.manifest.as_ref().map(|m| m.id.clone()))
            .collect()
    }
    /// Deliver only to the same mod id, with a receive budget independent of sends.
    pub fn channel_message(
        &mut self,
        id: &str,
        player: Option<&ServerPlayer>,
        packet: u64,
        name: &str,
        data: &[u8],
    ) {
        if !name_ok(name) || data.len() > CHANNEL_DATA {
            return;
        }
        let Some(i) = self.entries.iter().position(|e| {
            e.run.is_some()
                && e.manifest
                    .as_ref()
                    .is_some_and(|m| m.id == id && can_use_channel_transport(&m.capabilities))
        }) else {
            return;
        };
        let tick = self.snapshot.tick;
        let r = self.entries[i].run.as_mut().unwrap();
        if r.hooks.server().is_some() != player.is_some()
            || !allowance(
                &mut r.store.data_mut().channel_receive_budget,
                tick,
                CHANNEL_MESSAGES,
            )
        {
            return;
        }
        let sender = player.map(|p| p.id.as_str()).unwrap_or("");
        let state = r.store.data();
        let raw = state.messaging_raw_subscriptions.contains(name)
            && state.messaging_ext_callback.is_some();
        let messaging = state.packet_subscriptions.contains(name)
            && state.packet_schemas.get(name).is_some_and(|schema| {
                schema.direction
                    == if player.is_some() {
                        super::messaging_host::Side::Client
                    } else {
                        super::messaging_host::Side::Server
                    }
                    && super::messaging_host::valid_payload(&schema.fields, data)
            })
            && state.messaging_callback.is_some()
            && super::messaging_ext_host::effective_peer_version(&state.snapshot, id, sender)
                == state.messaging_schema_version;
        self.call(i, FUEL_EVENT, |r| {
            if let (Hooks::Server(m, _), Some(p)) = (&r.hooks, player) {
                if let Some(f) = m.channel {
                    f.call(&mut r.store, (p.clone(), name.into(), data.to_vec()))?;
                }
            } else if let Some(f) = r.store.data().channel_callback {
                f.call(&mut r.store, (name.into(), data.to_vec()))?;
            }
            if raw
                && let Some(f) = r.store.data().messaging_ext_callback {
                    f.call(&mut r.store, (packet, name.into(), data.to_vec()))?;
                }
            if messaging
                && let Some(f) = r.store.data().messaging_callback {
                    f.call(&mut r.store, (packet, name.into(), data.to_vec()))?;
                }
            Ok(())
        });
    }
    /// Skip the world loan entirely when no opted-in callback can answer this
    /// use. An exhausted per-player budget still needs the call so it can be refused.
    pub fn wants_block_uses(&self, _tick: u64, sneaking: bool, holding_item: bool) -> bool {
        self.entries.iter().any(|e| {
            e.run.as_ref().is_some_and(|r| {
                let s = r.store.data();
                s.uses.0
                    && (!sneaking || !holding_item || s.uses.1)
                    && matches!(&r.hooks, Hooks::Server(m, _) if m.used.is_some())
            })
        })
    }
    /// Main hand only; callers validate reach, border, protection and spectator status first.
    pub fn block_used(
        &mut self,
        player: &ServerPlayer,
        pos: BlockPos,
        state: &str,
        sneaking: bool,
        holding_item: bool,
    ) -> bool {
        for i in 0..self.entries.len() {
            let Some(r) = self.entries[i].run.as_mut() else {
                continue;
            };
            let s = r.store.data_mut();
            if !s.uses.0 || (sneaking && holding_item && !s.uses.1) {
                continue;
            }
            let Hooks::Server(m, _) = &r.hooks else {
                continue;
            };
            let Some(f) = m.used else {
                continue;
            };
            if !player_allowance(
                &mut r.store.data_mut().use_budget,
                "block-used",
                &player.id,
                self.snapshot.tick,
                32,
            ) {
                return true;
            }
            if self.call(i, FUEL_EVENT, |r| {
                r.store.data_mut().machines.anchor = Some((player.dimension.clone(), pos));
                let result = f.call(&mut r.store, (player.clone(), pos, state.into(), sneaking));
                r.store.data_mut().machines.anchor = None;
                let (used,) = result?;
                Ok(used)
            }) == Some(true)
            {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_messaging_uses_the_negotiated_channel_transport() {
        assert!(can_use_channel_transport(&[
            crate::Capability::SharedMessaging
        ]));
        assert!(can_use_channel_transport(&[crate::Capability::Channel]));
        assert!(!can_use_channel_transport(&[]));
    }

    #[test]
    fn block_use_budget_is_per_player_and_resets_each_tick() {
        let mut s = super::super::entity_tests::state();
        for _ in 0..32 {
            assert!(player_allowance(
                &mut s.use_budget,
                "block-used",
                "alice",
                7,
                32
            ));
        }
        assert!(!player_allowance(
            &mut s.use_budget,
            "block-used",
            "alice",
            7,
            32
        ));
        assert!(player_allowance(
            &mut s.use_budget,
            "block-used",
            "bob",
            7,
            32
        ));
        assert!(player_allowance(
            &mut s.use_budget,
            "block-used",
            "alice",
            8,
            32
        ));
    }
}
