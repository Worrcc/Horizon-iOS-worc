#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{FogPlanes, Mods, Output, Runs, Status, api_level, manifest::componentize};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const FIXTURE: &str = "fixtures/ports/client-view-events";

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
            fs::read(target.join("wasm32-unknown-unknown/release/port_client_view_events.wasm"))
                .unwrap();
        // Re-encode the same guest with the original client world only.
        let (module, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world]
            .exports
            .retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-view-events"))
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
        "horizon-view107-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir(&dir).unwrap();
    let manifest = include_str!("../../../fixtures/ports/client-view-events/horizon-mod.toml");
    let manifest = if allowed {
        manifest.to_owned()
    } else {
        format!(
            "{}capabilities = []\n",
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

const PLANES: FogPlanes = FogPlanes {
    environmental_start: 10.0,
    environmental_end: 20.0,
    render_distance_start: 30.0,
    render_distance_end: 40.0,
    sky_end: 50.0,
    cloud_end: 60.0,
};

fn planes(p: FogPlanes) -> [f32; 6] {
    [
        p.environmental_start,
        p.environmental_end,
        p.render_distance_start,
        p.render_distance_end,
        p.sky_end,
        p.cloud_end,
    ]
}

#[test]
fn views_fog_and_vetoes_follow_the_mod() {
    let mut mods = load(false, true);
    assert!(mods.wants_client_view());
    assert_eq!(mods.camera_angles(0.5, [1.0, 2.0, 0.0]), [11.0, 7.0, 30.0]);
    let color = mods.fog_color(0.5, "water", [1.0; 3]);
    assert_eq!(color, [0.25, 0.5, 0.75]);
    let new = mods.fog_distances(0.5, "water", PLANES);
    assert_eq!(planes(new), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    assert!(mods.block_outline_hidden([0, 0, 0], "minecraft:stone"));
    assert!(!mods.block_outline_hidden([0, 0, 0], "minecraft:dirt"));
    assert!(mods.item_in_frame_hidden(1, [0; 3], "minecraft:diamond"));
    assert!(!mods.item_in_frame_hidden(1, [0; 3], "minecraft:stick"));
    assert!(mods.tooltip_hidden("minecraft:diamond", 0.0, 0.0));
    assert!(!mods.tooltip_hidden("", 0.0, 0.0));
    assert_eq!(
        mods.tooltip_colors("", [0; 3]),
        [0xff11_2233, 0xff44_5566, 0xff77_8899]
    );
}

#[test]
fn out_of_range_answers_keep_what_the_game_had() {
    let mut mods = load(false, true);
    assert_eq!(mods.camera_angles(2.0, [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    assert_eq!(mods.fog_color(2.0, "water", [1.0; 3]), [1.0; 3]);
    let new = mods.fog_distances(2.0, "water", PLANES);
    assert_eq!(planes(new), planes(PLANES));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn a_trap_stops_the_mod_and_keeps_the_view() {
    let mut mods = load(false, true);
    assert_eq!(mods.camera_angles(-1.0, [1.0, 2.0, 0.0]), [1.0, 2.0, 0.0]);
    assert!(matches!(mods.drain().as_slice(), [Output::Stopped { .. }]));
    assert!(!mods.wants_client_view());
    assert!(!mods.block_outline_hidden([0; 3], "minecraft:stone"));
}

#[test]
fn denied_and_legacy_guests_load_without_callbacks() {
    for (old, allowed) in [(false, false), (true, true)] {
        let functions = api_level::imports(&components()[usize::from(old)]).unwrap();
        let floor = api_level::needed(functions.iter().map(String::as_str)).0;
        if old {
            assert!(floor < 107);
        } else {
            assert_eq!(floor, 107);
        }
        let mut mods = load(old, allowed);
        assert!(!mods.wants_client_view());
        assert!(!mods.tooltip_hidden("minecraft:diamond", 0.0, 0.0));
        assert_eq!(mods.camera_angles(0.0, [1.0; 3]), [1.0; 3]);
        assert!(mods.drain().is_empty());
        assert_eq!(mods.entries()[0].status, Status::Running);
    }
}
