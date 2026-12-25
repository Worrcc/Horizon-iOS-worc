//! API 121: the server-block-actions export through the server runtime.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    Mods, Output, Package, Runs, Status, ToolAction, ToolUse, Trample, api_level,
    manifest::componentize,
};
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
        .join("block-actions-fixture");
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
    let (manifest, wasm) = FIXTURE.get_or_init(|| build("server-block-actions"));
    let manifest = if denied {
        manifest.replace(", \"server-block-actions\"", "")
    } else {
        manifest.clone()
    };
    let symbols = api_level::imports(wasm).unwrap();
    assert_eq!(api_level::needed(symbols.iter().map(String::as_str)).0, 121);
    let dir = std::env::temp_dir().join(format!(
        "block-actions-{denied}-{}-{:?}",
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

fn trample(mods: &mut Mods, player: Option<&str>, x: i32) -> bool {
    mods.farmland_trample(&Trample {
        entity_id: 7,
        entity_type: "minecraft:player".into(),
        player: player.map(Into::into),
        dimension: "minecraft:overworld".into(),
        pos: (x, if x == 13 { 666 } else { 64 }, 0),
        block: "minecraft:farmland".into(),
        fall_distance: 1.5,
    })
}

fn tool(mods: &mut Mods, player: &str, item: &str) -> Option<String> {
    let event = ToolUse {
        player: player.into(),
        dimension: "minecraft:overworld".into(),
        pos: (1, 64, 0),
        item: item.into(),
        action: ToolAction::AxeStrip,
        block: "minecraft:oak_log[axis=y]".into(),
        becomes: "minecraft:stripped_oak_log[axis=y]".into(),
    };
    mods.tool_modification(event, |state| state.starts_with("minecraft:birch_log"))
}

const STRIPPED: Option<&str> = Some("minecraft:stripped_oak_log[axis=y]");

#[test]
fn tramples_and_tool_uses_deliver_and_answer() {
    let mut mods = load(false);
    assert!(mods.wants_block_actions());
    assert!(!trample(&mut mods, Some("Alex"), 1));
    assert!(trample(&mut mods, None, 3));
    assert_eq!(
        messages(&mut mods),
        [
            "trample minecraft:player Some(\"Alex\") minecraft:overworld minecraft:farmland (1, 64, 0) 1.5",
            "trample minecraft:player None minecraft:overworld minecraft:farmland (3, 64, 0) 1.5",
        ]
    );
    assert_eq!(
        tool(&mut mods, "Alex", "minecraft:diamond_axe").as_deref(),
        STRIPPED
    );
    assert_eq!(tool(&mut mods, "Alex", "minecraft:golden_axe"), None);
    assert_eq!(
        tool(&mut mods, "Alex", "minecraft:iron_axe").as_deref(),
        Some("minecraft:birch_log[axis=x]")
    );
    // A state the game does not have is ignored.
    assert_eq!(
        tool(&mut mods, "Alex", "minecraft:stone_axe").as_deref(),
        STRIPPED
    );
    // A trap stops the mod; the game continues.
    messages(&mut mods);
    assert!(trample(&mut mods, None, 13));
    assert_ne!(mods.entries()[0].status, Status::Running);
    assert!(!mods.wants_block_actions());
    assert!(trample(&mut mods, None, 1));
}

#[test]
fn floods_leave_the_block_alone_without_stopping_the_mod() {
    let mut mods = load(false);
    for _ in 0..16 {
        assert!(trample(&mut mods, Some("Alex"), 3));
    }
    for _ in 0..64 {
        assert!(tool(&mut mods, "Alex", "minecraft:diamond_axe").is_some());
    }
    messages(&mut mods);
    assert!(!trample(&mut mods, Some("Alex"), 3));
    assert_eq!(tool(&mut mods, "Alex", "minecraft:diamond_axe"), None);
    assert!(messages(&mut mods).is_empty());
    // Other players and mobs have their own allowance.
    assert!(trample(&mut mods, Some("Steve"), 3));
    assert!(tool(&mut mods, "Steve", "minecraft:diamond_axe").is_some());
    for _ in 0..256 {
        assert!(trample(&mut mods, None, 3));
    }
    assert!(!trample(&mut mods, None, 3));
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.set_snapshot(horizon_mods::Snapshot {
        tick: 1,
        ..Default::default()
    });
    assert!(trample(&mut mods, Some("Alex"), 3));
}

#[test]
fn a_component_without_the_capability_hears_nothing() {
    let mut mods = load(true);
    assert!(!mods.wants_block_actions());
    assert!(trample(&mut mods, Some("Alex"), 1));
    assert!(tool(&mut mods, "Alex", "minecraft:golden_axe").is_some());
    assert!(messages(&mut mods).is_empty());
}
