//! API 92: real SDK components exercising registration-time entries through
//! the server runtime (happy path, own replacement/namespace refusal, unregister,
//! clear, tick budget, trap rollback, capability denial and old mods).
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    GameMode, Mods, Output, RegistrationKind, Runs, ServerPlayer, Snapshot, Status, api_level,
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
        .join("registration-fixture");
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

fn fixture() -> &'static (String, Vec<u8>) {
    static FIXTURE: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    FIXTURE.get_or_init(|| build("server-registration-events"))
}

fn legacy() -> &'static (String, Vec<u8>) {
    static LEGACY: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    LEGACY.get_or_init(|| build("server-use-legacy"))
}

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: "minecraft:overworld".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

struct Loaded {
    mods: Mods,
    dir: PathBuf,
}
impl Drop for Loaded {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn load(label: &str, denied: bool, with_legacy: bool) -> Loaded {
    let (manifest, wasm) = fixture();
    let (manifest, wasm) = if denied {
        (
            manifest.replace(", \"server-registration-events\"", ""),
            wasm.clone(),
        )
    } else {
        (manifest.clone(), wasm.clone())
    };
    let (legacy_manifest, legacy_wasm) = legacy();
    let symbols = api_level::imports(&wasm).unwrap();
    let level = api_level::needed(symbols.iter().map(String::as_str)).0;
    assert_eq!(level, 92);
    assert!(
        symbols
            .iter()
            .any(|s| s.starts_with("server-registration-events."))
    );
    let legacy_symbols = api_level::imports(legacy_wasm).unwrap();
    assert!(
        !legacy_symbols
            .iter()
            .any(|s| s.starts_with("server-registration-events."))
    );
    assert!(api_level::needed(legacy_symbols.iter().map(String::as_str)).0 < 92);
    let dir = std::env::temp_dir().join(format!("registration92-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    let mut paths = Vec::new();
    let path = dir.join("fixture");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("horizon-mod.toml"), manifest).unwrap();
    fs::write(path.join("mod.wasm"), wasm).unwrap();
    paths.push(path);
    if with_legacy {
        let path = dir.join("legacy");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("horizon-mod.toml"), legacy_manifest).unwrap();
        fs::write(path.join("mod.wasm"), legacy_wasm).unwrap();
        paths.push(path);
    }
    let mut mods = Mods::load_for(Runs::Server, &paths, |_| true, |_| false);
    mods.drain();
    Loaded { mods, dir }
}

fn outputs(mods: &mut Mods) -> Vec<Output> {
    mods.drain()
}
fn command(mods: &mut Mods, line: &str) -> (String, Vec<String>) {
    assert!(mods.server_command(&player(), &format!("reg92 {line}")));
    let mut reply = None;
    let mut broadcasts = Vec::new();
    for output in mods.drain() {
        match output {
            Output::Reply { text, error, .. } => {
                assert!(!error, "command failed: {text}");
                reply = Some(text);
            }
            Output::Broadcast { text, .. } => broadcasts.push(text),
            _ => {}
        }
    }
    (reply.expect("reply"), broadcasts)
}

const GAME_TEST: &str = "registration92:game_test";
const LOOT_PARAM: &str = "registration92:loot_param";
const RECIPE_PROPERTY: &str = "registration92:recipe_property";
const CAULDRON: &str = "registration92:cauldron";
const SPAWN: &str = "registration92:spawn";
const POI: &str = "registration92:poi";
const CONVERSION: &str = "registration92:conversion";
const CREATIVE: &str = "registration92:creative";
const PACK: &str = "registration92:pack";
const COMPONENT: &str = "registration92:component";
const BLOCK_ENTITY: &str = "registration92:block_entity";

fn data<'a>(mods: &'a Mods, kind: RegistrationKind, id: &str) -> serde_json::Value {
    let snapshot = mods.server_registration_snapshot();
    let entry = snapshot.get(kind, id).expect("registered entry");
    assert_eq!(entry.owner, "registration92");
    serde_json::from_str(&entry.data).unwrap()
}

#[test]
fn registration_events_register_all_kinds_and_replace_own_entry() {
    let loaded = load("happy", false, false);
    let mods = &loaded.mods;
    assert_eq!(mods.entries()[0].status, Status::Running);
    let snapshot = mods.server_registration_snapshot();
    assert_eq!(snapshot.len(), 11);
    assert_eq!(
        snapshot.entries.iter().map(|e| e.kind).collect::<Vec<_>>(),
        RegistrationKind::ALL
    );
    assert_eq!(
        data(mods, RegistrationKind::GameTest, GAME_TEST)["max_ticks"],
        200
    );
    assert_eq!(
        data(mods, RegistrationKind::GameTest, GAME_TEST)["structure"],
        "minecraft:village_plains"
    );
    assert_eq!(
        data(mods, RegistrationKind::LootContextParam, LOOT_PARAM)["kind"],
        "number"
    );
    assert_eq!(
        data(mods, RegistrationKind::RecipeProperty, RECIPE_PROPERTY)["value_kind"],
        "flag"
    );
    assert_eq!(
        data(mods, RegistrationKind::CauldronInteraction, CAULDRON)["output"],
        "minecraft:potion"
    );
    assert_eq!(
        data(mods, RegistrationKind::SpawnPlacement, SPAWN)["heightmap"],
        "motion-blocking"
    );
    assert_eq!(
        data(mods, RegistrationKind::PoiType, POI)["search_radius"],
        16
    );
    assert_eq!(
        data(mods, RegistrationKind::StructureConversion, CONVERSION)["target"],
        "minecraft:village_desert"
    );
    assert_eq!(
        data(mods, RegistrationKind::CreativeTabContent, CREATIVE)["position"],
        7
    );
    assert_eq!(
        data(mods, RegistrationKind::PackFinder, PACK)["priority"],
        5
    );
    assert_eq!(
        data(mods, RegistrationKind::DefaultDataComponent, COMPONENT)["value"],
        "{\"text\":\"registered\"}"
    );
    assert_eq!(
        data(mods, RegistrationKind::BlockEntityBlock, BLOCK_ENTITY)["ticking"],
        true
    );
    assert_eq!(
        data(mods, RegistrationKind::BlockEntityBlock, BLOCK_ENTITY)["block"],
        "registration92:registered_block"
    );

    let mut loaded = loaded;
    let mods = &mut loaded.mods;
    assert_eq!(mods.take_server_registration_changes().unwrap().len(), 11);
    let (reply, broadcasts) = command(mods, "modify");
    assert_eq!(reply, "modified ok");
    assert_eq!(broadcasts, ["reg92 modified"]);
    let snapshot = mods.take_server_registration_changes().unwrap();
    assert_eq!(snapshot.len(), 11);
    let replaced = data(mods, RegistrationKind::GameTest, GAME_TEST);
    assert_eq!(replaced["max_ticks"], 500);
    assert_eq!(replaced["required_successes"], 5);
    assert_eq!(replaced["structure"], "minecraft:village_snowy");
    assert_eq!(
        data(mods, RegistrationKind::PoiType, POI)["search_radius"],
        16
    );
}

#[test]
fn registration_events_unregister_and_clear() {
    let mut loaded = load("remove", false, false);
    let mods = &mut loaded.mods;
    assert_eq!(mods.take_server_registration_changes().unwrap().len(), 11);
    assert!(mods.take_server_registration_changes().is_none());
    let (reply, broadcasts) = command(mods, "remove");
    assert_eq!(reply, "removed 10");
    assert_eq!(broadcasts, ["reg92 cleared"]);
    assert!(mods.take_server_registration_changes().unwrap().is_empty());
    assert!(mods.server_registration_snapshot().is_empty());
}

#[test]
fn registration_events_tick_budget_recovers_next_tick() {
    let mut loaded = load("budget", false, false);
    let mods = &mut loaded.mods;
    mods.set_snapshot(Snapshot {
        tick: 7,
        players: vec![player()],
        ..Default::default()
    });
    let (reply, broadcasts) = command(mods, "budget");
    assert_eq!(reply, "budget ok");
    assert_eq!(broadcasts, ["reg92 budget"]);
    assert_eq!(mods.server_registration_snapshot().len(), 11);
    mods.set_snapshot(Snapshot {
        tick: 8,
        players: vec![player()],
        ..Default::default()
    });
    let (reply, broadcasts) = command(mods, "modify");
    assert_eq!(reply, "modified ok");
    assert_eq!(broadcasts, ["reg92 modified"]);
    assert_eq!(
        data(mods, RegistrationKind::GameTest, GAME_TEST)["max_ticks"],
        500
    );
}

#[test]
fn registration_events_trap_discards_output_and_removes_entries() {
    let mut loaded = load("trap", false, true);
    let mods = &mut loaded.mods;
    assert_eq!(mods.take_server_registration_changes().unwrap().len(), 11);
    assert!(mods.server_command(&player(), "reg92 trap"));
    let out = outputs(mods);
    assert!(
        !out.iter().any(|o| matches!(
            o,
            Output::Broadcast { text, .. } if text.contains("reg92 trapped output")
        )),
        "trapped broadcast must be discarded: {out:?}"
    );
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(s) if s.contains("crashed")),
        "status: {:?}",
        mods.entries()[0].status
    );
    assert!(mods.server_registration_snapshot().is_empty());
    assert!(mods.take_server_registration_changes().unwrap().is_empty());
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert!(mods.server_command(&player(), "legacy ping"));
    let out = outputs(mods);
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Reply { text, .. } if text == "pong"))
    );
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. } if text == "legacy ok"))
    );
}

#[test]
fn registration_events_require_capability_and_old_mod_still_instantiates() {
    let mut loaded = load("denied", true, true);
    let mods = &mut loaded.mods;
    assert!(
        matches!(
            &mods.entries()[0].status,
            Status::Failed(s) if s.contains("uses capability server-registration-events, missing from horizon-mod.toml")
        ),
        "status: {:?}",
        mods.entries()[0].status
    );
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert!(mods.server_registration_snapshot().is_empty());
    assert!(mods.server_command(&player(), "legacy ping"));
    let out = outputs(mods);
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Reply { text, .. } if text == "pong"))
    );
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. } if text == "legacy ok"))
    );
}
