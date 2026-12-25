//! `horizon-mod.toml`, a mod's manifest, and the `.hmod` file around it.
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    io::Read,
    path::{Path, PathBuf},
};

/// The manifest's file name, beside `mod.wasm`.
pub const MANIFEST: &str = "horizon-mod.toml";
/// The component's file name in a `.hmod` or a mod folder.
pub const WASM: &str = "mod.wasm";
/// The API (WIT package `horizon:mods`) versions this build runs: a mod
/// built for any 0.1.x SDK.
pub const API: &str = "0.1";
/// The manifest `api` lines this build loads. 0.2 is 0.1 plus content:
/// `assets/` and `data/` in the `.hmod`, with blocks, items, creative tabs, mob effects,
/// entity types and menu types declared in `data/<id>/horizon/` (docs/mods.md). Code still links API 0.1.
/// 0.3 is a server mod (experimental): the `horizon-server-mod` world.
pub const APIS: [&str; 3] = [API, "0.2", SERVER_API];
/// The line of server mods, experimental: `side = "server"`.
pub const SERVER_API: &str = "0.3";
/// Namespaces no mod may claim: vanilla's, the convention tags' (mods add
/// to those, docs/mods.md) and the game's own.
const RESERVED_NAMESPACES: [&str; 3] = ["minecraft", "c", "horizon"];
/// A mod's data (capability `storage`), in `horizon-mods/` beside the mods
/// (`find` never mistakes it for a mod: it has no manifest).
pub const STORAGE_DIR: &str = ".horizon-mod-data";
/// The biggest `mod.wasm` a mod may ship.
const MAX_WASM: u64 = 32 << 20;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// `[a-z0-9_]`, 1 to 64 characters: the mod's folder, log and settings key.
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub authors: Vec<String>,
    /// The API line the mod was built for: `0.1`, or `0.2` for content.
    pub api: String,
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    /// Opt-in disk quota in MiB (1..=1024), with up to 65536 keys.
    /// Absent: the legacy 4 MiB / 64 keys. Older hosts reject this field.
    #[serde(default, rename = "storage-mb")]
    pub storage_mb: Option<u16>,
    /// Namespaces besides `id` that the mod's `assets/` and `data/` use, for
    /// a content mod whose files sit under other names than its id (Towns
    /// and Towers ships `kaisyn` and `towns_and_towers`). No two content mods
    /// that are on may share one (`content::clash`).
    #[serde(default)]
    pub namespaces: Vec<String>,
    /// The experimental capabilities the mod opts into (`["ui"]`): each one
    /// it lists in `capabilities` must be named here too, since it may change
    /// in any release (docs/api/stability.md). One no longer experimental is
    /// accepted here, so the manifest keeps loading once it is promoted.
    #[serde(default)]
    pub experimental: Vec<Capability>,
    /// World data packs the mod ships whole under `datapacks/<name>/`
    /// (`api = "0.2"`), offered in Create World > Data Packs. Older hosts
    /// reject this field.
    #[serde(default)]
    pub datapacks: Vec<String>,
    /// API 58: the hosts capability `http` may fetch from (HTTPS only).
    /// Changing this list turns the mod off until the player turns it on again.
    #[serde(default, rename = "http-hosts")]
    pub http_hosts: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// Runs in the player's game only (HUD, keys, chat commands).
    #[default]
    Client,
    /// Runs where the world is simulated (rules, blocks): `api = "0.3"`.
    Server,
    /// Both, and the server tells clients which version it expects.
    Both,
}

/// What a mod may do beyond writing its log. Each is a WIT interface the
/// component imports; the player sees them before turning the mod on.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    GameRead,
    Chat,
    Hud,
    Storage,
    /// Runs vanilla commands as the player, with the player's permissions.
    Command,
    /// New blocks, items and mob effects from the mod's `data/` (API 0.2): no WIT
    /// interface, the game reads them before the world loads.
    Registries,
    /// A screen, settings page and recipe browser panel (interfaces `ui`,
    /// `browser` and `browser-events`; API 72 adds reusable recipe layouts).
    Ui,
    /// Shapes on the HUD and the camera's shake, drawn by the game's own
    /// renderer (interface `render`).
    Render,
    /// The use button on items the mod claims, and its own keys
    /// (interface `input`).
    Input,
    /// The players on the server and messages to them (server mods).
    Players,
    /// Blocks in the server's loaded chunks, and changes to them (server
    /// mods; client mods later, where the game runs the world).
    World,
    /// The recipes and items the game knows, for recipe viewers
    /// (interface `recipes`).
    Recipes,
    /// The mobs on the server, and orders to the content mods' own (server
    /// mods; interface `entities`).
    Entities,
    /// The blocks, biomes and light the player's game has loaded, and the
    /// loaded packs' block table and textures (client mods; interface
    /// `client-world`).
    WorldRead,
    /// Inspect and click the local player's open container screen (experimental).
    Container,
    /// Sandboxed messages between the same mod id on client and server.
    Channel,
    /// Fog and sky colours blended in by the game (client mods; interface
    /// `atmosphere`, API level 33, experimental).
    Atmosphere,
    /// Shared energy storage on content blocks (server mods; interface
    /// `energy`, API level 39, experimental).
    Energy,
    /// API 62: shared fluid tanks on server content blocks (experimental).
    Fluids,
    /// A directory of which mod provides an API for a block, item or entity
    /// (server mods; interface `lookup`, API level 39, experimental).
    Lookup,
    /// Host-managed persistent byte values on game objects (server mods;
    /// interface `attachments`, API level 41, experimental).
    Attachments,
    /// API 63: typed shared persistence and sync across server mods
    /// (interface `shared-attachments`, experimental).
    SharedAttachments,
    /// Cross-mod messages between running server mods (capability `net`,
    /// API level 42, experimental).
    Net,
    /// Deterministic feature sites, newly generated chunks and world-owned
    /// worldgen registrations (capability `worldgen`, API level 43/71/86,
    /// experimental).
    Worldgen,
    /// API 46: mod-owned server displays; experimental and opt-in.
    Bossbars,
    Scoreboard,
    Teams,
    /// API 47: server advancement changes and read-only registry queries.
    Advancements,
    RegistriesRead,
    /// API 49: server mods' own block entity data and ticks.
    BlockEntities,
    /// API 49: a mod's machines break blocks and use items as a player would.
    FakePlayer,
    /// API 50: edits to every roll of loot tables.
    LootTables,
    /// API 50: mob attribute values and the mod's own modifiers.
    EntityAttributes,
    /// API 57, 67 and 82: bounded HTTPS requests to the public hosts listed in
    /// `http-hosts`, with asynchronous GET/POST/PUT, arbitrary methods, safe
    /// redirects, validated headers, optional host-TLS options and chunk
    /// delivery (client mods; interface `http`, experimental).
    Http,

    /// API 66: the player's own chat: send lines and commands as the player
    /// and decide the messages they receive (client mods; interface
    /// `client-chat`, experimental).
    ClientChat,
    /// API 66: layered shapes on the game's heads-up display, in six draw
    /// stages the mod hears per frame (client mods; interface `client-hud`,
    /// experimental).
    ClientHud,
    /// API 67: typed messages over the negotiated channel transport.
    SharedMessaging,
    /// API 68: veto its own advancement and team changes; observe scores.
    ServerState,
    /// API 68: observe and refuse raw server use and attack actions.
    ServerUse,
    /// API 88: observe and veto living-entity combat events.
    Living,
    /// API 90: server-side player item and sleep callbacks.
    ServerPlayerItems,
    /// API 95: server-side mob lifecycle decisions.
    ServerMobLifecycle,
    /// API 97: server-side player misc callbacks.
    ServerPlayerMisc,
    /// API 110: custom click and respawn position events.
    ServerLoaderParity,
    /// API 116: respawn destination, break speed and harvest check events.
    ServerLoaderParityExtra,
    /// API 121: farmland trampling and tool block changes.
    ServerBlockActions,
    /// API 122: hurt, ignite and strike mobs for a player, per-player modifiers
    /// and bonuses, player state and dropped items.
    ServerEntityControl,
    /// API 125: open bag items and move what they hold.
    ServerBags,
    /// API 68: observe watched block ticks and shorten their pending delays.
    ServerBlockTicks,
    /// API 89: synchronous decisions on server world events.
    ServerWorldEvents,
    /// API 96: server chunk, level, loot and growth events.
    ServerWorldMisc,
    /// API 101: additive server gameplay and lifecycle event callbacks.
    ServerExtraEvents,
    /// API 104: additive server player event callbacks.
    ServerPlayerExtra,
    /// Living entity events and vetoes (server mods; API 105).
    ServerLivingExtra,
    /// API 106: server world and block events (explosions, fluid block
    /// placement, portal spawn, level load/unload, potential spawns and
    /// potion brew pre-completion; server mods; interface
    /// `server-world-extra`, experimental).
    ServerWorldExtra,
    /// API 109: server data and network events (datapack sync, data map
    /// type registration, chat message decoration and updated tags; server
    /// mods; interface `server-data-sync`, experimental).
    ServerDataSync,

    /// API 76 and 84: the mod's own particle kinds, host-owned particle
    /// renderers, sounds and per-category mixer gains, made from its pack's
    /// sprite sets and `sounds.json` (client mods; interface `client-fx`,
    /// experimental).
    ClientFx,
    /// API 78: custom entity classes and arbitrary server-side AI goals
    /// (server mods; interface `entity-ai`, experimental).
    EntityAi,
    /// API 79: runtime registry and tag edits owned by the mod
    /// (server mods; interface `registries-edit`, experimental).
    RegistriesEdit,
    /// API 80: host-owned extra equipment slots per player (server mods;
    /// interface `wearables`, experimental).
    Wearables,
    /// API 83: observe and press the open vanilla screen's widgets, or close
    /// it (client mods; interface `screens`, experimental).
    Screens,
    /// API 85: engine render-stage callbacks and world-space and camera-pass
    /// layered drawing (client mods; interface `client-render-stages`,
    /// experimental).
    ClientRenderStages,
    /// Optional client chunk, hotbar scroll and window callbacks (API 102).
    ClientWorldEvents,
    /// Optional client camera, fog, outline, item frame and tooltip callbacks (API 107).
    ClientViewEvents,
    /// API 108: optional client screen, input and HUD layer callbacks.
    ClientScreenInput,
    /// Optional client presentation and movement callbacks (API 91).
    ClientRenderEvents,
    /// API 92: registration-time entries for game tests, loot context params,
    /// recipe properties, cauldron interactions, spawn placements, POI types,
    /// structure conversions, creative-tab contents, pack finders, default
    /// data components and block-entity-type blocks.
    ServerRegistrationEvents,
    /// API 93: declarative client render registrations.
    ClientRenderRegistry,
    /// Optional client render-pipeline callbacks (API 94): frame graph setup,
    /// viewport, debug renderers, picture-in-picture previews, geometry and
    /// section submission, main render target, reload listeners, client
    /// commands and hand/arm item rendering.
    ClientRenderPipeline,
    /// API 98: optional client player-state callbacks (heart type, game type,
    /// pause, resources, recipes, debug flags, camera, effect tooltips,
    /// spectator shaders, toasts and music).
    ClientPlayerState,
    /// API 99: server entity travel, attack, tick and spawn hooks, with custom
    /// villager roles and shared item prototypes.
    ServerEntityTravelAttack,
    /// Client sound engine loads and event bindings (API 100).
    ClientSoundEngine,
    /// F3 debug entries and dimension loading backdrops (client mods;
    /// interface `client-extras`, API 103).
    ClientExtras,
    /// Declarative entity, map decoration and tooltip registrations (client
    /// mods; interface `client-register-extra`, API 111).
    ClientRegisterExtra,
    /// The cancellable pick-item event (server mods; API 111).
    ServerPickItem,
}
impl Capability {
    pub const ALL: [Capability; 75] = [
        Capability::GameRead,
        Capability::Chat,
        Capability::Hud,
        Capability::Storage,
        Capability::Command,
        Capability::Registries,
        Capability::Ui,
        Capability::Render,
        Capability::Input,
        Capability::Players,
        Capability::World,
        Capability::Recipes,
        Capability::Entities,
        Capability::WorldRead,
        Capability::Container,
        Capability::Channel,
        Capability::Atmosphere,
        Capability::Energy,
        Capability::Fluids,
        Capability::Lookup,
        Capability::Attachments,
        Capability::SharedAttachments,
        Capability::Net,
        Capability::Worldgen,
        Capability::Bossbars,
        Capability::Scoreboard,
        Capability::Teams,
        Capability::Advancements,
        Capability::RegistriesRead,
        Capability::BlockEntities,
        Capability::FakePlayer,
        Capability::LootTables,
        Capability::EntityAttributes,
        Capability::Http,
        Capability::ClientChat,
        Capability::ClientHud,
        Capability::SharedMessaging,
        Capability::ServerState,
        Capability::ServerUse,
        Capability::Living,
        Capability::ServerPlayerItems,
        Capability::ServerMobLifecycle,
        Capability::ServerPlayerMisc,
        Capability::ServerLoaderParity,
        Capability::ServerLoaderParityExtra,
        Capability::ServerBlockActions,
        Capability::ServerEntityControl,
        Capability::ServerBags,
        Capability::ServerBlockTicks,
        Capability::ServerWorldEvents,
        Capability::ServerWorldMisc,
        Capability::ServerExtraEvents,
        Capability::ServerLivingExtra,
        Capability::ServerWorldExtra,
        Capability::ServerDataSync,
        Capability::ClientFx,
        Capability::EntityAi,
        Capability::RegistriesEdit,
        Capability::Wearables,
        Capability::Screens,
        Capability::ClientRenderStages,
        Capability::ClientWorldEvents,
        Capability::ClientViewEvents,
        Capability::ClientRenderEvents,
        Capability::ServerRegistrationEvents,
        Capability::ClientRenderRegistry,
        Capability::ClientRenderPipeline,
        Capability::ClientPlayerState,
        Capability::ServerEntityTravelAttack,
        Capability::ClientSoundEngine,
        Capability::ClientExtras,
        Capability::ServerPlayerExtra,
        Capability::ClientScreenInput,
        Capability::ClientRegisterExtra,
        Capability::ServerPickItem,
    ];
    /// Whether a server mod may have it: the others act on a local player.
    /// `shared-messaging` is usable on either side through the explicit
    /// side-validation exception below.
    pub fn on_server(self) -> bool {
        matches!(
            self,
            Capability::Storage
                | Capability::Players
                | Capability::World
                | Capability::Entities
                | Capability::Channel
                | Capability::Fluids
                | Capability::Energy
                | Capability::Lookup
                | Capability::Attachments
                | Capability::SharedAttachments
                | Capability::Net
                | Capability::Worldgen
                | Capability::Bossbars
                | Capability::Scoreboard
                | Capability::Teams
                | Capability::Advancements
                | Capability::RegistriesRead
                | Capability::BlockEntities
                | Capability::FakePlayer
                | Capability::LootTables
                | Capability::EntityAttributes
                | Capability::SharedMessaging
                | Capability::ServerState
                | Capability::ServerUse
                | Capability::Living
                | Capability::ServerPlayerItems
                | Capability::ServerMobLifecycle
                | Capability::ServerPlayerMisc
                | Capability::ServerLoaderParity
                | Capability::ServerLoaderParityExtra
                | Capability::ServerBlockActions
                | Capability::ServerEntityControl
                | Capability::ServerBags
                | Capability::ServerBlockTicks
                | Capability::ServerWorldEvents
                | Capability::ServerWorldMisc
                | Capability::ServerExtraEvents
                | Capability::ServerPlayerExtra
                | Capability::ServerPickItem
                | Capability::ServerLivingExtra
                | Capability::ServerWorldExtra
                | Capability::ServerDataSync
                | Capability::EntityAi
                | Capability::RegistriesEdit
                | Capability::Wearables
                | Capability::ServerRegistrationEvents
                | Capability::ServerEntityTravelAttack
        )
    }
    /// The WIT interface it grants, in `horizon:mods`.
    pub fn interface(self) -> &'static str {
        match self {
            Capability::GameRead => "game",
            Capability::Chat => "chat",
            Capability::Hud => "hud",
            Capability::Storage => "storage",
            Capability::Command => "command",
            Capability::Registries => "registries",
            Capability::Ui => "ui",
            Capability::Render => "render",
            Capability::Input => "input",
            Capability::Players => "players",
            Capability::World => "world",
            Capability::Recipes => "recipes",
            Capability::Entities => "entities",
            Capability::WorldRead => "client-world",
            Capability::Container => "container",
            Capability::Channel => "channel",
            Capability::Atmosphere => "atmosphere",
            Capability::Energy => "energy",
            Capability::Fluids => "fluids",
            Capability::Lookup => "lookup",
            Capability::Attachments => "attachments",
            Capability::SharedAttachments => "shared-attachments",
            Capability::Net => "net",
            Capability::Worldgen => "worldgen",
            Capability::Bossbars => "bossbars",
            Capability::Scoreboard => "scoreboard",
            Capability::Teams => "teams",
            Capability::Advancements => "advancements",
            Capability::RegistriesRead => "registries-read",
            Capability::BlockEntities => "block-entities",
            Capability::FakePlayer => "fake-player",
            Capability::LootTables => "loot-tables",
            Capability::EntityAttributes => "entity-attributes",
            Capability::Http => "http",

            Capability::ClientChat => "client-chat",
            Capability::ClientHud => "client-hud",
            Capability::SharedMessaging => "messaging",
            Capability::ServerState => "server-state",
            Capability::ServerUse => "server-use",
            Capability::Living => "living-hooks",
            Capability::ServerPlayerItems => "server-player-items",
            Capability::ServerMobLifecycle => "server-mob-lifecycle",
            Capability::ServerPlayerMisc => "server-player-misc",
            Capability::ServerLoaderParity => "server-loader-parity",
            Capability::ServerLoaderParityExtra => "server-loader-parity-extra",
            Capability::ServerBlockActions => "server-block-actions",
            Capability::ServerEntityControl => "server-entity-control",
            Capability::ServerBags => "server-bags",
            Capability::ServerBlockTicks => "server-block-ticks",
            Capability::ServerWorldEvents => "server-world-events",
            Capability::ServerWorldMisc => "server-world-misc",
            Capability::ServerExtraEvents => "server-extra-events",
            Capability::ServerPlayerExtra => "server-player-extra",
            Capability::ClientRegisterExtra => "client-register-extra",
            Capability::ServerPickItem => "server-pick-item",
            Capability::ServerLivingExtra => "server-living-extra",
            Capability::ServerWorldExtra => "server-world-extra",
            Capability::ServerDataSync => "server-data-sync",

            Capability::ClientFx => "client-fx",
            Capability::EntityAi => "entity-ai",
            Capability::RegistriesEdit => "registries-edit",
            Capability::Wearables => "wearables",
            Capability::Screens => "screens",
            Capability::ClientRenderStages => "client-render-stages",
            Capability::ClientWorldEvents => "client-world-events",
            Capability::ClientViewEvents => "client-view-events",
            Capability::ClientScreenInput => "client-screen-input",
            Capability::ClientRenderEvents => "client-render-events",
            Capability::ServerRegistrationEvents => "server-registration-events",
            Capability::ClientRenderRegistry => "client-render-registry",
            Capability::ClientRenderPipeline => "client-render-pipeline",
            Capability::ClientPlayerState => "client-player-state",
            Capability::ServerEntityTravelAttack => "server-entity-travel-attack",
            Capability::ClientSoundEngine => "client-sound-engine",
            Capability::ClientExtras => "client-extras",
        }
    }
    /// May change in any release: a mod uses it only with
    /// `experimental = ["<name>"]` in its manifest.
    pub fn is_experimental(self) -> bool {
        matches!(
            self,
            Capability::Ui
                | Capability::Render
                | Capability::Input
                | Capability::Recipes
                | Capability::Entities
                | Capability::WorldRead
                | Capability::Container
                | Capability::Channel
                | Capability::Atmosphere
                | Capability::Fluids
                | Capability::Energy
                | Capability::Lookup
                | Capability::Attachments
                | Capability::SharedAttachments
                | Capability::Net
                | Capability::Worldgen
                | Capability::Bossbars
                | Capability::Scoreboard
                | Capability::Teams
                | Capability::Advancements
                | Capability::RegistriesRead
                | Capability::BlockEntities
                | Capability::FakePlayer
                | Capability::LootTables
                | Capability::EntityAttributes
                | Capability::Http
                | Capability::ClientChat
                | Capability::ClientHud
                | Capability::SharedMessaging
                | Capability::ServerState
                | Capability::ServerUse
                | Capability::ServerPlayerItems
                | Capability::ServerMobLifecycle
                | Capability::ServerPlayerMisc
                | Capability::ServerLoaderParity
                | Capability::ServerLoaderParityExtra
                | Capability::ServerBlockActions
                | Capability::ServerEntityControl
                | Capability::ServerBags
                | Capability::ServerBlockTicks
                | Capability::ServerWorldEvents
                | Capability::ServerWorldMisc
                | Capability::ServerExtraEvents
                | Capability::ServerPlayerExtra
                | Capability::ServerLivingExtra
                | Capability::ServerWorldExtra
                | Capability::ServerDataSync
                | Capability::ClientFx
                | Capability::EntityAi
                | Capability::RegistriesEdit
                | Capability::Wearables
                | Capability::Living
                | Capability::Screens
                | Capability::ClientRenderStages
                | Capability::ClientWorldEvents
                | Capability::ClientViewEvents
                | Capability::ClientScreenInput
                | Capability::ClientRenderEvents
                | Capability::ServerRegistrationEvents
                | Capability::ClientRenderRegistry
                | Capability::ClientRenderPipeline
                | Capability::ClientPlayerState
                | Capability::ServerEntityTravelAttack
                | Capability::ClientSoundEngine
                | Capability::ClientExtras
                | Capability::ClientRegisterExtra
                | Capability::ServerPickItem
        )
    }
    /// What the player reads before turning the mod on: "May <this>".
    pub fn describe(self) -> &'static str {
        match self {
            Capability::GameRead => "see your position, health and the time",
            Capability::Chat => "show you chat messages",
            Capability::Hud => "draw text on your screen",
            Capability::Storage => "save its own settings to disk",
            Capability::Command => "run commands as you, with your permissions",
            Capability::Registries => {
                "add blocks, items, mob effects and entity types to your worlds"
            }
            Capability::Ui => "show its own screens and a settings page",
            Capability::Render => "draw on your screen, shake and zoom the camera",
            Capability::Input => {
                "see the keys you hold and your clicks, take over the use button on its own items and the mouse wheel, and add keys"
            }
            Capability::Players => "see who is on the server and message them",
            Capability::World => "read and change the world's blocks",
            Capability::Recipes => {
                "read the game's recipes and items and which recipes you know, place recipes in your crafting grid and, in creative mode, give you items"
            }
            Capability::Entities => {
                "see the creatures around, and move, animate and remove its own, whose breath and stomps hurt what is near them"
            }
            Capability::Channel => "exchange mod messages with the server and its players",
            Capability::Atmosphere => {
                "change the colours and distance of fog and the sky, and show particle effects and sky sprites"
            }
            Capability::Container => {
                "inspect and click your open inventory and container screens, and veto server container clicks"
            }
            Capability::WorldRead => {
                "see the blocks, biomes and light your game has loaded around you"
            }
            Capability::Energy => "read and transfer energy in machines that store it",
            Capability::Fluids => "read and transfer fluids in shared tanks",
            Capability::Bossbars => "show its own boss bars to players",
            Capability::Scoreboard => "create and display its own objectives and scores",
            Capability::Teams => "manage its own teams and their player rules",
            Capability::Advancements => "read, award and revoke players’ advancement criteria",
            Capability::RegistriesRead => "read loaded block, item and entity registries and tags",
            Capability::BlockEntities => "save its own data and ticks on content mods’ blocks",
            Capability::FakePlayer => {
                "let its machines break blocks and use their items as a player would"
            }
            Capability::LootTables => "add, remove and replace items in loot tables' rolls",
            Capability::EntityAttributes => {
                "read creatures' attributes and change them with its own modifiers"
            }
            Capability::Http => {
                "fetch web pages from the hosts it lists, with its own request headers and TLS options"
            }

            Capability::ClientChat => {
                "send chat and commands as you, and read, hide or rewrite the messages you receive"
            }
            Capability::ClientHud => {
                "draw under, over and around your game's heads-up display, chat and screens"
            }
            Capability::SharedMessaging => {
                "send typed or raw size-limited messages to the server and its players, negotiate packet schema versions and cancel server actions"
            }
            Capability::ServerState => {
                "hear and refuse its changes to advancements and teams, and observe scores"
            }
            Capability::ServerUse => {
                "hear use, interaction and attack actions, and refuse use or attack"
            }
            Capability::Living => {
                "hear knockback, falls, healing, drowning, shields, totems, equipment, mob effects, criticals, sweeps, arrows, projectiles and target changes, and refuse or rewrite them"
            }
            Capability::ServerPlayerItems => {
                "observe trades, enchanting and waking, adjust anvil costs and refuse item, sleep or spawn changes"
            }
            Capability::ServerMobLifecycle => {
                "observe and change mob conversion, splitting, spawning, despawn, taming, anger, armor, equipment, sieges, griefing, invulnerability and item expiry"
            }
            Capability::ServerPlayerMisc => {
                "observe player permissions, phantom spawns, client information, brewing and looted enchantments, adjust item attributes, falls, experience and enchantment levels, and refuse item breaks, respawns and clicks"
            }
            Capability::ServerEntityControl => {
                "hurt, burn and strike mobs with lightning for a player, move dropped items, and change players' attributes, enchantment levels and invulnerability"
}

            Capability::ServerBags => {
                "open the bag items players carry and move items between them, the inventory, containers and the ground"
            }
            Capability::ServerBlockActions => {
                "keep farmland from being trampled, and refuse or change what axes, shovels and hoes do to blocks"
            }
            Capability::ServerLoaderParityExtra => {
                "change where players respawn, how fast they break blocks and what they can harvest"
            }
            Capability::ServerLoaderParity => {
                "see and cancel custom click actions, and change where players arrive when they respawn"
            }
            Capability::ServerBlockTicks => {
                "watch blocks, receive server block tick events and shorten pending tick delays"
            }
            Capability::ServerWorldMisc => {
                "observe chunks and loot, change statistic awards and veto level events, sounds, blast pushes and growth"
            }
            Capability::ServerWorldEvents => {
                "observe rule changes, veto world and entity actions, and change notes and wake times"
            }
            Capability::ServerLivingExtra => {
                "follow jumps, item use and kills, change ammunition, and stop effects and deaths"
            }
            Capability::ServerExtraEvents => {
                "subscribe to additional server gameplay and lifecycle events"
            }
            Capability::ClientRegisterExtra => {
                "change how creatures, map markers and item tooltips look"
            }
            Capability::ServerPickItem => {
                "stop or change what a middle click picks"
            }
            Capability::ServerPlayerExtra => {
                "observe player item smelting, smithing, entity tracking, cloning, levels and saves, and refuse game mode changes, orb pickups and experience changes"
            }
            Capability::ServerWorldExtra => {
                "observe and veto explosions, fluid block placement, portal spawns, potential spawns and brewing pre-completion, and observe level loads and unloads"
            }
            Capability::ServerDataSync => {
                "observe datapack syncs and updated tags, register data map types, and decorate chat messages"
            }
            Capability::ClientFx => {
                "show its own particles and styles, play its own sounds and ambient loops, and adjust its sound category gains"
            }
            Capability::Wearables => {
                "register extra equipment slots and move your items into and out of them"
            }
            Capability::Screens => {
                "see the buttons and widgets of your open game screen, press them or close it"
            }
            Capability::ClientViewEvents => {
                "turn your camera, change fog and tooltips, and hide block outlines and framed items"
            }
            Capability::ClientScreenInput => {
                "hear and cancel the keys, typing, mouse actions and interaction key of your open screens, and hide HUD layers"
            }
            Capability::ClientWorldEvents => {
                "see which chunks are loaded and the window size, and change which hotbar slot the wheel selects"
            }
            Capability::ClientRenderStages => {
                "draw in your game's world and camera render passes at engine stages"
            }
            Capability::ClientRenderEvents => {
                "change movement, camera and music, hide models and name tags, and block screenshots, toasts and sounds"
            }
            Capability::ServerRegistrationEvents => {
                "register bounded server registration-time entries for game tests, loot context parameters, recipe properties, cauldron interactions, spawn placements, POI types, structure conversions, creative tabs, pack finders, default data components and block-entity-type blocks"
            }
            Capability::ClientRenderRegistry => "stage declarative client render registrations",
            Capability::ClientRenderPipeline => {
                "hear render-pipeline setup, viewport, debug, preview, geometry, reload, command and hand render events"
            }
            Capability::ClientPlayerState => {
                "hear and adjust your client player state: hearts, game mode, pause, resources, recipes, debug flags, camera distance, effect tooltips, spectator shaders, toasts and music"
            }
            Capability::ServerEntityTravelAttack => {
                "hear entity attack, dimension travel, tick and spawn events, refuse them, and register its own villager roles, item prototypes and block-entity ticks"
            }
            Capability::ClientSoundEngine => {
                "register or replace sounds when your game's sound engine loads or restarts"
            }
            Capability::ClientExtras => {
                "add lines to your debug screen and change dimension loading backgrounds"
            }
            Capability::Lookup => "see which mod provides an API for a block, item or creature",
            Capability::Attachments => "save its own data on blocks, chunks, worlds and creatures",
            Capability::SharedAttachments => {
                "read and write shared data on blocks, chunks, worlds and creatures with other server mods"
            }
            Capability::Net => "exchange messages with other server mods",
            Capability::Worldgen => {
                "register biomes, features and dimensions for this world, query newly generated chunks and place deterministic structures"
            }
            Capability::EntityAi => "add its own creatures and run their AI goals on the server",
            Capability::RegistriesEdit => {
                "add its own registry ids and change tag membership at runtime"
            }
        }
    }
    /// What the player reads, including a mod's declared disk quota.
    pub fn describe_with_storage(self, storage_mb: Option<u16>) -> String {
        if let (Self::Storage, Some(mb)) = (self, storage_mb) {
            format!("save up to {mb} MB to disk")
        } else {
            self.describe().to_owned()
        }
    }
    /// What the player reads, naming the hosts `http` reaches.
    pub fn describe_with_hosts(self, hosts: &[String]) -> String {
        if self == Self::Http && !hosts.is_empty() {
            format!("fetch web pages from {}", hosts.join(", "))
        } else {
            self.describe().to_owned()
        }
    }
    /// The capability a component import needs, `Ok(None)` for one every
    /// mod has; `Err` for an import Horizon does not offer.
    pub fn of_import(name: &str) -> Result<Option<Capability>, String> {
        let unknown = || format!("imports {name}, which Horizon does not offer");
        let rest = name.strip_prefix("horizon:mods/").ok_or_else(unknown)?;
        let (interface, version) = rest.split_once('@').ok_or_else(unknown)?;
        if !version.starts_with("0.1.") {
            return Err(format!("needs API {version}; this Horizon runs {API}"));
        }
        // Capability-free: `text` only formats and validates;
        // `attachment-types` is the shared targets every server mod's
        // `shared-changed` export mentions, so it must not gate `attachments`.
        if matches!(interface, "log" | "text" | "attachment-types") {
            return Ok(None);
        }
        // A recipe viewer's panel is part of capability `ui`, a mod's own
        // images of capability `render`.
        if matches!(interface, "browser" | "browser-ext") {
            return Ok(Some(Capability::Ui));
        }
        if interface == "canvas" {
            return Ok(Some(Capability::Render));
        }
        if interface == "container-server-clicks" {
            return Ok(Some(Capability::Container));
        }
        if matches!(
            interface,
            "client-register-extra-motion" | "client-register-extra-faces" | "client-worn-layers"
        ) {
            return Ok(Some(Capability::ClientRegisterExtra));
        }
        if interface == "server-player-movement" {
            return Ok(Some(Capability::Players));
        }
        if interface == "server-data-maps" {
            return Ok(Some(Capability::ServerDataSync));
        }
        if interface == "server-pick-item-stack" {
            return Ok(Some(Capability::ServerPickItem));
        }
        if interface == "audio-mix" {
            return Ok(Some(Capability::GameRead));
        }
        if interface == "worldgen-events" {
            return Ok(Some(Capability::Worldgen));
        }
        if matches!(interface, "entity-ai" | "entity-ai-events") {
            return Ok(Some(Capability::EntityAi));
        }
        if matches!(
            interface,
            "server-hooks"
                | "server-lifecycle"
                | "block-watch-ext"
                | "menus"
                | "server-container-upgrade"
        ) {
            return Ok(Some(Capability::World));
        }
        if matches!(
            interface,
            "messaging" | "messaging-events" | "messaging-ext" | "messaging-ext-events"
        ) {
            return Ok(Some(Capability::SharedMessaging));
        }
        if interface == "server-block-ticks-events" {
            return Ok(Some(Capability::ServerBlockTicks));
        }
        if interface == "living-hooks" {
            return Ok(Some(Capability::Living));
        }
        if interface == "server-entity-travel-attack-events" {
            return Ok(Some(Capability::ServerEntityTravelAttack));
        }
        Capability::ALL
            .into_iter()
            .filter(|c| *c != Capability::Registries)
            .find(|c| c.interface() == interface)
            .map(Some)
            .ok_or_else(unknown)
    }
}
impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Capability::GameRead => "game-read",
            Capability::Chat => "chat",
            Capability::Hud => "hud",
            Capability::Storage => "storage",
            Capability::Command => "command",
            Capability::Registries => "registries",
            Capability::Ui => "ui",
            Capability::Render => "render",
            Capability::Input => "input",
            Capability::Players => "players",
            Capability::World => "world",
            Capability::Recipes => "recipes",
            Capability::Entities => "entities",
            Capability::WorldRead => "world-read",
            Capability::Container => "container",
            Capability::Channel => "channel",
            Capability::Atmosphere => "atmosphere",
            Capability::Energy => "energy",
            Capability::Fluids => "fluids",
            Capability::Lookup => "lookup",
            Capability::Attachments => "attachments",
            Capability::SharedAttachments => "shared-attachments",
            Capability::Net => "net",
            Capability::Worldgen => "worldgen",
            Capability::Bossbars => "bossbars",
            Capability::Scoreboard => "scoreboard",
            Capability::Teams => "teams",
            Capability::Advancements => "advancements",
            Capability::RegistriesRead => "registries-read",
            Capability::BlockEntities => "block-entities",
            Capability::FakePlayer => "fake-player",
            Capability::LootTables => "loot-tables",
            Capability::EntityAttributes => "entity-attributes",
            Capability::Http => "http",

            Capability::ClientChat => "client-chat",
            Capability::ClientHud => "client-hud",
            Capability::SharedMessaging => "shared-messaging",
            Capability::ServerState => "server-state",
            Capability::ServerUse => "server-use",
            Capability::Living => "living",
            Capability::ServerPlayerItems => "server-player-items",
            Capability::ServerMobLifecycle => "server-mob-lifecycle",
            Capability::ServerPlayerMisc => "server-player-misc",
            Capability::ServerLoaderParity => "server-loader-parity",
            Capability::ServerLoaderParityExtra => "server-loader-parity-extra",
            Capability::ServerBlockActions => "server-block-actions",
            Capability::ServerEntityControl => "server-entity-control",
            Capability::ServerBags => "server-bags",
            Capability::ServerBlockTicks => "server-block-ticks",
            Capability::ServerWorldEvents => "server-world-events",
            Capability::ServerWorldMisc => "server-world-misc",
            Capability::ServerExtraEvents => "server-extra-events",
            Capability::ServerPlayerExtra => "server-player-extra",
            Capability::ClientRegisterExtra => "client-register-extra",
            Capability::ServerPickItem => "server-pick-item",
            Capability::ServerLivingExtra => "server-living-extra",
            Capability::ServerWorldExtra => "server-world-extra",
            Capability::ServerDataSync => "server-data-sync",

            Capability::ClientFx => "client-fx",
            Capability::EntityAi => "entity-ai",
            Capability::RegistriesEdit => "registries-edit",
            Capability::Wearables => "wearables",
            Capability::Screens => "screens",
            Capability::ClientRenderStages => "client-render-stages",
            Capability::ClientWorldEvents => "client-world-events",
            Capability::ClientViewEvents => "client-view-events",
            Capability::ClientScreenInput => "client-screen-input",
            Capability::ClientRenderEvents => "client-render-events",
            Capability::ServerRegistrationEvents => "server-registration-events",
            Capability::ClientRenderRegistry => "client-render-registry",
            Capability::ClientRenderPipeline => "client-render-pipeline",
            Capability::ClientPlayerState => "client-player-state",
            Capability::ServerEntityTravelAttack => "server-entity-travel-attack",
            Capability::ClientSoundEngine => "client-sound-engine",
            Capability::ClientExtras => "client-extras",
        };
        f.write_str(name)
    }
}

impl Manifest {
    /// The storage limits promised by this manifest: bytes and distinct keys.
    pub fn storage_limits(&self) -> (u64, usize) {
        self.storage_mb
            .map_or((4 << 20, 64), |mb| (u64::from(mb) << 20, 65536))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let m: Manifest = toml::from_str(text).map_err(|e| format!("{MANIFEST}: {e}"))?;
        if m.storage_mb.is_some_and(|mb| !(1..=1024).contains(&mb)) {
            return Err(format!("{MANIFEST}: storage-mb must be 1..=1024 MB"));
        }
        m.check_http_hosts()?;
        let id_ok = (1..=64).contains(&m.id.len())
            && m.id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !id_ok {
            return Err(format!(
                "{MANIFEST}: id {:?} is not [a-z0-9_]{{1,64}}",
                m.id
            ));
        }
        if !APIS.contains(&m.api.as_str()) {
            return Err(format!(
                "built for API {}; this Horizon runs {}",
                m.api,
                APIS.join(" and ")
            ));
        }
        if m.capabilities.contains(&Capability::Registries) && m.api == API {
            return Err(format!(
                "{MANIFEST}: capability registries needs api = \"0.2\""
            ));
        }
        let server = m.side == Side::Server;
        if server != (m.api == SERVER_API) {
            return Err(format!(
                "{MANIFEST}: a server mod is side = \"server\" with api = \"{SERVER_API}\", and only it"
            ));
        }
        if let Some(c) = m.capabilities.iter().find(|c| {
            c.on_server() != server
                && !matches!(
                    **c,
                    Capability::Storage
                        | Capability::Channel
                        | Capability::Container
                        | Capability::SharedMessaging
                )
        }) {
            let side = if server { "client" } else { "server" };
            return Err(format!("{MANIFEST}: capability {c} is for {side} mods"));
        }
        if let Some(c) = m
            .capabilities
            .iter()
            .find(|c| c.is_experimental() && !m.experimental.contains(c))
        {
            return Err(format!(
                "{MANIFEST}: capability {c} is experimental and may change in any release: \
                 add experimental = [\"{c}\"] to use it"
            ));
        }
        if !m.namespaces.is_empty() && !m.capabilities.contains(&Capability::Registries) {
            return Err(format!(
                "{MANIFEST}: namespaces are for content, which needs capability registries"
            ));
        }
        for (i, ns) in m.namespaces.iter().enumerate() {
            // Vanilla's namespace characters, at most as long as an id.
            let chars_ok = (1..=64).contains(&ns.len())
                && ns
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b));
            if !chars_ok {
                return Err(format!(
                    "{MANIFEST}: namespace {ns:?} is not [a-z0-9_.-]{{1,64}}"
                ));
            }
            if RESERVED_NAMESPACES.contains(&ns.as_str()) {
                return Err(format!(
                    "{MANIFEST}: namespace {ns} is not a mod's to claim (only to add to its tags)"
                ));
            }
            if *ns == m.id || m.namespaces[..i].contains(ns) {
                return Err(format!("{MANIFEST}: namespace {ns} is listed twice"));
            }
        }
        if !m.datapacks.is_empty() {
            if m.api != "0.2" {
                return Err(format!("{MANIFEST}: datapacks needs api = \"0.2\""));
            }
            if m.datapacks.len() > 16 {
                return Err(format!("{MANIFEST}: at most 16 datapacks"));
            }
            for (i, name) in m.datapacks.iter().enumerate() {
                let ok = (1..=64).contains(&name.len())
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
                if !ok {
                    return Err(format!(
                        "{MANIFEST}: datapack {name:?} is not [a-z0-9_]{{1,64}}"
                    ));
                }
                if m.datapacks[..i].contains(name) {
                    return Err(format!("{MANIFEST}: datapack {name} is listed twice"));
                }
            }
        }
        Ok(m)
    }
    /// `http-hosts` and capability `http` come as a pair: 1..=16 public DNS
    /// names (lowercase, two or more labels, no IP literal, no `.local` or
    /// `.internal`), each listed once.
    fn check_http_hosts(&self) -> Result<(), String> {
        if self.capabilities.contains(&Capability::Http) == self.http_hosts.is_empty() {
            return Err(format!(
                "{MANIFEST}: capability http and http-hosts come together"
            ));
        }
        if self.http_hosts.len() > 16 {
            return Err(format!("{MANIFEST}: at most 16 http-hosts"));
        }
        for (i, host) in self.http_hosts.iter().enumerate() {
            let labels: Vec<&str> = host.split('.').collect();
            let label_ok = |l: &str| {
                (1..=63).contains(&l.len())
                    && !l.starts_with('-')
                    && !l.ends_with('-')
                    && l.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            };
            let ip_like = labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit()));
            let reserved = labels
                .last()
                .is_some_and(|l| matches!(*l, "local" | "internal"));
            let ok = host.len() <= 253
                && labels.len() >= 2
                && labels.iter().all(|l| label_ok(l))
                && !ip_like
                && !reserved;
            if !ok {
                return Err(format!(
                    "{MANIFEST}: http-hosts entry {host:?} is not a public lowercase DNS name"
                ));
            }
            if self.http_hosts[..i].contains(host) {
                return Err(format!("{MANIFEST}: http-hosts lists {host} twice"));
            }
        }
        Ok(())
    }
    /// The namespaces the mod's content owns: its id, then `namespaces`.
    pub fn owned_namespaces(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.id.as_str()).chain(self.namespaces.iter().map(String::as_str))
    }
    /// Check interface imports and the functions of mixed-capability interfaces.
    /// `browser-ext` data queries belong to `recipes`, its panel functions to `ui`.
    pub fn check_code_imports<'a>(
        &self,
        imports: impl IntoIterator<Item = &'a str>,
        functions: &[String],
    ) -> Result<(), String> {
        self.check_imports(
            imports
                .into_iter()
                .filter(|name| !name.starts_with("horizon:mods/browser-ext@0.1.")),
        )?;
        for function in functions {
            if let Some(name) = function.strip_prefix("browser-ext.") {
                let capability = match name {
                    "item-facts" | "other-recipes" | "recipe-count" | "recipes-page"
                    | "items-page" => Capability::Recipes,
                    _ => Capability::Ui,
                };
                if !self.capabilities.contains(&capability) {
                    return Err(format!(
                        "uses capability {capability}, missing from {MANIFEST}"
                    ));
                }
            }
        }
        Ok(())
    }
    /// Checks that the component's imports need only declared capabilities.
    pub fn check_imports<'a>(
        &self,
        imports: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), String> {
        for name in imports {
            if let Some(c) = Capability::of_import(name)?
                && !self.capabilities.contains(&c)
                && !(c == Capability::Channel
                    && self.capabilities.contains(&Capability::SharedMessaging))
            {
                return Err(format!("uses capability {c}, missing from {MANIFEST}"));
            }
        }
        Ok(())
    }
}

/// A mod as found on disk: its manifest and component bytes.
pub struct Package {
    pub manifest: Manifest,
    /// None for a content-only or data-pack-only mod (no code).
    pub wasm: Option<Vec<u8>>,
}
impl Package {
    /// A `.hmod` (a zip holding `horizon-mod.toml`, `mod.wasm` and, for
    /// content, `assets/` and `data/`) or a folder holding the same.
    pub fn read(path: &Path) -> Result<Self, String> {
        let (toml, wasm) = if path.is_dir() {
            let toml = std::fs::read_to_string(path.join(MANIFEST));
            let wasm = path.join(WASM);
            let wasm = match wasm.exists() {
                true => Some(std::fs::read(wasm).map_err(|e| format!("{WASM}: {e}"))?),
                false => None,
            };
            (toml.map_err(|e| format!("{MANIFEST}: {e}"))?, wasm)
        } else {
            let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
            let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
            let mut entry = |name: &str| -> Result<Option<Vec<u8>>, String> {
                let f = match zip.by_name(name) {
                    Ok(f) => f,
                    Err(zip::result::ZipError::FileNotFound) => return Ok(None),
                    Err(e) => return Err(format!("{name}: {e}")),
                };
                let mut out = Vec::new();
                f.take(MAX_WASM + 1)
                    .read_to_end(&mut out)
                    .map_err(|e| e.to_string())?;
                Ok(Some(out))
            };
            let toml = entry(MANIFEST)?.ok_or_else(|| format!("{MANIFEST}: missing"))?;
            let toml = String::from_utf8(toml).map_err(|_| format!("{MANIFEST}: not UTF-8"))?;
            (toml, entry(WASM)?)
        };
        if wasm.as_ref().is_some_and(|w| w.len() as u64 > MAX_WASM) {
            return Err(format!("{WASM} is over {} MiB", MAX_WASM >> 20));
        }
        let manifest = Manifest::parse(&toml)?;
        if wasm.is_none()
            && !manifest.capabilities.contains(&Capability::Registries)
            && manifest.datapacks.is_empty()
        {
            return Err(format!(
                "{WASM}: missing (only a content mod, with capability registries, or a mod listing datapacks may have no code)"
            ));
        }
        Ok(Package { manifest, wasm })
    }
    /// Whether the mod at `path` (a `.hmod` or a folder) has a [`MANIFEST`]: content, or a legacy
    /// WebAssembly mod. A `.hmod` holding only native code has none.
    pub fn has_manifest(path: &Path) -> bool {
        if path.is_dir() {
            return path.join(MANIFEST).is_file();
        }
        std::fs::File::open(path)
            .ok()
            .and_then(|f| zip::ZipArchive::new(f).ok())
            .is_some_and(|mut zip| zip.by_name(MANIFEST).is_ok())
    }
    /// The `.hmod` bytes for `manifest_text` and a component.
    pub fn write(manifest_text: &str, wasm: &[u8]) -> Result<Vec<u8>, String> {
        Self::write_files(manifest_text, Some(wasm), &[])
    }
    /// The `.hmod` bytes for `manifest_text`, a component if the mod has
    /// code, and content `files` (`assets/...`, `data/...`, and the listed
    /// `datapacks/<name>/...`) by path.
    pub fn write_files(
        manifest_text: &str,
        wasm: Option<&[u8]>,
        files: &[(&str, &[u8])],
    ) -> Result<Vec<u8>, String> {
        use std::io::Write;
        let parsed = Manifest::parse(manifest_text)?;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        let err = |e: zip::result::ZipError| e.to_string();
        let mut put = |name: &str, bytes: &[u8]| -> Result<(), String> {
            zip.start_file(name, options).map_err(err)?;
            zip.write_all(bytes).map_err(|e| e.to_string())
        };
        put(MANIFEST, manifest_text.as_bytes())?;
        if let Some(wasm) = wasm {
            put(WASM, wasm)?;
        }
        for (name, bytes) in files {
            if name.starts_with("datapacks/") {
                crate::datapacks::check_name(name, &parsed.datapacks)?;
            } else {
                crate::content::check_path(name)?;
            }
            put(name, bytes)?;
        }
        Ok(zip.finish().map_err(err)?.into_inner())
    }
}

/// The `.hmod` files and mod folders in `dir`, by name.
pub fn find(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "hmod") || p.join(MANIFEST).is_file())
        .collect();
    found.sort();
    found
}

/// Turns a `wasm32-unknown-unknown` cdylib built with the SDK into the
/// component the game loads.
#[cfg(feature = "pack")]
pub fn componentize(core: &[u8]) -> Result<Vec<u8>, String> {
    wit_component::ComponentEncoder::default()
        .module(core)
        .and_then(|e| e.validate(true).encode())
        .map_err(|e| format!("{e:#}"))
}

/// The names a component imports: `horizon:mods/game@0.1.0`, ...
#[cfg(feature = "pack")]
pub fn component_imports(component: &[u8]) -> Result<Vec<String>, String> {
    use wit_parser::{WorldItem, WorldKey};
    let wit_component::DecodedWasm::Component(resolve, world) =
        wit_component::decode(component).map_err(|e| format!("{e:#}"))?
    else {
        return Err("a WIT package, not a component".into());
    };
    let names = resolve.worlds[world]
        .imports
        .iter()
        .map(|(key, item)| match (key, item) {
            (WorldKey::Interface(id), _) | (_, WorldItem::Interface { id, .. }) => resolve
                .id_of(*id)
                .unwrap_or_else(|| resolve.name_world_key(key)),
            _ => resolve.name_world_key(key),
        });
    Ok(names.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
id = "coords_hud"
name = "Coordinates HUD"
version = "0.1.0"
api = "0.1"
capabilities = ["game-read", "hud"]
"#;

    #[test]
    fn browser_data_requires_recipes_and_panel_functions_require_ui() {
        let manifest = |caps: &str| {
            Manifest::parse(&format!(
                r#"
id = "viewer"
name = "Viewer"
version = "0.1.0"
api = "0.1"
capabilities = [{caps}]
experimental = ["ui", "recipes"]
"#
            ))
            .unwrap()
        };
        let imports = ["horizon:mods/browser-ext@0.1.0"];
        let data = [
            "browser-ext.item-facts".into(),
            "browser-ext.other-recipes".into(),
            "browser-ext.recipe-count".into(),
            "browser-ext.recipes-page".into(),
            "browser-ext.items-page".into(),
        ];
        assert!(
            manifest("\"recipes\"")
                .check_code_imports(imports, &data)
                .is_ok()
        );
        assert!(
            manifest("\"ui\"")
                .check_code_imports(imports, &data)
                .unwrap_err()
                .contains("capability recipes")
        );
        for panel in ["browser-ext.poll", "browser-ext.set-layout"] {
            assert!(
                manifest("\"recipes\"")
                    .check_code_imports(imports, &[panel.into()])
                    .unwrap_err()
                    .contains("capability ui")
            );
            assert!(
                manifest("\"ui\"")
                    .check_code_imports(imports, &[panel.into()])
                    .is_ok()
            );
        }
    }

    #[test]
    fn client_audio_fx_symbols_each_require_their_manifest_capability() {
        // Client mods with neither capability: world, atmosphere and audio-mix
        // imports are each refused with the capability named.
        let client = Manifest::parse(
            "id = \"bare\"\nname = \"Bare\"\nversion = \"1\"\napi = \"0.1\"\nside = \"client\"\n",
        )
        .unwrap();
        for (import, cap) in [
            ("horizon:mods/world@0.1.0", "world"),
            ("horizon:mods/atmosphere@0.1.0", "atmosphere"),
            ("horizon:mods/audio-mix@0.1.0", "game-read"),
        ] {
            let err = client.check_imports([import]).unwrap_err();
            assert!(
                err.contains(&format!(
                    "uses capability {cap}, missing from horizon-mod.toml"
                )),
                "{import}: {err}"
            );
        }
        // A server mod declaring `world` may import the world interface but
        // has no client atmosphere or audio-mix.
        let server = Manifest::parse(
            "id = \"s\"\nname = \"S\"\nversion = \"0.1.0\"\napi = \"0.3\"\nside = \"server\"\n\
             capabilities = [\"world\"]\nexperimental = [\"world\"]\n",
        )
        .unwrap();
        assert!(
            server
                .check_code_imports(
                    ["horizon:mods/world@0.1.0"],
                    &["world.play-sound".into(), "world.spawn-particles".into(),]
                )
                .is_ok()
        );
        assert!(
            server
                .check_imports(["horizon:mods/atmosphere@0.1.0"])
                .is_err()
        );
        assert!(
            server
                .check_imports(["horizon:mods/audio-mix@0.1.0"])
                .is_err()
        );
    }

    #[test]
    fn audio_mix_requires_game_read_capability() {
        let manifest = Manifest::parse(
            r#"
id = "audio_reader"
name = "Audio reader"
version = "0.1.0"
api = "0.1"
side = "client"
capabilities = ["game-read"]
"#,
        )
        .unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/audio-mix@0.1.0").unwrap(),
            Some(Capability::GameRead)
        );
        assert!(
            manifest
                .check_imports(["horizon:mods/audio-mix@0.1.0"])
                .is_ok()
        );
        let without_game_read = Manifest::parse(
            r#"
id = "audio_reader"
name = "Audio reader"
version = "0.1.0"
api = "0.1"
side = "client"
"#,
        )
        .unwrap();
        assert_eq!(
            without_game_read.check_imports(["horizon:mods/audio-mix@0.1.0"]),
            Err("uses capability game-read, missing from horizon-mod.toml".into())
        );
    }

    fn pack_toml(api: &str, datapacks: &str) -> String {
        format!("id = \"d\"\nname = \"D\"\nversion = \"1\"\napi = \"{api}\"\n{datapacks}\n")
    }

    #[test]
    fn datapack_names_are_checked() {
        assert!(Manifest::parse(&pack_toml("0.2", "datapacks = [\"a\", \"b_1\"]")).is_ok());
        assert!(Manifest::parse(&pack_toml("0.2", "datapacks = [\"A\"]")).is_err());
        assert!(Manifest::parse(&pack_toml("0.2", "datapacks = [\"a/b\"]")).is_err());
        assert!(Manifest::parse(&pack_toml("0.2", "datapacks = [\"a\", \"a\"]")).is_err());
        assert!(Manifest::parse(&pack_toml("0.1", "datapacks = [\"a\"]")).is_err());
        let many: Vec<String> = (0..17).map(|i| format!("\"p{i}\"")).collect();
        let many = format!("datapacks = [{}]", many.join(","));
        assert!(Manifest::parse(&pack_toml("0.2", &many)).is_err());
    }

    #[test]
    fn a_codeless_mod_needs_registries_or_datapacks() {
        let dir = std::env::temp_dir().join(format!("hm-codeless-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MANIFEST), pack_toml("0.2", "datapacks = [\"a\"]")).unwrap();
        assert!(Package::read(&dir).unwrap().wasm.is_none());
        std::fs::write(dir.join(MANIFEST), pack_toml("0.2", "")).unwrap();
        let e = Package::read(&dir).err().unwrap();
        assert!(e.contains("mod.wasm: missing"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_and_checks_imports() {
        let m = Manifest::parse(EXAMPLE).unwrap();
        assert_eq!(m.side, Side::Client);
        assert_eq!(m.capabilities, [Capability::GameRead, Capability::Hud]);
        let ok = [
            "horizon:mods/log@0.1.0",
            "horizon:mods/game@0.1.0",
            "horizon:mods/hud@0.1.2",
        ];
        assert_eq!(m.check_imports(ok), Ok(()));
        let chat = m.check_imports(["horizon:mods/chat@0.1.0"]);
        assert_eq!(
            chat,
            Err("uses capability chat, missing from horizon-mod.toml".into())
        );
        assert!(m.check_imports(["wasi:filesystem/types@0.2.0"]).is_err());
        assert!(m.check_imports(["horizon:mods/game@0.2.0"]).is_err());
        let storage = m.check_imports(["horizon:mods/storage@0.1.0"]);
        assert_eq!(
            storage,
            Err("uses capability storage, missing from horizon-mod.toml".into())
        );
        assert_eq!(
            m.check_imports(["horizon:mods/command@0.1.0"]),
            Err("uses capability command, missing from horizon-mod.toml".into())
        );
        let with_storage = EXAMPLE.replace("\"hud\"", "\"hud\", \"storage\"");
        let m = Manifest::parse(&with_storage).unwrap();
        assert_eq!(m.check_imports(["horizon:mods/storage@0.1.0"]), Ok(()));
    }

    #[test]
    fn refuses_bad_ids_and_apis() {
        let bad_id = EXAMPLE.replace("coords_hud", "Coords HUD");
        assert!(Manifest::parse(&bad_id).unwrap_err().contains("is not"));
        let bad_api = EXAMPLE.replace("api = \"0.1\"", "api = \"0.4\"");
        assert!(Manifest::parse(&bad_api).unwrap_err().contains("API 0.4"));
        let unknown = format!("{EXAMPLE}network = true\n");
        assert!(Manifest::parse(&unknown).is_err());
    }

    #[test]
    fn storage_quota_is_opt_in_and_bounded() {
        let absent = Manifest::parse(EXAMPLE).unwrap();
        assert_eq!(absent.storage_limits(), (4 << 20, 64));
        for mb in [1, 4, 1024] {
            let m = Manifest::parse(&format!("{EXAMPLE}storage-mb = {mb}\n")).unwrap();
            assert_eq!(m.storage_limits(), (mb << 20, 65536));
            assert_eq!(
                Capability::Storage.describe_with_storage(m.storage_mb),
                format!("save up to {mb} MB to disk")
            );
        }
        for invalid in ["0", "1025", "-1", "65536", "1.5", "\"1024\""] {
            let e = Manifest::parse(&format!("{EXAMPLE}storage-mb = {invalid}\n")).unwrap_err();
            assert!(e.contains("storage-mb"), "{e}");
        }
    }

    #[test]
    fn http_allowlist_accepts_sixteen_and_rejects_seventeen_hosts() {
        let host_list = |count: usize| {
            (0..count)
                .map(|i| format!("\"h{i}.example.com\""))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let manifest = |count| {
            format!(
                "id = \"http_test\"\nname = \"HTTP\"\nversion = \"1\"\napi = \"0.1\"\ncapabilities = [\"http\"]\nexperimental = [\"http\"]\nhttp-hosts = [{}]\n",
                host_list(count)
            )
        };
        assert_eq!(Manifest::parse(&manifest(16)).unwrap().http_hosts.len(), 16);
        assert!(
            Manifest::parse(&manifest(17))
                .unwrap_err()
                .contains("at most 16 http-hosts")
        );
    }

    #[test]
    fn server_mods_are_api_0_3_with_server_capabilities() {
        let server = |api: &str, side: &str, caps: &str| {
            Manifest::parse(&format!(
                "id = \"w\"\nname = \"W\"\nversion = \"1\"\napi = \"{api}\"\nside = \"{side}\"\ncapabilities = [{caps}]\n"
            ))
        };
        let m = server("0.3", "server", "\"players\", \"storage\"").unwrap();
        let imports = ["horizon:mods/players@0.1.0", "horizon:mods/storage@0.1.0"];
        assert_eq!(m.check_imports(imports), Ok(()));
        for (api, side) in [("0.3", "client"), ("0.3", "both"), ("0.1", "server")] {
            let e = server(api, side, "").unwrap_err();
            assert!(e.contains("a server mod is side"), "{e}");
        }
        let e = server("0.3", "server", "\"hud\"").unwrap_err();
        assert!(e.contains("capability hud is for client mods"), "{e}");
        let e = server("0.1", "client", "\"players\"").unwrap_err();
        assert!(e.contains("capability players is for server mods"), "{e}");
    }

    #[test]
    fn checks_extra_namespaces() {
        let content = "id = \"t_and_t\"\nname = \"T\"\nversion = \"1\"\napi = \"0.2\"\ncapabilities = [\"registries\"]\n";
        let with = |list: &str| Manifest::parse(&format!("{content}namespaces = [{list}]\n"));
        let m = with("\"kaisyn\", \"towns_and_towers\"").unwrap();
        let owned: Vec<&str> = m.owned_namespaces().collect();
        assert_eq!(owned, ["t_and_t", "kaisyn", "towns_and_towers"]);
        for reserved in ["minecraft", "c", "horizon"] {
            let e = with(&format!("\"{reserved}\"")).unwrap_err();
            assert!(e.contains("not a mod's to claim"), "{e}");
        }
        assert!(with("\"t_and_t\"").unwrap_err().contains("twice"));
        assert!(with("\"a\", \"a\"").unwrap_err().contains("twice"));
        assert!(with("\"Kaisyn\"").unwrap_err().contains("is not"));
        assert!(with("\"\"").unwrap_err().contains("is not"));
        let code = format!("{EXAMPLE}namespaces = [\"kaisyn\"]\n");
        assert!(Manifest::parse(&code).unwrap_err().contains("registries"));
    }

    #[test]
    fn hmod_round_trips() {
        let dir = std::env::temp_dir().join(format!("horizon-mods-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("coords_hud.hmod");
        std::fs::write(&path, Package::write(EXAMPLE, b"\0asm").unwrap()).unwrap();
        let p = Package::read(&path).unwrap();
        assert_eq!(p.manifest.id, "coords_hud");
        assert_eq!(p.wasm.as_deref(), Some(&b"\0asm"[..]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn world_read_is_an_experimental_client_capability_and_canvas_is_render() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\n";
        let e = Manifest::parse(&format!("{base}capabilities = [\"world-read\"]\n")).unwrap_err();
        assert!(e.contains("experimental = [\"world-read\"]"), "{e}");
        let m = Manifest::parse(&format!(
            "{base}capabilities = [\"world-read\", \"render\"]\nexperimental = [\"world-read\", \"render\"]\n"
        ))
        .unwrap();
        let imports = [
            "horizon:mods/client-world@0.1.0",
            "horizon:mods/canvas@0.1.0",
        ];
        assert_eq!(m.check_imports(imports), Ok(()));
        let render_only = Manifest::parse(&format!(
            "{base}capabilities = [\"render\"]\nexperimental = [\"render\"]\n"
        ))
        .unwrap();
        assert_eq!(
            render_only.check_imports(["horizon:mods/client-world@0.1.0"]),
            Err("uses capability world-read, missing from horizon-mod.toml".into())
        );
        let server =
            "id = \"w\"\nname = \"W\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\n";
        let e = Manifest::parse(&format!(
            "{server}capabilities = [\"world-read\"]\nexperimental = [\"world-read\"]\n"
        ))
        .unwrap_err();
        assert!(
            e.contains("capability world-read is for client mods"),
            "{e}"
        );
    }

    #[test]
    fn client_player_state_is_an_experimental_client_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\n";
        let text = format!("{base}capabilities = [\"client-player-state\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"client-player-state\"]")
        );
        let m =
            Manifest::parse(&format!("{text}experimental = [\"client-player-state\"]\n")).unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/client-player-state@0.1.0"),
            Ok(Some(Capability::ClientPlayerState))
        );
        assert!(m.capabilities.contains(&Capability::ClientPlayerState));
        let server = format!("{text}experimental = [\"client-player-state\"]\nside = \"server\"\n")
            .replace("0.1", "0.3");
        assert!(
            Manifest::parse(&server)
                .unwrap_err()
                .contains("capability client-player-state is for client mods")
        );
    }

    #[test]

    fn client_fx_is_an_experimental_client_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\n";
        let text = format!("{base}capabilities = [\"client-fx\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"client-fx\"]")
        );
        let m = Manifest::parse(&format!("{text}experimental = [\"client-fx\"]\n")).unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/client-fx@0.1.0"),
            Ok(Some(Capability::ClientFx))
        );
        assert!(
            m.check_code_imports(["horizon:mods/client-fx@0.1.0"], &[])
                .is_ok()
        );
        // Without the capability the import is refused, as for old mods that never had it.
        assert!(
            Manifest::parse(base)
                .unwrap()
                .check_code_imports(["horizon:mods/client-fx@0.1.0"], &[])
                .unwrap_err()
                .contains("capability client-fx")
        );
        let server = format!("{text}experimental = [\"client-fx\"]\nside = \"server\"\n")
            .replace("0.1", "0.3");
        assert!(
            Manifest::parse(&server)
                .unwrap_err()
                .contains("capability client-fx is for client mods")
        );
    }

    #[test]
    fn client_render_registry_is_an_experimental_client_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\n";
        let text = format!("{base}capabilities = [\"client-render-registry\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"client-render-registry\"]")
        );
        let m = Manifest::parse(&format!(
            "{text}experimental = [\"client-render-registry\"]\n"
        ))
        .unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/client-render-registry@0.1.0"),
            Ok(Some(Capability::ClientRenderRegistry))
        );
        assert!(
            m.check_code_imports(["horizon:mods/client-render-registry@0.1.0"], &[])
                .is_ok()
        );
        assert!(
            Manifest::parse(base)
                .unwrap()
                .check_code_imports(["horizon:mods/client-render-registry@0.1.0"], &[])
                .unwrap_err()
                .contains("capability client-render-registry")
        );
        let server =
            format!("{text}experimental = [\"client-render-registry\"]\nside = \"server\"\n")
                .replace("0.1", "0.3");
        assert!(
            Manifest::parse(&server)
                .unwrap_err()
                .contains("capability client-render-registry is for client mods")
        );
    }

    #[test]
    fn client_render_pipeline_is_an_experimental_client_capability() {
        let base = "id = \"render_pipeline\"\nname = \"Render pipeline\"\nversion = \"1\"\napi = \"0.1\"\n";
        let text = format!("{base}capabilities = [\"client-render-pipeline\"]\n");
        let err = Manifest::parse(&text).unwrap_err();
        assert!(
            err.contains("experimental = [\"client-render-pipeline\"]"),
            "{err}"
        );
        let m = Manifest::parse(&format!(
            "{text}experimental = [\"client-render-pipeline\"]\n"
        ))
        .unwrap();
        assert!(m.capabilities.contains(&Capability::ClientRenderPipeline));
        assert_eq!(
            Capability::of_import("horizon:mods/client-render-pipeline@0.1.0").unwrap(),
            Some(Capability::ClientRenderPipeline)
        );
        let server = format!(
            "{base}capabilities = [\"client-render-pipeline\"]\nexperimental = [\"client-render-pipeline\"]\nside = \"server\"\n"
        )
        .replace("0.1", "0.3");
        assert!(
            Manifest::parse(&server)
                .unwrap_err()
                .contains("capability client-render-pipeline is for client mods")
        );
    }

    #[test]
    fn screens_is_an_experimental_client_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\n";
        let text = format!("{base}capabilities = [\"screens\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"screens\"]")
        );
        let m = Manifest::parse(&format!("{text}experimental = [\"screens\"]\n")).unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/screens@0.1.0"),
            Ok(Some(Capability::Screens))
        );
        assert!(
            m.check_code_imports(["horizon:mods/screens@0.1.0"], &[])
                .is_ok()
        );
        assert!(
            Manifest::parse(base)
                .unwrap()
                .check_code_imports(["horizon:mods/screens@0.1.0"], &[])
                .unwrap_err()
                .contains("capability screens")
        );
        let server = format!("{text}experimental = [\"screens\"]\nside = \"server\"\n")
            .replace("0.1", "0.3");
        assert!(
            Manifest::parse(&server)
                .unwrap_err()
                .contains("capability screens is for client mods")
        );
    }

    #[test]
    fn wearables_is_an_experimental_server_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\n";
        let text = format!("{base}capabilities = [\"wearables\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"wearables\"]")
        );
        let m = Manifest::parse(&format!("{text}experimental = [\"wearables\"]\n")).unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/wearables@0.1.0"),
            Ok(Some(Capability::Wearables))
        );
        assert!(
            m.check_code_imports(["horizon:mods/wearables@0.1.0"], &[])
                .is_ok()
        );
        assert!(
            Manifest::parse(base)
                .unwrap()
                .check_code_imports(["horizon:mods/wearables@0.1.0"], &[])
                .unwrap_err()
                .contains("capability wearables")
        );
        let client = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\ncapabilities = [\"wearables\"]\nexperimental = [\"wearables\"]\n".to_string();
        assert!(
            Manifest::parse(&client)
                .unwrap_err()
                .contains("capability wearables is for server mods")
        );
    }

    #[test]
    fn registration_events_is_an_experimental_server_capability() {
        let base = "id = \"registration92\"\nname = \"R\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\n";
        let text = format!("{base}capabilities = [\"server-registration-events\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"server-registration-events\"]")
        );
        let m = Manifest::parse(&format!(
            "{text}experimental = [\"server-registration-events\"]\n"
        ))
        .unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/server-registration-events@0.1.0"),
            Ok(Some(Capability::ServerRegistrationEvents))
        );
        assert!(
            m.check_code_imports(["horizon:mods/server-registration-events@0.1.0"], &[])
                .is_ok()
        );
        assert!(
            Manifest::parse(base)
                .unwrap()
                .check_code_imports(["horizon:mods/server-registration-events@0.1.0"], &[])
                .unwrap_err()
                .contains("capability server-registration-events")
        );
        let client = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\ncapabilities = [\"server-registration-events\"]\nexperimental = [\"server-registration-events\"]\n";
        assert!(
            Manifest::parse(client)
                .unwrap_err()
                .contains("capability server-registration-events is for server mods")
        );
    }

    #[test]
    fn container_is_an_experimental_client_and_server_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\n";
        let text = format!("{base}capabilities = [\"container\"]\n");
        assert!(Manifest::parse(&text).unwrap_err().contains("experimental"));
        let m = Manifest::parse(&format!("{text}experimental = [\"container\"]\n")).unwrap();
        let functions = [
            "state",
            "click",
            "take-drag",
            "set-shift-latch",
            "set-screen-button",
            "clear-screen-button",
        ]
        .map(|f| format!("container.{f}"));
        assert!(
            m.check_code_imports(["horizon:mods/container@0.1.0"], &functions)
                .is_ok()
        );
        assert!(
            Manifest::parse(base)
                .unwrap()
                .check_code_imports(["horizon:mods/container@0.1.0"], &functions)
                .unwrap_err()
                .contains("capability container")
        );
        let server = format!("{text}experimental = [\"container\"]\nside = \"server\"\n")
            .replace("0.1", "0.3");
        assert!(Manifest::parse(&server).is_ok());
        assert_eq!(
            Capability::of_import("horizon:mods/container-server-clicks@0.1.0").unwrap(),
            Some(Capability::Container)
        );
    }

    #[test]
    fn player_extra_is_an_experimental_server_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\n";
        let text = format!("{base}capabilities = [\"server-player-extra\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"server-player-extra\"]")
        );
        let m = Manifest::parse(&format!(
            "{text}experimental = [\"server-player-extra\"]\n"
        ))
        .unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/server-player-extra@0.1.0"),
            Ok(Some(Capability::ServerPlayerExtra))
        );
        assert!(
            m.check_code_imports(["horizon:mods/server-player-extra@0.1.0"], &[])
                .is_ok()
        );
        assert!(
            Manifest::parse(base)
                .unwrap()
                .check_code_imports(["horizon:mods/server-player-extra@0.1.0"], &[])
                .unwrap_err()
                .contains("capability server-player-extra")
        );
        let client = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\ncapabilities = [\"server-player-extra\"]\nexperimental = [\"server-player-extra\"]\n";
        assert!(
            Manifest::parse(client)
                .unwrap_err()
                .contains("capability server-player-extra is for server mods")
        );
    }

    #[test]
    fn server_world_extra_is_an_experimental_server_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\n";
        let text = format!("{base}capabilities = [\"server-world-extra\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"server-world-extra\"]")
        );
        let m =
            Manifest::parse(&format!("{text}experimental = [\"server-world-extra\"]\n")).unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/server-world-extra@0.1.0"),
            Ok(Some(Capability::ServerWorldExtra))
        );
        assert!(m.capabilities.contains(&Capability::ServerWorldExtra));
        let client = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\ncapabilities = [\"server-world-extra\"]\nexperimental = [\"server-world-extra\"]\n";
        assert!(
            Manifest::parse(client)
                .unwrap_err()
                .contains("capability server-world-extra is for server mods")
        );
    }

    #[test]
    fn client_screen_input_is_an_experimental_client_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\n";
        let text = format!("{base}capabilities = [\"client-screen-input\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"client-screen-input\"]")
        );
        let m = Manifest::parse(&format!(
            "{text}experimental = [\"client-screen-input\"]\n"
        ))
        .unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/client-screen-input@0.1.0"),
            Ok(Some(Capability::ClientScreenInput))
        );
        assert!(m.capabilities.contains(&Capability::ClientScreenInput));
        assert!(Capability::ClientScreenInput.is_experimental());
        assert!(!Capability::ClientScreenInput.on_server());
        assert!(
            m.check_code_imports(["horizon:mods/client-screen-input@0.1.0"], &[])
                .is_ok()
        );
        let server = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\ncapabilities = [\"client-screen-input\"]\nexperimental = [\"client-screen-input\"]\n";
        assert!(
            Manifest::parse(server)
                .unwrap_err()
                .contains("capability client-screen-input is for client mods")
        );
    }

    #[test]
    fn server_data_sync_is_an_experimental_server_capability() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\n";
        let text = format!("{base}capabilities = [\"server-data-sync\"]\n");
        assert!(
            Manifest::parse(&text)
                .unwrap_err()
                .contains("experimental = [\"server-data-sync\"]")
        );
        let m =
            Manifest::parse(&format!("{text}experimental = [\"server-data-sync\"]\n")).unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/server-data-sync@0.1.0"),
            Ok(Some(Capability::ServerDataSync))
        );
        assert!(m.capabilities.contains(&Capability::ServerDataSync));
        let client = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\ncapabilities = [\"server-data-sync\"]\nexperimental = [\"server-data-sync\"]\n";
        assert!(
            Manifest::parse(client)
                .unwrap_err()
                .contains("capability server-data-sync is for server mods")
        );
    }

    #[test]
    fn experimental_capabilities_need_the_opt_in() {
        let base = "id = \"m\"\nname = \"M\"\nversion = \"1\"\napi = \"0.1\"\n";
        let err = Manifest::parse(&format!("{base}capabilities = [\"ui\"]\n")).unwrap_err();
        assert!(err.contains("experimental = [\"ui\"]"), "{err}");
        let server = base.replace("api = \"0.1\"", "api = \"0.3\"\nside = \"server\"");
        let err = Manifest::parse(&format!(
            "{server}capabilities = [\"server-block-ticks\"]\n"
        ))
        .unwrap_err();
        assert!(
            err.contains("experimental = [\"server-block-ticks\"]"),
            "{err}"
        );
        Manifest::parse(&format!(
            "{server}capabilities = [\"server-block-ticks\"]\nexperimental = [\"server-block-ticks\"]\n"
        ))
        .unwrap();
        let m = Manifest::parse(&format!(
            "{base}capabilities = [\"ui\"]\nexperimental = [\"ui\"]\n"
        ))
        .unwrap();
        assert_eq!(m.experimental, [Capability::Ui]);
        // API 85's client-render-stages is experimental too and maps from its import.
        let err = Manifest::parse(&format!(
            "{base}capabilities = [\"client-render-stages\"]\n"
        ))
        .unwrap_err();
        assert!(
            err.contains("experimental = [\"client-render-stages\"]"),
            "{err}"
        );
        Manifest::parse(&format!(
            "{base}capabilities = [\"client-render-stages\"]\nexperimental = [\"client-render-stages\"]\n"
        ))
        .unwrap();
        assert_eq!(
            Capability::of_import("horizon:mods/client-render-stages@0.1.0").unwrap(),
            Some(Capability::ClientRenderStages)
        );
        // A capability that is (or became) stable is fine in the list.
        Manifest::parse(&format!(
            "{base}capabilities = [\"hud\"]\nexperimental = [\"hud\"]\n"
        ))
        .unwrap();
    }
}

#[cfg(test)]
mod channel_tests {
    use super::*;
    #[test]
    fn channel_needs_opt_in_on_both_sides_and_imports_require_permission() {
        for (api, side) in [("0.1", "client"), ("0.3", "server")] {
            let base = format!(
                "id = \"channel_test\"\nname = \"Channel test\"\nversion = \"1.0.0\"\napi = \"{api}\"\nside = \"{side}\"\n"
            );
            let text = format!("{base}capabilities = [\"channel\"]\n");
            assert!(Manifest::parse(&text).unwrap_err().contains("experimental"));
            let manifest =
                Manifest::parse(&format!("{text}experimental = [\"channel\"]\n")).unwrap();
            manifest
                .check_code_imports(["horizon:mods/channel@0.1.0"], &["channel.send".into()])
                .unwrap();
            let denied = Manifest::parse(&base).unwrap();
            assert!(
                denied
                    .check_imports(["horizon:mods/channel@0.1.0"])
                    .unwrap_err()
                    .contains("channel")
            );
        }
    }

    #[test]
    fn shared_messaging_grants_its_channel_transport_without_channel_capability() {
        let manifest = Manifest::parse(
            "id = \"messaging_test\"\nname = \"Messaging test\"\nversion = \"1.0.0\"\napi = \"0.3\"\nside = \"server\"\ncapabilities = [\"shared-messaging\"]\nexperimental = [\"shared-messaging\"]\n",
        )
        .unwrap();
        manifest
            .check_imports([
                "horizon:mods/messaging@0.1.0",
                "horizon:mods/messaging-events@0.1.0",
                "horizon:mods/messaging-ext@0.1.0",
                "horizon:mods/messaging-ext-events@0.1.0",
                "horizon:mods/channel@0.1.0",
            ])
            .unwrap();
        assert!(manifest.check_imports(["horizon:mods/net@0.1.0"]).is_err());
        let client = Manifest::parse(
            "id = \"messaging_client\"\nname = \"Messaging client\"\nversion = \"1.0.0\"\napi = \"0.1\"\nside = \"client\"\ncapabilities = [\"shared-messaging\"]\nexperimental = [\"shared-messaging\"]\n",
        )
        .unwrap();
        client
            .check_imports(["horizon:mods/messaging-ext@0.1.0"])
            .unwrap();
        let denied = Manifest::parse(
            "id = \"messaging_denied\"\nname = \"Messaging denied\"\nversion = \"1.0.0\"\napi = \"0.1\"\nside = \"client\"\ncapabilities = []\n",
        )
        .unwrap();
        assert!(
            denied
                .check_imports(["horizon:mods/messaging-ext@0.1.0"])
                .unwrap_err()
                .contains("shared-messaging")
        );
    }
}
