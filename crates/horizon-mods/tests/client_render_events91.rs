#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Runs, Status, api_level, manifest::componentize};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const FIXTURE: &str = "fixtures/ports/client-render-events";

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
            fs::read(target.join("wasm32-unknown-unknown/release/port_client_render_events.wasm"))
                .unwrap();
        // Re-encode the same guest with the original client world only.
        let (module, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world]
            .exports
            .retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-render-events"))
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
        "horizon-render91-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir(&dir).unwrap();
    let manifest = include_str!("../../../fixtures/ports/client-render-events/horizon-mod.toml");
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

#[test]
fn render_pairs_report_subjects_and_pre_can_veto() {
    let mut mods = load(false, true);
    assert!(!mods.living_pre(3, "minecraft:cow"));
    mods.living_post(3, "minecraft:cow");
    assert!(!mods.player_pre(4, true));
    mods.player_post(4, true);
    assert!(!mods.hand_pre(false, "minecraft:map"));
    mods.hand_post(false, "minecraft:map");
    assert!(!mods.name_tag_pre(8));
    mods.name_tag_post(8);
    let lines: Vec<_> = mods
        .drain()
        .into_iter()
        .map(|o| match o {
            Output::Chat { text, .. } => text,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        lines,
        [
            "living 3 minecraft:cow",
            "lived 3 minecraft:cow",
            "player 4 true",
            "played 4 true",
            "hand false minecraft:map",
            "held false minecraft:map",
            "tag 8",
            "tagged 8"
        ]
    );
    assert!(mods.living_pre(3, "minecraft:pig"));
    assert!(mods.player_pre(4, false));
    assert!(mods.hand_pre(true, ""));
    assert!(mods.name_tag_pre(9));
}

#[test]
fn camera_and_input_accept_only_valid_replacements() {
    let mut mods = load(false, true);
    assert_eq!(mods.fov_modifier(1.0), 1.5);
    assert_eq!(mods.fov_modifier(8.0), 8.0);
    assert_eq!(mods.camera_turn(2.0, 3.0), (-3.0, 4.0));
    assert_eq!(mods.camera_turn(2000.0, 3.0), (2000.0, 3.0));
    assert_eq!(
        mods.movement_input(0.5, 0.25, false, true),
        (0.25, -1.0, true, false)
    );
    assert_eq!(
        mods.movement_input(1.0, 0.0, true, false),
        (1.0, 0.0, true, false)
    );
}

#[test]
fn screenshot_toast_sound_and_music_decisions() {
    let mut mods = load(false, true);
    assert!(mods.screenshot());
    assert!(mods.toast("recipe", "minecraft:bread"));
    assert!(!mods.toast("recipe", "minecraft:cake"));
    assert!(mods.sound_play("minecraft:entity.cat.ambient", 0.75, 0.5));
    assert!(!mods.sound_play("minecraft:entity.cat.ambient", 0.25, 0.5));
    assert_eq!(
        mods.music_select("minecraft:music.menu").as_deref(),
        Some("minecraft:music.game")
    );
    assert_eq!(
        mods.music_select("minecraft:music.end").as_deref(),
        Some("")
    );
    assert_eq!(mods.music_select("minecraft:music.nether"), None);
    assert_eq!(mods.music_select("minecraft:music.game"), None);
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn trap_discards_chat_and_keeps_original_factor() {
    let mut mods = load(false, true);
    assert_eq!(mods.fov_modifier(2.0), 2.0);
    assert!(matches!(mods.drain().as_slice(), [Output::Stopped { .. }]));
    assert!(!mods.screenshot());
}

#[test]
fn denied_and_legacy_guests_load_without_callbacks() {
    for (old, allowed) in [(false, false), (true, true)] {
        let functions = api_level::imports(&components()[usize::from(old)]).unwrap();
        let floor = api_level::needed(functions.iter().map(String::as_str)).0;
        if old {
            assert!(floor < 91);
        } else {
            assert_eq!(floor, 91);
        }
        let mut mods = load(old, allowed);
        assert!(!mods.screenshot());
        assert!(!mods.living_pre(3, "minecraft:pig"));
        mods.hand_post(true, "");
        assert_eq!(mods.fov_modifier(2.0), 2.0);
        assert!(mods.drain().is_empty());
        assert_eq!(mods.entries()[0].status, Status::Running);
    }
}
