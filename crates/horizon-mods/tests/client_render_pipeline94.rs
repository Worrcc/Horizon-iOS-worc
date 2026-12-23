#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Runs, Status, api_level, manifest::componentize};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const FIXTURE: &str = "fixtures/ports/client-render-pipeline";

fn components() -> &'static [Vec<u8>; 2] {
    static BUILT: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    BUILT.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join("target"));
        let target = std::path::absolute(target).unwrap();
        let output = Command::new(env!("CARGO"))
            .current_dir(root.join(FIXTURE))
            .env("CARGO_TARGET_DIR", &target)
            .args([
                "build",
                "--offline",
                "--release",
                "--target",
                "wasm32-unknown-unknown",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let core = fs::read(
            target.join("wasm32-unknown-unknown/release/port_client_render_pipeline.wasm"),
        )
        .unwrap();
        // Re-encode the same guest with the original client world only.
        let (module, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world]
            .exports
            .retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-render-pipeline"))
            });
        let mut old = module.unwrap();
        wit_component::embed_component_metadata(
            &mut old,
            &metadata.resolve,
            metadata.world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        [componentize(&core).unwrap(), componentize(&old).unwrap()]
    })
}

fn load_pair(old: bool, allowed: bool) -> Mods {
    load_many(old, allowed, 1)
}

fn load_many(old: bool, allowed: bool, count: usize) -> Mods {
    let dir = std::env::temp_dir().join(format!(
        "horizon-pipeline94-{}-{:?}-{count}-{}-{}",
        std::process::id(),
        std::thread::current().id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        old
    ));
    fs::create_dir_all(&dir).unwrap();
    let base = include_str!("../../../fixtures/ports/client-render-pipeline/horizon-mod.toml");
    let manifest = if allowed {
        base.to_owned()
    } else {
        format!(
            "{}capabilities = [\"chat\"]\n",
            base.split_once("capabilities").unwrap().0
        )
    };
    let mut paths = Vec::new();
    for i in 0..count {
        let path = dir.join(format!("mod{i}"));
        fs::create_dir(&path).unwrap();
        let manifest = if allowed && count > 1 {
            manifest.replace(
                "client_render_pipeline94",
                &format!("client_render_pipeline94_{i}"),
            )
        } else {
            manifest.clone()
        };
        fs::write(path.join("horizon-mod.toml"), manifest).unwrap();
        fs::write(path.join("mod.wasm"), &components()[usize::from(old)]).unwrap();
        paths.push(path);
    }
    let mods = Mods::load_for(Runs::Client, &paths, |_| true, |_| false);
    fs::remove_dir_all(dir).unwrap();
    for entry in mods.entries() {
        assert_eq!(entry.status, Status::Running);
    }
    mods
}

fn chat_lines(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .map(|o| match o {
            Output::Chat { text, .. } => text,
            other => panic!("unexpected {other:?}"),
        })
        .collect()
}

#[test]
fn pipeline_frame_veto_stops_before_the_next_stage() {
    let mut mods = load_pair(false, true);
    assert_eq!(mods.pipeline_frame(640, 480), None);
    assert_eq!(chat_lines(&mut mods), ["graph 640 480"]);
    assert_eq!(mods.pipeline_frame(320, 240), None);
    assert_eq!(
        chat_lines(&mut mods),
        ["graph 320 240", "target main 320 240"]
    );
    assert_eq!(mods.pipeline_frame(800, 600), Some([1., 2., 1600., 300.]));
    assert_eq!(
        chat_lines(&mut mods),
        [
            "graph 800 600",
            "target main 800 600",
            "viewport 0 0 800 600"
        ]
    );
}

#[test]
fn pipeline_callbacks_observe_and_modify_in_load_order() {
    let mut mods = load_many(false, true, 2);
    assert!(mods.wants_render_pipeline());

    assert!(!mods.pipeline_frame_graph_setup(800, 600));
    assert!(mods.pipeline_frame_graph_setup(640, 480));
    // A veto ends dispatch: only the first of the two mods heard it.
    assert_eq!(
        chat_lines(&mut mods),
        ["graph 800 600", "graph 800 600", "graph 640 480"]
    );

    // Each mod's valid replacement feeds the next; invalid ones keep the value.
    assert_eq!(
        mods.pipeline_viewport(10.0, 20.0, 100.0, 50.0),
        (12.0, 24.0, 400.0, 12.5)
    );
    assert_eq!(
        chat_lines(&mut mods),
        ["viewport 10 20 100 50", "viewport 11 22 200 25",]
    );
    assert_eq!(
        mods.pipeline_viewport(5.0, 6.0, 1024.0, 20.0),
        (5.0, 6.0, 1024.0, 20.0)
    );
    let invalid = chat_lines(&mut mods);
    assert_eq!(invalid.len(), 2);
    assert!(invalid.iter().all(|l| l.starts_with("viewport ")));

    assert!(!mods.pipeline_picture_in_picture("player", 16.0, 32.0));
    assert!(mods.pipeline_picture_in_picture("banner", 20.0, 40.0));
    assert_eq!(
        chat_lines(&mut mods),
        ["pip player 16 32", "pip player 16 32", "pip banner 20 40",]
    );

    // Geometry counts only shrink, never grow past the submitted count.
    assert_eq!(mods.pipeline_custom_geometry_submit("debug-lines", 100), 25);
    assert_eq!(mods.pipeline_custom_geometry_submit("entities", 100), 100);
    let geometry = chat_lines(&mut mods);
    assert_eq!(
        geometry,
        [
            "geometry debug-lines 100",
            "geometry debug-lines 50",
            "geometry entities 100",
            "geometry entities 100",
        ]
    );

    assert_eq!(mods.pipeline_section_geometry(1, 0, 3, 80), 0);
    assert_eq!(mods.pipeline_section_geometry(1, 2, 3, 80), 64);
    let sections = chat_lines(&mut mods);
    assert_eq!(sections.len(), 3);
    assert!(sections[0].starts_with("section 1 0 3 80"));
    assert!(sections[2].starts_with("section 1 2 3 64"));
}

#[test]
fn pipeline_vetoes_target_reload_command_and_hand_hooks() {
    let mut mods = load_pair(false, true);

    assert!(mods.pipeline_debug_renderer("water-levels"));
    assert!(!mods.pipeline_debug_renderer("collision-boxes"));
    assert!(mods.pipeline_main_render_target("shadow", 1280, 720));
    assert!(!mods.pipeline_main_render_target("main", 1280, 720));
    assert_eq!(
        chat_lines(&mut mods),
        [
            "debug water-levels",
            "debug collision-boxes",
            "target shadow 1280 720",
            "target main 1280 720",
        ]
    );

    // The engine's completed-reload path reaches the listener with its version.
    mods.resources_reloaded();
    assert_eq!(chat_lines(&mut mods), ["reload 1 client-resources"]);
    mods.pipeline_client_reload_listener(3, "data");
    assert_eq!(chat_lines(&mut mods), ["reload 3 data"]);

    assert!(mods.pipeline_client_command("blocked", "now"));
    assert!(!mods.pipeline_client_command("allowed", ""));
    assert_eq!(
        chat_lines(&mut mods),
        ["command blocked now", "command allowed "]
    );

    assert!(mods.pipeline_hand_render(true, "", true));
    assert!(!mods.pipeline_hand_render(false, "minecraft:diamond", false));
    assert_eq!(
        chat_lines(&mut mods),
        ["hand true  true", "hand false minecraft:diamond false",]
    );
}

#[test]
fn trap_discards_outputs_and_keeps_the_original_decision() {
    let mut mods = load_pair(false, true);
    assert_eq!(
        mods.pipeline_viewport(999.0, 5.0, 100.0, 50.0),
        (999.0, 5.0, 100.0, 50.0)
    );
    let drained = mods.drain();
    assert!(
        matches!(drained.as_slice(), [Output::Stopped { .. }]),
        "{drained:?}"
    );
    assert!(!mods.wants_render_pipeline());
    assert!(!mods.pipeline_debug_renderer("water-levels"));
    assert_eq!(mods.pipeline_custom_geometry_submit("entities", 40), 40);
    assert!(mods.drain().is_empty());

    let mut mods = load_pair(false, true);
    assert!(!mods.pipeline_hand_render(false, "minecraft:trap", false));
    let drained = mods.drain();
    assert!(
        matches!(drained.as_slice(), [Output::Stopped { .. }]),
        "{drained:?}"
    );
    assert_ne!(mods.entries()[0].status, Status::Running);
}

#[test]
fn denied_and_legacy_guests_load_without_callbacks() {
    for (old, allowed) in [(false, false), (true, true)] {
        let functions = api_level::imports(&components()[usize::from(old)]).unwrap();
        let floor = api_level::needed(functions.iter().map(String::as_str)).0;
        if old {
            assert!(floor < 94);
        } else {
            assert_eq!(floor, 94);
        }
        let mut mods = load_pair(old, allowed);
        assert!(!mods.wants_render_pipeline());
        assert!(!mods.pipeline_frame_graph_setup(640, 480));
        assert!(!mods.pipeline_debug_renderer("water-levels"));
        assert!(!mods.pipeline_picture_in_picture("banner", 20.0, 40.0));
        assert_eq!(
            mods.pipeline_custom_geometry_submit("debug-lines", 100),
            100
        );
        assert!(!mods.pipeline_main_render_target("shadow", 1280, 720));
        assert_eq!(mods.pipeline_section_geometry(1, 0, 3, 80), 80);
        mods.pipeline_client_reload_listener(2, "client-resources");
        assert!(!mods.pipeline_client_command("blocked", "now"));
        assert!(!mods.pipeline_hand_render(true, "", true));
        assert_eq!(
            mods.pipeline_viewport(10.0, 20.0, 100.0, 50.0),
            (10.0, 20.0, 100.0, 50.0)
        );
        assert!(mods.drain().is_empty());
    }
}
