//! Mod API levels: which of the WIT contract's functions a Horizon has
//! (`docs/api/stability.md`). Every function the game offers mods has the
//! level it arrived at; a Horizon serves every level up to its [`LEVEL`].
//! A mod needs the level of its newest import or opt-in item or render callback. A mod that
//! calls a function this Horizon doesn't have is refused with "update
//! Horizon" instead of a linking error, and the registry lists each
//! version's level so the launcher can tell before it installs.

/// The newest level this Horizon serves.
pub const LEVEL: u32 = 125;

/// Every function the game offers mods, as `interface.function`, with its
/// level. Level 0 is the contract of Horizon 0.2.67 to 0.2.69. A new
/// function takes the next level and raises [`LEVEL`] (the `api_reference`
/// test fails until it is listed here).
pub const FUNCTIONS: [(&str, u32); 435] = [
    ("server-entity-control.hurt-mob", 122),
    ("server-entity-control.ignite-mob", 122),
    ("server-entity-control.lightning", 122),
    ("server-entity-control.items-near", 122),
    ("server-entity-control.push-item", 122),
    ("server-entity-control.state", 122),
    ("server-entity-control.set-modifier", 122),
    ("server-entity-control.remove-modifier", 122),
    ("server-entity-control.set-enchantment-bonus", 122),
    ("server-entity-control.set-invulnerability-bonus", 122),
    ("server-entity-control.foods-eaten", 122),
    ("server-entity-control.consume-worn", 122),
    ("client-worn-layers.set-worn-layer", 123),
    ("server-player-movement.get-movement", 123),
    ("server-player-movement.set-velocity", 123),
    ("server-container-upgrade.upgrade-container", 124),
    ("server-bags.carried", 125),
    ("server-bags.stacks", 125),
    ("server-bags.open", 125),
    ("server-bags.collect", 125),
    ("server-bags.exchange", 125),
    ("server-bags.take", 125),
    ("server-bags.store", 125),
    ("server-bags.move-block", 125),
    ("server-bags.eat", 125),
    ("client-register-extra-faces.set-box-faces", 118),
    ("server-data-maps.get", 120),
    ("server-data-maps.entries", 120),
    ("client-register-extra-motion.set-box-motions", 115),
    ("server-pick-item-stack.set-components", 115),
    ("client-register-extra.set-entity-renderer", 111),
    ("client-register-extra.set-entity-layer", 111),
    ("client-register-extra.set-map-decoration-renderer", 111),
    ("client-register-extra.set-tooltip-component", 111),
    ("server-pick-item.subscribe", 111),
    ("server-data-sync.subscribe", 109),
    ("server-world-extra.subscribe", 106),
    ("server-living-extra.subscribe", 105),
    ("server-player-extra.subscribe", 104),
    ("client-extras.set-debug-entry", 103),
    ("client-extras.set-transition-backdrop", 103),
    ("server-extra-events.subscribe", 101),
    ("client-sound-engine.bind", 100),
    ("server-entity-travel-attack.subscribe", 99),
    ("server-entity-travel-attack.register-villager-role", 99),
    ("server-entity-travel-attack.register-item-prototype", 99),
    ("server-world-misc.subscribe", 96),
    ("client-render-registry.register-block-color-handler", 93),
    ("client-render-registry.register-item-color-handler", 93),
    ("client-render-registry.register-item-model", 93),
    ("client-render-registry.register-block-model", 93),
    ("client-render-registry.register-fluid-model", 93),
    ("client-render-registry.register-special-model-renderer", 93),
    ("client-render-registry.register-texture-atlas", 93),
    ("client-render-registry.register-sprite-source", 93),
    ("client-render-registry.register-render-pipeline", 93),
    ("client-render-registry.register-particle-group", 93),
    ("client-render-registry.register-item-model-property", 93),
    ("client-render-registry.register-item-decoration", 93),
    ("client-render-registry.clear", 93),
    ("server-registration-events.register-game-test", 92),
    ("server-registration-events.register-loot-context-param", 92),
    ("server-registration-events.register-recipe-property", 92),
    (
        "server-registration-events.register-cauldron-interaction",
        92,
    ),
    ("server-registration-events.register-spawn-placement", 92),
    ("server-registration-events.register-poi-type", 92),
    (
        "server-registration-events.register-structure-conversion",
        92,
    ),
    ("server-registration-events.add-creative-tab-contents", 92),
    ("server-registration-events.register-pack-finder", 92),
    ("server-registration-events.set-default-data-component", 92),
    ("server-registration-events.register-block-entity-block", 92),
    ("server-registration-events.unregister", 92),
    ("server-registration-events.clear", 92),
    ("server-world-events.subscribe", 89),
    ("living-hooks.subscribe", 88),
    ("wearables.synced-slots", 87),
    ("worldgen.register", 86),
    ("worldgen.unregister", 86),
    ("worldgen.clear", 86),
    ("client-render-stages.subscribe", 85),
    ("client-render-stages.set-world-layer", 85),
    ("client-render-stages.set-camera-layer", 85),
    ("screens.current", 83),
    ("screens.press", 83),
    ("screens.close", 83),
    ("client-fx.register-particle-renderer", 84),
    ("client-fx.set-mixer", 84),
    ("messaging-ext.set-schema-version", 81),
    ("messaging-ext.server-schema-version", 81),
    ("messaging-ext.player-schema-version", 81),
    ("messaging-ext.send-raw", 81),
    ("messaging-ext.send-raw-to", 81),
    ("messaging-ext.subscribe-raw", 81),
    ("server-block-ticks.reschedule", 68),
    ("server-block-ticks.subscribe", 68),
    ("server-block-ticks.watch", 68),
    ("server-use.subscribe", 68),
    ("server-state.subscribe", 68),
    ("http.send", 82),
    ("http.fetch", 67),
    ("http.read", 67),
    ("messaging.cancel", 67),
    ("messaging.define-packet", 67),
    ("messaging.send", 67),
    ("messaging.send-to", 67),
    ("messaging.subscribe", 67),
    ("client-chat.send", 66),
    ("client-chat.send-command", 66),
    ("client-hud.set-layer", 66),
    ("client-hud.subscribe", 66),
    ("audio-mix.current", 75),
    ("browser-ext.set-layout", 72),
    ("worldgen-events.new-chunks", 71),
    ("block-watch-ext.watch-all-blocks", 70),
    ("server-lifecycle.set-save-begin", 69),
    ("client-fx.register-particle", 76),
    ("client-fx.spawn-particle", 76),
    ("client-fx.register-sound", 76),
    ("client-fx.play-sound", 76),
    ("client-fx.set-ambient", 76),
    ("input.focused", 77),
    ("wearables.register-slot", 80),
    ("wearables.unregister-slot", 80),
    ("wearables.slots", 80),
    ("wearables.equip", 80),
    ("wearables.unequip", 80),
    ("loot-tables.set-table-order", 64),
    ("world.generated-chunks", 11),
    ("shared-attachments.set-shared", 63),
    ("shared-attachments.shared", 63),
    ("shared-attachments.shared-keys", 63),
    ("server-hooks.watch-shared", 63),
    ("fluids.fluid-side", 62),
    ("fluids.set-fluid-capacity", 62),
    ("fluids.insert-fluid", 62),
    ("fluids.extract-fluid", 62),
    ("fluids.transfer-fluid", 62),
    ("fluids.stored-fluid", 62),
    ("net.call-mod", 61),
    ("world.transfer-items-batch", 61),
    ("server-hooks.set-world-hooks", 60),
    ("game.set-tooltip-hook", 58),
    ("http.get", 57),
    ("http.cancel", 57),
    ("game.wall-clock-ms", 56),
    ("container.title", 56),
    ("game.objectives", 55),
    ("game.scoreboard", 55),
    ("game.tab-list", 55),
    ("container.slot-details", 55),
    ("input.held-details", 55),
    ("chat.set-incoming-filter", 55),
    ("block-entities.set-animation", 54),
    ("world.transfer-items", 53),
    ("text.format", 52),
    ("players.tell-rich", 52),
    ("block-entities.set-model", 51),
    ("loot-tables.set-table-edit", 50),
    ("entity-attributes.value", 50),
    ("entity-attributes.modifiers", 50),
    ("entity-attributes.add-modifier", 50),
    ("entity-attributes.remove-modifier", 50),
    ("fake-player.use-item-as", 49),
    ("fake-player.break-with", 49),
    ("block-entities.bind-menu", 49),
    ("block-entities.attach", 49),
    ("block-entities.detach", 49),
    ("block-entities.get", 49),
    ("block-entities.set-slots", 49),
    ("block-entities.set-data", 49),
    ("server-hooks.set-event-hooks", 48),
    ("advancements.award-criterion", 47),
    ("advancements.revoke-criterion", 47),
    ("advancements.has-advancement", 47),
    ("advancements.list-progress", 47),
    ("registries-read.list-ids", 47),
    ("registries-read.tag-contains", 47),
    ("registries-read.tag-members", 47),
    ("bossbars.create", 46),
    ("bossbars.set-progress", 46),
    ("bossbars.set-title", 46),
    ("bossbars.set-colour", 46),
    ("bossbars.add-player", 46),
    ("bossbars.remove-player", 46),
    ("bossbars.remove", 46),
    ("scoreboard.create-objective", 46),
    ("scoreboard.remove-objective", 46),
    ("scoreboard.set-display-slot", 46),
    ("scoreboard.set-score", 46),
    ("scoreboard.add-score", 46),
    ("scoreboard.reset-score", 46),
    ("teams.create", 46),
    ("teams.remove", 46),
    ("teams.add-member", 46),
    ("teams.remove-member", 46),
    ("teams.set-colour", 46),
    ("teams.set-friendly-fire", 46),
    ("teams.set-name-tag-visibility", 46),
    ("client-world.entities-near", 45),
    ("client-world.entity-kinds", 45),
    ("game.food-stats", 45),
    ("game.food-value", 45),
    ("render.hud-bars", 45),
    ("world.top-block", 45),
    ("energy.transfer-energy", 44),
    ("worldgen.site-for-chunk", 43),
    ("worldgen.unregister-feature", 43),
    ("worldgen.register-feature", 43),
    ("world.world-seed", 43),
    ("net.send-to-mod", 42),
    ("net.send-to-all", 42),
    ("net.register", 42),
    ("attachments.set-attachment", 41),
    ("attachments.attachment", 41),
    ("server-hooks.watch-machines", 41),
    ("server-hooks.set-lifecycle-hooks", 40),
    ("lookup.unregister", 39),
    ("lookup.register", 39),
    ("lookup.find", 39),
    ("energy.set-energy-capacity", 39),
    ("energy.insert-energy", 39),
    ("energy.extract-energy", 39),
    ("energy.energy-side", 39),
    ("world.give-item-with-components", 38),
    ("players.claimed-deaths", 38),
    ("server-hooks.set-death-drops", 38),
    ("world.set-machine-stacks", 37),
    ("world.machine-stacks", 37),
    ("world.recipes-for-item", 36),
    ("browser-ext.items-page", 35),
    ("atmosphere.define-post-profile", 34),
    ("atmosphere.set-post-keys", 34),
    ("atmosphere.define-profile", 33),
    ("atmosphere.set-mix", 33),
    ("atmosphere.conditions", 33),
    ("atmosphere.define-effect", 33),
    ("atmosphere.start-emitter", 33),
    ("atmosphere.move-emitter", 33),
    ("atmosphere.stop-emitter", 33),
    ("atmosphere.set-sky-sprites", 33),
    ("world.heightmap", 32),
    ("players.deaths", 31),
    ("players.respawns", 31),
    ("players.vitals", 31),
    ("players.effects", 31),
    ("players.set-health", 31),
    ("players.hurt", 31),
    ("players.set-food", 31),
    ("players.give-experience", 31),
    ("players.give-levels", 31),
    ("players.clear-effects", 31),
    ("players.clear-items", 31),
    ("players.play-sound-to", 31),
    ("world.spawn-particles", 31),
    ("world.explode", 31),
    ("world.make-block-fall", 31),
    ("world.fluid-flow", 31),
    ("menus.open-menu", 30),
    ("menus.set-menu-items", 30),
    ("menus.close-menu", 30),
    ("menus.inventory-slot", 30),
    ("world.block-data", 30),
    ("world.set-block-data", 30),
    ("world.destroy-block", 30),
    ("world.set-break-progress", 30),
    ("world.player-stack-data", 29),
    ("world.container-stack-data", 29),
    ("world.player-held-data", 29),
    ("world.set-player-stack-data", 29),
    ("world.set-container-stack-data", 29),
    ("world.set-player-held-data", 29),
    ("world.give-item-with-data", 29),
    ("world.spawn-item-with-data", 29),
    ("world.player-stacks-with-data", 29),
    ("world.container-stacks-with-data", 29),
    ("world.schedule-tick", 29),
    ("server-hooks.set-behaviour-hooks", 29),
    ("server-hooks.watch-blocks", 29),
    ("server-hooks.watch-items", 29),
    ("world.container-stacks", 28),
    ("world.player-stacks", 28),
    ("canvas.set-screen-items", 28),
    ("canvas.set-box-items", 28),
    ("world.container-move", 28),
    ("world.container-to-player", 28),
    ("world.player-to-container", 28),
    ("server-hooks.set-block-uses", 28),
    ("channel.send", 28),
    ("channel.send-to-player", 28),
    ("input.set-aim-assist", 27),
    ("input.look-device", 27),
    ("players.teleport", 26),
    ("players.permission-level", 26),
    ("world.spawn-point", 26),
    ("input.set-touch-button-context", 25),
    ("client-world.harvest", 24),
    ("input.set-auto-button-shown", 24),
    ("client-world.set-see-through", 23),
    ("client-world.prepared-columns", 23),
    ("container.state", 22),
    ("container.click", 22),
    ("container.take-drag", 22),
    ("container.set-shift-latch", 22),
    ("container.set-screen-button", 22),
    ("container.clear-screen-button", 22),
    ("chat.open", 21),
    ("canvas.set-box-key", 21),
    ("command.run-mod-quiet", 20),
    ("client-world.block-at", 20),
    ("render.set-world-lines", 20),
    ("input.set-touch-button", 20),
    ("input.touch-active", 20),
    ("world.break-blocks-as", 20),
    ("browser-ext.item-facts", 19),
    ("browser-ext.other-recipes", 19),
    ("browser-ext.recipe-count", 19),
    ("browser-ext.recipes-page", 19),
    ("browser-ext.set-recipes", 19),
    ("browser-ext.set-item-lines", 19),
    ("browser-ext.set-bookmarks", 19),
    ("browser-ext.keep-empty", 19),
    ("browser-ext.poll", 19),
    ("canvas.set-placed", 18),
    ("canvas.open-canvas-screen", 18),
    ("canvas.set-canvas-screen", 18),
    ("canvas.close-canvas-screen", 18),
    ("game.world-id", 17),
    ("canvas.create-image", 17),
    ("canvas.update-image", 17),
    ("canvas.drop-image", 17),
    ("canvas.set-corner", 17),
    ("canvas.clear-corner", 17),
    ("canvas.request-frame-budget", 17),
    ("canvas.work-left", 17),
    ("client-world.dimension", 17),
    ("client-world.block-table", 17),
    ("client-world.table-version", 17),
    ("client-world.texture", 17),
    ("client-world.columns", 17),
    ("client-world.changes", 17),
    ("client-world.light", 17),
    ("client-world.biome", 17),
    ("game.raycast-entity", 16),
    ("entities.effect", 15),
    ("entities.push", 15),
    ("entities.hurt-events", 15),
    ("entities.deaths", 15),
    ("players.damage-taken", 15),
    ("players.heal", 15),
    ("players.equipment", 15),
    ("world.spawn-item", 15),
    ("players.damage-item", 15),
    ("entities.tame", 15),
    ("world.block-has-tag", 15),
    ("entities.strike", 15),
    ("players.knockback", 15),
    ("players.push", 15),
    ("world.play-sound", 15),
    ("log.write", 0),
    ("game.get-player", 0),
    ("game.get-clock", 0),
    ("chat.show", 0),
    ("hud.set-panel", 0),
    ("hud.clear", 0),
    ("storage.get", 0),
    ("storage.set", 0),
    ("storage.delete", 0),
    ("command.run", 0),
    ("ui.open-screen", 0),
    ("ui.close-screen", 0),
    ("ui.set-settings", 0),
    ("input.claim-items", 0),
    ("input.register-key", 0),
    ("input.held", 0),
    ("input.poll", 0),
    ("input.claim-wheel", 0),
    ("input.mapping", 0),
    ("input.clicks-per-second", 0),
    ("render.set-hud", 0),
    ("render.gui-size", 0),
    ("render.shake", 0),
    ("render.set-corner", 0),
    ("render.clear-corner", 0),
    ("render.text-width", 0),
    ("render.frame-stats", 0),
    ("render.set-zoom", 0),
    ("render.set-minimap", 1),
    ("players.online", 1),
    ("players.tell", 1),
    ("players.broadcast", 1),
    ("players.take-item", 10),
    ("players.give-item", 10),
    ("players.facing", 11),
    ("players.item-uses", 12),
    ("players.attacks", 12),
    ("players.add-effect", 12),
    ("game.raycast", 2),
    ("command.run-quiet", 3),
    ("world.get-block", 4),
    ("world.get-biome", 4),
    ("world.set-blocks", 4),
    ("world.game-rule", 9),
    ("world.difficulty", 9),
    ("world.time", 9),
    ("world.can-see-sky", 9),
    ("world.set-loot-table", 11),
    ("world.container", 12),
    ("world.set-container", 12),
    ("world.place-structure", 12),
    ("world.set-spawner", 13),
    ("entities.ride", 14),
    ("entities.vehicle", 14),
    ("recipes.items", 5),
    ("recipes.all", 5),
    ("recipes.known", 5),
    ("browser.set-items", 6),
    ("browser.poll", 6),
    ("browser.set-recipes", 6),
    ("recipes.place", 6),
    ("recipes.give", 6),
    ("render.set-far-terrain", 7),
    ("entities.mobs", 9),
    ("entities.near", 9),
    ("entities.give-orders", 12),
    ("entities.spawn", 8),
    ("entities.interactions", 10),
    ("entity-ai.register-class", 78),
    ("entity-ai.remove-class", 78),
    ("entity-ai.set-goals", 78),
    ("entity-ai.goals", 78),
    ("entity-ai.classes", 78),
    ("registries-edit.register-id", 79),
    ("registries-edit.unregister-id", 79),
    ("registries-edit.set-tag-member", 79),
    ("registries-edit.clear", 79),
];

/// Optional guest exports and decision types added at level 48 and later.
pub const EVENT_EXPORTS: [(&str, u32); 178] = [
    ("server-block-actions.farmland-trample", 121),
    ("server-block-actions.tool-modification", 121),
    ("client-screen-input.on-event", 108),
    ("server-data-sync-hooks.on-event", 109),
    ("server-loader-parity.custom-click-action", 110),
    ("server-loader-parity.respawn-position", 110),
    ("server-loader-parity-extra.respawn-transition", 116),
    ("server-loader-parity-extra.break-speed", 116),
    ("server-loader-parity-extra.harvest-check", 116),
    ("server-pick-item-hooks.on-pick", 111),
    ("server-player-extra-hooks.on-event", 104),
    ("server-living-extra-hooks.on-event", 105),
    ("server-world-extra-hooks.on-event", 106),
    ("client-view-events.camera-angles", 107),
    ("client-view-events.fog-color", 107),
    ("client-view-events.fog-distances", 107),
    ("client-view-events.block-outline", 107),
    ("client-view-events.item-in-frame", 107),
    ("client-view-events.tooltip-pre", 107),
    ("client-view-events.tooltip-color", 107),
    ("client-world-events.hotbar-scroll", 102),
    ("client-world-events.window-resize", 102),
    ("client-world-events.chunk-load", 102),
    ("client-world-events.chunk-unload", 102),
    ("server-extra-event-hooks.on-event", 101),
    ("client-sound-engine-events.load", 100),
    ("server-entity-travel-attack-events.attack-entity", 99),
    ("server-entity-travel-attack-events.travel-to-dimension", 99),
    ("server-entity-travel-attack-events.entity-tick-pre", 99),
    ("server-entity-travel-attack-events.entity-tick-post", 99),
    ("server-entity-travel-attack-events.finalize-spawn", 99),
    ("server-entity-travel-attack-events.mob-spawn", 99),
    ("server-entity-travel-attack-events.block-entity-tick", 99),
    ("client-player-state.heart-type", 98),
    ("client-player-state.game-type-change", 98),
    ("client-player-state.pause-change", 98),
    ("client-player-state.resource-load-finished", 98),
    ("client-player-state.recipes-received", 98),
    ("client-player-state.debug-subscription-flags", 98),
    ("client-player-state.detached-camera-distance", 98),
    ("client-player-state.effect-tooltips", 98),
    ("client-player-state.spectator-shaders", 98),
    ("client-player-state.toast", 98),
    ("client-player-state.music-select", 98),
    ("server-player-misc.permissions-changed", 97),
    ("server-player-misc.phantom-spawn", 97),
    ("server-player-misc.item-attribute-modifier", 97),
    ("server-player-misc.destroy-item", 97),
    ("server-player-misc.flyable-fall", 97),
    ("server-player-misc.xp-change", 97),
    ("server-player-misc.client-information-updated", 97),
    ("server-player-misc.negotiation", 97),
    ("server-player-misc.custom-click-action", 97),
    ("server-player-misc.respawn-position", 97),
    ("server-player-misc.brewed-potion", 97),
    ("server-player-misc.enchanted-loot", 97),
    ("server-player-misc.enchantment-level", 97),
    ("server-world-misc-hooks.on-event", 96),
    ("server-mob-lifecycle.conversion", 95),
    ("server-mob-lifecycle.split", 95),
    ("server-mob-lifecycle.despawn", 95),
    ("server-mob-lifecycle.spawn-cluster-size", 95),
    ("server-mob-lifecycle.baby-spawn", 95),
    ("server-mob-lifecycle.animal-tame", 95),
    ("server-mob-lifecycle.enderman-anger", 95),
    ("server-mob-lifecycle.armor-hurt", 95),
    ("server-mob-lifecycle.equipment-drop-chance", 95),
    ("server-mob-lifecycle.village-siege", 95),
    ("server-mob-lifecycle.custom-spawners", 95),
    ("server-mob-lifecycle.mob-griefing", 95),
    ("server-mob-lifecycle.invulnerability-check", 95),
    ("server-mob-lifecycle.item-expire", 95),
    ("client-render-pipeline.frame-graph-setup", 94),
    ("client-render-pipeline.viewport", 94),
    ("client-render-pipeline.debug-renderer", 94),
    ("client-render-pipeline.picture-in-picture", 94),
    ("client-render-pipeline.custom-geometry-submit", 94),
    ("client-render-pipeline.main-render-target", 94),
    ("client-render-pipeline.section-geometry", 94),
    ("client-render-pipeline.client-reload-listener", 94),
    ("client-render-pipeline.client-command", 94),
    ("client-render-pipeline.hand-render", 94),
    ("client-render-events.living-pre", 91),
    ("client-render-events.living-post", 91),
    ("client-render-events.player-pre", 91),
    ("client-render-events.player-post", 91),
    ("client-render-events.hand-pre", 91),
    ("client-render-events.hand-post", 91),
    ("client-render-events.name-tag-pre", 91),
    ("client-render-events.name-tag-post", 91),
    ("client-render-events.fov-modifier", 91),
    ("client-render-events.camera-turn", 91),
    ("client-render-events.movement-input", 91),
    ("client-render-events.screenshot", 91),
    ("client-render-events.toast", 91),
    ("client-render-events.sound-play", 91),
    ("client-render-events.music-select", 91),
    ("server-player-items.anvil-update", 90),
    ("server-player-items.anvil-craft", 90),
    ("server-player-items.grindstone", 90),
    ("server-player-items.enchant-item", 90),
    ("server-player-items.villager-trade", 90),
    ("server-player-items.item-fished", 90),
    ("server-player-items.set-spawn", 90),
    ("server-player-items.wake-up", 90),
    ("server-player-items.can-sleep", 90),
    ("server-player-items.hotbar-slot-switch", 90),
    ("server-player-items.item-stacked-on-other", 90),
    ("server-world-hooks.on-event", 89),
    ("living-events.knockback", 88),
    ("living-events.falling", 88),
    ("living-events.healing", 88),
    ("living-events.breathe", 88),
    ("living-events.shield-block", 88),
    ("living-events.totem-used", 88),
    ("living-events.equipment-changed", 88),
    ("living-events.mob-effect-changed", 88),
    ("living-events.critical-hit", 88),
    ("living-events.sweep-attack", 88),
    ("living-events.arrow-nocked", 88),
    ("living-events.arrow-loosed", 88),
    ("living-events.projectile-impact", 88),
    ("living-events.target-changed", 88),
    ("client-render-stages-events.frame", 85),
    ("entity-ai-events.goal-tick", 78),
    ("server-block-ticks-events.neighbour", 68),
    ("server-block-ticks-events.random", 68),
    ("server-block-ticks-events.scheduled", 68),
    ("server-block-ticks-events.ticked", 68),
    ("server-use-events.after-interact", 68),
    ("server-use-events.after-use", 68),
    ("server-use-events.before-attack", 68),
    ("server-use-events.before-use", 68),
    ("server-state-events.advancement-added", 68),
    ("server-state-events.team-changed", 68),
    ("server-state-events.score-changed", 68),
    ("http-chunk-events.chunk", 67),
    ("messaging-ext-events.raw", 81),
    ("messaging-ext-events.action", 81),
    ("messaging-events.message", 67),
    ("messaging-events.outgoing", 67),
    ("client-chat-events.incoming", 66),
    ("client-hud-events.frame", 66),
    ("container-server-clicks.veto", 73),
    ("browser-events.panel-opened", 72),
    ("server-lifecycle-events.save-begin", 69),
    ("server-events.before-save", 40),
    ("server-events.after-save", 40),
    ("server-events.command-dispatching", 65),
    ("server-events.craft-executing", 64),
    ("server-events.shared-changed", 63),
    ("net-events.request", 61),
    ("server-events.player-logging-in", 60),
    ("server-events.player-changed-dimension", 60),
    ("server-events.chunk-loaded", 60),
    ("server-events.chunk-unloaded", 60),
    ("server-events.entity-spawned", 60),
    ("server-events.entity-untracked", 60),
    ("server-events.living-damage", 60),
    ("server-events.living-damaged", 60),
    ("server-events.entity-loot", 60),
    ("client-events.start-tick", 59),
    ("client-events.end-tick", 59),
    ("client-events.shutdown", 59),
    ("client-events.connect", 59),
    ("client-events.disconnect", 59),
    ("client-events.world-unload", 59),
    ("reload-events.reloaded", 59),
    ("server-reload-events.reloaded", 59),
    ("tooltip-events.lines", 58),
    ("http-events.response", 57),
    ("container-clicks.veto", 56),
    ("chat-events.filter", 55),
    ("server-events.block-entity-ticked", 49),
    ("server-events.player-damage", 48),
    ("server-events.command-executing", 48),
    ("server-events.item-dropped", 48),
    ("server-events.entity-died", 48),
];
pub const EVENT_TYPES: [(&str, u32); 55] = [
    ("server-block-actions.trample", 121),
    ("server-block-actions.tool-action", 121),
    ("server-block-actions.tool-use", 121),
    ("server-block-actions.tool-decision", 121),
    ("client-screen-input.screen-view", 108),
    ("client-screen-input.screen-event", 108),
    ("client-screen-input.screen-decision", 108),
    ("server-data-sync-hooks.data-map-type", 109),
    ("server-data-sync-hooks.data-sync-event", 109),
    ("server-data-sync-hooks.data-sync-decision", 109),
    ("server-pick-item-hooks.pick-target", 111),
    ("server-pick-item-hooks.pick-event", 111),
    ("server-pick-item-hooks.pick-decision", 111),
    ("server-player-extra-hooks.player-event", 104),
    ("server-player-extra-hooks.player-decision", 104),
    ("server-living-extra-hooks.actor", 105),
    ("server-living-extra-hooks.stack", 105),
    ("server-living-extra-hooks.living-extra-event", 105),
    ("server-living-extra-hooks.living-extra-decision", 105),
    ("server-world-extra-hooks.extra-event", 106),
    ("server-world-extra-hooks.extra-decision", 106),
    ("server-world-extra-hooks.spawn-entry", 106),
    ("client-view-events.fog-planes", 107),
    ("server-extra-event-hooks.extra-event", 101),
    ("server-extra-event-hooks.extra-decision", 101),
    ("server-entity-travel-attack.entity-config", 99),
    ("server-entity-travel-attack.villager-role", 99),
    ("server-entity-travel-attack.item-prototype", 99),
    ("server-entity-travel-attack-events.decision", 99),
    ("server-entity-travel-attack-events.travel-decision", 99),
    ("server-world-misc-hooks.misc-event", 96),
    ("server-world-misc-hooks.decision", 96),
    ("server-world-hooks.world-event", 89),
    ("server-world-hooks.decision", 89),
    ("living-events.decision", 88),
    ("living-events.amount-decision", 88),
    ("living-hooks.living-config", 88),
    ("server-use-events.decision", 68),
    ("server-use.use-context", 68),
    ("server-state.team", 68),
    ("http.method", 67),
    ("messaging.field-kind", 67),
    ("client-chat-events.chat-decision", 66),
    ("server-events.command-dispatch", 65),
    ("server-events.command-source", 65),
    ("server-events.dispatch-decision", 65),
    ("server-hooks.world-event-config", 74),
    ("server-events.login-decision", 60),
    ("server-events.chunk-coord", 60),
    ("server-events.loot-edit", 60),
    ("server-events.loot-decision", 60),
    ("chat-events.decision", 55),
    ("server-hooks.event-config", 48),
    ("server-events.damage-decision", 48),
    ("server-events.command-decision", 48),
];

/// What the game's program carries so the launcher can read its level
/// without running it: `horizon-mod-api-level:0001;` (four digits). A
/// program from before the mark serves level 0.
pub const MARK: [u8; 27] = {
    let mut mark = *b"horizon-mod-api-level:0000;";
    let mut level = LEVEL;
    let mut i = 25;
    while level > 0 {
        mark[i] = b'0' + (level % 10) as u8;
        level /= 10;
        i -= 1;
    }
    mark
};

/// The level a program's bytes carry in their [`MARK`], if any.
pub fn read_mark(program: &[u8]) -> Option<u32> {
    let prefix = &MARK[..22];
    program
        .windows(MARK.len())
        .filter(|w| w.starts_with(prefix) && w[26] == b';')
        .find_map(|w| std::str::from_utf8(&w[22..26]).ok()?.parse().ok())
}

/// A function's level; None for one this Horizon doesn't have.
pub fn level_of(function: &str) -> Option<u32> {
    FUNCTIONS
        .iter()
        .chain(EVENT_EXPORTS.iter())
        .chain(EVENT_TYPES.iter())
        .find(|(name, _)| *name == function)
        .map(|&(_, level)| level)
}

/// The level a mod needs, from the functions it imports (as [`imports`]
/// names them): its newest function's. A function this Horizon doesn't
/// know comes from a newer one, so it needs more than [`LEVEL`]; that
/// function is returned with it, for the message.
pub fn needed<'a>(imports: impl IntoIterator<Item = &'a str>) -> (u32, Option<&'a str>) {
    let mut needed = (0, None);
    for name in imports {
        match level_of(name) {
            Some(level) if level > needed.0 => needed = (level, Some(name)),
            Some(_) => {}
            None => return (LEVEL + 1, Some(name)),
        }
    }
    needed
}

/// Why this Horizon can't run a mod that needs `level`, or None when it can.
pub fn too_new(level: u32, function: Option<&str>) -> Option<String> {
    (level > LEVEL).then(|| {
        let uses = function.map_or(String::new(), |f| format!(" (it uses {f})"));
        format!("made for a newer Horizon{uses}: update Horizon to run it")
    })
}

/// The functions a mod's component imports from Horizon (`horizon:mods/*`),
/// as `interface.function`, plus callbacks that require a host API level.
#[cfg(any(feature = "runtime", feature = "index"))]
pub fn imports(wasm: &[u8]) -> Result<Vec<String>, String> {
    use wasmparser::{
        Parser, Payload, Validator, WasmFeatures, component_types::ComponentEntityType,
    };
    let types = Validator::new_with_features(WasmFeatures::all())
        .validate_all(wasm)
        .map_err(|e| format!("not a component: {e}"))?;
    let types = types.as_ref();
    let mut out = Vec::new();
    // These optional exports have no host imports to signal their API level.
    for interface in [
        "server-data-sync-hooks",
        "server-player-extra-hooks",
        "server-pick-item-hooks",
        "server-extra-event-hooks",
        "server-living-extra-hooks",
        "server-player-items",
        "server-mob-lifecycle",
        "client-render-events",
        "client-render-pipeline",
        "server-player-misc",
        "client-player-state",
        "server-entity-travel-attack-events",
        "client-sound-engine-events",
        "client-world-events",
        "server-world-extra-hooks",
        "client-view-events",
        "client-screen-input",
        "server-loader-parity",
        "server-loader-parity-extra",
        "server-block-actions",
    ] {
        let name = format!("horizon:mods/{interface}@0.1.0");
        let Some(item) = types.component_item_for_export(&name) else {
            continue;
        };
        let ComponentEntityType::Instance(id) = item.ty else {
            continue;
        };
        for (function, export) in &types[id].exports {
            if matches!(export.ty, ComponentEntityType::Func(_)) {
                out.push(format!("{interface}.{function}"));
            }
        }
    }
    for payload in Parser::new(0).parse_all(wasm) {
        let Payload::ComponentImportSection(section) = payload.map_err(|e| e.to_string())? else {
            continue;
        };
        for import in section {
            let name = import.map_err(|e| e.to_string())?.name.name;
            // `horizon:mods/render@0.1.0` → `render`.
            let Some(interface) = name.strip_prefix("horizon:mods/") else {
                continue;
            };
            let interface = interface.split('@').next().unwrap_or(interface);
            let Some(item) = types.component_item_for_import(name) else {
                continue;
            };
            if let ComponentEntityType::Instance(id) = item.ty {
                for (function, export) in &types[id].exports {
                    if matches!(export.ty, ComponentEntityType::Func(_)) {
                        out.push(format!("{interface}.{function}"));
                    }
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_listed_once_and_up_to_this_horizons() {
        for (i, (name, level)) in FUNCTIONS.iter().enumerate() {
            assert!(*level <= LEVEL, "{name}");
            assert!(
                FUNCTIONS[..i].iter().all(|(other, _)| other != name),
                "{name} twice"
            );
        }
        assert!(
            FUNCTIONS
                .iter()
                .chain(EVENT_EXPORTS.iter())
                .any(|&(_, level)| level == LEVEL)
        );
    }

    #[test]
    fn api92_server_registration_events_have_an_additive_level() {
        for name in [
            "server-registration-events.register-game-test",
            "server-registration-events.register-loot-context-param",
            "server-registration-events.register-recipe-property",
            "server-registration-events.register-cauldron-interaction",
            "server-registration-events.register-spawn-placement",
            "server-registration-events.register-poi-type",
            "server-registration-events.register-structure-conversion",
            "server-registration-events.add-creative-tab-contents",
            "server-registration-events.register-pack-finder",
            "server-registration-events.set-default-data-component",
            "server-registration-events.register-block-entity-block",
            "server-registration-events.unregister",
            "server-registration-events.clear",
        ] {
            assert_eq!(needed(["game.world-id", name]), (92, Some(name)));
            assert_eq!(level_of(name), Some(92));
        }
        assert_eq!(
            needed(["game.world-id", "client-render-events.sound-play"]),
            (91, Some("client-render-events.sound-play"))
        );
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(92, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api66_client_chat_has_an_additive_level() {
        for name in ["client-chat.send", "client-chat.send-command"] {
            assert_eq!(needed(["game.world-id", name]), (66, Some(name)));
        }
        assert_eq!(
            needed(["client-chat-events.incoming"]),
            (66, Some("client-chat-events.incoming"))
        );
        assert_eq!(
            needed(["chat.set-incoming-filter"]),
            (55, Some("chat.set-incoming-filter"))
        );
    }

    #[test]
    fn api69_save_begin_has_an_additive_level() {
        for name in [
            "server-lifecycle.set-save-begin",
            "server-lifecycle-events.save-begin",
        ] {
            assert_eq!(needed(["game.world-id", name]), (69, Some(name)));
        }
        assert_eq!(
            needed(["server-hooks.set-lifecycle-hooks"]),
            (40, Some("server-hooks.set-lifecycle-hooks"))
        );
        assert_eq!(
            needed(["server-events.before-save"]),
            (40, Some("server-events.before-save"))
        );
        assert_eq!(
            needed(["server-events.after-save"]),
            (40, Some("server-events.after-save"))
        );
    }

    #[test]
    fn api76_client_fx_has_an_additive_level() {
        for name in [
            "client-fx.register-particle",
            "client-fx.spawn-particle",
            "client-fx.register-sound",
            "client-fx.play-sound",
            "client-fx.set-ambient",
        ] {
            assert_eq!(needed(["game.world-id", name]), (76, Some(name)));
        }
        assert_eq!(
            needed(["world.spawn-particles"]),
            (31, Some("world.spawn-particles"))
        );
        assert_eq!(
            needed(["atmosphere.define-effect"]),
            (33, Some("atmosphere.define-effect"))
        );
        assert_eq!(
            needed(["game.world-id", "input.focused"]),
            (77, Some("input.focused"))
        );
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(76, None), None);
        assert_eq!(too_new(77, None), None);
        assert_eq!(too_new(78, None), None);
        assert_eq!(too_new(79, None), None);
        assert_eq!(needed(["game.world-id"]), (17, Some("game.world-id")));
    }

    #[test]
    fn api78_entity_ai_has_an_additive_level() {
        for name in [
            "entity-ai.register-class",
            "entity-ai.remove-class",
            "entity-ai.set-goals",
            "entity-ai.goals",
            "entity-ai.classes",
            "entity-ai-events.goal-tick",
        ] {
            assert_eq!(needed(["game.world-id", name]), (78, Some(name)));
        }
        assert_eq!(too_new(78, None), None);
        assert_eq!(too_new(79, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api79_registry_edit_has_an_additive_level() {
        for name in [
            "registries-edit.register-id",
            "registries-edit.unregister-id",
            "registries-edit.set-tag-member",
            "registries-edit.clear",
        ] {
            assert_eq!(needed(["game.world-id", name]), (79, Some(name)));
        }
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(79, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
        assert_eq!(level_of("registries-read.tag-contains"), Some(47));
    }

    #[test]
    fn api80_wearables_have_an_additive_level() {
        for name in [
            "wearables.register-slot",
            "wearables.unregister-slot",
            "wearables.slots",
            "wearables.equip",
            "wearables.unequip",
        ] {
            assert_eq!(needed(["game.world-id", name]), (80, Some(name)));
        }
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(80, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api81_messaging_ext_has_an_additive_level() {
        for name in [
            "messaging-ext.set-schema-version",
            "messaging-ext.server-schema-version",
            "messaging-ext.player-schema-version",
            "messaging-ext.send-raw",
            "messaging-ext.send-raw-to",
            "messaging-ext.subscribe-raw",
            "messaging-ext-events.raw",
            "messaging-ext-events.action",
        ] {
            assert_eq!(needed(["game.world-id", name]), (81, Some(name)));
        }
        assert_eq!(
            needed(["messaging.define-packet"]),
            (67, Some("messaging.define-packet"))
        );
        assert_eq!(needed(["channel.send"]), (28, Some("channel.send")));
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(81, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api82_http_send_has_an_additive_level() {
        assert_eq!(
            needed(["game.world-id", "http.send"]),
            (82, Some("http.send"))
        );
        assert_eq!(needed(["http.fetch"]), (67, Some("http.fetch")));
        assert_eq!(needed(["http.get"]), (57, Some("http.get")));
        assert_eq!(level_of("http.send"), Some(82));
        assert_eq!(LEVEL, 125);
    }

    #[test]
    fn api84_client_fx_renderer_and_mixer_have_an_additive_level() {
        for name in [
            "client-fx.register-particle-renderer",
            "client-fx.set-mixer",
        ] {
            assert_eq!(needed(["game.world-id", name]), (84, Some(name)));
            assert_eq!(level_of(name), Some(84));
        }
        assert_eq!(
            needed(["client-fx.spawn-particle"]),
            (76, Some("client-fx.spawn-particle"))
        );
        assert_eq!(level_of("client-fx.spawn-particle"), Some(76));
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(84, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api86_worldgen_registries_have_an_additive_level() {
        for name in ["worldgen.register", "worldgen.unregister", "worldgen.clear"] {
            assert_eq!(needed(["game.world-id", name]), (86, Some(name)));
            assert_eq!(level_of(name), Some(86));
        }
        assert_eq!(
            needed(["game.world-id", "worldgen.register-feature"]),
            (43, Some("worldgen.register-feature"))
        );
        assert_eq!(level_of("worldgen.site-for-chunk"), Some(43));
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(86, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api98_client_player_state_has_an_additive_level() {
        for name in [
            "client-player-state.heart-type",
            "client-player-state.game-type-change",
            "client-player-state.pause-change",
            "client-player-state.resource-load-finished",
            "client-player-state.recipes-received",
            "client-player-state.debug-subscription-flags",
            "client-player-state.detached-camera-distance",
            "client-player-state.effect-tooltips",
            "client-player-state.spectator-shaders",
            "client-player-state.toast",
            "client-player-state.music-select",
        ] {
            assert_eq!(needed(["game.world-id", name]), (98, Some(name)));
            assert_eq!(level_of(name), Some(98));
        }
    }

    #[test]
    fn api87_wearables_synced_slots_has_an_additive_level() {
        {
            let name = "wearables.synced-slots";
            assert_eq!(level_of(name), Some(87));
            assert_eq!(needed(["game.world-id", name]), (87, Some(name)));
        }
        for old in [
            "wearables.register-slot",
            "wearables.unregister-slot",
            "wearables.slots",
            "wearables.equip",
            "wearables.unequip",
        ] {
            assert_eq!(level_of(old), Some(80));
        }
    }

    #[test]
    fn api65_server_commands_have_an_additive_level() {
        for name in [
            "server-events.command-dispatching",
            "server-events.command-dispatch",
            "server-events.command-source",
            "server-events.dispatch-decision",
        ] {
            assert_eq!(needed(["game.world-id", name]), (65, Some(name)));
        }
        // The API 48 hook and its type keep their shape and level.
        assert_eq!(
            needed(["server-events.command-executing"]),
            (48, Some("server-events.command-executing"))
        );
        assert_eq!(level_of("server-events.command-decision"), Some(48));
        assert_eq!(
            needed(["server-events.craft-executing"]),
            (64, Some("server-events.craft-executing"))
        );
    }

    #[test]
    fn api64_recipes_and_loot_have_an_additive_level() {
        for name in [
            "server-events.craft-executing",
            "loot-tables.set-table-order",
        ] {
            assert_eq!(needed(["game.world-id", name]), (64, Some(name)));
        }
        assert_eq!(
            needed(["loot-tables.set-table-edit"]),
            (50, Some("loot-tables.set-table-edit"))
        );
        assert_eq!(
            needed(["server-events.command-executing"]),
            (48, Some("server-events.command-executing"))
        );
    }

    #[test]
    fn api63_shared_attachments_have_an_additive_level() {
        for name in [
            "shared-attachments.set-shared",
            "shared-attachments.shared",
            "shared-attachments.shared-keys",
            "server-hooks.watch-shared",
            "server-events.shared-changed",
        ] {
            assert_eq!(needed(["game.world-id", name]), (63, Some(name)));
        }
        assert_eq!(
            needed(["fluids.insert-fluid"]),
            (62, Some("fluids.insert-fluid"))
        );
        assert_eq!(too_new(LEVEL, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api60_world_events_have_an_additive_level() {
        for &(name, level) in FUNCTIONS
            .iter()
            .chain(EVENT_EXPORTS.iter())
            .chain(EVENT_TYPES.iter())
        {
            if level == 60 {
                assert_eq!(needed(["world.get-block", name]), (60, Some(name)));
            }
        }
        assert_eq!(level_of("server-events.player-damage"), Some(48));
        assert_eq!(level_of("server-reload-events.reloaded"), Some(59));
        assert_eq!(level_of("server-hooks.world-event-config"), Some(74));
    }

    #[test]
    fn api59_observations_have_an_additive_level() {
        for name in [
            "client-events.start-tick",
            "client-events.end-tick",
            "client-events.shutdown",
            "client-events.connect",
            "client-events.disconnect",
            "client-events.world-unload",
            "reload-events.reloaded",
            "server-reload-events.reloaded",
        ] {
            assert_eq!(needed(["game.world-id", name]), (59, Some(name)));
        }
        assert_eq!(needed(["game.world-id"]), (17, Some("game.world-id")));
        assert_eq!(too_new(59, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api85_client_render_stages_have_an_additive_level() {
        for name in [
            "client-render-stages.subscribe",
            "client-render-stages.set-world-layer",
            "client-render-stages.set-camera-layer",
        ] {
            assert_eq!(needed(["game.world-id", name]), (85, Some(name)));
            assert_eq!(level_of(name), Some(85));
        }
        assert_eq!(
            needed(["client-render-stages-events.frame"]),
            (85, Some("client-render-stages-events.frame"))
        );
        assert_eq!(
            needed(["client-hud.subscribe"]),
            (66, Some("client-hud.subscribe"))
        );
        assert_eq!(level_of("client-render-stages-events.frame"), Some(85));
        assert_eq!(level_of("client-hud.subscribe"), Some(66));
        assert_eq!(too_new(85, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api83_screens_has_an_additive_level() {
        for name in ["screens.current", "screens.press", "screens.close"] {
            assert_eq!(needed(["game.world-id", name]), (83, Some(name)));
        }
        assert_eq!(level_of("screens.current"), Some(83));
        assert_eq!(level_of("http.send"), Some(82));
        assert_eq!(LEVEL, 125);
    }

    #[test]
    fn api93_client_render_registry_has_an_additive_level() {
        let functions = [
            "client-render-registry.register-block-color-handler",
            "client-render-registry.register-item-color-handler",
            "client-render-registry.register-item-model",
            "client-render-registry.register-block-model",
            "client-render-registry.register-fluid-model",
            "client-render-registry.register-special-model-renderer",
            "client-render-registry.register-texture-atlas",
            "client-render-registry.register-sprite-source",
            "client-render-registry.register-render-pipeline",
            "client-render-registry.register-particle-group",
            "client-render-registry.register-item-model-property",
            "client-render-registry.register-item-decoration",
            "client-render-registry.clear",
        ];
        for name in functions {
            assert_eq!(needed(["game.world-id", name]), (93, Some(name)));
            assert_eq!(level_of(name), Some(93));
        }
        assert_eq!(level_of("client-render-events.music-select"), Some(91));
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(93, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api94_client_render_pipeline_has_an_additive_level() {
        for name in [
            "client-render-pipeline.frame-graph-setup",
            "client-render-pipeline.viewport",
            "client-render-pipeline.debug-renderer",
            "client-render-pipeline.picture-in-picture",
            "client-render-pipeline.custom-geometry-submit",
            "client-render-pipeline.main-render-target",
            "client-render-pipeline.section-geometry",
            "client-render-pipeline.client-reload-listener",
            "client-render-pipeline.client-command",
            "client-render-pipeline.hand-render",
        ] {
            assert_eq!(level_of(name), Some(94), "{name}");
            assert_eq!(needed(["game.world-id", name]), (94, Some(name)), "{name}");
        }
        assert_eq!(
            needed(["client-render-events.living-pre"]),
            (91, Some("client-render-events.living-pre"))
        );
        assert_eq!(level_of("client-render-stages.subscribe"), Some(85));
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(94, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api104_server_player_extra_has_an_additive_level() {
        for name in [
            "server-player-extra.subscribe",
            "server-player-extra-hooks.on-event",
            "server-player-extra-hooks.player-event",
            "server-player-extra-hooks.player-decision",
        ] {
            assert_eq!(level_of(name), Some(104), "{name}");
        }
        assert_eq!(
            needed(["game.world-id", "server-player-extra.subscribe"]),
            (104, Some("server-player-extra.subscribe"))
        );
        assert_eq!(
            needed([
                "game.world-id",
                "server-player-extra.subscribe",
                "server-player-extra-hooks.on-event"
            ]),
            (104, Some("server-player-extra.subscribe"))
        );
        assert_eq!(
            needed(["game.world-id", "server-extra-events.subscribe"]),
            (101, Some("server-extra-events.subscribe"))
        );
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(104, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api108_client_screen_input_has_an_additive_level() {
        assert_eq!(level_of("client-screen-input.on-event"), Some(108));
        for name in [
            "client-screen-input.screen-view",
            "client-screen-input.screen-event",
            "client-screen-input.screen-decision",
        ] {
            assert_eq!(level_of(name), Some(108), "{name}");
        }
        assert_eq!(
            needed(["game.world-id", "client-screen-input.on-event"]),
            (108, Some("client-screen-input.on-event"))
        );
        assert_eq!(
            needed(["client-view-events.tooltip-pre"]),
            (107, Some("client-view-events.tooltip-pre"))
        );
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(108, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn api120_data_map_reads_and_api121_block_actions_have_an_additive_level() {
        for (f, level) in [
            ("server-data-maps.get", 120),
            ("server-data-maps.entries", 120),
            ("server-block-actions.farmland-trample", 121),
            ("server-block-actions.tool-modification", 121),
            ("server-container-upgrade.upgrade-container", 124),
        ] {
            assert_eq!(needed(["server-data-sync.subscribe", f]), (level, Some(f)));
        }
    }

    #[test]
    fn api115_box_motions_and_pick_components_have_an_additive_level() {
        for f in [
            "client-register-extra-motion.set-box-motions",
            "server-pick-item-stack.set-components",
        ] {
            assert_eq!(needed([f]), (115, Some(f)));
        }
    }

    #[test]
    fn api122_server_entity_control_has_an_additive_level() {
        assert_eq!(
            needed(["server-data-sync.subscribe", "server-entity-control.state"]),
            (122, Some("server-entity-control.state"))
        );
    }

    #[test]
    fn api109_server_data_sync_has_an_additive_level() {
        for name in [
            "server-data-sync.subscribe",
            "server-data-sync-hooks.on-event",
            "server-data-sync-hooks.data-sync-event",
            "server-data-sync-hooks.data-sync-decision",
            "server-data-sync-hooks.data-map-type",
        ] {
            assert_eq!(level_of(name), Some(109), "{name}");
        }
        assert_eq!(
            needed(["game.world-id", "server-data-sync.subscribe"]),
            (109, Some("server-data-sync.subscribe"))
        );
        assert_eq!(
            needed([
                "game.world-id",
                "server-data-sync.subscribe",
                "server-data-sync-hooks.on-event"
            ]),
            (109, Some("server-data-sync.subscribe"))
        );
        assert_eq!(LEVEL, 125);
        assert_eq!(too_new(109, None), None);
        assert!(too_new(LEVEL + 1, None).is_some());
    }

    #[test]
    fn the_mark_carries_the_level() {
        assert_eq!(read_mark(&MARK), Some(LEVEL));
        let mut program = b"\0\x7fELF horizon-mod-api-level: horizon-mod-api-level:".to_vec();
        program.extend_from_slice(&MARK);
        program.extend_from_slice(b"\0rest");
        assert_eq!(read_mark(&program), Some(LEVEL));
        assert_eq!(read_mark(b"horizon-mod-api-level:12;"), None);
        assert_eq!(read_mark(b"no mark"), None);
    }

    #[test]
    fn a_mod_needs_its_newest_function() {
        assert_eq!(needed(["log.write", "hud.set-panel"]), (0, None));
        assert_eq!(
            needed(["log.write", "render.set-minimap", "hud.clear"]),
            (1, Some("render.set-minimap"))
        );
        assert_eq!(
            needed(["render.set-minimap", "render.set-sky"]),
            (LEVEL + 1, Some("render.set-sky"))
        );
        assert_eq!(
            needed(["players.facing", "players.teleport", "world.spawn-point"]),
            (26, Some("players.teleport"))
        );
        assert_eq!(too_new(LEVEL, None), None);
        assert_eq!(
            too_new(LEVEL + 1, Some("render.set-sky")).as_deref(),
            Some("made for a newer Horizon (it uses render.set-sky): update Horizon to run it")
        );
    }
}
