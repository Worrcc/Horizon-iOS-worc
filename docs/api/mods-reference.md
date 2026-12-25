<!-- Generated from crates/horizon-mod-sdk/wit/horizon.wit and the manifest's capabilities by crates/horizon-mods/tests/api_reference.rs; a test fails when this file is out of date. Update it with: HORIZON_WRITE_DOCS=1 cargo test -p horizon-mods --features pack --test api_reference -->
# Mod API reference

The contract between Horizon and its mods: the WIT package `horizon:mods@0.1.0`, every interface, type, function and hook in it, and the capabilities a manifest may list. The guide is [mods.md](../mods.md); stability and versions: [stability.md](stability.md). Manifest `api` lines this game serves: `0.1`, `0.2`, `0.3`.

## Capabilities

| In `capabilities` | Grants | The player reads "May …" |
| --- | --- | --- |
| `game-read` | [`game`](#game) | see your position, health and the time |
| `chat` | [`chat`](#chat) | show you chat messages |
| `hud` | [`hud`](#hud) | draw text on your screen |
| `storage` | [`storage`](#storage) | save its own settings to disk |
| `command` | [`command`](#command) | run commands as you, with your permissions |
| `registries` | data files (`assets/`, `data/`), no interface | add blocks, items, mob effects and entity types to your worlds |
| `ui` | [`ui`](#ui) | show its own screens and a settings page |
| `render` | [`render`](#render) | draw on your screen, shake and zoom the camera |
| `input` | [`input`](#input) | see the keys you hold and your clicks, take over the use button on its own items and the mouse wheel, and add keys |
| `players` | [`players`](#players) | see who is on the server and message them |
| `world` | [`world`](#world) | read and change the world's blocks |
| `recipes` | [`recipes`](#recipes) | read the game's recipes and items and which recipes you know, place recipes in your crafting grid and, in creative mode, give you items |
| `entities` | [`entities`](#entities) | see the creatures around, and move, animate and remove its own, whose breath and stomps hurt what is near them |
| `world-read` | [`client-world`](#client-world) | see the blocks, biomes and light your game has loaded around you |
| `container` | [`container`](#container) | inspect and click your open inventory and container screens, and veto server container clicks |
| `channel` | [`channel`](#channel) | exchange mod messages with the server and its players |
| `atmosphere` | [`atmosphere`](#atmosphere) | change the colours and distance of fog and the sky, and show particle effects and sky sprites |
| `energy` | [`energy`](#energy) | read and transfer energy in machines that store it |
| `fluids` | [`fluids`](#fluids) | read and transfer fluids in shared tanks |
| `lookup` | [`lookup`](#lookup) | see which mod provides an API for a block, item or creature |
| `attachments` | [`attachments`](#attachments) | save its own data on blocks, chunks, worlds and creatures |
| `shared-attachments` | [`shared-attachments`](#shared-attachments) | read and write shared data on blocks, chunks, worlds and creatures with other server mods |
| `net` | [`net`](#net) | exchange messages with other server mods |
| `worldgen` | [`worldgen`](#worldgen) | register biomes, features and dimensions for this world, query newly generated chunks and place deterministic structures |
| `bossbars` | [`bossbars`](#bossbars) | show its own boss bars to players |
| `scoreboard` | [`scoreboard`](#scoreboard) | create and display its own objectives and scores |
| `teams` | [`teams`](#teams) | manage its own teams and their player rules |
| `advancements` | [`advancements`](#advancements) | read, award and revoke players’ advancement criteria |
| `registries-read` | [`registries-read`](#registries-read) | read loaded block, item and entity registries and tags |
| `block-entities` | [`block-entities`](#block-entities) | save its own data and ticks on content mods’ blocks |
| `fake-player` | [`fake-player`](#fake-player) | let its machines break blocks and use their items as a player would |
| `loot-tables` | [`loot-tables`](#loot-tables) | add, remove and replace items in loot tables' rolls |
| `entity-attributes` | [`entity-attributes`](#entity-attributes) | read creatures' attributes and change them with its own modifiers |
| `http` | [`http`](#http) | fetch web pages from the hosts it lists, with its own request headers and TLS options |
| `client-chat` | [`client-chat`](#client-chat) | send chat and commands as you, and read, hide or rewrite the messages you receive |
| `client-hud` | [`client-hud`](#client-hud) | draw under, over and around your game's heads-up display, chat and screens |
| `shared-messaging` | [`messaging`](#messaging) | send typed or raw size-limited messages to the server and its players, negotiate packet schema versions and cancel server actions |
| `server-state` | [`server-state`](#server-state) | hear and refuse its changes to advancements and teams, and observe scores |
| `server-use` | [`server-use`](#server-use) | hear use, interaction and attack actions, and refuse use or attack |
| `living` | [`living-hooks`](#living-hooks) | hear knockback, falls, healing, drowning, shields, totems, equipment, mob effects, criticals, sweeps, arrows, projectiles and target changes, and refuse or rewrite them |
| `server-player-items` | [`server-player-items`](#server-player-items) | observe trades, enchanting and waking, adjust anvil costs and refuse item, sleep or spawn changes |
| `server-mob-lifecycle` | [`server-mob-lifecycle`](#server-mob-lifecycle) | observe and change mob conversion, splitting, spawning, despawn, taming, anger, armor, equipment, sieges, griefing, invulnerability and item expiry |
| `server-player-misc` | [`server-player-misc`](#server-player-misc) | observe player permissions, phantom spawns, client information, brewing and looted enchantments, adjust item attributes, falls, experience and enchantment levels, and refuse item breaks, respawns and clicks |
| `server-loader-parity` | [`server-loader-parity`](#server-loader-parity) | see and cancel custom click actions, and change where players arrive when they respawn |
| `server-loader-parity-extra` | [`server-loader-parity-extra`](#server-loader-parity-extra) | change where players respawn, how fast they break blocks and what they can harvest |
| `server-block-actions` | [`server-block-actions`](#server-block-actions) | keep farmland from being trampled, and refuse or change what axes, shovels and hoes do to blocks |
| `server-entity-control` | [`server-entity-control`](#server-entity-control) | hurt, burn and strike mobs with lightning for a player, move dropped items, and change players' attributes, enchantment levels and invulnerability |
| `server-bags` | [`server-bags`](#server-bags) | open the bag items players carry and move items between them, the inventory, containers and the ground |
| `server-block-ticks` | [`server-block-ticks`](#server-block-ticks) | watch blocks, receive server block tick events and shorten pending tick delays |
| `server-world-events` | [`server-world-events`](#server-world-events) | observe rule changes, veto world and entity actions, and change notes and wake times |
| `server-world-misc` | [`server-world-misc`](#server-world-misc) | observe chunks and loot, change statistic awards and veto level events, sounds, blast pushes and growth |
| `server-extra-events` | [`server-extra-events`](#server-extra-events) | subscribe to additional server gameplay and lifecycle events |
| `server-living-extra` | [`server-living-extra`](#server-living-extra) | follow jumps, item use and kills, change ammunition, and stop effects and deaths |
| `server-world-extra` | [`server-world-extra`](#server-world-extra) | observe and veto explosions, fluid block placement, portal spawns, potential spawns and brewing pre-completion, and observe level loads and unloads |
| `server-data-sync` | [`server-data-sync`](#server-data-sync) | observe datapack syncs and updated tags, register data map types, and decorate chat messages |
| `client-fx` | [`client-fx`](#client-fx) | show its own particles and styles, play its own sounds and ambient loops, and adjust its sound category gains |
| `entity-ai` | [`entity-ai`](#entity-ai) | add its own creatures and run their AI goals on the server |
| `registries-edit` | [`registries-edit`](#registries-edit) | add its own registry ids and change tag membership at runtime |
| `wearables` | [`wearables`](#wearables) | register extra equipment slots and move your items into and out of them |
| `screens` | [`screens`](#screens) | see the buttons and widgets of your open game screen, press them or close it |
| `client-render-stages` | [`client-render-stages`](#client-render-stages) | draw in your game's world and camera render passes at engine stages |
| `client-world-events` | [`client-world-events`](#client-world-events) | see which chunks are loaded and the window size, and change which hotbar slot the wheel selects |
| `client-view-events` | [`client-view-events`](#client-view-events) | turn your camera, change fog and tooltips, and hide block outlines and framed items |
| `client-render-events` | [`client-render-events`](#client-render-events) | change movement, camera and music, hide models and name tags, and block screenshots, toasts and sounds |
| `server-registration-events` | [`server-registration-events`](#server-registration-events) | register bounded server registration-time entries for game tests, loot context parameters, recipe properties, cauldron interactions, spawn placements, POI types, structure conversions, creative tabs, pack finders, default data components and block-entity-type blocks |
| `client-render-registry` | [`client-render-registry`](#client-render-registry) | stage declarative client render registrations |
| `client-render-pipeline` | [`client-render-pipeline`](#client-render-pipeline) | hear render-pipeline setup, viewport, debug, preview, geometry, reload, command and hand render events |
| `client-player-state` | [`client-player-state`](#client-player-state) | hear and adjust your client player state: hearts, game mode, pause, resources, recipes, debug flags, camera distance, effect tooltips, spectator shaders, toasts and music |
| `server-entity-travel-attack` | [`server-entity-travel-attack`](#server-entity-travel-attack) | hear entity attack, dimension travel, tick and spawn events, refuse them, and register its own villager roles, item prototypes and block-entity ticks |
| `client-sound-engine` | [`client-sound-engine`](#client-sound-engine) | register or replace sounds when your game's sound engine loads or restarts |
| `client-extras` | [`client-extras`](#client-extras) | add lines to your debug screen and change dimension loading backgrounds |
| `server-player-extra` | [`server-player-extra`](#server-player-extra) | observe player item smelting, smithing, entity tracking, cloning, levels and saves, and refuse game mode changes, orb pickups and experience changes |
| `client-screen-input` | [`client-screen-input`](#client-screen-input) | hear and cancel the keys, typing, mouse actions and interaction key of your open screens, and hide HUD layers |
| `client-register-extra` | [`client-register-extra`](#client-register-extra) | change how creatures, map markers and item tooltips look |
| `server-pick-item` | [`server-pick-item`](#server-pick-item) | stop or change what a middle click picks |

## World `hud-host`

The game's client-hud imports and the mod's per-stage frame export.

- Imports (what the game offers): `client-hud`
- Exports (what the mod provides): `client-hud-events`

## World `render-stages-host`

The game's client render-stage imports and the mod's engine-stage callback.

- Imports (what the game offers): `client-render-stages`
- Exports (what the mod provides): `client-render-stages-events`

## World `render-events-host`

Optional client presentation exports, separate from the original client world.

- Imports (what the game offers): none
- Exports (what the mod provides): `client-render-events`

## World `client-world-events-host`

Optional client world exports, separate from the original client world.

- Imports (what the game offers): none
- Exports (what the mod provides): `client-world-events`

## World `sound-engine-host`

Optional sound engine hooks, separate from the original client world.

- Imports (what the game offers): `client-sound-engine`
- Exports (what the mod provides): `client-sound-engine-events`

## World `player-state-host`

Optional client player-state exports, separate from the original client world.

- Imports (what the game offers): none
- Exports (what the mod provides): `client-player-state`

## World `render-pipeline-host`

Optional client render-pipeline callbacks, separate from the original client world.

- Imports (what the game offers): none
- Exports (what the mod provides): `client-render-pipeline`

## World `http-host`

The game's http imports and the mod's response export.

- Imports (what the game offers): `http`
- Exports (what the mod provides): `http-events`

## World `http-chunk-host`

Optional chunk callback world for mods that use `http.fetch`.

- Imports (what the game offers): `http`
- Exports (what the mod provides): `http-chunk-events`

## World `tooltip-host`

The game's tooltip imports and the mod's tooltip export.

- Imports (what the game offers): `game`
- Exports (what the mod provides): `tooltip-events`

## World `channel-host`

The game's additive channel imports and optional exports.

- Imports (what the game offers): `channel`, `server-hooks`
- Exports (what the mod provides): `channel-events`

## World `messaging-host`

The game's additive shared-messaging imports and optional export.

- Imports (what the game offers): `messaging`
- Exports (what the mod provides): `messaging-events`

## World `messaging-ext-host`

API 81: additive schema-version negotiation, raw payload and server action cancellation imports and callbacks. Legacy shared-messaging components keep using `messaging-host` without these imports or exports.

- Imports (what the game offers): `messaging-ext`
- Exports (what the mod provides): `messaging-ext-events`

## World `server-state-host`

API 68: additive server state callbacks.

- Imports (what the game offers): `server-state`
- Exports (what the mod provides): `server-state-events`

## World `server-world-misc-host`

- Imports (what the game offers): `server-world-misc`
- Exports (what the mod provides): `server-world-misc-hooks`

## World `server-world-events-host`

- Imports (what the game offers): `server-world-events`
- Exports (what the mod provides): `server-world-hooks`

## World `server-extra-events-host`

API 101 extra server events.

- Imports (what the game offers): `server-extra-events`
- Exports (what the mod provides): `server-extra-event-hooks`

## World `server-living-extra-host`

API 105 living entity events.

- Imports (what the game offers): `server-living-extra`
- Exports (what the mod provides): `server-living-extra-hooks`

## World `server-use-host`

API 68 additive raw server-use callbacks; legacy components remain unchanged.

- Imports (what the game offers): `server-use`
- Exports (what the mod provides): `server-use-events`

## World `server-player-items-host`

- Imports (what the game offers): none
- Exports (what the mod provides): `server-player-items`

## World `server-registration-events-host`

The game's side of capability `server-registration-events` (imports only).

- Imports (what the game offers): `server-registration-events`
- Exports (what the mod provides): none

## World `server-mob-lifecycle-host`

- Imports (what the game offers): none
- Exports (what the mod provides): `server-mob-lifecycle`

## World `server-block-ticks-host`

API 68 additive server block tick callbacks.

- Imports (what the game offers): `server-block-ticks`
- Exports (what the mod provides): `server-block-ticks-events`

## World `server-entity-travel-attack-host`

API 99 additive server entity travel, attack, tick, spawn, role, prototype and block-entity tick callbacks; legacy components remain unchanged.

- Imports (what the game offers): `server-entity-travel-attack`
- Exports (what the mod provides): `server-entity-travel-attack-events`

## World `horizon-mod`

A client mod: runs in the player's game.

- Imports (what the game offers): `log`, `game`, `chat`, `hud`, `storage`, `command`
- Exports (what the mod provides): `events`

## World `messaging-ext-client-mod`

API 81: client modules that opt in to shared-messaging imports and callbacks. Legacy client worlds keep their existing shape.

- Imports (what the game offers): `messaging-ext`, `log`, `game`, `chat`, `hud`, `storage`, `command`
- Exports (what the mod provides): `messaging-ext-events`, `events`

## World `server-bags-host`

The game's side of capability `server-bags` (imports only).

- Imports (what the game offers): `server-bags`
- Exports (what the mod provides): none

## World `wearables-host`

The game's side of capability `wearables` (imports only).

- Imports (what the game offers): `wearables`
- Exports (what the mod provides): none

## World `horizon-server-mod`

A server mod (manifest `side = "server"`, `api = "0.3"`, experimental): runs where the world is simulated, on the dedicated server, a LAN host and single player's own server.

- Imports (what the game offers): `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-events`, `net-events`, `server-reload-events`

## World `server-player-items-mod`

- Imports (what the game offers): `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-player-items`, `server-events`, `net-events`, `server-reload-events`

## World `server-mob-lifecycle-mod`

- Imports (what the game offers): `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-mob-lifecycle`, `server-events`, `net-events`, `server-reload-events`

## World `server-entity-travel-attack-mod`

API 99 server entity travel and attack hooks for SDK mods; legacy server components keep using earlier worlds without the added import or export.

- Imports (what the game offers): `server-entity-travel-attack`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-entity-travel-attack-events`, `server-events`, `net-events`, `server-reload-events`

## World `server-state-mod`

API 68 optional state callbacks; legacy server components keep using `horizon-server-mod` without the additional import or export.

- Imports (what the game offers): `server-state`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-state-events`, `server-events`, `net-events`, `server-reload-events`

## World `server-world-misc-mod`

- Imports (what the game offers): `server-world-misc`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-world-misc-hooks`, `server-events`, `net-events`, `server-reload-events`

## World `server-world-events-mod`

- Imports (what the game offers): `server-world-events`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-world-hooks`, `server-events`, `net-events`, `server-reload-events`

## World `server-extra-events-mod`

API 101 optional server events; earlier server worlds remain instantiable.

- Imports (what the game offers): `server-extra-events`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-extra-event-hooks`, `server-events`, `net-events`, `server-reload-events`

## World `server-living-extra-mod`

API 105 optional living entity events; earlier server worlds remain instantiable.

- Imports (what the game offers): `server-living-extra`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-living-extra-hooks`, `server-events`, `net-events`, `server-reload-events`

## World `server-use-mod`

API 68 opt-in server action hooks, separate from the legacy server world.

- Imports (what the game offers): `server-use`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-use-events`, `server-events`, `net-events`, `server-reload-events`

## World `messaging-ext-server-mod`

API 81: server modules that opt in to shared-messaging imports and callbacks. The legacy `horizon-server-mod` world is unchanged.

- Imports (what the game offers): `messaging-ext`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `messaging-ext-events`, `server-events`, `net-events`, `server-reload-events`

## World `server-block-ticks-mod`

API 68 opt-in block tick hooks, separate from the legacy server world.

- Imports (what the game offers): `server-block-ticks`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-block-ticks-events`, `server-events`, `net-events`, `server-reload-events`

## World `living-host`

API 88 opt-in living-entity combat hooks, separate from the legacy server world.

- Imports (what the game offers): `living-hooks`
- Exports (what the mod provides): `living-events`

## World `living-mod`

API 88 living-combat hooks for SDK mods; legacy server components keep using earlier worlds without the additional import or export.

- Imports (what the game offers): `living-hooks`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `living-events`, `server-events`, `net-events`, `server-reload-events`

## World `horizon-ui-mod`

A mod with widgets (capability `ui`): the SDK builds every mod against this world. Mods built for `horizon-mod` alone (no `ui-events` export) still load and simply hear nothing of their widgets.

- Imports (what the game offers): `ui`, `render`, `game`, `input`, `recipes`, `browser`, `browser-ext`, `canvas`, `screens`, `client-world`, `container`, `channel`, `atmosphere`, `client-fx`, `client-extras`, `http`, `log`, `chat`, `hud`, `storage`, `command`
- Exports (what the mod provides): `ui-events`, `container-events`, `container-clicks`, `channel-events`, `chat-events`, `http-events`, `tooltip-events`, `client-events`, `reload-events`, `events`

## World `horizon-browser-mod`

API 72 adds the optional recipe-panel notification; older UI components still instantiate.

- Imports (what the game offers): `ui`, `render`, `game`, `input`, `recipes`, `browser`, `browser-ext`, `canvas`, `screens`, `client-world`, `container`, `channel`, `atmosphere`, `client-fx`, `client-extras`, `http`, `log`, `chat`, `hud`, `storage`, `command`
- Exports (what the mod provides): `browser-events`, `ui-events`, `container-events`, `container-clicks`, `channel-events`, `chat-events`, `http-events`, `tooltip-events`, `client-events`, `reload-events`, `events`

## World `audio-mod`

API 75: adds the optional client audio mix import. Older UI components still instantiate.

- Imports (what the game offers): `audio-mix`, `ui`, `render`, `game`, `input`, `recipes`, `browser`, `browser-ext`, `canvas`, `screens`, `client-world`, `container`, `channel`, `atmosphere`, `client-fx`, `client-extras`, `http`, `log`, `chat`, `hud`, `storage`, `command`
- Exports (what the mod provides): `browser-events`, `ui-events`, `container-events`, `container-clicks`, `channel-events`, `chat-events`, `http-events`, `tooltip-events`, `client-events`, `reload-events`, `events`

## World `server-lifecycle-mod`

API 69: `horizon-server-mod` with the optional save observation. Older packages use `horizon-server-mod` alone and stay loadable.

- Imports (what the game offers): `server-lifecycle`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-lifecycle-events`, `server-events`, `net-events`, `server-reload-events`

## World `worldgen-mod`

API 71: adds the optional new-chunk query. Older packages use `server-lifecycle-mod` and keep instantiating without this import.

- Imports (what the game offers): `worldgen-events`, `server-lifecycle`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-lifecycle-events`, `server-events`, `net-events`, `server-reload-events`

## World `container-server-mod`

API 73: adds the optional server container click veto. Older packages use `worldgen-mod` and keep instantiating without this export.

- Imports (what the game offers): `worldgen-events`, `server-lifecycle`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `container-server-clicks`, `server-lifecycle-events`, `server-events`, `net-events`, `server-reload-events`

## World `wearables-mod`

API 80 optional extra equipment slots; older server components keep using `container-server-mod` or earlier worlds without importing `wearables`.

- Imports (what the game offers): `wearables`, `worldgen-events`, `server-lifecycle`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `container-server-clicks`, `server-lifecycle-events`, `server-events`, `net-events`, `server-reload-events`

## World `entity-ai-mod`

API 78: adds custom entity classes and arbitrary AI goals. Older packages use `container-server-mod` and keep instantiating without these imports and optional export.

- Imports (what the game offers): `entity-ai`, `worldgen-events`, `server-lifecycle`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `entity-ai-events`, `container-server-clicks`, `server-lifecycle-events`, `server-events`, `net-events`, `server-reload-events`

## World `entity-ai-host`

The game's side of capability `entity-ai` (import and optional callback).

- Imports (what the game offers): `entity-ai`
- Exports (what the mod provides): `entity-ai-events`

## World `registries-edit-mod`

API 79: adds runtime registry and tag edits. Older packages use `entity-ai-mod` and keep instantiating without this import.

- Imports (what the game offers): `registries-edit`, `entity-ai`, `worldgen-events`, `server-lifecycle`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `entity-ai-events`, `container-server-clicks`, `server-lifecycle-events`, `server-events`, `net-events`, `server-reload-events`

## World `server-registration-events-mod`

API 92: server mods opting into registration-time entries. Older packages use `registries-edit-mod` and keep instantiating without this import.

- Imports (what the game offers): `server-registration-events`, `registries-edit`, `entity-ai`, `worldgen-events`, `server-lifecycle`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `entity-ai-events`, `container-server-clicks`, `server-lifecycle-events`, `server-events`, `net-events`, `server-reload-events`

## World `registries-edit-host`

The game's side of capability `registries-edit` (imports only).

- Imports (what the game offers): `registries-edit`
- Exports (what the mod provides): none

## World `server-lifecycle-host`

The game's side of capability `world`'s save opt-in (imports only).

- Imports (what the game offers): `server-lifecycle`
- Exports (what the mod provides): none

## World `lifecycle-host`

- Imports (what the game offers): none
- Exports (what the mod provides): `client-events`, `reload-events`, `server-reload-events`

## World `ui-host`

The game's side of `horizon-ui-mod` beyond `horizon-mod`.

- Imports (what the game offers): `ui`
- Exports (what the mod provides): `ui-events`

## World `screens-host`

API 83: the game's side of capability `screens` (imports only).

- Imports (what the game offers): `screens`
- Exports (what the mod provides): none

## World `browser-events-host`

The game's optional recipe browser notification export.

- Imports (what the game offers): none
- Exports (what the mod provides): `browser-events`

## World `render-host`

The game's side of capability `render` (imports only).

- Imports (what the game offers): `render`, `game`, `input`, `canvas`
- Exports (what the mod provides): none

## World `world-read-host`

The game's side of capability `world-read` (imports only).

- Imports (what the game offers): `client-world`
- Exports (what the mod provides): none

## World `recipes-host`

The game's side of capability `recipes` (imports only).

- Imports (what the game offers): `recipes`, `browser`, `browser-ext`
- Exports (what the mod provides): none

## World `container-host`

The game's additive container imports and optional exports.

- Imports (what the game offers): `game`, `container`
- Exports (what the mod provides): `container-events`, `container-clicks`

## World `container-server-host`

The game's optional server-side container click decision.

- Imports (what the game offers): `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `container-server-clicks`, `server-events`, `net-events`, `server-reload-events`

## World `chat-host`

The game's incoming-chat import and optional pre-display export.

- Imports (what the game offers): `chat`
- Exports (what the mod provides): `chat-events`

## World `client-chat-host`

API 66: the game's client-chat imports and the mod's incoming-decision export.

- Imports (what the game offers): `client-chat`
- Exports (what the mod provides): `client-chat-events`

## World `atmosphere-host`

The game's side of capability `atmosphere` (imports only).

- Imports (what the game offers): `atmosphere`
- Exports (what the mod provides): none

## World `audio-host`

The game's side of capability `game-read`'s client audio mix query.

- Imports (what the game offers): `audio-mix`
- Exports (what the mod provides): none

## World `client-fx-host`

The game's side of capability `client-fx` (imports only).

- Imports (what the game offers): `client-fx`
- Exports (what the mod provides): none

## World `server-player-misc-host`

Optional server player misc exports, separate from the legacy server world.

- Imports (what the game offers): none
- Exports (what the mod provides): `server-player-misc`

## World `server-player-misc-mod`

API 97 opt-in player misc hooks for SDK mods; legacy server components keep using earlier worlds without the additional export.

- Imports (what the game offers): `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-player-misc`, `server-events`, `net-events`, `server-reload-events`

## World `server-loader-parity-host`

- Imports (what the game offers): none
- Exports (what the mod provides): `server-loader-parity`

## World `server-loader-parity-mod`

- Imports (what the game offers): `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-loader-parity`, `server-events`, `net-events`, `server-reload-events`

## World `server-loader-parity-extra-host`

- Imports (what the game offers): none
- Exports (what the mod provides): `server-loader-parity-extra`

## World `server-loader-parity-extra-mod`

- Imports (what the game offers): `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-loader-parity-extra`, `server-events`, `net-events`, `server-reload-events`

## World `server-block-actions-host`

- Imports (what the game offers): none
- Exports (what the mod provides): `server-block-actions`

## World `server-block-actions-mod`

- Imports (what the game offers): `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-block-actions`, `server-events`, `net-events`, `server-reload-events`

## World `client-render-registry-host`

- Imports (what the game offers): `client-render-registry`
- Exports (what the mod provides): none

## World `client-extras-host`

The game's side of capability `client-extras` (imports only).

- Imports (what the game offers): `client-extras`
- Exports (what the mod provides): none

## World `server-player-extra-host`

API 104 server player events.

- Imports (what the game offers): `server-player-extra`
- Exports (what the mod provides): `server-player-extra-hooks`

## World `server-player-extra-mod`

API 104 optional server player events; earlier server worlds remain instantiable.

- Imports (what the game offers): `server-player-extra`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-player-extra-hooks`, `server-events`, `net-events`, `server-reload-events`

## World `server-world-extra-host`

The game's side of capability `server-world-extra`.

- Imports (what the game offers): `server-world-extra`
- Exports (what the mod provides): `server-world-extra-hooks`

## World `server-world-extra-mod`

API 106 opt-in server world and block hooks for SDK mods; earlier server worlds remain instantiable.

- Imports (what the game offers): `server-world-extra`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-world-extra-hooks`, `server-events`, `net-events`, `server-reload-events`

## World `client-view-events-host`

Optional client view callbacks, separate from the original client world.

- Imports (what the game offers): none
- Exports (what the mod provides): `client-view-events`

## World `client-screen-input-host`

Optional client screen, input and HUD layer callbacks, separate from the original client world.

- Imports (what the game offers): none
- Exports (what the mod provides): `client-screen-input`

## World `server-data-sync-host`

The game's side of capability `server-data-sync`.

- Imports (what the game offers): `server-data-maps`, `server-data-sync`
- Exports (what the mod provides): `server-data-sync-hooks`

## World `server-data-sync-mod`

API 109 opt-in server data and network hooks for SDK mods; earlier server worlds remain instantiable.

- Imports (what the game offers): `server-data-sync`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-data-sync-hooks`, `server-events`, `net-events`, `server-reload-events`

## World `client-register-extra-host`

The game's side of capability `client-register-extra` (imports only).

- Imports (what the game offers): `client-register-extra`, `client-register-extra-motion`, `client-register-extra-faces`, `client-worn-layers`
- Exports (what the mod provides): none

## World `server-player-movement-host`

API 123 import for SDK mods; earlier server worlds are unchanged.

- Imports (what the game offers): `server-player-movement`
- Exports (what the mod provides): none

## World `server-pick-item-host`

- Imports (what the game offers): `server-pick-item-stack`, `server-pick-item`
- Exports (what the mod provides): `server-pick-item-hooks`

## World `server-pick-item-mod`

API 111 optional server pick events; earlier server worlds remain instantiable.

- Imports (what the game offers): `server-pick-item`, `loot-tables`, `entity-attributes`, `block-entities`, `fake-player`, `advancements`, `registries-read`, `bossbars`, `scoreboard`, `teams`, `log`, `storage`, `players`, `world`, `menus`, `entities`, `energy`, `fluids`, `lookup`, `attachment-types`, `attachments`, `shared-attachments`, `net`, `worldgen`, `server-hooks`, `block-watch-ext`, `channel`, `text`
- Exports (what the mod provides): `server-pick-item-hooks`, `server-events`, `net-events`, `server-reload-events`

## World `server-entity-control-host`

The game's side of capability `server-entity-control` (imports only).

- Imports (what the game offers): `server-entity-control`
- Exports (what the mod provides): none

## World `server-container-upgrade-host`

The game's side of `server-container-upgrade`.

- Imports (what the game offers): `server-container-upgrade`
- Exports (what the mod provides): none

## `log`

Access: always granted.

The mod's log, in the game's log under the mod's id. Always granted.

### enum `level`

| Case | |
| --- | --- |
| `debug` |  |
| `info` |  |
| `warn` |  |
| `error` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `write` | `func(level: level, message: string)` | One line in the game's log as `[mod <id>] message`, at that level. |

## `game`

Access: capability `game-read`.

Capability `game-read`: the local player, the world clock and the block or living entity the player looks at.

### record `food-state`

API level 45: client-known nutrition and health. Exhaustion is only available from this window's integrated server (single player / LAN host).

| Field | Type | |
| --- | --- | --- |
| `food` | `u32` |  |
| `saturation` | `f32` |  |
| `exhaustion` | `option<f32>` |  |
| `health` | `f32` |  |
| `max-health` | `f32` |  |
| `absorption` | `f32` |  |

### record `food-info`

| Field | Type | |
| --- | --- | --- |
| `nutrition` | `u32` |  |
| `saturation` | `f32` | Saturation points restored, not the component's saturation modifier. |
| `always-edible` | `bool` |  |

### record `player`

| Field | Type | |
| --- | --- | --- |
| `x` | `f64` | Feet position, in blocks. |
| `y` | `f64` |  |
| `z` | `f64` |  |
| `yaw` | `f32` | Degrees, as F3 shows them. |
| `pitch` | `f32` | Degrees: -90 looks straight up, 90 straight down. |
| `health` | `f32` | Hit points as vanilla counts them: 20 is full health without effects. |
| `food` | `u32` | 0 to 20, as the hunger bar. |
| `dimension` | `string` | `minecraft:overworld`, `minecraft:the_nether`, ... |

### record `clock`

| Field | Type | |
| --- | --- | --- |
| `game-time` | `u64` | Ticks since the world was created. |
| `day-time` | `u64` | 24000 ticks per day; 0 is 6:00 on the first day. |

### record `hit`

A block along the player's view.

| Field | Type | |
| --- | --- | --- |
| `block-x` | `s32` | The block hit. |
| `block-y` | `s32` |  |
| `block-z` | `s32` |  |
| `x` | `f64` | The point on its face where the view meets it. |
| `y` | `f64` |  |
| `z` | `f64` |  |
| `block` | `string` | `minecraft:stone`, ... |

### record `entity-hit`

A living entity under the crosshair, including players and content mobs.

| Field | Type | |
| --- | --- | --- |
| `kind` | `string` | The entity type's namespaced id. |
| `name` | `string` | Custom name, player name, or localized type name. |
| `health` | `f32` | Current and computed maximum hit points (20 is ten hearts). |
| `max-health` | `f32` |  |
| `x` | `f64` | Feet position, in blocks. |
| `y` | `f64` |  |
| `z` | `f64` |  |

### record `objective-info`

API level 55: one objective known to this client.

| Field | Type | |
| --- | --- | --- |
| `name` | `string` |  |
| `display-name` | `string` | Plain display text, in the client's language. |
| `criteria` | `string` |  |

### record `score-line`

API level 55: one visible sidebar row, highest score first as the HUD orders it.

| Field | Type | |
| --- | --- | --- |
| `owner` | `string` | The score holder, before team or per-score display formatting. |
| `display-name` | `string` | The plain left-hand text, including team and per-score formatting. |
| `score` | `s32` |  |
| `formatted-score` | `string` | The plain right-hand text after the score's number format (possibly empty). |

### record `scoreboard-view`

API level 55: the sidebar selected for the local player, with at most 15 visible rows.

| Field | Type | |
| --- | --- | --- |
| `title` | `string` | The selected objective's plain display title. |
| `lines` | `list<score-line>` |  |

### record `tab-entry`

API level 55: one listed player in the same order as the HUD's Tab list.

| Field | Type | |
| --- | --- | --- |
| `name` | `string` | Profile name, used for team and list-objective score lookup. |
| `display-name` | `string` | Plain custom display name, or the team-formatted profile name. |
| `game-mode` | `s32` | Vanilla game-type id: 0 survival, 1 creative, 2 adventure, 3 spectator. |
| `latency` | `s32` | Milliseconds; negative when unknown. |
| `list-order` | `s32` |  |
| `score` | `option<s32>` | The holder's score in the objective selected for the `list` slot, if any. |

### record `tab-view`

API level 55: the client-known Tab list, whether or not the player currently holds Tab.

| Field | Type | |
| --- | --- | --- |
| `header` | `string` | Plain text; empty when no custom header/footer is set. |
| `footer` | `string` |  |
| `entries` | `list<tab-entry>` | At most 80 listed entries, in the HUD's order. |

### record `item-info`

API level 55: a full client-known item stack and its displayed details.

| Field | Type | |
| --- | --- | --- |
| `item` | `string` | Namespaced item id. |
| `count` | `u32` |  |
| `display-name` | `string` | Plain item hover name, without display brackets. |
| `lore` | `list<string>` | Plain tooltip lines after the name, using the game's normal tooltip formatting. |
| `components` | `string` | Explicit components in vanilla item syntax, bounded to 65536 characters. Whole leading entries are kept when the bound is reached; "" means no explicit components. |

| Function | Signature | What it does |
| --- | --- | --- |
| `food-stats` | `func() -> result<option<food-state>, string>` | API level 45: none outside a world; read-only, client mods only. |
| `food-value` | `func(item: string) -> result<option<food-info>, string>` | API level 45: default food component from loaded item data. Invalid namespaced ids are errors; unknown and non-food items return none. |
| `get-player` | `func() -> option<player>` | None on the title screen. |
| `get-clock` | `func() -> option<clock>` | None on the title screen. |
| `wall-clock-ms` | `func() -> u64` | API level 56: the host's wall clock as milliseconds since the Unix epoch (UTC). This is real time on the host, not the game's world time; use `get-clock` for that. |
| `raycast` | `func(distance: f32) -> option<hit>` | The first block along the player's view (fluids pass), up to `distance` blocks (at most 1024; past the loaded chunks, across the distant terrain when LOD Distance is on), as of this tick. None when nothing is hit, and on the title screen. |
| `raycast-entity` | `func(distance: f32) -> option<entity-hit>` | API level 16: nearest loaded living entity along the view, before any block, within distance (at most 1024). None outside a world. Health is the real value known to this client as of this tick. |
| `world-id` | `func() -> option<string>` | API level 17: which world the player is in, for a mod that keeps something per world (waypoints): `sp:<save folder>` in single player, `mp:<address>` on a server (`mp:lan` for a LAN game found on the network). None on the title screen. |
| `objectives` | `func() -> list<objective-info>` | API level 55: every objective known to this client; empty on the title screen. |
| `scoreboard` | `func() -> option<scoreboard-view>` | API level 55: the sidebar the HUD would draw; none on the title screen or with none selected. |
| `tab-list` | `func() -> option<tab-view>` | API level 55: the client-known Tab list; none on the title screen. |
| `set-tooltip-hook` | `func(on: bool)` | API level 58: enable or disable this mod's `tooltip-events.lines` callback. Off by default. |

## `chat`

Access: capability `chat`.

Capability `chat`: messages only the local player sees, and opt-in incoming chat filtering.

| Function | Signature | What it does |
| --- | --- | --- |
| `show` | `func(text: string)` | Shown in chat after the mod's name, like a system message. |
| `open` | `func(text: string)` | API level 21: opens the chat box with `text` typed in (at most 256 characters, cursor at the end), as if the player had opened chat and typed it: they edit it and send it, or close it. Nothing is sent by the mod. Closes the mod's own open screen first. Ignored when there is no world, or when chat is hidden in the player's settings (as the chat key is). |
| `set-incoming-filter` | `func(on: bool)` | API level 55: enable or disable this mod's `chat-events.filter` callback. Off by default. |

## `chat-events`

Access: exported by the mod: the game calls it.

API level 55: optional pre-display chat decisions for capability `chat`.

### record `incoming`

A server chat message after vanilla decoration but before it is displayed.

| Field | Type | |
| --- | --- | --- |
| `text` | `string` | Current plain text, including earlier mods' replacements. |
| `component` | `string` | Current vanilla JSON text component, including earlier mods' replacements. |
| `system` | `bool` | System rather than player/disguised chat. |
| `overlay` | `bool` | Displayed as an action-bar overlay rather than a chat-box line. |
| `sender` | `string` | Canonical sender UUID, or the nil UUID for system/disguised messages. |
| `chat-type` | `option<string>` | Registry name of the bound chat type; none for system or inline chat types. |

### variant `decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  | Keep the current message and continue to the next filtering mod. |
| `suppress` |  | Stop processing and suppress vanilla display. Later mods are not called. |
| `replace` | `string` | Replace with plain literal text; later mods receive that replacement. |

| Function | Signature | What it does |
| --- | --- | --- |
| `filter` | `func(message: incoming) -> decision` | Called only while this mod's incoming filter is enabled. Mods run in load order. |

## `client-chat`

Access: capability `client-chat`.

API level 66, experimental. Requires capability and experimental opt-in `client-chat`. The player's own chat, as the mod: send chat lines and commands with the player's voice and permissions, and decide the messages the player receives after the API-55 filters (capability `chat`) have run. Runs in the player's game only; it never touches the secure-chat signing chain or the session: sent lines are signed exactly as if the player had typed them, and `mark-processed` still runs for a line this mod hides.

| Function | Signature | What it does |
| --- | --- | --- |
| `send` | `func(text: string) -> result<_, string>` | Sends `text` as the player's own chat line, as if they had typed it: trimmed and cut to the 256 UTF-16 units the packet holds, then signed with the chat session. Refused (an `Err`, nothing is sent) when it is empty, over 256 UTF-16 units, or the mod is over its rate: at most 4 messages per second with a burst of 8 (one second's credit to start, refilled at 4 per second up to 8 while the mod is idle). |
| `send-command` | `func(line: string) -> result<_, string>` | Sends `line` as a command with the player's permissions, without its slash: a leading `/` is refused, and so is an empty or over-256-UTF-16-unit line. The game runs it even when a client mod owns the name (the mod asked for this deliberately). At most 1 command per second with a burst of 8, on the same refill terms as `send`. |

## `client-chat-events`

Access: exported by the mod: the game calls it.

API level 66: optional incoming-chat decisions for capability `client-chat`.

### record `chat-message`

A chat line the player is about to see, after the API-55 filters and earlier mods' `incoming` decisions.

| Field | Type | |
| --- | --- | --- |
| `sender` | `string` | Canonical sender UUID, or the nil UUID for system or disguised chat. |
| `kind` | `string` | Registry name of the bound chat type, or empty for system or inline types. |
| `signed` | `bool` | Whether the game verified the line's signature. |
| `plain` | `string` | Current plain text, including earlier mods' replacements. |
| `component` | `string` | Current vanilla JSON text component, including earlier mods' replacements. |
| `narration` | `string` | The narration line vanilla would say for the message. |
| `secure` | `option<string>` | How the game trusts the line: `secure` (a verified signature), `modified` (verified against modified content) or `not-secure` (unsigned); none never occurs in this hook. |

### variant `chat-decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  | Keep the current message and continue to the next mod. |
| `cancel` |  | Hide the message; later mods are not called. Final for this line. |
| `replace` | `string` | Replace with plain literal text; later mods receive that replacement. |

| Function | Signature | What it does |
| --- | --- | --- |
| `incoming` | `func(message: chat-message) -> chat-decision` | A line before it is displayed. Mods run in load order, after the API-55 filters; `cancel` is final. A trap or work overrun lets the message show as if allowed and stops only this mod (its queued outputs are discarded). Hidden lines stay marked processed, so the secure chat never re-queues them. |

## `client-hud`

Access: capability `client-hud`.

API level 66, experimental. Requires capability and experimental opt-in `client-hud`. Layers of shapes the mod keeps on the game's heads-up display, drawn by the game's own HUD renderer at six fixed insertion points. Engine render stages, world-space drawing and camera-pass drawing are provided separately by `client-render-stages` (API level 85). The mod subscribes to the stages it wants `client-hud-events.frame` for and stores shapes per stage and layer; the game draws every stage's layers, each layer in layer order and each mod's in load order, clipped to the GUI rect. Vanilla's HUD stays in control: nothing here replaces or hides it, and `hud`'s and `render`'s drawings continue unchanged. Runs in the player's game only, and the hooks fire while a world is open.

### enum `stage`

Where in the frame's draw order the game puts the mod's layers. These are fixed GUI insertion points, not arbitrary engine render stages. All stages draw in the HUD pass over the 3D world: `under-world` and `world` draw before vanilla HUD elements, `under-hud` and `hud` bracket the main HUD, `screen` draws over the screen and `overlay` over toasts. World-space and camera-pass drawing are in `client-render-stages`. The HUD's visibility (F1) hides `under-hud` and `hud`; the other stages draw whatever it says. The same enum as `client-hud-events`'s, repeated so importing this interface never makes a mod export `client-hud-events` and exporting it never makes one import `client-hud`.

| Case | |
| --- | --- |
| `under-world` |  |
| `world` |  |
| `under-hud` |  |
| `hud` |  |
| `screen` |  |
| `overlay` |  |

### record `rect`

A rectangle in GUI pixels: the top left corner and the size.

| Field | Type | |
| --- | --- | --- |
| `x` | `f32` |  |
| `y` | `f32` |  |
| `w` | `f32` |  |
| `h` | `f32` |  |

### record `point`

A point in GUI pixels from the screen's top left.

| Field | Type | |
| --- | --- | --- |
| `x` | `f32` |  |
| `y` | `f32` |  |

### record `fill-shape`

| Field | Type | |
| --- | --- | --- |
| `rect` | `rect` |  |
| `color` | `u32` | 0xAARRGGBB. |

### record `quad-shape`

Any four-cornered shape (a wheel's segment, an arrow): the corners in order round it.

| Field | Type | |
| --- | --- | --- |
| `corners` | `tuple<point, point, point, point>` |  |
| `color` | `u32` | 0xAARRGGBB. |

### record `sprite-shape`

| Field | Type | |
| --- | --- | --- |
| `sprite` | `string` | One of the game's GUI sprites, as `gui/sprites/` names them (`hud/heart/full`, `widget/button`), the resource packs' versions included, drawn over `rect` as vanilla draws it: nine-sliced when its `gui.scaling` says so, stretched otherwise. An unknown one draws nothing. |
| `rect` | `rect` |  |
| `color` | `u32` | A tint, 0xAARRGGBB: 0xFFFFFFFF draws it as it is. |

### record `item-shape`

| Field | Type | |
| --- | --- | --- |
| `item` | `string` | `minecraft:diamond`, `<mod>:<path>`; an unknown one draws nothing. |
| `at` | `point` | The icon's top left. |
| `scale` | `f32` | 1.0 is the hotbar's 16 × 16. |

### record `text-shape`

| Field | Type | |
| --- | --- | --- |
| `text` | `string` | Up to 256 characters, one line. |
| `at` | `point` |  |
| `color` | `u32` | 0xRRGGBB, as `hud`'s lines. |
| `centered` | `bool` | Centred on `at.x` instead of starting there. |
| `shadow` | `bool` |  |

### variant `shape`

One drawable shape. The same records as `render`'s, repeated so this interface never makes a mod import `render`.

| Case | Payload | |
| --- | --- | --- |
| `fill` | `fill-shape` |  |
| `quad` | `quad-shape` |  |
| `sprite` | `sprite-shape` |  |
| `item` | `item-shape` |  |
| `text` | `text-shape` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(stages: list<stage>) -> result<_, string>` | Replaces which stages the mod hears `frame` for (all six at most; the list may repeat stages harmlessly). A stage newly subscribed is dirty: the next frame's draw calls `frame` for it once. |
| `set-layer` | `func(stage: stage, layer: u32, shapes: list<shape>) -> result<_, string>` | Replaces one layer of this mod's shapes for `stage`; an empty list removes the layer. At most 16 layers per stage, 64 shapes per layer, and 64 shapes per stage and mod: a call past a budget refuses (an `Err`) and drops this mod's whole stage — its other stages and the other mods keep theirs. Non-finite coordinates are clamped, sprite and item names cut to 256 characters as `render.set-hud`'s are, and a draw that shows nothing (an unknown sprite or item) is skipped. The stage is dirty again: the game calls `frame` for it before its next draw of the stage. |

## `client-hud-events`

Access: exported by the mod: the game calls it.

API level 66: the mod's per-stage frame callback for capability `client-hud`. Its own world, so a mod built before API 66 (or one that never asks for `client-hud`) loads unchanged. It owns the `stage` enum (rather than `client-hud`) so exporting it never makes a mod import `client-hud`, as `http-events` repeats `http`'s types.

### enum `stage`

Where in the frame's draw order the game puts the mod's layers. The same enum as `client-hud`'s, repeated so importing one interface never drags the other in (see `http-events`).

| Case | |
| --- | --- |
| `under-world` |  |
| `world` |  |
| `under-hud` |  |
| `hud` |  |
| `screen` |  |
| `overlay` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `frame` | `func(stage: stage)` | Called once per frame for each subscribed, dirty stage, before the game draws that stage's layers: the mod refreshes them with `client-hud.set-layer` here (a `set-layer` during the call makes the stage dirty again for the next frame). At most one call per mod and stage per frame, within the frame hook's own work limit; a trap or a work overrun lets the frame draw without this mod and stops it (its layers go with it). A mod whose `init` failed hears nothing. |

## `client-render-stages`

Access: capability `client-render-stages`.

API level 85, experimental. Requires capability and experimental opt-in `client-render-stages`. Render callbacks at named engine stages and layers of world-space and camera-space shapes drawn in the engine's world and camera passes. Unlike `client-hud`'s fixed GUI points, these callbacks run in the engine's own draw order: `sky`, `terrain`, `entities`, `world`, `hand` and `camera`. The mod subscribes to the stages it wants `client-render-stages-events.frame` for and stores world shapes per stage and layer (drawn in the world pass at that stage) and camera shapes per layer (drawn in the camera pass over the world and hand, under the HUD). Vanilla's renderer stays in control: nothing here replaces or hides it, and the stages draw only while a world is open. Runs in the player's game only. A mod never supplies shaders or GPU handles.

### enum `render-stage`

Where in the engine's frame the game fires the callback and draws the stage's world layers. `sky` draws in the world pass after the sky and before terrain; `terrain` after opaque terrain and before entities; `entities` after entities, weather and borders and before the end of the world pass; `world` at the end of the world pass before the hand; `hand` after the first-person hand; `camera` after the world and hand in the camera pass, where its camera layers draw over the camera image and under the HUD.

| Case | |
| --- | --- |
| `sky` |  |
| `terrain` |  |
| `entities` |  |
| `world` |  |
| `hand` |  |
| `camera` |  |

### record `point3`

A point in world coordinates, in blocks.

| Field | Type | |
| --- | --- | --- |
| `x` | `f64` |  |
| `y` | `f64` |  |
| `z` | `f64` |  |

### record `world-line`

| Field | Type | |
| --- | --- | --- |
| `from` | `point3` |  |
| `to` | `point3` |  |
| `color` | `u32` | 0xAARRGGBB. |
| `width` | `f32` | Line width in frame pixels, 0.5 to 16. |
| `through-walls` | `bool` | Drawn over everything without a depth test instead of hidden by the world in front of it. |

### record `world-box-outline`

| Field | Type | |
| --- | --- | --- |
| `min` | `point3` |  |
| `max` | `point3` |  |
| `color` | `u32` | 0xAARRGGBB. |
| `width` | `f32` | Edge width in frame pixels, 0.5 to 16. |
| `through-walls` | `bool` |  |

### record `world-filled-box`

| Field | Type | |
| --- | --- | --- |
| `min` | `point3` |  |
| `max` | `point3` |  |
| `color` | `u32` | 0xAARRGGBB. |
| `through-walls` | `bool` |  |

### record `world-beam`

| Field | Type | |
| --- | --- | --- |
| `base` | `point3` | Centre of the beam's foot. |
| `height` | `u32` | Up from the base, at most 2048 blocks. |
| `color` | `u32` | 0xAARRGGBB; its alpha scales the beacon's own. |
| `through-walls` | `bool` |  |

### record `world-text`

| Field | Type | |
| --- | --- | --- |
| `at` | `point3` |  |
| `text` | `string` | Up to 256 characters, facing the camera. |
| `color` | `u32` | 0xAARRGGBB. |
| `scale` | `f32` | 1.0 is a name tag's text size. |
| `scale-with-distance` | `bool` | Keep the same size on screen as it moves away. |
| `background` | `bool` | Draw a name tag's translucent dark background. |
| `through-walls` | `bool` |  |

### variant `world-shape`

One world-space shape, drawn in the world pass at its stage with the world's own depth, resolution and jitter. Non-finite coordinates, widths or scales are skipped.

| Case | Payload | |
| --- | --- | --- |
| `line` | `world-line` |  |
| `box-outline` | `world-box-outline` |  |
| `filled-box` | `world-filled-box` |  |
| `beam` | `world-beam` |  |
| `text` | `world-text` |  |

### record `rect`

A rectangle in GUI pixels: the top left corner and the size.

| Field | Type | |
| --- | --- | --- |
| `x` | `f32` |  |
| `y` | `f32` |  |
| `w` | `f32` |  |
| `h` | `f32` |  |

### record `point`

A point in GUI pixels from the screen's top left.

| Field | Type | |
| --- | --- | --- |
| `x` | `f32` |  |
| `y` | `f32` |  |

### record `fill-shape`

| Field | Type | |
| --- | --- | --- |
| `rect` | `rect` |  |
| `color` | `u32` | 0xAARRGGBB. |

### record `quad-shape`

| Field | Type | |
| --- | --- | --- |
| `corners` | `tuple<point, point, point, point>` |  |
| `color` | `u32` | 0xAARRGGBB. |

### record `sprite-shape`

| Field | Type | |
| --- | --- | --- |
| `sprite` | `string` | One of the game's GUI sprites, as `gui/sprites/` names them. |
| `rect` | `rect` |  |
| `color` | `u32` | A tint, 0xAARRGGBB. |

### record `item-shape`

| Field | Type | |
| --- | --- | --- |
| `item` | `string` | `minecraft:diamond`, `<mod>:<path>`; an unknown one draws nothing. |
| `at` | `point` |  |
| `scale` | `f32` | 1.0 is the hotbar's 16 × 16. |

### record `text-shape`

| Field | Type | |
| --- | --- | --- |
| `text` | `string` | Up to 256 characters, one line. |
| `at` | `point` |  |
| `color` | `u32` | 0xRRGGBB. |
| `centered` | `bool` |  |
| `shadow` | `bool` |  |

### variant `camera-shape`

One camera-space shape, drawn in the camera pass over the world and hand and under the HUD, clipped to the GUI rect.

| Case | Payload | |
| --- | --- | --- |
| `fill` | `fill-shape` |  |
| `quad` | `quad-shape` |  |
| `sprite` | `sprite-shape` |  |
| `item` | `item-shape` |  |
| `text` | `text-shape` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(stages: list<render-stage>) -> result<_, string>` | Replaces which stages the mod hears `frame` for (all six at most; the list may repeat stages harmlessly). A stage newly subscribed is dirty: the next frame calls `frame` for it once. |
| `set-world-layer` | `func(stage: render-stage, layer: u32, shapes: list<world-shape>) -> result<_, string>` | Replaces one world layer of this mod's shapes for `stage`; an empty list removes the layer. At most 16 layers per stage, 64 shapes per layer, and 64 shapes per stage and mod: a call past a budget refuses (an `Err`) and drops this mod's whole stage — its other stages and the other mods keep theirs. Text and sprite names are cut to 256 characters, widths and scales are clamped, and shapes with non-finite coordinates are skipped. The stage is dirty again so `frame` runs before the game's next draw of it. |
| `set-camera-layer` | `func(layer: u32, shapes: list<camera-shape>) -> result<_, string>` | Replaces one camera layer of this mod's shapes; an empty list removes the layer. At most 16 layers and 64 shapes per mod: a call past a budget refuses (an `Err`) and drops all this mod's camera layers. The `camera` stage is dirty again. Errors without the `client-render-stages` capability. |

## `client-render-stages-events`

Access: exported by the mod: the game calls it.

API level 85: the mod's per-stage engine render callback for capability `client-render-stages`. Its own world, so a mod built before API 85 (or one that never asks for `client-render-stages`) loads unchanged. It owns the `render-stage` enum so exporting it never makes a mod import `client-render-stages`, as `http-events` repeats `http`'s types.

### enum `render-stage`

The same enum as `client-render-stages`'s, repeated so importing one interface never drags the other in (see `http-events`).

| Case | |
| --- | --- |
| `sky` |  |
| `terrain` |  |
| `entities` |  |
| `world` |  |
| `hand` |  |
| `camera` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `frame` | `func(stage: render-stage)` | Called once per frame for each subscribed, dirty stage, before the game draws that stage's world layers and (for `camera`) camera layers: the mod refreshes them with `client-render-stages` here (a set-layer during the call makes the stage dirty again for the next frame). At most one call per mod and stage per frame, within the frame hook's own work limit; a trap or a work overrun lets the frame draw without this mod and stops it (its layers go with it). A mod whose `init` failed hears nothing. |

## `client-render-events`

Access: exported by the mod: the game calls it.

API level 91, experimental. Optional client callbacks for mods declaring `client-render-events` in both `capabilities` and `experimental`. Implement `client_render_events::Guest` and use `client_render_events::export!(MyHooks)` alongside `export_mod!`. Return true to veto a pre event, screenshot, toast or sound. A veto ends dispatch and skips the matching post. Modifiers compose in load order. A trap discards the failing call's outputs and stops that mod. Numeric entity IDs are local to the current world. No renderer, file or audio handles cross.

| Function | Signature | What it does |
| --- | --- | --- |
| `living-pre` | `func(entity: u32, kind: string) -> bool` | Before submitting a visible mob model, with its entity type ID. |
| `living-post` | `func(entity: u32, kind: string)` | After submitting that model and its layers, before final occlusion. |
| `player-pre` | `func(entity: u32, local: bool) -> bool` | Before submitting a player model, including the local player's model. |
| `player-post` | `func(entity: u32, local: bool)` | After submitting that player's model and layers. |
| `hand-pre` | `func(offhand: bool, item: string) -> bool` | Before a first-person hand. An empty item ID means an empty arm. |
| `hand-post` | `func(offhand: bool, item: string)` | After the arm, map or held item has been submitted. |
| `name-tag-pre` | `func(entity: u32) -> bool` | Before drawing an entity's visible name tag, including its score. |
| `name-tag-post` | `func(entity: u32)` | After all passes of that name tag. |
| `fov-modifier` | `func(factor: f32) -> f32` | Replace the player's FOV factor before smoothing. Accepts 0.01 through 10. |
| `camera-turn` | `func(x: f64, y: f64) -> tuple<f64, f64>` | Replace horizontal and vertical turn deltas before player rotation. Each must be finite and at most 2400 in magnitude. |
| `movement-input` | `func(forward: f32, strafe: f32, jump: bool, sneak: bool) -> tuple<f32, f32, bool, bool>` | Replace local input before movement and packet construction. Both axes must be finite and in [-1, 1]. Invalid replacements leave input alone. |
| `screenshot` | `func() -> bool` | Before the player's screenshot shortcut queues a capture. No pixels or paths. |
| `toast` | `func(kind: string, id: string) -> bool` | Before a new toast enters the queue. |
| `sound-play` | `func(event: string, volume: f32, pitch: f32) -> bool` | Veto a resolved sound before mixer start, with its volume and pitch. While subscribed, starts wait for the next sound tick or frame. |
| `music-select` | `func(event: string) -> option<string>` | Select situational music. None keeps the current choice, an empty string silences it and a loaded namespaced sound event ID replaces it. |

## `client-render-registry`

Access: capability `client-render-registry`.

API level 93, experimental. Requires client capability and experimental opt-in `client-render-registry` (see the manifest's `experimental` list). A client mod registers declarative client rendering data without engine pointers, files or network access: block and item colour handlers, item, block and fluid models, built-in special model renderer families, texture atlases, atlas sprite sources, bounded render-pipeline descriptions, particle groups, conditional/select item model properties and item decorations. Every target block, item or fluid id must be in one of the mod's owned namespaces (its manifest id or `namespaces`); referenced model, texture, atlas and sprite resources may be vanilla's or the mod's own, never another mod's. Local registration names are `[a-z0-9_.-]{1,32}`. Re-registering the same category and name replaces that entry and keeps its id; invalid calls change nothing. Each category holds up to 64 entries per mod and all registrations belong to the mod and disappear when it stops, reloads or traps. `clear` removes all of this mod's entries and returns how many went. A trap discards the failing call's registrations and outputs. No GPU handles, shaders, paths or callbacks: the game consumes the validated registry snapshot in its own renderer.

### record `color-handler`

A block or item tint: target resource id, tint index, RGB colour and an optional block-state property/value condition.

| Field | Type | |
| --- | --- | --- |
| `target` | `string` | Owned block or item resource id this handler colours. |
| `tint-index` | `u32` | Tint layer index, 0 or 1 (vanilla's two block/item tint slots). |
| `color` | `u32` | Fixed RGB colour, 0x000000 through 0xFFFFFF. |
| `property` | `option<string>` | Optional block-state property name; both or neither condition fields. |
| `value` | `option<string>` | Optional block-state property value paired with `property`. |

### record `model`

A model binding for an owned item, block or fluid resource id.

| Field | Type | |
| --- | --- | --- |
| `target` | `string` | Owned item, block or fluid id the model is bound to. |
| `model` | `string` | Model resource id (`namespace:path`), vanilla or the mod's own. |

### enum `special-renderer-kind`

Built-in special model renderer families a mod may bind to its items.

| Case | |
| --- | --- |
| `chest` |  |
| `bed` |  |
| `banner` |  |
| `shield` |  |
| `sign` |  |
| `decorated-pot` |  |
| `skull` |  |
| `bell` |  |
| `conduit` |  |
| `trident` |  |

### record `special-renderer`

A special model renderer binding: which built-in family draws `target`, with an optional texture resource id.

| Field | Type | |
| --- | --- | --- |
| `target` | `string` | Owned item or block id the renderer draws. |
| `kind` | `special-renderer-kind` | Built-in special renderer family. |
| `texture` | `option<string>` | Optional texture resource id, vanilla or the mod's own. |

### record `texture-atlas`

A named texture atlas: its resource id and the up-to-256 sprite resource ids it includes.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | Atlas resource id, vanilla's or the mod's own. |
| `sprites` | `list<string>` | Distinct sprite resource ids, 1 through 256. |

### enum `sprite-source-kind`

The kinds of atlas sprite source (`atlases/*.json` sources).

| Case | |
| --- | --- |
| `directory` |  |
| `single` |  |
| `filter` |  |
| `unstitch` |  |
| `paletted-permutations` |  |

### record `sprite-region`

One unstitch region inside a sprite sheet, in divisor units.

| Field | Type | |
| --- | --- | --- |
| `sprite` | `string` | Sprite resource id the region produces. |
| `x` | `f32` | Region origin and size in source pixels, finite and non-negative. |
| `y` | `f32` | Region origin and size in source pixels, finite and non-negative. |
| `width` | `f32` | Region origin and size in source pixels, finite and non-negative. |
| `height` | `f32` | Region origin and size in source pixels, finite and non-negative. |
| `divisor-x` | `f32` | Positive finite divisor per axis, at most 1024. |
| `divisor-y` | `f32` | Positive finite divisor per axis, at most 1024. |

### record `sprite-permutation`

One palette permutation entry for a sprite source.

| Field | Type | |
| --- | --- | --- |
| `key` | `string` | Permutation key, `[a-z0-9_.-]{1,32}`. |
| `palette` | `string` | Palette resource id, vanilla or the mod's own. |

### record `sprite-source`

One atlas sprite source. Which optional fields are required depends on `kind`: directory needs `source` and `prefix`; single needs `source` and optional `sprite`; filter needs `pattern`; unstitch needs `source` and 1..32 `regions`; paletted-permutations needs `source`, 1..64 `textures`, 1..64 `permutations` and optional `separator`.

| Field | Type | |
| --- | --- | --- |
| `atlas` | `string` | Atlas resource id this source feeds, vanilla's or the mod's own. |
| `kind` | `sprite-source-kind` | Source kind selecting the required fields. |
| `source` | `option<string>` | Directory name, texture/palette resource id depending on `kind`. |
| `sprite` | `option<string>` | Optional sprite id override or separator for single/sprites. |
| `prefix` | `option<string>` | Directory prefix for `directory`. |
| `pattern` | `option<string>` | Pattern for `filter` (`namespace:path` with `*`/`?` wildcards). |
| `separator` | `option<string>` | Permutation separator for `paletted-permutations` (default `_`). |
| `textures` | `list<string>` | Textures to permute, for `paletted-permutations`. |
| `permutations` | `list<sprite-permutation>` | One palette permutation key and palette resource id. |
| `regions` | `list<sprite-region>` | Unstitch regions, for `unstitch`. |

### enum `pipeline-program`

Bounded engine program families a pipeline may describe.

| Case | |
| --- | --- |
| `solid` |  |
| `cutout` |  |
| `translucent` |  |
| `entity` |  |
| `item` |  |
| `gui` |  |
| `text` |  |
| `lines` |  |
| `sky` |  |

### enum `pipeline-blend`

Blend modes a pipeline description may use.

| Case | |
| --- | --- |
| `opaque` |  |
| `cutout` |  |
| `translucent` |  |
| `additive` |  |
| `overlay` |  |
| `invert` |  |
| `none` |  |

### record `render-pipeline`

A bounded render-pipeline description: built-in program family, blend mode and depth/cull flags. No shader source or GPU handle crosses.

| Field | Type | |
| --- | --- | --- |
| `program` | `pipeline-program` | Built-in program family to describe. |
| `blend` | `pipeline-blend` | Blend mode. |
| `depth-test` | `bool` | Whether depth testing is enabled. |
| `depth-write` | `bool` | Whether depth writing is enabled. |
| `cull` | `bool` | Whether back-face culling is enabled. |

### enum `particle-blend`

Particle blending when quads are submitted.

| Case | |
| --- | --- |
| `opaque` |  |
| `translucent` |  |
| `additive` |  |

### record `particle-group`

A particle render group: the sprite set it draws, its 1..4096 particle cap and its blending.

| Field | Type | |
| --- | --- | --- |
| `sprite-set` | `string` | Sprite set resource id, vanilla or the mod's own. |
| `max` | `u32` | Maximum live particles in the group, 1 through 4096. |
| `blend` | `particle-blend` | Blend mode for submitted quads. |

### enum `property-kind`

How a conditional item model property selects models.

| Case | |
| --- | --- |
| `boolean` |  |
| `select` |  |

### record `model-property-case`

One value-to-model case of an item model property.

| Field | Type | |
| --- | --- | --- |
| `when` | `string` | Value matched: `true`/`false` for boolean or a selector value. |
| `model` | `string` | Model resource id selected for this value, vanilla or the mod's own. |

### record `item-model-property`

A conditional/select item model property bound to an owned item id.

| Field | Type | |
| --- | --- | --- |
| `property` | `string` | Property resource id (`minecraft:` or the mod's own namespace). |
| `item` | `string` | Owned item id this property applies to. |
| `kind` | `property-kind` | Boolean predicate or multi-case selector. |
| `threshold` | `option<f32>` | Optional finite numeric threshold for a boolean property. |
| `fallback` | `option<string>` | Optional fallback model resource id when no case matches. |
| `cases` | `list<model-property-case>` | Cases: 0..2 unique `true`/`false` for boolean, 1..16 for select. |

### enum `decoration-kind`

The decoration shapes an item may draw over its slot icon.

| Case | |
| --- | --- |
| `bar` |  |
| `border` |  |
| `badge` |  |

### record `item-decoration`

A bounded item icon decoration: shape, RGB colour, offset in GUI pixels (-16..16), size 1..16 and an optional threshold.

| Field | Type | |
| --- | --- | --- |
| `item` | `string` | Owned item id this decoration draws for. |
| `kind` | `decoration-kind` | Decoration shape family. |
| `color` | `u32` | RGB colour, 0x000000 through 0xFFFFFF. |
| `x` | `s32` | Horizontal offset in GUI pixels, -16 through 16. |
| `y` | `s32` | Vertical offset in GUI pixels, -16 through 16. |
| `width` | `u32` | Shape width in GUI pixels, 1 through 16. |
| `height` | `u32` | Shape height in GUI pixels, 1 through 16. |
| `threshold` | `option<u32>` | Optional count/condition threshold. |

| Function | Signature | What it does |
| --- | --- | --- |
| `register-block-color-handler` | `func(name: string, handler: color-handler) -> result<u32, string>` | Register a block colour handler. Returns its id, 1 and up; same name replaces it and keeps its id. |
| `register-item-color-handler` | `func(name: string, handler: color-handler) -> result<u32, string>` | Register an item colour handler. Returns its id, 1 and up; same name replaces it and keeps its id. |
| `register-item-model` | `func(name: string, model: model) -> result<u32, string>` | Bind an item model to an owned item id. Returns its id, 1 and up. |
| `register-block-model` | `func(name: string, model: model) -> result<u32, string>` | Bind a block model to an owned block id. Returns its id, 1 and up. |
| `register-fluid-model` | `func(name: string, model: model) -> result<u32, string>` | Bind a fluid model to an owned fluid id. Returns its id, 1 and up. Use the id of a liquid block or waterlogged host. Each surface uses the matching model face's sprite, falling back to the particle sprite or the first face. Surface height and flow still follow the fluid. |
| `register-special-model-renderer` | `func(name: string, renderer: special-renderer) -> result<u32, string>` | Bind a built-in special model renderer family. Returns its id, 1 and up. Bed and sign items use a single sprite, defaulting to `minecraft:block/red_wool` and `minecraft:block/oak_planks` respectively. |
| `register-texture-atlas` | `func(name: string, atlas: texture-atlas) -> result<u32, string>` | Register a texture atlas. Returns its id, 1 and up. |
| `register-sprite-source` | `func(name: string, source: sprite-source) -> result<u32, string>` | Register an atlas sprite source. Returns its id, 1 and up. |
| `register-render-pipeline` | `func(name: string, pipeline: render-pipeline) -> result<u32, string>` | Register a bounded render-pipeline description. Returns its id, 1 and up. A GUI pipeline draws this mod's item decoration of the same local name. Other families apply to shared built-in passes. The last matching mod in load order wins, then its highest id. Registered passes take precedence over conflicting pack shaders. Item covers hands and world item quads. Improved transparency keeps its accumulation targets for translucent or overlay blending with depth testing and no depth writes. Other translucent, entity or item states select ordered drawing. |
| `register-particle-group` | `func(name: string, group: particle-group) -> result<u32, string>` | Register a particle group. Returns its id, 1 and up. |
| `register-item-model-property` | `func(name: string, property: item-model-property) -> result<u32, string>` | Register a conditional/select item model property. Returns its id, 1 and up. |
| `register-item-decoration` | `func(name: string, decoration: item-decoration) -> result<u32, string>` | Register an item icon decoration. Returns its id, 1 and up. |
| `clear` | `func() -> result<u32, string>` | Remove every registration this mod owns and return how many were removed. |

## `client-world-events`

Access: exported by the mod: the game calls it.

API level 102, experimental. Optional client callbacks for mods declaring `client-world-events` in both `capabilities` and `experimental`. Implement `client_world_events::Guest` and use `client_world_events::export!(MyHooks)` alongside `export_mod!`. A trap discards the failing call's outputs and stops that mod. Chunk coordinates are chunk positions, not block positions.

| Function | Signature | What it does |
| --- | --- | --- |
| `hotbar-scroll` | `func(current: u32, next: u32) -> u32` | The mouse wheel is about to move the selected hotbar slot (0 to 8) from `current` to `next`. Return the slot to select: `next` keeps the choice, `current` vetoes it. Values above 8 are ignored. Mods compose in load order and a veto ends dispatch. |
| `window-resize` | `func(width: u32, height: u32)` | The game window now has this size in physical pixels. |
| `chunk-load` | `func(chunks: list<tuple<s32, s32>>)` | Chunk columns that entered the client's world since the last frame. After a subscriber starts or reloads, every resident column again. |
| `chunk-unload` | `func(chunks: list<tuple<s32, s32>>)` | Chunk columns that left it, on leaving a dimension or the world too. |

## `client-sound-engine`

Access: capability `client-sound-engine`.

API level 100, experimental. Declare `client-sound-engine` in both `capabilities` and `experimental`. Use event IDs from loaded resources, including your pack's sounds.json. No paths, device handles or file access.

| Function | Signature | What it does |
| --- | --- | --- |
| `bind` | `func(event: string, source: string) -> bool` | Register or replace an event for direct playback during `client-sound-engine-events.load`. The source always refers to the original pack event, so two bindings can swap sounds. Returns false outside the callback, for invalid namespaced IDs (256 bytes maximum), unknown sources or after 64 accepted bindings per mod per load. The last successful binding in mod order wins. |

## `client-sound-engine-events`

Access: exported by the mod: the game calls it.

Optional client callback for the `client-sound-engine` capability.

| Function | Signature | What it does |
| --- | --- | --- |
| `load` | `func(reload: bool)` | False when client mods start, true on resource reload, successful audio device restart or dev mod reload. Rebuild bindings each time. A trap discards the failing call's bindings and other outputs. |

## `client-player-state`

Access: exported by the mod: the game calls it.

API level 98, experimental. Optional client player-state callbacks for mods declaring `client-player-state` in both `capabilities` and `experimental`. Implement `client_player_state::Guest` and use `client_player_state::export!(MyHooks)` alongside `export_mod!`. Modifiers compose in load order; invalid replacements are discarded. A trap discards the failing call's outputs and stops that mod. No raw engine pointers, files or network handles cross.

| Function | Signature | What it does |
| --- | --- | --- |
| `heart-type` | `func(kind: string, hardcore: bool) -> string` | Replace the local player's heart type: `normal`, `poisoned`, `withered` or `frozen`. Any other value keeps the current type. |
| `game-type-change` | `func(previous: string, current: string) -> bool` | Before the local player's game type changes between `survival`, `creative`, `adventure` and `spectator`. True vetoes the change. |
| `pause-change` | `func(paused: bool) -> bool` | Before the local game pauses or unpauses. True vetoes the change. |
| `resource-load-finished` | `func()` | After a client resource pack reload has been applied. |
| `recipes-received` | `func(recipe-types: list<string>)` | After the server's recipe types reach this client. |
| `debug-subscription-flags` | `func(names: list<string>) -> list<string>` | Replace the active debug overlay flags with known entry names, deduplicated; at most 64 names of 64 `[a-z0-9_]` characters. |
| `detached-camera-distance` | `func(partial: f32, mirrored: bool, distance: f64) -> f64` | Replace the detached camera's maximum distance before collision rays; finite values from 0 to 1024 blocks are accepted. |
| `effect-tooltips` | `func(effect: string, amplifier: u32, lines: list<string>) -> list<string>` | Extra tooltip lines for a status effect with its amplifier: at most 16 lines, each at most 256 characters without control characters. |
| `spectator-shaders` | `func(kind: string) -> option<string>` | Select the spectator screen shader for a spectated entity kind. None keeps the current shader, an empty string clears it and a loaded namespaced post-effect ID replaces it. |
| `toast` | `func(kind: string, id: string) -> bool` | Before a new client toast enters the queue. True vetoes it. |
| `music-select` | `func(event: string) -> option<string>` | Select situational music. None keeps the current choice, an empty string silences it and a loaded namespaced sound event ID replaces it. |

## `client-render-pipeline`

Access: exported by the mod: the game calls it.

API level 94, experimental. Optional client callbacks for mods declaring `client-render-pipeline` in both `capabilities` and `experimental`. Implement `client_render_pipeline::Guest` and use `client_render_pipeline::export!(MyHooks)` alongside `export_mod!`. Callbacks receive copied values: no raw engine pointers, filesystem paths or GPU handles cross. A callback returning true vetoes that item; a trap or overrun discards the failing call's outputs and stops only that mod. Modifiers compose in load order. The game checks frame setup, then the main target, then the world viewport. A veto skips the remaining steps.

| Function | Signature | What it does |
| --- | --- | --- |
| `frame-graph-setup` | `func(width: u32, height: u32) -> bool` | Before the frame graph is built for a frame, with the main target's width and height in pixels. True skips the default frame graph pass. |
| `viewport` | `func(x: f32, y: f32, w: f32, h: f32) -> tuple<f32, f32, f32, f32>` | Replace the frame's viewport in pixels. Each value must be finite, x/y in [-1000000, 1000000] and w/h in [1, 1000000]; invalid replacements leave the viewport unchanged. The world pass clips the result to the target and uses the full target for an empty intersection. |
| `debug-renderer` | `func(name: string) -> bool` | Before a named debug renderer draws (for example `water-levels` or `collision-boxes`). True hides that renderer for the frame. |
| `picture-in-picture` | `func(kind: string, width: f32, height: f32) -> bool` | Before a picture-in-picture preview of `kind` draws at width by height GUI pixels. True hides that preview (`player`, `mount` or `banner`). |
| `custom-geometry-submit` | `func(stage: string, vertices: u32) -> u32` | Before `vertices` vertices of custom geometry are submitted to `stage`. Stages are `sky`, `terrain`, `entities`, `world`, `hand` and `camera`. Returns how many to keep, capped at the input and rounded down to whole quads or expanded lines (four vertices each). Zero cancels. |
| `main-render-target` | `func(target: string, width: u32, height: u32) -> bool` | Before the named main render target draws at width by height pixels. True cancels the `main` draw for the frame. |
| `section-geometry` | `func(x: s32, y: s32, z: s32, vertices: u32) -> u32` | Before a chunk section at x, y, z submits `vertices` vertices. Coordinates are world section coordinates. The upload keeps at most the returned vertex count in whole quads, solid before translucent. Zero culls terrain until the section is meshed again. |
| `client-reload-listener` | `func(version: u64, kind: string)` | After a client resource reload completes, with its monotonic version and the kind of resource (`client-resources`, `data`, `language`). |
| `client-command` | `func(name: string, args: string) -> bool` | Before a client command `name` with `args` runs. True cancels it. |
| `hand-render` | `func(offhand: bool, item: string, arm: bool) -> bool` | Before a first-person hand, arm or held item draws. `offhand` names the off hand, `item` is empty for a bare arm and `arm` is true when only the arm draws. True hides it. |

## `hud`

Access: capability `hud`.

Client render registration imports, linked separately for legacy mods. Capability `hud`: one panel of text lines per mod, drawn by the game every frame until the mod changes or clears it (no call per frame).

### enum `corner`

| Case | |
| --- | --- |
| `top-left` |  |
| `top-right` |  |
| `bottom-left` |  |
| `bottom-right` |  |

### record `line`

| Field | Type | |
| --- | --- | --- |
| `text` | `string` | Plain text, up to 256 characters. |
| `color` | `u32` | 0xRRGGBB. |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-panel` | `func(corner: corner, lines: list<line>)` | Replaces the mod's panel: up to 16 lines in that corner of the screen. |
| `clear` | `func()` | Removes the mod's panel. |

## `storage`

Access: capability `storage`.

Capability `storage`: a per-mod folder of small key/value files, quota'd (docs/mods.md). Keys are `[a-z0-9_.-]{1,64}`, one path segment.

| Function | Signature | What it does |
| --- | --- | --- |
| `get` | `func(key: string) -> option<list<u8>>` | None if `key` has never been `set`, or the key is not well-formed. |
| `set` | `func(key: string, value: list<u8>) -> result<_, string>` | Errs on a malformed key or over quota (bytes for the whole mod). |
| `delete` | `func(key: string)` | No error if `key` was already absent. |

## `command`

Access: capability `command`.

Capability `command`: vanilla commands run as the player, with the player's permissions, after the hook call returns (8 per call). A mod's own commands are not run this way.

| Function | Signature | What it does |
| --- | --- | --- |
| `run` | `func(line: string)` | `line` without its slash; its feedback goes to the chat as if typed. |
| `run-quiet` | `func(lines: list<string>)` | `lines` (each without its slash, at most 256 a call) as `run` does, but with nothing in the chat: no feedback and no failure. In single player and on Horizon's servers, each runs exactly as the player typing it would (the same rights), in order, 64 a tick, and the server logs one line a batch; one that carries a chat message (`say`, `msg`) is refused. On any other server they go as chat commands, and there their feedback shows: a mod running many should say so. |
| `run-mod-quiet` | `func(lines: list<string>)` | API level 20: server mods' commands as the player typing them, with replies and failures discarded. At most 16 lines a call and 64 a tick per mod, without slashes. Vanilla names and unregistered commands are dropped. Works in single player and on supporting Horizon servers; other servers (including older Horizon) drop them silently. |

## `ui`

Access: capability `ui`.

Capability `ui`: widgets the game draws with its own menus' widgets, for a screen the mod owns and a settings page in Options > Mods. Layout and drawing are the game's: a mod says what its widgets hold, never where they sit or how they look, and the game clips everything it is handed.

### record `text-widget`

A line of text.

| Field | Type | |
| --- | --- | --- |
| `id` | `u32` | The mod's own name for the widget; `ui-events` calls echo it. |
| `text` | `string` | Up to 256 characters. |
| `color` | `u32` | 0xRRGGBB; 0 is the menus' white. |

### record `item-widget`

An item's icon and a name beside it, as recipe viewers show them.

| Field | Type | |
| --- | --- | --- |
| `id` | `u32` | The mod's own name for the widget. |
| `item` | `string` | `minecraft:diamond`, `<mod>:<path>`; an unknown id draws a "?". |
| `name` | `string` | The name shown beside the icon (empty: the item's own). |

### record `list-widget`

Rows the player picks one of, as an options page lists choices: a pick is `ui-events::select`, `selected` is the row to mark now.

| Field | Type | |
| --- | --- | --- |
| `id` | `u32` | The mod's own name for the widget; `ui-events::select` echoes it. |
| `rows` | `list<string>` | The rows' texts, at most 512, each up to 256 characters. |
| `selected` | `option<u32>` | The row to mark as the current choice, if any. |

### record `button-widget`

A thing on a mod's screen or settings page. A button as the options pages have them (200 × 20): a click is `ui-events::select(id, 0)`. Mods cycle its label for a choice ("Corner: Top Left").

| Field | Type | |
| --- | --- | --- |
| `id` | `u32` | The mod's own name for the widget. |
| `label` | `string` | Up to 256 characters. |

### variant `widget`

| Case | Payload | |
| --- | --- | --- |
| `text` | `text-widget` | Text the player reads. |
| `button` | `button-widget` | A button. |
| `item` | `item-widget` | An item's icon and name. |
| `list` | `list-widget` | Rows the player picks from. |

### record `screen`

A screen the mod owns: a title over widgets stacked down the middle, the Done button the game adds, and Esc to leave it.

| Field | Type | |
| --- | --- | --- |
| `title` | `string` | Its title, up to 256 characters. |
| `widgets` | `list<widget>` | Its widgets, in order, at most 64. |

| Function | Signature | What it does |
| --- | --- | --- |
| `open-screen` | `func(screen: screen)` | Show `screen` over the game; a second call while it is open replaces it. Only the last call of one hook counts. |
| `close-screen` | `func()` | Close the mod's screen when it is open (the mod hears no `closed` for this: it was its own doing). |
| `set-settings` | `func(widgets: list<widget>)` | The mod's page in Options > Mods, reached from a settings button on its row: the widgets it shows, an empty list for no page. The player opening the page is `ui-events::settings-opened`: push fresh widgets then; later calls update the page while it shows. |

## `ui-events`

Access: exported by the mod: the game calls it.

What the game calls on a mod that shows widgets (capability `ui`): what the player did with them.

### enum `pointer-kind`

API level 18: pointer action on the mod's canvas screen.

| Case | |
| --- | --- |
| `down` |  |
| `up` |  |
| `drag` |  |
| `move` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `select` | `func(id: u32, row: u32)` | A row of one of the mod's `list` widgets was picked: the widget's `id` and the row, on the screen or the settings page that showed it. |
| `closed` | `func()` | The player left the mod's screen (Esc or Done); not for a screen the mod closed itself or one that went away with the mod. |
| `settings-opened` | `func()` | The player opened the mod's settings page in Options > Mods: call `ui::set-settings` now to fill it with fresh widgets. |
| `pointer` | `func(kind: pointer-kind, x: f32, y: f32, button: u32)` | GUI pixels from the window top left; buttons 0 left, 1 right, 2 middle. Drag is movement with a button held. Missing exports are ignored. |
| `scroll` | `func(x: f32, y: f32, steps: f32)` | Wheel at GUI coordinates; positive steps away from the player. |
| `screen-key` | `func(key: string, down: bool)` | A key.keyboard.* key pressed or released on the canvas screen. Escape closes the screen instead. Missing exports are ignored. |

## `screens`

Access: capability `screens`.

API level 83. Capability `screens` (experimental: also list it in `experimental`): a shared, bounded model of the vanilla screen that is open, for observing its labelled widgets and pressing or closing it. Client mods only. Mod-owned screens, settings pages and canvas screens remain under `ui` and `canvas`.

### enum `widget-kind`

What kind of widget it is.

| Case | |
| --- | --- |
| `button` | A button; pressing it clicks it. |
| `slider` | A slider (not pressed by `press`). |
| `field` | A text field. |
| `row` | A clickable list row. |
| `slot` | An inventory slot. |
| `tab` | A tab; `selected` says whether it is the current one. |

### record `widget`

One labelled widget drawn by the open screen.

| Field | Type | |
| --- | --- | --- |
| `id` | `u32` | Index in the screen's widget list; pass to `press`. |
| `kind` | `widget-kind` | Its kind. |
| `label` | `string` | Its visible label, up to 256 characters. |
| `enabled` | `bool` | Whether it can be used now. |
| `selected` | `bool` | True for the selected tab, otherwise false. |
| `x` | `f32` | Its rectangle in GUI pixels from the window's top left. |
| `y` | `f32` |  |
| `width` | `f32` |  |
| `height` | `f32` |  |

### record `screen`

The open vanilla screen.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | The same id native screen hooks see (`paused`, `options`, `inventory`, `creative`, ...), up to 64 characters. |
| `title` | `string` | Its title, up to 256 characters. |
| `widgets` | `list<widget>` | Its labelled widgets, at most 64, in draw order. |

| Function | Signature | What it does |
| --- | --- | --- |
| `current` | `func() -> option<screen>` | The open vanilla screen, or none while playing, on the title screen or a screen over it, on Options' Mods page, in a mod screen, or on a screen the model does not cover. |
| `press` | `func(id: u32) -> bool` | Press the widget `id` of the open screen: true when it is an enabled button, row or tab and the press was queued. At most 16 presses and closes are queued per hook call. False on another screen, an unknown or non-clickable widget, or after the limit. |
| `close` | `func() -> bool` | Close the open vanilla screen, as Escape does: true when the close was queued. At most 16 presses and closes are queued per hook call. |

## `container`

Access: capability `container`.

API level 22. Capability `container` (experimental: also list it in `experimental`): inspect and click the open survival/container screen. Creative inventory is excluded. Calls are synchronous: state after click includes client prediction, and the normal container-click packet is sent.

### type `item-info`

`type item-info = item-info`

### enum `part`

| Case | |
| --- | --- |
| `player-main` |  |
| `hotbar` |  |
| `container` |  |
| `crafting-output` |  |
| `armor` |  |
| `offhand` |  |
| `other` |  |

### record `stack`

| Field | Type | |
| --- | --- | --- |
| `item` | `string` | Namespaced item id. Count is not part of same-key. |
| `count` | `u32` |  |
| `max-stack` | `u32` | The item's component-aware maximum stack size. |
| `same-key` | `u64` | Opaque item + components identity, equal for stacks that can merge. Valid during this game session; never persist it. |

### record `slot`

| Field | Type | |
| --- | --- | --- |
| `index` | `u32` | Opaque slot index for click and pointer/scroll events, stable while this menu is open. |
| `x` | `f32` | Top left of the 16x16 item box, in GUI pixels from the window top left. |
| `y` | `f32` |  |
| `item` | `string` | Empty string and count 0 for an empty slot; same-key is then 0. |
| `count` | `u32` |  |
| `max-stack` | `u32` | min(slot maximum for the item, item maximum). For an empty slot, uses the carried item, or the ordinary 64-stack limit with no carried item. |
| `same-key` | `u64` |  |
| `part` | `part` |  |
| `accepts-item` | `bool` | Whether the slot may accept the carried item (or its own item with an empty cursor; an ordinary stack for an empty slot). This is the slot's placement rule, not a test of remaining space. Output slots are false. |

### record `container-state`

| Field | Type | |
| --- | --- | --- |
| `slots` | `list<slot>` |  |
| `carried` | `option<stack>` |  |
| `x` | `f32` | Container background rectangle, in GUI pixels from the window top left. |
| `y` | `f32` |  |
| `width` | `f32` |  |
| `height` | `f32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `state` | `func() -> option<container-state>` | None without an open container screen, including creative inventory. Reads the live menu, including clicks earlier in the same callback. |
| `slot-details` | `func(slot: u32) -> option<item-info>` | API level 55: full details of a live slot stack; none for an empty/invalid slot or without an open non-creative container screen. Uses the same live menu as state(). |
| `title` | `func() -> option<string>` | API level 56: the open container's title, clipped to 256 characters. None without an open container screen or when no server-sent title is known (e.g. player inventory). |
| `click` | `func(slot: u32, button: u32, shift: bool)` | A real slot click: button 0 left or 1 right; shift selects QUICK_MOVE, otherwise PICKUP. Invalid slots/buttons and closed screens are ignored. At most 256 mutations per hook. Shift latches do not apply: `shift` alone decides. Uses the player's prediction and network path in single player, LAN and multiplayer alike. |
| `take-drag` | `func()` | Take over the press in progress (either button). Stop vanilla quick craft without sending it, and suppress that button's coming release click. Works in pointer(down), before vanilla starts the drag. No button down: no-op. Screen close clears the takeover and pending release suppression. |
| `set-shift-latch` | `func(on: bool)` | Treat the player's container clicks and the pointer events' shift as Shift-held while on (not `click`, whose `shift` is used as given). Per mod, ORed together; survives screen changes, cleared on unload/stop. |
| `set-screen-button` | `func(id: u32, dx: f32, dy: f32, icon: string, lit: bool, tooltip: string)` | Set/replace a 20x20 slot-style button, relative to the container background's top left in GUI pixels. At most 8 per mod; further ids are ignored. Finite offsets only. Item icon; lit adds a gold frame; tooltip on hover (256 chars). Click/tap fires container-events.button(id) and consumes press and release. Kept across screens until cleared or the mod stops. Unknown icons draw nothing. |
| `clear-screen-button` | `func(id: u32)` | Remove this mod's button; an unknown id is ignored. |

## `container-events`

Access: exported by the mod: the game calls it.

Optional API level 22 exports for capability `container`. Each missing function is ignored, including mods built before this interface existed.

### enum `pointer-kind`

| Case | |
| --- | --- |
| `down` |  |
| `up` |  |
| `drag` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `pointer` | `func(kind: pointer-kind, x: f32, y: f32, button: u32, slot: option<u32>, shift: bool)` | Mouse and touch, synchronously BEFORE vanilla handles the event. Window GUI pixels; button 0 left, 1 right, 2 middle. Slot uses state(). Shift includes physical Shift and every running mod's shift latch. |
| `scroll` | `func(x: f32, y: f32, steps: f32, slot: option<u32>) -> bool` | Wheel and two-finger touch scroll, before vanilla; positive away from the player. First mod returning true consumes; later mods are not called. |
| `button` | `func(id: u32)` | The player clicked/tapped one of this mod's screen buttons. |
| `opened` | `func()` | A survival or container screen opened (never creative inventory). |
| `closed` | `func()` | The container screen closed; state() is now None. |

## `container-clicks`

Access: exported by the mod: the game calls it.

API level 56: optional container click veto for capability `container`. A missing export is ignored, so older mods keep loading unchanged.

| Function | Signature | What it does |
| --- | --- | --- |
| `veto` | `func(slot: u32, button: u32, shift: bool) -> bool` | Asked when the player presses a mouse button on a slot, before vanilla handles the press. True cancels that press (vanilla does not start the click or drag). Left/right presses only: releases, number-key swaps and Q-drop are not asked. A veto also prevents double-click collect on that press. Any true cancels; all mods are asked. |

## `container-server-clicks`

Access: exported by the mod: the game calls it.

API level 73: optional server-side container click veto for capability `container`.

| Function | Signature | What it does |
| --- | --- | --- |
| `veto` | `func(player: string, container-id: u32, slot: u32, button: u32, mode: s32) -> bool` | Cancel refuses the click; the server resends the menu so client prediction rolls back. Missing export, trap or budget overrun allows. |

## `render`

Access: capability `render`.

Capability `render` (experimental: the manifest needs `experimental = ["render"]`): shapes the game draws for the mod with its own renderer, kept until the mod replaces them (no call per frame). A mod never supplies shader code.

### enum `bar-kind`

| Case | |
| --- | --- |
| `health` |  |
| `food` |  |
| `armor` |  |
| `air` |  |
| `mount-health` |  |

### record `world-line`

A world-space segment, in blocks; whole numbers are block corners.

| Field | Type | |
| --- | --- | --- |
| `x1` | `f64` |  |
| `y1` | `f64` |  |
| `z1` | `f64` |  |
| `x2` | `f64` |  |
| `y2` | `f64` |  |
| `z2` | `f64` |  |

### enum `corner`

A corner of the screen, as `hud`'s panels use them.

| Case | |
| --- | --- |
| `top-left` |  |
| `top-right` |  |
| `bottom-left` |  |
| `bottom-right` |  |

### record `rect`

A rectangle in GUI pixels: the top left corner and the size.

| Field | Type | |
| --- | --- | --- |
| `x` | `f32` |  |
| `y` | `f32` |  |
| `w` | `f32` |  |
| `h` | `f32` |  |

### record `hud-bar`

| Field | Type | |
| --- | --- | --- |
| `kind` | `bar-kind` |  |
| `bounds` | `rect` |  |

### record `point`

A point in GUI pixels from the screen's top left.

| Field | Type | |
| --- | --- | --- |
| `x` | `f32` |  |
| `y` | `f32` |  |

### record `fill-shape`

| Field | Type | |
| --- | --- | --- |
| `rect` | `rect` |  |
| `color` | `u32` | 0xAARRGGBB. |

### record `quad-shape`

Any four-cornered shape (a wheel's segment, an arrow): the corners in order round it.

| Field | Type | |
| --- | --- | --- |
| `corners` | `tuple<point, point, point, point>` |  |
| `color` | `u32` | 0xAARRGGBB. |

### record `sprite-shape`

| Field | Type | |
| --- | --- | --- |
| `sprite` | `string` | One of the game's GUI sprites, as `gui/sprites/` names them (`hud/heart/full`, `widget/button`), the resource packs' versions included, drawn over `rect` as vanilla draws it: nine-sliced when its `gui.scaling` says so (`tooltip/frame`, `widget/button`: the borders keep their size), stretched otherwise. An unknown one draws nothing. |
| `rect` | `rect` |  |
| `color` | `u32` | A tint, 0xAARRGGBB: 0xFFFFFFFF draws it as it is. |

### record `item-shape`

| Field | Type | |
| --- | --- | --- |
| `item` | `string` | `minecraft:diamond`, `<mod>:<path>`; an unknown one draws nothing. |
| `at` | `point` | The icon's top left. |
| `scale` | `f32` | 1.0 is the hotbar's 16 × 16. |

### record `text-shape`

| Field | Type | |
| --- | --- | --- |
| `text` | `string` | Up to 256 characters, one line. |
| `at` | `point` |  |
| `color` | `u32` | 0xRRGGBB, as `hud`'s lines. |
| `centered` | `bool` | Centred on `at.x` instead of starting there. |
| `shadow` | `bool` |  |

### variant `shape`

| Case | Payload | |
| --- | --- | --- |
| `fill` | `fill-shape` |  |
| `quad` | `quad-shape` |  |
| `sprite` | `sprite-shape` |  |
| `item` | `item-shape` |  |
| `text` | `text-shape` |  |

### record `frame-rate`

| Field | Type | |
| --- | --- | --- |
| `fps` | `u32` | Frames drawn in the last second. |
| `min` | `u32` | The slowest frame's rate, and the 1% low (the 99th percentile frame time's rate), over the last 5 seconds. |
| `low` | `u32` |  |

### record `zoom`

| Field | Type | |
| --- | --- | --- |
| `factor` | `f32` | The field of view is divided by it: 1 is none, at most 10. |
| `smooth` | `bool` | Ease in and out through the game's field-of-view easing, as the spyglass does, instead of at once. |
| `turn` | `f32` | Mouse turning is multiplied by it while zoomed: 1 keeps the player's sensitivity, at least 0.05. |

### record `minimap`

| Field | Type | |
| --- | --- | --- |
| `corner` | `corner` |  |
| `size` | `f32` | Its side in GUI pixels, 16 to 256. |
| `blocks-per-pixel` | `f32` | World blocks per map pixel, 0.5 to 4; the map is 128 × 128 pixels. |
| `rotate` | `bool` | The map turns with the player, who faces up, and an N on its rim marks north. Otherwise north is up and the player's arrow turns. |
| `round` | `bool` | Round, the corners left clear; otherwise square. |

### record `far-terrain`

| Field | Type | |
| --- | --- | --- |
| `distance` | `u32` | How far the distant terrain reaches, in chunks: 64 to 1024. On integrated graphics other than Apple's the game caps it lower. |
| `reduced` | `bool` | Coarser far tiles, as the Far Detail setting's Reduced: 2 to 4 ms less GPU time per frame on integrated graphics. |

| Function | Signature | What it does |
| --- | --- | --- |
| `hud-bars` | `func() -> result<list<hud-bar>, string>` | API level 45: actual GUI-pixel bounds of the last rendered vanilla bars, including animation, touch layout and mount hearts replacing food. Hidden bars are absent. Error before a HUD has been laid out, after a resize, or when a native mod replaces the health layout. |
| `set-world-lines` | `func(lines: list<world-line>, color: u32, hidden-color: u32)` | API level 20: replace up to 4096 segments, at the block outline's width. ARGB color is depth tested; hidden-color draws only occluded parts (alpha zero hides). Hidden with F1; cleared on stop and leaving the world. Empty removes them. |
| `set-hud` | `func(shapes: list<shape>)` | Replaces the mod's HUD shapes: up to 1024, drawn every frame in order over the HUD (after the hotbar, under chat and screens), hidden with the HUD (F1). An empty list removes them. |
| `gui-size` | `func() -> tuple<f32, f32>` | The screen's size in GUI pixels (width, height), as of this tick. |
| `shake` | `func(strength: f32, seconds: f32)` | Shakes the camera: a jolt of `strength` (0 to 1, 1 the hardest) that fades out over `seconds` (at most 10). Jolts add up to 1. The view turns, the player doesn't, and the player's Distortion Effects option scales it (0 turns it off). |
| `set-corner` | `func(corner: corner, width: f32, height: f32, shapes: list<shape>)` | Replaces the mod's corner panel: shapes in GUI pixels from the top left of a `width` × `height` box that the game places in `corner`, stacked with the game's overlays and the other mods' panels (under the status effects at the top right), as `hud`'s panels are. |
| `clear-corner` | `func()` | Removes the mod's corner panel. |
| `text-width` | `func(text: string) -> f32` | The width of one line of text in GUI pixels, in the HUD's font: exact for Latin letters (U+0000 to U+024F), 6 per other character. |
| `frame-stats` | `func() -> frame-rate` | The game's frame counter, recomputed twice a second. |
| `set-zoom` | `func(zoom: zoom)` | Zooms the camera until the next call (`factor` 1 ends it), only while playing: a screen opening or the spyglass's own view (which wins) leave the camera vanilla's. With several mods, the strongest zoom counts. |
| `set-minimap` | `func(minimap: option<minimap>)` | Shows a map of the world around the player in `corner`, stacked with the game's overlays and the mods' panels, until the next call (none hides it). It looks like a map item: vanilla's map colours with their height shading and water depth, and the player's arrow. Underground, under a roof and in the Nether it maps the floor around the player's height. The game keeps the map's tiles and refreshes them within its own frame budget; hidden, they are dropped. One map shows at a time: the first loaded mod's. |
| `set-far-terrain` | `func(far-terrain: option<far-terrain>)` | Draws the world beyond the render distance as distant terrain, out to `distance` chunks, until the next call (none ends it). The game builds it on its own workers, from the chunks already loaded or saved and, where nobody has been, from the world's generator; the simulation distance doesn't change. Only worlds whose generator the game has (single player and a LAN world you host) show it. The player's own LOD Distance setting, when on, wins. One far terrain shows at a time: the first loaded mod's. |

## `input`

Access: capability `input`.

Capability `input` (experimental: the manifest needs `experimental = ["input"]`): the use button on items the mod claims, and the mod's own keys. Events wait for `poll`, at most 256.

### type `corner`

`type corner = corner`

### type `item-info`

`type item-info = item-info`

### record `aim-assist`

API level 27: assistance for controller and touch look.

| Field | Type | |
| --- | --- | --- |
| `targets` | `list<string>` | Entity ids, "*" (every mob but players) or "#hostile" (monsters); at most 32 entries. |
| `range` | `f32` | Blocks, clamped by the host to 2..32. |
| `cone` | `f32` | Degrees from the look direction, clamped to 1..20. |
| `slowdown` | `f32` | 0..0.9 slowdown inside the cone. |
| `pull` | `f32` | Degrees per second toward the target, 0..60, only while the player turns. |
| `controller` | `bool` | Apply to controller look. |
| `touch` | `bool` | Apply to touch look (finger on the look area). |

### enum `look-device-kind`

| Case | |
| --- | --- |
| `mouse` |  |
| `controller` |  |
| `touch` |  |

### record `touch-button`

API level 20: a square button above the game's touch controls.

| Field | Type | |
| --- | --- | --- |
| `label` | `string` | Up to four characters; also the fallback for an unknown icon item. |
| `icon` | `option<string>` | A namespaced item id, drawn at 1x (16x16) instead of the label. Malformed ids are errors; an unknown item falls back to the label. |
| `anchor` | `corner` |  |
| `dx` | `f32` | Offset inward from the corner, in GUI pixels. |
| `dy` | `f32` |  |
| `size` | `f32` | Side in GUI pixels, clamped to 16..64. |
| `lit` | `bool` |  |

### record `touch-context`

API level 25: when a registered key's own or automatic touch button shows by default.

| Field | Type | |
| --- | --- | --- |
| `riding` | `list<string>` | Ride one of these entity ids: "*" any mount, "ns:*" any in a namespace. Empty means no riding condition. At most 32 validated resource ids or wildcards. |
| `holding` | `list<string>` | Hold one of these item ids in the main hand: "*" anything, "ns:*" a namespace. Empty means no holding condition. At most 32 validated resource ids or wildcards. |

### record `held-item`

The main hand's stack.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | `minecraft:spyglass`, `<mod>:<path>`. |
| `count` | `u32` |  |
| `slot` | `u32` | The hotbar slot, 0 to 8. |

### record `item-use`

| Field | Type | |
| --- | --- | --- |
| `item` | `held-item` |  |
| `ticks` | `u32` | Game ticks the button was held (0 on `use-start`). |

### variant `event`

| Case | Payload | |
| --- | --- | --- |
| `use-start` | `item-use` | The use button went down with a claimed item in the main hand. The game does nothing else with the click: no placing, no eating, no swing. |
| `use-stop` | `item-use` | It came up again, or the item left the hand, or a screen opened. |
| `key-down` | `string` | A key `register-key` named went down or up while playing (no screen open). The game's own mapping on that key still runs. `key-down` is sent once per press however many devices (keyboard, touch, controller) hold the key; `key-up` once when the last lets go or a screen opens. |
| `key-up` | `string` |  |
| `wheel` | `f32` | Mouse wheel steps while the mod holds the wheel (`claim-wheel`): positive away from the player, as the hotbar reads them. |

### record `mapping-state`

A mapping as the player has bound it.

| Field | Type | |
| --- | --- | --- |
| `label` | `string` | The bound key's name as Controls shows it: `W`, `Space`, `LMB`. |
| `down` | `bool` | Held down now (as of this frame for a mod with a `frame` hook, else this tick). |

| Function | Signature | What it does |
| --- | --- | --- |
| `focused` | `func() -> bool` | API level 77: whether gameplay currently receives input. False while a screen, title, sign editor or book has focus; touch/controller key events are routed only while true. |
| `set-aim-assist` | `func(config: option<aim-assist>) -> result<_, string>` | API level 27: replaces this mod's aim assist; none turns it off. Several mods: each field takes its weakest value (enabled only if every mod that set it enabled it). Targets must match every mod's list. Errors leave the previous config intact. |
| `look-device` | `func() -> look-device-kind` | API level 27: the device that turned the view last frame, so a settings page can show the right preview text. Defaults to mouse; unchanged until another look movement. |
| `set-touch-button` | `func(name: string, button: option<touch-button>) -> result<_, string>` | API level 20: set/remove a button for a registered key (at most four per mod). A finger sends key-down/key-up and consumes the touch. Clamped fully on screen, including the small button's outer selection ring. Hit area at least 24x24, centred. Game-mode slot artwork, or a plain plate under 20 px; lit adds a gold frame. Player touch-layout overrides win over the anchor/offset. Removing an explicit button restores the key's automatic button. |
| `set-auto-button-shown` | `func(name: string, shown: bool) -> result<_, string>` | API level 24: whether a registered key's automatic touch button (one for a key with no `set-touch-button`) starts shown. Automatic buttons start hidden unless the mod asks; the player's own choice (the mod's settings page or Edit Touch Layout) always wins. |
| `set-touch-button-context` | `func(name: string, context: option<touch-context>) -> result<_, string>` | API level 25: set/clear the registered key's default touch visibility context. Both nonempty lists must match; none clears it. The player's Show choice (Always/Riding/Never) wins. Automatic buttons still start hidden unless opted in with set-auto-button-shown. Errors leave the previous context intact. |
| `touch-active` | `func() -> bool` | API level 20: whether the player is using the touch screen (the game's touch controls show while playing). It stays true on screens, so a mod can offer touch buttons on its own. |
| `claim-items` | `func(ids: list<string>)` | The items whose use the mod handles instead of the game, by id (at most 64). Replaces the previous list. |
| `register-key` | `func(name: string, label: string, key: string) -> result<_, string>` | A key of the mod's: `name` comes back in `key-down` and `key-up`, `label` says what it does, `key` is the key as options.txt writes it (`key.keyboard.r`), the default: the player can bind another one on the mod's page in Options > Mods, and that one wins. At most 16; an unknown key is an error. While touch controls are shown, keys without set-touch-button get automatic 20px slot buttons, in registration order down the right side. The player can move or hide them in Edit Touch Layout. Controller Settings > Bindings lists every registered key, unbound by default. A player-chosen button or two-button combination sends the same key-down/key-up events while playing, independently of the keyboard and touch bindings. |
| `held` | `func() -> option<held-item>` | The main hand's stack, as of this tick; none when it is empty. |
| `held-details` | `func() -> option<item-info>` | API level 55: full details of the main-hand stack, as of this tick; none when empty or on the title screen. |
| `poll` | `func() -> list<event>` | The events since the last call, oldest first. |
| `claim-wheel` | `func(on: bool)` | Takes the mouse wheel while playing (true) or gives it back: while taken, its steps are the mod's `wheel` events and the hotbar doesn't move. The game gives it back when the mod stops. |
| `mapping` | `func(name: string) -> option<mapping-state>` | A movement or click mapping as the player has bound it: `key.forward`, `key.left`, `key.back`, `key.right`, `key.jump`, `key.sneak`, `key.sprint`, `key.attack` or `key.use`. None for another name. |
| `clicks-per-second` | `func() -> tuple<u32, u32>` | Clicks of the attack and use buttons in the last second. |

## `canvas`

Access: capability `render`.

Capability `render` (experimental), API level 17: the mod's own pixels on the HUD. Images live on one shared atlas page the game draws from; a mod fills them with `update-image` and shows them in a corner box with `set-corner`, beside the `render` shapes. Also the frame budget a mod with heavy `frame` work asks for, and how much of it is left.

The default epoch mode uses elapsed wall time (host calls included); `HORIZON_MODS_LIMIT=fuel` retains instruction accounting. Internally 1,000,000 epoch work units represent 1 ms, while `work-left` stays normalized to about 1,000,000 at call start in both modes. Frame grants retain microsecond precision; requests affect subsequent frame calls and never extend the current hard limit. See [the budget guide](../mods.md).

### type `corner`

`type corner = corner`

### type `rect`

`type rect = rect`

### type `point`

`type point = point`

### type `fill-shape`

`type fill-shape = fill-shape`

### type `quad-shape`

`type quad-shape = quad-shape`

### type `sprite-shape`

`type sprite-shape = sprite-shape`

### type `text-shape`

`type text-shape = text-shape`

### type `item-shape`

`type item-shape = item-shape`

### type `image`

An image of the mod's, from `create-image`.

`type image = u32`

### record `image-shape`

Part of an image, drawn stretched into a rectangle.

| Field | Type | |
| --- | --- | --- |
| `image` | `image` |  |
| `src` | `rect` | The texels of the image drawn (clipped to it). |
| `dst` | `rect` | Where, in GUI pixels from the box's top left. |
| `tint` | `u32` | A tint, 0xAARRGGBB: 0xFFFFFFFF draws the image as it is, a lower alpha fades it. |
| `round` | `bool` | Clipped to the circle inscribed in `dst` (a round minimap). |

### variant `shape`

What a canvas corner box holds.

| Case | Payload | |
| --- | --- | --- |
| `image` | `image-shape` |  |
| `fill` | `fill-shape` |  |
| `quad` | `quad-shape` |  |
| `sprite` | `sprite-shape` |  |
| `text` | `text-shape` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `create-image` | `func(width: u32, height: u32) -> result<image, string>` | A new image of `width` × `height` texels (each side 1 to 1024; at most 1024 × 1024 texels for all of a mod's images together), on the shared mod-image atlas page. It starts transparent. An error when a side is out of range, the mod's share is used up or the page is full. |
| `update-image` | `func(image: image, x: u32, y: u32, width: u32, height: u32, rgba: list<u8>) -> result<_, string>` | Replaces the texels from (`x`, `y`) to (`x + width`, `y + height`) of `image` with `rgba` (`width × height × 4` bytes, straight alpha, rows top first). Shown from the next frame. At most 1024 KiB a frame for each mod: past it, an error and nothing changes. An unknown image, a rectangle outside it or the wrong number of bytes is an error. |
| `drop-image` | `func(image: image)` | Frees `image` and its place on the page; an unknown one is ignored. A mod's images go when it stops. |
| `set-corner` | `func(corner: corner, width: f32, height: f32, shapes: list<shape>)` | Replaces the mod's canvas box: shapes in GUI pixels from the top left of a `width` × `height` box that the game places in `corner`, stacked with the game's overlays, the mods' panels and their `render` corner panels, under the status effects at the top right; hidden with the HUD (F1), and the top left gives way to the debug screen (F3). Up to 1024 shapes; an image shape of an unknown image draws nothing. |
| `set-placed` | `func(anchor: corner, dx: f32, dy: f32, width: f32, height: f32, shapes: list<shape>)` | API level 18: replaces the mod's canvas box, offset inward from the anchor in GUI pixels, clamped fully on screen. Same limits as set-corner; independent of corner stacking and hidden with F1. |
| `set-box-key` | `func(name: option<string>) -> result<_, string>` | API level 21: a finger on the drawn canvas box sends key-down for this input.register-key name, and lifting sends key-up. Only while playing with touch controls shown; consumes the touch. Game and mod touch buttons win overlaps. none restores the default of taking no touches. An unknown key name is an error. |
| `open-canvas-screen` | `func(title: string, shapes: list<shape>)` | API level 18: opens the mod's full-window canvas (capabilities ui and render). Up to 4096 shapes in GUI pixels from the window top left, clipped to the window. Hides its HUD box; Escape sends ui-events.closed. |
| `set-canvas-screen` | `func(shapes: list<shape>)` | Replaces the open canvas screen's shapes; ignored without a screen. |
| `set-screen-items` | `func(items: list<item-shape>)` | API level 28: replaces the open canvas screen's item layer (ui and render). Ignored without this mod's canvas screen. First 256 items; unknown ids draw nothing. render.item-shape: GUI-pixel top left, scale 1 = 16 x 16, scale clamped to 0..16 (nonfinite becomes 1); nonfinite positions become 0. When nonempty, draw non-text shapes in list order, then items in list order, then text shapes in list order. No count overlays; use text. set-canvas-screen retains items; opening/reopening or closing clears them. |
| `set-box-items` | `func(items: list<item-shape>)` | API level 28: same item layer for the existing corner/placed box, in GUI pixels from its top left. First 256; same sanitizing and draw order as set-screen-items. Placed boxes clip items too. Ignored without a box; set-corner, set-placed and clear-corner clear its items. Needs render only. |
| `close-canvas-screen` | `func()` | Closes the mod's canvas screen without a closed event. |
| `clear-corner` | `func()` | Removes the mod's canvas box. |
| `request-frame-budget` | `func(micros: u32) -> u32` | Asks for a CPU budget for each `frame` call, in microseconds: 100 by default, at most 500, or 4000 while this mod's canvas screen is open. Remembers the request: closing the screen immediately restores the 500 maximum; reopening reapplies a larger request. Thermal pressure may limit screens to 500 too. Returns what is granted now (the Mods page shows it). The frame hook's hard call limit always wins, with headroom to return. The mod has no clock: `work-left` says how much of the soft budget is left. |
| `work-left` | `func() -> u64` | How much of this hook call's budget is left, about 1000000 at its start and 0 once it is spent: a mod that works `while work-left() > reserve` keeps to its budget. In `frame` calls the budget is the granted one, measured on this device as the mod runs (host calls included); in other hooks it is the hook's own work limit. Spending past it is allowed up to the hook's hard limit, past which the mod is stopped. |

## `client-world`

Access: capability `world-read`.

Capability `world-read` (experimental), API level 17: the blocks, biomes and light the player's game has loaded, as the window shows them, in single player and on any server alike (nothing the server didn't send), read in whole chunks for minimaps; and the block table and textures of the loaded resource packs.

### enum `entity-category`

| Case | |
| --- | --- |
| `hostile` |  |
| `passive` |  |
| `neutral` |  |
| `water` |  |
| `ambient` |  |
| `player` |  |
| `own-tamed` |  |
| `other-tamed` |  |
| `other` |  |

### record `entity-dot`

| Field | Type | |
| --- | --- | --- |
| `x` | `f64` |  |
| `y` | `f64` |  |
| `z` | `f64` |  |
| `yaw` | `f32` |  |
| `kind` | `u32` | Index in entity-kinds; table stable until mods/resources reload. |
| `category` | `entity-category` |  |

### record `dimension-info`

The player's dimension.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | `minecraft:overworld`, ... |
| `min-y` | `s32` | Its lowest block y and its height in blocks. |
| `height` | `u32` |  |
| `ceiling` | `bool` | It has a roof (the Nether's bedrock ceiling). |

### enum `tint-source`

Where a face's colour comes from, besides its texture.

| Case | |
| --- | --- |
| `none` |  |
| `grass` |  |
| `foliage` |  |
| `dry-foliage` |  |
| `water` |  |
| `constant` | The state's `constant-tint` (a lily pad, a redstone wire's power, a stem's age). |

### record `face`

What a block state's model draws on one side: its first face there.

| Field | Type | |
| --- | --- | --- |
| `sprite` | `u32` | Its texture, an index into `block-states.sprites`; 0xFFFFFFFF when the side draws nothing. |
| `tint` | `tint-source` |  |

### record `block-states`

Every block state the game knows, as the loaded resource packs draw them (`block-table`). The lists by state are indexed by state id (`columns`' ids).

| Field | Type | |
| --- | --- | --- |
| `version` | `u64` | Changes when the resource packs reload: build colours again then. |
| `blocks` | `list<string>` | The blocks, `minecraft:grass_block`, ... |
| `sprites` | `list<string>` | The texture names faces use, `block/grass_block_top` (a mod's with its namespace), for `texture`. |
| `state-block` | `list<u16>` | Each state's block, an index into `blocks`. |
| `state-flags` | `list<u16>` | Each state's facts, bits from the lowest: air (1), drawn as nothing (2: a barrier, light), water (4), lava (8), waterlogged (16), see-through like glass or leaves (32), no collision like a plant (64), a full face on top (128); and the light it gives (0 to 15) << 8. |
| `state-top` | `list<face>` | What each state draws facing up, and facing south; a model with nothing flat on either (a flower's crossed planes) gives its first face for both. |
| `state-side` | `list<face>` |  |
| `constant-tint` | `list<u32>` | Each state's tint for tint source `constant`, 0xRRGGBB (0 when none). |
| `map-color` | `list<u32>` | Each state's vanilla map colour, 0xRRGGBB (0 for none): a fallback. |

### record `texture-pixels`

A texture's pixels: its first frame when it is animated, at the size the game holds block textures (every one the same).

| Field | Type | |
| --- | --- | --- |
| `width` | `u32` |  |
| `height` | `u32` |  |
| `rgba` | `list<u8>` | `width × height × 4` bytes, straight alpha, rows top first. |

### variant `layer`

Which block of each column `columns` reads.

| Case | Payload | |
| --- | --- | --- |
| `surface` |  | The top block (what is under the open sky). |
| `below` | `s32` | The floor under this height: the first block going down from it (it included), as the game's own minimap maps caves and the Nether. |

### record `chunk-columns`

A chunk's 256 columns, x fastest: column `z * 16 + x`.

| Field | Type | |
| --- | --- | --- |
| `revision` | `u64` | The chunk's change counter, as `changes` counts: the same value means the same blocks. |
| `tops` | `list<s16>` | Each column's top block's y in the layer, water and lava included; -32768 for none (air all the way down). |
| `states` | `list<u32>` | For each column, `depth` state ids from its top block down (air below the world's bottom). |
| `water` | `list<u8>` | Each column's water depth from its top block down (0 when the top block isn't water), at most 255. |
| `light` | `list<u8>` | The light just above each top block: sky light << 4 \| block light. |
| `tints` | `list<u32>` | Each column's grass, foliage and water colours, 0xRRGGBB, three per column, at its top block's biome (as the game draws them, before the biome blend). |

### record `prepared-chunk`

API level 23: columns after skipping their leading see-through states.

| Field | Type | |
| --- | --- | --- |
| `columns` | `chunk-columns` | As `columns`, with only tops and states changed. Water, light, tints (including the original top's biome colours) and revision stay exactly as read; light is not resampled at the lowered top. |
| `skips` | `list<u8>` | 256 counts, x fastest. Zero for an empty column, a solid first state, or no solid within depth. Otherwise the first solid's index k. |
| `skipped-states` | `list<u32>` | Original leading k states for each nonzero skip, top down, in column order, concatenated without padding. The skips are their lengths: no per-column lists or allocations. Use these states with the mod's albedos to compute plant/glass overlay colours. |

### record `harvest-info`

API level 24: what mines a block, from its loaded tags (content mods' included).

| Field | Type | |
| --- | --- | --- |
| `tools` | `list<string>` | Tools that mine it faster than a hand: any of "pickaxe", "axe", "shovel", "hoe" (in that order), as the game's own tool rules (content mods' included) decide. |
| `tier` | `option<string>` | The lowest material whose tool drops it: "wooden", "stone", "iron", "diamond" or "netherite"; none when it needs no tool (or no such tool drops it). |
| `tier-tool` | `option<string>` | The tool of `tier` that drops it ("pickaxe"...), when there is one. |
| `needs-tool` | `bool` | It drops nothing unless broken with the right tool. |
| `held-drops` | `bool` | The item in the player's main hand would drop it (true when it needs no tool). |
| `hardness` | `f32` | Its destroy time (hardness); negative for unbreakable. |

| Function | Signature | What it does |
| --- | --- | --- |
| `entities-near` | `func(radius: f32, max: u32) -> result<list<entity-dot>, string>` | API level 45: loaded living entities, local player excluded, nearest first in a 3D sphere. Radius finite and 0..64, max 0..256; invalid inputs are errors. At most 4 calls per mod per frame; excess is an error. Snapshot capped at the nearest 256 within 64 blocks, no network traffic. |
| `entity-kinds` | `func() -> result<list<string>, string>` | API level 45: namespaced types indexed by entity-dot.kind, sorted by id. Empty outside a world; client mods only, capability world-read. |
| `block-at` | `func(x: s32, y: s32, z: s32) -> option<string>` | API level 20: the client-loaded block state, e.g. minecraft:oak_log[axis=y]. None for unloaded chunks and on the title screen. |
| `dimension` | `func() -> option<dimension-info>` | The player's dimension; none on the title screen. |
| `block-table` | `func() -> block-states` | The block table (about 30000 states: read it in `init` or when its version changes, not every frame). Empty lists on a game without block models (a dedicated server). |
| `table-version` | `func() -> u64` | The block table's `version` now, without reading the table: cheap enough to ask every tick, to know when the packs reloaded. |
| `texture` | `func(name: string) -> option<texture-pixels>` | A texture by its name in `block-states.sprites`, from the loaded resource packs (a higher pack's over a lower one's); none for one no block model uses. |
| `columns` | `func(chunks: list<tuple<s32, s32>>, layer: layer, depth: u8) -> result<list<option<chunk-columns>>, string>` | The chunks at these chunk coordinates (block x >> 4, z >> 4), each column's `depth` blocks (1 to 16) from the top in `layer`; none for a chunk the game hasn't loaded. At most 16 chunks a call: more, or a depth out of range, is an error. |
| `set-see-through` | `func(states: list<u32>) -> result<_, string>` | API level 23: replaces this mod's see-through state set (at most 65536 ids; duplicates allowed). Empty initially; unlisted ids are solid. Register again after a block-table/looks rebuild. Other mods' sets are independent. An error leaves the previous set intact. |
| `prepared-columns` | `func(chunks: list<tuple<s32, s32>>, layer: layer, depth: u8) -> result<list<option<prepared-chunk>>, string>` | API level 23: the same order, missing chunks and limits as `columns`. For each nonempty column, find the first state not in this mod's see-through set within depth. If its index k > 0, lower the top by k, shift states up by k and pad with the original deepest state. k == 0 or no solid found leaves the column unchanged (skip zero). Fixed-size data stays in flat primitive lists for cheap guest lifting. |
| `harvest` | `func(block: string) -> option<harvest-info>` | API level 24: a block id or state's harvest facts, for the player's held item; none for an unknown block or on the title screen. |
| `changes` | `func(since: u64, radius: u32) -> tuple<u64, list<tuple<s32, s32>>>` | The chunks within `radius` chunks of the player (at most 64) whose change counter moved past `since`: changed, loaded or unloaded since (an unloaded one now reads none), nearest first, at most 4096. Returns the counter now, for the next call; 0 asks for every loaded chunk. |
| `light` | `func(x: s32, y: s32, z: s32) -> option<u8>` | Light at a block, sky light << 4 \| block light; none where no chunk is loaded. |
| `biome` | `func(x: s32, y: s32, z: s32) -> option<string>` | The biome at a block (`minecraft:plains`), as the chunk stores it (one per 4 × 4 × 4 cell); none where no chunk is loaded. |

## `events`

Access: exported by the mod: the game calls it.

What the game calls. Only the hooks `init` asks for are ever called.

### record `registration`

| Field | Type | |
| --- | --- | --- |
| `commands` | `list<string>` | Chat commands, without the slash. A name vanilla already uses is refused (vanilla's command runs). |
| `tick` | `bool` | Call `tick` every game tick (20 per second while playing). |
| `frame` | `bool` | Call `frame` every rendered frame. Budget: 0.1 ms. |
| `chat` | `bool` | Call `chat` for each chat line the player receives. |

| Function | Signature | What it does |
| --- | --- | --- |
| `init` | `func() -> result<registration, string>` | Once, after loading. An error keeps the mod off and is shown. |
| `tick` | `func(tick: u64)` | Each game tick while in a world, with the game's tick counter. |
| `frame` | `func(seconds: f32)` | Each rendered frame, with the seconds since the last one. |
| `command` | `func(name: string, args: string) -> result<option<string>, string>` | `/name args`: ok(some(text)) is shown as feedback, err(text) in red. |
| `chat` | `func(text: string)` | Each chat line the player receives, as plain text. |

## `recipes`

Access: capability `recipes`.

Capability `recipes` (experimental): the recipes and items the game knows, for recipe viewers. In single player and on Horizon's servers they are the world's; on any other server they are vanilla 26.3's (a client is sent no others), while `known` follows that server's book.

### record `stack`

An item of `items`, by its index there, with a count and the components it has beyond the item's own, in vanilla's item syntax (`[potion_contents={potion:"minecraft:swiftness"}]`), or "".

| Field | Type | |
| --- | --- | --- |
| `item` | `u32` |  |
| `count` | `u32` |  |
| `components` | `string` |  |

### enum `kind`

The station a recipe is made at.

| Case | |
| --- | --- |
| `crafting-shaped` |  |
| `crafting-shapeless` |  |
| `smelting` |  |
| `blasting` |  |
| `smoking` |  |
| `campfire` |  |
| `stonecutting` |  |
| `smithing` |  |
| `brewing` |  |

### record `recipe`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | `minecraft:oak_planks`. |
| `kind` | `kind` |  |
| `category` | `string` | The recipe book's tab (`crafting_building_blocks`, `furnace_food`), or "". |
| `group` | `string` | Recipes the book shows on one button share a group, or "". |
| `width` | `u32` | A shaped recipe's grid: `slots` holds its cells row by row. 0 for the other kinds. |
| `height` | `u32` |  |
| `slots` | `list<list<stack>>` | Each slot's stacks, any one of which fits; an empty list is an empty cell. Cooking and stonecutting: the input. Smithing: the template, the base, the addition. Brewing: the bottle, the reagent. |
| `results` | `list<stack>` | What it makes; several when that varies (a trim on any armour). |
| `cooking-time` | `u32` | Cooking: game ticks and experience; 0 for the other kinds. |
| `experience` | `f32` |  |
| `book-id` | `s32` | The recipe book's id for it (one per way the book shows it), as `known` lists them; -1 for the kinds the book doesn't show (campfire, stonecutting, smithing, brewing). |

### record `item`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | `minecraft:diamond`, `<mod>:<path>`. |
| `name` | `string` | In the player's language. |
| `tags` | `list<string>` | Its item tags, without the `#`. |

| Function | Signature | What it does |
| --- | --- | --- |
| `items` | `func() -> list<item>` | Every item, in the registry's order: `stack.item` indexes this list. |
| `all` | `func() -> list<recipe>` | Every recipe: the book's in its order, then campfire, stonecutting, smithing and brewing. They don't change while a world is open. |
| `known` | `func() -> list<s32>` | The `book-id`s of the recipes the player's recipe book holds now. |
| `place` | `func(book-id: s32, all: bool) -> result<_, string>` | Places a recipe in the open screen's grid as a click in the recipe book does (`ServerboundPlaceRecipePacket`): the inventory's grid or a crafting table, furnace, blast furnace or smoker. `all` places as many as the items allow, as with Shift. Refused while no such screen is open, for spectators, for a recipe the player's book doesn't hold and for one that can't be placed; one missing items shows as a ghost in the grid, as in the book. |
| `give` | `func(stack: stack) -> result<_, string>` | Creative mode only: gives the player the stack, as taking it from the creative inventory does (`ServerboundSetCreativeModeSlot`): the selected slot first, then the hotbar, then the inventory. The count is cut to one stack of the item (64, 16 or 1). |

## `browser`

Access: capability `ui`.

Capability `ui` (experimental): a recipe viewer's panel beside the game's inventory and container screens (not the creative inventory), on the right of the screen. The game draws it with its own widgets and slots, pages it and keeps its search box; the mod says what it holds. The first loaded mod with a panel shows.

### record `stack`

An item to show: its id, a count (1 draws none) and its components beyond the item's own, in vanilla's item syntax, or "".

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |
| `components` | `string` |  |

### record `click`

A click on an item of the panel, by its index in `set-items`'s list.

| Field | Type | |
| --- | --- | --- |
| `index` | `u32` |  |
| `right` | `bool` |  |

### record `item-key`

A key the mod registered (`input.register-key`) went down while the pointer was on an item: a slot of the screen's, or the panel's.

| Field | Type | |
| --- | --- | --- |
| `key` | `string` |  |
| `stack` | `stack` |  |

### record `slot-click`

A click on a slot of a recipe the panel shows (`set-recipes`).

| Field | Type | |
| --- | --- | --- |
| `recipe` | `u32` | The recipe's index in `set-recipes`'s list and the slot's in it; the results come after the slots. |
| `slot` | `u32` |  |
| `stack` | `stack` | The stack the slot showed at that moment. |
| `right` | `bool` |  |

### variant `event`

| Case | Payload | |
| --- | --- | --- |
| `clicked` | `click` |  |
| `search` | `string` | The search box's text, each time the player changes it. |
| `key` | `item-key` |  |
| `slot-clicked` | `slot-click` |  |
| `action` | `u32` | The action button of the recipe at this index in `set-recipes`'s list. |
| `page` | `u32` | The player turned the recipes' page (`set-recipes`): the index of the first recipe now shown. |
| `back` |  | The back button of `set-recipes`. |
| `tab` | `u32` | The player picked the tab at this index of `set-recipes`' tabs. |

### enum `layout`

How the game lays out a recipe of `set-recipes`.

| Case | |
| --- | --- |
| `grid` | A crafting grid of `width` x `height` slots, an arrow and the result. |
| `cooking` | One input over a flame, an arrow and the result (furnaces, smokers, campfires). |
| `single` | One input, an arrow and the result (the stonecutter). |
| `smithing` | Template, base and addition, an arrow and the result. |
| `brewing` | A potion and an ingredient, an arrow and the result. |

### record `recipe-view`

A recipe to show. Each slot, and the result, cycles through its stacks, one a second; an empty slot shows nothing.

| Field | Type | |
| --- | --- | --- |
| `layout` | `layout` |  |
| `width` | `u32` | The grid's size (`grid` only), at most 3 x 3. |
| `height` | `u32` |  |
| `slots` | `list<list<stack>>` |  |
| `results` | `list<stack>` |  |
| `note` | `string` | A short line under the recipe (a cooking time), or "". |
| `action` | `option<bool>` | The action button beside it: none, enabled, or shown greyed. |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-items` | `func(items: list<stack>)` | The panel's items, at most 8192 (an empty list hides the panel). |
| `set-recipes` | `func(title: string, tabs: list<stack>, tab: u32, recipes: list<recipe-view>)` | Shows these recipes in the panel instead of its items, as many as fit a page, under `title` and a back button, with a row of `tabs` (each an icon; `tab` is the selected one) between them; an empty list of recipes shows the items again. At most 256 recipes and 16 tabs. |
| `poll` | `func() -> list<event>` | What the player did on the panel since the last poll, at most 256 kept. |

## `browser-ext`

Access: capability `recipes` for data queries, `ui` for panel functions.

API level 19: browser extensions. Data queries need capability `recipes`; all other functions need capability `ui` (experimental).

### type `recipe`

`type recipe = recipe`

### type `item`

`type item = item`

### type `stack`

`type stack = stack`

### type `click`

`type click = click`

### type `recipe-view`

`type recipe-view = recipe-view`

### record `recipe-layout`

A reusable custom recipe layout. Position values are grid-cell indexes; `inputs[n]` positions input slot n; the single result uses `results[0]`.

| Field | Type | |
| --- | --- | --- |
| `width` | `u32` |  |
| `height` | `u32` |  |
| `inputs` | `list<u32>` |  |
| `results` | `list<u32>` |  |
| `note` | `option<string>` |  |

### record `item-fact`

What the game knows of an item beyond `recipes.items`: from its components, the same for vanilla and content-mod items.

| Field | Type | |
| --- | --- | --- |
| `item` | `u32` | The item's index in `recipes.items`. |
| `burn-ticks` | `u32` | `minecraft:cooking_fuel`: ticks it burns in a furnace, 0 when it is no fuel. |
| `compost-chance` | `f32` | `minecraft:compostable`: the chance one raises a composter's level (0 to 1), 0 when not. |
| `repaired-by` | `list<u32>` | `minecraft:repairable`: the items (indexes in `recipes.items`) that repair it in an anvil. |

### record `other-recipe`

A recipe whose type the game doesn't know (a mod's own, `iceandfire:dragonforge`), as its file.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `kind` | `string` |  |
| `json` | `string` |  |

### record `placed-slot`

A slot placed in a custom recipe's box, in GUI px from the box's top left; it cycles through its stacks like the standard layouts' slots.

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `stacks` | `list<stack>` |  |

### record `placed-text`

Text in the box (`color` 0xRRGGBB), drawn with the game's font and shadow.

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `text` | `string` |  |
| `color` | `u32` |  |

### record `placed-sprite`

One of the game's GUI sprites (`gui/sprites/...` names, e.g. `container/furnace/lit_progress`, `recipe_book/...`); an unknown name draws nothing.

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `sprite` | `string` |  |

### record `custom-view`

A recipe the mod lays out itself. At most 9 slots, 16 texts, 16 sprites; the box at most 160 x 120. The panel is 2 to 12 slots (36 to 216 GUI px) wide, about 108 at GUI scale 3 on a 1280 x 720 window: a wider box runs off the screen's edge, so keep boxes narrow.

| Field | Type | |
| --- | --- | --- |
| `width` | `u32` |  |
| `height` | `u32` |  |
| `slots` | `list<placed-slot>` |  |
| `result` | `option<placed-slot>` |  |
| `texts` | `list<placed-text>` |  |
| `sprites` | `list<placed-sprite>` |  |
| `action` | `option<bool>` | The action button beside it (as `browser.recipe-view.action`). |

### variant `recipe-entry`

| Case | Payload | |
| --- | --- | --- |
| `standard` | `recipe-view` |  |
| `custom` | `custom-view` |  |

### variant `event`

| Case | Payload | |
| --- | --- | --- |
| `bookmark-clicked` | `click` | A click on the bookmark panel's item at this index of `set-bookmarks`. |

### record `item-lines`

Extra tooltip lines for some of a panel's items.

| Field | Type | |
| --- | --- | --- |
| `index` | `u32` | The item's index in `browser.set-items` (or `set-bookmarks` for the bookmark panel). |
| `lines` | `list<string>` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-layout` | `func(layout: recipe-layout) -> result<_, string>` | API level 72: layout for subsequent `set-recipes` calls. Grid dimensions are 1..6 cells, positions must fit the grid, and errors leave the previous layout unchanged. |
| `item-facts` | `func() -> list<item-fact>` | Capability `recipes`. One entry per item with any fact; others are left out. |
| `other-recipes` | `func() -> list<other-recipe>` | Capability `recipes`. The world's recipes of types `recipes.all` can't express, from its data and content mods. Empty on servers that are not Horizon (a client is sent no recipe files). At most 4096, each file at most 16 KiB. |
| `recipe-count` | `func() -> u32` | Capability `recipes`. How many recipes `recipes.all` holds. |
| `recipes-page` | `func(start: u32, count: u32) -> list<recipe>` | Capability `recipes`. `count` recipes of `recipes.all` from index `start`, in the same order (fewer at the end, none past it). At most 2048 a call. For big packs, where one `recipes.all` call costs more than a frame's fuel. |
| `items-page` | `func(start: u32, count: u32) -> list<item>` | Capability `recipes`. API level 35: `count` items of `recipes.items` from index `start`, in the same registry order (fewer at the end, none past it). At most 2048 a call. For big packs and resume/reload, where one `recipes.items` call costs more than a frame's fuel. |
| `set-recipes` | `func(title: string, tabs: list<stack>, tab: u32, recipes: list<recipe-entry>)` | `browser.set-recipes` with custom layouts mixed in. Same limits, same events (`browser.event.slot-clicked` counts a custom recipe's slots in order, then its result). |
| `set-bookmarks` | `func(items: list<stack>)` | A second panel left of the screen's window, as JEI's bookmarks (an empty list hides it). At most 1024. Hidden while the screen's recipe book is open. |
| `set-item-lines` | `func(bookmarks: bool, lines: list<item-lines>)` | Extra tooltip lines under these items' names, for the main panel (`bookmarks` false) or the bookmark panel. Replaces earlier ones for that panel. At most 8 lines of 128 characters per item, 8192 items. Dropped when that panel's items change (`set-items` / `set-bookmarks`). |
| `keep-empty` | `func(keep: bool)` | With true, an empty `browser.set-items` keeps the panel and its search box up. |
| `poll` | `func() -> list<event>` | What the player did on the bookmark panel since the last poll, at most 256 kept. |

## `browser-events`

Access: exported by the mod: the game calls it.

API level 72: optional notification for capability `ui`.

| Function | Signature | What it does |
| --- | --- | --- |
| `panel-opened` | `func()` | The recipe panel became visible; refresh items or recipes if needed. |

## `players`

Access: capability `players`.

Capability `players`, server mods only (manifest `api = "0.3"`, experimental): the players on the server, and messages to them.

### record `claimed-stack`

API 38: a real stack with its full component patch, as collected drops.

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |
| `components` | `option<list<u8>>` |  |

### record `player-damage`

| Field | Type | |
| --- | --- | --- |
| `player` | `string` |  |
| `amount` | `f32` | Health plus absorption actually lost, after armor/effects. |
| `source-kind` | `string` | Registered damage type id. |
| `attacker-mob` | `option<u32>` |  |

### record `point`

A vector or position in blocks, with finite components.

| Field | Type | |
| --- | --- | --- |
| `x` | `f64` |  |
| `y` | `f64` |  |
| `z` | `f64` |  |

### record `claimed-death`

API 38: a death whose drops a mod kept with `server-hooks.set-death-drops`.

| Field | Type | |
| --- | --- | --- |
| `player` | `string` |  |
| `dimension` | `string` |  |
| `at` | `point` |  |
| `drops` | `list<claimed-stack>` | The stacks as the game saw them, with full component patches. |

### record `equipment-slots`

Registry ids, none for an empty slot. Distinct name from equipment (WIT).

| Field | Type | |
| --- | --- | --- |
| `head` | `option<string>` |  |
| `chest` | `option<string>` |  |
| `legs` | `option<string>` |  |
| `feet` | `option<string>` |  |
| `main-hand` | `option<string>` |  |
| `off-hand` | `option<string>` |  |
| `hotbar` | `list<option<string>>` | Exactly nine hotbar slots, in order. |

### record `teleport-target`

Yaw and pitch in degrees as F3 shows them; none keeps the player's current view.

| Field | Type | |
| --- | --- | --- |
| `dimension` | `string` |  |
| `at` | `point` |  |
| `yaw` | `option<f32>` |  |
| `pitch` | `option<f32>` |  |

### enum `game-mode`

| Case | |
| --- | --- |
| `survival` |  |
| `creative` |  |
| `adventure` |  |
| `spectator` |  |

### record `player`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | The player's UUID, `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`. |
| `name` | `string` |  |
| `x` | `f64` | Feet position, in blocks. |
| `y` | `f64` |  |
| `z` | `f64` |  |
| `dimension` | `string` | `minecraft:overworld`, `minecraft:the_nether`, ... |
| `game-mode` | `game-mode` |  |
| `health` | `f32` | Hit points as vanilla counts them: 20 is full health without effects. |

### record `look`

Where a player looks.

| Field | Type | |
| --- | --- | --- |
| `yaw` | `f32` | Degrees, as F3 shows them (0 south, 90 west). |
| `pitch` | `f32` | Degrees: -90 looks straight up, 90 straight down. |

### record `block-hit`

The block a player clicked, and its face (down, up, north, south, west, east).

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |
| `face` | `string` |  |

### record `item-use`

| Field | Type | |
| --- | --- | --- |
| `player` | `string` |  |
| `item` | `string` |  |
| `hand` | `string` | main_hand or off_hand. |
| `sneaking` | `bool` |  |
| `target` | `option<block-hit>` |  |

### record `attack`

| Field | Type | |
| --- | --- | --- |
| `player` | `string` |  |
| `item` | `option<string>` |  |
| `mob` | `option<u32>` | The mob id used by entities.mobs and entities.near. |
| `target-player` | `option<string>` |  |
| `damage` | `f32` |  |

### record `player-death`

API 31: a player's death as the server saw it, polled like damage-taken.

| Field | Type | |
| --- | --- | --- |
| `player` | `string` | The player's UUID. |
| `dimension` | `string` | Dimension id where they died. |
| `at` | `point` | Feet position at death. |
| `cause` | `option<string>` | The death message's translation key (`death.attack.lava`); none when built from combat. |

### record `player-respawn`

API 31: a player placed by a respawn.

| Field | Type | |
| --- | --- | --- |
| `player` | `string` |  |
| `dimension` | `string` |  |
| `at` | `point` |  |

### record `player-vitals`

API 31: food and experience; health is in `player`.

| Field | Type | |
| --- | --- | --- |
| `food` | `u32` | 0..20. |
| `saturation` | `f32` | 0..food. |
| `xp-level` | `u32` |  |
| `xp-progress` | `f32` | Progress toward the next level, 0..1. |
| `xp-total` | `u32` |  |

### record `active-effect`

API 31: one active status effect.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | Namespaced id, `minecraft:speed`. |
| `ticks` | `s32` | Remaining ticks; -1 is infinite. |
| `amplifier` | `u8` |  |

### variant `item-filter`

API 31: which stacks clear-items removes.

| Case | Payload | |
| --- | --- | --- |
| `item` | `string` | An exact item id. |
| `tag` | `string` | An item tag, without `#`. |
| `mod-data` | `option<string>` | Stacks with the calling mod's custom data: some(v) only value v, none any value. |

| Function | Signature | What it does |
| --- | --- | --- |
| `claimed-deaths` | `func() -> list<claimed-death>` | API 38: the deaths this mod claimed, oldest first, at most 256. Reading does not consume them; the game clears the queue after each server tick. Empty for every mod except the death-drop claimant. |
| `damage-taken` | `func() -> list<player-damage>` | Last tick's accepted damage, at most 256. Reading does not consume it. |
| `heal` | `func(player: string, amount: f32) -> result<_, string>` | Restore health (0..1024), capped by max health; never revive a dead player. |
| `equipment` | `func(player: string) -> option<equipment-slots>` | The online player's authoritative equipment, including changes by inventory calls. |
| `damage-item` | `func(player: string, hand: string, amount: u32) -> result<_, string>` | ItemStack.hurtAndBreak on main_hand or off_hand, including Unbreaking, creative immunity, inventory sync and the item's break sound/particles. |
| `knockback` | `func(player: string, strength: f32, dx: f64, dz: f64) -> result<_, string>` | LivingEntity knockback; dx/dz point away from the attacker. Strength 0..4. The game applies the player's knockback resistance. |
| `push` | `func(player: string, velocity: point) -> result<_, string>` | Add velocity in blocks per tick, each axis -4..4; clients receive the motion. |
| `teleport` | `func(player: string, target: teleport-target) -> result<_, string>` | Moves an online player like vanilla /tp, including across dimensions, resetting fall distance and notifying clients. Errors for an offline player, unknown dimension, non-finite coordinates or angles, or outside the world border. |
| `online` | `func() -> list<player>` | The players online, in the order they joined. |
| `permission-level` | `func(player: string) -> option<u8>` | Vanilla's op permission level, 0..4; none when offline. Single-player with cheats on counts as 4. |
| `facing` | `func(player: string) -> option<look>` | Where an online player looks, by UUID; none when no such player is online. |
| `item-uses` | `func() -> list<item-use>` | Item right clicks during the last tick, oldest first, at most 256. The game's own use of each item still happens. Reading does not consume them. |
| `attacks` | `func() -> list<attack>` | Melee hits players landed during the last tick, oldest first, at most 256. |
| `add-effect` | `func(player: string, id: string, seconds: u32, amplifier: u8) -> result<_, string>` | Apply a registered status effect; zero seconds removes it. Unknown effects or offline players are errors. Players' clients receive the change. |
| `tell` | `func(player: string, text: string) -> bool` | A system message to one player, after the mod's name; false when no player with that id is online. Up to 8 messages per call. |
| `tell-rich` | `func(player: string, component: string) -> result<bool, string>` | API 52: a rich system message to one player, after the mod's name, as a JSON text component: `text`, `color` (a chat colour name or `#RRGGBB`), `bold`, `italic`, `underlined`, `click_event` ({action: run_command \| suggest_command, command} or {action: open_url, url}, http or https), `hover_event` ({action: show_text, value: component}), `extra` (a list of components). A bare string is a component. Depth at most 8, 256 components in all, 4096 characters of text and click values, 64 KiB of JSON; anything else is an error. False when no player with that id is online, or the mod's messages this call are used up (as `tell`). |
| `broadcast` | `func(text: string)` | A system message to every player and the server's log, after the mod's name. Counts toward the same 8 per call. |
| `take-item` | `func(player: string, item: string, count: u32) -> result<u32, string>` | Remove up to count by registry id, main hand first, then the rest of the inventory (including armor and off hand). Creative consumes none but reports count. The return value and subsequent calls see the real inventory now; unknown items or offline players are errors. |
| `give-item` | `func(player: string, item: string, count: u32) -> result<_, string>` | Add plain items to a player's inventory; drop overflow at their feet before that dimension's next tick. At most 100 stacks per call, as /give. Unknown items or offline players are errors. |
| `deaths` | `func() -> list<player-death>` | API 31: players who died during the last tick, oldest first, at most 256. |
| `respawns` | `func() -> list<player-respawn>` | API 31: players placed by a respawn during the last tick, at most 256. |
| `vitals` | `func(player: string) -> option<player-vitals>` | API 31: an online player's food and experience as at the start of the tick; none when offline. |
| `effects` | `func(player: string) -> option<list<active-effect>>` | API 31: an online player's active effects (at most 64) at the start of the tick; none when offline. |
| `set-health` | `func(player: string, health: f32) -> result<_, string>` | API 31: health 0 < h <= 1024, capped at max health; never kills or revives. Deferred. |
| `hurt` | `func(player: string, amount: f32, damage-type: string) -> result<_, string>` | API 31: hurt as vanilla damage of a registered type, 0 < amount <= 1024; armour applies, can kill; creative immune. Deferred. |
| `set-food` | `func(player: string, food: u32, saturation: f32) -> result<_, string>` | API 31: food 0..20 and saturation 0..food. Deferred. |
| `give-experience` | `func(player: string, points: u32) -> result<_, string>` | API 31: Player.giveExperiencePoints, 0..100000 points (no Mending). Deferred. |
| `give-levels` | `func(player: string, levels: s32) -> result<_, string>` | API 31: Player.giveExperienceLevels, -1000..1000; never below level 0. Deferred. |
| `clear-effects` | `func(player: string) -> result<_, string>` | API 31: remove the effects active at the start of the tick. Deferred. |
| `clear-items` | `func(player: string, filter: item-filter, max: u32) -> result<u32, string>` | API 31: like /clear, in main inventory, armour and off hand (main hand first); the items are destroyed, also in creative. max 0 only counts. Returns the count removed (or matching for 0). |
| `play-sound-to` | `func(player: string, name: string, volume: f32, pitch: f32) -> result<_, string>` | API 31: a sound only this player hears, at their position; volume 0..4, pitch 0.5..2. |

## `world`

Access: capability `world`.

Capability `world`, server mods only (manifest `api = "0.3"`, experimental): the blocks of the server's loaded chunks, and changes to them through the server's own block updates.

### record `machine-recipe`

API 36: a crafting recipe reduced to item ids, for machines that undo crafting (the Deconstructing Workbench). Server mods only, capability `world`.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | The recipe's resource id, `minecraft:oak_planks`. |
| `kind` | `string` | One of `crafting-shaped`, `crafting-shapeless`, `smelting`, `blasting`, `smoking`, `campfire`, `stonecutting`, `smithing`, `brewing`. |
| `width` | `u32` | A shaped recipe's grid size; 0 for the other kinds. |
| `height` | `u32` |  |
| `ingredients` | `list<list<string>>` | Accepted item ids per grid cell, row by row (item tags are expanded to the ids that satisfy them; an empty cell is an empty list). For cooking and stonecutting this is the single input; for smithing the template, base and addition. |
| `result` | `string` | The primary result's item id and count. |
| `result-count` | `u32` |  |

### record `dust-color`

API 31: particle options: rgb 0xRRGGBB and scale 0.01..4.

| Field | Type | |
| --- | --- | --- |
| `rgb` | `u32` |  |
| `scale` | `f32` |  |

### enum `blast-kind`

API 31: what an explosion breaks.

| Case | |
| --- | --- |
| `keep` |  |
| `block` |  |
| `tnt` |  |

### record `stack`

API 30: a collected real stack, including its full saved component patch. Components are lossless network NBT, read-only; no guest-selected NBT is applied.

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |
| `components` | `option<list<u8>>` |  |

### record `machine-slot-change`

API 37: one preimage-checked slot change to a loaded machine. `expect` must equal the slot's item, count and full component bytes now (none expects an empty slot); a mismatch drops the entire write. `write` replaces the slot (none empties it).

| Field | Type | |
| --- | --- | --- |
| `slot` | `u32` |  |
| `expect` | `option<stack>` |  |
| `write` | `option<stack>` |  |

### record `stack-info`

API level 28: one slot, including the identity of all saved components.

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |
| `display-key` | `string` | Stable SHA-256 of item id and saved components, excluding count. A display/grouping key, never an item handle or proof of equality. |
| `custom-name` | `option<string>` | Plain text of the custom name, when present. |

### record `stack-info-with-data`

| Field | Type | |
| --- | --- | --- |
| `stack` | `stack-info` |  |
| `data` | `option<string>` |  |

### record `block-change-pos`

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |

### record `transfer-spec`

API 61: one leg of an inventory transfer group.

| Field | Type | |
| --- | --- | --- |
| `source` | `block-change-pos` |  |
| `source-face` | `s32` |  |
| `target` | `block-change-pos` |  |
| `target-face` | `s32` |  |
| `item` | `option<string>` |  |
| `amount` | `u32` |  |

### record `point`

A vector or position in blocks, with finite components.

| Field | Type | |
| --- | --- | --- |
| `x` | `f64` |  |
| `y` | `f64` |  |
| `z` | `f64` |  |

### record `particle-burst`

API 31: a vanilla particle burst. `block` is required for minecraft:block, block_marker, falling_dust, dust_pillar and block_crumble; `dust` for minecraft:dust; others take neither.

| Field | Type | |
| --- | --- | --- |
| `name` | `string` |  |
| `at` | `point` |  |
| `delta` | `point` |  |
| `speed` | `f32` |  |
| `count` | `u32` | 0..256; zero sends one moving delta * speed. |
| `block` | `option<string>` |  |
| `dust` | `option<dust-color>` |  |

### record `break-options`

| Field | Type | |
| --- | --- | --- |
| `keep-tool` | `bool` | Stop before a break that could use the tool's last durability point. |
| `drops-at` | `option<point>` | Landing position for all drops and experience; none means each block. |
| `exhaustion` | `f32` | Food exhaustion per block, 0..1. |

### record `block-change`

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |
| `state` | `string` | `minecraft:oak_log[axis=y]`; properties left out take the block's defaults, `minecraft:stone` alone is the default state. |

### record `world-time`

| Field | Type | |
| --- | --- | --- |
| `day-time` | `u64` | The server's shared Overworld dayTime (not reduced modulo 24000). |
| `game-time` | `u64` |  |
| `is-day` | `bool` | Level.isBrightOutside: not a fixed-time dimension, sky darkening < 4. |
| `raining` | `bool` |  |
| `thundering` | `bool` |  |

### record `chunk-pos`

A chunk column of a dimension, by chunk coordinates (block x >> 4).

| Field | Type | |
| --- | --- | --- |
| `dimension` | `string` |  |
| `x` | `s32` |  |
| `z` | `s32` |  |

### record `item-stack`

A plain item stack; components are not carried by this API.

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `recipes-for-item` | `func(item: string, start: u32, count: u32) -> result<list<machine-recipe>, string>` | API 36: at most `count` (<= 128) crafting recipes whose result is `item`, from index `start` in a stable order; fewer at the end, none past it. Capability `world`, server mods only. An unknown item id is an error. |
| `machine-stacks` | `func(dimension: string, pos: block-change-pos) -> option<list<option<stack>>>` | API 37: read a loaded block's real slots, including their full saved component patches (lossless network NBT bytes, as API 30's collected drops). None when the block has no container or is unloaded; at most 256 slots. |
| `set-machine-stacks` | `func(dimension: string, pos: block-change-pos, changes: list<machine-slot-change>) -> result<_, string>` | API 37: queue a preimage-checked slot write to a loaded machine, applied after this hook batch. Unrelated slots and their components are left untouched. At most 64 calls and 256 changed slots per mod per tick; `ok` means queued, not applied. Capability `world`, server mods only. |
| `transfer-items-batch` | `func(dimension: string, legs: list<transfer-spec>) -> result<u32, string>` | API 61: inventory-only all-or-nothing transfer group, 1..8 legs, 8 groups/mod/tick, sharing transfer-items' 64-call/256-item budgets. Checks every leg now; any error queues nothing. Apply runs legs in list order against earlier outputs, rolling back all legs if one moves zero. Each successful leg moves 1..its quoted amount. Composters are excluded. Failed attempts consume budget; cancellation is dropping the group, with no container notifications. No new listener export. |
| `transfer-items` | `func(dimension: string, source: block-change-pos, source-face: s32, target: block-change-pos, target-face: s32, item: option<string>, amount: u32) -> result<u32, string>` | API 53: queue a hopper-style move of up to `amount` (1..64) items from the container at `source`, through its side `source-face`, into the one at `target`, through its side `target-face` (vanilla 0..5: down, up, north, south, west, east). `item` (a registry id) moves only that item. One item at a time as a hopper does: an item the destination refuses stays in its slot, so nothing is lost or duplicated. Applied after this hook batch and rechecked then; the amount returned is the most that can move, and less moves when either container changed. Both containers must be loaded, in this dimension, and differ. At most 64 calls and 256 moved items per mod per tick. Capability `world`, server mods only. |
| `spawn-particles` | `func(dimension: string, particles: particle-burst) -> result<_, string>` | API 31: 64 calls and 4096 particles/mod/tick, sent to players near `at`. Deferred. |
| `explode` | `func(dimension: string, center: point, radius: f32, fire: bool, blast: blast-kind) -> result<_, string>` | API 31: Level.explode with no source, 0 < radius <= 8, 4/mod/tick; mob_griefing off keeps blocks and fire. Deferred. |
| `make-block-fall` | `func(dimension: string, pos: block-change-pos, expected-state: string, velocity: point, hurts: bool) -> result<_, string>` | API 31: turn an existing block into a falling block. expected-state must equal get-block now and when applied; velocity each axis \|v\| <= 3.9; 16/mod/tick. Deferred. |
| `fluid-flow` | `func(dimension: string, pos: block-change-pos) -> option<point>` | API 31: FluidState.getFlow, the normalised current; none for unloaded chunks or unknown dimensions. |
| `block-data` | `func(dimension: string, pos: block-change-pos) -> result<option<string>, string>` | API 30: only the calling mod's saved UTF-8 value, at most 4096 bytes. |
| `set-block-data` | `func(dimension: string, pos: block-change-pos, data: option<string>) -> result<_, string>` | Deferred, preimage-checked; success is a queue receipt. |
| `destroy-block` | `func(dimension: string, pos: block-change-pos, tool: option<string>, collect: bool) -> result<list<stack>, string>` | Engine loot with a plain tool, 64 requests/mod/tick. Collect returns drops. At most 256 stacks, 64 KiB components/stack, 1 MiB total. On overflow, drops are spawned intact and an error is returned after the break. |
| `set-break-progress` | `func(dimension: string, pos: block-change-pos, stage: s32) -> result<_, string>` | API 30: -1 clears, 0..9 cracks; 64 requests/mod/tick, within 64 blocks. |
| `schedule-tick` | `func(dimension: string, pos: block-change-pos, delay-ticks: u32) -> result<_, string>` | API 29: loaded watched block only, delay 1..72000, 256 pending/mod. Ephemeral: discarded on state change, chunk unload, mod stop or restart. |
| `player-stack-data` | `func(player: string, inv-slot: u32) -> result<option<string>, string>` | API 29: only the calling manifest id's key in minecraft:custom_data. UTF-8, at most 1024 bytes; JSON/base64 may be encoded by the mod. Reads use the storage reservation snapshot. Empty slots return none. |
| `container-stack-data` | `func(dimension: string, pos: block-change-pos, slot: u32) -> result<option<string>, string>` | Read only this mod's value in one loaded container slot; invalid slots/containers error. |
| `player-held-data` | `func(player: string) -> result<option<string>, string>` | Main hand only; also usable inside item callbacks. No callback ABI change. |
| `set-player-stack-data` | `func(player: string, inv-slot: u32, data: option<string>) -> result<_, string>` | Deferred until hooks return; changed/empty slots cancel on apply. None removes only this mod's key, removing an empty component. Bulk containers only. 64 requests/mod/tick shared with storage moves and the two with-data creation functions. Success means queued. |
| `set-container-stack-data` | `func(dimension: string, pos: block-change-pos, slot: u32, data: option<string>) -> result<_, string>` | Queue this mod's value for a bulk container slot; None removes it. Shared 64 requests/mod/tick. |
| `set-player-held-data` | `func(player: string, data: option<string>) -> result<_, string>` | Queue a main-hand data write; selection or stack changes cancel on apply. Shared 64 requests/mod/tick. |
| `give-item-with-data` | `func(player: string, item: string, count: u32, data: option<string>) -> result<_, string>` | Same 100 stacks/call and overflow semantics as players.give-item; component equality prevents merging with plain/differently tagged stacks. |
| `give-item-with-components` | `func(player: string, stack: stack) -> result<_, string>` | API 38: give one stack with its full saved component patch (lossless network NBT bytes, as machine-stacks and claimed drops carry), to an online player. Same count and overflow limits as give-item-with-data. Component equality prevents merging into a differently tagged stack. |
| `spawn-item-with-data` | `func(dimension: string, at: point, item: string, count: u32, data: option<string>) -> result<_, string>` | Same limits as spawn-item, including the shared 16 spawns/mod/tick. |
| `player-stacks-with-data` | `func(player: string) -> result<list<option<stack-info-with-data>>, string>` | Read the 36 main inventory slots with only this mod's data; offline players error. |
| `container-stacks-with-data` | `func(dimension: string, pos: block-change-pos) -> result<list<option<stack-info-with-data>>, string>` | Read one loaded block's slots with only this mod's data; missing containers error. |
| `container-stacks` | `func(dimension: string, pos: block-change-pos) -> option<list<option<stack-info>>>` | API level 28: one loaded block's slots (one half of a double chest). |
| `player-stacks` | `func(player: string) -> option<list<option<stack-info>>>` | API level 28: read an online player's 36 main inventory slots, hotbar first (0..35, as player-to-container's inv-slot); no armor/offhand. UUID or exact online name; none for unknown/offline players. Same stack metadata as container-stacks. Server-thread reservation view at call time: includes earlier moves in this hook batch; read-only. |
| `container-move` | `func(dimension: string, source: block-change-pos, source-slot: u32, destination: block-change-pos, destination-slot: option<u32>, count: u32) -> result<u32, string>` | API level 28: reserve a component-preserving transfer after hooks return. Moves min(count, source count), all or nothing if capacity is insufficient. None selects matching stacks then empty slots. Same-slot moves return zero. Revalidated on apply; a changed endpoint cancels the entire transfer. Bulk storage containers only; special machine slots are read-only. The result is the reserved count; reread next tick to observe completion. |
| `container-to-player` | `func(dimension: string, pos: block-change-pos, slot: u32, count: u32, player: string) -> result<u32, string>` | API level 28: as container-move, into the online player's main inventory. No creative exemption, overflow drops, armor or offhand slots. |
| `player-to-container` | `func(player: string, inv-slot: u32, dimension: string, pos: block-change-pos, count: u32) -> result<u32, string>` | API level 28: main inventory slot 0..35 (hotbar first) into a container. |
| `break-blocks-as` | `func(player: string, blocks: list<block-change-pos>, options: break-options) -> result<_, string>` | API level 20: queue real player breaks, applied after hooks with the live game. Unknown/offline players or over 2048 positions/call or 4096/mod/tick error atomically. At apply time skip air, liquids, unloaded blocks, positions beyond 80 blocks, and unbreakable blocks in survival. Stop if the player leaves or keep-tool triggers. Uses the normal player path (protection, border, loot, XP, wear, stats and updates). Creative gives no drops/wear; the caller's block-broken hook is excluded. |
| `world-seed` | `func() -> u64` | API 43: this world's seed, as an unsigned 64-bit integer. Mods use it with chunk coordinates, never with wall time, for deterministic worldgen: the same seed and chunk always produce the same result. |
| `spawn-point` | `func() -> tuple<string, point, f32>` | The overworld's world spawn: dimension id, position, angle in degrees. |
| `spawn-item` | `func(dimension: string, at: point, item: string, count: u32) -> result<_, string>` | Drop a plain stack in this dimension, count 1..max stack size. At most 16 successful requests per tick per mod, across all hook calls. |
| `block-has-tag` | `func(block: string, tag: string) -> bool` | Whether a block id or state belongs to a loaded block tag (without #). Unknown blocks and tags return false. |
| `play-sound` | `func(dimension: string, at: point, name: string, volume: f32, pitch: f32) -> result<_, string>` | A registered vanilla or loaded content sound in this dimension. |
| `generated-chunks` | `func() -> list<chunk-pos>` | The chunks the server generated for the first time during the last tick (never ones loaded from the save), at most 256, oldest first: where a mod places its own structures, once per chunk. They are loaded now, so `get-block` reads them and `set-blocks` changes them. |
| `time` | `func(dimension: string) -> world-time` | Time and weather in a dimension. Unknown dimensions return zero times and false flags; known dimensions need not have loaded chunks. |
| `can-see-sky` | `func(dimension: string, x: s32, y: s32, z: s32) -> bool` | Level.canSeeSky: sky light 15, independent of time, sky darkening or block light. False for unknown/unloaded chunks and dimensions without skylight. |
| `get-block` | `func(dimension: string, x: s32, y: s32, z: s32) -> option<string>` | The block state at a position in a dimension (`minecraft:overworld`, ...), as `minecraft:oak_log[axis=y]`, as of this call: none where the server has no chunk loaded there. |
| `heightmap` | `func(dimension: string, x: s32, z: s32) -> option<list<s32>>` | The loaded chunk's OCEAN_FLOOR heights, by chunk coordinates (block x >> 4, block z >> 4), as of this call: exactly 256 values, indexed z * 16 + x for local x, z in 0..16. Each is the first Y above the highest opaque block (fluids do not count, leaves do), or the column's minimum Y when empty. None for an unloaded chunk or unknown dimension. Read from the live chunk: a block change that can move a column's height drops that column's cached height, so `/setblock`, `/fill`, players and `set-blocks` show at once once made. Changes this mod queued with `set-blocks` are made after the hook call returns (before the dimension's next tick), so they show from the next call on. |
| `top-block` | `func(dimension: string, x: s32, z: s32, below-y: s32) -> option<s32>` | API level 45: the Y of the highest block that is not air (air, cave air, void air) at block column x, z, at or below `below-y`, read from the loaded chunk's blocks as of this call (no cached height). Fluids, plants and leaves count. None for an unloaded chunk, an unknown dimension, or air all the way down. Queued `set-blocks` show as for `heightmap`. |
| `get-biome` | `func(dimension: string, x: s32, y: s32, z: s32) -> option<string>` | The biome at a position (`minecraft:plains`, ...), as the server stores it (one per 4 x 4 x 4 cell): none where no chunk is loaded. |
| `set-blocks` | `func(dimension: string, blocks: list<block-change>) -> result<_, string>` | Sets blocks as `/setblock` does: the old block entity removed, neighbours and shapes updated, light, and every player told. Every state is checked now (an error queues nothing); the changes are made in order after this call returns, before that dimension's next tick; one in a chunk not loaded then is skipped. At most 4096 per call. |
| `set-loot-table` | `func(dimension: string, x: s32, y: s32, z: s32, table: string) -> result<_, string>` | Gives the container at a position (a chest, trapped chest, barrel, ...) a loot table, as a structure's chest has: it is rolled as generated chests are, after this tick's `set-blocks` (so a chest placed by them gets it). `table` is a loot table id (`minecraft:chests/simple_dungeon`, a mod's own). Not a container then: nothing. |
| `container` | `func(dimension: string, x: s32, y: s32, z: s32) -> option<list<option<item-stack>>>` | Slots of the block's container; none when it has no container or is unloaded. This reads one block's slots, including one half of a double chest. |
| `set-container` | `func(dimension: string, x: s32, y: s32, z: s32, slots: list<option<item-stack>>) -> result<_, string>` | Replace plain stacks after this tick's block writes, updating open viewers. The slot count must match; item ids and stack counts are validated. If the container is absent or its slot count changed when applied, skip it. |
| `place-structure` | `func(dimension: string, id: string, x: s32, y: s32, z: s32, rotation: u32, mirror: bool) -> result<_, string>` | Load a vanilla or mod structure template, as a structure block's LOAD does, after this tick's block writes, preserving block entities and loot tables. Rotation is 0..3 clockwise quarter turns; mirror reflects before rotating. |
| `set-spawner` | `func(dimension: string, x: s32, y: s32, z: s32, entity: string) -> result<_, string>` | Sets the mob a monster spawner (`minecraft:spawner`) spawns, as a spawn egg used on it does, after this tick's block writes (so a spawner placed by them gets it). `entity` is an entity type id, vanilla's or a content mod's. The spawner keeps its delays, counts and ranges. Not a spawner then, or an unknown type: nothing, logged. |
| `game-rule` | `func(name: string) -> option<string>` | Current server rule value as text, or none for an unknown rule. Uses 26.3 names (mob_griefing, minecraft:mob_griefing); mobGriefing is an alias. |
| `difficulty` | `func() -> string` | peaceful, easy, normal or hard, as of the start of this call. |

## `worldgen`

Access: capability `worldgen`.

API 43: deterministic feature sites for worldgen mods, capability `worldgen`, server mods only. Horizon keeps the feature definitions and computes sites from the world seed and chunk coordinates; the mod still decides when to place them, using the existing `world.place-structure` and `world.generated-chunks` calls. API 86: world-owned registrations for biomes, configured features, placed features, dimensions and dimension types. Entries are saved in the world (`data/horizon_worldgen.json`), loaded into the engine's worldgen registries when the world opens, and survive world reloads and the owning mod not being loaded. A trap, stop or reload of a running mod clears all entries and feature sites that mod owns.

### enum `worldgen-kind`

API 86: a worldgen registry a mod may add definitions to.

| Case | |
| --- | --- |
| `biome` |  |
| `configured-feature` |  |
| `placed-feature` |  |
| `dimension` |  |
| `dimension-type` |  |

### record `feature-site`

A deterministic site inside a chunk column, in block coordinates.

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `z` | `s32` |  |
| `rotation` | `u32` | 0..3 quarter turns clockwise, from the same hash. |
| `mirror` | `bool` | Whether the template is mirrored, from the same hash. |

| Function | Signature | What it does |
| --- | --- | --- |
| `register-feature` | `func(id: string, structure: string, spacing: u32, salt: u32) -> result<_, string>` | Register `structure` (a loaded `data/<ns>/structure/*.nbt` template) as feature `id`: one deterministically chosen chunk in each `spacing` by `spacing` region, with a different deterministic site per `salt`. Spacing is 1..1024 chunks. Up to 64 features per mod; re-registering an id replaces it. API 86: the registration is saved with the world and loaded when it opens; a trap, stop or reload clears this mod's features. |
| `unregister-feature` | `func(id: string) -> result<_, string>` | Forget this mod's feature, if it has one. |
| `site-for-chunk` | `func(dimension: string, chunk-x: s32, chunk-z: s32, feature: string) -> option<feature-site>` | The site for a registered feature in one of this tick's generated chunk columns, or none when it is not the selected chunk for its region, the chunk was not newly generated this tick, or the id is unknown. The same world seed, feature id/salt and chunk always give the same site, on every reload and every server. At most one feature per call. Use world.heightmap and world.place-structure to place it. |
| `register` | `func(kind: worldgen-kind, id: string, json: string) -> result<_, string>` | API 86: add or replace a JSON object definition in the world's worldgen registries under `id` (a resource id whose namespace is not `minecraft`). `kind` chooses the engine registry; the JSON is kept as data and read by the generator, so an invalid definition fails there rather than here. The world owns it: at most 64 entries and 512 KiB of definition JSON per mod, 64 KiB per definition, 64 calls per tick. Re-registering the same kind and id replaces this mod's entry; an id owned by another running mod is refused. A trap, stop or reload removes all of the mod's entries. |
| `unregister` | `func(kind: worldgen-kind, id: string) -> result<_, string>` | API 86: remove one of this mod's entries; an unknown id or one owned by another mod is an error. |
| `clear` | `func() -> result<u32, string>` | API 86: remove every entry (and feature site) this mod owns, returning how many entries were removed. |

## `worldgen-events`

Access: capability `worldgen`.

API level 71: chunks first generated since the previous server tick, nearest to an online player in the same dimension first, capped at 4096. Server only; capability `worldgen`.

### record `chunk-coord`

One chunk column, by dimension and chunk coordinates.

| Field | Type | |
| --- | --- | --- |
| `dimension` | `string` |  |
| `x` | `s32` |  |
| `z` | `s32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `new-chunks` | `func() -> list<chunk-coord>` | Newly generated columns, nearest first. Empty when none have been generated since the previous server tick. |

## `net`

Access: capability `net`.

API 42: cross-mod messages on a Horizon server, capability `net`. Payload names are registered per mod; only mods that registered the same name receive it. Messages are delivered on the next server tick, so a mod never re-enters another mod's call.

| Function | Signature | What it does |
| --- | --- | --- |
| `call-mod` | `func(to: string, method: string, data: list<u8>) -> result<option<list<u8>>, string>` | API 61: synchronous provider request, capability `net`. After init, at most 16 outgoing and 16 incoming attempts/mod/tick, 4096 bytes each way, method [a-z0-9_.-]{1,64}. No nested requests (including self). Missing optional export or a declined request returns none silently. A trap stops only the provider and returns an error; its outputs are discarded. Calls run in caller order, before later caller outputs. |
| `register` | `func(name: string) -> result<_, string>` | Register a payload name for this mod, at most 16 names. |
| `send-to-mod` | `func(to: string, name: string, data: list<u8>) -> result<_, string>` | Send to one running mod, by its manifest id. The target must have registered `name`; otherwise the message is dropped. |
| `send-to-all` | `func(name: string, data: list<u8>) -> result<_, string>` | Send to every running mod that registered `name`, except this one. |

## `attachment-types`

Access: always granted.

API 63: the targets shared attachments hang from. Capability-free: the `server-events.shared-changed` export mentions one, so every server mod imports this interface; keeping its own copies of the records and variant avoids pulling in the gated `attachments` interface.

### record `chunk-ref`

A chunk column in a dimension.

| Field | Type | |
| --- | --- | --- |
| `dimension` | `string` |  |
| `x` | `s32` |  |
| `z` | `s32` |  |

### record `block-ref`

A block in a dimension.

| Field | Type | |
| --- | --- | --- |
| `dimension` | `string` |  |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |

### variant `attachment-target`

Which object a value hangs from.

| Case | Payload | |
| --- | --- | --- |
| `entity` | `u32` |  |
| `chunk` | `chunk-ref` |  |
| `world` | `string` |  |
| `block` | `block-ref` |  |


## `attachments`

Access: capability `attachments`.

API 41: host-managed, persistent byte values attached to game objects, capability `attachments`, server mods only. Values are saved with the mod's data and restored on load; no other mod can read them.

### record `chunk-ref`

A chunk column in a dimension.

| Field | Type | |
| --- | --- | --- |
| `dimension` | `string` |  |
| `x` | `s32` |  |
| `z` | `s32` |  |

### record `block-ref`

A block in a dimension.

| Field | Type | |
| --- | --- | --- |
| `dimension` | `string` |  |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |

### variant `attachment-target`

Which object a value hangs from. Entities are the content mobs' runtime ids, as `entities.mobs` reports them.

| Case | Payload | |
| --- | --- | --- |
| `entity` | `u32` |  |
| `chunk` | `chunk-ref` |  |
| `world` | `string` |  |
| `block` | `block-ref` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-attachment` | `func(target: attachment-target, key: string, value: option<list<u8>>) -> result<_, string>` | Set or remove (`none`) this mod's value under `key`, at most 4096 bytes. At most 4096 keys and 4 MiB per mod in total. |
| `attachment` | `func(target: attachment-target, key: string) -> option<list<u8>>` | This mod's value, or none. Host-managed: the guest never sees it in the object's saved NBT. |

## `shared-attachments`

Access: capability `shared-attachments`.

API 63: typed shared persistence and sync, capability `shared-attachments` (experimental), server mods only. Entries hang from the same targets as `attachments` under a schema key `<api>:<key>`, where `<api>` is the writing mod's manifest id and `<key>` is 1..64 bytes of [a-z0-9_.-/]. Entries are visible to every mod with the capability, are saved with the writing mod's data and restored on load. A mod may write only keys under its own `<api>:` prefix; reads need no prefix. All calls, including reads and invalid attempts, share 64 attempts/mod/tick. Writes apply at once (read-your-write within the tick); there is no queue to cancel: set the entry again or remove it. A trapped watcher stops only its mod.

### type `attachment-target`

`type attachment-target = attachment-target`

### variant `shared-value`

A typed entry: a flag, a finite number, UTF-8 text or raw bytes.

| Case | Payload | |
| --- | --- | --- |
| `flag` | `bool` |  |
| `number` | `f64` |  |
| `text` | `string` |  |
| `bytes` | `list<u8>` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-shared` | `func(target: attachment-target, key: string, value: option<shared-value>, sync: bool) -> result<_, string>` | Set or remove (`none`) the value under `<api>:<key>`; text at most 256 bytes, bytes at most 4096. At most 256 keys per mod, 4 MiB of values per mod in total. `sync` also sends the value to the clients watching the target; synced entries re-send on change. |
| `shared` | `func(target: attachment-target, key: string) -> option<tuple<string, shared-value>>` | The entry's owner (manifest id) and value, whichever mod wrote it; none when no entry is under `key`. |
| `shared-keys` | `func(target: attachment-target) -> list<string>` | This mod's keys on the target, in write order, at most 256. |

## `fluids`

Access: capability `fluids`.

API 62: shared saved tanks on loaded content block entities only, capability `fluids` (experimental), server only. Millibuckets, one kind per store, independent of native multi-tank storage and vanilla flow. Water/lava or a valid non-minecraft namespaced id (no custom-fluid registry exists). All calls, including invalid calls and reads, share 64 attempts/mod/tick. Writes queue in call/load order after hook outputs; shared tick reservations provide read-your-write across mods. Apply rechecks live state and can reduce amounts. Unknown/unloaded endpoints, kind conflicts or capacity conflicts fail without changing either end. No listener or cancellation export: omit the write to cancel. A trapped request discards its outputs; unrelated mods keep running.

### record `fluid-pos`

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |

### record `fluid-stats`

| Field | Type | |
| --- | --- | --- |
| `fluid` | `option<string>` |  |
| `amount` | `u32` |  |
| `capacity` | `u32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `fluid-side` | `func(dimension: string, pos: fluid-pos, face: s32) -> option<fluid-stats>` | Any face reads the single whole store; none for unloaded/vanilla or malformed saved data. An uninitialized content block reads (none,0,0). |
| `set-fluid-capacity` | `func(dimension: string, pos: fluid-pos, capacity: u32) -> result<_, string>` | Initialize 1..1,000,000 capacity. Same-capacity repeats are harmless; a different capacity errors, including pending writes this tick. |
| `insert-fluid` | `func(dimension: string, pos: fluid-pos, fluid: string, amount: u32) -> result<u32, string>` | Queue at most amount; a different held kind errors. Id <=256 bytes. |
| `extract-fluid` | `func(dimension: string, pos: fluid-pos, fluid: option<string>, amount: u32) -> result<u32, string>` | None matches the currently held kind; returns amount queued. |
| `transfer-fluid` | `func(from-dimension: string, from: fluid-pos, to-dimension: string, to: fluid-pos, amount: u32) -> result<u32, string>` | Atomic two-endpoint move. Same store errors. Both endpoints must be on the same loaded dimension; cross-dimension transfers error. |
| `stored-fluid` | `func(dimension: string, pos: fluid-pos) -> option<string>` | Companion read to world.fluid-flow; none for empty or absent tanks. |

## `energy`

Access: capability `energy`.

API 39: shared energy storage, capability `energy`, server mods only. Energy lives on a content mod's block entity as a saved `horizon:energy` compound, so it survives reloads and is visible to every mod with this capability. No vanilla block stores energy.

### record `energy-pos`

A block position in the server's world.

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |

### record `energy-stats`

The energy in one side of a loaded block, if it has storage.

| Field | Type | |
| --- | --- | --- |
| `amount` | `u64` |  |
| `capacity` | `u64` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `energy-side` | `func(dimension: string, pos: energy-pos, face: s32) -> option<energy-stats>` | Read the storage on a side of a loaded block (sides are vanilla's 0..5, any other value reads the whole block). None when the block has no energy storage or is unloaded. Reading does not consume energy. |
| `set-energy-capacity` | `func(dimension: string, pos: energy-pos, capacity: u64) -> result<_, string>` | Give a loaded block's storage a capacity, 1..1,000,000,000. Only the first call succeeds; later ones with a different capacity error, so two mods cannot resize each other's machines. Capability `energy`. |
| `insert-energy` | `func(dimension: string, pos: energy-pos, face: s32, amount: u64) -> result<u64, string>` | Queue insertion of at most `amount` energy into a side. Returns the amount actually queued; space is rechecked when applied, so a concurrent change can only reduce it, never create energy. |
| `extract-energy` | `func(dimension: string, pos: energy-pos, face: s32, amount: u64) -> result<u64, string>` | Queue extraction of at most `amount` energy from a side. Returns the amount actually queued; rechecked on apply, so another extractor can only reduce it, never create energy. |
| `transfer-energy` | `func(from-dimension: string, from: energy-pos, to-dimension: string, to: energy-pos, amount: u64) -> result<u64, string>` | API 44: atomically move up to `amount` energy between two loaded stores, counted as one operation. Returns the amount queued; both endpoints are rechecked on apply and either both change or neither. Both stores must exist and have capacity; the destination cannot overflow. An unknown or unloaded store makes the whole transfer fail. Both stores must be in the same dimension. |

## `lookup`

Access: capability `lookup`.

API 39: shared capability lookup, capability `lookup`, server mods only. Lets mods discover which provider owns an API for a game object. Calls themselves stay in the typed interfaces that own the data; this is a directory, not dynamic dispatch.

### enum `target-kind`

What a provider attaches to.

| Case | |
| --- | --- |
| `block` |  |
| `item` |  |
| `entity` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `register` | `func(kind: target-kind, id: string, api: string, provider: string) -> result<_, string>` | Register this mod as the provider of `api` for `id` (a resource id). At most 64 registrations per mod; a later call for the same triple replaces the earlier one. `provider` is a short label for players. |
| `unregister` | `func(kind: target-kind, id: string, api: string) -> result<_, string>` | Remove this mod's registration for the triple, if it has one. |
| `find` | `func(kind: target-kind, id: string, api: string) -> option<tuple<string, string>>` | The registered provider's mod id and label, when one is registered. |

## `entities`

Access: capability `entities`.

Capability `entities`, server mods only (manifest `api = "0.3"`, experimental): the mobs on the server, and orders to the content mods' own (docs/modpacks.md, entities): where to walk, where to look, how to fly, which of their animations to play, and whom their breath hurts.

### record `hurt-event`

Accepted damage to content mobs during the last tick.

| Field | Type | |
| --- | --- | --- |
| `victim` | `u32` |  |
| `kind` | `string` |  |
| `attacker-mob` | `option<u32>` |  |
| `attacker-player` | `option<string>` |  |
| `amount` | `f32` |  |

### record `death`

Content mob's position when it died, before corpse movement/removal.

| Field | Type | |
| --- | --- | --- |
| `id` | `u32` |  |
| `kind` | `string` |  |
| `x` | `f64` |  |
| `y` | `f64` |  |
| `z` | `f64` |  |

### record `rider`

A player riding a mob, and the keys and look they steer with.

| Field | Type | |
| --- | --- | --- |
| `player` | `string` | The player's UUID, as `players.online` has it. |
| `forward` | `f32` | 1 forward, -1 back, 0 neither (the movement keys or stick). |
| `strafe` | `f32` | 1 left, -1 right, 0 neither. |
| `jumping` | `bool` | The jump key is held. |
| `sprinting` | `bool` | The sprint key is held, or the player sprints. |
| `yaw` | `f32` | Where the player looks, vanilla's yaw and pitch in degrees. |
| `pitch` | `f32` |  |

### record `entity`

| Field | Type | |
| --- | --- | --- |
| `id` | `u32` | The mob's id on this server while it is loaded. |
| `kind` | `string` | `minecraft:zombie`, `ruby:golem`, ... |
| `dimension` | `string` | `minecraft:overworld`, ... |
| `x` | `f64` | Feet position, in blocks. |
| `y` | `f64` |  |
| `z` | `f64` |  |
| `yaw` | `f32` | Where its body faces, vanilla's yaw in degrees (0 south, 90 west). |
| `health` | `f32` |  |
| `max-health` | `f32` |  |
| `on-ground` | `bool` |  |
| `target` | `option<u32>` | The mob it attacks, by id; none for no mob (a player, or none). |
| `target-player` | `bool` | It attacks a player: the nearest it sees or one selected by UUID. |
| `scale` | `f32` | Its `minecraft:scale`: 1 is its type's size. |
| `data` | `list<tuple<string, string>>` | What mods stored on it (`set-data`, `spawn`), kept in its save. |
| `age` | `u32` | Ticks it has lived since it was loaded. |
| `animation` | `option<string>` | The animation an `animate` order plays on it now. |
| `texture` | `option<string>` | The per-mob texture override; none uses its type's texture. |
| `rider` | `option<rider>` | The player riding it, if one does (seated by `mount`), and that player's input this tick. |

### record `mount`

Seat a player on a mob.

| Field | Type | |
| --- | --- | --- |
| `player` | `string` | That online player's UUID: in the mob's dimension, within 16 blocks, alive and not riding anything. |
| `height` | `f32` | Seat height above the mob's feet, -16 to 64 blocks. |
| `forward` | `f32` | Seat distance ahead of the mob's middle along its yaw, -32 to 32. |

### record `point`

| Field | Type | |
| --- | --- | --- |
| `x` | `f64` |  |
| `y` | `f64` |  |
| `z` | `f64` |  |

### record `strike-hit`

A filtered hurt-area, in the source mob's dimension. WIT requires a distinct record name from the strike function.

| Field | Type | |
| --- | --- | --- |
| `center` | `point` |  |
| `radius` | `f64` |  |
| `amount` | `f32` |  |
| `fire` | `u32` |  |
| `skip-kinds` | `list<string>` |  |
| `knockback` | `f32` | Extra vanilla knockback, away from the source mob, strength 0..4. |
| `credit-player` | `option<string>` | Online player's UUID: player attack and kill credit; that player is spared. |

### record `walk`

| Field | Type | |
| --- | --- | --- |
| `to` | `point` |  |
| `speed` | `f64` | A multiple of its movement speed, 0 to 4. |

### record `area`

| Field | Type | |
| --- | --- | --- |
| `center` | `point` | The centre of a ball, in the mob's dimension. |
| `radius` | `f64` | Its radius in blocks, at most 16. |
| `amount` | `f32` | Hit points every living thing in it but the mob loses (vanilla's `mob_attack` damage from the mob), at most 1024. |
| `fire` | `u32` | Seconds those not immune to fire burn after, at most 30. |

### record `attribute-change`

| Field | Type | |
| --- | --- | --- |
| `name` | `string` | max_health, movement_speed, flying_speed, attack_damage, attack_knockback, armor, armor_toughness, knockback_resistance, follow_range or step_height (as in entity JSON). |
| `value` | `f64` | Base value, 0 to 1024; vanilla's attribute bounds limit its effective value. |

### record `effect-change`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | A registered effect id, such as minecraft:slowness. |
| `seconds` | `u32` | Duration in seconds; zero removes this effect. |
| `amplifier` | `u8` |  |

### record `sound`

| Field | Type | |
| --- | --- | --- |
| `name` | `string` | A vanilla sound event id or a loaded mod's sounds.json event. |
| `volume` | `f32` |  |
| `pitch` | `f32` |  |

### record `particles`

| Field | Type | |
| --- | --- | --- |
| `name` | `string` | A vanilla particle type with no options. |
| `at` | `point` | Position in the mob's dimension. |
| `delta` | `point` |  |
| `speed` | `f32` |  |
| `count` | `u32` | At most 256; zero sends one with delta * speed as its velocity. |

### record `interaction`

A player's right click on a content mod's mob.

| Field | Type | |
| --- | --- | --- |
| `player` | `string` | The player's UUID, as `players.online` has it. |
| `mob` | `u32` |  |
| `kind` | `string` |  |
| `item` | `option<string>` | What the player held in the hand they used, `minecraft:beef`, ... |
| `sneaking` | `bool` | The player's shift key at the time of the click. |
| `hand` | `string` | main_hand or off_hand: the hand that clicked. |

### variant `target`

Whom a mob attacks.

| Case | Payload | |
| --- | --- | --- |
| `none` |  |  |
| `mob` | `u32` | A mob, by id. |
| `nearest-player` |  | The nearest player it sees. |
| `player` | `string` | That online player's UUID, even when another player is nearer. Dropped if the player leaves the level or becomes untargetable. |

### variant `order`

| Case | Payload | |
| --- | --- | --- |
| `walk-to` | `walk` | Walk to a point by its path navigation, ahead of its own goals, until it arrives or gets another order to walk or `halt`. |
| `halt` |  | Stop walking and looking where orders said: its goals take over. |
| `look-at` | `point` | Turn its head toward a point until another order. |
| `push` | `point` | Set its motion in blocks per tick, each axis -4 to 4: flight, leaps and dives. |
| `gravity` | `bool` | Whether gravity pulls it (false: it stays where it is pushed). |
| `animate` | `option<string>` | Play one of the animations of its own model's animation file, from its start (a looping one loops); none: back to its states' (idle, walk, attack). Players' games see it too. |
| `texture` | `option<string>` | A loaded mod's <namespace>:entity/<path> texture; none restores the type's texture. Saved on the mob and sent to every player. |
| `sound` | `sound` | Play a sound at the mob, within 16 * max(1, volume) blocks. |
| `particles` | `particles` | Send particles to players within 32 blocks, in the mob's dimension. |
| `hurt-area` | `area` | Hurt and burn what is in an area: a breath, a stomp. |
| `discard` |  | Remove it, with no drops (`Entity.discard`). |
| `target` | `target` | Have it attack, as its own goals do: its template's attacks (melee, arrows, ...) on that target. |
| `scale` | `f32` | Its `minecraft:scale`, 0.0625 to 16: growth. Its size and model follow, on every player's game. |
| `attribute` | `attribute-change` | Set a base attribute, kept in vanilla's saved attributes list. Raising max_health does not heal; lowering it clamps health. |
| `heal` | `f32` | LivingEntity.heal: add a finite amount, clamped to 0..max health, only while health is positive (never revives a dead mob). |
| `effect` | `effect-change` | Apply a registered status effect; zero seconds removes it. |
| `mount` | `mount` | Seat that player on it, at that seat (moved with later `mount` orders for the same player). The player gets off as from any mount (sneaking) or on `dismount`; the mob does not move by itself for the rider: the mod moves it from `rider`'s input. |
| `dismount` |  | Let its rider off, beside it. |
| `set-data` | `list<tuple<string, option<string>>>` | Store strings on it, kept in its save: a key (1 to 64 characters) to a value (up to 1024), none removes the key. At most 32 keys. |

| Function | Signature | What it does |
| --- | --- | --- |
| `hurt-events` | `func() -> list<hurt-event>` | Polled last-tick events, at most 256; reading does not consume them. |
| `deaths` | `func() -> list<death>` | Content mobs that died last tick, at most 256; reading does not consume them. |
| `effect` | `func(mob: u32, change: effect-change) -> result<_, string>` | Status effects on any loaded mob, including vanilla ones. Zero seconds removes. |
| `push` | `func(mob: u32, velocity: point) -> result<_, string>` | Set any loaded mob's velocity, as the push order does; each axis -4..4. |
| `tame` | `func(mob: u32, owner: option<string>) -> result<_, string>` | Mark any loaded tameable mob (including vanilla horses) tame. Optional owner is a UUID, including an offline player's; none preserves its owner. |
| `strike` | `func(mob: u32, hit: strike-hit) -> result<_, string>` | Source must be a loaded content mob. Radius <=16, damage <=1024, fire <=30 seconds; skips source and the listed entity types. |
| `mobs` | `func() -> list<entity>` | The loaded mobs of content mods' kinds (any namespace but `minecraft`), as at the start of the tick, at most 1024. |
| `near` | `func(dimension: string, at: point, radius: f64) -> list<entity>` | Every loaded mob within `radius` (at most 64) blocks of a point in a dimension, nearest first, at most 256. Players are `players.online`'s. |
| `interactions` | `func() -> list<interaction>` | The right clicks players made on content mods' mobs during the last tick, in order, at most 256: feeding, taming, mounting are the mod's to decide. The game's own use of the click (a lead, a name tag) still happens. |
| `give-orders` | `func(orders: list<tuple<u32, order>>) -> result<_, string>` | Orders, by mob id, to content mods' mobs: checked now (an error queues none) and carried out in order before their dimension's next tick; an order to a mob gone by then is dropped. At most 1024 per call. |
| `spawn` | `func(kind: string, dimension: string, at: point, yaw: f32, data: list<tuple<string, string>>) -> result<_, string>` | Spawns a content mod's mob (any namespace but `minecraft`) at a point of a dimension, facing `yaw`, persistent, with `data` stored on it (as `set-data`), before that dimension's next tick: `mobs` lists it from the tick after, where `data` tells it apart. At most 64 spawns per hook call; an unknown kind is an error. |
| `ride` | `func(rider: u32, vehicle: option<u32>) -> result<_, string>` | Seats a content mod's mob on another loaded mob (`Entity.startRiding`, as `/ride` does), or with no vehicle lets it off (`stopRiding`). Checked now: both loaded in one dimension, within 16 blocks, not the same mob, and no loop of riders. Carried out with the tick's orders, unless by then the vehicle carries another mob or a player, or either is gone. The rider then sits on the vehicle, which walks and fights as before; it is saved riding (`Passengers`) and every player sees it. |
| `vehicle` | `func(id: u32) -> option<u32>` | The mob or boat a loaded mob rides, as at the start of the tick. |

## `entity-ai`

Access: capability `entity-ai`.

API 78: custom entity classes and arbitrary server-side AI goals, capability `entity-ai` (server mods only, experimental). A class inherits a loaded mob template and supplies its own size, category and combat numbers; its kind is `<mod id>:<name>` (never a `minecraft:` type). Goals are ordered by priority and flagged with mutually exclusive bits; the host calls `entity-ai-events.goal-tick` for each active goal of a loaded mob of one of this mod's classes. A trap discards that callback's output and stops only the failing mod. At most 32 classes and 16 goals per class.

### record `entity-class`

A custom mob class based on a loaded mob kind.

| Field | Type | |
| --- | --- | --- |
| `name` | `string` | Local name, letters, digits, `_` and `-`; the kind is `<mod id>:<name>`. |
| `template` | `string` | Loaded template mob kind, e.g. `minecraft:zombie`. |
| `width` | `f64` | Collision box width and height, in blocks (0.0625..=16). |
| `height` | `f64` |  |
| `eye-height` | `f64` | Eye height above the feet, in blocks (0..=height). |
| `category` | `string` | Vanilla category: creature, monster, ambient, axolotls, underground_water_creature, water_creature, water_ambient or misc. |
| `fire-immune` | `bool` |  |
| `max-health` | `f64` | Maximum health, 1..=1024. |
| `movement-speed` | `f64` | Movement speed, 0..=4. |
| `attack-damage` | `f64` | Attack damage, 0..=1024. |
| `follow-range` | `f64` | Target follow range, 1..=128 blocks. |

### record `goal`

A goal in a class's ordered list. Lower priorities run first; goals sharing a flag bit never run at once. `flag-bits` uses bits 0..=3.

| Field | Type | |
| --- | --- | --- |
| `name` | `string` |  |
| `priority` | `u8` |  |
| `flag-bits` | `u8` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `register-class` | `func(class: entity-class) -> result<_, string>` | Register or replace a class of this mod (at most 32) and queue its definition for the running game. A class can be based on a previously registered class of this mod once the game has applied it. |
| `remove-class` | `func(name: string) -> result<_, string>` | Remove one of this mod's classes and its goals. |
| `set-goals` | `func(class: string, goals: list<goal>) -> result<_, string>` | Replace a class's goal list atomically (at most 16 goals, unique names, priority 0..=10, flag-bits 0..=15). The server invokes this mod's optional `entity-ai-events.goal-tick` callback for active goals. |
| `goals` | `func(class: string) -> result<list<goal>, string>` | The goals currently registered for `class`. |
| `classes` | `func() -> list<string>` | This mod's registered class names, in registration order. |

## `entity-ai-events`

Access: exported by the mod: the game calls it.

API 78: optional per-tick AI callbacks for this mod's custom classes, capability `entity-ai`. `goal-tick` returns whether the goal stays active; active is passed from the previous tick. Missing or wrongly typed exports are silent. A trap stops only that mod and discards its output for that callback; at most 32 goal callbacks per mod per tick.

### record `rider`

| Field | Type | |
| --- | --- | --- |
| `player` | `string` |  |
| `forward` | `f32` |  |
| `strafe` | `f32` |  |
| `jumping` | `bool` |  |
| `sprinting` | `bool` |  |
| `yaw` | `f32` |  |
| `pitch` | `f32` |  |

### record `mob`

A snapshot of the mob whose goal ran. Same fields as `entities.entity`, declared here so exporting this optional callback does not make every server mod import the `entities` interface.

| Field | Type | |
| --- | --- | --- |
| `id` | `u32` |  |
| `kind` | `string` |  |
| `dimension` | `string` |  |
| `x` | `f64` |  |
| `y` | `f64` |  |
| `z` | `f64` |  |
| `yaw` | `f32` |  |
| `health` | `f32` |  |
| `max-health` | `f32` |  |
| `on-ground` | `bool` |  |
| `target` | `option<u32>` |  |
| `target-player` | `bool` |  |
| `scale` | `f32` |  |
| `data` | `list<tuple<string, string>>` |  |
| `age` | `u32` |  |
| `animation` | `option<string>` |  |
| `texture` | `option<string>` |  |
| `rider` | `option<rider>` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `goal-tick` | `func(mob: mob, goal: string, active: bool) -> bool` | Called for each active or newly considered goal, in priority order. |

## `menus`

Access: capability `world`.

What the server calls in a server mod (manifest `api = "0.3"`, experimental). Only the hooks `init` asks for are ever called. The player in each event is as the server saw them when it happened. API 30, under capability world: display copies, never real item transfers.

### record `menu-item`

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |
| `name` | `option<string>` |  |
| `lore` | `list<string>` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `open-menu` | `func(player: string, rows: u32, title: string, items: list<option<menu-item>>) -> result<_, string>` | 1..6 rows, at most rows*9 copies; replaces the player's previous menu. |
| `set-menu-items` | `func(player: string, items: list<option<menu-item>>) -> result<_, string>` | Replace the calling mod's open display menu copies; 64 writes/mod/tick. |
| `close-menu` | `func(player: string) -> result<_, string>` | Close only a menu owned by the calling mod. |
| `inventory-slot` | `func(rows: u32, slot: s32) -> option<u32>` | Map the player's portion of a chest menu to inventory 0..35. |

## `server-state`

Access: capability `server-state`.

### record `team`

| Field | Type | |
| --- | --- | --- |
| `name` | `string` |  |
| `members` | `list<string>` |  |
| `color` | `string` |  |
| `friendly-fire` | `bool` |  |
| `name-tag` | `u8` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(advancements: bool, changes: bool, score-values: bool)` | Selects advancement, team and score-value callbacks for this mod. |

## `server-world-misc`

Access: capability `server-world-misc`.

API 96. Server only, initially disabled.

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(enabled: bool)` | Replace this mod's subscription. |

## `server-world-misc-hooks`

Access: exported by the mod: the game calls it.

Coordinates are xyz or chunk xz. Watches carry player id, tickets old/new level. Stat payloads carry player id, type, key and increment. Sounds include volume and pitch. Knockback carries target id, blast centre and impulse. Block events carry the proposed fluid, ground block or configured feature. Loot carries table id and origin.

### variant `misc-event`

| Case | Payload | |
| --- | --- | --- |
| `chunk-watch` | `tuple<s32, s32, s32>` |  |
| `chunk-unwatch` | `tuple<s32, s32, s32>` |  |
| `chunk-ticket-level` | `tuple<s32, s32, s32, s32>` |  |
| `vanilla-game-event` | `tuple<tuple<s32, s32, s32>, string>` |  |
| `stat-award` | `tuple<s32, string, string, s32>` |  |
| `level-sound-play` | `tuple<tuple<s32, s32, s32>, string, f32, f32>` |  |
| `explosion-knockback` | `tuple<s32, tuple<f64, f64, f64>, tuple<f64, f64, f64>>` |  |
| `create-fluid-source` | `tuple<tuple<s32, s32, s32>, string>` |  |
| `alter-ground` | `tuple<tuple<s32, s32, s32>, string>` |  |
| `block-grow-feature` | `tuple<tuple<s32, s32, s32>, string>` |  |
| `loot-table-context` | `tuple<string, tuple<f64, f64, f64>>` |  |

### variant `decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `replace-stat` | `s32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `on-event` | `func(dimension: string, event: misc-event) -> decision` | Chunk transitions and loot are observations. First valid decision wins. |

## `server-world-events`

Access: capability `server-world-events`.

API 89 server world events. Disabled until the mod subscribes.

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(enabled: bool)` | Enable or disable delivery for this mod. |

## `server-world-hooks`

Access: exported by the mod: the game calls it.

Synchronous server decisions. Positions are xyz, entity ids are runtime ids. Explosion payloads carry center and radius, then the count of affected blocks. Growth carries position and block id, notes carry position, instrument and pitch. Mount carries rider, vehicle and boarding flag. Lightning carries entity and bolt position.

### variant `world-event`

| Case | Payload | |
| --- | --- | --- |
| `explosion-detonate` | `tuple<tuple<f64, f64, f64>, f32>` |  |
| `explosion-affect-blocks` | `tuple<tuple<f64, f64, f64>, f32, u32>` |  |
| `piston-extend` | `tuple<s32, s32, s32>` |  |
| `piston-retract` | `tuple<s32, s32, s32>` |  |
| `crop-growth` | `tuple<tuple<s32, s32, s32>, string>` |  |
| `bonemeal` | `tuple<tuple<s32, s32, s32>, string>` |  |
| `note-tune` | `tuple<tuple<s32, s32, s32>, string, s32>` |  |
| `note-play` | `tuple<tuple<s32, s32, s32>, string, s32>` |  |
| `sleep-finished` | `tuple<s64, s64>` |  |
| `game-rule-changed` | `tuple<string, string>` |  |
| `entity-teleport` | `tuple<u32, tuple<f64, f64, f64>, tuple<f64, f64, f64>>` |  |
| `entity-mount` | `tuple<u32, u32, bool>` |  |
| `entity-lightning` | `tuple<u32, tuple<f64, f64, f64>>` |  |

### variant `decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `replace` | `s64` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `on-event` | `func(dimension: string, event: world-event) -> decision` | First valid veto or replacement wins. Rule changes are observations. Replace only the proposed pitch (0..24) or wake time (at least now). A trap discards outputs and lets the next subscriber decide. |

## `server-extra-events`

Access: capability `server-extra-events`.

API 101 server events that no other interface carries.

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(enabled: bool)` | Turns the extra events on or off; they start off. |

## `server-extra-event-hooks`

Access: exported by the mod: the game calls it.

API 101 callbacks of server-extra-events.

### variant `extra-event`

| Case | Payload | |
| --- | --- | --- |
| `swap-hands` | `tuple<string, string>` | Player uuid and name, before the hands swap. Cancel keeps them. |
| `difficulty-changed` | `tuple<string, string>` | Old and new difficulty names. An observation. |
| `experience-drop` | `tuple<s32, string, s32>` | Entity id, entity type and experience of a mob death. Replace changes the amount, cancel drops none. |
| `fluid-flow` | `tuple<tuple<s32, s32, s32>, string, s32, s32>` | Position, fluid, old and new level. Cancel keeps the old level. |

### variant `extra-decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `replace` | `s32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `on-event` | `func(dimension: string, event: extra-event) -> extra-decision` | Decides one event. A trap discards all outputs and vanilla continues. |

## `server-living-extra`

Access: capability `server-living-extra`.

API 105, experimental. Requires server capability `server-living-extra`.

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(enabled: bool)` | Turns the living entity events on or off; they start off. |

## `server-living-extra-hooks`

Access: exported by the mod: the game calls it.

API 105 callbacks of server-living-extra.

### record `actor`

| Field | Type | |
| --- | --- | --- |
| `id` | `s32` |  |
| `kind` | `string` |  |
| `player` | `option<string>` |  |

### record `stack`

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |
| `components` | `option<list<u8>>` |  |

### variant `living-extra-event`

| Case | Payload | |
| --- | --- | --- |
| `jump` | `actor` | A living entity jumped from the ground. An observation. |
| `get-projectile` | `tuple<actor, stack, option<stack>>` | Shooter, weapon, vanilla ammunition. Replace with `projectile`, cancel finds none. |
| `use-start` | `tuple<actor, stack, s32>` | Item and use duration. Replace with `duration`, cancel refuses the use. |
| `use-tick` | `tuple<actor, stack, s32>` | Item and ticks left. Replace with `duration`, cancel stops the use. |
| `use-stop` | `tuple<actor, stack, s32>` | Item and ticks left as it is let go. Cancel skips its release. |
| `killed-other` | `tuple<actor, actor, string>` | Killer, victim, damage type. An observation. |
| `effect-applicable` | `tuple<actor, string, s32, s32>` | Effect id, ticks and amplifier. Cancel keeps it off. |
| `death` | `tuple<actor, string, s32>` | Damage type and attacker entity id (0 none). Cancel keeps it alive. |

### variant `living-extra-decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `duration` | `s32` |  |
| `projectile` | `stack` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `on-event` | `func(dimension: string, event: living-extra-event) -> living-extra-decision` | Decides one event. A trap discards all outputs and vanilla continues. |

## `server-use`

Access: capability `server-use`.

API 68 raw server actions; cancellation stops only the current action.

### record `use-context`

| Field | Type | |
| --- | --- | --- |
| `hand` | `u8` |  |
| `sneaking` | `bool` |  |
| `hit` | `option<tuple<f64, f64, f64>>` |  |
| `face` | `s32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(use: bool, interact: bool, attack: bool)` | Select raw actions delivered to this mod; no item or block watch list applies. |

## `server-use-events`

Access: exported by the mod: the game calls it.

### type `use-context`

`type use-context = use-context`

### enum `decision`

| Case | |
| --- | --- |
| `allow` |  |
| `cancel` |  |
| `finish` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `before-use` | `func(player: string, item: string, block: option<tuple<string, s32, s32, s32>>, entity: option<s32>, ctx: use-context) -> decision` | A trap allows this action and stops the mod. Past the player's 256 server-use callbacks a tick the action is cancelled. |
| `after-use` | `func(player: string, item: string, consumed: bool)` | Observe the completed use after vanilla has applied its effects. |
| `before-attack` | `func(player: string, entity: s32, item: string) -> decision` | A trap allows this action and stops the mod. Past the player's 256 server-use callbacks a tick the action is cancelled. |
| `after-interact` | `func(player: string, block: tuple<string, s32, s32, s32>, changed: bool)` | Observe a block interaction after vanilla has applied its effects. |

## `living-hooks`

Access: capability `living`.

API 88 opt-in living-entity combat hooks, separate from the legacy server world.

### record `living-config`

Select the living-event families delivered to this mod; all default false.

| Field | Type | |
| --- | --- | --- |
| `knockback` | `bool` |  |
| `falling` | `bool` |  |
| `healing` | `bool` |  |
| `breathe` | `bool` |  |
| `shield` | `bool` |  |
| `totem` | `bool` |  |
| `equipment` | `bool` |  |
| `mob-effects` | `bool` |  |
| `critical` | `bool` |  |
| `sweep` | `bool` |  |
| `arrows` | `bool` |  |
| `projectiles` | `bool` |  |
| `target` | `bool` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(config: living-config)` | Replace this mod's family flags. Requires capability `living` on a server mod; without it the host leaves the flags off. |

## `living-events`

Access: exported by the mod: the game calls it.

### type `living-config`

`type living-config = living-config`

### enum `decision`

`cancel` vetoes the combat step: no knockback, a pierced block, no critical or sweep, an ignored projectile hit, the old target kept.

| Case | |
| --- | --- |
| `allow` |  |
| `cancel` |  |

### variant `amount-decision`

API 88: `replace(f32)` is the new fall distance or heal amount; values must be finite and nonnegative, an invalid value allows.

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `replace` | `f32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `knockback` | `func(dimension: string, entity-id: s32, entity-kind: string, attacker: option<s32>, strength: f32) -> decision` | A living entity is about to take its hurt knockback; `strength` is the vanilla horizontal strength before it is applied. Cancel removes it. |
| `falling` | `func(dimension: string, entity-id: s32, entity-kind: string, distance: f32) -> amount-decision` | A living entity is about to take fall damage for `distance` blocks; `replace` rewrites the distance before it becomes damage. Cancel skips the damage. |
| `healing` | `func(dimension: string, entity-id: s32, entity-kind: string, amount: f32) -> amount-decision` | A living entity is about to heal `amount`. `replace` rewrites it; cancel skips the heal. |
| `breathe` | `func(dimension: string, entity-id: s32, entity-kind: string, air: s32, max-air: s32, drowning: bool)` | A living entity's air supply was ticked. Observe only; `drowning` reports whether vanilla is about to deal drowning damage this tick. |
| `shield-block` | `func(dimension: string, entity-id: s32, entity-kind: string, attacker: option<s32>, blocked: f32) -> decision` | A living entity blocked damage with a shield, absorbing `blocked`. Cancel pierces the block: vanilla continues without the block's effects. |
| `totem-used` | `func(dimension: string, entity-id: s32, entity-kind: string, item: string)` | A totem of undying just saved a dying entity from its slot `item`. Observe only: vanilla decides the recovery. |
| `equipment-changed` | `func(dimension: string, entity-id: s32, entity-kind: string, slot: string, previous: string, current: string)` | A living entity's equipment slot changed; the states are `minecraft:` item ids or `-` for empty. |
| `mob-effect-changed` | `func(dimension: string, entity-id: s32, entity-kind: string, effect: string, added: bool)` | A mob effect was added or expired/removed on a living entity. |
| `critical-hit` | `func(dimension: string, attacker: option<s32>, entity-id: s32, entity-kind: string) -> decision` | A hit is about to become a critical hit. Cancel makes it a normal hit. |
| `sweep-attack` | `func(dimension: string, attacker: option<s32>, entity-id: s32, entity-kind: string) -> decision` | A hit is about to sweep. Cancel suppresses the sweep's area damage. |
| `arrow-nocked` | `func(player: string, item: string)` | A player started drawing a bow (or crossbow loading). Observe only. |
| `arrow-loosed` | `func(player: string, item: string, power: f32)` | A player released a drawn bow; `power` is 0..1 of the charged shot. Observe only; the projectile itself fires after. |
| `projectile-impact` | `func(dimension: string, projectile-id: s32, projectile-kind: string, hit-entity: option<s32>, hit-block: option<tuple<s32, s32, s32>>) -> decision` | A projectile is about to hit an entity or a block. Cancel ignores the hit: the projectile keeps flying and later mods hear nothing of it. |
| `target-changed` | `func(dimension: string, entity-id: s32, entity-kind: string, previous: option<s32>, to: option<s32>) -> decision` | A mob's attack target changed from its previous one to `to` (none: it lost its target). Cancel keeps the previous target. |

## `server-block-ticks`

Access: capability `server-block-ticks`.

API 68 server block tick watches, subscriptions and shortening requests. Delivered events are capped at 32 per mod per tick; callbacks trap-isolated.

| Function | Signature | What it does |
| --- | --- | --- |
| `watch` | `func(ids: list<string>) -> result<_, string>` | Replace this mod's watched ids with at most 64 exact ids or namespace wildcards. |
| `reschedule` | `func(pos: tuple<string, s32, s32, s32>, delay: u32) -> result<_, string>` | Ask the vanilla scheduler to run a pending block tick at `pos` earlier: `delay` is 1..=72000 game ticks from now and must shorten the real pending due time. At most 64 calls and 256 queued requests per mod per tick; requests are discarded if the callback traps. |
| `subscribe` | `func(ticks: bool, neighbours: bool, random: bool)` | Select scheduled/ticked, neighbour and random event families. |

## `server-block-ticks-events`

Access: exported by the mod: the game calls it.

| Function | Signature | What it does |
| --- | --- | --- |
| `scheduled` | `func(pos: tuple<string, s32, s32, s32>, state: string, due: u64)` | A watched block tick was scheduled; due is absolute game time. |
| `random` | `func(dimension: string, x: s32, y: s32, z: s32, state: string)` | A watched block was considered for a random tick. |
| `neighbour` | `func(dimension: string, x: s32, y: s32, z: s32, state: string, from-state: string)` | A watched block received a neighbour update. |
| `ticked` | `func(dimension: string, x: s32, y: s32, z: s32, state: string, late: u32)` | A watched scheduled block tick ran; late is overdue ticks. |

## `server-entity-travel-attack`

Access: capability `server-entity-travel-attack`.

API 99 experimental server entity travel, attack, tick and spawn hooks, with mod-owned villager roles and shared item prototypes. Requires capability and experimental opt-in `server-entity-travel-attack` on a server mod. Positions, entity ids and world snapshots are bounded values; no engine handles cross. Registrations are shared across mods and removed when their owner stops or reloads.

### record `entity-config`

Select the event families delivered to this mod; all default false.

| Field | Type | |
| --- | --- | --- |
| `attack` | `bool` |  |
| `travel` | `bool` |  |
| `tick-pre` | `bool` |  |
| `tick-post` | `bool` |  |
| `finalize-spawn` | `bool` |  |
| `mob-spawn` | `bool` |  |
| `block-entity-tick` | `bool` |  |

### record `villager-role`

A villager profession owned by the calling mod. Namespaced ids are validated; names are literal text up to 128 characters without controls. An unemployed villager takes it up at a `work-block`, before a vanilla profession of that block; with a `biome`, only one of the villager type that biome gives. Its trades are the data pack trade sets `<id>/level_1` to `<id>/level_5`.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `name` | `string` |  |
| `work-block` | `string` |  |
| `biome` | `string` |  |

### record `item-prototype`

A shared item prototype: an item id with an optional component patch, a compound as network NBT bytes. The game makes that item wherever it makes a new stack from the prototype's id (`give-item`, `spawn-item`, container slots, loot). A patch it cannot read, an unknown item or the id of a real item is logged and leaves the prototype out.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `item` | `string` |  |
| `components` | `option<list<u8>>` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(config: entity-config)` | Replace this mod's event family flags. Requires the capability on a server mod; without it the host leaves the flags off. |
| `register-villager-role` | `func(role: villager-role) -> result<_, string>` | Register or replace a villager role in the shared host registry. The id must be a namespaced resource id outside the reserved namespaces; work-block and biome may be empty for none. At most 64 roles per mod. |
| `register-item-prototype` | `func(prototype: item-prototype) -> result<_, string>` | Register or replace a shared item prototype. The id and item must be namespaced resource ids; component bytes are capped at 4096. At most 256 prototypes per mod. |

## `server-entity-travel-attack-events`

Access: exported by the mod: the game calls it.

API 99 server entity travel and attack callbacks. Delivery is selected by `server-entity-travel-attack.subscribe`; callbacks run in load order. Per mod per tick there are at most 256 attack callbacks (one more stops the mod), and 1024 travel, 1024 spawn, 8192 entity tick and 8192 block-entity tick ones, past which the rest of the tick goes on without the callback. The first cancel or valid redirect stops later callbacks; a trap or fuel overrun stops only that mod, discards its outputs and fails open.

### enum `decision`

Allow or cancel an action.

| Case | |
| --- | --- |
| `allow` |  |
| `cancel` |  |

### variant `travel-decision`

Allow, cancel or redirect travel to another dimension id; unknown or malformed redirect dimensions allow the original travel.

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `redirect` | `string` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `attack-entity` | `func(dimension: string, attacker: option<s32>, target: s32, target-kind: string, item: string) -> decision` | An entity is about to attack `target`; cancel skips the attack. The attacker is none when the engine has no entity id for it. `item` is the held item id, or minecraft:air when empty. |
| `travel-to-dimension` | `func(dimension: string, entity-id: s32, entity-kind: string, to: string) -> travel-decision` | An entity (a player, mob, item, projectile, vehicle...) is about to go through a portal to dimension `to`; cancel stops it and redirect replaces the destination dimension id. A redirect to the dimension it is in, or to the Nether while `allow_entering_nether_using_portals` is off, allows the original travel. A ridden vehicle is asked first, then its riders, who go where it goes: any of them can cancel the trip. An End gateway within the End is asked for players only. Commands' teleports are not asked. |
| `entity-tick-pre` | `func(dimension: string, entity-id: s32, entity-kind: string) -> decision` | An entity is about to tick in its family; cancel skips this tick and its matching post callback. |
| `entity-tick-post` | `func(dimension: string, entity-id: s32, entity-kind: string)` | The entity ticked in its family after its pre callback allowed it. |
| `finalize-spawn` | `func(dimension: string, entity-kind: string, pos: tuple<f64, f64, f64>, reason: string) -> decision` | A mob is about to be finalized as it spawns; cancel refuses the spawn. |
| `mob-spawn` | `func(dimension: string, entity-kind: string, pos: tuple<f64, f64, f64>, reason: string) -> decision` | A mob is about to be added to the level; cancel refuses the spawn. |
| `block-entity-tick` | `func(dimension: string, x: s32, y: s32, z: s32, block: string) -> decision` | A mod-owned block entity is about to tick at the block position; cancel skips this tick. |

## `server-state-events`

Access: exported by the mod: the game calls it.

### type `team`

`type team = team`

| Function | Signature | What it does |
| --- | --- | --- |
| `advancement-added` | `func(player: string, advancement: string, criteria: list<string>) -> bool` | Returning true refuses this mod's grant; a trap allows it and stops that mod. |
| `team-changed` | `func(team: team, action: string, members: list<string>, state-changed: bool) -> bool` | Returning false refuses this mod's team mutation; a trap allows it and stops that mod. |
| `score-changed` | `func(objective: string, holder: string, owner: option<string>, value: option<s32>)` | Observe-only; delivery is batched by tick. |

## `server-events`

Access: exported by the mod: the game calls it.

### type `attachment-target`

`type attachment-target = attachment-target`

### type `player`

`type player = player`

### variant `login-decision`

API 60: first deny wins before authentication/configuration and before a player exists.

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `deny` | `string` |  |

### record `chunk-coord`

API 60: chunk coordinates in the named dimension.

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `z` | `s32` |  |

### record `death-point`

API 38: a position in blocks, with finite components.

| Field | Type | |
| --- | --- | --- |
| `x` | `f64` |  |
| `y` | `f64` |  |
| `z` | `f64` |  |

### record `death-stack`

API 38: a real stack with its full component patch, as collected drops.

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |
| `components` | `option<list<u8>>` |  |

### record `loot-edit`

API 60: indices refer to this listener's input; removals precede appends.

| Field | Type | |
| --- | --- | --- |
| `removed` | `list<u32>` |  |
| `appended` | `list<death-stack>` |  |

### variant `loot-decision`

API 60: cancel empties the list and skips later listeners.

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `edit` | `loot-edit` |  |

### record `block-pos`

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |

### variant `argument-kind`

What an argument of a command takes. The server sends each command and its arguments to players' games, whose chat box completes and colours them as vanilla's; the server parses them before the mod's `command` hook gets their values.

| Case | Payload | |
| --- | --- | --- |
| `word` |  | One word: letters, digits and `_ - . +`. |
| `text` |  | The rest of the line, spaces included: only last. |
| `integer` | `tuple<option<s32>, option<s32>>` | A whole number, within the bounds given. |
| `number` |  | A number with or without decimals. |
| `boolean` |  | `true` or `false`. |
| `player` |  | One online player: a name, or `@s` or `@p` (whoever typed it, as vanilla picks for a player). |
| `block-pos` |  | A block position: three whole numbers, each one also `~` or `~n`, relative to whoever typed it. |

### record `argument`

| Field | Type | |
| --- | --- | --- |
| `name` | `string` | Shown in the chat box's hint (`<height>`) and the key of its value. |
| `kind` | `argument-kind` |  |
| `optional` | `bool` | Optional arguments come after every required one. |

### record `server-command`

| Field | Type | |
| --- | --- | --- |
| `name` | `string` | Without the slash. A name vanilla already uses is refused (vanilla's command runs). |
| `arguments` | `list<argument>` | In order; none: the command takes nothing after its name. Free text is one optional `text` argument. |

### variant `argument-value`

An argument's value, parsed as its kind says.

| Case | Payload | |
| --- | --- | --- |
| `word` | `string` |  |
| `text` | `string` |  |
| `integer` | `s32` |  |
| `number` | `f64` |  |
| `boolean` | `bool` |  |
| `player` | `player` |  |
| `block-pos` | `block-pos` |  |

### record `registration`

| Field | Type | |
| --- | --- | --- |
| `commands` | `list<server-command>` | Commands players may type. |
| `tick` | `bool` | Call `tick` every server tick (20 per second). |
| `joins` | `bool` | Call `player-joined` and `player-left`. |
| `chat` | `bool` | Call `chat` for each chat message a player sends. |
| `blocks` | `bool` | Call `block-broken` and `block-placed`. |

### enum `decision`

API 29: before a player changes a watched block. Cancel keeps block and item.

| Case | |
| --- | --- |
| `allow` |  |
| `cancel` |  |

### enum `hand`

| Case | |
| --- | --- |
| `main` |  |
| `off` |  |

### variant `chat-decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `replace` | `string` |  |

### variant `damage-decision`

API 48: replacements must be finite and nonnegative; invalid values allow.

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `replace` | `f32` |  |

### variant `command-decision`

API 48: an optional plain-text reply to the command sender (at most 256 characters).

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `veto` | `option<string>` |  |

### record `command-source`

API 65: where a dispatched command came from. Exactly one of the three applies: a player's line, a mod's (`command.run-mod-quiet`), or the console.

| Field | Type | |
| --- | --- | --- |
| `player` | `option<player>` | The player whose line it is; none for the console or a mod. |
| `mod-id` | `option<string>` | The mod that sent the line, when the server knows its id. |
| `console` | `bool` | The server console. |

### record `command-dispatch`

API 65: one command dispatch, before any routing: vanilla and mod-registered names alike, from players, mods and the console.

| Field | Type | |
| --- | --- | --- |
| `source` | `command-source` |  |
| `name` | `string` | The command's name, without the slash, as parsed; a line that doesn't parse never reaches mods. |
| `args` | `string` | The raw remainder after the name, spaces included. |
| `mod-registered` | `bool` | A running server mod registered this name. |

### variant `dispatch-decision`

API 65: `cancel` keeps the command from running at all; `reply` answers the source instead of running it (at most 256 characters); `allow` defers to the later mods. An `allow` after an earlier mod's cancel or reply wins nothing.

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `reply` | `option<string>` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `shared-changed` | `func(target: attachment-target, key: string, writer: string)` | API 63: a shared-attachment entry under an `<api>:` prefix this mod watches changed. Own writes are not echoed back. Opt in with `server-hooks.watch-shared` (at most 16 prefixes); at most 32 calls/mod/tick, bounded fuel, delivered in write order; a trap stops only this mod. |
| `craft-executing` | `func(player: player, recipe: string, grid: list<option<death-stack>>) -> decision` | API 64: a player is about to take a crafting grid's result slot (the crafting table, the inventory's 2x2 grid, or a recipe-book click with "craft once"). `recipe` is the id the server matched; `grid` is that grid's input in slot order, 9 for a table and 4 for the inventory, one entry per grid slot. Opt in with event-config's `craft-executing` flag, which this Horizon leaves off for packages built before it. Load order, at most 32 calls/mod/tick, bounded fuel, missing exports silent; a trap stops only its mod. `cancel` leaves the grid, the result and the cursor as they were: the player takes nothing. |
| `player-logging-in` | `func(name: string, address: string) -> login-decision` | API 60: optional, world capability and set-world-hooks opt-in. Load order; first deny wins. Reasons must be nonempty, <=256 chars, without controls. Missing exports and traps allow; past 32 calls a tick the login is refused. A trap stops only its mod. |
| `player-changed-dimension` | `func(player: player, from: string, to: string, at: death-point)` | API 60: after arrival, not respawn within the same dimension. |
| `chunk-loaded` | `func(dimension: string, chunk: chunk-coord, generated: bool)` | API 60: actual server chunk admission, before saved entities; not a client send. |
| `chunk-unloaded` | `func(dimension: string, chunk: chunk-coord)` | API 60: server eviction/idle closure, before unloaded block entities are persisted and dropped. Pending block ticks are discarded. |
| `entity-spawned` | `func(dimension: string, entity-id: s32, entity-kind: string, loaded-from-disk: bool)` | API 60: entity joins level tracking, including disk loads and portal arrivals. After native admission accepts it. No fabricated spawn-cause classification. |
| `entity-untracked` | `func(dimension: string, entity-id: s32, entity-kind: string)` | API 60: leaves level tracking, including removal, death and chunk eviction. |
| `living-damage` | `func(dimension: string, entity-id: s32, entity-kind: string, attacker: option<s32>, amount: f32, damage-type: string) -> damage-decision` | API 60: after native before-damage and legacy player-damage, before reduction. Replacements compose in load order; finite nonnegative values only. First cancel skips later listeners and the matching after event. Invalid replacements allow. |
| `living-damaged` | `func(dimension: string, entity-id: s32, entity-kind: string, attacker: option<s32>, amount: f32, damage-type: string)` | API 60: positive health/absorption loss after reduction, before death-protection recovery. |
| `entity-loot` | `func(dimension: string, entity-id: s32, entity-kind: string, drops: list<death-stack>) -> loot-decision` | API 60: after native loot changes, before API 38 first-claimant handling. Each listener sees prior edits. Cancel clears and stops; allow/trap keeps input. At most 256 input/output stacks, 256 removal indices/appends, 512 component bytes/appended stack, count 1..99. Invalid edits are ignored atomically; duplicate/out-of-range indices are ignored. Oversized inputs bypass unchanged. |
| `player-died` | `func(player: player, dimension: string, at: death-point, drops: list<death-stack>) -> bool` | API 38: a player died. `drops` are the stacks vanilla would drop, after vanishing-curse removal and native loot hooks, in slot order. Only the first mod to opt in through `server-hooks.set-death-drops` is called. Returning true keeps all drops out of the world; the mod can then read them once with `players.claimed-deaths`. Returning false (or failing) leaves vanilla drops untouched, so no items are lost. |
| `machine-ticked` | `func(dimension: string, pos: block-pos, state: string)` | API 40: the server tick is about to run its levels. Opt in with `server-hooks.set-lifecycle-hooks`. At most one call per tick. API 41: a watched content block with a container was ticked. At most 32 calls per mod per tick; opt in with `server-hooks.watch-machines`. |
| `block-entity-ticked` | `func(dimension: string, pos: block-pos, state: string)` | API 49: a loaded block entity this mod attached with `ticking` set. At most 32 calls per mod per tick, rotating fairly over its entities. A trap or fuel overrun stops the mod, as for every hook; the world goes on. |
| `server-tick-start` | `func(tick: u64)` | API 40: the server tick is about to run its levels. Opt in with `server-hooks.set-lifecycle-hooks`. At most one call per tick. |
| `server-tick-end` | `func(tick: u64)` | API 40: the server tick's levels and mod work are done. |
| `player-respawned` | `func(player: player, dimension: string, at: death-point)` | API 40: a player was placed by a respawn, in their respawn level. |
| `before-save` | `func()` | API 40: a level save is about to write its data. API 69: each level save, including an idle level's eviction, is preceded by `server-lifecycle-events.save-begin`. |
| `after-save` | `func(saved: bool)` | API 40: the level save finished; `saved` is false when it failed. |
| `menu-clicked` | `func(player: player, slot: s32, button: s32, mode: s32)` | API 30: optional exports, routed only to the menu's owner; 64 clicks/tick. |
| `menu-closed` | `func(player: player)` | The owned display menu closed, including replacement, death or leave. |
| `init` | `func() -> result<registration, string>` | Once, after loading. An error keeps the mod off and is logged. |
| `tick` | `func(tick: u64)` | Each server tick, with the server's tick counter. |
| `player-joined` | `func(player: player)` | A player joined the server; they are in `players.online` already. |
| `player-left` | `func(player: player)` | A player left the server; they are no longer in `players.online`. |
| `chat` | `func(player: player, text: string)` | A chat message a player sent, as plain text. |
| `command` | `func(player: player, name: string, args: string, values: list<tuple<string, argument-value>>) -> result<option<string>, string>` | `/name args` typed by `player`: ok(some(text)) is their feedback, err(text) their error in red. `values` holds each argument given, by name, in order (an optional one left out isn't there); a line that doesn't parse never reaches the mod: the player gets vanilla's error. |
| `block-broken` | `func(player: player, pos: block-pos, state: string)` | A player broke the block at `pos` in their dimension: `state` is what was there, as `minecraft:oak_log[axis=y]`. |
| `block-used` | `func(player: player, pos: block-pos, state: string, sneaking: bool) -> bool` | API level 28: main-hand block use before vanilla/placement. True consumes it. Opt in through server-hooks.set-block-uses; at most 32 calls/mod/player/tick, past which the use is consumed (refused). |
| `channel-message` | `func(player: player, name: string, data: list<u8>)` | API level 28: channel capability, only this mod id's messages (32/tick). |
| `player-damage` | `func(player: player, attacker: option<s32>, amount: f32, damage-type: string) -> damage-decision` | API 48: before player damage. Attacker is a server entity id, if known. Opt in via event-config; 32 calls/mod/tick, bounded fuel, failures allow. |
| `command-executing` | `func(player: option<player>, text: string) -> command-decision` | API 48: before command dispatch, without the slash. None means a non-player source. |
| `command-dispatching` | `func(dispatch: command-dispatch) -> dispatch-decision` | API 65: before every command dispatch, structured. Opt in with event-config's command-dispatching flag; leave that false when the mod also sets command-executing, or one dispatch reaches both. Mods are called in load order, at most 32 calls/mod/tick, bounded fuel; a failure allows. The first cancel or reply stops the walk: later mods hear nothing of that dispatch. |
| `item-dropped` | `func(player: player, stack: death-stack) -> decision` | API 48: before a player's stack enters the world; cancel preserves the stack. |
| `entity-died` | `func(dimension: string, entity-id: s32, entity-kind: string)` | API 48: a living entity died, after death cancellation checks; observation only. |
| `item-picked-up` | `func(player: player, item: string) -> decision` | API 29: general hooks use flags without watched ids. |
| `chat-sent-filter` | `func(player: player, text: string) -> chat-decision` | Replacements contain at most 256 chat characters; invalid replacements allow. |
| `item-used-on-block` | `func(player: player, item: string, pos: block-pos, state: string, face: s32) -> decision` | Before watched ItemStack.useOn, after the block lets the use pass. Cancel leaves the hand unchanged. |
| `item-used` | `func(player: player, item: string) -> decision` | Before watched Item.use (air or fallback). Cancel suppresses use and consumption. |
| `item-hit-entity` | `func(player: player, item: string, entity-kind: string, entity-id: s32) -> decision` | Before an attack with a watched held item; kind and network id identify the target. |
| `item-use-finished` | `func(player: player, item: string)` | A watched player item completed its timed use; observation only. |
| `block-neighbour-changed` | `func(dimension: string, pos: block-pos, state: string, from: string)` | API 29: observations of the engine's neighbour/random hooks. `from` is the changed block's resource id (the native hook's BlockId). |
| `block-random-tick` | `func(dimension: string, pos: block-pos, state: string)` | Observe an engine random tick, including content blocks with random_ticks. |
| `block-scheduled-tick` | `func(dimension: string, pos: block-pos, state: string)` | A mod-requested tick became due for an unchanged loaded watched block. |
| `block-interacted` | `func(player: player, pos: block-pos, state: string, face: s32, hit-x: f64, hit-y: f64, hit-z: f64, hand: hand, item: string, sneaking: bool) -> decision` | API 29: relative hit coordinates; face is vanilla's 0..5, hand main/off. |
| `block-breaking` | `func(player: player, pos: block-pos, state: string) -> decision` | Before player destruction of a watched block. Cancel keeps it and its drops. |
| `block-placing` | `func(player: player, pos: block-pos, state: string, item: string) -> decision` | Before engine placement of a watched candidate state from item. Cancel preserves block and hand. |
| `block-placed` | `func(player: player, pos: block-pos, state: string)` | A player placed `state` at `pos` in their dimension. |

## `net-events`

Access: exported by the mod: the game calls it.

API 42: optional export for capability `net`: messages from other mods.

| Function | Signature | What it does |
| --- | --- | --- |
| `request` | `func(from: string, method: string, data: list<u8>) -> option<list<u8>>` | API 61: optional synchronous request from the authenticated manifest id, capability `net` at both ends. None declines the request. Bounded like other hooks; requests cannot call another provider. |
| `net-message` | `func(from: string, name: string, data: list<u8>)` | The sending mod's id, the registered payload name and its bytes. |

## `server-hooks`

Access: capability `world`.

API level 28: additive server hook opt-in, capability `world`. Leaves the original server-events.registration record unchanged.

### record `lifecycle-config`

API 40: which lifecycle callbacks a server mod wants. All default false; disabled callbacks cost no guest calls.

| Field | Type | |
| --- | --- | --- |
| `server-tick` | `bool` |  |
| `player-respawned` | `bool` |  |
| `save` | `bool` |  |

### record `behaviour-config`

API 29: all flags default false. Each family has 32 calls/mod/player/server tick; past it block, item, pickup, chat and login vetoes refuse.

| Field | Type | |
| --- | --- | --- |
| `block-breaking` | `bool` |  |
| `block-placing` | `bool` |  |
| `block-interacted` | `bool` |  |
| `block-neighbour-changed` | `bool` |  |
| `block-random-tick` | `bool` |  |
| `block-scheduled-tick` | `bool` |  |
| `item-used-on-block` | `bool` |  |
| `item-used` | `bool` |  |
| `item-hit-entity` | `bool` |  |
| `item-use-finished` | `bool` |  |
| `item-picked-up` | `bool` |  |
| `chat-sent-filter` | `bool` |  |

### record `world-event-config`

API 60: independent flags, false by default; existing config records are frozen.

| Field | Type | |
| --- | --- | --- |
| `player-logging-in` | `bool` |  |
| `player-changed-dimension` | `bool` |  |
| `chunk-loaded` | `bool` |  |
| `chunk-unloaded` | `bool` |  |
| `entity-spawned` | `bool` |  |
| `entity-untracked` | `bool` |  |
| `living-damage` | `bool` |  |
| `living-damaged` | `bool` |  |
| `entity-loot` | `bool` |  |
| `tnt` | `bool` | API 74: also report TNT, falling blocks, and fired projectiles on join/leave. |
| `falling-blocks` | `bool` |  |
| `projectiles` | `bool` |  |

### record `event-config`

API 48: independent general-event flags; all false by default.

| Field | Type | |
| --- | --- | --- |
| `player-damage` | `bool` |  |
| `command-executing` | `bool` |  |
| `item-dropped` | `bool` |  |
| `entity-died` | `bool` |  |
| `craft-executing` | `bool` | API 64: `server-events.craft-executing`; every package sets it explicitly, and false costs the mod no guest calls. |
| `command-dispatching` | `bool` | API 65: `server-events.command-dispatching`; every package sets it explicitly, and false costs the mod no guest calls. |

| Function | Signature | What it does |
| --- | --- | --- |
| `watch-machines` | `func(ids: list<string>) -> result<_, string>` | API 41: receive `machine-ticked` for content blocks whose id matches, at most 64 exact ids or `namespace:*`. Same rules as watch-blocks. |
| `set-lifecycle-hooks` | `func(config: lifecycle-config)` | API 40: replace the lifecycle opt-in flags. |
| `set-death-drops` | `func(enabled: bool)` | API 38: opt in to receiving the dying player's actual drops. The first running mod to opt in claims them; the rest are not called. Disabled by default, so vanilla drops are unchanged. May be set during init. |
| `set-block-uses` | `func(enabled: bool, including-sneaking-item: bool)` | Disabled initially. Sneaking with a nonempty main hand bypasses the hook unless including-sneaking-item is true. May be set during init. |
| `set-world-hooks` | `func(config: world-event-config)` | API 60: world capability, server only. Replace flags; 32 calls/mod/family/tick, bounded event fuel, load order, missing exports silent, failure isolated per mod. |
| `set-event-hooks` | `func(config: event-config)` | Replace general-event flags; each family has 32 calls/mod/tick and bounded fuel. |
| `set-behaviour-hooks` | `func(config: behaviour-config)` | API 29: replace the opt-in flags; disabled flags cost no guest calls. |
| `watch-shared` | `func(prefixes: list<string>) -> result<_, string>` | API 63: watch other mods' shared-attachment writes under these `<api>:` prefixes: mod ids, at most 16, each 1..64 bytes of [a-z0-9_.-]. Replaces the list atomically; invalid input leaves the previous list intact. May be set during init. |
| `watch-blocks` | `func(ids: list<string>) -> result<_, string>` | Exact resource ids or namespace:*, at most 64. No global wildcard. Replaces the list atomically; invalid input leaves the previous list intact. |
| `watch-items` | `func(ids: list<string>) -> result<_, string>` | Replace item id filters atomically, with the same bounds as watch-blocks. |

## `block-watch-ext`

Access: capability `world`.

API level 70: opt-in to server block hooks for every block id. Separate from `server-hooks` so existing exports remain instantiable.

| Function | Signature | What it does |
| --- | --- | --- |
| `watch-all-blocks` | `func(on: bool)` | Enable or disable all-block interception. The existing 32 calls/mod/tick budget applies. |

## `audio-mix`

Access: capability `game-read`.

API level 33: experimental capability `atmosphere` (client mods). The mod defines fog and sky (and from level 34 post effect) profiles keyed by time of day once, then picks a weighted mix of them a few times a second; the game samples, blends and cross-fades them every frame, after vanilla fog and weather and before native mods' fog hooks. Nothing changes in lava, powder snow, blindness, darkness or on the title. API level 75, client, capability `game-read`: the local Music & Sound options.

### record `mix-state`

| Field | Type | |
| --- | --- | --- |
| `master` | `f32` |  |
| `music` | `f32` |  |
| `sound` | `f32` |  |
| `ambient` | `f32` |  |
| `weather` | `f32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `current` | `func() -> option<mix-state>` | Current options volumes, each in 0..1. `sound` is the player sound category; none on the title screen or server. |

## `atmosphere`

Access: capability `atmosphere`.

### record `fog-key`

Atmospheric fog at one time of day; keys wrap from the last back to the first.

| Field | Type | |
| --- | --- | --- |
| `day-time` | `u32` | 0..24000 ticks (0 is 6:00); two keys of a list may not share a time. |
| `color` | `u32` | 0xRRGGBB. |
| `start` | `f32` | Where fog starts and where it is full: blocks 0..4096, or fractions of the render distance 0..2 when `relative`. start <= end. |
| `end` | `f32` |  |
| `relative` | `bool` |  |

### record `sky-key`

The sky's colours at one time of day (0xRRGGBB each).

| Field | Type | |
| --- | --- | --- |
| `day-time` | `u32` |  |
| `zenith` | `u32` | Overhead. |
| `horizon` | `u32` | Near the horizon (the colour vanilla fog fades to). |
| `cloud` | `u32` | Clouds. |
| `cloud-far` | `u32` | Distant clouds: kept for later levels, the game tints all clouds with `cloud` for now. |

### record `water-fog`

Fog with the camera under water: blocks 0..4096, start <= end.

| Field | Type | |
| --- | --- | --- |
| `color` | `u32` |  |
| `start` | `f32` |  |
| `end` | `f32` |  |

### record `profile`

Up to 32 keys per list; a part a profile leaves out (no fog keys, no sky keys, no water fog) stays vanilla where it is mixed in. At least one part.

| Field | Type | |
| --- | --- | --- |
| `fog-keys` | `list<fog-key>` |  |
| `sky-keys` | `list<sky-key>` |  |
| `water-fog` | `option<water-fog>` |  |

### enum `eye-medium`

What the camera is in.

| Case | |
| --- | --- |
| `air` |  |
| `water` |  |
| `lava` |  |
| `powder-snow` |  |

### record `scene`

What a mod picks its mix from, read once per tick.

| Field | Type | |
| --- | --- | --- |
| `rain` | `f32` | 0..1, as the frame draws them. |
| `thunder` | `f32` |  |
| `day-time` | `u32` | 0..24000. |
| `moon-phase` | `u8` | 0 (full) to 7. |
| `camera-x` | `f64` |  |
| `camera-y` | `f64` |  |
| `camera-z` | `f64` |  |
| `yaw` | `f32` |  |
| `pitch` | `f32` |  |
| `eye` | `eye-medium` |  |
| `sky-light` | `u8` | 0..15 at the camera's block. |
| `block-light` | `u8` |  |
| `sky-visible` | `bool` | No block above the camera's column blocks the sky. |

### record `span`

A value range: each particle (or spawn) draws one uniformly in lo..=hi; lo <= hi.

| Field | Type | |
| --- | --- | --- |
| `lo` | `f32` |  |
| `hi` | `f32` |  |

### record `span3`

One range per world axis.

| Field | Type | |
| --- | --- | --- |
| `x` | `span` |  |
| `y` | `span` |  |
| `z` | `span` |  |

### record `wave`

`amplitude * sin(2 pi (age / period + phase))`, age in seconds; each particle draws its own amplitude, period (0.01..600 s) and phase (turns).

| Field | Type | |
| --- | --- | --- |
| `amplitude` | `span` |  |
| `period` | `span` |  |
| `phase` | `span` |  |

### enum `ease`

How a curve goes from one key to the next.

| Case | |
| --- | --- |
| `linear` |  |
| `smooth` |  |
| `step` |  |

### record `curve-key`

A curve's value at a fraction `t` (0..1) of the particle's life.

| Field | Type | |
| --- | --- | --- |
| `t` | `f32` |  |
| `value` | `f32` |  |

### record `curve`

`base * keys(life) + wave(age)`: the base is drawn once per particle; no keys means 1, one key is constant, and up to 8 keys are sorted by `t` and eased between.

| Field | Type | |
| --- | --- | --- |
| `base` | `span` |  |
| `keys` | `list<curve-key>` |  |
| `ease` | `ease` |  |
| `wave` | `option<wave>` |  |

### record `color-key`

A colour (0xRRGGBB) at a fraction `t` of the life, blended linearly.

| Field | Type | |
| --- | --- | --- |
| `t` | `f32` |  |
| `color` | `u32` |  |

### record `curve3`

| Field | Type | |
| --- | --- | --- |
| `x` | `curve` |  |
| `y` | `curve` |  |
| `z` | `curve` |  |

### enum `emitter-shape`

Where an emitter spawns around its anchor plus `offset`.

| Case | |
| --- | --- |
| `point` | At the offset. |
| `box` | In the box of `half-size` (on a face with `surface`). |
| `disc` | In a flat horizontal disc of `radius` (on its rim with `surface`). |
| `sphere` | In a ball of `radius` (on its shell with `surface`). |

### record `emitter`

| Field | Type | |
| --- | --- | --- |
| `looping` | `bool` | Loops forever, or spawns for `duration` seconds and ends. |
| `duration` | `f32` | Seconds, 0.05..600. |
| `rate` | `f32` | Particles per second, 0..2048. |
| `density-scaled` | `bool` | The rate scales with `start-emitter`'s density. |
| `max` | `u32` | This emitter's live particles at most, 1..512. |
| `burst` | `u32` | Spawned at once when it starts, 0..512 (counted in `max`). |
| `shape` | `emitter-shape` |  |
| `offset` | `span3` | From the anchor, drawn per particle: blocks, -64..64. |
| `half-size` | `tuple<f32, f32, f32>` | The box's half extents: blocks 0..64. |
| `radius` | `span` | The disc's or ball's radius, drawn per particle: blocks 0..64. |
| `surface` | `bool` |  |
| `direction` | `option<span3>` | The direction `speed` pushes along, normalised; none: outwards from the shape's centre (a random direction for a point). |

### enum `medium`

Where a particle may live: it dies on leaving it.

| Case | |
| --- | --- |
| `anywhere` |  |
| `air` |  |
| `water` |  |

### enum `frame-mode`

Which sprite of the set a particle shows.

| Case | |
| --- | --- |
| `first` |  |
| `random` | One picked at spawn. |
| `over-life` | First to last over the life. |
| `loop` | Cycling at `frame-rate` per second. |

### record `particle`

| Field | Type | |
| --- | --- | --- |
| `sprite` | `string` | A sprite set: `<namespace>:<name>` for `assets/<namespace>/particles/<name>.json` in the mod's own content (a namespace it owns, capability `registries`), or `minecraft:<type>` for a vanilla particle type's sprites. |
| `frame` | `frame-mode` |  |
| `frame-rate` | `f32` | Sprites per second for `loop`, 0..60. |
| `lifetime` | `span` | Seconds, 0.05..60. |
| `speed` | `span` | Blocks per second along the direction, -64..64. |
| `velocity` | `span3` | Added to the start velocity: blocks per second, -64..64. |
| `drag` | `f32` | Velocity lost per second (`v *= exp(-drag * dt)`), 0..20. |
| `gravity` | `f32` | Downwards, blocks per second squared, -40..40. |
| `acceleration` | `option<curve3>` | Blocks per second squared per axis; curve values -64..64. |
| `size` | `curve` | Quad size in blocks, 0..16. |
| `alpha` | `curve` | 0..1 (clamped after sampling). |
| `color` | `u32` | 0xRRGGBB, used when `color-keys` is empty. |
| `color-keys` | `list<color-key>` | Up to 8. |
| `shade` | `f32` | Each particle darkens by up to this fraction, 0..1. |
| `spin` | `span` | Start roll in degrees and roll per second. |
| `spin-rate` | `span` |  |
| `fade-near` | `option<span>` | Invisible nearer than `lo` blocks from the camera, full from `hi` (0..128). |
| `fade-far` | `option<span>` | Full until `lo` blocks from the camera, gone from `hi` (0..128). |
| `emissive` | `bool` | Full bright instead of the world's light. |
| `translucent` | `bool` | Drawn on the translucent particle layer (otherwise cut out). |
| `only-in` | `medium` |  |
| `die-nearer-than` | `f32` | Dies when the camera comes nearer than this many blocks, 0 (off)..16. |

### record `effect`

A particle effect: how an emitter spawns and how each particle moves and looks.

| Field | Type | |
| --- | --- | --- |
| `emitter` | `emitter` |  |
| `particle` | `particle` |  |

### variant `anchor`

What an emitter is placed at: the camera (followed, world axes) or a fixed point.

| Case | Payload | |
| --- | --- | --- |
| `camera` |  |  |
| `point` | `tuple<f64, f64, f64>` |  |

### enum `sky-blend`

How a sky sprite goes over the sky: alpha blended, or adding light (aurora, meteors).

| Case | |
| --- | --- |
| `translucent` |  |
| `emissive` |  |

### enum `sky-space`

What a sky sprite's direction is fixed to: the compass (the world's axes), or the stars (turning with the sun, moon and stars through the day).

| Case | |
| --- | --- |
| `compass` |  |
| `stars` |  |

### record `sky-sprite`

A textured quad on the sky dome, drawn after the sky and stars, before clouds and terrain.

| Field | Type | |
| --- | --- | --- |
| `key` | `u32` | The mod's key: a sprite set again under the same key keeps its age (drift, lifetime). |
| `texture` | `string` | `<namespace>:<path>`, the PNG `assets/<namespace>/textures/<path>.png` of the game's resources: `minecraft`, one of this mod's namespaces (its own content needs capability `registries`), or Horizon's own `horizon:sky/glow`, `disc`, `streak` or `veil`. |
| `uv` | `tuple<f32, f32, f32, f32>` | The part of the texture shown: u0, v0, u1, v1 in 0..1. |
| `yaw` | `f32` | Compass direction in degrees, as the player's yaw (0 south, 90 west). |
| `elevation` | `f32` | Height above the horizon in degrees, -90..90 (up is positive). |
| `width` | `f32` | Angular width and height in degrees, 0..120. |
| `height` | `f32` |  |
| `roll` | `f32` | Turn about the direction, in degrees. |
| `tint` | `u32` | 0xRRGGBB multiplied with the texture, and an alpha 0..1. |
| `alpha` | `f32` |  |
| `blend` | `sky-blend` |  |
| `space` | `sky-space` |  |
| `drift-yaw` | `f32` | Degrees per second the game adds to yaw, elevation and roll, each -360..360. |
| `drift-elevation` | `f32` |  |
| `spin` | `f32` |  |
| `lifetime` | `f32` | Seconds from the key's first showing until it is gone, 0 (forever) or 0.05..600; it fades in over `fade-in` seconds and out over the last `fade-out` (each 0..lifetime, `fade-in` 0..60 without a lifetime). |
| `fade-in` | `f32` |  |
| `fade-out` | `f32` |  |

### record `post-key`

API level 34: the built-in post effects at one time of day; keys wrap from the last back to the first. They only scale within the player's Bloom and Shadows settings: an effect the player has off stays off, whatever a mod asks.

| Field | Type | |
| --- | --- | --- |
| `day-time` | `u32` | 0..24000 ticks; two keys of a list may not share a time. |
| `exposure` | `f32` | The world's brightness multiplier, 0.25..4 (1 unchanged). Applied with the bloom composite, so only while Bloom is on. |
| `bloom-intensity` | `f32` | Multiplies the Bloom setting's intensity, 0..2 (1 unchanged, 0 no bloom). |
| `bloom-threshold` | `f32` | Soft luma threshold on the light sources that bloom, 0..1 (0: all of them). |
| `shadow-strength` | `f32` | The share of the sky light a sun or moon shadow takes away, 0..1 (0.5 unchanged). |
| `shadow-softness` | `f32` | Shadow edge softening, 0..1 (0 unchanged): a few more map lookups on Medium and High, ignored on Low. |
| `saturation` | `f32` | Colour saturation, 0..2 (1 unchanged, 0 grey). With the bloom composite, as exposure. |

| Function | Signature | What it does |
| --- | --- | --- |
| `define-profile` | `func(profile: profile) -> result<u32, string>` | Stores a profile (at most 64 per mod) and returns its id. Profiles are never removed. |
| `set-mix` | `func(weights: list<tuple<u32, f32>>, transition-seconds: f32) -> result<_, string>` | Blends up to 4 of this mod's profiles: weights >= 0, normalised by the game; an empty list returns to vanilla. The game cross-fades from what it shows now over `transition-seconds` (0..30, clamped). Errors keep the previous mix. More than 8 calls per second are ignored. With several mods, the first in load order with a mix wins. |
| `conditions` | `func() -> option<scene>` | None on the title screen. |
| `define-effect` | `func(effect: effect) -> result<u32, string>` | Stores an effect (at most 256 per mod) and returns its id. Effects are never removed. |
| `start-emitter` | `func(effect: u32, anchor: anchor, density: f32, tint: u32) -> result<u32, string>` | Starts an emitter of one of this mod's effects (at most 48 live per mod); `density` 0..4 scales a density-scaled rate, `tint` (0xRRGGBB) multiplies the colour. The game simulates its particles; a mod's live particles are capped at 3072 and its spawns at 512 per tick. Nothing spawns on the title screen, while paused, with Particles: Minimal, or more than 64 blocks from the camera. A one-shot emitter's id frees when it ends. |
| `move-emitter` | `func(emitter: u32, anchor: anchor) -> result<_, string>` | Moves a live emitter. |
| `stop-emitter` | `func(emitter: u32, fade: bool) -> result<_, string>` | Stops a live emitter; with `fade` its particles live out their lives, without they go at once. Its id may be reused. |
| `set-sky-sprites` | `func(sprites: list<sky-sprite>) -> result<_, string>` | Replaces this mod's sky sprites (at most 256; an empty list removes them). The game moves and fades them each frame, so a mod sets them only when they change; at most 20 calls in 20 ticks are taken, later ones fail. Not drawn on the title screen, where the sky is not (the Nether, Horizon's sky option off), under blindness or darkness, or with a shader pack that draws its own sky. |
| `define-post-profile` | `func(keys: list<post-key>) -> result<u32, string>` | Stores a profile (counted in define-profile's 64) holding only post keys (1..32) and returns its id, mixed by set-mix like any other profile. |
| `set-post-keys` | `func(profile: u32, keys: list<post-key>) -> result<_, string>` | Replaces the post keys (0..32; an empty list removes them) of one of this mod's profiles, so a fog or sky profile also carries post effects. A mix showing the profile picks them up at once. Errors keep the previous keys. |

## `channel`

Access: capability `channel`.

API level 28: experimental capability `channel`, on either side.

| Function | Signature | What it does |
| --- | --- | --- |
| `send` | `func(name: string, data: list<u8>) -> result<_, string>` | Client to the same mod id on the server. Name [a-z0-9_./-]{1,64}. Data at most 65536 bytes, 32 messages/mod/tick across all hooks. Err when disconnected, unnegotiated, missing peer mod, or over a limit. |
| `send-to-player` | `func(player: string, name: string, data: list<u8>) -> result<_, string>` | Server to an online player by UUID or exact name, with the same limits. |

## `channel-events`

Access: exported by the mod: the game calls it.

API level 28: optional client export, gated by capability `channel`.

| Function | Signature | What it does |
| --- | --- | --- |
| `message` | `func(name: string, data: list<u8>)` | A complete message from the same mod id on the server, at most 32/tick. |

## `messaging`

Access: capability `shared-messaging`.

API 67: validated mod packets over the negotiated channel transport.

### enum `side`

| Case | |
| --- | --- |
| `client` |  |
| `server` |  |

### enum `field-kind`

| Case | |
| --- | --- |
| `byte` |  |
| `short` |  |
| `int` |  |
| `long` |  |
| `signed-byte` |  |
| `signed-short` |  |
| `signed-int` |  |
| `signed-long` |  |
| `boolean` |  |
| `float` |  |
| `double` |  |
| `text` |  |
| `raw-bytes` |  |
| `uuid` |  |

### record `packet-field`

| Field | Type | |
| --- | --- | --- |
| `name` | `string` |  |
| `kind` | `field-kind` |  |
| `repeated` | `bool` |  |
| `optional` | `bool` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `define-packet` | `func(name: string, direction: side, fields: list<packet-field>) -> result<_, string>` | Register a name in this mod's negotiated channel, with at most 32 unique fields. Values are big-endian; fixed-width kinds use their named width, text/raw-bytes have a big-endian u32 byte length, optional fields have a 0/1 presence byte, and repeated fields have a big-endian u16 count before their values. No trailing bytes allowed. |
| `subscribe` | `func(names: list<string>) -> result<_, string>` | Subscribe to packet names registered by this mod. |
| `send` | `func(name: string, data: list<u8>) -> result<_, string>` | Send client to server, or server to every online peer. |
| `send-to` | `func(player: string, name: string, data: list<u8>) -> result<_, string>` | Server only: send to an online player's UUID or exact name. |
| `cancel` | `func(packet: u64) -> result<_, string>` | Server only: cancel a cancellable action observed this tick. |

## `messaging-events`

Access: exported by the mod: the game calls it.

API 67: optional messaging callbacks.

| Function | Signature | What it does |
| --- | --- | --- |
| `message` | `func(packet: u64, name: string, data: list<u8>)` | A validated packet delivered by the negotiated channel. |
| `outgoing` | `func(name: string) -> bool` | Return true to refuse the local player's PlayerAction, Interact, UseItemOn or UseItem packet; movement, chat and session packets are outside this hook. A trap or work overrun allows the action and stops the mod, discarding outputs from that callback. |

## `messaging-ext`

Access: capability `shared-messaging`.

API 81: schema-version negotiation, bounded raw packet payloads and server-side action cancellation, additive to `messaging`.

| Function | Signature | What it does |
| --- | --- | --- |
| `set-schema-version` | `func(version: u32) -> result<_, string>` | Set this mod's packet schema version for peers to negotiate at channel handshake. Versions are 1..65535; the default is 1. Errors keep the old value. |
| `server-schema-version` | `func() -> option<u32>` | Client only: the server peer's announced schema version for this mod, or none when the peer has not offered one. |
| `player-schema-version` | `func(player: string) -> option<u32>` | Server only: an online player's announced schema version for this mod, by UUID or exact name, or none when absent or not offered. |
| `send-raw` | `func(name: string, data: list<u8>) -> result<_, string>` | Send an unvalidated raw payload over the negotiated channel, at most 65536 bytes and 32 messages per mod per tick. Client sends to the server peer; server sends to every online peer. Typed schema versions are not checked for raw payloads. |
| `send-raw-to` | `func(player: string, name: string, data: list<u8>) -> result<_, string>` | Server only: send a raw payload to an online player's UUID or exact name. |
| `subscribe-raw` | `func(names: list<string>) -> result<_, string>` | Subscribe to raw payload names delivered by the negotiated channel. Names use [a-z0-9_./-]{1,64}, at most 16 names; these are separate from `messaging.subscribe` and need no packet declaration. |

## `messaging-ext-events`

Access: exported by the mod: the game calls it.

API 81: optional raw payload and server action callbacks.

| Function | Signature | What it does |
| --- | --- | --- |
| `raw` | `func(packet: u64, name: string, data: list<u8>)` | A raw payload matching `subscribe-raw`, delivered after the channel receive budget, at most 32/tick. |
| `action` | `func(packet: u64, player: string, name: string) -> bool` | Server action about to run for an online player: name is one of player-action, interact, use-item-on, use-item or attack, and packet is the id passed to `messaging.cancel`. Return true to cancel that action. A trap or work overrun allows the action and stops the mod, discarding outputs from that callback. |

## `text`

Access: always granted.

API 52: text helpers that need no capability.

| Function | Signature | What it does |
| --- | --- | --- |
| `format` | `func(template: string, vars: list<tuple<string, string>>) -> result<string, string>` | Replaces `%name%` and `${name}` in `template` with the value of `name` from `vars` (at most 64 pairs; a repeated name takes its last value). A placeholder whose name is not in `vars` stays as written, and a value is not expanded again. Names are ASCII letters, digits, `_`, `.` and `-`. The result is at most 4096 characters, else an error. The template is at most 4096 characters too. At most 64 calls per mod per tick, with `tell-rich`. |

## `http`

Access: capability `http`.

Capability `http`: HTTPS requests to the public DNS hosts declared in `http-hosts`. Responses are limited to 8 MiB; each mod may have 8 requests pending and make 10 requests per minute, with a 16 MiB rolling-hour wire budget. API 57's `get` answers through `http-events.response`; API 67's `fetch` streams successful bodies through `http-chunk-events`. API 82's `send` adds arbitrary methods, validated request headers, bounded redirects and host-controlled TLS options.

### enum `method`

HTTP methods supported by the capability. Requests are HTTPS only.

| Case | |
| --- | --- |
| `get` |  |
| `post` |  |
| `put` |  |

### record `request`

| Field | Type | |
| --- | --- | --- |
| `method` | `method` |  |
| `url` | `string` |  |
| `headers` | `list<tuple<string, string>>` |  |
| `body` | `option<list<u8>>` |  |

### variant `http-error`

Why a fetch failed. `bad-status` carries the HTTP status.

| Case | Payload | |
| --- | --- | --- |
| `invalid-url` |  |  |
| `host-not-listed` |  |  |
| `blocked-address` |  |  |
| `bad-status` | `u16` |  |
| `tls-failed` |  |  |
| `timeout` |  |  |
| `too-large` |  |  |
| `too-many-requests` |  |  |
| `budget-exhausted` |  |  |
| `queue-full` |  |  |
| `offline` |  |  |
| `cancelled` |  |  |

### record `http-response`

| Field | Type | |
| --- | --- | --- |
| `body` | `list<u8>` |  |
| `from-cache` | `bool` |  |

### variant `http-outcome`

| Case | Payload | |
| --- | --- | --- |
| `ok` | `http-response` |  |
| `failed` | `http-error` |  |

### enum `redirect-policy`

API 82: how `send` treats 3xx responses.

| Case | |
| --- | --- |
| `none` | Refuse a redirect and return its status as `bad-status`. |
| `listed-hosts` | Follow up to `max-redirects` hops only to HTTPS URLs on declared hosts. |

### enum `tls-version`

API 82: minimum TLS protocol version for `send`.

| Case | |
| --- | --- |
| `tls12` |  |
| `tls13` |  |

### record `tls-options`

API 82: optional extra TLS settings for the host's rustls client. Built-in public roots stay trusted and certificate verification cannot be disabled.

| Field | Type | |
| --- | --- | --- |
| `extra-roots` | `list<list<u8>>` | DER-encoded trust anchors added to the built-in public roots (at most 16, 64 KiB each). |
| `client-certificate` | `list<list<u8>>` | DER-encoded client certificate chain, leaf first (at most 8, 64 KiB each). |
| `client-key` | `option<list<u8>>` | DER-encoded PKCS#8, PKCS#1 or SEC1 private key for `client-certificate`. |
| `min-version` | `option<tls-version>` | Minimum TLS version; absent allows TLS 1.2 and 1.3. |

### record `send-request`

API 82: a full request for `send`.

| Field | Type | |
| --- | --- | --- |
| `method` | `string` | Any HTTP token except CONNECT, at most 32 characters. |
| `url` | `string` |  |
| `headers` | `list<tuple<string, string>>` | At most 64 headers, 16 KiB total. Host, Content-Length and Accept-Encoding are checked against the URL and body; hop-by-hop headers (Connection, Transfer-Encoding, Upgrade, TE, Trailer and Proxy-*) are refused. Authorization, Cookie and User-Agent are sent. |
| `body` | `option<list<u8>>` |  |
| `redirects` | `redirect-policy` |  |
| `max-redirects` | `u32` | At most 10 redirect hops; 0 refuses redirects like `none`. |
| `tls` | `option<tls-options>` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `get` | `func(url: string, max-age-seconds: u32) -> result<u32, http-error>` | Start a GET, or reuse a cached body no older than `max-age-seconds`. Returns the request id; errors are reported before any request is sent. |
| `fetch` | `func(request: request, max-age-seconds: u32) -> result<u32, http-error>` | Start a bounded GET, POST or PUT request. At most 32 headers and a 1 MiB request body are accepted. Successful responses arrive in chunks through the optional `http-chunk-events` export; callbacks run only between hooks. |
| `send` | `func(request: send-request, max-age-seconds: u32) -> result<u32, http-error>` | API 82: start a bounded request with any HTTP method, validated headers, optional redirects and TLS options. At most a 1 MiB request body and 64 headers are accepted. Successful responses stream through `http-chunk-events.chunk`; failures arrive through `http-events.response`. |
| `read` | `func(id: u32, offset: u32, len: u32) -> option<list<u8>>` | Read from a response while its chunk callback is running. `len` is capped at 65536 bytes; `none` means absent or complete. |
| `cancel` | `func(id: u32) -> bool` | Cancel a pending request. True if it was still pending. |

## `http-chunk-events`

Access: exported by the mod: the game calls it.

API level 67: bounded response stream callback. Separate from `http-events` so components built before this interface keep instantiating.

| Function | Signature | What it does |
| --- | --- | --- |
| `chunk` | `func(id: u32, from: u32, data: list<u8>, done: bool)` | A contiguous response slice. Chunks are at most 64 KiB, with at most 1 MiB delivered per frame. |

## `http-events`

Access: exported by the mod: the game calls it.

API level 57: the mod's response callback for `http.get`. The types are repeated here rather than `use`d from `http`: a `use` of an imported interface makes every guest import it, even one that never fetches.

### variant `http-error`

Same as `http.http-error`.

| Case | Payload | |
| --- | --- | --- |
| `invalid-url` |  |  |
| `host-not-listed` |  |  |
| `blocked-address` |  |  |
| `bad-status` | `u16` |  |
| `tls-failed` |  |  |
| `timeout` |  |  |
| `too-large` |  |  |
| `too-many-requests` |  |  |
| `budget-exhausted` |  |  |
| `queue-full` |  |  |
| `offline` |  |  |
| `cancelled` |  |  |

### record `http-response`

Same as `http.http-response`.

| Field | Type | |
| --- | --- | --- |
| `body` | `list<u8>` |  |
| `from-cache` | `bool` |  |

### variant `http-outcome`

Same as `http.http-outcome`.

| Case | Payload | |
| --- | --- | --- |
| `ok` | `http-response` |  |
| `failed` | `http-error` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `response` | `func(id: u32, outcome: http-outcome)` | The answer to `http.get`, or a failed `http.fetch`, delivered once. Successful `fetch` bodies use `http-chunk-events.chunk` instead. |

## `tooltip-events`

Access: exported by the mod: the game calls it.

API level 58: the mod's tooltip callback, called with an item the player is hovering. Lines are appended under the vanilla tooltip. Needs `set-tooltip-hook`.

### record `tooltip-item`

Same fields as `game.item-info`, repeated so this export does not `use` the `game` import (see `http-events`).

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |
| `display-name` | `string` |  |
| `lore` | `list<string>` |  |
| `components` | `string` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `lines` | `func(item: tooltip-item) -> list<string>` | Extra lines for a hovered item. The host keeps the answer for about a second, so a steady hover makes no call. At most 8 lines of 256 characters are kept. |

## `server-player-items`

Access: exported by the mod: the game calls it.

API 90, server-player-items capability. Player names, item ids and block coordinates are snapshots. True vetoes the action. The first veto or valid edit wins in load order. A trap discards that listener's outputs and continues.

| Function | Signature | What it does |
| --- | --- | --- |
| `anvil-update` | `func(player: string, pos: tuple<s32, s32, s32>, item: string, cost: s32) -> option<s32>` | Prepared result. None keeps the cost, 0 hides the result, 1..39 sets the level cost. Other values are ignored. |
| `anvil-craft` | `func(player: string, pos: tuple<s32, s32, s32>, item: string) -> bool` | Veto taking the result before inputs, levels or durability are spent. |
| `grindstone` | `func(player: string, pos: tuple<s32, s32, s32>, item: string) -> bool` | Veto a prepared grindstone result before the menu is sent. |
| `enchant-item` | `func(player: string, pos: tuple<s32, s32, s32>, item: string, levels: s32)` | Observe the enchanted item and levels required after applying the enchantment. |
| `villager-trade` | `func(player: string, merchant: u32, kind: string, item: string, count: u32)` | Observe each completed trade with a villager or wandering trader. |
| `item-fished` | `func(player: string, item: string, count: u32) -> bool` | Veto one rolled catch before statistics, drops and experience. |
| `set-spawn` | `func(player: string, dimension: string, pos: tuple<s32, s32, s32>, cause: string) -> bool` | Veto changing the player's respawn point. |
| `wake-up` | `func(player: string, pos: tuple<s32, s32, s32>)` | Observe leaving a bed at its head position. |
| `can-sleep` | `func(player: string, pos: tuple<s32, s32, s32>) -> bool` | Veto sleeping after the normal checks pass. |
| `hotbar-slot-switch` | `func(player: string, previous: s32, requested: s32) -> bool` | Veto a requested selection change between zero-based hotbar slots. |
| `item-stacked-on-other` | `func(player: string, carried: string, target: string, secondary: bool) -> bool` | Veto a primary or secondary pickup click with a carried stack on an occupied slot. |

## `server-registration-events`

Access: capability `server-registration-events`.

API 92, experimental. Requires capability and experimental opt-in `server-registration-events` on a server mod. Additive registration-time entries for game tests, loot context parameters, recipe properties, cauldron interactions, spawn placements, POI types, structure conversions, creative-tab contents, pack finders, default data components and block-entity-type blocks. Every entry id is owned by the calling mod's manifest-id namespace. Registering a kind and id the mod already owns replaces its entry; an id owned by another mod is refused. Entries are validated data and are removed when the mod stops, traps, reloads or calls `unregister`/`clear`. At most 64 calls per mod per tick (invalid calls included) and 128 entries per mod across all kinds. No engine handles, filesystem or network access is granted. These functions return the mod's total entry count after the call.

### enum `context-kind`

| Case | |
| --- | --- |
| `number` |  |
| `flag` |  |
| `text` |  |
| `entity` |  |
| `item` |  |
| `block` |  |

### enum `value-kind`

| Case | |
| --- | --- |
| `number` |  |
| `flag` |  |
| `text` |  |

### enum `heightmap`

| Case | |
| --- | --- |
| `motion-blocking` |  |
| `world-surface` |  |
| `ocean-floor` |  |

### enum `registration-kind`

| Case | |
| --- | --- |
| `game-test` |  |
| `loot-context-param` |  |
| `recipe-property` |  |
| `cauldron-interaction` |  |
| `spawn-placement` |  |
| `poi-type` |  |
| `structure-conversion` |  |
| `creative-tab-content` |  |
| `pack-finder` |  |
| `default-data-component` |  |
| `block-entity-block` |  |

### record `game-test`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `structure` | `string` |  |
| `max-ticks` | `u32` |  |
| `required-successes` | `u32` |  |

### record `loot-context-param`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `kind` | `context-kind` |  |

### record `recipe-property`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `value-kind` | `value-kind` |  |

### record `cauldron-interaction`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `cauldron` | `string` |  |
| `item` | `string` |  |
| `output` | `string` |  |

### record `spawn-placement`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `entity` | `string` |  |
| `block` | `string` |  |
| `heightmap` | `heightmap` |  |

### record `poi-type`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `block` | `string` |  |
| `ticket-count` | `u32` |  |
| `search-radius` | `u32` |  |

### record `structure-conversion`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `source` | `string` |  |
| `target` | `string` |  |

### record `creative-tab-content`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `tab` | `string` |  |
| `item` | `string` |  |
| `position` | `u32` |  |

### record `pack-finder`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `pack` | `string` |  |
| `priority` | `s32` |  |
| `required` | `bool` |  |

### record `default-data-component`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `item` | `string` |  |
| `component` | `string` |  |
| `value` | `string` |  |

### record `block-entity-block`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `block` | `string` |  |
| `entity-type` | `string` |  |
| `ticking` | `bool` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `register-game-test` | `func(test: game-test) -> result<u32, string>` | Register or replace a game test entry; returns the mod's total entry count. |
| `register-loot-context-param` | `func(param: loot-context-param) -> result<u32, string>` | Register or replace a loot context parameter entry; returns the mod's total entry count. |
| `register-recipe-property` | `func(property: recipe-property) -> result<u32, string>` | Register or replace a recipe property entry; returns the mod's total entry count. |
| `register-cauldron-interaction` | `func(interaction: cauldron-interaction) -> result<u32, string>` | Register or replace a cauldron interaction entry; returns the mod's total entry count. |
| `register-spawn-placement` | `func(placement: spawn-placement) -> result<u32, string>` | Register or replace a spawn placement entry; returns the mod's total entry count. |
| `register-poi-type` | `func(poi: poi-type) -> result<u32, string>` | Register or replace a POI type entry; returns the mod's total entry count. |
| `register-structure-conversion` | `func(conversion: structure-conversion) -> result<u32, string>` | Register or replace a structure conversion entry; returns the mod's total entry count. |
| `add-creative-tab-contents` | `func(content: creative-tab-content) -> result<u32, string>` | Add or replace creative-tab content; returns the mod's total entry count. |
| `register-pack-finder` | `func(finder: pack-finder) -> result<u32, string>` | Register or replace a pack finder entry; returns the mod's total entry count. |
| `set-default-data-component` | `func(component: default-data-component) -> result<u32, string>` | Set or replace a default data component entry; returns the mod's total entry count. |
| `register-block-entity-block` | `func(block: block-entity-block) -> result<u32, string>` | Register or replace a block-entity-type block entry; returns the mod's total entry count. |
| `unregister` | `func(kind: registration-kind, id: string) -> result<bool, string>` | Remove one of the mod's own entries; false when it was absent. |
| `clear` | `func() -> result<u32, string>` | Remove all of the mod's entries and return how many were removed. |

## `server-mob-lifecycle`

Access: exported by the mod: the game calls it.

API 95, server-mob-lifecycle capability. Entity ids, kinds, item ids and positions are snapshots; no world handle, filesystem or network access is granted. Boolean results veto the proposed action unless documented otherwise. The first veto or valid replacement wins in load order. A trap discards that listener's outputs and lets later mods run.

| Function | Signature | What it does |
| --- | --- | --- |
| `conversion` | `func(entity: u32, source: string, target: string) -> bool` | A mob is about to convert into `target`; true keeps it as it is. |
| `split` | `func(entity: u32, kind: string, size: s32, child-size: s32, count: u32) -> option<u32>` | A slime or magma cube is about to split into `count` children. None keeps it; Some(0..=64) replaces the count. |
| `despawn` | `func(entity: u32, kind: string) -> bool` | A mob is about to despawn; true keeps it. |
| `spawn-cluster-size` | `func(kind: string, pos: tuple<s32, s32, s32>, proposed: u32) -> option<u32>` | A spawn cluster is being sized; Some(0..=64) replaces the proposed count. |
| `baby-spawn` | `func(parent: u32, partner: u32, player: string, kind: string) -> bool` | Two animals are about to make a baby; true cancels the baby. |
| `animal-tame` | `func(player: string, entity: u32, kind: string, item: string) -> bool` | A player is about to tame a mob with `item`; true cancels the taming. |
| `enderman-anger` | `func(entity: u32, player: string) -> bool` | An enderman is about to become angry at `player`; true cancels the anger. |
| `armor-hurt` | `func(entity: u32, kind: string, slot: string, item: string, damage: s32) -> option<s32>` | Armor is about to take `damage`; Some(0..=10000) replaces the damage. |
| `equipment-drop-chance` | `func(entity: u32, kind: string, slot: string, item: string, chance: f32) -> option<f32>` | A mob's equipment drop `chance` (0..=2) is being decided; Some(0..=2) replaces it. |
| `village-siege` | `func(dimension: string, player: string, pos: tuple<f64, f64, f64>) -> bool` | A village siege found a spawn position; true stops the siege. |
| `custom-spawners` | `func(kind: string, pos: tuple<s32, s32, s32>, count: s32) -> option<s32>` | A custom spawner is choosing how many mobs to spawn; Some(0..=64) replaces the count. |
| `mob-griefing` | `func(entity: u32, kind: string, pos: tuple<s32, s32, s32>, action: string) -> bool` | A mob's `action` at `pos` would change blocks; true denies the griefing. |
| `invulnerability-check` | `func(entity: u32, kind: string, source: string, amount: f32) -> bool` | A mob is about to take `amount` damage from `source`; true treats it as invulnerable. |
| `item-expire` | `func(entity: u32, item: string, count: u32, extra-life: s32) -> option<s32>` | A dropped item reached its lifetime; Some(0..=32766) replaces the extra life in ticks. |

## `bossbars`

Access: capability `bossbars`.

API 46, experimental: mod-owned boss bars. Requires capability and experimental opt-in `bossbars`. Local ids are [a-z0-9_.-]{1,32}; stored as horizon_mod:<mod-id>/<local-id> in data/minecraft/custom_boss_events.dat. Limits per mod: 16 bars, 64 player UUIDs per bar, titles 256 Unicode characters. Titles are literal text without control characters. Colours: pink, blue, red, green, yellow, purple, white. Styles: progress, notched_6, notched_10, notched_12, notched_20. Existing ids are errors; remove before recreating. Objects survive world saves/restarts; unloading or stopping their mod removes them. Calls require a loaded server world; dedicated-server init runs before world open.

| Function | Signature | What it does |
| --- | --- | --- |
| `create` | `func(id: string, title: string, colour: string, style: string) -> result<_, string>` | Create an owned bar with the given literal title, colour and style. |
| `set-progress` | `func(id: string, progress: f32) -> result<_, string>` | Finite fraction in [0,1], saved at millionth precision. |
| `set-title` | `func(id: string, title: string) -> result<_, string>` | Replace the literal title of an owned bar. |
| `set-colour` | `func(id: string, colour: string) -> result<_, string>` | Set the colour of an owned bar. |
| `add-player` | `func(id: string, player: string) -> result<_, string>` | Player is a canonical hyphenated UUID, including offline players. |
| `remove-player` | `func(id: string, player: string) -> result<_, string>` | Remove a UUID from an owned bar; absent viewers are a no-op. |
| `remove` | `func(id: string) -> result<_, string>` | Remove an owned bar and stop displaying it. |

## `scoreboard`

Access: capability `scoreboard`.

API 46, experimental: mod-owned dummy objectives and scores. Requires capability and experimental opt-in `scoreboard`. Local names [a-z0-9_.-]{1,32} are stored as horizon_mod:<mod-id>/<name> in data/minecraft/scoreboard.dat. Limits per mod: 32 objectives, 1024 scores total; holders 1..40 Unicode characters without whitespace or controls; titles at most 256 characters. Existing names are errors. Unloading/stopping the mod removes its objects. Calls require a loaded server world; dedicated-server init runs before world open.

| Function | Signature | What it does |
| --- | --- | --- |
| `create-objective` | `func(name: string, title: string) -> result<_, string>` | Create an owned writable dummy objective with a literal title. |
| `remove-objective` | `func(name: string) -> result<_, string>` | Remove an owned objective, its scores and its display slots. |
| `set-display-slot` | `func(slot: string, objective: option<string>) -> result<_, string>` | list, sidebar, below_name or sidebar.team.<vanilla-colour>. None clears a slot. A slot displaying another owner's objective cannot be changed. |
| `set-score` | `func(objective: string, holder: string, value: s32) -> result<_, string>` | Set a holder score in an owned objective. |
| `add-score` | `func(objective: string, holder: string, amount: s32) -> result<_, string>` | Fails on signed 32-bit overflow, without changing the score. |
| `reset-score` | `func(objective: string, holder: string) -> result<_, string>` | Reset one holder score in an owned objective; missing scores are a no-op. |

## `teams`

Access: capability `teams`.

API 46, experimental: mod-owned teams in data/minecraft/scoreboard.dat. Requires capability and experimental opt-in `teams`. Local names [a-z0-9_.-]{1,32} are stored as horizon_mod:<mod-id>/<name>. Limits per mod: 32 teams, 256 members per team. Members follow scoreboard holder validation. A member of another owner's team cannot be moved or removed. Existing names are errors. Unloading/stopping the mod removes its teams. Calls require a loaded server world; dedicated-server init runs before world open.

| Function | Signature | What it does |
| --- | --- | --- |
| `create` | `func(name: string) -> result<_, string>` | Create an owned team with vanilla default rules. |
| `remove` | `func(name: string) -> result<_, string>` | Remove an owned team and release its members. |
| `add-member` | `func(name: string, member: string) -> result<_, string>` | Join an owned team; may move a member from another team of this mod. |
| `remove-member` | `func(name: string, member: string) -> result<_, string>` | Leave this owned team; absent members are a no-op. |
| `set-colour` | `func(name: string, colour: option<string>) -> result<_, string>` | Any vanilla team colour; none resets to the default. |
| `set-friendly-fire` | `func(name: string, enabled: bool) -> result<_, string>` | Maps directly to the engine team's allow_friendly_fire. |
| `set-name-tag-visibility` | `func(name: string, visibility: string) -> result<_, string>` | always, never, hideForOtherTeams, hideForOwnTeam; maps to nametag_visibility. |

## `advancements`

Access: capability `advancements`.

API 47, experimental. Requires capability and experimental opt-in `advancements`. Online players use canonical hyphenated UUIDs. Loaded advancement ids include data packs and mod namespaces; unknown ids or criteria are errors. Awards run vanilla rewards and progress notifications. Available in ordinary server event/tick dispatch and commands. Init, lifecycle, save and respawn hooks return errors. While a player's context is active, only that player can be targeted. At most 64 calls per mod per tick, including invalid calls. Pages contain at most 128 entries, in advancement tree order.

### record `progress-entry`

| Field | Type | |
| --- | --- | --- |
| `id` | `string` |  |
| `done` | `bool` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `award-criterion` | `func(player: string, advancement-id: string, criterion: string) -> result<bool, string>` | True if the criterion changed; repeated awards are false. |
| `revoke-criterion` | `func(player: string, advancement-id: string, criterion: string) -> result<bool, string>` | True if the criterion changed; repeated revocations are false. |
| `has-advancement` | `func(player: string, advancement-id: string) -> result<bool, string>` | Whether all requirement groups of this loaded advancement are complete. |
| `list-progress` | `func(player: string, offset: u32, limit: u32) -> result<list<progress-entry>, string>` | All loaded advancements, including those without progress. Limit is 1..128. |

## `registries-read`

Access: capability `registries-read`.

API 47, experimental. Requires capability and experimental opt-in `registries-read`. Read-only loaded registry ids and resolved data-pack tags, including mod content. At most 64 calls per mod per tick, including invalid calls. Pages are sorted by id; limit must be 1..128. Unknown tags or ids are errors. No leading # on tag ids. No capability `world` needed.

### enum `registry-kind`

| Case | |
| --- | --- |
| `block` |  |
| `item` |  |
| `entity` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `list-ids` | `func(kind: registry-kind, offset: u32, limit: u32) -> result<list<string>, string>` | List unique ids in this registry, in lexicographic order. |
| `tag-contains` | `func(kind: registry-kind, tag: string, id: string) -> result<bool, string>` | Test membership of a known id in a known resolved tag. |
| `tag-members` | `func(kind: registry-kind, tag: string, offset: u32, limit: u32) -> result<list<string>, string>` | List members of a known tag, in lexicographic order. |

## `registries-edit`

Access: capability `registries-edit`.

API 79, experimental. Requires capability and experimental opt-in `registries-edit`. Runtime edits to the loaded block, item and entity registries and their tags, layered over the immutable snapshot supplied by the game. A mod may register ids only in its own manifest-id namespace; every id it registers, every tag membership change and `clear` belong to that mod and are removed when it stops or traps. Reads through `registries-read` see the combined edits of all running mods in manifest-id order. At most 64 calls per mod per tick, including invalid calls; at most 256 registered ids and 1024 tag membership edits per mod. `registry-kind` has the same variants as `registries-read.registry-kind`. No capability `registries-read` is needed. Edits change registry queries and mod-visible tags; they do not add block, item or entity definitions, models, drops or gameplay behaviour. No leading # on tag ids. Unknown ids and malformed ids are errors.

### enum `registry-kind`

| Case | |
| --- | --- |
| `block` |  |
| `item` |  |
| `entity` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `register-id` | `func(kind: registry-kind, id: string) -> result<_, string>` | Register `id` in `kind` in this mod's own namespace. The id must be a valid resource id not already present in the base registry or this mod's edits. Fails past 256 registered ids per mod. |
| `unregister-id` | `func(kind: registry-kind, id: string) -> result<_, string>` | Remove an id this mod registered from `kind`, and remove this mod's tag membership edits for it. Fails if this mod did not register it. |
| `set-tag-member` | `func(kind: registry-kind, tag: string, id: string, present: bool) -> result<bool, string>` | Add or remove a known registry id in `tag` for `kind`. `present=true` creates an unknown tag; `present=false` requires a known tag. Returns true when the effective membership changed. Fails past 1024 tag membership edits per mod. |
| `clear` | `func() -> result<bool, string>` | Remove all of this mod's ids and tag membership edits. Returns true when this mod had any edits to remove. |

## `loot-tables`

Access: capability `loot-tables`.

API 50, experimental. Requires capability and experimental opt-in `loot-tables`. A mod changes every roll of a loot table, by id: chests, mob deaths, block drops, fishing, gameplay tables and `/loot`, but not a table another table nests, nor an inline table. The game applies the edit itself on each roll; the mod is not called. Edits last while the mod runs and go when it stops. At most 64 calls per mod per tick, including invalid calls.

### record `loot-addition`

| Field | Type | |
| --- | --- | --- |
| `item` | `string` | A registered item id. |
| `count` | `u32` | 1 to the item's maximum stack size. |
| `chance` | `f32` | 0 to 1: the share of rolls it joins, drawn from the roll's random. |

### record `loot-edit`

| Field | Type | |
| --- | --- | --- |
| `remove` | `list<string>` | Item ids whose stacks leave each roll, at most 16. |
| `add` | `list<loot-addition>` | Stacks that join each roll after the removals, at most 8. |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-table-edit` | `func(table: string, edit: option<loot-edit>) -> result<_, string>` | Set this mod's edit of a loaded loot table (`minecraft:chests/simple_dungeon`), replacing its earlier one; none removes it. At most 64 tables per mod. Errors: an unknown table or item, a count or chance out of range. |
| `set-table-order` | `func(table: string, order: s32) -> result<_, string>` | API 64: where this mod's edit of a table lands among the mods that edit it: lower applies first, equal orders by mod id. Default 0. Set it when the mod has an edit on the table; the order stays when the edit is removed. Applies from the next roll; shares set-table-edit's 64 calls per mod per tick. Errors: orders outside -1000000..=1000000, or a table the mod has no edit on. |

## `entity-attributes`

Access: capability `entity-attributes`.

API 50, experimental. Requires capability and experimental opt-in `entity-attributes`. Attributes of loaded mobs (not players): max_health, movement_speed, follow_range, attack_damage, knockback_resistance, spawn_reinforcements, jump_strength, burning_time, scale, flying_speed, attack_knockback, armor_toughness or step_height. A mod's modifiers have ids `<mod id>:<id>`, so mods never touch each other's or vanilla's. They are applied before the mob's dimension's next tick, removed from loaded mobs when the mod stops, and not kept when the mob is saved and loaded again. At most 64 calls per mod per tick, including invalid calls, and 16 modifiers per mod per mob.

### enum `operation`

| Case | |
| --- | --- |
| `add-value` |  |
| `add-multiplied-base` |  |
| `add-multiplied-total` |  |

### record `attribute-modifier`

| Field | Type | |
| --- | --- | --- |
| `attribute` | `string` |  |
| `id` | `string` | This mod's id for it, without the `<mod id>:` prefix: 1 to 64 of a-z 0-9 _ - . / |
| `amount` | `f64` | Finite, -1024 to 1024. |
| `operation` | `operation` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `value` | `func(mob: u32, attribute: string) -> result<f64, string>` | The mob's current value (base, modifiers and effects), as at the start of the tick. |
| `modifiers` | `func(mob: u32) -> result<list<attribute-modifier>, string>` | This mod's modifiers on the mob, as at the start of the tick. |
| `add-modifier` | `func(mob: u32, modifier: attribute-modifier) -> result<_, string>` | Add the modifier, replacing this mod's one with the same attribute and id. |
| `remove-modifier` | `func(mob: u32, attribute: string, id: string) -> result<_, string>` | Remove this mod's modifier; removing one it does not have is not an error. |

## `block-entities`

Access: capability `block-entities`.

API 49, experimental. Requires capability and experimental opt-in `block-entities` (it needs no capability `world`). A mod attaches a block entity to a loaded block of a content mod (not `minecraft:`), creating one when the block has none. One mod owns each attachment; other mods' calls on it are errors. It holds up to 8 i32 slots (say a machine's progress and fuel) and a data blob of at most 4096 bytes, saved with the block in a versioned compound; a newer version is kept as saved and every call on it errors. Items stay in the block's container: use `world.machine-stacks` and `world.set-machine-stacks`. Writes are queued and applied after the hook returns, before that dimension's next tick; `get` reads the state as of the hook's start, so a write shows from the next tick on. Breaking the block drops its container's items as before and removes the attachment. At most 64 calls per mod per tick, including invalid calls.

### record `block-entity-pos`

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |

### record `block-entity-state`

| Field | Type | |
| --- | --- | --- |
| `slots` | `list<s32>` | 0..8 values. |
| `data` | `list<u8>` | 0..4096 bytes. |
| `ticking` | `bool` |  |

### record `block-entity-model`

API 51: a model the game draws at the block, as data.

| Field | Type | |
| --- | --- | --- |
| `model` | `string` | `<namespace>:<path>` for a loaded content mod's `assets/<namespace>/geo/<path>.geo.json`: Bedrock geometry, as an entity's own model reads it (bones, pivots, rotations, cubes), at most 128 bones and 1024 cubes, else nothing is drawn. |
| `texture` | `string` | `<namespace>:<path>` for `assets/<namespace>/textures/<path>.png` (`ruby:entity/forge`, `ruby:block/forge`) in the game's atlas. |

### enum `animation-loop`

API 54: how a block entity's animation repeats.

| Case | |
| --- | --- |
| `once` | Plays once, then the model stands in its rest pose. |
| `repeat` | Starts again at its end. |
| `hold` | Stays on its last frame. |

### record `block-entity-animation`

API 54: a keyframe animation of the block entity's model, as data.

| Field | Type | |
| --- | --- | --- |
| `name` | `string` | The animation's name (`animation.forge.spin`) in the bound model's `assets/<namespace>/animations/<path>.animation.json`: Bedrock keyframes as Blockbench exports for GeckoLib (bones' rotation, position and scale; linear or catmullrom; numbers, [x, y, z] and constant arithmetic, other Molang counts as 0, logged). 1..=256 characters. |
| `speed` | `f32` | How fast it plays: 1 real time, 0..=16 (0 holds its first frame). |
| `loop-mode` | `option<animation-loop>` | None: as the file's `loop` says (true repeats, `hold_on_last_frame` holds, false or none plays once). |

| Function | Signature | What it does |
| --- | --- | --- |
| `attach` | `func(dimension: string, pos: block-entity-pos, ticking: bool) -> result<_, string>` | Attach (or, when already attached by this mod, change only `ticking`). |
| `detach` | `func(dimension: string, pos: block-entity-pos) -> result<_, string>` | Remove this mod's attachment; a block entity made only for it goes too. The container's items are never touched. |
| `get` | `func(dimension: string, pos: block-entity-pos) -> result<option<block-entity-state>, string>` | This mod's attachment, or none when the block has none. |
| `set-slots` | `func(dimension: string, pos: block-entity-pos, slots: list<s32>) -> result<_, string>` | Replace all slots, at most 8. |
| `set-data` | `func(dimension: string, pos: block-entity-pos, data: list<u8>) -> result<_, string>` | Replace the data blob, at most 4096 bytes. |
| `bind-menu` | `func(dimension: string, pos: block-entity-pos, data-slots: u32) -> result<_, string>` | Show the first `data-slots` slots (0..8; 0 unbinds) as the block's container menu data, as a furnace's flame and arrow: a player who opens the block sees them, and changes are sent while the menu is open. Values outside -32768..32767 are clamped. The block's container menu must have that many data slots (a furnace menu has 4: lit time left, lit total, progress, progress total), else the write fails. Saved with the attachment; replaces the block's own menu data while bound. |
| `set-model` | `func(dimension: string, pos: block-entity-pos, model: option<block-entity-model>) -> result<_, string>` | API 51: draw `model` at the block (none stops), unturned, its Bedrock origin at the middle of the block's floor, lit by the block's light, within 64 blocks. Saved with the attachment. A model that is not in a loaded content mod is refused when the write is applied (logged). At most 64 distinct models per mod. Drawn by the game that runs the server mod (single player, a LAN host); not sent to other players yet. |
| `set-animation` | `func(dimension: string, pos: block-entity-pos, animation: option<block-entity-animation>) -> result<_, string>` | API 54: play `animation` on the block's bound model (`set-model`) from the game time the write is applied (none stops; setting it again starts it over). Drawn by the game each frame from its own clock, with no call to the mod. Saved with the attachment; binding another model or none stops it. Refused when the write is applied (logged) if the attachment has no model then. A file that does not load (over 1 MiB, more than 64 animations, 128 bones per animation or 256 keyframes per channel, or malformed) draws the model unanimated (logged once), as a name not in it does. At most 64 distinct names per mod. Drawn where `set-model` is: not sent to other players yet. |

## `fake-player`

Access: capability `fake-player`.

API 49, experimental. Requires capabilities and experimental opt-ins `fake-player` and `block-entities`. A machine (a block entity this mod attached, with a container) acts on a loaded block within 4 blocks on each axis, as a survival player with no connection would. Both run at once on the server's thread and are errors, never traps, when refused: inside a player's own hook (use them from `block-entity-ticked`), unloaded or unbreakable blocks, a slot out of range. Each call also counts as a `block-entities` call.

### type `block-entity-pos`

`type block-entity-pos = block-entity-pos`

### enum `block-face`

| Case | |
| --- | --- |
| `down` |  |
| `up` |  |
| `north` |  |
| `south` |  |
| `west` |  |
| `east` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `use-item-as` | `func(dimension: string, machine: block-entity-pos, slot: u32, pos: block-entity-pos, face: block-face) -> result<bool, string>` | Use the stack in slot `slot` of `machine` on the block at `pos`, clicked on its side `face` (a lever flips, a block is placed against that side, bone meal spreads). The stack leaves the slot for the use; what the hand holds afterwards goes back into it, and anything else the fake player ends up with goes into the machine through its side facing `pos` where its container takes it, else drops at the machine. No item is made or lost. True when the use did something. At most 16 calls per mod per tick. |
| `break-with` | `func(dimension: string, machine: block-entity-pos, tool-slot: option<u32>, pos: block-entity-pos) -> result<_, string>` | Break the block at `pos` as `world.destroy-block` does, with the stack in `tool-slot` of `machine` (or an empty hand) picking the loot: its enchantments count, and it is neither used up nor damaged. The drops go into the machine where its container takes them, the rest drop at `pos`. Shares `world.destroy-block`'s 64 requests per mod per tick. |

## `wearables`

Access: capability `wearables`.

API 80, experimental. Requires capability and experimental opt-in `wearables` (server mods). Host-owned extra equipment slots per player. This mod registers its own slot kinds (`<mod-id>:<name>`), each with 1..8 slots and item tags that fit; slots hold one real item stack with its full component patch. `equip` moves a matching item out of the online player's authoritative inventory into an empty slot; `unequip` moves it back, with the game's normal inventory merge or overflow drops. Changes are saved per mod beside its data and survive reloads and server restarts. At most 16 kinds per mod; 64 calls per mod per tick. Errors change nothing. A trap or overrun stops that mod and discards its queued outputs.

### record `slot-kind`

A kind of extra slot, local to the mod.

| Field | Type | |
| --- | --- | --- |
| `name` | `string` | `[a-z0-9_.-]{1,32}`. |
| `slots` | `u32` | Slots for each player, 1..=8. |
| `tags` | `list<string>` | Item tags (without `#`) whose items fit; empty accepts any item. At most 8 tags, each a loaded item tag. |
| `order` | `s32` | Player-facing order, lower first. |

### record `stack`

One real stack with its full component patch.

| Field | Type | |
| --- | --- | --- |
| `item` | `string` | Namespaced item id. |
| `count` | `u32` | 1..=99. |
| `components` | `option<list<u8>>` | Lossless network NBT of the item's component patch, at most 64 KiB. |

### record `slot`

One extra slot's content.

| Field | Type | |
| --- | --- | --- |
| `kind` | `u32` | Kind id returned by `register-slot`. |
| `index` | `u32` | Slot index within the kind, 0..slots-1. |
| `stack` | `option<stack>` | Empty for none; count 0 for an empty stack. |

### record `synced-modifier`

| Field | Type | |
| --- | --- | --- |
| `attribute` | `string` |  |
| `amount` | `f64` |  |
| `operation` | `string` |  |

### record `synced-slot`

API 87: one extra slot's synced content and the attribute modifiers the host applies for a worn stack (slot group names from the game's item component rules). Modifiers are cleared when the slot empties, the mod stops, traps, or is removed.

| Field | Type | |
| --- | --- | --- |
| `kind` | `u32` |  |
| `index` | `u32` |  |
| `stack` | `option<stack>` |  |
| `modifiers` | `list<synced-modifier>` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `register-slot` | `func(kind: slot-kind) -> result<u32, string>` | Register (or update) one of this mod's slot kinds; returns its stable id, 1 and up. Updating a kind that holds any item errors; registering it unchanged, as a mod that starts again does, does not. |
| `unregister-slot` | `func(name: string) -> result<_, string>` | Remove this mod's slot kind; errors while any player has an item in it. |
| `slots` | `func(player: string) -> result<list<slot>, string>` | Every slot of this mod's registered kinds for `player`, kinds by order then name, slots in index order. |
| `equip` | `func(player: string, kind: string, index: u32, item: string, count: u32) -> result<stack, string>` | Move up to `count` (1..=99) of `item` from the online player's inventory into one empty slot, if the kind's tags accept it. Returns the stored stack. |
| `unequip` | `func(player: string, kind: string, index: u32, count: u32) -> result<stack, string>` | Move up to `count` (1 and up) from the slot back to the online player's inventory, or drop overflow as the game does. Returns the stack moved. |
| `synced-slots` | `func(player: string) -> result<list<synced-slot>, string>` | API 87: the player's extra slots as the host shows and syncs them to that player's extra-slot UI (in this game's window, or over the LAN and dedicated client sync protocol), with the kind's display name (`<mod id>:<name>`) and each stack's decoded extra-slot attribute modifiers (what the stack's vanilla attributes add while worn). Refreshes after equip/unequip; modifiers are empty when the slot is empty or the mod stopped. |

## `server-bags`

Access: capability `server-bags`.

API level 125, experimental. Requires capability and experimental opt-in `server-bags` (server mods). A bag is a content item with the component `horizon:bag` (`{"slots": 1..180, "upgrades": 0..7}`); what it holds is saved on its own stack, whole, wherever the bag goes. Upgrades are items with `horizon:bag_upgrade` (`{"stack": 1..16}`, the stack multiplier; the first three stack upgrades count). Players move items in the bag's menu under the game's own rules; a mod opens it and queues the moves below. Queued work runs after the hooks and is checked again then: work that no longer fits changes nothing, and items only ever move or are used up as asked. Bags never go into bags, and one holds at most 64 KiB of saved data. 64 calls per mod, player and tick (`carried` and `stacks` 256); more are errors.

### variant `place`

Where a bag is. `block` is slot 0 of a content block's container within 8 blocks of the player, in their dimension.

| Case | Payload | |
| --- | --- | --- |
| `main-hand` |  |  |
| `off-hand` |  |  |
| `inventory` | `u32` | 0..35, hotbar first. |
| `worn` |  | The chest armour slot. |
| `block` | `tuple<s32, s32, s32>` |  |

### record `upgrade`

| Field | Type | |
| --- | --- | --- |
| `slot` | `u32` |  |
| `item` | `string` |  |
| `data` | `option<string>` | This mod's own value on the upgrade (`world.player-stack-data`). |

### record `bag`

| Field | Type | |
| --- | --- | --- |
| `place` | `place` |  |
| `held` | `bool` | Whether it is in the player's main hand. |
| `item` | `string` |  |
| `slots` | `u32` |  |
| `multiplier` | `u32` | What the stack upgrades multiply stack sizes by. |
| `upgrades` | `list<upgrade>` |  |

### record `bag-stack`

| Field | Type | |
| --- | --- | --- |
| `slot` | `u32` |  |
| `item` | `string` |  |
| `count` | `u32` |  |
| `plain` | `bool` | Whether the stack has no components of its own. |

### record `filter`

Accepts the listed item ids, or all but those when `deny`.

| Field | Type | |
| --- | --- | --- |
| `items` | `list<string>` |  |
| `deny` | `bool` |  |

### record `amount`

| Field | Type | |
| --- | --- | --- |
| `item` | `string` |  |
| `count` | `u32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `carried` | `func(player: string) -> result<list<bag>, string>` | The bags the player carries and wears, as at the start of the tick, `inventory` places first, then `off-hand` and `worn`. |
| `stacks` | `func(player: string, place: place) -> result<list<bag-stack>, string>` | The storage of a bag `carried` lists, filled slots only. |
| `open` | `func(player: string, place: place, title: string) -> result<_, string>` | Open the bag's menu for the player: pages of 45 slots, a row with the upgrade slots and page buttons, and the player's inventory. |
| `collect` | `func(player: string, place: place, radius: f32, accept: filter, destroy: list<string>) -> result<_, string>` | Move dropped items the player may pick up, within `radius` (0..16) blocks, into the bag. `destroy` items the bag has no room for are destroyed; other leftovers stay on the ground. |
| `exchange` | `func(player: string, place: place, take: list<amount>, give: list<amount>) -> result<_, string>` | Use up `take` and add `give`, stacks without components only, at most 16 each. All of it happens or none. |
| `take` | `func(player: string, place: place, slot: u32, accept: filter, max: u32) -> result<_, string>` | Move up to `max` accepted items from the bag into inventory slot 0..35, empty or holding the same. |
| `store` | `func(player: string, place: place, slot: u32, max: u32) -> result<_, string>` | Move up to `max` items of inventory slot 0..35 into the bag. |
| `move-block` | `func(player: string, place: place, pos: tuple<s32, s32, s32>, into-bag: bool, accept: filter) -> result<_, string>` | Move all accepted items between the bag and the chest or content container at a block within 8 blocks: into the bag, or out of it. |
| `eat` | `func(player: string, place: place, slot: u32) -> result<_, string>` | The player eats one food from the bag's storage slot, with everything eating it does. Nothing happens when they could not eat it now. |

## `client-events`

Access: exported by the mod: the game calls it.

API 59: optional client observations, capability `game-read`. Namespace `horizon:mods/client-events@0.1.0`. Listeners run in mod load order with an independent event budget. A trap disables only that mod; missing or wrongly typed exports are silent. No cancellation or engine handles.

| Function | Signature | What it does |
| --- | --- | --- |
| `start-tick` | `func(tick: u64)` | Before a client tick, including title-screen ticks. Before events.tick. |
| `end-tick` | `func(tick: u64)` | After a successful client tick and events.tick; not after a failed tick. |
| `shutdown` | `func()` | Once on orderly shutdown, after world-unload and disconnect if connected. |
| `connect` | `func(world-id: string)` | Once when the first player world becomes ready. ID equals game.world-id: sp:<save folder>, mp:<address>, or mp:lan. Not repeated on dimension travel. |
| `disconnect` | `func(world-id: string)` | After world-unload, before discarding the connection. Carries the old ID. |
| `world-unload` | `func(world-id: string)` | Once when dropping each loaded client world, including dimension travel, reconfiguration and disconnect. Carries the connection's game.world-id. |

## `reload-events`

Access: exported by the mod: the game calls it.

API 59: optional completed-reload observation for clients. Namespace `horizon:mods/reload-events@0.1.0`; capability `game-read`. Independent event budgets, mod load order; a trap disables only that mod. Missing or wrongly typed exports are silent. Initial load is not a reload.

| Function | Signature | What it does |
| --- | --- | --- |
| `reloaded` | `func(version: u64)` | After successful client resource-pack application. Version starts at 1, increases per runtime, survives guest hot reload, and resets with the runtime. Client and server versions are independent. Failed reloads do not notify. No notification after u64 exhaustion. |

## `server-reload-events`

Access: exported by the mod: the game calls it.

API 59: server counterpart of reload-events, capability `world`. Namespace `horizon:mods/server-reload-events@0.1.0`; identical version, ordering, failure and optional-export rules. Fires after datapack reload completes.

| Function | Signature | What it does |
| --- | --- | --- |
| `reloaded` | `func(version: u64)` | After a successful datapack reload; version is monotonic within this runtime. |

## `server-lifecycle`

Access: capability `world`.

API 69: opt in to the save pass observation below, capability `world`. A new interface, so a package built against `horizon-server-mod` keeps instantiating without it.

| Function | Signature | What it does |
| --- | --- | --- |
| `set-save-begin` | `func(enabled: bool)` | API 69: receive `server-lifecycle-events.save-begin` at the start of every level save. Off by default; may be set during init or a command. |

## `server-lifecycle-events`

Access: exported by the mod: the game calls it.

API 69: optional server save observation, capability `world`. Missing or wrongly typed exports are silent. A trap stops only that mod after its output for the call is discarded; saving carries on.

| Function | Signature | What it does |
| --- | --- | --- |
| `save-begin` | `func()` | API 69: a level save pass started, before the level's data is written. At most once per level save; `server-events.before-save` follows. |

## `client-fx`

Access: capability `client-fx`.

API 76, experimental. Requires client capability `client-fx` (see the manifest's `experimental` list). A client mod's own particle kinds and mixer sounds, named by the mod's own pack assets: `assets/<namespace>/particles/<path>.json` (the sprite set the game's particle engine already loads) and the event ids in the mod's `sounds.json` (the sound registry already loads them with their `.ogg` files). Nothing here is engine code or a file handle: the game draws and mixes with its own code. Names are local to the mod, `[a-z0-9_.-]{1,32}`. A sprite set or sound must belong to one of the mod's owned namespaces (its id or the manifest's `namespaces`) and be loaded in the tick's snapshot, so a mod cannot name vanilla's or another mod's resource. Registration is per mod and goes when the mod stops. Errors change nothing. Limits per mod: 16 particle kinds (including renderers), 16 sounds, 64 spawn/play/ambient/registration/mixer calls a tick, 4096 particles a tick, 256 particles a call. API level 84 adds host-owned particle renderers (`register-particle-renderer`: bounded motion, animation, curves and light the game's own engine applies, with no guest code per particle) and a per-mod audio mixer (`set-mixer`: gain multipliers over the player's volume options for every sound category). A trap or an overrun stops that mod and discards its queued particle, sound and mixer work.

### record `particle-kind`

The sprite sheet a particle kind draws, as the particle engine keys it.

| Field | Type | |
| --- | --- | --- |
| `sprite-set` | `string` | `namespace:path`, e.g. `mymod:spark`. |

### record `particle-burst`

One burst of particles: what vanilla's `addParticle` takes.

| Field | Type | |
| --- | --- | --- |
| `at` | `tuple<f64, f64, f64>` | The world position, each component finite and within +/-30000000. |
| `delta` | `tuple<f64, f64, f64>` | Per-axis spread (vanilla's Gaussian delta), each 0..64. |
| `count` | `u32` | 0 sends one particle along `delta`; otherwise 1..256. |
| `speed` | `f32` | Velocity scale, 0..16. |

### record `sound`

A registered sound: an event of the mod's `sounds.json`.

| Field | Type | |
| --- | --- | --- |
| `event` | `string` | `namespace:path`, e.g. `mymod:spark`. |
| `volume` | `f32` | 0..1. |
| `pitch` | `f32` | 0.5..2. |

### enum `particle-animation`

How a particle renderer walks its sprite set over the particle's life.

| Case | |
| --- | --- |
| `age` | Ages through the set from first to last over the lifetime. |
| `loop` | Cycles the set every `frame-ticks` ticks. |
| `random` | Picks one sprite at spawn and keeps it. |
| `first` | Draws the first sprite of the set. |

### record `particle-renderer`

API 84: a particle kind rendered and updated entirely by the game's own engine, with no guest code per particle. Absent fields keep the engine's defaults (a plain white billboard lasting 20..40 ticks). All values are bounded and finite; errors change nothing.

| Field | Type | |
| --- | --- | --- |
| `sprite-set` | `string` | `namespace:path` of a loaded sprite set of the mod's own content. |
| `animation` | `particle-animation` | How the sprite set walks over the particle's life. |
| `frame-ticks` | `option<u16>` | For `loop`: ticks per sprite frame, 1..=200 (default 2); absent otherwise. |
| `lifetime` | `option<u32>` | Ticks before the particle fades away, 1..=12000. |
| `gravity` | `option<f32>` | Gravity in blocks per tick squared, -100..=100. |
| `friction` | `option<f32>` | Per-tick velocity multiplier, 0..=1. |
| `velocity` | `option<tuple<f32, f32, f32>>` | Added spawn velocity per axis, each -16..=16. |
| `velocity-jitter` | `option<tuple<f32, f32, f32>>` | Random extra spawn velocity per axis, each 0..=16. |
| `size` | `option<tuple<f32, f32>>` | Start and end size, each 0..=16. |
| `alpha` | `option<tuple<f32, f32>>` | Start and end alpha, each 0..=1. |
| `full-bright` | `bool` | Draw at full brightness (emissive). |

### enum `sound-source`

A sound category, in the order of the game's volume options (`master`, `music`, `record`, `weather`, `block`, `hostile`, `neutral`, `player`, `ambient`, `voice`, `ui`).

| Case | |
| --- | --- |
| `master` |  |
| `music` |  |
| `record` |  |
| `weather` |  |
| `block` |  |
| `hostile` |  |
| `neutral` |  |
| `player` |  |
| `ambient` |  |
| `voice` |  |
| `ui` |  |

### record `mixer-gain`

One category's mixer gain multiplier.

| Field | Type | |
| --- | --- | --- |
| `source` | `sound-source` | The category this gain applies to. |
| `gain` | `f32` | Gain multiplier over the player's option, 0..=2. |

| Function | Signature | What it does |
| --- | --- | --- |
| `register-particle` | `func(name: string, kind: particle-kind) -> result<u32, string>` | Register a particle kind (at most 16 kinds and renderers together); returns its id, 1 and up. |
| `register-particle-renderer` | `func(name: string, renderer: particle-renderer) -> result<u32, string>` | API 84: register a particle kind with a host-owned renderer (shares the 16-kind cap); returns its id, 1 and up. The game's engine updates and draws it. |
| `spawn-particle` | `func(name: string, burst: particle-burst) -> result<_, string>` | Spawn a registered kind's particles. Errors outside a world or for an unknown name. |
| `register-sound` | `func(name: string, sound: sound) -> result<u32, string>` | Register a sound (at most 16); returns its id, 1 and up. |
| `play-sound` | `func(name: string, at: option<tuple<f64, f64, f64>>) -> result<_, string>` | Play a registered sound: at a world position, or to the player only when none. |
| `set-ambient` | `func(name: option<string>, volume: f32) -> result<_, string>` | The mod's ambient layer: one looping sound at `volume` 0..1, or none when the name is none or empty, which stops it. Replaces the layer it had. |
| `set-mixer` | `func(gains: list<mixer-gain>) -> result<_, string>` | API 84: set this mod's mixer: gain multipliers 0..=2 over the player's volume options for the named categories, unlisted categories 1. An empty list clears the mod's mixer. At most 11 entries, no category twice; errors change nothing. When several mods set one, the first in load order wins. Applies until cleared or the mod stops. |

## `server-player-misc`

Access: exported by the mod: the game calls it.

API level 97, server-player-misc capability. Optional server callbacks for player permissions, phantom spawns, item attributes, destroyed items, flight, experience, client information, respawn positions, brewing, looted enchantments, enchantment levels and custom click actions. Mods declare `server-player-misc` in both `capabilities` and `experimental`, implement `server_player_misc::Guest` and export it alongside `export_server_mod!`. Modifiers compose in load order. The first veto wins. A trap discards that listener's outputs and stops it. Strings are snapshots. No engine handle crosses.

| Function | Signature | What it does |
| --- | --- | --- |
| `permissions-changed` | `func(player: string, before: u8, after: u8) -> bool` | Before a player's permissions change. `before` is the permission level (0 none, 1 moderator, 2 game masters, 3 admin, 4 owners) and `after` is the new one. True refuses the change. |
| `phantom-spawn` | `func(player: string, pos: tuple<s32, s32, s32>, difficulty: u8) -> bool` | Before the phantom spawner tries to spawn phantoms near a player at `pos`. True refuses that tick's spawn attempt. |
| `item-attribute-modifier` | `func(player: string, attribute: string, amount: f64) -> f64` | Before an item attribute modifier applies to a player's attribute. Return a new amount to replace it; the same value keeps it. |
| `destroy-item` | `func(player: string, item: string, slot: string) -> bool` | Before a player's item breaks. `slot` is mainhand, offhand, head, chest, legs, feet, body or saddle. True keeps the item. |
| `flyable-fall` | `func(player: string, distance: f64) -> f64` | Before a fall is reduced by a flyable item (elytra, slow falling). Return the input for normal reduction or a new finite, nonnegative distance. |
| `xp-change` | `func(player: string, amount: s32, reason: string) -> s32` | Before experience points are added. `amount` may be negative. Return a new amount; 0 gives nothing. `reason` is orb, command, advancement or other. |
| `client-information-updated` | `func(player: string, locale: string, view-distance: s32, main-hand: string) -> bool` | After a player's client information changes (locale, view distance, chat visibility, main hand). Observe only. The result is ignored. |
| `negotiation` | `func(player: string, schema-version: u32)` | After the server negotiated packet schema versions with a player. Observe the version the player chose, or 0 when none. |
| `custom-click-action` | `func(player: string, action: string, item: string) -> bool` | Before a player's custom click action on an item. `action` names the click (use, attack, pick, place). True refuses the action. |
| `respawn-position` | `func(player: string, dimension: string, pos: tuple<s32, s32, s32>, cause: string) -> bool` | Before a player's respawn position changes to `pos` in `dimension`. True keeps the old position. `cause` names the source. |
| `brewed-potion` | `func(player: string, pos: tuple<s32, s32, s32>, item: string)` | Once per converted bottle. The player name is always empty. |
| `enchanted-loot` | `func(player: string, item: string, count: u32, enchanted: string) -> bool` | After a loot table enchanted `item` at `count`. `enchanted` is "true". Return true to keep the loot; false drops the enchanted stack. |
| `enchantment-level` | `func(player: string, item: string, enchantment: string, level: u32) -> u32` | Before an enchantment level is applied to an item. Return the level to apply (0 skips the enchantment, values above 255 are ignored). |

## `server-loader-parity`

Access: exported by the mod: the game calls it.

API level 110, experimental. Optional server callbacks for mods declaring `server-loader-parity` in both `capabilities` and `experimental`. NeoForge CustomClickActionEvent and PlayerRespawnPositionEvent. A mod hears 32 clicks and 4 respawns of a player per tick and keeps running past that: further clicks are refused, further respawns keep the game's position.

| Function | Signature | What it does |
| --- | --- | --- |
| `custom-click-action` | `func(player: string, id: string, payload: option<string>) -> bool` | Before the server handles a custom click action a client sent (a dialog's answer, a chat or book click). `payload` is the NBT as SNBT, none when the packet carries none. True cancels the default handling. |
| `respawn-position` | `func(player: string, dimension: string, pos: tuple<f64, f64, f64>, from-end-fight: bool) -> tuple<f64, f64, f64>` | A player is respawning (after death, or leaving the End after the credits) and will arrive at `pos` in `dimension`. Return where they arrive, in that dimension; `pos` keeps it. A position that is not finite or is outside the world is ignored. |

## `server-loader-parity-extra`

Access: exported by the mod: the game calls it.

API level 116, experimental. Optional server callbacks for mods declaring `server-loader-parity-extra` in both `capabilities` and `experimental`. NeoForge PlayerRespawnPositionEvent, PlayerEvent.BreakSpeed and PlayerEvent.HarvestCheck. Past a player's per-tick budget (4 respawns, 64 of each mining question) the mod keeps running: a respawn keeps the game's destination, the dig makes no progress and the harvest is refused.

### record `respawn-target`

| Field | Type | |
| --- | --- | --- |
| `dimension` | `string` |  |
| `pos` | `tuple<f64, f64, f64>` |  |
| `yaw` | `f32` |  |
| `pitch` | `f32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `respawn-transition` | `func(player: string, intended: respawn-target, from-end-fight: bool) -> option<respawn-target>` | A player is about to respawn (after death, or leaving the End after the credits), before their data is copied to the new player. `intended` is the configured respawn point: the stand-up spot beside a bed or anchor, or the free column at the world spawn, is found later. None keeps the game's flow. A target is used as given; one with an unknown dimension or a number that is not finite or is outside the world is ignored. |
| `break-speed` | `func(player: string, item: string, block: string, pos: tuple<s32, s32, s32>, speed: f32) -> f32` | How fast a player digs `block` (a block state) at `pos` with `item` (empty for a bare hand): `speed` after tool, effects, water and air. Return the speed to use; 0 or less, or a value that is not finite, stops the dig. Asked on the server only, every tick of a dig. |
| `harvest-check` | `func(player: string, item: string, block: string, pos: tuple<s32, s32, s32>, can-harvest: bool) -> bool` | Whether `item` harvests `block`: decides drops and the dig's pace. Return `can-harvest` to keep it. |

## `server-block-actions`

Access: exported by the mod: the game calls it.

API level 121, experimental. Optional server callbacks for mods declaring `server-block-actions` in both `capabilities` and `experimental`. NeoForge BlockEvent.FarmlandTrampleEvent and BlockEvent.BlockToolModificationEvent. Each mod hears 16 tramples and 64 tool uses per player and tick, and 256 tramples by mobs; past that the block is left as it is and the mod keeps running. A trap lets the game continue.

### record `trample`

| Field | Type | |
| --- | --- | --- |
| `entity-id` | `s32` |  |
| `entity-type` | `string` |  |
| `player` | `option<string>` | The player's name when a player landed. |
| `dimension` | `string` |  |
| `pos` | `tuple<s32, s32, s32>` |  |
| `block` | `string` | The farmland block's id. |
| `fall-distance` | `f64` |  |

### enum `tool-action`

What the tool does (NeoForge `ItemAbilities`).

| Case | |
| --- | --- |
| `axe-strip` |  |
| `axe-scrape` |  |
| `axe-wax-off` |  |
| `shovel-flatten` |  |
| `hoe-till` |  |
| `other` | A data pack's own block transformer. |

### record `tool-use`

| Field | Type | |
| --- | --- | --- |
| `player` | `string` |  |
| `dimension` | `string` |  |
| `pos` | `tuple<s32, s32, s32>` |  |
| `item` | `string` | The held item's id. |
| `action` | `tool-action` |  |
| `block` | `string` | The clicked block state, `minecraft:oak_log[axis=y]`. |
| `becomes` | `string` | The state it is about to become. |

### variant `tool-decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  | The tool does nothing to the block. |
| `replace` | `string` | The block state it becomes instead; an unknown state is ignored. Sound, particles, drops and tool damage stay the game's. |

| Function | Signature | What it does |
| --- | --- | --- |
| `farmland-trample` | `func(event: trample) -> bool` | Farmland is about to turn to dirt under a landing player or mob, after the game's own chance, size and `mob_griefing` checks. Return false to keep it; the first refusal wins. |
| `tool-modification` | `func(event: tool-use) -> tool-decision` | A player's axe, shovel or hoe is about to change a block. Mods hear it in load order, each with the state accepted so far; the first cancel wins. |

## `client-extras`

Access: capability `client-extras`.

API 103, experimental. Requires client capability `client-extras` (`capabilities` and `experimental`). A trap or reload removes everything the mod registered here.

### variant `backdrop`

What the loading screen into a dimension draws behind its progress.

| Case | Payload | |
| --- | --- | --- |
| `color` | `u32` | A solid `0xAARRGGBB` fill. |
| `nether-portal` |  |  |
| `end-portal` |  |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-debug-entry` | `func(id: string, lines: list<string>, reduced: bool) -> result<_, string>` | Set or replace the F3 lines of entry `id` (`namespace:path`, the mod's own namespace); no lines removes it. At most 8 entries of 8 lines of 160 characters. `reduced` keeps it shown under reduced debug info. |
| `set-transition-backdrop` | `func(dimension: string, backdrop: option<backdrop>) -> result<_, string>` | Set the backdrop of the loading screen into `dimension`; none removes this mod's. At most 16 dimensions. The first mod in load order wins. |

## `server-player-extra`

Access: capability `server-player-extra`.

API 104, experimental. Requires server capability `server-player-extra` (`capabilities` and `experimental`). A trap or stop removes the mod's subscription through the normal mod stop path.

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(enabled: bool)` | Turns the player events on or off; they start off. |

## `server-player-extra-hooks`

Access: exported by the mod: the game calls it.

API 104 callbacks of server-player-extra.

### variant `player-event`

| Case | Payload | |
| --- | --- | --- |
| `item-smelted` | `tuple<string, string, string, u32>` | Player uuid and name, the item id and the count taken from a furnace output. |
| `item-smithed` | `tuple<string, string, string, u32>` | Player uuid and name, the item id and the count taken from a smithing table result. |
| `start-tracking` | `tuple<string, string, u32, string, string>` | Player uuid and name, entity id, entity uuid and entity type when a player starts tracking it. |
| `stop-tracking` | `tuple<string, string, u32, string, string>` | Player uuid and name, entity id, entity uuid and entity type when a player stops tracking it. |
| `game-mode-change` | `tuple<string, string, s32, s32>` | Player uuid and name, old and new game mode ids. Cancel keeps the old mode. |
| `player-clone` | `tuple<string, string, bool>` | Player uuid and name, and whether the clone came from a death respawn. |
| `experience-orb-pickup` | `tuple<string, string, s32, u32, u32>` | Player uuid and name, orb entity id, value and count before pickup. Cancel keeps the orb. |
| `xp-change` | `tuple<string, string, s32, string>` | Player uuid and name, the experience amount and its reason. Cancel gives none; replace changes the amount. |
| `level-change` | `tuple<string, string, s32, s32>` | Player uuid and name, old and new experience levels. |
| `save-to-file` | `tuple<string, string, string>` | Player uuid and name, and the player data directory written to. |
| `load-from-file` | `tuple<string, string, string>` | Player uuid and name, and the player data directory read from. |

### variant `player-decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  |  |
| `cancel` |  |  |
| `replace` | `s32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `on-event` | `func(event: player-event) -> player-decision` | Decides one event. A trap discards all outputs and vanilla continues. |

## `server-world-extra`

Access: capability `server-world-extra`.

API 106, experimental. Requires server capability `server-world-extra` (`capabilities` and `experimental` on a server mod). Subscribes to world and block events: explosion start, fluid block placement, portal spawn, level load and unload, potential spawns and potion brewing pre-completion.

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(enabled: bool)` | Enable or disable delivery for this mod; events start off. |

## `server-world-extra-hooks`

Access: exported by the mod: the game calls it.

API 106 callbacks of server-world-extra.

### record `spawn-entry`

A mob spawn entry: entity id and vanilla weight and count range.

| Field | Type | |
| --- | --- | --- |
| `entity` | `string` | Entity type resource id. |
| `weight` | `u32` | Relative selection weight, 1..=1000000. |
| `min` | `u32` | Smallest count of a group, at most max. |
| `max` | `u32` | Largest count of a group, 0..=1000. |
| `constant` | `bool` | True when the count is constant instead of sampled. |

### variant `extra-event`

Server world and block events. Payloads are bounded snapshots.

| Case | Payload | |
| --- | --- | --- |
| `explosion-start` | `tuple<tuple<f64, f64, f64>, f32>` | Explosion center and radius, before any effect. Cancel stops the whole explosion. |
| `fluid-place-block` | `tuple<tuple<s32, s32, s32>, tuple<s32, s32, s32>, string, string>` | Position, fluid position, new block id and old block id when a fluid turns into or places a block (lava and water giving stone, obsidian, cobblestone or basalt, or lava lighting fire, where the fluid position is the lava and the position is the fire). Cancel keeps the old state; replace-block places another valid block id. |
| `portal-spawn` | `tuple<string, tuple<s32, s32, s32>>` | Dimension and position of a nether portal frame about to be lit. Cancel prevents the portal blocks. |
| `level-load` | `string` | A level loaded, by dimension id. Observation only. |
| `level-unload` | `string` | A level unloaded, by dimension id. Observation only. |
| `potential-spawns` | `tuple<string, tuple<s32, s32, s32>, list<spawn-entry>>` | Spawn category, position and candidate entries. Cancel spawns nothing; replace-spawns replaces the list with at most 256 entries. |
| `potion-brew-pre` | `tuple<tuple<s32, s32, s32>, list<string>, string>` | Position, bottle item ids (empty string for an empty slot) and the ingredient id when a brewing stand is about to finish. Cancel abandons this brew: nothing is converted or consumed, and the stand starts a new brew (using fuel) on a later tick. Items cannot be edited. |

### variant `extra-decision`

Decision for one world event.

| Case | Payload | |
| --- | --- | --- |
| `allow` |  | Let vanilla continue. |
| `cancel` |  | Stop the action, or ignore an observation. |
| `replace-block` | `string` | FluidPlaceBlock only: place this valid block id instead. |
| `replace-spawns` | `list<spawn-entry>` | PotentialSpawns only: use this list instead (at most 256 entries). |

| Function | Signature | What it does |
| --- | --- | --- |
| `on-event` | `func(dimension: string, event: extra-event) -> extra-decision` | Decides one event. A trap discards all outputs and vanilla continues. Level load and unload are observations. Mods hear events in load order; a cancel wins at once, and a replacement is what later mods see. Each mod hears 256 events of each kind, per player and tick: past that vetoable events are refused (cancelled) and potential-spawns and level events are skipped. |

## `client-view-events`

Access: exported by the mod: the game calls it.

API level 107, experimental. Optional client view callbacks for mods declaring `client-view-events` in both `capabilities` and `experimental`. Implement `client_view_events::Guest` and use `client_view_events::export!(MyHooks)` alongside `export_mod!`. Values compose in load order; the first true from a cancellable callback ends it. A trap or an out-of-range answer keeps what the game had.

### record `fog-planes`

Fog distances in blocks, as the frame's fog uniforms take them.

| Field | Type | |
| --- | --- | --- |
| `environmental-start` | `f32` |  |
| `environmental-end` | `f32` |  |
| `render-distance-start` | `f32` |  |
| `render-distance-end` | `f32` |  |
| `sky-end` | `f32` |  |
| `cloud-end` | `f32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `camera-angles` | `func(partial: f32, yaw: f32, pitch: f32, roll: f32) -> tuple<f32, f32, f32>` | Once a frame, after the camera is placed: its yaw, pitch and roll in degrees. Only the picture and the sound listener turn, not the player. |
| `fog-color` | `func(partial: f32, medium: string, red: f32, green: f32, blue: f32) -> tuple<f32, f32, f32>` | Once a frame: the fog's red, green and blue, each 0 to 1. `medium` is `water`, `lava`, `powder-snow` or `atmospheric`. |
| `fog-distances` | `func(partial: f32, medium: string, planes: fog-planes) -> fog-planes` | Once a frame. Each end must stay past its start, the sky and cloud ends non-negative. |
| `block-outline` | `func(x: s32, y: s32, z: s32, block: string) -> bool` | Before the selection outline of the block under the crosshair draws. True hides it. |
| `item-in-frame` | `func(entity: u32, x: s32, y: s32, z: s32, item: string) -> bool` | Before a visible item frame draws the item or map it holds. True hides the contents, not the frame. The game asks about 256 frames a frame. |
| `tooltip-pre` | `func(item: string, x: f32, y: f32) -> bool` | Before a tooltip is laid out beside `x`, `y` in GUI pixels. `item` is empty for a text tooltip. True hides it. |
| `tooltip-color` | `func(item: string, background: u32, border-top: u32, border-bottom: u32) -> tuple<u32, u32, u32>` | The box's background, top border and bottom border as 0xAARRGGBB. |

## `client-screen-input`

Access: exported by the mod: the game calls it.

API level 108, experimental. Optional client screen, input and HUD layer callbacks for mods declaring `client-screen-input` in both `capabilities` and `experimental`. Implement `client_screen_input::Guest` and use `client_screen_input::export!(MyHooks)` alongside `export_mod!`. Callbacks hear vanilla screens and the title's own screens before the screen acts; a cancel stops that action. HUD layer callbacks run before each vanilla HUD layer draws. Mods hear callbacks in load order and the first cancel wins. A trap discards that call's answer and stops only that mod.

### record `screen-view`

The open screen and the pointer at the event, in GUI pixels.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | The open screen's id (`Screen::id`): `inventory`, `creative`, `paused`, `options`, `title`, `world_select` and so on. |
| `menu` | `option<string>` | The open menu's type id (`minecraft:generic_9x3`, a mod's own id), if the screen has one. |
| `title` | `option<string>` | The open menu's title as plain text, if it has one. |
| `rect` | `tuple<f32, f32, f32, f32>` | The screen's container panel `[x, y, width, height]` in GUI pixels. |
| `slots` | `u32` | Slots the open menu has; 0 without a menu. |
| `mouse` | `tuple<f32, f32>` | Pointer position `[x, y]` in GUI pixels. |
| `partial-tick` | `f32` | Partial tick at the event, 0 to 1. |

### variant `screen-event`

One screen, input or HUD layer event. Payloads are bounded snapshots.

| Case | Payload | |
| --- | --- | --- |
| `key-pressed` | `tuple<string, bool, u32>` | A key went down over the open screen (`ScreenEvent.KeyPressed.Pre`, vanilla's `Screen.keyPressed`): vanilla key name, whether this is the keyboard's auto-repeat, and GLFW modifier bits. Cancel stops the press reaching the screen. |
| `key-released` | `tuple<string, u32>` | A key went up over the open screen (`ScreenEvent.KeyReleased.Pre`): vanilla key name and GLFW modifier bits. Cancel stops the release reaching the screen. |
| `char-typed` | `tuple<char, u32>` | A printable character is on its way to a text box (`ScreenEvent.CharacterTyped.Pre`, vanilla's `Screen.charTyped`): the character and GLFW modifier bits. Cancel drops that one character. Control characters never fire it. |
| `mouse-button-pressed` | `tuple<s32, u32>` | A mouse button went down over the open screen (`ScreenEvent.MouseButtonPressed.Pre`): GLFW button index and GLFW modifier bits. Cancel stops the press reaching the screen. |
| `mouse-button-released` | `tuple<s32, u32>` | A mouse button went up over the open screen (`ScreenEvent.MouseButtonReleased.Pre`): GLFW button index and GLFW modifier bits. Cancel stops the release reaching the screen. |
| `mouse-dragged` | `tuple<s32, f32, f32, u32>` | A held mouse button moved over the open screen (`ScreenEvent.MouseDragged.Pre`): GLFW button index, GUI-space movement x and y, and GLFW modifier bits. Cancel keeps the new cursor position and skips the screen's drag handlers. |
| `mouse-scrolled` | `tuple<f64, f64, u32>` | The wheel turned over the open screen (`ScreenEvent.MouseScrolled.Pre`): scaled wheel movement x and y, and GLFW modifier bits. Cancel stops the screen scrolling. |
| `interaction-key` | `tuple<s32, string, string>` | An attack, use or pick interaction key is about to act (`InputEvent.InteractionKeyMappingTriggered`): button (0 attack, 1 use, 2 pick), key mapping id (`key.attack`, `key.use`, `key.pickItem`) and hand (`main` or `off`). |
| `gui-layer-pre` | `string` | Before a vanilla HUD layer draws (`RenderGuiLayerEvent.Pre`): its layer id (`minecraft:crosshair`, `minecraft:hotbar`, ...). Cancel hides that layer. |

### variant `screen-decision`

Decision for one screen, input or HUD layer event.

| Case | Payload | |
| --- | --- | --- |
| `allow` |  | Let vanilla continue. |
| `cancel` |  | Stop the action, or hide the HUD layer. |
| `cancel-no-swing` |  | InteractionKey only: stop the action and do not swing the hand. |

| Function | Signature | What it does |
| --- | --- | --- |
| `on-event` | `func(view: option<screen-view>, event: screen-event) -> screen-decision` | Decides one event. `view` is none for interaction and HUD layer events. A trap discards this call and stops only that mod; vanilla continues. Mods hear events in load order and the first cancel wins. A cancel of screen input has no effect on the screens that lead to turning a mod off (view ids `onboarding`, `ban_notice`, `title`, `paused`, `options` and `mod`); mods still hear it. Each screen input event has a separate per-player budget of 256 calls a tick; past it that event is skipped and vanilla proceeds. Interaction and HUD layer vetoes have their own per-player budgets of 256 calls a tick each; past one the veto is refused (the action is cancelled or the layer hidden) and the mod keeps running. |

## `server-data-sync`

Access: capability `server-data-sync`.

API level 109, experimental. Requires server capability `server-data-sync` in both `capabilities` and `experimental`. Subscribes to data and network events: datapack sync to a player, data map type registration, chat message decoration and updated tags. Events start off.

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(enabled: bool)` | Turns the data and network events on or off; they start off. |

## `server-data-sync-hooks`

Access: exported by the mod: the game calls it.

API level 109 callbacks of server-data-sync.

### record `data-map-type`

A data map type a mod registers with `register-data-maps`.

| Field | Type | |
| --- | --- | --- |
| `id` | `string` | `mod_id:name`, not in the `minecraft` namespace. |
| `registry` | `string` | `minecraft:item`, `minecraft:block`, `minecraft:entity_type`, `minecraft:worldgen/biome` or `minecraft:damage_type`. |

### variant `data-sync-event`

Server data and network events. Payloads are bounded snapshots.

| Case | Payload | |
| --- | --- | --- |
| `datapack-sync` | `tuple<string, string>` | Player uuid and name after the server sent its data tables and recipes to that joining player, and for each placed player after `/reload` sent the reloaded data. Observation only. |
| `register-data-map-types` |  | Before the server loads its data map types for a world open or `/reload`. Return `register-data-maps` to add types; invalid entries, unsupported registries and names in the `minecraft` namespace or another installed mod's are left out. |
| `chat-decoration` | `tuple<string, string, string, string>` | Player uuid and name, message kind (`chat`, `say`, `me` or `msg`) and the displayed text. The dedicated server console's and RCON's `say` have an empty uuid and the name `Server` or `Rcon`. Return `replace(text)` to change what players see; signed chat bodies stay intact and only their displayed content changes. |
| `tags-updated` | `bool` | The server's data tables were built: `false` on a world's first open, `true` after `/reload` (TagsUpdatedEvent SERVER_DATA_LOAD). Observation only. |

### variant `data-sync-decision`

Decision for one data or network event.

| Case | Payload | |
| --- | --- | --- |
| `allow` |  | Let the game continue. |
| `replace` | `string` | Chat decoration only: show this text instead (at most 1024 characters, no control characters). |
| `register-data-maps` | `list<data-map-type>` | RegisterDataMapTypes only: add these types (at most 64 per mod and call, valid entries only). |

| Function | Signature | What it does |
| --- | --- | --- |
| `on-event` | `func(event: data-sync-event) -> data-sync-decision` | Decides one event. A trap discards all outputs and vanilla continues. Mods hear events in load order; replacements and registrations chain. Observations and modifications keep separate per-player budgets of 256 calls per tick; past the observation budget that mod skips events, past the modification budget that mod's chat replacement or data map registration is refused. The mod keeps running. |

## `server-data-maps`

Access: capability `server-data-sync`.

API level 120, experimental. Capability `server-data-sync`; no subscription needed. Reads the values data packs (and native mods) gave the data map types registered with `register-data-maps`. The values change together with the server's data tables: read them from `tags-updated` on, not while registering types. An id without a namespace means `minecraft:`. At most 4096 calls per mod and tick; past that a call returns an error.

| Function | Signature | What it does |
| --- | --- | --- |
| `get` | `func(registry: string, type-id: string, entry: string) -> result<option<string>, string>` | The value, as JSON, that `entry` (`minecraft:coal`) has in data map type `type-id` (`mymod:fuel`) of `registry` (`minecraft:item`). None when the entry has no value or no such map is loaded. |
| `entries` | `func(registry: string, type-id: string, offset: u32, limit: u32) -> result<list<tuple<string, string>>, string>` | Entries with a value and that value as JSON, in id order, from index `offset`; `limit` is 1 to 128. A page also ends once its values pass 1 MiB, so continue at `offset` plus the entries returned; an empty page is the end, or no such map is loaded. |

## `client-register-extra`

Access: capability `client-register-extra`.

API level 111, experimental. Requires client capability `client-register-extra` (`capabilities` and `experimental`). Declarative client registrations. A trap, stop or reload removes everything the mod registered here. Sprites are GUI atlas names (`block/stone`, a mod's as `namespace:path`; a `minecraft:` prefix is accepted); an unknown one draws nothing.

### record `model-box`

A box in the entity's frame, in texels (16 a block): from the feet, turned with the body so +z is ahead, +x left, +y up.

| Field | Type | |
| --- | --- | --- |
| `from` | `tuple<f32, f32, f32>` |  |
| `to` | `tuple<f32, f32, f32>` |  |
| `sprite` | `string` |  |
| `tint` | `u32` | 0xRRGGBB, multiplied into the sprite. |

### variant `decoration-render`

How a vanilla map decoration type draws.

| Case | Payload | |
| --- | --- | --- |
| `vanilla` |  | Remove this mod's override. |
| `hidden` |  |  |
| `sprite` | `string` | Another atlas sprite in its place. |

### variant `tooltip-paint`

| Case | Payload | |
| --- | --- | --- |
| `sprite` | `string` |  |
| `fill` | `u32` | 0xAARRGGBB. |

### record `tooltip-element`

A rectangle in the component, in GUI pixels from its top left.

| Field | Type | |
| --- | --- | --- |
| `x` | `u32` |  |
| `y` | `u32` |  |
| `width` | `u32` |  |
| `height` | `u32` |  |
| `paint` | `tooltip-paint` |  |

### record `tooltip-component`

| Field | Type | |
| --- | --- | --- |
| `width` | `u32` | 1 to 256. |
| `height` | `u32` | 1 to 128. |
| `elements` | `list<tooltip-element>` | At most 32, each inside the component. |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-entity-renderer` | `func(entity-type: string, boxes: list<model-box>) -> result<_, string>` | Draw entities of this type (a mob, or `minecraft:player`) as these boxes instead of the vanilla model and layers; no boxes removes it. The last mod in load order wins. At most 16 types of 32 boxes. |
| `set-entity-layer` | `func(entity-type: string, boxes: list<model-box>) -> result<_, string>` | Draw these boxes over every entity of this type, after its vanilla model; no boxes removes it. One layer per mod and type, same limits. |
| `set-map-decoration-renderer` | `func(decoration: string, render: decoration-render) -> result<_, string>` | `decoration` is a decoration type id (`minecraft:red_x`). The last mod in load order wins. At most 64. |
| `set-tooltip-component` | `func(item: string, component: option<tooltip-component>) -> result<_, string>` | The image component of `item`'s tooltip, under its text; none removes it. The first mod in load order wins. At most 64 items. |

## `server-player-movement`

Access: capability `players`.

API level 123. Capability `players`: how a player moves and what keys they hold, and setting their velocity (a double jump, a sneak effect).

### record `movement`

As the server knew it at the start of the tick.

| Field | Type | |
| --- | --- | --- |
| `jump-key` | `bool` | The keys held, as the client last sent them. A press shorter than a tick can be missed. |
| `sneak-key` | `bool` |  |
| `on-ground` | `bool` |  |
| `in-water` | `bool` |  |
| `sprinting` | `bool` |  |
| `flying` | `bool` | Creative or spectator flight. |
| `gliding` | `bool` | Elytra flight. |
| `fall-distance` | `f64` | Blocks fallen so far. |
| `velocity` | `tuple<f64, f64, f64>` | What they moved in the last tick, in blocks. |

| Function | Signature | What it does |
| --- | --- | --- |
| `get-movement` | `func(player: string) -> option<movement>` | None when the player is offline. |
| `set-velocity` | `func(player: string, velocity: tuple<f64, f64, f64>) -> result<_, string>` | Replaces the player's velocity, blocks per tick, each axis -4..4; their client receives it. `players.push` adds to the server's own copy instead, which does not follow a player's walking or falling. |

## `client-register-extra-motion`

Access: capability `client-register-extra`.

API level 115, experimental. Capability `client-register-extra`: makes boxes of this mod's renderers and layers move with the entity.

### variant `motion`

| Case | Payload | |
| --- | --- | --- |
| `head` |  | Turns as the head does: yaw, then pitch. |
| `swing` | `tuple<f32, f32>` | Phase and amplitude in degrees. Swings about the left axis as a vanilla leg: amplitude * walk speed * cos(walk * 0.6662 + phase). |

### record `box-motion`

| Field | Type | |
| --- | --- | --- |
| `index` | `u32` | Index in the list given to `set-entity-renderer` or `-layer`. |
| `pivot` | `tuple<f32, f32, f32>` | The point it turns about, in texels, as box corners are. |
| `motion` | `motion` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-box-motions` | `func(entity-type: string, layer: bool, motions: list<box-motion>) -> result<_, string>` | Replaces the motions of this mod's renderer (or layer) for this type; an empty list stills it. Setting its boxes again also stills them. |

## `client-register-extra-faces`

Access: capability `client-register-extra`.

API level 118, experimental. Capability `client-register-extra`: which part of its sprite each face of a renderer's or layer's box shows.

### enum `box-side`

The side of the box in the entity's frame: south is ahead (+z), east the left (+x).

| Case | |
| --- | --- |
| `down` |  |
| `up` |  |
| `north` |  |
| `south` |  |
| `west` |  |
| `east` |  |

### record `box-face`

| Field | Type | |
| --- | --- | --- |
| `index` | `u32` | Index in the list given to `set-entity-renderer` or `-layer`. |
| `side` | `box-side` |  |
| `uv` | `tuple<f32, f32, f32, f32>` | Left, top, right and bottom in sixteenths of the sprite, 0 to 16, seen from outside the box. Swapped ends mirror the face. |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-box-faces` | `func(entity-type: string, layer: bool, faces: list<box-face>) -> result<_, string>` | Replaces the UVs of this mod's renderer (or layer) for this type; a face not listed takes the box's own. Setting its boxes again also drops them. |

## `client-worn-layers`

Access: capability `client-register-extra`.

API level 123, experimental. Capability `client-register-extra`: boxes drawn on the players who wear an item in an extra slot (`wearables`).

### type `model-box`

`type model-box = model-box`

### type `motion`

`type motion = motion`

### type `box-side`

`type box-side = box-side`

### record `worn-box`

| Field | Type | |
| --- | --- | --- |
| `box` | `model-box` |  |
| `motion` | `option<tuple<tuple<f32, f32, f32>, motion>>` | How it moves with the player, about which point in texels. |
| `faces` | `list<tuple<box-side, tuple<f32, f32, f32, f32>>>` | Chosen faces' UVs, as `box-face`; at most six. |

| Function | Signature | What it does |
| --- | --- | --- |
| `set-worn-layer` | `func(item: string, boxes: list<worn-box>) -> result<_, string>` | Draws these boxes over every player wearing `item` in an extra slot, the local one in third person too; no boxes removes them. Worn twice, it draws once. One layer per mod and item: at most 128 items of 32 boxes. The first person arm does not show them. |

## `server-pick-item-stack`

Access: capability `server-pick-item`.

API level 115, experimental. Capability `server-pick-item`.

| Function | Signature | What it does |
| --- | --- | --- |
| `set-components` | `func(components: list<u8>) -> result<_, string>` | Inside `on-pick` only: the component patch (lossless network NBT, as `stacks` carry, at most 64 KiB) of the replacement that call returns. |

## `server-pick-item`

Access: capability `server-pick-item`.

API level 111, experimental. Requires server capability `server-pick-item` (`capabilities` and `experimental`). A trap or stop ends the subscription.

| Function | Signature | What it does |
| --- | --- | --- |
| `subscribe` | `func(enabled: bool)` | Turns the pick-item events on or off; they start off. |

## `server-pick-item-hooks`

Access: exported by the mod: the game calls it.

API 111 callbacks of server-pick-item (Fabric `PlayerPickItemEvents`).

### variant `pick-target`

| Case | Payload | |
| --- | --- | --- |
| `block` | `tuple<string, tuple<s32, s32, s32>>` | Block id and position. |
| `entity` | `tuple<string, s32>` | Entity type id and network id. |

### record `pick-event`

| Field | Type | |
| --- | --- | --- |
| `player-uuid` | `string` |  |
| `player-name` | `string` |  |
| `dimension` | `string` |  |
| `target` | `pick-target` |  |
| `include-data` | `bool` | The client asked for the block's data (the request, not a permission). |

### variant `pick-decision`

| Case | Payload | |
| --- | --- | --- |
| `allow` |  | Vanilla's result. |
| `cancel` |  |  |
| `replace` | `tuple<string, u32>` | Item id and count instead of vanilla's result. A player without infinite materials still only selects a stack they already hold. A count of 0 picks nothing; an unknown item or a count past its stack limit leaves vanilla's result. |

| Function | Signature | What it does |
| --- | --- | --- |
| `on-pick` | `func(event: pick-event) -> pick-decision` | A middle click in reach, before the result is worked out. The first cancel or replace wins. Each mod is asked 16 times per player and tick; past that the pick is refused. A trap leaves vanilla's result. |

## `server-entity-control`

Access: capability `server-entity-control`.

API level 122, experimental. Requires server capability `server-entity-control` (`capabilities` and `experimental`). Actions on any mob with a player as their source, per-player modifiers and bonuses, player state and dropped items. At most 1024 calls per mod and tick; past that a call returns an error (or nothing, for the lists) and the mod keeps running. Players are UUIDs of online players. Changes are carried out after the hook.

### record `point`

| Field | Type | |
| --- | --- | --- |
| `x` | `f64` |  |
| `y` | `f64` |  |
| `z` | `f64` |  |

### record `dropped-item`

A dropped item entity, as at the start of the tick.

| Field | Type | |
| --- | --- | --- |
| `id` | `u32` |  |
| `item` | `string` |  |
| `count` | `u32` |  |
| `at` | `point` |  |
| `velocity` | `point` |  |
| `pickup-delay` | `u32` | Ticks until it can be picked up; 32767 is never. |
| `thrower` | `option<string>` | The UUID of whoever threw it. |

### record `player-state`

What a player was doing at the end of their last server tick.

| Field | Type | |
| --- | --- | --- |
| `on-ground` | `bool` |  |
| `sneaking` | `bool` |  |
| `sprinting` | `bool` |  |
| `swimming` | `bool` |  |
| `gliding` | `bool` |  |
| `using-item` | `bool` |  |
| `in-water` | `bool` |  |
| `under-water` | `bool` | Eyes under water. |
| `in-lava` | `bool` |  |
| `air` | `s32` | Ticks of air left, 300 when full. |
| `riding` | `bool` | Rides anything, boats and minecarts included. |
| `mount` | `option<u32>` | The mob ridden, by the id `entities.near` has. |

### enum `modifier-operation`

| Case | |
| --- | --- |
| `add-value` |  |
| `add-multiplied-base` |  |
| `add-multiplied-total` |  |

### record `food-eaten`

Food a player finished eating or drinking.

| Field | Type | |
| --- | --- | --- |
| `player` | `string` |  |
| `item` | `string` |  |
| `nutrition` | `u32` | What the item gives, before the food bar's limit of 20. |
| `saturation` | `f32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `hurt-mob` | `func(player: string, mob: u32, amount: f32, damage-type: string) -> result<_, string>` | Hurts a loaded mob, vanilla ones included, as `/damage ... by <player>`: armour, invulnerability and mod hooks apply, and the player gets the kill credit. Amount above 0 to 1024; an unknown damage type does nothing. Nothing happens unless both are in the same dimension by then. |
| `ignite-mob` | `func(mob: u32, ticks: u32) -> result<_, string>` | `Entity.igniteForTicks`, 1 to 600: never shortens a fire already burning, and does nothing to a fire immune mob. |
| `lightning` | `func(player: string, at: point) -> result<_, string>` | A real lightning bolt in the player's dimension, caused by them as by Channeling, at most 64 blocks away in a loaded chunk. |
| `items-near` | `func(dimension: string, at: point, radius: f64) -> list<dropped-item>` | Dropped items within `radius` (at most 64) blocks, nearest first, at most 256. The game lists the first 4096 items of the server. |
| `push-item` | `func(item: u32, velocity: point) -> result<_, string>` | Set a dropped item's velocity in blocks per tick, each axis -4 to 4. |
| `state` | `func(player: string) -> option<player-state>` | None when offline or before the player's first tick. |
| `set-modifier` | `func(player: string, attribute: string, id: string, amount: f64, operation: modifier-operation) -> result<_, string>` | Adds an attribute modifier to a player, or replaces this mod's one with that attribute and id, from their next tick on; their client is told. It is not saved. It stays through respawns until removed, the player leaves or the mod stops. `id` is 1 to 64 of a-z 0-9 _ - . / ; amount -1024 to 1024; at most 64 per mod and player. Setting the same values again costs nothing, so a mod may repeat it every tick. |
| `remove-modifier` | `func(player: string, attribute: string, id: string) -> result<_, string>` | Removes this mod's modifier; not having it is not an error. |
| `set-enchantment-bonus` | `func(player: string, enchantment: string, levels: u32) -> result<_, string>` | Levels, 0 to 10, added to `minecraft:fortune`, `looting`, `lure` or `luck_of_the_sea` when the game reads them for this player, with or without the enchantment on the tool. Mods add up. Lure stays within level 5 in all, as more stops fish from biting. 0 removes it; kept as `set-modifier` is. |
| `set-invulnerability-bonus` | `func(player: string, ticks: u32) -> result<_, string>` | Extra invulnerable ticks, 0 to 200, after each fresh hit the player takes (vanilla gives 20, of which the first 10 protect). Mods add up, to 200 at most. 0 removes it; kept as `set-modifier` is. |
| `foods-eaten` | `func() -> list<food-eaten>` | Foods finished during the last tick, oldest first, at most 256. Reading does not consume them. |
| `consume-worn` | `func(player: string, kind: string, index: u32, count: u32) -> result<u32, string>` | Destroys up to `count` of the stack in one of this mod's extra slots, as a used-up totem; returns how many. Needs capability `wearables` too. Works inside callbacks, such as `server-living-extra-hooks` `death`. |

## `server-container-upgrade`

Access: capability `world`.

API level 124. Requires server capability `world`.

### record `container-pos`

| Field | Type | |
| --- | --- | --- |
| `x` | `s32` |  |
| `y` | `s32` |  |
| `z` | `s32` |  |

| Function | Signature | What it does |
| --- | --- | --- |
| `upgrade-container` | `func(player: string, item: string, dimension: string, pos: container-pos, from-state: string, to-state: string) -> result<_, string>` | Turn the placed container at `pos` (a chest, barrel, or a content block that declares a `container`) into block state `to-state`, a content block that declares one with room for the items. Every stack with all its components, the custom name and generated loot are kept, and one `item` is taken from the player's main hand (none from a creative player's). `from-state` is the state the block must still have, as `block-interacted` gives it. Queued and applied after the hook, all or nothing: it is refused (logged) with nothing changed when the player is a spectator, out of reach or not holding the item, or the container is open, locked or changed. At most 16 calls per mod per tick. |
