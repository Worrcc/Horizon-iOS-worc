//! API 110: the server-loader-parity export through the server runtime.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Package, Runs, Status, api_level, manifest::componentize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

fn build(port: &str) -> (String, Vec<u8>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("fixtures/ports").join(port);
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
        .join("loader-parity-fixture");
    let status = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(dir.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", &target)
        .status()
        .unwrap();
    assert!(status.success());
    let file = format!("port_{}.wasm", port.replace('-', "_"));
    let core = fs::read(target.join("wasm32-unknown-unknown/release").join(file)).unwrap();
    (
        fs::read_to_string(dir.join("horizon-mod.toml")).unwrap(),
        componentize(&core).unwrap(),
    )
}

fn load(denied: bool) -> Mods {
    static FIXTURE: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    let (manifest, wasm) = FIXTURE.get_or_init(|| build("server-loader-parity"));
    let manifest = if denied {
        manifest.replace(", \"server-loader-parity\"", "")
    } else {
        manifest.clone()
    };
    let symbols = api_level::imports(wasm).unwrap();
    assert_eq!(
        api_level::needed(symbols.iter().map(String::as_str)).0,
        110
    );
    let dir = std::env::temp_dir().join(format!(
        "loader-parity-{denied}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("fixture.hmod");
    fs::write(&path, Package::write(&manifest, wasm).unwrap()).unwrap();
    let mut mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.drain();
    fs::remove_dir_all(dir).unwrap();
    mods
}

fn messages(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

const AT: [f64; 3] = [1.5, 64.0, -2.5];

#[test]
fn clicks_and_respawns_deliver_and_answer() {
    let mut mods = load(false);
    assert!(mods.wants_loader_parity());
    assert!(!mods.loader_custom_click("Alex", "fixture:ok", || Some("{a:1}".into())));
    assert!(mods.loader_custom_click("Alex", "fixture:refuse", || None));
    assert_eq!(
        messages(&mut mods),
        [
            "click Alex fixture:ok Some(\"{a:1}\")",
            "click Alex fixture:refuse None"
        ]
    );
    assert_eq!(
        mods.loader_respawn_position("Alex", "minecraft:overworld", AT, true),
        [4.5, 65.0, -2.5]
    );
    assert_eq!(
        messages(&mut mods),
        ["respawn Alex minecraft:overworld (1.5, 64.0, -2.5) true"]
    );
    for bad in ["bad", "far"] {
        assert_eq!(
            mods.loader_respawn_position(bad, "minecraft:overworld", AT, false),
            AT
        );
    }
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert_eq!(
        mods.loader_respawn_position("trap", "minecraft:overworld", AT, false),
        AT
    );
    assert_ne!(mods.entries()[0].status, Status::Running);
    assert!(!mods.wants_loader_parity());
}

#[test]
fn a_flood_refuses_clicks_and_keeps_positions_without_stopping_the_mod() {
    let mut mods = load(false);
    for _ in 0..32 {
        assert!(!mods.loader_custom_click("Steve", "fixture:ok", || None));
    }
    for _ in 0..4 {
        assert_ne!(
            mods.loader_respawn_position("Steve", "minecraft:overworld", AT, false),
            AT
        );
    }
    messages(&mut mods);
    assert!(mods.loader_custom_click("Steve", "fixture:ok", || panic!("encoded past budget")));
    assert_eq!(
        mods.loader_respawn_position("Steve", "minecraft:overworld", AT, false),
        AT
    );
    assert!(messages(&mut mods).is_empty());
    assert!(!mods.loader_custom_click("Alex", "fixture:ok", || None));
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.set_snapshot(horizon_mods::Snapshot {
        tick: 1,
        ..Default::default()
    });
    assert!(!mods.loader_custom_click("Steve", "fixture:ok", || None));
}

#[test]
fn a_component_without_the_capability_hears_nothing() {
    let mut mods = load(true);
    assert!(!mods.wants_loader_parity());
    assert!(!mods.loader_custom_click("Alex", "fixture:refuse", || None));
    assert_eq!(
        mods.loader_respawn_position("Alex", "minecraft:overworld", AT, false),
        AT
    );
    assert!(messages(&mut mods).is_empty());
}

#[test]
fn the_largest_click_payload_does_not_stop_the_mod() {
    let mut mods = load(false);
    // 65536 bytes of NBT, the packet's cap, is a few hundred kB of SNBT.
    assert!(!mods.loader_custom_click("Alex", "fixture:ok", || Some("1b,".repeat(131_072))));
    assert_eq!(mods.entries()[0].status, Status::Running);
}
