//! docs/api/hook-catalog.json: the Java-mod-hook to Horizon-symbol catalog, checked against the WIT
//! contract and the API registry, and docs/api/hook-catalog.md generated from it. Update the markdown with:
//! `HORIZON_WRITE_DOCS=1 cargo test -p horizon-mods --features pack --test hook_catalog`.
use horizon_mods::api_level::{EVENT_EXPORTS, EVENT_TYPES, FUNCTIONS, LEVEL, level_of};
use serde::Deserialize;
use std::{collections::BTreeSet, fmt::Write, path::Path};
use wit_parser::{Resolve, WorldItem};

const WIT: &str = "crates/horizon-mod-sdk/wit/horizon.wit";
const JSON: &str = "docs/api/hook-catalog.json";
const DOC: &str = "docs/api/hook-catalog.md";
const STATUSES: [&str; 4] = ["supported", "partial", "missing", "engine"];

#[derive(Deserialize)]
struct Catalog {
    schema: u32,
    /// The API level the rows were reconciled against; the registry's `LEVEL` must not have moved past it
    /// without the rows being re-read.
    reviewed_api_level: u32,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    id: String,
    group: String,
    family: String,
    java: Vec<String>,
    symbols: Vec<String>,
    side: String,
    phase: String,
    powers: Vec<String>,
    gates: Vec<String>,
    api_floor: u32,
    status: String,
    limitations: String,
    /// What the host still needs (engine work, missing hook, out of scope). Required unless `supported`.
    residual: String,
    /// A link into docs/ for the contract (path#anchor).
    contract: String,
    /// The fixture directory or file that distinguishes a port from a false positive, if any.
    fixture: Option<String>,
    test: Test,
}

#[derive(Deserialize)]
struct Test {
    /// `verified`: a behavioural test calls the symbol and asserts an outcome; `partial`: some symbols
    /// only; `unverified`: no behavioural evidence for this row; `none`: no test exists.
    state: String,
    /// `path::name` of tests that really run (path from the repo root).
    refs: Vec<String>,
}

fn root() -> std::path::PathBuf {
    let source = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    if source.join(WIT).is_file() {
        return source.to_path_buf();
    }
    let cwd = std::env::current_dir().unwrap();
    cwd.ancestors()
        .find(|dir| dir.join(WIT).is_file())
        .unwrap_or(source)
        .to_path_buf()
}

fn catalog() -> Catalog {
    let text = std::fs::read_to_string(root().join(JSON)).expect(JSON);
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{JSON}: {e}"))
}

/// Every `interface.function` in the contract, and the interfaces some world exports (guest callbacks).
fn contract() -> (BTreeSet<String>, BTreeSet<String>) {
    let mut resolve = Resolve::default();
    let package = resolve.push_file(root().join(WIT)).unwrap();
    let package = &resolve.packages[package];
    let exported: BTreeSet<_> = package
        .worlds
        .values()
        .flat_map(|&w| resolve.worlds[w].exports.values())
        .filter_map(|item| match item {
            WorldItem::Interface { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let (mut all, mut guest) = (BTreeSet::new(), BTreeSet::new());
    for (name, &id) in &package.interfaces {
        for function in resolve.interfaces[id].functions.keys() {
            all.insert(format!("{name}.{function}"));
            if exported.contains(&id) {
                guest.insert(format!("{name}.{function}"));
            }
        }
    }
    (all, guest)
}

fn floor(symbols: &[String]) -> u32 {
    symbols
        .iter()
        .filter_map(|s| level_of(s))
        .max()
        .unwrap_or(0)
}

fn markdown(c: &Catalog) -> String {
    let (all, guest) = contract();
    let imports = all.len() - guest.len();
    let mut out = String::new();
    out.push_str("<!-- Generated from docs/api/hook-catalog.json, the WIT contract and crates/horizon-mods/src/api_level.rs by crates/horizon-mods/tests/hook_catalog.rs; a test fails when this file is out of date. Update it with: HORIZON_WRITE_DOCS=1 cargo test -p horizon-mods --features pack --test hook_catalog -->\n");
    out.push_str("# Java hook to Horizon symbol catalog\n\n");
    writeln!(
        out,
        "Maps {} reusable Java mod hook families to Horizon's WASM API. Reviewed at API level {}; this game serves level {LEVEL} ({imports} host imports and {} guest callbacks in the contract). The rows are source-level classifications; a row counts as **supported** only with a contract link and a behavioural test.\n",
        c.rows.len(),
        c.reviewed_api_level,
        guest.len()
    )
    .unwrap();
    out.push_str("**Status.** supported: a comparable Horizon contract with a behavioural test. partial: narrower operation, side or timing. missing: no general guest contract. engine: a hook alone cannot provide it.\n\n");
    out.push_str("| ID | Java hook | Horizon symbols (API level) | Side · phase | Powers | Gates | API floor | Status | Limits and residual | Fixture · test |\n|---|---|---|---|---|---|---|---|---|---|\n");
    for r in &c.rows {
        let symbols = if r.symbols.is_empty() {
            "none".to_string()
        } else {
            r.symbols
                .iter()
                .map(|s| match level_of(s) {
                    Some(l) => format!("`{s}` ({l})"),
                    None => format!("`{s}`"),
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut limits = r.limitations.replace('|', "\\|");
        if !r.residual.is_empty() {
            write!(limits, " **Residual:** {}", r.residual.replace('|', "\\|")).unwrap();
        }
        let fixture = r
            .fixture
            .as_deref()
            .map_or("none".into(), |f| format!("`{f}`"));
        let test = if r.test.refs.is_empty() {
            r.test.state.clone()
        } else {
            format!(
                "{}: {}",
                r.test.state,
                r.test
                    .refs
                    .iter()
                    .map(|t| format!("`{t}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        writeln!(
            out,
            "| `{}` | {} | {} | {} · {} · {} | {} | {} | {} | {} | {} | {} · {} |",
            r.id,
            r.java.join("; ").replace('|', "\\|"),
            symbols,
            r.group,
            r.side,
            r.phase,
            r.powers.join(", "),
            r.gates.join("; ").replace('|', "\\|"),
            r.api_floor,
            r.status,
            limits,
            fixture,
            test
        )
        .unwrap();
    }
    // Contract symbols no row mentions: where to look for a new mapping.
    let named: BTreeSet<_> = c
        .rows
        .iter()
        .flat_map(|r| r.symbols.iter().cloned())
        .collect();
    let rest: Vec<_> = all.iter().filter(|s| !named.contains(*s)).collect();
    writeln!(out, "\n## Contract symbols in no row ({})\n", rest.len()).unwrap();
    out.push_str("Imports and callbacks the rows do not name; each is a candidate for a new row, not a gap by itself.\n\n");
    let mut by_interface = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    for s in &rest {
        let (i, f) = s.split_once('.').unwrap();
        by_interface.entry(i).or_default().push(f);
    }
    for (i, fs) in by_interface {
        writeln!(
            out,
            "- `{i}`: {}",
            fs.iter()
                .map(|f| format!("`{f}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )
        .unwrap();
    }
    out
}

#[test]
fn the_hook_catalog_is_well_formed() {
    let c = catalog();
    assert_eq!(c.schema, 1);
    let (all, guest) = contract();
    let ids: BTreeSet<_> = c.rows.iter().map(|r| &r.id).collect();
    assert_eq!(ids.len(), c.rows.len(), "duplicate row ids");
    for r in &c.rows {
        let id = &r.id;
        assert!(
            STATUSES.contains(&r.status.as_str()),
            "{id}: status {}",
            r.status
        );
        assert!(
            ["client", "server", "shared"].contains(&r.group.as_str()),
            "{id}: group"
        );
        assert!(
            !r.family.is_empty() && !r.java.is_empty() && !r.side.is_empty() && !r.phase.is_empty(),
            "{id}: empty field"
        );
        assert!(
            !r.powers.is_empty()
                && r.powers
                    .iter()
                    .all(|p| ["observe", "modify", "cancel"].contains(&p.as_str())),
            "{id}: powers"
        );
        assert!(!r.gates.is_empty(), "{id}: gates");
        assert!(!r.limitations.is_empty(), "{id}: limitations");
        for s in &r.symbols {
            assert!(all.contains(s), "{id}: {s} isn't in the WIT contract");
        }
        // A callback with its own level is checked against the registry; any other symbol must be one the registry knows or a callback.
        for s in &r.symbols {
            assert!(
                level_of(s).is_some() || guest.contains(s),
                "{id}: {s} has no API level and isn't a guest callback"
            );
        }
        assert_eq!(
            r.api_floor,
            floor(&r.symbols),
            "{id}: api_floor must equal the newest registered symbol's level"
        );
        assert!(r.api_floor <= LEVEL, "{id}: floor above LEVEL");
        if r.status != "supported" {
            assert!(
                !r.residual.is_empty(),
                "{id}: {} needs the exact host prerequisite or residual behaviour",
                r.status
            );
        }
        if r.status == "missing" && r.symbols.is_empty() {
            assert!(r.test.state == "none", "{id}: a missing row has no test");
        }
        if r.status == "supported" {
            assert!(!r.symbols.is_empty(), "{id}: supported needs symbols");
            assert_eq!(
                r.test.state, "verified",
                "{id}: supported needs a behavioural test"
            );
        }
        let (doc, _) = r.contract.split_once('#').unwrap_or((&r.contract, ""));
        assert!(
            root().join(doc).is_file() || r.status == "missing",
            "{id}: contract {doc} doesn't exist"
        );
        if let Some(f) = &r.fixture {
            assert!(root().join(f).exists(), "{id}: fixture {f} doesn't exist");
        }

        assert!(
            ["verified", "partial", "unverified", "none"].contains(&r.test.state.as_str()),
            "{id}: test state"
        );
        assert_eq!(
            matches!(r.test.state.as_str(), "none" | "unverified"),
            r.test.refs.is_empty(),
            "{id}: test refs and state disagree"
        );

        for t in &r.test.refs {
            let (path, name) = t
                .split_once("::")
                .unwrap_or_else(|| panic!("{id}: test ref {t} isn't path::name"));
            let source = std::fs::read_to_string(root().join(path))
                .unwrap_or_else(|_| panic!("{id}: test file {path} doesn't exist"));
            assert!(source.contains(name), "{id}: {name} isn't in {path}");
        }
    }
    // The registry's own bookkeeping the catalog depends on.
    assert!(c.reviewed_api_level <= LEVEL);
    assert!(
        EVENT_EXPORTS.iter().all(|(n, _)| all.contains(*n))
            && EVENT_TYPES.len() == 55
            && FUNCTIONS.len() > 100
    );
    let entities = c.rows.iter().find(|r| r.id == "server-entities").unwrap();
    assert_eq!(entities.api_floor, 78);
    assert_eq!(floor(&entities.symbols), 78);
    assert_eq!(level_of("block-watch-ext.watch-all-blocks"), Some(70));
}

/// C1 reviews shared rows; the API batches review their own rows.
#[test]
fn the_catalog_baseline_and_reviewed_rows_cover_the_current_api_level() {
    let c = catalog();
    assert_eq!(c.reviewed_api_level, 125);
    assert_eq!(
        LEVEL, 125,
        "API level moved: review the next batch's catalog scope"
    );
    let living = c.rows.iter().find(|r| r.id == "server-living").unwrap();
    assert_eq!(living.api_floor, 88);
    assert_eq!(living.status, "supported");
    assert_eq!(living.test.state, "verified");
    assert!(living.residual.is_empty());
    for symbol in [
        "living-hooks.subscribe",
        "living-events.knockback",
        "living-events.falling",
        "living-events.healing",
        "living-events.breathe",
        "living-events.shield-block",
        "living-events.totem-used",
        "living-events.equipment-changed",
        "living-events.mob-effect-changed",
        "living-events.critical-hit",
        "living-events.sweep-attack",
        "living-events.arrow-nocked",
        "living-events.arrow-loosed",
        "living-events.projectile-impact",
        "living-events.target-changed",
    ] {
        assert!(living.symbols.iter().any(|s| s == symbol), "{symbol}");
        assert_eq!(level_of(symbol), Some(88), "{symbol}");
    }
    assert_eq!(level_of("worldgen-events.new-chunks"), Some(71));
    assert_eq!(level_of("browser-ext.set-layout"), Some(72));
    assert_eq!(level_of("container-server-clicks.veto"), Some(73));
    assert_eq!(level_of("client-fx.spawn-particle"), Some(76));
    assert_eq!(level_of("input.focused"), Some(77));
    assert_eq!(level_of("entity-ai.register-class"), Some(78));
    assert_eq!(level_of("registries-edit.register-id"), Some(79));
    assert_eq!(level_of("registries-edit.clear"), Some(79));
    let entities = c.rows.iter().find(|r| r.id == "server-entities").unwrap();
    assert_eq!(entities.api_floor, 78);
    assert_eq!(entities.status, "supported");
    assert_eq!(entities.test.state, "verified");
    assert_eq!(level_of("wearables.equip"), Some(80));
    assert_eq!(level_of("wearables.synced-slots"), Some(87));
    assert_eq!(level_of("messaging-ext.set-schema-version"), Some(81));
    assert_eq!(level_of("messaging-ext-events.raw"), Some(81));
    assert_eq!(level_of("http.send"), Some(82));
    assert_eq!(level_of("screens.current"), Some(83));
    assert_eq!(level_of("screens.press"), Some(83));
    assert_eq!(level_of("screens.close"), Some(83));
    let screens = c.rows.iter().find(|r| r.id == "client-screens").unwrap();
    assert_eq!(screens.api_floor, 83);
    assert_eq!(screens.status, "supported");
    assert_eq!(screens.test.state, "verified");
    let http = c.rows.iter().find(|r| r.id == "shared-http").unwrap();
    assert_eq!(http.api_floor, 82);
    assert_eq!(http.status, "supported");
    assert_eq!(http.test.state, "verified");
    assert_eq!(level_of("client-render-stages.subscribe"), Some(85));
    assert_eq!(level_of("client-render-stages.set-world-layer"), Some(85));
    assert_eq!(level_of("client-render-stages.set-camera-layer"), Some(85));
    assert_eq!(level_of("client-render-stages-events.frame"), Some(85));
    let hud = c.rows.iter().find(|r| r.id == "client-hud").unwrap();
    assert_eq!(hud.api_floor, 85);
    assert_eq!(hud.status, "supported");
    assert_eq!(hud.test.state, "verified");
    assert!(hud.residual.is_empty());
    for symbol in [
        "client-hud.subscribe",
        "client-hud.set-layer",
        "client-hud-events.frame",
        "client-render-stages.subscribe",
        "client-render-stages.set-world-layer",
        "client-render-stages.set-camera-layer",
        "client-render-stages-events.frame",
    ] {
        assert!(hud.symbols.iter().any(|s| s == symbol), "{symbol}");
    }
    assert_eq!(level_of("client-fx.register-particle-renderer"), Some(84));
    assert_eq!(level_of("client-fx.set-mixer"), Some(84));
    assert_eq!(level_of("worldgen.register"), Some(86));
    assert_eq!(level_of("worldgen.unregister"), Some(86));
    assert_eq!(level_of("worldgen.clear"), Some(86));
    let worldgen = c.rows.iter().find(|r| r.id == "server-worldgen").unwrap();
    assert_eq!(worldgen.api_floor, 86);
    assert_eq!(worldgen.status, "supported");
    assert_eq!(worldgen.test.state, "verified");
    assert!(worldgen.residual.is_empty());
    for symbol in [
        "worldgen.register-feature",
        "worldgen.site-for-chunk",
        "worldgen.register",
        "worldgen.unregister",
        "worldgen.clear",
        "worldgen-events.new-chunks",
        "world.place-structure",
    ] {
        assert!(worldgen.symbols.iter().any(|s| s == symbol), "{symbol}");
    }
    let fx = c.rows.iter().find(|r| r.id == "client-fx").unwrap();
    assert_eq!(fx.api_floor, 84);
    assert_eq!(fx.status, "supported");
    assert_eq!(fx.test.state, "verified");
    assert!(fx.residual.is_empty());
    for symbol in [
        "client-fx.register-particle",
        "client-fx.register-particle-renderer",
        "client-fx.spawn-particle",
        "client-fx.register-sound",
        "client-fx.play-sound",
        "client-fx.set-ambient",
        "client-fx.set-mixer",
    ] {
        assert!(fx.symbols.iter().any(|s| s == symbol), "{symbol}");
    }
    let render = c
        .rows
        .iter()
        .find(|r| r.id == "client-render-engines")
        .unwrap();
    assert_eq!(render.api_floor, 54);
    assert_eq!(render.status, "supported");
    assert_eq!(render.test.state, "verified");
    assert!(render.residual.is_empty());
    assert!(render.test.refs.iter().any(|r| {
        r.ends_with("::api51_and_api54_the_bound_model_and_animation_reach_the_renderer")
    }));
    assert!(render.test.refs.iter().any(|r| r.ends_with(
        "::post_values_reach_the_renderer_blended_and_vanilla_frames_restore_the_game"
    )));
    for (id, level) in [
        ("shared-transfer", 61),
        ("shared-fluids", 62),
        ("shared-attachments", 63),
        ("server-recipes-loot", 64),
        ("server-commands", 65),
        ("client-chat", 66),
        ("client-hud", 85),
        ("shared-messaging", 81),
        ("shared-http", 82),
        ("server-state", 68),
        ("server-use", 68),
        ("server-block-ticks", 68),
        ("server-world-events", 89),
        ("server-world-misc", 96),
        ("server-lifecycle", 69),
        ("server-worldgen", 86),
        ("client-containers", 73),
        ("client-fx", 84),
        ("server-entities", 78),
        ("server-registries", 79),
        ("shared-wearables", 87),
        ("server-living", 88),
        ("server-player-items", 90),
        ("server-extra-events", 101),
        ("server-living-extra", 105),
        ("server-world-extra", 106),
        ("client-render-events", 91),
        ("server-registration-events", 92),
        ("client-render-pipeline", 94),
        ("server-player-misc", 97),
        ("server-loader-parity", 110),
        ("server-loader-parity-extra", 116),
        ("server-data-maps", 120),
        ("server-block-actions", 121),
        ("server-entity-control", 122),
        ("server-container-upgrade", 124),
        ("server-bags", 125),
        ("client-player-state", 98),
        ("server-entity-travel-attack", 99),
        ("client-sound-engine", 100),
        ("server-player-extra", 104),
    ] {
        assert_eq!(c.rows.iter().find(|r| r.id == id).unwrap().api_floor, level);
    }
    let pipeline = c
        .rows
        .iter()
        .find(|r| r.id == "client-render-pipeline")
        .unwrap();
    assert_eq!(pipeline.status, "supported");
    assert_eq!(pipeline.test.state, "verified");
    assert!(pipeline.residual.is_empty());
    for symbol in [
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
        assert!(pipeline.symbols.iter().any(|s| s == symbol), "{symbol}");
        assert_eq!(level_of(symbol), Some(94), "{symbol}");
    }
    assert_eq!(level_of("client-screen-input.on-event"), Some(108));
    let input = c
        .rows
        .iter()
        .find(|r| r.id == "client-screen-input")
        .unwrap();
    assert_eq!(input.api_floor, 108);
    assert_eq!(input.status, "partial");
    assert_eq!(input.test.state, "verified");
}

#[test]
fn server_registration_events_is_partial_with_host_registry_tests_and_engine_residual() {
    let c = catalog();
    let row = c
        .rows
        .iter()
        .find(|r| r.id == "server-registration-events")
        .unwrap();
    assert_eq!(row.api_floor, 92);
    assert_eq!(row.status, "partial");
    assert_eq!(row.test.state, "verified");
    assert_eq!(row.group, "server");
    assert_eq!(row.side, "server");
    assert_eq!(row.gates, ["server-registration-events"]);
    assert_eq!(
        row.fixture.as_deref(),
        Some("fixtures/ports/server-registration-events")
    );
    assert!(row.residual.contains("horizon-world/horizon-client"));
    assert!(row.residual.contains("partial"));
    for symbol in [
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
        assert!(row.symbols.iter().any(|s| s == symbol), "{symbol}");
        assert_eq!(level_of(symbol), Some(92), "{symbol}");
    }
    for reference in &row.test.refs {
        assert!(
            reference.contains("server_registration_events.rs::")
                || reference.contains("manifest.rs::registration_events_")
                || reference.contains("creative.rs::server_creative_tab_contents_"),
            "{reference}"
        );
    }
    assert!(row.test.refs.iter().any(|reference| {
        reference.starts_with("crates/horizon-client/src/game/server_registration_events.rs::")
    }));
    assert!(row.test.refs.iter().any(|r| r.contains(
        "server_registration_events.rs::registration_events_trap_discards_output_and_removes_entries"
    )));
    assert!(row.test.refs.iter().any(|r| r.contains(
        "server_registration_events.rs::registration_events_require_capability_and_old_mod_still_instantiates"
    )));
}

#[test]
fn server_registration_events_is_an_additive_world_for_legacy_components() {
    let (all, _) = contract();
    for symbol in [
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
        assert!(all.contains(symbol), "{symbol}");
    }
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let has = |world: &wit_parser::World, name: &str, imports: bool| {
        let items = if imports {
            &world.imports
        } else {
            &world.exports
        };
        items.values().any(|item| match item {
            WorldItem::Interface { id, .. } => {
                resolve.interfaces[*id].name.as_deref() == Some(name)
            }
            _ => false,
        })
    };
    for name in [
        "horizon-mod",
        "worldgen-mod",
        "horizon-server-mod",
        "registries-edit-mod",
        "entity-ai-mod",
        "server-player-items-mod",
    ] {
        let world = &resolve.worlds[package.worlds[name]];
        assert!(!has(world, "server-registration-events", true), "{name}");
    }
    let world = &resolve.worlds[package.worlds["server-registration-events-mod"]];
    assert!(has(world, "server-registration-events", true));
    let host = &resolve.worlds[package.worlds["server-registration-events-host"]];
    assert!(has(host, "server-registration-events", true));
}

#[test]
fn client_audio_fx_catalog_is_supported_with_renderer_mixer_and_behavioural_coverage() {
    let c = catalog();
    let row = c.rows.iter().find(|r| r.id == "client-audio-fx").unwrap();
    assert_eq!(row.api_floor, 84);
    assert_eq!(row.status, "supported");
    assert_eq!(row.test.state, "verified");
    assert!(row.residual.is_empty());
    for symbol in [
        "world.play-sound",
        "world.spawn-particles",
        "atmosphere.define-effect",
        "audio-mix.current",
        "client-fx.register-particle",
        "client-fx.register-particle-renderer",
        "client-fx.spawn-particle",
        "client-fx.register-sound",
        "client-fx.play-sound",
        "client-fx.set-ambient",
        "client-fx.set-mixer",
    ] {
        assert!(row.symbols.iter().any(|s| s == symbol), "{symbol}");
    }
    for needle in [
        "world_audio_fx_traps_discard_queued_sound_and_particles_and_stop_only_that_mod",
        "world_audio_fx_requires_world_capability_and_old_mods_load",
        "api33_effect_trap_discards_it_capability_is_denied_and_old_mods_load",
        "an_old_client_mod_still_instantiates_without_client_fx",
        "client_fx_requires_the_capability_in_the_manifest",
        "client_fx_trap_discards_queued_work_and_stops_only_its_mod",
        "a_registered_renderer_spawns_with_its_validated_style",
        "mixer_gains_are_bounded_unique_and_replace_atomically",
    ] {
        assert!(
            row.test.refs.iter().any(|r| r.contains(needle)),
            "{needle} missing from client-audio-fx test refs"
        );
    }
}

#[test]
fn client_render_registry_covers_the_level_93_contract() {
    let c = catalog();
    let row = c
        .rows
        .iter()
        .find(|r| r.id == "client-render-registry")
        .unwrap();
    assert_eq!(row.api_floor, 93);
    assert_eq!(row.status, "supported");
    assert!(row.residual.is_empty());
    assert_eq!(row.test.state, "verified");
    assert_eq!(
        row.contract,
        "docs/api/mods-reference.md#client-render-registry"
    );
    assert_eq!(row.gates, ["client-render-registry"]);
    for symbol in [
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
    ] {
        assert!(row.symbols.iter().any(|s| s == symbol), "{symbol}");
        assert_eq!(level_of(symbol), Some(93));
    }
}

#[test]

fn server_state_world_keeps_legacy_shape_and_has_no_boss_bar_subscription() {
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let has = |world: &wit_parser::World, name: &str, imports: bool| {
        let items = if imports {
            &world.imports
        } else {
            &world.exports
        };
        items.values().any(|item| match item {
            WorldItem::Interface { id, .. } => {
                resolve.interfaces[*id].name.as_deref() == Some(name)
            }
            _ => false,
        })
    };
    let legacy = &resolve.worlds[package.worlds["horizon-server-mod"]];
    let extended = &resolve.worlds[package.worlds["server-state-mod"]];
    assert!(!has(legacy, "server-state", true));
    assert!(!has(legacy, "server-state-events", false));
    assert!(has(extended, "server-state", true));
    assert!(has(extended, "server-state-events", false));
    assert_eq!(
        resolve.interfaces[package.interfaces["server-state"]].functions["subscribe"]
            .params
            .len(),
        3
    );
    let row = catalog()
        .rows
        .into_iter()
        .find(|r| r.id == "server-state")
        .unwrap();
    assert!(!row.symbols.iter().any(|s| s.starts_with("bossbars.")));
    assert!(!row.gates.iter().any(|g| g == "bossbars"));
}

#[test]
fn entity_ai_is_an_additive_world_for_legacy_components() {
    let (all, _) = contract();
    for symbol in [
        "entity-ai.register-class",
        "entity-ai.remove-class",
        "entity-ai.set-goals",
        "entity-ai.goals",
        "entity-ai.classes",
        "entity-ai-events.goal-tick",
    ] {
        assert!(all.contains(symbol), "{symbol}");
    }
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let has = |world: &wit_parser::World, name: &str, imports: bool| {
        let items = if imports {
            &world.imports
        } else {
            &world.exports
        };
        items.values().any(|item| match item {
            WorldItem::Interface { id, .. } => {
                resolve.interfaces[*id].name.as_deref() == Some(name)
            }
            _ => false,
        })
    };
    for name in ["horizon-server-mod", "container-server-mod"] {
        let world = &resolve.worlds[package.worlds[name]];
        assert!(!has(world, "entity-ai", true), "{name}");
        assert!(!has(world, "entity-ai-events", false), "{name}");
    }
    let world = &resolve.worlds[package.worlds["entity-ai-mod"]];
    assert!(has(world, "entity-ai", true));
    assert!(has(world, "entity-ai-events", false));
    let host = &resolve.worlds[package.worlds["entity-ai-host"]];
    assert!(has(host, "entity-ai", true));
    assert!(has(host, "entity-ai-events", false));
}

#[test]
fn server_use_is_an_additive_world_for_legacy_components() {
    let (all, _) = contract();
    assert!(all.contains("server-use.subscribe"));
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let world = &resolve.worlds[package.worlds["server-use-mod"]];
    assert!(world.imports.values().any(|item| matches!(item,
        WorldItem::Interface { id, .. } if resolve.interfaces[*id].name.as_deref() == Some("server-use")
    )));
    assert!(world.exports.values().any(|item| matches!(item,
        WorldItem::Interface { id, .. } if resolve.interfaces[*id].name.as_deref() == Some("server-use-events")
    )));
}

#[test]
fn server_block_ticks_are_an_additive_world_for_legacy_components() {
    let (all, _) = contract();
    for symbol in [
        "server-block-ticks.watch",
        "server-block-ticks.reschedule",
        "server-block-ticks-events.scheduled",
        "server-block-ticks-events.random",
        "server-block-ticks-events.neighbour",
        "server-block-ticks-events.ticked",
    ] {
        assert!(all.contains(symbol), "{symbol}");
    }
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let legacy = &resolve.worlds[package.worlds["horizon-server-mod"]];
    let additive = &resolve.worlds[package.worlds["server-block-ticks-mod"]];
    let has = |world: &wit_parser::World, name: &str, imports: bool| {
        let items = if imports {
            &world.imports
        } else {
            &world.exports
        };
        items.values().any(|item| matches!(item,
            WorldItem::Interface { id, .. } if resolve.interfaces[*id].name.as_deref() == Some(name)
        ))
    };
    assert!(!has(legacy, "server-block-ticks", true));
    assert!(!has(legacy, "server-block-ticks-events", false));
    assert!(has(additive, "server-block-ticks", true));
    assert!(has(additive, "server-block-ticks-events", false));
}

#[test]
fn server_use_catalog_has_behavioural_coverage() {
    let c = catalog();
    let row = c.rows.iter().find(|r| r.id == "server-use").unwrap();
    assert_eq!(row.status, "supported");
    assert_eq!(row.test.state, "verified");
    assert!(row.residual.is_empty());
    assert_eq!(row.fixture.as_deref(), Some("fixtures/ports/server-use"));
    for name in [
        "all_callbacks_deliver_exact_arguments_and_decisions",
        "before_use_trap_allows_action_stops_only_that_mod_and_discards_outputs",
        "after_use_trap_stops_only_that_mod_and_discards_outputs",
        "before_attack_trap_allows_action_stops_only_that_mod_and_discards_outputs",
        "after_interact_trap_stops_only_that_mod_and_discards_outputs",
        "missing_server_use_capability_is_refused_at_load",
        "legacy_component_still_instantiates_and_runs_alongside_server_use",
    ] {
        assert!(
            row.test.refs.iter().any(|t| t.contains(name)),
            "missing server-use test ref {name}"
        );
    }
}

#[test]
fn server_block_ticks_catalog_has_behavioural_coverage() {
    let c = catalog();
    let row = c
        .rows
        .iter()
        .find(|r| r.id == "server-block-ticks")
        .unwrap();
    assert_eq!(row.status, "supported");
    assert_eq!(row.test.state, "verified");
    assert!(row.residual.is_empty());
    assert_eq!(
        row.fixture.as_deref(),
        Some("fixtures/ports/server-block-ticks")
    );
    assert!(
        row.test
            .refs
            .iter()
            .any(|t| t.contains("server_block_ticks68.rs::all_four_events"))
    );
    assert!(
        row.test
            .refs
            .iter()
            .any(|t| t.contains("server_block_ticks68.rs::reschedule_shortens"))
    );
}

#[test]
fn server_registries_catalog_covers_reads_edits_and_components() {
    let c = catalog();
    let row = c.rows.iter().find(|r| r.id == "server-registries").unwrap();
    assert_eq!(row.status, "supported");
    assert_eq!(row.test.state, "verified");
    assert_eq!(row.residual, "");
    assert_eq!(row.api_floor, 79);
    for symbol in [
        "registries-read.list-ids",
        "registries-read.tag-contains",
        "registries-read.tag-members",
        "world.give-item-with-components",
        "registries-edit.register-id",
        "registries-edit.unregister-id",
        "registries-edit.set-tag-member",
        "registries-edit.clear",
    ] {
        assert!(row.symbols.iter().any(|s| s == symbol), "{symbol}");
    }
    assert_eq!(row.fixture.as_deref(), Some("fixtures/ports/registries79"));
    assert!(
        row.test
            .refs
            .iter()
            .any(|t| t == "crates/horizon-mods/tests/advancements47/mod.rs::api47_tag_contains")
    );
    assert!(
        row.test
            .refs
            .iter()
            .any(|t| t.ends_with("::api79_registry_edit_adds_removes_and_tags_round_trip"))
    );
}

#[test]
fn registries_edit_is_an_additive_world_for_legacy_components() {
    let (all, _) = contract();
    for symbol in [
        "registries-edit.register-id",
        "registries-edit.unregister-id",
        "registries-edit.set-tag-member",
        "registries-edit.clear",
    ] {
        assert!(all.contains(symbol), "{symbol}");
    }
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let has = |world: &wit_parser::World, name: &str, imports: bool| {
        let items = if imports {
            &world.imports
        } else {
            &world.exports
        };
        items.values().any(|item| match item {
            WorldItem::Interface { id, .. } => {
                resolve.interfaces[*id].name.as_deref() == Some(name)
            }
            _ => false,
        })
    };
    for name in [
        "horizon-server-mod",
        "horizon-mod",
        "worldgen-mod",
        "entity-ai-mod",
        "container-server-mod",
    ] {
        let world = &resolve.worlds[package.worlds[name]];
        assert!(!has(world, "registries-edit", true), "{name}");
    }
    let world = &resolve.worlds[package.worlds["registries-edit-mod"]];
    assert!(has(world, "registries-edit", true));
    let host = &resolve.worlds[package.worlds["registries-edit-host"]];
    assert!(has(host, "registries-edit", true));
}

#[test]
fn server_blocks_supported_with_wired_placing_cancellation() {
    let c = catalog();
    let row = c.rows.iter().find(|r| r.id == "server-blocks").unwrap();
    assert_eq!(row.status, "supported");
    assert!(row.limitations.contains("before the placement commits"));
    assert!(row.limitations.contains("HORIZON_TEST_RESOURCES"));
    assert!(row.residual.is_empty());
    assert!(row.test.refs.iter().any(|t| t == "crates/horizon-mods/tests/behaviour/mod.rs::api29_break_place_filters_cancellation_and_independent_budgets"));
    assert!(row.test.refs.iter().any(|t| t == "crates/horizon-mods/tests/gap_world.rs::cancelled_placing_sends_no_block_placed_but_allowed_does"));
    assert!(row
        .test
        .refs
        .iter()
        .any(|t| t == "crates/horizon-mods/tests/gap_world.rs::a_trapped_placing_veto_is_discarded_and_the_mod_stops"));
    assert!(row
        .test
        .refs
        .iter()
        .any(|t| t == "crates/horizon-mods/tests/sandbox.rs::api29_placing_never_reaches_a_level25_server_without_the_hook"));
    assert!(row
        .test
        .refs
        .iter()
        .any(|t| t == "crates/horizon-mods/tests/fixture_shared.rs::placement_denied_by_the_config_leaves_breaking_working"));
}

#[test]
fn client_containers_is_supported_with_lan_click_coverage() {
    let c = catalog();
    let row = c.rows.iter().find(|r| r.id == "client-containers").unwrap();
    assert_eq!(row.status, "supported");
    assert_eq!(row.test.state, "verified");
    assert!(row.residual.is_empty());
    assert_eq!(row.fixture.as_deref(), Some("fixtures/ports/container73"));
    assert!(row.test.refs.iter().any(|r| r == "crates/horizon-mods/tests/sandbox.rs::server_container_veto_refuses_and_old_mods_click"));
    assert!(row.test.refs.iter().any(|r| r == "crates/horizon-client/src/game/lan_actions.rs::a_lan_container_click_veto_keeps_items_and_resends_the_authoritative_menu"));
}

#[test]
fn the_hook_catalog_doc_is_up_to_date() {
    let path = root().join(DOC);
    let want = markdown(&catalog());
    if std::env::var_os("HORIZON_WRITE_DOCS").is_some() {
        std::fs::write(&path, &want).unwrap();
    }
    let have = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        have == want,
        "{DOC} is out of date: HORIZON_WRITE_DOCS=1 cargo test -p horizon-mods --features pack --test hook_catalog"
    );
}

#[test]
fn messaging_is_an_additive_world_for_legacy_components() {
    let root = root();
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root.join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    fn has_interface<'a>(
        resolve: &Resolve,
        items: impl IntoIterator<Item = (&'a wit_parser::WorldKey, &'a WorldItem)>,
        name: &str,
    ) -> bool {
        items.into_iter().any(|(_, item)| match item {
            WorldItem::Interface { id, .. } => resolve.interfaces[*id]
                .name
                .as_deref()
                .is_some_and(|n| n == name || n.ends_with(&format!("/{name}"))),
            _ => false,
        })
    }
    for name in [
        "horizon-mod",
        "horizon-ui-mod",
        "horizon-server-mod",
        "horizon-browser-mod",
        "audio-mod",
    ] {
        let world = &resolve.worlds[package.worlds[name]];
        assert!(!has_interface(&resolve, world.imports.iter(), "messaging"));
        assert!(!has_interface(
            &resolve,
            world.exports.iter(),
            "messaging-events"
        ));
        assert!(!has_interface(
            &resolve,
            world.imports.iter(),
            "messaging-ext"
        ));
        assert!(!has_interface(
            &resolve,
            world.exports.iter(),
            "messaging-ext-events"
        ));
    }
    let world = &resolve.worlds[package.worlds["messaging-host"]];
    assert!(has_interface(&resolve, world.imports.iter(), "messaging"));
    assert!(has_interface(
        &resolve,
        world.exports.iter(),
        "messaging-events"
    ));
    let world = &resolve.worlds[package.worlds["messaging-ext-host"]];
    assert!(has_interface(
        &resolve,
        world.imports.iter(),
        "messaging-ext"
    ));
    assert!(has_interface(
        &resolve,
        world.exports.iter(),
        "messaging-ext-events"
    ));
    for name in ["messaging-ext-client-mod", "messaging-ext-server-mod"] {
        let world = &resolve.worlds[package.worlds[name]];
        assert!(has_interface(
            &resolve,
            world.imports.iter(),
            "messaging-ext"
        ));
        assert!(has_interface(
            &resolve,
            world.exports.iter(),
            "messaging-ext-events"
        ));
    }
}

#[test]
fn http_chunks_use_a_new_optional_export_world() {
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let old_events = &resolve.interfaces[package.interfaces["http-events"]];
    assert_eq!(
        old_events
            .functions
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["response"]
    );
    let world = &resolve.worlds[package.worlds["http-chunk-host"]];
    assert!(world.exports.values().any(|item| match item {
        WorldItem::Interface { id, .. } =>
            resolve.interfaces[*id].name.as_deref() == Some("http-chunk-events"),
        _ => false,
    }));
}

#[test]
fn server_player_misc_is_supported_with_behavioral_coverage() {
    let c = catalog();
    let row = c.rows.iter().find(|r| r.id == "server-player-misc").unwrap();
    assert_eq!(row.api_floor, 97);
    assert_eq!(row.status, "supported");
    assert_eq!(row.test.state, "verified");
    assert!(row.residual.is_empty());
    for symbol in [
        "server-player-misc.permissions-changed",
        "server-player-misc.phantom-spawn",
        "server-player-misc.item-attribute-modifier",
        "server-player-misc.destroy-item",
        "server-player-misc.flyable-fall",
        "server-player-misc.xp-change",
        "server-player-misc.client-information-updated",
        "server-player-misc.negotiation",
        "server-player-misc.custom-click-action",
        "server-player-misc.respawn-position",
        "server-player-misc.brewed-potion",
        "server-player-misc.enchanted-loot",
        "server-player-misc.enchantment-level",
    ] {
        assert!(row.symbols.iter().any(|s| s == symbol), "{symbol}");
        assert_eq!(level_of(symbol), Some(97), "{symbol}");
    }
    assert_eq!(row.fixture.as_deref(), Some("fixtures/ports/server-player-misc"));
    for name in [
        "permissions_phantom_destroy_and_respawn_can_veto",
        "modifiers_replace_values_and_ignore_invalid_answers",
        "observations_deliver_payloads_in_order",
        "trap_discards_outputs_and_stops_only_that_mod",
        "denied_and_legacy_mods_load_without_callbacks",
        "missing_server_player_misc_capability_is_refused_at_load",
        "denied_component_with_export_stays_silent_and_running",
    ] {
        assert!(
            row.test.refs.iter().any(|t| t.contains(name)),
            "missing server-player-misc test ref {name}"
        );
    }
}

#[test]
fn server_player_misc_is_an_additive_world_for_legacy_components() {
    let (all, _) = contract();
    for symbol in [
        "server-player-misc.permissions-changed",
        "server-player-misc.phantom-spawn",
        "server-player-misc.item-attribute-modifier",
        "server-player-misc.destroy-item",
        "server-player-misc.flyable-fall",
        "server-player-misc.xp-change",
        "server-player-misc.client-information-updated",
        "server-player-misc.negotiation",
        "server-player-misc.custom-click-action",
        "server-player-misc.respawn-position",
        "server-player-misc.brewed-potion",
        "server-player-misc.enchanted-loot",
        "server-player-misc.enchantment-level",
    ] {
        assert!(all.contains(symbol), "{symbol}");
    }
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let has = |world: &wit_parser::World, name: &str, imports: bool| {
        let items = if imports {
            &world.imports
        } else {
            &world.exports
        };
        items.values().any(|item| match item {
            WorldItem::Interface { id, .. } => {
                resolve.interfaces[*id].name.as_deref() == Some(name)
            }
            _ => false,
        })
    };
    for name in [
        "horizon-server-mod",
        "horizon-mod",
        "worldgen-mod",
        "entity-ai-mod",
        "container-server-mod",
        "server-player-items-mod",
        "living-mod",
    ] {
        let world = &resolve.worlds[package.worlds[name]];
        assert!(!has(world, "server-player-misc", true), "{name}");
        assert!(!has(world, "server-player-misc", false), "{name}");
    }
    let world = &resolve.worlds[package.worlds["server-player-misc-mod"]];
    assert!(has(world, "server-player-misc", false));
    assert!(!has(world, "server-player-misc", true));
    let host = &resolve.worlds[package.worlds["server-player-misc-host"]];
    assert!(has(host, "server-player-misc", false));
}

#[test]
fn server_data_sync_is_partial_with_host_and_engine_coverage() {
    let c = catalog();
    let row = c
        .rows
        .iter()
        .find(|r| r.id == "server-data-sync")
        .unwrap();
    assert_eq!(row.api_floor, 109);
    assert_eq!(row.status, "partial");
    assert_eq!(row.test.state, "verified");
    assert_eq!(row.group, "server");
    assert_eq!(row.side, "server");
    assert_eq!(row.gates, ["server-data-sync"]);
    assert_eq!(
        row.fixture.as_deref(),
        Some("fixtures/ports/server-data-sync")
    );
    assert!(row.residual.contains("engine"));
    for symbol in [
        "server-data-sync.subscribe",
        "server-data-sync-hooks.on-event",
        "server-data-sync-hooks.data-sync-event",
        "server-data-sync-hooks.data-sync-decision",
        "server-data-sync-hooks.data-map-type",
    ] {
        // Rows list callable functions only; the types just need their level.
        let is_type = symbol.contains(".data-");
        assert!(is_type || row.symbols.iter().any(|s| s == symbol), "{symbol}");
        assert_eq!(level_of(symbol), Some(109), "{symbol}");
    }
    for name in [
        "data_sync_events_deliver_payloads_and_apply_only_valid_decisions",
        "observation_and_modify_budgets_are_per_player_and_refuse_on_overrun",
        "data_sync_trap_discards_broadcast_and_stops_guest",
        "data_sync_import_requires_capability",
        "old_server_without_data_sync_hooks_still_runs",
        "data_sync_engine_call_sites_deliver_and_decorate",
        "api109_server_data_sync_has_an_additive_level",
        "server_data_sync_is_an_experimental_server_capability",
    ] {
        assert!(
            row.test.refs.iter().any(|t| t.contains(name)),
            "missing server-data-sync test ref {name}"
        );
    }
}

#[test]
fn server_data_sync_is_an_additive_world_for_legacy_components() {
    let (all, _) = contract();
    for symbol in [
        "server-data-sync.subscribe",
        "server-data-sync-hooks.on-event",
    ] {
        assert!(all.contains(symbol), "{symbol}");
    }
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let has = |world: &wit_parser::World, name: &str, imports: bool| {
        let items = if imports {
            &world.imports
        } else {
            &world.exports
        };
        items.values().any(|item| match item {
            WorldItem::Interface { id, .. } => {
                resolve.interfaces[*id].name.as_deref() == Some(name)
            }
            _ => false,
        })
    };
    for name in [
        "horizon-server-mod",
        "horizon-mod",
        "server-world-extra-mod",
        "server-player-extra-mod",
    ] {
        let world = &resolve.worlds[package.worlds[name]];
        assert!(!has(world, "server-data-sync", true), "{name}");
        assert!(!has(world, "server-data-sync-hooks", false), "{name}");
    }
    let world = &resolve.worlds[package.worlds["server-data-sync-mod"]];
    assert!(has(world, "server-data-sync", true));
    assert!(has(world, "server-data-sync-hooks", false));
    let host = &resolve.worlds[package.worlds["server-data-sync-host"]];
    assert!(has(host, "server-data-sync", true));
    assert!(has(host, "server-data-sync-hooks", false));
}

#[test]
fn server_player_extra_is_partial_with_host_and_engine_coverage() {
    let c = catalog();
    let row = c
        .rows
        .iter()
        .find(|r| r.id == "server-player-extra")
        .unwrap();
    assert_eq!(row.api_floor, 104);
    assert_eq!(row.status, "partial");
    assert_eq!(row.test.state, "verified");
    assert_eq!(row.group, "server");
    assert_eq!(row.side, "server");
    assert_eq!(row.gates, ["server-player-extra"]);
    assert_eq!(
        row.fixture.as_deref(),
        Some("fixtures/ports/server-player-extra")
    );
    assert!(row.residual.contains("engine"));
    for symbol in [
        "server-player-extra.subscribe",
        "server-player-extra-hooks.on-event",
    ] {
        assert!(row.symbols.iter().any(|s| s == symbol), "{symbol}");
        assert_eq!(level_of(symbol), Some(104), "{symbol}");
    }
    for name in [
        "player_events_deliver_payloads_and_apply_only_valid_decisions",
        "observation_budget_overrun_skips_and_keeps_veto_budget_separate",
        "xp_budget_overrun_refuses_and_observations_still_skip",
        "trap_discards_broadcast_and_stops_guest",
        "player_extra_import_requires_capability",
        "old_server_without_player_extra_hooks_still_runs",
        "player_extra_engine_call_sites_deliver_and_veto",
        "api104_server_player_extra_has_an_additive_level",
        "player_extra_is_an_experimental_server_capability",
    ] {
        assert!(
            row.test.refs.iter().any(|t| t.contains(name)),
            "missing server-player-extra test ref {name}"
        );
    }
}

#[test]
fn server_player_extra_is_an_additive_world_for_legacy_components() {
    let (all, _) = contract();
    for symbol in [
        "server-player-extra.subscribe",
        "server-player-extra-hooks.on-event",
    ] {
        assert!(all.contains(symbol), "{symbol}");
    }
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve
        .push_dir(root().join("crates/horizon-mod-sdk/wit"))
        .unwrap();
    let package = &resolve.packages[pkg];
    let has = |world: &wit_parser::World, name: &str, imports: bool| {
        let items = if imports {
            &world.imports
        } else {
            &world.exports
        };
        items.values().any(|item| match item {
            WorldItem::Interface { id, .. } => {
                resolve.interfaces[*id].name.as_deref() == Some(name)
            }
            _ => false,
        })
    };
    for name in [
        "horizon-server-mod",
        "horizon-mod",
        "living-mod",
        "server-extra-events-mod",
    ] {
        let world = &resolve.worlds[package.worlds[name]];
        assert!(!has(world, "server-player-extra", true), "{name}");
        assert!(!has(world, "server-player-extra", false), "{name}");
    }
    let world = &resolve.worlds[package.worlds["server-player-extra-mod"]];
    assert!(has(world, "server-player-extra", true));
    assert!(has(world, "server-player-extra-hooks", false));
    let host = &resolve.worlds[package.worlds["server-player-extra-host"]];
    assert!(has(host, "server-player-extra", true));
    assert!(has(host, "server-player-extra-hooks", false));
}
