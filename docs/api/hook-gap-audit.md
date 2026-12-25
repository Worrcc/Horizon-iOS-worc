# Hook gap audit (loader events vs the original 39 catalog rows)

The original audit used NeoForge 26.3.0.99 universal jar (240 `*Event` classes in `event/`, `client/event/`, `network/`, `common/`) and Fabric API 0.161.0+26.2 (44 modules, 81 event/callback types). It listed class names without running the jars. The classifications follow `horizon.wit` and `hook-catalog.json` at API level 92. **Covered** means a catalog row backs the event, **approx** indicates a coarser hook and **gap** means no Horizon hook.

## API level 92 update

[`server-registration-events`](../mods.md#api-level-92-server-registration-events) remains **partial**. Server consumers cover block-based tests, typed loot predicates on the server and saved-container workers, recipe validation on load and on the next tick after a registration change, structure conversion during integrated and dedicated bulk upgrades and lazy chunk reads, cauldron exchanges, spawn placements, POI location and villager job-site acquisition (including registered POI blocks, with an existing profession slot), declared data packs, component lookups, block-entity command parsing, chest and furnace construction and opt-in furnace ticking. Creative-tab entries sync to connected clients.

Each dimension refreshes cached POI sections after job-site registration changes. Server command feedback reads registered custom names and item names unless a stack overrides or removes them.

Integrated and dedicated servers use the registered pack stack for terrain, biomes and dimension heights when opening a world. Later finder changes reach chunks not generated yet, unless they alter a biome or a dimension type, which needs the world to reopen (`game/world_loading.rs`). Gaps remain for custom villager roles (`mobs/villager_brain.rs`), shared item prototypes (`item_defaults.rs`) and custom tick callbacks (`game/block_entity_ticks.rs`).

## API level 93 update

[`client-render-registry`](mods-reference.md#client-render-registry) covers RegisterColorHandlers, RegisterItemModels, RegisterBlockModels, RegisterFluidModels, RegisterSpecialModelRenderer, RegisterTextureAtlases, RegisterSpriteSources, RegisterRenderPipelines, client particle groups, conditional/select item model properties and item decorations. Fluid surface sprites follow the matching model. Bed and sign items have dedicated geometry. GUI pipelines draw same-name item decorations for their owner. World items keep their own pipeline inside entity batches. See [pipeline precedence and transparency](../mods.md#api-level-93-declarative-client-render-registry) for pack and blend restrictions.

## API level 94 update

[`client-render-pipeline`](../mods.md#api-level-94-client-render-pipeline-callbacks) covers FrameGraphSetup, ViewportEvent, RenderArm, RegisterClientCommands, RegisterDebugRenderers and AddClientReloadListeners through bounded client callbacks. The engine also exposes player, mount and banner preview vetoes, main target cancellation and vertex budgets for custom stages and terrain section uploads.

## API level 95 update

[`server-mob-lifecycle`](../mods.md#api-level-95-mob-lifecycle) covers LivingConversion,
MobSplit, MobDespawn, spawn cluster size, BabyEntitySpawn, AnimalTame, EndermanAnger,
ArmorHurt, equipment drop chance, VillageSiege, ModifyCustomSpawners,
EntityMobGriefing, EntityInvulnerabilityCheck and ItemExpire. Custom spawners
expose counts for existing groups. See the [decision points](../mods.md#server-decision-points)
for the scope of each callback.

## API level 99 update

[`server-entity-travel-attack`](../mods.md#api-level-99-entity-travel-attack-ticks-spawns-and-roles)
covers NeoForge AttackEntityEvent (alongside Fabric before-attack), EntityTravelToDimensionEvent,
EntityTickEvent pre/post, FinalizeSpawn and MobSpawn vetoes, mod-owned villager roles and shared item
prototypes, and mod block-entity tickers. Engine tests cover every symbol, so the catalog row is
supported: villagers take up registered roles at their work blocks and saves keep them, and new item
stacks named by a prototype's id are made from it. Travel covers portals, not command teleports.

## API level 102 update

[`client-world-events`](../mods.md#api-level-102-client-world-events) covers client chunk load and unload, hotbar wheel scroll and window resize. Level and frame events stay with `client-connect` and `client-hud`. Block-entity and entity load, item-in-frame render, block outline, screen effects and fluid tooltip remain gaps. The counts below describe the original level 87 audit.

## API level 89 update

[`server-world-events`](../mods.md#api-level-89-server-world-events) covers ExplosionEvent, PistonEvent, NoteBlockEvent, CropGrow, Bonemeal, GameRuleChanged, SleepFinishedTime, EntityTeleport, EntityMount and EntityStruckByLightning. The counts below describe the original level 87 audit.

## Covered (catalog rows)
- [Server world misc](../mods.md#api-level-96-server-world-misc) covers ChunkWatch and unwatch, ChunkTicketLevelUpdated, VanillaGameEvent, StatAward, PlayLevelSound, explosion knockback, CreateFluidSource, AlterGround, BlockGrowFeature and loot drop context. Registration of custom loot context parameters remains separate.
- [Entity travel, attack and roles](../mods.md#api-level-99-entity-travel-attack-ticks-spawns-and-roles) (level 99, partial row): NeoForge AttackEntityEvent alongside Fabric before-attack, EntityTravelToDimensionEvent with cancel/redirect, EntityTickEvent pre/post, FinalizeSpawn and MobSpawn vetoes, and mod block-entity tickers have engine dispatch and behavioral test coverage; registered custom villager roles and item prototypes still lack engine consumers (`horizon-client/src/mobs/villager.rs` profession lookup and item-stack creation).
- [Client sound engine](mods-reference.md#client-sound-engine) (API 100) covers NeoForge SoundEngineLoad on startup, pack reload and audio device restart.
- [Client registrations and pick item](../mods.md#api-level-111-client-registrations-and-pick-item) (`client-register-extra` and `server-pick-item`, partial) covers EntityRenderersEvent, the map decoration and tooltip component registrations (declarative only) and Fabric PlayerPickItemEvents. Level 115 adds head and leg-swing motion for those boxes and components on a picked replacement; level 118 adds UVs for each box face. Recipe book search categories stay missing.
- [Client extras](../mods.md#api-level-103-client-extras) (`client-registration-extras`, partial) covers RegisterDebugEntriesEvent (text lines only) and RegisterDimensionTransitionScreenEvent (backdrop only).
- [Server player extra](../mods.md#api-level-104-player-events) (`server-player-extra`, partial) covers ItemSmelted, ItemSmithed, start/stop tracking, game mode change, player clone, experience orb pickup, XP and level change, save-to-file and load-from-file; the LAN menu, guest-orb tick and guest-load call sites are compile-checked by an ignored engine test only.
- [Server living events](../mods.md#api-level-88-living-entity-combat-events) cover LivingKnockBack, LivingFall, LivingHeal, LivingBreathe/Drown, LivingShieldBlock, LivingUseTotem, LivingEquipmentChange, LivingChangeTarget, MobEffectEvent, CriticalHit, SweepAttack, ArrowNock/Loose and ProjectileImpact.
- Server player items (level 90): AnvilUpdate, AnvilCraft.Pre, Grindstone preparation, PlayerEnchantItem, TradeWithVillager, ItemFished, PlayerSetSpawn, PlayerWakeUp, CanPlayerSleep, PlayerSwitchHotbarSlot, ItemStackedOnOther. See [timing and limitations](../mods.md#api-level-90-player-items-and-sleep).
- [Custom clicks and respawn positions](../mods.md#api-level-110-custom-clicks-and-respawn-positions) (`server-loader-parity`, partial) covers NeoForge CustomClickActionEvent and PlayerRespawnPositionEvent. AddDebugSubscriptionFlagsEvent is left out: Horizon has no debug subscription system.
- [Respawn destination, break speed and harvest check](../mods.md#api-level-116-respawn-destination-break-speed-and-harvest-check) (`server-loader-parity-extra`, partial) covers PlayerRespawnPositionEvent with dimension and angle before the clone, BreakSpeed and HarvestCheck on the server.
- [Acting on mobs, players and dropped items](../mods.md#api-level-122-acting-on-mobs-players-and-dropped-items) (`server-entity-control`, partial) hurts, burns and strikes any mob for a player, keeps attribute modifiers, enchantment levels and extra invulnerability on players, and reads player state, foods eaten and dropped items.
- [Bags](../mods.md#api-level-125-bags) (`server-bags`, partial) stand in for item containers and their menus: contents on the item, upgrade slots, larger stacks.
- [Farmland trampling and tool block changes](../mods.md#api-level-121-farmland-trampling-and-tool-block-changes) (`server-block-actions`, partial) covers FarmlandTrampleEvent and BlockToolModificationEvent for axes, shovels and hoes. Registered data maps are read with [`server-data-maps`](../mods.md#api-level-120-reading-data-maps).
- Server player misc (API 97, partial): PermissionsChanged, PlayerSpawnPhantoms, ItemAttributeModifier, PlayerDestroyItem, flyable falls, PlayerXpEvent (xp-change), ClientInformationUpdated, PlayerNegotiation, item click actions (not CustomClickActionEvent), spawn point changes (not PlayerRespawnPositionEvent), PotionBrew, EnchantedLoot and EnchantmentLevel now have host callbacks in `server-player-misc`; engine call sites exist only for respawn-position and command xp-change. See [API level 97 player misc](../mods.md#api-level-97-player-misc).
- Client presentation (`client-render-events`, API 91): RenderLiving/RenderPlayer/RenderHand/RenderNameTag pre and post, ComputeFovModifier, CalculatePlayerTurn, MovementInputUpdate, ScreenshotEvent, ToastAdd, PlaySound and SelectMusic. See the [callback contract](mods-reference.md#client-render-events) for timing and veto rules.
- Client render registration (`client-render-registry`, API 93) uses `Mods::client_render_registry_snapshot()` for resource reloads and built-in terrain, entity, item, outline, sky, HUD text and decoration pipelines.
- Client player state (`client-player-state`, API 98): client heart type, game type and pause changes, resource load completion, recipes received, F3 debug-screen entry edits (not debug subscriptions), detached camera distance, effect tooltips, spectator shaders, client-side toasts and music selection. See the [callback contract](mods-reference.md#client-player-state) for bounds and veto rules.
- Client: ClientTick, ClientLifecycle, ClientPlayerNetwork, ClientChat/ClientChatReceived, InputEvent + RegisterKeyMappings, ScreenEvent, PlayerContainerEvent, ItemTooltip/AddAttributeTooltips, RenderGui/RegisterGuiLayers, RenderLevelStage, RegisterParticleProviders, Sound registration. Fabric: ClientLifecycleEvents, ClientTickEvents, ClientPlayConnectionEvents, ScreenEvents, HudRenderCallback, WorldRenderEvents, ItemTooltipCallback.
- Server: ServerTick/LevelTick/PlayerTick, ServerLifecycle (start/stop/save), PlayerEvent login/logout/respawn/change-dimension, ChunkEvent load/unload, BreakBlock/EntityPlace, PlayerInteractEvent, UseItemOnBlock, LivingEntityUseItem, LivingIncomingDamage/Damage/Death, LivingDrops/ItemToss/ItemEntityPickup, EntityJoinLevel/Leave, LootTableLoad, CommandEvent/RegisterCommands/ServerChat, OnDatapackSync/AddServerReloadListeners, RegisterPayloadHandlers, AdvancementEvent, neighbour/random/scheduled block ticks. Fabric: ServerLifecycleEvents, ServerTickEvents, ServerPlayConnectionEvents, ServerChunkEvents, PlayerBlockBreakEvents, UseBlock/UseItem/AttackEntity callbacks, ServerLivingEntityEvents, CommandRegistrationCallback, LootTableEvents, ServerMessageEvents, networking API, Transfer API, registry sync (via registries-edit).

## Approx (coarser hook exists)
BlockDropsEvent (entity-loot/loot edits), EntityAttributeModification (entity-attributes.add-modifier), BuildCreativeModeTabContents (no tab API), CustomizeGuiOverlay (hud layers), RenderTooltip (tooltip lines), PlayerXp (no xp event).

## Gaps (no Horizon hook)
- Registration includes RegisterGameTests, RegisterLootContextParams, RegisterRecipeProperties, RegisterCauldronInteraction, RegisterSpawnPlacements, ExtendPoiTypes, RegisterStructureConversions, AddPackFinders, creative-tab contents, default data components and block-entity-type blocks in the partial level-92 `server-registration-events` API. Fabric/Neo datagen runs at build time and stays out of scope.
- Client rendering: the API 93 exceptions above.

## Original estimates at API level 87
Neo 240 listed classes: roughly 60 covered, 10 approx, 125 gap, rest base/abstract classes or build-time. These are estimates from a hand classification, not a generated diff.

## Biggest wins to build next
1. World: fluid source creation, feature growth and chunk watches.
2. Player items: enchantment levels, brewing and item destruction.
3. Client rendering still needs arm rendering, viewport events and API 93 draw selection outside GUI decorations.

## API level 105 living entity events

`server-living-extra` (partial) offers jumps, ammunition, item use, kills, the effect veto and the death veto. Its gaps are in the hook catalog row.

## API level 101 server extra events

`server-extra-events` (partial) offers hand swap, difficulty change, mob death experience and fluid level change. Its residual in the hook catalog names the families still without an API.

## API level 106 world and block events

`server-world-extra` (partial) offers explosion start, fluid block placement, portal spawn, level load and unload, potential spawns and potion brew pre. Its residual in the hook catalog names what is not offered.

## API level 108 client screen input

`client-screen-input` (partial) offers screen key press and release, character
typed, mouse button press and release, drag, scroll, interaction key and HUD
layer pre callbacks. Its residual in the hook catalog names the partial
coverage against existing client interfaces and what is not offered.

## API level 109 data and network events

`server-data-sync` (partial) offers datapack sync to a player, data map type registration, chat message decoration and tags updated. Its residual in the hook catalog names what is not offered: data map types are limited to item and block registries, chat decoration cannot cancel or alter signed chat bodies, and tags updated fires once per world open or `/reload` rather than per player.
