# Hook gap audit (loader events vs the 39 catalog rows)

The original audit used NeoForge 26.3.0.99 universal jar (240 `*Event` classes in `event/`, `client/event/`, `network/`, `common/`) and Fabric API 0.161.0+26.2 (44 modules, 81 event/callback types). It listed class names without running the jars. The classifications follow `horizon.wit` and `hook-catalog.json` at API level 93. **Covered** means a catalog row backs the event, **approx** indicates a coarser hook and **gap** means no Horizon hook.

## API level 93 update

[`client-render-registry`](mods-reference.md#client-render-registry) covers the declarative client render registration hooks: RegisterColorHandlers, RegisterItemModels/RegisterBlockModels/RegisterFluidModels/RegisterSpecialModelRenderer, RegisterTextureAtlases, RegisterSpriteSources, RegisterRenderPipelines, client particle groups, conditional/select item model properties and item decorations. The host validates and stores the registrations and exposes a snapshot; the engine consumes it for tints, item/block model selection, item model properties, supported special renderers, atlases/sprites, particle group limits, decorations and pipeline creation, while the catalog row stays **partial** for fluid model selection, bed/sign special renderers and registered-pipeline draw selection.

## API level 89 update

[`server-world-events`](../mods.md#api-level-89-server-world-events) covers ExplosionEvent, PistonEvent, NoteBlockEvent, CropGrow, Bonemeal, GameRuleChanged, SleepFinishedTime, EntityTeleport, EntityMount and EntityStruckByLightning. The counts below describe the original level 87 audit.

## Covered (catalog rows)
- [Server living events](../mods.md#api-level-88-living-entity-combat-events) cover LivingKnockBack, LivingFall, LivingHeal, LivingBreathe/Drown, LivingShieldBlock, LivingUseTotem, LivingEquipmentChange, LivingChangeTarget, MobEffectEvent, CriticalHit, SweepAttack, ArrowNock/Loose and ProjectileImpact.
- Server player items (level 90): AnvilUpdate, AnvilCraft.Pre, Grindstone preparation, PlayerEnchantItem, TradeWithVillager, ItemFished, PlayerSetSpawn, PlayerWakeUp, CanPlayerSleep, PlayerSwitchHotbarSlot, ItemStackedOnOther. See [timing and limitations](../mods.md#api-level-90-player-items-and-sleep).
- Client presentation (`client-render-events`, API 91): RenderLiving/RenderPlayer/RenderHand/RenderNameTag pre and post, ComputeFovModifier, CalculatePlayerTurn, MovementInputUpdate, ScreenshotEvent, ToastAdd, PlaySound and SelectMusic. See the [callback contract](mods-reference.md#client-render-events) for timing and veto rules.
- Client render registration (`client-render-registry`, API 93, row partial): RegisterColorHandlers, RegisterItemModels/BlockModels/FluidModels/SpecialModelRenderer, RegisterTextureAtlases/SpriteSources, RegisterRenderPipelines, client particle groups, conditional/select item model properties and item decorations are validated and stored for the game via `Mods::client_render_registry_snapshot()`; engine consumers read the snapshot for tints, models, properties, supported special renderers, atlases/sprites, particles, decorations and pipeline creation, with fluid model selection, bed/sign special renderers and registered-pipeline draw selection listed as the row residual.
- Client: ClientTick, ClientLifecycle, ClientPlayerNetwork, ClientChat/ClientChatReceived, InputEvent + RegisterKeyMappings, ScreenEvent, PlayerContainerEvent, ItemTooltip/AddAttributeTooltips, RenderGui/RegisterGuiLayers, RenderLevelStage, RegisterParticleProviders, Sound registration. Fabric: ClientLifecycleEvents, ClientTickEvents, ClientPlayConnectionEvents, ScreenEvents, HudRenderCallback, WorldRenderEvents, ItemTooltipCallback.
- Server: ServerTick/LevelTick/PlayerTick, ServerLifecycle (start/stop/save), PlayerEvent login/logout/respawn/change-dimension, ChunkEvent load/unload, BreakBlock/EntityPlace, PlayerInteractEvent, UseItemOnBlock, LivingEntityUseItem, LivingIncomingDamage/Damage/Death, LivingDrops/ItemToss/ItemEntityPickup, EntityJoinLevel/Leave, LootTableLoad, CommandEvent/RegisterCommands/ServerChat, OnDatapackSync/AddServerReloadListeners, RegisterPayloadHandlers, AdvancementEvent, neighbour/random/scheduled block ticks. Fabric: ServerLifecycleEvents, ServerTickEvents, ServerPlayConnectionEvents, ServerChunkEvents, PlayerBlockBreakEvents, UseBlock/UseItem/AttackEntity callbacks, ServerLivingEntityEvents, CommandRegistrationCallback, LootTableEvents, ServerMessageEvents, networking API, Transfer API, registry sync (via registries-edit).

## Approx (coarser hook exists)
EntityTickEvent (machine/block-entity ticks only), BlockDropsEvent (entity-loot/loot edits), FinalizeSpawn and MobSpawn (entity-spawned, no veto), EntityAttributeModification (entity-attributes.add-modifier), BuildCreativeModeTabContents (no tab API), CustomizeGuiOverlay (hud layers), RenderTooltip (tooltip lines), PlayerXp (no xp event).

## Gaps (no Horizon hook)
- Living/combat gaps include LivingConversion, ArmorHurt, AttackEntity (Neo, Fabric before-attack exists), EndermanAnger, AnimalTame, BabyEntitySpawn, MobSplit.
- Entity: EntityMobGriefing, EntityInvulnerabilityCheck, EntityTravelToDimension, ItemExpire.
- World/blocks: BlockGrowFeature, CreateFluidSource, AlterGround, ChunkWatch, ChunkTicketLevelUpdated, VanillaGameEvent, ModifyCustomSpawners, VillageSiege, MobDespawn.
- Player/items: EnchantmentLevel events, PotionBrew, PlayerSpawnPhantoms, ItemAttributeModifier, StatAward, PlayerDestroyItem, PermissionsChanged.
- Registration: RegisterGameTests, RegisterLootContextParams, RegisterRecipeProperties, RegisterCauldronInteraction, RegisterSpawnPlacements, ExtendPoiTypes, RegisterStructureConversions, AddPackFinders, creative-tab contents, data-generation APIs (Fabric/Neo datagen is build-time, out of scope).
- Client rendering: RenderArm, FrameGraphSetup, ViewportEvent, SoundEngineLoad, RegisterClientCommands, RegisterDebugRenderers, AddClientReloadListeners. (Declarative colour handlers, models, special renderers, atlases/sprite sources, pipelines and particle groups now have the API 93 `client-render-registry` contract; fluid model selection, bed/sign special renderers and pipeline draw dispatch remain residuals.)

## Original estimates at API level 87
Neo 240 listed classes: roughly 60 covered, 10 approx, 125 gap, rest base/abstract classes or build-time. These are estimates from a hand classification, not a generated diff.

## Biggest wins to build next
1. World: fluid source creation, feature growth and chunk watches.
2. Player items: enchantment levels, brewing and item destruction.
3. Client render: arm rendering, viewport events and the remaining API 93 registry engine residuals (fluid model selection, bed/sign special renderers, pipeline draw dispatch).
