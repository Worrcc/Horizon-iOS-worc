# API stability and versioning

The rules every Horizon API follows ([the APIs](README.md)): how each one is versioned, what the stability levels
promise, how something is deprecated and removed, and the tests that keep old mods, scripts and tools working.

## Versions

- **Each API has its own version**, separate from the game's release (`v0.2.14`, [versioning.md](../versioning.md))
  and from Minecraft's. A game release says which API versions it serves.
- **Semantic versioning**, `MAJOR.MINOR.PATCH`. A **line** is what stays compatible: `0.1`, `0.2`, … before 1.0,
  then `1`, `2`, ….
  - Before 1.0: an addition makes the next patch (`0.1.0` → `0.1.1`); a breaking change starts the next line
    (`0.2.0`).
  - From 1.0: an addition makes the next minor (`1.0` → `1.1`); a breaking change starts the next major (`2.0`).
- **Where the version lives:**

| API | The version | A user names the line they need |
| --- | --- | --- |
| Content mods | the manifest's `api` line | `api = "0.2"` in `horizon-mod.toml` |
| Native mods | the Horizon and horizon-mixins revisions the bundle pins | `horizon_revision` in `horizon-mixin.toml` |
| Agent control | the control protocol's version (`hello` replies it; MCP `serverInfo` carries the release) | `horizon-ctl --api 0.1` |
| Server control API | the path (`/api/v1/`) | the path |
| `server.toml` | the file's keys; a key is never renamed in place | nothing: old files keep loading |
| Launcher commands | the command names and their `--json` output | nothing |
| Data formats | a `version` or `schema` field in the file | the reader rejects versions newer than it knows |

## What counts as a breaking change

Breaking: removing or renaming anything; changing a type, a default, a unit or a meaning; making something optional
required; refusing input that was accepted; a JSON field that changes type.

Not breaking: a new function, interface, capability, command, endpoint, tool or `server.toml` key; a new optional
argument or JSON field (readers must ignore fields they don't know); a new WIT function or type (mods built earlier
don't import it); faster, or fixing behaviour to what the reference already says.

### Mod API levels

A new WIT function doesn't break older mods, but a mod that calls it can't run on a Horizon from before it. So every
function the game offers mods has an **API level**, the one it arrived at (`crates/horizon-mods/src/api_level.rs`):
level 0 is the contract of Horizon 0.2.67 to 0.2.69, level 1 adds `render.set-minimap` and server mods' `players`, level 2 `game.raycast`, level 3 `command.run-quiet`, level 4 server mods' `world`, level 5 `recipes` (`items`, `all`, `known`), level 6 `browser` (`set-items`, `poll`, `set-recipes`) and `recipes.place` and `recipes.give`, level 7 `render.set-far-terrain`, level 16 `game.raycast-entity` (the living entity under the crosshair), level 17 `game.world-id`, `canvas` (a mod's own images, its frame budget) and `client-world` (capability `world-read`: the loaded chunks, block table, its `table-version` and textures). Levels 36–44 add server recipe queries, component-safe machine transactions, claimable death drops, energy and provider lookup, opt-in lifecycle hooks, persistent attachments and machine ticks, cross-mod server messages, deterministic structure sites, and safer energy transfers and machine-tick scheduling for newly generated chunks. Level 67 adds typed packet declarations and messages over the channel transport; level 68 adds opt-in server-state callback imports and exports. Level 80 adds experimental capability `wearables` for server-side extra equipment slots. Level 81 adds the optional `messaging-ext` imports and `messaging-ext-events` callbacks for shared-messaging schema negotiation, raw payloads and server action cancellation. Level 82 adds `http.send` for configurable HTTP requests. Level 83 adds the experimental client capability `screens` for bounded observation of the open vanilla screen and queued widget presses or close. Level 84 adds host-owned particle renderers (`client-fx.register-particle-renderer`) and per-mod sound category mixer gains (`client-fx.set-mixer`). Level 85 adds the experimental client capability `client-render-stages`: named engine render-stage callbacks (`client-render-stages-events.frame`), world-space shape layers per stage (`client-render-stages.set-world-layer`) and camera-pass shape layers (`client-render-stages.set-camera-layer`). Level 86 adds world-owned worldgen registrations (`worldgen.register`, `worldgen.unregister`, `worldgen.clear`) for biomes, configured features, placed features, dimensions and dimension types, saved with the world and loaded into the generator's registries when it opens. Level 87 adds `wearables.synced-slots` for host extra-slot client sync with decoded attribute modifiers.
Level 88 adds [living combat events](../mods.md#api-level-88-living-entity-combat-events).
Level 89 adds [server world events](../mods.md#api-level-89-server-world-events).
Level 90 adds optional `server-player-items` callbacks for item workflows, respawn points and sleep. Level 97 adds optional `server-player-misc` callbacks for player permissions, phantom spawns, item attribute modifiers, destroyed items, flyable falls, experience changes, client information, schema negotiation, custom click actions, respawn positions, brewed potions, enchanted loot and enchantment levels, read from the component's `server-player-misc` export like `server-player-items`.
Level 91 adds the optional [`client-render-events`](mods-reference.md#client-render-events) export for client rendering, camera, input, screenshots, toasts, sound and music.
Level 93 adds experimental client capability [`client-render-registry`](mods-reference.md#client-render-registry) for colour handlers, item, block and fluid models, special renderers, atlases, sprite sources, pipelines, particle groups, item properties and decorations. GUI pipelines draw their owner's same-name decorations. Shared built-in passes use the last matching mod in load order, then its highest registration id. See the [pipeline limitations](../mods.md#api-level-93-declarative-client-render-registry).
Level 95 adds optional `server-mob-lifecycle` callbacks for mob conversion, splitting, despawn, spawn clusters, babies, taming, enderman anger, armor, equipment drops, village sieges, custom spawners, griefing, invulnerability and item expiry.
Level 96 adds [server world misc](../mods.md#api-level-96-server-world-misc) through a separate subscription and optional callback.
Level 98 adds the optional [`client-player-state`](mods-reference.md#client-player-state) export for client player hearts, game type and pause changes, resource reload completion, recipes received, debug flags, detached camera distance, effect tooltips, spectator shaders, toasts and music selection.
Level 99 adds [entity travel, attack, ticks, spawns and roles](../mods.md#api-level-99-entity-travel-attack-ticks-spawns-and-roles): the experimental server `server-entity-travel-attack` capability with attack, travel, entity tick, spawn veto and block-entity tick callbacks plus mod-owned villager roles and shared item prototypes.
Level 100 adds [sound engine bindings](mods-reference.md#client-sound-engine) and an optional
[`client-sound-engine-events.load` callback](mods-reference.md#client-sound-engine-events) for client startup and restarts.
Level 101 adds [server extra events](../mods.md#api-level-101-server-extra-events).
Level 102 adds the optional [`client-world-events`](mods.md#api-level-102-client-world-events) export for hotbar scroll, window size and chunk loads.
Level 103 adds the experimental client capability [`client-extras`](../mods.md#api-level-103-client-extras) for debug screen entries and dimension loading backdrops.
Level 104 adds the experimental server capability [`server-player-extra`](../mods.md#api-level-104-player-events) for player smelting and smithing results, entity tracking, game mode changes, clones, experience orbs and points, levels, and player save/load events.
Level 111 adds the experimental client capability [`client-register-extra`](../mods.md#api-level-111-client-registrations-and-pick-item) for entity renderers and layers, map decoration renderers and tooltip components, and the experimental server capability `server-pick-item` for the pick-item event.
Level 115 adds `client-register-extra-motion.set-box-motions` (moving boxes) and `server-pick-item-stack.set-components` (components on a picked replacement), both under their [level 111](../mods.md#api-level-111-client-registrations-and-pick-item) capabilities.
Level 123 adds `client-worn-layers.set-worn-layer` (boxes on whoever wears an item in an extra slot; capability `client-register-extra`) and `server-player-movement` (`get-movement`, `set-velocity`; capability `players`): [docs](../mods.md#api-level-123-worn-item-layers-and-player-movement).
Level 118 adds `client-register-extra-faces.set-box-faces` (the part of its sprite each box face shows) under the same `client-register-extra` capability.
Level 105 adds [living entity events](../mods.md#api-level-105-living-entity-events).
Level 106 adds [world and block events](../mods.md#api-level-106-world-and-block-events) under the experimental server capability `server-world-extra`.
Level 110 adds the experimental server capability [`server-loader-parity`](../mods.md#api-level-110-custom-clicks-and-respawn-positions) for custom click actions from clients and respawn positions.
Level 116 adds the experimental server capability [`server-loader-parity-extra`](../mods.md#api-level-116-respawn-destination-break-speed-and-harvest-check) for the respawn destination, break speed and harvest check.
Level 107 adds the optional [`client-view-events`](../mods.md#api-level-107-client-view-events) export for camera angles, fog, block outline, framed items and tooltips.
Level 108 adds the optional [`client-screen-input`](../mods.md#api-level-108-client-screen-input) export for screen keys, typing, mouse input, interaction keys and HUD layers.
Level 109 adds [data and network events](../mods.md#api-level-109-data-and-network-events) under the experimental server capability `server-data-sync`.
Level 120 adds [`server-data-maps`](../mods.md#api-level-120-reading-data-maps) under `server-data-sync`.
Level 121 adds the experimental server capability [`server-block-actions`](../mods.md#api-level-121-farmland-trampling-and-tool-block-changes).
Level 122 adds the experimental server capability [`server-entity-control`](../mods.md#api-level-122-acting-on-mobs-players-and-dropped-items).
Level 124 adds [`server-container-upgrade`](../mods.md#api-level-124-declared-chests-and-container-upgrades) under `world`, and declared chests to content block files.
Level 125 adds the experimental server capability [`server-bags`](../mods.md#api-level-125-bags).
A mod needs the highest level among its imported functions and its `server-loader-parity`, `server-loader-parity-extra`, `server-block-actions`, `server-player-items`, `server-player-misc`, `server-mob-lifecycle`, `client-render-events`, `client-render-pipeline`, `client-view-events`, `client-screen-input`, `client-player-state`, `server-entity-travel-attack-events`, `client-sound-engine-events`, `client-world-events`, `server-player-extra-hooks`, `server-living-extra-hooks`, `server-world-extra-hooks`, `server-extra-event-hooks`, `server-data-sync-hooks` and `server-pick-item-hooks` callbacks. The registry counts these exports even when the component adds no imports.
The level is read from the file,
never declared:

- the game refuses a mod that needs a function it doesn't have, with "made for a newer Horizon (it uses
  render.set-minimap): update Horizon to run it", instead of a linking error;
- the registry's CI writes each mod version's level into the index (`api_level`), and installers take the newest
  version the running game can run.

A pull request that adds a function lists it in `api_level.rs` at the next level and raises `LEVEL`; the
`api_reference` test fails until it does.

## Stability levels

Every part of an API has one level, shown in its reference and its surface page.

| | Experimental | Preview | Stable |
| --- | --- | --- | --- |
| Who may use it | opt-in only (a flag or a manifest field naming it); never in a release default | anyone; marked "preview" where players see it (a mod's row on the Mods page) | anyone |
| May change | in any release, without notice | only at a new line, after a deprecation | only at a new major, after a deprecation |
| Deprecation window | none | at least 30 days, with one release line serving old and new | at least 180 days, with the old major served beside the new one |
| Needs | a design note | a generated reference, a guide section, an example, compatibility tests | the same, plus one line of real use without a break |

- **Promotion.** Experimental → preview when it has what the table asks. Preview → stable when real users (a published
  mod, a host's script, an agent's tool) used it for a whole line and nothing broke. The maintainers' orchestrator
  proposes the promotion with the evidence (the compatibility tests, the complete docs, that line of use) and Ludovic
  approves it.
- **Horizon-only by design.** An API is stable only for what Horizon itself does; a vanilla concept it exposes (a block
  id, a command, a `server.properties` key) changes when vanilla changes it, with a version port
  ([version-ports.md](../version-ports.md)), and the changelog says so.

## Deprecation and removal

1. The pull request that deprecates marks it where it is defined (a `/// Deprecated: use X; goes in 0.3.` doc comment,
   a `deprecated` field in a tool's schema) and adds the replacement in the same release.
2. The reference shows it as deprecated, and the surface page's changelog says what replaces it and when it goes.
3. Using it logs one warning per mod, session or client, naming the replacement; it keeps working.
4. It is removed only after the window, and only at the next line (preview) or major (stable).
5. A line or major that is no longer served is refused with a clear message (`needs API 0.1; this Horizon serves 0.3
   and 0.4`), never loaded half-way.

## Compatibility tests

Every preview and stable API has tests that run old users against the current code, in CI:

| API | The test |
| --- | --- |
| Content mods | the content template builds and checks with `cargo horizon-mod`, and `mod_content`'s tests load content mods; a line is served as long as they pass |
| Native mods | hook points are only ever added, and tests keep each one hookable (`tests::hook_points_stay_hookable` and `tests::loot_table_load_stays_hookable`, `game/native_hooks.rs`) |
| Agent control | a transcript per protocol version: commands and the reply keys each must have |
| Server | `api::ROUTES` against `route()` (generated reference); a `server.toml` from each release line parses to the same settings; golden replies per endpoint |
| Launcher | the generated reference; golden `--json` output per command |
| Launch | the generated reference, which holds `--launch-api`'s reply; every listed option is accepted; `horizon-prepare`'s `--progress json` lines (`progress_json_lines_keep_their_shape`), its `--launch-api` reply and options (`launch_api::tests`, `launch_api_options_are_in_the_help`) |
| Data formats | a sample file of every version a reader accepts, read by today's reader |

The generated references are the API's own diff: a pull request that changes an API changes its reference, and the
reviewer applies the rules above to that diff.

## Changelog

Each surface page ends with a changelog: one line per change, newest first, with the API version and the pull request.
Deprecations and breaking changes are in bold. The release notes of the game release that ships a change link it.

## Today

| Part | Level | Version |
| --- | --- | --- |
| Content mods (`registries`: data-driven blocks, items, mob effects, thrown entity types and menu types) | preview | manifest `api = "0.2"` |
| Native mods (horizon-mixins bundles, [native-mods.md](../native-mods.md)) | experimental | the pinned revisions |
| `cargo horizon-mod` (`new`, `build`, `run`, `check`) | preview | none yet (unversioned) |
| Shader API | experimental | 0.1 |
| `horizon-ctl` commands and MCP tools | preview | none yet (unversioned) |
| The game's own control-socket commands outside `horizon-ctl`'s table (test hooks) | experimental | |
| `horizon-server` commands, `server.toml` | stable | `horizon-server --version` |
| Server control API | stable | `/api/v1` |
| `horizon-launcher` commands and MCP tools | preview | none yet (unversioned) |
| Launch API: `horizon-client`'s launch options, session JSON, exit codes; `horizon-prepare`'s output and progress | experimental | 0.1.0, `horizon-client --launch-api` and `horizon-prepare --launch-api` |
| Benchmark report | stable | `"version": 1` |
| Telemetry batch and consent | stable | `"schema": 1`, consent `2` |
| `horizon-graphics.txt`, `horizon-extras.txt`, `horizon-mods.txt` | preview | none |
| `SHA256SUMS` and `SHA256SUMS.sig` | stable | |
