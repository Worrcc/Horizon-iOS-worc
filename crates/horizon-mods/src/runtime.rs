//! Loading and calling mods with wasmtime's component model.
use crate::manifest::{Manifest, Package, Side};
use server_bindings::{
    exports::horizon::mods::server_events::Registration as ServerRegistration,
    horizon::mods::{entities, players, world as mod_world},
};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};
use wasmtime::{
    Engine, Store, StoreLimits, StoreLimitsBuilder, Trap,
    component::{HasSelf, Instance, Linker, TypedFunc, Val},
};

mod budget;
mod chat_host;
mod client_chat_host;
mod container_host;
mod entity_ai_host;
mod http_host;
mod hud_host;
mod lifecycle_host;
mod registration_host;
mod player_state_host;
mod registry_edit_host;
mod client_render_pipeline_host;
mod render_events_host;
mod client_view;
mod client_screen_input;
mod client_world_events_host;
mod render_stages_host;
mod sound_engine_host;
mod tooltip_host;
pub use http_host::{
    Fetcher, HttpRequest, RawResponse, RequestFetcher, set_http_fetcher, set_http_request_fetcher,
};
mod engine;
pub use budget::LimitMode;
pub use container_host::{
    ContainerButton, ContainerPart, ContainerPointerKind, ContainerReply, ContainerRequest,
    ContainerResponse, ContainerShift, ContainerSlot, ContainerStack, ContainerState,
};
use container_host::{ContainerCallbacks, ContainerData, ContainerHost};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "horizon-mod",
    });
}
/// The server mods' world: `log` and `storage` are the client world's.
mod server_bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "worldgen-mod",
        additional_derives: [PartialEq, serde::Deserialize],
        with: {
            "horizon:mods/log": super::bindings::horizon::mods::log,
            "horizon:mods/storage": super::bindings::horizon::mods::storage,
        },
    });
}
/// API 68 server-state imports, linked independently for legacy compatibility.
mod server_state_bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "server-state-host",
    });
}
mod server_block_ticks_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-block-ticks-host" });
}
mod server_use_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-use-host" });
}
/// API 88 living-entity combat imports and callbacks, linked independently so
/// legacy server components (no `living-hooks` import) keep instantiating.
mod living_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "living-host" });
}
mod misc_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-world-misc-host" });
}
pub use misc_bindings::exports::horizon::mods::server_world_misc_hooks::{
    Decision as MiscDecision, MiscEvent,
};
pub use world_events::MiscFamilies;
mod server_world_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-world-events-host" });
}
mod server_extra_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-extra-events-host" });
}
mod living_extra_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-living-extra-host" });
}
pub use living_extra_bindings::exports::horizon::mods::server_living_extra_hooks::{
    Actor as LivingActor, LivingExtraDecision, LivingExtraEvent, Stack as LivingStack,
};
pub use server_extra_bindings::exports::horizon::mods::server_extra_event_hooks::{
    ExtraDecision, ExtraEvent,
};
mod server_player_extra_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-player-extra-host" });
}
pub use server_player_extra_bindings::exports::horizon::mods::server_player_extra_hooks::{
    PlayerDecision, PlayerEvent,
};
mod server_world_extra_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-world-extra-host" });
}
mod server_entity_control_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-entity-control-host" });
}
pub use server_entity_control_bindings::horizon::mods::server_entity_control::{
    DroppedItem, FoodEaten, ModifierOperation, PlayerState, Point as ControlPoint,
};
mod server_bags_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-bags-host" });
}
mod server_data_sync_bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-data-sync-host" });
}
pub use server_world_bindings::exports::horizon::mods::server_world_hooks::{
    Decision as WorldDecision, WorldEvent,
};
pub use server_world_extra_bindings::exports::horizon::mods::server_world_extra_hooks::{
    ExtraDecision as WorldExtraDecision, ExtraEvent as WorldExtraEvent,
    SpawnEntry as WorldSpawnEntry,
};
pub use server_data_sync_bindings::exports::horizon::mods::server_data_sync_hooks::{
    DataMapType, DataSyncDecision, DataSyncEvent,
};
/// Capability `ui`'s world beyond `horizon-mod` (docs/mods.md): a second
/// world, so mods built before it (no `ui-events` export) still instantiate
/// as `horizon-mod` and simply hear nothing of their widgets.
mod ui_bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "ui-host",
    });
}
pub use server_state_bindings::horizon::mods::server_state::Team as ServerStateTeam;
/// Alias matching the WIT record's generated name.
pub type Team = ServerStateTeam;
pub use bindings::horizon::mods::{
    game::{
        Clock, EntityHit, FoodInfo, FoodState, Hit, ItemInfo, ObjectiveInfo, Player, ScoreLine,
        ScoreboardView, TabEntry, TabView,
    },
    hud::{Corner, Line},
};
use bindings::{
    HorizonMod,
    exports::horizon::mods::events::Registration,
    horizon::mods::{chat, command, game, hud, log as mod_log, storage},
};
pub use chat_host::{IncomingChat, IncomingChatDecision};
pub use client_chat_host::{ClientChatDecision, ClientChatMessage};
pub use hud_host::HudStage;
pub use render_stages_host::{RenderStage, WorldShape};
pub use server_bindings::{
    exports::horizon::mods::server_events::{
        Argument, ArgumentKind, ArgumentValue, BlockPos, ChatDecision, ChunkCoord, CommandDecision,
        CommandDispatch, CommandSource, DamageDecision, DeathPoint, DeathStack, Decision,
        DispatchDecision, Hand as BehaviourHand, LoginDecision, LootDecision,
        LootEdit as EntityLootEdit, ServerCommand,
    },
    horizon::mods::entities::{
        Area as EntityArea, AttributeChange as EntityAttributeChange, Death, EffectChange,
        Entity as ModEntity, HurtEvent, Interaction as EntityInteraction, Mount as EntityMount,
        Order as EntityOrder, Particles as EntityParticles, Point as EntityPoint,
        Rider as EntityRider, Sound as EntitySound, StrikeHit, Target as EntityTarget,
        Walk as EntityWalk,
    },
    horizon::mods::menus::MenuItem,
    horizon::mods::players::{
        ActiveEffect, Attack as PlayerAttack, BlockHit as PlayerBlockHit, EquipmentSlots, GameMode,
        ItemFilter, ItemUse as PlayerItemUse, Look as PlayerLook, Player as ServerPlayer,
        PlayerDamage, PlayerDeath, PlayerRespawn, PlayerVitals, Point as PlayerPoint,
        TeleportTarget,
    },
    horizon::mods::world::{
        BlastKind, BlockChange, BlockChangePos, BreakOptions, ChunkPos, DustColor,
        ItemStack as ContainerItemStack, ParticleBurst, Point as WorldPoint, Stack as MachineStack,
        StackInfo, StackInfoWithData, WorldTime,
    },
};
type ClientEvents = bindings::exports::horizon::mods::events::Guest;
mod server_callbacks;
mod server_mob_lifecycle;
mod server_entity_travel_attack_host;
mod server_player_items;
mod server_player_misc;
mod loader_parity;
mod loader_parity_extra;
mod server_bags;
pub use server_bags::{BagAction, BagFilter, BagOp, BagPlace, BagStack, CarriedBag};
mod server_block_actions;
pub use server_block_actions::{ToolAction, ToolUse, Trample};
pub use loader_parity_extra::{HarvestAsk, RespawnTarget};
use server_callbacks::ServerCallbacks as HorizonServerMod;
pub use server_entity_travel_attack_host::{
    ENTITY_TICK_CALLS_PER_TICK, ENTITY_TRAVEL_ATTACK_CALLS_PER_TICK,
    ENTITY_TRAVEL_ATTACK_COMPONENTS, ENTITY_TRAVEL_ATTACK_PROTOTYPES, ENTITY_TRAVEL_ATTACK_ROLES,
    ENTITY_TRAVEL_SPAWN_CALLS_PER_TICK, EntitySubscriptions, ItemPrototypeInfo, VillagerRoleInfo,
};
pub use server_entity_travel_attack_host::{EntityDecision, TravelDecision};
type ServerEvents = HorizonServerMod;
mod storage_api;
pub use storage_api::*;
mod machines;
pub use machines::*;
mod attachments_host;
use attachments_host::AttachmentStore;
mod shared_attachments_host;
pub use shared_attachments_host::SharedChange;
use shared_attachments_host::{SharedAttachments, SharedStore, shared_target, shared_watch_hit};
mod advancements_host;
pub use advancements_host::{
    API47_CALLS, API47_PAGE_SIZE, AdvancementOperation, AdvancementProgress, AdvancementReply,
    AdvancementRequest,
};
mod block_entities_host;
mod loot_attributes_host;
pub use loot_attributes_host::{
    API50_CALLS, ATTRIBUTE_MODIFIERS, AttributeModifier, AttributeOperation, LOOT_ADDS,
    LOOT_ORDER_DEFAULT, LOOT_ORDER_LIMIT, LOOT_REMOVES, LOOT_TABLES, LootAddition, LootEdit,
    MOB_ATTRIBUTES, MobAttributes, OrderedLootEdit,
};
mod fake_player_host;
pub use block_entities_host::{
    API49_CALLS, API49_TICKS, AnimationLoop, BLOCK_ENTITY_ANIMATIONS, BLOCK_ENTITY_DATA,
    BLOCK_ENTITY_MODELS, BLOCK_ENTITY_SLOTS, BlockEntityAnimation, BlockEntityImage, BlockEntityOp,
    BlockEntityState, BlockEntityTick, BlockEntityWrite, validate_block_entity,
};
pub use fake_player_host::{
    API49_FAKE_USES, FAKE_PLAYER_REACH, FakeFace, FakePlayerAction, FakePlayerRequest,
    validate_fake_player,
};
mod registries_host;
pub use registration_host::{
    RegistrationKind, ServerRegistrationEntry, ServerRegistrationSnapshot,
};
pub use registries_host::{
    DataMapValues, RegistryEditSnapshot, RegistryKind, RegistryOverlaySnapshot, RegistryReadData, ServerRegistries,
};
mod displays_host;
pub use displays_host::{
    BOSS_BAR_PLAYERS, DISPLAY_NAME_BYTES, DISPLAY_TITLE_CHARS, MOD_BOSS_BARS, MOD_OBJECTIVES,
    MOD_SCORES, MOD_TEAMS, SCORE_HOLDER_CHARS, ServerDisplayLoan, ServerDisplays, TEAM_MEMBERS,
};
mod energy_host;
mod fluids_host;
pub use fluids_host::{FluidAction, FluidChange, FluidKey};
pub use server_bindings::horizon::mods::fluids::FluidStats;
mod lookup_host;
use lookup_host::LookupDirectory;
mod behaviour;

mod block_ticks_host;
pub use block_ticks_host::{
    BLOCK_TICK_EVENTS, BLOCK_TICK_RESCHEDULE_CALLS, BLOCK_TICK_RESCHEDULES, BlockTickEvent,
    BlockTickKind, BlockTickReschedule,
};

mod browser_events_host;
mod server_state;
mod server_use;
pub use server_use::{SERVER_USE_CALLS_PER_TICK, ServerUseContext, ServerUseDecision};
mod living_host;
pub use living_host::{BREATHE_CALLS_PER_TICK, LIVING_CALLS_PER_TICK, LivingConfig};

mod events;
mod messaging_ext_host;
mod messaging_host;
pub use messaging_ext_host::MessagingVersions;
mod net_host;
mod player_world;
mod server_living_extra;
mod server_world_extra;
mod player_movement_host;
pub use player_movement_host::PlayerMovement;
mod container_upgrade_host;
mod server_data_sync;
mod server_entity_control;
pub use server_entity_control::PlayerModifier;
pub use container_upgrade_host::ContainerUpgrade;
mod state_host;
mod extra_events;
mod client_register_extra;
pub use client_register_extra::{
    BoxMotion,
    BOXES_PER_MODEL, DECORATIONS_PER_MOD, DecorationRender, MODEL_TYPES_PER_MOD, ModelBox,
    PICK_CALLS_PER_PLAYER_TICK, PickDecision, PickEvent, PickTarget, TOOLTIPS_PER_MOD,
    TooltipElement, TooltipImage, TooltipPaint,
};
mod server_player_extra;
pub use server_player_extra::{
    PLAYER_EXTRA_OBSERVE_CALLS_PER_PLAYER_TICK, PLAYER_EXTRA_VETO_CALLS_PER_PLAYER_TICK,
};
mod world_events;
mod worldgen_host;
pub use behaviour::*;
pub use entity_ai_host::{EntityClass, Goal as EntityGoal};
pub use server_bindings::horizon::mods::server_hooks::{
    BehaviourConfig, EventConfig, LifecycleConfig, WorldEventConfig,
};
mod channel_host;
mod text_host;
pub use channel_host::{CHANNEL_DATA, CHANNEL_MESSAGES, ChannelPeers};
mod atmosphere_host;

mod audio_host;

mod client_extras_host;
mod client_fx_host;
mod client_render_registry_host;
mod screens_host;
mod wearables_host;
pub use screens_host::{
    SCREEN_MUTATIONS_PER_CALL, SCREEN_TEXT_CHARS, SCREEN_WIDGETS, ScreenSnapshot, ScreenWidget,
    ScreenWidgetKind,
};

pub use client_extras_host::TransitionBackdrop;
pub use client_fx_host::{ClientFxParticleAnimation, ClientFxParticleStyle};
pub use client_view::FogPlanes;
pub use client_screen_input::{
    SCREEN_INPUT_NO_CANCEL, SCREEN_INPUT_NOISY_CALLS_PER_PLAYER_TICK, SCREEN_INPUT_VETO_CALLS_PER_PLAYER_TICK,
    ScreenInputView,
};

pub use atmosphere_host::{AtmosphereEmitter, AtmosphereMix, AtmosphereScene, EyeMedium};
/// Canvas-screen pointer actions (API level 18).
pub use ui_bindings::exports::horizon::mods::ui_events::PointerKind;
/// The widget model a `ui` screen or settings page shows (WIT `interface
/// ui`), for the game to draw with its menus' own widgets.
pub use ui_bindings::horizon::mods::ui::{
    ButtonWidget, ItemWidget, ListWidget, Screen as UiScreen, TextWidget, Widget as UiWidget,
};
use ui_bindings::{UiHost, horizon::mods::ui};

/// Resolve each callback separately: level-17 UI exports lack the three
/// canvas callbacks, and older mods may have no ui-events interface at all.
#[derive(Default)]
struct UiCallbacks {
    select: Option<TypedFunc<(u32, u32), ()>>,
    closed: Option<TypedFunc<(), ()>>,
    settings_opened: Option<TypedFunc<(), ()>>,
    pointer: Option<TypedFunc<(PointerKind, f32, f32, u32), ()>>,
    scroll: Option<TypedFunc<(f32, f32, f32), ()>>,
    screen_key: Option<TypedFunc<(String, bool), ()>>,
}
impl UiCallbacks {
    fn new(store: &mut Store<State>, instance: &Instance) -> Self {
        let Some(interface) =
            instance.get_export_index(&mut *store, None, "horizon:mods/ui-events@0.1.0")
        else {
            return Self::default();
        };
        macro_rules! callback {
            ($name:literal) => {
                instance
                    .get_export_index(&mut *store, Some(&interface), $name)
                    .and_then(|index| instance.get_typed_func(&mut *store, index).ok())
            };
        }
        Self {
            select: callback!("select"),
            closed: callback!("closed"),
            settings_opened: callback!("settings-opened"),
            pointer: callback!("pointer"),
            scroll: callback!("scroll"),
            screen_key: callback!("screen-key"),
        }
    }
}
/// Capability `render`'s imports (docs/mods.md): the game draws the shapes.
mod render_bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "render-host",
        additional_derives: [PartialEq],
        with: {
            "horizon:mods/game": super::bindings::horizon::mods::game,
        },
    });
}
use render_bindings::horizon::mods::input;
/// Capability `input`'s records (WIT `interface input`).
pub use render_bindings::horizon::mods::input::{
    AimAssist, Event as InputEvent, HeldItem, ItemUse, LookDeviceKind, TouchButton, TouchContext,
};
/// What capability `render` asks the game to draw (WIT `interface render`).
pub use render_bindings::horizon::mods::render::{
    BarKind, Corner as RenderCorner, FarTerrain as ModFarTerrain, FillShape, FrameRate, HudBar,
    ItemShape, Minimap as ModMinimap, Point as RenderPoint, QuadShape, Rect as RenderRect, Shape,
    SpriteShape, TextShape, WorldLine, Zoom as ModZoom,
};
use render_bindings::{RenderHost, horizon::mods::render};
/// Capability `recipes`'s imports (docs/mods.md): the game's recipes and items.
mod recipes_bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "recipes-host",
    });
}
/// Capability `ui`'s recipe viewer panel (WIT `interface browser`).
pub use recipes_bindings::horizon::mods::browser::{
    Click as BrowserClick, Event as BrowserEvent, ItemKey as BrowserItemKey,
    Layout as BrowserLayout, RecipeView as BrowserRecipe, SlotClick as BrowserSlotClick,
    Stack as BrowserStack,
};
pub use recipes_bindings::horizon::mods::browser_ext::{
    Event as BrowserExtEvent, ItemFact as ItemFacts, OtherRecipe,
};
/// What capability `recipes` reads (WIT `interface recipes`).
pub use recipes_bindings::horizon::mods::recipes::{
    Item as RecipeItem, Kind as RecipeKind, Recipe, Stack as RecipeStack,
};
use recipes_bindings::{
    RecipesHost,
    horizon::mods::{browser, browser_ext, recipes},
};
/// Capability `world-read`'s imports (docs/mods.md): the player's loaded world.
mod world_read_bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "world-read-host",
    });
}
use world_read_bindings::WorldReadHost;
mod canvas_host;
mod client_world_host;
pub use canvas_host::{
    CANVAS_PAGE, CanvasImageShape, CanvasPanel, CanvasScreen, CanvasShape, CanvasUpload,
    FRAME_BUDGET, FRAME_BUDGET_MAX, IMAGE_SIDE, IMAGE_TEXELS, ImageRect, SCREEN_BUDGET_MAX,
    SCREEN_SHAPES, UPLOAD_BYTES,
};
pub use client_world_host::{
    BlockFace, BlockTable, CHANGES_MAX, CHANGES_RADIUS, COLUMN_CHUNKS, COLUMN_DEPTH, ChunkColumns,
    ClientDimension, ClientTexture, ClientWorldView, ColumnLayer, EntityCategory, EntityDot,
    FaceTint, Harvest, NO_SPRITE, NO_TOP, state_flags,
};

/// A mod's linear memory cap.
const MEMORY: usize = 64 << 20;
/// Element cap per table, and cap on each store's tables and memories. Generous
/// for real component mods (one or a few core instances), bounded against a
/// component that only allocates tables or extra memories.
const TABLE_ELEMENTS: usize = 100_000;
const TABLES: usize = 16;
const MEMORIES: usize = 16;
fn store_limits() -> StoreLimits {
    StoreLimitsBuilder::new()
        .memory_size(MEMORY)
        .table_elements(TABLE_ELEMENTS)
        .instances(16)
        .tables(TABLES)
        .memories(MEMORIES)
        .build()
}
/// Work units per call (1,000,000 = 1 ms with epochs; instructions with fuel): a bound on
/// runaway loops, far above the hooks' time budgets.
const FUEL_INIT: u64 = 2_000_000_000;
const FUEL_TICK: u64 = 50_000_000;
const FUEL_FRAME: u64 = 10_000_000;
const FUEL_EVENT: u64 = 100_000_000;
/// `world.generated-chunks` lists at most this many chunks.
pub const GENERATED_CHUNKS: usize = 256;
/// `worldgen-events.new-chunks` lists at most this many chunks.
pub const NEW_GENERATED_CHUNKS: usize = 4096;
/// Item uses and landed melee attacks retained per tick.
pub const PLAYER_ACTIONS: usize = 256;
/// Largest block container accepted by the plain-slot API.
pub const CONTAINER_SLOTS: usize = 256;
/// Blocks a mod may set per `world.set-blocks` call.
pub const BLOCKS_PER_CALL: usize = 4096;
/// Orders a mod may give per `entities.give-orders` call, mobs `entities.mobs` and
/// `entities.near` return, and `near`'s and an area's largest radius.
pub const ORDERS_PER_CALL: usize = 1024;
const OWN_ENTITIES: usize = 1024;
const NEAR_ENTITIES: usize = 256;
const NEAR_RADIUS: f64 = 64.0;
const AREA_RADIUS: f64 = 16.0;
/// `entities.spawn` calls one hook call may make.
const SPAWNS_PER_CALL: usize = 64;
/// `entities.ride`: at most this many per hook call, within this many blocks.
const RIDES_PER_CALL: usize = 64;
const RIDE_RANGE: f64 = 16.0;
/// `set-data`'s bounds: keys a mob keeps, a key's and a value's length.
const DATA_KEYS: usize = 32;
const DATA_KEY_CHARS: usize = 64;
const DATA_VALUE_CHARS: usize = 1024;
/// Chat lines a mod may show per call, HUD lines and their length.
const CHAT_PER_CALL: usize = 8;
/// `command.run-quiet` lines one call of a mod may queue (a quiet payload's
/// cap, `horizon_protocol::quiet::MAX_LINES`).
const QUIET_PER_CALL: usize = 256;
/// How far `game.raycast` sees, in blocks.
pub const RAYCAST_MAX: f32 = 1024.0;
const HUD_LINES: usize = 16;
const LINE_CHARS: usize = 256;
/// Bytes `storage::set` may write across one hook call: fuel bounds a
/// mod's CPU time per call, not the time a synchronous disk write takes, so
/// a cheap-in-fuel loop replacing one key with large payloads needs its own
/// cap, separate from the on-disk quota it would otherwise stay under.
const STORAGE_WRITE_BUDGET: u64 = 1 << 20;

/// Host memory one mod's undrained outputs may hold. Fuel bounds what the guest
/// does, not what the host copies for it, so a cheap loop over one big list
/// needs its own cap. An overrun stops the mod (`Outbox::check`).
const OUTPUT_BUDGET: usize = 16 << 20;

/// What a mod's calls queued for the game, within [`OUTPUT_BUDGET`] between two
/// [`Mods::drain`]s.
#[derive(Debug, Default)]
struct Outbox {
    list: Vec<Output>,
    bytes: usize,
}
impl std::ops::Deref for Outbox {
    type Target = Vec<Output>;
    fn deref(&self) -> &Vec<Output> {
        &self.list
    }
}
impl std::ops::DerefMut for Outbox {
    fn deref_mut(&mut self) -> &mut Vec<Output> {
        &mut self.list
    }
}
#[cfg(test)]
impl<T> PartialEq<T> for Outbox
where
    Vec<Output>: PartialEq<T>,
{
    fn eq(&self, other: &T) -> bool {
        self.list == *other
    }
}
impl Outbox {
    /// Past the budget `output` is dropped: the call is about to trap.
    fn push(&mut self, output: Output) {
        self.bytes = self.bytes.saturating_add(output_bytes(&output));
        if self.bytes <= OUTPUT_BUDGET {
            self.list.push(output);
        }
    }
    /// Takes over another mod's outputs (`net.call-mod`), and their bytes.
    fn absorb(&mut self, other: &mut Self) {
        for output in other.list.drain(..) {
            self.push(output);
        }
        other.bytes = 0;
    }
    /// Moves every queued output to `out`, releasing its accounted bytes.
    fn append_to(&mut self, out: &mut Vec<Output>) {
        out.append(&mut self.list);
        self.bytes = 0;
    }
    /// Removes every queued output and releases its accounted bytes.
    fn clear(&mut self) {
        self.list.clear();
        self.bytes = 0;
    }
    fn release(&mut self, bytes: usize) {
        self.bytes = self.bytes.saturating_sub(bytes);
        if self.list.is_empty() {
            self.bytes = 0;
        }
    }
    /// Removes and returns everything from `start` on, releasing its bytes.
    fn drain_from(&mut self, start: usize) -> Vec<Output> {
        self.split_off(start)
    }
    /// Removes the last queued output, releasing its accounted bytes.
    fn pop(&mut self) -> Option<Output> {
        let output = self.list.pop()?;
        self.release(output_bytes(&output));
        Some(output)
    }
    /// Accounting counterpart of `Vec::split_off`.
    fn split_off(&mut self, at: usize) -> Vec<Output> {
        let removed = self.list.split_off(at);
        let bytes: usize = removed.iter().map(output_bytes).sum();
        self.release(bytes);
        removed
    }
    fn check(&self) -> wasmtime::Result<()> {
        if self.bytes > OUTPUT_BUDGET {
            return Err(wasmtime::Error::msg("output budget exceeded"));
        }
        Ok(())
    }
}
/// About the memory `output` holds. The long lists are counted directly; the
/// rest by its printed length (a byte prints as up to five), which needs no arm
/// per variant.
fn output_bytes(output: &Output) -> usize {
    struct Count(usize);
    impl std::fmt::Write for Count {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0 += s.len();
            Ok(())
        }
    }
    size_of::<Output>()
        + match output {
            Output::SetBlocks {
                name,
                dimension,
                blocks,
            } => {
                let states: usize = blocks.iter().map(|b| b.state.len()).sum();
                name.len() + dimension.len() + blocks.len() * size_of::<BlockChange>() + states
            }
            Output::Channel { data, .. } | Output::NetMessage(NetMessage { data, .. }) => data.len(),
            other => {
                let mut count = Count(0);
                let _ = std::fmt::Write::write_fmt(&mut count, format_args!("{other:?}"));
                count.0
            }
        }
}

/// Per-call state that a trapped call must leave as it found it: the shared
/// energy/fluid reservation ledgers and the lent player inventories.
struct CallCheckpoints {
    energy: Option<EnergyReservations>,
    fluids: Option<fluids_host::Reservations>,
    inventories: Option<Box<dyn std::any::Any + Send>>,
}
fn capture_inventory_snapshot(slot: &InventoriesSlot) -> Option<Box<dyn std::any::Any + Send>> {
    slot.lock().ok()?.as_ref()?.snapshot()
}
fn restore_inventory_snapshot(
    slot: &InventoriesSlot,
    snapshot: Option<Box<dyn std::any::Any + Send>>,
) {
    if let Some(snapshot) = snapshot
        && let Ok(mut slot) = slot.lock()
        && let Some(inventories) = slot.as_mut()
    {
        inventories.restore(snapshot);
    }
}
impl CallCheckpoints {
    fn capture(mods: &Mods) -> Self {
        Self {
            energy: mods.energy_ledger.lock().ok().map(|ledger| ledger.clone()),
            fluids: mods.fluid_ledger.lock().ok().map(|ledger| ledger.clone()),
            inventories: capture_inventory_snapshot(&mods.inventories),
        }
    }
    fn rollback(self, mods: &mut Mods) {
        if let Some(energy) = self.energy
            && let Ok(mut ledger) = mods.energy_ledger.lock()
        {
            *ledger = energy;
        }
        if let Some(fluids) = self.fluids
            && let Ok(mut ledger) = mods.fluid_ledger.lock()
        {
            *ledger = fluids;
        }
        restore_inventory_snapshot(&mods.inventories, self.inventories);
    }
}

/// Resource names accepted by entity orders, shared across ticks until resources reload.
#[derive(Clone, Debug, Default)]
pub struct EntityResources {
    pub textures: std::collections::HashSet<String>,
    pub sounds: std::collections::HashSet<String>,
    /// Only vanilla particle codecs with no options, by network id.
    pub particles: std::collections::HashMap<String, i32>,
}

/// API 38: one death whose drops the claimant kept, staged by the game.
/// API 39: one queued energy change with the state it was planned against.
#[derive(Clone, Debug, PartialEq)]
pub struct EnergyChange {
    pub mod_id: String,
    pub dimension: String,
    pub pos: (i32, i32, i32),
    pub face: i32,
    pub before: (u64, u64),
    pub kind: EnergyKind,
    pub amount: u64,
    /// API 44: destination for `EnergyKind::Transfer`.
    pub to: Option<(String, (i32, i32, i32))>,
}

/// API 44: per-tick reservations so multiple queued energy operations on the
/// same store cannot be promised twice before they are applied.
#[derive(Clone, Default)]
pub(super) struct EnergyReservations {
    tick: u64,
    /// Signed change already promised to each store this tick.
    deltas: HashMap<(String, i32, i32, i32), i64>,
}
pub(super) type EnergyLedger = Arc<Mutex<EnergyReservations>>;

/// API 42: a queued cross-mod message with the state it was planned under.
#[derive(Clone, Debug, PartialEq)]
pub struct NetMessage {
    pub from: String,
    pub to: Option<String>,
    pub name: String,
    pub data: Vec<u8>,
}

/// API 41: one watched machine tick, as the game saw it.
#[derive(Clone, Debug, PartialEq)]
pub struct MachineTick {
    pub dimension: String,
    pub pos: (i32, i32, i32),
    pub state: String,
}

/// API 43: one registered structure-placement feature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldFeature {
    pub structure: String,
    pub spacing: u32,
    pub salt: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnergyKind {
    Capacity,
    Insert,
    Extract,
    Transfer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerDeathDrops {
    pub player: String,
    pub dimension: String,
    pub at: PlayerPoint,
    pub drops: Vec<MachineStack>,
}

/// What mods may read of the game, copied once per tick by the game.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// API 28: negotiated channel peers for running mod ids.
    pub channel_peers: ChannelPeers,
    /// API 81: each peer's announced schema version per mod id.
    pub messaging_versions: MessagingVersions,
    /// Simulation tick, including on servers without a window player.
    pub tick: u64,
    /// Whether the game is showing its touch controls.
    pub touch_active: bool,
    /// API 77: gameplay owns input focus (rather than a screen).
    pub input_focused: bool,
    /// The device of the most recent applied look movement.
    pub look_device: LookDeviceKind,
    /// API 33: what capability `atmosphere`'s `conditions` reads; none on the title.
    pub atmosphere: Option<AtmosphereScene>,
    /// API 75: local Music & Sound options; none without a client player.
    pub audio_mix: Option<AudioMix>,
    /// API 33: every sprite set the client's particle engine has, by name
    /// (`<namespace>:<name>`, vanilla types as `minecraft:<type>`), which
    /// `atmosphere.define-effect` checks a sprite against.
    pub particle_sets: Arc<std::collections::HashSet<String>>,
    /// API 66: every sound event the client's registry has (`<namespace>:<path>`),
    /// which `client-fx.register-sound` checks an event against.
    pub sound_events: Arc<std::collections::HashSet<String>>,
    /// API 35 client observations; nearest entities within 64 blocks, at most 256.
    pub client_entities: Arc<[EntityDot]>,
    pub client_entity_kinds: Arc<[String]>,
    pub food_stats: Option<FoodState>,
    /// None when the actual vanilla HUD layout is unavailable.
    pub hud_bars: Option<Vec<HudBar>>,
    pub player: Option<Player>,
    pub clock: Option<Clock>,
    /// The screen in GUI pixels (capability `render`'s `gui-size`).
    pub gui_size: (f32, f32),
    /// API 83: the open vanilla screen's bounded model (capability `screens`).
    pub screen: Option<ScreenSnapshot>,
    /// The main hand's stack (capability `input`'s `held`).
    pub held: Option<HeldItem>,
    /// API 55: full main-hand stack details; none when empty or on the title screen.
    pub held_details: Option<ItemInfo>,
    /// API 55: objectives and the selected sidebar known to this client.
    pub objectives: Vec<ObjectiveInfo>,
    pub scoreboard: Option<ScoreboardView>,
    /// API 55: the client-known Tab list; none on the title screen.
    pub tab: Option<TabView>,
    /// The game's frame counter: fps, min, 1% low (`render.frame-stats`).
    pub frame: (u32, u32, u32),
    /// The movement and click mappings `input.mapping` answers for:
    /// (mapping, the bound key's label, held).
    pub mappings: Vec<(&'static str, String, bool)>,
    /// Attack and use clicks in the last second.
    pub cps: (u32, u32),
    /// The HUD font's advance per character from U+0000
    /// (`render.text-width`); empty: 6 each.
    pub font_widths: Arc<[f32]>,
    /// The players on the server, for server mods.
    pub players: Vec<ServerPlayer>,
    /// Current server rules and difficulty, for read-only capability `world` queries.
    pub game_rules: std::collections::BTreeMap<String, String>,
    pub difficulty: String,
    /// The dimension-specific daylight and weather, with the server's shared clock.
    pub world_times: std::collections::BTreeMap<String, WorldTime>,
    /// The loaded mobs, for capability `entities`; the game fills it only
    /// while a running mod has it ([`Mods::wants_entities`]).
    pub entities: Arc<[ModEntity]>,
    /// The content mods' mob types, for `entities.spawn`; filled with [`Snapshot::entities`].
    pub mob_kinds: Arc<[String]>,
    /// Every loaded mob template kind (vanilla and content), for
    /// `entity-ai.register-class`; empty before the world opens.
    pub entity_templates: Arc<[String]>,
    /// Loaded mobs riding something: (rider, vehicle), for `entities.vehicle`
    /// and `entities.ride`; filled with [`Snapshot::entities`].
    pub vehicles: Arc<[(u32, u32)]>,
    /// Loaded mobs whose runtime species can be tamed (including content templates).
    pub tamable_mobs: Arc<[u32]>,
    /// Loaded resources used to check texture, sound and particle orders.
    pub entity_resources: Arc<EntityResources>,
    /// Players' right clicks on content mods' mobs during the last tick, for
    /// `entities.interactions`.
    pub interactions: Arc<[EntityInteraction]>,
    /// Item right clicks and landed melee hits during the last tick.
    pub item_uses: Arc<[PlayerItemUse]>,
    pub attacks: Arc<[PlayerAttack]>,
    pub hurt_events: Arc<[HurtEvent]>,
    pub deaths: Arc<[Death]>,
    pub player_damage: Arc<[PlayerDamage]>,
    /// API 31: last tick's player deaths and respawns, at most 256 each.
    pub player_deaths: Arc<[PlayerDeath]>,
    pub player_respawns: Arc<[PlayerRespawn]>,
    /// API 38: deaths whose drops the claimant kept, at most 256.
    pub player_death_drops: Arc<[PlayerDeathDrops]>,
    /// API 38: the only mod allowed to read [`Snapshot::player_death_drops`].
    pub death_drop_claimant: Option<String>,
    /// API 122, filled only while a running mod has capability server-entity-control:
    /// (uuid, state), (dimension, dropped item), last tick's foods and the
    /// ids of the attributes players have.
    pub player_states: Arc<[(String, PlayerState)]>,
    /// Items' own attribute modifiers by id, which worn stacks give (API 87).
    pub item_modifiers: Arc<HashMap<String, Vec<crate::wearables_sync::SyncedModifier>>>,
    pub dropped_items: Arc<[(String, DroppedItem)]>,
    pub foods_eaten: Arc<[FoodEaten]>,
    pub player_attributes: Arc<std::collections::HashSet<String>>,
    /// API 125: (uuid, their bags), filled only while a running mod has capability server-bags.
    pub bags: Arc<[(String, Vec<CarriedBag>)]>,
    /// API 31: (uuid, vitals, effects <= 64), filled only while a running mod has capability players.
    pub player_vitals: Arc<[(String, PlayerVitals, Vec<ActiveEffect>)]>,
    /// Status effects from the game registry, including for players-only mods.
    pub effect_ids: Arc<std::collections::HashSet<String>>,
    /// Where each online server player looks, by UUID, for `players.facing`.
    pub player_looks: Arc<[(String, PlayerLook)]>,
    /// API 123: by UUID, filled only while a running mod has capability players.
    pub player_movements: Arc<[(String, PlayerMovement)]>,
    /// The current vanilla op levels, by online player's UUID.
    pub player_permissions: Arc<[(String, u8)]>,
    /// Available dimensions and their current world border [min x, min z, max x, max z].
    pub teleport_borders: std::collections::BTreeMap<String, [f64; 4]>,
    /// Overworld level.dat spawn data, shared across the server's dimensions.
    pub world_spawn: Option<(String, WorldPoint, f32)>,
    /// The chunks first generated during the last tick, for `world.generated-chunks`.
    pub generated_chunks: Arc<[ChunkPos]>,
    /// API 43: the world seed, for deterministic mod worldgen.
    pub world_seed: u64,
    /// The first block along the player's view within [`RAYCAST_MAX`] and
    /// its distance from the eye, for `game.raycast`; the game works it out
    /// only while a mod calls it ([`Mods::wants_raycast`]).
    pub view_hit: Option<(f32, Hit)>,
    /// Nearest living entity along the view and its distance from the eye.
    pub view_entity: Option<(f32, EntityHit)>,
    /// Every item and recipe, for capability `recipes`; the game makes them
    /// once, and only while a mod reads them ([`Mods::wants_recipes`]).
    pub recipes: Option<Arc<Recipes>>,
    /// The `book-id`s of the recipes the player's book holds.
    pub known_recipes: Arc<[i32]>,
    /// The open inventory, crafting table, furnace, blast furnace or smoker
    /// takes recipes (`recipes.place`); false for spectators.
    pub placing: bool,
    /// The player is in creative mode (`recipes.give`).
    pub creative: bool,
    /// Which world the player is in (`game.world-id`): `sp:<save folder>`
    /// or `mp:<address>`; none on the title screen.
    pub world_id: Option<String>,
    /// API 50: loaded mobs' attribute values and modifiers, filled only
    /// while a mod has capability `entity-attributes` ([`Mods::wants_attributes`]).
    pub mob_attributes: Arc<[MobAttributes]>,
}

/// API 75: the client's current sound-category volumes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioMix {
    pub master: f32,
    pub music: f32,
    pub sound: f32,
    pub ambient: f32,
    pub weather: f32,
}

/// Capability `recipes`'s tables: `items` in the registry's order, which
/// each [`RecipeStack::item`] indexes.
#[derive(Clone, Debug, Default)]
pub struct Recipes {
    pub items: Vec<RecipeItem>,
    pub recipes: Vec<Recipe>,
    pub facts: Vec<ItemFacts>,
    pub others: Vec<OtherRecipe>,
}

/// Which mods a game starts: the window's game the client mods, the game
/// simulating the world the server mods, single player in the frame both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Runs {
    Client,
    Server,
    Both,
}
impl Runs {
    fn starts(self, side: Side) -> bool {
        match self {
            Runs::Both => true,
            Runs::Client => side != Side::Server,
            Runs::Server => side == Side::Server,
        }
    }
}

/// What mods asked the game to show since the last [`Mods::drain`].
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    /// API 20: checked now, applied on the live game after the hooks.
    BreakBlocksAs {
        mod_id: String,
        player: String,
        dimension: String,
        blocks: Vec<BlockChangePos>,
        options: BreakOptions,
    },
    /// `chat.show`: a line after the mod's name.
    Chat {
        name: String,
        text: String,
    },
    /// `chat.open`: prefill chat for the player; no message or command is sent.
    OpenChat {
        owner: usize,
        text: String,
    },
    /// API 83: `screens.press` clicks an enabled clickable widget of the named
    /// open vanilla screen; ignored if that screen is no longer open.
    ScreenPress {
        mod_id: String,
        screen: String,
        widget: u32,
    },
    /// API 83: `screens.close` closes the named open vanilla screen, as Escape
    /// does; ignored if that screen is no longer open.
    ScreenClose {
        mod_id: String,
        screen: String,
    },
    /// API 66: `client-chat.send`: a chat line to send as the player.
    /// Refused on apply when the Chat option restricts chat or Chat Delay is on.
    ClientChatSend {
        mod_id: String,
        text: String,
    },
    /// API 66: `client-chat.send-command`: a command line, without its slash,
    /// to run with the player's permissions. Same refusals as `ClientChatSend`.
    ClientChatSendCommand {
        mod_id: String,
        line: String,
    },
    /// A mod command's feedback, red when `error`.
    Feedback {
        text: String,
        error: bool,
    },
    /// `command.run`: a vanilla command line, without its slash, to run as
    /// the player.
    Command {
        line: String,
    },
    /// `command.run-quiet`: vanilla command lines to run as the player with
    /// nothing in the chat (`horizon_protocol::quiet` on a server).
    QuietCommands {
        mod_id: String,
        lines: Vec<String>,
    },
    /// API 20: server-mod command lines, with no command feedback or vanilla fallback.
    ModQuietCommands {
        mod_id: String,
        lines: Vec<String>,
    },
    /// The mod was turned off: it trapped, overran or failed to start.
    Stopped {
        name: String,
        reason: String,
    },
    /// `players.tell`: a line after the mod's name, to the player with this id.
    Tell {
        name: String,
        player: String,
        text: String,
    },
    /// API 52: `players.tell-rich`: a validated rich text after the mod's name.
    TellRich {
        name: String,
        player: String,
        text: horizon_client_core::text::Text,
    },
    /// `players.broadcast`: a line after the mod's name, to every player.
    Broadcast {
        name: String,
        text: String,
    },
    /// A server mod command's feedback, to the player who typed it.
    Reply {
        player: String,
        text: String,
        error: bool,
    },
    /// `world.set-blocks`: changes to make in `dimension`, in order, each
    /// state checked by the [`WorldView`] lent for the call.
    SetBlocks {
        name: String,
        dimension: String,
        blocks: Vec<BlockChange>,
    },
    /// API 28: a validated reservation, checked again against live endpoints on apply.
    StorageMove(StorageMove),
    StorageDataWrite(StorageDataWrite),
    GiveItemWithData {
        player: String,
        item: String,
        count: u32,
        mod_id: String,
        data: Option<String>,
    },
    /// API 38: give one stack with its full component patch.
    GiveItemWithComponents {
        player: String,
        stack: MachineStack,
    },
    SpawnItemWithData {
        dimension: String,
        at: EntityPoint,
        item: String,
        count: u32,
        mod_id: String,
        data: Option<String>,
    },
    Menu(MenuOperation),
    /// API 125: `server-bags`, applied once no player's state is borrowed.
    Bag(BagOp),
    /// API 37: a preimage-checked machine slot write, applied after hooks.
    MachineStackWrite(MachineStackWrite),
    /// API 124: a container turned into another with its items, applied after hooks.
    ContainerUpgrade(ContainerUpgrade),
    /// API 53: a hopper-style item move between two containers, applied after hooks.
    ItemTransfer(ItemTransfer),
    TransferGroup(Vec<ItemTransfer>),
    /// API 42: a queued cross-mod message.
    NetMessage(NetMessage),
    /// API 39: a preimage-checked energy change, applied after hooks.
    EnergyChange(EnergyChange),
    FluidChange(FluidChange),
    BlockDataWrite(BlockDataWrite),
    /// API 49: a block entity attachment change, applied after hooks.
    BlockEntityWrite(BlockEntityWrite),
    /// API 50: add (`Some`) or remove a mod's modifier `<mod id>:<id>` on a mob.
    AttributeModifier {
        mob: u32,
        attribute: String,
        id: String,
        change: Option<(f64, AttributeOperation)>,
    },
    BreakProgress {
        mod_id: String,
        dimension: String,
        pos: (i32, i32, i32),
        stage: i32,
    },
    /// API 28: scoped bytes, delivered over negotiated custom payloads after hooks.
    Channel {
        mod_id: String,
        player: Option<String>,
        name: String,
        data: Vec<u8>,
    },
    /// `world.set-loot-table`: a container's loot table, after the tick's block writes.
    SetLootTable {
        dimension: String,
        pos: (i32, i32, i32),
        table: String,
    },
    /// `players.add-effect`: a change sent to the player's client too.
    PlayerEffect {
        player: String,
        effect: EffectChange,
    },
    /// `world.set-container`: plain slots replaced after the tick's block writes.
    SetContainer {
        dimension: String,
        pos: (i32, i32, i32),
        slots: Vec<Option<ContainerItemStack>>,
    },
    /// `world.place-structure`: a template loaded after the tick's block writes.
    PlaceStructure {
        dimension: String,
        id: String,
        pos: (i32, i32, i32),
        rotation: u32,
        mirror: bool,
    },
    MobEffect {
        mob: u32,
        change: EffectChange,
    },
    MobPush {
        mob: u32,
        velocity: EntityPoint,
    },
    PlayerHeal {
        player: String,
        amount: f32,
    },
    SpawnItem {
        dimension: String,
        at: EntityPoint,
        item: String,
        count: u32,
    },
    Tame {
        mob: u32,
        owner: Option<String>,
    },
    DamageItem {
        player: String,
        hand: String,
        amount: u32,
    },
    Strike {
        mob: u32,
        hit: StrikeHit,
    },
    PlayerKnockback {
        player: String,
        strength: f32,
        dx: f64,
        dz: f64,
    },
    PlayerTeleport {
        player: String,
        target: TeleportTarget,
    },
    PlayerPush {
        player: String,
        velocity: EntityPoint,
    },
    /// API 123: replaces the player's velocity.
    PlayerVelocity {
        player: String,
        velocity: EntityPoint,
    },
    PlaySound {
        dimension: String,
        at: EntityPoint,
        sound: EntitySound,
    },
    /// `entities.ride`: a content mod's mob onto another mob, or off (none), with the
    /// tick's orders.
    Ride {
        rider: u32,
        vehicle: Option<u32>,
    },
    /// `world.set-spawner`: a monster spawner's mob, after the tick's block writes.
    SetSpawner {
        dimension: String,
        pos: (i32, i32, i32),
        entity: String,
    },
    /// `entities.give-orders`: orders to content mods' mobs, by id, in order, each
    /// checked against the tick's [`Snapshot::entities`].
    Orders {
        name: String,
        orders: Vec<(u32, EntityOrder)>,
    },
    /// API 78: `entity-ai.register-class`: a custom class definition to install
    /// in the live game as `<mod id>:<name>`.
    EntityClass {
        mod_id: String,
        class: entity_ai_host::EntityClass,
    },
    /// API 78: `entity-ai.remove-class`: remove one of the mod's classes.
    /// API 122: `server-entity-control`.
    HurtMobAs {
        player: String,
        mob: u32,
        amount: f32,
        damage_type: String,
    },
    IgniteMob {
        mob: u32,
        ticks: u32,
    },
    PlayerLightning {
        player: String,
        at: [f64; 3],
    },
    PushItem {
        item: u32,
        velocity: [f64; 3],
    },
    EntityClassRemoved {
        mod_id: String,
        name: String,
    },
    /// API 79: runtime registry edits changed (or a mod's edits were removed).
    RegistryEditsChanged,
    /// API 87: a stopped mod's extra-slot kinds, attributes and synced UI
    /// entries are gone; stored stacks go back to their players.
    WearablesCleared {
        mod_id: String,
        stacks: Vec<(String, MachineStack)>,
    },
    /// `entities.spawn`: a content mod's mob to spawn, persistent, with data stored on it.
    Spawn {
        name: String,
        kind: String,
        dimension: String,
        at: [f64; 3],
        yaw: f32,
        data: Vec<(String, String)>,
    },
    /// `ui.open-screen`: the mod's entry in `entries()`; what it shows is
    /// [`Mods::screen`].
    OpenScreen {
        owner: usize,
    },
    /// `ui.close-screen`: the mod closed its own screen (no `closed` back).
    CloseScreen {
        owner: usize,
    },
    /// API 66: `client-fx.spawn-particle`, drawn by the game as the mod's sprite set.
    /// API 84: `style` is the host-owned renderer of a kind registered through
    /// `client-fx.register-particle-renderer`.
    ClientFxParticles {
        mod_id: String,
        sprite_set: String,
        style: Option<ClientFxParticleStyle>,
        at: (f64, f64, f64),
        delta: (f64, f64, f64),
        count: u32,
        speed: f32,
    },
    /// API 66: `client-fx.play-sound`, at a world position or to the player only.
    ClientFxSound {
        mod_id: String,
        event: String,
        at: Option<(f64, f64, f64)>,
        volume: f32,
        pitch: f32,
    },
    /// API 66: `client-fx.set-ambient`; none stops the mod's ambient layer.
    ClientFxAmbient {
        mod_id: String,
        event: Option<String>,
        volume: f32,
    },
    /// API 84: `client-fx.set-mixer`; gain multipliers over the player's volume
    /// options for the 11 sound categories in settings order (master first).
    ClientFxMixer {
        mod_id: String,
        gains: [f32; 11],
    },
    /// `render.shake`: strength 0 to 1, fading out over `seconds` (≤ 10).
    Shake {
        strength: f32,
        seconds: f32,
    },
    /// `recipes.place`: the recipe book's click on this display id in the
    /// inventory, crafting table, furnace, blast furnace or smoker, all of
    /// it when `all`.
    PlaceRecipe {
        book_id: i32,
        all: bool,
    },
    /// `recipes.give`: a stack for a creative player.
    Give {
        item: String,
        count: u32,
        components: String,
    },
    PlayerSetHealth {
        player: String,
        health: f32,
    },
    PlayerHurt {
        player: String,
        amount: f32,
        damage_type: String,
    },
    PlayerSetFood {
        player: String,
        food: u32,
        saturation: f32,
    },
    PlayerGiveExperience {
        player: String,
        points: u32,
    },
    PlayerGiveLevels {
        player: String,
        levels: i32,
    },
    /// Ids from the snapshot's active effects at call time.
    PlayerClearEffects {
        player: String,
        ids: Vec<String>,
    },
    PlaySoundTo {
        player: String,
        sound: EntitySound,
    },
    SpawnParticles {
        dimension: String,
        particles: ParticleBurst,
    },
    Explode {
        dimension: String,
        center: WorldPoint,
        radius: f32,
        fire: bool,
        blast: BlastKind,
    },
    MakeBlockFall {
        dimension: String,
        pos: BlockChangePos,
        expected: String,
        velocity: WorldPoint,
        hurts: bool,
    },
}

/// The game's world as capability `world` reads it during a call: the
/// game lends one with [`Mods::lend_world`] and takes it back after.
pub trait WorldView: std::any::Any + Send {
    fn block_data(
        &self,
        _dimension: &str,
        _pos: BlockChangePos,
        _mod_id: &str,
    ) -> Result<BlockDataImage, String> {
        Err("no content block inventory at loaded position".into())
    }
    /// API 49: the attachment on a loaded mod block entity, if any.
    fn block_entity(
        &self,
        _dimension: &str,
        _pos: BlockChangePos,
    ) -> Result<Option<BlockEntityImage>, String> {
        Ok(None)
    }

    fn block_has_tag(&self, _block: &str, _tag: &str) -> bool {
        false
    }
    /// The block state at a position, `minecraft:oak_log[axis=y]`; `None`
    /// where no chunk of that dimension is loaded.
    fn block(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<String>;
    /// API 68: the absolute game tick a pending vanilla block tick at this
    /// position is due, if one is queued.
    fn pending_block_tick(&self, _dimension: &str, _x: i32, _y: i32, _z: i32) -> Option<u64> {
        None
    }
    /// OCEAN_FLOOR first-available heights of a loaded chunk, in local z * 16 + x order.
    fn heightmap(&self, _dimension: &str, _x: i32, _z: i32) -> Option<Vec<i32>> {
        None
    }
    /// API 36: the highest non-air block Y at or below `below_y` in a loaded
    /// column, read from the blocks (not a cached height).
    fn top_block(&self, _dimension: &str, _x: i32, _z: i32, _below_y: i32) -> Option<i32> {
        None
    }
    /// The biome at a position, `minecraft:plains`; `None` as for blocks.
    fn biome(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<String>;
    /// Sky light 15 at the position; false when no chunk can be read.
    fn can_see_sky(&self, _dimension: &str, _x: i32, _y: i32, _z: i32) -> bool {
        false
    }
    /// One block's plain container slots (components are not carried).
    fn container(
        &self,
        _dimension: &str,
        _x: i32,
        _y: i32,
        _z: i32,
    ) -> Option<Vec<Option<ContainerItemStack>>> {
        None
    }
    /// API 37: one loaded block's real slots with full component patches, for
    /// preimage-checked machine writes. None when absent or unloaded.
    fn machine_stacks(
        &self,
        _dimension: &str,
        _pos: BlockChangePos,
    ) -> Option<Vec<Option<MachineStack>>> {
        None
    }
    /// API 39: a loaded block's (amount, capacity), when it stores energy.
    /// API 62: loaded content block tank, including uninitialized (0,0).
    fn fluid_store(&self, _dimension: &str, _x: i32, _y: i32, _z: i32) -> Option<FluidStats> {
        None
    }
    fn energy_side(
        &self,
        _dimension: &str,
        _x: i32,
        _y: i32,
        _z: i32,
        _face: i32,
    ) -> Option<(u64, u64)> {
        None
    }
    /// API 28: shared reservation view; never exposes components to the guest.
    fn storage(&mut self) -> Option<&mut StorageView> {
        None
    }
    /// Check the item registry and that a nonempty stack fits its maximum size.
    fn check_item_stack(&self, item: &str, count: u32) -> Result<(), String> {
        if resource_id(item) && (1..=99).contains(&count) {
            Ok(())
        } else {
            Err(format!("invalid item stack {item} x{count}"))
        }
    }
    /// `check_item_stack` for a stack the game makes from its id alone, which
    /// may also be a shared item prototype's.
    fn check_new_stack(&self, item: &str, count: u32) -> Result<(), String> {
        self.check_item_stack(item, count)
    }
    /// The same per-call bound as players.give-item, including zero-count no-op.
    fn check_give_stack(&self, item: &str, count: u32) -> Result<(), String> {
        if count <= 6400 {
            self.check_item_stack(item, 1)
        } else {
            Err("give-item is at most 100 stacks per call".into())
        }
    }
    /// Whether a structure template exists in the loaded vanilla/mod resources.
    fn check_structure(&self, id: &str) -> Result<(), String> {
        Err(format!("no structure template {id}"))
    }
    /// Whether `dimension` is one the server has.
    fn has_dimension(&self, dimension: &str) -> bool;
    fn fluid_flow(&self, _dimension: &str, _pos: BlockChangePos) -> Option<[f64; 3]> {
        None
    }
    /// `Err` (why) for a state string that names no block state.
    fn check_state(&self, state: &str) -> Result<(), String>;
}

/// The view lent for the current calls, shared by every mod's store.
type WorldSlot = Arc<Mutex<Option<Box<dyn WorldView>>>>;

/// The real server inventories lent during mod hooks, shared between all mods.
/// Implementations validate item ids and preserve stack components on removal.
pub trait PlayerInventories: std::any::Any + Send {
    fn equipment(&self, _player: &str) -> Option<EquipmentSlots> {
        None
    }
    fn take_item(&mut self, player: &str, item: &str, count: u32) -> Result<u32, String>;
    /// API 31: remove up to max matching stacks' items (0 only counts); the game resolves tags and mod data.
    fn clear_items(
        &mut self,
        _player: &str,
        _filter: &ItemFilter,
        _mod_id: &str,
        _max: u32,
    ) -> Result<u32, String> {
        Err("clear-items unavailable".into())
    }
    fn give_item(&mut self, player: &str, item: &str, count: u32) -> Result<(), String>;
    fn give_item_with_data(
        &mut self,
        _player: &str,
        _item: &str,
        _count: u32,
        _mod_id: &str,
        _data: Option<&str>,
    ) -> Result<(), String> {
        Err("item data creation unavailable".into())
    }
    /// API 38: give one stack with its full component patch.
    fn give_item_with_components(
        &mut self,
        _player: &str,
        _stack: MachineStack,
    ) -> Result<(), String> {
        Err("item component creation unavailable".into())
    }
    /// API 80: whether `item` belongs to any of `tags`; validates the item and
    /// each tag against the game registry. Asked only for nonempty tag lists.
    fn wearable_item_allowed(&self, _item: &str, _tags: &[String]) -> Result<bool, String> {
        Err("wearables unavailable".into())
    }
    /// API 80: take one real stack of up to `count` of `item` out of the
    /// player's authoritative inventory, preserving components.
    fn take_wearable_stack(
        &mut self,
        _player: &str,
        _item: &str,
        _count: u32,
    ) -> Result<Option<MachineStack>, String> {
        Err("wearables unavailable".into())
    }
    /// API 80: put a real stack back into the player's authoritative inventory
    /// (or overflow drops), preserving components.
    fn give_wearable_stack(&mut self, _player: &str, _stack: MachineStack) -> Result<(), String> {
        Err("wearables unavailable".into())
    }
    /// A copy of the lent inventories' mutable state, restored if the call
    /// traps (`players.take-item`/`give-item`/`clear-items` mutate in place).
    fn snapshot(&self) -> Option<Box<dyn std::any::Any + Send>> {
        None
    }
    /// Restores a [`PlayerInventories::snapshot`] after a trapped call.
    fn restore(&mut self, _snapshot: Box<dyn std::any::Any + Send>) {}
}
type InventoriesSlot = Arc<Mutex<Option<Box<dyn PlayerInventories>>>>;

/// A mod's text panel, drawn every frame until it changes.
#[derive(Clone, Debug)]
pub struct Panel {
    pub corner: Corner,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Installed and turned off by the player.
    Off,
    Running,
    /// Turned on, and run by another game: a server mod in the window while
    /// the world runs on its server thread.
    Elsewhere,
    /// Could not load or start, or stopped while running.
    Failed(String),
}

/// One installed mod, for the Mods page.
pub struct Entry {
    pub path: PathBuf,
    /// None when the manifest could not be read (`status` says why).
    pub manifest: Option<Manifest>,
    pub status: Status,
    /// The mod's average time per call of its busiest hook.
    pub cost: Duration,
    /// Work used by the last call (all of it on overrun); see `last_fuel_used`.
    last_fuel: u64,
    run: Option<Running>,
    modified: Option<SystemTime>,
}
impl Entry {
    /// False once the mod trapped, was stopped or did not start.
    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }
    /// The running mod has a settings page (capability `ui` set widgets
    /// with `ui.set-settings`, or `input` registered keys the player may
    /// bind there): its row in Options > Mods gains a button.
    pub fn has_ui_settings(&self) -> bool {
        self.run.as_ref().is_some_and(|r| {
            let d = r.store.data();
            !d.ui.settings.is_empty() || !d.input.keys.is_empty()
        })
    }
}

struct Running {
    store: Store<State>,
    /// Optional UI callbacks; empty for a mod built before ui or a server mod.
    ui: UiCallbacks,
    container: ContainerCallbacks,
    chat: chat_host::ChatCallbacks,
    /// API 66: the mod's `client-chat-events.incoming` export.
    client_chat: client_chat_host::ClientChatCallbacks,
    /// API 66: the mod's `client-hud-events.frame` export.
    hud: hud_host::HudCallbacks,
    /// API 85: the mod's `client-render-stages-events.frame` export.
    render_stages: render_stages_host::RenderStageCallbacks,
    render_events: Option<render_events_host::RenderEventsHost>,
    /// API 94: the mod's optional `client-render-pipeline` callbacks.
    render_pipeline: Option<client_render_pipeline_host::RenderPipelineHost>,
    /// API 98: the mod's optional `client-player-state` export.
    player_state: Option<player_state_host::PlayerStateHost>,
    sound_engine: Option<sound_engine_host::SoundEngineHost>,
    client_world_events: Option<client_world_events_host::ClientWorldEventsHost>,
    client_view: Option<client_view::ClientViewEventsHost>,
    /// API 108: the mod's optional `client-screen-input` export.
    client_screen_input: Option<client_screen_input::ClientScreenInputHost>,
    /// API 57: the mod's `http-events.response` export.
    http: http_host::HttpCallbacks,
    /// API 58: the mod's `tooltip-events.lines` export.
    tooltip: tooltip_host::TooltipCallbacks,
    lifecycle: lifecycle_host::Callbacks,
    entity_ai: entity_ai_host::Callbacks,
    browser_events: browser_events_host::Callbacks,
    hooks: Hooks,
    /// It imports `game.raycast`.
    raycasts: bool,
    /// It imports `game.raycast-entity`.
    entity_raycasts: bool,
    /// It imports capability `recipes`.
    reads_recipes: bool,
    /// It imports `canvas` (capability `render`).
    canvas: bool,
    /// It imports capability `world-read`.
    reads_client_world: bool,
    reads_client_entities: bool,
    storage_api: bool,
    stack_data_api: bool,
    block_data_api: bool,
    machine_api: bool,
    /// It imports either API 37 machine-stack function.
    machine_stack_api: bool,
    /// It imports an API 39 energy function.
    energy_api: bool,
    fluids_api: bool,
    calls_mods: bool,
}

/// A running mod's exports and the hooks its `init` asked for.
enum Hooks {
    Client(HorizonMod, Registration),
    Server(HorizonServerMod, ServerRegistration),
}
impl Hooks {
    fn client(&self) -> Option<&Registration> {
        match self {
            Hooks::Client(_, r) => Some(r),
            Hooks::Server(..) => None,
        }
    }
    fn server(&self) -> Option<&ServerRegistration> {
        match self {
            Hooks::Server(_, r) => Some(r),
            Hooks::Client(..) => None,
        }
    }
    fn commands(&self) -> Vec<&str> {
        match self {
            Hooks::Client(_, r) => r.commands.iter().map(String::as_str).collect(),
            Hooks::Server(_, r) => r.commands.iter().map(|c| c.name.as_str()).collect(),
        }
    }
}

/// What capability `ui` pushed since the hooks last ran.
#[derive(Default)]
struct UiState {
    /// The screen `ui.open-screen` last pushed, until `ui.close-screen`.
    screen: Option<UiScreen>,
    /// The widgets `ui.set-settings` last pushed (the mod's page in
    /// Options > Mods).
    settings: Vec<UiWidget>,
    /// The calls since the last hook ended, for [`Output`].
    open: bool,
    close: bool,
    /// The last chat prefill in this hook, applied after its screen changes.
    chat: Option<String>,
}

impl UiState {
    /// Forget the changes of a call that trapped: nothing it asked for happens.
    fn cancel(&mut self) {
        self.open = false;
        self.close = false;
        self.chat = None;
    }

    /// Screen changes from one hook, including init, with its installed owner.
    fn drain(&mut self, owner: usize, out: &mut Vec<Output>) {
        if std::mem::take(&mut self.open) {
            out.push(Output::OpenScreen { owner });
        }
        if std::mem::take(&mut self.close) {
            out.push(Output::CloseScreen { owner });
        }
        if let Some(text) = self.chat.take() {
            out.push(Output::OpenChat { owner, text });
        }
    }
}

/// Capability `ui`'s panel beside container screens (`browser`).
#[derive(Default)]
struct BrowserState {
    items: Vec<BrowserStack>,
    /// Which `set-items` or `set-recipes` call the panel is from, unique
    /// across mods and reloads, so the game converts them once.
    version: u64,
    /// `set-recipes`' title and recipes, shown instead of the items.
    recipes: Option<RecipePage>,
    events: std::collections::VecDeque<BrowserEvent>,
}
/// What `browser.set-recipes` shows: a title, tabs (`tab` the selected
/// one) and the recipes.
#[derive(Clone, Debug)]
pub struct RecipePage {
    pub title: String,
    pub tabs: Vec<BrowserStack>,
    pub tab: u32,
    pub recipes: Vec<BrowserRecipe>,
    pub custom: Vec<Option<CustomGeometry>>,
}
/// Geometry beside a recipe, without changing the older browser recipe type.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomGeometry {
    pub width: u32,
    pub height: u32,
    pub slots: Vec<(i32, i32)>,
    pub result: Option<(i32, i32)>,
    pub texts: Vec<(i32, i32, String, u32)>,
    pub sprites: Vec<(i32, i32, String)>,
}
/// Applies a validated `browser-ext.set-layout` grid to a standard recipe.
fn layout_geometry(
    layout: &browser_ext::RecipeLayout,
    recipe: &mut BrowserRecipe,
) -> CustomGeometry {
    let pos = |p: u32| {
        (
            (p % layout.width * 18) as i32,
            (p / layout.width * 18) as i32,
        )
    };
    if let Some(note) = &layout.note {
        recipe.note = note.clone();
    }
    CustomGeometry {
        width: layout.width * 18,
        height: layout.height * 18,
        slots: layout.inputs.iter().map(|&p| pos(p)).collect(),
        result: layout.results.first().copied().map(pos),
        texts: Vec::new(),
        sprites: Vec::new(),
    }
}
static BROWSER_VERSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
/// Items a panel may hold, and events kept for `browser.poll`.
const BROWSER_ITEMS: usize = 8192;
/// `recipes.place` and `give` calls a hook call may make.
const RECIPE_ACTIONS: usize = 36;
/// Recipes `set-recipes` may show, slots in one, and stacks a slot cycles.
const BROWSER_RECIPES: usize = 256;
const RECIPE_SLOTS: usize = 9;
const RECIPE_TABS: usize = 16;
const SLOT_STACKS: usize = 64;
const BROWSER_EVENTS: usize = 256;
impl BrowserState {
    fn set_recipes(
        &mut self,
        title: String,
        tabs: Vec<BrowserStack>,
        tab: u32,
        entries: impl Iterator<Item = (BrowserRecipe, Option<CustomGeometry>)>,
    ) {
        let stack = |s: BrowserStack| BrowserStack {
            item: clip(s.item),
            components: clip_to(s.components, 4096),
            ..s
        };
        let cycle = |list: Vec<BrowserStack>| -> Vec<BrowserStack> {
            list.into_iter().take(SLOT_STACKS).map(stack).collect()
        };
        let (recipes, custom): (Vec<_>, Vec<_>) = entries
            .take(BROWSER_RECIPES)
            .map(|(r, custom)| {
                (
                    BrowserRecipe {
                        width: r.width.clamp(1, 3),
                        height: r.height.clamp(1, 3),
                        slots: r.slots.into_iter().take(RECIPE_SLOTS).map(cycle).collect(),
                        results: cycle(r.results),
                        note: clip(r.note),
                        ..r
                    },
                    custom,
                )
            })
            .unzip();
        self.recipes = (!recipes.is_empty()).then(|| RecipePage {
            title: clip(title),
            tabs: tabs.into_iter().take(RECIPE_TABS).map(stack).collect(),
            tab,
            recipes,
            custom,
        });
        self.version = BROWSER_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    fn push(&mut self, event: BrowserEvent) {
        if self.events.len() == BROWSER_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
}

/// Additive browser state; defaults preserve older mods' panel visibility.
#[derive(Default)]
struct BrowserExtState {
    bookmarks: Vec<BrowserStack>,
    item_lines: HashMap<u32, Vec<String>>,
    bookmark_lines: HashMap<u32, Vec<String>>,
    keep_empty: bool,
    recipe_layout: Option<browser_ext::RecipeLayout>,
    version: u64,
    events: std::collections::VecDeque<BrowserExtEvent>,
}
impl BrowserExtState {
    fn push(&mut self, event: BrowserExtEvent) {
        if self.events.len() == BROWSER_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
}

struct State {
    call_budget: budget::CallBudget,
    player_world: player_world::Budgets,
    name: String,
    id: String,
    snapshot: Arc<Snapshot>,
    out: Outbox,
    panel: Option<Panel>,
    ui: UiState,
    container: ContainerData,
    /// API 55: this client mod opted into pre-display incoming chat decisions.
    incoming_filter: bool,
    /// API 66: capability `client-chat`'s gate for its `send` calls.
    client_chat_allowed: bool,
    /// API 66: capability `client-hud`'s gate for its subscribe/layer calls.
    client_hud_allowed: bool,
    /// API 83: capability `screens`' gate and per-call mutation budget.
    screens_allowed: bool,
    screen_calls: u32,
    /// API 66: the mod's subscribed HUD stages, dirty flags and layers.
    hud: hud_host::HudState,
    sound_bindings: Option<Vec<(String, String)>>,
    /// API 85: capability `client-render-stages`'s gate and engine-stage layers.
    client_render_stages_allowed: bool,
    render_stages: render_stages_host::RenderStagesState,
    /// API 66: send budgets (4 messages and 1 command per second, burst 8).
    client_chat_sends: client_chat_host::ChatRate,
    client_chat_commands: client_chat_host::ChatRate,
    /// API 58: this client mod opted into `tooltip-events.lines` (step C calls it).
    tooltip_hook: bool,
    /// API 57: the mod's http allowlist, requests in flight, cache and budgets.
    http: http_host::HttpState,
    /// Capability `render`'s HUD shapes, drawn until replaced.
    shapes: Vec<Shape>,
    world_lines: ModWorldLines,
    /// Capability `render`'s corner panel.
    corner: Option<CornerPanel>,
    /// Capability `render`'s zoom, when the mod zooms.
    zoom: Option<ModZoom>,
    /// Capability `render`'s minimap, when the mod shows one.
    minimap: Option<ModMinimap>,
    /// Capability `render`'s far terrain, when the mod draws one.
    far_terrain: Option<ModFarTerrain>,
    input: InputState,
    browser: BrowserState,
    browser_ext: BrowserExtState,
    /// Capability `storage`'s folder; made on first `set`.
    data_dir: PathBuf,
    /// Bytes `storage::set` may still write before this hook call ends
    /// (reset per call in [`Mods::call`]): fuel bounds a mod's CPU time but
    /// not disk I/O time, so a loop of small-fuel, large-payload `set`s
    /// needs its own budget.
    storage_budget: u64,
    storage: StorageUsage,
    see_through: std::collections::HashSet<u32>,
    /// Tick of the last item spawn, and successful requests in that tick.
    item_spawn_budget: (Option<u64>, u32),
    break_budget: (Option<u64>, usize),
    mod_command_budget: (Option<u64>, usize),
    behaviour: behaviour::Behaviour,
    uses: (bool, bool),
    use_budget: channel_host::PlayerBudget,
    channel_budget: (Option<u64>, usize),
    packet_names: std::collections::HashSet<String>,
    packet_subscriptions: std::collections::HashSet<String>,
    packet_schemas: HashMap<String, messaging_host::PacketDef>,
    messaging_callback: Option<TypedFunc<(u64, String, Vec<u8>), ()>>,
    messaging_outgoing: Option<TypedFunc<(String,), (bool,)>>,
    messaging_outgoing_budget: (Option<u64>, usize),
    channel_receive_budget: (Option<u64>, usize),
    channel_callback: Option<TypedFunc<(String, Vec<u8>), ()>>,
    /// API 81: schema version negotiation, raw subscriptions and action cancel.
    messaging_schema_version: u32,
    messaging_raw_subscriptions: std::collections::HashSet<String>,
    messaging_ext_callback: Option<TypedFunc<(u64, String, Vec<u8>), ()>>,
    messaging_action_callback: Option<TypedFunc<(u64, String, String), (bool,)>>,
    messaging_action_budget: channel_host::PlayerBudget,
    active_action: Option<(u64, bool)>,
    /// Capability `atmosphere`'s profiles and mix (API 33).
    atmosphere: atmosphere_host::AtmosphereState,
    /// API 66: capability `client-fx`'s particle kinds, sounds and call budget.
    client_fx: client_fx_host::ClientFxState,
    /// API 93: capability `client-render-registry`'s validated registrations.
    client_render_registry: crate::client_render_registry::ModRenderRegistry,
    /// API 111: capability `client-register-extra`'s registrations.
    register_extra: client_register_extra::RegisterState,
    /// API 111: `server-pick-item`'s subscription (`None` without it) and budget.
    pick_item_enabled: Option<bool>,
    pick_item_budget: channel_host::PlayerBudget,
    /// API 115: `Some` only while `on-pick` runs.
    pick_components: Option<Option<Vec<u8>>>,
    /// API 103: capability `client-extras`' registrations.
    client_extras: client_extras_host::ClientExtrasState,
    /// API 80: capability `wearables` gate, persistent slots and call budget.
    wearables_allowed: bool,
    wearables: wearables_host::WearablesState,
    wearables_path: PathBuf,
    wearables_budget: (Option<u64>, usize),
    /// A caught wearable budget error still stops the mod after its hook returns.
    wearables_overrun: bool,
    server: bool,
    /// API 38: this server mod opted in to claiming player death drops.
    death_drops: bool,
    /// API 40: (tick, respawn, save) lifecycle opt-ins; API 69: save-begin.
    lifecycle: (bool, bool, bool, bool),
    /// API 41: this mod's host-managed persistent values.
    attachments: AttachmentStore,
    /// API 63: the engine-wide shared entries and this mod's budgets and
    /// queued change notices for them.
    shared_attachments: SharedAttachments,
    shared_budget: (Option<u64>, usize),
    shared_events: Vec<SharedChange>,
    shared_allowed: bool,
    /// API 78: custom entity classes, goals and the per-tick goal callback budget.
    entity_ai: entity_ai_host::EntityAiState,
    /// API 68: server-state subscription and capability gate.
    server_state_allowed: bool,
    server_state_subscriptions: (bool, bool, bool),
    server_state_budget: channel_host::PlayerBudget,
    server_state_score_budget: (Option<u64>, usize),
    server_state_scores: Vec<server_state::ScoreChange>,
    /// API 68: raw server-use subscription, capability gate and call budget.
    server_use_allowed: bool,
    world_events_enabled: Option<bool>,
    world_events_budget: (Option<u64>, usize),
    /// API 95: one per-tick call counter per server-mob-lifecycle kind except
    /// mob-griefing, which keeps `ServerCallbacks::mob_lifecycle_budget` (it is
    /// the per-block event that shared budget was sized for). A kind over its
    /// budget skips that mod's call; it never stops the mod.
    mob_lifecycle_budgets: [(Option<u64>, usize); server_mob_lifecycle::MOB_LIFECYCLE_KINDS],
    world_misc_enabled: Option<bool>,
    world_misc_budget: (Option<u64>, usize),
    /// Observations and vetoes are budgeted apart, so chunk watches, game
    /// events and per-tick statistics cannot silence the vetoes.
    world_misc_veto_budget: (Option<u64>, usize),
    /// Which `server-world-misc` families this mod subscribed to.
    world_misc_families: world_events::MiscFamilies,
    /// API 101: `None` without the capability, else whether subscribed.
    extra_events_enabled: Option<bool>,
    extra_events_budget: [(Option<u64>, usize); 4],
    /// API 104: `None` without the capability, else whether subscribed.
    player_extra_enabled: Option<bool>,
    /// Separate per-player budgets: noisy observations and vetoes.
    player_extra_observe_budget: channel_host::PlayerBudget,
    player_extra_veto_budget: channel_host::PlayerBudget,
    /// API 108: separate per-player budgets for noisy screen input events and
    /// for vetoes (interaction keys and HUD layers).
    client_screen_input_noisy_budget: channel_host::PlayerBudget,
    client_screen_input_veto_budget: channel_host::PlayerBudget,
    /// API 105: `None` without the capability, else whether subscribed.
    living_extra_enabled: Option<bool>,
    /// Per player, noisy events and vetoes apart; mobs share the "" player.
    living_extra_budget: channel_host::PlayerBudget,
    /// API 106: `None` without the capability, else whether subscribed.
    world_extra_enabled: Option<bool>,
    world_extra_budget: channel_host::PlayerBudget,
    /// API 109: `None` without the capability, else whether subscribed.
    data_sync_enabled: Option<bool>,
    data_map_calls: (Option<u64>, usize),
    /// API 122: `None` without the capability.
    entity_control: Option<server_entity_control::EntityControl>,
    /// Separate per-player budgets: noisy observations and modification vetoes.
    /// API 125: `server-bags`.
    bags_enabled: bool,
    bag_budget: channel_host::PlayerBudget,
    data_sync_observe_budget: channel_host::PlayerBudget,
    data_sync_modify_budget: channel_host::PlayerBudget,
    server_use_subscriptions: (bool, bool, bool),
    server_use_budget: channel_host::PlayerBudget,
    /// API 88: living-entity combat subscriptions, capability gate and budget.
    living_allowed: bool,
    living_subscriptions: living_host::LivingConfig,
    living_budget: living_host::LivingBudgets,
    /// API 99: entity travel, attack, tick, spawn and block-entity hooks.
    entity_travel_attack_allowed: bool,
    entity_travel_attack_subscriptions: server_entity_travel_attack_host::EntitySubscriptions,
    entity_travel_attack_budget: server_entity_travel_attack_host::EntityBudgets,
    /// API 99: per-player attack allowances, so one player's flood spends only
    /// their own share and the mod keeps running.
    entity_travel_attack_players: server_entity_travel_attack_host::PlayerBudget,
    entity_travel_attack_registry: server_entity_travel_attack_host::EntityTravelAttackRegistrySlot,
    server_block_ticks_allowed: bool,
    server_block_tick_watches: Vec<String>,
    server_block_tick_subscriptions: (bool, bool, bool),
    /// API 68: queued events for flush_server_block_ticks and their per-tick budget.
    server_block_tick_observations: std::cell::RefCell<Vec<block_ticks_host::BlockTickEvent>>,
    server_block_tick_budget: std::cell::RefCell<(Option<u64>, usize)>,
    /// API 68: validated shortening requests awaiting game application.
    server_block_tick_reschedules: Vec<block_ticks_host::BlockTickReschedule>,
    server_block_tick_reschedule_budget: std::cell::RefCell<(Option<u64>, usize)>,
    /// API 41: block ids whose machines get a tick callback.
    machine_watches: Vec<String>,
    /// API 44: where the fair 32-per-tick rotation resumes.
    machine_cursor: usize,
    /// API 42: payload names this mod registered.
    net_calls: net_host::Providers,
    net_allowed: bool,
    in_request: bool,
    request_budget: (Option<u64>, usize),
    incoming_budget: (Option<u64>, usize),
    net_names: Vec<String>,
    /// API 42: net messages allowed this tick (64).
    net_budget: (Option<u64>, usize),
    /// API 44: shared energy reservations for this tick.
    energy_ledger: EnergyLedger,
    /// API 43/86: the shared, world-owned worldgen registry and this mod's
    /// capability/budget gate.
    worldgen: worldgen_host::WorldgenRegistrySlot,
    worldgen_allowed: bool,
    worldgen_budget: (Option<u64>, usize),
    /// API 39: energy operations allowed this tick (64).
    energy_budget: (Option<u64>, usize),
    fluid_budget: (Option<u64>, usize),
    fluid_ledger: fluids_host::Ledger,
    /// API 39: the shared provider directory.
    lookup: LookupDirectory,
    displays: displays_host::DisplaySlot,
    registries: registries_host::RegistrySlot,
    /// API 79: runtime registry edits shared by all mods and the game.
    registry_edits: registries_host::RegistryEditSlot,
    registry_edit_allowed: bool,
    registry_edit_budget: (Option<u64>, usize),
    /// API 92: registration-time entries shared by all mods and the game.
    registrations: registration_host::RegistrationSlot,
    registration_allowed: bool,
    registration_budget: (Option<u64>, usize),
    advancement_budget: (Option<u64>, usize),
    registry_budget: (Option<u64>, usize),
    /// API 49: block entity calls this tick (64) and the tick rotation.
    block_entity_budget: (Option<u64>, usize),
    /// API 52: `text` and `tell-rich` calls this tick (64).
    text_budget: (Option<u64>, usize),
    block_entity_cursor: usize,
    /// API 51: the distinct models this mod has bound (`set-model`).
    block_entity_models: std::collections::HashSet<String>,
    /// API 54: the distinct animation names this mod has played (`set-animation`).
    block_entity_animations: std::collections::HashSet<String>,
    /// API 50: this mod's loot edits by table, their change count and the
    /// per-tick budgets of `loot-tables` and `entity-attributes`.
    loot_edits: std::collections::BTreeMap<String, LootEdit>,
    /// API 64: this mod's edit order per table (`loot-tables.set-table-order`).
    loot_orders: std::collections::BTreeMap<String, i32>,
    loot_generation: u64,
    loot_budget: (Option<u64>, usize),
    attribute_budget: (Option<u64>, usize),
    storage_move_budget: (Option<u64>, usize),
    machines: machines::MachineState,
    limits: StoreLimits,
    world: WorldSlot,
    inventories: InventoriesSlot,
    /// Capability `render`'s images, canvas box and frame budget.
    canvas: canvas_host::CanvasState,
    client_world: client_world_host::ClientWorldSlot,
    entity_calls: crate::client_queries::EntityCallBudget,
    /// `client-world.changes` chunks a call past `CHANGES_MAX` held back.
    changes_backlog: client_world_host::ChangesBacklog,
}

/// The installed mods and the engine running them. `Mods::default()` is
/// the state with none: no engine, and every hook a no-op.
#[derive(Default)]
pub struct Mods {
    /// Avoid dispatching the same vetoed pause transition on every frame.
    pause_veto_cache: Option<bool>,
    /// API 102: the resident columns and what each subscriber has been told.
    chunk_feeds: client_world_events_host::ChunkFeeds,
    engine_cache: Option<Arc<engine::Cache>>,
    container_bridge: container_host::Bridge,
    machine_bridge: machines::Bridge,
    menu_leases: machines::MenuLeases,
    /// API 39: the provider directory shared by every running mod.
    lookup: LookupDirectory,
    /// API 63: the shared-attachment entries every capability holder reads.
    shared: SharedAttachments,
    /// API 63: shared-attachment changes awaiting their watchers.
    shared_events: Vec<SharedChange>,
    displays: displays_host::DisplaySlot,
    registries: registries_host::RegistrySlot,
    /// API 79: runtime registry edits owned by running mods.
    registry_edits: registries_host::RegistryEditSlot,
    /// API 92: registration-time entries owned by running mods.
    registrations: registration_host::RegistrationSlot,
    /// API 43/86: world-owned worldgen feature sites and registry entries.
    worldgen: worldgen_host::WorldgenRegistrySlot,
    /// API 99: shared villager roles and item prototypes owned by running mods.
    entity_travel_attack_registry: server_entity_travel_attack_host::EntityTravelAttackRegistrySlot,
    /// API 44: shared energy reservations for this tick.
    energy_ledger: EnergyLedger,
    fluid_ledger: fluids_host::Ledger,
    /// API 42: messages to deliver on the next server tick.
    net_calls: net_host::Providers,
    net_inbox: VecDeque<NetMessage>,
    container_shift: ContainerShift,
    entries: Vec<Entry>,
    snapshot: Arc<Snapshot>,
    out: Vec<Output>,
    world: WorldSlot,
    inventories: InventoriesSlot,
    /// Capability `world-read`'s view, lent by the game.
    client_world: client_world_host::ClientWorldSlot,
    /// The mod-image page the running mods' canvases share.
    page: canvas_host::PageSlot,
    /// The calls under way are `frame` calls: the budget controller runs.
    framing: bool,
    /// The host's thermal limit also applies to mods started later.
    canvas_screen_budget_limited: bool,
    /// Moves on whenever a mod starts or stops: the game resends the server
    /// mods' commands to players when it changes.
    generation: u64,
    /// API 50: the loot edits last handed out ([`Mods::take_loot_edits`]).
    loot_seen: Option<(u64, u64)>,
    /// API 58: tooltip answers by item, with the tick each was asked on.
    tooltip_cache: HashMap<tooltip_host::TooltipKey, (u64, Vec<String>)>,
    /// The last tick passed to [`Mods::tick`].
    tooltip_now: u64,
    connected_world: Option<String>,
    client_world_loaded: bool,
    client_stopped: bool,
    reload_version: u64,
}

impl Mods {
    /// An isolated engine with an explicit limit mode (especially for tests).
    /// Engine backend selection still respects HORIZON_MODS_ENGINE/force-pulley.
    pub fn with_limit(limit: LimitMode) -> Self {
        Self {
            engine_cache: Some(Arc::new(engine::Cache::new(limit))),
            ..Self::default()
        }
    }
    /// Lines disappear with their owning runtime, or when the player leaves.
    pub fn world_lines(&self) -> impl Iterator<Item = &ModWorldLines> {
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref().map(|r| &r.store.data().world_lines))
    }
    pub fn clear_world_lines(&mut self) {
        for r in self.entries.iter_mut().filter_map(|e| e.run.as_mut()) {
            r.store.data_mut().world_lines = ModWorldLines::default();
        }
    }
    /// Buttons in draw order; the last one wins an overlap.
    pub fn touch_buttons(
        &self,
    ) -> impl DoubleEndedIterator<Item = (usize, &str, &TouchButton, bool)> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.run.as_ref().map(|r| (i, &r.store.data().input)))
            .flat_map(|(i, input)| {
                input
                    .touch_buttons
                    .iter()
                    .map(move |(name, b)| (i, name.as_str(), b, input.touch_down.contains(name)))
            })
    }
    pub fn touch_key(&mut self, owner: usize, name: &str, pressed: bool) {
        if let Some(r) = self.entries.get_mut(owner).and_then(|e| e.run.as_mut()) {
            let state = r.store.data_mut();
            let input = &mut state.input;
            if !pressed
                || input.touch_buttons.iter().any(|(n, _)| n == name)
                || state.canvas.box_key.as_deref() == Some(name)
            {
                input.touch_key(name, pressed);
            }
        }
    }
    /// A resolved automatic/explicit touch button holds a registered key.
    pub fn registered_touch_key(&mut self, owner: usize, name: &str, pressed: bool) {
        if let Some(run) = self.entries.get_mut(owner).and_then(|e| e.run.as_mut()) {
            let input = &mut run.store.data_mut().input;
            if !pressed || input.keys.iter().any(|k| k.name == name) {
                input.touch_key(name, pressed);
            }
        }
    }
    /// A user-bound controller action for a registered key. Independent of keyboard and touch.
    pub fn controller_key(&mut self, owner: usize, name: &str, pressed: bool) {
        if let Some(run) = self.entries.get_mut(owner).and_then(|e| e.run.as_mut()) {
            let input = &mut run.store.data_mut().input;
            if input.keys.iter().any(|k| k.name == name) {
                input.controller_key(name, pressed);
            }
        }
    }
    pub fn touch_key_down(&self, owner: usize, name: &str) -> bool {
        self.entries
            .get(owner)
            .and_then(|e| e.run.as_ref())
            .is_some_and(|r| r.store.data().input.touch_down.iter().any(|n| n == name))
    }
    /// Changes whenever the running mods (so their commands) change.
    pub fn generation(&self) -> u64 {
        self.generation
    }
    /// Only storage API users need component descriptions in the world loan.
    pub fn wants_storage(&self) -> bool {
        self.entries.iter().any(|e| {
            e.run
                .as_ref()
                .is_some_and(|r| r.storage_api || r.stack_data_api)
        })
    }
    pub fn stack_data_mods(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter_map(|e| {
                e.run
                    .as_ref()
                    .filter(|r| r.stack_data_api)
                    .map(|r| r.store.data().id.clone())
            })
            .collect()
    }
    /// Whether a running mod may use capability `world`: only then is a
    /// view worth lending.
    pub fn wants_world(&self) -> bool {
        self.entries.iter().any(|e| {
            e.status == Status::Running
                && e.manifest.as_ref().is_some_and(|m| {
                    m.capabilities.contains(&crate::Capability::World)
                        || m.capabilities.contains(&crate::Capability::BlockEntities)
                        || m.capabilities
                            .contains(&crate::Capability::ServerBlockTicks)
                })
        })
    }
    /// Whether lending inventories for capability `players` is useful.
    pub fn wants_players(&self) -> bool {
        self.entries.iter().any(|e| {
            e.status == Status::Running
                && e.manifest
                    .as_ref()
                    .is_some_and(|m| m.capabilities.contains(&crate::Capability::Players))
        })
    }
    /// API 38: the first running mod that opted in to claiming death drops and
    /// exports the `player-died` hook. No one else is called, so vanilla drops
    /// are untouched unless a capable mod is present.
    pub fn death_drop_claimant(&self) -> Option<String> {
        self.entries.iter().find_map(|e| {
            let run = e.run.as_ref()?;
            (run.store.data().death_drops
                && matches!(&run.hooks, Hooks::Server(m, _) if m.player_died.is_some()))
            .then(|| run.store.data().id.clone())
        })
    }
    /// API 38: offer a death's drops to the claimant. True means it kept them.
    pub fn player_died(
        &mut self,
        player: &ServerPlayer,
        dimension: &str,
        at: DeathPoint,
        drops: Vec<DeathStack>,
        claimant: &str,
    ) -> bool {
        let Some(i) = self.entries.iter().position(|e| {
            e.run
                .as_ref()
                .is_some_and(|r| r.store.data().id == claimant)
        }) else {
            return false;
        };
        if !channel_host::allowance(
            &mut self.entries[i]
                .run
                .as_mut()
                .unwrap()
                .store
                .data_mut()
                .storage_move_budget,
            self.snapshot.tick,
            32,
        ) {
            return false;
        }
        let result = self.call(i, FUEL_EVENT, |r| {
            if let Hooks::Server(m, _) = &r.hooks
                && let Some(f) = m.player_died
            {
                let (claimed,) = f.call(
                    &mut r.store,
                    (player.clone(), dimension.to_owned(), at, drops),
                )?;
                Ok(claimed)
            } else {
                Ok(false)
            }
        });
        result == Some(true)
    }
    /// API 41/44: deliver watched machine ticks, 32 calls per mod per tick.
    /// Matching uses the block id without state properties, and delivery
    /// rotates from the last key so every matching machine eventually ticks.
    pub fn machine_ticks(&mut self, mut ticks: Vec<MachineTick>) {
        ticks.sort_by(|a, b| {
            (&a.dimension, a.pos.0, a.pos.1, a.pos.2).cmp(&(
                &b.dimension,
                b.pos.0,
                b.pos.1,
                b.pos.2,
            ))
        });
        for i in 0..self.entries.len() {
            let (watches, f, cursor) = match self.entries[i].run.as_ref() {
                Some(r) if !r.store.data().machine_watches.is_empty() => {
                    let f = match &r.hooks {
                        Hooks::Server(m, _) => m.machine_ticked,
                        _ => None,
                    };
                    (
                        Some(r.store.data().machine_watches.clone()),
                        f,
                        r.store.data().machine_cursor,
                    )
                }
                _ => (None, None, 0),
            };
            let Some(watches) = watches else { continue };
            let Some(f) = f else { continue };
            let matching: Vec<&MachineTick> = ticks
                .iter()
                .filter(|tick| {
                    let id = tick.state.split('[').next().unwrap_or(&tick.state);
                    watches.iter().any(|p| {
                        p == id || p.strip_suffix('*').is_some_and(|ns| id.starts_with(ns))
                    })
                })
                .collect();
            if matching.is_empty() {
                continue;
            }
            let start = cursor % matching.len();
            let mut used = 0;
            for tick in matching
                .iter()
                .cycle()
                .skip(start)
                .take(matching.len().min(32))
            {
                let (dimension, pos, state) =
                    (tick.dimension.clone(), tick.pos, tick.state.clone());
                let called = self.call(i, FUEL_EVENT, |r| {
                    f.call(
                        &mut r.store,
                        (
                            dimension,
                            BlockPos {
                                x: pos.0,
                                y: pos.1,
                                z: pos.2,
                            },
                            state,
                        ),
                    )?;
                    Ok(())
                });
                if called.is_some() {
                    used += 1;
                }
            }
            let next = self.entries[i]
                .run
                .as_ref()
                .map_or(0, |r| r.store.data().machine_cursor);
            if let Some(run) = self.entries[i].run.as_mut() {
                run.store.data_mut().machine_cursor = next.wrapping_add(used);
            }
        }
    }
    /// API 40: call the opted-in server mods at the start or end of a tick.
    pub fn lifecycle_tick(&mut self, start: bool, tick: u64) {
        for i in 0..self.entries.len() {
            let f = match self.entries[i].run.as_ref() {
                Some(r) if r.store.data().lifecycle.0 => match &r.hooks {
                    Hooks::Server(m, _) if start => m.server_tick_start,
                    Hooks::Server(m, _) => m.server_tick_end,
                    _ => None,
                },
                _ => None,
            };
            if let Some(f) = f {
                self.call(i, FUEL_EVENT, |r| {
                    f.call(&mut r.store, (tick,))?;
                    Ok(())
                });
            }
        }
    }
    /// API 40: a player was placed by a respawn.
    pub fn player_respawned_hook(
        &mut self,
        player: &ServerPlayer,
        dimension: &str,
        at: DeathPoint,
    ) {
        for i in 0..self.entries.len() {
            let f = match self.entries[i].run.as_ref() {
                Some(r) if r.store.data().lifecycle.1 => match &r.hooks {
                    Hooks::Server(m, _) => m.player_respawned,
                    _ => None,
                },
                _ => None,
            };
            if let Some(f) = f {
                let (player, dimension, at) = (player.clone(), dimension.to_owned(), at);
                self.call(i, FUEL_EVENT, |r| {
                    f.call(&mut r.store, (player, dimension, at))?;
                    Ok(())
                });
            }
        }
    }
    /// API 40: around a server save.
    pub fn server_save(&mut self, before: bool, saved: bool) {
        for i in 0..self.entries.len() {
            if before {
                let f = match self.entries[i].run.as_ref() {
                    Some(r) if r.store.data().lifecycle.2 => match &r.hooks {
                        Hooks::Server(m, _) => m.before_save,
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(f) = f {
                    self.call(i, FUEL_EVENT, |r| {
                        f.call(&mut r.store, ())?;
                        Ok(())
                    });
                }
            } else {
                let f = match self.entries[i].run.as_ref() {
                    Some(r) if r.store.data().lifecycle.2 => match &r.hooks {
                        Hooks::Server(m, _) => m.after_save,
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(f) = f {
                    self.call(i, FUEL_EVENT, |r| {
                        f.call(&mut r.store, (saved,))?;
                        Ok(())
                    });
                }
            }
        }
    }
    pub fn lend_inventories(&mut self, inventories: Box<dyn PlayerInventories>) {
        *self
            .inventories
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(inventories);
    }
    pub fn take_inventories(&mut self) -> Option<Box<dyn PlayerInventories>> {
        self.inventories
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }
    /// Whether a running mod may use capability `entities`: only then is
    /// [`Snapshot::entities`] worth filling.
    pub fn wants_entities(&self) -> bool {
        self.entries.iter().any(|e| {
            e.status == Status::Running
                && e.manifest.as_ref().is_some_and(|m| {
                    m.capabilities.contains(&crate::Capability::Entities)
                        || m.capabilities.contains(&crate::Capability::EntityAi)
                        || (m.capabilities).contains(&crate::Capability::ServerEntityControl)
                })
        })
    }
    /// Lends the game's world to capability `world` for the calls until
    /// [`Mods::take_world`]; with none lent, `get-block` finds nothing and
    /// `set-blocks` checks only its count.
    pub fn lend_world(&mut self, view: Box<dyn WorldView>) {
        if let Ok(mut slot) = self.world.lock() {
            *slot = Some(view);
        }
    }
    /// The view [`Mods::lend_world`] lent, back to the game.
    pub fn take_world(&mut self) -> Option<Box<dyn WorldView>> {
        self.world.lock().ok()?.take()
    }

    /// Reads every mod at `paths` and starts those `enabled` says are on,
    /// client and server mods alike. A command that `reserved` (vanilla's
    /// commands) or an earlier mod already uses is refused.
    pub fn load(
        paths: &[PathBuf],
        enabled: impl Fn(&str) -> bool,
        reserved: impl Fn(&str) -> bool,
    ) -> Mods {
        Mods::load_for(Runs::Both, paths, enabled, reserved)
    }
    /// [`Mods::load`], starting only the mods `runs` says this game runs; the
    /// others that are on are [`Status::Elsewhere`].
    pub fn load_for(
        runs: Runs,
        paths: &[PathBuf],
        enabled: impl Fn(&str) -> bool,
        reserved: impl Fn(&str) -> bool,
    ) -> Mods {
        let mut mods = Mods::default();
        mods.load_into(runs, paths, enabled, reserved);
        mods
    }
    /// [`Mods::load_for`] into these mods, which have none yet: what the
    /// game lent them ([`Mods::lend_client_world`]) serves the mods' `init`.
    pub fn load_into(
        &mut self,
        runs: Runs,
        paths: &[PathBuf],
        enabled: impl Fn(&str) -> bool,
        reserved: impl Fn(&str) -> bool,
    ) {
        let mods = self;
        for path in paths {
            let modified = modified(path);
            let mut entry = Entry {
                path: path.clone(),
                manifest: None,
                status: Status::Off,
                cost: Duration::ZERO,
                last_fuel: 0,
                run: None,
                modified,
            };
            match Package::read(path) {
                Err(e) => entry.status = Status::Failed(e),
                Ok(package) => {
                    let on = enabled(&package.manifest.id);
                    entry.manifest = Some(package.manifest.clone());
                    if on && !runs.starts(package.manifest.side) {
                        entry.status = Status::Elsewhere;
                    } else if on {
                        // Content is read before the world loads; a mod whose
                        // content is refused stays off, with the reason.
                        let content = crate::Content::read(path, &package.manifest);
                        entry.status =
                            match content.and_then(|_| mods.start(path, &package, &reserved)) {
                                Ok(run) => {
                                    entry.run = run;
                                    Status::Running
                                }
                                Err(e) => {
                                    mods.clear_mod_edits(&package.manifest.id);
                                    Status::Failed(e)
                                }
                            };
                    }
                }
            }
            if let (Status::Failed(reason), Some(m)) = (&entry.status, &entry.manifest) {
                log::warn!("Horizon: mod {} did not start: {reason}", m.id);
            }
            if let Some(run) = &mut entry.run {
                run.store
                    .data_mut()
                    .ui
                    .drain(mods.entries.len(), &mut mods.out);
            }
            mods.entries.push(entry);
        }
    }

    /// Starts a mod's code; `Ok(None)` for a content-only mod, which has
    /// nothing to run (the game reads its content before the world loads).
    /// `path` is the mod's own `.hmod` or folder, for capability `storage`'s
    /// per-mod directory.
    fn start(
        &mut self,
        path: &Path,
        package: &Package,
        reserved: &dyn Fn(&str) -> bool,
    ) -> Result<Option<Running>, String> {
        let m = &package.manifest;
        let Some(wasm) = &package.wasm else {
            return Ok(None);
        };
        // Two running mods with the same id would share one `data_dir`
        // (capability `storage`): the first loaded keeps the id.
        if self
            .entries
            .iter()
            .any(|e| e.run.is_some() && e.manifest.as_ref().is_some_and(|other| other.id == m.id))
        {
            return Err(format!("another running mod already uses id {}", m.id));
        }
        let server = m.side == Side::Server;
        let taken: Vec<String> = self
            .entries
            .iter()
            .filter_map(|e| e.run.as_ref())
            .filter(|r| r.hooks.server().is_some() == server)
            .flat_map(|r| r.hooks.commands())
            .map(str::to_owned)
            .collect();
        let snapshot = self.snapshot.clone();
        let world = self.world.clone();
        let inventories = self.inventories.clone();
        let client_world = self.client_world.clone();
        let page = self.page.clone();
        let container_bridge = self.container_bridge.clone();
        let container_shift = self.container_shift.clone();
        let mut canvas = canvas_host::CanvasState::new(page);
        canvas.limit_screen_budget(self.canvas_screen_budget_limited);
        let cache = self.engine_cache.get_or_insert_with(engine::shared);
        let budget = cache.limit;
        let engine::Compiled {
            engine,
            linker,
            component,
        } = cache.compile_env(wasm)?;
        let ty = component.component_type();
        let imports: Vec<String> = ty
            .imports(engine)
            .map(|(name, _)| name.to_string())
            .collect();
        let functions = crate::api_level::imports(wasm)?;
        m.check_code_imports(imports.iter().map(String::as_str), &functions)?;
        // A function this Horizon doesn't have: say so, not wasmtime's linking error.
        if functions.iter().any(|f| {
            matches!(
                f.as_str(),
                "canvas.open-canvas-screen"
                    | "canvas.set-screen-items"
                    | "canvas.set-canvas-screen"
                    | "canvas.close-canvas-screen"
            )
        }) && !m.capabilities.contains(&crate::Capability::Ui)
        {
            return Err("canvas screens need capability ui as well as render".into());
        }
        let (level, function) = crate::api_level::needed(functions.iter().map(String::as_str));
        if let Some(why) = crate::api_level::too_new(level, function) {
            return Err(why);
        }
        let data_dir = path
            .parent()
            .unwrap_or(Path::new("."))
            .join(crate::manifest::STORAGE_DIR)
            .join(&m.id);
        let attachment_path = AttachmentStore::path(&data_dir);
        let wearables_path = wearables_host::WearablesState::path(&data_dir);
        // API 63: this mod's earlier shared entries join the engine store.
        if let Ok(mut shared) = self.shared.lock() {
            shared.load(&m.id, &SharedStore::path(&data_dir));
        }
        let state = State {
            call_budget: budget::CallBudget::default(),
            player_world: Default::default(),
            name: m.name.clone(),
            id: m.id.clone(),
            snapshot,
            out: Default::default(),
            panel: None,
            ui: UiState::default(),
            container: ContainerData::new(container_bridge, &container_shift),
            incoming_filter: false,
            client_chat_allowed: m.capabilities.contains(&crate::Capability::ClientChat),
            client_chat_sends: client_chat_host::ChatRate::new(4.0),
            client_chat_commands: client_chat_host::ChatRate::new(1.0),
            client_hud_allowed: m.capabilities.contains(&crate::Capability::ClientHud),
            client_render_stages_allowed: m
                .capabilities
                .contains(&crate::Capability::ClientRenderStages),
            render_stages: Default::default(),
            screens_allowed: m.capabilities.contains(&crate::Capability::Screens),
            screen_calls: 0,
            hud: Default::default(),
            sound_bindings: None,
            tooltip_hook: false,
            http: http_host::HttpState::new(m.http_hosts.clone()),
            shapes: Vec::new(),
            world_lines: ModWorldLines::default(),
            corner: None,
            zoom: None,
            minimap: None,
            far_terrain: None,
            input: InputState::default(),
            browser: BrowserState::default(),
            browser_ext: BrowserExtState::default(),
            storage: StorageUsage::load(&data_dir, m.storage_limits())?,
            see_through: Default::default(),
            data_dir,
            storage_budget: STORAGE_WRITE_BUDGET,
            item_spawn_budget: (None, 0),
            break_budget: (None, 0),
            mod_command_budget: (None, 0),
            behaviour: Default::default(),
            uses: (false, false),
            use_budget: Default::default(),
            channel_budget: (None, 0),
            packet_names: Default::default(),
            packet_subscriptions: Default::default(),
            packet_schemas: Default::default(),
            messaging_callback: None,
            messaging_outgoing: None,
            messaging_outgoing_budget: (None, 0),
            channel_receive_budget: (None, 0),
            channel_callback: None,
            messaging_schema_version: 1,
            messaging_raw_subscriptions: Default::default(),
            messaging_ext_callback: None,
            messaging_action_callback: None,
            messaging_action_budget: Default::default(),
            active_action: None,
            atmosphere: atmosphere_host::AtmosphereState::new(m.namespaces.clone()),
            client_fx: client_fx_host::ClientFxState::new(m.namespaces.clone()),
            client_render_registry: {
                let mut namespaces = vec![m.id.clone()];
                namespaces.extend(m.namespaces.iter().cloned());
                crate::client_render_registry::ModRenderRegistry::new(namespaces)
            },
            client_extras: client_extras_host::ClientExtrasState::new(m.namespaces.clone()),
            wearables_allowed: m.capabilities.contains(&crate::Capability::Wearables),
            wearables: wearables_host::WearablesState::load(&wearables_path),
            wearables_path,
            wearables_budget: (None, 0),
            wearables_overrun: false,
            server,
            death_drops: false,
            lifecycle: (false, false, false, false),
            attachments: AttachmentStore::load(&attachment_path),
            shared_attachments: self.shared.clone(),
            shared_budget: (None, 0),
            shared_events: Vec::new(),
            shared_allowed: m
                .capabilities
                .contains(&crate::Capability::SharedAttachments),
            entity_ai: entity_ai_host::EntityAiState::new(
                server && m.capabilities.contains(&crate::Capability::EntityAi),
            ),
            server_state_allowed: m.capabilities.contains(&crate::Capability::ServerState),
            server_state_subscriptions: (false, false, false),
            server_state_budget: Default::default(),
            server_state_score_budget: (None, 0),
            server_state_scores: Vec::new(),
            server_use_allowed: server && m.capabilities.contains(&crate::Capability::ServerUse),
            world_events_enabled: (server
                && m.capabilities
                    .contains(&crate::Capability::ServerWorldEvents))
            .then_some(false),
            world_events_budget: (None, 0),
            mob_lifecycle_budgets: [(None, 0); server_mob_lifecycle::MOB_LIFECYCLE_KINDS],
            world_misc_enabled: (server
                && m.capabilities.contains(&crate::Capability::ServerWorldMisc))
            .then_some(false),
            world_misc_budget: (None, 0),
            world_misc_veto_budget: (None, 0),
            world_misc_families: Default::default(),
            extra_events_enabled: (server
                && m.capabilities
                    .contains(&crate::Capability::ServerExtraEvents))
            .then_some(false),
            extra_events_budget: [(None, 0); 4],
            register_extra: Default::default(),
            pick_item_enabled: (server
                && m.capabilities
                    .contains(&crate::Capability::ServerPickItem))
            .then_some(false),
            pick_item_budget: Default::default(),
            pick_components: None,
            player_extra_enabled: (server
                && m.capabilities
                    .contains(&crate::Capability::ServerPlayerExtra))
            .then_some(false),
            player_extra_observe_budget: Default::default(),
            player_extra_veto_budget: Default::default(),
            client_screen_input_noisy_budget: Default::default(),
            client_screen_input_veto_budget: Default::default(),
            living_extra_enabled: (server
                && m.capabilities
                    .contains(&crate::Capability::ServerLivingExtra))
            .then_some(false),
            living_extra_budget: Default::default(),
            world_extra_enabled: (server
                && m.capabilities
                    .contains(&crate::Capability::ServerWorldExtra))
            .then_some(false),
            world_extra_budget: Default::default(),
            entity_control: (server
                && m.capabilities
                    .contains(&crate::Capability::ServerEntityControl))
            .then(Default::default),
            bags_enabled: (server && m.capabilities.contains(&crate::Capability::ServerBags)),
            bag_budget: Default::default(),
            data_map_calls: Default::default(),
            data_sync_enabled: (server
                && m.capabilities
                    .contains(&crate::Capability::ServerDataSync))
            .then_some(false),
            data_sync_observe_budget: Default::default(),
            data_sync_modify_budget: Default::default(),
            server_use_subscriptions: (false, false, false),
            server_use_budget: Default::default(),
            living_allowed: server && m.capabilities.contains(&crate::Capability::Living),
            living_subscriptions: living_host::LivingConfig::default(),
            living_budget: Default::default(),
            entity_travel_attack_allowed: server
                && m.capabilities
                    .contains(&crate::Capability::ServerEntityTravelAttack),
            entity_travel_attack_subscriptions: Default::default(),
            entity_travel_attack_budget: Default::default(),
            entity_travel_attack_players: Default::default(),
            entity_travel_attack_registry: self.entity_travel_attack_registry.clone(),
            server_block_ticks_allowed: m
                .capabilities
                .contains(&crate::Capability::ServerBlockTicks),
            server_block_tick_watches: Vec::new(),
            server_block_tick_subscriptions: (false, false, false),
            server_block_tick_observations: Default::default(),
            server_block_tick_budget: Default::default(),
            server_block_tick_reschedules: Vec::new(),
            server_block_tick_reschedule_budget: Default::default(),
            machine_watches: Vec::new(),
            machine_cursor: 0,
            net_calls: self.net_calls.clone(),
            net_allowed: m.capabilities.contains(&crate::Capability::Net),
            in_request: false,
            request_budget: (None, 0),
            incoming_budget: (None, 0),
            net_names: Vec::new(),
            net_budget: (None, 0),
            worldgen: self.worldgen.clone(),
            worldgen_allowed: server && m.capabilities.contains(&crate::Capability::Worldgen),
            worldgen_budget: (None, 0),
            energy_budget: (None, 0),
            fluid_budget: (None, 0),
            fluid_ledger: self.fluid_ledger.clone(),
            lookup: self.lookup.clone(),
            displays: self.displays.clone(),
            registries: self.registries.clone(),
            registry_edits: self.registry_edits.clone(),
            registry_edit_allowed: server
                && m.capabilities.contains(&crate::Capability::RegistriesEdit),
            registry_edit_budget: (None, 0),
            registrations: self.registrations.clone(),
            registration_allowed: server
                && m.capabilities
                    .contains(&crate::Capability::ServerRegistrationEvents),
            registration_budget: (None, 0),
            advancement_budget: (None, 0),
            registry_budget: (None, 0),
            block_entity_budget: (None, 0),
            text_budget: (None, 0),
            block_entity_cursor: 0,
            block_entity_models: Default::default(),
            block_entity_animations: Default::default(),
            loot_edits: Default::default(),
            loot_orders: Default::default(),
            loot_generation: 0,
            loot_budget: (None, 0),
            attribute_budget: (None, 0),
            energy_ledger: self.energy_ledger.clone(),
            storage_move_budget: (None, 0),
            machines: machines::MachineState::new(
                self.machine_bridge.clone(),
                self.menu_leases.clone(),
            ),
            limits: store_limits(),
            world,
            inventories,
            canvas,
            client_world,
            entity_calls: Default::default(),
            changes_backlog: Default::default(),
        };
        let mut store = Store::new(engine, state);
        store.limiter(|s| &mut s.limits);
        // Traps on the way out of the host call that overran.
        store.call_hook(|store, hook| match hook {
            wasmtime::CallHook::ReturningFromHost => store.data().out.check(),
            _ => Ok(()),
        });
        budget
            .start(&mut store, FUEL_INIT)
            .map_err(|e| e.to_string())?;
        store.data_mut().canvas.work = canvas_host::Work {
            start: FUEL_INIT,
            soft: FUEL_INIT,
            ..canvas_host::Work::default()
        };
        let instance = linker
            .instantiate(&mut store, &component)
            .map_err(|e| reason(&e))?;
        let container = if m.capabilities.contains(&crate::Capability::Container) {
            ContainerCallbacks::new(&mut store, &instance)
        } else {
            ContainerCallbacks::default()
        };
        let chat = if !server && m.capabilities.contains(&crate::Capability::Chat) {
            chat_host::ChatCallbacks::new(&mut store, &instance)
        } else {
            chat_host::ChatCallbacks::default()
        };
        let client_chat = if !server && m.capabilities.contains(&crate::Capability::ClientChat) {
            client_chat_host::ClientChatCallbacks::new(&mut store, &instance)
        } else {
            client_chat_host::ClientChatCallbacks::default()
        };
        let hud = if !server && m.capabilities.contains(&crate::Capability::ClientHud) {
            hud_host::HudCallbacks::new(&mut store, &instance)
        } else {
            hud_host::HudCallbacks::default()
        };
        let client_world_events = if !server
            && m.capabilities
                .contains(&crate::Capability::ClientWorldEvents)
        {
            client_world_events_host::ClientWorldEventsHost::new(&mut store, &instance).ok()
        } else {
            None
        };
        let client_view = if !server
            && m.capabilities
                .contains(&crate::Capability::ClientViewEvents)
        {
            client_view::ClientViewEventsHost::new(&mut store, &instance).ok()
        } else {
            None
        };
        let client_screen_input = if !server
            && m.capabilities
                .contains(&crate::Capability::ClientScreenInput)
        {
            client_screen_input::ClientScreenInputHost::new(&mut store, &instance).ok()
        } else {
            None
        };
        // A new subscriber has seen no column: it gets the resident backlog.
        // The subscribers already running keep their record and are not replayed.
        if client_world_events.is_some() {
            self.chunk_feeds.subscribe(self.entries.len());
        }
        let render_events = if !server
            && m.capabilities
                .contains(&crate::Capability::ClientRenderEvents)
        {
            render_events_host::RenderEventsHost::new(&mut store, &instance).ok()
        } else {
            None
        };
        let player_state = if !server
            && m.capabilities
                .contains(&crate::Capability::ClientPlayerState)
        {
            player_state_host::PlayerStateHost::new(&mut store, &instance).ok()
        } else {
            None
        };
        let sound_engine = if !server
            && m.capabilities
                .contains(&crate::Capability::ClientSoundEngine)
        {
            sound_engine_host::SoundEngineHost::new(&mut store, &instance).ok()
        } else {
            None
        };
        let render_stages = if !server
            && m.capabilities
                .contains(&crate::Capability::ClientRenderStages)
        {
            render_stages_host::RenderStageCallbacks::new(&mut store, &instance)
        } else {
            render_stages_host::RenderStageCallbacks::default()
        };
        let render_pipeline = if !server
            && m.capabilities
                .contains(&crate::Capability::ClientRenderPipeline)
        {
            client_render_pipeline_host::RenderPipelineHost::new(&mut store, &instance).ok()
        } else {
            None
        };
        let http = if !server && m.capabilities.contains(&crate::Capability::Http) {
            http_host::HttpCallbacks::new(&mut store, &instance)
        } else {
            http_host::HttpCallbacks::default()
        };
        let tooltip = if !server {
            tooltip_host::TooltipCallbacks::new(&mut store, &instance)
        } else {
            tooltip_host::TooltipCallbacks::default()
        };
        let lifecycle = lifecycle_host::Callbacks::new(&mut store, &instance, m, server);
        let entity_ai = entity_ai_host::Callbacks::new(&mut store, &instance, m, server);
        let browser_events = browser_events_host::Callbacks::new(
            &mut store,
            &instance,
            !server && m.capabilities.contains(&crate::Capability::Ui),
        );
        let channel_callback = channel_host::callback(&mut store, &instance);
        store.data_mut().channel_callback = channel_callback;
        let messaging_callback = messaging_host::callback(&mut store, &instance);
        let messaging_outgoing = messaging_host::outgoing_callback(&mut store, &instance);
        let messaging_ext_callback = messaging_ext_host::raw_callback(&mut store, &instance);
        let messaging_action_callback = messaging_ext_host::action_callback(&mut store, &instance);
        store.data_mut().messaging_callback = messaging_callback;
        store.data_mut().messaging_outgoing = messaging_outgoing;
        store.data_mut().messaging_ext_callback = messaging_ext_callback;
        store.data_mut().messaging_action_callback = messaging_action_callback;
        let (mut hooks, ui) = if server {
            let mut exports =
                HorizonServerMod::new(&mut store, &instance).map_err(|e| reason(&e))?;
            exports.bind_server_state(
                &mut store,
                &instance,
                m.capabilities.contains(&crate::Capability::ServerState),
            );
            exports.bind_server_use(
                &mut store,
                &instance,
                m.capabilities.contains(&crate::Capability::ServerUse),
            );
            exports.bind_server_entity_travel_attack(
                &mut store,
                &instance,
                m.capabilities
                    .contains(&crate::Capability::ServerEntityTravelAttack),
            );
            if m.capabilities
                .contains(&crate::Capability::ServerPlayerItems)
            {
                exports.player_items =
                    server_player_items::ServerPlayerItemsHost::new(&mut store, &instance).ok();
            }
            if m.capabilities
                .contains(&crate::Capability::ServerMobLifecycle)
            {
                exports.mob_lifecycle =
                    server_mob_lifecycle::ServerMobLifecycleHost::new(&mut store, &instance).ok();
            }
            if m
                .capabilities
                .contains(&crate::Capability::ServerPlayerMisc)
            {
                exports.player_misc =
                    server_player_misc::ServerPlayerMiscHost::new(&mut store, &instance).ok();
            }
            if m.capabilities
                .contains(&crate::Capability::ServerLoaderParity)
            {
                exports.loader_parity =
                    loader_parity::ServerLoaderParityHost::new(&mut store, &instance).ok();
            }
            if m.capabilities
                .contains(&crate::Capability::ServerLoaderParityExtra)
            {
                exports.loader_extra =
                    loader_parity_extra::ServerLoaderParityExtraHost::new(&mut store, &instance)
                        .ok();
            }
            if m.capabilities
                .contains(&crate::Capability::ServerBlockActions)
            {
                exports.block_actions =
                    server_block_actions::ServerBlockActionsHost::new(&mut store, &instance).ok();
            }
            let r = exports
                .horizon_mods_server_events()
                .call_init(&mut store)
                .map_err(|e| reason(&e))??;
            (Hooks::Server(exports, r), UiCallbacks::default())
        } else {
            let exports = HorizonMod::new(&mut store, &instance).map_err(|e| reason(&e))?;
            // `ui-events` is a mod built since `ui`'s; older mods have no export
            // and stay callable through `events` alone.
            let ui = UiCallbacks::new(&mut store, &instance);
            let r = exports
                .horizon_mods_events()
                .call_init(&mut store)
                .map_err(|e| reason(&e))??;
            (Hooks::Client(exports, r), ui)
        };
        let free = |c: &str| {
            let free = !reserved(c) && !taken.iter().any(|t| t == c);
            if !free {
                log::warn!("Horizon: mod {} cannot take /{c}: already a command", m.id);
            }
            free
        };
        match &mut hooks {
            Hooks::Client(_, r) => r.commands.retain(|c| free(c)),
            Hooks::Server(_, r) => {
                r.commands.retain(|c| free(&c.name));
                for c in &mut r.commands {
                    if let Err(e) = check_arguments(&c.arguments) {
                        log::warn!(
                            "Horizon: mod {}'s /{}: {e}; it takes free text",
                            m.id,
                            c.name
                        );
                        c.arguments.clear();
                    }
                }
            }
        }
        self.generation += 1;
        store.data_mut().out.append_to(&mut self.out);
        Ok(Some(Running {
            store,
            ui,
            container,
            chat,
            client_chat,
            hud,
            render_stages,
            render_events,
            render_pipeline,
            player_state,
            sound_engine,
            client_world_events,
            client_view,
            client_screen_input,
            http,
            tooltip,
            lifecycle,
            entity_ai,
            browser_events,
            hooks,
            raycasts: functions
                .iter()
                .any(|f| f == "game.raycast" || f == "game.raycast-entity"),
            entity_raycasts: functions.iter().any(|f| f == "game.raycast-entity"),
            reads_recipes: functions.iter().any(|f| {
                f.starts_with("recipes.")
                    || matches!(
                        f.as_str(),
                        "world.recipes-for-item"
                            | "browser-ext.item-facts"
                            | "browser-ext.other-recipes"
                            | "browser-ext.recipe-count"
                            | "browser-ext.recipes-page"
                    )
            }),
            machine_stack_api: functions.iter().any(|f| {
                matches!(
                    f.as_str(),
                    "world.machine-stacks"
                        | "world.set-machine-stacks"
                        | "world.transfer-items"
                        | "world.transfer-items-batch"
                )
            }),
            calls_mods: functions.iter().any(|f| f == "net.call-mod"),
            fluids_api: functions.iter().any(|f| f.starts_with("fluids.")),
            energy_api: functions.iter().any(|f| f.starts_with("energy.")),
            canvas: functions.iter().any(|f| f.starts_with("canvas.")),
            reads_client_world: functions
                .iter()
                .any(|f| f.starts_with("client-world.") || f == "game.food-value"),
            reads_client_entities: functions.iter().any(|f| {
                matches!(
                    f.as_str(),
                    "client-world.entities-near" | "client-world.entity-kinds"
                )
            }),
            block_data_api: functions
                .iter()
                .any(|f| matches!(f.as_str(), "world.block-data" | "world.set-block-data")),
            machine_api: functions
                .iter()
                .any(|f| f == "world.destroy-block" || f.starts_with("fake-player.")),
            stack_data_api: functions.iter().any(|f| {
                f.starts_with("world.")
                    && !matches!(f.as_str(), "world.block-data" | "world.set-block-data")
                    && (f.ends_with("-data") || f.ends_with("-with-data"))
            }),
            storage_api: functions.iter().any(|f| {
                matches!(
                    f.as_str(),
                    "world.container-stacks"
                        | "world.player-stacks"
                        | "world.container-move"
                        | "world.container-to-player"
                        | "world.player-to-container"
                )
            }),
        }))
    }

    /// True when at least one mod runs: the game skips its mod work otherwise.
    pub fn is_running(&self) -> bool {
        self.entries.iter().any(|e| e.run.is_some())
    }
    /// True when a server mod runs: the server skips its mod work otherwise.
    pub fn runs_server(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.hooks.server().is_some()))
    }
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    /// Work units used by the last hook: instructions in Fuel mode, elapsed
    /// nanoseconds in Epoch mode, capped at the call budget. The historical
    /// name is retained for bench callers; this is outside the guest API.
    pub fn last_fuel_used(&self, index: usize) -> Option<u64> {
        self.entries.get(index).map(|e| e.last_fuel)
    }
    /// What mods read until the next snapshot.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = Arc::new(snapshot);
    }

    /// Calls `f` on every running mod whose hooks `wants`, with `fuel`.
    fn each(
        &mut self,
        fuel: u64,
        wants: impl Fn(&Hooks) -> bool,
        mut f: impl FnMut(&mut Running) -> wasmtime::Result<()>,
    ) {
        for i in 0..self.entries.len() {
            if self.entries[i]
                .run
                .as_ref()
                .is_some_and(|r| wants(&r.hooks))
            {
                self.call(i, fuel, &mut f);
            }
        }
    }
    /// [`Mods::each`] over the client mods.
    fn each_client(
        &mut self,
        fuel: u64,
        wants: impl Fn(&Registration) -> bool,
        mut f: impl FnMut(&ClientEvents, &mut Store<State>) -> wasmtime::Result<()>,
    ) {
        self.each(
            fuel,
            |h| h.client().is_some_and(&wants),
            |run| match &run.hooks {
                Hooks::Client(m, _) => f(m.horizon_mods_events(), &mut run.store),
                Hooks::Server(..) => Ok(()),
            },
        );
    }
    /// [`Mods::each`] over the server mods.
    fn each_server(
        &mut self,
        fuel: u64,
        wants: impl Fn(&ServerRegistration) -> bool,
        mut f: impl FnMut(&ServerEvents, &mut Store<State>) -> wasmtime::Result<()>,
    ) {
        self.each(
            fuel,
            |h| h.server().is_some_and(&wants),
            |run| match &run.hooks {
                Hooks::Server(m, _) => f(m.horizon_mods_server_events(), &mut run.store),
                Hooks::Client(..) => Ok(()),
            },
        );
    }

    /// One call into mod `i`; a trap or an overrun turns the mod off.
    fn call<R>(
        &mut self,
        i: usize,
        fuel: u64,
        f: impl FnOnce(&mut Running) -> wasmtime::Result<R>,
    ) -> Option<R> {
        let providers = self.entries[i].run.as_ref()?.calls_mods;
        let checkpoints = CallCheckpoints::capture(self);
        if providers {
            self.lend_providers(i);
        }
        let outcome: Result<R, String> = {
            let entry = &mut self.entries[i];
            let run = entry.run.as_mut()?;
            run.store.data_mut().snapshot = self.snapshot.clone();
            run.store.data_mut().storage_budget = STORAGE_WRITE_BUDGET;
            run.store.data_mut().container.reset_budget();
            run.store.data_mut().client_fx.overrun = false;
            run.store.data_mut().wearables_overrun = false;
            run.store.data_mut().screen_calls = 0;
            run.store.data_mut().active_action = None;
            // Epoch grants use wall time directly; Fuel grants use the measured
            // instruction rate. Other hooks share their hard work allowance.
            let budget = run.store.data().call_budget.mode;
            let canvas = &mut run.store.data_mut().canvas;
            let soft = if self.framing && budget == LimitMode::Epoch {
                u64::from(canvas.budget.granted) * 1000
            } else if self.framing {
                canvas.budget.allowance(fuel)
            } else {
                fuel
            };
            canvas.work = canvas_host::Work {
                start: fuel,
                soft,
                ..canvas_host::Work::default()
            };
            let started = Instant::now();
            let result = budget.start(&mut run.store, fuel).and_then(|()| {
                let value = f(run)?;
                if run.store.data().client_fx.overrun {
                    return Err(wasmtime::Error::msg("client-fx budget exceeded"));
                }
                if run.store.data().wearables_overrun {
                    return Err(wasmtime::Error::msg("wearables budget exceeded"));
                }
                Ok(value)
            });
            let took = started.elapsed();
            entry.last_fuel = if result.as_ref().err().is_some_and(|e| {
                matches!(
                    e.downcast_ref::<Trap>(),
                    Some(Trap::OutOfFuel | Trap::Interrupt)
                )
            }) {
                fuel
            } else {
                fuel.saturating_sub(budget.remaining(&run.store))
            };
            // An average over about the last 64 calls.
            entry.cost = (entry.cost * 63 + took) / 64;
            if self.framing && result.is_ok() && budget == LimitMode::Fuel {
                let used = fuel.saturating_sub(budget.remaining(&run.store));
                let canvas = &mut run.store.data_mut().canvas;
                let own = took.saturating_sub(canvas.work.host_time);
                canvas.budget.observe(used, own);
            }
            if let Some(window) = canvas_host::frame_times_window() {
                let data = run.store.data_mut();
                let (times, hooks) = if self.framing {
                    (&mut data.canvas.times, "frame")
                } else {
                    (&mut data.canvas.other_times, "other hook")
                };
                if let Some(line) = times.record(took, window) {
                    log::info!("Horizon: mod {}: {line} ({hooks})", data.id);
                }
            }
            let data = run.store.data_mut();

            match result {
                Ok(r) => {
                    data.out.append_to(&mut self.out);
                    if !data.shared_events.is_empty() {
                        self.shared_events.append(&mut data.shared_events);
                    }
                    data.ui.drain(i, &mut self.out);
                    Ok(r)
                }
                Err(e) => {
                    // A stopped mod's outputs are discarded with it: nothing it
                    // did in the failing call takes effect (net_host's rule).
                    data.out.clear();
                    data.shared_events.clear();
                    data.ui.cancel();
                    data.server_block_tick_reschedules.clear();
                    let reason = reason(&e);
                    log::warn!("Horizon: mod {} stopped: {reason}", data.id);
                    log::warn!(
                        "Horizon: mod {} stopped in the {} hook after {} work units",
                        data.id,
                        if self.framing { "frame" } else { "non-frame" },
                        entry.last_fuel,
                    );
                    Err(reason)
                }
            }
        };
        let result = match outcome {
            Ok(r) => Some(r),
            Err(reason) => {
                checkpoints.rollback(self);
                self.stop_entry(i, reason);
                None
            }
        };
        if providers {
            self.restore_providers();
        }
        result
    }

    /// Clears a mod owner's runtime edits and registered lookup providers.
    fn clear_mod_edits(&mut self, mod_id: &str) {
        // API 79/86: a stopped mod's runtime registry edits, worldgen
        // registrations and lookup providers go with it.
        self.clear_registry_edits(mod_id);
        self.clear_server_registrations(mod_id);
        self.clear_worldgen_edits(mod_id);
        self.clear_entity_travel_attack_edits(mod_id);
        self.clear_player_extra_edits(mod_id);
        self.clear_client_screen_input_edits(mod_id);
        self.clear_data_sync_edits(mod_id);
        self.clear_pick_item_edits(mod_id);
        if let Ok(mut lookup) = self.lookup.lock() {
            lookup.retain(|_, (owner, _)| owner != mod_id);
        }
    }

    /// The one clean-up path for stopping mod `i`: discard its in-flight
    /// outputs, save its own and shared attachments, return its worn items,
    /// clear its lookup entries and registry/worldgen edits, and mark it
    /// failed. Used by a trapping call and by a provider trapping in
    /// `net.call-mod`.
    fn stop_entry(&mut self, i: usize, reason: String) {
        let Some(entry) = self.entries.get(i) else {
            return;
        };
        let (fallback_id, fallback_name) = entry
            .manifest
            .as_ref()
            .map(|m| (m.id.clone(), m.name.clone()))
            .unwrap_or_else(|| ("?".into(), "?".into()));
        let mut mod_id = fallback_id;
        let mut name = fallback_name;
        let mut data_dir = None;
        let mut stacks = Vec::new();
        if let Some(run) = self.entries[i].run.as_mut() {
            let data = run.store.data_mut();
            data.out.clear();
            data.shared_events.clear();
            data.ui.cancel();
            data.server_block_tick_reschedules.clear();
            name = data.name.clone();
            mod_id = data.id.clone();
            data_dir = Some(data.data_dir.clone());
            stacks = wearables_host::clear_on_stop(data);
            // A stopped mod keeps its attachment writes.
            data.attachments
                .save(&AttachmentStore::path(&data.data_dir));
        }
        if let Some(dir) = &data_dir {
            let mut dirs = HashMap::new();
            dirs.insert(mod_id.clone(), dir.clone());
            if let Ok(shared) = self.shared.lock() {
                shared.save(&dirs);
            }
        }
        if let Some(entry) = self.entries.get_mut(i) {
            entry.status = Status::Failed(reason.clone());
            entry.run = None;
        }
        self.out.push(Output::Stopped {
            name,
            reason,
        });
        if !stacks.is_empty() {
            self.out.push(Output::WearablesCleared {
                mod_id: mod_id.clone(),
                stacks,
            });
        }
        self.generation += 1;
        self.clear_mod_edits(&mod_id);
    }

    /// A game tick.
    pub fn tick(&mut self, tick: u64) {
        self.tooltip_now = tick;
        self.deliver_http();
        self.each_client(FUEL_TICK, |h| h.tick, |m, s| m.call_tick(s, tick));
    }
    /// A rendered frame, `seconds` after the last.
    pub fn frame(&mut self, seconds: f32) {
        for entry in &mut self.entries {
            if let Some(run) = &mut entry.run {
                run.store.data_mut().entity_calls.reset();
            }
        }
        self.framing = true;
        self.each_client(FUEL_FRAME, |h| h.frame, |m, s| m.call_frame(s, seconds));
        self.framing = false;
    }
    /// A chat line the player received, as plain text.
    pub fn chat(&mut self, text: &str) {
        self.each_client(FUEL_EVENT, |h| h.chat, |m, s| m.call_chat(s, text));
    }
    /// Whether a running client mod owns `/name`.
    pub fn has_command(&self, name: &str) -> bool {
        self.command_owner(false, name).is_some()
    }
    fn command_owner(&self, server: bool, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| {
            e.run.as_ref().is_some_and(|r| {
                r.hooks.server().is_some() == server && r.hooks.commands().contains(&name)
            })
        })
    }
    /// Runs `line` (without its slash) if a client mod owns its command;
    /// false when none does.
    pub fn command(&mut self, line: &str) -> bool {
        let (name, args) = line.split_once(' ').unwrap_or((line, ""));
        let Some(i) = self.command_owner(false, name) else {
            return false;
        };
        let result = self.call(i, FUEL_EVENT, |run| match &run.hooks {
            Hooks::Client(m, _) => m
                .horizon_mods_events()
                .call_command(&mut run.store, name, args),
            Hooks::Server(..) => Ok(Ok(None)),
        });
        match result {
            Some(Ok(Some(text))) => self.out.push(Output::Feedback { text, error: false }),
            Some(Err(text)) => self.out.push(Output::Feedback { text, error: true }),
            Some(Ok(None)) | None => {}
        }
        true
    }
    /// The commands running client mods own, for suggestions.
    pub fn commands(&self) -> impl Iterator<Item = &str> {
        self.owned_commands(false)
    }
    fn owned_commands(&self, server: bool) -> impl Iterator<Item = &str> {
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref())
            .filter(move |r| r.hooks.server().is_some() == server)
            .flat_map(|r| r.hooks.commands())
    }

    /// A server tick. Score callbacks queued since the previous tick are
    /// delivered first, then the mod's tick hook runs.
    pub fn server_tick(&mut self, tick: u64) {
        self.flush_server_state_scores();
        self.each_server(FUEL_TICK, |h| h.tick, |m, s| m.call_tick(s, tick));
        self.run_entity_ai_goals();
    }
    /// `player` joined the server (they are in the snapshot's players).
    pub fn player_joined(&mut self, player: &ServerPlayer) {
        self.each_server(
            FUEL_EVENT,
            |h| h.joins,
            |m, s| m.call_player_joined(s, player),
        );
    }
    /// `player` left the server (they are no longer in the snapshot's players).
    pub fn player_left(&mut self, player: &ServerPlayer) {
        self.each_server(
            FUEL_EVENT,
            |h| h.joins,
            |m, s| m.call_player_left(s, player),
        );
    }
    /// A chat message `player` sent, as plain text.
    pub fn player_chat(&mut self, player: &ServerPlayer, text: &str) {
        self.each_server(FUEL_EVENT, |h| h.chat, |m, s| m.call_chat(s, player, text));
    }
    /// `player` broke `state` at `pos`.
    pub fn block_broken(&mut self, player: &ServerPlayer, pos: BlockPos, state: &str) {
        self.block_broken_except(player, pos, state, None);
    }
    /// A queued break reaches everyone except its originating mod.
    pub fn block_broken_except(
        &mut self,
        player: &ServerPlayer,
        pos: BlockPos,
        state: &str,
        exclude: Option<&str>,
    ) {
        for i in 0..self.entries.len() {
            if self.entries[i].run.as_ref().is_some_and(|r| {
                r.hooks.server().is_some_and(|h| h.blocks)
                    && exclude != Some(r.store.data().id.as_str())
            }) {
                self.call(i, FUEL_EVENT, |run| match &run.hooks {
                    Hooks::Server(m, _) => m.horizon_mods_server_events().call_block_broken(
                        &mut run.store,
                        player,
                        pos,
                        state,
                    ),
                    _ => Ok(()),
                });
            }
        }
    }
    /// `player` placed `state` at `pos`.
    pub fn block_placed(&mut self, player: &ServerPlayer, pos: BlockPos, state: &str) {
        self.each_server(
            FUEL_EVENT,
            |h| h.blocks,
            |m, s| m.call_block_placed(s, player, pos, state),
        );
    }
    /// The commands running server mods own and their arguments, for the
    /// server's command tree.
    pub fn server_commands(&self) -> impl Iterator<Item = &ServerCommand> {
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref()?.hooks.server())
            .flat_map(|r| r.commands.iter())
    }
    /// Runs `line` (without its slash), typed by `player`, if a server mod
    /// owns its command; its feedback is an [`Output::Reply`]. False when
    /// none does.
    pub fn server_command(&mut self, player: &ServerPlayer, line: &str) -> bool {
        let (name, args) = line.split_once(' ').unwrap_or((line, ""));
        let Some(i) = self.command_owner(true, name) else {
            return false;
        };
        let reply = |text, error| Output::Reply {
            player: player.id.clone(),
            text,
            error,
        };
        let arguments = self.entries[i]
            .run
            .as_ref()
            .and_then(|r| r.hooks.server())
            .and_then(|r| r.commands.iter().find(|c| c.name == name))
            .map(|c| c.arguments.as_slice())
            .unwrap_or_default();
        let values = match crate::commands::parse(arguments, args, player, &self.snapshot.players) {
            Ok(values) => values,
            Err(e) => {
                self.out.push(reply(e, true));
                return true;
            }
        };
        let result = self.call(i, FUEL_EVENT, |run| match &run.hooks {
            Hooks::Server(m, _) => m.horizon_mods_server_events().call_command(
                &mut run.store,
                player,
                name,
                args,
                &values,
            ),
            Hooks::Client(..) => Ok(Ok(None)),
        });
        match result {
            Some(Ok(Some(text))) => self.out.push(reply(text, false)),
            Some(Err(text)) => self.out.push(reply(text, true)),
            Some(Ok(None)) | None => {}
        }
        true
    }
    /// A typed server-mod command, discarding only its feedback/errors, including parse errors.
    /// Explicit world/player operations from the hook still run; earlier outputs are retained.
    pub fn server_command_quiet(&mut self, player: &ServerPlayer, line: &str) -> bool {
        let before = self.out.len();
        let owned = self.server_command(player, line);
        let added = self.out.split_off(before);
        self.out.extend(
            added
                .into_iter()
                .filter(|o| !matches!(o, Output::Reply { .. } | Output::Feedback { .. })),
        );
        owned
    }
    /// The running mods' HUD panels.
    pub fn panels(&self) -> impl Iterator<Item = &Panel> {
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref()?.store.data().panel.as_ref())
    }
    /// The running mods' corner panels (capability `render`), in load order.
    pub fn corner_panels(&self) -> impl Iterator<Item = &CornerPanel> {
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref()?.store.data().corner.as_ref())
    }
    /// Some running mod calls `game.raycast` or `game.raycast-entity`: the snapshot needs a
    /// [`Snapshot::view_hit`].
    pub fn wants_raycast(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.raycasts))
    }
    /// Some running mod reads the living entity under the crosshair.
    /// API 35: build the bounded client entity snapshot only for a consumer.
    pub fn wants_client_entities(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.reads_client_entities))
    }
    pub fn wants_entity_raycast(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.entity_raycasts))
    }
    /// The panel beside container screens (`browser.set-items`): the first
    /// running mod with items, recipes or `browser-ext.keep-empty`, its index,
    /// the panel's version and the items.
    pub fn browser_items(&self) -> Option<(usize, u64, &[BrowserStack])> {
        self.entries.iter().enumerate().find_map(|(i, e)| {
            let data = e.run.as_ref()?.store.data();
            let b = &data.browser;
            (!b.items.is_empty() || b.recipes.is_some() || data.browser_ext.keep_empty).then_some((
                i,
                b.version,
                b.items.as_slice(),
            ))
        })
    }
    /// Mod `owner`'s bookmarks and the version to convert once.
    pub fn browser_bookmarks(&self, owner: usize) -> Option<(u64, &[BrowserStack])> {
        let b = &self
            .entries
            .get(owner)?
            .run
            .as_ref()?
            .store
            .data()
            .browser_ext;
        Some((b.version, &b.bookmarks))
    }
    /// Mod `owner`'s extra main-panel tooltip lines, if any.
    pub fn browser_item_lines(&self, owner: usize) -> Option<&HashMap<u32, Vec<String>>> {
        let b = &self
            .entries
            .get(owner)?
            .run
            .as_ref()?
            .store
            .data()
            .browser_ext;
        (!b.item_lines.is_empty()).then_some(&b.item_lines)
    }
    /// Mod `owner`'s extra bookmark tooltip lines, if any.
    pub fn browser_bookmark_lines(&self, owner: usize) -> Option<&HashMap<u32, Vec<String>>> {
        let b = &self
            .entries
            .get(owner)?
            .run
            .as_ref()?
            .store
            .data()
            .browser_ext;
        (!b.bookmark_lines.is_empty()).then_some(&b.bookmark_lines)
    }
    /// The player did `event` on mod `owner`'s bookmark panel.
    pub fn browser_ext_event(&mut self, owner: usize, event: BrowserExtEvent) {
        if let Some(run) = self.entries.get_mut(owner).and_then(|e| e.run.as_mut()) {
            run.store.data_mut().browser_ext.push(event);
        }
    }
    /// What mod `owner`'s panel shows instead of its items
    /// (`browser.set-recipes`).
    pub fn browser_recipes(&self, owner: usize) -> Option<&RecipePage> {
        let b = &self.entries.get(owner)?.run.as_ref()?.store.data().browser;
        b.recipes.as_ref()
    }
    /// The player did `event` on mod `owner`'s panel.
    pub fn browser_event(&mut self, owner: usize, event: BrowserEvent) {
        if let Some(run) = self.entries.get_mut(owner).and_then(|e| e.run.as_mut()) {
            run.store.data_mut().browser.push(event);
        }
    }
    /// The key `key` went down with the pointer on `stack` in a container
    /// screen: each mod with a key on it hears its own name for it.
    pub fn browser_key(&mut self, key: &str, stack: &BrowserStack) {
        for run in self.entries.iter_mut().filter_map(|e| e.run.as_mut()) {
            let data = run.store.data_mut();
            let names: Vec<String> = data
                .input
                .keys
                .iter()
                .filter(|k| k.key == key)
                .map(|k| k.name.clone())
                .collect();
            for key in names {
                data.browser.push(BrowserEvent::Key(BrowserItemKey {
                    key,
                    stack: stack.clone(),
                }));
            }
        }
    }
    /// Some running mod reads capability `recipes`: the snapshot needs
    /// [`Snapshot::recipes`] and [`Snapshot::known_recipes`].
    pub fn wants_recipes(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.reads_recipes))
    }
    /// Some running mod has a `frame` hook: the game refreshes the snapshot
    /// every frame for it.
    pub fn wants_frames(&self) -> bool {
        self.entries.iter().any(|e| {
            e.run
                .as_ref()
                .is_some_and(|r| r.hooks.client().is_some_and(|h| h.frame))
        })
    }
    /// Some running mod claimed items (capability `input`).
    pub fn claims_any(&self) -> bool {
        self.inputs().any(|i| !i.claimed.is_empty())
    }
    /// Some running mod claimed the item `id`.
    pub fn claims(&self, id: &str) -> bool {
        self.inputs().any(|i| i.claimed.iter().any(|c| c == id))
    }
    /// Some running mod registered a key.
    pub fn has_keys(&self) -> bool {
        self.inputs().any(|i| !i.keys.is_empty())
    }
    /// The mods' keys: (mod name, key name, label, key), for Controls.
    pub fn mod_keys(&self) -> impl Iterator<Item = (&str, &ModKey)> {
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref())
            .flat_map(|r| {
                let d = r.store.data();
                d.input.keys.iter().map(move |k| (d.name.as_str(), k))
            })
    }
    /// Mod `i`'s keys, as it registered them (with the player's choices).
    pub fn keys_of(&self, i: usize) -> &[ModKey] {
        self.entries
            .get(i)
            .and_then(|e| e.run.as_ref())
            .map_or(&[], |r| r.store.data().input.keys.as_slice())
    }
    /// The keys the player chose (`ui`'s key widget), by mod id: each
    /// running mod's `name → key`. They replace the defaults registered
    /// so far and later ones. Keys that aren't keys are skipped.
    pub fn set_bindings<'a>(&mut self, chosen: impl Fn(&str) -> Vec<(&'a str, &'a str)>) {
        for e in &mut self.entries {
            let (Some(m), Some(run)) = (&e.manifest, e.run.as_mut()) else {
                continue;
            };
            let input = &mut run.store.data_mut().input;
            input.bindings = chosen(&m.id)
                .into_iter()
                .filter(|(_, key)| key_ok(key))
                .map(|(n, k)| (n.to_owned(), k.to_owned()))
                .collect();
            for (name, key) in input.bindings.clone() {
                input.rebind(&name, key);
            }
        }
    }
    /// The player binds mod `i`'s key `name` to `key` (`key.keyboard.x`,
    /// `key.mouse.4`, `key.keyboard.unknown` for none). False when the mod
    /// has no such key or `key` isn't one.
    pub fn rebind(&mut self, i: usize, name: &str, key: &str) -> bool {
        let Some(run) = self.entries.get_mut(i).and_then(|e| e.run.as_mut()) else {
            return false;
        };
        let input = &mut run.store.data_mut().input;
        if !key_ok(key) || !input.keys.iter().any(|k| k.name == name) {
            return false;
        }
        input.bindings.retain(|(n, _)| n != name);
        input.bindings.push((name.to_owned(), key.to_owned()));
        input.rebind(name, key.to_owned());
        true
    }
    /// Puts a key back on the key its mod registered it with; false for an
    /// unknown mod or key.
    pub fn reset_key(&mut self, i: usize, name: &str) -> bool {
        let Some(run) = self.entries.get_mut(i).and_then(|e| e.run.as_mut()) else {
            return false;
        };
        let input = &mut run.store.data_mut().input;
        let Some(default) = input
            .keys
            .iter()
            .find(|k| k.name == name)
            .map(|k| k.default_key.clone())
        else {
            return false;
        };
        input.bindings.retain(|(n, _)| n != name);
        input.rebind(name, default);
        true
    }
    /// The use button went down with `item`: `use-start` to each mod that
    /// claimed it.
    pub fn use_start(&mut self, item: &HeldItem) {
        let event = InputEvent::UseStart(ItemUse {
            item: item.clone(),
            ticks: 0,
        });
        self.push_input(|i| i.claimed.contains(&item.id), &event);
    }
    /// The claimed use ended after `ticks`.
    pub fn use_stop(&mut self, item: &HeldItem, ticks: u32) {
        let event = InputEvent::UseStop(ItemUse {
            item: item.clone(),
            ticks,
        });
        self.push_input(|i| i.claimed.contains(&item.id), &event);
    }
    /// The key `key` (`key.keyboard.r`) went down or up: each mod with a
    /// key on it hears its own name for it.
    pub fn key(&mut self, key: &str, down: bool) {
        for run in self.entries.iter_mut().filter_map(|e| e.run.as_mut()) {
            let input = &mut run.store.data_mut().input;
            let names: Vec<String> = input
                .keys
                .iter()
                .filter(|k| k.key == key)
                .map(|k| k.name.clone())
                .collect();
            for name in names {
                if down {
                    if !input.physical_down.contains(&name) {
                        input.physical_down.push(name.clone());
                    }
                } else {
                    input.physical_down.retain(|n| n != &name);
                    if input.touch_down.contains(&name) || input.controller_down.contains(&name) {
                        continue;
                    }
                }
                let held = input.down.iter().position(|n| *n == name);
                match (down, held) {
                    (true, None) => input.down.push(name.clone()),
                    (false, Some(i)) => {
                        input.down.swap_remove(i);
                    }
                    // Already let go when a screen opened.
                    (false, None) => continue,
                    (true, Some(_)) => {}
                }
                input.push(if down {
                    InputEvent::KeyDown(name)
                } else {
                    InputEvent::KeyUp(name)
                });
            }
        }
    }
    /// A screen opened, or the game stopped playing: every mod key held
    /// lets go (`key-up`), so a key needs a new press afterwards.
    pub fn release_keys(&mut self) {
        for run in self.entries.iter_mut().filter_map(|e| e.run.as_mut()) {
            let input = &mut run.store.data_mut().input;
            input.touch_down.clear();
            input.controller_down.clear();
            input.physical_down.clear();
            for name in std::mem::take(&mut input.down) {
                input.push(InputEvent::KeyUp(name));
            }
        }
    }
    /// Per-mod aim assistance, borrowed without allocating; removed with its runtime.
    pub fn aim_assists(&self) -> impl Iterator<Item = &AimAssist> {
        self.inputs().filter_map(|i| i.aim_assist.as_ref())
    }
    /// Some running mod holds the mouse wheel.
    pub fn wheel_claimed(&self) -> bool {
        self.inputs().any(|i| i.wheel)
    }
    /// Wheel steps while playing: `wheel` to the mods holding it; false
    /// when none does (the hotbar takes them).
    pub fn wheel(&mut self, steps: f32) -> bool {
        let event = InputEvent::Wheel(steps);
        let claimed = self.wheel_claimed();
        self.push_input(|i| i.wheel, &event);
        claimed
    }
    /// The strongest zoom a running mod asks for (capability `render`).
    pub fn zoom(&self) -> Option<ModZoom> {
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref()?.store.data().zoom)
            .max_by(|a, b| a.factor.total_cmp(&b.factor))
    }
    /// The minimap the first running mod shows (capability `render`).
    pub fn minimap(&self) -> Option<ModMinimap> {
        self.entries
            .iter()
            .find_map(|e| e.run.as_ref()?.store.data().minimap)
    }
    /// The far terrain the first running mod draws (capability `render`).
    pub fn far_terrain(&self) -> Option<ModFarTerrain> {
        self.entries
            .iter()
            .find_map(|e| e.run.as_ref()?.store.data().far_terrain)
    }
    fn inputs(&self) -> impl Iterator<Item = &InputState> {
        self.entries
            .iter()
            .filter_map(|e| Some(&e.run.as_ref()?.store.data().input))
    }
    fn push_input(&mut self, to: impl Fn(&InputState) -> bool, event: &InputEvent) {
        for run in self.entries.iter_mut().filter_map(|e| e.run.as_mut()) {
            let input = &mut run.store.data_mut().input;
            if to(input) {
                input.push(event.clone());
            }
        }
    }
    /// The running mods' HUD shapes (capability `render`), each mod's in
    /// its own order, mods in load order.
    pub fn hud_shapes(&self) -> impl Iterator<Item = &Shape> {
        self.entries
            .iter()
            .filter_map(|e| e.run.as_ref())
            .flat_map(|r| &r.store.data().shapes)
    }
    /// The screen mod `i` last pushed with `ui.open-screen`, while it is up.
    pub fn screen(&self, i: usize) -> Option<&UiScreen> {
        self.entries
            .get(i)?
            .run
            .as_ref()?
            .store
            .data()
            .ui
            .screen
            .as_ref()
    }
    /// The widgets `ui.set-settings` pushed: mod `i`'s page in
    /// Options > Mods. Empty while it has none.
    pub fn settings_widgets(&self, i: usize) -> &[UiWidget] {
        self.entries
            .get(i)
            .and_then(|e| e.run.as_ref())
            .map_or(&[], |r| &r.store.data().ui.settings)
    }
    /// A `list` widget's row was picked on a surface of mod `i`.
    pub fn ui_select(&mut self, i: usize, id: u32, row: u32) {
        self.ui_event(i, |ui| ui.select, (id, row));
    }
    /// The player left mod `i`'s screen (Esc or Done).
    pub fn ui_closed(&mut self, i: usize) {
        if let Some(run) = self.entries.get_mut(i).and_then(|e| e.run.as_mut()) {
            run.store.data_mut().canvas.set_screen(None);
        }
        self.ui_event(i, |ui| ui.closed, ());
    }
    /// The player opened mod `i`'s settings page.
    pub fn ui_settings_opened(&mut self, i: usize) {
        self.ui_event(i, |ui| ui.settings_opened, ());
    }
    /// A `ui-events` call on mod `i`; no export, no call (mods built
    /// before `ui` have none).
    fn ui_event<P>(
        &mut self,
        i: usize,
        get: impl FnOnce(&UiCallbacks) -> Option<TypedFunc<P, ()>>,
        args: P,
    ) where
        P: wasmtime::component::ComponentNamedList + wasmtime::component::Lower + 'static,
    {
        let Some(func) = self
            .entries
            .get(i)
            .and_then(|e| e.run.as_ref())
            .and_then(|r| get(&r.ui))
        else {
            return;
        };
        self.call(i, FUEL_EVENT, |run| func.call(&mut run.store, args));
    }
    /// Pointer action on the owner's open canvas screen; absent hooks are ignored.
    pub fn ui_pointer(&mut self, i: usize, kind: PointerKind, x: f32, y: f32, button: u32) {
        if self.canvas_screen(i).is_some() && x.is_finite() && y.is_finite() {
            self.ui_event(i, |ui| ui.pointer, (kind, x, y, button));
        }
    }
    /// Wheel steps at GUI coordinates on the owner's open canvas screen.
    pub fn ui_scroll(&mut self, i: usize, x: f32, y: f32, steps: f32) {
        if self.canvas_screen(i).is_some() && x.is_finite() && y.is_finite() && steps.is_finite() {
            self.ui_event(i, |ui| ui.scroll, (x, y, steps));
        }
    }
    /// A key on the owner's open canvas screen; Escape belongs to the game.
    pub fn ui_screen_key(&mut self, i: usize, key: &str, down: bool) {
        if self.canvas_screen(i).is_some() && key != "key.keyboard.escape" {
            self.ui_event(i, |ui| ui.screen_key, (key.to_owned(), down));
        }
    }
    /// What mods asked to show since the last call.
    pub fn drain(&mut self) -> Vec<Output> {
        for run in self.entries.iter_mut().filter_map(|e| e.run.as_mut()) {
            run.store.data_mut().out.bytes = 0;
        }
        std::mem::take(&mut self.out)
    }

    /// API 42: queue a message for delivery on the next server tick.
    pub fn receive_net(&mut self, message: NetMessage) {
        if self.net_inbox.len() < 4096 {
            self.net_inbox.push_back(message);
        }
    }
    /// API 42: deliver queued messages to the mods that registered the name.
    pub fn deliver_net(&mut self) {
        let inbox = std::mem::take(&mut self.net_inbox);
        for message in inbox {
            for i in 0..self.entries.len() {
                let (registered, callback) = match self.entries[i].run.as_ref() {
                    Some(r)
                        if r.store.data().id != message.from
                            && message
                                .to
                                .as_ref()
                                .is_none_or(|to| to == &r.store.data().id)
                            && r.store.data().net_names.contains(&message.name) =>
                    {
                        (
                            true,
                            match &r.hooks {
                                Hooks::Server(m, _) => m.net_message,
                                _ => None,
                            },
                        )
                    }
                    _ => (false, None),
                };
                if !registered {
                    continue;
                }
                if let Some(f) = callback {
                    let from = message.from.clone();
                    let name = message.name.clone();
                    let data = message.data.clone();
                    self.call(i, FUEL_EVENT, |r| {
                        f.call(&mut r.store, (from, name, data))?;
                        Ok(())
                    });
                }
            }
        }
    }
    /// API 41: write each mod's host-managed attachments beside its storage,
    /// and API 63 each mod's shared-attachment entries.
    pub fn save_attachments(&mut self) {
        let mut dirs = HashMap::new();
        for i in 0..self.entries.len() {
            let data = self.entries[i].run.as_ref().map(|r| {
                let s = r.store.data();
                (s.data_dir.clone(), s.attachments.values.len())
            });
            if let Some((dir, _)) = data {
                dirs.insert(
                    self.entries[i]
                        .run
                        .as_ref()
                        .unwrap()
                        .store
                        .data()
                        .id
                        .clone(),
                    dir.clone(),
                );
                self.entries[i]
                    .run
                    .as_ref()
                    .unwrap()
                    .store
                    .data()
                    .attachments
                    .save(&AttachmentStore::path(&dir));
            }
        }
        if let Ok(shared) = self.shared.lock() {
            shared.save(&dirs);
        }
        if let Ok(registry) = self.worldgen.lock()
            && registry.path.is_some()
            && let Err(e) = registry.persist()
        {
            log::warn!("Horizon: {e}");
        }
    }
    /// API 63: deliver queued shared-attachment changes to the mods watching
    /// their prefixes, in write order, each mod in load order. Own writes are
    /// not echoed back; at most 32 calls/mod/tick; a trap stops only its mod.
    pub fn deliver_shared_changes(&mut self) {
        let events = std::mem::take(&mut self.shared_events);
        for event in events {
            self.behaviour_decision(BehaviourFamily::SharedChanged, "", |r| {
                if let Hooks::Server(m, _) = &r.hooks
                    && let Some(f) = m.shared_changed
                    && r.store.data().id != event.writer
                    && shared_watch_hit(&r.store.data().behaviour.shared_watches, &event.key)
                {
                    f.call(
                        &mut r.store,
                        (
                            shared_target(&event.target),
                            event.key.clone(),
                            event.writer.clone(),
                        ),
                    )?;
                }
                Ok(false)
            });
        }
    }
    /// Restarts the mods whose file changed since they loaded (mod
    /// development: rebuild, and the game picks it up). True when any did.
    pub fn reload_changed(&mut self, reserved: impl Fn(&str) -> bool) -> bool {
        let mut any = false;
        for i in 0..self.entries.len() {
            let old_id = self.entries[i].manifest.as_ref().map(|m| m.id.clone());
            let entry = &self.entries[i];
            let now = modified(&entry.path);
            let was_on = !matches!(entry.status, Status::Off | Status::Elsewhere);
            if now == entry.modified || !was_on {
                continue;
            }
            any = true;
            self.generation += 1;
            self.entries[i].modified = now;
            // Write the mod's shared entries out while its run (and so its
            // data dir) is still known: a reload must not lose them.
            self.save_attachments();
            self.entries[i].run = None;
            if let Some(id) = &old_id {
                self.clear_mod_edits(id);
            }
            let path = self.entries[i].path.clone();
            let started = Package::read(&path).and_then(|p| {
                self.entries[i].manifest = Some(p.manifest.clone());
                self.start(&path, &p, &reserved)
            });
            let id = self.entries[i]
                .manifest
                .as_ref()
                .map_or_else(|| "?".to_string(), |m| m.id.clone());
            match started {
                Ok(run) => {
                    log::info!("Horizon: mod {id} reloaded");
                    let entry = &mut self.entries[i];
                    entry.run = run;
                    if let Some(run) = &mut entry.run {
                        run.store.data_mut().ui.drain(i, &mut self.out);
                    }
                    entry.status = Status::Running;
                }
                Err(e) => {
                    log::warn!("Horizon: mod {id} did not reload: {e}");
                    self.clear_mod_edits(&id);
                    self.entries[i].status = Status::Failed(e);
                }
            }
        }
        any
    }
}

fn linker(engine: &Engine) -> Result<Linker<State>, String> {
    let mut linker = Linker::new(engine);
    HorizonMod::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::menus::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    channel_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;

    messaging_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    messaging_ext_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    state_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    server_use::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    living_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    misc_bindings::horizon::mods::server_world_misc::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_entity_travel_attack_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    server_world_bindings::horizon::mods::server_world_events::add_to_linker::<State, HasSelf<State>>(
        &mut linker, |s| s,
    ).map_err(|e| e.to_string())?;
    server_extra_bindings::horizon::mods::server_extra_events::add_to_linker::<State, HasSelf<State>>(
        &mut linker, |s| s,
    ).map_err(|e| e.to_string())?;
    server_player_extra_bindings::horizon::mods::server_player_extra::add_to_linker::<State, HasSelf<State>>(
        &mut linker, |s| s,
    ).map_err(|e| e.to_string())?;
    living_extra_bindings::horizon::mods::server_living_extra::add_to_linker::<State, HasSelf<State>>(
        &mut linker, |s| s,
    ).map_err(|e| e.to_string())?;
    server_world_extra_bindings::horizon::mods::server_world_extra::add_to_linker::<
        State,
        HasSelf<State>,
    >(&mut linker, |s| s)
    .map_err(|e| e.to_string())?;
    server_data_sync_bindings::horizon::mods::server_data_sync::add_to_linker::<
        State,
        HasSelf<State>,
    >(&mut linker, |s| s)
    .map_err(|e| e.to_string())?;
    server_entity_control_bindings::horizon::mods::server_entity_control::add_to_linker::<
        State,
        HasSelf<State>,
    >(&mut linker, |s| s)
    .map_err(|e| e.to_string())?;
    server_bags_bindings::horizon::mods::server_bags::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_data_sync_bindings::horizon::mods::server_data_maps::add_to_linker::<
        State,
        HasSelf<State>,
    >(&mut linker, |s| s)
    .map_err(|e| e.to_string())?;
    block_ticks_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    container_upgrade_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;

    lifecycle_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    entity_ai_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    registry_edit_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    registration_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;

    server_bindings::horizon::mods::fake_player::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::loot_tables::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::entity_attributes::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::block_entities::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::advancements::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::registries_read::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::bossbars::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::scoreboard::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::teams::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    atmosphere_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;

    client_chat_host::client_chat::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    hud_host::client_hud::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    sound_engine_host::horizon::mods::client_sound_engine::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    render_stages_host::add_to_linker(&mut linker)?;

    audio_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;

    client_fx_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    client_render_registry_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    client_extras_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    client_register_extra::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    player_movement_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    wearables_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    screens_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;

    players::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::text::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    mod_world::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    entities::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::fluids::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::energy::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::lookup::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::attachments::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::shared_attachments::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::net::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::worldgen::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::worldgen_events::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    server_bindings::horizon::mods::block_watch_ext::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |s| s,
    )
    .map_err(|e| e.to_string())?;
    // Orders are imported by mods. Their variant grows over time, but
    // Wasmtime's typed bindings require an identical case list. Decode
    // by case name so components built against earlier subsets keep
    // their own discriminants and still reach the same validation.
    linker.allow_shadowing(true);
    linker
        .instance("horizon:mods/entities@0.1.0")
        .map_err(|e| e.to_string())?
        .func_new("give-orders", |mut store, _, params, results| {
            let result = decode_orders(params)
                .and_then(|orders| entities::Host::give_orders(store.data_mut(), orders));
            let [output] = results else {
                return Err(wasmtime::Error::msg("give-orders returns one result"));
            };
            *output = Val::Result(
                result
                    .map(|()| None)
                    .map_err(|error| Some(Box::new(Val::String(error)))),
            );
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    linker.allow_shadowing(false);
    http_host::add_to_linker(&mut linker).map_err(|e| e.to_string())?;
    // Container and render both refer to game.item-info, so their generated
    // linkers repeat the same game::Host implementation as the base world.
    linker.allow_shadowing(true);
    ContainerHost::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    UiHost::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    RenderHost::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    // `work-left` reads the store's call budget, which a plain host
    // function has no way to.
    linker.allow_shadowing(true);
    linker
        .instance("horizon:mods/canvas@0.1.0")
        .map_err(|e| e.to_string())?
        .func_wrap(
            "work-left",
            |store: wasmtime::StoreContextMut<'_, State>, (): ()| {
                let budget = store.data().call_budget.mode;
                Ok((budget.work_left(&store),))
            },
        )
        .map_err(|e| e.to_string())?;
    WorldReadHost::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    RecipesHost::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s)
        .map_err(|e| e.to_string())?;
    linker.allow_shadowing(false);
    Ok(linker)
}

/// A command's arguments are well formed: names given and distinct,
/// optional ones last, free text only last.
fn check_arguments(arguments: &[Argument]) -> Result<(), String> {
    for (i, a) in arguments.iter().enumerate() {
        if a.name.is_empty()
            || !a
                .name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(format!("argument name '{}' isn't [A-Za-z0-9_]+", a.name));
        }
        if arguments[..i].iter().any(|b| b.name == a.name) {
            return Err(format!("two arguments are named {}", a.name));
        }
        if i > 0 && arguments[i - 1].optional && !a.optional {
            return Err(format!("{} is required after an optional argument", a.name));
        }
        if a.kind == ArgumentKind::Text && i + 1 < arguments.len() {
            return Err(format!(
                "{} takes the rest of the line, so it must be last",
                a.name
            ));
        }
    }
    Ok(())
}

fn modified(path: &Path) -> Option<SystemTime> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.is_dir() {
        // A folder mod changes when its component does.
        return std::fs::metadata(path.join(crate::manifest::WASM))
            .ok()?
            .modified()
            .ok();
    }
    meta.modified().ok()
}

/// A trap or error, as the player reads it.
fn reason(e: &wasmtime::Error) -> String {
    match e.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel | Trap::Interrupt) => "it took too long (an endless loop?)".into(),
        Some(Trap::UnreachableCodeReached) => "it crashed (a panic)".into(),
        Some(trap) => format!("it crashed: {trap}"),
        None => format!("{e:#}"),
    }
}

fn clip(text: String) -> String {
    clip_to(text, LINE_CHARS)
}
fn clip_to(text: String, chars: usize) -> String {
    match text.char_indices().nth(chars) {
        Some((at, _)) => text[..at].to_string(),
        None => text,
    }
}

/// Widgets on a `ui` screen or settings page, and rows on one `list`.
const WIDGETS: usize = 64;
const LIST_ROWS: usize = 512;

fn clip_widgets(widgets: Vec<UiWidget>) -> Vec<UiWidget> {
    widgets
        .into_iter()
        .take(WIDGETS)
        .map(|w| match w {
            UiWidget::Text(mut t) => {
                t.text = clip(t.text);
                UiWidget::Text(t)
            }
            UiWidget::Button(mut b) => {
                b.label = clip(b.label);
                UiWidget::Button(b)
            }
            UiWidget::Item(mut i) => {
                i.item = clip(i.item);
                i.name = clip(i.name);
                UiWidget::Item(i)
            }
            UiWidget::List(mut l) => {
                l.rows = l.rows.into_iter().take(LIST_ROWS).map(clip).collect();
                l.selected = l.selected.filter(|&s| (s as usize) < l.rows.len());
                UiWidget::List(l)
            }
        })
        .collect()
}

impl mod_log::Host for State {
    fn write(&mut self, level: mod_log::Level, message: String) {
        mod_log_line(&self.id, level, &clip(message));
    }
}

/// A mod's `log.write` as a game log line, `[mod <id>] message`, client and
/// server mods alike. The game's log keeps info and above, so a debug line
/// is written at info, marked `(debug)`, rather than dropped. Each mod is
/// its own source for the log's flood gate (a minute's warnings per source),
/// so one noisy mod cannot hide another's warnings and errors.
fn mod_log_line(id: &str, level: mod_log::Level, message: &str) {
    let (level, mark) = match level {
        mod_log::Level::Debug => (log::Level::Info, "(debug) "),
        mod_log::Level::Info => (log::Level::Info, ""),
        mod_log::Level::Warn => (log::Level::Warn, ""),
        mod_log::Level::Error => (log::Level::Error, ""),
    };
    if level > log::max_level() {
        return;
    }
    let source = format!("mod {id}");
    log::logger().log(
        &log::Record::builder()
            .args(format_args!("[mod {id}] {mark}{message}"))
            .level(level)
            .target(module_path!())
            .file(Some(&source))
            .line(Some(0))
            .build(),
    );
}
impl game::Host for State {
    /// API 58: the host asks mods for extra tooltip lines only when this is on.
    fn set_tooltip_hook(&mut self, on: bool) {
        self.tooltip_hook = on;
    }
    fn food_stats(&mut self) -> Result<Option<FoodState>, String> {
        if self.server {
            return Err("food-stats is client-only".into());
        }
        Ok(self.snapshot.food_stats)
    }
    fn food_value(&mut self, item: String) -> Result<Option<FoodInfo>, String> {
        if self.server {
            return Err("food-value is client-only".into());
        }
        if !resource_id(&item) {
            return Err("invalid namespaced item id".into());
        }
        self.with_view(|v| v.food_value(&item))
            .unwrap_or(Ok(None))
            .map(|value| {
                value.map(|(nutrition, saturation, always_edible)| FoodInfo {
                    nutrition,
                    saturation,
                    always_edible,
                })
            })
    }

    fn get_player(&mut self) -> Option<Player> {
        self.snapshot.player.clone()
    }
    fn get_clock(&mut self) -> Option<Clock> {
        self.snapshot.clock
    }
    /// API 56: host UTC wall time, not the world's clock; 0 if the host clock is before 1970.
    fn wall_clock_ms(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|d| u64::try_from(d.as_millis()).ok())
            .unwrap_or(0)
    }
    fn raycast(&mut self, distance: f32) -> Option<Hit> {
        let (at, hit) = self.snapshot.view_hit.as_ref()?;
        // NaN compares false: no hit.
        (*at <= distance.min(RAYCAST_MAX) && !distance.is_nan()).then(|| hit.clone())
    }
    fn world_id(&mut self) -> Option<String> {
        self.snapshot.world_id.clone()
    }
    fn raycast_entity(&mut self, distance: f32) -> Option<EntityHit> {
        let (at, hit) = self.snapshot.view_entity.as_ref()?;
        (*at <= distance.min(RAYCAST_MAX)
            && !distance.is_nan()
            && self
                .snapshot
                .view_hit
                .as_ref()
                .is_none_or(|(block, _)| at < block))
        .then(|| hit.clone())
    }
    fn objectives(&mut self) -> Vec<ObjectiveInfo> {
        self.snapshot.objectives.clone()
    }
    fn scoreboard(&mut self) -> Option<ScoreboardView> {
        self.snapshot.scoreboard.clone()
    }
    fn tab_list(&mut self) -> Option<TabView> {
        self.snapshot.tab.clone()
    }
}
impl browser::Host for State {
    fn set_items(&mut self, items: Vec<BrowserStack>) {
        self.browser_ext.item_lines.clear();
        self.browser.items = items
            .into_iter()
            .take(BROWSER_ITEMS)
            .map(|s| BrowserStack {
                item: clip(s.item),
                components: clip_to(s.components, 4096),
                ..s
            })
            .collect();
        self.browser.version = BROWSER_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    fn set_recipes(
        &mut self,
        title: String,
        tabs: Vec<BrowserStack>,
        tab: u32,
        recipes: Vec<BrowserRecipe>,
    ) {
        let layout = self.browser_ext.recipe_layout.clone();
        self.browser.set_recipes(
            title,
            tabs,
            tab,
            recipes.into_iter().map(|mut r| {
                let geometry = layout
                    .as_ref()
                    .map(|layout| layout_geometry(layout, &mut r));
                (r, geometry)
            }),
        );
    }
    fn poll(&mut self) -> Vec<BrowserEvent> {
        self.browser.events.drain(..).collect()
    }
}
impl browser_ext::Host for State {
    fn set_layout(&mut self, layout: browser_ext::RecipeLayout) -> Result<(), String> {
        let cells = layout.width.saturating_mul(layout.height);
        if !(1..=6).contains(&layout.width)
            || !(1..=6).contains(&layout.height)
            || !(1..=9).contains(&layout.inputs.len())
            || layout.results.len() != 1
            || layout
                .inputs
                .iter()
                .chain(&layout.results)
                .any(|&p| p >= cells)
        {
            return Err(
                "layout needs a 1..6 grid, 1..9 input positions, and one in-grid result".into(),
            );
        }
        self.browser_ext.recipe_layout = Some(layout);
        Ok(())
    }
    fn recipe_count(&mut self) -> u32 {
        self.snapshot
            .recipes
            .as_ref()
            .map_or(0, |r| r.recipes.len().min(u32::MAX as usize) as u32)
    }
    fn recipes_page(&mut self, start: u32, count: u32) -> Vec<Recipe> {
        self.snapshot.recipes.as_ref().map_or_else(Vec::new, |r| {
            let start = (start as usize).min(r.recipes.len());
            let end = start
                .saturating_add((count.min(2048)) as usize)
                .min(r.recipes.len());
            r.recipes[start..end].to_vec()
        })
    }
    fn items_page(&mut self, start: u32, count: u32) -> Vec<RecipeItem> {
        self.snapshot.recipes.as_ref().map_or_else(Vec::new, |r| {
            let start = (start as usize).min(r.items.len());
            let end = start
                .saturating_add((count.min(2048)) as usize)
                .min(r.items.len());
            r.items[start..end].to_vec()
        })
    }
    fn item_facts(&mut self) -> Vec<ItemFacts> {
        self.snapshot
            .recipes
            .as_ref()
            .map_or_else(Vec::new, |r| r.facts.clone())
    }
    fn other_recipes(&mut self) -> Vec<OtherRecipe> {
        self.snapshot.recipes.as_ref().map_or_else(Vec::new, |r| {
            r.others
                .iter()
                .filter(|r| r.json.len() <= 16 * 1024)
                .take(4096)
                .cloned()
                .collect()
        })
    }

    fn set_recipes(
        &mut self,
        title: String,
        tabs: Vec<BrowserStack>,
        tab: u32,
        recipes: Vec<browser_ext::RecipeEntry>,
    ) {
        let layout = self.browser_ext.recipe_layout.clone();
        self.browser.set_recipes(
            title,
            tabs,
            tab,
            recipes.into_iter().map(|entry| {
                let c = match entry {
                    browser_ext::RecipeEntry::Custom(c) => c,
                    browser_ext::RecipeEntry::Standard(mut r) => {
                        let Some(layout) = &layout else {
                            return (r, None);
                        };
                        let geometry = layout_geometry(layout, &mut r);
                        return (r, Some(geometry));
                    }
                };
                let (width, height) = (c.width.clamp(1, 160), c.height.clamp(1, 120));
                let pos =
                    |x: i32, y: i32| (x.clamp(0, width as i32 - 1), y.clamp(0, height as i32 - 1));
                let slots: Vec<_> = c.slots.into_iter().take(RECIPE_SLOTS).collect();
                let custom = CustomGeometry {
                    width,
                    height,
                    slots: slots.iter().map(|s| pos(s.x, s.y)).collect(),
                    result: c.result.as_ref().map(|s| pos(s.x, s.y)),
                    texts: c
                        .texts
                        .into_iter()
                        .take(16)
                        .map(|t| {
                            let (x, y) = pos(t.x, t.y);
                            (x, y, clip(t.text), t.color & 0xFFFFFF)
                        })
                        .collect(),
                    sprites: c
                        .sprites
                        .into_iter()
                        .take(16)
                        .map(|s| {
                            let (x, y) = pos(s.x, s.y);
                            (x, y, clip(s.sprite))
                        })
                        .collect(),
                };
                (
                    BrowserRecipe {
                        layout: BrowserLayout::Single,
                        width: 1,
                        height: 1,
                        slots: slots.into_iter().map(|s| s.stacks).collect(),
                        results: c.result.map_or_else(Vec::new, |s| s.stacks),
                        note: String::new(),
                        action: c.action,
                    },
                    Some(custom),
                )
            }),
        );
    }

    fn set_item_lines(&mut self, bookmarks: bool, lines: Vec<browser_ext::ItemLines>) {
        let lines = lines
            .into_iter()
            .take(BROWSER_ITEMS)
            .map(|item| {
                let lines = item
                    .lines
                    .into_iter()
                    .take(8)
                    .map(|s| clip_to(s, 128))
                    .collect();
                (item.index, lines)
            })
            .collect();
        let version = BROWSER_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if bookmarks {
            self.browser_ext.bookmark_lines = lines;
            self.browser_ext.version = version;
        } else {
            self.browser_ext.item_lines = lines;
            self.browser.version = version;
        }
    }
    fn set_bookmarks(&mut self, items: Vec<BrowserStack>) {
        self.browser_ext.bookmark_lines.clear();
        self.browser_ext.bookmarks = items
            .into_iter()
            .take(1024)
            .map(|s| BrowserStack {
                item: clip(s.item),
                components: clip_to(s.components, 4096),
                ..s
            })
            .collect();
        self.browser_ext.version =
            BROWSER_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    fn keep_empty(&mut self, keep: bool) {
        self.browser_ext.keep_empty = keep;
    }
    fn poll(&mut self) -> Vec<BrowserExtEvent> {
        self.browser_ext.events.drain(..).collect()
    }
}
impl recipes::Host for State {
    fn items(&mut self) -> Vec<RecipeItem> {
        self.snapshot
            .recipes
            .as_ref()
            .map_or_else(Vec::new, |r| r.items.clone())
    }
    fn all(&mut self) -> Vec<Recipe> {
        self.snapshot
            .recipes
            .as_ref()
            .map_or_else(Vec::new, |r| r.recipes.clone())
    }
    fn known(&mut self) -> Vec<i32> {
        self.snapshot.known_recipes.to_vec()
    }
    fn place(&mut self, book_id: i32, all: bool) -> Result<(), String> {
        self.recipe_action()?;
        if !self.snapshot.placing {
            return Err("no screen that takes recipes is open".into());
        }
        if !self.snapshot.known_recipes.contains(&book_id) {
            return Err(format!(
                "recipe {book_id} is not in the player's recipe book"
            ));
        }
        self.out.push(Output::PlaceRecipe { book_id, all });
        Ok(())
    }
    fn give(&mut self, stack: RecipeStack) -> Result<(), String> {
        self.recipe_action()?;
        if !self.snapshot.creative {
            return Err("only in creative mode".into());
        }
        let item = self
            .snapshot
            .recipes
            .as_ref()
            .and_then(|r| r.items.get(stack.item as usize))
            .ok_or_else(|| format!("no item {}", stack.item))?
            .id
            .clone();
        self.out.push(Output::Give {
            item,
            count: stack.count.clamp(1, 99),
            components: clip_to(stack.components, 4096),
        });
        Ok(())
    }
}
impl State {
    /// `recipes.place` and `give` take at most [`RECIPE_ACTIONS`] a call.
    fn recipe_action(&self) -> Result<(), String> {
        let done = self
            .out
            .iter()
            .filter(|o| matches!(o, Output::PlaceRecipe { .. } | Output::Give { .. }))
            .count();
        if done < RECIPE_ACTIONS {
            Ok(())
        } else {
            Err(format!("at most {RECIPE_ACTIONS} places and gives a call"))
        }
    }
}
impl State {
    /// Queues a chat line unless the call already sent [`CHAT_PER_CALL`].
    fn say(&mut self, line: impl FnOnce(String) -> Output) -> bool {
        let shown = self
            .out
            .iter()
            .filter(|o| {
                matches!(
                    o,
                    Output::Chat { .. }
                        | Output::Tell { .. }
                        | Output::TellRich { .. }
                        | Output::Broadcast { .. }
                )
            })
            .count();
        if shown < CHAT_PER_CALL {
            let name = self.name.clone();
            self.out.push(line(name));
        }
        shown < CHAT_PER_CALL
    }
}
impl chat::Host for State {
    fn show(&mut self, text: String) {
        self.say(|name| Output::Chat {
            name,
            text: clip(text),
        });
    }
    fn open(&mut self, text: String) {
        self.ui.chat = Some(clip_to(text, 256));
    }
    fn set_incoming_filter(&mut self, on: bool) {
        self.incoming_filter = on;
    }
}
impl mod_world::Host for State {
    fn transfer_items_batch(
        &mut self,
        dimension: String,
        legs: Vec<mod_world::TransferSpec>,
    ) -> Result<u32, String> {
        self.item_transfer_batch(dimension, legs)
    }

    fn recipes_for_item(
        &mut self,
        item: String,
        start: u32,
        count: u32,
    ) -> Result<Vec<mod_world::MachineRecipe>, String> {
        if !self.server {
            return Err("server only".into());
        }
        let count = count.min(128);
        if count == 0 {
            return Ok(Vec::new());
        }
        let recipes = self
            .snapshot
            .recipes
            .as_ref()
            .ok_or("recipes unavailable")?;
        let ids = &recipes.items;
        let index = ids
            .iter()
            .position(|i| i.id == item)
            .ok_or_else(|| format!("unknown item {item}"))?;
        let id_of = |stack: &RecipeStack| {
            ids.get(stack.item as usize)
                .map_or_else(String::new, |i| i.id.clone())
        };
        let matching: Vec<_> = recipes
            .recipes
            .iter()
            .filter(|r| r.results.iter().any(|s| s.item as usize == index))
            .collect();
        let start = (start as usize).min(matching.len());
        let end = start.saturating_add(count as usize).min(matching.len());
        Ok(matching[start..end]
            .iter()
            .map(|r| mod_world::MachineRecipe {
                id: r.id.clone(),
                kind: match r.kind {
                    RecipeKind::CraftingShaped => "crafting-shaped",
                    RecipeKind::CraftingShapeless => "crafting-shapeless",
                    RecipeKind::Smelting => "smelting",
                    RecipeKind::Blasting => "blasting",
                    RecipeKind::Smoking => "smoking",
                    RecipeKind::Campfire => "campfire",
                    RecipeKind::Stonecutting => "stonecutting",
                    RecipeKind::Smithing => "smithing",
                    RecipeKind::Brewing => "brewing",
                }
                .into(),
                width: r.width,
                height: r.height,
                ingredients: r
                    .slots
                    .iter()
                    .map(|cell| cell.iter().map(id_of).collect())
                    .collect(),
                result: r.results.first().map_or_else(String::new, id_of),
                result_count: r.results.first().map_or(0, |s| s.count),
            })
            .collect())
    }
    fn machine_stacks(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
    ) -> Option<Vec<Option<MachineStack>>> {
        if !self.server {
            return None;
        }
        self.machine_position(&dimension, pos).ok()?;
        let view = self.world.lock().ok()?;
        view.as_ref()?.machine_stacks(&dimension, pos)
    }
    fn set_machine_stacks(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
        changes: Vec<mod_world::MachineSlotChange>,
    ) -> Result<(), String> {
        self.machine_position(&dimension, pos)?;
        if !channel_host::allowance(
            &mut self.machines.machine_write_budget,
            self.snapshot.tick,
            64,
        ) {
            return Err("at most 64 machine writes per mod per tick".into());
        }
        if changes.len() > 256 {
            return Err("at most 256 changed slots per call".into());
        }
        let mut seen = std::collections::HashSet::new();
        let mut total = 0usize;
        let mut convert = |s: mod_world::Stack| -> Result<MachineStack, String> {
            self.world
                .lock()
                .map_err(|_| "world unavailable")?
                .as_ref()
                .ok_or("world unavailable")?
                .check_item_stack(&s.item, s.count)?;
            let bytes = s.components.unwrap_or_default();
            if bytes.len() > 65536 {
                return Err("machine component patch exceeds 65536 bytes".into());
            }
            total += bytes.len() + s.item.len() + 8;
            Ok(MachineStack {
                item: s.item,
                count: s.count,
                components: (!bytes.is_empty()).then_some(bytes),
            })
        };
        let mut out = Vec::with_capacity(changes.len());
        for change in changes {
            if !seen.insert(change.slot) {
                return Err("duplicate machine slot".into());
            }
            let expect = match change.expect {
                Some(s) => Some(convert(s)?),
                None => None,
            };
            let write = match change.write {
                Some(s) => Some(convert(s)?),
                None => None,
            };
            out.push((change.slot, expect, write));
        }
        if total > 1 << 20 {
            return Err("machine component patches exceed 1 MiB per call".into());
        }
        self.out.push(Output::MachineStackWrite(MachineStackWrite {
            mod_id: self.id.clone(),
            dimension,
            pos,
            changes: out,
        }));
        Ok(())
    }
    fn transfer_items(
        &mut self,
        dimension: String,
        from: BlockChangePos,
        from_face: i32,
        to: BlockChangePos,
        to_face: i32,
        item: Option<String>,
        amount: u32,
    ) -> Result<u32, String> {
        self.item_transfer(dimension, from, from_face, to, to_face, item, amount)
    }
    fn block_data(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
    ) -> Result<Option<String>, String> {
        Ok(self.block_image(&dimension, pos)?.value)
    }
    fn set_block_data(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
        data: Option<String>,
    ) -> Result<(), String> {
        machines::validate_block_data(data.as_deref())?;
        let before = self.block_image(&dimension, pos)?;
        if !channel_host::allowance(&mut self.storage_move_budget, self.snapshot.tick, 64) {
            return Err("at most 64 storage moves/data writes per mod per tick".into());
        }
        self.out.push(Output::BlockDataWrite(BlockDataWrite {
            mod_id: self.id.clone(),
            dimension,
            pos,
            before,
            value: data,
        }));
        Ok(())
    }
    fn destroy_block(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
        tool: Option<String>,
        collect: bool,
    ) -> Result<Vec<MachineStack>, String> {
        self.machine_destroy(dimension, pos, tool, collect)
    }
    fn set_break_progress(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
        stage: i32,
    ) -> Result<(), String> {
        if !(-1..=9).contains(&stage) {
            return Err("stage must be -1 or 0..=9".into());
        }
        self.machine_position(&dimension, pos)?;
        if !channel_host::allowance(&mut self.machines.progress_budget, self.snapshot.tick, 64) {
            return Err("at most 64 break progress requests per mod per tick".into());
        }
        self.out.push(Output::BreakProgress {
            mod_id: self.id.clone(),
            dimension,
            pos: (pos.x, pos.y, pos.z),
            stage,
        });
        Ok(())
    }

    fn player_stack_data(
        &mut self,
        player: String,
        inv_slot: u32,
    ) -> Result<Option<String>, String> {
        self.read_data(self.storage_player(&player)?, inv_slot)
    }
    fn container_stack_data(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
        slot: u32,
    ) -> Result<Option<String>, String> {
        self.read_data(storage_api::location(dimension, pos), slot)
    }
    fn player_held_data(&mut self, player: String) -> Result<Option<String>, String> {
        let (location, slot) = self.data_slot(&player)?;
        self.read_data(location, slot)
    }
    fn set_player_stack_data(
        &mut self,
        player: String,
        inv_slot: u32,
        data: Option<String>,
    ) -> Result<(), String> {
        self.write_data(self.storage_player(&player)?, inv_slot, false, data)
    }
    fn set_container_stack_data(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
        slot: u32,
        data: Option<String>,
    ) -> Result<(), String> {
        self.write_data(storage_api::location(dimension, pos), slot, false, data)
    }
    fn set_player_held_data(&mut self, player: String, data: Option<String>) -> Result<(), String> {
        let (location, slot) = self.data_slot(&player)?;
        self.write_data(location, slot, true, data)
    }
    fn player_stacks_with_data(
        &mut self,
        player: String,
    ) -> Result<Vec<Option<mod_world::StackInfoWithData>>, String> {
        self.stacks_with_data(self.storage_player(&player)?)
    }
    fn container_stacks_with_data(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
    ) -> Result<Vec<Option<mod_world::StackInfoWithData>>, String> {
        self.stacks_with_data(storage_api::location(dimension, pos))
    }
    fn give_item_with_data(
        &mut self,
        player: String,
        item: String,
        count: u32,
        data: Option<String>,
    ) -> Result<(), String> {
        storage_api::validate_data(data.as_deref())?;
        self.data_budget()?;
        if item == "minecraft:air" {
            return Err("empty/air stacks cannot carry components".into());
        }
        let StorageLocation::Player(player) = self.storage_player(&player)? else {
            unreachable!()
        };
        self.world
            .lock()
            .map_err(|_| "world unavailable")?
            .as_ref()
            .ok_or("world unavailable")?
            .check_give_stack(&item, count)?;
        self.out.push(Output::GiveItemWithData {
            player,
            item,
            count,
            mod_id: self.id.clone(),
            data,
        });
        Ok(())
    }
    fn give_item_with_components(
        &mut self,
        player: String,
        stack: MachineStack,
    ) -> Result<(), String> {
        self.data_budget()?;
        if stack.item == "minecraft:air" || stack.count == 0 {
            return Err("empty/air stacks cannot be given".into());
        }
        if stack.components.as_ref().is_some_and(|b| b.len() > 65536) {
            return Err("item component patch exceeds 65536 bytes".into());
        }
        let StorageLocation::Player(player) = self.storage_player(&player)? else {
            unreachable!()
        };
        {
            let view = self.world.lock().map_err(|_| "world unavailable")?;
            let view = view.as_ref().ok_or("world unavailable")?;
            // It carries its own components: a prototype's id is no item here.
            view.check_item_stack(&stack.item, 1)?;
            view.check_give_stack(&stack.item, stack.count)?;
        }
        self.out
            .push(Output::GiveItemWithComponents { player, stack });
        Ok(())
    }

    fn spawn_item_with_data(
        &mut self,
        dimension: String,
        at: WorldPoint,
        item: String,
        count: u32,
        data: Option<String>,
    ) -> Result<(), String> {
        storage_api::validate_data(data.as_deref())?;
        if item == "minecraft:air" {
            return Err("empty/air stacks cannot carry components".into());
        }
        self.data_budget()?;
        self.spawn_item(dimension.clone(), at, item.clone(), count)?;
        // spawn_item validates and appends exactly one output, sharing its budget.
        self.out.pop();
        self.out.push(Output::SpawnItemWithData {
            dimension,
            at: EntityPoint {
                x: at.x,
                y: at.y,
                z: at.z,
            },
            item,
            count,
            mod_id: self.id.clone(),
            data,
        });
        Ok(())
    }
    fn schedule_tick(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
        delay_ticks: u32,
    ) -> Result<(), String> {
        self.schedule_behaviour_tick(dimension, pos, delay_ticks)
    }
    fn player_stacks(&mut self, player: String) -> Option<Vec<Option<StackInfo>>> {
        self.storage_player_stacks(player)
    }
    fn container_stacks(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
    ) -> Option<Vec<Option<StackInfo>>> {
        self.storage_stacks(dimension, pos)
    }
    fn container_move(
        &mut self,
        dimension: String,
        from: BlockChangePos,
        from_slot: u32,
        to: BlockChangePos,
        to_slot: Option<u32>,
        count: u32,
    ) -> Result<u32, String> {
        self.storage_container_move(dimension, from, from_slot, to, to_slot, count)
    }
    fn container_to_player(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
        slot: u32,
        count: u32,
        player: String,
    ) -> Result<u32, String> {
        self.storage_to_player(dimension, pos, slot, count, player)
    }
    fn player_to_container(
        &mut self,
        player: String,
        inv_slot: u32,
        dimension: String,
        pos: BlockChangePos,
        count: u32,
    ) -> Result<u32, String> {
        self.storage_from_player(player, inv_slot, dimension, pos, count)
    }

    fn world_seed(&mut self) -> u64 {
        self.snapshot.world_seed
    }
    fn spawn_point(&mut self) -> (String, WorldPoint, f32) {
        self.snapshot.world_spawn.clone().unwrap_or_else(|| {
            (
                "minecraft:overworld".into(),
                WorldPoint {
                    x: 0.0,
                    y: 64.0,
                    z: 0.0,
                },
                0.0,
            )
        })
    }
    fn break_blocks_as(
        &mut self,
        player: String,
        blocks: Vec<BlockChangePos>,
        options: BreakOptions,
    ) -> Result<(), String> {
        let p = self
            .snapshot
            .players
            .iter()
            .find(|p| p.id == player)
            .ok_or_else(|| format!("no online player {player}"))?;
        if blocks.len() > 2048 {
            return Err("at most 2048 blocks per call".into());
        }
        if !options.exhaustion.is_finite()
            || !(0.0..=1.0).contains(&options.exhaustion)
            || options
                .drops_at
                .as_ref()
                .is_some_and(|p| ![p.x, p.y, p.z].iter().all(|v| v.is_finite()))
        {
            return Err("invalid break options".into());
        }
        let tick = Some(self.snapshot.tick);
        let used = if self.break_budget.0 == tick {
            self.break_budget.1
        } else {
            0
        };
        if used + blocks.len() > 4096 {
            return Err("at most 4096 blocks per mod per tick".into());
        }
        self.break_budget = (tick, used + blocks.len());
        if !blocks.is_empty() {
            self.out.push(Output::BreakBlocksAs {
                mod_id: self.id.clone(),
                player,
                dimension: p.dimension.clone(),
                blocks,
                options,
            });
        }
        Ok(())
    }
    fn spawn_item(
        &mut self,
        dimension: String,
        at: WorldPoint,
        item: String,
        count: u32,
    ) -> Result<(), String> {
        let at = EntityPoint {
            x: at.x,
            y: at.y,
            z: at.z,
        };
        if !finite(&at) {
            return Err("spawn-item needs a finite point".into());
        }
        let view = self.world.lock().map_err(|_| "world unavailable")?;
        let view = view.as_ref().ok_or("world unavailable")?;
        if !view.has_dimension(&dimension) {
            return Err(format!("no dimension {dimension}"));
        }
        view.check_new_stack(&item, count)?;
        let tick = self.snapshot.clock.as_ref().map(|c| c.game_time);
        if self.item_spawn_budget.0 != tick {
            self.item_spawn_budget = (tick, 0);
        }
        if self.item_spawn_budget.1 >= 16 {
            return Err("at most 16 item spawns per tick per mod".into());
        }
        self.item_spawn_budget.1 += 1;
        self.out.push(Output::SpawnItem {
            dimension,
            at,
            item,
            count,
        });
        Ok(())
    }
    fn spawn_particles(
        &mut self,
        dimension: String,
        particles: ParticleBurst,
    ) -> Result<(), String> {
        {
            let view = self.world.lock().map_err(|_| "world unavailable")?;
            let view = view.as_ref().ok_or("world unavailable")?;
            if !view.has_dimension(&dimension) {
                return Err(format!("no dimension {dimension}"));
            }
            player_world::check_particles(&particles, &self.snapshot.entity_resources, |s| {
                view.check_state(s)
            })?;
        }
        let tick = self.snapshot.tick;
        if !player_world::spend(
            &mut self.player_world.particle_calls,
            tick,
            1,
            player_world::PARTICLE_CALLS,
        ) {
            return Err("at most 64 particle calls per mod per tick".into());
        }
        if !player_world::spend(
            &mut self.player_world.particles,
            tick,
            (particles.count as usize).max(1),
            player_world::PARTICLES,
        ) {
            return Err("at most 4096 particles per mod per tick".into());
        }
        self.out.push(Output::SpawnParticles {
            dimension,
            particles,
        });
        Ok(())
    }
    fn explode(
        &mut self,
        dimension: String,
        center: WorldPoint,
        radius: f32,
        fire: bool,
        blast: BlastKind,
    ) -> Result<(), String> {
        {
            let view = self.world.lock().map_err(|_| "world unavailable")?;
            if !view
                .as_ref()
                .ok_or("world unavailable")?
                .has_dimension(&dimension)
            {
                return Err(format!("no dimension {dimension}"));
            }
        }
        player_world::check_blast(&center, radius)?;
        if !player_world::spend(
            &mut self.player_world.blasts,
            self.snapshot.tick,
            1,
            player_world::BLASTS,
        ) {
            return Err("at most 4 explosions per mod per tick".into());
        }
        self.out.push(Output::Explode {
            dimension,
            center,
            radius,
            fire,
            blast,
        });
        Ok(())
    }
    fn make_block_fall(
        &mut self,
        dimension: String,
        pos: BlockChangePos,
        expected_state: String,
        velocity: WorldPoint,
        hurts: bool,
    ) -> Result<(), String> {
        {
            let view = self.world.lock().map_err(|_| "world unavailable")?;
            let view = view.as_ref().ok_or("world unavailable")?;
            if !view.has_dimension(&dimension) {
                return Err(format!("no dimension {dimension}"));
            }
            player_world::check_fall(&expected_state, &velocity)?;
            let now = view
                .block(&dimension, pos.x, pos.y, pos.z)
                .ok_or("not loaded")?;
            if now != expected_state {
                return Err("block changed".into());
            }
            if view.block_has_tag(&expected_state, "minecraft:wither_immune") {
                return Err("unbreakable block".into());
            }
        }
        if !player_world::spend(
            &mut self.player_world.falls,
            self.snapshot.tick,
            1,
            player_world::FALLS,
        ) {
            return Err("at most 16 falling blocks per mod per tick".into());
        }
        self.out.push(Output::MakeBlockFall {
            dimension,
            pos,
            expected: expected_state,
            velocity,
            hurts,
        });
        Ok(())
    }
    fn fluid_flow(&mut self, dimension: String, pos: BlockChangePos) -> Option<WorldPoint> {
        let view = self.world.lock().ok()?;
        view.as_ref()?
            .fluid_flow(&dimension, pos)
            .map(|[x, y, z]| WorldPoint { x, y, z })
    }
    fn block_has_tag(&mut self, block: String, tag: String) -> bool {
        self.world
            .lock()
            .ok()
            .and_then(|v| v.as_ref().map(|v| v.block_has_tag(&block, &tag)))
            .unwrap_or(false)
    }
    fn play_sound(
        &mut self,
        dimension: String,
        at: WorldPoint,
        name: String,
        volume: f32,
        pitch: f32,
    ) -> Result<(), String> {
        let at = EntityPoint {
            x: at.x,
            y: at.y,
            z: at.z,
        };
        if !finite(&at) {
            return Err("sound needs a finite point".into());
        }
        let sound = EntitySound {
            name,
            volume,
            pitch,
        };
        let order = EntityOrder::Sound(sound.clone());
        check_order(&order)?;
        check_order_names(&order, &self.snapshot)?;
        let view = self.world.lock().map_err(|_| "world unavailable")?;
        if !view
            .as_ref()
            .ok_or("world unavailable")?
            .has_dimension(&dimension)
        {
            return Err(format!("no dimension {dimension}"));
        }
        self.out.push(Output::PlaySound {
            dimension,
            at,
            sound,
        });
        Ok(())
    }
    fn container(
        &mut self,
        dimension: String,
        x: i32,
        y: i32,
        z: i32,
    ) -> Option<Vec<Option<ContainerItemStack>>> {
        let view = self.world.lock().ok()?;
        view.as_ref()?.container(&dimension, x, y, z)
    }
    fn set_container(
        &mut self,
        dimension: String,
        x: i32,
        y: i32,
        z: i32,
        slots: Vec<Option<ContainerItemStack>>,
    ) -> Result<(), String> {
        if slots.len() > CONTAINER_SLOTS {
            return Err(format!("at most {CONTAINER_SLOTS} container slots"));
        }
        let view = self.world.lock().map_err(|_| "world unavailable")?;
        let view = view.as_ref().ok_or("world unavailable")?;
        if !view.has_dimension(&dimension) {
            return Err(format!("no dimension {dimension}"));
        }
        if let Some(current) = view.container(&dimension, x, y, z)
            && current.len() != slots.len()
        {
            return Err(format!(
                "container has {} slots, got {}",
                current.len(),
                slots.len()
            ));
        }
        for stack in slots.iter().flatten() {
            view.check_new_stack(&stack.item, stack.count)?;
        }
        self.out.push(Output::SetContainer {
            dimension,
            pos: (x, y, z),
            slots,
        });
        Ok(())
    }
    fn place_structure(
        &mut self,
        dimension: String,
        id: String,
        x: i32,
        y: i32,
        z: i32,
        rotation: u32,
        mirror: bool,
    ) -> Result<(), String> {
        if rotation > 3 {
            return Err("rotation is 0 to 3 quarter turns".into());
        }
        if !resource_id(&id) {
            return Err(format!("{id:?} is not a structure template id"));
        }
        let view = self.world.lock().map_err(|_| "world unavailable")?;
        let view = view.as_ref().ok_or("world unavailable")?;
        if !view.has_dimension(&dimension) {
            return Err(format!("no dimension {dimension}"));
        }
        view.check_structure(&id)?;
        self.out.push(Output::PlaceStructure {
            dimension,
            id,
            pos: (x, y, z),
            rotation,
            mirror,
        });
        Ok(())
    }
    fn set_spawner(
        &mut self,
        dimension: String,
        x: i32,
        y: i32,
        z: i32,
        entity: String,
    ) -> Result<(), String> {
        if !resource_id(&entity) {
            return Err(format!("{entity:?} is not an entity type id"));
        }
        if let Some(view) = self.world.lock().ok().as_ref().and_then(|v| v.as_ref())
            && !view.has_dimension(&dimension)
        {
            return Err(format!("no dimension {dimension}"));
        }
        self.out.push(Output::SetSpawner {
            dimension,
            pos: (x, y, z),
            entity,
        });
        Ok(())
    }
    fn time(&mut self, dimension: String) -> WorldTime {
        self.snapshot
            .world_times
            .get(&dimension)
            .cloned()
            .unwrap_or(WorldTime {
                day_time: 0,
                game_time: 0,
                is_day: false,
                raining: false,
                thundering: false,
            })
    }
    fn can_see_sky(&mut self, dimension: String, x: i32, y: i32, z: i32) -> bool {
        self.world
            .lock()
            .ok()
            .and_then(|v| v.as_ref().map(|v| v.can_see_sky(&dimension, x, y, z)))
            .unwrap_or(false)
    }
    fn game_rule(&mut self, name: String) -> Option<String> {
        let name = name.strip_prefix("minecraft:").unwrap_or(&name);
        let name = if name == "mobGriefing" {
            "mob_griefing"
        } else {
            name
        };
        self.snapshot.game_rules.get(name).cloned()
    }
    fn difficulty(&mut self) -> String {
        self.snapshot.difficulty.clone()
    }
    fn get_block(&mut self, dimension: String, x: i32, y: i32, z: i32) -> Option<String> {
        let view = self.world.lock().ok()?;
        view.as_ref()?.block(&dimension, x, y, z)
    }
    fn heightmap(&mut self, dimension: String, x: i32, z: i32) -> Option<Vec<i32>> {
        let view = self.world.lock().ok()?;
        view.as_ref()?.heightmap(&dimension, x, z)
    }
    fn top_block(&mut self, dimension: String, x: i32, z: i32, below_y: i32) -> Option<i32> {
        let view = self.world.lock().ok()?;
        view.as_ref()?.top_block(&dimension, x, z, below_y)
    }
    fn generated_chunks(&mut self) -> Vec<ChunkPos> {
        (self.snapshot.generated_chunks.iter())
            .take(GENERATED_CHUNKS)
            .cloned()
            .collect()
    }
    fn set_loot_table(
        &mut self,
        dimension: String,
        x: i32,
        y: i32,
        z: i32,
        table: String,
    ) -> Result<(), String> {
        let valid = table.split_once(':').is_some_and(|(ns, path)| {
            !ns.is_empty()
                && !path.is_empty()
                && table
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-./:".contains(c))
        });
        if !valid {
            return Err(format!("{table:?} is not a loot table id"));
        }
        if let Some(view) = self.world.lock().ok().as_ref().and_then(|v| v.as_ref())
            && !view.has_dimension(&dimension)
        {
            return Err(format!("no dimension {dimension}"));
        }
        self.out.push(Output::SetLootTable {
            dimension,
            pos: (x, y, z),
            table,
        });
        Ok(())
    }
    fn get_biome(&mut self, dimension: String, x: i32, y: i32, z: i32) -> Option<String> {
        let view = self.world.lock().ok()?;
        view.as_ref()?.biome(&dimension, x, y, z)
    }
    fn set_blocks(&mut self, dimension: String, blocks: Vec<BlockChange>) -> Result<(), String> {
        if blocks.len() > BLOCKS_PER_CALL {
            return Err(format!(
                "{} blocks: at most {BLOCKS_PER_CALL} per call",
                blocks.len()
            ));
        }
        if let Some(view) = self.world.lock().ok().as_ref().and_then(|v| v.as_ref()) {
            if !view.has_dimension(&dimension) {
                return Err(format!("no dimension {dimension}"));
            }
            for b in &blocks {
                view.check_state(&b.state)?;
            }
        }
        if !blocks.is_empty() {
            self.out.push(Output::SetBlocks {
                name: self.name.clone(),
                dimension,
                blocks,
            });
        }
        Ok(())
    }
}
/// Decode self-describing component values without assuming a variant's
/// numeric discriminants. The derived Rust records provide the field/type
/// checks, while the normal host implementation validates names and bounds.
fn decode_orders(params: &[Val]) -> Result<Vec<(u32, EntityOrder)>, String> {
    let [Val::List(orders)] = params else {
        return Err("give-orders expects a list of (mob id, order)".into());
    };
    if orders.len() > ORDERS_PER_CALL {
        return Err(format!(
            "{} orders: at most {ORDERS_PER_CALL} per call",
            orders.len()
        ));
    }
    let value = component_json(&params[0], 0)?;
    serde_json::from_value(value).map_err(|error| format!("invalid entity orders: {error}"))
}
fn component_json(value: &Val, depth: usize) -> Result<serde_json::Value, String> {
    use serde_json::Value as Json;
    if depth > 16 {
        return Err("entity order value is too deeply nested".into());
    }
    let child = |value: &Val| component_json(value, depth + 1);
    let case_name = |name: &str| {
        name.split('-')
            .map(|part| {
                let mut chars = part.chars();
                chars.next().map_or_else(String::new, |first| {
                    first.to_uppercase().chain(chars).collect()
                })
            })
            .collect::<String>()
    };
    Ok(match value {
        Val::Bool(value) => Json::Bool(*value),
        Val::U8(value) => (*value).into(),
        Val::U32(value) => (*value).into(),
        Val::Float32(value) if value.is_finite() => Json::from(*value),
        Val::Float64(value) if value.is_finite() => Json::from(*value),
        Val::String(value) => Json::String(value.clone()),
        Val::List(values) | Val::Tuple(values) => {
            Json::Array(values.iter().map(child).collect::<Result<_, _>>()?)
        }
        Val::Record(fields) => Json::Object(
            fields
                .iter()
                .map(|(name, value)| child(value).map(|value| (name.replace('-', "_"), value)))
                .collect::<Result<_, _>>()?,
        ),
        Val::Variant(name, None) | Val::Enum(name) => Json::String(case_name(name)),
        Val::Variant(name, Some(value)) => {
            Json::Object([(case_name(name), child(value)?)].into_iter().collect())
        }
        Val::Option(None) => Json::Null,
        Val::Option(Some(value)) => child(value)?,
        _ => return Err("invalid or nonfinite entity order value".into()),
    })
}

/// A namespaced registry id with no path traversal or extra separators.
fn resource_id(id: &str) -> bool {
    id.len() <= 256
        && id.split_once(':').is_some_and(|(namespace, path)| {
            !namespace.is_empty()
                && namespace != "."
                && namespace != ".."
                && !path.is_empty()
                && namespace
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
                && path
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_./-".contains(&b))
                && path
                    .split('/')
                    .all(|part| !part.is_empty() && part != "." && part != "..")
        })
}
fn check_effect(effect: &EffectChange, snapshot: &Snapshot) -> Result<(), String> {
    if !snapshot.effect_ids.contains(&effect.id) {
        return Err(format!("unknown status effect {}", effect.id));
    }
    // The game counts durations in signed ticks, twenty per second.
    if effect.seconds > i32::MAX as u32 / 20 {
        return Err("effect duration exceeds the game's tick range".into());
    }
    Ok(())
}
/// A content mod's kind: any namespace but vanilla's.
fn own_kind(kind: &str) -> bool {
    !kind.starts_with("minecraft:")
}
impl From<EntityPoint> for WorldPoint {
    fn from(p: EntityPoint) -> Self {
        Self {
            x: p.x,
            y: p.y,
            z: p.z,
        }
    }
}
impl From<EntityPoint> for PlayerPoint {
    fn from(p: EntityPoint) -> Self {
        Self {
            x: p.x,
            y: p.y,
            z: p.z,
        }
    }
}
fn finite(p: &EntityPoint) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}
/// Why `set-data` (or `spawn`'s data) refuses its entries, if it does.
fn check_data<'a>(
    entries: impl ExactSizeIterator<Item = (&'a str, Option<&'a str>)>,
) -> Result<(), String> {
    if entries.len() > DATA_KEYS {
        return Err(format!("at most {DATA_KEYS} data keys"));
    }
    for (key, value) in entries {
        if key.is_empty() || key.chars().count() > DATA_KEY_CHARS {
            return Err(format!("a data key is 1 to {DATA_KEY_CHARS} characters"));
        }
        if value.is_some_and(|v| v.chars().count() > DATA_VALUE_CHARS) {
            return Err(format!("data {key}: at most {DATA_VALUE_CHARS} characters"));
        }
    }
    Ok(())
}
/// Why `entities.give-orders` refuses an order, if it does.
fn check_order(order: &EntityOrder) -> Result<(), String> {
    match order {
        EntityOrder::Attribute(a)
            if crate::content::TYPE_ONLY_ATTRIBUTES.contains(&a.name.as_str())
                || !crate::content::ENTITY_ATTRIBUTES.contains(&a.name.as_str())
                || !(0.0..=1024.0).contains(&a.value) =>
        {
            Err(
                "attribute names an entity JSON attribute (except scale and the fall ones), with a base of 0 to 1024"
                    .into(),
            )
        }
        EntityOrder::Mount(m)
            if m.player.is_empty()
                || m.player.len() > 64
                || !(-16.0..=64.0).contains(&m.height)
                || !(-32.0..=32.0).contains(&m.forward) =>
        {
            Err("mount names a player UUID, a height of -16 to 64 and forward of -32 to 32".into())
        }
        EntityOrder::Heal(amount) if !amount.is_finite() => {
            Err("heal needs a finite amount".into())
        }
        EntityOrder::Scale(s) if !(0.0625..=16.0).contains(s) => {
            Err("scale is 0.0625 to 16".into())
        }
        EntityOrder::SetData(entries) => {
            check_data(entries.iter().map(|(k, v)| (k.as_str(), v.as_deref())))
        }
        EntityOrder::WalkTo(w) if !finite(&w.to) || !(0.0..=4.0).contains(&w.speed) => {
            Err("walk-to needs a point and a speed of 0 to 4".into())
        }
        EntityOrder::LookAt(p) if !finite(p) => Err("look-at needs a point".into()),
        EntityOrder::Push(p) if ![p.x, p.y, p.z].iter().all(|v| (-4.0..=4.0).contains(v)) => {
            Err("push is -4 to 4 blocks per tick on each axis".into())
        }
        EntityOrder::Sound(s)
            if !s.volume.is_finite() || s.volume < 0.0 || !s.pitch.is_finite() || s.pitch < 0.0 =>
        {
            Err("sound needs a finite, nonnegative volume and pitch".into())
        }
        EntityOrder::Particles(p)
            if !finite(&p.at)
                || !finite(&p.delta)
                || ![p.delta.x, p.delta.y, p.delta.z]
                    .iter()
                    .all(|d| (*d as f32).is_finite())
                || !p.speed.is_finite()
                || p.speed < 0.0
                || p.count > 256 =>
        {
            Err("particles need finite points and a nonnegative speed, count at most 256".into())
        }
        EntityOrder::Texture(Some(name)) if !crate::content::entity_texture(name) => {
            Err("texture is <namespace>:entity/<path>".into())
        }
        EntityOrder::Animate(Some(name)) if name.is_empty() || name.len() > 256 => {
            Err("animate names an animation of 1 to 256 characters".into())
        }
        EntityOrder::HurtArea(a)
            if !finite(&a.center)
                || !(0.0..=AREA_RADIUS).contains(&a.radius)
                || !(0.0..=1024.0).contains(&a.amount)
                || a.fire > 30 =>
        {
            Err("hurt-area is a radius up to 16, up to 1024 hit points, up to 30 s of fire".into())
        }
        _ => Ok(()),
    }
}
fn check_order_names(order: &EntityOrder, snapshot: &Snapshot) -> Result<(), String> {
    let resources = &snapshot.entity_resources;
    match order {
        EntityOrder::Effect(effect) => check_effect(effect, snapshot),
        EntityOrder::Target(EntityTarget::Player(id))
            if !snapshot.players.iter().any(|p| p.id == *id) =>
        {
            Err(format!("no online player {id}"))
        }
        EntityOrder::Texture(Some(name)) if !resources.textures.contains(name) => {
            Err(format!("no loaded mod entity texture {name}"))
        }
        EntityOrder::Sound(s) if !resources.sounds.contains(&s.name) => {
            Err(format!("unknown sound event {}", s.name))
        }
        EntityOrder::Particles(p) if !resources.particles.contains_key(&p.name) => {
            Err(format!("unknown particle type without options {}", p.name))
        }
        _ => Ok(()),
    }
}
impl entities::Host for State {
    fn hurt_events(&mut self) -> Vec<HurtEvent> {
        self.snapshot
            .hurt_events
            .iter()
            .take(256)
            .cloned()
            .collect()
    }
    fn deaths(&mut self) -> Vec<Death> {
        self.snapshot.deaths.iter().take(256).cloned().collect()
    }
    fn effect(&mut self, mob: u32, change: EffectChange) -> Result<(), String> {
        if !self.snapshot.entities.iter().any(|e| e.id == mob) {
            return Err(format!("no mob {mob} is loaded"));
        }
        check_effect(&change, &self.snapshot)?;
        self.out.push(Output::MobEffect { mob, change });
        Ok(())
    }
    fn push(&mut self, mob: u32, velocity: EntityPoint) -> Result<(), String> {
        if !self.snapshot.entities.iter().any(|e| e.id == mob) {
            return Err(format!("no mob {mob} is loaded"));
        }
        check_order(&EntityOrder::Push(velocity))?;
        self.out.push(Output::MobPush { mob, velocity });
        Ok(())
    }
    fn tame(&mut self, mob: u32, owner: Option<String>) -> Result<(), String> {
        if !self.snapshot.entities.iter().any(|e| e.id == mob) {
            return Err(format!("no mob {mob} is loaded"));
        }
        if !self.snapshot.tamable_mobs.contains(&mob) {
            return Err(format!("mob {mob} cannot be tamed"));
        }
        if let Some(id) = &owner
            && (id.len() != 36
                || [8, 13, 18, 23].iter().any(|&i| id.as_bytes()[i] != b'-')
                || u128::from_str_radix(&id.replace('-', ""), 16).is_err())
        {
            return Err("owner must be a UUID".into());
        }
        self.out.push(Output::Tame { mob, owner });
        Ok(())
    }
    fn strike(&mut self, mob: u32, hit: StrikeHit) -> Result<(), String> {
        let e = self
            .snapshot
            .entities
            .iter()
            .find(|e| e.id == mob)
            .ok_or_else(|| format!("no mob {mob} is loaded"))?;
        if !own_kind(&e.kind) {
            return Err(format!("mob {mob} is not a content mod's"));
        }
        check_order(&EntityOrder::HurtArea(EntityArea {
            center: hit.center,
            radius: hit.radius,
            amount: hit.amount,
            fire: hit.fire,
        }))?;
        if !(0.0..=4.0).contains(&hit.knockback)
            || hit.skip_kinds.len() > 256
            || hit.skip_kinds.iter().any(|k| !resource_id(k))
        {
            return Err("strike needs knockback 0..4 and at most 256 entity type ids".into());
        }
        if let Some(id) = &hit.credit_player {
            self.online_player(id)?;
        }
        self.out.push(Output::Strike { mob, hit });
        Ok(())
    }
    fn mobs(&mut self) -> Vec<ModEntity> {
        let own = self.snapshot.entities.iter().filter(|e| own_kind(&e.kind));
        own.take(OWN_ENTITIES).cloned().collect()
    }
    fn interactions(&mut self) -> Vec<EntityInteraction> {
        self.snapshot
            .interactions
            .iter()
            .take(NEAR_ENTITIES)
            .cloned()
            .collect()
    }
    fn near(&mut self, dimension: String, at: EntityPoint, radius: f64) -> Vec<ModEntity> {
        if !finite(&at) || !radius.is_finite() {
            return Vec::new();
        }
        let r = radius.clamp(0.0, NEAR_RADIUS);
        let mut near: Vec<(f64, &ModEntity)> = self
            .snapshot
            .entities
            .iter()
            .filter(|e| e.dimension == dimension)
            .map(|e| {
                let d = (e.x - at.x).powi(2) + (e.y - at.y).powi(2) + (e.z - at.z).powi(2);
                (d, e)
            })
            .filter(|(d, _)| *d <= r * r)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter()
            .take(NEAR_ENTITIES)
            .map(|(_, e)| e.clone())
            .collect()
    }
    fn give_orders(&mut self, orders: Vec<(u32, EntityOrder)>) -> Result<(), String> {
        if orders.len() > ORDERS_PER_CALL {
            return Err(format!(
                "{} orders: at most {ORDERS_PER_CALL} per call",
                orders.len()
            ));
        }
        for (id, order) in &orders {
            let e = self.snapshot.entities.iter().find(|e| e.id == *id);
            match e {
                None => return Err(format!("no mob {id} is loaded")),
                Some(e) if !own_kind(&e.kind) => {
                    return Err(format!("mob {id} is {}, not a content mod's", e.kind));
                }
                Some(_) => {
                    check_order(order).map_err(|e| format!("mob {id}: {e}"))?;
                    check_order_names(order, &self.snapshot)
                        .map_err(|e| format!("mob {id}: {e}"))?;
                }
            }
        }
        if !orders.is_empty() {
            self.out.push(Output::Orders {
                name: self.name.clone(),
                orders,
            });
        }
        Ok(())
    }
    fn ride(&mut self, rider: u32, vehicle: Option<u32>) -> Result<(), String> {
        let find = |id: u32| self.snapshot.entities.iter().find(|e| e.id == id);
        let r = find(rider).ok_or_else(|| format!("no mob {rider} is loaded"))?;
        if !own_kind(&r.kind) {
            return Err(format!("mob {rider} is {}, not a content mod's", r.kind));
        }
        if let Some(v) = vehicle {
            if v == rider {
                return Err("a mob cannot ride itself".into());
            }
            let ve = find(v).ok_or_else(|| format!("no mob {v} is loaded"))?;
            let d = (r.x - ve.x).powi(2) + (r.y - ve.y).powi(2) + (r.z - ve.z).powi(2);
            if ve.dimension != r.dimension || d > RIDE_RANGE * RIDE_RANGE {
                return Err(format!(
                    "mob {v} is not within {RIDE_RANGE} blocks of {rider}"
                ));
            }
            // The vehicle's own chain of vehicles must not lead back to the rider.
            let mut at = v;
            for _ in 0..16 {
                match self.snapshot.vehicles.iter().find(|(m, _)| *m == at) {
                    Some(&(_, next)) if next == rider => {
                        return Err(format!("mob {v} rides {rider}"));
                    }
                    Some(&(_, next)) => at = next,
                    None => break,
                }
            }
        }
        let rides = self.out.iter().filter(|o| matches!(o, Output::Ride { .. }));
        if rides.count() >= RIDES_PER_CALL {
            return Err(format!("at most {RIDES_PER_CALL} rides per call"));
        }
        self.out.push(Output::Ride { rider, vehicle });
        Ok(())
    }
    fn vehicle(&mut self, id: u32) -> Option<u32> {
        (self.snapshot.vehicles.iter())
            .find(|(m, _)| *m == id)
            .map(|&(_, v)| v)
    }
    fn spawn(
        &mut self,
        kind: String,
        dimension: String,
        at: EntityPoint,
        yaw: f32,
        data: Vec<(String, String)>,
    ) -> Result<(), String> {
        let spawned = self
            .out
            .iter()
            .filter(|o| matches!(o, Output::Spawn { .. }));
        if spawned.count() >= SPAWNS_PER_CALL {
            return Err(format!("at most {SPAWNS_PER_CALL} spawns per call"));
        }
        if !own_kind(&kind)
            || (!self.snapshot.mob_kinds.contains(&kind) && !self.entity_ai.owns(&self.id, &kind))
        {
            return Err(format!("{kind} is not a content mod's mob"));
        }
        if !finite(&at) || !yaw.is_finite() {
            return Err("spawn needs a point and a yaw".into());
        }
        check_data(data.iter().map(|(k, v)| (k.as_str(), Some(v.as_str()))))?;
        self.out.push(Output::Spawn {
            name: self.name.clone(),
            kind,
            dimension,
            at: [at.x, at.y, at.z],
            yaw,
            data,
        });
        Ok(())
    }
}
impl State {
    fn charge_player_change(&mut self) -> Result<(), String> {
        if player_world::spend(
            &mut self.player_world.changes,
            self.snapshot.tick,
            1,
            player_world::PLAYER_CHANGES,
        ) {
            Ok(())
        } else {
            Err("at most 64 player changes per mod per tick".into())
        }
    }
    fn online_player(&self, player: &str) -> Result<(), String> {
        if self.snapshot.players.iter().any(|p| p.id == player) {
            Ok(())
        } else {
            Err(format!("no online player {player}"))
        }
    }
}
impl players::Host for State {
    fn teleport(&mut self, player: String, target: TeleportTarget) -> Result<(), String> {
        self.online_player(&player)?;
        let [min_x, min_z, max_x, max_z] = self
            .snapshot
            .teleport_borders
            .get(&target.dimension)
            .ok_or_else(|| format!("unknown dimension {}", target.dimension))?;
        let at = &target.at;
        if ![at.x, at.y, at.z].iter().all(|v| v.is_finite())
            || target.yaw.is_some_and(|v| !v.is_finite())
            || target.pitch.is_some_and(|v| !v.is_finite())
        {
            return Err("teleport needs finite coordinates and angles".into());
        }
        if at.x < *min_x || at.x >= *max_x || at.z < *min_z || at.z >= *max_z {
            return Err("outside the world border".into());
        }
        if !(-30_000_000.0..30_000_000.0).contains(&at.x)
            || !(-30_000_000.0..30_000_000.0).contains(&at.z)
            || !(-20_000_000.0..20_000_000.0).contains(&at.y)
        {
            return Err("outside teleport coordinate bounds".into());
        }
        self.out.push(Output::PlayerTeleport { player, target });
        Ok(())
    }
    fn permission_level(&mut self, player: String) -> Option<u8> {
        self.online_player(&player).ok()?;
        self.snapshot
            .player_permissions
            .iter()
            .find(|(id, _)| *id == player)
            .map(|(_, level)| *level)
    }
    fn damage_taken(&mut self) -> Vec<PlayerDamage> {
        self.snapshot
            .player_damage
            .iter()
            .take(256)
            .cloned()
            .collect()
    }
    fn deaths(&mut self) -> Vec<PlayerDeath> {
        (self.snapshot.player_deaths.iter())
            .take(player_world::EVENTS)
            .cloned()
            .collect()
    }
    fn claimed_deaths(&mut self) -> Vec<players::ClaimedDeath> {
        if self.snapshot.death_drop_claimant.as_deref() != Some(self.id.as_str()) {
            return Vec::new();
        }
        (self.snapshot.player_death_drops.iter())
            .take(player_world::EVENTS)
            .map(|death| players::ClaimedDeath {
                player: death.player.clone(),
                dimension: death.dimension.clone(),
                at: death.at,
                drops: death
                    .drops
                    .iter()
                    .map(|s| players::ClaimedStack {
                        item: s.item.clone(),
                        count: s.count,
                        components: s.components.clone(),
                    })
                    .collect(),
            })
            .collect()
    }
    fn respawns(&mut self) -> Vec<PlayerRespawn> {
        (self.snapshot.player_respawns.iter())
            .take(player_world::EVENTS)
            .cloned()
            .collect()
    }
    fn vitals(&mut self, player: String) -> Option<PlayerVitals> {
        self.online_player(&player).ok()?;
        (self.snapshot.player_vitals.iter())
            .find(|(id, _, _)| *id == player)
            .map(|(_, vitals, _)| *vitals)
    }
    fn effects(&mut self, player: String) -> Option<Vec<ActiveEffect>> {
        self.online_player(&player).ok()?;
        (self.snapshot.player_vitals.iter())
            .find(|(id, _, _)| *id == player)
            .map(|(_, _, effects)| {
                effects
                    .iter()
                    .take(player_world::LISTED_EFFECTS)
                    .cloned()
                    .collect()
            })
    }
    fn set_health(&mut self, player: String, health: f32) -> Result<(), String> {
        self.online_player(&player)?;
        player_world::check_health(health)?;
        self.charge_player_change()?;
        self.out.push(Output::PlayerSetHealth { player, health });
        Ok(())
    }
    fn hurt(&mut self, player: String, amount: f32, damage_type: String) -> Result<(), String> {
        self.online_player(&player)?;
        player_world::check_hurt(amount, &damage_type)?;
        self.charge_player_change()?;
        self.out.push(Output::PlayerHurt {
            player,
            amount,
            damage_type,
        });
        Ok(())
    }
    fn set_food(&mut self, player: String, food: u32, saturation: f32) -> Result<(), String> {
        self.online_player(&player)?;
        player_world::check_food(food, saturation)?;
        self.charge_player_change()?;
        self.out.push(Output::PlayerSetFood {
            player,
            food,
            saturation,
        });
        Ok(())
    }
    fn give_experience(&mut self, player: String, points: u32) -> Result<(), String> {
        self.online_player(&player)?;
        player_world::check_points(points)?;
        self.charge_player_change()?;
        if points > 0 {
            self.out
                .push(Output::PlayerGiveExperience { player, points });
        }
        Ok(())
    }
    fn give_levels(&mut self, player: String, levels: i32) -> Result<(), String> {
        self.online_player(&player)?;
        player_world::check_levels(levels)?;
        self.charge_player_change()?;
        if levels != 0 {
            self.out.push(Output::PlayerGiveLevels { player, levels });
        }
        Ok(())
    }
    fn clear_effects(&mut self, player: String) -> Result<(), String> {
        self.online_player(&player)?;
        self.charge_player_change()?;
        let ids = (self.snapshot.player_vitals.iter())
            .find(|(id, _, _)| *id == player)
            .map(|(_, _, effects)| effects.iter().map(|e| e.id.clone()).collect())
            .unwrap_or_default();
        self.out.push(Output::PlayerClearEffects { player, ids });
        Ok(())
    }
    fn clear_items(&mut self, player: String, filter: ItemFilter, max: u32) -> Result<u32, String> {
        self.online_player(&player)?;
        match &filter {
            ItemFilter::Item(id) | ItemFilter::Tag(id) if !resource_id(id) => {
                return Err("invalid item or tag id".into());
            }
            ItemFilter::ModData(value) => storage_api::validate_data(value.as_deref())?,
            _ => {}
        }
        if !player_world::spend(
            &mut self.player_world.clears,
            self.snapshot.tick,
            1,
            player_world::CLEARS,
        ) {
            return Err("at most 64 clear-items calls per mod per tick".into());
        }
        let mut slot = self
            .inventories
            .lock()
            .map_err(|_| "inventories unavailable")?;
        slot.as_mut()
            .ok_or("inventories unavailable")?
            .clear_items(&player, &filter, &self.id, max)
    }
    fn play_sound_to(
        &mut self,
        player: String,
        name: String,
        volume: f32,
        pitch: f32,
    ) -> Result<(), String> {
        self.online_player(&player)?;
        player_world::check_sound(volume, pitch)?;
        if !self.snapshot.entity_resources.sounds.contains(&name) {
            return Err("unknown sound event".into());
        }
        self.charge_player_change()?;
        self.out.push(Output::PlaySoundTo {
            player,
            sound: EntitySound {
                name,
                volume,
                pitch,
            },
        });
        Ok(())
    }
    fn heal(&mut self, player: String, amount: f32) -> Result<(), String> {
        self.online_player(&player)?;
        if !(0.0..=1024.0).contains(&amount) {
            return Err("heal amount is 0..1024".into());
        }
        self.out.push(Output::PlayerHeal { player, amount });
        Ok(())
    }
    fn equipment(&mut self, player: String) -> Option<EquipmentSlots> {
        self.inventories.lock().ok()?.as_ref()?.equipment(&player)
    }
    fn damage_item(&mut self, player: String, hand: String, amount: u32) -> Result<(), String> {
        self.online_player(&player)?;
        if !matches!(hand.as_str(), "main_hand" | "off_hand") {
            return Err("hand is main_hand or off_hand".into());
        }
        self.out.push(Output::DamageItem {
            player,
            hand,
            amount,
        });
        Ok(())
    }
    fn knockback(&mut self, player: String, strength: f32, dx: f64, dz: f64) -> Result<(), String> {
        self.online_player(&player)?;
        if !(0.0..=4.0).contains(&strength) || !dx.is_finite() || !dz.is_finite() {
            return Err("knockback needs strength 0..4 and a finite direction".into());
        }
        self.out.push(Output::PlayerKnockback {
            player,
            strength,
            dx,
            dz,
        });
        Ok(())
    }
    fn push(&mut self, player: String, velocity: PlayerPoint) -> Result<(), String> {
        self.online_player(&player)?;
        let velocity = EntityPoint {
            x: velocity.x,
            y: velocity.y,
            z: velocity.z,
        };
        check_order(&EntityOrder::Push(velocity))?;
        self.out.push(Output::PlayerPush { player, velocity });
        Ok(())
    }
    fn item_uses(&mut self) -> Vec<PlayerItemUse> {
        self.snapshot
            .item_uses
            .iter()
            .take(PLAYER_ACTIONS)
            .cloned()
            .collect()
    }
    fn attacks(&mut self) -> Vec<PlayerAttack> {
        self.snapshot
            .attacks
            .iter()
            .take(PLAYER_ACTIONS)
            .cloned()
            .collect()
    }
    fn add_effect(
        &mut self,
        player: String,
        id: String,
        seconds: u32,
        amplifier: u8,
    ) -> Result<(), String> {
        if !self.snapshot.players.iter().any(|p| p.id == player) {
            return Err(format!("no online player {player}"));
        }
        let effect = EffectChange {
            id,
            seconds,
            amplifier,
        };
        check_effect(&effect, &self.snapshot)?;
        self.out.push(Output::PlayerEffect { player, effect });
        Ok(())
    }
    fn take_item(&mut self, player: String, item: String, count: u32) -> Result<u32, String> {
        let mut slot = self
            .inventories
            .lock()
            .map_err(|_| "inventories unavailable")?;
        slot.as_mut()
            .ok_or("inventories unavailable")?
            .take_item(&player, &item, count)
    }
    fn give_item(&mut self, player: String, item: String, count: u32) -> Result<(), String> {
        let mut slot = self
            .inventories
            .lock()
            .map_err(|_| "inventories unavailable")?;
        slot.as_mut()
            .ok_or("inventories unavailable")?
            .give_item(&player, &item, count)
    }
    fn online(&mut self) -> Vec<ServerPlayer> {
        self.snapshot.players.clone()
    }
    fn facing(&mut self, player: String) -> Option<PlayerLook> {
        (self.snapshot.player_looks.iter())
            .find(|(id, _)| *id == player)
            .map(|(_, look)| *look)
    }
    fn tell(&mut self, player: String, text: String) -> bool {
        self.snapshot.players.iter().any(|p| p.id == player)
            && self.say(|name| Output::Tell {
                name,
                player,
                text: clip(text),
            })
    }
    fn tell_rich(&mut self, player: String, component: String) -> Result<bool, String> {
        self.text_call()?;
        let text = text_host::parse_rich(&component)?;
        Ok(self.snapshot.players.iter().any(|p| p.id == player)
            && self.say(|name| Output::TellRich { name, player, text }))
    }
    fn broadcast(&mut self, text: String) {
        self.say(|name| Output::Broadcast {
            name,
            text: clip(text),
        });
    }
}
/// A key a mod registered (capability `input`).
#[derive(Clone, Debug, PartialEq)]
pub struct ModKey {
    /// The mod's own name for it, echoed in `key-down`.
    pub name: String,
    /// What it does, for Controls.
    pub label: String,
    /// `key.keyboard.r`.
    pub key: String,
    /// The key the mod registered it with, before the player's choice.
    pub default_key: String,
    /// API 24: its automatic touch button starts shown (`set-auto-button-shown`);
    /// automatic buttons start hidden otherwise.
    pub auto_shown: bool,
    /// API 25: default visibility of either touch button.
    pub touch_context: Option<TouchContext>,
}

fn touch_context_id(id: &str) -> bool {
    id == "*"
        || resource_id(id)
        || id
            .strip_suffix(":*")
            .is_some_and(|ns| resource_id(&format!("{ns}:x")))
}

impl TouchContext {
    /// Both lists constrain the default; an empty list imposes no condition.
    pub fn matches(&self, riding: Option<&str>, holding: Option<&str>) -> bool {
        fn matches(ids: &[String], actual: Option<&str>) -> bool {
            ids.is_empty()
                || actual.is_some_and(|actual| {
                    ids.iter().any(|id| {
                        id == "*"
                            || id == actual
                            || id
                                .strip_suffix('*')
                                .is_some_and(|ns| actual.starts_with(ns))
                    })
                })
        }
        matches(&self.riding, riding) && matches(&self.holding, holding)
    }
}

/// What capability `input` holds for one mod.
#[derive(Default)]
struct InputState {
    claimed: Vec<String>,
    keys: Vec<ModKey>,
    events: std::collections::VecDeque<InputEvent>,
    /// The mod's keys held now, by name.
    down: Vec<String>,
    /// It holds the mouse wheel.
    wheel: bool,
    aim_assist: Option<AimAssist>,
    /// The keys the player chose, `name → key`: they win over
    /// `register-key`'s.
    bindings: Vec<(String, String)>,
    touch_buttons: Vec<(String, TouchButton)>,
    touch_down: Vec<String>,
    physical_down: Vec<String>,
    controller_down: Vec<String>,
}
/// Events kept for `poll`, items claimed and keys, per mod.
const INPUT_EVENTS: usize = 256;
const CLAIMS: usize = 64;
const KEYS: usize = 16;

/// `key.keyboard.<name>` or `key.mouse.<name>`, as options.txt writes keys;
/// the game knows which names exist and ignores a key it has none for.
fn key_ok(key: &str) -> bool {
    let rest = key
        .strip_prefix("key.keyboard.")
        .or_else(|| key.strip_prefix("key.mouse."));
    rest.is_some_and(|r| {
        (1..=32).contains(&r.len())
            && r.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.')
    })
}

impl InputState {
    fn controller_key(&mut self, name: &str, pressed: bool) {
        let was = self.controller_down.iter().any(|n| n == name);
        if was == pressed {
            return;
        }
        if pressed {
            self.controller_down.push(name.to_owned());
            if !self.down.iter().any(|n| n == name) {
                self.down.push(name.to_owned());
                self.push(InputEvent::KeyDown(name.to_owned()));
            }
        } else {
            self.controller_down.retain(|n| n != name);
            if self
                .physical_down
                .iter()
                .chain(&self.touch_down)
                .any(|n| n == name)
            {
                return;
            }
            if let Some(i) = self.down.iter().position(|n| n == name) {
                let name = self.down.remove(i);
                self.push(InputEvent::KeyUp(name));
            }
        }
    }
    fn touch_key(&mut self, name: &str, pressed: bool) {
        let was = self.touch_down.iter().any(|n| n == name);
        if was == pressed {
            return;
        }
        if pressed {
            self.touch_down.push(name.to_owned());
            if !self.down.iter().any(|n| n == name) {
                self.down.push(name.to_owned());
                self.push(InputEvent::KeyDown(name.to_owned()));
            }
        } else {
            self.touch_down.retain(|n| n != name);
            if self
                .physical_down
                .iter()
                .chain(&self.controller_down)
                .any(|n| n == name)
            {
                return;
            }
            if let Some(i) = self.down.iter().position(|n| n == name) {
                let name = self.down.remove(i);
                self.push(InputEvent::KeyUp(name));
            }
        }
    }
    /// Key `name` is `key` now; held, it lets go first.
    fn rebind(&mut self, name: &str, key: String) {
        let Some(k) = self.keys.iter_mut().find(|k| k.name == name) else {
            return;
        };
        k.key = key;
        self.touch_down.retain(|n| n != name);
        self.controller_down.retain(|n| n != name);
        self.physical_down.retain(|n| n != name);
        if let Some(i) = self.down.iter().position(|n| n == name) {
            let name = self.down.swap_remove(i);
            self.push(InputEvent::KeyUp(name));
        }
    }
    fn push(&mut self, event: InputEvent) {
        if self.events.len() == INPUT_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
}

impl Default for LookDeviceKind {
    fn default() -> Self {
        Self::Mouse
    }
}

impl input::Host for State {
    fn focused(&mut self) -> bool {
        self.snapshot.input_focused
    }

    fn set_aim_assist(&mut self, config: Option<AimAssist>) -> Result<(), String> {
        let config = config
            .map(|mut cfg| {
                if cfg.targets.len() > 32 {
                    return Err("aim assist accepts at most 32 targets".to_owned());
                }
                if cfg
                    .targets
                    .iter()
                    .any(|id| id.is_empty() || id.chars().count() > 64)
                {
                    return Err("aim assist targets need 1..64 characters".to_owned());
                }
                if ![cfg.range, cfg.cone, cfg.slowdown, cfg.pull]
                    .iter()
                    .all(|v| v.is_finite())
                {
                    return Err("aim assist numbers must be finite".to_owned());
                }
                cfg.range = cfg.range.clamp(2.0, 32.0);
                cfg.cone = cfg.cone.clamp(1.0, 20.0);
                cfg.slowdown = cfg.slowdown.clamp(0.0, 0.9);
                cfg.pull = cfg.pull.clamp(0.0, 60.0);
                Ok(cfg)
            })
            .transpose()?;
        self.input.aim_assist = config;
        Ok(())
    }
    fn look_device(&mut self) -> LookDeviceKind {
        self.snapshot.look_device
    }

    fn touch_active(&mut self) -> bool {
        self.snapshot.touch_active
    }
    fn set_touch_button_context(
        &mut self,
        name: String,
        context: Option<TouchContext>,
    ) -> Result<(), String> {
        let Some(key) = self.input.keys.iter_mut().find(|k| k.name == name) else {
            return Err(format!("no registered key {name}"));
        };
        if let Some(context) = &context {
            for ids in [&context.riding, &context.holding] {
                if ids.len() > 32 || ids.iter().any(|id| !touch_context_id(id)) {
                    return Err(
                        "touch context needs at most 32 resource ids per list (or * / ns:*)".into(),
                    );
                }
            }
        }
        key.touch_context = context;
        Ok(())
    }
    fn set_auto_button_shown(&mut self, name: String, shown: bool) -> Result<(), String> {
        let Some(k) = self.input.keys.iter_mut().find(|k| k.name == name) else {
            return Err(format!("no registered key {name}"));
        };
        k.auto_shown = shown;
        Ok(())
    }
    fn set_touch_button(
        &mut self,
        name: String,
        button: Option<TouchButton>,
    ) -> Result<(), String> {
        if !self.input.keys.iter().any(|k| k.name == name) {
            return Err(format!("no registered key {name}"));
        }
        if let Some(mut button) = button {
            if ![button.dx, button.dy, button.size]
                .iter()
                .all(|v| v.is_finite())
            {
                return Err("non-finite touch button".into());
            }
            if button.icon.as_deref().is_some_and(|id| !resource_id(id)) {
                return Err("touch button icon must be a namespaced item id".into());
            }
            button.label = button.label.chars().take(4).collect();
            button.size = button.size.clamp(16.0, 64.0);
            if let Some((_, old)) = self
                .input
                .touch_buttons
                .iter_mut()
                .find(|(n, _)| *n == name)
            {
                *old = button;
            } else {
                if self.input.touch_buttons.len() == 4 {
                    return Err("at most four touch buttons per mod".into());
                }
                self.input.touch_buttons.push((name, button));
            }
        } else {
            self.input.touch_buttons.retain(|(n, _)| *n != name);
            self.input.touch_key(&name, false);
        }
        Ok(())
    }
    fn claim_items(&mut self, ids: Vec<String>) {
        self.input.claimed = ids.into_iter().take(CLAIMS).map(clip).collect();
    }
    fn register_key(&mut self, name: String, label: String, key: String) -> Result<(), String> {
        if !key_ok(&key) {
            return Err(format!(
                "{key:?} is not a key as options.txt writes them (key.keyboard.r)"
            ));
        }
        let (name, label) = (clip(name), clip(label));
        let default_key = key.clone();
        let key = match self.input.bindings.iter().find(|(n, _)| *n == name) {
            Some((_, chosen)) => chosen.clone(),
            None => key,
        };
        if let Some(k) = self.input.keys.iter_mut().find(|k| k.name == name) {
            (k.label, k.key, k.default_key) = (label, key, default_key);
            return Ok(());
        }
        if self.input.keys.len() == KEYS {
            return Err(format!("a mod may register {KEYS} keys"));
        }
        self.input.keys.push(ModKey {
            name,
            label,
            key,
            default_key,
            auto_shown: false,
            touch_context: None,
        });
        Ok(())
    }
    fn held(&mut self) -> Option<HeldItem> {
        self.snapshot.held.clone()
    }
    fn held_details(&mut self) -> Option<ItemInfo> {
        self.snapshot.held_details.clone()
    }
    fn poll(&mut self) -> Vec<InputEvent> {
        self.input.events.drain(..).collect()
    }
    fn mapping(&mut self, name: String) -> Option<input::MappingState> {
        let (_, label, down) = self.snapshot.mappings.iter().find(|m| m.0 == name)?;
        Some(input::MappingState {
            label: label.clone(),
            down: *down,
        })
    }
    fn clicks_per_second(&mut self) -> (u32, u32) {
        self.snapshot.cps
    }
    fn claim_wheel(&mut self, on: bool) {
        self.input.wheel = on;
    }
}

/// HUD shapes one mod may keep (capability `render`).
const SHAPES: usize = 1024;
/// The longest jolt `render.shake` makes, in seconds.
const SHAKE_SECONDS: f32 = 10.0;
/// `render.set-zoom`'s limits: `Camera.tickFov` keeps the modifier at 0.1
/// or more, and turning never stops.
const ZOOM_MAX: f32 = 10.0;
const TURN_MIN: f32 = 0.05;
/// `set-minimap`'s side in GUI pixels and its blocks per map pixel.
const MINIMAP_SIZE: (f32, f32) = (16.0, 256.0);
const MINIMAP_SCALE: (f32, f32) = (0.5, 4.0);
/// `set-far-terrain`'s distance in chunks, as the LOD Distance setting's.
const FAR_TERRAIN_DISTANCE: (u32, u32) = (64, 1024);

/// A mod's corner panel: shapes in a `width` × `height` box the game
/// places in `corner`, stacked with the other overlays.
#[derive(Clone, Debug)]
pub struct CornerPanel {
    pub corner: RenderCorner,
    pub width: f32,
    pub height: f32,
    pub shapes: Vec<Shape>,
}

fn clip_shapes(shapes: Vec<Shape>) -> Vec<Shape> {
    shapes
        .into_iter()
        .take(SHAPES)
        .map(|shape| match shape {
            Shape::Sprite(mut s) => {
                s.sprite = clip(s.sprite);
                Shape::Sprite(s)
            }
            Shape::Item(mut i) => {
                i.item = clip(i.item);
                i.scale = if i.scale.is_finite() {
                    i.scale.clamp(0.0, 16.0)
                } else {
                    1.0
                };
                Shape::Item(i)
            }
            Shape::Text(mut t) => {
                t.text = clip(t.text);
                t.color &= 0xFF_FFFF;
                Shape::Text(t)
            }
            other => other,
        })
        .collect()
}

/// Persistent API 20 lines owned by one running mod.
#[derive(Default)]
pub struct ModWorldLines {
    pub lines: Vec<WorldLine>,
    pub color: u32,
    pub hidden_color: u32,
}
impl render::Host for State {
    fn hud_bars(&mut self) -> Result<Vec<HudBar>, String> {
        if self.server {
            return Err("hud-bars is client-only".into());
        }
        self.snapshot
            .hud_bars
            .clone()
            .ok_or_else(|| "vanilla HUD layout unavailable".into())
    }

    fn set_world_lines(&mut self, lines: Vec<WorldLine>, color: u32, hidden_color: u32) {
        self.world_lines = ModWorldLines {
            lines: lines
                .into_iter()
                .take(4096)
                .filter(|l| {
                    [l.x1, l.y1, l.z1, l.x2, l.y2, l.z2]
                        .iter()
                        .all(|v| v.is_finite())
                })
                .collect(),
            color,
            hidden_color,
        };
    }
    fn set_hud(&mut self, shapes: Vec<Shape>) {
        self.shapes = clip_shapes(shapes);
    }
    fn set_corner(&mut self, corner: RenderCorner, width: f32, height: f32, shapes: Vec<Shape>) {
        let size = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1024.0)
            } else {
                0.0
            }
        };
        self.corner = Some(CornerPanel {
            corner,
            width: size(width),
            height: size(height),
            shapes: clip_shapes(shapes),
        });
    }
    fn clear_corner(&mut self) {
        self.corner = None;
    }
    fn text_width(&mut self, text: String) -> f32 {
        let widths = &self.snapshot.font_widths;
        text.chars()
            .map(|c| widths.get(c as usize).copied().unwrap_or(6.0))
            .sum::<f32>()
            .ceil()
    }
    fn set_zoom(&mut self, zoom: ModZoom) {
        let finite = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        let factor = finite(zoom.factor, 1.0, ZOOM_MAX);
        self.zoom = (factor > 1.0).then(|| ModZoom {
            factor,
            smooth: zoom.smooth,
            turn: if zoom.turn.is_finite() {
                zoom.turn.clamp(TURN_MIN, 1.0)
            } else {
                1.0
            },
        });
    }
    fn set_minimap(&mut self, minimap: Option<ModMinimap>) {
        let finite = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        self.minimap = minimap.map(|m| ModMinimap {
            size: finite(m.size, MINIMAP_SIZE.0, MINIMAP_SIZE.1),
            blocks_per_pixel: finite(m.blocks_per_pixel, MINIMAP_SCALE.0, MINIMAP_SCALE.1),
            ..m
        });
    }
    fn set_far_terrain(&mut self, far_terrain: Option<ModFarTerrain>) {
        self.far_terrain = far_terrain.map(|f| ModFarTerrain {
            distance: f
                .distance
                .clamp(FAR_TERRAIN_DISTANCE.0, FAR_TERRAIN_DISTANCE.1),
            ..f
        });
    }
    fn frame_stats(&mut self) -> FrameRate {
        let (fps, min, low) = self.snapshot.frame;
        FrameRate { fps, min, low }
    }
    fn gui_size(&mut self) -> (f32, f32) {
        self.snapshot.gui_size
    }
    fn shake(&mut self, strength: f32, seconds: f32) {
        let ok = |v: f32, max: f32| {
            if v.is_finite() {
                v.clamp(0.0, max)
            } else {
                0.0
            }
        };
        let (strength, seconds) = (ok(strength, 1.0), ok(seconds, SHAKE_SECONDS));
        if strength > 0.0 && seconds > 0.0 {
            self.out.push(Output::Shake { strength, seconds });
        }
    }
}

impl command::Host for State {
    fn run_mod_quiet(&mut self, lines: Vec<String>) {
        let tick = Some(self.snapshot.tick);
        let used = if self.mod_command_budget.0 == tick {
            self.mod_command_budget.1
        } else {
            0
        };
        let lines: Vec<_> = lines
            .into_iter()
            .take(16.min(64usize.saturating_sub(used)))
            .map(clip)
            .collect();
        self.mod_command_budget = (tick, used + lines.len());
        if !lines.is_empty() {
            self.out.push(Output::ModQuietCommands {
                mod_id: self.id.clone(),
                lines,
            });
        }
    }
    fn run(&mut self, line: String) {
        let queued = self
            .out
            .iter()
            .filter(|o| matches!(o, Output::Command { .. }))
            .count();
        if queued < CHAT_PER_CALL {
            self.out.push(Output::Command { line: clip(line) });
        }
    }
    fn run_quiet(&mut self, lines: Vec<String>) {
        let queued: usize = self
            .out
            .iter()
            .map(|o| match o {
                Output::QuietCommands { lines, .. } => lines.len(),
                _ => 0,
            })
            .sum();
        let room = QUIET_PER_CALL.saturating_sub(queued);
        if room > 0 && !lines.is_empty() {
            self.out.push(Output::QuietCommands {
                mod_id: self.id.clone(),
                lines: lines.into_iter().take(room).map(clip).collect(),
            });
        }
    }
}
impl hud::Host for State {
    fn set_panel(&mut self, corner: Corner, lines: Vec<Line>) {
        let lines = lines
            .into_iter()
            .take(HUD_LINES)
            .map(|l| Line {
                text: clip(l.text),
                color: l.color & 0xFF_FFFF,
            })
            .collect();
        self.panel = Some(Panel { corner, lines });
    }
    fn clear(&mut self) {
        self.panel = None;
    }
}
impl ui::Host for State {
    fn open_screen(&mut self, mut screen: ui::Screen) {
        screen.title = clip(screen.title);
        screen.widgets = clip_widgets(screen.widgets);
        self.canvas.set_screen(None);
        self.ui.screen = Some(screen);
        self.ui.open = true;
        self.ui.close = false;
    }
    fn close_screen(&mut self) {
        self.ui.screen = None;
        self.canvas.set_screen(None);
        self.ui.close = true;
        self.ui.open = false;
    }
    fn set_settings(&mut self, widgets: Vec<ui::Widget>) {
        self.ui.settings = clip_widgets(widgets);
    }
}
/// Seed once per load, then update only after successful writes/deletes.
/// The map also supplies the key count and replaced value's size in O(1).
struct StorageUsage {
    quota: u64,
    max_keys: usize,
    bytes: u64,
    keys: HashMap<std::ffi::OsString, u64>,
}
impl Default for StorageUsage {
    fn default() -> Self {
        Self {
            quota: 4 << 20,
            max_keys: 64,
            bytes: 0,
            keys: HashMap::new(),
        }
    }
}
impl StorageUsage {
    fn load(dir: &Path, (quota, max_keys): (u64, usize)) -> Result<Self, String> {
        let mut usage = Self {
            quota,
            max_keys,
            ..Self::default()
        };
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(usage),
            Err(e) => return Err(format!("storage: {e}")),
        };
        for entry in entries {
            let entry = entry.map_err(|e| format!("storage: {e}"))?;
            // A write interrupted before rename is not a stored key.
            if entry.file_name() == "$pending" {
                std::fs::remove_file(entry.path()).map_err(|e| format!("storage: {e}"))?;
                continue;
            }
            let len = entry.metadata().map_err(|e| format!("storage: {e}"))?.len();
            usage.bytes = usage.bytes.saturating_add(len);
            usage.keys.insert(entry.file_name(), len);
        }
        Ok(usage)
    }
}

impl storage::Host for State {
    fn get(&mut self, key: String) -> Option<Vec<u8>> {
        storage_key_ok(&key)
            .then(|| std::fs::read(self.data_dir.join(&key)).ok())
            .flatten()
    }
    fn set(&mut self, key: String, value: Vec<u8>) -> Result<(), String> {
        if !storage_key_ok(&key) {
            return Err(format!("{key:?} is not [a-z0-9_.-]{{1,64}}"));
        }
        let len = value.len() as u64;
        if len > self.storage_budget {
            return Err("too much storage traffic in one call".into());
        }
        let old = self
            .storage
            .keys
            .get(std::ffi::OsStr::new(&key))
            .copied()
            .unwrap_or(0);
        if self.storage.keys.len()
            + usize::from(!self.storage.keys.contains_key(std::ffi::OsStr::new(&key)))
            > self.storage.max_keys
        {
            return Err(format!("would hold over {} keys", self.storage.max_keys));
        }
        let used = (self.storage.bytes - old).saturating_add(len);
        if used > self.storage.quota {
            return Err(format!(
                "would use over {} MiB of storage",
                self.storage.quota >> 20
            ));
        }
        std::fs::create_dir_all(&self.data_dir).map_err(|e| e.to_string())?;
        // Replace atomically, so a failed/partial write cannot desynchronise
        // the running total from the previous value. '$' is not a valid key.
        let pending = self.data_dir.join("$pending");
        if let Err(e) = std::fs::write(&pending, value)
            .and_then(|()| std::fs::rename(&pending, self.data_dir.join(&key)))
        {
            let _ = std::fs::remove_file(pending);
            return Err(e.to_string());
        }
        self.storage.bytes = used;
        self.storage.keys.insert(key.into(), len);
        self.storage_budget -= len;
        Ok(())
    }
    fn delete(&mut self, key: String) {
        if storage_key_ok(&key) {
            let deleted = std::fs::remove_file(self.data_dir.join(&key));
            if (deleted.is_ok() || deleted.is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound))
                && let Some(len) = self.storage.keys.remove(std::ffi::OsStr::new(&key))
            {
                self.storage.bytes -= len;
            }
        }
    }
}

/// A storage key: one path segment of `[a-z0-9_.-]{1,64}`, not `.` or `..`.
/// No `/`, so a key can never leave the mod's own directory.
fn storage_key_ok(key: &str) -> bool {
    let chars_ok = (1..=64).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b));
    chars_ok && key != "." && key != ".."
}

#[cfg(test)]
mod storage_tests {
    use super::*;

    #[test]
    fn declared_key_limit_allows_replacing_and_deleting_at_capacity() {
        let mut s = super::entity_tests::state();
        let dir = std::env::temp_dir().join(format!("horizon-storage-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        s.data_dir = dir.clone();
        let manifest =
            Manifest::parse("id='s'\nname='S'\nversion='1'\napi='0.1'\nstorage-mb=1\n").unwrap();
        s.storage = StorageUsage::load(&dir, manifest.storage_limits()).unwrap();
        for i in 0..65536 {
            storage::Host::set(&mut s, format!("k{i}"), Vec::new()).unwrap();
        }
        // Real zero-byte files still consume keys, including after a reload.
        s.storage = StorageUsage::load(&dir, manifest.storage_limits()).unwrap();
        assert!(
            storage::Host::set(&mut s, "overflow".into(), Vec::new())
                .unwrap_err()
                .contains("65536 keys")
        );
        storage::Host::set(&mut s, "k0".into(), b"replaced".to_vec()).unwrap();
        assert_eq!(
            storage::Host::get(&mut s, "k0".into()).as_deref(),
            Some(b"replaced".as_slice())
        );
        storage::Host::delete(&mut s, "k1".into());
        storage::Host::delete(&mut s, "k1".into());
        storage::Host::set(&mut s, "overflow".into(), Vec::new()).unwrap();
        assert!(dir.join("overflow").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_storage_write_keeps_the_old_value_and_accounting() {
        let mut s = super::entity_tests::state();
        let dir =
            std::env::temp_dir().join(format!("horizon-storage-failure-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        s.data_dir = dir.clone();
        s.storage.quota = 3;
        storage::Host::set(&mut s, "key".into(), b"old".to_vec()).unwrap();
        // A directory at the staging path forces a real write failure.
        std::fs::create_dir(dir.join("$pending")).unwrap();
        assert!(storage::Host::set(&mut s, "key".into(), b"x".to_vec()).is_err());
        std::fs::remove_dir(dir.join("$pending")).unwrap();
        assert_eq!(
            storage::Host::get(&mut s, "key".into()).as_deref(),
            Some(b"old".as_slice())
        );
        assert!(storage::Host::set(&mut s, "extra".into(), vec![1]).is_err());
        storage::Host::delete(&mut s, "key".into());
        storage::Host::set(&mut s, "extra".into(), vec![1, 2, 3]).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod entity_tests {
    use super::screens_host::screens;
    use super::*;

    pub(super) fn state() -> State {
        State {
            call_budget: budget::CallBudget::default(),
            player_world: Default::default(),
            name: "Mob Orders".into(),
            id: "mob_orders".into(),
            snapshot: Arc::new(Snapshot::default()),
            out: Default::default(),
            panel: None,
            ui: UiState::default(),
            container: ContainerData::default(),
            incoming_filter: false,
            client_chat_allowed: false,
            client_chat_sends: client_chat_host::ChatRate::new(4.0),
            client_chat_commands: client_chat_host::ChatRate::new(1.0),
            client_hud_allowed: false,
            screens_allowed: false,
            client_render_stages_allowed: false,
            render_stages: Default::default(),
            screen_calls: 0,
            hud: Default::default(),
            sound_bindings: None,
            tooltip_hook: false,
            http: http_host::HttpState::new(Vec::new()),
            shapes: Vec::new(),
            world_lines: ModWorldLines::default(),
            corner: None,
            zoom: None,
            minimap: None,
            far_terrain: None,
            input: InputState::default(),
            browser: BrowserState::default(),
            browser_ext: BrowserExtState::default(),
            data_dir: PathBuf::new(),
            storage: StorageUsage::default(),
            see_through: Default::default(),
            storage_budget: STORAGE_WRITE_BUDGET,
            item_spawn_budget: (None, 0),
            break_budget: (None, 0),
            mod_command_budget: (None, 0),
            behaviour: Default::default(),
            uses: (false, false),
            use_budget: Default::default(),
            channel_budget: (None, 0),
            packet_names: Default::default(),
            packet_subscriptions: Default::default(),
            packet_schemas: Default::default(),
            messaging_callback: None,
            messaging_outgoing: None,
            messaging_outgoing_budget: (None, 0),
            channel_receive_budget: (None, 0),
            channel_callback: None,
            messaging_schema_version: 1,
            messaging_raw_subscriptions: Default::default(),
            messaging_ext_callback: None,
            messaging_action_callback: None,
            messaging_action_budget: Default::default(),
            active_action: None,
            atmosphere: Default::default(),
            client_fx: Default::default(),
            client_render_registry: Default::default(),
            client_extras: Default::default(),
            register_extra: Default::default(),
            pick_item_enabled: None,
            pick_item_budget: Default::default(),
            pick_components: None,
            wearables_allowed: false,
            wearables: Default::default(),
            wearables_path: PathBuf::new(),
            wearables_budget: (None, 0),
            wearables_overrun: false,
            server: false,
            death_drops: false,
            lifecycle: (false, false, false, false),
            attachments: AttachmentStore::default(),
            shared_attachments: Default::default(),
            shared_budget: (None, 0),
            shared_events: Vec::new(),
            shared_allowed: false,
            entity_ai: entity_ai_host::EntityAiState::new(false),
            server_state_allowed: false,
            server_state_subscriptions: (false, false, false),
            server_state_budget: Default::default(),
            server_state_score_budget: (None, 0),
            server_state_scores: Vec::new(),
            server_use_allowed: false,
            world_events_enabled: None,
            world_misc_enabled: None,
            world_misc_budget: (None, 0),
            world_misc_veto_budget: (None, 0),
            world_misc_families: Default::default(),
            world_events_budget: (None, 0),
            mob_lifecycle_budgets: [(None, 0); server_mob_lifecycle::MOB_LIFECYCLE_KINDS],
            extra_events_enabled: None,
            extra_events_budget: [(None, 0); 4],
            player_extra_enabled: None,
            player_extra_observe_budget: Default::default(),
            player_extra_veto_budget: Default::default(),
            client_screen_input_noisy_budget: Default::default(),
            client_screen_input_veto_budget: Default::default(),
            living_extra_enabled: None,
            living_extra_budget: Default::default(),
            world_extra_enabled: None,
            world_extra_budget: Default::default(),
            data_sync_enabled: None,
            entity_control: None,
            bags_enabled: false,
            bag_budget: Default::default(),
            data_map_calls: Default::default(),
            data_sync_observe_budget: Default::default(),
            data_sync_modify_budget: Default::default(),
            server_use_subscriptions: (false, false, false),
            server_use_budget: Default::default(),
            living_allowed: false,
            living_subscriptions: living_host::LivingConfig::default(),
            living_budget: Default::default(),
            entity_travel_attack_allowed: false,
            entity_travel_attack_subscriptions: Default::default(),
            entity_travel_attack_budget: Default::default(),
            entity_travel_attack_players: Default::default(),
            entity_travel_attack_registry: Default::default(),
            server_block_ticks_allowed: false,
            server_block_tick_watches: Vec::new(),
            server_block_tick_subscriptions: (false, false, false),
            server_block_tick_observations: Default::default(),
            server_block_tick_budget: Default::default(),
            server_block_tick_reschedules: Vec::new(),
            server_block_tick_reschedule_budget: Default::default(),
            machine_watches: Vec::new(),
            machine_cursor: 0,
            net_calls: Default::default(),
            net_allowed: false,
            in_request: false,
            request_budget: (None, 0),
            incoming_budget: (None, 0),
            net_names: Vec::new(),
            net_budget: (None, 0),
            worldgen: Default::default(),
            worldgen_allowed: false,
            worldgen_budget: (None, 0),
            energy_budget: (None, 0),
            fluid_budget: (None, 0),
            fluid_ledger: Default::default(),
            lookup: Default::default(),
            displays: Default::default(),
            registries: Default::default(),
            registry_edits: Default::default(),
            registry_edit_allowed: false,
            registry_edit_budget: (None, 0),
            registrations: Default::default(),
            registration_allowed: false,
            registration_budget: (None, 0),
            advancement_budget: (None, 0),
            registry_budget: (None, 0),
            block_entity_budget: (None, 0),
            text_budget: (None, 0),
            block_entity_cursor: 0,
            block_entity_models: Default::default(),
            block_entity_animations: Default::default(),
            loot_edits: Default::default(),
            loot_orders: Default::default(),
            loot_generation: 0,
            loot_budget: (None, 0),
            attribute_budget: (None, 0),
            energy_ledger: Default::default(),
            storage_move_budget: (None, 0),
            machines: Default::default(),
            limits: StoreLimitsBuilder::new().build(),
            world: WorldSlot::default(),
            inventories: InventoriesSlot::default(),
            canvas: canvas_host::CanvasState::new(Default::default()),
            client_world: Default::default(),
            entity_calls: Default::default(),
            changes_backlog: Default::default(),
        }
    }

    #[test]
    fn store_limits_bound_tables_memories_and_table_elements() {
        use wasmtime::ResourceLimiter;
        let mut limits = store_limits();
        assert_eq!(limits.instances(), 16);
        assert_eq!(limits.tables(), TABLES);
        assert_eq!(limits.memories(), MEMORIES);
        assert!(limits.memory_growing(0, MEMORY, None).unwrap());
        assert!(!limits.memory_growing(0, MEMORY + 65536, None).unwrap());
        assert!(limits.table_growing(0, TABLE_ELEMENTS, None).unwrap());
        assert!(!limits.table_growing(0, TABLE_ELEMENTS + 1, None).unwrap());
    }

    #[test]
    fn outbox_releases_accounted_bytes_on_removal() {
        let big = || Output::Channel {
            mod_id: "m".into(),
            player: None,
            name: "n".into(),
            data: vec![0; OUTPUT_BUDGET / 2 + 1024],
        };
        // clear
        let mut out = Outbox::default();
        out.push(big());
        out.clear();
        assert!(out.is_empty());
        out.push(big());
        assert_eq!(out.len(), 1);
        assert!(out.check().is_ok());
        // pop
        let mut out = Outbox::default();
        out.push(big());
        assert!(out.pop().is_some());
        out.push(big());
        assert_eq!(out.len(), 1);
        assert!(out.check().is_ok());
        // drain_from
        let mut out = Outbox::default();
        out.push(big());
        assert_eq!(out.drain_from(0).len(), 1);
        out.push(big());
        assert_eq!(out.len(), 1);
        assert!(out.check().is_ok());
        // append_to
        let mut out = Outbox::default();
        out.push(big());
        let mut dest = Vec::new();
        out.append_to(&mut dest);
        assert_eq!(dest.len(), 1);
        out.push(big());
        assert_eq!(out.len(), 1);
        assert!(out.check().is_ok());
        // absorb releases the other outbox's bytes too
        let mut from = Outbox::default();
        let mut into = Outbox::default();
        from.push(big());
        into.absorb(&mut from);
        assert!(from.is_empty());
        from.push(big());
        assert_eq!(from.len(), 1);
        assert!(from.check().is_ok());
    }

    #[test]
    fn call_checkpoints_roll_back_energy_and_inventories() {
        struct Counted(u32);
        impl PlayerInventories for Counted {
            fn take_item(&mut self, _: &str, _: &str, count: u32) -> Result<u32, String> {
                let taken = count.min(self.0);
                self.0 -= taken;
                Ok(taken)
            }
            fn give_item(&mut self, _: &str, _: &str, count: u32) -> Result<(), String> {
                self.0 += count;
                Ok(())
            }
            fn snapshot(&self) -> Option<Box<dyn std::any::Any + Send>> {
                Some(Box::new(self.0))
            }
            fn restore(&mut self, snapshot: Box<dyn std::any::Any + Send>) {
                if let Ok(count) = snapshot.downcast::<u32>() {
                    self.0 = *count;
                }
            }
        }
        let mut mods = Mods::default();
        *mods.inventories.lock().unwrap() = Some(Box::new(Counted(5)));
        let key = ("minecraft:overworld".to_string(), 0, 64, 0);
        mods.energy_ledger.lock().unwrap().tick = 7;
        mods.energy_ledger
            .lock()
            .unwrap()
            .deltas
            .insert(key.clone(), 4);
        let checkpoints = CallCheckpoints::capture(&mods);
        // What the trapping call changed.
        mods.energy_ledger.lock().unwrap().deltas.insert(key.clone(), 99);
        mods.inventories
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .give_item("alice", "minecraft:beef", 3)
            .unwrap();
        checkpoints.rollback(&mut mods);
        assert_eq!(mods.energy_ledger.lock().unwrap().deltas.get(&key), Some(&4));
        let mut snapshot = mods.inventories.lock().unwrap();
        let inventories = snapshot.as_mut().unwrap();
        assert_eq!(inventories.take_item("alice", "minecraft:beef", 99).unwrap(), 5);
    }

    #[test]
    fn stop_entry_clears_lookup_and_marks_failed() {
        let manifest =
            Manifest::parse("id='m'\nname='M'\nversion='1'\napi='0.3'\nside='server'\n")
                .unwrap();
        let mut mods = Mods::default();
        mods.entries.push(Entry {
            path: PathBuf::from("m.hmod"),
            manifest: Some(manifest),
            status: Status::Running,
            cost: Duration::ZERO,
            last_fuel: 0,
            run: None,
            modified: None,
        });
        let key = ("block".to_string(), "minecraft:chest".to_string(), "a:b".to_string());
        mods.lookup
            .lock()
            .unwrap()
            .insert(key.clone(), ("m".to_string(), "chest".to_string()));
        mods.stop_entry(0, "boom".into());
        assert!(mods.lookup.lock().unwrap().get(&key).is_none());
        assert_eq!(mods.entries[0].status, Status::Failed("boom".into()));
        assert_eq!(
            mods.out,
            [Output::Stopped {
                name: "M".into(),
                reason: "boom".into()
            }]
        );
    }

    #[test]
    fn stop_entry_clears_server_registrations_and_entity_registry() {
        let manifest =
            Manifest::parse("id='m'\nname='M'\nversion='1'\napi='0.3'\nside='server'\n")
                .unwrap();
        let mut mods = Mods::default();
        mods.entries.push(Entry {
            path: PathBuf::from("m.hmod"),
            manifest: Some(manifest),
            status: Status::Running,
            cost: Duration::ZERO,
            last_fuel: 0,
            run: None,
            modified: None,
        });
        mods.registrations
            .lock()
            .unwrap()
            .seed_for_test("m", "m:entry");
        mods.entity_travel_attack_registry
            .lock()
            .unwrap()
            .seed_for_test("m", "m:role");
        assert!(!mods.server_registration_snapshot().is_empty());
        assert!(mods.take_entity_registrations().is_some_and(|r| !r.0.is_empty()));
        mods.stop_entry(0, "boom".into());
        assert!(mods.server_registration_snapshot().is_empty());
        assert!(
            mods.take_entity_registrations()
                .is_some_and(|r| r.0.is_empty())
        );
    }

    #[test]
    fn block_tick_reschedule_requires_the_server_capability_before_validation() {
        use server_block_ticks_bindings::horizon::mods::server_block_ticks::Host;

        let mut state = state();
        assert_eq!(
            Host::reschedule(&mut state, ("minecraft:overworld".into(), 0, 0, 0), 0),
            Err("server-block-ticks capability required on server".into())
        );
        state.server = true;
        state.server_block_ticks_allowed = true;
        assert_eq!(
            Host::reschedule(&mut state, ("minecraft:overworld".into(), 0, 0, 0), 0),
            Err("delay must be 1..=72000".into())
        );
    }

    #[test]
    fn chat_prefill_is_bounded_and_drained_after_screen_requests() {
        let mut s = state();
        chat::Host::open(&mut s, "first".into());
        chat::Host::open(&mut s, "é".repeat(257));
        assert!(s.out.is_empty());
        s.ui.open = true;
        s.ui.drain(7, &mut s.out);
        assert_eq!(
            s.out,
            [
                Output::OpenScreen { owner: 7 },
                Output::OpenChat {
                    owner: 7,
                    text: "é".repeat(256)
                }
            ]
        );
        s.out.clear();
        s.ui.drain(7, &mut s.out);
        assert!(s.out.is_empty());
    }

    #[test]
    fn entity_raycast_respects_distance_blocks_and_live_snapshot() {
        let mut s = state();
        assert!(game::Host::raycast_entity(&mut s, 64.0).is_none());
        let snapshot = Arc::make_mut(&mut s.snapshot);
        snapshot.view_entity = Some((
            4.0,
            EntityHit {
                kind: "ruby:golem".into(),
                name: "Ruby Golem".into(),
                health: 37.5,
                max_health: 80.0,
                x: 0.0,
                y: 64.0,
                z: 4.0,
            },
        ));
        for distance in [-1.0, 3.9, f32::NAN] {
            assert!(game::Host::raycast_entity(&mut s, distance).is_none());
        }
        let hit = game::Host::raycast_entity(&mut s, 4.0).unwrap();
        assert_eq!((hit.health, hit.max_health), (37.5, 80.0));
        Arc::make_mut(&mut s.snapshot).view_hit = Some((
            3.0,
            Hit {
                block_x: 0,
                block_y: 64,
                block_z: 3,
                x: 0.0,
                y: 64.0,
                z: 3.0,
                block: "minecraft:stone".into(),
            },
        ));
        assert!(game::Host::raycast_entity(&mut s, 64.0).is_none());
        assert!(game::Host::raycast(&mut s, 64.0).is_some());
        let snapshot = Arc::make_mut(&mut s.snapshot);
        snapshot.view_hit = None;
        snapshot.view_entity.as_mut().unwrap().1.health = 12.0;
        assert_eq!(
            game::Host::raycast_entity(&mut s, 64.0).unwrap().health,
            12.0
        );
        Arc::make_mut(&mut s.snapshot)
            .view_entity
            .as_mut()
            .unwrap()
            .0 = RAYCAST_MAX + 1.0;
        assert!(game::Host::raycast_entity(&mut s, f32::INFINITY).is_none());
    }

    #[test]
    fn mod_quiet_commands_limit_each_call_and_share_a_tick_budget_across_hooks() {
        let mut s = state();
        let lines = vec!["beacon 4".to_owned(); 100];
        for _ in 0..4 {
            command::Host::run_mod_quiet(&mut s, lines.clone());
            let out = std::mem::take(&mut s.out); // the host drains between hooks
            assert!(
                matches!(&out[..],[Output::ModQuietCommands {mod_id,lines}] if mod_id == "mob_orders" && lines.len()==16)
            );
        }
        command::Host::run_mod_quiet(&mut s, lines.clone());
        assert!(s.out.is_empty());
        command::Host::run_quiet(&mut s, lines.clone());
        assert!(matches!(&s.out[..],[Output::QuietCommands {lines,..}] if lines.len()==100));
        s.out.clear();
        Arc::make_mut(&mut s.snapshot).tick += 1;
        command::Host::run_mod_quiet(&mut s, vec!["🌲".repeat(300)]);
        assert!(
            matches!(&s.out[..],[Output::ModQuietCommands {lines,..}] if lines[0].chars().count()==256)
        );
        let mut other = state();
        command::Host::run_mod_quiet(&mut other, lines);
        assert!(!other.out.is_empty());
    }

    #[test]
    fn api50_pre_level_50_components_still_link() {
        older_components_still_link(50);
    }

    #[test]

    fn legacy_and_server_state_server_worlds_instantiate() {
        use wit_parser::{ManglingAndAbi, Resolve};

        for world_name in [
            "horizon-server-mod",
            "server-state-mod",
            "server-use-mod",
            "wearables-mod",
        ] {
            let mut resolve = Resolve::default();
            let package = resolve
                .push_str(
                    "horizon.wit",
                    include_str!("../../horizon-mod-sdk/wit/horizon.wit"),
                )
                .unwrap();
            let world = resolve.select_world(&[package], Some(world_name)).unwrap();
            let mut module =
                wit_component::dummy_module(&resolve, world, ManglingAndAbi::Standard32);
            wit_component::embed_component_metadata(
                &mut module,
                &resolve,
                world,
                wit_component::StringEncoding::UTF8,
            )
            .unwrap();
            let wasm = wit_component::ComponentEncoder::default()
                .module(&module)
                .unwrap()
                .encode()
                .unwrap();
            let cache = engine::Cache::new(LimitMode::Fuel);
            let engine::Compiled {
                engine,
                linker,
                component,
            } = cache.compile_env(&wasm).unwrap();
            let mut store = Store::new(engine, state());
            LimitMode::Fuel.start(&mut store, FUEL_INIT).unwrap();
            let instance = linker.instantiate(&mut store, &component).unwrap();
            HorizonServerMod::new(&mut store, &instance).unwrap();
        }
    }

    #[test]

    fn api74_pre_audio_browser_mod_still_links() {
        older_components_still_link(75);
    }

    #[test]
    fn api82_pre_http_send_components_still_link() {
        older_components_still_link(82);
    }

    #[test]
    fn api83_pre_screens_components_still_link() {
        older_components_still_link(83);
    }

    #[test]
    fn api83_screens_snapshot_is_bounded_and_mutations_are_budgeted() {
        let mut s = state();
        let widget = |id, kind, label: &str, enabled| ScreenWidget {
            id,
            kind,
            label: label.into(),
            enabled,
            selected: matches!(kind, ScreenWidgetKind::Tab) && id == 4,
            x: 10.0,
            y: 20.0,
            width: 200.0,
            height: 20.0,
        };
        let mut widgets = vec![
            widget(0, ScreenWidgetKind::Button, &"label".repeat(100), true),
            widget(1, ScreenWidgetKind::Slider, "Volume", true),
            widget(2, ScreenWidgetKind::Button, "Disabled", false),
            widget(3, ScreenWidgetKind::Row, "World", true),
            widget(4, ScreenWidgetKind::Tab, "Tab", true),
            widget(5, ScreenWidgetKind::Field, "Name", true),
            widget(6, ScreenWidgetKind::Slot, "Slot", true),
        ];
        while widgets.len() < 70 {
            widgets.push(widget(
                widgets.len() as u32,
                ScreenWidgetKind::Button,
                "x",
                true,
            ));
        }
        s.snapshot = Arc::new(Snapshot {
            screen: Some(ScreenSnapshot {
                id: "s".repeat(100),
                title: "t".repeat(300),
                widgets,
            }),
            ..Snapshot::default()
        });

        // Capability denied and server mods see and change nothing.
        assert!(screens::Host::current(&mut s).is_none());
        assert!(!screens::Host::press(&mut s, 0));
        assert!(!screens::Host::close(&mut s));
        assert!(s.out.is_empty());
        s.screens_allowed = true;
        s.server = true;
        assert!(screens::Host::current(&mut s).is_none());
        assert!(!screens::Host::press(&mut s, 0));
        s.server = false;

        let screen = screens::Host::current(&mut s).expect("the open screen");
        assert_eq!(screen.id.chars().count(), 64);
        assert_eq!(screen.title.chars().count(), 256);
        assert_eq!(screen.widgets.len(), SCREEN_WIDGETS);
        assert_eq!(screen.widgets[0].label.chars().count(), 256);
        assert_eq!(screen.widgets[4].kind, screens::WidgetKind::Tab);
        assert!(screen.widgets[4].selected);

        // Only enabled clickable widgets queue an output.
        for id in [1, 2, 5, 6, 99] {
            assert!(!screens::Host::press(&mut s, id), "widget {id}");
            assert!(s.out.is_empty());
        }
        assert!(screens::Host::press(&mut s, 0));
        assert!(screens::Host::press(&mut s, 3));
        assert!(screens::Host::press(&mut s, 4));
        assert!(screens::Host::close(&mut s));
        assert_eq!(
            s.out,
            [
                Output::ScreenPress {
                    mod_id: s.id.clone(),
                    screen: "s".repeat(64),
                    widget: 0
                },
                Output::ScreenPress {
                    mod_id: s.id.clone(),
                    screen: "s".repeat(64),
                    widget: 3
                },
                Output::ScreenPress {
                    mod_id: s.id.clone(),
                    screen: "s".repeat(64),
                    widget: 4
                },
                Output::ScreenClose {
                    mod_id: s.id.clone(),
                    screen: "s".repeat(64)
                },
            ]
        );
        // 4 mutations spent; only 12 more queue this call, then the cap refuses.
        s.out.clear();
        for _ in 0..20 {
            let _ = screens::Host::press(&mut s, 0);
        }
        assert_eq!(s.out.len(), 12);
        assert!(!screens::Host::close(&mut s));

        // No open screen: none returned and nothing queued.
        s.snapshot = Arc::new(Snapshot::default());
        s.screen_calls = 0;
        s.out.clear();
        assert!(screens::Host::current(&mut s).is_none());
        assert!(!screens::Host::press(&mut s, 0));
        assert!(!screens::Host::close(&mut s));
        assert!(s.out.is_empty());
    }

    #[test]
    fn api84_pre_client_fx_additive_functions_still_link() {
        use wit_parser::{ManglingAndAbi, Resolve, WorldItem};
        let mut resolve = Resolve::default();
        let package = resolve
            .push_str(
                "horizon.wit",
                include_str!("../../horizon-mod-sdk/wit/horizon.wit"),
            )
            .unwrap();
        for (_, interface) in resolve.interfaces.iter_mut() {
            let prefix = interface.name.clone().unwrap_or_default();
            interface.functions.retain(|name, _| {
                crate::api_level::level_of(&format!("{prefix}.{name}")).is_none_or(|l| l < 84)
            });
        }
        let world = resolve
            .select_world(&[package], Some("horizon-ui-mod"))
            .unwrap();
        resolve.worlds[world].exports.clear();
        let interfaces = &resolve.interfaces;
        resolve.worlds[world].imports.retain(|_, item| {
            matches!(item, WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-fx"))
        });
        let mut module = wit_component::dummy_module(&resolve, world, ManglingAndAbi::Standard32);
        wit_component::embed_component_metadata(
            &mut module,
            &resolve,
            world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        let wasm = wit_component::ComponentEncoder::default()
            .module(&module)
            .unwrap()
            .encode()
            .unwrap();
        // The old client-fx import carries only the five API 76 functions.
        assert!(
            crate::api_level::needed(
                crate::api_level::imports(&wasm)
                    .unwrap()
                    .iter()
                    .map(String::as_str)
            )
            .0 < 84
        );
        let cache = engine::Cache::new(LimitMode::Fuel);
        let engine::Compiled {
            engine,
            linker,
            component,
        } = cache.compile_env(&wasm).unwrap();
        let mut store = Store::new(engine, state());
        LimitMode::Fuel.start(&mut store, FUEL_INIT).unwrap();
        linker.instantiate(&mut store, &component).unwrap();
    }

    #[test]
    fn api49_pre_level_49_components_still_link() {
        older_components_still_link(49);
    }

    #[test]
    fn api47_pre_level_47_components_still_link() {
        older_components_still_link(47);
    }

    #[test]
    fn api46_pre_level_46_components_still_link() {
        older_components_still_link(46);
    }

    #[test]
    fn pre_level_20_components_still_link() {
        older_components_still_link(20);
    }

    #[test]
    fn pre_level_21_components_still_link() {
        older_components_still_link(21);
    }

    fn older_components_still_link(level: u32) {
        use wit_parser::{ManglingAndAbi, Resolve};
        for (world_name, wanted) in [
            // API 55: `input` uses `game`'s item details, so the world imports
            // `game` too.
            ("render-host", &["input", "render", "canvas", "game"][..]),
            ("world-read-host", &["client-world"][..]),
            ("screens-host", &["screens"][..]),
            ("horizon-mod", &["command"][..]),
            (
                "horizon-browser-mod",
                &[
                    "ui",
                    "render",
                    "game",
                    "input",
                    "recipes",
                    "browser",
                    "browser-ext",
                    "canvas",
                    "client-world",
                    "container",
                    "channel",
                    "atmosphere",
                    "http",
                    "log",
                    "chat",
                    "hud",
                    "storage",
                    "command",
                ][..],
            ),
            ("horizon-server-mod", &["world"][..]),
        ] {
            let mut resolve = Resolve::default();
            let package = resolve
                .push_str(
                    "horizon.wit",
                    include_str!("../../horizon-mod-sdk/wit/horizon.wit"),
                )
                .unwrap();
            for (_, interface) in resolve.interfaces.iter_mut() {
                let prefix = interface.name.clone().unwrap_or_default();
                interface.functions.retain(|name, _| {
                    crate::api_level::level_of(&format!("{prefix}.{name}"))
                        .is_none_or(|l| l < level)
                });
            }
            let world = resolve.select_world(&[package], Some(world_name)).unwrap();
            resolve.worlds[world].exports.clear();
            let interfaces = &resolve.interfaces;
            resolve.worlds[world].imports.retain(|_,item| matches!(item,wit_parser::WorldItem::Interface { id,.. } if interfaces[*id].name.as_deref().is_some_and(|n| wanted.contains(&n))));
            let mut module =
                wit_component::dummy_module(&resolve, world, ManglingAndAbi::Standard32);
            wit_component::embed_component_metadata(
                &mut module,
                &resolve,
                world,
                wit_component::StringEncoding::UTF8,
            )
            .unwrap();
            let wasm = wit_component::ComponentEncoder::default()
                .module(&module)
                .unwrap()
                .encode()
                .unwrap();
            assert!(
                crate::api_level::needed(
                    crate::api_level::imports(&wasm)
                        .unwrap()
                        .iter()
                        .map(String::as_str)
                )
                .0 < level
            );
            let cache = engine::Cache::new(LimitMode::Fuel);
            let engine::Compiled {
                engine,
                linker,
                component,
            } = cache.compile_env(&wasm).unwrap();
            let mut store = Store::new(engine, state());
            LimitMode::Fuel.start(&mut store, FUEL_INIT).unwrap();
            linker.instantiate(&mut store, &component).unwrap();
        }
    }

    #[test]
    fn api20_lines_bound_replace_filter_and_clear() {
        let mut s = state();
        let line = WorldLine {
            x1: 1.0,
            y1: 2.0,
            z1: 3.0,
            x2: 4.0,
            y2: 5.0,
            z2: 6.0,
        };
        render::Host::set_world_lines(&mut s, vec![line; 4097], 0xFF112233, 0x80112233);
        assert_eq!(s.world_lines.lines.len(), 4096);
        assert_eq!(
            (s.world_lines.color, s.world_lines.hidden_color),
            (0xFF112233, 0x80112233)
        );
        render::Host::set_world_lines(
            &mut s,
            vec![WorldLine {
                x1: f64::NAN,
                ..line
            }],
            0,
            0,
        );
        assert!(s.world_lines.lines.is_empty());
        render::Host::set_world_lines(&mut s, vec![line], 1, 2);
        render::Host::set_world_lines(&mut s, vec![], 3, 4);
        assert!(s.world_lines.lines.is_empty());
    }

    #[test]
    fn api25_context_validation_is_atomic_and_matches_both_conditions() {
        let mut s = state();
        assert!(input::Host::set_touch_button_context(&mut s, "missing".into(), None).is_err());
        input::Host::register_key(
            &mut s,
            "mount".into(),
            "Mount".into(),
            "key.keyboard.r".into(),
        )
        .unwrap();
        let context = TouchContext {
            riding: vec!["iceandfire:*".into(), "minecraft:horse".into()],
            holding: vec!["minecraft:carrot".into()],
        };
        input::Host::set_touch_button_context(&mut s, "mount".into(), Some(context.clone()))
            .unwrap();
        assert!(context.matches(Some("iceandfire:fire_dragon"), Some("minecraft:carrot")));
        assert!(context.matches(Some("minecraft:horse"), Some("minecraft:carrot")));
        assert!(!context.matches(Some("minecraft:pig"), Some("minecraft:carrot")));
        assert!(!context.matches(None, Some("minecraft:carrot")));
        assert!(!context.matches(Some("minecraft:horse"), Some("minecraft:stick")));
        for bad in [
            "minecraft:",
            "bad",
            "Minecraft:horse",
            "mine*:horse",
            "minecraft:foo*",
            "minecraft:../horse",
            ":*",
            "..:*",
        ] {
            for holding in [false, true] {
                let mut invalid = context.clone();
                if holding {
                    invalid.holding = vec![bad.into()];
                } else {
                    invalid.riding = vec![bad.into()];
                }
                assert!(
                    input::Host::set_touch_button_context(&mut s, "mount".into(), Some(invalid))
                        .is_err(),
                    "{bad}"
                );
                assert_eq!(s.input.keys[0].touch_context.as_ref(), Some(&context));
            }
        }
        for holding in [false, true] {
            let mut boundary = context.clone();
            if holding {
                boundary.holding = vec!["*".into(); 32];
            } else {
                boundary.riding = vec!["*".into(); 32];
            }
            input::Host::set_touch_button_context(&mut s, "mount".into(), Some(boundary.clone()))
                .unwrap();
            if holding {
                boundary.holding.push("*".into());
            } else {
                boundary.riding.push("*".into());
            }
            assert!(
                input::Host::set_touch_button_context(&mut s, "mount".into(), Some(boundary))
                    .is_err()
            );
        }
        let any = TouchContext {
            riding: vec!["*".into()],
            holding: vec!["*".into()],
        };
        assert!(any.matches(Some("minecraft:boat"), Some("anything:item")));
        assert!(!any.matches(Some("minecraft:boat"), None));
        let empty = TouchContext {
            riding: vec![],
            holding: vec![],
        };
        assert!(empty.matches(None, None));
        input::Host::set_touch_button_context(&mut s, "mount".into(), Some(context.clone()))
            .unwrap();
        input::Host::register_key(
            &mut s,
            "mount".into(),
            "Renamed".into(),
            "key.keyboard.t".into(),
        )
        .unwrap();
        assert_eq!(s.input.keys[0].touch_context, Some(context));
        input::Host::set_touch_button_context(&mut s, "mount".into(), None).unwrap();
        assert!(s.input.keys[0].touch_context.is_none());
    }

    #[test]
    fn pre_level_28_components_still_link() {
        older_components_still_link(28);
    }

    #[test]
    fn pre_level_25_components_still_link() {
        older_components_still_link(25);
    }

    /// API 36 adds `world.seed` and `world.top-block`: a level-35 server mod
    /// (no import of either) still links.
    #[test]
    fn pre_level_36_components_still_link() {
        older_components_still_link(36);
    }

    #[test]
    fn api20_touch_buttons_validate_replace_remove_and_deliver_keys() {
        let mut s = state();
        let button = TouchButton {
            label: "🌲éabc".into(),
            icon: Some("minecraft:diamond_pickaxe".into()),
            anchor: RenderCorner::BottomRight,
            dx: 1.0,
            dy: 2.0,
            size: 100.0,
            lit: true,
        };
        assert!(
            input::Host::set_touch_button(&mut s, "mine".into(), Some(button.clone())).is_err()
        );
        for n in 0..5 {
            let name = format!("key{n}");
            input::Host::register_key(&mut s, name.clone(), name.clone(), "key.keyboard.r".into())
                .unwrap();
            assert_eq!(
                input::Host::set_touch_button(&mut s, name, Some(button.clone())).is_ok(),
                n < 4
            );
        }
        assert_eq!(s.input.touch_buttons[0].1.label, "🌲éab");
        assert_eq!(s.input.touch_buttons[0].1.size, 64.0);
        assert_eq!(
            s.input.touch_buttons[0].1.icon.as_deref(),
            Some("minecraft:diamond_pickaxe")
        );
        for id in [
            "diamond_pickaxe",
            "Minecraft:stone",
            "minecraft:../stone",
            "minecraft:",
            "",
        ] {
            assert!(
                input::Host::set_touch_button(
                    &mut s,
                    "key0".into(),
                    Some(TouchButton {
                        icon: Some(id.into()),
                        ..button.clone()
                    })
                )
                .is_err()
            );
            assert_eq!(
                s.input.touch_buttons[0].1.icon.as_deref(),
                Some("minecraft:diamond_pickaxe")
            );
        }
        // Unknown but well-formed ids reach the client, which falls back to the label.
        input::Host::set_touch_button(
            &mut s,
            "key0".into(),
            Some(TouchButton {
                icon: Some("unknown:item".into()),
                ..button.clone()
            }),
        )
        .unwrap();
        assert_eq!(
            s.input.touch_buttons[0].1.icon.as_deref(),
            Some("unknown:item")
        );
        input::Host::set_touch_button(
            &mut s,
            "key0".into(),
            Some(TouchButton {
                size: 1.0,
                icon: None,
                ..button.clone()
            }),
        )
        .unwrap();
        assert_eq!(s.input.touch_buttons[0].1.size, 16.0);
        assert!(s.input.touch_buttons[0].1.icon.is_none());
        assert!(
            input::Host::set_touch_button(
                &mut s,
                "key0".into(),
                Some(TouchButton {
                    dx: f32::NAN,
                    ..button
                })
            )
            .is_err()
        );
        s.input.touch_key("key0", true);
        s.input.touch_key("key0", true);
        input::Host::set_touch_button(&mut s, "key0".into(), None).unwrap();
        assert!(
            matches!(input::Host::poll(&mut s).as_slice(),[InputEvent::KeyDown(n),InputEvent::KeyUp(up)] if n == "key0" && up == n)
        );
        assert!(!input::Host::touch_active(&mut s));
        s.snapshot = Arc::new(Snapshot {
            touch_active: true,
            ..Default::default()
        });
        assert!(input::Host::touch_active(&mut s));
    }

    #[test]
    fn api20_break_requests_validate_atomically_and_budget_spans_hooks() {
        let mut s = state();
        s.snapshot = Arc::new(Snapshot {
            players: vec![ServerPlayer {
                id: "alice".into(),
                name: "Alex".into(),
                x: 0.0,
                y: 64.0,
                z: 0.0,
                dimension: "minecraft:overworld".into(),
                game_mode: GameMode::Survival,
                health: 20.0,
            }],
            tick: 7,
            ..Default::default()
        });
        let options = BreakOptions {
            keep_tool: true,
            drops_at: Some(WorldPoint {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            }),
            exhaustion: 0.25,
        };
        let positions = vec![BlockChangePos { x: 1, y: 64, z: 0 }; 2048];
        assert!(
            mod_world::Host::break_blocks_as(&mut s, "offline".into(), positions.clone(), options)
                .is_err()
        );
        assert!(
            mod_world::Host::break_blocks_as(
                &mut s,
                "alice".into(),
                vec![positions[0]; 2049],
                options
            )
            .is_err()
        );
        assert!(
            mod_world::Host::break_blocks_as(
                &mut s,
                "alice".into(),
                positions.clone(),
                BreakOptions {
                    exhaustion: f32::NAN,
                    ..options
                }
            )
            .is_err()
        );
        assert!(s.out.is_empty());
        for _ in 0..2 {
            mod_world::Host::break_blocks_as(&mut s, "alice".into(), positions.clone(), options)
                .unwrap();
        }
        assert!(
            mod_world::Host::break_blocks_as(&mut s, "alice".into(), vec![positions[0]], options)
                .is_err()
        );
        assert_eq!(s.out.len(), 2);
        assert!(
            matches!(&s.out[0],Output::BreakBlocksAs {mod_id,player,dimension,blocks,options:o} if mod_id == &s.id && player == "alice" && dimension == "minecraft:overworld" && blocks.len()==2048 && o == &options)
        );
        Arc::make_mut(&mut s.snapshot).tick += 1;
        mod_world::Host::break_blocks_as(&mut s, "alice".into(), positions, options).unwrap();
        assert_eq!(s.out.len(), 3);
    }

    #[test]
    fn level_17_canvas_components_still_link() {
        canvas_component_shape_compatibility(false);
    }

    #[test]
    fn changing_canvas_variant_cases_breaks_component_linking() {
        canvas_component_shape_compatibility(true);
    }

    fn canvas_component_shape_compatibility(remove_case: bool) {
        use wit_parser::{ManglingAndAbi, Resolve};
        let mut resolve = Resolve::default();
        let package = resolve
            .push_str(
                "horizon.wit",
                include_str!("../../horizon-mod-sdk/wit/horizon.wit"),
            )
            .unwrap();
        for (_, interface) in resolve.interfaces.iter_mut() {
            if interface.name.as_deref() == Some("render") {
                interface
                    .functions
                    .retain(|name, _| name != "set-world-lines" && name != "hud-bars");
            }
            if interface.name.as_deref() == Some("canvas") {
                interface.functions.retain(|name, _| {
                    !matches!(
                        name.as_str(),
                        "set-placed"
                            | "set-screen-items"
                            | "set-box-items"
                            | "open-canvas-screen"
                            | "set-canvas-screen"
                            | "close-canvas-screen"
                            | "set-box-key"
                    )
                });
            }
        }
        // Model a host that has added a variant case since the guest was
        // compiled. Wasmtime's typed host requires the exact same case set.
        if remove_case {
            let canvas = resolve.packages[package].interfaces["canvas"];
            let shape = resolve.interfaces[canvas].types["shape"];
            let wit_parser::TypeDefKind::Variant(variant) = &mut resolve.types[shape].kind else {
                panic!("canvas.shape must be a variant");
            };
            variant.cases.pop();
        }
        let world = resolve
            .select_world(&[package], Some("render-host"))
            .unwrap();
        resolve.worlds[world].exports.clear();
        let interfaces = &resolve.interfaces;
        resolve.worlds[world].imports.retain(|_, item| matches!(item, wit_parser::WorldItem::Interface { id, .. } if matches!(interfaces[*id].name.as_deref(), Some("canvas" | "render"))));
        let mut module = wit_component::dummy_module(&resolve, world, ManglingAndAbi::Standard32);
        wit_component::embed_component_metadata(
            &mut module,
            &resolve,
            world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        let wasm = wit_component::ComponentEncoder::default()
            .module(&module)
            .unwrap()
            .encode()
            .unwrap();
        let functions = crate::api_level::imports(&wasm).unwrap();
        assert_eq!(
            crate::api_level::needed(functions.iter().map(String::as_str)).0,
            17
        );
        let cache = engine::Cache::new(LimitMode::Fuel);
        let engine::Compiled {
            engine,
            linker,
            component,
        } = cache.compile_env(&wasm).unwrap();
        let mut store = Store::new(engine, state());
        LimitMode::Fuel.start(&mut store, FUEL_INIT).unwrap();
        let result = linker.instantiate(&mut store, &component);
        if remove_case {
            let error = format!("{:#}", result.unwrap_err());
            assert!(
                error.contains("expected variant of 5 cases, found 4 cases"),
                "{error}"
            );
        } else {
            result.unwrap();
        }
    }

    #[test]
    fn pre_level_16_game_components_still_link() {
        use wit_parser::{ManglingAndAbi, Resolve};
        let mut resolve = Resolve::default();
        let package = resolve
            .push_str(
                "horizon.wit",
                include_str!("../../horizon-mod-sdk/wit/horizon.wit"),
            )
            .unwrap();
        for (_, interface) in resolve.interfaces.iter_mut() {
            if interface.name.as_deref() == Some("game") {
                interface.functions.retain(|name, _| {
                    !matches!(
                        name.as_str(),
                        "raycast-entity"
                            | "world-id"
                            | "food-stats"
                            | "food-value"
                            | "objectives"
                            | "scoreboard"
                            | "tab-list"
                            | "wall-clock-ms"
                            | "set-tooltip-hook"
                    )
                });
            }
        }
        let world = resolve
            .select_world(&[package], Some("horizon-mod"))
            .unwrap();
        resolve.worlds[world].exports.clear();
        let interfaces = &resolve.interfaces;
        resolve.worlds[world].imports.retain(|_, item| matches!(item, wit_parser::WorldItem::Interface { id, .. } if interfaces[*id].name.as_deref() == Some("game")));
        let mut module = wit_component::dummy_module(&resolve, world, ManglingAndAbi::Standard32);
        wit_component::embed_component_metadata(
            &mut module,
            &resolve,
            world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        let wasm = wit_component::ComponentEncoder::default()
            .module(&module)
            .unwrap()
            .encode()
            .unwrap();
        let functions = crate::api_level::imports(&wasm).unwrap();
        assert_eq!(
            crate::api_level::needed(functions.iter().map(String::as_str)).0,
            2
        );
        let cache = engine::Cache::new(LimitMode::Fuel);
        let engine::Compiled {
            engine,
            linker,
            component,
        } = cache.compile_env(&wasm).unwrap();
        let mut store = Store::new(engine, state());
        LimitMode::Fuel.start(&mut store, FUEL_INIT).unwrap();
        linker.instantiate(&mut store, &component).unwrap();
    }

    #[test]
    fn inventory_imports_share_mutations_between_mods_and_return_errors() {
        let mut first = state();
        let mut second = state();
        let fixture = crate::testing::InventoryFixture {
            players: [("alice".into(), false), ("creative".into(), true)].into(),
            ..Default::default()
        };
        *first.inventories.lock().unwrap() = Some(Box::new(fixture));
        second.inventories = first.inventories.clone();
        players::Host::give_item(&mut first, "alice".into(), "minecraft:beef".into(), 2).unwrap();
        assert_eq!(
            players::Host::take_item(&mut first, "alice".into(), "minecraft:beef".into(), 1)
                .unwrap(),
            1
        );
        assert_eq!(
            players::Host::take_item(&mut second, "alice".into(), "minecraft:beef".into(), 2)
                .unwrap(),
            1
        );
        assert_eq!(
            players::Host::take_item(&mut first, "alice".into(), "minecraft:beef".into(), 1)
                .unwrap(),
            0
        );
        assert_eq!(
            players::Host::take_item(&mut first, "creative".into(), "minecraft:beef".into(), 50)
                .unwrap(),
            50
        );
        assert!(
            players::Host::take_item(&mut first, "offline".into(), "minecraft:beef".into(), 1)
                .is_err()
        );
        assert!(players::Host::give_item(&mut first, "alice".into(), "bad id".into(), 1).is_err());
        first.inventories.lock().unwrap().take();
        assert!(
            players::Host::take_item(&mut second, "alice".into(), "minecraft:beef".into(), 1)
                .is_err()
        );
    }

    #[test]
    fn explicit_targets_are_checked_against_online_players() {
        let id = "00000000-0000-4000-8000-000000000001";
        let order = EntityOrder::Target(EntityTarget::Player(id.into()));
        assert!(check_order_names(&order, &Snapshot::default()).is_err());
        let snapshot = Snapshot {
            players: vec![ServerPlayer {
                id: id.into(),
                name: "Alex".into(),
                x: 0.0,
                y: 64.0,
                z: 0.0,
                dimension: "minecraft:overworld".into(),
                game_mode: GameMode::Survival,
                health: 20.0,
            }],
            ..Default::default()
        };
        assert!(check_order_names(&order, &snapshot).is_ok());
        assert!(
            check_order_names(
                &EntityOrder::Target(EntityTarget::Player("offline".into())),
                &snapshot
            )
            .is_err()
        );
    }

    #[test]
    fn pre_level_12_server_components_still_link() {
        use wit_parser::{ManglingAndAbi, Resolve, TypeDefKind};
        let wit = include_str!("../../horizon-mod-sdk/wit/horizon.wit");
        let mut resolve = Resolve::default();
        let package = resolve.push_str("horizon.wit", wit).unwrap();
        // Reconstruct the previous imported interfaces: no API-12 functions
        // and the old order variant, including its original mount discriminant.
        for (_, interface) in resolve.interfaces.iter_mut() {
            let additions: &[&str] = match interface.name.as_deref() {
                Some("players") => &["item-uses", "attacks", "add-effect"],
                Some("world") => &["container", "set-container", "place-structure"],
                _ => &[],
            };
            let prefix = interface.name.clone().unwrap_or_default();
            interface.functions.retain(|name, _| {
                !additions.contains(&name.as_str())
                    && crate::api_level::level_of(&format!("{prefix}.{name}"))
                        .is_none_or(|l| l < 12)
            });
        }
        for (_, ty) in resolve.types.iter_mut() {
            if ty.name.as_deref() == Some("order")
                && let TypeDefKind::Variant(variant) = &mut ty.kind
            {
                variant.cases.retain(|case| case.name != "effect");
            }
        }
        let world = resolve
            .select_world(&[package], Some("horizon-server-mod"))
            .unwrap();
        let mut module = wit_component::dummy_module(&resolve, world, ManglingAndAbi::Standard32);
        wit_component::embed_component_metadata(
            &mut module,
            &resolve,
            world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        let wasm = wit_component::ComponentEncoder::default()
            .module(&module)
            .unwrap()
            .encode()
            .unwrap();
        let cache = engine::Cache::new(LimitMode::Fuel);
        let engine::Compiled {
            engine,
            linker,
            component,
        } = cache.compile_env(&wasm).unwrap();
        let mut store = Store::new(engine, state());
        LimitMode::Fuel.start(&mut store, FUEL_INIT).unwrap();
        let instance = linker.instantiate(&mut store, &component).unwrap();
        // Dummy exports trap if called; binding them still checks every old
        // server-events signature against the current generated bindings.
        HorizonServerMod::new(&mut store, &instance).unwrap();
    }

    #[test]
    fn dynamic_orders_decode_case_names_and_preserve_payloads() {
        let record = |fields: Vec<(&str, Val)>| {
            Val::Record(
                fields
                    .into_iter()
                    .map(|(name, value)| (name.into(), value))
                    .collect(),
            )
        };
        let variant =
            |name: &str, payload: Option<Val>| Val::Variant(name.into(), payload.map(Box::new));
        let order = |value| Val::Tuple(vec![Val::U32(7), value]);
        let values = Val::List(vec![
            order(variant(
                "mount",
                Some(record(vec![
                    ("player", Val::String("alice".into())),
                    ("height", Val::Float32(2.0)),
                    ("forward", Val::Float32(-0.5)),
                ])),
            )),
            order(variant("dismount", None)),
            order(variant(
                "set-data",
                Some(Val::List(vec![
                    Val::Tuple(vec![
                        Val::String("owner".into()),
                        Val::Option(Some(Box::new(Val::String("alice".into())))),
                    ]),
                    Val::Tuple(vec![Val::String("old".into()), Val::Option(None)]),
                ])),
            )),
            order(variant(
                "effect",
                Some(record(vec![
                    ("id", Val::String("minecraft:wither".into())),
                    ("seconds", Val::U32(10)),
                    ("amplifier", Val::U8(2)),
                ])),
            )),
            order(variant("target", Some(variant("nearest-player", None)))),
            order(variant("animate", Some(Val::Option(None)))),
        ]);
        let got = decode_orders(&[values]).unwrap();
        assert_eq!(
            got,
            vec![
                (
                    7,
                    EntityOrder::Mount(EntityMount {
                        player: "alice".into(),
                        height: 2.0,
                        forward: -0.5
                    })
                ),
                (7, EntityOrder::Dismount),
                (
                    7,
                    EntityOrder::SetData(vec![
                        ("owner".into(), Some("alice".into())),
                        ("old".into(), None)
                    ])
                ),
                (
                    7,
                    EntityOrder::Effect(EffectChange {
                        id: "minecraft:wither".into(),
                        seconds: 10,
                        amplifier: 2
                    })
                ),
                (7, EntityOrder::Target(EntityTarget::NearestPlayer)),
                (7, EntityOrder::Animate(None)),
            ]
        );
        assert!(decode_orders(&[Val::List(vec![order(variant("unknown", None))])]).is_err());
        assert!(
            decode_orders(&[Val::List(vec![order(variant(
                "heal",
                Some(Val::Float32(f32::NAN))
            ))])])
            .is_err()
        );
        assert!(
            decode_orders(&[Val::List(vec![
                order(variant("halt", None));
                ORDERS_PER_CALL + 1
            ])])
            .is_err()
        );
    }

    #[test]
    fn registry_ids_reject_namespace_and_path_traversal() {
        for bad in [
            ".:template",
            "..:template",
            "minecraft:../template",
            "minecraft:./template",
            "minecraft:a//b",
            "minecraft:a:b",
        ] {
            assert!(!resource_id(bad), "{bad}");
        }
        for good in ["minecraft:igloo/top", "ruby_mod:temple.v2/test-1"] {
            assert!(resource_id(good), "{good}");
        }
    }

    #[test]
    fn player_action_lists_are_ordered_bounded_and_repeatable() {
        let mut state = state();
        for count in [0, 2, 256, 300] {
            let item_uses = (0..count)
                .map(|i| PlayerItemUse {
                    player: i.to_string(),
                    item: "minecraft:stick".into(),
                    hand: "off_hand".into(),
                    sneaking: i % 2 == 0,
                    target: Some(PlayerBlockHit {
                        x: i,
                        y: 64,
                        z: 0,
                        face: "up".into(),
                    }),
                })
                .collect::<Vec<_>>();
            let attacks = (0..count)
                .map(|i| PlayerAttack {
                    player: i.to_string(),
                    item: None,
                    mob: Some(i as u32),
                    target_player: None,
                    damage: i as f32,
                })
                .collect::<Vec<_>>();
            state.snapshot = Arc::new(Snapshot {
                item_uses: item_uses.into(),
                attacks: attacks.into(),
                ..Default::default()
            });
            for _ in 0..2 {
                let uses = players::Host::item_uses(&mut state);
                let attacks = players::Host::attacks(&mut state);
                assert_eq!(
                    uses,
                    state.snapshot.item_uses[..(count as usize).min(PLAYER_ACTIONS)]
                );
                assert_eq!(
                    attacks,
                    state.snapshot.attacks[..(count as usize).min(PLAYER_ACTIONS)]
                );
            }
        }
    }

    #[test]
    fn status_effects_require_registry_ids_online_players_and_safe_durations() {
        let mut state = state();
        state.snapshot = Arc::new(Snapshot {
            players: vec![ServerPlayer {
                id: "alice".into(),
                name: "Alice".into(),
                x: 0.0,
                y: 64.0,
                z: 0.0,
                dimension: "minecraft:overworld".into(),
                game_mode: GameMode::Survival,
                health: 20.0,
            }],
            effect_ids: Arc::new(["minecraft:slowness".into()].into()),
            ..Default::default()
        });
        let effect = |id: &str, seconds| EffectChange {
            id: id.into(),
            seconds,
            amplifier: 255,
        };
        assert!(
            check_order_names(
                &EntityOrder::Effect(effect("minecraft:slowness", 0)),
                &state.snapshot
            )
            .is_ok()
        );
        assert!(
            check_order_names(
                &EntityOrder::Effect(effect("minecraft:unknown", 2)),
                &state.snapshot
            )
            .is_err()
        );
        assert!(
            check_order_names(
                &EntityOrder::Effect(effect("minecraft:slowness", u32::MAX)),
                &state.snapshot
            )
            .is_err()
        );
        assert!(
            players::Host::add_effect(
                &mut state,
                "offline".into(),
                "minecraft:slowness".into(),
                2,
                0
            )
            .is_err()
        );
        assert!(
            players::Host::add_effect(&mut state, "alice".into(), "minecraft:unknown".into(), 2, 0)
                .is_err()
        );
        assert!(state.out.is_empty());
        for seconds in [0, 20] {
            players::Host::add_effect(
                &mut state,
                "alice".into(),
                "minecraft:slowness".into(),
                seconds,
                255,
            )
            .unwrap();
            assert_eq!(
                state.out.last(),
                Some(&Output::PlayerEffect {
                    player: "alice".into(),
                    effect: effect("minecraft:slowness", seconds)
                })
            );
        }
    }

    #[test]
    fn container_and_template_validation_queues_only_valid_changes() {
        struct Templates;
        impl WorldView for Templates {
            fn block(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
                None
            }
            fn biome(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
                None
            }
            fn has_dimension(&self, dimension: &str) -> bool {
                dimension == "minecraft:overworld"
            }
            fn check_state(&self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn container(
                &self,
                _: &str,
                x: i32,
                _: i32,
                _: i32,
            ) -> Option<Vec<Option<ContainerItemStack>>> {
                (x == 0).then(|| vec![None; 3])
            }
            fn check_item_stack(&self, item: &str, count: u32) -> Result<(), String> {
                (item == "minecraft:stick" && (1..=64).contains(&count))
                    .then_some(())
                    .ok_or("invalid stack".into())
            }
            fn check_structure(&self, id: &str) -> Result<(), String> {
                (id == "minecraft:igloo/top")
                    .then_some(())
                    .ok_or("unknown template".into())
            }
        }
        let mut state = state();
        *state.world.lock().unwrap() = Some(Box::new(Templates));
        let dimension = "minecraft:overworld";
        assert_eq!(
            mod_world::Host::container(&mut state, dimension.into(), 0, 64, 0),
            Some(vec![None; 3])
        );
        assert_eq!(
            mod_world::Host::container(&mut state, dimension.into(), 1, 64, 0),
            None
        );
        let stack = |item: &str, count| {
            Some(ContainerItemStack {
                item: item.into(),
                count,
            })
        };
        for slots in [
            vec![None; 2],
            vec![None; CONTAINER_SLOTS + 1],
            vec![stack("unknown:item", 1), None, None],
            vec![stack("minecraft:stick", 0), None, None],
            vec![stack("minecraft:stick", 65), None, None],
        ] {
            assert!(
                mod_world::Host::set_container(&mut state, dimension.into(), 0, 64, 0, slots)
                    .is_err()
            );
        }
        assert!(
            mod_world::Host::set_container(
                &mut state,
                "unknown:dimension".into(),
                0,
                64,
                0,
                vec![None; 3]
            )
            .is_err()
        );
        for (id, rotation) in [
            ("minecraft:igloo/top", 4),
            ("minecraft:unknown", 0),
            ("minecraft:../igloo/top", 0),
            ("minecraft:igloo:top", 0),
        ] {
            assert!(
                mod_world::Host::place_structure(
                    &mut state,
                    dimension.into(),
                    id.into(),
                    0,
                    64,
                    0,
                    rotation,
                    false
                )
                .is_err()
            );
        }
        assert!(state.out.is_empty());
        mod_world::Host::set_container(
            &mut state,
            dimension.into(),
            0,
            64,
            0,
            vec![stack("minecraft:stick", 64), None, None],
        )
        .unwrap();
        // A container placed by this tick's block writes is validated again on apply.
        mod_world::Host::set_container(&mut state, dimension.into(), 1, 64, 0, vec![None; 3])
            .unwrap();
        mod_world::Host::place_structure(
            &mut state,
            dimension.into(),
            "minecraft:igloo/top".into(),
            0,
            64,
            0,
            3,
            true,
        )
        .unwrap();
        assert_eq!(state.out.len(), 3);
    }

    #[test]
    fn interactions_read_the_snapshot_in_order_up_to_256() {
        let mut state = state();
        for count in [0, 2, 256, 300] {
            let clicks: Vec<_> = (0..count)
                .map(|mob| EntityInteraction {
                    player: "01234567-89ab-cdef-0123-456789abcdef".into(),
                    mob,
                    kind: "ruby:golem".into(),
                    item: (mob % 2 == 0).then(|| "minecraft:bone".into()),
                    sneaking: mob % 3 == 0,
                    hand: if mob % 2 == 0 {
                        "main_hand"
                    } else {
                        "off_hand"
                    }
                    .into(),
                })
                .collect();
            state.snapshot = Arc::new(Snapshot {
                interactions: clicks.into(),
                ..Snapshot::default()
            });
            // Every reader sees the same tick; reading does not consume the clicks.
            for _ in 0..2 {
                let got = entities::Host::interactions(&mut state);
                assert_eq!(got.len(), (count as usize).min(256));
                for (click, expected) in got.iter().zip(state.snapshot.interactions.iter()) {
                    assert_eq!(click.player, expected.player);
                    assert_eq!(click.mob, expected.mob);
                    assert_eq!(click.kind, expected.kind);
                    assert_eq!(click.item, expected.item);
                    assert_eq!(click.sneaking, expected.sneaking);
                    assert_eq!(click.hand, expected.hand);
                }
            }
        }
    }

    struct Api15World;
    impl WorldView for Api15World {
        fn check_item_stack(&self, item: &str, count: u32) -> Result<(), String> {
            (item == "minecraft:stick" && (1..=64).contains(&count))
                .then_some(())
                .ok_or("invalid stack".into())
        }
        fn block_has_tag(&self, block: &str, tag: &str) -> bool {
            block == "minecraft:stone" && tag == "minecraft:stone_ore_replaceables"
        }

        fn block(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
            None
        }
        fn biome(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
            None
        }
        fn has_dimension(&self, d: &str) -> bool {
            d == "minecraft:overworld"
        }
        fn check_state(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }
    #[test]
    fn api15_sound_checks_registry_dimension_and_finite_values() {
        let mut s = api15_state();
        *s.world.lock().unwrap() = Some(Box::new(Api15World));
        for (d, name, v, pitch, x) in [
            ("missing", "ruby:roar", 1.0, 1.0, 0.0),
            ("minecraft:overworld", "ruby:missing", 1.0, 1.0, 0.0),
            ("minecraft:overworld", "ruby:roar", -1.0, 1.0, 0.0),
            ("minecraft:overworld", "ruby:roar", 1.0, f32::NAN, 0.0),
            ("minecraft:overworld", "ruby:roar", 1.0, 1.0, f64::INFINITY),
        ] {
            assert!(
                mod_world::Host::play_sound(
                    &mut s,
                    d.into(),
                    point(x, 64.0, 0.0).into(),
                    name.into(),
                    v,
                    pitch
                )
                .is_err()
            );
        }
        assert!(s.out.is_empty());
        for name in ["ruby:roar", "minecraft:entity.zombie.ambient"] {
            mod_world::Host::play_sound(
                &mut s,
                "minecraft:overworld".into(),
                point(0.0, 64.0, 0.0).into(),
                name.into(),
                1.0,
                2.0,
            )
            .unwrap();
        }
        assert_eq!(s.out.len(), 2);
    }

    fn api15_state() -> State {
        let mut s = state();
        let mob = |id, kind: &str| ModEntity {
            id,
            kind: kind.into(),
            dimension: "minecraft:overworld".into(),
            x: 0.0,
            y: 64.0,
            z: 0.0,
            yaw: 0.0,
            health: 20.0,
            max_health: 20.0,
            on_ground: true,
            target: None,
            target_player: false,
            scale: 1.0,
            data: vec![],
            age: 0,
            animation: None,
            texture: None,
            rider: None,
        };
        s.snapshot = Arc::new(Snapshot {
            players: vec![ServerPlayer {
                id: "alice".into(),
                name: "Alice".into(),
                x: 0.0,
                y: 64.0,
                z: 0.0,
                dimension: "minecraft:overworld".into(),
                game_mode: GameMode::Survival,
                health: 20.0,
            }],
            tamable_mobs: vec![2].into(),
            entities: vec![
                mob(1, "ruby:knight"),
                mob(2, "minecraft:horse"),
                mob(3, "minecraft:zombie"),
            ]
            .into(),
            entity_resources: Arc::new(EntityResources {
                sounds: ["ruby:roar".into(), "minecraft:entity.zombie.ambient".into()].into(),
                ..Default::default()
            }),
            ..Default::default()
        });
        s
    }

    #[test]
    fn api15_tame_and_damage_item_validate_before_queueing() {
        let mut s = api15_state();
        for mob in [1, 3, 999] {
            assert!(entities::Host::tame(&mut s, mob, None).is_err());
        }
        assert!(entities::Host::tame(&mut s, 2, Some("bad owner".into())).is_err());
        assert!(
            players::Host::damage_item(&mut s, "offline".into(), "main_hand".into(), 1).is_err()
        );
        assert!(players::Host::damage_item(&mut s, "alice".into(), "head".into(), 1).is_err());
        assert!(s.out.is_empty());
        entities::Host::tame(&mut s, 2, None).unwrap();
        entities::Host::tame(
            &mut s,
            2,
            Some("01234567-89ab-cdef-0123-456789abcdef".into()),
        )
        .unwrap();
        for hand in ["main_hand", "off_hand"] {
            players::Host::damage_item(&mut s, "alice".into(), hand.into(), u32::MAX).unwrap();
        }
        assert_eq!(s.out.len(), 4);
        assert!(matches!(
            &s.out[0],
            Output::Tame {
                mob: 2,
                owner: None
            }
        ));
    }

    #[test]
    fn api15_block_tags_require_a_world_and_use_its_tables() {
        let mut s = api15_state();
        assert!(!mod_world::Host::block_has_tag(
            &mut s,
            "minecraft:stone".into(),
            "minecraft:stone_ore_replaceables".into()
        ));
        *s.world.lock().unwrap() = Some(Box::new(Api15World));
        assert!(mod_world::Host::block_has_tag(
            &mut s,
            "minecraft:stone".into(),
            "minecraft:stone_ore_replaceables".into()
        ));
        assert!(!mod_world::Host::block_has_tag(
            &mut s,
            "missing".into(),
            "minecraft:stone_ore_replaceables".into()
        ));
        assert!(!mod_world::Host::block_has_tag(
            &mut s,
            "minecraft:stone".into(),
            "#minecraft:stone_ore_replaceables".into()
        ));
    }

    #[test]
    fn api15_item_spawns_validate_stacks_and_budget_across_hooks() {
        let mut s = api15_state();
        *s.world.lock().unwrap() = Some(Box::new(Api15World));
        let spawn = |s: &mut State, d: &str, item: &str, count| {
            mod_world::Host::spawn_item(
                s,
                d.into(),
                point(0.0, 64.0, 0.0).into(),
                item.into(),
                count,
            )
        };
        assert!(spawn(&mut s, "missing", "minecraft:stick", 1).is_err());
        for (item, count) in [
            ("missing", 1),
            ("minecraft:stick", 0),
            ("minecraft:stick", 65),
        ] {
            assert!(spawn(&mut s, "minecraft:overworld", item, count).is_err());
        }
        assert!(s.out.is_empty());
        for _ in 0..16 {
            spawn(&mut s, "minecraft:overworld", "minecraft:stick", 64).unwrap();
        }
        // Draining output between hooks must not reset a per-tick budget.
        s.out.clear();
        assert!(spawn(&mut s, "minecraft:overworld", "minecraft:stick", 1).is_err());
        Arc::make_mut(&mut s.snapshot).clock = Some(Clock {
            game_time: 1,
            day_time: 1,
        });
        spawn(&mut s, "minecraft:overworld", "minecraft:stick", 1).unwrap();
        assert_eq!(s.out.len(), 1);
    }
    #[test]
    fn api15_equipment_reads_the_lent_server_inventory() {
        struct Gear;
        impl PlayerInventories for Gear {
            fn take_item(&mut self, _: &str, _: &str, _: u32) -> Result<u32, String> {
                Ok(0)
            }
            fn give_item(&mut self, _: &str, _: &str, _: u32) -> Result<(), String> {
                Ok(())
            }
            fn equipment(&self, p: &str) -> Option<EquipmentSlots> {
                (p == "alice").then(|| EquipmentSlots {
                    head: Some("ruby:helmet".into()),
                    chest: None,
                    legs: None,
                    feet: None,
                    main_hand: None,
                    off_hand: None,
                    hotbar: vec![None; 9],
                })
            }
        }
        let mut s = api15_state();
        assert!(players::Host::equipment(&mut s, "alice".into()).is_none());
        *s.inventories.lock().unwrap() = Some(Box::new(Gear));
        assert_eq!(
            players::Host::equipment(&mut s, "alice".into())
                .unwrap()
                .head
                .as_deref(),
            Some("ruby:helmet")
        );
        assert!(players::Host::equipment(&mut s, "offline".into()).is_none());
        assert!(s.out.is_empty());
    }

    #[test]
    fn api15_effect_push_and_heal_validate_and_include_vanilla_mobs() {
        let mut s = api15_state();
        Arc::make_mut(&mut s.snapshot).effect_ids = Arc::new(["minecraft:poison".into()].into());
        let effect = EffectChange {
            id: "minecraft:poison".into(),
            seconds: 10,
            amplifier: 1,
        };
        assert!(entities::Host::effect(&mut s, 999, effect.clone()).is_err());
        assert!(
            entities::Host::effect(
                &mut s,
                2,
                EffectChange {
                    id: "missing".into(),
                    ..effect.clone()
                }
            )
            .is_err()
        );
        assert!(
            entities::Host::effect(
                &mut s,
                2,
                EffectChange {
                    seconds: u32::MAX,
                    ..effect.clone()
                }
            )
            .is_err()
        );
        assert!(entities::Host::push(&mut s, 999, point(0.0, 0.0, 0.0)).is_err());
        assert!(entities::Host::push(&mut s, 2, point(0.0, f64::NAN, 0.0)).is_err());
        for amount in [-1.0, f32::NAN, 1025.0] {
            assert!(players::Host::heal(&mut s, "alice".into(), amount).is_err());
        }
        assert!(players::Host::heal(&mut s, "offline".into(), 1.0).is_err());
        assert!(s.out.is_empty());
        for mob in [1, 2, 3] {
            entities::Host::effect(&mut s, mob, effect.clone()).unwrap();
            entities::Host::push(&mut s, mob, point(0.0, 1.0, 0.0)).unwrap();
        }
        players::Host::heal(&mut s, "alice".into(), 1024.0).unwrap();
        assert_eq!(s.out.len(), 7);
    }
    #[test]
    fn api15_damage_lists_are_bounded_shared_and_replaced_each_tick() {
        let mut s = api15_state();
        let snapshot = Arc::make_mut(&mut s.snapshot);
        snapshot.hurt_events = (0..300)
            .map(|i| HurtEvent {
                victim: i,
                kind: "ruby:knight".into(),
                attacker_mob: Some(7),
                attacker_player: None,
                amount: 2.0,
            })
            .collect::<Vec<_>>()
            .into();
        snapshot.deaths = (0..300)
            .map(|id| Death {
                id,
                kind: "ruby:knight".into(),
                x: 1.0,
                y: 64.0,
                z: 2.0,
            })
            .collect::<Vec<_>>()
            .into();
        snapshot.player_damage = (0..300)
            .map(|_| PlayerDamage {
                player: "alice".into(),
                amount: 2.0,
                source_kind: "minecraft:arrow".into(),
                attacker_mob: Some(7),
            })
            .collect::<Vec<_>>()
            .into();
        for _ in 0..2 {
            let hurts = entities::Host::hurt_events(&mut s);
            assert_eq!(hurts.len(), 256);
            assert_eq!(hurts[255].victim, 255);
            assert_eq!(hurts[0].attacker_mob, Some(7));
            assert_eq!(entities::Host::deaths(&mut s).len(), 256);
            let damage = players::Host::damage_taken(&mut s);
            assert_eq!(damage.len(), 256);
            assert_eq!(damage[0].source_kind, "minecraft:arrow");
        }
        s.snapshot = Arc::new(Snapshot::default());
        assert!(entities::Host::hurt_events(&mut s).is_empty());
        assert!(entities::Host::deaths(&mut s).is_empty());
        assert!(players::Host::damage_taken(&mut s).is_empty());
    }

    #[test]
    #[cfg(feature = "pack")]
    fn api15_players_and_world_imports_do_not_require_entities_capability() {
        use wit_parser::{ManglingAndAbi, Resolve};
        for interface in ["players", "world"] {
            let mut resolve = Resolve::default();
            let package = resolve
                .push_str(
                    "horizon.wit",
                    include_str!("../../horizon-mod-sdk/wit/horizon.wit"),
                )
                .unwrap();
            let world = resolve
                .select_world(&[package], Some("horizon-server-mod"))
                .unwrap();
            resolve.worlds[world].exports.clear();
            let interfaces = &resolve.interfaces;
            resolve.worlds[world].imports.retain(|_, item| matches!(item, wit_parser::WorldItem::Interface { id, .. } if interfaces[*id].name.as_deref() == Some(interface)));
            let mut module =
                wit_component::dummy_module(&resolve, world, ManglingAndAbi::Standard32);
            wit_component::embed_component_metadata(
                &mut module,
                &resolve,
                world,
                wit_component::StringEncoding::UTF8,
            )
            .unwrap();
            let wasm = wit_component::ComponentEncoder::default()
                .module(&module)
                .unwrap()
                .encode()
                .unwrap();
            let imports = crate::manifest::component_imports(&wasm).unwrap();
            assert!(
                imports
                    .iter()
                    .all(|i| i.starts_with(&format!("horizon:mods/{interface}@"))),
                "{imports:?}"
            );
            let manifest = Manifest::parse(&format!("id = \"api15\"\nname = \"Api15\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\ncapabilities = [\"{interface}\"]\n")).unwrap();
            manifest
                .check_imports(imports.iter().map(String::as_str))
                .unwrap();
        }
    }

    #[test]
    fn api15_strike_validates_before_queueing() {
        let mut s = api15_state();
        let hit = StrikeHit {
            center: point(0.0, 64.0, 0.0),
            radius: 16.0,
            amount: 1024.0,
            fire: 30,
            skip_kinds: vec!["ruby:knight".into()],
            knockback: 0.25,
            credit_player: Some("alice".into()),
        };
        for mob in [2, 999] {
            assert!(entities::Host::strike(&mut s, mob, hit.clone()).is_err());
        }
        for bad in [
            StrikeHit {
                radius: f64::NAN,
                ..hit.clone()
            },
            StrikeHit {
                amount: 1025.0,
                ..hit.clone()
            },
            StrikeHit {
                fire: 31,
                ..hit.clone()
            },
            StrikeHit {
                knockback: f32::INFINITY,
                ..hit.clone()
            },
            StrikeHit {
                skip_kinds: vec!["bad id".into()],
                ..hit.clone()
            },
            StrikeHit {
                credit_player: Some("offline".into()),
                ..hit.clone()
            },
        ] {
            assert!(entities::Host::strike(&mut s, 1, bad).is_err());
        }
        assert!(s.out.is_empty());
        entities::Host::strike(&mut s, 1, hit.clone()).unwrap();
        assert_eq!(s.out, vec![Output::Strike { mob: 1, hit }]);
    }

    #[test]
    fn api15_player_motion_requires_online_finite_bounded_inputs() {
        let mut s = api15_state();
        assert!(
            players::Host::push(&mut s, "offline".into(), point(0.0, 0.0, 0.0).into()).is_err()
        );
        assert!(
            players::Host::push(&mut s, "alice".into(), point(f64::NAN, 0.0, 0.0).into()).is_err()
        );
        assert!(players::Host::push(&mut s, "alice".into(), point(4.1, 0.0, 0.0).into()).is_err());
        assert!(players::Host::knockback(&mut s, "alice".into(), -1.0, 1.0, 0.0).is_err());
        assert!(
            players::Host::knockback(&mut s, "alice".into(), 0.25, f64::INFINITY, 0.0).is_err()
        );
        assert!(s.out.is_empty());
        players::Host::push(&mut s, "alice".into(), point(1.0, 0.5, 0.0).into()).unwrap();
        players::Host::knockback(&mut s, "alice".into(), 0.25, 1.0, 0.0).unwrap();
        assert!(matches!(
            &s.out[..],
            [Output::PlayerPush { .. }, Output::PlayerKnockback { .. }]
        ));
    }

    #[test]
    fn ride_checks_kinds_range_and_loops_and_vehicle_reads_the_snapshot() {
        let mob = |id: u32, kind: &str, x: f64| ModEntity {
            id,
            kind: kind.into(),
            dimension: "minecraft:overworld".into(),
            x,
            y: 64.0,
            z: 0.0,
            yaw: 0.0,
            health: 20.0,
            max_health: 20.0,
            on_ground: true,
            target: None,
            target_player: false,
            scale: 1.0,
            data: vec![],
            age: 0,
            animation: None,
            texture: None,
            rider: None,
        };
        let mut state = state();
        state.snapshot = Arc::new(Snapshot {
            entities: vec![
                mob(1, "ruby:knight", 0.0),
                mob(2, "ruby:horse", 2.0),
                mob(3, "minecraft:horse", 4.0),
                mob(4, "ruby:far", 40.0),
            ]
            .into(),
            // 2 already rides 1: 1 onto 2 would loop.
            vehicles: vec![(2, 1)].into(),
            ..Snapshot::default()
        });
        let ride = |state: &mut State, r, v| entities::Host::ride(state, r, v);
        assert!(ride(&mut state, 1, Some(3)).is_ok());
        assert!(ride(&mut state, 1, None).is_ok());
        assert!(ride(&mut state, 3, Some(2)).is_err(), "a vanilla rider");
        assert!(ride(&mut state, 1, Some(1)).is_err());
        assert!(ride(&mut state, 1, Some(4)).is_err(), "out of range");
        assert!(ride(&mut state, 1, Some(9)).is_err(), "not loaded");
        assert!(ride(&mut state, 1, Some(2)).is_err(), "a loop");
        let queued: Vec<_> = (state.out.iter())
            .filter_map(|o| match o {
                Output::Ride { rider, vehicle } => Some((*rider, *vehicle)),
                _ => None,
            })
            .collect();
        assert_eq!(queued, [(1, Some(3)), (1, None)]);
        assert_eq!(entities::Host::vehicle(&mut state, 2), Some(1));
        assert_eq!(entities::Host::vehicle(&mut state, 1), None);
    }

    #[test]
    fn texture_orders_need_safe_loaded_mod_textures() {
        let name = "ruby:entity/dragon/blue_stage3";
        let order = EntityOrder::Texture(Some(name.into()));
        let snapshot = Snapshot {
            entity_resources: Arc::new(EntityResources {
                textures: [name.to_string()].into(),
                ..EntityResources::default()
            }),
            ..Snapshot::default()
        };
        assert!(check_order(&order).is_ok());
        assert!(check_order_names(&order, &snapshot).is_ok());
        assert!(check_order_names(&order, &Snapshot::default()).is_err());
        assert!(check_order_names(&EntityOrder::Texture(None), &snapshot).is_ok());
        for bad in [
            "",
            "entity/blue",
            "minecraft:entity/pig",
            "ruby:block/blue",
            "ruby:entity/../blue",
            "ruby:entity/",
            "Ruby:entity/blue",
        ] {
            assert!(
                check_order(&EntityOrder::Texture(Some(bad.into()))).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn effects_validate_names_bounds_and_queue_batches_atomically() {
        let sound = |name: &str, volume, pitch| {
            EntityOrder::Sound(EntitySound {
                name: name.into(),
                volume,
                pitch,
            })
        };
        let particles = |name: &str, speed, count| {
            EntityOrder::Particles(EntityParticles {
                name: name.into(),
                at: point(1.0, 64.0, 2.0),
                delta: point(0.5, 0.5, 0.5),
                speed,
                count,
            })
        };
        let roar = sound("ruby:roar", 2.0, 0.5);
        let flame = particles("minecraft:flame", 0.1, 256);
        let mut state = state();
        state.snapshot = Arc::new(Snapshot {
            entities: vec![ModEntity {
                id: 1,
                kind: "ruby:dragon".into(),
                dimension: "minecraft:overworld".into(),
                x: 0.0,
                y: 64.0,
                z: 0.0,
                yaw: 0.0,
                health: 20.0,
                max_health: 20.0,
                on_ground: true,
                target: None,
                target_player: false,
                scale: 1.0,
                data: vec![],
                age: 0,
                animation: None,
                texture: None,
                rider: None,
            }]
            .into(),
            entity_resources: Arc::new(EntityResources {
                sounds: [
                    "ruby:roar".into(),
                    "minecraft:entity.ender_dragon.growl".into(),
                ]
                .into(),
                particles: [("minecraft:flame".into(), 32)].into(),
                ..EntityResources::default()
            }),
            ..Snapshot::default()
        });
        for valid in [
            roar.clone(),
            flame.clone(),
            particles("minecraft:flame", 0.0, 0),
            sound("minecraft:entity.ender_dragon.growl", 0.0, 0.0),
        ] {
            assert!(check_order(&valid).is_ok());
            assert!(check_order_names(&valid, &state.snapshot).is_ok());
        }
        for bad in [
            EntityOrder::Attribute(EntityAttributeChange {
                name: "max_health".into(),
                value: f64::NAN,
            }),
            EntityOrder::Target(EntityTarget::Player("offline".into())),
            EntityOrder::Attribute(EntityAttributeChange {
                name: "not_an_attribute".into(),
                value: 500.0,
            }),
            EntityOrder::Heal(f32::INFINITY),
            sound("ruby:missing", 1.0, 1.0),
            particles("minecraft:missing", 0.0, 1),
            particles("minecraft:dust", 0.0, 1),
            particles("minecraft:dragon_breath", 0.0, 1),
            sound("ruby:roar", f32::NAN, 1.0),
            sound("ruby:roar", 1.0, f32::INFINITY),
            sound("ruby:roar", -1.0, 1.0),
            sound("ruby:roar", 1.0, -1.0),
            particles("minecraft:flame", -1.0, 1),
            particles("minecraft:flame", f32::NAN, 1),
            particles("minecraft:flame", 0.0, 257),
            EntityOrder::Particles(EntityParticles {
                name: "minecraft:flame".into(),
                at: point(f64::NAN, 0.0, 0.0),
                delta: point(0.0, 0.0, 0.0),
                speed: 0.0,
                count: 1,
            }),
            EntityOrder::Particles(EntityParticles {
                name: "minecraft:flame".into(),
                at: point(0.0, 0.0, 0.0),
                delta: point(f64::MAX, 0.0, 0.0),
                speed: 0.0,
                count: 1,
            }),
        ] {
            assert!(
                entities::Host::give_orders(&mut state, vec![(1, roar.clone()), (1, bad)]).is_err()
            );
            assert!(state.out.is_empty());
        }
        entities::Host::give_orders(&mut state, vec![(1, roar), (1, flame)]).unwrap();
        assert!(matches!(&state.out[..], [Output::Orders { orders, .. }] if orders.len() == 2));
    }

    #[test]
    fn world_queries_read_current_rules_and_difficulty() {
        let mut state = state();
        assert_eq!(
            mod_world::Host::game_rule(&mut state, "unknown".into()),
            None
        );
        for (griefing, difficulty) in [("true", "normal"), ("false", "hard")] {
            state.snapshot = Arc::new(Snapshot {
                game_rules: [
                    ("mob_griefing".into(), griefing.into()),
                    ("random_tick_speed".into(), "9".into()),
                ]
                .into(),
                difficulty: difficulty.into(),
                ..Snapshot::default()
            });
            for name in ["mobGriefing", "mob_griefing", "minecraft:mob_griefing"] {
                assert_eq!(
                    mod_world::Host::game_rule(&mut state, name.into()).as_deref(),
                    Some(griefing)
                );
            }
            assert_eq!(
                mod_world::Host::game_rule(&mut state, "random_tick_speed".into()).as_deref(),
                Some("9")
            );
            assert_eq!(mod_world::Host::difficulty(&mut state), difficulty);
        }
    }

    #[test]
    fn time_is_dimension_specific_and_sky_reads_the_lent_world() {
        let mut state = state();
        assert!(!mod_world::Host::time(&mut state, "missing".into()).is_day);
        assert!(!mod_world::Host::can_see_sky(
            &mut state,
            "minecraft:overworld".into(),
            1,
            65,
            -1
        ));
        for day in [true, false] {
            state.snapshot = Arc::new(Snapshot {
                world_times: [
                    (
                        "minecraft:overworld".into(),
                        WorldTime {
                            day_time: 25000,
                            game_time: 100000,
                            is_day: day,
                            raining: !day,
                            thundering: !day,
                        },
                    ),
                    (
                        "minecraft:the_nether".into(),
                        WorldTime {
                            day_time: 25000,
                            game_time: 100000,
                            is_day: false,
                            raining: !day,
                            thundering: false,
                        },
                    ),
                ]
                .into(),
                ..Snapshot::default()
            });
            let time = mod_world::Host::time(&mut state, "minecraft:overworld".into());
            assert_eq!(
                (
                    time.day_time,
                    time.game_time,
                    time.is_day,
                    time.raining,
                    time.thundering
                ),
                (25000, 100000, day, !day, !day)
            );
            assert!(!mod_world::Host::time(&mut state, "minecraft:the_nether".into()).is_day);
            assert_eq!(
                mod_world::Host::time(&mut state, "missing".into()).game_time,
                0
            );
        }
        struct Sky;
        impl WorldView for Sky {
            fn block(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
                None
            }
            fn biome(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
                None
            }
            fn has_dimension(&self, _: &str) -> bool {
                true
            }
            fn check_state(&self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn can_see_sky(&self, dim: &str, x: i32, y: i32, z: i32) -> bool {
                dim == "minecraft:overworld" && [x, y, z] == [1, 65, -1]
            }
        }
        *state.world.lock().unwrap() = Some(Box::new(Sky));
        assert!(mod_world::Host::can_see_sky(
            &mut state,
            "minecraft:overworld".into(),
            1,
            65,
            -1
        ));
        assert!(!mod_world::Host::can_see_sky(
            &mut state,
            "minecraft:the_end".into(),
            1,
            65,
            -1
        ));
        assert!(!mod_world::Host::can_see_sky(
            &mut state,
            "minecraft:overworld".into(),
            1,
            64,
            -1
        ));
    }

    fn point(x: f64, y: f64, z: f64) -> EntityPoint {
        EntityPoint { x, y, z }
    }

    #[test]
    fn attributes_and_heal_validate_names_and_finite_values() {
        let attribute = |name: &str, value| {
            EntityOrder::Attribute(EntityAttributeChange {
                name: name.into(),
                value,
            })
        };
        for name in crate::content::ENTITY_ATTRIBUTES
            .into_iter()
            .filter(|n| !crate::content::TYPE_ONLY_ATTRIBUTES.contains(n))
        {
            for value in [0.0, 500.0, 1024.0] {
                assert!(
                    check_order(&attribute(name, value)).is_ok(),
                    "{name}={value}"
                );
            }
        }
        for name in ["", "scale", "minecraft:max_health", "luck", "unknown"] {
            assert!(check_order(&attribute(name, 10.0)).is_err(), "{name}");
        }
        for value in [-0.1, 1024.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(check_order(&attribute("max_health", value)).is_err());
        }
        for value in [0.0, 1.0, -1.0, f32::MAX] {
            assert!(check_order(&EntityOrder::Heal(value)).is_ok());
        }
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(check_order(&EntityOrder::Heal(value)).is_err());
        }
    }

    #[test]
    fn orders_are_checked_against_their_bounds() {
        let walk = |speed| {
            EntityOrder::WalkTo(EntityWalk {
                to: point(0.0, 64.0, 0.0),
                speed,
            })
        };
        assert!(check_order(&walk(1.0)).is_ok());
        assert!(check_order(&walk(5.0)).is_err());
        let far = EntityOrder::WalkTo(EntityWalk {
            to: point(f64::NAN, 0.0, 0.0),
            speed: 1.0,
        });
        assert!(check_order(&far).is_err());
        assert!(check_order(&EntityOrder::Push(point(0.0, 4.0, -4.0))).is_ok());
        assert!(check_order(&EntityOrder::Push(point(0.0, 4.5, 0.0))).is_err());
        assert!(check_order(&EntityOrder::Animate(Some(String::new()))).is_err());
        assert!(check_order(&EntityOrder::Animate(None)).is_ok());
        let area = |radius, amount, fire| {
            EntityOrder::HurtArea(EntityArea {
                center: point(0.0, 0.0, 0.0),
                radius,
                amount,
                fire,
            })
        };
        assert!(check_order(&area(16.0, 1024.0, 30)).is_ok());
        assert!(check_order(&area(17.0, 1.0, 0)).is_err());
        assert!(check_order(&area(2.0, 2000.0, 0)).is_err());
        assert!(check_order(&area(2.0, 1.0, 31)).is_err());
        assert!(own_kind("ruby:golem") && !own_kind("minecraft:zombie"));
        assert!(check_order(&EntityOrder::Scale(2.0)).is_ok());
        assert!(check_order(&EntityOrder::Scale(20.0)).is_err());
        assert!(check_order(&EntityOrder::Target(EntityTarget::NearestPlayer)).is_ok());
        let data =
            |k: &str, v: Option<&str>| EntityOrder::SetData(vec![(k.into(), v.map(Into::into))]);
        assert!(check_order(&data("stage", Some("3"))).is_ok());
        assert!(check_order(&data("stage", None)).is_ok());
        assert!(check_order(&data("", Some("x"))).is_err());
        assert!(check_order(&data("k", Some(&"x".repeat(1025)))).is_err());
        let many: Vec<(String, Option<String>)> = (0..33).map(|i| (i.to_string(), None)).collect();
        assert!(check_order(&EntityOrder::SetData(many)).is_err());
    }
}
