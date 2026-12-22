#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Runs, Status, api_level, manifest::componentize};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const MANIFEST: &str = include_str!("../../../fixtures/ports/client-sound-engine/horizon-mod.toml");

fn component(port: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let target = std::path::absolute(target).unwrap();
    let output = Command::new(env!("CARGO"))
        .current_dir(root.join("fixtures/ports").join(port))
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
    let file = format!("port_{}.wasm", port.replace('-', "_"));
    componentize(&fs::read(target.join("wasm32-unknown-unknown/release").join(file)).unwrap())
        .unwrap()
}

fn guest() -> &'static [u8] {
    static WASM: OnceLock<Vec<u8>> = OnceLock::new();
    WASM.get_or_init(|| component("client-sound-engine"))
}

fn load(manifest: &str, wasm: &[u8]) -> Mods {
    let dir = std::env::temp_dir().join(format!(
        "sound100-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("horizon-mod.toml"), manifest).unwrap();
    fs::write(dir.join("mod.wasm"), wasm).unwrap();
    let mods = Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&dir),
        |_| true,
        |_| false,
    );
    fs::remove_dir_all(dir).unwrap();
    mods
}

#[test]
fn load_registers_and_reload_swaps_current_pack_events() {
    let imports = api_level::imports(guest()).unwrap();
    for symbol in [
        "client-sound-engine.bind",
        "client-sound-engine-events.load",
    ] {
        assert!(imports.iter().any(|s| s == symbol));
        assert_eq!(api_level::needed([symbol]).0, 100);
    }
    let mut mods = load(MANIFEST, guest());
    let events = ["minecraft:a".to_owned(), "minecraft:b".to_owned()];
    let first = mods.sound_engine_load(false, events[..1].iter());
    assert_eq!(first.len(), 1);
    assert_eq!(first["demo:ping"], "minecraft:a");
    let next = mods.sound_engine_load(true, events.iter());
    assert_eq!(next.len(), 3);
    assert_eq!(next["minecraft:a"], "minecraft:b");
    assert_eq!(next["minecraft:b"], "minecraft:a");
    assert!(matches!(mods.drain().as_slice(),
        [Output::Chat { text: a, .. }, Output::Chat { text: b, .. }] if a == "load" && b == "reload"));
}

#[test]
fn bindings_are_bounded_per_load() {
    let mut mods = load(MANIFEST, guest());
    let events = ["minecraft:a".to_owned(), "demo:quota".to_owned()];
    let batch = mods.sound_engine_load(false, events.iter());
    assert_eq!(batch.len(), 64);
    assert!(!batch.contains_key("demo:overflow"));
}

#[test]
fn trap_discards_bindings_and_chat() {
    let mut mods = load(MANIFEST, guest());
    let events = ["minecraft:a".to_owned()];
    let active = mods.sound_engine_load(false, events.iter());
    assert_eq!(active["demo:ping"], "minecraft:a");
    mods.drain();
    let trap = ["minecraft:a".to_owned(), "demo:trap".to_owned()];
    assert!(mods.sound_engine_load(true, trap.iter()).is_empty());
    assert!(matches!(mods.drain().as_slice(), [Output::Stopped { .. }]));
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(mods.sound_engine_load(true, events.iter()).is_empty());
}

#[test]
fn binding_import_requires_capability() {
    let denied = format!(
        "{}capabilities = [\"chat\"]\n",
        MANIFEST.split_once("capabilities").unwrap().0
    );
    let mods = load(&denied, guest());
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(reason) if reason.contains("capability client-sound-engine"))
    );
}

#[test]
fn old_render_guest_keeps_its_floor_and_callbacks() {
    let old = component("client-render-events");
    let imports = api_level::imports(&old).unwrap();
    assert_eq!(api_level::needed(imports.iter().map(String::as_str)).0, 91);
    let mut mods = load(
        include_str!("../../../fixtures/ports/client-render-events/horizon-mod.toml"),
        &old,
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(mods.sound_engine_load(false, std::iter::empty()).is_empty());
    assert!(mods.screenshot());
}
