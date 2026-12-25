//! Write Horizon mods in Rust (`docs/mods.md`).
//!
//! API level 28: [`canvas::set_screen_items`] and [`canvas::set_box_items`]
//! draw item icons on canvases; [`server::world::player_stacks`] reads an online
//! player's main inventory, including earlier storage reservations in the batch.
//!
//! A mod is a type implementing [`Mod`], exported with [`export_mod!`] from
//! a `cdylib` crate built for `wasm32-unknown-unknown`;
//! `cargo horizon-mod build` turns it into the component the game loads.
//!
//! ```ignore
//! use horizon_mod_sdk::{Mod, Registration, chat};
//!
//! struct Hello;
//! impl Mod for Hello {
//!     fn init() -> Result<(Self, Registration), String> {
//!         Ok((Hello, Registration::new().command("hello")))
//!     }
//!     fn command(&mut self, _name: &str, _args: &str) -> Result<Option<String>, String> {
//!         chat::show("Hello from a mod!");
//!         Ok(None)
//!     }
//! }
//! horizon_mod_sdk::export_mod!(Hello);
//! ```
//!
//! Every interface but `log` is a capability: list the ones the mod uses in
//! `horizon-mod.toml` (`game-read`, `chat`, `hud`, `storage`, `command`, `ui`;
//! a server mod `storage` and `players`). Server mods: [`server`].
//!
//! Widgets (capability `ui`): a mod shows a screen it owns with
//! [`ui::open_screen`] and a page in Options > Mods with
//! [`ui::set_settings`]; what the player does with them comes back as
//! [`Mod::ui_select`], [`Mod::ui_closed`] and [`Mod::ui_settings_opened`].
//!
//! Typed config (capability `storage`, and `ui` for the page): [`config::load`]
//! keeps entries in one storage file per scope and builds the settings page from them.
//!
//! Pixels (capability `render`, API level 17): [`canvas::create_image`] and
//! [`canvas::update_image`] fill images that [`canvas::set_corner`] shows in
//! a corner box; [`canvas::request_frame_budget`] and [`canvas::work_left`]
//! keep heavy `frame` work to a time budget. The loaded world (capability
//! `world-read`, API level 17): [`client_world::columns`] reads whole chunks,
//! [`client_world::block_table`] and [`client_world::texture`] the packs.
//! Level 23 adds [`client_world::set_see_through`] and
//! [`client_world::prepared_columns`] to prepare columns natively.
//! Level 24 adds [`client_world::harvest`] (the tool and tier a block needs)
//! and [`input::set_auto_button_shown`]: automatic touch buttons start hidden.
//! Level 25 adds [`input::set_touch_button_context`] for riding/held-item visibility.
//! Level 26 adds [`server::players::teleport`] for vanilla player teleports across dimensions.
//! [`server::players::permission_level`] reads an online player's vanilla op level.
//! [`server::world::spawn_point`] reads the overworld's world spawn and angle.
//! Level 27 adds [`input::set_aim_assist`] for controller/touch look and [`input::look_device`].
//! Level 77 adds [`input::focused`] to report whether gameplay currently receives input.
//! Level 28 adds server block-use hooks, scoped mod channels and component-preserving container moves.
//! Level 29 adds behaviour hooks and [`server::world::player_held_data`], with
//! scoped UTF-8 data in minecraft:custom_data (1024 bytes; JSON/base64 allowed).
//! Data writes and creation share storage moves' 64 requests/mod/tick and apply
//! after hooks. [`server::StackInfoWithData`] leaves the older record unchanged.
//! Level 32 adds [`server::world::heightmap`]: a loaded chunk's 256 OCEAN_FLOOR heights.
//! Level 33 adds [`atmosphere`] (experimental capability `atmosphere`): fog and sky profiles keyed
//! by time of day, a weighted mix the game cross-fades to ([`atmosphere::set_mix`], or
//! [`atmosphere_mix::show`] and [`atmosphere_mix::clear`]) and the camera's conditions; and
//! particle effects the game simulates ([`atmosphere::define_effect`], emitters started, moved and
//! stopped by id, builders in [`atmosphere_fx`]); and up to 256 sky sprites the game moves and
//! fades on the sky dome ([`atmosphere::set_sky_sprites`], builders in [`atmosphere_sky`]).
//! Level 34 adds post keys to atmosphere profiles: exposure, bloom intensity and threshold,
//! shadow strength and softness and saturation keyed by time of day, scaled within the player's
//! Bloom and Shadows settings ([`atmosphere::define_post_profile`],
//! [`atmosphere::set_post_keys`], builders in [`atmosphere_post`]).
//!
//! Level 35 adds [`client_world::entities_near`] (64 blocks, 256 entries, four calls per frame)
//! and [`client_world::entity_kinds`], [`game::food_stats`], [`game::food_value`] and
//! [`render::hud_bars`]. These generated wrappers return `Result`; exhaustion is optional.
//! Level 55 adds client scoreboard/Tab reads, full held/container item details and opt-in
//! pre-display chat decisions through [`Mod::incoming_chat`].
//!
//! Level 56 adds [`game::wall_clock_ms`] (host UTC time, not world time), [`container::title`]
//! and an optional container click veto through [`Mod::container_click_veto`].
//! Level 57 adds [`http`] (GET of hosts the manifest lists in `http-hosts`; answers arrive in
//! [`Mod::http_response`]). Level 58 adds [`game::set_tooltip_hook`] and [`Mod::tooltip_lines`].
//! Level 59 adds optional client lifecycle observations and completed reload versions
//! through [`Mod::reloaded`] and [`server::ServerMod::reloaded`].
//! Level 60 adds opt-in server login/dimension, chunk/entity lifecycle, living damage
//! and composable loot events through [`server::WorldEventConfig`].
//! Level 64 adds an opt-in crafting-result hook ([`server::ServerMod::craft_executing`],
//! flag [`server::EventConfig::craft_executing`]) and
//! [`server::loot_tables::set_table_order`] for the order of several mods' loot edits.

//! Level 67 extends [`http`] with bounded GET/POST/PUT and chunked responses through
//! [`Mod::http_chunk`]; the existing [`Mod::http_response`] remains the error and API-57 path.

//! Level 71 adds [`server::worldgen_events::new_chunks`], the first-generated
//! chunk columns since the prior server tick, nearest online player first.
//! Level 72 adds reusable [`browser_ext::RecipeLayout`] registration for later
//! recipe pages and [`Mod::browser_panel_opened`] when the UI panel appears.
//! Level 73 adds [`server::ServerMod::container_click_veto`] for server-side
//! container permissions.
//! Level 75 adds [`audio_mix::current`] (capability `game-read`), the local sound
//! options on clients; the optional import is in `audio-mod`, so older mods
//! built against `horizon-browser-mod` keep instantiating.

//! Level 76 adds [`client_fx`] (experimental capability `client-fx`): a client mod's own
//! particle kinds, named by a sprite set from its pack ([`client_fx::register_particle`],
//! [`client_fx::spawn_particle`], builders in [`client_fx_burst`]), and its mixer sounds
//! ([`client_fx::register_sound`], [`client_fx::play_sound`], a looping
//! [`client_fx::set_ambient`] layer). Level 84 adds host-owned particle renderers
//! ([`client_fx::register_particle_renderer`], builder [`client_fx_burst::renderer`]) and
//! per-mod sound category gains ([`client_fx::set_mixer`], [`client_fx_burst::mixer_gain`]).
//! Level 103 adds [`client_extras`] (experimental capability `client-extras`):
//! F3 debug entries and dimension loading backdrops.
//! Level 85 adds [`client_render_stages`] (experimental capability `client-render-stages`):
//! per-stage engine render callbacks ([`Mod::render_stage`]) and layers of world-space and
//! camera-space shapes drawn in the world and camera passes.
//! Level 92 adds [`server::server_registration_events`] (experimental capability
//! `server-registration-events`): registration-time entries for game tests, loot context
//! parameters, recipe properties, cauldron interactions, spawn placements, POI types,
//! structure conversions, creative-tab contents, pack finders, default data components
//! and block-entity-type blocks.
//! Level 86 adds world-owned registrations through [`server::worldgen::register`],
//! [`server::worldgen::unregister`] and [`server::worldgen::clear`].
//! Level 87 adds [`wearables::synced_slots`] for synced equipment and its attribute modifiers.
//! Level 78 adds [`server::entity_ai`] (server mods, experimental capability
//! `entity-ai`): custom entity classes based on loaded mob templates and
//! arbitrary ordered AI goals, answered per tick through
//! [`server::ServerMod::goal_tick`].
//! Level 79 adds [`server::registries_edit`] (server mods, experimental
//! capability `registries-edit`): register removable ids in the mod's own
//! namespace and edit tag membership over the loaded registry snapshot.
//! Level 80 adds [`wearables`] (experimental capability `wearables`, server mods):
//! host-owned extra equipment slot kinds per mod, moving real component-preserving
//! stacks out of and back into each online player's authoritative inventory.
//! Level 81 adds [`messaging_ext`] (capability `shared-messaging`): schema-version
//! negotiation at channel handshake, bounded raw payloads and server action
//! cancellation. Enable SDK feature `messaging-ext-mod` to export the optional
//! `messaging-ext-events` callbacks in new components; older components keep
//! their existing imports and exports.
//! Level 82 adds [`http::send`] (capability `http`): arbitrary HTTP methods, validated
//! request headers, bounded redirects on declared HTTPS hosts, and host-controlled TLS
//! options (extra roots, client certificate and minimum version) without disabling
//! certificate verification.
//! Level 83 adds [`screens`] (experimental capability `screens`, client mods): a shared,
//! bounded model of the open vanilla screen and calls to press its clickable widgets or
//! close it, without exposing engine pointers or arbitrary input.
//! Level 94 adds [`client_render_pipeline`] (experimental capability
//! `client-render-pipeline`): optional client callbacks for frame graph setup, viewport,
//! debug renderers, picture-in-picture previews, custom geometry submission, main render
//! targets, section geometry, client reload listeners, client commands and hand/arm item
//! rendering. Mods that omit the export keep their API floor.

//!
//! Level 36 adds [`server::world::top_block`]: the highest non-air block at or below a Y in a loaded
//! column, read from the blocks; [`server::surface_block`] is its whole-column shorthand.
//! The world's seed is `server::world::world_seed` (level 43).
//!
//! API level 20: [`command::run_mod_quiet`] invokes server-mod commands with replies discarded.
//! [`input::TouchButton`] accepts an optional item icon alongside its fallback label.
//! API level 21: [`canvas::set_box_key`] makes a touch on the HUD box hold a registered mod key.
//! [`chat::open`] prefills the player's chat box without sending anything; touch chat opens
//! the on-screen keyboard. A leading `/` prefills a command.

wit_bindgen::generate!({
    path: "wit",
    world: "horizon-browser-mod",
    pub_export_macro: true,
    export_macro_name: "__export_horizon_mod",
    default_bindings_module: "horizon_mod_sdk",
});

/// API 67 messaging import and callback types. The host supplies this
/// interface only to components that request `messaging`.
pub mod messaging_api {
    wit_bindgen::generate!({
        path: "wit", world: "messaging-host", pub_export_macro: true,
        export_macro_name: "__export_messaging_host",
        default_bindings_module: "horizon_mod_sdk::messaging_api",
    });
}
/// API 81 messaging extension imports and callback types (`messaging-ext`).
/// The host supplies this interface only to components that request it, and
/// the optional `messaging-ext-events` export only to components built with
/// SDK feature `messaging-ext-mod`.
pub mod messaging_ext_api {
    wit_bindgen::generate!({
        path: "wit", world: "messaging-ext-host", pub_export_macro: true,
        export_macro_name: "__export_messaging_ext_host",
        default_bindings_module: "horizon_mod_sdk::messaging_ext_api",
    });
}

/// Optional API 67 chunked HTTP response export, kept separate from the
/// original `http-events` interface for component compatibility.
pub mod http_chunk_api {
    wit_bindgen::generate!({
        path: "wit", world: "http-chunk-host", pub_export_macro: true,
        export_macro_name: "__export_http_chunk_host",
        default_bindings_module: "horizon_mod_sdk::http_chunk_api",
    });
}

/// API 68 server-state imports and callbacks (`server-state-host` bindings).
/// Capability `server-state` is required for the `server-state` import.
pub mod server_state_api {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-state-host",
        pub_export_macro: true,
        export_macro_name: "__export_server_state_host_world",
        default_bindings_module: "horizon_mod_sdk::server_state_api",
    });
    pub use exports::horizon::mods::server_state_events::Guest as __Guest;
}
pub use server_state_api::__Guest as __ServerStateEventsGuest;

/// API 68 server-state imports and callbacks.
/// Capability `server-state` is required for the `server-state` import.
pub mod server_state {
    pub use crate::server_state_api::exports::horizon::mods::server_state_events::Guest as __Guest;
    pub use crate::server_state_api::horizon::mods::server_state;
    pub use crate::server_state_api::horizon::mods::server_state::{Team, subscribe};
}

/// Encodes the full `server-state-mod` world for component metadata. Kept behind
/// a feature so legacy server components don't inherit this world's metadata.
#[cfg(feature = "server-state-mod")]
mod server_state_world_metadata {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-state-mod",
        pub_export_macro: false,
        default_bindings_module: "horizon_mod_sdk::server_state_world_metadata",
        with: {
            "horizon:mods/log@0.1.0": crate::log,
            "horizon:mods/storage@0.1.0": crate::storage,
            "horizon:mods/server-events@0.1.0":
                crate::server::exports::horizon::mods::server_events,
            "horizon:mods/net-events@0.1.0":
                crate::server::exports::horizon::mods::net_events,
            "horizon:mods/server-reload-events@0.1.0":
                crate::server::exports::horizon::mods::server_reload_events,
            "horizon:mods/loot-tables@0.1.0": crate::server::horizon::mods::loot_tables,
            "horizon:mods/entity-attributes@0.1.0": crate::server::horizon::mods::entity_attributes,
            "horizon:mods/fake-player@0.1.0": crate::server::horizon::mods::fake_player,
            "horizon:mods/block-entities@0.1.0": crate::server::horizon::mods::block_entities,
            "horizon:mods/advancements@0.1.0": crate::server::horizon::mods::advancements,
            "horizon:mods/registries-read@0.1.0": crate::server::horizon::mods::registries_read,
            "horizon:mods/bossbars@0.1.0": crate::server::horizon::mods::bossbars,
            "horizon:mods/scoreboard@0.1.0": crate::server::horizon::mods::scoreboard,
            "horizon:mods/teams@0.1.0": crate::server::horizon::mods::teams,
            "horizon:mods/players@0.1.0": crate::server::horizon::mods::players,
            "horizon:mods/server-events@0.1.0/login-decision": crate::server::LoginDecision,
            "horizon:mods/server-events@0.1.0/chunk-coord": crate::server::ChunkCoord,
            "horizon:mods/server-events@0.1.0/loot-edit": crate::server::LootEdit,
            "horizon:mods/server-events@0.1.0/loot-decision": crate::server::LootDecision,
            "horizon:mods/server-events@0.1.0/death-point": crate::server::DeathPoint,
            "horizon:mods/server-events@0.1.0/death-stack": crate::server::DeathStack,
            "horizon:mods/server-events@0.1.0/block-pos": crate::server::BlockPos,
            "horizon:mods/server-events@0.1.0/argument-kind": crate::server::ArgumentKind,
            "horizon:mods/server-events@0.1.0/argument": crate::server::Argument,
            "horizon:mods/server-events@0.1.0/server-command": crate::server::ServerCommand,
            "horizon:mods/server-events@0.1.0/argument-value": crate::server::ArgumentValue,
            "horizon:mods/server-events@0.1.0/registration": crate::server::Registration,
            "horizon:mods/server-events@0.1.0/decision": crate::server::Decision,
            "horizon:mods/server-events@0.1.0/hand": crate::server::exports::horizon::mods::server_events::Hand,
            "horizon:mods/server-events@0.1.0/chat-decision": crate::server::ChatDecision,
            "horizon:mods/server-events@0.1.0/damage-decision": crate::server::DamageDecision,
            "horizon:mods/server-events@0.1.0/command-decision": crate::server::CommandDecision,
            "horizon:mods/server-events@0.1.0/command-source": crate::server::CommandSource,
            "horizon:mods/server-events@0.1.0/command-dispatch": crate::server::CommandDispatch,
            "horizon:mods/server-events@0.1.0/dispatch-decision": crate::server::DispatchDecision,
            "horizon:mods/world@0.1.0": crate::server::horizon::mods::world,
            "horizon:mods/menus@0.1.0": crate::server::horizon::mods::menus,
            "horizon:mods/entities@0.1.0": crate::server::horizon::mods::entities,
            "horizon:mods/energy@0.1.0": crate::server::horizon::mods::energy,
            "horizon:mods/fluids@0.1.0": crate::server::horizon::mods::fluids,
            "horizon:mods/lookup@0.1.0": crate::server::horizon::mods::lookup,
            "horizon:mods/attachment-types@0.1.0": crate::server::horizon::mods::attachment_types,
            "horizon:mods/attachments@0.1.0": crate::server::horizon::mods::attachments,
            "horizon:mods/shared-attachments@0.1.0": crate::server::horizon::mods::shared_attachments,
            "horizon:mods/net@0.1.0": crate::server::horizon::mods::net,
            "horizon:mods/worldgen@0.1.0": crate::server::horizon::mods::worldgen,
            "horizon:mods/server-hooks@0.1.0": crate::server::horizon::mods::server_hooks,
            "horizon:mods/block-watch-ext@0.1.0": crate::server::horizon::mods::block_watch_ext,
            "horizon:mods/channel@0.1.0": crate::server::horizon::mods::channel,
            "horizon:mods/text@0.1.0": crate::server::horizon::mods::text,
        },
    });
}

/// API 80 wearables imports (`wearables-host` bindings). Capability `wearables`
/// is required for the `wearables` import. API 87 adds `synced_slots` (host
/// extra-slot client sync and attribute modifiers) to the same interface.
pub mod wearables_api {
    wit_bindgen::generate!({
        path: "wit",
        world: "wearables-host",
        default_bindings_module: "horizon_mod_sdk::wearables_api",
    });
}
pub use wearables_api::horizon::mods::wearables;

/// API 122 imports. Requires the experimental server capability
/// `server-entity-control`; use [`server_entity_control`].
pub mod server_entity_control_api {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-entity-control-host",
        default_bindings_module: "horizon_mod_sdk::server_entity_control_api",
    });
}
pub use server_entity_control_api::horizon::mods::server_entity_control;
/// API 125 imports. Requires the experimental server capability
/// `server-bags`; use [`server_bags`].
pub mod server_bags_api {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-bags-host",
        default_bindings_module: "horizon_mod_sdk::server_bags_api",
    });
}
pub use server_bags_api::horizon::mods::server_bags;

/// Encodes the full `wearables-mod` world for component metadata. Kept behind
/// a feature so older server components don't inherit this world's metadata.
#[cfg(feature = "wearables-mod")]
mod wearables_world_metadata {
    wit_bindgen::generate!({
        path: "wit",
        world: "wearables-mod",
        pub_export_macro: false,
        default_bindings_module: "horizon_mod_sdk::wearables_world_metadata",
        with: {
            "horizon:mods/log@0.1.0": crate::log,
            "horizon:mods/storage@0.1.0": crate::storage,
            "horizon:mods/server-events@0.1.0":
                crate::server::exports::horizon::mods::server_events,
            "horizon:mods/net-events@0.1.0":
                crate::server::exports::horizon::mods::net_events,
            "horizon:mods/server-reload-events@0.1.0":
                crate::server::exports::horizon::mods::server_reload_events,
            "horizon:mods/server-lifecycle-events@0.1.0":
                crate::server::exports::horizon::mods::server_lifecycle_events,
            "horizon:mods/container-server-clicks@0.1.0":
                crate::server::exports::horizon::mods::container_server_clicks,
            "horizon:mods/loot-tables@0.1.0": crate::server::horizon::mods::loot_tables,
            "horizon:mods/entity-attributes@0.1.0": crate::server::horizon::mods::entity_attributes,
            "horizon:mods/fake-player@0.1.0": crate::server::horizon::mods::fake_player,
            "horizon:mods/block-entities@0.1.0": crate::server::horizon::mods::block_entities,
            "horizon:mods/advancements@0.1.0": crate::server::horizon::mods::advancements,
            "horizon:mods/registries-read@0.1.0": crate::server::horizon::mods::registries_read,
            "horizon:mods/bossbars@0.1.0": crate::server::horizon::mods::bossbars,
            "horizon:mods/scoreboard@0.1.0": crate::server::horizon::mods::scoreboard,
            "horizon:mods/teams@0.1.0": crate::server::horizon::mods::teams,
            "horizon:mods/players@0.1.0": crate::server::horizon::mods::players,
            "horizon:mods/server-events@0.1.0/login-decision": crate::server::LoginDecision,
            "horizon:mods/server-events@0.1.0/chunk-coord": crate::server::ChunkCoord,
            "horizon:mods/server-events@0.1.0/loot-edit": crate::server::LootEdit,
            "horizon:mods/server-events@0.1.0/loot-decision": crate::server::LootDecision,
            "horizon:mods/server-events@0.1.0/death-point": crate::server::DeathPoint,
            "horizon:mods/server-events@0.1.0/death-stack": crate::server::DeathStack,
            "horizon:mods/server-events@0.1.0/block-pos": crate::server::BlockPos,
            "horizon:mods/server-events@0.1.0/argument-kind": crate::server::ArgumentKind,
            "horizon:mods/server-events@0.1.0/argument": crate::server::Argument,
            "horizon:mods/server-events@0.1.0/server-command": crate::server::ServerCommand,
            "horizon:mods/server-events@0.1.0/argument-value": crate::server::ArgumentValue,
            "horizon:mods/server-events@0.1.0/registration": crate::server::Registration,
            "horizon:mods/server-events@0.1.0/decision": crate::server::Decision,
            "horizon:mods/server-events@0.1.0/hand": crate::server::exports::horizon::mods::server_events::Hand,
            "horizon:mods/server-events@0.1.0/chat-decision": crate::server::ChatDecision,
            "horizon:mods/server-events@0.1.0/damage-decision": crate::server::DamageDecision,
            "horizon:mods/server-events@0.1.0/command-decision": crate::server::CommandDecision,
            "horizon:mods/server-events@0.1.0/command-source": crate::server::CommandSource,
            "horizon:mods/server-events@0.1.0/command-dispatch": crate::server::CommandDispatch,
            "horizon:mods/server-events@0.1.0/dispatch-decision": crate::server::DispatchDecision,
            "horizon:mods/world@0.1.0": crate::server::horizon::mods::world,
            "horizon:mods/menus@0.1.0": crate::server::horizon::mods::menus,
            "horizon:mods/entities@0.1.0": crate::server::horizon::mods::entities,
            "horizon:mods/energy@0.1.0": crate::server::horizon::mods::energy,
            "horizon:mods/fluids@0.1.0": crate::server::horizon::mods::fluids,
            "horizon:mods/lookup@0.1.0": crate::server::horizon::mods::lookup,
            "horizon:mods/attachment-types@0.1.0": crate::server::horizon::mods::attachment_types,
            "horizon:mods/attachments@0.1.0": crate::server::horizon::mods::attachments,
            "horizon:mods/shared-attachments@0.1.0": crate::server::horizon::mods::shared_attachments,
            "horizon:mods/net@0.1.0": crate::server::horizon::mods::net,
            "horizon:mods/worldgen@0.1.0": crate::server::horizon::mods::worldgen,
            "horizon:mods/server-hooks@0.1.0": crate::server::horizon::mods::server_hooks,
            "horizon:mods/server-lifecycle@0.1.0": crate::server::horizon::mods::server_lifecycle,
            "horizon:mods/block-watch-ext@0.1.0": crate::server::horizon::mods::block_watch_ext,
            "horizon:mods/channel@0.1.0": crate::server::horizon::mods::channel,
            "horizon:mods/text@0.1.0": crate::server::horizon::mods::text,
            "horizon:mods/wearables@0.1.0": crate::wearables_api::horizon::mods::wearables,
        },
    });
}

/// API 96. Use `export_server_mod!(MyMod, world_misc)` and subscribe in init.
pub mod server_world_misc {
    wit_bindgen::generate!({
        path: "wit", world: "server-world-misc-host", pub_export_macro: true,
        export_macro_name: "__export_world_misc",
        default_bindings_module: "horizon_mod_sdk::server_world_misc",
    });
    pub use exports::horizon::mods::server_world_misc_hooks::{Decision, Guest, MiscEvent};
    pub use horizon::mods::server_world_misc::subscribe;
}

/// API 89 server world events. Call `subscribe(true)` in server init.
pub mod server_world_events {
    wit_bindgen::generate!({
        path: "wit", world: "server-world-events-host", pub_export_macro: true,
        export_macro_name: "__export_world_events",
        default_bindings_module: "horizon_mod_sdk::server_world_events",
    });
    pub use exports::horizon::mods::server_world_hooks::{Decision, Guest, WorldEvent};
    pub use horizon::mods::server_world_events::subscribe;
}

/// API 93 declarative render registrations. Available to client mods that
/// opt into `client-render-registry` in both `capabilities` and `experimental`.
/// Give a GUI pipeline and an item decoration the same local name to bind them.
/// For each shared program the last matching mod in load order wins, then its highest id.
/// Registered programs take precedence over conflicting shader pack draws.
/// Item covers both first-person hands and world item quads.
pub mod client_render_registry {
    wit_bindgen::generate!({
        path: "wit", world: "client-render-registry-host",
        pub_export_macro: false,
        default_bindings_module: "horizon_mod_sdk::client_render_registry",
    });
    pub use horizon::mods::client_render_registry::*;
}

/// API 101 extra server events. Call `subscribe(true)` in server init.
pub mod server_extra_events {
    wit_bindgen::generate!({
        path: "wit", world: "server-extra-events-host", pub_export_macro: true,
        export_macro_name: "__export_extra_events",
        default_bindings_module: "horizon_mod_sdk::server_extra_events",
    });
    pub use exports::horizon::mods::server_extra_event_hooks::{ExtraDecision, ExtraEvent, Guest};
    pub use horizon::mods::server_extra_events::subscribe;
}

/// API 111 (experimental capability `client-register-extra`): declarative
/// entity renderers and layers, map decoration renderers and item tooltip
/// components.
pub mod client_register_extra {
    wit_bindgen::generate!({ path: "wit", world: "client-register-extra-host" });
    pub use horizon::mods::client_register_extra::*;
    pub use horizon::mods::client_register_extra_faces::*;
    pub use horizon::mods::client_register_extra_motion::*;
    /// API 123: boxes on the players wearing an item in an extra slot.
    pub use horizon::mods::client_worn_layers::{WornBox, set_worn_layer};
}

/// API 123 (capability `players`): a player's keys, ground state and velocity.
pub mod server_player_movement {
    wit_bindgen::generate!({ path: "wit", world: "server-player-movement-host" });
    pub use horizon::mods::server_player_movement::*;
}

/// API 111 (experimental capability `server-pick-item`): the cancellable and
/// replaceable pick-item event. Implement [`Guest`], call
/// `server_pick_item::export!(MyHooks)` and `subscribe(true)` in server init.
pub mod server_pick_item {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-pick-item-host",
        pub_export_macro: true,
        export_macro_name: "export_server_pick_item",
        default_bindings_module: "horizon_mod_sdk::server_pick_item",
    });
    pub use export_server_pick_item as export;
    pub use exports::horizon::mods::server_pick_item_hooks::{
        Guest, PickDecision, PickEvent, PickTarget,
    };
    pub use horizon::mods::server_pick_item::subscribe;
    pub use horizon::mods::server_pick_item_stack::set_components;
}

/// API 104 extra server player events. Call `subscribe(true)` in server init.
pub mod server_player_extra {
    wit_bindgen::generate!({
        path: "wit", world: "server-player-extra-host", pub_export_macro: true,
        export_macro_name: "__export_player_extra",
        default_bindings_module: "horizon_mod_sdk::server_player_extra",
    });
    pub use exports::horizon::mods::server_player_extra_hooks::{
        Guest, PlayerDecision, PlayerEvent,
    };
    pub use horizon::mods::server_player_extra::subscribe;
}

/// API 105 living entity events. Call `subscribe(true)` in server init.
pub mod server_living_extra {
    wit_bindgen::generate!({
        path: "wit", world: "server-living-extra-host", pub_export_macro: true,
        export_macro_name: "__export_living_extra",
        default_bindings_module: "horizon_mod_sdk::server_living_extra",
    });
    pub use exports::horizon::mods::server_living_extra_hooks::{
        Actor, Guest, LivingExtraDecision, LivingExtraEvent, Stack,
    };
    pub use horizon::mods::server_living_extra::subscribe;
}

/// API 106 server world and block events. Call `subscribe(true)` in server init.
pub mod server_world_extra {
    wit_bindgen::generate!({
        path: "wit", world: "server-world-extra-host", pub_export_macro: true,
        export_macro_name: "__export_world_extra",
        default_bindings_module: "horizon_mod_sdk::server_world_extra",
    });
    pub use exports::horizon::mods::server_world_extra_hooks::{
        ExtraDecision, ExtraEvent, Guest, SpawnEntry,
    };
    pub use horizon::mods::server_world_extra::subscribe;
}

/// API 109 server data and network events. Call `subscribe(true)` in server init.
pub mod server_data_sync {
    wit_bindgen::generate!({
        path: "wit", world: "server-data-sync-host", pub_export_macro: true,
        export_macro_name: "__export_data_sync",
        default_bindings_module: "horizon_mod_sdk::server_data_sync",
    });
    pub use exports::horizon::mods::server_data_sync_hooks::{
        DataMapType, DataSyncDecision, DataSyncEvent, Guest,
    };
    /// API 120: read data map values, `data_maps::get` and `data_maps::entries`.
    pub use horizon::mods::server_data_maps as data_maps;
    pub use horizon::mods::server_data_sync::subscribe;
}

/// API 124: turn a placed container into a bigger one with its items kept.
pub mod server_container_upgrade {
    wit_bindgen::generate!({ path: "wit", world: "server-container-upgrade-host" });
    pub use horizon::mods::server_container_upgrade::{ContainerPos, upgrade_container};
}

/// API 68 server block-tick imports and callbacks, isolated from legacy server worlds.
pub mod server_block_ticks_api {
    wit_bindgen::generate!({
        path: "wit", world: "server-block-ticks-host", pub_export_macro: true,
        export_macro_name: "__export_server_block_ticks_host",
        default_bindings_module: "horizon_mod_sdk::server_block_ticks_api",
    });
}
pub use http_chunk_api::exports::horizon::mods::http_chunk_events::Guest as __HttpChunkEventsGuest;
pub use messaging_api::exports::horizon::mods::messaging_events::Guest as __MessagingEventsGuest;
pub use messaging_api::horizon::mods::messaging;
pub use messaging_ext_api::exports::horizon::mods::messaging_ext_events::Guest as __MessagingExtEventsGuest;
pub use messaging_ext_api::horizon::mods::messaging_ext;
pub use server_block_ticks_api::exports::horizon::mods::server_block_ticks_events::Guest as __ServerBlockTicksEventsGuest;
/// API 68 server block ticks: watch blocks, subscribe to callbacks and ask
/// the vanilla scheduler to run a pending tick earlier. Callback delivery
/// goes through [`server::ServerMod`]'s `block_tick_*` methods.
pub mod server_block_ticks {
    pub use super::server_block_ticks_api::horizon::mods::server_block_ticks::*;
}

pub use client_chat::{__ClientChatEventsGuest, ClientChatDecision, ClientChatMessage};
pub use client_hud::__ClientHudEventsGuest;
pub use client_render_stages::__ClientRenderStagesEventsGuest;

pub use exports::horizon::mods::browser_events::Guest as __BrowserEventsGuest;

pub use exports::horizon::mods::channel_events::Guest as __ChannelEventsGuest;
pub use exports::horizon::mods::chat_events::{
    Decision as IncomingChatDecision, Guest as __ChatEventsGuest, Incoming as IncomingChat,
};
pub use exports::horizon::mods::client_events::Guest as __ClientEventsGuest;
pub use exports::horizon::mods::container_clicks::Guest as __ContainerClicksGuest;
pub use exports::horizon::mods::container_events::{
    Guest as __ContainerEventsGuest, PointerKind as ContainerPointerKind,
};
pub use exports::horizon::mods::events::{Guest as __Guest, Registration};
pub use exports::horizon::mods::http_events::{
    Guest as __HttpEventsGuest, HttpError as HttpEventError, HttpOutcome as HttpEventOutcome,
    HttpResponse as HttpEventResponse,
};
pub use exports::horizon::mods::reload_events::Guest as __ReloadEventsGuest;
pub use exports::horizon::mods::tooltip_events::{
    Guest as __TooltipEventsGuest, TooltipItem as __TooltipItem,
};
pub use exports::horizon::mods::ui_events::{Guest as __UiEventsGuest, PointerKind};
pub use horizon::mods::{
    atmosphere, browser, browser_ext, canvas, channel, chat, client_extras, client_fx,
    client_world, command, container, game, http, hud, input, log, recipes, render, screens,
    storage, ui,
};

mod audio_bindings {
    wit_bindgen::generate!({
        path: "wit",
        world: "audio-host",
    });
}
pub use audio_bindings::horizon::mods::audio_mix;

// The tooltip export repeats `game.item-info` (it must not `use` the `game`
// import; see horizon.wit), so this converts it for `Mod`.
#[doc(hidden)]
pub fn __tooltip_item(item: __TooltipItem) -> game::ItemInfo {
    game::ItemInfo {
        item: item.item,
        count: item.count,
        display_name: item.display_name,
        lore: item.lore,
        components: item.components,
    }
}

/// Builders for [`client_fx`]'s records (experimental capability `client-fx`, API level 76;
/// renderer and mixer builders API level 84).
pub mod client_fx_burst {
    use super::client_fx;

    /// A particle kind on a sprite set of the mod's own content.
    pub fn kind(sprite_set: &str) -> client_fx::ParticleKind {
        client_fx::ParticleKind {
            sprite_set: sprite_set.into(),
        }
    }
    /// One particle at `at` (vanilla's `addParticle`) along `delta`.
    pub fn one(at: (f64, f64, f64), delta: (f64, f64, f64)) -> client_fx::ParticleBurst {
        client_fx::ParticleBurst {
            at,
            delta,
            count: 0,
            speed: 0.0,
        }
    }
    /// `count` particles in a `delta`-shaped cloud, up to 256.
    pub fn cloud(
        at: (f64, f64, f64),
        delta: (f64, f64, f64),
        count: u32,
        speed: f32,
    ) -> client_fx::ParticleBurst {
        client_fx::ParticleBurst {
            at,
            delta,
            count,
            speed,
        }
    }
    /// A sound of the mod's `sounds.json`.
    pub fn sound(event: &str, volume: f32, pitch: f32) -> client_fx::Sound {
        client_fx::Sound {
            event: event.into(),
            volume,
            pitch,
        }
    }
    /// API 84: a renderer over a sprite set of the mod's own content, with
    /// engine defaults for motion, curves and light; change its fields as needed.
    pub fn renderer(sprite_set: &str) -> client_fx::ParticleRenderer {
        client_fx::ParticleRenderer {
            sprite_set: sprite_set.into(),
            animation: client_fx::ParticleAnimation::Age,
            frame_ticks: None,
            lifetime: None,
            gravity: None,
            friction: None,
            velocity: None,
            velocity_jitter: None,
            size: None,
            alpha: None,
            full_bright: false,
        }
    }
    /// API 84: one sound category's gain multiplier (0..=2) for `set-mixer`.
    pub fn mixer_gain(source: client_fx::SoundSource, gain: f32) -> client_fx::MixerGain {
        client_fx::MixerGain { source, gain }
    }
}

pub mod config;

/// Shorthands for [`atmosphere::set_mix`] (capability `atmosphere`, API level 33).
pub mod atmosphere_mix {
    use super::atmosphere;
    /// Shows one profile alone, cross-fading over `seconds`.
    pub fn show(profile: u32, seconds: f32) -> Result<(), String> {
        atmosphere::set_mix(&[(profile, 1.0)], seconds)
    }
    /// Back to vanilla fog and sky over `seconds`.
    pub fn clear(seconds: f32) -> Result<(), String> {
        atmosphere::set_mix(&[], seconds)
    }
    /// `0xRRGGBB` from 0..255 channels.
    pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) << 16 | (g as u32) << 8 | b as u32
    }
}

/// Builders for [`atmosphere::define_effect`]'s records (capability `atmosphere`, API level 33):
/// start from [`atmosphere_fx::emitter`] and [`atmosphere_fx::particle`] and change fields.
pub mod atmosphere_fx {
    use super::atmosphere::{
        Curve, CurveKey, Ease, Effect, Emitter, EmitterShape, FrameMode, Medium, Particle, Span,
        Span3,
    };
    /// A range drawn per particle.
    pub const fn span(lo: f32, hi: f32) -> Span {
        Span { lo, hi }
    }
    /// One value.
    pub const fn constant(v: f32) -> Span {
        Span { lo: v, hi: v }
    }
    /// The same range on every axis.
    pub const fn span3(lo: f32, hi: f32) -> Span3 {
        Span3 {
            x: span(lo, hi),
            y: span(lo, hi),
            z: span(lo, hi),
        }
    }
    /// A curve that stays at a drawn base.
    pub fn flat(base: Span) -> Curve {
        Curve {
            base,
            keys: Vec::new(),
            ease: Ease::Linear,
            wave: None,
        }
    }
    /// A drawn base that eases in over the first `fade_in` of the life and out over the last
    /// `fade_out` (fractions 0..1).
    pub fn fade(base: Span, fade_in: f32, fade_out: f32) -> Curve {
        let key = |t: f32, value: f32| CurveKey { t, value };
        Curve {
            base,
            keys: vec![
                key(0.0, 0.0),
                key(fade_in, 1.0),
                key(1.0 - fade_out, 1.0),
                key(1.0, 0.0),
            ],
            ease: Ease::Smooth,
            wave: None,
        }
    }
    /// A looping point emitter of `rate` particles per second, up to 512 live.
    pub fn emitter(rate: f32) -> Emitter {
        Emitter {
            looping: true,
            duration: 1.0,
            rate,
            density_scaled: true,
            max: 512,
            burst: 0,
            shape: EmitterShape::Point,
            offset: span3(0.0, 0.0),
            half_size: (0.0, 0.0, 0.0),
            radius: constant(0.0),
            surface: false,
            direction: None,
        }
    }
    /// A white, cut-out, world-lit particle of `sprite` living one second at 0.1 blocks,
    /// motionless.
    pub fn particle(sprite: &str) -> Particle {
        Particle {
            sprite: sprite.into(),
            frame: FrameMode::First,
            frame_rate: 0.0,
            lifetime: constant(1.0),
            speed: constant(0.0),
            velocity: span3(0.0, 0.0),
            drag: 0.0,
            gravity: 0.0,
            acceleration: None,
            size: flat(constant(0.1)),
            alpha: flat(constant(1.0)),
            color: 0xFFFFFF,
            color_keys: Vec::new(),
            shade: 0.0,
            spin: constant(0.0),
            spin_rate: constant(0.0),
            fade_near: None,
            fade_far: None,
            emissive: false,
            translucent: false,
            only_in: Medium::Anywhere,
            die_nearer_than: 0.0,
        }
    }
    /// Both halves.
    pub fn effect(emitter: Emitter, particle: Particle) -> Effect {
        Effect { emitter, particle }
    }
}

/// Builders for [`atmosphere::set_sky_sprites`]' records (capability `atmosphere`, API level 33):
/// start from [`atmosphere_sky::sprite`] and change fields.
pub mod atmosphere_sky {
    use super::atmosphere::{SkyBlend, SkySpace, SkySprite};
    /// Horizon's soft round glow (a halo, a star, a meteor's head).
    pub const GLOW: &str = "horizon:sky/glow";
    /// Horizon's sharp-edged round disc (a moon, a planet).
    pub const DISC: &str = "horizon:sky/disc";
    /// Horizon's streak, bright at its right end and fading to the left (a meteor's trail).
    pub const STREAK: &str = "horizon:sky/streak";
    /// Horizon's curtain, bright along its bottom edge and fading upwards (an aurora's veil).
    pub const VEIL: &str = "horizon:sky/veil";

    /// A white, whole-texture, translucent sprite `size` degrees square at a compass `yaw` and
    /// `elevation` (degrees), fixed to the compass, motionless and shown until removed.
    pub fn sprite(key: u32, texture: &str, yaw: f32, elevation: f32, size: f32) -> SkySprite {
        SkySprite {
            key,
            texture: texture.into(),
            uv: (0.0, 0.0, 1.0, 1.0),
            yaw,
            elevation,
            width: size,
            height: size,
            roll: 0.0,
            tint: 0xFFFFFF,
            alpha: 1.0,
            blend: SkyBlend::Translucent,
            space: SkySpace::Compass,
            drift_yaw: 0.0,
            drift_elevation: 0.0,
            spin: 0.0,
            lifetime: 0.0,
            fade_in: 0.0,
            fade_out: 0.0,
        }
    }
    /// The same sprite adding light instead of covering the sky.
    pub fn emissive(mut s: SkySprite) -> SkySprite {
        s.blend = SkyBlend::Emissive;
        s
    }
}

/// Builders for [`atmosphere::define_post_profile`]'s and [`atmosphere::set_post_keys`]' keys
/// (capability `atmosphere`, API level 34): start from [`atmosphere_post::key`] and change fields.
pub mod atmosphere_post {
    use super::atmosphere::PostKey;
    /// A key at `day_time` that changes nothing: exposure, bloom and saturation 1, no bloom
    /// threshold, shadow strength 0.5 (the game's own) and no softening.
    pub fn key(day_time: u32) -> PostKey {
        PostKey {
            day_time,
            exposure: 1.0,
            bloom_intensity: 1.0,
            bloom_threshold: 0.0,
            shadow_strength: 0.5,
            shadow_softness: 0.0,
            saturation: 1.0,
        }
    }
    /// Stores a profile of one constant key (the same at every time of day).
    pub fn constant(k: PostKey) -> Result<u32, String> {
        super::atmosphere::define_post_profile(&[k])
    }
}

/// `client_world::BlockStates::state_flags`' bits (capability `world-read`).
pub mod state_flags {
    pub const AIR: u16 = 1;
    /// Drawn as nothing: a barrier, a light block, a structure void.
    pub const INVISIBLE: u16 = 2;
    pub const WATER: u16 = 4;
    pub const LAVA: u16 = 8;
    pub const WATERLOGGED: u16 = 16;
    /// See-through like glass, ice or leaves.
    pub const SEE_THROUGH: u16 = 32;
    /// No collision, like a plant or a torch.
    pub const NO_COLLISION: u16 = 64;
    /// A full face on top (a minimap draws the block, not what's under it).
    pub const FULL_TOP: u16 = 128;
    /// The light a state gives (0 to 15), from these bits.
    pub fn emission(flags: u16) -> u8 {
        (flags >> 8) as u8 & 15
    }
}
/// `client_world::ChunkColumns::tops` for a column with no block.
pub const NO_TOP: i16 = i16::MIN;
/// `client_world::Face::sprite` for a side that draws nothing.
pub const NO_SPRITE: u32 = u32::MAX;

/// The game's calls into a mod. Only the hooks [`Registration`] asks for
/// are called; the others may stay as their defaults.
pub trait Mod: Sized + 'static {
    /// Once, after loading: the mod's state and the hooks it wants. An error
    /// keeps the mod off and is shown to the player.
    fn init() -> Result<(Self, Registration), String>;
    /// Every game tick, when [`Registration::tick`] is set.
    fn tick(&mut self, _tick: u64) {}
    /// API 59: after a completed resource-pack reload; capability game-read.
    fn reloaded(&mut self, _version: u64) {}
    /// API 59: client tick boundaries and orderly exit (capability game-read).
    fn start_tick(&mut self, _tick: u64) {}
    fn end_tick(&mut self, _tick: u64) {}
    fn shutdown(&mut self) {}
    /// API 59: connection/world observations; IDs use game.world-id's namespace.
    fn connect(&mut self, _world_id: &str) {}
    fn disconnect(&mut self, _world_id: &str) {}
    fn world_unload(&mut self, _world_id: &str) {}
    /// API 28: a message from this mod id on the server.
    fn channel_message(&mut self, _name: &str, _data: &[u8]) {}
    /// Every rendered frame, when [`Registration::frame`] is set.
    fn frame(&mut self, _seconds: f32) {}
    /// `/name args` for a command the mod registered. `Ok(Some(text))` is
    /// shown as feedback, `Err(text)` in red.
    fn command(&mut self, _name: &str, _args: &str) -> Result<Option<String>, String> {
        Err("This command does nothing".into())
    }
    /// A chat line the player received, when [`Registration::chat`] is set.
    fn chat(&mut self, _text: &str) {}
    /// API 55: decide an incoming server message before vanilla displays it.
    /// Called only after `chat::set_incoming_filter(true)`, in mod load order.
    fn incoming_chat(&mut self, _message: IncomingChat) -> IncomingChatDecision {
        IncomingChatDecision::Allow
    }
    /// API 66, capability `client-chat`: a chat line the player is about to
    /// see, after the API-55 filters, in mod load order. [`Mod::init`] must
    /// not fail for the hook to run; the game finds the callback by name, so
    /// leaving this default (or not using the capability at all) costs
    /// nothing. A trap or work overrun lets the line show and stops the mod.
    fn incoming_client_chat(&mut self, _message: &ClientChatMessage) -> ClientChatDecision {
        ClientChatDecision::Allow
    }
    /// API 66, capability `client-hud`: one subscribed, dirty HUD stage's
    /// frame callback, before the game draws that stage's layers. Refresh
    /// them with [`client_hud::set_layer`] (it makes the stage dirty again
    /// for the next frame). The game finds the callback by name, so leaving
    /// this default (or not using the capability at all) costs nothing. A
    /// trap or work overrun lets the frame draw without this mod and stops
    /// it, layers and all.
    fn hud_frame(&mut self, _stage: client_hud::Stage) {}
    /// API 85, capability `client-render-stages`: one subscribed, dirty engine
    /// render stage's callback (`sky`, `terrain`, `entities`, `world`, `hand`
    /// or `camera`), called before the game draws that stage's layers. A trap
    /// or work overrun discards this mod's outputs and stops it.
    fn render_stage(&mut self, _stage: client_render_stages::Stage) {}
    /// API 67, capability `shared-messaging`: a subscribed, schema-valid
    /// message from this mod's negotiated channel.
    fn messaging_message(&mut self, _packet: u64, _name: &str, _data: &[u8]) {}
    /// API 67: return true to cancel the named local action.
    fn messaging_outgoing(&mut self, _name: &str) -> bool {
        false
    }
    /// API 81: a raw payload subscribed with `messaging_ext.subscribe_raw`.
    fn messaging_raw(&mut self, _packet: u64, _name: &str, _data: &[u8]) {}
    /// API 81: observe a server action; return true when `messaging.cancel`
    /// already cancelled it for this callback.
    fn messaging_action(&mut self, _packet: u64, _player: &str, _name: &str) -> bool {
        false
    }
    /// API 67, capability `http`: a response slice, at most 64 KiB. At most
    /// 1 MiB is delivered per frame; `done` marks the final slice.
    fn http_chunk(&mut self, _id: u32, _from: u32, _data: &[u8], _done: bool) {}
    /// API 57: the answer to `http::get` (capability `http`).
    fn http_response(&mut self, _id: u32, _outcome: HttpEventOutcome) {}
    /// API 58: extra tooltip lines under a hovered item. Called only after
    /// `game::set_tooltip_hook(true)`.
    fn tooltip_lines(&mut self, _item: &game::ItemInfo) -> Vec<String> {
        Vec::new()
    }
    /// A row of one of the mod's `list` widgets was picked (capability
    /// `ui`): the widget's `id` and the row.
    fn ui_select(&mut self, _id: u32, _row: u32) {}
    /// Pointer action on the canvas screen, in GUI pixels (API level 18).
    fn ui_pointer(&mut self, _kind: PointerKind, _x: f32, _y: f32, _button: u32) {}
    /// Wheel on the canvas screen; positive steps away from the player.
    fn ui_scroll(&mut self, _x: f32, _y: f32, _steps: f32) {}
    /// A key.keyboard.* key on the canvas screen, excluding Escape.
    fn ui_screen_key(&mut self, _key: &str, _down: bool) {}
    /// Before vanilla container input (API 22, capability `container`).
    fn container_pointer(
        &mut self,
        _kind: ContainerPointerKind,
        _x: f32,
        _y: f32,
        _button: u32,
        _slot: Option<u32>,
        _shift: bool,
    ) {
    }
    /// True consumes the container wheel/two-finger scroll.
    fn container_scroll(&mut self, _x: f32, _y: f32, _steps: f32, _slot: Option<u32>) -> bool {
        false
    }
    fn container_button(&mut self, _id: u32) {}
    /// API 56: true cancels a slot press before vanilla handles it (press only).
    /// Called only for slot presses of left or right button; all mods are asked.
    fn container_click_veto(&mut self, _slot: u32, _button: u32, _shift: bool) -> bool {
        false
    }
    fn container_opened(&mut self) {}
    fn container_closed(&mut self) {}
    /// The player left the mod's screen (Esc or Done; capability `ui`).
    fn ui_closed(&mut self) {}
    /// The player opened the mod's settings page (capability `ui`): call
    /// [`ui::set_settings`] for fresh widgets.
    fn ui_settings_opened(&mut self) {}
    /// API 72: the capability `ui` recipe panel became visible.
    fn browser_panel_opened(&mut self) {}
}

impl Registration {
    /// No commands and no hooks.
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
            tick: false,
            frame: false,
            chat: false,
        }
    }
    /// Adds `/name`.
    pub fn command(mut self, name: &str) -> Self {
        self.commands.push(name.into());
        self
    }
    pub fn on_tick(mut self) -> Self {
        self.tick = true;
        self
    }
    pub fn on_frame(mut self) -> Self {
        self.frame = true;
        self
    }
    pub fn on_chat(mut self) -> Self {
        self.chat = true;
        self
    }
}
impl Default for Registration {
    fn default() -> Self {
        Self::new()
    }
}

/// `log::write` at info level.
pub fn info(message: &str) {
    log::write(log::Level::Info, message);
}
/// `log::write` at warn level.
pub fn warn(message: &str) {
    log::write(log::Level::Warn, message);
}

/// Exports a [`Mod`] as the component's `events` interface. The state lives
/// in a thread local: a mod instance is single-threaded.
#[macro_export]
macro_rules! export_mod {
    ($t:ty) => {
        const _: () = {
            use ::std::cell::RefCell;
            ::std::thread_local! {
                static STATE: RefCell<Option<$t>> = const { RefCell::new(None) };
            }
            fn with(f: impl FnOnce(&mut $t)) {
                STATE.with(|s| {
                    if let Some(m) = s.borrow_mut().as_mut() {
                        f(m)
                    }
                })
            }
            struct Export;
            impl $crate::__Guest for Export {
                fn init() -> Result<$crate::Registration, String> {
                    let (m, registration) = <$t as $crate::Mod>::init()?;
                    STATE.with(|s| *s.borrow_mut() = Some(m));
                    Ok(registration)
                }
                fn tick(tick: u64) {
                    with(|m| $crate::Mod::tick(m, tick))
                }
                fn frame(seconds: f32) {
                    with(|m| $crate::Mod::frame(m, seconds))
                }
                fn command(name: String, args: String) -> Result<Option<String>, String> {
                    let mut out = Err("The mod is not running".to_string());
                    with(|m| out = $crate::Mod::command(m, &name, &args));
                    out
                }
                fn chat(text: String) {
                    with(|m| $crate::Mod::chat(m, &text))
                }
            }
            impl $crate::__ChannelEventsGuest for Export {
                fn message(name: String, data: Vec<u8>) {
                    with(|m| $crate::Mod::channel_message(m, &name, &data))
                }
            }
            impl $crate::__ChatEventsGuest for Export {
                fn filter(message: $crate::IncomingChat) -> $crate::IncomingChatDecision {
                    let mut decision = $crate::IncomingChatDecision::Allow;
                    with(|m| decision = $crate::Mod::incoming_chat(m, message));
                    decision
                }
            }
            impl $crate::__ClientChatEventsGuest for Export {
                fn incoming(message: $crate::ClientChatMessage) -> $crate::ClientChatDecision {
                    let mut decision = $crate::ClientChatDecision::Allow;
                    with(|m| decision = $crate::Mod::incoming_client_chat(m, &message));
                    decision
                }
            }
            impl $crate::__ClientHudEventsGuest for Export {
                fn frame(
                    stage: $crate::client_hud::exports::horizon::mods::client_hud_events::Stage,
                ) {
                    with(|m| $crate::Mod::hud_frame(m, $crate::client_hud::of_raw(stage)))
                }
            }
            impl $crate::__ClientRenderStagesEventsGuest for Export {
                fn frame(
                    stage: $crate::client_render_stages::exports::horizon::mods::client_render_stages_events::RenderStage,
                ) {
                    with(|m| $crate::Mod::render_stage(m, $crate::client_render_stages::of_raw(stage)))
                }
            }
            impl $crate::__MessagingEventsGuest for Export {
                fn message(packet: u64, name: String, data: Vec<u8>) {
                    with(|m| $crate::Mod::messaging_message(m, packet, &name, &data))
                }
                fn outgoing(name: String) -> bool {
                    let mut cancel = false;
                    with(|m| cancel = $crate::Mod::messaging_outgoing(m, &name));
                    cancel
                }
            }
            $crate::__impl_messaging_ext_client_guest!($t, Export);
            impl $crate::__HttpChunkEventsGuest for Export {
                fn chunk(id: u32, from: u32, data: Vec<u8>, done: bool) {
                    with(|m| $crate::Mod::http_chunk(m, id, from, &data, done))
                }
            }
            impl $crate::__ClientEventsGuest for Export {
                fn start_tick(tick: u64) {
                    with(|m| $crate::Mod::start_tick(m, tick))
                }
                fn end_tick(tick: u64) {
                    with(|m| $crate::Mod::end_tick(m, tick))
                }
                fn shutdown() {
                    with(|m| $crate::Mod::shutdown(m))
                }
                fn connect(id: String) {
                    with(|m| $crate::Mod::connect(m, &id))
                }
                fn disconnect(id: String) {
                    with(|m| $crate::Mod::disconnect(m, &id))
                }
                fn world_unload(id: String) {
                    with(|m| $crate::Mod::world_unload(m, &id))
                }
            }
            impl $crate::__ReloadEventsGuest for Export {
                fn reloaded(version: u64) {
                    with(|m| $crate::Mod::reloaded(m, version))
                }
            }
            impl $crate::__HttpEventsGuest for Export {
                fn response(id: u32, outcome: $crate::HttpEventOutcome) {
                    with(|m| $crate::Mod::http_response(m, id, outcome))
                }
            }
            impl $crate::__TooltipEventsGuest for Export {
                fn lines(item: $crate::__TooltipItem) -> Vec<String> {
                    let item = $crate::__tooltip_item(item);
                    let mut lines = Vec::new();
                    with(|m| lines = $crate::Mod::tooltip_lines(m, &item));
                    lines
                }
            }
            impl $crate::__UiEventsGuest for Export {
                fn pointer(kind: $crate::PointerKind, x: f32, y: f32, button: u32) {
                    with(|m| $crate::Mod::ui_pointer(m, kind, x, y, button))
                }
                fn scroll(x: f32, y: f32, steps: f32) {
                    with(|m| $crate::Mod::ui_scroll(m, x, y, steps))
                }
                fn screen_key(key: String, down: bool) {
                    with(|m| $crate::Mod::ui_screen_key(m, &key, down))
                }
                fn select(id: u32, row: u32) {
                    with(|m| $crate::Mod::ui_select(m, id, row))
                }
                fn closed() {
                    with(|m| $crate::Mod::ui_closed(m))
                }
                fn settings_opened() {
                    with(|m| $crate::Mod::ui_settings_opened(m))
                }
            }
            impl $crate::__BrowserEventsGuest for Export {
                fn panel_opened() {
                    with(|m| $crate::Mod::browser_panel_opened(m))
                }
            }
            impl $crate::__ContainerEventsGuest for Export {
                fn pointer(
                    kind: $crate::ContainerPointerKind,
                    x: f32,
                    y: f32,
                    button: u32,
                    slot: Option<u32>,
                    shift: bool,
                ) {
                    with(|m| $crate::Mod::container_pointer(m, kind, x, y, button, slot, shift))
                }
                fn scroll(x: f32, y: f32, steps: f32, slot: Option<u32>) -> bool {
                    let mut consumed = false;
                    with(|m| consumed = $crate::Mod::container_scroll(m, x, y, steps, slot));
                    consumed
                }
                fn button(id: u32) {
                    with(|m| $crate::Mod::container_button(m, id))
                }
                fn opened() {
                    with(|m| $crate::Mod::container_opened(m))
                }
                fn closed() {
                    with(|m| $crate::Mod::container_closed(m))
                }
            }
            impl $crate::__ContainerClicksGuest for Export {
                fn veto(slot: u32, button: u32, shift: bool) -> bool {
                    let mut vetoed = false;
                    with(|m| vetoed |= $crate::Mod::container_click_veto(m, slot, button, shift));
                    vetoed
                }
            }
            // Only WebAssembly has the component's exports: a host build (cargo test or
            // clippy on the workspace) checks the mod without them, which macOS
            // couldn't link (its exported-symbols list cuts names at the `#`).
            #[cfg(target_arch = "wasm32")]
            $crate::__export_horizon_mod!(Export);
            #[cfg(target_arch = "wasm32")]
            $crate::client_chat::__export_client_chat_host!(Export);
            #[cfg(target_arch = "wasm32")]
            $crate::client_hud::__export_hud_host!(Export);
            #[cfg(target_arch = "wasm32")]
            $crate::client_render_stages::__export_render_stages_host!(Export);
            #[cfg(target_arch = "wasm32")]
            $crate::messaging_api::__export_messaging_host!(Export);
            $crate::__export_messaging_ext_guest!(Export);
            #[cfg(target_arch = "wasm32")]
            $crate::http_chunk_api::__export_http_chunk_host!(Export);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (
                <Export as $crate::__Guest>::init,
                <Export as $crate::__UiEventsGuest>::select,
                <Export as $crate::__ChatEventsGuest>::filter,
                <Export as $crate::__ContainerClicksGuest>::veto,
                <Export as $crate::__ClientChatEventsGuest>::incoming,
                <Export as $crate::__ClientHudEventsGuest>::frame,
                <Export as $crate::__ClientRenderStagesEventsGuest>::frame,
                <Export as $crate::__HttpChunkEventsGuest>::chunk,
                <Export as $crate::__MessagingEventsGuest>::message,
                <Export as $crate::__BrowserEventsGuest>::panel_opened,
            );
        };
    };
}

#[cfg(feature = "messaging-ext-mod")]
#[doc(hidden)]
#[macro_export]
macro_rules! __impl_messaging_ext_client_guest {
    ($t:ty, $Export:ident) => {
        impl $crate::__MessagingExtEventsGuest for $Export {
            fn raw(packet: u64, name: String, data: Vec<u8>) {
                with(|m| $crate::Mod::messaging_raw(m, packet, &name, &data))
            }
            fn action(packet: u64, player: String, name: String) -> bool {
                let mut cancel = false;
                with(|m| cancel = $crate::Mod::messaging_action(m, packet, &player, &name));
                cancel
            }
        }
    };
}
#[cfg(not(feature = "messaging-ext-mod"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __impl_messaging_ext_client_guest {
    ($t:ty, $Export:ident) => {};
}
#[cfg(feature = "messaging-ext-mod")]
#[doc(hidden)]
#[macro_export]
macro_rules! __impl_messaging_ext_server_guest {
    ($t:ty, $Export:ident) => {
        impl $crate::__MessagingExtEventsGuest for $Export {
            fn raw(packet: u64, name: String, data: Vec<u8>) {
                with(|m| $crate::server::ServerMod::messaging_raw(m, packet, &name, &data))
            }
            fn action(packet: u64, player: String, name: String) -> bool {
                let mut cancel = false;
                with(|m| {
                    cancel = $crate::server::ServerMod::messaging_action(m, packet, &player, &name)
                });
                cancel
            }
        }
    };
}
#[cfg(not(feature = "messaging-ext-mod"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __impl_messaging_ext_server_guest {
    ($t:ty, $Export:ident) => {};
}
#[cfg(feature = "messaging-ext-mod")]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_messaging_ext_guest {
    ($Export:ident) => {
        #[cfg(target_arch = "wasm32")]
        $crate::messaging_ext_api::__export_messaging_ext_host!($Export);
    };
}
#[cfg(not(feature = "messaging-ext-mod"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_messaging_ext_guest {
    ($Export:ident) => {};
}

/// Capability `client-chat` (API level 66, experimental): the player's own
/// chat. A client mod imports `client-chat` for [`send`] and [`send_command`]
/// and may export the optional `client-chat-events` callback through
/// [`Mod::incoming_client_chat`]. The component exports both worlds' pieces:
/// the game finds the callback by name, so mods built before API 66 load
/// unchanged.
pub mod client_chat {
    wit_bindgen::generate!({
        path: "wit",
        world: "client-chat-host",
        pub_export_macro: true,
        export_macro_name: "__export_client_chat_host",
        default_bindings_module: "horizon_mod_sdk::client_chat",
    });

    pub use exports::horizon::mods::client_chat_events::{
        ChatDecision as ClientChatDecision, ChatMessage as ClientChatMessage,
        Guest as __ClientChatEventsGuest,
    };
    // The generated import interface; called through the shims below.
    use horizon::mods::client_chat as raw;

    /// Sends `text` as the player's own chat line, as if they had typed it:
    /// signed with the chat session, cut to the packet's 256 UTF-16 units.
    /// At most 4 messages per second per mod, with a burst of 8.
    pub fn send(text: &str) -> Result<(), String> {
        raw::send(text)
    }
    /// Sends `line` as a command with the player's permissions, without its
    /// slash. At most 1 command per second per mod, with a burst of 8.
    pub fn send_command(line: &str) -> Result<(), String> {
        raw::send_command(line)
    }
}

/// Capability `client-hud` (API level 66, experimental): layers of shapes on
/// the game's heads-up display, in six draw stages. A client mod imports
/// `client-hud` for [`subscribe`] and [`set_layer`] and may export the
/// optional `client-hud-events` callback through [`Mod::hud_frame`]. The
/// component exports both worlds' pieces: the game finds the callback by
/// name, so mods built before API 66 load unchanged.
pub mod client_hud {
    wit_bindgen::generate!({
        path: "wit",
        world: "hud-host",
        pub_export_macro: true,
        export_macro_name: "__export_hud_host",
        default_bindings_module: "horizon_mod_sdk::client_hud",
    });

    pub use exports::horizon::mods::client_hud_events::Guest as __ClientHudEventsGuest;
    pub use horizon::mods::client_hud::{
        FillShape, ItemShape, Point, QuadShape, Rect, Shape, SpriteShape, TextShape,
    };
    // The generated import interface; called through the shims below.
    use horizon::mods::client_hud as raw;

    /// The HUD draw stage, in the game's draw order: `UnderWorld` first,
    /// then `World`, `UnderHud`, `Hud`, `Screen` and `Overlay`.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum Stage {
        UnderWorld,
        World,
        UnderHud,
        Hud,
        Screen,
        Overlay,
    }

    /// The WIT import's stage into the SDK's own, and back for the frame
    /// callback (the two interfaces repeat the enum, as `http-events`
    /// repeats `http`'s types). Internal: the `export_mod!` macro uses it.
    #[doc(hidden)]
    pub fn into_raw(stage: Stage) -> raw::Stage {
        match stage {
            Stage::UnderWorld => raw::Stage::UnderWorld,
            Stage::World => raw::Stage::World,
            Stage::UnderHud => raw::Stage::UnderHud,
            Stage::Hud => raw::Stage::Hud,
            Stage::Screen => raw::Stage::Screen,
            Stage::Overlay => raw::Stage::Overlay,
        }
    }
    #[doc(hidden)]
    pub fn of_raw(stage: exports::horizon::mods::client_hud_events::Stage) -> Stage {
        match stage {
            exports::horizon::mods::client_hud_events::Stage::UnderWorld => Stage::UnderWorld,
            exports::horizon::mods::client_hud_events::Stage::World => Stage::World,
            exports::horizon::mods::client_hud_events::Stage::UnderHud => Stage::UnderHud,
            exports::horizon::mods::client_hud_events::Stage::Hud => Stage::Hud,
            exports::horizon::mods::client_hud_events::Stage::Screen => Stage::Screen,
            exports::horizon::mods::client_hud_events::Stage::Overlay => Stage::Overlay,
        }
    }

    /// Replaces which stages the mod hears [`Mod::hud_frame`] for. A stage
    /// newly subscribed is dirty: the next frame's draw calls the callback
    /// for it once. Errors without the `client-hud` capability.
    pub fn subscribe(stages: &[Stage]) -> Result<(), String> {
        raw::subscribe(&stages.iter().map(|s| into_raw(*s)).collect::<Vec<_>>())
    }
    /// Replaces one layer of the mod's shapes for `stage` (an empty list
    /// removes the layer): at most 16 layers per stage and 64 shapes per
    /// stage and mod; a call past a budget drops the mod's whole stage and
    /// errs. The stage is dirty again, so [`Mod::hud_frame`] runs before the
    /// game's next draw of it. Errors without the `client-hud` capability.
    pub fn set_layer(stage: Stage, layer: u32, shapes: &[Shape]) -> Result<(), String> {
        raw::set_layer(into_raw(stage), layer, shapes)
    }
}

/// API 91. Implement [`Guest`] and call `client_render_events::export!(MyHooks)`
/// alongside [`export_mod!`]. Requires capability and experimental opt-in
/// `client-render-events`. Mods that omit this export keep their API floor.
pub mod client_render_events {
    wit_bindgen::generate!({
        path: "wit",
        world: "render-events-host",
        pub_export_macro: true,
        export_macro_name: "export_render_events",
        default_bindings_module: "horizon_mod_sdk::client_render_events",
    });
    pub use export_render_events as export;
    pub use exports::horizon::mods::client_render_events::Guest;
}

/// API 94. Implement [`Guest`] and call
/// `client_render_pipeline::export!(MyHooks)` alongside [`export_mod!`].
/// Requires capability and experimental opt-in `client-render-pipeline`. Mods
/// that omit this export keep their API floor.
pub mod client_render_pipeline {
    wit_bindgen::generate!({
        path: "wit",
        world: "render-pipeline-host",
        pub_export_macro: true,
        export_macro_name: "export_render_pipeline",
        default_bindings_module: "horizon_mod_sdk::client_render_pipeline",
    });
    pub use export_render_pipeline as export;
    pub use exports::horizon::mods::client_render_pipeline::Guest;
}

/// API 98. Implement [`Guest`] and call `client_player_state::export!(MyHooks)`
/// alongside [`export_mod!`]. Requires capability and experimental opt-in
/// `client-player-state`. Mods that omit this export keep their API floor.
pub mod client_player_state {
    wit_bindgen::generate!({
        path: "wit",
        world: "player-state-host",
        pub_export_macro: true,
        export_macro_name: "export_player_state",
        default_bindings_module: "horizon_mod_sdk::client_player_state",
    });
    pub use export_player_state as export;
    pub use exports::horizon::mods::client_player_state::Guest;
}

/// API 100. Implement [`Guest`] and call `client_sound_engine::export!(MyHooks)`
/// alongside [`export_mod!`]. Requires `client-sound-engine` in both
/// `capabilities` and `experimental`. Call [`bind`] from [`Guest::load`].
pub mod client_sound_engine {
    wit_bindgen::generate!({
        path: "wit",
        world: "sound-engine-host",
        pub_export_macro: true,
        export_macro_name: "export_sound_engine",
        default_bindings_module: "horizon_mod_sdk::client_sound_engine",
    });
    pub use export_sound_engine as export;
    pub use exports::horizon::mods::client_sound_engine_events::Guest;
    pub use horizon::mods::client_sound_engine::bind;
}

/// API 102. Implement [`Guest`] and call `client_world_events::export!(MyHooks)`
/// alongside [`export_mod!`]. Requires capability and experimental opt-in
/// `client-world-events`. Mods that omit this export keep their API floor.
pub mod client_world_events {
    wit_bindgen::generate!({
        path: "wit",
        world: "client-world-events-host",
        pub_export_macro: true,
        export_macro_name: "export_client_world_events",
        default_bindings_module: "horizon_mod_sdk::client_world_events",
    });
    pub use export_client_world_events as export;
    pub use exports::horizon::mods::client_world_events::Guest;
}

/// API 107. Implement [`Guest`] and call `client_view_events::export!(MyHooks)`
/// alongside [`export_mod!`]. Requires capability and experimental opt-in
/// `client-view-events`. Mods that omit this export keep their API floor.
pub mod client_view_events {
    wit_bindgen::generate!({
        path: "wit",
        world: "client-view-events-host",
        pub_export_macro: true,
        export_macro_name: "export_client_view_events",
        default_bindings_module: "horizon_mod_sdk::client_view_events",
    });
    pub use export_client_view_events as export;
    pub use exports::horizon::mods::client_view_events::{FogPlanes, Guest};
}

/// API 108. Implement [`Guest`] and call `client_screen_input::export!(MyHooks)`
/// alongside [`export_mod!`]. Requires capability and experimental opt-in
/// `client-screen-input`. Mods that omit this export keep their API floor.
pub mod client_screen_input {
    wit_bindgen::generate!({
        path: "wit",
        world: "client-screen-input-host",
        pub_export_macro: true,
        export_macro_name: "export_client_screen_input",
        default_bindings_module: "horizon_mod_sdk::client_screen_input",
    });
    pub use export_client_screen_input as export;
    pub use exports::horizon::mods::client_screen_input::{
        Guest, ScreenDecision, ScreenEvent, ScreenView,
    };
}

/// Capability `client-render-stages` (API level 85, experimental): callbacks at
/// named engine render stages and layers of world-space and camera-space
/// shapes drawn in the engine's world and camera passes. A client mod imports
/// `client-render-stages` for [`subscribe`], [`set_world_layer`] and
/// [`set_camera_layer`] and may export the optional
/// `client-render-stages-events` callback through [`Mod::render_stage`]. The
/// component exports both worlds' pieces: the game finds the callback by
/// name, so mods built before API 85 load unchanged.
pub mod client_render_stages {
    wit_bindgen::generate!({
        path: "wit",
        world: "render-stages-host",
        pub_export_macro: true,
        export_macro_name: "__export_render_stages_host",
        default_bindings_module: "horizon_mod_sdk::client_render_stages",
    });

    pub use exports::horizon::mods::client_render_stages_events::Guest as __ClientRenderStagesEventsGuest;
    use horizon::mods::client_render_stages as raw;
    pub use horizon::mods::client_render_stages::{
        CameraShape, FillShape, ItemShape, Point, Point3, QuadShape, Rect, SpriteShape, TextShape,
        WorldBeam, WorldBoxOutline, WorldFilledBox, WorldLine, WorldShape, WorldText,
    };

    /// The engine render stage, in the game's draw order: `Sky` first, then
    /// `Terrain`, `Entities`, `World`, `Hand` and `Camera`.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum Stage {
        Sky,
        Terrain,
        Entities,
        World,
        Hand,
        Camera,
    }

    #[doc(hidden)]
    pub fn into_raw(stage: Stage) -> raw::RenderStage {
        match stage {
            Stage::Sky => raw::RenderStage::Sky,
            Stage::Terrain => raw::RenderStage::Terrain,
            Stage::Entities => raw::RenderStage::Entities,
            Stage::World => raw::RenderStage::World,
            Stage::Hand => raw::RenderStage::Hand,
            Stage::Camera => raw::RenderStage::Camera,
        }
    }
    #[doc(hidden)]
    pub fn of_raw(
        stage: exports::horizon::mods::client_render_stages_events::RenderStage,
    ) -> Stage {
        match stage {
            exports::horizon::mods::client_render_stages_events::RenderStage::Sky => Stage::Sky,
            exports::horizon::mods::client_render_stages_events::RenderStage::Terrain => {
                Stage::Terrain
            }
            exports::horizon::mods::client_render_stages_events::RenderStage::Entities => {
                Stage::Entities
            }
            exports::horizon::mods::client_render_stages_events::RenderStage::World => Stage::World,
            exports::horizon::mods::client_render_stages_events::RenderStage::Hand => Stage::Hand,
            exports::horizon::mods::client_render_stages_events::RenderStage::Camera => {
                Stage::Camera
            }
        }
    }

    /// Replaces which engine stages the mod hears [`Mod::render_stage`] for.
    /// A stage newly subscribed is dirty: the next frame calls the callback
    /// for it once. Errors without the `client-render-stages` capability.
    pub fn subscribe(stages: &[Stage]) -> Result<(), String> {
        raw::subscribe(&stages.iter().map(|s| into_raw(*s)).collect::<Vec<_>>())
    }
    /// Replaces one world layer for `stage` (an empty list removes it): at
    /// most 16 layers per stage, 64 shapes per layer and 64 per stage and
    /// mod; a call past a budget drops this mod's whole stage and errs. The
    /// stage is dirty again. Errors without the capability.
    pub fn set_world_layer(stage: Stage, layer: u32, shapes: &[WorldShape]) -> Result<(), String> {
        raw::set_world_layer(into_raw(stage), layer, shapes)
    }
    /// Replaces one camera layer of screen-space shapes (an empty list
    /// removes it): at most 16 layers and 64 shapes per mod; a call past a
    /// budget drops all this mod's camera layers and errs. Marks the `camera`
    /// stage dirty. Errors without the capability.
    pub fn set_camera_layer(layer: u32, shapes: &[CameraShape]) -> Result<(), String> {
        raw::set_camera_layer(layer, shapes)
    }
}

/// Server mods (manifest `side = "server"`, `api = "0.3"`, experimental): a
/// type implementing [`ServerMod`](server::ServerMod), exported with
/// [`export_server_mod!`]. It runs where the world is simulated, and reads
/// and messages the players with capability `players`.
pub mod server {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-registration-events-mod",
        pub_export_macro: true,
        export_macro_name: "__export_horizon_server_mod",
        default_bindings_module: "horizon_mod_sdk::server",
        with: {
            "horizon:mods/log@0.1.0": crate::log,
            "horizon:mods/storage@0.1.0": crate::storage,
        },
    });

    pub use attachment_types::{
        AttachmentTarget as SharedAttachmentTarget, BlockRef as SharedBlockRef,
        ChunkRef as SharedChunkRef,
    };
    pub use attachments::{AttachmentTarget, BlockRef, ChunkRef};
    pub use energy::EnergyPos;
    pub use exports::horizon::mods::container_server_clicks::Guest as __ContainerServerClicksGuest;
    pub use exports::horizon::mods::entity_ai_events::{
        Guest as __EntityAiEventsGuest, Mob as __EntityAiMob,
    };
    pub use exports::horizon::mods::net_events::Guest as __NetGuest;
    pub use exports::horizon::mods::server_events::{
        Argument, ArgumentKind, ArgumentValue, BlockPos, ChatDecision, ChunkCoord, CommandDecision,
        CommandDispatch, CommandSource, DamageDecision, DeathPoint, DeathStack, Decision,
        DispatchDecision, Guest as __Guest, Hand as BehaviourHand, LoginDecision, LootDecision,
        LootEdit, Registration, ServerCommand,
    };
    pub use exports::horizon::mods::server_lifecycle_events::Guest as __ServerLifecycleGuest;
    pub use exports::horizon::mods::server_reload_events::Guest as __ReloadEventsGuest;
    pub use fluids::FluidPos;
    pub use horizon::mods::entities::{
        self, Area, AttributeChange, Death, EffectChange, Entity, HurtEvent, Mount, Order,
        Particles, Point, Rider, Sound, StrikeHit, Target, Walk,
    };
    pub use horizon::mods::entity_ai::{self, EntityClass, Goal};
    pub use horizon::mods::players::{
        self, ActiveEffect, Attack, BlockHit, EquipmentSlots, GameMode, ItemFilter, ItemUse, Look,
        Player, PlayerDamage, PlayerDeath, PlayerRespawn, PlayerVitals, Point as PlayerPoint,
        TeleportTarget,
    };
    pub use horizon::mods::world::{
        self, BlastKind, BlockChange, BlockChangePos, BreakOptions, ChunkPos, DustColor, ItemStack,
        ParticleBurst, Point as WorldPoint, Stack as MachineStack, StackInfo, StackInfoWithData,
        WorldTime,
    };
    pub use horizon::mods::{
        advancements, attachment_types, attachments, block_entities, block_watch_ext, bossbars,
        channel, energy, entity_attributes, fake_player, fluids, lookup, loot_tables, menus, net,
        registries_edit, registries_read, scoreboard, server_hooks, server_lifecycle,
        server_registration_events, shared_attachments, teams, text, worldgen, worldgen_events,
    };
    pub use lookup::TargetKind;
    pub use menus::MenuItem;
    pub use server_hooks::{BehaviourConfig, EventConfig, LifecycleConfig, WorldEventConfig};
    pub use shared_attachments::SharedValue;
    // The generated WIT type cannot carry a per-type derive here.
    #[allow(clippy::derivable_impls)]
    impl Default for BehaviourConfig {
        fn default() -> Self {
            Self {
                block_breaking: false,
                block_placing: false,
                block_interacted: false,
                block_neighbour_changed: false,
                block_random_tick: false,
                block_scheduled_tick: false,
                item_used_on_block: false,
                item_used: false,
                item_hit_entity: false,
                item_use_finished: false,
                item_picked_up: false,
                chat_sent_filter: false,
            }
        }
    }

    #[allow(clippy::derivable_impls)]
    impl Default for EventConfig {
        fn default() -> Self {
            Self {
                player_damage: false,
                command_executing: false,
                item_dropped: false,
                entity_died: false,
                craft_executing: false,
                command_dispatching: false,
            }
        }
    }

    #[allow(clippy::derivable_impls)]
    impl Default for WorldEventConfig {
        fn default() -> Self {
            Self {
                player_logging_in: false,
                player_changed_dimension: false,
                chunk_loaded: false,
                chunk_unloaded: false,
                entity_spawned: false,
                entity_untracked: false,
                living_damage: false,
                living_damaged: false,
                entity_loot: false,
                tnt: false,
                falling_blocks: false,
                projectiles: false,
            }
        }
    }

    /// API level 36: the Y of the highest non-air block in a loaded column
    /// (fluids, plants and leaves count): [`world::top_block`] from the top of
    /// the world. None for an unloaded chunk or an empty column.
    pub fn surface_block(dimension: &str, x: i32, z: i32) -> Option<i32> {
        world::top_block(dimension, x, z, i32::MAX)
    }

    /// The server's calls into a mod. Only the hooks [`Registration`] asks
    /// for are called; the others may stay as their defaults.
    pub trait ServerMod: Sized + 'static {
        /// API 96. Requires server-world-misc and a subscription.
        fn world_misc(
            &mut self,
            _dimension: &str,
            _event: crate::server_world_misc::MiscEvent,
        ) -> crate::server_world_misc::Decision {
            crate::server_world_misc::Decision::Allow
        }

        /// API 101. Requires the experimental server-extra-events capability and subscription.
        fn extra_event(
            &mut self,
            _dimension: &str,
            _event: crate::server_extra_events::ExtraEvent,
        ) -> crate::server_extra_events::ExtraDecision {
            crate::server_extra_events::ExtraDecision::Allow
        }

        /// API 104. Requires the experimental server-player-extra capability and subscription.
        fn player_event(
            &mut self,
            _event: crate::server_player_extra::PlayerEvent,
        ) -> crate::server_player_extra::PlayerDecision {
            crate::server_player_extra::PlayerDecision::Allow
        }

        /// API 105. Requires the experimental server-living-extra capability and subscription.
        fn living_extra(
            &mut self,
            _dimension: &str,
            _event: crate::server_living_extra::LivingExtraEvent,
        ) -> crate::server_living_extra::LivingExtraDecision {
            crate::server_living_extra::LivingExtraDecision::Allow
        }

        /// API 106. Requires the experimental server-world-extra capability and subscription.
        fn world_extra_event(
            &mut self,
            _dimension: &str,
            _event: crate::server_world_extra::ExtraEvent,
        ) -> crate::server_world_extra::ExtraDecision {
            crate::server_world_extra::ExtraDecision::Allow
        }

        /// API 109. Requires the experimental server-data-sync capability and subscription.
        fn data_sync(
            &mut self,
            _event: crate::server_data_sync::DataSyncEvent,
        ) -> crate::server_data_sync::DataSyncDecision {
            crate::server_data_sync::DataSyncDecision::Allow
        }

        /// API 89. Requires the experimental server-world-events capability and subscription.
        fn world_event(
            &mut self,
            _dimension: &str,
            _event: crate::server_world_events::WorldEvent,
        ) -> crate::server_world_events::Decision {
            crate::server_world_events::Decision::Allow
        }

        /// Once, after loading: the mod's state and the hooks it wants. An
        /// error keeps the mod off and is logged.
        fn init() -> Result<(Self, Registration), String>;
        /// Every server tick, when [`Registration::tick`] is set.
        fn tick(&mut self, _tick: u64) {}
        /// API 67, capability `shared-messaging`: a subscribed message.
        fn messaging_message(&mut self, _packet: u64, _name: &str, _data: &[u8]) {}
        fn messaging_outgoing(&mut self, _name: &str) -> bool {
            false
        }
        /// API 81, capability `shared-messaging`: a raw subscribed payload.
        fn messaging_raw(&mut self, _packet: u64, _name: &str, _data: &[u8]) {}
        /// API 81: observe a server action for an online player; return true
        /// to cancel it. Use `messaging.cancel(packet)` for the explicit hook.
        fn messaging_action(&mut self, _packet: u64, _player: &str, _name: &str) -> bool {
            false
        }
        /// API 68, capability `server-block-ticks`: a watched block tick was
        /// accepted by the vanilla scheduler at `pos` with absolute `due`.
        fn block_tick_scheduled(&mut self, _pos: BlockPos, _state: &str, _due: u64) {}
        /// API 68: a watched block was considered for a random tick.
        fn block_tick_random(&mut self, _dimension: &str, _x: i32, _y: i32, _z: i32, _state: &str) {
        }
        /// API 68: a watched block received a neighbour update.
        fn block_tick_neighbour(
            &mut self,
            _dimension: &str,
            _x: i32,
            _y: i32,
            _z: i32,
            _state: &str,
            _from: &str,
        ) {
        }
        /// API 68: a watched scheduled block tick ran; `late` is overdue ticks.
        fn block_tick_ticked(
            &mut self,
            _dimension: &str,
            _x: i32,
            _y: i32,
            _z: i32,
            _state: &str,
            _late: u32,
        ) {
        }
        /// API 60: world capability and set-world-hooks opt-in.
        #[allow(clippy::too_many_arguments)]
        fn player_logging_in(&mut self, _name: &str, _address: &str) -> LoginDecision {
            LoginDecision::Allow
        }
        /// API 60: world capability and set-world-hooks opt-in.
        #[allow(clippy::too_many_arguments)]
        fn player_changed_dimension(
            &mut self,
            _player: &Player,
            _from: &str,
            _to: &str,
            _at: DeathPoint,
        ) {
        }
        /// API 60: world capability and set-world-hooks opt-in.
        #[allow(clippy::too_many_arguments)]
        fn chunk_loaded(&mut self, _dimension: &str, _chunk: ChunkCoord, _generated: bool) {}
        /// API 60: world capability and set-world-hooks opt-in.
        #[allow(clippy::too_many_arguments)]
        fn chunk_unloaded(&mut self, _dimension: &str, _chunk: ChunkCoord) {}
        /// API 60: world capability and set-world-hooks opt-in.
        #[allow(clippy::too_many_arguments)]
        fn entity_spawned(
            &mut self,
            _dimension: &str,
            _entity_id: i32,
            _entity_kind: &str,
            _loaded_from_disk: bool,
        ) {
        }
        /// API 60: world capability and set-world-hooks opt-in.
        #[allow(clippy::too_many_arguments)]
        fn entity_untracked(&mut self, _dimension: &str, _entity_id: i32, _entity_kind: &str) {}
        /// API 60: world capability and set-world-hooks opt-in.
        #[allow(clippy::too_many_arguments)]
        fn living_damage(
            &mut self,
            _dimension: &str,
            _entity_id: i32,
            _entity_kind: &str,
            _attacker: Option<i32>,
            _amount: f32,
            _damage_type: &str,
        ) -> DamageDecision {
            DamageDecision::Allow
        }
        /// API 60: world capability and set-world-hooks opt-in.
        #[allow(clippy::too_many_arguments)]
        fn living_damaged(
            &mut self,
            _dimension: &str,
            _entity_id: i32,
            _entity_kind: &str,
            _attacker: Option<i32>,
            _amount: f32,
            _damage_type: &str,
        ) {
        }
        /// API 60: world capability and set-world-hooks opt-in.
        #[allow(clippy::too_many_arguments)]
        fn entity_loot(
            &mut self,
            _dimension: &str,
            _entity_id: i32,
            _entity_kind: &str,
            _drops: &[DeathStack],
        ) -> LootDecision {
            LootDecision::Allow
        }
        /// API 59: after a completed datapack reload; capability world.
        fn reloaded(&mut self, _version: u64) {}
        /// When [`Registration::joins`] is set.
        fn player_joined(&mut self, _player: &Player) {}
        fn player_left(&mut self, _player: &Player) {}
        /// A chat message a player sent, when [`Registration::chat`] is set.
        fn chat(&mut self, _player: &Player, _text: &str) {}
        /// `/name args` typed by `player`, parsed as the command's
        /// arguments say ([`Registration::command_with`]). `Ok(Some(text))`
        /// is their feedback, `Err(text)` their error in red.
        fn command(
            &mut self,
            _player: &Player,
            _name: &str,
            _args: &Args,
        ) -> Result<Option<String>, String> {
            Err("This command does nothing".into())
        }
        /// When [`Registration::blocks`] is set: `state` is what was there.
        fn block_broken(&mut self, _player: &Player, _pos: BlockPos, _state: &str) {}
        fn block_placed(&mut self, _player: &Player, _pos: BlockPos, _state: &str) {}
        fn block_neighbour_changed(
            &mut self,
            _dimension: &str,
            _pos: BlockPos,
            _state: &str,
            _from: &str,
        ) {
        }
        fn block_random_tick(&mut self, _dimension: &str, _pos: BlockPos, _state: &str) {}
        fn menu_clicked(&mut self, _player: &Player, _slot: i32, _button: i32, _mode: i32) {}
        /// API 73: capability `container`; true refuses this server click and resends the menu.
        fn container_click_veto(
            &mut self,
            _player: &str,
            _container_id: u32,
            _slot: u32,
            _button: u32,
            _mode: i32,
        ) -> bool {
            false
        }
        fn menu_closed(&mut self, _player: &Player) {}
        fn block_scheduled_tick(&mut self, _dimension: &str, _pos: BlockPos, _state: &str) {}
        fn item_used_on_block(
            &mut self,
            _player: &Player,
            _item: &str,
            _pos: BlockPos,
            _state: &str,
            _face: i32,
        ) -> Decision {
            Decision::Allow
        }
        fn item_used(&mut self, _player: &Player, _item: &str) -> Decision {
            Decision::Allow
        }
        fn item_hit_entity(
            &mut self,
            _player: &Player,
            _item: &str,
            _entity_kind: &str,
            _entity_id: i32,
        ) -> Decision {
            Decision::Allow
        }
        fn item_use_finished(&mut self, _player: &Player, _item: &str) {}
        fn item_picked_up(&mut self, _player: &Player, _item: &str) -> Decision {
            Decision::Allow
        }
        fn chat_sent_filter(&mut self, _player: &Player, _text: &str) -> ChatDecision {
            ChatDecision::Allow
        }
        fn player_damage(
            &mut self,
            _player: &Player,
            _attacker: Option<i32>,
            _amount: f32,
            _damage_type: &str,
        ) -> DamageDecision {
            DamageDecision::Allow
        }
        fn command_executing(&mut self, _player: Option<&Player>, _text: &str) -> CommandDecision {
            CommandDecision::Allow
        }
        /// API 65: every command dispatch, before routing: vanilla and
        /// mod-registered names, from players, mods and the console. Opt in
        /// with `EventConfig::command_dispatching` and
        /// [`server_hooks::set_event_hooks`]. The first cancel or reply
        /// among the running mods wins; [`DispatchDecision::Cancel`] keeps
        /// the command from running at all, and [`DispatchDecision::Reply`]
        /// answers the source instead (at most 256 characters).
        fn command_dispatching(&mut self, _dispatch: &CommandDispatch) -> DispatchDecision {
            DispatchDecision::Allow
        }
        /// API 64: opt in with `EventConfig::craft_executing` and
        /// [`server_hooks::set_event_hooks`]. `recipe` is the matched id; `grid`
        /// is the taken grid's input, 9 slots for a table and 4 for the
        /// inventory's. [`Decision::Cancel`] leaves grid, result and cursor as
        /// they were.
        fn craft_executing(
            &mut self,
            _player: &Player,
            _recipe: &str,
            _grid: &[Option<DeathStack>],
        ) -> Decision {
            Decision::Allow
        }
        fn item_dropped(&mut self, _player: &Player, _stack: &DeathStack) -> Decision {
            Decision::Allow
        }
        fn entity_died(&mut self, _dimension: &str, _entity_id: i32, _entity_kind: &str) {}
        /// API 28: opt in with server_hooks::set_block_uses during init.
        fn block_used(
            &mut self,
            _player: &Player,
            _pos: BlockPos,
            _state: &str,
            _sneaking: bool,
        ) -> bool {
            false
        }
        #[allow(clippy::too_many_arguments)]
        fn block_interacted(
            &mut self,
            _player: &Player,
            _pos: BlockPos,
            _state: &str,
            _face: i32,
            _hit_x: f64,
            _hit_y: f64,
            _hit_z: f64,
            _hand: BehaviourHand,
            _item: &str,
            _sneaking: bool,
        ) -> Decision {
            Decision::Allow
        }
        fn block_breaking(&mut self, _player: &Player, _pos: BlockPos, _state: &str) -> Decision {
            Decision::Allow
        }
        fn block_placing(
            &mut self,
            _player: &Player,
            _pos: BlockPos,
            _state: &str,
            _item: &str,
        ) -> Decision {
            Decision::Allow
        }
        /// API 38: a player died with these drops. Only the first mod to call
        /// `server_hooks::set_death_drops(true)` is asked. True keeps the drops
        /// out of the world; read them with `players::claimed_deaths`. False
        /// leaves vanilla drops untouched.
        fn player_died(
            &mut self,
            _player: &Player,
            _dimension: &str,
            _at: DeathPoint,
            _drops: &[DeathStack],
        ) -> bool {
            false
        }
        /// API 42: a message from another server mod.
        /// API 61: decline a synchronous provider request by default.
        fn request(&mut self, _from: &str, _method: &str, _data: &[u8]) -> Option<Vec<u8>> {
            None
        }
        /// API 63: a shared-attachment entry under a watched `<api>:` prefix
        /// changed. Opt in with `server_hooks::watch_shared`; own writes are
        /// not echoed back.
        fn shared_changed(&mut self, _target: &SharedAttachmentTarget, _key: &str, _writer: &str) {}
        fn net_message(&mut self, _from: &str, _name: &str, _data: &[u8]) {}
        /// API 41: a watched content block with a container was ticked.
        fn machine_ticked(&mut self, _dimension: &str, _pos: BlockPos, _state: &str) {}
        /// API 49: one of this mod's ticking block entities; see `block_entities`.
        fn block_entity_ticked(&mut self, _dimension: &str, _pos: BlockPos, _state: &str) {}
        /// API 40: the server tick is about to run its levels.
        fn server_tick_start(&mut self, _tick: u64) {}
        /// API 40: the server tick's levels and mod work are done.
        fn server_tick_end(&mut self, _tick: u64) {}
        /// API 40: a player was placed by a respawn.
        fn player_respawned(&mut self, _player: &Player, _dimension: &str, _at: DeathPoint) {}
        /// API 40: the server is about to write its save.
        fn before_save(&mut self) {}
        /// API 40: the save finished.
        fn after_save(&mut self, _saved: bool) {}
        /// API 69: a level save pass is starting, before its data is written.
        /// Opt in with [`server_lifecycle::set_save_begin`]. It also fires for
        /// an idle level's eviction save; `before_save` follows.
        fn save_begin(&mut self) {}
        fn channel_message(&mut self, _player: &Player, _name: &str, _data: &[u8]) {}
        /// API 78: capability `entity-ai`: a goal of one of this mod's custom
        /// classes ran for `mob` during the server tick. `active` is whether
        /// it was active on the previous tick; return whether it stays active.
        fn goal_tick(&mut self, _mob: &Entity, _goal: &str, _active: bool) -> bool {
            false
        }
        /// API 68, capability `server-state`: a player's advancement gained
        /// criteria. Return true to refuse this grant. Only called after
        /// [`server_state::subscribe`] selected advancement callbacks.
        fn advancement_added(
            &mut self,
            _player: &str,
            _advancement: &str,
            _criteria: &[String],
        ) -> bool {
            false
        }
        /// API 68, capability `server-state`: a team changed. Return false to
        /// refuse the mutation. Only called after
        /// [`server_state::subscribe`] selected change callbacks.
        fn team_changed(
            &mut self,
            _team: &crate::server_state::Team,
            _action: &str,
            _members: &[String],
            _state_changed: bool,
        ) -> bool {
            true
        }
        /// API 68, capability `server-state`: observe-only score change,
        /// batched by tick. Only called after [`server_state::subscribe`]
        /// selected score-value callbacks.
        fn score_changed(
            &mut self,
            _objective: &str,
            _holder: &str,
            _owner: Option<&str>,
            _value: Option<i32>,
        ) {
        }
        /// API 68, capability `server-use`: before an item use (on a block,
        /// an entity or in the air). Return `cancel` to stop the action or
        /// `finish` to allow it without asking later mods.
        fn before_use(
            &mut self,
            _player: &str,
            _item: &str,
            _block: Option<(&str, i32, i32, i32)>,
            _entity: Option<i32>,
            _ctx: &crate::server_use::UseContext,
        ) -> crate::server_use::Decision {
            crate::server_use::Decision::Allow
        }
        /// API 68: observe a completed use after vanilla effects.
        fn after_use(&mut self, _player: &str, _item: &str, _consumed: bool) {}
        /// API 68: before an attack; same decisions as [`Self::before_use`].
        fn before_attack(
            &mut self,
            _player: &str,
            _entity: i32,
            _item: &str,
        ) -> crate::server_use::Decision {
            crate::server_use::Decision::Allow
        }
        /// API 68: observe a block interaction after vanilla effects.
        fn after_interact(&mut self, _player: &str, _block: (&str, i32, i32, i32), _changed: bool) {
        }
        /// API 88, capability `living`: before hurt knockback; `cancel` removes it.
        fn knockback(
            &mut self,
            _dimension: &str,
            _entity: i32,
            _kind: &str,
            _attacker: Option<i32>,
            _strength: f32,
        ) -> crate::living::Decision {
            crate::living::Decision::Allow
        }
        /// API 88, capability `living`: before fall damage; `replace` rewrites
        /// the fall distance (finite, nonnegative) and `cancel` skips it.
        fn falling(
            &mut self,
            _dimension: &str,
            _entity: i32,
            _kind: &str,
            _distance: f32,
        ) -> crate::living::AmountDecision {
            crate::living::AmountDecision::Allow
        }
        /// API 88, capability `living`: before a heal; same decisions as [`Self::falling`].
        fn healing(
            &mut self,
            _dimension: &str,
            _entity: i32,
            _kind: &str,
            _amount: f32,
        ) -> crate::living::AmountDecision {
            crate::living::AmountDecision::Allow
        }
        /// API 88, capability `living`: observe a living entity's air tick;
        /// `drowning` says whether vanilla deals drowning damage now.
        fn breathe(
            &mut self,
            _dimension: &str,
            _entity: i32,
            _kind: &str,
            _air: i32,
            _max_air: i32,
            _drowning: bool,
        ) {
        }
        /// API 88, capability `living`: a shield absorbed `blocked`; `cancel`
        /// pierces the block.
        fn shield_block(
            &mut self,
            _dimension: &str,
            _entity: i32,
            _kind: &str,
            _attacker: Option<i32>,
            _blocked: f32,
        ) -> crate::living::Decision {
            crate::living::Decision::Allow
        }
        /// API 88, capability `living`: observe a totem saving a dying entity.
        fn totem_used(&mut self, _dimension: &str, _entity: i32, _kind: &str, _item: &str) {}
        /// API 88, capability `living`: observe an equipment slot change; the
        /// item ids are `minecraft:` ids or `-` for empty.
        fn equipment_changed(
            &mut self,
            _dimension: &str,
            _entity: i32,
            _kind: &str,
            _slot: &str,
            _previous: &str,
            _current: &str,
        ) {
        }
        /// API 88, capability `living`: observe a mob effect being added
        /// (`added`) or expiring or being removed.
        fn mob_effect_changed(
            &mut self,
            _dimension: &str,
            _entity: i32,
            _kind: &str,
            _effect: &str,
            _added: bool,
        ) {
        }
        /// API 88, capability `living`: before a critical hit; `cancel` makes
        /// it a normal hit.
        fn critical_hit(
            &mut self,
            _dimension: &str,
            _attacker: Option<i32>,
            _entity: i32,
            _kind: &str,
        ) -> crate::living::Decision {
            crate::living::Decision::Allow
        }
        /// API 88, capability `living`: before a sweep attack; `cancel`
        /// suppresses the sweep's area damage.
        fn sweep_attack(
            &mut self,
            _dimension: &str,
            _attacker: Option<i32>,
            _entity: i32,
            _kind: &str,
        ) -> crate::living::Decision {
            crate::living::Decision::Allow
        }
        /// API 88, capability `living`: observe a player drawing a bow.
        fn arrow_nocked(&mut self, _player: &str, _item: &str) {}
        /// API 88, capability `living`: observe a released bow shot; `power`
        /// is 0..1 of the charged shot.
        fn arrow_loosed(&mut self, _player: &str, _item: &str, _power: f32) {}
        /// API 88, capability `living`: before a projectile hits an entity or
        /// a block; `cancel` ignores the hit and the projectile keeps flying.
        fn projectile_impact(
            &mut self,
            _dimension: &str,
            _projectile: i32,
            _kind: &str,
            _hit_entity: Option<i32>,
            _hit_block: Option<(i32, i32, i32)>,
        ) -> crate::living::Decision {
            crate::living::Decision::Allow
        }
        /// API 88, capability `living`: a mob's attack target changed; `cancel`
        /// keeps the previous target.
        fn target_changed(
            &mut self,
            _dimension: &str,
            _entity: i32,
            _kind: &str,
            _previous: Option<i32>,
            _to: Option<i32>,
        ) -> crate::living::Decision {
            crate::living::Decision::Allow
        }
    }

    impl Registration {
        /// No commands and no hooks.
        pub fn new() -> Self {
            Self {
                commands: Vec::new(),
                tick: false,
                joins: false,
                chat: false,
                blocks: false,
            }
        }
        /// Adds `/name`, taking free text ([`Args::text`]): one optional
        /// `text` argument named `args`.
        pub fn command(self, name: &str) -> Self {
            self.command_with(name, [Argument::text("args").optional()])
        }
        /// Adds `/name` with typed arguments (none: nothing after the name):
        /// players' chat boxes complete and check them, and the server
        /// parses them into [`Args`].
        pub fn command_with(
            mut self,
            name: &str,
            arguments: impl IntoIterator<Item = Argument>,
        ) -> Self {
            self.commands.push(ServerCommand {
                name: name.into(),
                arguments: arguments.into_iter().collect(),
            });
            self
        }
        pub fn on_tick(mut self) -> Self {
            self.tick = true;
            self
        }
        pub fn on_joins(mut self) -> Self {
            self.joins = true;
            self
        }
        pub fn on_chat(mut self) -> Self {
            self.chat = true;
            self
        }
        pub fn on_blocks(mut self) -> Self {
            self.blocks = true;
            self
        }
    }
    impl Default for Registration {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Argument {
        fn of(name: &str, kind: ArgumentKind) -> Self {
            Self {
                name: name.into(),
                kind,
                optional: false,
            }
        }
        /// One word: letters, digits and `_ - . +`.
        pub fn word(name: &str) -> Self {
            Self::of(name, ArgumentKind::Word)
        }
        /// The rest of the line: only last.
        pub fn text(name: &str) -> Self {
            Self::of(name, ArgumentKind::Text)
        }
        /// A whole number, at least `min` and at most `max` when given.
        pub fn integer(name: &str, min: Option<i32>, max: Option<i32>) -> Self {
            Self::of(name, ArgumentKind::Integer((min, max)))
        }
        pub fn number(name: &str) -> Self {
            Self::of(name, ArgumentKind::Number)
        }
        pub fn boolean(name: &str) -> Self {
            Self::of(name, ArgumentKind::Boolean)
        }
        /// One online player: a name, `@s` or `@p`.
        pub fn player(name: &str) -> Self {
            Self::of(name, ArgumentKind::Player)
        }
        /// `x y z`, each one also `~` or `~n`.
        pub fn block_pos(name: &str) -> Self {
            Self::of(name, ArgumentKind::BlockPos)
        }
        /// May be left out; optional arguments come after the required ones.
        pub fn optional(mut self) -> Self {
            self.optional = true;
            self
        }
    }

    /// A command's arguments: the line as typed, and the values the server
    /// parsed from it, by argument name.
    #[derive(Clone, Debug, Default)]
    pub struct Args {
        text: String,
        values: Vec<(String, ArgumentValue)>,
    }
    impl Args {
        pub fn new(text: String, values: Vec<(String, ArgumentValue)>) -> Self {
            Self { text, values }
        }
        /// The line after the command's name, as typed.
        pub fn text(&self) -> &str {
            &self.text
        }
        /// The value of argument `name`; `None` when it was left out.
        pub fn get(&self, name: &str) -> Option<&ArgumentValue> {
            self.values.iter().find(|(n, _)| n == name).map(|(_, v)| v)
        }
        pub fn integer(&self, name: &str) -> Option<i32> {
            match self.get(name)? {
                ArgumentValue::Integer(n) => Some(*n),
                _ => None,
            }
        }
        pub fn number(&self, name: &str) -> Option<f64> {
            match self.get(name)? {
                ArgumentValue::Number(n) => Some(*n),
                _ => None,
            }
        }
        /// A `word` or `text` argument.
        pub fn string(&self, name: &str) -> Option<&str> {
            match self.get(name)? {
                ArgumentValue::Word(s) | ArgumentValue::Text(s) => Some(s),
                _ => None,
            }
        }
        pub fn boolean(&self, name: &str) -> Option<bool> {
            match self.get(name)? {
                ArgumentValue::Boolean(b) => Some(*b),
                _ => None,
            }
        }
        pub fn player(&self, name: &str) -> Option<&Player> {
            match self.get(name)? {
                ArgumentValue::Player(p) => Some(p),
                _ => None,
            }
        }
        pub fn block_pos(&self, name: &str) -> Option<BlockPos> {
            match self.get(name)? {
                ArgumentValue::BlockPos(p) => Some(*p),
                _ => None,
            }
        }
    }
}

#[doc(hidden)]
#[macro_export]
macro_rules! __export_server_state_mod_cabi {
    ($ty:ident) => {
        $crate::__export_horizon_mods_server_state_events_0_1_0_cabi!(
            $ty with_types_in $crate::server_state_api::exports::horizon::mods::server_state_events
        );
        $crate::__export_horizon_mods_server_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::server_events
        );
        $crate::__export_horizon_mods_net_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::net_events
        );
        $crate::__export_horizon_mods_server_reload_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::server_reload_events
        );
    };
}

/// API 88 living-entity combat imports and callback types (`living-host` bindings).
/// Capability `living` is required for the `living-hooks` import.
pub mod living_host_api {
    wit_bindgen::generate!({
        path: "wit",
        world: "living-host",
        pub_export_macro: true,
        export_macro_name: "__export_living_host",
        default_bindings_module: "horizon_mod_sdk::living_host_api",
    });
    pub use exports::horizon::mods::living_events::Guest as __Guest;
}
pub use living_host_api::__Guest as __LivingEventsGuest;

/// API 88 living-entity combat subscriptions, callbacks and decisions.
pub mod living {
    pub use crate::living_host_api::exports::horizon::mods::living_events::{
        AmountDecision, Decision,
    };
    pub use crate::living_host_api::horizon::mods::living_hooks::{LivingConfig, subscribe};
}

/// Encodes the full `living-mod` world for component metadata. Kept behind
/// a feature so legacy server components don't inherit this world's metadata.
#[cfg(any(feature = "living", feature = "living-mod"))]
mod living_world_metadata {
    wit_bindgen::generate!({
        path: "wit",
        world: "living-mod",
        pub_export_macro: false,
        default_bindings_module: "horizon_mod_sdk::living_world_metadata",
        with: {
            "horizon:mods/log@0.1.0": crate::log,
            "horizon:mods/storage@0.1.0": crate::storage,
            "horizon:mods/server-events@0.1.0":
                crate::server::exports::horizon::mods::server_events,
            "horizon:mods/net-events@0.1.0":
                crate::server::exports::horizon::mods::net_events,
            "horizon:mods/server-reload-events@0.1.0":
                crate::server::exports::horizon::mods::server_reload_events,
            "horizon:mods/living-hooks@0.1.0": crate::living_host_api::horizon::mods::living_hooks,
            "horizon:mods/living-events@0.1.0":
                crate::living_host_api::exports::horizon::mods::living_events,
            "horizon:mods/loot-tables@0.1.0": crate::server::horizon::mods::loot_tables,
            "horizon:mods/entity-attributes@0.1.0": crate::server::horizon::mods::entity_attributes,
            "horizon:mods/fake-player@0.1.0": crate::server::horizon::mods::fake_player,
            "horizon:mods/block-entities@0.1.0": crate::server::horizon::mods::block_entities,
            "horizon:mods/advancements@0.1.0": crate::server::horizon::mods::advancements,
            "horizon:mods/registries-read@0.1.0": crate::server::horizon::mods::registries_read,
            "horizon:mods/bossbars@0.1.0": crate::server::horizon::mods::bossbars,
            "horizon:mods/scoreboard@0.1.0": crate::server::horizon::mods::scoreboard,
            "horizon:mods/teams@0.1.0": crate::server::horizon::mods::teams,
            "horizon:mods/players@0.1.0": crate::server::horizon::mods::players,
            "horizon:mods/server-events@0.1.0/login-decision": crate::server::LoginDecision,
            "horizon:mods/server-events@0.1.0/chunk-coord": crate::server::ChunkCoord,
            "horizon:mods/server-events@0.1.0/loot-edit": crate::server::LootEdit,
            "horizon:mods/server-events@0.1.0/loot-decision": crate::server::LootDecision,
            "horizon:mods/server-events@0.1.0/death-point": crate::server::DeathPoint,
            "horizon:mods/server-events@0.1.0/death-stack": crate::server::DeathStack,
            "horizon:mods/server-events@0.1.0/block-pos": crate::server::BlockPos,
            "horizon:mods/server-events@0.1.0/argument-kind": crate::server::ArgumentKind,
            "horizon:mods/server-events@0.1.0/argument": crate::server::Argument,
            "horizon:mods/server-events@0.1.0/server-command": crate::server::ServerCommand,
            "horizon:mods/server-events@0.1.0/argument-value": crate::server::ArgumentValue,
            "horizon:mods/server-events@0.1.0/registration": crate::server::Registration,
            "horizon:mods/server-events@0.1.0/decision": crate::server::Decision,
            "horizon:mods/server-events@0.1.0/hand": crate::server::exports::horizon::mods::server_events::Hand,
            "horizon:mods/server-events@0.1.0/chat-decision": crate::server::ChatDecision,
            "horizon:mods/server-events@0.1.0/damage-decision": crate::server::DamageDecision,
            "horizon:mods/server-events@0.1.0/command-decision": crate::server::CommandDecision,
            "horizon:mods/server-events@0.1.0/command-source": crate::server::CommandSource,
            "horizon:mods/server-events@0.1.0/command-dispatch": crate::server::CommandDispatch,
            "horizon:mods/server-events@0.1.0/dispatch-decision": crate::server::DispatchDecision,
            "horizon:mods/world@0.1.0": crate::server::horizon::mods::world,
            "horizon:mods/menus@0.1.0": crate::server::horizon::mods::menus,
            "horizon:mods/entities@0.1.0": crate::server::horizon::mods::entities,
            "horizon:mods/energy@0.1.0": crate::server::horizon::mods::energy,
            "horizon:mods/fluids@0.1.0": crate::server::horizon::mods::fluids,
            "horizon:mods/lookup@0.1.0": crate::server::horizon::mods::lookup,
            "horizon:mods/attachment-types@0.1.0": crate::server::horizon::mods::attachment_types,
            "horizon:mods/attachments@0.1.0": crate::server::horizon::mods::attachments,
            "horizon:mods/shared-attachments@0.1.0": crate::server::horizon::mods::shared_attachments,
            "horizon:mods/net@0.1.0": crate::server::horizon::mods::net,
            "horizon:mods/worldgen@0.1.0": crate::server::horizon::mods::worldgen,
            "horizon:mods/server-hooks@0.1.0": crate::server::horizon::mods::server_hooks,
            "horizon:mods/block-watch-ext@0.1.0": crate::server::horizon::mods::block_watch_ext,
            "horizon:mods/channel@0.1.0": crate::server::horizon::mods::channel,
            "horizon:mods/text@0.1.0": crate::server::horizon::mods::text,
        },
    });
}

#[doc(hidden)]
#[macro_export]
macro_rules! __export_server_use_mod_cabi {
    ($ty:ident) => {
        $crate::__export_horizon_mods_server_use_events_0_1_0_cabi!(
            $ty with_types_in $crate::server_use_api::exports::horizon::mods::server_use_events
        );
        $crate::__export_horizon_mods_server_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::server_events
        );
        $crate::__export_horizon_mods_net_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::net_events
        );
        $crate::__export_horizon_mods_server_reload_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::server_reload_events
        );
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __export_living_mod_cabi {
    ($ty:ident) => {
        $crate::__export_horizon_mods_living_events_0_1_0_cabi!(
            $ty with_types_in $crate::living_host_api::exports::horizon::mods::living_events
        );
        $crate::__export_horizon_mods_server_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::server_events
        );
        $crate::__export_horizon_mods_net_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::net_events
        );
        $crate::__export_horizon_mods_server_reload_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::server_reload_events
        );
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __export_wearables_mod_cabi {
    ($ty:ident) => {
        $crate::__export_horizon_mods_server_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::server_events
        );
        $crate::__export_horizon_mods_net_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::net_events
        );
        $crate::__export_horizon_mods_server_reload_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::server_reload_events
        );
        $crate::__export_horizon_mods_server_lifecycle_events_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::server_lifecycle_events
        );
        $crate::__export_horizon_mods_container_server_clicks_0_1_0_cabi!(
            $ty with_types_in $crate::server::exports::horizon::mods::container_server_clicks
        );
    };
}

/// API 90. Implement [`server_player_items::Guest`] and call
/// `server_player_items::export!(MyHooks)` alongside [`export_server_mod!`].
#[cfg(feature = "server-player-items-mod")]
pub mod server_player_items {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-player-items-host",
        pub_export_macro: true,
        export_macro_name: "export_player_items",
        default_bindings_module: "horizon_mod_sdk::server_player_items",
    });
    pub use export_player_items as export;
    pub use exports::horizon::mods::server_player_items::Guest;
}

/// API 95. Implement [`server_mob_lifecycle::Guest`] and call
/// `server_mob_lifecycle::export!(MyHooks)` alongside [`export_server_mod!`].
#[cfg(feature = "server-mob-lifecycle-mod")]
pub mod server_mob_lifecycle {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-mob-lifecycle-host",
        pub_export_macro: true,
        export_macro_name: "export_mob_lifecycle",
        default_bindings_module: "horizon_mod_sdk::server_mob_lifecycle",
    });
    pub use export_mob_lifecycle as export;
    pub use exports::horizon::mods::server_mob_lifecycle::Guest;
}

/// API 97. Implement [`server_player_misc::Guest`] and call
/// `server_player_misc::export!(MyHooks)` alongside [`export_server_mod!`].
/// Requires capability and experimental opt-in `server-player-misc`.
#[cfg(feature = "server-player-misc-mod")]
pub mod server_player_misc {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-player-misc-host",
        pub_export_macro: true,
        export_macro_name: "export_player_misc",
        default_bindings_module: "horizon_mod_sdk::server_player_misc",
    });
    pub use export_player_misc as export;
    pub use exports::horizon::mods::server_player_misc::Guest;
}

/// API 116. Implement [`server_loader_parity_extra::Guest`] and call
/// `server_loader_parity_extra::export!(MyHooks)` alongside [`export_server_mod!`].
/// Requires capability and experimental opt-in `server-loader-parity-extra`.
#[cfg(feature = "server-loader-parity-extra-mod")]
pub mod server_loader_parity_extra {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-loader-parity-extra-host",
        pub_export_macro: true,
        export_macro_name: "export_loader_parity_extra",
        default_bindings_module: "horizon_mod_sdk::server_loader_parity_extra",
    });
    pub use export_loader_parity_extra as export;
    pub use exports::horizon::mods::server_loader_parity_extra::{Guest, RespawnTarget};
}

/// API 121. Implement [`server_block_actions::Guest`] and call
/// `server_block_actions::export!(MyHooks)` alongside [`export_server_mod!`].
/// Requires capability and experimental opt-in `server-block-actions`.
#[cfg(feature = "server-block-actions-mod")]
pub mod server_block_actions {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-block-actions-host",
        pub_export_macro: true,
        export_macro_name: "export_server_block_actions",
        default_bindings_module: "horizon_mod_sdk::server_block_actions",
    });
    pub use export_server_block_actions as export;
    pub use exports::horizon::mods::server_block_actions::{
        Guest, ToolAction, ToolDecision, ToolUse, Trample,
    };
}

/// API 110. Implement [`server_loader_parity::Guest`] and call
/// `server_loader_parity::export!(MyHooks)` alongside [`export_server_mod!`].
/// Requires capability and experimental opt-in `server-loader-parity`.
#[cfg(feature = "server-loader-parity-mod")]
pub mod server_loader_parity {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-loader-parity-host",
        pub_export_macro: true,
        export_macro_name: "export_loader_parity",
        default_bindings_module: "horizon_mod_sdk::server_loader_parity",
    });
    pub use export_loader_parity as export;
    pub use exports::horizon::mods::server_loader_parity::Guest;
}

/// API 99. Implement [`server_entity_travel_attack::Guest`] and call
/// `server_entity_travel_attack::export!(MyHooks)` alongside
/// [`export_server_mod!`]. Requires capability and experimental opt-in
/// `server-entity-travel-attack`.
#[cfg(feature = "server-entity-travel-attack-mod")]
pub mod server_entity_travel_attack {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-entity-travel-attack-host",
        pub_export_macro: true,
        export_macro_name: "export_server_entity_travel_attack",
        default_bindings_module: "horizon_mod_sdk::server_entity_travel_attack",
    });
    pub use export_server_entity_travel_attack as export;
    pub use exports::horizon::mods::server_entity_travel_attack_events::{
        Decision, Guest, TravelDecision,
    };
    pub use horizon::mods::server_entity_travel_attack::{
        EntityConfig, ItemPrototype, VillagerRole, register_item_prototype, register_villager_role,
        subscribe,
    };
}

/// API 68 server-use imports and callback types (`server-use-host` bindings).
/// Capability `server-use` is required for the `server-use` import.
pub mod server_use_api {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-use-host",
        pub_export_macro: true,
        export_macro_name: "__export_server_use_host",
        default_bindings_module: "horizon_mod_sdk::server_use_api",
    });
    pub use exports::horizon::mods::server_use_events::Guest as __Guest;
}
pub use server_use_api::__Guest as __ServerUseEventsGuest;

/// API 68 raw server-use subscriptions, context and decisions.
pub mod server_use {
    pub use crate::server_use_api::exports::horizon::mods::server_use_events::Decision;
    pub use crate::server_use_api::horizon::mods::server_use::{UseContext, subscribe};
}

/// Encodes the full `server-use-mod` world for component metadata. Kept behind
/// a feature so legacy server components don't inherit this world's metadata.
#[cfg(any(feature = "server-use", feature = "server-use-mod"))]
mod server_use_world_metadata {
    wit_bindgen::generate!({
        path: "wit",
        world: "server-use-mod",
        pub_export_macro: false,
        default_bindings_module: "horizon_mod_sdk::server_use_world_metadata",
        with: {
            "horizon:mods/log@0.1.0": crate::log,
            "horizon:mods/storage@0.1.0": crate::storage,
            "horizon:mods/server-events@0.1.0":
                crate::server::exports::horizon::mods::server_events,
            "horizon:mods/net-events@0.1.0":
                crate::server::exports::horizon::mods::net_events,
            "horizon:mods/server-reload-events@0.1.0":
                crate::server::exports::horizon::mods::server_reload_events,
            "horizon:mods/server-use@0.1.0": crate::server_use_api::horizon::mods::server_use,
            "horizon:mods/server-use-events@0.1.0":
                crate::server_use_api::exports::horizon::mods::server_use_events,
            "horizon:mods/loot-tables@0.1.0": crate::server::horizon::mods::loot_tables,
            "horizon:mods/entity-attributes@0.1.0": crate::server::horizon::mods::entity_attributes,
            "horizon:mods/fake-player@0.1.0": crate::server::horizon::mods::fake_player,
            "horizon:mods/block-entities@0.1.0": crate::server::horizon::mods::block_entities,
            "horizon:mods/advancements@0.1.0": crate::server::horizon::mods::advancements,
            "horizon:mods/registries-read@0.1.0": crate::server::horizon::mods::registries_read,
            "horizon:mods/bossbars@0.1.0": crate::server::horizon::mods::bossbars,
            "horizon:mods/scoreboard@0.1.0": crate::server::horizon::mods::scoreboard,
            "horizon:mods/teams@0.1.0": crate::server::horizon::mods::teams,
            "horizon:mods/players@0.1.0": crate::server::horizon::mods::players,
            "horizon:mods/server-events@0.1.0/login-decision": crate::server::LoginDecision,
            "horizon:mods/server-events@0.1.0/chunk-coord": crate::server::ChunkCoord,
            "horizon:mods/server-events@0.1.0/loot-edit": crate::server::LootEdit,
            "horizon:mods/server-events@0.1.0/loot-decision": crate::server::LootDecision,
            "horizon:mods/server-events@0.1.0/death-point": crate::server::DeathPoint,
            "horizon:mods/server-events@0.1.0/death-stack": crate::server::DeathStack,
            "horizon:mods/server-events@0.1.0/block-pos": crate::server::BlockPos,
            "horizon:mods/server-events@0.1.0/argument-kind": crate::server::ArgumentKind,
            "horizon:mods/server-events@0.1.0/argument": crate::server::Argument,
            "horizon:mods/server-events@0.1.0/server-command": crate::server::ServerCommand,
            "horizon:mods/server-events@0.1.0/argument-value": crate::server::ArgumentValue,
            "horizon:mods/server-events@0.1.0/registration": crate::server::Registration,
            "horizon:mods/server-events@0.1.0/decision": crate::server::Decision,
            "horizon:mods/server-events@0.1.0/hand": crate::server::exports::horizon::mods::server_events::Hand,
            "horizon:mods/server-events@0.1.0/chat-decision": crate::server::ChatDecision,
            "horizon:mods/server-events@0.1.0/damage-decision": crate::server::DamageDecision,
            "horizon:mods/server-events@0.1.0/command-decision": crate::server::CommandDecision,
            "horizon:mods/server-events@0.1.0/command-source": crate::server::CommandSource,
            "horizon:mods/server-events@0.1.0/command-dispatch": crate::server::CommandDispatch,
            "horizon:mods/server-events@0.1.0/dispatch-decision": crate::server::DispatchDecision,
            "horizon:mods/world@0.1.0": crate::server::horizon::mods::world,
            "horizon:mods/menus@0.1.0": crate::server::horizon::mods::menus,
            "horizon:mods/entities@0.1.0": crate::server::horizon::mods::entities,
            "horizon:mods/energy@0.1.0": crate::server::horizon::mods::energy,
            "horizon:mods/fluids@0.1.0": crate::server::horizon::mods::fluids,
            "horizon:mods/lookup@0.1.0": crate::server::horizon::mods::lookup,
            "horizon:mods/attachment-types@0.1.0": crate::server::horizon::mods::attachment_types,
            "horizon:mods/attachments@0.1.0": crate::server::horizon::mods::attachments,
            "horizon:mods/shared-attachments@0.1.0": crate::server::horizon::mods::shared_attachments,
            "horizon:mods/net@0.1.0": crate::server::horizon::mods::net,
            "horizon:mods/worldgen@0.1.0": crate::server::horizon::mods::worldgen,
            "horizon:mods/server-hooks@0.1.0": crate::server::horizon::mods::server_hooks,
            "horizon:mods/block-watch-ext@0.1.0": crate::server::horizon::mods::block_watch_ext,
            "horizon:mods/channel@0.1.0": crate::server::horizon::mods::channel,
            "horizon:mods/text@0.1.0": crate::server::horizon::mods::text,
        },
    });
}

#[doc(hidden)]
#[macro_export]
macro_rules! __impl_server_mod_guest {
    ($t:ty, $Export:ident) => {
        impl $crate::server::__EntityAiEventsGuest for $Export {
            fn goal_tick(mob: $crate::server::__EntityAiMob, goal: String, active: bool) -> bool {
                let mob = $crate::server::Entity {
                    id: mob.id,
                    kind: mob.kind,
                    dimension: mob.dimension,
                    x: mob.x,
                    y: mob.y,
                    z: mob.z,
                    yaw: mob.yaw,
                    health: mob.health,
                    max_health: mob.max_health,
                    on_ground: mob.on_ground,
                    target: mob.target,
                    target_player: mob.target_player,
                    scale: mob.scale,
                    data: mob.data,
                    age: mob.age,
                    animation: mob.animation,
                    texture: mob.texture,
                    rider: mob.rider.map(|r| $crate::server::Rider {
                        player: r.player,
                        forward: r.forward,
                        strafe: r.strafe,
                        jumping: r.jumping,
                        sprinting: r.sprinting,
                        yaw: r.yaw,
                        pitch: r.pitch,
                    }),
                };
                let mut keep = false;
                with(|m| keep = $crate::server::ServerMod::goal_tick(m, &mob, &goal, active));
                keep
            }
        }
        impl $crate::server::__ServerLifecycleGuest for $Export {
            fn save_begin() {
                with(|m| m.save_begin())
            }
        }
        impl $crate::server::__ReloadEventsGuest for $Export {
            fn reloaded(version: u64) {
                with(|m| m.reloaded(version))
            }
        }
        impl $crate::server::__NetGuest for $Export {
            fn request(from: String, method: String, data: Vec<u8>) -> Option<Vec<u8>> {
                let mut result = None;
                with(|m| result = m.request(&from, &method, &data));
                result
            }
            fn net_message(from: String, name: String, data: Vec<u8>) {
                with(|m| m.net_message(&from, &name, &data));
            }
        }

        impl $crate::__MessagingEventsGuest for $Export {
            fn message(packet: u64, name: String, data: Vec<u8>) {
                with(|m| $crate::server::ServerMod::messaging_message(m, packet, &name, &data))
            }
            fn outgoing(name: String) -> bool {
                let mut cancel = false;
                with(|m| cancel = $crate::server::ServerMod::messaging_outgoing(m, &name));
                cancel
            }
        }
        $crate::__impl_messaging_ext_server_guest!($t, $Export);
        impl $crate::server::__ContainerServerClicksGuest for $Export {
            fn veto(player: String, container_id: u32, slot: u32, button: u32, mode: i32) -> bool {
                let mut vetoed = false;
                with(|m| {
                    vetoed = m.container_click_veto(&player, container_id, slot, button, mode)
                });
                vetoed
            }
        }
        impl $crate::server::__Guest for $Export {
            fn init() -> Result<Registration, String> {
                let (m, registration) = <$t as ServerMod>::init()?;
                STATE.with(|s| *s.borrow_mut() = Some(m));
                Ok(registration)
            }
            fn tick(tick: u64) {
                with(|m| m.tick(tick))
            }
            fn player_joined(player: Player) {
                with(|m| m.player_joined(&player))
            }
            fn player_left(player: Player) {
                with(|m| m.player_left(&player))
            }
            fn chat(player: Player, text: String) {
                with(|m| m.chat(&player, &text))
            }
            fn command(
                player: Player,
                name: String,
                args: String,
                values: Vec<(String, ArgumentValue)>,
            ) -> Result<Option<String>, String> {
                let mut out = Err("The mod is not running".to_string());
                let args = Args::new(args, values);
                with(|m| out = m.command(&player, &name, &args));
                out
            }
            fn block_neighbour_changed(
                dimension: String,
                pos: BlockPos,
                state: String,
                from: String,
            ) {
                with(|m| m.block_neighbour_changed(&dimension, pos, &state, &from))
            }
            fn block_random_tick(dimension: String, pos: BlockPos, state: String) {
                with(|m| m.block_random_tick(&dimension, pos, &state))
            }
            fn menu_clicked(player: Player, slot: i32, button: i32, mode: i32) {
                with(|m| m.menu_clicked(&player, slot, button, mode))
            }
            fn menu_closed(player: Player) {
                with(|m| m.menu_closed(&player))
            }
            fn block_scheduled_tick(dimension: String, pos: BlockPos, state: String) {
                with(|m| m.block_scheduled_tick(&dimension, pos, &state))
            }
            fn item_used_on_block(
                player: Player,
                item: String,
                pos: BlockPos,
                state: String,
                face: i32,
            ) -> $crate::server::Decision {
                let mut answer = $crate::server::Decision::Allow;
                with(|m| answer = m.item_used_on_block(&player, &item, pos, &state, face));
                answer
            }
            fn item_used(player: Player, item: String) -> $crate::server::Decision {
                let mut answer = $crate::server::Decision::Allow;
                with(|m| answer = m.item_used(&player, &item));
                answer
            }
            fn item_hit_entity(
                player: Player,
                item: String,
                entity_kind: String,
                entity_id: i32,
            ) -> $crate::server::Decision {
                let mut answer = $crate::server::Decision::Allow;
                with(|m| answer = m.item_hit_entity(&player, &item, &entity_kind, entity_id));
                answer
            }
            fn item_use_finished(player: Player, item: String) {
                with(|m| m.item_use_finished(&player, &item));
            }
            fn item_picked_up(player: Player, item: String) -> $crate::server::Decision {
                let mut answer = $crate::server::Decision::Allow;
                with(|m| answer = m.item_picked_up(&player, &item));
                answer
            }
            fn player_damage(
                player: Player,
                attacker: Option<i32>,
                amount: f32,
                damage_type: String,
            ) -> $crate::server::DamageDecision {
                let mut answer = $crate::server::DamageDecision::Allow;
                with(|m| answer = m.player_damage(&player, attacker, amount, &damage_type));
                answer
            }
            fn command_executing(
                player: Option<Player>,
                text: String,
            ) -> $crate::server::CommandDecision {
                let mut answer = $crate::server::CommandDecision::Allow;
                with(|m| answer = m.command_executing(player.as_ref(), &text));
                answer
            }
            fn command_dispatching(
                dispatch: $crate::server::CommandDispatch,
            ) -> $crate::server::DispatchDecision {
                let mut answer = $crate::server::DispatchDecision::Allow;
                with(|m| answer = m.command_dispatching(&dispatch));
                answer
            }
            fn craft_executing(
                player: Player,
                recipe: String,
                grid: Vec<Option<$crate::server::DeathStack>>,
            ) -> $crate::server::Decision {
                let mut answer = $crate::server::Decision::Allow;
                with(|m| answer = m.craft_executing(&player, &recipe, &grid));
                answer
            }
            fn item_dropped(
                player: Player,
                stack: $crate::server::DeathStack,
            ) -> $crate::server::Decision {
                let mut answer = $crate::server::Decision::Allow;
                with(|m| answer = m.item_dropped(&player, &stack));
                answer
            }
            fn entity_died(dimension: String, entity_id: i32, entity_kind: String) {
                with(|m| m.entity_died(&dimension, entity_id, &entity_kind));
            }
            fn shared_changed(
                target: $crate::server::SharedAttachmentTarget,
                key: String,
                writer: String,
            ) {
                with(|m| m.shared_changed(&target, &key, &writer));
            }
            fn chat_sent_filter(player: Player, text: String) -> $crate::server::ChatDecision {
                let mut answer = $crate::server::ChatDecision::Allow;
                with(|m| answer = m.chat_sent_filter(&player, &text));
                answer
            }
            fn block_used(player: Player, pos: BlockPos, state: String, sneaking: bool) -> bool {
                let mut consumed = false;
                with(|m| consumed = m.block_used(&player, pos, &state, sneaking));
                consumed
            }
            fn block_interacted(
                player: Player,
                pos: BlockPos,
                state: String,
                face: i32,
                hit_x: f64,
                hit_y: f64,
                hit_z: f64,
                hand: $crate::server::BehaviourHand,
                item: String,
                sneaking: bool,
            ) -> $crate::server::Decision {
                let mut answer = $crate::server::Decision::Allow;
                with(|m| {
                    answer = m.block_interacted(
                        &player, pos, &state, face, hit_x, hit_y, hit_z, hand, &item, sneaking,
                    )
                });
                answer
            }
            fn block_breaking(
                player: Player,
                pos: BlockPos,
                state: String,
            ) -> $crate::server::Decision {
                let mut answer = $crate::server::Decision::Allow;
                with(|m| answer = m.block_breaking(&player, pos, &state));
                answer
            }
            fn block_placing(
                player: Player,
                pos: BlockPos,
                state: String,
                item: String,
            ) -> $crate::server::Decision {
                let mut answer = $crate::server::Decision::Allow;
                with(|m| answer = m.block_placing(&player, pos, &state, &item));
                answer
            }
            fn player_died(
                player: Player,
                dimension: String,
                at: $crate::server::DeathPoint,
                drops: Vec<$crate::server::DeathStack>,
            ) -> bool {
                let mut claimed = false;
                with(|m| claimed = m.player_died(&player, &dimension, at, &drops));
                claimed
            }
            fn machine_ticked(dimension: String, pos: BlockPos, state: String) {
                with(|m| m.machine_ticked(&dimension, pos, &state))
            }
            fn block_entity_ticked(dimension: String, pos: BlockPos, state: String) {
                with(|m| m.block_entity_ticked(&dimension, pos, &state))
            }
            fn server_tick_start(tick: u64) {
                with(|m| m.server_tick_start(tick))
            }
            fn server_tick_end(tick: u64) {
                with(|m| m.server_tick_end(tick))
            }
            fn player_logging_in(name: String, address: String) -> $crate::server::LoginDecision {
                let mut answer = $crate::server::LoginDecision::Allow;
                with(|m| answer = m.player_logging_in(&name, &address));
                answer
            }
            fn player_changed_dimension(
                player: Player,
                from: String,
                to: String,
                at: $crate::server::DeathPoint,
            ) {
                with(|m| m.player_changed_dimension(&player, &from, &to, at))
            }
            fn chunk_loaded(dimension: String, chunk: $crate::server::ChunkCoord, generated: bool) {
                with(|m| m.chunk_loaded(&dimension, chunk, generated))
            }
            fn chunk_unloaded(dimension: String, chunk: $crate::server::ChunkCoord) {
                with(|m| m.chunk_unloaded(&dimension, chunk))
            }
            fn entity_spawned(
                dimension: String,
                entity_id: i32,
                entity_kind: String,
                loaded_from_disk: bool,
            ) {
                with(|m| m.entity_spawned(&dimension, entity_id, &entity_kind, loaded_from_disk))
            }
            fn entity_untracked(dimension: String, entity_id: i32, entity_kind: String) {
                with(|m| m.entity_untracked(&dimension, entity_id, &entity_kind))
            }
            fn living_damage(
                dimension: String,
                entity_id: i32,
                entity_kind: String,
                attacker: Option<i32>,
                amount: f32,
                damage_type: String,
            ) -> $crate::server::DamageDecision {
                let mut answer = $crate::server::DamageDecision::Allow;
                with(|m| {
                    answer = m.living_damage(
                        &dimension,
                        entity_id,
                        &entity_kind,
                        attacker,
                        amount,
                        &damage_type,
                    )
                });
                answer
            }
            fn living_damaged(
                dimension: String,
                entity_id: i32,
                entity_kind: String,
                attacker: Option<i32>,
                amount: f32,
                damage_type: String,
            ) {
                with(|m| {
                    m.living_damaged(
                        &dimension,
                        entity_id,
                        &entity_kind,
                        attacker,
                        amount,
                        &damage_type,
                    )
                })
            }
            fn entity_loot(
                dimension: String,
                entity_id: i32,
                entity_kind: String,
                drops: Vec<$crate::server::DeathStack>,
            ) -> $crate::server::LootDecision {
                let mut answer = $crate::server::LootDecision::Allow;
                with(|m| answer = m.entity_loot(&dimension, entity_id, &entity_kind, &drops));
                answer
            }
            fn player_respawned(player: Player, dimension: String, at: $crate::server::DeathPoint) {
                with(|m| m.player_respawned(&player, &dimension, at))
            }
            fn before_save() {
                with(|m| m.before_save())
            }
            fn after_save(saved: bool) {
                with(|m| m.after_save(saved))
            }
            fn channel_message(player: Player, name: String, data: Vec<u8>) {
                with(|m| m.channel_message(&player, &name, &data))
            }
            fn block_broken(player: Player, pos: BlockPos, state: String) {
                with(|m| m.block_broken(&player, pos, &state))
            }
            fn block_placed(player: Player, pos: BlockPos, state: String) {
                with(|m| m.block_placed(&player, pos, &state))
            }
        }
    };
}

/// Exports a [`ServerMod`](server::ServerMod) as the component's
/// `server-events` interface, as [`export_mod!`] does for a client mod.
#[macro_export]
macro_rules! export_server_mod {
    (@events world_misc, $export:ident) => {
        #[cfg(target_arch = "wasm32")]
        $crate::server_world_misc::__export_world_misc!($export);
    };
    (@events world_events, $export:ident) => {
        #[cfg(target_arch = "wasm32")]
        $crate::server_world_events::__export_world_events!($export);
    };
    (@events extra_events, $export:ident) => {
        #[cfg(target_arch = "wasm32")]
        $crate::server_extra_events::__export_extra_events!($export);
    };
    (@events player_extra, $export:ident) => {
        #[cfg(target_arch = "wasm32")]
        $crate::server_player_extra::__export_player_extra!($export);
    };
    (@events living_extra, $export:ident) => {
        #[cfg(target_arch = "wasm32")]
        $crate::server_living_extra::__export_living_extra!($export);
    };
    (@events extra_world_events, $export:ident) => {
        #[cfg(target_arch = "wasm32")]
        $crate::server_world_extra::__export_world_extra!($export);
    };
    (@events data_sync, $export:ident) => {
        #[cfg(target_arch = "wasm32")]
        $crate::server_data_sync::__export_data_sync!($export);
    };
    ($t:ty $(, $events:ident)*) => {
        const _: () = {
            use ::std::cell::RefCell;
            use $crate::server::{Args, ArgumentValue, BlockPos, Player, Registration, ServerMod};
            ::std::thread_local! {
                static STATE: RefCell<Option<$t>> = const { RefCell::new(None) };
            }
            fn with(f: impl FnOnce(&mut $t)) {
                STATE.with(|s| {
                    if let Some(m) = s.borrow_mut().as_mut() {
                        f(m)
                    }
                })
            }
            struct Export;
            $crate::__impl_server_mod_guest!($t, Export);
            impl $crate::__ServerBlockTicksEventsGuest for Export {
                fn scheduled(pos: (String, i32, i32, i32), state: String, due: u64) {
                    let (dimension, x, y, z) = pos;
                    let _ = &dimension;
                    let _ = x;
                    with(|m| {
                        m.block_tick_scheduled($crate::server::BlockPos { x, y, z }, &state, due)
                    });
                }
                fn random(dimension: String, x: i32, y: i32, z: i32, state: String) {
                    with(|m| m.block_tick_random(&dimension, x, y, z, &state))
                }
                fn neighbour(
                    dimension: String,
                    x: i32,
                    y: i32,
                    z: i32,
                    state: String,
                    from: String,
                ) {
                    with(|m| m.block_tick_neighbour(&dimension, x, y, z, &state, &from))
                }
                fn ticked(dimension: String, x: i32, y: i32, z: i32, state: String, late: u32) {
                    with(|m| m.block_tick_ticked(&dimension, x, y, z, &state, late))
                }
            }
            impl $crate::server_world_events::Guest for Export {
                fn on_event(
                    dimension: String,
                    event: $crate::server_world_events::WorldEvent,
                ) -> $crate::server_world_events::Decision {
                    let mut result = $crate::server_world_events::Decision::Allow;
                    with(|m| result = m.world_event(&dimension, event));
                    result
                }
            }
            impl $crate::server_world_misc::Guest for Export {
                fn on_event(
                    dimension: String,
                    event: $crate::server_world_misc::MiscEvent,
                ) -> $crate::server_world_misc::Decision {
                    let mut result = $crate::server_world_misc::Decision::Allow;
                    with(|m| result = m.world_misc(&dimension, event));
                    result
                }
            }
            impl $crate::server_extra_events::Guest for Export {
                fn on_event(
                    dimension: String,
                    event: $crate::server_extra_events::ExtraEvent,
                ) -> $crate::server_extra_events::ExtraDecision {
                    let mut result = $crate::server_extra_events::ExtraDecision::Allow;
                    with(|m| result = m.extra_event(&dimension, event));
                    result
                }
            }
            impl $crate::server_player_extra::Guest for Export {
                fn on_event(
                    event: $crate::server_player_extra::PlayerEvent,
                ) -> $crate::server_player_extra::PlayerDecision {
                    let mut result = $crate::server_player_extra::PlayerDecision::Allow;
                    with(|m| result = m.player_event(event));
                    result
                }
            }
            impl $crate::server_living_extra::Guest for Export {
                fn on_event(
                    dimension: String,
                    event: $crate::server_living_extra::LivingExtraEvent,
                ) -> $crate::server_living_extra::LivingExtraDecision {
                    let mut result = $crate::server_living_extra::LivingExtraDecision::Allow;
                    with(|m| result = m.living_extra(&dimension, event));
                    result
                }
            }
            impl $crate::server_world_extra::Guest for Export {
                fn on_event(
                    dimension: String,
                    event: $crate::server_world_extra::ExtraEvent,
                ) -> $crate::server_world_extra::ExtraDecision {
                    let mut result = $crate::server_world_extra::ExtraDecision::Allow;
                    with(|m| result = m.world_extra_event(&dimension, event));
                    result
                }
            }
            impl $crate::server_data_sync::Guest for Export {
                fn on_event(
                    event: $crate::server_data_sync::DataSyncEvent,
                ) -> $crate::server_data_sync::DataSyncDecision {
                    let mut result = $crate::server_data_sync::DataSyncDecision::Allow;
                    with(|m| result = m.data_sync(event));
                    result
                }
            }
            $($crate::export_server_mod!(@events $events, Export);)*
            #[cfg(target_arch = "wasm32")]
            $crate::server::__export_horizon_server_mod!(Export);
            #[cfg(target_arch = "wasm32")]
            $crate::messaging_api::__export_messaging_host!(Export);
            $crate::__export_messaging_ext_guest!(Export);
            #[cfg(target_arch = "wasm32")]
            $crate::server_block_ticks_api::__export_server_block_ticks_host!(Export);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (
                <Export as $crate::server::__Guest>::init,
                <Export as $crate::__ServerBlockTicksEventsGuest>::scheduled,
            );
        };
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __impl_server_state_guest {
    ($t:ty, $Export:ident) => {
        impl $crate::server_state_api::exports::horizon::mods::server_state_events::Guest
            for $Export
        {
            fn advancement_added(
                player: String,
                advancement: String,
                criteria: Vec<String>,
            ) -> bool {
                let mut result = false;
                with(|m| {
                    result = $crate::server::ServerMod::advancement_added(
                        m,
                        &player,
                        &advancement,
                        &criteria,
                    )
                });
                result
            }
            fn team_changed(
                team: $crate::server_state_api::horizon::mods::server_state::Team,
                action: String,
                members: Vec<String>,
                state_changed: bool,
            ) -> bool {
                let mut result = true;
                with(|m| {
                    result = $crate::server::ServerMod::team_changed(
                        m,
                        &team,
                        &action,
                        &members,
                        state_changed,
                    )
                });
                result
            }
            fn score_changed(
                objective: String,
                holder: String,
                owner: Option<String>,
                value: Option<i32>,
            ) {
                with(|m| {
                    $crate::server::ServerMod::score_changed(
                        m,
                        &objective,
                        &holder,
                        owner.as_deref(),
                        value,
                    )
                })
            }
        }
    };
}

/// Exports a [`ServerMod`](server::ServerMod) built against the
/// `server-state-mod` world (capability `server-state`), including its
/// `server-state-events` callbacks.
#[macro_export]
macro_rules! export_server_state_mod {
    ($t:ty) => {
        const _: () = {
            use ::std::cell::RefCell;
            use $crate::server::{Args, ArgumentValue, BlockPos, Player, Registration, ServerMod};
            ::std::thread_local! {
                static STATE: RefCell<Option<$t>> = const { RefCell::new(None) };
            }
            fn with(f: impl FnOnce(&mut $t)) {
                STATE.with(|s| {
                    if let Some(m) = s.borrow_mut().as_mut() {
                        f(m)
                    }
                })
            }
            struct Export;
            $crate::__impl_server_mod_guest!($t, Export);
            $crate::__impl_server_state_guest!($t, Export);

            #[cfg(target_arch = "wasm32")]
            $crate::__export_server_state_mod_cabi!(Export);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = Export;
        };
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __impl_server_use_guest {
    ($t:ty, $Export:ident) => {
        impl $crate::server_use_api::exports::horizon::mods::server_use_events::Guest for $Export {
            fn before_use(
                player: String,
                item: String,
                block: Option<(String, i32, i32, i32)>,
                entity: Option<i32>,
                ctx: $crate::server_use::UseContext,
            ) -> $crate::server_use::Decision {
                let block_ref = block
                    .as_ref()
                    .map(|(state, x, y, z)| (state.as_str(), *x, *y, *z));
                let mut result = $crate::server_use::Decision::Allow;
                with(|m| {
                    result = $crate::server::ServerMod::before_use(
                        m, &player, &item, block_ref, entity, &ctx,
                    );
                });
                result
            }
            fn after_use(player: String, item: String, consumed: bool) {
                with(|m| $crate::server::ServerMod::after_use(m, &player, &item, consumed))
            }
            fn before_attack(
                player: String,
                entity: i32,
                item: String,
            ) -> $crate::server_use::Decision {
                let mut result = $crate::server_use::Decision::Allow;
                with(|m| {
                    result = $crate::server::ServerMod::before_attack(m, &player, entity, &item);
                });
                result
            }
            fn after_interact(player: String, block: (String, i32, i32, i32), changed: bool) {
                let (state, x, y, z) = block;
                with(|m| {
                    $crate::server::ServerMod::after_interact(
                        m,
                        &player,
                        (&state, x, y, z),
                        changed,
                    )
                })
            }
        }
    };
}

/// Exports a [`ServerMod`](server::ServerMod) built against the
/// `server-use-mod` world (capability `server-use`), including its
/// `server-use-events` callbacks.
#[macro_export]
macro_rules! export_server_use_mod {
    ($t:ty) => {
        const _: () = {
            use ::std::cell::RefCell;
            use $crate::server::{Args, ArgumentValue, BlockPos, Player, Registration, ServerMod};
            ::std::thread_local! {
                static STATE: RefCell<Option<$t>> = const { RefCell::new(None) };
            }
            fn with(f: impl FnOnce(&mut $t)) {
                STATE.with(|s| {
                    if let Some(m) = s.borrow_mut().as_mut() {
                        f(m)
                    }
                })
            }
            struct Export;
            $crate::__impl_server_mod_guest!($t, Export);
            $crate::__impl_server_use_guest!($t, Export);

            #[cfg(target_arch = "wasm32")]
            $crate::__export_server_use_mod_cabi!(Export);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = Export;
        };
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __impl_living_guest {
    ($t:ty, $Export:ident) => {
        impl $crate::living_host_api::exports::horizon::mods::living_events::Guest for $Export {
            fn knockback(
                dimension: String,
                entity: i32,
                kind: String,
                attacker: Option<i32>,
                strength: f32,
            ) -> $crate::living::Decision {
                let mut result = $crate::living::Decision::Allow;
                with(|m| {
                    result = $crate::server::ServerMod::knockback(
                        m, &dimension, entity, &kind, attacker, strength,
                    );
                });
                result
            }
            fn falling(
                dimension: String,
                entity: i32,
                kind: String,
                distance: f32,
            ) -> $crate::living::AmountDecision {
                let mut result = $crate::living::AmountDecision::Allow;
                with(|m| {
                    result =
                        $crate::server::ServerMod::falling(m, &dimension, entity, &kind, distance);
                });
                result
            }
            fn healing(
                dimension: String,
                entity: i32,
                kind: String,
                amount: f32,
            ) -> $crate::living::AmountDecision {
                let mut result = $crate::living::AmountDecision::Allow;
                with(|m| {
                    result =
                        $crate::server::ServerMod::healing(m, &dimension, entity, &kind, amount);
                });
                result
            }
            fn breathe(
                dimension: String,
                entity: i32,
                kind: String,
                air: i32,
                max_air: i32,
                drowning: bool,
            ) {
                with(|m| {
                    $crate::server::ServerMod::breathe(
                        m, &dimension, entity, &kind, air, max_air, drowning,
                    )
                })
            }
            fn shield_block(
                dimension: String,
                entity: i32,
                kind: String,
                attacker: Option<i32>,
                blocked: f32,
            ) -> $crate::living::Decision {
                let mut result = $crate::living::Decision::Allow;
                with(|m| {
                    result = $crate::server::ServerMod::shield_block(
                        m, &dimension, entity, &kind, attacker, blocked,
                    );
                });
                result
            }
            fn totem_used(dimension: String, entity: i32, kind: String, item: String) {
                with(|m| $crate::server::ServerMod::totem_used(m, &dimension, entity, &kind, &item))
            }
            fn equipment_changed(
                dimension: String,
                entity: i32,
                kind: String,
                slot: String,
                previous: String,
                current: String,
            ) {
                with(|m| {
                    $crate::server::ServerMod::equipment_changed(
                        m, &dimension, entity, &kind, &slot, &previous, &current,
                    )
                })
            }
            fn mob_effect_changed(
                dimension: String,
                entity: i32,
                kind: String,
                effect: String,
                added: bool,
            ) {
                with(|m| {
                    $crate::server::ServerMod::mob_effect_changed(
                        m, &dimension, entity, &kind, &effect, added,
                    )
                })
            }
            fn critical_hit(
                dimension: String,
                attacker: Option<i32>,
                entity: i32,
                kind: String,
            ) -> $crate::living::Decision {
                let mut result = $crate::living::Decision::Allow;
                with(|m| {
                    result = $crate::server::ServerMod::critical_hit(
                        m, &dimension, attacker, entity, &kind,
                    );
                });
                result
            }
            fn sweep_attack(
                dimension: String,
                attacker: Option<i32>,
                entity: i32,
                kind: String,
            ) -> $crate::living::Decision {
                let mut result = $crate::living::Decision::Allow;
                with(|m| {
                    result = $crate::server::ServerMod::sweep_attack(
                        m, &dimension, attacker, entity, &kind,
                    );
                });
                result
            }
            fn arrow_nocked(player: String, item: String) {
                with(|m| $crate::server::ServerMod::arrow_nocked(m, &player, &item))
            }
            fn arrow_loosed(player: String, item: String, power: f32) {
                with(|m| $crate::server::ServerMod::arrow_loosed(m, &player, &item, power))
            }
            fn projectile_impact(
                dimension: String,
                projectile: i32,
                kind: String,
                hit_entity: Option<i32>,
                hit_block: Option<(i32, i32, i32)>,
            ) -> $crate::living::Decision {
                let mut result = $crate::living::Decision::Allow;
                with(|m| {
                    result = $crate::server::ServerMod::projectile_impact(
                        m, &dimension, projectile, &kind, hit_entity, hit_block,
                    );
                });
                result
            }
            fn target_changed(
                dimension: String,
                entity: i32,
                kind: String,
                previous: Option<i32>,
                to: Option<i32>,
            ) -> $crate::living::Decision {
                let mut result = $crate::living::Decision::Allow;
                with(|m| {
                    result = $crate::server::ServerMod::target_changed(
                        m, &dimension, entity, &kind, previous, to,
                    );
                });
                result
            }
        }
    };
}

/// Exports a [`ServerMod`](server::ServerMod) built against the
/// `living-mod` world (capability `living`), keeping every existing server
/// callback and adding the living-entity combat events.
#[macro_export]
macro_rules! export_living_mod {
    ($t:ty) => {
        const _: () = {
            use ::std::cell::RefCell;
            use $crate::server::{Args, ArgumentValue, BlockPos, Player, Registration, ServerMod};
            ::std::thread_local! {
                static STATE: RefCell<Option<$t>> = const { RefCell::new(None) };
            }
            fn with(f: impl FnOnce(&mut $t)) {
                STATE.with(|s| {
                    if let Some(m) = s.borrow_mut().as_mut() {
                        f(m)
                    }
                })
            }
            struct Export;
            $crate::__impl_server_mod_guest!($t, Export);
            $crate::__impl_living_guest!($t, Export);

            #[cfg(target_arch = "wasm32")]
            $crate::__export_living_mod_cabi!(Export);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = Export;
        };
    };
}

/// Exports a [`ServerMod`](server::ServerMod) built against the
/// `wearables-mod` world (capability `wearables`), keeping every existing
/// server callback and adding the optional `wearables` import.
#[macro_export]
macro_rules! export_wearables_mod {
    ($t:ty) => {
        const _: () = {
            use ::std::cell::RefCell;
            use $crate::server::{Args, ArgumentValue, BlockPos, Player, Registration, ServerMod};
            ::std::thread_local! {
                static STATE: RefCell<Option<$t>> = const { RefCell::new(None) };
            }
            fn with(f: impl FnOnce(&mut $t)) {
                STATE.with(|s| {
                    if let Some(m) = s.borrow_mut().as_mut() {
                        f(m)
                    }
                })
            }
            struct Export;
            $crate::__impl_server_mod_guest!($t, Export);

            #[cfg(target_arch = "wasm32")]
            $crate::__export_wearables_mod_cabi!(Export);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = Export;
        };
    };
}
