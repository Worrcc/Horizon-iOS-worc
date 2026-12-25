# Horizon mods

This fork keeps the WebAssembly mod runtime and SDK alongside upstream Horizon’s content and native mod systems. Three kinds of mod run in Horizon:

| Kind | File | What it is | Where it runs |
|---|---|---|---|
| **WebAssembly mod** | `.hmod` with `mod.wasm` | Sandboxed code using the versioned WIT API and server-mod hooks. | Runs in the game’s WebAssembly runtime |
| **Content mod** | `.hmod` | Data and assets: blocks, items, recipes, loot, tags, models, textures, structures. No code. | Read when the game starts |
| **Native mod** | `.hnmod` | A [horizon-mixins](https://github.com/horizon-rust/horizon-mixins) bundle: Rust that changes the game's own source before it is compiled. | In a game the launcher builds for the player ([native-mods.md](native-mods.md)) |

Fabric and NeoForge jars do **not** run as they are: their code calls and patches Minecraft's Java classes, and
Horizon has none. What carries over is the data and assets inside a jar ([modpacks.md](modpacks.md)).

## Design goals

1. **Safe to install.** A mod is untrusted code. It runs in a WebAssembly
   sandbox with no file, network, process or clock access, a memory cap and a
   time budget per call. It can only do what its capabilities grant, and the
   player sees those before turning it on.
2. **One file for every platform.** The same `.hmod` runs on Windows, macOS
   and Linux, x86-64 and ARM: authors build once, players never meet "wrong
   build for my OS".
3. **Free when unused.** No mod on: no engine, no thread, no compile, one
   branch per hook. Measured below.
4. **Vanilla stays vanilla.** Mods add; they cannot patch the game's code the
   way Mixins do. What they may change is a list of hooks the game calls at
   fixed points, so the parity harnesses keep testing the same game.
5. **Stable for authors.** The contract is a versioned WIT package; a mod
   built for API 0.1 keeps loading on later 0.1.x games.

## How it works

```
 mod crate (Rust)                         Horizon
 ───────────────                          ───────
 impl Mod for MyMod { ... }               horizon-mods::Mods
 export_mod!(MyMod)                         ├─ Engine (cranelift), made on first mod
        │ cargo horizon-mod build           ├─ one Store per mod: 64 MiB, deadline per call
        ▼                                   ├─ Linker: log, game, chat, hud (WIT imports)
 my_mod.hmod = zip {                        └─ calls the events export: init, tick,
   horizon-mod.toml,                             frame, command, chat
   mod.wasm  (a WebAssembly component)
 }
```

- **WebAssembly components.** Mods compile to `wasm32-unknown-unknown`;
  `cargo horizon-mod build` wraps the module into a
  [component](https://component-model.bytecodealliance.org/) for the
  `horizon:mods/horizon-mod` world. The WIT file is the whole API: host
  functions the mod imports (`log`, `game`, `chat`, `hud`) and the `events`
  interface it exports. No WASI: the component cannot even name a file or a
  socket.
- **Capabilities are imports.** Every imported interface except `log` is a
  capability. The manifest declares them; the game reads the component's
  actual imports and refuses a mod whose code imports one its manifest does not
  declare (`uses capability chat, missing from horizon-mod.toml`). So the list
  the player reads is the truth, not a promise.
- **Hooks on request.** `init` returns a `registration`: the commands the mod
  owns and which of `tick`, `frame` and `chat` it wants. The game calls only
  those. A mod that wants nothing per frame costs nothing per frame.
- **Retained HUD.** A mod sets its panel (corner and coloured lines) when it
  changes; the game draws it every frame with the extras' overlay code. Most
  HUD mods need no frame hook at all.
- **Snapshots, not callbacks into the world.** Once per tick (and before a
  command) the game copies what mods may read (player position, look, health,
  food, dimension, world clock) into a snapshot shared by all mods. Mods never
  hold references into the game, so they cannot stall or corrupt it.

### What a mod can do (API 0.1)

| Interface | Capability | Functions |
|---|---|---|
| `log` | always | `write(level, message)`, in the game log as `[mod <id>]` |
| `game` | `game-read` | `get-player()`: x y z, yaw, pitch, health, food, dimension; `get-clock()`: game time, day time; `raycast(distance)`: the first block along the view (fluids pass), up to 1024 blocks and across the distant terrain, with the point hit and the block's id; `raycast-entity(distance)` (API level 16): the nearest living entity before a block, its display name and current/max health; `world-id()` (API level 17): `sp:<save folder>` or `mp:<address>`, for what a mod keeps per world. API level 35: `food-stats()` reads food, saturation, optional integrated-server exhaustion, health, maximum health and absorption; `food-value(item)` reads default food nutrition, restored saturation points and always-edible (unknown/non-food: none; malformed id: error). API level 55: `objectives()`, `scoreboard()` and `tab-list()` read the client-known objectives, selected HUD sidebar and Tab list |
| `chat` | `chat` | `show(text)`: a line only the local player sees, after the mod's name (8 per call); API level 21: `open(text)` prefills the chat box for the player to edit and send, without sending anything. API level 55: `set-incoming-filter(on)` opts into pre-display `chat-events.filter` decisions |
| `hud` | `hud` | `set-panel(corner, lines)`, `clear()`: up to 16 lines of 256 characters |
| `storage` | `storage` | `get(key)`, `set(key, value)`, `delete(key)`: a per-mod folder of up to 64 files, 4 MiB total by default; `storage-mb = N` opts into N MiB and 65536 keys; at most 1 MiB written per hook call |
| `command` | `command` | `run(line)`: a vanilla command run as the player, with the player's permissions, after the hook returns (8 per call); mods' own commands are not run. `run-quiet(lines)`: up to 256 a call, the same rights, nothing in the chat (single player and Horizon's servers run them 64 a tick and log one line a batch; elsewhere they go as chat commands and their feedback shows). API level 20: `run-mod-quiet(lines)` runs registered server-mod commands quietly (16 a call, 64 a tick per mod); vanilla and unknown names are dropped |
| `ui` | `ui` | `open-screen`, `close-screen`, `set-settings`: a screen the mod owns and a page in Options > Mods, of text, button, item and list widgets the game lays out and draws with its own menus' code; `browser.set-items`, `browser.poll`: a recipe viewer's panel of items right of the inventory and container screens (not the creative one), which the game pages and draws with its own slots and search box (Ctrl+F, or Cmd+F on macOS, focuses it while the panel is shown), and the mod hears its clicks, its searches and the mod's own keys (`input.register-key`) pressed over any item on the screen; `browser.set-recipes`: recipes in the panel's place (crafting grids, cooking, stonecutting, smithing and brewing layouts, their slots cycling through their stacks, a note and an action button each), paged by the game, with clicks on their slots, action buttons, page turns and a back button. `browser-ext` (level 19) adds a paged bookmark panel left of the window, hidden while the recipe book is open, and `keep-empty` to keep the browser and search box visible with no results; `set-item-lines` adds grey tooltip lines to items in either panel; `browser-ext.set-recipes` mixes standard recipes with custom boxes of placed slots, text and GUI sprites. API 72 adds `browser-ext.set-layout` to reuse a validated grid layout for later `browser.set-recipes` and `browser-ext.set-recipes` pages, and optional `Mod::browser_panel_opened` when the panel becomes visible. **Experimental:** the manifest needs `experimental = ["ui"]` |
| `screens` | `screens` | API level 83, client mods: `current()` returns the open vanilla screen's bounded model (`id`, `title`, and up to 64 labelled widgets with kind, label, enabled, selected and GUI rectangle); `press(id)` queues a click on an enabled button, row or tab; `close()` queues Escape. At most 16 presses/closes per hook call; false for stale screens or non-clickable widgets. Covers screens drawn from the game's shared widget tree, excluding the title menu and screens over it, Options' Mods page, mod-owned screens, dialogs, books and signs. **Experimental:** `experimental = ["screens"]` |
| `render` | `render` | `set-hud(shapes)`: up to 1024 fills, four-cornered shapes, GUI sprites, items and text, kept on the HUD (over the hotbar, under chat and screens, hidden with F1) until replaced; `set-corner(corner, w, h, shapes)`: a box the game places in a corner, stacked with its overlays and other panels, as `hud`'s panels are; `text-width(text)`; `frame-stats()`: the game's FPS, min and 1% low; `gui-size()`; `shake(strength, seconds)`: the view turns, the player doesn't, scaled by Distortion Effects; `set-zoom(zoom)`: the field of view divided by up to 10, eased or at once, with slower turning, while playing and not through a spyglass (the strongest of several mods' zooms counts); `set-minimap(minimap)`: a map of the world around the player in a corner, as a map item colours it (the floor underground and under roofs), square or round, turning with the player or north up, with the player's arrow; the game keeps its tiles within its own frame budget (one map at a time, the first loaded mod's); `set-far-terrain(far-terrain)`: the world past the render distance as distant terrain, out to 64 to 1024 chunks, built by the game's own workers (the player's LOD Distance, when on, wins; the first loaded mod's). The game's own HUD renderer draws them: a mod never supplies shader code. **Experimental:** `experimental = ["render"]`  API level 35: `hud-bars()` returns visible health, food, armor, air and mount-health rectangles from the displayed vanilla HUD, including touch layout; unavailable layout/resize/native replacement returns an error. |
| `canvas` | `render` | API level 17. The mod's own pixels: `create-image(w, h)` (each side 1 to 1024, 1024 × 1024 texels per mod in all) on one atlas page the mods share; `update-image(image, x, y, w, h, rgba)` (straight-alpha RGBA, at most 1 MiB a frame per mod), shown from the next frame; `drop-image(image)`; `set-corner(corner, w, h, shapes)`: a box stacked with the other corner panels, holding images (a `src` rectangle of texels stretched over `dst`, tinted, square or clipped round) beside `render`'s fills, quads, sprites and text; `request-frame-budget(µs)`: up to 500 µs a `frame` call (100 by default), or 4000 µs while that mod's own canvas screen is open; `work-left()`: how much of this call's budget is left, about 1000000 at its start, so a mod works `while work-left() > reserve` with no clock. Epoch mode measures elapsed wall time, including host calls; fuel mode estimates the allowance from the mod's measured instruction rate on this device. **Experimental:** `experimental = ["render"]` |
| `client-world` | `world-read` | API level 17. What this game has loaded, in single player and on any server (only what the server sent): `columns(chunks, layer, depth)`: up to 16 chunks a call, each column's top block in the layer (the surface, or the floor below a height as the game's minimap maps caves and the Nether) and up to 16 state ids down from it, its water depth, the light above it and its biome's grass, foliage and water colours; `changes(since, radius)`: the chunks changed, loaded or unloaded since a counter, nearest first; `block-table()`: every block state's block, facts (air, water, see-through, ...), the texture its model shows up and south with its tint source, and its map colour, from the loaded packs (its `version` changes on a resource reload; `table-version()` reads it alone, cheap enough every tick); `texture(name)`: a block texture's RGBA from the loaded packs, so a mod averages its own colours; `dimension()`, `light(x, y, z)`, `biome(x, y, z)`. **Experimental:** `experimental = ["world-read"]`  API level 35: `entities-near(radius, max)` returns nearest loaded living entities (local player excluded), with position, yaw, indexed kind and category: hostile/passive/neutral/water/ambient/player/own-tamed/other-tamed/other. Radius finite 0..64, max 0..256, four calls per mod per frame; invalid/excess queries return errors. `entity-kinds()` supplies the sorted kind table. |
| `container` | `container` | API level 22: live container slots/cursor, real clicks, drag takeover, per-mod Shift latch and up to eight slot-style buttons; synchronous optional `container-events`. Excludes creative inventory. API level 55: `slot-details(slot)` reads a live stack's full tooltip and components. API level 73: server mods can refuse slot clicks through `ServerMod::container_click_veto`; a refusal resends the menu. **Experimental:** `experimental = ["container"]` |
| `atmosphere` | `atmosphere` | API level 33, client mods: `define-profile(profile)`: fog (colour, start, end, absolute or relative to the render distance) and sky (zenith, horizon, cloud colours) keyed by day time, plus optional water fog, up to 64 profiles of up to 32 keys per list; `set-mix(weights, seconds)`: up to 4 weighted profiles the game cross-fades to (0..30 s), empty for vanilla, more than 8 calls a second ignored; `conditions()`: rain, thunder, day time, moon phase, camera position and rotation, what the camera is in, its sky and block light, open sky. Applied after vanilla fog and weather, before the Fog option and native mods' fog hooks; not in lava, powder snow, blindness or darkness; `define-effect(effect)`: a particle effect (emitter rate, shape and caps, lifetime, motion, size/alpha/colour curves of up to 8 keys with waves, camera fades) on a loaded sprite set of the mod's own content or `minecraft:<type>`, up to 256; `start-emitter`, `move-emitter`, `stop-emitter`: up to 48 live emitters, 3072 particles and 512 spawns a tick per mod, simulated by the game; `set-sky-sprites(list)`: up to 256 textured quads on the sky dome (`minecraft:`, the mod's own or `horizon:sky/glow|disc|streak|veil` textures, angular size, tint, translucent or emissive, drift, spin, lifetime and fades animated by the game), at most 20 calls a second. API level 34: `define-post-profile(keys)` and `set-post-keys(profile, keys)`: post keys by day time (exposure, bloom intensity and threshold, shadow strength and softness, saturation) mixed like fog, only scaling within the player's Bloom and Shadows settings ([api-expansion-d.md](api-expansion-d.md)). **Experimental:** `experimental = ["atmosphere"]` |
| `client-render-stages` | `client-render-stages` | API level 85, client mods: subscribe to named engine render stages (`sky`, `terrain`, `entities`, `world`, `hand`, `camera`) for dirty-stage `client-render-stages-events.frame` callbacks, keep world-space shape layers per stage (lines, box outlines, filled boxes, beams and text, drawn in the world pass at that stage) and camera-pass layers (fills, quads, sprites, items and text over the world and hand, under the HUD), with per-stage and per-mod layer/shape budgets. **Experimental:** `experimental = ["client-render-stages"]` |
| `client-render-pipeline` | `client-render-pipeline` | API level 94, client mods. [Render pipeline callbacks](#api-level-94-client-render-pipeline-callbacks) for frame setup, viewport, debug renderers, previews, custom geometry, main target, section uploads, reloads, commands and first-person hands. **Experimental:** `experimental = ["client-render-pipeline"]` |
| `client-extras` | `client-extras` | API level 103, client mods: F3 debug screen entries and the backdrop of the loading screen into a dimension. **Experimental:** `experimental = ["client-extras"]` |
| `server-player-extra` | `server-player-extra` | API level 104, server mods: observe furnace and smithing results taken by players, entity tracking, player clones, level changes and player save/load; veto game mode changes, experience orb pickups and experience point changes. **Experimental:** `experimental = ["server-player-extra"]` |
| `server-world-extra` | `server-world-extra` | API level 106, server mods: explosion start, fluid block placement, portal spawn, level load and unload, potential spawns and potion brew pre. **Experimental:** `experimental = ["server-world-extra"]` |
| `client-screen-input` | `client-screen-input` | API level 108, client mods: hear and cancel the keys, typing, mouse presses, releases, drags and scrolls of vanilla screens, the attack, use and pick interaction keys, and hide HUD layers. **Experimental:** `experimental = ["client-screen-input"]` |
| `server-data-sync` | `server-data-sync` | API level 109, server mods: datapack sync to a player, data map type registration, chat message decoration and updated tags. API level 120 `server-data-maps`: read the registered data maps. **Experimental:** `experimental = ["server-data-sync"]` |
| `server-bags` | `server-bags` | API level 125, server mods: open the bag items players carry and move items between them, the inventory, containers and the ground. **Experimental**. |
| `server-block-actions` | `server-block-actions` | API level 121, server mods: refuse farmland trampling, and refuse or change what axes, shovels and hoes do to blocks. **Experimental:** `experimental = ["server-block-actions"]` |
| `server-entity-control` | `server-entity-control` | API level 122, server mods: hurt, burn and strike any mob for a player, read player state, foods eaten and dropped items, push items, and keep attribute modifiers, enchantment levels and extra invulnerability on players. **Experimental:** `experimental = ["server-entity-control"]` |
| `client-fx` | `client-fx` | API level 76 and 84, client mods: `register-particle`, `spawn-particle`: the mod's own particle kinds on loaded sprite sets of its pack; `register-sound`, `play-sound`, `set-ambient`: its own `sounds.json` events and one looping ambient layer; API 84 `register-particle-renderer`: host-owned particle rendering (bounded velocity, gravity, friction, lifetime, size/alpha curves, animation and full-bright light) applied by the game's engine with no guest code per particle; `set-mixer`: per-category sound gain multipliers 0..2 over the player's volume options (empty list clears; first running mod in load order wins). **Experimental:** `experimental = ["client-fx"]` |
| `http` | `http` | API level 57, 67 and 82, client mods: `get(url, max-age-seconds)` fetches a page from a host the manifest lists in `http-hosts` (up to 16 public DNS names), answered through `http-events.response`. API 67 `fetch(request, max-age-seconds)` adds bounded GET/POST/PUT and streams successful bodies through `http-chunk-events.chunk`; `read(id, offset, len)` reads a slice inside the callback. API 82 `send(request, max-age-seconds)` adds arbitrary HTTP token methods (except CONNECT), up to 64 validated headers (Host/Content-Length/Accept-Encoding checked, hop-by-hop refused, Authorization/Cookie/User-Agent sent), bounded redirects that stay on declared HTTPS hosts and strip credentials across hosts, and host-controlled rustls options (extra DER roots, client certificate/key and minimum TLS version; verification cannot be disabled). Experimental: `experimental = ["http"]`. A changed `http-hosts` list turns the mod off until the player turns it on again (see below). |
| `input` | `input` | `claim-items(ids)`: the use button on those items is the mod's (`use-start`, `use-stop` with the ticks held; the game doesn't place, eat or swing); `register-key(name, label, key)`: up to 16 keys (`key.keyboard.r`), heard while playing as `key-down` / `key-up` (the game's own mapping on that key still runs; a screen opening lets held keys up), mouse buttons as `key.mouse.4`. The player rebinds them on the mod's page in Options > Mods, where the game lists them first as Key Binds rows (click, then press a key or mouse button; Esc binds none), even for a mod without `ui`; the choice is kept in `horizon-mods.txt` (`key.<mod>.<name>:key.keyboard.z`) and wins over `register-key`'s default; `claim-wheel(on)`: the wheel's steps become `wheel` events and the hotbar doesn't move (the one input a mod takes from the game; a mod's keys never do); `held()`; `mapping(name)`: a movement or click mapping's key label and whether it is held; `clicks-per-second()`; `poll()` returns the events, at most 256 kept. API level 27: `set-aim-assist(config)` enables controller/touch aim assistance; `look-device()` reports the last look device (below). API level 55: `held-details()` returns the full main-hand stack, tooltip and components. **Experimental:** `experimental = ["input"]` |
| `recipes` | `recipes` | `items()`: every item in the registry's order, with its name in the player's language and its tags; `all()`: every recipe (crafting, smelting, blasting, smoking, campfire, stonecutting, smithing, brewing), its slots as the stacks that fit each, its results, cooking time and experience, and the recipe book's id for it; `known()`: the book ids the player's recipe book holds; `place(book-id, all)`: the recipe book's click on a recipe, in the open inventory, crafting table, furnace, blast furnace or smoker (refused for a recipe the player's book doesn't hold, as vanilla's server refuses it); `give(stack)`: in creative mode, the stack into the player's inventory, as from the creative inventory. The recipes are the world's in single player and on Horizon's servers, vanilla 26.3's on any other server (a client is sent no others), while `known` follows that server's book. The game makes the tables once, when a mod first reads them. `browser-ext.item-facts` reads furnace burn ticks, compost chance and anvil repair materials; `browser-ext.other-recipes` reads custom recipe files; `browser-ext.recipe-count` and `browser-ext.recipes-page(start, count)` count and page through `recipes.all` (up to 2048 per call) when a full query would exceed frame fuel. These browser extensions are level 19 and need only `recipes`. API level 35 adds `browser-ext.items-page(start, count)`, which pages `recipes.items` in the same registry order and with the same 2048-item cap, including for staged resume/reload. **Experimental:** `experimental = ["recipes"]` |

API level **35** is additive and client-only: nearby entities, nutrition and vanilla HUD bounds.
See [Phase E](api-expansion-e.md) for records, limits, error behavior, snapshot timing and the
[HUD demo](../mods/official/hud-demo/README.md). Older functions and callbacks retain their signatures.

| Hook (export) | When |
|---|---|
| `init() -> result<registration, string>` | once, after loading; an error keeps the mod off and is shown |
| `tick(tick)` | each game tick while in a world (20 per second) |
| `frame(seconds)` | each rendered frame |
| `command(name, args) -> result<option<string>, string>` | `/name args` typed in chat, for a command the mod registered |
| `chat(text)` | each chat line the player receives, as plain text |

Commands: vanilla's command names win. A mod asking for `/give` does not get
it (logged), and two mods cannot share a name (the first one loaded keeps it).
The chat box colours and Tab-completes a mod's commands like vanilla's, for
every player whatever their permission level, and takes any text after the
name (the mod reads it as `args`; API 0.1 has no way to declare argument types).

### API 68 server block ticks (experimental)

`server-block-ticks` is an additive, server-only experimental capability. A mod watches up to 64 exact block ids or namespace wildcards (`watch`), selects scheduled/ticked, neighbour and random families (`subscribe`), and receives `scheduled`, `random`, `neighbour` and `ticked` callbacks with those exact arguments through the optional `server-block-ticks-events` export. Delivery is capped at 32 callbacks per mod per tick across all four families. `reschedule(pos, delay)` asks the real vanilla scheduler to run an existing pending block tick earlier: delay must be 1..=72000, the position must have a pending tick in the same dimension, and a request can only shorten it (never create, lengthen or move one later); at most 64 calls per tick and 256 queued requests per mod apply. Requests are applied to the real scheduler after callbacks return and forwarded to another dimension are dropped. A trap or budget overrun discards that call's output and pending rescheduling requests and stops the mod; other mods keep receiving events. Mods built before API 68 still load unchanged. Add `server-block-ticks` to both `capabilities` and `experimental`.

### Server APIs added for Afterlight ports (API 39–43)

These experimental, capability-gated interfaces are available to server mods:

| Capability | What it provides |
|---|---|
| `energy` (API 39, API 44 transfer) | Host-saved shared energy storage on content blocks, with bounded deferred insert/extract and atomic transfer operations. Fresh blocks report an empty store so capacity can be initialized once. This is an energy contract, not a fluid API or automatic compatibility layer for Fabric energy mods. |
| `lookup` (API 39) | A directory of which mod provides a named API for a block, item or entity. It does not dynamically invoke providers. |
| `server-hooks` lifecycle (API 40) | Opt-in server tick start/end, player respawn, and before/after save callbacks. |
| `entity-ai` (API 78) | Custom server-side entity classes cloned from loaded mob templates, with size, category, combat stats and ordered per-tick AI goals; see API level 78 below. |
| `registries-edit` (API 79) | Runtime registry id registration and tag membership edits layered over the game's loaded registries, visible to `registries-read` and mod-visible tag caches; see API level 79 below. |
| machine hooks (API 41/44) | Opt-in tick callbacks for watched content blocks with or without containers; exact ids match blocks with state properties, and the 32-calls-per-tick cap rotates fairly. |
| `attachments` (API 41) | Host-managed private bytes attached to entity, chunk, world and block identifiers, saved beside that mod's storage. |
| `net` (API 42) | Registered, bounded cross-mod messages on a Horizon server, delivered on the next tick. This is separate from `channel`, which connects a mod's own client and server halves. |
| `worldgen` (API 43/71/86) | Deterministic structure sites for newly generated chunks, newly generated chunk queries (API 71), and world-owned registration of biomes, configured features, placed features, dimensions and dimension types (API 85) saved with the world and loaded into the generator's registries. Mods still place structures with the existing structure API. |

These additions extend the existing API 0.3 server mod surface; they do not run Fabric/NeoForge Java code or expose arbitrary Minecraft internals.

There is no file, socket, process or raw-input interface, on purpose.

## Choosing the runtime

| Option | Sandbox | One file for all OSes | Typed API | Cost | Verdict |
|---|---|---|---|---|---|
| **wasmtime + component model** | yes: memory, fuel, no imports but ours | yes | WIT → Rust on both sides | 85 ns per empty hook call; 50 ms to compile a 64 KB mod on load | **chosen** |
| wasmtime, core modules with a hand ABI | yes | yes | no: pointers and lengths by hand | a few ns less per call | not worth the fragile ABI |
| wasmi (interpreter) | yes | yes | no components | no compile time, execution ~10-50x slower than cranelift code | kept in mind for a platform without JIT |
| Lua (mlua) or another script | partial (strip the stdlib, hope) | yes | no | fast to write | not Rust; weak sandbox |
| native `cdylib` plugins | none | no: per OS and arch, unstable Rust ABI | yes | none | unsafe for players |
| an embedded JVM | none per mod | yes | Java | 100+ MB, seconds of startup | see the research |

wasmtime 48 is a long-term-support line (security fixes until August 2028)
and needs Rust 1.95. It reads WebAssembly with the same wasm-tools release
(0.254) as the `wit-component` that packs mods and the SDK's `wit-bindgen`, so
the build carries one copy of them. Only its `runtime`, `cranelift`,
`component-model`, `std` and `pulley` features are on: no WASI, no async, no GC
proposal, no profiling. Its cranelift backend generates native code for x86-64
and ARM64 on Windows, macOS and Linux, which is why one `.hmod` serves them
all.

The game links it only with its `mods` feature: every release build turns it
on (`release.yml`), and a build from source needs
`cargo build --release -p horizon-client --features mods` to run code mods.
Without it (the tests and probes) wasmtime and cranelift aren't built, a
quarter of a clean build; content mods still load, and the game logs why the
code mods don't start.

### Native code or Pulley

WebAssembly mods normally run as Cranelift machine code on desktop. On iOS,
`auto` uses native code only when `csops` reports the process's `CS_DEBUGGED`
flag (for example after enabling JIT with StikDebug in LiveContainer).
Otherwise it uses the Pulley interpreter. A failed flag query means no JIT.
Both iOS engines use explicit bounds checks, no signal-based traps, and no
memory reservation or guard region.

Set `HORIZON_MODS_ENGINE=auto|native|pulley` before starting the game (`auto`
is the default). `pulley` selects the interpreter on every platform, useful
for timing comparisons without rebuilding. `native` attempts machine code
even without the iOS flag, for testing. Unknown values warn and use `auto`.
The `force-pulley` build feature changes the `auto` default to Pulley;
an explicit environment override takes precedence.

If native engine creation, linker setup, or compilation of the first code
mod fails, Horizon warns with the reason and rebuilds the engine and linker
once for Pulley. A Pulley failure is reported as a mod error. The finalized
engine is shared by live client/server mods and retained across dev-mod reloads;
later compilation errors fail that mod without switching engines. Dropping the
last `Mods` releases the engine and joins its epoch ticker; the backend selection
remains finalized for the process. Look for the startup line:
`Horizon: mods run on <native|pulley>, limit <epoch|fuel>`. Changing the engine
override or enabling JIT after selection requires restarting the game. Native code still depends on
wasmtime being allowed to map executable memory on that iOS installation.

### Performance

Measured on the Mac mini (M4 Pro), release build, `cargo test -p
horizon-mods --features runtime,pack --release --test sandbox -- --ignored --nocapture`:

| | per call |
|---|---|
| tick with no mod loaded | 1.2 ns (one check) |
| empty `tick` hook (call into the sandbox and back, fuel on) | 85.5 ns |
| empty `frame` hook | 87.5 ns |
| coords-hud's `tick` (reads the player and clock, formats 3 lines, compares) | 2.3 µs |
| loading coords-hud (read, compile with cranelift, instantiate, `init`) | 50 ms, once |

In the game, same world and view, `horizon-ctl bench 10` three times each
(4 other sessions shared the machine, so the tails are noisy; the median is
the stable figure):

| | median frame | mean FPS |
|---|---|---|
| no `mods` folder | 2.62-2.71 ms | 149-163 |
| coords-hud on | 2.72-2.78 ms | 151-254 |

At 20 ticks per second coords-hud costs 46 µs per second of game time: well
under 0.01 ms per frame. The frame-time medians differ by less than the
run-to-run spread.

**Budgets.** `HORIZON_MODS_LIMIT=epoch|fuel` selects the engine's limit mode;
**fuel is the default** (every mod's budgets were sized for it), epoch is opt-in and
experimental, and unknown values warn and use fuel. In a benchmark of the real
Diorama mod on Pulley, epoch stopped the mod during its joining frames ("it took too long"):
time spent in host calls counts against an epoch deadline but costs no fuel. On the storage
terminal mod epoch was about 7% faster, in a tight loop about 12-17% slower. Both modes
work with native code, Pulley, `HORIZON_MODS_ENGINE`, and `force-pulley`.
Tests and embedders can choose explicitly with `Mods::with_limit(LimitMode::Epoch)`
or `LimitMode::Fuel`, then `load_into`.

Each call gets 2 billion work units for `init`, 50 million for `tick`,
10 million for `frame`, and 100 million for commands, chat and other events.
In epoch mode **1,000,000 work units = 1 ms**: these hard limits are about
2 s, 50 ms, 10 ms and 100 ms of elapsed wall time. Deadlines use
`max(1, units / 1_000_000)` integer ticks. One `horizon-mod-epoch` thread per
engine advances the epoch every 1 ms and is stopped and joined when the
engine's last owner drops. There is no per-block fuel accounting. Checks at
loop back-edges and function entries trap overruns through the same
“it took too long” path as fuel exhaustion; only that mod stops. Epoch ticks
are approximate: scheduling, long straight-line code and host calls can delay
a trap. Host calls cannot be preempted, but their elapsed time counts.
A slow or busy device completes less guest work within the same wall-clock
budget. Fuel mode retains the previous instruction accounting and those same
numeric limits (about one unit per WebAssembly instruction).

Fuel does not count what the host copies for a call, so the changes one mod has
queued and the game has not taken yet (blocks, orders, sounds and the rest) may
hold at most 16 MiB. The call that passes it traps and only that mod stops.

The cooperative targets are tighter: **1 ms per tick and 0.1 ms per frame**.
A mod with heavy `frame` work asks for up to 0.5 ms, or 4 ms while its own
fullscreen canvas screen is open, with `canvas.request-frame-budget`.
`canvas.work-left` still returns a normalized value, about **1,000,000 at
call start and zero when spent**; mods can keep using
`while work-left() > reserve`. Epoch mode computes the remaining work as
`max(0, deadline_ms - elapsed_ms) * 1_000_000`, preserving fractional
milliseconds (one internal work unit is one nanosecond), then normalizes it
against the soft grant as before. Frame grants use `microseconds * 1000`
internal units, so even sub-millisecond grants count down smoothly. Host time
is included once. Fuel mode measures the instruction rate on this device
and charges expensive host calls at that rate. The runtime keeps average
call time in `Entry::cost`; `last_fuel_used` reports consumed instructions in
fuel mode and elapsed work units in epoch mode, capped at the hard limit
(all of it on an overrun).

The runtime remembers the requested microseconds. `request-frame-budget`
returns the current grant: clamped to 1–500 µs normally, or 1–4000 µs while
that mod's canvas screen is open. Closing it (including Esc/Done or replacing
it with a widget screen) immediately restores the 500 µs maximum; reopening
reapplies the stored request. The next frame uses the new soft allowance in
both modes; requests never reset or extend the current hook's hard limit.
Stopping a mod discards its screen and budget. Fuel mode reserves 50,000
instructions below the frame's 10 million hard cap for the final work batch
and return. Epoch mode uses the requested wall time directly, below its
10 ms hard frame deadline. Mods should check `work-left` regularly and leave
a reserve for the final batch. `the_frame_budget_converges` exercises a
300 µs grant on native and Pulley engines (`--features force-pulley`).

Hosts can call `Mods::limit_canvas_screen_budget(true)` under thermal pressure
(for example iOS Serious/Critical) to immediately clamp open screens to
500 µs, including mods started later. Passing `false` restores stored requests
for screens still open. This fork currently has no iOS thermal governor or
client thermal-state feed, so the hook is available but not wired to one.
No WIT signatures or API levels change.

### Crash isolation

A trap (panic, out-of-bounds access, `unreachable`), exceeding a deadline, running out of fuel or
hitting the 64 MiB memory cap stops **that mod only**. The game says so in
chat (`Mod Test Guest stopped: it took too long (an endless loop?)`), marks it
on the Mods page and carries on; the other mods keep running. Host functions
clip what a mod hands back (chat lines per call, HUD lines and lengths). Tests:
`crates/horizon-mods/tests/sandbox.rs` (an endless loop, a panic and a 1 GiB
allocation, next to a healthy mod; `cargo test -p horizon-mods --features
runtime,pack`).

## Playing with mods

1. Install a mod from the launcher's Mods page ([mod-browser.md](mod-browser.md)), or put its files by hand in the
   game folder (the one holding `options.txt`): a content mod's `.hmod` (or a folder holding `horizon-mod.toml`) in
   `mods/`. Native mods go in `horizon-native-mods/`, and the launcher builds them
   ([native-mods.md](native-mods.md)).
2. Options > **Mods** lists them with what each may do ("May add blocks, items, mob effects and entity types to your
   worlds") and a switch. They start off. The choice is kept in `horizon-mods.txt` (`mod.<id>:true`).
3. A content mod's blocks, items, mob effects and entity types load once, when the game starts: restart the game after
   a switch.
4. A mod that can't load shows why, in red, on its row.

Two turned-on content mods never own the same namespace: the first by file name loads, and the other stays out with
the reason in the log.

Benchmarks (`--benchmark`) never load mods.

### Importing a modpack

On either Mods page (the startup menu's **Mods...** or **Options > Mods**), use
**Import Modpack...**. On iOS this opens the system ZIP picker. On desktop it opens the
current instance's `horizon-mods` folder: put a `.zip` there, then press its
**Import <file name>** row (the page follows the folder: a zip copied in appears within a second).

Horizon installs every `.hmod` found at any depth in that ZIP, and nothing else. It checks
each manifest, installs by mod id, and keeps the highest version when the ZIP contains
that id more than once (semantic versions, or natural ordering for other release names).
An existing mod with that id is replaced, keeping its on/off state. New mods stay off.
The import runs on a worker while the page shows progress. Its result lists the added,
replaced and skipped counts and scrollable reasons. **Turn All On** enables the imported
mods as the page's own switches do; restart the game to finish loading them (server mods
and content start with the world). **Done** returns to the list. A drop-in ZIP is deleted only after a successful
import with at least one installed mod; failures leave it available to inspect or retry.

Java modpacks cannot run in Horizon. There is a limit of 512 embedded `.hmod` entries,
2 GiB of total uncompressed `.hmod` bytes and a maximum compression ratio of 1000:1.
Archive paths never become installation paths. The control tool can also import without
removing the source: `horizon-ctl modpack-import PATH [--enable]` replies with a JSON report.

## Making a content mod

```sh
# A prebuilt binary for Linux x86_64/aarch64, macOS x86_64/arm64 or Windows x86_64 (#2120):
cargo binstall --git https://github.com/horizon-rust/horizon cargo-horizon-mod
# Or build it from source, without cargo-binstall:
cargo install --git https://github.com/horizon-rust/horizon cargo-horizon-mod
cargo horizon-mod new my-mod        # a content mod: manifest, one block with its model, loot and recipe
cd my-mod
cargo horizon-mod run               # build my-mod.hmod, then start the game with it turned on
cargo horizon-mod build             # only build: target/horizon-mod/my_mod.hmod
cargo horizon-mod check target/horizon-mod/my_mod.hmod   # the registry's checks; --json for JSON
```

- `new <path> [--name "Name"]` writes the template. `--template native [--horizon <commit>]` writes a native trait
  mod's bundle instead: `horizon-mixin.toml` (pinned to that Horizon commit, else unpinned) and an `[api]` crate with
  one hook, built with `horizon-launcher native-build <path> --trust-native-code`
  ([native-mods.md](native-mods.md#trait-mods-draft)). Any other `--template` is refused.
- `build` packs `horizon-mod.toml`, `assets/` and `data/` into `target/horizon-mod/<id>.hmod`, with the same checks
  the game makes when it reads the content. It refuses a folder with a `Cargo.toml` (code is native now) and a
  manifest without capability `registries`.
- `run` builds, then starts `horizon-client` (on `PATH`, or `--game PATH`, or `HORIZON_CLIENT`) with
  `--dev-mod target/horizon-mod/<id>.hmod`, always on. Arguments after `--` go to the game. The game reads content once
  at start, so rebuild and run again after an edit.
- `check <file>` runs what the registry runs: the file's size and SHA-256, its manifest and content, and a signature
  with `--key <public key> --signature <file>.minisig`. It reads `.hmod`, `.hnmod`, `.hpack`, resource pack `.zip`
  and `.hshader` files.
- `registry build|review|check|list|release|page` is the registry repository's CI ([api/mod-index.md](api/mod-index.md)).

### The manifest

```toml
id = "my_mod"                # [a-z0-9_]{1,64}: settings key, log name
name = "My mod"
version = "0.1.0"
description = "..."
authors = ["..."]
api = "0.2"                  # content mods
side = "both"
capabilities = ["registries"]
namespaces = []              # optional: more namespaces the mod's files use (below)
```

Unknown keys are refused, so a typo is an error, not a silently ignored permission.

### Content mods (API 0.2)

A content mod has capability `registries` and carries `assets/` and `data/` in the `.hmod`. It adds blocks and items
by declaring them in `data/<id>/horizon/block/*.json` and `data/<id>/horizon/item/*.json`, each copying a vanilla
template ([modpacks.md](modpacks.md#registries-02-data-driven-blocks-items-and-mob-effects)), and creative tabs, mob
effects, entity types and menu types (each below) in `creative_tab/`, `mob_effect/`, `entity_type/` and `menu/` beside
them. LAN and dedicated server players play with them when they run the same mods: a client whose mods add different
content is refused when it joins, with the reason.

A server that has content mods on also checks them one by one (`horizon_protocol::mod_list`, channel
`horizon:mod_list`): in the configuration phase it sends the id, version and SHA-256 of each `.hmod` with
`side = "both"`, the client answers with its own, and a client that differs is refused with the mods named: missing,
not on this server, or another version or file. Only `side = "both"` mods are compared and sent: a `client` mod (a
HUD, a minimap) never blocks a join and is never told to a server, and a `server` mod stays private to it. A manifest
with no `side` line is `client`, so a content mod meant for both halves must say `side = "both"`, or this check
ignores it. A mod run from a folder (`--dev-mod`) has no file hash and matches by version. Native mods are not in the
list yet: their manifest has no side.

A block names its template and what differs from it:

```json
{ "template": "minecraft:iron_block",
  "properties": { "hardness": 4.0, "light": 3, "sounds": "minecraft:amethyst_block" },
  "item": true }
```

`random_ticks` makes a block tick randomly whatever its template does, as vanilla's
`isRandomlyTicking(state)` does for its own blocks, so a crop, sapling or soil on a template that never
ticks still grows: `"random_ticks": true` for every state (or `false`, to stop a template that ticks), or
`{ "property": "grown", "values": ["false"] }` for the states whose own state property (declared in
`state_properties`) is one of the values. The block's native `native_random_tick` hook then fires as it does
for a vanilla block that ticks, and its sections count it.

`render_shape` says how a block is drawn whatever its template does, as vanilla's `getRenderShape`:
`"MODEL"` puts its block model in the chunk mesh, `"ENTITYBLOCK_ANIMATED"` leaves the model out for a block whose
moving parts its block entity draws every frame (a turning shaft, a machine's arm), and `"INVISIBLE"` draws nothing.
Its outline, collision, light and occlusion stay as declared: on a template that occludes (stone), the faces it
covers stay hidden unless it also sets `occludes`.

`occludes: false` makes a block occlude nothing whatever its template does, as vanilla's `noOcclusion()`: the faces
of the blocks beside it are drawn, so a thin panel or a block drawn by its block entity on a full-cube template
doesn't leave a hole in the floor under it. It is no longer a solid render either, so light passes it as it passes
leaves: dampened by 1, or not at all if its template lets skylight down. Unset or `true`, it occludes as its template
does.

A block copies its template's states. It can also declare state properties of
its own, which its template does not have — how a pipe says which sides it
connects to, or a machine whether it is running. Its states then become its
template's states times the combinations of the ones it declares, laid out as
vanilla lays out a block's states (`StateDefinition`): every property, the
template's and the declared ones, sorted by name with the first name varying
slowest, and each declared property's default value first. The order is fixed,
so ids do not move between loads, and a declared name may sort before one of
the template's (`bites` on a carved pumpkin, whose `facing` comes after it):

```json
{ "template": "minecraft:stone",
  "state_properties": {
    "facing": { "type": "enum", "values": ["north", "south", "east", "west"] },
    "lit": { "type": "boolean" } },
  "default_state": { "lit": "true" } }
```

A `boolean` is `false` and `true`, as vanilla spells them; an `enum` is a list
of values, and a name or value is lower case letters, digits and underscores.
A declared name may not be one the template already has, and `default_state`
takes one value per declared property too, so a block's default is exactly one
state of its own. Every combination has to fit in the states a world holds
(2^20), so a declaration that would not is refused when the mods load.

A block whose template is one of vanilla's signs is a sign, whatever its name: it has vanilla's sign block
entity, so the text, the editor, dye, glow ink, wax and saving all work as they do on an oak sign, and the
client draws its text. A wooden sign is two blocks and a hanging sign two more, one form per template, and the
one with the item names its wall form:

```json
{ "template": "minecraft:oak_sign", "wood_type": "ruby:elm", "wall_block": "ruby:elm_wall_sign" }
```

```json
{ "template": "minecraft:oak_wall_sign", "wood_type": "ruby:elm", "item": false }
```

The same goes for `minecraft:oak_hanging_sign` and `minecraft:oak_wall_hanging_sign`. `wall_block` is what the
sign's item places on a wall, a block of the same mod, declared in its files when the sign is; without it the
item places the template's wall sign. The wall form has no item of its own, and its sign's item is what picking
it gives. `wood_type` names the editor's background:
`ruby:elm` is `assets/ruby/textures/gui/signs/elm.png` (24x26) and `assets/ruby/textures/gui/hanging_signs/elm.png`
(16x16), and a bare name is vanilla's, such as `cherry`; without it the template's wood is used. The board is
the block's model: `minecraft:block/template_sign_rot_0` to `_rot_3` and `template_wall_sign`, and for hanging
signs `template_hanging_sign_rot_0` to `_rot_3`, `template_attached_hanging_sign_rot_0` to `_rot_3` and
`template_wall_hanging_sign`, with `all` and `particle` textures. List your blocks in vanilla's tags as well:
`minecraft:standing_signs`, `minecraft:wall_signs`, `minecraft:ceiling_hanging_signs` and
`minecraft:wall_hanging_signs`, which vanilla's other sign tags and `minecraft:mineable/axe` include. Give the
wall form a loot table of its own, or name it `<x>_wall_sign` so that it drops what `<x>_sign`'s table does.

A block can override its targeting outline with `shapes` and independently override movement
collision with `collision_shapes`. Both take the same table format. Boxes are
`[minX,minY,minZ,maxX,maxY,maxZ]` in block units (one block is 1), at most 16 per shape.
Coordinates must be finite and each minimum must not exceed its maximum. `[]` is an empty shape.

```json
{
  "template": "minecraft:stone",
  "state_properties": {
    "facing": { "type": "enum", "values": ["north", "south"] },
    "count": { "type": "enum", "values": ["1", "2"] }
  },
  "shapes": {
    "properties": ["facing", "count"],
    "values": { "north,2": [[0,0,0,1,0.5,1]] },
    "default": [[0,0,0,1,1,1]]
  },
  "collision_shapes": { "default": [] }
}
```

`properties` names an ordered tuple of template and/or declared state properties; each `values` key
lists their values in that order, separated by commas without spaces. A nonmatching tuple uses
`default`. Without `default`, every tuple must be covered. A default-only table gives every state the
same shape. The existing `{"property":"axis","values":{"x":[...],"y":[...],"z":[...]}}`
format still works; use either `property` or `properties`, not both. Unknown properties, unreachable
value tuples, malformed boxes and duplicate property names reject the mod with a load error rather
than silently ignoring a typo. Omitted `shapes` preserves the template outline (or the connecting
block's `thickness` outline). Omitted `collision_shapes` preserves the existing behavior: a declared
outline also becomes collision, otherwise the template collision is retained. An explicit collision
table can be used without an outline override, and overrides `thickness` collision too.

An item copies its template's data components, with `max_stack_size` and
`rarity` changed, and any other 26.3 component set or removed in
`components`, written as a data component patch is: `minecraft:<type>` sets
one, `!minecraft:<type>` with `{}` removes it. That is how a modded sword
gets its own damage and durability, or a tool its mining speed:

```json
{ "template": "minecraft:iron_sword",
  "components": {
    "minecraft:max_damage": 900,
    "minecraft:attribute_modifiers": [{ "type": "minecraft:attack_damage",
      "id": "minecraft:base_attack_damage", "amount": 7.0,
      "operation": "add_value", "slot": "mainhand" }],
    "!minecraft:repairable": {} } }
```

Native mods can register component types before content loads. A content item
can set a registered type with a JSON value, such as `"sample:charge": {"charge": 42}`.
JSON values become NBT values. Values must fit the network NBT limits and
round-trip through saved NBT; negative zero is not supported. A key such as
`"!sample:charge": {}` removes the template's default. Unknown types fail when Horizon builds the content root;
`cargo horizon-mod check` cannot check native registrations.

`crafting_remainder` names what the item leaves in the crafting grid when a
recipe uses it, as a milk bucket leaves a bucket (vanilla's
`Item.Properties.craftRemainder`, not a data component): a vanilla item or
one of the mod's own, refused at load otherwise. It holds on the crafting
table, the inventory grid, the crafter and as furnace fuel (the last of the stack leaves it in
the fuel slot, a stack with more left drops it), not yet in a brewing stand. What the item leaves once eaten
or drunk is the `minecraft:use_remainder` component instead:

```json
{ "template": "minecraft:mushroom_stew", "crafting_remainder": "minecraft:bowl" }
```

A block's item takes the same `components`, over the components of its
template block's item; a block with `"item": false` can't have them. Block files
have no `max_stack_size` or `rarity` keys, so those two go in `components` here
(an integer 1 to 99, and one of `common`, `uncommon`, `rare`, `epic`):

```json
{ "template": "minecraft:iron_block",
  "components": {
    "minecraft:max_stack_size": 16,
    "minecraft:damage_resistant": { "types": "#minecraft:is_fire" } } }
```

A block that joins its neighbours in six directions (a cable, a pipe) copies
`minecraft:chorus_plant`, vanilla's `PipeBlock`, and names the block tag it
connects to besides itself:

```json
{ "template": "minecraft:chorus_plant", "connects_to": "#mymod:cable_connects" }
```

It keeps the chorus plant's six sides but none of its rules: it needs no
support, and each side is joined when the block there is the same block or in
the tag, on placement and whenever that neighbour changes. Its shapes are the
chorus plant's (10 pixels across) unless it sets `"thickness"`, 2 to 14
pixels: its outline and collision are then built as `PipeBlock` builds its
own, a core and an arm to each joined side.

A mod's creative inventory tabs are `data/<id>/horizon/creative_tab/*.json`:
a title, the item on the tab's button, and its items in order (items the game
doesn't have are left out):

```json
{ "title": "Ruby", "icon": "ruby:ruby", "items": ["ruby:ruby", "ruby:ruby_block"] }
```

They come after vanilla's tabs, ten to a page as NeoForge pages them; the
buttons above the inventory turn the pages. The title is a lang key or English
text: `"title": "itemGroup.ruby"` uses that key from the mod's lang files, and a
lang file's `itemGroup.<mod id>.<file name>` (`creative_tab/gems.json` →
`itemGroup.ruby.gems`) translates any title. A mod's items join the search tab
under their names.

A component type no vanilla item has is refused, so a misspelt one fails
the load instead of doing nothing. Behaviour the game ties to a vanilla
item's id doesn't come along yet: a copy of the trident doesn't throw
([#3305](https://github.com/horizon-rust/horizon/issues/3305)).

A mod effect is declared in `data/<id>/horizon/mob_effect/<name>.json` with what vanilla's `MobEffect` takes: its
category (`beneficial`, `harmful` or `neutral`) and its RGB colour (0 to `0xFFFFFF`), which its particles take:

```json
{ "category": "harmful", "color": 9154528 }
```

It is the effect `<id>:<name>`: `/effect give @s ruby:glow 30` gives it, saves and mobs keep it, and it reaches LAN and
dedicated server players who run the same mods (its network id follows vanilla's). Its name is the translation
`effect.<id>.<name>` from the mod's `assets/<id>/lang/`, its icon `assets/<id>/textures/mob_effect/<name>.png` (18x18,
as vanilla's; without one it draws as the missing texture). It does nothing on its own yet: no tick behaviour and no
attribute modifiers. A world opened without the mod drops the effect from its players and mobs. Clients join a server
only with the same mods' effects, as with its blocks.

A mod entity type is declared in `data/<id>/horizon/entity_type/<name>.json`. It copies a vanilla type:
`minecraft:snowball`, a thrown item projectile, or a living mob (below). A thrown type's `item` is one of the mod's own
items (one type per item), and `damage` (0 by default) is what a hit deals to anything it hits, as `thrown` damage from
the thrower (the snowball's 3 to blazes is not copied):

```json
{ "template": "minecraft:snowball", "item": "ruby:ember", "damage": 2.0 }
```

It is the entity type `<id>:<name>`, with its network id after vanilla's. Using its item throws it as a snowball is
thrown: same speed, spread, sound and cooldown, and one item used outside creative. It flies as a snowball, breaks on
what it hits with its item's crumbs, and is drawn as its item's model (`ThrownItemRenderer`). Its name is the translation
`entity.<id>.<name>`. It works in single player and on LAN with the same mods. Dedicated servers share that code,
untested so far. Clients join a server only with the same mods' entity types, as with its blocks. It is saved with its
chunk, `/summon <id>:<name>` makes one, and it has its template's row in `entity-types.json`, with `template` naming
it. A world opened without the
mod keeps the saved ones as they are, frozen in place. Not yet: a dispenser doesn't throw it, and a vanilla client on a
server with it may be disconnected when one spawns.

A living type copies a mob, `minecraft:zombie`, `minecraft:villager` or `minecraft:wandering_trader`, the way NeoForge's
`EntityType.Builder.of(Zombie::new, ...)` makes a type of a vanilla class. The wandering trader is the neutral one whose
behaviour is all goals, so a native mod's [`register_goals`](native-mods.md#mob-goals) can replace all of it (a citizen,
a guard, an NPC); its trades on a right click are still a wandering trader's until a native mod answers the
interaction (`native_interact_entity`). A villager's behaviour is its brain, which stays. It has no `item` or `damage`. `attributes`
sets default attribute values that differ from its template's (`EntityAttributeCreationEvent`), by attribute id, and
only for attributes the template has; one it lacks stops the content root's build:

```json
{ "template": "minecraft:zombie", "attributes": { "minecraft:max_health": 40.0, "minecraft:movement_speed": 0.3 } }
```

It is a mob of its template's class under its own id, `<id>:<name>`: the template's size, model, texture, sounds and
behaviour, with its own attributes. It saves what its template's class saves under its own id (a zombie's `IsBaby`,
`CanBreakDoors` and conversion times) and loads back as itself. Its entity data is its template's class's. Its loot
table is its own, `<id>:entities/<name>` (vanilla's `EntityType.getDefaultLootTable`). It is not in vanilla's entity type
tags (`#minecraft:undead`, `#minecraft:zombies`...) unless the mod adds it. Its row in `entity-types.json` is its
template's, with `template` added and its attributes in place of the template's. Unit tests check all this; it has
not yet been tried in a running game. Not yet as data: its own model or texture (a native mod draws one with
`native_mob_submit`) and its own goals (a native mod gives it them with
[`register_goals`](native-mods.md#mob-goals)).

#### Menu types

A mod menu type (vanilla's `MenuType`) is declared in `data/<id>/horizon/menu/<name>.json`: its container's slot count
(1 to 256), the data slots its menu syncs (`ContainerData`, 0 to 256, 0 by default), and the slots players only take
from (`results`, as a furnace's result slot):

```json
{ "slots": 9, "data_slots": 2, "results": [7, 8] }
```

It is the menu type `<id>:<name>`, with its network id after vanilla's. A mod block's container opens it when its
`menu` names it with as many slots ([native-mods.md](native-mods.md), `native_block_entity_container`). The menu holds
its slots, then the player's 36. A shift-click from the inventory goes to the first slots with room, never a result
slot, and one on the container goes to the inventory, as a chest's does. `results` fence players only: hoppers follow the
container's faces and `inputs`, so leave result slots out of `inputs`. The data slots are the block entity's `data`
(16-bit on the network, as vanilla's), all sent when it opens, then each change. A Horizon client shows it through the
mod's own screen (`native_screen`); without one it closes again. Clients join a server only with the same mods' menu
types, as with its blocks, and a client that isn't Horizon's is never sent one: the block opens nothing for it. Its
clicks run on the server's vanilla menu engine (`menu::Kind::Mod`), shift-clicks routed as `ChestMenu`'s, and a native
mod can decide what a slot takes in code with `native_menu_slot_rules` ([native-mods.md](native-mods.md#menu-slot-rules)).
A native mod can hand the screen bytes of its own when the block opens it
([native-mods.md](native-mods.md#menu-extra-data)). Not yet: declared per-slot rules beyond `results`, hooks for
shift-click routing and `stillValid`, and client prediction of its clicks.

#### Namespaces and limits

The fence: files go in the mod's own namespaces (`assets/<id>/`,
`data/<id>/`, and those its manifest lists), plus additions to vanilla tags
(`data/minecraft/tags/`), to the convention tags NeoForge and Fabric mods
share (`data/c/tags/`), and sources added to vanilla's atlases
(`assets/minecraft/atlases/`), which follow vanilla's own as a reload appends them.
Templates and `sounds` name vanilla blocks; unknown keys are refused.

Some Java mods ship their files under other names than their mod id (Towns and Towers, mod id `t_and_t`, under
`kaisyn` and `towns_and_towers`). A content mod lists those in its manifest:

```toml
id = "t_and_t"
api = "0.2"
capabilities = ["registries"]
namespaces = ["kaisyn", "towns_and_towers"]
```

A listed namespace is the mod's as its id is: its `assets/` and `data/` files load, and the game reads its tags,
recipes, names and loot. Blocks, items, creative tabs, mob effects, entity types and menu types are declared in
`data/<id>/horizon/` only. `minecraft`, `c` and
`horizon` cannot be listed. Two mods that are on may not own the same namespace (one's id or listed namespace being
the other's): the game keeps the first in load order and leaves the other's content out, with "mods A and B both use
the namespace N; turn one of them off" in the log. Paths use vanilla's resource characters, at most 65,536 files, 16
MiB each and 512 MiB in all. A mod whose content is refused is left out, with the reason in the log. The game reads
this content into its block and item tables (`horizon_client::mod_content`, [modpacks.md](modpacks.md)). A tag entry
naming an id nobody registers (a block a port left out, another mod's item) is dropped, so the rest of the tag still
loads; vanilla would drop the whole tag.

Tags merge as a data pack's do. Every mod's file for one tag (vanilla's `data/minecraft/tags/`, the convention
`data/c/tags/`, or another mod's) adds its values after vanilla's and the mods' before it, in load order. A file with
`"replace": true` first drops what came before it, vanilla's entries and the earlier mods', and the mods after it
still add theirs, as a higher data pack does. Since the result depends on load order, the game says so in the log:
"mod towns replaces data/minecraft/tags/worldgen/biome/has_structure/village_plains.json: vanilla's entries and those
of adds are left out, ...". Tags are the only `minecraft` files a mod may hold: its other content stays in its own
namespaces.

### Data packs in a mod

A mod can ship whole world data packs, for the worldgen a content mod may not touch. It lists them in
`horizon-mod.toml` and keeps each one as a folder under `datapacks/`. A mod may hold nothing but data packs: it
needs no code and no capability.

```toml
api = "0.2"
datapacks = ["upheaval_normal", "upheaval_extreme"]
```

Each `datapacks/<name>/` holds `pack.mcmeta` (with a `pack` object), optionally `pack.png`, and `data/<namespace>/...`
files ending in `.json`, `.mcfunction` or `.nbt`. Nothing else is accepted: no `assets/`, no code, no archives.
Names are `[a-z0-9_]{1,64}` in the manifest, at most 16 per mod, `api = "0.2"` is required, and path parts use
`[a-z0-9_.-]` with no `.`, `..`, backslash or symbolic link. A file may be up to 16 MiB, and all packs together up to
65536 files and 128 MiB. A `datapacks/` folder whose pack is not listed is refused.

The `minecraft` namespace is allowed here, so a pack may change noise, density functions, noise settings and
dimension types, which the content fence above refuses a mod. That is safe because the player opts in per world:
Create World > Data Packs lists each pack of a mod that is on, switched off, as "name (mod)". When the player picks
one, the game copies it into `<world>/datapacks/mod.<mod>.<pack>/` and enables it as `file/mod.<mod>.<pack>`. From
then on it is an ordinary world pack: it keeps working if the mod is removed, and `/datapack` and Re-Create World
treat it like any other. Packs are not offered for a world that already exists.

**Older builds reject unknown manifest fields**, including `datapacks`: a mod that lists them needs a Horizon with
mod data packs and refuses to load on older ones. This changes no API level (it stays 32) and adds no capability,
since the packs are data and the player picks them per world.

Damage types use vanilla files at `data/<namespace>/damage_type/<name>.json`,
with required `message_id`, `scaling` and `exhaustion` fields, plus optional
`effects` and `death_message_type`. Resource-root files and enabled world packs
load when a world opens; an invalid definition refuses that load. Definitions
remain frozen for that world session. `/reload` rebuilds
`tags/damage_type/` against those definitions, so disabling a pack removes its
tag additions but keeps its registered types until the world is reopened.
Player damage, damage predicates and synchronized damage tags use that same
world snapshot; local catalog indices and network registry IDs are separate.

A mod adds to structure sets, template pools and processor lists that are not its own (vanilla's villages, another
mod's houses) with a set, pool or processor list file in its own namespace holding `horizon:add_to`, a key vanilla data
never has. Its entries are appended to each set, pool or list named, after every mod's own files, by
`horizon:priority` (lower first, 1000 when it has none), then in mod and file order; the file is no set, pool or list
itself. A name nobody defines is skipped.

```json
{ "horizon:add_to": "minecraft:villages",
  "structures": [ { "structure": "mymod:village_beach", "weight": 10 } ] }
```

A pool addition holds `"elements"` as a pool does, a processor list addition `"processors"`. This is what
Lithostitched's `add_structure_set_entries`, `add_template_pool_elements` and `add_processor_list_processors` modifiers
do on NeoForge and Fabric, and `horizon-port-pack carry` writes the last two from those.

A jigsaw piece from a mod's own template (any namespace but `minecraft`) has its connecting blocks joined up after it
is placed: fences, glass panes, iron bars and other cross-collision blocks, walls, fence gates and stairs take their
sides (stairs their shape) from the blocks beside them, as when a player places them, so a generator need not write
`north`/`east`/... or `shape` itself. Only neighbours inside the chunk being decorated count; a side facing another
chunk keeps the template's value, so a fence on a chunk edge should still carry its outward connection. Vanilla's
pieces keep their saved shapes, as in vanilla (`SinglePoolElement` places with a known shape).

A mod's own configured and placed features (`data/<ns>/worldgen/configured_feature/`, `placed_feature/`) and mob spawn
changes reach biomes it does not own (vanilla's) through NeoForge's biome modifiers, files in
`data/<ns>/neoforge/biome_modifier/` (older Forge mods: `data/<ns>/forge/biome_modifier/`, `forge:` types).
`add_features` appends its `features` to one generation `step` of every biome in `biomes`; `remove_features` takes them
out of its `steps` (every step when it lists none); `add_spawns` appends its `spawners` (one `{ "type", "weight",
"minCount", "maxCount" }` object or a list of them) to each entity type's category in
`minecraft:gameplay/natural_mob_spawns`, turning `minCount` and `maxCount` into 26.3's `count`; `remove_spawns` takes its
`entity_types` out of every category; `add_spawn_costs` sets `spawn_costs` (`{ "energy_budget", "charge" }`) for its
`entity_types`, and `remove_spawn_costs` removes them; `none` does nothing. `biomes`, `features` and `entity_types` are
an id, a `#tag`, a list of ids, or NeoForge's `any`, `or`, `and` or `not`. Every addition comes before every removal,
each in mod and file order, and a feature already in the step is not added twice.

```json
{ "type": "neoforge:add_features", "biomes": "#minecraft:is_overworld",
  "features": "zinc:ore_zinc", "step": "underground_ores" }
```

The modifiers rewrite the biomes when the content root builds (content mods' own biomes, `data/<ns>/worldgen/biome/`,
included: a modifier's `biomes` can name them or a tag holding them), and the generator orders every biome's features as
vanilla's `FeatureSorter` does, so an added feature takes its place in that order (its random seed follows from it). A
biome no modifier names keeps its text, and a world without mods keeps vanilla's biomes byte for byte. A modifier
naming a biome, biome tag, feature, feature tag, entity type or entity type tag the game doesn't have (another mod's, a
`#c:` convention tag), or of a type not read yet (`add_carvers`, climate, a mod's own serializer), is skipped with a
warning naming the mod and file, as NeoForge skips what it can't resolve; the mods still load. A malformed modifier of a
type that is read (an unknown step, a missing field, `minCount > maxCount`) stops the build, and the game starts without
content mods ("content mods not loaded: ..." in the log). Feature tags are vanilla's for now (`#tag` in `features`
doesn't read a mod's `placed_feature` tags yet); a world's data pack that replaces a biome replaces the mods' changes to
it too.

A mod's loot reaches tables it does not own (chests, mobs, archaeology, blocks, gameplay) through loot modifiers, files in
`data/<ns>/loot_modifiers/`. `neoforge:add_table` rolls its `table` besides the original, as NeoForge's does;
`horizon:replace_with_table` rolls its `table` instead of the whole original when its conditions hold (archaeology, which
gives one stack). The table changed is the `loot_table_id` of the one `neoforge:loot_table_id` condition; the other
conditions are any the loot engine reads (`minecraft:random_chance`, `minecraft:killed_by_player`, ...), under `conditions`
or 26.3's `condition`:

```json
{ "type": "horizon:replace_with_table", "priority": 500,
  "conditions": [
    { "condition": "neoforge:loot_table_id", "loot_table_id": "minecraft:archaeology/desert_well" },
    { "condition": "minecraft:random_chance", "chance": 0.1 } ],
  "table": "mymod:inject/desert_well" }
```

They rewrite the tables when the content root builds, lower `priority` first (1000 by default), then in mod and file
order. A modifier of another type, with a mod's own condition, or naming a table nobody has is skipped with a warning. The
tables a mod ships must be in 26.3's shape (`condition`, `modifier`, `type`): older `conditions` and `functions` inside a
loot table are not read by the chest and mob engine, so the loot would drop always and unchanged. `horizon-port-pack carry`
converts both folders. A world data pack that replaces a table replaces the mods' changes to it too. To add an item's
chance from code, or while a world runs, use `loot-tables.set-table-edit`.

A structure's template may be a feature: `minecraft:template` (a weighted list of the mod's `.nbt` templates) places one
with its block entities, loot tables and entities, the mod's own mobs included.
Placements are 26.3's: `minecraft:random_offset` is now `minecraft:offset` (`x`, `y`, `z`), and a placed feature with an
unknown placement type places nothing.

A pool element may be one of Lithostitched's: `lithostitched:limited` (`delegate`, `limit`, `min_depth`) places its
`delegate` at most `limit` times in one structure start, and `lithostitched:guaranteed` (`delegate`, `count`,
`min_depth`) is tried before its pool's other elements at each jigsaw that reaches that pool (as target or fallback)
until `count` are placed. Neither goes below a piece shallower than `min_depth` (the start is at depth 0).

A structure (and any of its pool elements, in place of the structure's) may hold
`horizon:enhanced_terrain_adaptation`: MoogsStructureLib's terrain kernel, which carves or buries terrain around the
pieces on top of vanilla's `terrain_adaptation`. `kernel_size` and `kernel_distance` shape the kernel; `top` and
`bottom` (`carve`, `bury` or `none`) act above and below a piece's floor; `bottom_offset`, `padding` (`x`, `top`,
`bottom`, `z`) and MoogsStructureLib's `band` (`bottom`, `top`, `piece_heights`) move the box it measures from. On a
structure, `rigid_junctions` adds rigid pieces' junctions as well and `inflate` grows the start's box by the kernel
radius. `kernel_size` 0 is none.

```json
{ "horizon:enhanced_terrain_adaptation": { "kernel_size": 24, "kernel_distance": 24,
    "top": "carve", "bottom": "none", "rigid_junctions": true, "inflate": true } }
```

## Native mods

Behaviour that needs code (a new key, a HUD, a tool that changes how mining works) is a native mod. It is a bundle of
a `horizon-mixin.toml` and a few `.rs` helpers that hook into named functions of the game. Start from
[horizon-native-mod-template](https://github.com/horizon-rust/horizon-native-mod-template). How the launcher builds
one, what it pins and why it is not sandboxed: [native-mods.md](native-mods.md).

| Interface | Capability | Functions |
|---|---|---|
| `log` | always | as for client mods: in the server's `logs/latest.log` (the integrated server's is the game's) as `[mod <id>]` |
| `storage` | `storage` | as for client mods, in the server's `mods/` |
| `players` | `players` | `online()`: id, name, position, dimension, game mode, health of each player on; `tell(id, text)`, `broadcast(text)`: system messages after the mod's name, 8 per call; API level 26: `teleport(player, target)`, `permission-level(player)` (below) |
| `world` | `world` | `get-block(dimension, x, y, z)`: the state in a loaded chunk, `minecraft:oak_log[axis=y]`; `heightmap(dimension, x, z)` (API level 32): a loaded chunk's 256 OCEAN_FLOOR heights, using chunk coordinates, indexed `local_z * 16 + local_x`; each is the first Y above the highest opaque block (fluids excluded, leaves included), or the column's minimum Y when empty; none for an unloaded chunk or unknown dimension; read from the live chunk, so made block changes (commands, players, earlier `set-blocks`) show at once, but this call's queued `set-blocks` show from the next call; `top-block(dimension, x, z, below-y)` (API level 36): the highest non-air block's Y at or below `below-y` in a loaded column, read from the blocks (fluids, plants and leaves count; none when unloaded or empty); `seed()` (API level 36): the world's seed as in level.dat; `get-biome(dimension, x, y, z)`: `minecraft:plains`, ...; `set-blocks(dimension, changes)`: up to 4096 per call, checked at once, made as `/setblock` makes them (neighbours, light, block entities, every player told) after the call, before that dimension's next tick |
| `entities` | `entities` (experimental) | `mobs()`: the content mods' mobs loaded on the server (id, kind, dimension, position, yaw, health, target, age, scale, animation, texture, rider, data), up to 1024; `near(dimension, at, radius)`: every mob within 64 blocks, nearest first, up to 256; `interactions()`: the last tick's right clicks on content mods' mobs (player UUID, mob id, kind, held item), in order, up to 256; `give-orders(orders)`: up to 1024 orders to content mods' mobs, checked at once, carried out before their dimension's next tick (below); `spawn(kind, dimension, at, yaw, data)`: a content mod's mob, persistent, with data on it, before that dimension's next tick, up to 64 per hook call |

| Hook (export `server-events`) | When |
|---|---|
| `init() -> result<registration, string>` | once, after loading |
| `tick(tick)` | each server tick |
| `player-joined(player)`, `player-left(player)` | `registration.joins` |
| `chat(player, text)` | `registration.chat`: each chat message a player sends |
| `command(player, name, args, values)` | `/name args` typed by a player, for a command it registered, with its arguments' values (below); `ok(some)` is that player's feedback, `err` their red error |
| `block-broken(player, pos, state)`, `block-placed(player, pos, state)` | `registration.blocks`, with the state as `minecraft:oak_log[axis=y]` |

Capabilities that act on a local player (`game-read`, `chat`, `hud`) are for
client mods; `players` is for server mods. In Rust: `impl
horizon_mod_sdk::server::ServerMod` and `export_server_mod!`; the example is
[`welcome`](../crates/horizon-mod-sdk/examples/welcome/src/lib.rs), and with
`world`, [`beacons`](../crates/horizon-mod-sdk/examples/beacons/src/lib.rs), and with
`entities`, [`mob-orders`](../crates/horizon-mod-sdk/examples/mob-orders/src/lib.rs).

**Typed commands.** Each command in `registration.commands` lists its
arguments, in order: a name and a kind, required or optional (optional ones
last). The server adds them to the command tree every player receives, after
vanilla's commands, so a player's chat box completes and colours them as it
does vanilla's (player names, coordinates, bounds); when a player sends one,
the server parses the line the way vanilla's parsers do and gives the mod the
values, by argument name, or answers with vanilla's error (`Integer must not
be more than 64, found 65`, `No player was found`) without calling the mod.

| Kind | Takes | Value | Chat box parser |
|---|---|---|---|
| `word` | one word: letters, digits, `_ - . +` | `word(string)` | `brigadier:string` (word) |
| `text` | the rest of the line, only last | `text(string)` | `brigadier:string` (greedy) |
| `integer(min, max)` | a whole number within the bounds given | `integer(s32)` | `brigadier:integer` |
| `number` | a number | `number(f64)` | `brigadier:double` |
| `boolean` | `true` or `false` | `boolean(bool)` | `brigadier:bool` |
| `player` | an online player's name, `@s` or `@p` (whoever typed it) | `player(player)` | `minecraft:entity` (one player) |
| `block-pos` | `x y z`, each a whole number, `~` or `~n` (from whoever typed it) | `block-pos(block-pos)` | `minecraft:block_pos` |

A command with no arguments takes nothing after its name. In Rust,
`Registration::command_with("beacon", [Argument::integer("height", Some(1),
Some(64)).optional()])`, read with `args.integer("height")`; `command(name)`
alone takes free text, an optional `text` argument named `args`
(`args.text()` is the line as typed either way).

**API level 10: feeding and specific players.** Capability `players` adds
`take-item(player, item, count) -> result<u32, string>` and
`give-item(player, item, count) -> result<_, string>`. Players are UUIDs;
items are registry ids (`minecraft:beef`, `ruby:scale`), validated against
vanilla and loaded content mods. Unknown items and offline players are errors.
Taking removes up to `count` by item id, main hand first, then the remaining
inventory slots, armor and off hand, and returns the actual number removed.
Creative removes nothing and reports `count`, as vanilla feeding does.
Calls share the real inventories: repeated takes, even from different mods
in the same tick, cannot consume the same item twice. Giving merges matching
plain stacks, fills empty inventory slots, and drops overflow at the player's
feet before that dimension's next tick. Each give accepts at most 100 stacks,
as `/give` does. Changed inventories are sent to their clients. These calls
work for the in-frame player and every connection on the server thread, LAN
and dedicated servers, including players in other dimensions.

`entities.interactions()` now reports `sneaking` at the click and `hand`
(`main_hand` or `off_hand`). `target(player(uuid))` chooses that online
player, even if another is nearer; normal targetability still applies.
Unknown/offline UUIDs reject the order batch; an order whose player leaves
or is in another dimension when applied is dropped. Target choices are
transient, like the existing target order. Rebuild experimental server mods
against the changed interaction and target types.

The `mob-orders` example demonstrates `/feed` (one beef for the nearest mob),
`/gift <item> <count>`, and `/attackme`. A sneak-click with a bone labels
`owner` and `tamed`; a click with beef consumes one beef with `take-item`
and heals the mob. It respects creative's free feeding.

The resource-free checker and script driver use shared inventory counts,
validate item identifier syntax, and have no slot capacity; the running game
checks registry membership, per-item stack limits and overflow drops.

**Capability `world`.** API level 9 adds read-only `game-rule(name) ->
option<string>` and `difficulty() -> string`: the server's current rule values
(`"true"`, `"false"`, or a decimal integer), and `peaceful`, `easy`, `normal`,
`hard`. Unknown rules return none. Use 26.3 names, optionally prefixed with
`minecraft:`; `mobGriefing` also reads `mob_griefing`. They are refreshed before
each hook or command call, including rules or difficulty changed by commands.

`time(dimension) -> world-time` reads the shared Overworld `day-time` (not
modulo 24000), `game-time`, and the dimension's `is-day`, `raining`, and
`thundering`. `is-day` follows `Level.isBrightOutside`: sky darkening below 4,
with weather taken into account, and false in fixed-time dimensions (Nether
and End). Weather flags use vanilla's rain and thunder level thresholds;
the Nether never reports thunder. Unknown dimensions return zero times and
false flags; known dimensions need no loaded chunks.
`can-see-sky(dimension, x, y, z) -> bool` reads raw sky light 15, independent
of time of day and block light. It respects dimension build heights and is
false for unknown/unloaded chunks and dimensions without skylight. Neither
query loads chunks or changes the world.

Reads are of the server's loaded chunks as they are
during the call: the game lends a server mod's call the levels' chunk maps
(moved, not copied, and only while a running mod has `world`), so a read
costs a map lookup and no copy of the world. A dimension with no chunk loaded
at a position reads as none. Writes go through the same code as `/setblock`,
so block updates, light, block entities and every client (LAN guests,
dedicated server players) see them as vanilla's; the parity harnesses test
that code. Changes for a dimension whose level isn't ticking wait for it
(in-frame single player ticks only the player's), up to 65,536 blocks; a
change in a chunk that isn't loaded when it is made is skipped, as `/setblock`
refuses one.

API level 11 adds `players.facing(player)` (where an online player looks: yaw and pitch)
and `world.generated-chunks()`: the chunks the server generated for the first time during
the last tick (never ones loaded from a save), at most 256, oldest first, loaded when the
mod reads them, so a mod places its own structures in new terrain once per chunk.

**API level 12: item behaviours, effects, containers and templates.** These are functions
mods call and new records; existing player and entity records and the hooks the game calls
keep their shapes. The `give-orders` host accepts earlier order variants by case name,
so adding `effect` preserves components compiled against the previous order list.

Capability `players` adds two lists, each capped at 256 entries per tick, oldest first.
`item-uses() -> list<item-use>` reports last tick's right clicks with an item, including
clicks in air and on blocks. An `item-use` contains `player` (UUID), `item` (registry id),
`hand` (`main_hand` or `off_hand`), `sneaking`, and `target: option<block-hit>`; a block
hit has integer `x`, `y`, `z` and `face`. `attacks() -> list<attack>` reports melee hits
players landed. An `attack` has `player`, `item: option<string>` (none for an empty hand),
`mob: option<u32>` (the id from `entities.mobs()`), `target-player: option<string>`
(UUID), and `damage: f32` (actual health lost). Polling does not consume a list. The game's own item use or
attack still happens. The lists include every server player, including single player's
connection to its server thread, LAN guests and dedicated server players.

`players.add-effect(player, id, seconds, amplifier) -> result<_, string>` adds a status
effect to an online player and sends it to that player's client. The entity order
`effect(effect-change)` applies the same operation to a content mod's mob;
`effect-change` contains `id: string`, `seconds: u32` and `amplifier: u8` (zero is level I).
Effect ids, for example `minecraft:slowness`, must exist in the game's effect registry.
Zero seconds removes that effect. Unknown ids reject the call or order batch.

Capability `world` adds `container(dimension, x, y, z) ->
option<list<option<item-stack>>>`: the slots of a loaded block container (chests,
barrels, furnaces, hoppers and other supported containers), or none when there is no
container there. Each chest block exposes its own 27 slots, including each half of a
double chest. Each `item-stack` has `item: string` and `count: u32`; none is an empty
slot. These are **plain items: components are not carried**. Reading does not expose
enchantments, names or other components, and writing replaces stacks with plain items.
`set-container(dimension, x, y, z, slots) -> result<_, string>` requires the container's
exact slot count and valid item ids and counts. Changes run after the tick's block
writes, and players viewing an open container receive its changed slots. If the
container is absent or its slot count differs when the queued write runs, the write
is skipped and logged.

`world.place-structure(dimension, id, x, y, z, rotation, mirror) -> result<_, string>`
loads a vanilla or loaded content mod's `data/<namespace>/structure/<path>.nbt`
template (`minecraft:igloo/top`, for example). `rotation` is 0 through 3 quarter turns;
`mirror` reflects the template. Placement reuses the game's template code after
the tick's block writes, including block entities and their loot tables: generated
chests retain `LootTable` and roll it as other generated chests do. Template entities
follow the game's existing template placement support. Only loaded chunks are written.

**API level 13: spawners.** `world.set-spawner(dimension, x, y, z, entity) -> result<_, string>`
sets the mob a monster spawner (`minecraft:spawner`) spawns, as a spawn egg used on it does
(`BaseSpawner.setEntityId`): vanilla's entity types or a content mod's. It runs after the
tick's block writes, so a mod can place a spawner with `set-blocks` and give it its mob in
the same tick, as a Java structure processor rewrites a template spawner's `SpawnData`. The
spawner keeps its delays, spawn count and ranges; players see the new mob in it. No spawner
there then, or an unknown type: the write is skipped and logged.

**API level 26: player teleports, permissions and world spawn.**
`players.teleport(player, teleport-target) -> result<_, string>` moves an online
player by UUID through vanilla's `/tp` path, including across dimensions, resetting
fall distance and syncing clients. The target has `dimension`, `at: point`, and
optional `yaw`/`pitch` in F3 degrees; none preserves that axis of the current view.
Offline players, unknown dimensions, non-finite coordinates or angles, positions
outside the world border, and positions outside vanilla's teleport bounds are errors.
`players.permission-level(player) -> option<u8>` returns vanilla's op level (0..4),
or none offline; single-player with cheats on is 4. Both require capability `players`.
`world.spawn-point() -> tuple<string, point, f32>` requires capability `world` and
returns the overworld's world spawn dimension id, block position and yaw in degrees.
These reads reflect the server snapshot for the current hook, including commands.

**API level 15: combat, players and world helpers.** All additions are functions;
existing hooks and records keep their ABI. `entities.strike(mob, hit)` extends hurt-area
with skipped entity types, extra knockback (0..4, applying resistance), and optional online
player attack/kill credit. It hits living mobs and players in the ball, sparing its source
(a content mob), skipped types and credited player. Radius <=16, damage <=1024, fire <=30 s;
at most 256 skipped type ids. WIT requires distinct function/type names: the record is
`strike-hit`. Knockback and fire also apply when damage is zero, as with hurt-area's fire.
`players.knockback(player, strength, dx, dz)` applies vanilla knockback with resistance;
the direction points away from the attacker. `players.push(player, velocity)` **adds**
velocity, each component -4..4 blocks/tick (the mob push order sets it).
`world.play-sound(dimension, at, name, volume, pitch)` plays a registered vanilla or
loaded content sound; positions, nonnegative volume and pitch must be finite. World
writes wait for their dimension; mob writes wait for their mob's level. Player calls run
as the server player and sync motion to clients. Capabilities are `entities`, `players`
and `world`, respectively; existing manifest rules apply. Each interface owns its
point record so importing `players` or `world` does not also require `entities`;
the Rust SDK re-exports these as `PlayerPoint` and `WorldPoint`.
`players.damage-item(player, hand, amount)` uses held-item durability with Unbreaking
and creative immunity; `hand` is `main_hand` or `off_hand`. Empty or nondamageable
items do nothing. Broken items disappear, with break sound and item particles, and
server inventories sync. Durability comes from the item's registered max_damage;
this function does not give durability to a plain stick template.
`entities.tame(mob, owner)` accepts any loaded tameable runtime species, including
content templates: equines, wolves, cats, parrots and nautiluses. An optional owner
is a UUID (need not be online); none keeps the current owner. Other mobs error.
`world.block-has-tag(block, tag)` reads the game's loaded block tag tables. A block
id or valid state string is accepted; unknown blocks/tags or a tag prefixed by #
return false.
`players.equipment(player)` reads authoritative armor, selected hand, off hand and
exactly nine hotbar slots as optional registry ids; offline players return none.
The new record is `equipment-slots` because WIT forbids sharing a function's name.
`world.spawn-item(dimension, at, item, count)` queues a dropped plain stack for that
level. The item must exist, count must be 1..its maximum stack size, and the point
must be finite. Each mod can queue at most 16 per game tick across all hooks;
invalid requests do not spend its budget. Drops use the normal pickup delay.
`entities.effect(mob, change)` and `entities.push(mob, velocity)` accept **any** loaded
mob id from `near`, including vanilla mobs. They use the effect/push order behavior:
registered effect ids, zero seconds removes, and push **sets** velocity (-4..4/axis).
`entities.hurt-events()` and `entities.deaths()` return shared, nonconsuming lists
from the last tick, at most 256 of each, with content mobs as victims only. Hurt
amount is actual health lost after armor and hurt cooldown; hurt events name the
victim's type and a causing mob id or attacking player's UUID. Player attribution
includes melee, projectiles, thorns and command damage; thrown and lingering potions
retain the thrower's UUID even after that player leaves. Sources without a native
owner return none. Death positions are
captured on lethal damage, before corpse movement; other native deaths are recorded
when the game's death dispatcher observes them. Discard is not a death.
`players.damage-taken()` similarly returns at most 256 actual health-plus-absorption
losses after armor/effects, with damage type id and causing mob when known. Events
include environmental damage and server guests; every mod sees the same tick.
There was no existing player heal import. `players.heal(player, amount)` reuses the
game's potion healing action, capped at max health and never reviving the dead;
amount must be finite, 0..1024. These are polling functions, with no new hooks.

**API level 14: mobs riding mobs.** `entities.ride(rider, vehicle) -> result<_, string>` seats a
content mod's mob on another loaded mob, vanilla's or a mod's (`Entity.startRiding`, as `/ride`
does), and `ride(rider, none)` lets it off (`stopRiding`). The call checks that both are loaded
in one dimension within 16 blocks, that they differ, and that the vehicle does not already ride
the rider (directly or through its own vehicles); at most 64 a call. It is carried out with the
tick's orders, unless by then the vehicle carries another mob or a player, or either is gone or
dead. The rider then sits on the vehicle as a jockey does: while the rider has a target (a
`target` order), its vehicle carries it there (`getControllingPassenger`); it is saved riding
(`Passengers`), never despawns while riding, and every player sees it seated.
`entities.vehicle(id) -> option<u32>` is the mob or boat a loaded mob rides, as at the start of
the tick.

The `mob-orders` example demonstrates `/uses` (last tick's item uses), `/burn` (ten
seconds of wither I on the nearest content mod's mob), and `/peek x y z` (the occupied
slots and slot count of a container).

API level 9 adds the texture, sound, particles, attribute and heal orders and the entity record's
`texture: option<string>`. The `mob-orders` example demonstrates `/paint
<texture|none>`, `/roar` (sound and flame particles), and `/info` (including
`mobGriefing`, time and sky visibility), `/attr <name> <value>`, and `/heal <n>`. This experimental interface's changed entity and order types
require rebuilding server mods against this SDK.

**Capability `entities`.** The behaviour of content mods' mobs
([modpacks.md](modpacks.md), entities): a server mod reads the mobs as they
were at the start of the tick and gives the content mods' own orders, which
the game carries out in order before that mob's level ticks again (orders to
a mob in another dimension wait for its level, up to 16,384; those to a mob
gone by then are dropped):

| Order | Does |
|---|---|
| `walk-to(walk)` | walks to a point at a multiple of its speed (0 to 4) by its path navigation, ahead of its own goals, until it arrives or has no path |
| `halt` | ends walking and looking orders: its own goals take over |
| `look-at(point)` | keeps its head turned to a point |
| `push(point)` | sets its motion, -4 to 4 blocks per tick on each axis: flight, leaps |
| `gravity(bool)` | whether gravity pulls it |
| `animate(option<string>)` | plays an animation of its own model's file (docs/modpacks.md) from its start, once, looping or held at its end as the file says; none goes back to idle, walk and attack. Players' games are told on the `horizon:entity_animation` channel, with how long it has played, so one that comes into view joins in where it is |
| `texture(option<string>)` | overrides the mob's texture with `<namespace>:entity/<path>` from a loaded mod's assets; none restores its type's. All variants under `textures/entity/` are available, including ones no entity JSON names. Saved as `horizon:texture` and synced on `horizon:entity_texture` when tracking starts and on changes |
| `sound(sound)` | plays a vanilla sound event or a loaded mod's `sounds.json` event at the mob (`name`, finite nonnegative `volume` and `pitch`), sent as vanilla's sound packet within `16 * max(1, volume)` blocks |
| `particles(particles)` | a vanilla particle type with no options (`name`, `at`, `delta`, finite nonnegative `speed`, `count` at most 256), sent as vanilla's level-particles packet within 32 blocks in the mob's dimension; zero count sends one with velocity `delta * speed`. Names are checked now; unknown sounds and particles, or particles needing options, reject the entire batch |
| `hurt-area(area)` | every living thing but the mob within a radius (up to 16) of a point takes up to 1024 hit points as the mob's attack (`mob_attack`) and burns up to 30 s: a breath, a stomp. Players too, LAN guests included |
| `discard` | removes it, with no death and no drops |
| `target(target)` | whom it attacks with its template's own attacks: `none`, `mob(id)`, `nearest-player` (the player it sees), or API level 10's `player(uuid)` |
| `scale(f32)` | its `minecraft:scale`, 0.0625 to 16: growth. Its box and model follow on every player's game, and it is kept in its save |
| `attribute(attribute-change)` | sets a base value (`name`, `value`, finite 0..1024): `max_health`, `movement_speed`, `flying_speed`, `attack_damage`, `attack_knockback`, `armor`, `armor_toughness`, `knockback_resistance`, `follow_range`, or `step_height`. Vanilla bounds still limit effective values (e.g. armor at most 30). Stored in vanilla's `attributes` save list and synced where vanilla syncs the attribute. Raising max health does not heal; lowering it clamps health |
| `heal(f32)` | `LivingEntity.heal`: adds a finite amount to positive health and clamps to 0..max health; never revives dead mobs. Negative amounts follow vanilla and reduce health |
| `mount(mount)` | seats an online player (`player` UUID, in its dimension, within 16 blocks, not riding) on it, with their feet `height` (-16 to 64) above its feet and `forward` (-32 to 32) ahead along its body's yaw; a later `mount` for the same rider moves the seat. The seat is synced on `horizon:entity_seat`. The player gets off by sneaking, as from any mount. The mob does not move for its rider: `mobs()` reports the `rider` (UUID, forward, strafe, jumping, sprinting, yaw, pitch) each tick, and the mod moves it (`push`, `gravity`) |
| `dismount` | lets its rider off beside it |
| `set-data(entries)` | strings kept on it and in its save: a key (1 to 64 characters) to a value (up to 1024), none removes it; 32 keys at most. `mobs()` reads them back, and a mod tells its spawns apart by them |

Walk and look orders are a goal of the highest priority on every content
mod's mob (`mobs/orders.rs`): while one stands, the mob's own goals that move
or look wait, and so does a brain (villagers, axolotls, frogs, breezes,
wardens, ...), which would steer the mob after the goals: it picks up again
when the order ends. Piglins' and hoglins' brains still steer them. The
animation an order plays and the data are kept in the mob's save
(`horizon:animation`, `horizon:data`). Taming and riding are not orders yet.
`interactions()` lets a mod build taming with `set-data` (`owner` = player UUID)
and `walk-to`: the game's own use of the click still happens, and reading
the interaction consumes no items; a mod uses `players.take-item` to feed it.

**Where they run.** The game that simulates the world starts the server mods
that are on, and only that one:

| Mode | Runs server mods | Players they see |
|---|---|---|
| Single player (default) | the server thread | the window's player, a connection like any other |
| Single player `--in-frame` | the window's own game, beside its client mods | the window's player |
| Open to LAN, Play with Friends | the host's server thread (or its window, in-frame) | the host and every guest |
| Dedicated server (`--dedicated`, `horizon-server`) | the server | every connected player |

A window that is a client of a server (single player's window, a LAN guest,
any multiplayer server) never runs them; its Mods page lists a server mod with
the others, and its switch takes effect the next time a world opens. The mods
live in `mods/` of the game folder, or of the server's folder on a
dedicated server, and are turned on as client mods are: Options > Mods, or
`mod.<id>:true` in `horizon-mods.txt`. `--dev-mod <file>` runs one always
on and reloads it when its file changes, on a server too.

**When hooks run.** At the end of each server tick the game tells the server
mods who joined and who left since the last one, then what players said,
broke and placed, in order, then calls `tick`. A command a player types
reaches its mod at once, whatever the player's permission level, and its
answer goes to that player. `tell` reaches one player, the window's own
chat for the in-frame player and a system message for a connection;
`broadcast` reaches every player and the server's log. With no server mod
on, each of these points costs one branch (measured in the PR that added
them).

**Not yet.** Block events are a player's own breaking and placing, not
explosions, pistons or other mods. Command arguments don't take entities,
items or block states yet, and `^` coordinates; in-frame single player's chat
box lists server mods' commands by name only (the server still parses their
arguments).

## Publish your mod

Horizon's registry lists mods, modpacks (`.hpack`) and resource packs made for Horizon. **A project is reviewed
once, when it is listed; its later releases are checked by machine, not read by a person.** Players find them at
[playhorizon.dev/mods](https://playhorizon.dev/mods) and in the launcher (Mods, then **Horizon** beside Modrinth),
which checks every file before it installs it.

1. Run `cargo horizon-mod check` on the file (above): the registry runs the same checks.
2. Put the source in a public GitHub repository, under a licence that lets players run it. A native mod's `.hnmod` is
   its source.
3. Publish a **GitHub release** in it with the file as an asset (`.hmod`, `.hnmod`, `.hpack`, `.hshader`, or a resource
   pack's `.zip`), and its `.minisig` beside it if you sign. The release notes are the changelog.
4. List the project once: open [playhorizon.dev/mods/submit](https://playhorizon.dev/mods/submit), sign in with GitHub
   and give the repository and the page (name, summary, licence, optionally a minisign public key). It opens a pull
   request in [horizon-rust/horizon-mods](https://github.com/horizon-rust/horizon-mods) adding `mods/<id>.toml`, with
   you as owner. A reviewer reads the repository and its source and merges it.

**Releasing a version is only step 3.** Publish a GitHub release (not a draft or a pre-release); within the hour the
registry reads it, runs the checks a submission runs (the file's own, the signature, the id and the version in the
file's manifest), and lists it. A release that fails is skipped and reported in an issue of the registry, never
published. Nobody opens a pull request and nobody reviews it. The version is the one in the file's manifest (the tag
when the file has none), the date and the changelog are the release's, the SHA-256 is computed by the registry, and
the launcher downloads the asset from your repository and refuses any other bytes. A published file never changes:
publish a new version. `revoked.toml` takes a bad one down.

Once it is published, its page and its card in the launcher show its rating: players signed in with GitHub on its
page give it 1 to 5 stars, one rating per account, which they can change. Its owners can't rate it, and nobody sees
who rated.

Your page can live in your repository too: a `horizon-registry.toml` at its root (on the newest release's tag) with
`name`, `summary`, `description`, `authors` and `license` fills what the registry's entry leaves out; the entry's own
words win. Its owners, key, kind and icon are the registry's, changed by a pull request. Projects listed before this
(`versions` in their entry) keep their hosted versions. The formats: [api/mod-index.md](api/mod-index.md).

### Integrity and signing

| Mod | Id | Replaces | Settings (storage key: values) |
|---|---|---|---|
| FPS Counter | `fps_overlay` | Extras > FPS counter | `corner`: `top_left` (default), `top_right`, `bottom_left`, `bottom_right`; `lows`: `false` (default), `true` |
| Keystrokes | `keystrokes` | Extras > Keystrokes | `corner`: as above, default `top_left`; `cps`: `true` (default), `false` |
| Zoom | `zoom` | Extras > Zoom | `level`: `2`, `3`, `4` (default), `6`, `8`, `10`; `smooth`: `true` (default), `false`; `sensitivity` (slower turning): `true` (default), `false`. The key is the game's: `key.zoom.zoom` in `horizon-mods.txt`, default `key.keyboard.z` |
| Minimap | `minimap` | Extras > Minimap | `corner`: as above, default `top_right`; `size`: `64`, `96` (default), `128`; `shape`: `square` (default), `round`; `zoom` (blocks per pixel): `0.5`, `1` (default), `2`, `4`; `rotate`: `false` (default), `true`. The game draws the map (`render.set-minimap`) |
| Far View | `far_view` | Graphics > LOD Distance and Far Detail | `distance` (chunks): `64`, `128`, `256` (default), `512`, `1024`; `detail`: `full` (default), `reduced`. The game builds and draws the distant terrain (`render.set-far-terrain`); the player's LOD Distance, when on, wins |
| Recipes | `recipes` | nothing (new) | `give` (a click on the item panel gives the item in creative mode: one, a stack with a right click): `false` (default), `true`. The keys are the game's: `key.recipes.recipe` (default `key.keyboard.r`) and `key.recipes.uses` (default `key.keyboard.u`) in `horizon-mods.txt`. Every item sits in the item panel (`browser`) with a search box (words in the name or id, `@namespace`, `#tag`); R or a click shows an item's recipes, U or a right click its uses, a tab per station, and + fills the grid with a recipe the player knows (`recipes.place`). On servers that are not Horizon it shows the game's own 26.3 recipes; known recipes and + follow the server's recipe book |
| Block Info | `block_info` | nothing (new) | `position`: `top` (default, centred), `top_left`, `top_right`; `distance` (blocks): `4.5` (default, reach), `16`, `64`; `source` (the game or mod the block comes from): `true` (default), `false`; `coords`: `false` (default), `true`. What the crosshair is on, as Jade and WTHIT show it: the block's icon, its name in the player's language (`recipes.items`) and its namespace, from `game.raycast`. Living entities (including players and content mobs) show their display name and current/max hit points through `game.raycast-entity`, in the same panel style |

**API level 16: the entity under the crosshair.** Capability `game-read` adds
`game.raycast-entity(distance) -> option<entity-hit>`. It reads the nearest loaded
living entity along the view, before any block, within the requested distance
(at most 1024 blocks). It returns none outside a world or when no entity is hit.
The new result contains the namespaced type id, display name (player name,
custom name, or localized type name), feet position and current/maximum hit
points. Mobs, animals, players and content mods' mobs use their live instances;
maximum health includes runtime attribute changes. On servers these are the
values synchronized to the client. Existing records and `game.raycast` are
unchanged. Block Info uses this call for entities and its existing block raycast
for blocks; its position, distance, source and coordinate settings apply to both.

**API level 17: pixels and the loaded world.** Capability `render` adds the
`canvas` interface (a mod's own images in a corner box, a frame budget and
`work-left`), and the new experimental capability `world-read` the
`client-world` interface (whole chunks as columns, change counters, the
packs' block table and textures); `game-read` adds `game.world-id`. They are
new interfaces and functions only: every earlier record, variant and world
is unchanged, so mods built before them load as they did, and a mod that
uses them is refused by an older Horizon with "made for a newer Horizon".
The SDK example `canvas-test` paints a gradient into a round box and says the
top block under the player. Images live on the HUD atlas's mod-image page
(2048 × 2048 RGBA, 16 MiB), which the game keeps while a client mod that is on imports
`canvas` (or a native mod is built in; the two share it, so a native mod's
`native_mod_image` may cover canvas images). A chunk's change counter moves
when a block in it is written, when it loads, is sent again or unloads; light
or biome updates alone don't move it.

**API level 18: placed boxes and canvas screens.** `canvas.set-placed(anchor,
dx, dy, width, height, shapes)` places the mod's box at GUI pixel offsets inward
from any corner, independently of the overlay stack. Offsets are clamped after
window resizes; oversized boxes are clipped to the window. `set-corner`,
`set-placed` and `clear-corner` replace or remove the same box (up to 1024 shapes,
hidden with F1). Both box calls keep sizes between 0 and 1024 GUI pixels.

With both `ui` and `render` declared (including their experimental opt-ins),
`canvas.open-canvas-screen(title, shapes)` opens a full-window surface;
`set-canvas-screen(shapes)` replaces its shapes and `close-canvas-screen()`
closes it. The screen holds up to 4096 shapes, in GUI pixels from the window's
top left, clipped to its bounds, over the usual dimmed menu background. Its
owner's HUD canvas box is hidden while it is open. It does not pause the game,
and the mod's registered `frame` hook keeps running. Escape closes it and calls
`ui-events.closed`; a programmatic close does not send that event.

Canvas screens receive optional `ui-events.pointer(kind, x, y, button)` (`down`,
`up`, `drag`, `move`; buttons 0 left, 1 right, 2 middle), `scroll(x, y, steps)`
(positive away from the player), and `screen-key(key, down)` (`key.keyboard.*`,
including `key.keyboard.left.shift`). Escape belongs to the game. The SDK's
`Mod` trait provides `ui_pointer`, `ui_scroll` and `ui_screen_key` defaults. Level-17
components may omit all three exports and retain their original UI callbacks.
iOS menu touches follow the existing mouse path as button 0; a held touch drags
with that button. The menu touch layer has no long-press right-click equivalent.
Images may now be 1024 texels per side, with a total of 1024 × 1024 texels per
mod and 1 MiB of updates per frame. The shared page remains shared with native
mods' `native_mod_image`.

`canvas-test` shows `set-placed` and opens a screen with M (or `/canvas`). The
scenario runner used by `cargo horizon-mod test` also accepts canvas input:

```toml
[[step]]
command = "canvas"
expect.canvas-screen = { open = true, title = "Canvas test", shapes = 1 }
expect.canvas = { placed = true, dx = 12.0, dy = 20.0, x = 347.0, y = 20.0 }

[[step]]
pointer = { kind = "down", x = 40.0, y = 50.0, button = 0 }
scroll = { x = 40.0, y = 50.0, steps = 1.0 }
screen-key = { key = "key.keyboard.left.shift", down = true }

[[step]]
screen-key = { key = "key.keyboard.escape", down = true }
expect.canvas-screen = { open = false }
```

Events run after a step's command, before assertions. `expect.canvas` can check
`placed`, inward `dx`/`dy` and clamped `x`/`y` (the runner's GUI is 427 × 240),
beside its existing corner, size, shape/image and round-image counts.
`expect.canvas-screen` checks `open`, `title`, shape count and `texts` (the text
shapes in drawing order).

**Automatic touch keys and the touch layout editor.** While playing with touch
controls shown, every registered key without an explicit `input.set-touch-button`
has a 20 × 20 slot button. From API level 24 these automatic buttons **start
hidden**: the player turns each on from the mod's settings page (on the touch
screen a key row reads "Key: Button On/Off" and a tap toggles it; a long press
resets the key to the mod's default; Reset Keys and Edit Touch Layout... sit
under the key rows), or in Edit Touch Layout. A mod can have a key's automatic
button start shown with `input.set-auto-button-shown(name, true)`; the player's
choice always wins. Defaults follow mod load order and key registration
order, down the right side under F5 / T / pause, wrapping to columns on the left
before the lower action cluster. They avoid game controls and mod-authored
buttons. One-word labels use their first four characters; several words use up to
four uppercase initials. Collisions within one mod get numeric suffixes. A finger
holds the mod key until lift/cancellation, without looking, breaking or placing.
Keyboard/controller activity keeps the game's existing touch visibility rules;
an idle connected controller does not acquire new behaviour here.

On iOS, or desktop with `HORIZON_TOUCH=1`, open **Options > Controls > Edit Touch
Layout...** or **Options > Mods > Edit Touch Layout...**. Agent control can open
it with `horizon-ctl options touch-layout`; `ui`, `click-at`, and
`touch down|move|up X Y --id N` drive it. The editor uses the options screen's
pause/blur behaviour and draws the game controls, joystick, explicit mod buttons,
and automatic keys. Tap to select (gold frame and full action name); drag to
move, clamped inside the viewport and snapped to two GUI pixels. Hide/Show,
Reset (selected), Reset All, Done, and Show are centred below the title, with the selected
name on the next line. Buttons can be dragged anywhere on screen, including y=0.
The title, toolbar and name disappear during dragging; when the selection overlaps
the top band they move to the bottom, with the same touch priority (including gaps).
Pause cannot be hidden. Hidden controls remain faint and editable here. A moved joystick starts
from its saved centre; resetting it restores the original floating joystick.

Overrides live beside that player's `options.txt` in the instance, in
`horizon-touch.txt`. Each line has a JSON-quoted stable id, x fraction, y fraction,
a `true`/`false` hidden value, and an optional Show field
(`default|always|riding|never`), separated by **literal tabs**. For example:

```text
"game.jump"	0.75	0.6	false	always
"mod.example.show_recipes"	0.5	0.2	true	never
```

Fractions measure the button's top left against the full GUI width/height; sizes
stay in GUI pixels. Positions survive rotation/GUI size changes and are clamped
again. For explicit small mod buttons the bounds include the outer selection
ring. Unknown ids are retained for mods that are temporarily off; malformed lines
are ignored. Player overrides win over a mod's anchor/offset, and remain fixed
as other keys arrive or disappear. Untouched automatic buttons re-flow. Reset
removes an override and returns to the current default. Changes save on release,
Done, Escape or focus loss; switching instances reloads that instance's file.
Old four-field lines still load; `hidden=true` always means Never. The `-1	-1`
coordinates mean only visibility changed: keep the default position and automatic flow.

**API level 21: touch on canvas boxes.** After `input.register-key`, call
`canvas.set-box-key(some(name))` to make a finger on the mod's HUD box hold that
key: down on contact, up on lift or cancellation. An unknown key returns an error;
`none` removes the binding (the default). This works only while playing with touch
controls shown. It uses the box's drawn bounds, including corner stacking and
`set-placed` clamping. Hidden boxes take no touches. Game buttons (including the
joystick and hotbar) and mod touch buttons win overlaps. A captured finger never
turns the camera, breaks or places, even when dragged outside the box.

On a mod's full-window canvas screen, one finger sends pointer Down immediately,
then Drag on movement and Up on lift. A second finger sends Up for the drag;
while pinching, distance changes send `ui-events.scroll` at the fingers' midpoint
(24 GUI pixels per step, positive when spreading). Lift both fingers before
starting a new drag. Back and Aa retain their usual menu actions. Test on desktop
with `HORIZON_TOUCH=1` and `horizon-ctl touch down|move|up|tap X Y --id N`;
different IDs control the two fingers. Existing API signatures and older component
imports remain compatible; HUD boxes take no touches unless explicitly bound.

**API level 20: client blocks, world lines, touch buttons and queued player breaks.**
All additions are new functions; mods built for API levels 19 and earlier keep linking unchanged.

- Capability `world-read`: `client-world.block-at(x, y, z) -> option<string>` reads the
  client's block state in the player's dimension, including properties (`minecraft:oak_log[axis=y]`).
  Unloaded chunks and the title screen return `none`.
- Capability `render`: `render.set-world-lines(lines, color, hidden-color)` replaces up to 4096
  world-space segments `{x1, y1, z1, x2, y2, z2}` in block units, at the crosshair block outline's
  width. ARGB `color` draws visible parts; `hidden-color` draws occluded parts (alpha zero omits
  them). F1 hides them. An empty list, stopping the mod or leaving the world clears them.
- Capability `input`: `input.set-touch-button(name, button) -> result<_, string>` adds or updates
  a button for a key already registered with `register-key`; `none` removes it. At most four per
  mod, drawn above the game's touch controls, clamped inside the screen including selection rings.
  `button` has a four-character `label`, optional `icon` (a namespaced item id), a render `corner`
  as `anchor`, inward GUI-pixel offsets `dx`/`dy`, square `size` (clamped to 16..64) and `lit` toggle
  highlight. Malformed icon ids reject the update; unknown items fall back to the label.
  Mod buttons use the game-mode switcher's slot artwork at 70% opacity, a centred 16x16 item icon
  at 1x (or a white shadowed label), a white pressed inset, and a gold selection frame when lit.
  At size 20 and up, off-state icons are dimmed. Below 20, a dark plate replaces the slot, icons
  stay undimmed and the lit frame sits 3 pixels outside the box, kept on screen. Hit areas are at
  least 24x24 GUI pixels, centred on the button. The game's built-in and menu touch buttons share the slot frame.
  Press and lift send
  that mod key's `key-down`/`key-up`, consuming the finger without camera motion or block actions.
  `input.touch-active()` reports whether the player is using the touch screen (it stays true on screens).
  Desktop testing can force them with `HORIZON_TOUCH=1`.
- Server capability `world`: `world.break-blocks-as(player, blocks, options) -> result<_, string>`
  validates an online player and queues plain `{x, y, z}` positions, in order, for application after
  the hooks return and before the dimension's next tick. Limits are 2048 positions per call and
  4096 per mod per tick; a rejected call queues nothing. The live player break path handles spawn
  protection, the world border, tool requirements, loot enchantments, XP, wear, statistics,
  container contents, neighbours and multiplayer updates. At application time it skips air,
  liquids, unloaded chunks, blocks over 80 blocks away and negative-hardness blocks in survival;
  an offline player cancels the remaining work. `options.keep-tool` stops the batch before a
  break that could spend the main-hand tool's last durability point; `drops-at` optionally moves
  every item and XP drop to that point; `exhaustion` adds 0..1 per successful survival break.
  Creative breaks produce no drops or wear. Other mods hear `block-broken`; the originating mod
  does not receive its own queued breaks. No count is returned.

**API level 20: quiet server-mod commands.** Capability `command` adds
`command.run-mod-quiet(lines)` (`command::run_mod_quiet` in the Rust SDK): lines without
slashes, at most 16 per call and 64 per tick per mod. They reach a registered server mod's
`command` hook with the same player, arguments and rights as a typed command. Replies and
parse/command errors are discarded; the hook's world and player operations still apply.
Vanilla names and unregistered commands are silently dropped. It works in the window's own
world, through the integrated-server connection, and as a guest of a supporting Horizon
LAN/friends host or dedicated server. A separate channel is advertised during configuration;
older Horizon and other servers receive no fallback chat command. Existing `command.run` and
`run-quiet` keep their vanilla-only behavior.

## Horizon's official mods

Horizon's own mods are native. They live in
[horizon-rust/horizon-mods](https://github.com/horizon-rust/horizon-mods) under `native/<name>/`:

| Mod | Folder | Replaces |
|---|---|---|
| FPS Counter | `native/fps-overlay` | Extras > FPS counter |
| Keystrokes | `native/keystrokes` | Extras > Keystrokes |
| Zoom | `native/zoom` | Extras > Zoom |
| Minimap | `native/minimap` | Extras > Minimap |
| Recipes | `native/recipes` | The Recipes mod (item panel and recipe pages, on hook points version 2) |
| Coordinates HUD | `native/coords-hud` | A small example mod (position and facing, `/where`, `/coords`) |

The game keeps the parts that must be fast, such as drawing the minimap's map, and a native mod picks the options
([extras.md](extras.md)). Far View is not a mod any more: its distance and detail are Graphics > LOD Distance and Far
Detail ([graphics.md](graphics.md)).

### Controller bindings for mod keys

Open **Options > Controls > Controller Settings... > Bindings** (or run
`horizon-ctl options controller-binds`). The **Mods** section lists
all registered keys as **<Mod name>: <key label>**, in mod/key registration order.
They start **Not bound**. Select a row, press and release one button to bind it,
or hold the first and press a second to bind a combination such as **Y + A**.
**Remove** clears a binding; **Reset** restores that action's default (unbound for
mod keys). Escape during capture also removes it; clicking cancels capture.
These controls apply to every game binding too. Menu navigation keeps its usual
buttons. Start pauses during play unless explicitly used in a gameplay binding.

Only buttons participating in a bound combination delay their single action, by
50 ms. A quick release sends the single action as a tap immediately. Pressing both
within that window, or pressing the second while the first remains held, starts
the combination; any active member single is released. The combination stays held
until either member lifts. Member singles stay suppressed until they lift. A held
member can still complete another combination with a fresh second press; multiple
completed combinations can remain active together. Identical combinations can drive
multiple actions. Mod key events merge controller, keyboard
and touch holds; releasing one source does not release another source's hold.

Settings stay in the instance's **horizon-controller.txt**, beside `options.txt`:

```text
bind_key.jump:north+south
bind_key.attack:none
bind_mod.example.6f70656e:north+south
```

A value is one existing positional button token (`south`, `north`, `lb`, etc.),
two distinct tokens separated by `+`, or `none`. Old single-button files load
unchanged. Combination matching ignores order; display preserves capture order.
Mod action ids are `mod.<modid>.<key-name UTF-8 bytes as lowercase hex>` (`open`
is `6f70656e`); this safely stores names containing punctuation or newlines.
Absent mods keep their saved bindings but do not participate in resolution.
Default bindings need no line; removing a mod binding returns to its unbound default.

For automation, `horizon-ctl pad north+south down` presses both in one poll;
`pad north+south up` releases both. `pad north down` followed by `pad south down`
exercises hold-then-press. `pad north+south tap` and trigger-button tokens work too.

### Opening chat for player input (API level 21)

With capability `chat`, call `chat::open("/waypoint rename ")` in the Rust SDK
(`chat.open(text)` in WIT) to open the player's normal chat box with up to 256
Unicode characters and the cursor at the end. A leading `/` uses the usual command
parsing, completion and send behavior. This request sends no message or command:
the player edits and submits it, or closes chat. It replaces any restored draft
with the supplied text, including an empty string.

The request is queued until the hook returns (the last prefill in that hook wins).
The game closes the calling mod's own widget/canvas screen first. Requests are
ignored without a world or when the player's Chat setting is **Hidden**; an ignored
request leaves the current screen and draft alone. Touch uses the same automatic
on-screen keyboard path as the game's **T** button. API level stays **21**, and mods
using the older `chat.show` interface continue to link.

### Container input (API level 22)

Client mods can declare `capabilities = ["container"]` and `experimental = ["container"]`
to implement inventory mouse/touch tweaks. Creative inventory is excluded. The SDK example
[`container-test`](../crates/horizon-mod-sdk/examples/container-test) shows a right-drag and a Shift toggle.

`container.state()` reads the live open menu, its background rectangle, slots and carried stack.
Slot positions and pointer coordinates are window GUI pixels; button offsets are relative to the
background's top left. Slot indices are opaque: pass the returned index back to `click`.
`same-key` hashes item identity and components, excluding count. `max-stack` uses the menu's
slot limit and the item's component-aware maximum. `accepts-item` tests the slot's placement
rule for the carried stack (its own item if the cursor is empty, an ordinary stack if both are
empty). Output slots are marked `crafting-output`; armor, offhand, main inventory and hotbar
have distinct parts.

`container.click(slot, button, shift)` uses the same PICKUP/QUICK_MOVE prediction and
ServerboundContainerClick path as a player's slot click, including single player, LAN and
multiplayer. It completes before returning: the next `state()` sees the changed cursor/slots.
Invalid slots/buttons are ignored; at most 256 mutations per callback are serviced.

`Mod::container_pointer` runs **before vanilla** on down/up/drag, for mouse and touch.
`take-drag()` stops either vanilla quick-craft drag without sending it and swallows the
coming release, including when called during `pointer(down)`. Without a held button it does
nothing. Screen close clears the takeover. Wheel and two-finger touch scroll call
`Mod::container_scroll`; the first mod returning true consumes the event. A second touch
cancels the single-finger drag without a release click; the pair scrolls at its midpoint.

`set-shift-latch(true)` treats the player's own container clicks as Shift-held (a mod's `click` uses its `shift` argument as given). Latches are per
mod and ORed together with physical Shift; they survive screens and disappear on stop/unload.
`set-screen-button(id, dx, dy, icon, lit, tooltip)` keeps up to eight 20×20 slot-style buttons per
mod. Lit uses the touch controls' gold selection frame, and hover shows the tooltip. A mouse
click or tap calls only that owner's `Mod::container_button(id)` and consumes the press/release.
`clear-screen-button(id)` removes it. Buttons persist across screens until cleared or unloaded.
`Mod::container_opened` and `Mod::container_closed` bracket the container screen; `state()` is
None in `closed`. Every export is individually optional, so older components keep loading.


## Larger stores and native column preparation (API level 23)

A mod can declare a top-level `storage-mb = N` in `horizon-mod.toml`, where N is
an integer from 1 through 1024, inclusive. With capability `storage`, this permits
N MiB total (MB in the player-facing text) and up to 65536 distinct keys. The field
is optional: without it, limits stay exactly 4 MiB and 64 keys. A declaration of
1, 2 or 3 explicitly opts into that smaller byte quota and the larger key limit.
Malformed or out-of-range declarations fail manifest validation. Key syntax stays
`[a-z0-9_.-]{1,64}`, excluding `.` and `..`. The 1 MiB write budget across each
hook call still applies, including replacements. Replacements and deletion free
space; usage is seeded from disk once per load and tracked without directory
scans on each write. Check output and capability descriptions say
“may save up to N MB to disk” for a declared quota.

**Older builds reject unknown manifest fields**, including `storage-mb`: a mod
with this declaration needs an updated Horizon even if its imports need an older
API level. To support older builds, ship a manifest without the declaration and
stay within the legacy limits; unknown fields cannot be retroactively made
optional on those builds. Registry metadata carries the quota for install prompts
and verifies it against the downloaded manifest.

Capability `world-read` adds two calls at level 23; existing `columns` is unchanged:

- `client-world.set-see-through(states)` replaces this mod's see-through state ids
  (up to 65536 entries; duplicates allowed). Initially none are registered. Unlisted
  states are solid. Register again when the block table or the mod's looks change.
  A failed registration leaves the previous set intact; each mod has its own set.
- `client-world.prepared-columns(chunks, layer, depth)` has the same limits as
  `columns`: at most 16 chunks, depth 1..=16, input order preserved and unloaded
  chunks returned as `none`. Each `prepared-chunk` contains `columns`, `skips` and
  `skipped-states`. In every nonempty column, find the first solid state's index k
  within depth. For k > 0, lower the top by k, shift states up by k, and pad with
  the original deepest state. For k == 0 or no solid found, leave it unchanged.
  Revision, water, light and biome tints stay as originally read, including light
  above the original top; they are not resampled after lowering.

`skips` has 256 byte counts in column order (`z * 16 + x`). `skipped-states` packs
all original skipped prefixes, top down, in the same column order, omitting
zero-length prefixes. Their offsets are prefix sums of `skips`. These allow a mod
to apply its own albedos and plant/glass overlay colour math. No colour blending
runs in the host. This matches Diorama's preparation while moving state scanning
and shifting into native code on iOS.

The response keeps fixed-size arrays in flat primitive lists, as `columns` already
does, and adds only two lists per chunk, rather than up to 256 small state lists.
At depth d, the existing payload is 4096 + 1024d bytes per loaded chunk; preparation
adds 256 + 4s bytes where s is the sum of the skip counts (at most 256(d - 1)).
The guest allocates up to eight list buffers per loaded chunk instead of six; there is
no guest loop over all columns to unpack records. Native reading and preparation
both count toward the canvas time budget. Primitive list copying still costs time
on Pulley; these payload counts describe the lifting overhead, not a device timing
guarantee.


A release Linux x86_64 Pulley run (200 samples after 20 warmups, synthetic native
view, depth 16) measured the following median complete command calls in µs. These
include the native view, preparation and ABI round trip, not just lifting, and
are not iPhone timings:

| Leading skipped states in every column | `columns`, 1 chunk | `prepared-columns`, 1 chunk | `columns`, 16 chunks | `prepared-columns`, 16 chunks |
|---|---:|---:|---:|---:|
| 0 | 30.90 | 34.12 | 118.93 | 190.21 |
| 1 | 30.31 | 38.97 | 120.73 | 268.61 |
| 15 | 32.27 | 74.62 | 128.50 | 802.39 |

For one chunk the guest used 5338 fuel for `columns`, 5584 for preparation with
no skips, and 5772 for either 1 or 15 skipped states per column. The same guest
fuel for the small and largest skipped-state payload shows there is no guest
per-state unpacking loop; the native scan and bulk copying still take wall time.
Reproduce with `cargo test --release --offline -p horizon-mods --features
runtime,pack,force-pulley --test sandbox column_lifting_cost -- --ignored --nocapture`.


## API level 24: harvest facts and automatic touch buttons

- `client-world.harvest(block) -> option<harvest-info>` (capability `world-read`):
  `tools` that mine the block faster than a hand ("pickaxe", "axe", "shovel",
  "hoe"), the lowest `tier` ("wooden", "stone", "iron", "diamond", "netherite")
  and `tier-tool` whose tool drops it when `needs-tool`, `held-drops` (the main
  hand's item would drop it), and `hardness` (negative: unbreakable). The game's
  own tool rules decide, so content mods' blocks, tags and tools count. Block
  Info 1.1 shows it as "Needs: Diamond Pickaxe" (green or red for the held item)
  or "Tool: Axe".
- `input.set-auto-button-shown(name, shown) -> result<_, string>`: whether a
  registered key's automatic touch button starts shown (default: hidden).


## API level 25: contextual touch buttons and mount labels

The editor's **Show** setting cycles **Default → Always → While riding → Never**
(the toolbar abbreviates While riding to Riding). Hide/Show maps to Never/Default.
Default follows each control's rule: game controls always show, except **Sprint**
and **Attack**, which show while riding any entity. Sprint holds the sprint mapping;
Attack presses and holds the crosshair's left mouse action, including block breaking.
Their default positions are left of the Use/Jump cluster. Context-hidden controls
neither receive touches nor occupy automatic-button space. The editor draws them
faintly and shows their condition in the selected name line.

A registered mod key defaults to its context, or always if none is set. Automatic
buttons still start hidden unless the mod uses `set-auto-button-shown` or the player
shows them. With capability `input` (including its experimental opt-in), call
`input.set-touch-button-context(name, some(context))` for either an explicit or an
automatic button. The `touch-context` record contains `riding` and `holding` lists:

- `riding`: ride one of these entity ids, such as `iceandfire:fire_dragon`.
- `holding`: hold one of these item ids in the main hand.
- `*` matches any mount/nonempty main hand; `ns:*` matches any id in that namespace.
- Each list accepts up to 32 validated resource ids or these wildcards. An empty
  list imposes no condition; if both are nonempty, both must match.

`none` clears the context. Errors (including an unregistered key) preserve the old
context. Show: Always/Riding/Never overrides the mod context. Visibility follows
player state every frame; a held button releases when its condition stops matching.

Content mods and resource packs can label the built-in Sprint/Attack controls per
mount in `assets/<namespace>/horizon/mount_controls.json`:

```json
{"mounts": [{"entities": ["iceandfire:fire_dragon", "iceandfire:ice_dragon", "iceandfire:lightning_dragon"], "sprint": "Fire", "attack": "Bite"}]}
```

The client reads all namespaces in the merged resource root at initial resource
load and pack reload, including enabled content mods' assets. Higher packs replace
lower files at the same resource path. Multiple namespaces are read in sorted
order; the last entry for an entity wins. Labels are clipped to six Unicode
characters. Malformed/unknown file formats are ignored with a log warning;
unlisted mounts use the translated Sprint/Attack labels. These files require no
code mod or input capability.

## API level 27: controller and touch aim assistance

Capability `input` (also list `experimental = ["input"]`) adds
`set-aim-assist(some(config))`; `none` removes that mod's config. `aim-assist`
contains `targets`, `range`, `cone`, `slowdown`, `pull`, `controller`, and `touch`.
Targets are exact entity ids, `*` for every non-player mob, or `#hostile` for the
monster category. An empty list targets nothing. At most 32 entries, each 1..64
characters; non-finite numbers are errors and leave the old config intact.
The host clamps range to 2..32 blocks, cone to 1..20 degrees, slowdown to 0..0.9,
and pull to 0..60 degrees per second. Pull acts only while the player turns.

Several mods combine conservatively: every number takes its minimum, a device
must be enabled by every mod that set a config, and an entity must match every
mod's target list. Only living, visible non-player mobs in range and cone qualify;
the host considers at most 32 candidates per frame across both devices. If client category
metadata is unavailable, `#hostile` uses the built-in vanilla hostile ids; exact
mod entity ids still work.

Controller look and finger movement in the touch look area can be assisted.
Physical mouse motion is never assisted. Touch and mouse motion in the same
frame share an unassisted turn, reported as mouse; cinematic history is cleared
when entering or leaving assisted touch. `look-device() -> look-device-kind`
returns `mouse`, `controller`, or `touch`, initially `mouse`, retaining the last
applied movement's device while the view is still.

## API level 28: storage, canvas items, block use and mod channels

Level 28 adds the APIs described in [storage-api.md](storage-api.md):

- Server mods with `world` opt into main-hand `server-events.block-used` using
  `server-hooks.set-block-uses(enabled, including-sneaking-item)`. Returning true
  consumes the use before vanilla or placement. The separate opt-in preserves the
  existing registration record; older server guests keep loading. Sneaking with
  an item bypasses the hook unless explicitly opted in; 32 calls per mod per tick.
- Experimental capability `channel`, available on client and server, requires
  `experimental = ["channel"]`. Client `channel.send(name, data)` and server
  `channel.send-to-player(player, name, data)` communicate only between running
  mods with the same id. Callbacks are client `channel-events.message` and server
  `server-events.channel-message`. Payloads are at most 64 KiB; send and receive
  budgets are each 32 messages per mod per tick. Unknown/offline players and
  unnegotiated/missing peer mods are errors. Custom payloads work over dedicated,
  LAN and integrated-server connections.
- `world.container-stacks` distinguishes saved component variants with item id,
  count, stable SHA-256 `display-key` and optional plain custom-name text.
  `container-move`, `container-to-player` and `player-to-container` reserve real
  component-preserving transfers. Bulk storage containers are supported; special
  machine/native mod slots remain read-only. Reservations check capacity first,
  apply after hooks on the server thread and cancel entirely if either endpoint
  changed. Counts returned are reserved counts; reread next tick for completion.
  Open viewers and player inventories are synchronized, with no overflow drops.

The WIT changes are additive. In Rust, implement `ServerMod::block_used` and
`ServerMod::channel_message`, or client `Mod::channel_message`; the SDK export
macros provide the callbacks. No extraction handles are exposed.

Level 28 also adds `world.player-stacks(player)` (capability `world`), a read-only
list of 36 main inventory slots in hotbar-first order, with the same item id,
count, display-key and optional custom-name as `container-stacks`. UUID or exact
online name is accepted; unknown/offline players return none. Armor/offhand are
excluded. Reads use the server thread's view at call time and include earlier
storage reservations in the hook batch.

For client canvases, `canvas.set-screen-items(list<render.item-shape>)` draws
items after `open-canvas-screen`, using the game's item renderer. Item `at` is
the top left in GUI pixels; `scale = 1` gives 16 × 16 pixels. The first 256 items
are retained; unknown ids draw nothing, scale clamps to 0..16 (nonfinite → 1),
and nonfinite positions become 0. `set-box-items` does the same for an existing
placed/corner box. Screen items require `ui` plus `render`; box items only
`render`, with their experimental opt-ins. With items present, non-text shapes
draw first in their list order, then items in theirs, then text in its original
order; without items, legacy shape order is preserved. Counts are mod-drawn text.
Screen/window and placed-box clipping include items. `set-canvas-screen` retains
items; opening/reopening/closing a screen clears them. Replacing or clearing a
box clears its items. Calls without the corresponding surface are ignored;
an empty list clears items. See [Storage API](storage-api.md#canvas-item-icons)
for the full lifecycle, compatibility rationale and the SDK `canvas-test` example.
The existing WIT shape variants are unchanged. All these additions remain API
level **28**, which has not yet been released.

## API level 29: server behaviour hooks

Server mods with `world` opt in using `server-hooks.set-behaviour-hooks(config)`
and `watch-blocks` / `watch-items`. Flags default false; filters start empty.
Each filter list holds at most 64 exact namespaced ids or `namespace:*`, including
vanilla ids. Global `*` is rejected. Invalid lists leave the previous list intact.

The SDK adds `ServerMod` methods with allow/no-op defaults:

| Family | Delivery and result |
|---|---|
| `block-breaking` / `block-placing` | Before destruction or engine placement; `Decision::Cancel` keeps the block and item. Existing post-hooks stay unchanged. |
| `block-interacted` | Before block use; includes face, relative hit coordinates, hand, held item and sneaking. Cancel skips level-28 `block-used`, vanilla use and follow-up use packets that tick. |
| `block-neighbour-changed` | Native neighbour observations, delivered after the engine turn; `from` is the changed block id. |
| `block-random-tick` | Engine-selected random ticks, including content blocks with `random_ticks`; observations after the engine turn. |
| `block-scheduled-tick` | A timer requested by that mod with `world.schedule-tick`, while the exact state remains loaded and unchanged. |
| `item-used-on-block` / `item-used` / `item-hit-entity` | Native item/attack hook points, cancellable, filtered by item id. |
| `item-use-finished` | A watched item's timed use completed; observation only. |
| `item-picked-up` | Cancellable native ground pickup; opt-in flag without ids. |
| `chat-sent-filter` | Allow, cancel or replace (max 256 chat characters); opt-in flag without ids. Replacements preserve the signed body and use unsigned display content. |

Each family has **32 calls per mod per player per server tick**, across all
dimensions, with the normal hook fuel limit. Past the limit the block, item,
pickup and chat vetoes refuse the action (login too) and other events are
skipped. Trapped and timed-out guests allow actions; failures log once and
faulty guests stop. With no matching
opt-in/export there are no guest calls. Block and inventory prediction is
corrected through the server's existing acknowledgement/update paths.

`world.schedule-tick(dimension, pos, delay-ticks)` returns an error for invalid or
unwatched/unloaded blocks, delays outside **1..=72000**, or more than **256 pending
entries per mod**. Timers silently disappear on block changes or chunk unloads.
They are **not persisted across restarts** and are cleared on world close/reload.
Vanilla's own scheduled ticks remain separate.

Cancellable damage and drops are deferred because their native hooks lack a safe
runtime context or run after inventory removal. See [Phase A-1 design and precise
semantics](api-expansion-a.md), including callback ordering, budget fall-through,
and the server-only [behaviour demo](../mods/official/behaviour-demo).

### API level 29, part 2: stack data

Server capability `world` adds `player-stack-data`, `container-stack-data`,
`player-held-data` and their `set-` counterparts. UUID or exact online names;
main inventory slots 0..35, hotbar first; held means main hand. Data is a UTF-8
string of at most 1024 bytes stored under the calling manifest id in vanilla
`minecraft:custom_data`; mods may encode JSON/base64. No other key/component is
accessible. `None` removes the key and an empty component, restoring plain stack
merging. Saves, cloned/transferred stacks, client packets and `display-key`
already carry this component. Different data cannot merge; equal data can.

Writes are deferred and revalidated against the slot's item/count/components;
changed/empty slots cancel, as do a changed selected slot for held writes.
Bulk container writes only; viewers and player inventories sync. The 64 requests
per mod per tick are shared with storage moves and creation with data.
`give-item-with-data` shares give's 100 stacks/call and overflow behavior;
`spawn-item-with-data` shares the 16 spawns/tick budget and legal stack limits.
Creation is deferred too. `player-stacks-with-data` and
`container-stacks-with-data` return the additive `stack-info-with-data` record;
existing records are unchanged. SDK wrappers are generated in `server::world`.
`player-held-data` is usable in item callbacks without changing their ABI; it
reads the current main hand (after consumption for finish-use, never a pickup's
ground stack). Mods using none of these imports incur no data extraction cost.

The [behaviour demo](../mods/official/behaviour-demo) increments held stick data
on a main-hand lectern click, logs the counter and registers `/stickdata` to
report it without renaming the item. See [Phase A's data contract](api-expansion-a.md#a-2-per-stack-custom-data-also-level-29)
for errors, reservations, limits and coverage. Block-entity data is Phase B.


## API level 30: server menus and machines

Server capability `world` adds `menus.open-menu`, `set-menu-items`, `close-menu`
and `inventory-slot`, with optional `ServerMod::menu_clicked` / `menu_closed`
callbacks. Display menus use stock chest screens with 1–6 rows. They contain
copies: the host never moves inventory or cursor stacks on a display click.
There are 64 menu writes and 64 clicks per mod per server tick; block-origin
menus enforce 8-block reach. Only online server players can receive them.

Content block JSON may declare a real `container` with 1–54 slots (255 with a
[screen](#api-level-124-declared-chests-and-container-upgrades)), title,
`faces`, `insert`, `extract` and `results`. Its default chest-like menu uses the
engine's real container rules, hoppers/droppers honor its sides, results are
take-only, and comparators measure fullness. Existing storage/stack-data calls
work on it. An interaction hook returning cancel may replace the default menu.

`world.block-data` / `set-block-data` save only the calling mod id's string
(maximum 4096 UTF-8 bytes) with the block entity. Writes apply after hooks with
preimage checks and share the 64 storage move/data-write budget. Read data in
`block-breaking` before removal if a tagged drop should keep it; stack data
still has its independent 1024-byte bound. Scheduled machine work uses the
existing `world.schedule-tick`: chunk unload drops pending ticks, and
`world.time(...).game_time` supports catch-up logic.

`world.destroy-block` reuses tool loot/removal and can return collected stacks,
including read-only saved component bytes; 64 requests/mod/tick. Oversized
collection spawns the intact drops and returns an error after the break.
`set-break-progress` queues -1/0–9 cracks within 64 blocks, 64 requests/mod/tick,
with a distinct negative id per mod. No fake players, fluids, energy or pipes.
See [Phase B](api-expansion-b.md) for signatures, exact limits, lifecycle,
collection semantics and the two-part `mods/official/machine-demo` live scenario.

## API level 31: player events, setters and world effects

Part 1 of Phase C adds sixteen imports, no export. Server capability `players`:
`deaths`/`respawns` (last tick, at most 256, reading does not consume), `vitals`
and `effects` (start-of-tick snapshot), the deferred setters `set-health` (never
kills or revives), `hurt` (armour applies, can kill), `set-food`,
`give-experience`, `give-levels`, `clear-effects` and `play-sound-to` (64
changes per mod per tick), and the synchronous `clear-items` (item id, item tag
or this mod's stack data; destroys items, creative included; 64 calls per mod
per tick). Capability `world`: `spawn-particles` (64 calls, 4096 particles),
`explode` (radius <= 8, 4 per tick, `mob_griefing` off keeps blocks and fire),
`make-block-fall` (preimage-checked, 16 per tick, never creates blocks) and
`fluid-flow`. Scoreboards, teams, boss bars and tags/registries/loot are part 2.
See [Phase C](api-expansion-c.md) for exact limits and the
`mods/official/phase-c-demo` live scenario.

## API level 55: client display reads, item details and incoming chat

Capability `game-read` adds three client-only reads. `objectives()` lists the
client-known objective names, plain display names and criteria. `scoreboard()`
returns the sidebar selected for the local player (including the team-specific
slot fallback), its plain title and at most 15 visible lines in the HUD's exact
order. Each line retains the raw owner/value as well as the formatted display
name and score. `tab-list()` returns the plain custom header/footer and at most
80 listed players in the HUD's order, with profile/display names, vanilla game
mode id, latency, list order and their score in the `list` objective when known.
These reads need no Tab-key press or screen. On the title screen objectives is
empty and the other two are `None`; no server-only data is synthesized.

`game.item-info` adds the full stack's item id/count, plain hover name, ordinary
tooltip lines after that name, and explicit components in vanilla item syntax.
`container.slot-details(slot)` reads this through the same live menu bridge as
`container.state()`, so earlier prediction in the callback is visible;
empty/invalid slots and closed/creative screens return `None`.
`input.held-details()` reads the main hand as of the current snapshot and is
`None` when empty or on the title screen. Components are capped at **65536
characters**, retaining only whole leading entries at the cap so the syntax is
never cut through a token. Existing held/container records are unchanged.

Capability `chat` adds `set-incoming-filter(on)`, default off. Opting in enables
the optional `chat-events.filter(incoming)` export. Its record carries current
plain text and JSON component, system/overlay flags, canonical sender UUID (the
nil UUID for system/disguised messages), and optional registry chat-type name.
Returning `allow` continues, `replace(text)` installs literal replacement text
for the next mod, and `suppress` stops processing and vanilla display. Mods run
in load order after native pre-display hooks; the existing `events.chat` hook
remains an unchanged post-display observation. Replacement JSON is rebuilt for
the next callback. Mod output is drained on allow, replace, suppress and
failure paths. The SDK exposes this as `Mod::incoming_chat` and
`IncomingChatDecision`; older components without `chat-events` still load.

## API level 56: container title, wall clock and slot-click veto

Capability `game-read` adds `game.wall-clock-ms() -> u64`, the host's UTC Unix
epoch milliseconds, including on the title screen. It is independent of world
time and may jump when the system clock changes; a clock before the epoch returns 0.

Capability `container` adds `container.title() -> option<string>`, a live
server-sent menu title clipped to 256 characters. This includes single player
and LAN menus. Closed/creative screens and menus without a known title return `None`.

The optional `container-clicks.veto(slot: u32, button: u32, shift: bool) -> bool`
export runs after `container-events.pointer` on a left/right slot press, before
vanilla handles it. Any `true` cancels the press, its drag and release click,
including double-click collect. All mods are asked in load order, with Shift
latches applied. Keyboard swaps/drops and explicit `container.click()` calls
are unaffected. The SDK exposes `Mod::container_click_veto`, defaulting to `false`;
older components without the export still load. Traps stop only the failing mod
and contribute no veto. Mod output is drained whether the press is vetoed or allowed.

## API level 57: http, with host consent

Capability `http` and the manifest key `http-hosts = ["host.example"]` (at most 16
public lowercase DNS names, no duplicates) let a client mod call `http.get`. Only
those hosts are reachable; any other host returns `host-not-listed`. The broker
caps a body at 8 MiB, 16 MiB of wire traffic per hour, 10 requests per minute, 8
pending requests, 16 cached answers, a 5 s connect timeout and a 20 s total timeout.
The answer is delivered once through the export `http-events.response(id, outcome)`.

API 67 adds `http.fetch(request, max-age-seconds)` (GET, POST or PUT, at most 32
headers and 1 MiB body) and optional `http-chunk-events.chunk` delivery in 64 KiB
slices, at most 1 MiB per frame; `http.read` reads a slice during that callback.
API 82 adds `http.send(request, max-age-seconds)` with any HTTP token method except
CONNECT, up to 64 headers (16 KiB total), up to 10 redirects only to HTTPS targets
on the manifest's hosts (301/302/303 follow standard method/body changes; credentials
are stripped when the host changes), and optional host rustls settings: up to 16 extra
DER trust anchors, a client certificate chain/key for mTLS, and a minimum TLS
version. Built-in roots stay trusted and certificate verification cannot be disabled.
Host, Content-Length and Accept-Encoding must match the URL/body or ask only for
gzip/identity; framing and hop-by-hop headers (Transfer-Encoding, Connection,
Keep-Alive, Upgrade, TE, Trailer, Proxy-*) are refused. Invalid methods, URLs,
headers, redirect targets or TLS material fail before a request is queued.

Consent is stored with the mod list in `horizon-mods.txt` as `grant.<id>:host,host`.
Turning a mod on records its hosts. If the manifest's host list later changes, the
mod stays off until the player turns it on again. The `http-events` and
`tooltip-events` exports repeat their types instead of `use`-ing the imported
interfaces, so the component does not gain an import the manifest must declare.

## API level 58: tooltip lines

Game call `game.set-tooltip-hook(on)` opts a client mod in. The export
`tooltip-events.lines(item) -> list<string>` then runs for the item the player hovers,
and its lines are appended under the vanilla tooltip. At most 8 lines of 256
characters are kept per mod. Answers are cached per item for about one second (20
ticks), so a steady hover makes no guest call.


## API level 59: lifecycle and reload observations

Client mods with `game-read` may implement `Mod::start_tick(tick)`, `end_tick(tick)`,
`shutdown()`, `connect(world_id)`, `world_unload(world_id)` and `disconnect(world_id)`.
The guest namespace is `horizon:mods/client-events@0.1.0`. Start/end bracket each
client clock step, including title screens and paused steps; `events.tick` runs
inside them when playing. Start sees the tick counter before the step, end sees
it afterwards. A failed client tick has no end notification. Shutdown fires once
on orderly exit, after any remaining world-unload and disconnect notifications.

Connect fires once when the first player world becomes ready. The ID is exactly
`game.world-id`: `sp:<save folder>`, `mp:<address>` or `mp:lan`. World-unload fires
once when dropping a loaded world, including dimension travel and reconfiguration;
these keep the connection ID and do not reconnect. On travel the replacement level
may already exist; no old-world read view is promised. Disconnect follows the last
world-unload, before the connection is discarded. Unloads before the first ready
player world have no notification. These are observations and cannot cancel travel.

`Mod::reloaded(version)` uses `horizon:mods/reload-events@0.1.0`, capability
`game-read`. `server::ServerMod::reloaded(version)` uses
`horizon:mods/server-reload-events@0.1.0`, capability `world` (with its existing
experimental opt-in). The client fires after successfully applying a resource pack;
the server fires after replacing datapack tables, recipes and advancements.
Initial loads and failed reloads do not fire. Each runtime's version starts at 1,
increases on each completed reload, survives guest hot reload, and resets when the
runtime is replaced. At `u64::MAX`, further reloads do not notify. Client resource
versions and server datapack versions are independent; this is not a network event.

All observations run synchronously in mod load order with an independent existing
event fuel/time budget per listener. A trap or budget overrun disables only that
mod; later listeners still run. Missing or wrongly typed exports are silent,
including pre-59 packages. SDK defaults are no-ops. These callbacks grant no new
filesystem/network access, packet access, engine pointers or cross-mod namespace rights.

## Porting a Java mod: the reproducible path

The hook mapping is [docs/api/hook-catalog.md](api/hook-catalog.md) (generated from `docs/api/hook-catalog.json`; a test checks every symbol against the WIT contract and the API registry). A row is *supported* only with a behavioural test; engine rows record the host work still needed, and nothing here claims parity with a Java loader.

1. Intake (reads the jar as data, never runs it): `horizon-port-pack intake <mod.jar|profile.json> --out intake.json`. Unknowns are listed, not guessed.
2. Starter: `cargo horizon-mod new <dir> [--sdk-path <dir> | --sdk-rev <sha>]` (pins the SDK, by default to the CLI's own build revision).
3. Build and test: `cargo horizon-mod build`, `cargo horizon-mod test`.
4. Artifact authority: `cargo horizon-mod check <file.hmod> --json`.
5. Report: `cargo horizon-mod port-report <file.hmod> --intake intake.json --out report.json` (host revision, SDK pin, toolchain, capabilities, package SHA-256, minimum API, unmapped mixins).

## API level 60: server world events

API 60 adds optional `server-events` exports, enabled independently through
`server-hooks.set-world-hooks(WorldEventConfig)` (capability `world`, server only).
Existing records, exports and packages stay compatible; missing exports are silent.
All flags default to false. SDK `ServerMod` methods default to allow/no-op.

API 74 adds `tnt`, `falling-blocks`, and `projectiles` flags to
`WorldEventConfig`. Each flag opts that mod into `entity-spawned` and
`entity-untracked` for that family; it does not enable events for other entity
kinds. These cover primed TNT, falling blocks, and fired projectile entities
tracked by the server. Existing `entity-spawned` and `entity-untracked` flags
continue to cover all entity kinds.

- `player-logging-in(name, address)` runs on the server thread before authentication,
  configuration or player creation. The name is unverified; address is the connection
  peer before proxy forwarding. First `deny` wins. Reasons are plain text, nonempty,
  at most 256 characters without controls; invalid reasons use vanilla's generic
  refusal translation. Connection threads wait at most 30 seconds, then disconnect.
- `player-changed-dimension(player, from, to, at)` observes completed arrival,
  including portal travel and cross-dimension teleports, not same-dimension respawns.
- `chunk-loaded(dimension, chunk, generated)` observes actual server admission before
  saved entities join; `chunk-unloaded` observes eviction and idle-level closure and
  discards pending scheduled block callbacks. These are not client chunk sends.
  Final server shutdown remains a lifecycle event rather than synthetic evictions.
- `entity-spawned(dimension, id, kind, loaded-from-disk)` follows accepted native
  admission to level tracking, including disk loads and portal arrivals.
  `entity-untracked` observes tracking removal, death or chunk eviction. These are
  level events, not individual players' pairing events. The existing host entity
  lists define coverage; unsimulated displays/markers/interactions are excluded.
- `living-damage(dimension, id, kind, attacker, amount, damage-type)` runs after
  native before-damage and API 48 player-damage, before reduction. It covers the
  shared player/mob/dragon hurt adapters; armor-stand destruction interactions are
  outside this numeric damage contract. `allow` retains the amount; finite,
  nonnegative `replace` values compose. First `cancel` skips later listeners and
  applies no damage. Invalid replacements allow. `living-damaged` observes positive
  applied health/absorption loss after reduction, before death protection. Refused,
  canceled or zero-loss hits have no after event. Unknown attackers are `none`.
- `entity-loot` composes the lists passed through native loot hooks (player death
  inventories and mob loot/equipment), after native edits and before API 38's
  first opted-in death-drop claimant. Late special drops outside that path are not
  rewritten. Each listener receives prior edits. `allow` preserves them; `cancel`
  empties the list and skips later listeners. `edit` removes indices from that
  listener's input, then appends in order. Duplicate/out-of-range indices are ignored.
  Each input/output list, removal list and append list is limited to 256 entries;
  inputs above the bound bypass unchanged. Appends require valid item IDs, count
  1..99 within the host item's maximum, and valid component patches <=512 bytes.
  Invalid edits are ignored atomically, retaining earlier listeners' changes.

Every family runs in mod load order, at most 32 calls per mod per server tick,
with the existing event fuel limit. Budgets are independent; exhaustion allows
or drops observations, with one warning per mod/family. A trap or timeout stops
only that mod; later listeners continue with the last accepted amount/list.
Damage callbacks run with a snapshot and no live mutable world loan; their writes
are queued for the ordinary server-mod flush. Lifecycle observations likewise do
not load chunks or recursively tick entities.

The behavioral fixture is `fixtures/ports/world-events60`; tests call all nine
symbols with two independent mods, a pre-60 export surface, opt-ins, budgets,
invalid replies, cancellation, composition and trap/fuel isolation. Custom
entity classes and arbitrary AI goals are the separate API level 78 contract
below.


### Shared provider transfers (API 61)

A server mod with experimental `lookup` and `net` capabilities can negotiate
with another independently built mod: `lookup.find(block, id, "horizon:transfer")`
returns its manifest id and label; `net.call-mod(owner, "quote", bytes)` calls
its optional `net-events.request` export synchronously. The SDK callback is
`ServerMod::request`; its default returns `None`. Old packages need no new
exports. Missing exports return `None` silently; stopped, busy or unknown
providers return an error. Calls are available after initialization. The
provider sees the caller's authenticated manifest id; payload formats belong
to the two mods. Both endpoints need `net`. Method names use `[a-z0-9_.-]{1,64}`;
requests and replies have a 4096-byte limit. Each mod gets 16 outgoing and 16
incoming attempts per tick, including invalid attempts. Nested requests,
including calls to self, are refused. Provider callbacks use the ordinary
bounded event work allowance. A trap or work overrun stops only the provider,
discards its queued outputs and restores energy/fluid reservations; the caller
receives an error. Other host calls keep their existing immediate semantics.
An oversized reply errors and discards queued outputs without stopping the provider.

Requests execute in caller order. Successful provider outputs precede the
caller's subsequent outputs. `None` declines the quote; the caller cancels its
transfer by queueing nothing. There is no broadcast request listener or new
listener priority. The optional request export does not change existing
next-tick `net-message` delivery or block listener ordering.

`world.transfer-items-batch(dimension, legs)` queues 1..8 inventory transfers
as one group. It requires `world`, permits 8 group attempts/mod/tick and shares
`transfer-items`' 64-call/256-item budgets. Per-leg validation and charging
follow `transfer-items`; a rejected group keeps charges already incurred.
Any queue-time error queues no legs. After earlier outputs,
the server runs legs in list order; each may move fewer items than quoted.
If any leg moves zero, it restores every inventory and hopper cooldown touched
by the group and sends no container notifications. On success, notifications
(in coordinate order) and container synchronization happen after all legs. Double chests are one
inventory; composters are excluded because they change block state. All legs
name one loaded dimension. Existing individual transfers keep their per-move
semantics; a later failed individual call does not roll back an earlier one.

### Shared fluid tanks (API 62)

Experimental server capability `fluids` exposes `fluid-side`, `stored-fluid`,
`set-fluid-capacity`, `insert-fluid`, `extract-fluid`, and `transfer-fluid`
through SDK `server::fluids`. A loaded content block entity starts with an
uninitialized tank; vanilla blocks have no tank. Capacity is initialized once
at 1..1,000,000 millibuckets; repeats of the same capacity succeed, changes
error. Each store holds one fluid kind. Water and lava use `minecraft:water`
and `minecraft:lava`; custom fluids use valid non-`minecraft` resource ids of
at most 256 bytes, matching native tank identifier rules. There is no custom
fluid registry. This storage is independent of native multi-tank storage and
`world.fluid-flow`, which continues to observe vanilla currents.

All calls, including reads and invalid attempts, share 64 attempts/mod/tick.
Reads of any side return the whole tank; absent, unloaded or malformed stores
return `None`. Writes reserve amounts across all mods in the tick, so later
reads and writes see earlier promises. Outputs commit in existing hook/load
order after earlier outputs. Inserts/extracts return the queued amount; live
commit rechecks capacity and kind and can reduce it. Emptying a tank clears
its kind. Transfers validate both stores before changing either and preserve
fluid quantity; same-store or cross-dimension transfers error. Loaded
positions, matching kinds and initialized capacities are required. No new
listener export is needed: omit a write to cancel it. Failures leave both
endpoints unchanged; successful transfers notify source then destination. A
failing guest does not stop unrelated guests.

Tanks persist in block-entity NBT under `horizon:fluids` (`amount`, `capacity`,
optional `fluid`), through the ordinary chunk save/load path. Malformed data
is refused and preserved. The independently packaged `fixtures/ports/shared-a`
and `shared-b` exercise negotiation, declines, optional exports, failure
isolation, groups, shared reservations and fluid commit conflicts. Live-game
rollback coverage requires prepared resources; live save/reopen and two-client
consistency have not been exercised by those runtime fixtures. The catalog's
full-review baseline stays API 60; only these two rows are reviewed by C1.

### API level 68: server state callbacks

Experimental server capability `server-state` is an additive server-state
import and optional `server-state-events` export in the SDK's
`server-state-mod` world. It is separate from `horizon-server-mod`, so legacy
server components keep their import and export lists and still instantiate.
A server mod whose manifest lists `server-state` (in both `capabilities` and
`experimental`) has the callback exports bound only when the component uses
the additive world; a component importing `server-state` without the manifest
capability is refused at load. Mods using `export_server_state_mod!` enable
the SDK Cargo feature `server-state-mod` so the packaged component advertises
the full world metadata.

`server-state.subscribe(advancements, changes, score-values)` selects the
three event families independently for that mod. `advancement-added(player,
advancement, criteria)` runs in load order; returning `true` refuses the
advancement grant. `team-changed(team, action, members, state_changed)` runs
in load order; returning `false` refuses the team mutation. First refusal
wins. A guest trap or fuel overrun allows the action (fail open), stops only
the offending mod, discards its pending outputs, and later mods still receive
the event. `score-changed(objective, holder, owner, value)` is observe-only:
changes are queued per subscribed mod (up to 1024 pending) and delivered in
order on the next `server_tick` (at most 256 per mod per tick, the rest wait);
a mod decides 256 advancement grants per player and 256 team changes per tick.
Past that the mod keeps running and the change is refused.

The runtime fixtures
`fixtures/ports/server-state` and `fixtures/ports/server-state-legacy` and
`crates/horizon-mods/tests/server_state.rs` exercise subscribe and callbacks,
refusals, score batching, trap isolation, missing capability and legacy
instantiation. Boss-bar observation is not part of this callback contract.

The server asks `advancement-added` before a trigger, `/advancement grant` or
`advancements.award-criterion` grants the listed criteria; `player` is the
player's id. It is not asked about the `minecraft:tick` criteria a network
player gets when they join or data packs reload. `/team` asks `team-changed`
about the team as it is now, with the action `create`, `remove`, `modify`,
`add-member` or `remove-member`; `state_changed` is false when everyone to add
is already on the team. A player who joins another team is first a
`remove-member` of the old one. A refusal fails the command. Teams that mods
change through `teams`, team tags of saved entities and dead entities leaving
their team are not asked about, and a change a mod makes from inside its own
callback asks no mod. Scores are compared once a tick, so a holder has one
`score-changed` a tick with its last value, or none when it was reset; `owner`
is the player id when the holder is an online player.

### API level 68: raw server use callbacks

Experimental server capability `server-use` is an additive server-use import
and optional `server-use-events` export in the SDK's `server-use-mod` world
(enable Cargo feature `server-use-mod` with `export_server_use_mod!`). It is
separate from `horizon-server-mod`, so legacy server components keep their
import and export lists and still instantiate. A server mod whose manifest
lists `server-use` (in both `capabilities` and `experimental`) has the
callback exports bound only when the component uses the additive world; a
component importing `server-use` without the manifest capability is refused
at load.

`server-use.subscribe(use, interact, attack)` selects the use
(`before-use`/`after-use`), block-interaction (`after-interact`) and attack
(`before-attack`) families independently with no item or block watch list.
`before-use(player, item, block, entity, ctx)` receives the item, optional
block `(state, x, y, z)` or entity id, and context `(hand, sneaking, hit,
face)`; `before-attack(player, entity, item)` runs before an attack. Both run
in load order and return `allow`, `cancel` (stop the action and later mods)
or `finish` (allow the action and stop consulting later mods). A trap or fuel
overrun allows the action, stops only that mod and discards its outputs. Each
mod hears 256 callbacks per player per tick across all four; past that it keeps
running, the player's uses and attacks are cancelled and the `after-` callbacks
are skipped. `after-use(player, item, consumed)` and
`after-interact(player, block, changed)` observe completed vanilla effects; a
trap stops only that mod. The runtime fixtures `fixtures/ports/server-use`
and `fixtures/ports/server-use-legacy` and
`crates/horizon-mods/tests/server_use.rs` cover each callback, subscription
filtering, decisions, trap isolation, budget, missing capability and legacy
instantiation.

### API level 88: living-entity combat events

Experimental server capability `living` is an additive `living-hooks` import
and optional `living-events` export in the SDK's `living-mod` world (enable
Cargo feature `living-mod` with `export_living_mod!`). It is separate from
`horizon-server-mod`, so legacy server components keep their import and
export lists and still instantiate; a component importing `living-hooks`
without the manifest capability is refused at load.

`living-hooks.subscribe(LivingConfig)` selects the knockback, fall, heal,
breathe, shield, totem, equipment, mob-effect, critical, sweep, arrow,
projectile and target families independently, all off by default.
`knockback(dimension, entity, kind, attacker, strength)` runs before hurt
knockback and `cancel` removes it; `falling(dimension, entity, kind,
distance)` and `healing(dimension, entity, kind, amount)` return `allow`,
`cancel` or `replace(f32)` (finite and nonnegative; invalid values allow);
`shield-block(dimension, entity, kind, attacker, blocked)` lets a mod
pierce the block. Cancelling `critical-hit` or
`sweep-attack(dimension, attacker, entity, kind)` removes the critical
multiplier or suppresses the area attack. Cancelling
`projectile-impact(dimension, projectile, kind, hit_entity, hit_block)`
keeps the projectile flying. Cancelling
`target-changed(dimension, entity, kind, from, to)` keeps the previous
target. The optional entity IDs represent acquiring or losing a target.

`breathe(dimension, entity, kind, air, max_air,
drowning)`, `totem-used(dimension, entity, kind, item)`,
`equipment-changed(dimension, entity, kind, slot, from, to)`,
`mob-effect-changed(dimension, entity, kind, effect, added)`,
`arrow-nocked(player, item)` and `arrow-loosed(player, item, power)` are
observe-only: vanilla keeps the recovery, burn-out and shot decisions.
Callbacks run in load order and the first cancel stops later mods; a trap or
fuel overrun fails open (the vanilla combat step proceeds), stops only that mod
and discards its outputs. Each family has its own budget per mod per server
tick: 8192 callbacks for `breathe`, 256 for the others. Past it the mod keeps
running: `knockback`, `critical-hit`, `sweep-attack` and `projectile-impact`,
which players can flood, are cancelled and the other families are skipped.

The runtime fixtures `fixtures/ports/living88` and
`fixtures/ports/living88-legacy` and `crates/horizon-mods/tests/living88.rs`
cover each callback, subscription filtering, veto and replace composition,
trap isolation, budget, missing capability and legacy instantiation.

The integrated and dedicated servers dispatch these events on the simulation
thread. The component receives IDs and values. A living subscription alone
enables the callbacks. Bow and crossbow draws are reported only after use
starts. A charged crossbow reports power 1 once per shot. The impact veto
covers the shared projectile tick, thrown tridents and thrown potions.

Each AI target change is decided before the next goal sees it, including
acquisition and release within a single goal. The veto also applies to
brain targets, server mod orders, taming and forgiveness after a player
dies. It preserves the attack target only. Taming, sitting and changes to
anger timers still take effect. Equipment slots report item IDs, with
`-` for empty. Effect updates report additions and removals, including
expiry and clearing, without a separate event for duration refreshes.

The engine tests in `crates/horizon-client/src/server_damage.rs` and
`crates/horizon-client/src/game/living88_tests.rs` use the same SDK fixture.
The latter needs prepared 26.3 resources in `HORIZON_TEST_RESOURCES` and
runs with `cargo test -p horizon-client --lib --features mods living88 -- --include-ignored`.

### API level 99: entity travel, attack, ticks, spawns and roles

Experimental server capability `server-entity-travel-attack` is an additive
`server-entity-travel-attack` import plus optional
`server-entity-travel-attack-events` export. Add the capability to both
`capabilities` and `experimental` in `horizon-mod.toml`. The SDK feature is
`server-entity-travel-attack-mod`: implement
`server_entity_travel_attack::Guest` and call
`server_entity_travel_attack::export!(Hooks)` beside `export_server_mod!`.
Legacy server components keep their import and export lists and still
instantiate; a component importing the new interface without the manifest
capability is refused at load with `uses capability
server-entity-travel-attack`.

`server-entity-travel-attack.subscribe(EntityConfig)` selects `attack`,
`travel`, `tick-pre`, `tick-post`, `finalize-spawn`, `mob-spawn` and
`block-entity-tick` independently, all off by default. Callbacks run in load
order; the first cancel or valid redirect stops later mods. A trap discards
that mod's output, stops only that mod and fails open. Budgets per mod per
server tick: 256 attack callbacks, one more of which stops the mod; and, since
the world decides how many there are, 1024 travel, 1024 spawn, 8192 entity
tick (pre and post together) and 8192 block-entity tick callbacks, past which
the rest of that tick goes on without asking the mod.

- `attack-entity(dimension, attacker, target, target-kind, item) -> decision`
  runs before a player's melee attack; `cancel` suppresses damage and
  knockback (alongside the existing Fabric before-attack hook).
- `travel-to-dimension(dimension, entity-id, entity-kind, to) ->
  travel-decision` runs before a player, mob, item, projectile or vehicle goes
  through a portal; `allow`, `cancel` or `redirect(id)`. Malformed redirect
  ids are ignored; the engine only accepts the three known dimension ids, not
  the dimension the entity is in, and not the Nether while the
  `allow_entering_nether_using_portals` rule is off. A redirected entity
  arrives as if through that dimension's own portal: at the End's platform, or
  at a Nether portal at the scaled position. A ridden vehicle is asked first,
  then its riders, who go where it goes; any of them can cancel the trip.
  Teleports by commands are not asked.
- `entity-tick-pre(dimension, entity-id, entity-kind) -> decision` can stop
  one entity's tick; `entity-tick-post(...)` observes entities whose tick ran.
- `finalize-spawn(dimension, entity-kind, pos, reason) -> decision` and
  `mob-spawn(dimension, entity-kind, pos, reason) -> decision` veto a mob
  spawn; `cancel` refuses the spawn.
- `block-entity-tick(dimension, x, y, z, block) -> decision` runs before a
  mod block entity ticks; `cancel` skips that tick.

`register-villager-role(VillagerRole)` and
`register-item-prototype(ItemPrototype)` register shared, mod-owned entries
with namespaced ids (reserved `minecraft:`, `c:`, `horizon:` refused), role
names 1..=128 characters without controls, work-block/biome resource ids or
empty, prototype item resource ids and component patches up to 4096 bytes.
Caps are 64 roles and 256 prototypes per mod; ids from different mods may not
collide. Registrations are removed when their owning mod stops. A villager
role carries id, name, work-block and biome; an item prototype carries id,
item id and optional component bytes. The server installs what changed at the
start of its next tick.

- An unemployed villager takes a role up at its work block, before the vanilla
  profession of that block if there is one. A role with a biome is only for
  villagers of the type that biome gives; one without a work block is only set
  through `VillagerData`. Its trades are the data pack trade sets
  `<role id>/level_1` to `<role id>/level_5`; without them the villager shakes
  its head. Saves hold the role id, so a villager keeps its role while the mod
  is away. The network protocol has no custom professions: clients see an
  unemployed villager, with the role's name as the trading title. A hero of
  the village gets the unemployed villagers' gift.
- `ItemStack::new` with a prototype's id makes the prototype's item with its
  components, so `give-item`, `spawn-item`, container slots and loot can name
  it. The components are a compound as network NBT bytes. The stack is an
  ordinary one of the real item: neither saves nor packets see the prototype's
  id. A patch that cannot be read, an unknown item or the id of a real item is
  logged and leaves the prototype out. `/give` does not know prototype ids.

The runtime fixtures `fixtures/ports/server-entity-travel-attack` and
`fixtures/ports/server-entity-travel-attack-legacy` and
`crates/horizon-mods/tests/server_entity_travel_attack.rs` cover all ten
symbols, exact arguments and decisions, subscription filtering, redirect and
cancel composition, capability denial, trap isolation, budgets and legacy
instantiation. The engine tests in
`crates/horizon-client/src/game/server_entity_travel99_tests.rs` run the same
fixture through the game's own attack, spawn, tick, portal, villager and item
paths. They need prepared 26.3 resources in `HORIZON_TEST_RESOURCES` and run
with `cargo test -p horizon-client --lib --features mods travel99 -- --include-ignored`.

## API level 78: entity AI

Experimental server capability `entity-ai` adds the `entity-ai` import and an
optional `entity-ai-events` export in the SDK's `entity-ai-mod` world. The
legacy `horizon-server-mod` and other server worlds do not mention either
interface, so existing components keep instantiating; a pre-78 mod simply has
no `entity-ai-events` export, which the host treats as silent. Add `entity-ai`
to both `capabilities` and `experimental` in the manifest. The server-only
capability requires the mod's imports; missing capability fails the import
check with `uses capability entity-ai`.

A mod registers up to 32 custom entity classes with
`entity-ai.register-class(EntityClass)`, replaces one by registering the same
local name, or removes one with `remove-class`. Each class is cloned from a
loaded mob template (vanilla or content) or a previously registered class of
the same mod, and installed in the live game as `<mod id>:<local name>`. Local
names and goal names must match `[a-z0-9_-]{1,64}`. Class templates must be
valid resource ids and cannot be the class itself; a template is checked
against the current snapshot's loaded templates once the world is open (during
`init`, before a snapshot, any valid template id is queued and applied when the
game can resolve it). Sizes are finite: width and height 0.0625..=16,
eye-height 0..=height; categories are the eight vanilla entity categories
(`creature`, `monster`, `ambient`, `axolotls`,
`underground_water_creature`, `water_creature`, `water_ambient`, `misc`);
max health and attack damage 1..=1024 and 0..=1024, movement speed 0..=4,
follow range 1..=128. Registration and removal queue `EntityClass` /
`EntityClassRemoved` outputs for the game; a stopped mod's classes are removed
from the live game. The class's base stats are also exposed as the normal
`minecraft:max_health`, `minecraft:movement_speed`, `minecraft:attack_damage`
and `minecraft:follow_range` attributes. Spawning uses `entities.spawn` with
the class's own kind; a mod may spawn its own registered class even before the
game snapshot lists it, and normal content-mod mob kinds continue to work.

`entity-ai.set-goals(class, list<goal>)` replaces a class's goal list
atomically (at most 16 goals, unique names, priority 0..=10, `flag-bits` using
bits 0..=3); `goals(class)` reads it back and `classes()` lists this mod's
class names in registration order. Each server tick, for every loaded entity
whose kind is one of that mod's classes, the host sorts goals by priority then
name and invokes the mod's optional
`entity-ai-events.goal-tick(mob, goal, active) -> bool` callback. `active` is
the goal's kept state from the previous tick. The return value is the new
active state. The first kept goal locks each flag bit it uses, so later goals
sharing any of those bits are skipped (and marked inactive) for that tick;
goals with no flags never conflict. The callback receives a snapshot entity
and can issue ordinary entities orders through the existing `entities` API.
At most 32 goal callbacks fire per mod per tick; excess goals are skipped
until the next tick, and active state is pruned for dead entities. A trapping
or overrunning callback discards that callback's output, stops only that mod
(its remaining goals and hooks do not run), and other mods keep running.

The behavioral fixture is `fixtures/ports/entity-ai78`; tests cover class
registration/replacement/removal and query outputs, prioritized goals,
flag-conflict exclusion, active-state transitions, orders from a goal, own
class spawning, `entities.near` queries, capability-denied loading, a pre-78
component without the optional export, and trap/fuel isolation with a second
independent mod.

## API level 79: runtime registry edits

Experimental server capability `registries-edit` adds the `registries-edit`
import in the SDK's `registries-edit-mod` world. The legacy
`horizon-server-mod` and other server worlds do not mention it, so existing
components keep instantiating. Add both `registries-edit` and
`experimental = ["registries-edit"]` to the manifest; a component importing
it without the capability fails the manifest import check. The server-only
capability needs the mod's imports. No `registries-read` capability is needed
by the edit functions themselves.

The edit API is an additive overlay over the immutable registry snapshot the
game supplies; the base game tables are never mutated. A mod can:

- `register-id(kind, id)` a new block, item or entity id in its own
  manifest-id namespace (`<mod id>:...`); valid resource id required, already
  present in the base registry or any running mod's edits is an error. At most
  256 registered ids per mod.
- `unregister-id(kind, id)` remove an id this mod registered, also dropping
  that mod's tag membership edits for it. It cannot remove base ids or another
  mod's ids.
- `set-tag-member(kind, tag, id, present)` add or remove an existing effective
  registry id in a tag. `present = true` creates an unknown tag;
  `present = false` requires a known tag. It returns whether effective membership
  changed (repeating the same state returns `false`). At most 1024 tag
  membership edits per mod, counting tag/id pairs.
- `clear()` drop all of this mod's registered ids and tag membership edits,
  returning whether it had any.

Every call, including invalid attempts, counts against 64 edit calls per mod
per tick. Ids and tags must be valid resource ids (at most 256 bytes, no
leading `#` on tags); unknown ids and tags are errors. All running mods' edits
are combined in manifest-id order, so later mods override earlier membership
changes for the same tag/id pair. Edits are visible immediately to
`registries-read.list-ids`, `tag-contains` and `tag-members`, and the game
refreshes the mod-visible item and block tag caches from the same combined
overlay. Successful changes queue `RegistryEditsChanged` for the game.

Edits do not add real block, item or entity definitions, models, drops,
recipes, mob behaviour or persistence across a world reload; they change
registry queries and mod-visible tags only. Edits belong to the running mod and
are removed when it stops, traps or reloads; a trap discards the call's output,
stops only that mod and rolls its edits back, while other mods keep running.
The behavioral fixture is `fixtures/ports/registries79`; tests cover init and
command edits, read-after-edit, tag creation/removal, unregister and clear,
invalid/foreign/duplicate ids, budget exhaustion, capability-denied loading,
old-mod instantiation without the import, and trap rollback with a second
independent mod.

### API level 80: extra equipment slots (wearables)

Experimental server capability `wearables` adds the additive `wearables`
import and `wearables-mod` world in the SDK, keeping `container-server-mod`
and earlier worlds unchanged for existing server components. A server mod
lists `wearables` in both `capabilities` and `experimental`; a component
importing `wearables` without it is refused at load. `export_wearables_mod!`
and SDK feature `wearables-mod` package the full world metadata.

`register-slot(kind)` registers or updates one of the mod's slot kinds (name
`[a-z0-9_.-]{1,32}`, 1..8 slots, up to 8 loaded item tags, empty accepts any,
16 kinds per mod) and returns a stable id; updating a kind with stored items
errors. `unregister-slot(name)` refuses while any slot of it holds an item.
`slots(player)` lists the mod's kinds in order and their stacks. `equip(player,
kind, index, item, count)` moves one real stack (1..99) of a matching item out
of the online player's authoritative inventory into an empty slot, preserving
its full component patch; tagged kinds validate items and tags against the
game registry. `unequip(player, kind, index, count)` moves it back into the
inventory (normal merge or overflow drops), preserving components. Failed
calls change nothing; 64 calls per mod per tick are allowed. Slot state persists
per mod in its data directory across reloads and restarts, saved atomically.

API 87 adds `synced-slots(player)` to the same additive `wearables` interface
(level 87, still capability `wearables`): each slot comes back with its
mod-qualified display name (`<mod id>:<kind>`), stored stack and the decoded
`minecraft:attribute_modifiers` of the worn stack. The host merges all running
wearables mods into the per-player `wearables_sync::WearablesSync` snapshot,
saves it per player across reloads, and sends it to Horizon clients over the
`horizon:wearables` custom payload channel whenever it changes. The inventory
screen draws those slots beside the vanilla panel; a local host window's clicks
take a worn stack to the cursor or put the carried stack into an empty slot
through the kind's item-tag check. The modifiers are the stack's component
patch's, else the item's own. The server puts them on the player every tick,
whatever slot group they name, so unequipping, a slot kind removal, a mod stop or trap
clears both the modifiers and the synced UI entries (stored stacks return to
their players on stop). Remote clients receive and draw the synced slots and
their modifiers; slot-editing clicks stay with the host window's authoritative
player.

`fixtures/ports/wearables` and `crates/horizon-mods/tests/wearables.rs` verify
transfers, tag refusal, component preservation, count splitting, reload
persistence, trap output discard and mod isolation, missing capability refusal,
coexistence with a legacy server component, synced slots with decoded
attributes, protocol round-trip and limits, stop cleanup returning items, and
the host UI put/take actions. `crates/horizon-client/src/mod_wearables.rs`
tests the client payload/layout/hit model and client-side rejection of
attribute-bearing empty slots. Vanilla `players.equipment` still reads vanilla
armor and hands only.

### API level 81: shared messaging negotiation, raw payloads and action cancellation

Experimental capability `shared-messaging` (usable on client and server mods)
adds the additive `messaging-ext` import and `messaging-ext-events` callbacks.
Components that opt in with SDK feature `messaging-ext-mod` export
`messaging-ext-events`; legacy worlds and components without the feature keep
their old shape and instantiate unchanged.

`set-schema-version(version)` sets the mod's local schema version (1..=65535;
default 1). `server-schema-version()` returns the client's view of the server's
version and `player-schema-version(player)` returns the server's view of an
online player's version. Typed `messaging` traffic requires matching local and
peer schema versions and refuses mismatches with an actionable error.
`send-raw(name, data)` sends raw bytes of at most 65536 bytes to all peers on
the negotiated channel (`send-raw-to(player, name, data)` to one player), and
`subscribe-raw(names)` registers up to 16 raw channel names that invoke
`messaging-ext-events.raw`. Server mods can observe and cancel player actions
through `messaging-ext-events.action`, which runs before packet handling with
the active token; returning `true` or calling `messaging.cancel(token)` cancels.
Raw payloads, schema negotiation and action callbacks keep their per-tick
budgets; traps discard queued output and stop only the offending mod. A mod
hears 32 actions per player per tick; the player's further actions that tick
are cancelled and the mod keeps running. The client's own outgoing actions past
32 a tick are refused the same way.

`fixtures/ports/messaging-server`, `fixtures/ports/messaging-client` and
`crates/horizon-mods/tests/shared_messaging81.rs` verify typed sends, schema
negotiation and mismatch errors, raw sends and callbacks, action cancellation,
missing capability refusal, trap output discard and coexistence with a legacy
server component. Client prediction may already have run before a server cancel
is applied.


### API level 83: vanilla screen observation and mutation (screens)

Experimental client capability `screens` adds the additive `screens` import
and `screens-host` world, keeping earlier UI worlds and old components
unchanged. A client mod lists `screens` in both `capabilities` and
`experimental`; a component importing it without the capability is refused at
load and server mods are refused the capability.

The game builds one bounded `ScreenSnapshot` from its shared labelled-widget
tree each tick while a `screens` mod runs. `current()` returns `none` on the
title menu, while playing, in mod-owned screens, and for dialog, book and sign
overlays; otherwise it returns the screen id (the same id native screen hooks
use, such as `paused`, `options`, `inventory`, `creative`), its title, and at
most 64 widgets with kind, label, enabled, selected and GUI rectangle. Labels
and titles are clipped to 256 characters and ids to 64. `press(id)` accepts an
enabled button, row or tab and queues a click at that widget through the
game's normal pointer path; `close()` queues Escape on that screen. At most 16
press/close calls are accepted per hook call, and the queued output carries the
screen id so the game ignores mutations for a screen that is no longer open.
A trap discards the call's queued presses, closes and other output and stops
only the offending mod.

`crates/horizon-mods/tests/sandbox.rs` (`screens_observe_clickable_model_and_queue_bounded_mutations`,
`screens_trap_discards_queued_press_and_stops_only_that_mod`,
`screens_capability_is_required_and_old_ui_mods_keep_working`),
`crates/horizon-mods/src/runtime.rs` (`api83_screens_snapshot_is_bounded_and_mutations_are_budgeted`,
`api83_pre_screens_components_still_link`) and `api_level.rs` / `manifest.rs`
cover observation bounds, widget filtering, press/close outputs, per-call
budget, trap discard, capability denial and old-component linking.

### API level 85: engine render stages, world-space and camera layers

Experimental client capability `client-render-stages` adds the additive
`client-render-stages` import, the optional `client-render-stages-events.frame`
export and the SDK module `client_render_stages` (`Mod::render_stage`), with
`world render-stages-host` so components built before API 85 load and run
unchanged. A client mod lists `client-render-stages` in both `capabilities`
and `experimental`; a component importing it without the capability is refused
at load.

`subscribe(stages)` selects the engine stages whose callbacks the mod hears:
`sky` (world pass after sky, before terrain), `terrain` (after terrain and
displacement, before static entities), `entities` (after entities, weather,
borders and see-through, before native primitives), `world` (end of world pass
before the hand), `hand` (after the first-person hand) and `camera` (after the
world and hand). A newly subscribed stage is dirty and hears `frame(stage)`
once on the next frame's stage pass in draw order; a stage stops being dirty
once its callback returns and is dirtied again by `set-world-layer`,
`set-camera-layer` or `subscribe`. Callbacks run only while a world is open,
not on the title/panorama or remote loading screens, and within the frame
work limit. A trap or work overrun discards the mod's outputs, stops only that
mod and takes its world and camera layers with it.

`set-world-layer(stage, layer, shapes)` replaces one world-space layer (an
empty list removes it): lines, box outlines, filled boxes, beams and text, with
optional through-walls drawing, at most 16 layers per stage and 64 shapes per
layer and per stage and mod (a call past the budget drops that stage's layers
and returns an error). Non-finite coordinates/widths are skipped, widths clamp
to 0.5..16, beams to 2048 blocks and text/names clip to 256 characters.
`set-camera-layer(layer, shapes)` replaces one camera layer of fills, quads,
sprites, items or text (empty removes it): at most 16 layers and 64 shapes per
mod; a call past the budget drops all the mod's camera layers and errors.
Layers draw per mod in load order and per layer in layer order, clipped to the
GUI rect; camera layers are hidden with F1 like other camera overlays. Leaving
the world clears layers while subscriptions stay.

`fixtures/ports/client-render-stages` and
`crates/horizon-mods/tests/client_render_stages85.rs` cover callback stage
order, dirty/quiet stages, layer ordering, trap output discard and layer drop,
work overrun isolation, over-budget world/camera layer drops, a component
without the export, capability denial and a pre-85 mod loading unchanged.

## API level 76 and 84: client particles, renderers and mixer gains

Experimental client capability `client-fx` lets a mod use its own pack's loaded
sprite sets (`assets/<namespace>/particles/<path>.json`) and `sounds.json`
events without giving it engine code or file handles. Names are local
`[a-z0-9_.-]{1,32}`; resources must belong to the mod's own namespaces. A trap
or budget overrun stops only that mod and discards its queued particle, sound
and mixer work. Limits are 16 particle kinds (including renderers), 16 sounds,
64 calls per mod per tick, 4096 particles per tick and 256 particles per burst.

API 76 provides `register-particle`, `spawn-particle`, `register-sound`,
`play-sound` and `set-ambient`. API 84 adds `register-particle-renderer` for a
host-owned renderer style: animation (`age`, `loop`, `random`, `first`),
optional frame ticks, lifetime, gravity, friction, spawn velocity and jitter,
start/end size and alpha, and full-bright light. The host validates every
bound and the particle engine applies the style, so mods can define arbitrary
bounded particle look and motion without guest code per particle. API 84 also
adds `set-mixer`, taking up to 11 unique `(sound-source, gain)` entries for the
game's sound categories (`master`, `music`, `record`, `weather`, `block`,
`hostile`, `neutral`, `player`, `ambient`, `voice`, `ui`); gains 0..2 multiply
the player's volume options, unlisted categories stay 1, an empty list clears
the mod's mixer, and the first running mod in load order with a mixer wins.
The mixer is cleared when its mod stops or reloads. Both APIs keep older
components instantiating: components built before API 84 simply import fewer
functions, and mods without `client-fx` are refused if they import it.

## API level 96 server world misc

Declare `server-world-misc` in both `capabilities` and `experimental` on a server mod.
Use `export_server_mod!(MyMod, world_misc)`, call `server_world_misc::subscribe(true)` in
`init`, and implement `ServerMod::world_misc` as in the [fixture](../fixtures/ports/server-world-misc/src/lib.rs).
Use `subscribe(false)` to stop delivery. The [callback](api/mods-reference.md#server-world-misc-hooks)
receives a dimension ID and a value copied from the server. It grants no file or network access.

| Event | Timing and decision |
|---|---|
| `chunk-watch`, `chunk-unwatch` | Observe chunks sent to a player or forgotten on view changes, disconnect, respawn or dimension travel. |
| `chunk-ticket-level` | Observe a loading level change. Level 33 includes chunks outside the tracked range. |
| `vanilla-game-event` | Cancel before vibration listeners hear the event at its block position. |
| `stat-award` | Cancel or return `ReplaceStat(n)` with a nonnegative increment before the counter and scoreboard update. |
| `level-sound-play` | Cancel a block-position `LevelEvent::Sound` before playback. |
| `explosion-knockback` | Cancel the target's impulse independently of damage. |
| `create-fluid-source` | Cancel conversion to a water or lava source during fluid simulation. |
| `alter-ground` | Cancel an individual ground replacement by a live tree decorator. Terrain generation workers do not call mods. |
| `block-grow-feature` | Cancel a selected tree, mushroom or fungus feature before growth. |
| `loot-table-context` | Observe table ID and origin when block, entity or item-use drops are ready. Custom loot parameters and container rolls are outside this callback. |

Player and target IDs are runtime entity IDs, with zero for an unspecified actor.
The first valid change or veto in load order wins. Observations ignore decisions.
Each mod receives up to 256 callbacks per tick across this family. Excess events pass
through. A trap discards that call's outputs and stops the failing mod. Older server
components need no new exports.

## API level 89 server world events

List `server-world-events` in both `capabilities` and `experimental` on a server mod.
Use `horizon_mod_sdk::export_server_mod!(MyMod, world_events)`, call
`server_world_events::subscribe(true)` in `init` and implement
`ServerMod::world_event(&mut self, dimension: &str, event: WorldEvent) -> Decision`.
The [fixture](../fixtures/ports/server-world-events/src/lib.rs) uses the optional
`server-world-hooks.on-event` export. The legacy server world remains unchanged.
Calling `subscribe(false)` stops delivery.

| Event | Timing and decision |
|---|---|
| `ExplosionDetonate`, `ExplosionAffectBlocks` | Cancel the blast before effects, or spare all targeted blocks and prevent ignition after entity damage. The second callback receives the target count. |
| `PistonExtend`, `PistonRetract` | Cancel at the base position after checking power and before movement. |
| `Bonemeal`, `CropGrowth` | Refuse a valid bonemeal target before use, or prevent a crop age change from a random tick or bonemeal. A growth veto alone still consumes the meal. |
| `NoteTune`, `NotePlay` | Refuse tuning or playback. Replace a proposed tuning with a pitch from 0 through 24. Playback veto also stops a pending manual tune. |
| `SleepFinished` | Receive current and proposed day time. Cancel the skip or replace the absolute wake time from now through `i64::MAX - 24000`. Sleepers still wake. |
| `GameRuleChanged` | Observe the rule name without the Minecraft namespace and its new value after a change. Decisions are ignored. |
| `EntityTeleport`, `EntityMount`, `EntityLightning` | Refuse an individual teleport, boarding or dismount, or a bolt hit. Teleports include commands, player pearls, chorus fruit, End gateways and mob AI. The callback receives the entity id, origin and proposed destination in xyz order. |

Events carry copied values. No world handle, filesystem or network access is granted.
In load order, `Allow` and invalid replacements pass to the next subscriber.
The first valid `Cancel` or `Replace` wins. A trap stops that mod and discards
its queued outputs. Delivery resumes with the next subscriber. Each mod receives
up to 256 callbacks per server tick. Further events pass through until the next tick.

## API level 86: world-owned worldgen registrations

Experimental server capability `worldgen` adds three additive functions to the
existing `worldgen` interface, so older components keep instantiating and mods
without the capability are refused at load. `register(kind, id, json)` adds or
replaces a JSON object in the world's worldgen registries: `kind` is `biome`,
`configured-feature`, `placed-feature`, `dimension` or `dimension-type`.
`id` must be a resource id in the mod's own namespace (not `minecraft` or
`horizon`), and the JSON is kept as data: the host checks that it parses to an
object of at most 64 KiB, and the generator decodes it when the world opens,
so a malformed definition fails there instead of taking down the host.
Limits are 64 entries and 512 KiB of definition JSON per mod, 64 registry calls
per tick (invalid calls included) and one owner per kind and id: another
running mod cannot replace or remove an entry it does not own.

Registrations belong to the world, not to the runtime: they are saved in
`data/horizon_worldgen.json` beside the world (along with API 43 feature sites),
loaded into the generator's biome, configured-feature, placed-feature,
dimension and dimension-type bundles alongside data packs when the world opens,
and survive world reloads and the owning mod being disabled or removed from the
mods folder. A trap, stop, reload or failed start of a running mod removes all
of that mod's entries and feature sites and discards its outputs, leaving
other mods' and the world's remaining entries untouched. Registered changes
apply when the world next opens, not retroactively to already loaded chunks or
generator state. `unregister(kind, id)` removes one of the mod's entries (an
unknown or foreign entry is an error); `clear()` removes all of the mod's
entries and feature sites and returns the number of registry entries removed.
Registered dimensions are visible to the generator, while the server still
opens only the three vanilla level ids.

`fixtures/ports/worldgen86` and `crates/horizon-mods/tests/worldgen86.rs`
cover registration validation, ownership conflicts, save/reload with no mod
loaded, clearing, budget, trap output discard and cleanup, capability denial
and an old mod without the new imports. `crates/horizon-world/src/worldgen/
generator.rs` checks the registrations reach `GeneratorData`'s biome, feature
and dimension registries, `overrides.rs` checks the bundle layering, and
`crates/horizon-client/src/game/world_loading.rs` checks the saved file merges
into the engine's override bundles.

## API level 101 server extra events

List `server-extra-events` in both `capabilities` and `experimental` on a server mod.
Use `horizon_mod_sdk::export_server_mod!(MyMod, extra_events)`, call
`server_extra_events::subscribe(true)` in `init` and implement
`ServerMod::extra_event(&mut self, dimension: &str, event: ExtraEvent) -> ExtraDecision`.
See the [fixture](../fixtures/ports/server-extra-events/src/lib.rs). A mod hears at
most 256 of these events a tick. A trap discards its outputs and vanilla continues.

| Event | Timing and decision |
|---|---|
| `SwapHands` (uuid, name) | Before the swap key exchanges the hands, for the host and LAN guests. Cancel keeps them. |
| `DifficultyChanged` (old, new) | After a command, test environment or management change. An observation. |
| `ExperienceDrop` (entity id, type, amount) | Before a mob death spawns its orbs. Cancel drops none; `Replace(0..=32767)` changes the amount, later mods seeing it. Not asked for a death worth no experience or one a sculk catalyst takes. |
| `FluidFlow` (position, fluid, from, to) | Before a flowing fluid changes level. Cancel keeps the old level. |

## API level 90 player items and sleep

Add `server-player-items` to both `capabilities` and `experimental` in a
server manifest. Enable the SDK feature `server-player-items-mod`, implement
`horizon_mod_sdk::server_player_items::Guest` and export it with
`server_player_items::export!(Fixture)` alongside `export_server_mod!(Fixture)`.
See the [working guest](../fixtures/ports/server-player-items/src/lib.rs)
and the [WIT signatures](api/mods-reference.md#server-player-items).
The optional interface receives player names, item ids and copied values.
It grants no inventory, storage or network access. Older components and mods
without the capability receive no calls.

- `anvil-update` sees a prepared result. Return `None` to pass, `Some(0)`
  to hide it or `Some(1)` through `Some(39)` to set the level cost. The
  host ignores other values. `anvil-craft` can cancel the take before payment
  and wear. `grindstone` can suppress a prepared result.
- `enchant-item` and `villager-trade` report completed actions. `item-fished`
  can suppress one rolled stack and its experience before the drop.
- `set-spawn` can refuse a respawn point change. `can-sleep` can refuse a
  bed after sleep checks pass. `wake-up` reports leaving the bed.
- `hotbar-slot-switch` can refuse a selection change. `item-stacked-on-other`
  can refuse a primary or secondary pickup click carrying a stack over an
  occupied slot in a standard server menu. The server resends its state.

A boolean result of `true` cancels the action. The first veto or valid cost
edit wins in load order. Each mod gets 256 calls of each callback per player per
tick and the usual event work limit per call. Past the 256 the mod keeps
running: what it could refuse is refused, an anvil shows no result and the
observers are skipped. A trap or work limit violation stops that listener,
discards its pending outputs and lets later mods run.

## API level 92: server registration events

Experimental server capability `server-registration-events` adds host-owned,
validated registration-time entries behind the import-only
`server-registration-events` interface. Add the capability and experimental
opt-in to `horizon-mod.toml`, then call the re-exported
`horizon_mod_sdk::server::server_registration_events` functions from `init`.
The new SDK server world is `server-registration-events-mod`; older components
built against `registries-edit-mod` keep instantiating because the interface
is only imported when used. The host links a separate
`server-registration-events-host` world, so legacy worlds never import it.

| Function | Validated entry |
|---|---|
| `register-game-test` | id, structure resource id, max-ticks `1..=100000`, required-successes `1..=1000` at most max-ticks |
| `register-loot-context-param` | id and context kind (`number`, `flag`, `text`, `entity`, `item`, `block`) |
| `register-recipe-property` | id and value kind (`number`, `flag`, `text`) |
| `register-cauldron-interaction` | id, cauldron, item and result resource ids |
| `register-spawn-placement` | id, entity and block resource ids, heightmap (`motion-blocking`, `world-surface`, `ocean-floor`) |
| `register-poi-type` | id, block resource id, ticket-count `0..=64`, search-radius `1..=128` |
| `register-structure-conversion` | id, from and to resource ids |
| `add-creative-tab-contents` | id, tab and item resource ids, position `0..=1024` |
| `register-pack-finder` | id, pack resource id, priority `-1000..=1000`, required flag |
| `set-default-data-component` | id, item and component resource ids, opaque value of 1..=4096 bytes without NUL |
| `register-block-entity-block` | id, block and entity-type resource ids, ticking flag |
| `unregister` | removes one of the mod's own entries by kind and id |
| `clear` | removes all of the mod's entries and returns the count removed |

Every entry id must be a resource id in the calling mod's own manifest-id
namespace. Registering a kind and id the mod already owns replaces its entry
and returns the mod's total entry count; an id owned by another mod is
refused. Each mod gets at most 128 entries across all kinds and 64 calls per
server tick (invalid calls included). `unregister` returns whether an own
entry was removed; an invalid id is an error. A trap, stop, reload or failed
start removes all of that mod's entries and discards its queued outputs;
other mods' entries stay.

The runtime exposes the combined entries through
`Mods::server_registration_snapshot()`, sorted by kind then id. The server
drains changes after callbacks, including traps. Rebuilding its lookups from
the surviving entries restores built-in behavior when the last override goes
away. For conflicting cauldron, spawn, villager limit, structure source or component targets the last id in
sorted order wins. Entries stay in memory. No raw engine pointers, filesystem
or network access are granted.

| Server consumer | Effect |
|---|---|
| Test instances and `/test` | A block-based test runs in the default environment. Its attempt count matches the required successes. |
| Loot conditions | `{"type":"horizon:context_param","param":"example:tool","value":"minecraft:shears"}` tests a registered `item` parameter against the tool id. The other kinds read luck (`number`), rain (`flag`), dimension id (`text`), victim type (`entity`) and broken block id (`block`). Server-thread rolls without an explicit place, including fishing and commands, use the active level. Missing parameters, unavailable values and type mismatches fail the condition. |
| Recipes | On table load, `"horizon:properties":{"example:hot":true}` supplies a registered `flag`. Registered `number`, `flag` and `text` fields require JSON numbers, booleans and strings respectively. Validation uses the winning file across resource roots and packs. An invalid override hides the lower recipe too, across crafting, stations, campfires, the recipe book and LAN sync. Unknown fields are ignored. The server combines changes to recipe properties and pack finders and refreshes the tables at the start of the next server tick. A failed reload keeps the previous tables and logs the error. Use `/reload` to retry. |
| Structure conversions | Integrated and dedicated server bulk upgrades and lazy chunk reads crossing DataVersion 2970 map legacy structure keys to target ids in starts and references. Bare keys use the `minecraft` namespace. An explicit mapping takes precedence over biome selection. Removing it restores vanilla conversion for subsequent reads and cannot undo a saved upgrade. |
| Cauldron use | Exchange one held item for a known non-air output using the normal inventory and creative rules. Leave the fluid level unchanged. Client-side prediction follows the same registered exchanges. |
| Spawn placement | Server spawn checks require the specified support block and two empty spawn positions. Terrain placement uses the selected heightmap. Species rules still apply. |
| `/locate poi` | Match the requested POI id against the registered block in loaded chunks. |
| Villager acquisition | Apply `ticket-count` and `search-radius` to registered blocks. A vanilla job site keeps its profession. Other registered blocks become job sites using an existing profession slot, even if the block was a bed or bell. Each dimension refreshes cached POI lists before its next mob tick when registrations change. Zero tickets prevents new claims. Existing claims and pathfinding rules stay in effect. |
| Data-pack discovery | On the next pack load, expose only the caller's already validated manifest packs, named `mod/<owner>/<name>`. Required packs are enabled in ascending priority unless already selected. World feature requirements still apply. The next server tick refreshes the content tables after a finder changes. |
| World generation | Register pack finders in `init` to cover the whole world. Integrated and dedicated servers use the selected packs for terrain, biomes, dimension heights and worldgen command completions. Saved API 86 entries take precedence. A finder registered, replaced or unregistered later reaches every open dimension at the next server tick, with the world's pack selection at that time. It applies only to chunks not generated yet: loaded and saved chunks keep their blocks, and border chunks a neighbour already decorated keep them too, so terrain can change abruptly there, as after reopening. The change waits for the world to reopen when it alters a biome or a dimension type, or when a mod whose pack is in use has stopped; the log says why. `/reload` alone leaves worldgen as it is, and API 86 entries still wait for the next open. |
| Component reads | Item command predicates and registered native custom components use JSON values that pass network NBT validation. Explicit stack patches and removals take precedence. Other opaque values remain registry data. |
| Item names in command feedback | Server display names use registered `minecraft:custom_name` and `minecraft:item_name` defaults when the stack has no patch or removal for that component. Custom names take precedence over item names. Reading the name leaves the stack unchanged. |
| Block command parsing | Accept block-entity data for a known block mapped to a known block-entity type. |
| Block entities | A mod's own blocks without a built-in entity can use a chest, furnace, blast furnace or smoker. Only furnaces with `ticking` enabled cook and catch up on unloaded ticks. Changing the flag or removing the entry updates loaded ticker slots on the next block-entity tick and preserves inventory. |

Coverage remains **partial**. `creative.rs` applies server-synced tab entries,
and the LAN chunk encoder binds supported registered block-entity types.
Workers decoding saved containers in `save.rs` use the dimension’s loot bindings
for that decode only. Removing the registry expires outstanding weak bindings.
Integrated servers with enabled mods run server init before a bulk upgrade.
Structure conversions must be registered during init to affect bulk upgrades.
A registered POI for a mod block joins the villager
job-site scan with an existing profession slot; there is no custom profession
or trade table. Item defaults do not rebuild shared prototypes
(`item_defaults.rs`). The ticker in `game/block_entity_ticks.rs` uses existing
furnace logic and cannot run custom callbacks. Pack finder changes to biomes and
dimension types need the world to reopen, because loaded chunks, the save and
connected players hold them.

`fixtures/ports/server-registration-events` and
`crates/horizon-mods/tests/server_registration_events.rs` cover all eleven
kinds, own replacement, foreign/invalid vetoes, unregister and clear, the
64-call tick budget and next-tick recovery, trap output discard and entry
cleanup, capability denial and a legacy server mod loading unchanged.
`crates/horizon-client/src/game/server_registration_events.rs` tests server
lookup replacement and cleanup, cauldron exchange output filtering and
removal, loot in both engines, worker isolation,
recipe replacement, removal and overrides,
saved structure upgrades, POI capacity, distance and villager job-site
classification across cached sections, item name overrides and removals,
loaded furnace ticker changes, spawn placement checks, pack ownership, priority,
feature gating, dimension heights after finder removal and, with prepared
resources, pack finder changes in an open world.
`crates/horizon-client/src/game/world_loading.rs` tests which changes an open
world takes, and `crates/horizon-client/tests/generation_saves.rs` that a new
generator leaves existing chunks and their decoration alone.
`crates/horizon-client/src/creative.rs` tests client application, malformed
payload retention and clearing of synced creative-tab contents.

## API level 93: declarative client render registry

Experimental client capability `client-render-registry` lets a client mod
register declarative rendering data without engine pointers, shader source,
filesystem paths or network access. List `client-render-registry` in both
`capabilities` and `experimental`; a component importing it without the
capability is refused at load, while old mods that never import it keep
instantiating unchanged. The SDK exposes the records, enums and 13 functions in
`horizon_mod_sdk::client_render_registry`. See the
[contract](api/mods-reference.md#client-render-registry) and the
[fixture](../fixtures/ports/client-render-registry/src/lib.rs).

The interface covers block and item colour handlers, item/block/fluid model
bindings, built-in special model renderer families (chest, bed, banner, shield,
sign, decorated pot, skull, bell, conduit, trident), texture atlases, atlas
sprite sources (directory, single, filter, unstitch and paletted permutations),
bounded render-pipeline descriptions (built-in program family, blend mode and
depth/cull flags), particle groups, boolean/select item model properties and
item decorations (bar, border, badge). Registration names are local
`[a-z0-9_.-]{1,32}` and each category holds at most 64 entries per mod.
Targets must be the mod's own block/item/fluid resource ids; referenced models,
textures, atlases, sprites, sprite sets and properties must be vanilla or the
mod's own resource ids, never another mod's. Invalid calls return an error and
change nothing (no partial registration); re-registering the same category and
name replaces the value in place and keeps its id. `clear()` removes every
entry this mod owns, returns the count and restarts ids at 1.

The host validates and stores each mod's entries in its runtime state and
exposes them through `Mods::client_render_registry_snapshot()`. Stopping,
reloading or trapping a mod drops its entries, and a trap discards the call's
outputs and stops only that mod. A snapshot change reloads the client's
resources without resetting the player's pack selection.

Bind a fluid model to the owned liquid block or waterlogged host id. The
mesher uses the first matching face's sprite, then the particle sprite or
first available face. Empty models keep vanilla sprites. The fluid still
determines the surface shape, flow, tint and lighting. Liquid templates
with emission 15 use lava rendering and other liquid templates use water.
This registration adds no new simulated fluid type.

Bed and sign items use one sprite across their geometry. The defaults are
`minecraft:block/red_wool` and `minecraft:block/oak_planks`. A custom sprite
can use a name such as `demo:entity/sign`.

Give a GUI pipeline and an item decoration the same local registration
name to draw that decoration with the pipeline. Each mod's names are private
to that mod.

Other programs affect shared client draws. For each program the last mod in
load order with a matching registration wins. Within that mod the highest id
wins. Replacing an entry preserves its id. Clearing or losing an owner restores
the previous selection or the built-in state on resource reload.

- `solid` and `cutout` select separate terrain passes. Either registration
  switches off combined GPU culling and visibility-buffer rendering.
  `translucent` selects translucent terrain, including flat draws.
- `entity` selects dynamic entities and translucent particles.
  `item` selects first-person hands and world item quads, including opaque
  and enchanted items drawn among entities. The renderer preserves draw order.
- `sky` selects the sky base and reflected sky. `lines` selects the primary
  block outline. `text` selects alpha-blended HUD glyphs.

Improved transparency needs fixed blend equations on its accumulation targets.
It can apply registered culling when every selected `translucent`, `entity`
and `item` program uses `translucent` or `overlay` blending with depth testing
and no depth writes. Any other state on those programs switches the frame to
ordered transparency. Clearing the registrations restores the player's setting.

Registered programs take precedence over pack replacements. Shared pack draws
switch together. Either solid registration returns both terrain parts and water
to the game. Any terrain registration replaces the native material stage and
its displacement. Either model registration returns entity and block entity
spans to the game. A matching sky, hand, outline or HUD text registration
replaces that pack draw. Other stages, including post-processing, remain eligible.

`fixtures/ports/client-render-registry`,
`fixtures/ports/client-render-registry-legacy` and
`crates/horizon-mods/tests/client_render_registry93.rs` cover registration of
every category, in-place modification, invalid-call veto, clear and id restart,
trap output discard and per-mod cleanup, capability denial and a legacy client
mod still loading with an API floor below 93.

## API level 94: client render pipeline callbacks

Add `client-render-pipeline` to both `capabilities` and `experimental` in a
client manifest. Implement `horizon_mod_sdk::client_render_pipeline::Guest` and
call `client_render_pipeline::export!(MyMod)` alongside `export_mod!(MyMod)`.
The optional interface receives copied values only: no raw engine pointers,
filesystem paths or GPU handles cross. Older components, mods without the
capability and mods without the export load unchanged and hear no callbacks.

- `frame-graph-setup(width, height) -> bool`: before a frame graph is built;
  true vetoes the default frame graph pass.
- `viewport(x, y, w, h) -> (x, y, w, h)`: replace the frame viewport. Values
  must be finite, x/y within +/-1000000 and w/h within 1..1000000; invalid
  replacements leave the viewport unchanged and accepted ones feed the next mod.
- `debug-renderer(name) -> bool`, `picture-in-picture(kind, width, height) -> bool`,
  `main-render-target(target, width, height) -> bool`: true hides/cancels that
  named renderer, preview or target for the frame.
- `custom-geometry-submit(stage, vertices) -> u32` and
  `section-geometry(x, y, z, vertices) -> u32`: return how many vertices to
  keep. Counts only clamp down; 0 cancels/culls and ends dispatch.
- `client-reload-listener(version, kind)`: observe a completed client resource
  reload with its monotonic version and kind.
- `client-command(name, args) -> bool`: before a client command runs; true
  cancels it.
- `hand-render(offhand, item, arm) -> bool`: before a first-person hand, arm or
  held item draws; true hides it.

Vetoes end dispatch at the first mod returning true; modifiers compose in load
order. A trap or work overrun discards the failing call's outputs and stops
only that mod. Engine wiring covers `debug-renderer` in debug geometry,
`client-command` before client mod commands, `client-reload-listener` on
completed client resource reloads, and `hand-render` in the first-person hand
pass. Inventory previews use `player` and `mount`. The loom uses `banner`.

Before drawing a game frame the renderer checks setup, the `main` target,
then the viewport. Vetoing the draw still flushes pending uploads. The world
pass clips the viewport to the target and scales it to the world resolution.
An empty intersection restores the full viewport. HUD layout stays unchanged.

Custom geometry uses `sky`, `terrain`, `entities`, `world`, `hand` and `camera`.
Each quad or expanded line costs four vertices. Section budgets apply at
upload in world section coordinates, solid quads first, and last until the
next mesh upload. Both budgets round down to complete primitives.

`fixtures/ports/client-render-pipeline` and
`crates/horizon-mods/tests/client_render_pipeline94.rs` cover the callbacks,
modifier composition, vetoes, clamping, trap output discard, capability denial
and a legacy component without the export.

## API level 95 mob lifecycle

Add `server-mob-lifecycle` to both `capabilities` and `experimental` in a
server manifest. Enable the SDK feature `server-mob-lifecycle-mod`, implement
`horizon_mod_sdk::server_mob_lifecycle::Guest` and export it with
`server_mob_lifecycle::export!(Fixture)` alongside `export_server_mod!(Fixture)`.
See the [fixture](../fixtures/ports/server-mob-lifecycle/src/lib.rs) and the
[WIT signatures](api/mods-reference.md#server-mob-lifecycle). The interface
receives copied entity ids, kinds, item ids and positions; it grants no world
handle, filesystem or network access. Older components and mods without the
capability receive no calls.

- `conversion` can veto a mob conversion; `split` can replace a slime or magma
  cube child count with 0 through 64 (0 spawns none).
- `despawn` can keep a mob from despawning; `spawn-cluster-size` can replace a
  spawn cluster count with 0 through 64; `baby-spawn` can cancel a bred baby.
- `animal-tame` can cancel taming; `enderman-anger` can cancel an enderman
  becoming angry at a player.
- `armor-hurt` can replace armor damage with 0 through 10000;
  `equipment-drop-chance` can replace a drop chance with a finite value from
  0 through 2.
- `village-siege` can stop a siege; `custom-spawners` can replace a custom
  spawner count with 0 through 64.
- `mob-griefing` can deny a block-changing mob action;
  `invulnerability-check` can make a mob invulnerable to a hit; `item-expire`
  can replace an item's extra life with 0 through 32766 ticks.

A boolean result of `true` vetoes the action (or marks the mob invulnerable).
The first veto or valid replacement wins in load order; invalid replacements
pass through. Each mod gets 256 callbacks per server tick across this
interface and the usual per-call work limit. A trap or limit violation stops
that listener, discards its pending outputs and lets later mods run.

### Server decision points

- Despawn runs only when the peaceful or distance checks would remove a loaded
  mob, including outside entity-ticking chunks. Natural spawning asks once per
  group at its first viable position. The replacement caps the running cluster
  total. Zero skips the group. Biome selection and population caps still apply.
- Taming runs on successful rolls for wolves, cats, parrots, nautiluses and
  ridden mounts. A veto leaves food consumed. Mounts pass an empty item id.
  Endermen ask before targeting a staring player. Players are identified by
  hyphenated UUID, or an empty string for breeding without a player.
- Armor wear runs before durability loss for player armor and mob body armor.
  Death loot offers each equipped stack's chance after attacker modifiers.
  Values above 1 preserve the item. Zero suppresses that slot.
- Custom spawners offer group counts for patrols, village sieges, cats,
  wandering traders and phantoms. A siege veto ends the attempt for the night.
  The hook cannot install new spawner code.
- Griefing actions use `break`, `place` or `explode`. A veto prevents the block
  change. For explosions with a known mob source, it protects blocks and
  prevents fire while leaving entity damage intact. Item pickups use separate
  rules. Invulnerability runs before server damage callbacks, after vanilla
  guards. A veto skips the hit.

## API level 97 player misc

Add `server-player-misc` to both `capabilities` and `experimental` in a
server manifest. Enable the SDK feature `server-player-misc-mod`, implement
`horizon_mod_sdk::server_player_misc::Guest` and export it with
`server_player_misc::export!(Fixture)` alongside `export_server_mod!(Fixture)`.
See the [working guest](../fixtures/ports/server-player-misc/src/lib.rs)
and the [WIT signatures](api/mods-reference.md#server-player-misc).
The optional interface receives player names, item ids and copied values.
It grants no inventory, storage or network access. Older components and mods
without the capability receive no calls and keep running.

- `permissions-changed` sees a permission level change before it applies.
  Return `true` to keep the old level. `phantom-spawn` can refuse a phantom
  spawner attempt near a player. `destroy-item` can keep an item that is
  about to break. `custom-click-action` and `respawn-position` can refuse a
  click action or a respawn point change.
- `item-attribute-modifier` returns the attribute amount to apply; NaN and
  infinite answers are ignored. `flyable-fall` returns the fall distance to
  keep; negative or infinite answers are ignored. `xp-change` returns the
  experience amount to add (0 gives nothing) and `enchantment-level` returns
  the level to apply (0 skips the enchantment, values above 255 are ignored).
  Return the input from `flyable-fall` for the normal reduction. Modifiers
  compose in load order.
- `client-information-updated`, `negotiation` and `brewed-potion` observe
  client details, negotiated schema versions and finished brews
  (`brewed-potion` fires per converted bottle with an empty player name).
  `enchanted-loot` returns `true` to keep an enchanted loot stack and
  `false` to drop it.

A boolean result of `true` vetoes an action. The first veto wins in load
order. Each mod gets 256 calls of each callback per player per tick and the
usual event work limit per call. Past the 256 the mod keeps running and a flood
of packets gains nothing: `permissions-changed`, `custom-click-action` and
`respawn-position` refuse, `xp-change` gives no experience, attribute modifiers
give no bonus and `enchantment-level` gives 0. The other callbacks are skipped.
A trap or work limit violation stops that listener, discards its pending outputs
and lets later mods run.

## API level 102 client world events

A client mod that declares capability `client-world-events` (also in `experimental`) may export
`client-world-events` with `horizon_mod_sdk::client_world_events`. See
`fixtures/ports/client-world-events`.

- `hotbar-scroll(current, next)` runs before the wheel moves the selected slot (0 to 8). Return the
  slot to select: `current` vetoes, values above 8 are ignored. Number keys do not call it, and neither does the wheel
  while a mod holds it with `input.claim-wheel`.
- `window-resize(width, height)` gives the new size in physical pixels.
- `chunk-load(chunks)` and `chunk-unload(chunks)` list chunk columns (chunk coordinates) that entered
  or left the client's world, compared once per frame. Leaving a dimension or world unloads them all.
  A column sent again while resident is not reported. After a subscriber starts or reloads,
  all resident columns are reported again, to every subscriber.

A trap discards that call's output and stops the mod; the vanilla choice stands. Level load and
unload are `client-events`; render frames are `client-hud-events` and `client-render-stages`.

## API level 103: client extras

Client mods with `client-extras` in both `capabilities` and `experimental` import two functions. Neither has a callback, so there is nothing to veto.

- `set-debug-entry(id, lines, reduced)` adds lines to the F3 overlay, or removes the entry when `lines` is empty. The id is `namespace:path` in the mod's own namespace. A mod keeps at most 8 entries of 8 lines of 160 characters, without control characters. Entries show only while the overlay is open, grouped together, in load order then id order. Under reduced debug info only `reduced` entries show.
- `set-transition-backdrop(dimension, backdrop)` replaces what the loading screen into `dimension` draws behind its progress: a solid `0xAARRGGBB` colour, the nether portal or the end portal. `none` removes it. It applies to every load into that dimension once the server has named it, custom dimensions included, in single player and on a server. A mod may cover 16 dimensions; the first running mod in load order wins.

Bad ids and limits come back as errors. A trap, stop or reload removes everything the mod registered.


## API level 104: player events

Server mods with `server-player-extra` in both `capabilities` and `experimental`
call `horizon_mod_sdk::server_player_extra::subscribe(true)` during `init`,
implement `ServerMod::player_event` and export it with
`export_server_mod!(Fixture, player_extra)`. See the
[fixture](../fixtures/ports/server-player-extra/src/lib.rs) and the
[WIT signatures](api/mods-reference.md#server-player-extra-hooks).
Events start off and carry copied values only; older components and mods
without the capability receive no calls and keep running.

Observations (`Allow`; `Cancel` and `Replace` are ignored):

- `item-smelted(player, name, item, count)` fires when a player takes a furnace
  output slot's result, after the menu click moved it and before recipe
  experience orbs are awarded. It does not fire when a furnace finishes cooking.
- `item-smithed(player, name, item, count)` fires when a player takes a smithing
  table result slot, after the inputs are consumed and the vanilla sound plays.
  It does not fire for the result preview (`native_prepare_smithing`).
- `start-tracking` and `stop-tracking` carry player UUID and name, entity id,
  entity UUID and entity type when a player's entity tracker adds or removes a
  tracked entity.
- `player-clone(player, name, was_death)` fires when player data is copied to a
  new player (`true` for a death respawn, `false` for the End exit clone),
  before the new player is placed.
- `level-change(player, name, from, to)` fires after the experience level
  changes from an orb, advancement or `/xp` command. Direct level changes fire
  this, not `xp-change`.
- `save-to-file` and `load-from-file` carry player UUID and name and the
  `players/data` directory written to or read from. Loading fires after the
  player data was applied and before placement; saving is not cancellable and
  asynchronous autosave failures are not reported.

Vetoes (the first `Cancel` in load order wins; `xp-change` replacements compose):

- `game-mode-change(player, name, from, to)` runs before `/gamemode`, the debug
  switcher and a hardcore respawn into spectator change the mode. `Cancel` keeps
  the old mode.
- `experience-orb-pickup(player, name, orb, value, count)` runs before a player
  removes an orb. `Cancel` leaves the orb and its pickup delay unchanged.
- `xp-change(player, name, amount, reason)` runs before experience points from
  an orb, command or advancement are given. `Cancel` gives none; `Replace(n)`
  changes the amount.

Each player has separate budgets of 256 observation calls and 256 veto calls per
tick. Past the observation budget that mod skips observations; past the veto
budget a game mode change, orb pickup or experience change is refused. The mod
keeps running either way. A trap discards that call's outputs and stops only
that mod through the normal stop path, which clears its subscription.

## API level 105 living entity events

List `server-living-extra` in both `capabilities` and `experimental` on a server mod, call `subscribe(true)` in init, export the callback (`export_server_mod!(Mod, living_extra)`). See the [fixture](../fixtures/ports/server-living-extra/src/lib.rs).

| Event | Decision |
| --- | --- |
| `jump` | observation |
| `get-projectile` | `projectile(stack)` replaces the ammunition (not taken from the inventory), `cancel` finds none |
| `use-start`, `use-tick` | players and mobs; `duration(ticks)` sets the duration or the ticks left, `cancel` refuses or stops the use |
| `use-stop` | `cancel` skips the item's release |
| `killed-other` | observation |
| `effect-applicable` | `cancel` keeps the effect off |
| `death` | `cancel` keeps the entity alive at 1 health |

The first `cancel` wins; replacements chain in load order. A trap discards that call's outputs and stops only that mod. Budgets per mod and tick are per player (64 per class) and shared by all mobs (256); each event has its own. Past them a player's use start, use stop and ammunition search are refused and everything else is skipped. Coverage gaps are listed in the `server-living-extra` row of the [hook catalog](api/hook-catalog.md).

## API level 106: world and block events

List `server-world-extra` in both `capabilities` and `experimental` on a server mod.
Use `horizon_mod_sdk::export_server_mod!(MyMod, extra_world_events)`, call
`server_world_extra::subscribe(true)` in `init` and implement
`ServerMod::world_extra_event(&mut self, dimension: &str, event: ExtraEvent) -> ExtraDecision`.
See the [fixture](../fixtures/ports/server-world-extra/src/lib.rs).

| Event | When | Decisions |
|---|---|---|
| `explosion-start` | before an explosion or wind burst does anything | cancel |
| `fluid-place-block` | lava and water make stone, cobblestone, obsidian or basalt, or lava lights a fire | cancel (the old state stays), replace-block |
| `portal-spawn` | a fire is about to light an empty portal frame | cancel |
| `level-load`, `level-unload` | a server's level opens or closes | observation |
| `potential-spawns` | natural spawning looks up what may spawn at a position | cancel (nothing spawns), replace-spawns |
| `potion-brew-pre` | a brewing stand is about to finish | cancel (the brew is abandoned and starts again) |

Mods hear events in load order. A cancel wins at once; a replacement is what later mods see.
A replacement naming an unknown id, or a spawn list over 256 entries or with a weight
outside 1..=1000000 or `min > max` or `max > 1000`, changes nothing. Each mod hears 256
events of each kind per player and tick: past that vetoable events are refused and
potential spawns and level events are skipped. The mod keeps running.

## API level 107: client view events

A client mod that declares `client-view-events` in both `capabilities` and `experimental` may export
`client-view-events` with `horizon_mod_sdk::client_view_events`. See
`fixtures/ports/client-view-events`. None run on the title screen's panorama, except the tooltip ones.

- `camera-angles(partial, yaw, pitch, roll)` runs once a frame as the camera is placed, before the
  third-person mirror and pull-back, so the camera orbits with the answer. It turns the picture, the
  sound listener and camera-facing sprites, not the player, their aim or the hand. The sky's
  gradient and sunrise do not roll.
- `fog-color` then `fog-distances` run once a frame, after `atmosphere` and the Fog option and before
  native mods' fog hooks.
- `block-outline(x, y, z, block)`: true hides the selection outline.
- `item-in-frame(entity, x, y, z, item)`: true hides the item or map a visible frame holds, not the
  frame. The game asks about 256 frames a frame; the rest draw as usual.
- `tooltip-pre(item, x, y)`: true hides the tooltip. `item` is empty for a text tooltip.
  `tooltip-color(item, background, border-top, border-bottom)` sets the box's ARGB colours. Widget
  tooltips (options-style hovers, advancements, dialogs, server links) are asked about too and keep
  vanilla's sprites unless a mod changes a colour.

Mods compose in load order and the first veto wins. Values that are not finite or out of range keep
what the game had. A trap stops the mod and the vanilla choice stands.

## API level 108: client screen input

A client mod that declares `client-screen-input` in both `capabilities` and
`experimental` may export `client-screen-input` with
`horizon_mod_sdk::client_screen_input`. See
`fixtures/ports/client-screen-input`. Implementing `Guest::on_event` subscribes;
mods without the export keep their API floor. The callbacks hear the open
vanilla screen and the title's own screens before the screen acts, the
attack, use and pick interaction keys before they act, and each vanilla HUD
layer before it draws.

| Event | Payload | Decisions |
| --- | --- | --- |
| `key-pressed` | `(key, repeat, modifiers)` | cancel: the key press stops before the screen |
| `key-released` | `(key, modifiers)` | cancel: the release stops before the screen |
| `char-typed` | `(character, modifiers)` | cancel: that one printable character is dropped |
| `mouse-button-pressed` | `(button, modifiers)` | cancel: the press stops before the screen |
| `mouse-button-released` | `(button, modifiers)` | cancel: the release stops before the screen |
| `mouse-dragged` | `(button, dx, dy, modifiers)` | cancel: the new cursor stays, screen drag handlers do not run |
| `mouse-scrolled` | `(scroll_x, scroll_y, modifiers)` | cancel: the screen scrolls nothing |
| `interaction-key` | `(button, key_mapping, hand)` | cancel: the attack, use or pick stops; cancel-no-swing stops it without swinging the hand |
| `gui-layer-pre` | `(layer)` | cancel: that vanilla HUD layer is hidden |

`view` carries the open screen's id, optional menu type and plain title,
container rectangle, slot count, pointer position and partial tick; it is
none for interaction-key and gui-layer-pre. `button` is 0 attack, 1 use or
2 pick; `hand` is `main` or `off`. The modifiers are GLFW's bits (shift 1,
control 2, alt 4, super 8).

On the screens that lead to turning a mod off, screen input can be heard but not
cancelled, from the keyboard, mouse, controller, control socket or typed text: the
view ids `title` (and `onboarding` and `ban_notice` before it), `paused`, `options`
(every options page, Mods included) and `mod` (a mod's settings page or own
screen). Later mods hear the event as after an allow. HUD layers are not part of
these screens, so hiding one never hides the way there.

Mods hear callbacks in load order and the first cancel wins. Noisy screen
input events and vetoes have separate per-player budgets of 256 calls a player
and client tick for each event kind. The budgets start over each client tick, also
on the title screen and while the game is paused, and the HUD layer budget each
frame. Past a noisy budget that event is skipped and
vanilla proceeds; past an interaction-key or HUD layer budget the veto is
refused (the action is cancelled or the layer hidden) and the mod keeps
running. A trap discards that call's answer, stops only that mod through
`clear_mod_edits` and lets vanilla continue.

Coverage is partial and deliberately does not repeat the existing client
interfaces: `input`, `screens`, `ui-events`, `client-hud`,
`client-render-stages` and `client-world-events` keep their own callbacks.
The title screen's own text boxes fire `char-typed` too. The control socket's
`key` fires presses and releases, its `type` fires `char-typed`; a `key` carries
no text. A controller's clicks, drags and scrolls fire the mouse callbacks; B or
Start is a press and release of `key.keyboard.escape`, View or the left stick in
an inventory of `key.keyboard.q`; the on-screen keyboard fires `char-typed` and
the Backspace and Enter keys. A bumper's tab change and a D-pad step on a slider are clicks there too.
Moving the focus, and the click the keyboard's focus makes on a widget, fire no
mouse callback. F1 hidden layers and debug overlays fire no HUD layer callback. A native mod
that cancels an event first ends it, as a cancelled NeoForge event does: the
callbacks don't hear it. See the
`client-screen-input` row of the [hook catalog](api/hook-catalog.md) for the
exact limits.

## API level 109: data and network events

A server mod that declares `server-data-sync` in both `capabilities` and `experimental` may import
`server-data-sync` and export `server-data-sync-hooks` with `horizon_mod_sdk::server_data_sync`. Call
`server_data_sync::subscribe(true)` in `init` and implement
`ServerMod::data_sync(&mut self, event: DataSyncEvent) -> DataSyncDecision`.
See the [fixture](../fixtures/ports/server-data-sync/src/lib.rs) and the
[WIT signatures](api/mods-reference.md#server-data-sync-hooks).

| Event | When | Decisions |
|---|---|---|
| `datapack-sync(uuid, name)` | after the server sent its data tables and recipes to a joining player, and for each placed player after `/reload` sent the reloaded data | observation only |
| `register-data-map-types` | before the server loads its data map types for a world open or `/reload` | `register-data-maps` adds valid item, block, entity type, biome or damage type types; foreign, unknown-registry and malformed entries are left out |
| `chat-decoration(uuid, name, kind, text)` | before a player's chat message or their `/say`, `/me` or `/msg`, or the dedicated server console's or RCON's `say` (empty uuid), is shown; `kind` is `chat`, `say`, `me` or `msg` | `replace(text)` changes what players see (at most 1024 printable characters); signed chat bodies stay intact |
| `tags-updated(reload)` | after the server built its data tables: `false` on a world open, `true` after `/reload` (NeoForge `TagsUpdatedEvent` server data load) | observation only |

Mods hear events in load order. A chat replacement is what later mods see; data map registrations
from every mod are collected, with at most 64 per mod and call and 256 in total. Observations and
modifications each keep a separate per-player budget of 256 calls per tick: past the observation
budget that mod skips events, past the modification budget its chat replacement or data map
registration is refused. The console's and RCON's `say` spend an allowance of their own. A trap discards that mod's outputs and vanilla continues; the mod is stopped
alone and never takes other mods or the game down. Stopping a mod clears its subscription and budgets.

Limitations: datapack sync and tags updated do not offer vetoes or payload edits; data map
registration supports only `minecraft:item`, `block`, `entity_type`, `worldgen/biome` and
`damage_type`, and cannot remove or override existing types (read the values with
[API 120](#api-level-120-reading-data-maps)); chat decoration cannot cancel a message or change its signed body, and does not
run on system messages (join, death, command feedback) or command-block commands; tags updated is fired once when the server builds the
tables rather than once per player.

## API level 110: custom clicks and respawn positions

A server mod with capability and experimental opt-in `server-loader-parity`
implements `server_loader_parity::Guest` (SDK feature
`server-loader-parity-mod`) and calls `server_loader_parity::export!`.

- `custom-click-action` is NeoForge's `CustomClickActionEvent`: an identifier
  and optional SNBT payload a client sent (a dialog's answer, a chat or book
  click). Return `true` to cancel the server's default handling.
- `respawn-position` is `PlayerRespawnPositionEvent`: return where a player
  respawning, or leaving the End after the credits, arrives.

A mod hears 32 clicks and 4 respawns per player per tick. Past that it keeps
running, clicks are refused and respawns keep the game's position. The new
position stays in the dimension the player was arriving in; rotation and
dimension cannot be changed here (use API 116). The call always comes after the player clone
event, and when the respawn waits for chunks also after the respawn event.
Clicks sent during the
configuration phase, and sign clicks (run by the server, not sent by a client),
are not reported. Fixture: `fixtures/ports/server-loader-parity`.

## API level 116: respawn destination, break speed and harvest check

A server mod with capability and experimental opt-in `server-loader-parity-extra`
implements `server_loader_parity_extra::Guest` (SDK feature
`server-loader-parity-extra-mod`) and calls `server_loader_parity_extra::export!`.

- `respawn-transition` is `PlayerRespawnPositionEvent`, before the clone: it
  gets the configured respawn point (dimension, position, yaw, pitch) and may
  return another, in any dimension the server has. None keeps the game's flow.
  The stand-up spot beside a bed or the free world-spawn column is found later,
  so it is not in `intended`; a returned target is used as given.
- `break-speed` is `PlayerEvent.BreakSpeed`: the speed with tool, effects,
  water and air applied. 0 or less, or a non-finite value, stops the dig.
- `harvest-check` is `PlayerEvent.HarvestCheck`: asked for the dig's pace and
  once more when a survival player breaks the block, which decides the drops.

A mod hears 4 respawns, 64 `break-speed`, 64 pacing and 64 breaking
`harvest-check` calls per player per tick. Past that it keeps running, and the
respawn keeps the game's destination, the dig makes no progress and the harvest
is refused.

Only the server asks. A client predicts at its own speed: a slowed or cancelled
block reappears until the server is done, and a faster dig is broken by the
server without break particles for the digger. Fixture:
`fixtures/ports/server-loader-parity-extra`.

## API level 120: reading data maps

A mod with capability `server-data-sync` reads the data maps it registered (API 109) with
`horizon_mod_sdk::server_data_sync::data_maps`, NeoForge's `Holder.getData`:

- `get(registry, type-id, entry)` is one entry's value as JSON, or none.
- `entries(registry, type-id, offset, limit)` is a page of entries that have a value, in id order. `limit` is 1 to 128; a
  page also ends once its values pass 1 MiB, so go on at `offset` plus what came back until a page is empty.

The values come from the world's data packs, the packs a server mod registers with `register-pack-finder` and native
mods, at `data/<mod_id>/data_maps/<registry path>/<name>.json`. A `data_maps` folder in a `.hmod`'s own `data/` is not
read: put it in a pack the mod registers. Values change with the server's data tables, so read them from
`tags-updated` on. A map no pack fills reads as empty. No subscription is needed. Past 4096 calls per mod and tick a
call returns an error. Client mods cannot read them. Fixture: `fixtures/ports/server-data-maps`.

## API level 121: farmland trampling and tool block changes

A server mod with capability and experimental opt-in `server-block-actions` implements
`server_block_actions::Guest` (SDK feature `server-block-actions-mod`) and calls `server_block_actions::export!`.

- `farmland-trample` is `BlockEvent.FarmlandTrampleEvent`: asked after the game's own chance, size and `mob_griefing`
  checks, for players and mobs. Return false to keep the farmland; the fall still hurts.
- `tool-modification` is `BlockEvent.BlockToolModificationEvent`: a player's axe, shovel or hoe is about to change a
  block. Cancel it, or give another block state; sound, particles, drops and tool damage stay the game's.

A mod hears 16 tramples and 64 tool uses per player and tick, and 256 tramples by mobs. Past that the block stays as
it is and the mod keeps running. Only the server asks: a player's own client may already have played the tool's sound,
and gets the real block back. Shears, dousing a campfire with a shovel, and honeycomb waxing are not asked.
Fixture: `fixtures/ports/server-block-actions`.

## API level 122: acting on mobs, players and dropped items

A server mod with capability and experimental opt-in `server-entity-control` calls
`horizon_mod_sdk::server_entity_control`. No subscription or export is needed.

- `hurt-mob(player, mob, amount, damage-type)` hurts any loaded mob, vanilla ones included, with that player as the
  source: kill credit, anger and mod damage hooks are the game's. `ignite-mob` burns one, `lightning` strikes near a
  player as Channeling does.
- `state(player)` says whether they sprint, sneak, swim, glide, ride or stand in water or lava. For a conditional
  bonus, read it every tick and call `set-modifier` or `remove-modifier`: repeating the same values costs nothing.
- `set-modifier`, `set-enchantment-bonus` (Fortune, Looting, Lure, Luck of the Sea) and `set-invulnerability-bonus`
  stay on the player through respawns until the mod takes them back or stops, or the player leaves. Nothing is saved:
  set them again in `player-joined`.
- `items-near` lists dropped items and `push-item` sets one's velocity, for magnets.
- `foods-eaten` lists the foods players finished in the last tick with their nutrition.
- `consume-worn` destroys items in one of the mod's extra slots (capability `wearables` too, and it counts toward that
  capability's calls). A worn totem is `server-living-extra-hooks` `death`: consume it, then return `cancel`, which
  leaves the player at 1 health.

A mod gets 1024 calls a tick; past that a call returns an error and the mod keeps running. Changes happen after the
hook. Fixture: `fixtures/ports/server-entity-control`.

## API level 123: worn item layers and player movement

A client mod with `client-register-extra` (in `capabilities` and `experimental`) calls
`client_register_extra::set_worn_layer(item, boxes)`: those boxes are drawn on every player who wears `item` in an extra
slot (`wearables`), the local one in third person too. Each `WornBox` holds the box, an optional pivot and motion (`Head`,
or `Swing` as a leg or arm) and up to six chosen faces' UVs, as levels 111, 115 and 118 describe them. No boxes removes the
layer; at most 128 items of 32 boxes. The server tells each Horizon client which item ids every player wears, when that
changes. Not drawn: the first person arm, arm poses other than the swing, and a LAN host's guests in the host's own window.
See `fixtures/ports/client-worn-layers`.

A server mod with `players` uses `horizon_mod_sdk::server_player_movement`. `get_movement(player)` gives the jump and sneak
keys held, `on_ground`, `in_water`, `sprinting`, `flying`, `gliding`, `fall_distance` and the blocks moved in the last tick
(`velocity`), as at the start of the tick; compare it with the tick before to see a press. `set_velocity(player, velocity)`
replaces the player's motion, each axis within 4 blocks a tick, and sends it to their client. Together they make a double
jump without a client mod; it starts when the packet arrives. It leaves the fall distance alone: change the landing with the
fall hooks. See `fixtures/ports/server-player-movement`.
## API level 124: declared chests and container upgrades

A content block's `container` ([API level 30](#api-level-30-server-menus-and-machines)) takes three more keys.
A Horizon before level 124 refuses a file that has them.

```json
{ "template": "minecraft:ender_chest",
  "container": {
    "slots": 108, "title": "container.ruby_chest",
    "accepts": ["ruby:ruby"],
    "screen": { "background": "ruby:gui/ruby_chest", "width": 238, "height": 276, "columns": 12,
                "slots_at": [12, 18], "inventory_at": [39, 194] },
    "chest": { "texture": "ruby:entity/chest/ruby", "trapped": false, "display_items": false } } }
```

- `screen` gives the block a menu type of its own, named after the block, with up to 255 slots. `background` is
  `assets/ruby/textures/gui/ruby_chest.png`, drawn unscaled from its top left corner; positions are GUI pixels of the
  first slot's item, 18 apart. Vanilla clients cannot open it.
- `accepts` lists the only items its slots take from players, hoppers and `container-move`. A mod that writes slots
  directly (`set-container`, `set-machine-stacks`) is not checked.
- `chest` draws vanilla's single chest and lid with the block's texture, with a chest's sounds, a solid block or sitting
  cat keeping it shut. `trapped` gives a redstone signal of its open count. `display_items` shows its eight most
  numerous stacks turning inside to every player near. Use template `minecraft:ender_chest`: it has `facing` and
  `waterlogged`, and does not pair as `minecraft:chest` does. Set its `light`, `sounds` and `hardness` yourself.

A custom name on any declared container is now its title.

Server capability `world` adds `server_container_upgrade::upgrade_container(player, item, dimension, pos, from_state,
to_state)` for an upgrade item: it swaps a placed chest, barrel or declared container for a declared one and keeps every
stack, the custom name and generated loot, then takes one `item` from the player's main hand (none in creative). It is
applied after the hook, all or nothing: with the container open, locked or changed, too many items, or a player out of
reach or without the item, nothing changes and the reason is logged. 16 calls per mod and tick.
Fixture: `fixtures/ports/server-container-upgrade`.
### API level 125: bags

A content item is a bag when its `components` declare `"horizon:bag": {"slots": 27, "upgrades": 1}` (1 to 180
storage slots, 0 to 7 upgrade slots; give it `max_stack_size` 1). An item with `"horizon:bag_upgrade": {"stack": 2}`
fits a bag's upgrade slots; `stack` (1 to 16, default 1) multiplies what one slot holds, the first three such upgrades
together. `"opens": "minecraft:crafting_table"` (or `stonecutter`, `smithing_table`, `anvil`, `grindstone`, `loom`,
`cartography_table`) opens that workstation when the installed upgrade is right clicked with an empty cursor. What a bag holds is saved on its own stack (`minecraft:container`; storage from slot 0, upgrades from 200),
so it drops, moves, saves and is lost with the bag, never apart from it. Any crafting that keeps components
(`crafting_transmute`, `smithing_transform`) keeps the contents.

A server mod with capability and experimental opt-in `server-bags` imports `server_bags`: `open` shows the bag's menu
(a chest menu of 45 slots a page, then a row with the upgrade slots and page buttons), `carried` and `stacks` read the
bags a player carries, and `collect`, `exchange`, `take`, `store`, `move-block` and `eat` queue moves that the server
checks again and carries out on the players' next turn. The server applies the players' own clicks. The open bag can't
leave its slot; a click that would leave more in a bag than its upgrades or the 64 KiB limit allow is taken back whole.
Bags don't go into bags. 64 moves and 256 reads per mod, player and tick; more are errors, never a stop.

Fixture: `fixtures/ports/server-bags`.

## API level 111: client registrations and pick item

A client mod that declares `client-register-extra` in both `capabilities` and `experimental` calls
`horizon_mod_sdk::client_register_extra`. See `fixtures/ports/client-register-extra`.

- `set-entity-renderer(type, boxes)` draws a mob type or `minecraft:player` as textured boxes instead
  of its model; `set-entity-layer` adds boxes over the vanilla model. Boxes are in texels from the
  feet, turned with the body. Since level 115,
  `set-box-motions(type, layer, motions)` makes chosen boxes turn with the head, or swing as a leg by
  `degrees * walk speed * cos(walk * 0.6662 + phase)` about the left axis, each around a pivot in texels.
  Setting the boxes again stills them. See `fixtures/ports/client-register-extra-motion`.
  Since level 118, `set-box-faces(type, layer, faces)` gives chosen faces their UVs, in sixteenths of the
  box's sprite; swapped ends mirror a face. A box side it leaves out takes its place in the block, as a
  model element's does, or the sprite from its top left when that would reach past the sprite. Setting
  the boxes again drops them. See `fixtures/ports/client-register-extra-faces`.
- `set-map-decoration-renderer(type, render)` swaps the sprite of a vanilla decoration type or hides it.
- `set-tooltip-component(item, component)` adds sprites and fills under an item's tooltip text.

A server mod that declares `server-pick-item` in both `capabilities` and `experimental` exports
`server-pick-item-hooks` with `horizon_mod_sdk::server_pick_item` and calls `subscribe(true)`. See
`fixtures/ports/server-pick-item`. `on-pick` runs on a middle click in reach and may cancel it or
replace the picked item and count: a count of 0 picks nothing, and an
unknown item or a count past its stack limit leaves vanilla's result. Each mod is asked 16 times per player and tick; past that the pick
is refused. A trap stops the mod and vanilla's result stands.

Since level 115, `server_pick_item::set_components(bytes)` inside `on-pick` gives the replacement that
call returns a component patch: lossless network NBT of at most 64 KiB, as the other stack calls carry.
Bytes that do not decode leave vanilla's result. See `fixtures/ports/server-pick-item-stack`.
