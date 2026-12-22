#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Runs, Status, api_level, manifest::componentize};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const FIXTURE: &str = "fixtures/ports/client-world-events";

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
        let core =
            fs::read(target.join("wasm32-unknown-unknown/release/port_client_world_events.wasm"))
                .unwrap();
        // Re-encode the same guest with the original client world only.
        let (module, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world]
            .exports
            .retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-world-events"))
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

fn load(old: bool, allowed: bool) -> Mods {
    let dir = std::env::temp_dir().join(format!(
        "horizon-world102-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir(&dir).unwrap();
    let manifest = include_str!("../../../fixtures/ports/client-world-events/horizon-mod.toml");
    let manifest = if allowed {
        manifest.to_owned()
    } else {
        format!(
            "{}capabilities = [\"chat\"]\n",
            manifest.split_once("capabilities").unwrap().0
        )
    };
    fs::write(dir.join("horizon-mod.toml"), manifest).unwrap();
    fs::write(dir.join("mod.wasm"), &components()[usize::from(old)]).unwrap();
    let mods = Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&dir),
        |_| true,
        |_| false,
    );
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods
}

fn chat(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .map(|o| match o {
            Output::Chat { text, .. } => text,
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn hotbar_scroll_can_move_veto_and_ignores_bad_slots() {
    let mut mods = load(false, true);
    assert_eq!(mods.hotbar_scroll(0, 1), 3);
    assert_eq!(mods.hotbar_scroll(3, 4), 3);
    assert_eq!(mods.hotbar_scroll(2, 1), 1);
    assert_eq!(chat(&mut mods), ["scroll 0 1", "scroll 3 4", "scroll 2 1"]);
}

#[test]
fn window_resize_reports_the_size() {
    let mut mods = load(false, true);
    mods.window_resize(800, 600);
    assert_eq!(chat(&mut mods), ["size 800x600"]);
}

#[test]
fn chunk_loads_and_unloads_follow_the_resident_columns() {
    let mut mods = load(false, true);
    let mut frame = |dimension: &str, resident: &[(i32, i32)]| {
        let (loaded, unloaded) = mods.client_chunk_changes(dimension, resident.iter().copied());
        mods.client_chunks(&loaded, &unloaded);
        chat(&mut mods)
    };
    assert_eq!(frame("o", &[(0, 0), (1, 0)]), ["load [(0, 0), (1, 0)]"]);
    assert!(frame("o", &[(0, 0), (1, 0)]).is_empty());
    assert_eq!(
        frame("o", &[(1, 0), (2, 0)]),
        ["unload [(0, 0)]", "load [(2, 0)]"]
    );
    assert_eq!(
        frame("n", &[(1, 0)]),
        ["unload [(1, 0), (2, 0)]", "load [(1, 0)]"]
    );
    assert_eq!(frame("n", &[]), ["unload [(1, 0)]"]);
}

#[test]
fn trap_discards_output_and_keeps_the_vanilla_slot() {
    let mut mods = load(false, true);
    assert_eq!(mods.hotbar_scroll(1, 2), 2);
    assert!(matches!(mods.drain().as_slice(), [Output::Stopped { .. }]));
    assert_eq!(mods.hotbar_scroll(0, 1), 1);
    assert!(!mods.wants_client_world_events());
}

#[test]
fn denied_and_legacy_guests_load_without_callbacks() {
    for (old, allowed) in [(false, false), (true, true)] {
        let functions = api_level::imports(&components()[usize::from(old)]).unwrap();
        let floor = api_level::needed(functions.iter().map(String::as_str)).0;
        if old {
            assert!(floor < 102);
        } else {
            assert_eq!(floor, 102);
        }
        let mut mods = load(old, allowed);
        assert!(!mods.wants_client_world_events());
        assert_eq!(mods.hotbar_scroll(0, 1), 1);
        mods.window_resize(1, 1);
        assert_eq!(
            mods.client_chunk_changes("o", [(0, 0)].into_iter()),
            Default::default()
        );
        assert!(mods.drain().is_empty());
        assert_eq!(mods.entries()[0].status, Status::Running);
    }
}

#[test]
fn a_mod_started_mid_world_is_told_the_resident_columns() {
    let mut mods = load(false, true);
    let resident = [(0, 0)];
    let changes = |mods: &mut Mods| mods.client_chunk_changes("o", resident.into_iter()).0;
    assert_eq!(changes(&mut mods), resident);
    assert!(changes(&mut mods).is_empty());
    mods.client_chunks(&resident, &[]);
    assert_eq!(chat(&mut mods), ["load [(0, 0)]"]);
    let dir = std::env::temp_dir().join(format!("horizon-world102-late-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let manifest = include_str!("../../../fixtures/ports/client-world-events/horizon-mod.toml")
        .replace("client_world_events102", "client_world_events102_late");
    fs::write(dir.join("horizon-mod.toml"), manifest).unwrap();
    fs::write(dir.join("mod.wasm"), &components()[0]).unwrap();
    mods.load_into(
        Runs::Client,
        std::slice::from_ref(&dir),
        |_| true,
        |_| false,
    );
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert_eq!(changes(&mut mods), resident);
    mods.client_chunks(&resident, &[]);
    // One load, for the late mod: the first is not replayed.
    assert_eq!(chat(&mut mods), ["load [(0, 0)]"]);
}
