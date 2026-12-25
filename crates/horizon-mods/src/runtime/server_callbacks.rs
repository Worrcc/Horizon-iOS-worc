//! Resolve server exports individually so pre-28 components stay loadable.
use super::server_entity_travel_attack_host::{
    EntityDecision as EntityTravelAttackDecision, TravelDecision as EntityTravelDecision,
};
use super::*;
use living_bindings::exports::horizon::mods::living_events::{
    AmountDecision as LivingAmountDecision, Decision as LivingCombatDecision,
};
use server_bindings::horizon::mods::attachment_types::AttachmentTarget;
use server_use_bindings::exports::horizon::mods::server_use_events::{
    Decision as ServerUseDecision, UseContext as ServerUseContext,
};

type InteractionParams = (
    ServerPlayer,
    BlockPos,
    String,
    i32,
    f64,
    f64,
    f64,
    BehaviourHand,
    String,
    bool,
);
type CommandResult = Result<Option<String>, String>;
type CommandParams = (ServerPlayer, String, String, Vec<(String, ArgumentValue)>);

type LivingDamageParams = (String, i32, String, Option<i32>, f32, String);

pub(super) struct ServerCallbacks {
    pub world_event: Option<TypedFunc<(String, WorldEvent), (WorldDecision,)>>,
    pub world_misc: Option<TypedFunc<(String, MiscEvent), (MiscDecision,)>>,
    pub extra_event: Option<TypedFunc<(String, ExtraEvent), (ExtraDecision,)>>,
    /// API 111: optional `server-pick-item-hooks` export.
    pub pick_item: Option<
        TypedFunc<(super::client_register_extra::PickEvent,), (super::client_register_extra::PickDecision,)>,
    >,
    /// API 104: optional `server-player-extra-hooks` export.
    pub player_event: Option<TypedFunc<(PlayerEvent,), (PlayerDecision,)>>,
    pub living_extra: Option<TypedFunc<(String, LivingExtraEvent), (LivingExtraDecision,)>>,
    pub world_extra: Option<TypedFunc<(String, WorldExtraEvent), (WorldExtraDecision,)>>,
    /// API 109: optional `server-data-sync-hooks` export.
    pub data_sync: Option<TypedFunc<(DataSyncEvent,), (DataSyncDecision,)>>,
    pub player_logging_in: Option<TypedFunc<(String, String), (LoginDecision,)>>,
    pub player_changed_dimension: Option<TypedFunc<(ServerPlayer, String, String, DeathPoint), ()>>,
    pub chunk_loaded: Option<TypedFunc<(String, ChunkCoord, bool), ()>>,
    pub chunk_unloaded: Option<TypedFunc<(String, ChunkCoord), ()>>,
    pub entity_spawned: Option<TypedFunc<(String, i32, String, bool), ()>>,
    pub entity_untracked: Option<TypedFunc<(String, i32, String), ()>>,
    pub living_damage: Option<TypedFunc<LivingDamageParams, (DamageDecision,)>>,
    pub living_damaged: Option<TypedFunc<LivingDamageParams, ()>>,
    pub entity_loot: Option<TypedFunc<(String, i32, String, Vec<DeathStack>), (LootDecision,)>>,

    init: TypedFunc<(), (Result<ServerRegistration, String>,)>,
    tick: TypedFunc<(u64,), ()>,
    joined: TypedFunc<(ServerPlayer,), ()>,
    left: TypedFunc<(ServerPlayer,), ()>,
    chat: TypedFunc<(ServerPlayer, String), ()>,
    command: TypedFunc<CommandParams, (CommandResult,)>,
    broken: TypedFunc<(ServerPlayer, BlockPos, String), ()>,
    placed: TypedFunc<(ServerPlayer, BlockPos, String), ()>,
    pub item_used_on_block:
        Option<TypedFunc<(ServerPlayer, String, BlockPos, String, i32), (Decision,)>>,
    pub item_used: Option<TypedFunc<(ServerPlayer, String), (Decision,)>>,
    pub item_hit_entity: Option<TypedFunc<(ServerPlayer, String, String, i32), (Decision,)>>,
    pub item_use_finished: Option<TypedFunc<(ServerPlayer, String), ()>>,
    pub pickup: Option<TypedFunc<(ServerPlayer, String), (Decision,)>>,
    pub player_damage:
        Option<TypedFunc<(ServerPlayer, Option<i32>, f32, String), (DamageDecision,)>>,
    pub command_executing: Option<TypedFunc<(Option<ServerPlayer>, String), (CommandDecision,)>>,
    /// API 64: the crafting grid and the id of the recipe whose result is taken.
    pub craft_executing:
        Option<TypedFunc<(ServerPlayer, String, Vec<Option<DeathStack>>), (Decision,)>>,
    /// API 65: every command dispatch, before routing.
    pub command_dispatching: Option<TypedFunc<(CommandDispatch,), (DispatchDecision,)>>,
    pub item_dropped: Option<TypedFunc<(ServerPlayer, DeathStack), (Decision,)>>,
    pub entity_died: Option<TypedFunc<(String, i32, String), ()>>,
    pub chat_filter: Option<TypedFunc<(ServerPlayer, String), (ChatDecision,)>>,
    pub neighbour: Option<TypedFunc<(String, BlockPos, String, String), ()>>,
    pub random: Option<TypedFunc<(String, BlockPos, String), ()>>,
    pub scheduled: Option<TypedFunc<(String, BlockPos, String), ()>>,
    pub interacted: Option<TypedFunc<InteractionParams, (Decision,)>>,
    pub breaking: Option<TypedFunc<(ServerPlayer, BlockPos, String), (Decision,)>>,
    pub placing: Option<TypedFunc<(ServerPlayer, BlockPos, String, String), (Decision,)>>,
    pub used: Option<TypedFunc<(ServerPlayer, BlockPos, String, bool), (bool,)>>,
    /// API 38: claim a dying player's drops; true keeps them out of the world.
    pub player_died:
        Option<TypedFunc<(ServerPlayer, String, DeathPoint, Vec<DeathStack>), (bool,)>>,
    pub machine_ticked: Option<TypedFunc<(String, BlockPos, String), ()>>,
    pub block_entity_ticked: Option<TypedFunc<(String, BlockPos, String), ()>>,
    pub server_tick_start: Option<TypedFunc<(u64,), ()>>,
    pub server_tick_end: Option<TypedFunc<(u64,), ()>>,
    pub player_respawned: Option<TypedFunc<(ServerPlayer, String, DeathPoint), ()>>,
    pub before_save: Option<TypedFunc<(), ()>>,
    pub after_save: Option<TypedFunc<(bool,), ()>>,
    /// API 69: a level save started; from the separate export interface.
    pub save_begin: Option<TypedFunc<(), ()>>,
    /// API 42: from the separate `net-events` export interface.
    pub request: Option<TypedFunc<(String, String, Vec<u8>), (Option<Vec<u8>>,)>>,
    /// API 63: a watched shared-attachment prefix changed.
    pub shared_changed: Option<TypedFunc<(AttachmentTarget, String, String), ()>>,
    pub net_message: Option<TypedFunc<(String, String, Vec<u8>), ()>>,
    pub menu_clicked: Option<TypedFunc<(ServerPlayer, i32, i32, i32), ()>>,
    pub menu_closed: Option<TypedFunc<(ServerPlayer,), ()>>,
    pub channel: Option<TypedFunc<(ServerPlayer, String, Vec<u8>), ()>>,
    /// API 68: from the separate `server-state-events` export interface.
    pub advancement_added: Option<TypedFunc<(String, String, Vec<String>), (bool,)>>,
    pub team_changed: Option<TypedFunc<(Team, String, Vec<String>, bool), (bool,)>>,
    pub score_changed: Option<TypedFunc<(String, String, Option<String>, Option<i32>), ()>>,
    /// API 68: separate optional `server-block-ticks-events` export.
    pub block_tick_scheduled: Option<TypedFunc<((String, i32, i32, i32), String, u64), ()>>,
    pub block_tick_random: Option<TypedFunc<(String, i32, i32, i32, String), ()>>,
    pub block_tick_neighbour: Option<TypedFunc<(String, i32, i32, i32, String, String), ()>>,
    pub block_tick_ticked: Option<TypedFunc<(String, i32, i32, i32, String, u32), ()>>,
    /// API 68: separate optional `server-use-events` export.
    pub before_use: Option<
        TypedFunc<
            (
                String,
                String,
                Option<(String, i32, i32, i32)>,
                Option<i32>,
                ServerUseContext,
            ),
            (ServerUseDecision,),
        >,
    >,
    pub after_use: Option<TypedFunc<(String, String, bool), ()>>,
    pub before_attack: Option<TypedFunc<(String, i32, String), (ServerUseDecision,)>>,
    pub after_interact: Option<TypedFunc<(String, (String, i32, i32, i32), bool), ()>>,
    /// API 88: separate optional `living-events` export.
    pub living_knockback:
        Option<TypedFunc<(String, i32, String, Option<i32>, f32), (LivingCombatDecision,)>>,
    pub living_falling: Option<TypedFunc<(String, i32, String, f32), (LivingAmountDecision,)>>,
    pub living_healing: Option<TypedFunc<(String, i32, String, f32), (LivingAmountDecision,)>>,
    pub living_breathe: Option<TypedFunc<(String, i32, String, i32, i32, bool), ()>>,
    pub living_shield_block:
        Option<TypedFunc<(String, i32, String, Option<i32>, f32), (LivingCombatDecision,)>>,
    pub living_totem_used: Option<TypedFunc<(String, i32, String, String), ()>>,
    pub living_equipment_changed:
        Option<TypedFunc<(String, i32, String, String, String, String), ()>>,
    pub living_mob_effect_changed: Option<TypedFunc<(String, i32, String, String, bool), ()>>,
    pub living_critical_hit:
        Option<TypedFunc<(String, Option<i32>, i32, String), (LivingCombatDecision,)>>,
    pub living_sweep_attack:
        Option<TypedFunc<(String, Option<i32>, i32, String), (LivingCombatDecision,)>>,
    pub living_arrow_nocked: Option<TypedFunc<(String, String), ()>>,
    pub living_arrow_loosed: Option<TypedFunc<(String, String, f32), ()>>,
    pub living_projectile_impact: Option<
        TypedFunc<
            (String, i32, String, Option<i32>, Option<(i32, i32, i32)>),
            (LivingCombatDecision,),
        >,
    >,
    pub living_target_changed:
        Option<TypedFunc<(String, i32, String, Option<i32>, Option<i32>), (LivingCombatDecision,)>>,
    /// API 99: separate optional `server-entity-travel-attack-events` export.
    pub eta_attack: Option<
        TypedFunc<(String, Option<i32>, i32, String, String), (EntityTravelAttackDecision,)>,
    >,
    pub eta_travel: Option<TypedFunc<(String, i32, String, String), (EntityTravelDecision,)>>,
    pub eta_tick_pre: Option<TypedFunc<(String, i32, String), (EntityTravelAttackDecision,)>>,
    pub eta_tick_post: Option<TypedFunc<(String, i32, String), ()>>,
    pub eta_finalize_spawn:
        Option<TypedFunc<(String, String, (f64, f64, f64), String), (EntityTravelAttackDecision,)>>,
    pub eta_mob_spawn:
        Option<TypedFunc<(String, String, (f64, f64, f64), String), (EntityTravelAttackDecision,)>>,
    pub eta_block_entity_tick:
        Option<TypedFunc<(String, i32, i32, i32, String), (EntityTravelAttackDecision,)>>,
    pub player_items: Option<server_player_items::ServerPlayerItemsHost>,
    pub player_items_budget: channel_host::PlayerBudget,
    pub mob_lifecycle: Option<server_mob_lifecycle::ServerMobLifecycleHost>,
    pub mob_lifecycle_budget: (Option<u64>, usize),
    /// API 97: separate optional `server-player-misc` export.
    pub player_misc: Option<server_player_misc::ServerPlayerMiscHost>,
    pub player_misc_budget: channel_host::PlayerBudget,
    /// API 110: separate optional `server-loader-parity` export.
    pub loader_parity: Option<loader_parity::ServerLoaderParityHost>,
    pub loader_parity_budget: channel_host::PlayerBudget,
    /// API 116: separate optional `server-loader-parity-extra` export.
    pub loader_extra: Option<loader_parity_extra::ServerLoaderParityExtraHost>,
    pub loader_extra_budget: channel_host::PlayerBudget,
    /// API 121: separate optional `server-block-actions` export.
    pub block_actions: Option<server_block_actions::ServerBlockActionsHost>,
    pub block_actions_budget: channel_host::PlayerBudget,
}
impl ServerCallbacks {
    pub fn new(store: &mut Store<State>, instance: &Instance) -> wasmtime::Result<Self> {
        let interface = instance
            .get_export_index(&mut *store, None, "horizon:mods/server-events@0.1.0")
            .ok_or_else(|| wasmtime::Error::msg("missing server-events"))?;
        macro_rules! get {
            ($name:literal) => {
                instance
                    .get_export_index(&mut *store, Some(&interface), $name)
                    .and_then(|i| instance.get_typed_func(&mut *store, i).ok())
            };
        }
        macro_rules! required {
            ($name:literal) => {
                get!($name)
                    .ok_or_else(|| wasmtime::Error::msg(concat!("missing server-events.", $name)))?
            };
        }
        let net_message = instance
            .get_export_index(&mut *store, None, "horizon:mods/net-events@0.1.0")
            .and_then(|net| instance.get_export_index(&mut *store, Some(&net), "net-message"))
            .and_then(|i| instance.get_typed_func(&mut *store, i).ok());
        let ticks_interface = instance.get_export_index(
            &mut *store,
            None,
            "horizon:mods/server-block-ticks-events@0.1.0",
        );
        macro_rules! tick_callback {
            ($name:literal) => {
                ticks_interface
                    .and_then(|interface| {
                        instance.get_export_index(&mut *store, Some(&interface), $name)
                    })
                    .and_then(|i| instance.get_typed_func(&mut *store, i).ok())
            };
        }
        let block_tick_scheduled = tick_callback!("scheduled");
        let block_tick_random = tick_callback!("random");
        let block_tick_neighbour = tick_callback!("neighbour");
        let block_tick_ticked = tick_callback!("ticked");
        let living_interface =
            instance.get_export_index(&mut *store, None, "horizon:mods/living-events@0.1.0");
        macro_rules! living_callback {
            ($name:literal) => {
                living_interface
                    .and_then(|interface| {
                        instance.get_export_index(&mut *store, Some(&interface), $name)
                    })
                    .and_then(|i| instance.get_typed_func(&mut *store, i).ok())
            };
        }
        Ok(Self {
            world_misc: instance
                .get_export_index(
                    &mut *store,
                    None,
                    "horizon:mods/server-world-misc-hooks@0.1.0",
                )
                .and_then(|i| instance.get_export_index(&mut *store, Some(&i), "on-event"))
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            world_event: instance
                .get_export_index(&mut *store, None, "horizon:mods/server-world-hooks@0.1.0")
                .and_then(|i| instance.get_export_index(&mut *store, Some(&i), "on-event"))
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            extra_event: instance
                .get_export_index(
                    &mut *store,
                    None,
                    "horizon:mods/server-extra-event-hooks@0.1.0",
                )
                .and_then(|i| instance.get_export_index(&mut *store, Some(&i), "on-event"))
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            pick_item: instance
                .get_export_index(
                    &mut *store,
                    None,
                    "horizon:mods/server-pick-item-hooks@0.1.0",
                )
                .and_then(|i| instance.get_export_index(&mut *store, Some(&i), "on-pick"))
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            player_event: instance
                .get_export_index(
                    &mut *store,
                    None,
                    "horizon:mods/server-player-extra-hooks@0.1.0",
                )
                .and_then(|i| instance.get_export_index(&mut *store, Some(&i), "on-event"))
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            living_extra: instance
                .get_export_index(
                    &mut *store,
                    None,
                    "horizon:mods/server-living-extra-hooks@0.1.0",
                )
                .and_then(|i| instance.get_export_index(&mut *store, Some(&i), "on-event"))
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            world_extra: instance
                .get_export_index(
                    &mut *store,
                    None,
                    "horizon:mods/server-world-extra-hooks@0.1.0",
                )
                .and_then(|i| instance.get_export_index(&mut *store, Some(&i), "on-event"))
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            data_sync: instance
                .get_export_index(
                    &mut *store,
                    None,
                    "horizon:mods/server-data-sync-hooks@0.1.0",
                )
                .and_then(|i| instance.get_export_index(&mut *store, Some(&i), "on-event"))
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            player_logging_in: get!("player-logging-in"),
            player_changed_dimension: get!("player-changed-dimension"),
            chunk_loaded: get!("chunk-loaded"),
            chunk_unloaded: get!("chunk-unloaded"),
            entity_spawned: get!("entity-spawned"),
            entity_untracked: get!("entity-untracked"),
            living_damage: get!("living-damage"),
            living_damaged: get!("living-damaged"),
            entity_loot: get!("entity-loot"),
            init: required!("init"),
            tick: required!("tick"),
            joined: required!("player-joined"),
            left: required!("player-left"),
            chat: required!("chat"),
            command: required!("command"),
            broken: required!("block-broken"),
            placed: required!("block-placed"),
            item_used_on_block: get!("item-used-on-block"),
            item_used: get!("item-used"),
            item_hit_entity: get!("item-hit-entity"),
            item_use_finished: get!("item-use-finished"),
            pickup: get!("item-picked-up"),
            chat_filter: get!("chat-sent-filter"),
            player_damage: get!("player-damage"),
            command_executing: get!("command-executing"),
            craft_executing: get!("craft-executing"),
            command_dispatching: get!("command-dispatching"),
            item_dropped: get!("item-dropped"),
            entity_died: get!("entity-died"),
            neighbour: get!("block-neighbour-changed"),
            random: get!("block-random-tick"),
            scheduled: get!("block-scheduled-tick"),
            interacted: get!("block-interacted"),
            breaking: get!("block-breaking"),
            placing: get!("block-placing"),
            used: get!("block-used"),
            player_died: get!("player-died"),
            machine_ticked: get!("machine-ticked"),
            block_entity_ticked: get!("block-entity-ticked"),
            server_tick_start: get!("server-tick-start"),
            server_tick_end: get!("server-tick-end"),
            player_respawned: get!("player-respawned"),
            before_save: get!("before-save"),
            after_save: get!("after-save"),
            save_begin: instance
                .get_export_index(
                    &mut *store,
                    None,
                    "horizon:mods/server-lifecycle-events@0.1.0",
                )
                .and_then(|lifecycle| {
                    instance.get_export_index(&mut *store, Some(&lifecycle), "save-begin")
                })
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            request: instance
                .get_export_index(&mut *store, None, "horizon:mods/net-events@0.1.0")
                .and_then(|net| instance.get_export_index(&mut *store, Some(&net), "request"))
                .and_then(|i| instance.get_typed_func(&mut *store, i).ok()),
            net_message,
            shared_changed: get!("shared-changed"),
            channel: get!("channel-message"),
            menu_clicked: get!("menu-clicked"),
            menu_closed: get!("menu-closed"),
            advancement_added: None,
            team_changed: None,
            score_changed: None,
            block_tick_scheduled,
            block_tick_random,
            block_tick_neighbour,
            block_tick_ticked,
            before_use: None,
            after_use: None,
            before_attack: None,
            after_interact: None,
            living_knockback: living_callback!("knockback"),
            living_falling: living_callback!("falling"),
            living_healing: living_callback!("healing"),
            living_breathe: living_callback!("breathe"),
            living_shield_block: living_callback!("shield-block"),
            living_totem_used: living_callback!("totem-used"),
            living_equipment_changed: living_callback!("equipment-changed"),
            living_mob_effect_changed: living_callback!("mob-effect-changed"),
            living_critical_hit: living_callback!("critical-hit"),
            living_sweep_attack: living_callback!("sweep-attack"),
            living_arrow_nocked: living_callback!("arrow-nocked"),
            living_arrow_loosed: living_callback!("arrow-loosed"),
            living_projectile_impact: living_callback!("projectile-impact"),
            living_target_changed: living_callback!("target-changed"),
            eta_attack: None,
            eta_travel: None,
            eta_tick_pre: None,
            eta_tick_post: None,
            eta_finalize_spawn: None,
            eta_mob_spawn: None,
            eta_block_entity_tick: None,
            player_items: None,
            player_items_budget: Default::default(),
            mob_lifecycle: None,
            mob_lifecycle_budget: (None, 0),
            player_misc: None,
            player_misc_budget: Default::default(),
            loader_parity: None,
            loader_parity_budget: Default::default(),
            loader_extra: None,
            loader_extra_budget: Default::default(),
            block_actions: None,
            block_actions_budget: Default::default(),
        })
    }
    /// API 99: bind the optional `server-entity-travel-attack-events` exports
    /// only for a server mod whose manifest grants the capability. Missing or
    /// wrongly typed callbacks stay silent.
    pub fn bind_server_entity_travel_attack(
        &mut self,
        store: &mut Store<State>,
        instance: &Instance,
        allowed: bool,
    ) {
        if !allowed {
            return;
        }
        let Some(interface) = instance.get_export_index(
            &mut *store,
            None,
            "horizon:mods/server-entity-travel-attack-events@0.1.0",
        ) else {
            return;
        };
        macro_rules! get {
            ($name:literal) => {
                instance
                    .get_export_index(&mut *store, Some(&interface), $name)
                    .and_then(|i| instance.get_typed_func(&mut *store, i).ok())
            };
        }
        self.eta_attack = get!("attack-entity");
        self.eta_travel = get!("travel-to-dimension");
        self.eta_tick_pre = get!("entity-tick-pre");
        self.eta_tick_post = get!("entity-tick-post");
        self.eta_finalize_spawn = get!("finalize-spawn");
        self.eta_mob_spawn = get!("mob-spawn");
        self.eta_block_entity_tick = get!("block-entity-tick");
    }
    /// API 68: bind the optional `server-state-events` exports only for a
    /// server mod whose manifest grants `server-state`. Missing or wrongly
    /// typed callbacks stay silent, like other optional exports.
    pub fn bind_server_state(
        &mut self,
        store: &mut Store<State>,
        instance: &Instance,
        allowed: bool,
    ) {
        if !allowed {
            return;
        }
        let Some(interface) =
            instance.get_export_index(&mut *store, None, "horizon:mods/server-state-events@0.1.0")
        else {
            return;
        };
        macro_rules! get {
            ($name:literal) => {
                instance
                    .get_export_index(&mut *store, Some(&interface), $name)
                    .and_then(|i| instance.get_typed_func(&mut *store, i).ok())
            };
        }
        self.advancement_added = get!("advancement-added");
        self.team_changed = get!("team-changed");
        self.score_changed = get!("score-changed");
    }
    /// API 68: bind the optional `server-use-events` exports only for a
    /// server mod whose manifest grants `server-use`. Missing or wrongly
    /// typed callbacks stay silent.
    pub fn bind_server_use(
        &mut self,
        store: &mut Store<State>,
        instance: &Instance,
        allowed: bool,
    ) {
        if !allowed {
            return;
        }
        let Some(interface) =
            instance.get_export_index(&mut *store, None, "horizon:mods/server-use-events@0.1.0")
        else {
            return;
        };
        macro_rules! get {
            ($name:literal) => {
                instance
                    .get_export_index(&mut *store, Some(&interface), $name)
                    .and_then(|i| instance.get_typed_func(&mut *store, i).ok())
            };
        }
        self.before_use = get!("before-use");
        self.after_use = get!("after-use");
        self.before_attack = get!("before-attack");
        self.after_interact = get!("after-interact");
    }
    pub fn horizon_mods_server_events(&self) -> &Self {
        self
    }
    pub fn call_init(
        &self,
        s: &mut Store<State>,
    ) -> wasmtime::Result<Result<ServerRegistration, String>> {
        let (r,) = self.init.call(&mut *s, ())?;
        Ok(r)
    }
    pub fn call_tick(&self, s: &mut Store<State>, tick: u64) -> wasmtime::Result<()> {
        self.tick.call(&mut *s, (tick,))?;
        Ok(())
    }
    pub fn call_player_joined(
        &self,
        s: &mut Store<State>,
        p: &ServerPlayer,
    ) -> wasmtime::Result<()> {
        self.joined.call(&mut *s, (p.clone(),))?;
        Ok(())
    }
    pub fn call_player_left(&self, s: &mut Store<State>, p: &ServerPlayer) -> wasmtime::Result<()> {
        self.left.call(&mut *s, (p.clone(),))?;
        Ok(())
    }
    pub fn call_chat(
        &self,
        s: &mut Store<State>,
        p: &ServerPlayer,
        text: &str,
    ) -> wasmtime::Result<()> {
        self.chat.call(&mut *s, (p.clone(), text.into()))?;
        Ok(())
    }
    pub fn call_command(
        &self,
        s: &mut Store<State>,
        p: &ServerPlayer,
        name: &str,
        args: &str,
        values: &[(String, ArgumentValue)],
    ) -> wasmtime::Result<CommandResult> {
        let (r,) = self.command.call(
            &mut *s,
            (p.clone(), name.into(), args.into(), values.to_vec()),
        )?;
        Ok(r)
    }
    pub fn call_block_broken(
        &self,
        s: &mut Store<State>,
        p: &ServerPlayer,
        pos: BlockPos,
        state: &str,
    ) -> wasmtime::Result<()> {
        self.broken.call(&mut *s, (p.clone(), pos, state.into()))?;
        Ok(())
    }
    pub fn call_block_placed(
        &self,
        s: &mut Store<State>,
        p: &ServerPlayer,
        pos: BlockPos,
        state: &str,
    ) -> wasmtime::Result<()> {
        self.placed.call(&mut *s, (p.clone(), pos, state.into()))?;
        Ok(())
    }
}
