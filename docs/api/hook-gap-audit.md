# Hook gap audit (loader events vs the 35 catalog rows)

Sources: NeoForge 26.3.0.99 universal jar (240 `*Event` classes in `event/`, `client/event/`, `network/`, `common/`) and Fabric API 0.161.0+26.2 (44 modules, 81 event/callback types). Class names were listed from the jars; no jar was run. Classification is by hand against `horizon.wit` exports and `hook-catalog.json` at API level 87. Status: **covered** = a catalog row backs it, **approx** = a coarser Horizon hook gives most of it, **gap** = no Horizon hook.

## API level 89 update

[`server-world-events`](../mods.md#api-level-89-server-world-events) covers ExplosionEvent, PistonEvent, NoteBlockEvent, CropGrow, Bonemeal, GameRuleChanged, SleepFinishedTime, EntityTeleport, EntityMount and EntityStruckByLightning. The counts below describe the original level 87 audit.

## Covered (catalog rows)
- Client: ClientTick, ClientLifecycle, ClientPlayerNetwork, ClientChat/ClientChatReceived, InputEvent + RegisterKeyMappings, ScreenEvent, PlayerContainerEvent, ItemTooltip/AddAttributeTooltips, RenderGui/RegisterGuiLayers, RenderLevelStage, RegisterParticleProviders, Sound registration. Fabric: ClientLifecycleEvents, ClientTickEvents, ClientPlayConnectionEvents, ScreenEvents, HudRenderCallback, WorldRenderEvents, ItemTooltipCallback.
- Server: ServerTick/LevelTick/PlayerTick, ServerLifecycle (start/stop/save), PlayerEvent login/logout/respawn/change-dimension, ChunkEvent load/unload, BreakBlock/EntityPlace, PlayerInteractEvent, UseItemOnBlock, LivingEntityUseItem, LivingIncomingDamage/Damage/Death, LivingDrops/ItemToss/ItemEntityPickup, EntityJoinLevel/Leave, LootTableLoad, CommandEvent/RegisterCommands/ServerChat, OnDatapackSync/AddServerReloadListeners, RegisterPayloadHandlers, AdvancementEvent, neighbour/random/scheduled block ticks. Fabric: ServerLifecycleEvents, ServerTickEvents, ServerPlayConnectionEvents, ServerChunkEvents, PlayerBlockBreakEvents, UseBlock/UseItem/AttackEntity callbacks, ServerLivingEntityEvents, CommandRegistrationCallback, LootTableEvents, ServerMessageEvents, networking API, Transfer API, registry sync (via registries-edit).

## Approx (coarser hook exists)
EntityTickEvent (machine/block-entity ticks only), BlockDropsEvent (entity-loot/loot edits), FinalizeSpawn and MobSpawn (entity-spawned, no veto), EntityAttributeModification (entity-attributes.add-modifier), BuildCreativeModeTabContents (no tab API), CustomizeGuiOverlay (hud layers), RenderTooltip (tooltip lines), PlayerXp (no xp event).

## Gaps (no Horizon hook)
- Living/combat: LivingKnockBack, LivingFall, LivingHeal, LivingBreathe/Drown, LivingShieldBlock, LivingUseTotem, LivingEquipmentChange, LivingChangeTarget, LivingConversion, MobEffectEvent, ArmorHurt, CriticalHit, SweepAttack, AttackEntity (Neo; Fabric before-attack exists), ArrowNock/Loose, ProjectileImpact, EndermanAnger, AnimalTame, BabyEntitySpawn, MobSplit.
- Entity: EntityMobGriefing, EntityInvulnerabilityCheck, EntityTravelToDimension, ItemExpire.
- World/blocks: BlockGrowFeature, CreateFluidSource, AlterGround, ChunkWatch, ChunkTicketLevelUpdated, VanillaGameEvent, ModifyCustomSpawners, VillageSiege, MobDespawn.
- Player/items: AnvilUpdate/AnvilCraft, Grindstone, PlayerEnchantItem, EnchantmentLevel events, PotionBrew, TradeWithVillager, ItemFished, PlayerSetSpawn, PlayerWakeUp, CanPlayerSleep, PlayerSwitchHotbarSlot, PlayerSpawnPhantoms, ItemStackedOnOther, ItemAttributeModifier, StatAward, PlayerDestroyItem, PermissionsChanged.
- Registration: RegisterGameTests, RegisterLootContextParams, RegisterRecipeProperties, RegisterCauldronInteraction, RegisterSpawnPlacements, ExtendPoiTypes, RegisterStructureConversions, AddPackFinders, creative-tab contents, data-generation APIs (Fabric/Neo datagen is build-time, out of scope).
- Client rendering: RenderLiving/RenderPlayer/RenderHand/RenderArm/RenderNameTag, RegisterColorHandlers, RegisterItemModels/BlockModels/SpecialModelRenderer/Fluid models, RegisterRenderPipelines, RegisterTextureAtlases/SpriteSources, FrameGraphSetup, ViewportEvent, ComputeFovModifier, CalculatePlayerTurn, MovementInputUpdate, ScreenshotEvent, ToastAdd, PlaySound/SelectMusic, SoundEngineLoad, RegisterClientCommands, RegisterDebugRenderers, AddClientReloadListeners.

## Known counts
Neo 240 listed classes: roughly 60 covered, 10 approx, 125 gap, rest base/abstract classes or build-time. These are estimates from a hand classification, not a generated diff.

## Biggest wins to build next
1. Living combat: knockback, fall, heal, effects, shield, totem, equipment change (one `server-living` row).
2. World: fluid source creation, feature growth and chunk watches.
3. Player items: anvil, grindstone, enchant, trade, fishing, sleep/spawn.
4. Client render: per-entity/hand/nametag render events, FOV/camera/turn, sound intercept.
