# Hook gap audit (loader events vs the 39 catalog rows)

The original audit used NeoForge 26.3.0.99 universal jar (240 `*Event` classes in `event/`, `client/event/`, `network/`, `common/`) and Fabric API 0.161.0+26.2 (44 modules, 81 event/callback types). It listed class names without running the jars. The classifications follow `horizon.wit` and `hook-catalog.json` at API level 99. **Covered** means a catalog row backs the event, **approx** indicates a coarser hook and **gap** means no Horizon hook.

## API level 99 update

[`server-entity-travel-attack`](../mods.md#api-level-99-entity-travel-attack-ticks-spawns-and-roles)
covers NeoForge AttackEntityEvent (alongside Fabric before-attack), EntityTravelToDimensionEvent,
EntityTickEvent pre/post, FinalizeSpawn and MobSpawn vetoes, mod-owned villager roles and shared item
prototypes, and mod block-entity tickers. Engine dispatch and behavioral tests cover attack, travel,
entity ticks, spawn vetoes and mod block-entity ticks. The catalog row stays partial: registered
villager roles have no consumer at `horizon-client/src/mobs/villager.rs` (`set_profession` and
`gift_table` use the fixed profession table), and item prototypes have no item-stack creation call
site that accepts a prototype id or component patch.

## API level 89 update

[`server-world-events`](../mods.md#api-level-89-server-world-events) covers ExplosionEvent, PistonEvent, NoteBlockEvent, CropGrow, Bonemeal, GameRuleChanged, SleepFinishedTime, EntityTeleport, EntityMount and EntityStruckByLightning. The counts below describe the original level 87 audit.

## Covered (catalog rows)
- [Entity travel, attack and roles](../mods.md#api-level-99-entity-travel-attack-ticks-spawns-and-roles) (level 99, partial row): NeoForge AttackEntityEvent alongside Fabric before-attack, EntityTravelToDimensionEvent with cancel/redirect, EntityTickEvent pre/post, FinalizeSpawn and MobSpawn vetoes, and mod block-entity tickers have engine dispatch and behavioral test coverage; registered custom villager roles and item prototypes still lack engine consumers (`horizon-client/src/mobs/villager.rs` profession lookup and item-stack creation).
- [Server living events](../mods.md#api-level-88-living-entity-combat-events) cover LivingKnockBack, LivingFall, LivingHeal, LivingBreathe/Drown, LivingShieldBlock, LivingUseTotem, LivingEquipmentChange, LivingChangeTarget, MobEffectEvent, CriticalHit, SweepAttack, ArrowNock/Loose and ProjectileImpact.
- Server player items (level 90): AnvilUpdate, AnvilCraft.Pre, Grindstone preparation, PlayerEnchantItem, TradeWithVillager, ItemFished, PlayerSetSpawn, PlayerWakeUp, CanPlayerSleep, PlayerSwitchHotbarSlot, ItemStackedOnOther. See [timing and limitations](../mods.md#api-level-90-player-items-and-sleep).
- Client presentation (`client-render-events`, API 91): RenderLiving/RenderPlayer/RenderHand/RenderNameTag pre and post, ComputeFovModifier, CalculatePlayerTurn, MovementInputUpdate, ScreenshotEvent, ToastAdd, PlaySound and SelectMusic. See the [callback contract](mods-reference.md#client-render-events) for timing and veto rules.
- Client: ClientTick, ClientLifecycle, ClientPlayerNetwork, ClientChat/ClientChatReceived, InputEvent + RegisterKeyMappings, ScreenEvent, PlayerContainerEvent, ItemTooltip/AddAttributeTooltips, RenderGui/RegisterGuiLayers, RenderLevelStage, RegisterParticleProviders, Sound registration. Fabric: ClientLifecycleEvents, ClientTickEvents, ClientPlayConnectionEvents, ScreenEvents, HudRenderCallback, WorldRenderEvents, ItemTooltipCallback.
- Server: ServerTick/LevelTick/PlayerTick, ServerLifecycle (start/stop/save), PlayerEvent login/logout/respawn/change-dimension, ChunkEvent load/unload, BreakBlock/EntityPlace, PlayerInteractEvent, UseItemOnBlock, LivingEntityUseItem, LivingIncomingDamage/Damage/Death, LivingDrops/ItemToss/ItemEntityPickup, EntityJoinLevel/Leave, LootTableLoad, CommandEvent/RegisterCommands/ServerChat, OnDatapackSync/AddServerReloadListeners, RegisterPayloadHandlers, AdvancementEvent, neighbour/random/scheduled block ticks. Fabric: ServerLifecycleEvents, ServerTickEvents, ServerPlayConnectionEvents, ServerChunkEvents, PlayerBlockBreakEvents, UseBlock/UseItem/AttackEntity callbacks, ServerLivingEntityEvents, CommandRegistrationCallback, LootTableEvents, ServerMessageEvents, networking API, Transfer API, registry sync (via registries-edit).

## Approx (coarser hook exists)
BlockDropsEvent (entity-loot/loot edits), EntityAttributeModification (entity-attributes.add-modifier), BuildCreativeModeTabContents (no tab API), CustomizeGuiOverlay (hud layers), RenderTooltip (tooltip lines), PlayerXp (no xp event).

## Gaps (no Horizon hook)
- Living/combat gaps include LivingConversion, ArmorHurt, EndermanAnger, AnimalTame, BabyEntitySpawn, MobSplit.
- Entity: EntityMobGriefing, EntityInvulnerabilityCheck, ItemExpire.
- World/blocks: BlockGrowFeature, CreateFluidSource, AlterGround, ChunkWatch, ChunkTicketLevelUpdated, VanillaGameEvent, ModifyCustomSpawners, VillageSiege, MobDespawn.
- Player/items: EnchantmentLevel events, PotionBrew, PlayerSpawnPhantoms, ItemAttributeModifier, StatAward, PlayerDestroyItem, PermissionsChanged.
- Registration: RegisterGameTests, RegisterLootContextParams, RegisterRecipeProperties, RegisterCauldronInteraction, RegisterSpawnPlacements, ExtendPoiTypes, RegisterStructureConversions, AddPackFinders, creative-tab contents, data-generation APIs (Fabric/Neo datagen is build-time, out of scope).
- Client rendering: RenderArm, RegisterColorHandlers, RegisterItemModels/BlockModels/SpecialModelRenderer/Fluid models, RegisterRenderPipelines, RegisterTextureAtlases/SpriteSources, FrameGraphSetup, ViewportEvent, SoundEngineLoad, RegisterClientCommands, RegisterDebugRenderers, AddClientReloadListeners.

## Original estimates at API level 87
Neo 240 listed classes: roughly 60 covered, 10 approx, 125 gap, rest base/abstract classes or build-time. These are estimates from a hand classification, not a generated diff.

## Biggest wins to build next
1. World: fluid source creation, feature growth and chunk watches.
2. Player items: enchantment levels, brewing and item destruction.
3. Client render: arm rendering, color handlers and viewport events.
