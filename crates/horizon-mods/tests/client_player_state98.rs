#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Runs, Status, api_level, manifest::componentize};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const FIXTURE: &str = "fixtures/ports/client-player-state";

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
            fs::read(target.join("wasm32-unknown-unknown/release/port_client_player_state.wasm"))
                .unwrap();
        // Re-encode the same guest with the original client world only.
        let (module, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world]
            .exports
            .retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-player-state"))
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
        "horizon-pstate98-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir(&dir).unwrap();
    let manifest = include_str!("../../../fixtures/ports/client-player-state/horizon-mod.toml");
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

fn texts(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .map(|o| match o {
            Output::Chat { text, .. } => text,
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn player_state_events_modify_and_veto_in_load_order() {
    let mut mods = load(false, true);
    assert_eq!(mods.heart_type("poisoned", false), "withered");
    assert_eq!(mods.heart_type("normal", false), "normal");
    assert!(mods.game_type_change("survival", "spectator"));
    assert!(!mods.game_type_change("survival", "creative"));
    assert!(mods.pause_change(true));
    assert!(mods.pause_change(true));
    assert!(!mods.pause_change(false));
    mods.resource_load_finished();
    mods.recipes_received(&["minecraft:smelting".into(), "mymod:crusher".into()]);
    assert_eq!(
        texts(&mut mods),
        [
            "resources loaded",
            "recipes minecraft:smelting,mymod:crusher"
        ]
    );
    assert_eq!(
        mods.debug_subscription_flags(&["replace".into()]),
        ["fps", "biome"]
    );
    assert_eq!(
        mods.debug_subscription_flags(&["invalid".into()]),
        ["invalid"]
    );
    assert_eq!(mods.detached_camera_distance(0.5, false, 4.0), 5.0);
    assert_eq!(mods.detached_camera_distance(0.5, true, 4.0), 2.0);
    assert_eq!(mods.detached_camera_distance(0.5, false, 2048.0), 2048.0);
    assert_eq!(
        mods.effect_tooltips("minecraft:poison", 2, &["Poison II".into()]),
        ["Poison II", "mod minecraft:poison 2"]
    );
    assert_eq!(mods.effect_tooltips("bad", 0, &["ok".into()]), ["ok"]);
    assert_eq!(
        mods.spectator_shaders("minecraft:creeper").as_deref(),
        Some("minecraft:spider")
    );
    assert_eq!(
        mods.spectator_shaders("minecraft:zombie").as_deref(),
        Some("")
    );
    assert_eq!(mods.spectator_shaders("minecraft:cow"), None);
    assert_eq!(mods.spectator_shaders("minecraft:enderman"), None);
    assert!(mods.player_state_toast("recipe", "minecraft:cake"));
    assert!(!mods.player_state_toast("recipe", "minecraft:bread"));
    assert_eq!(
        mods.player_state_music_select("minecraft:music.menu")
            .as_deref(),
        Some("minecraft:music.game")
    );
    assert_eq!(
        mods.player_state_music_select("minecraft:music.end")
            .as_deref(),
        Some("")
    );
    assert_eq!(
        mods.player_state_music_select("minecraft:music.nether"),
        None
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn trap_discards_output_and_keeps_original_distance() {
    let mut mods = load(false, true);
    assert_eq!(mods.detached_camera_distance(0.5, false, 2.0), 2.0);
    assert!(matches!(mods.drain().as_slice(), [Output::Stopped { .. }]));
    assert_eq!(mods.heart_type("poisoned", false), "poisoned");
    assert!(!mods.player_state_toast("recipe", "minecraft:cake"));
}

#[test]
fn denied_and_legacy_guests_load_without_callbacks() {
    for (old, allowed) in [(false, false), (true, true)] {
        let functions = api_level::imports(&components()[usize::from(old)]).unwrap();
        let floor = api_level::needed(functions.iter().map(String::as_str)).0;
        if old {
            assert!(floor < 98);
        } else {
            assert_eq!(floor, 98);
        }
        let mut mods = load(old, allowed);
        assert_eq!(mods.heart_type("poisoned", false), "poisoned");
        assert!(!mods.game_type_change("survival", "spectator"));
        assert!(!mods.pause_change(true));
        assert_eq!(mods.detached_camera_distance(0.5, false, 4.0), 4.0);
        assert_eq!(
            mods.effect_tooltips("minecraft:poison", 1, &[]),
            Vec::<String>::new()
        );
        assert_eq!(mods.spectator_shaders("minecraft:creeper"), None);
        assert!(!mods.player_state_toast("recipe", "minecraft:cake"));
        assert_eq!(mods.player_state_music_select("minecraft:music.menu"), None);
        mods.resource_load_finished();
        mods.recipes_received(&["minecraft:smelting".into()]);
        mods.debug_subscription_flags(&["fps".into()]);
        assert!(mods.drain().is_empty());
        assert_eq!(mods.entries()[0].status, Status::Running);
    }
}
