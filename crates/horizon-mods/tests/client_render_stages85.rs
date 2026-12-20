//! API 85: `client-render-stages` engine-stage callbacks, world layers drawn
//! per stage and camera layers, against a real SDK guest
//! (`fixtures/ports/client-render-stages`), a copy without the
//! `client-render-stages-events` export, a capability-denied copy, and a mod
//! from before API 85.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    Mods, Output, RenderStage as S, Runs, Shape, Status, WorldShape, manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const GUEST: &str = "fixtures/ports/client-render-stages";
const OLD_GUEST: &str = "fixtures/ports/gap-lifecycle/client";

fn components() -> &'static [Vec<u8>; 4] {
    static WASM: OnceLock<[Vec<u8>; 4]> = OnceLock::new();
    WASM.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"));
        for dir in [GUEST, OLD_GUEST] {
            let result = Command::new(env!("CARGO"))
                .current_dir(root.join(dir))
                .env("CARGO_NET_OFFLINE", "true")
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
                result.status.success(),
                "building {dir} needs `rustup target add wasm32-unknown-unknown`: {}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
        let release = target.join("wasm32-unknown-unknown/release");
        let core = fs::read(release.join("port_client_render_stages.wasm")).unwrap();
        // A copy whose `client-render-stages-events` export is genuinely absent:
        // it may keep layers, and the game must call no hook for it.
        let (stripped, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world]
            .exports
            .retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-render-stages-events"))
            });
        let mut legacy = stripped.unwrap();
        wit_component::embed_component_metadata(
            &mut legacy,
            &metadata.resolve,
            metadata.world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        [
            componentize(&core).unwrap(),
            componentize(&legacy).unwrap(),
            fs::read(release.join("port_gap_lifecycle_client.wasm"))
                .map(|core| componentize(&core).unwrap())
                .unwrap(),
            componentize(&core).unwrap(),
        ]
    })
}

const MANIFEST: &str = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                        capabilities = [\"chat\", \"client-render-stages\"]\n\
                        experimental = [\"client-render-stages\"]\n";
const OLD_MANIFEST: &str = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                            capabilities = [\"game-read\", \"chat\", \"world-read\"]\n\
                            experimental = [\"world-read\"]\n";
const DENIED_MANIFEST: &str = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                               capabilities = [\"chat\"]\n";

struct Fixture {
    dir: PathBuf,
    paths: Vec<PathBuf>,
}
impl Fixture {
    /// `first` then `second`, each from `component(i)`.
    fn new(first: usize, second: usize) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-cr85-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let mut paths = Vec::new();
        for (id, component) in [("first", first), ("second", second)] {
            let path = dir.join(id);
            fs::create_dir(&path).unwrap();
            let manifest = match component {
                2 => OLD_MANIFEST,
                3 => DENIED_MANIFEST,
                _ => MANIFEST,
            };
            fs::write(
                path.join("horizon-mod.toml"),
                manifest.replace("{id}", &format!("{id}_mod")),
            )
            .unwrap();
            fs::write(path.join("mod.wasm"), &components()[component]).unwrap();
            paths.push(path);
        }
        Self { dir, paths }
    }
    fn load(&self, fuel: bool) -> Mods {
        let runs = if fuel { Runs::Client } else { Runs::Both };
        let mut mods = Mods::load_for(runs, &self.paths, |_| true, |_| false);
        for entry in mods.entries() {
            assert_eq!(
                entry.status,
                Status::Running,
                "{:?}",
                entry.manifest.as_ref().map(|m| &m.id)
            );
        }
        assert!(mods.drain().is_empty());
        mods
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn lines(mods: &mut Mods) -> Vec<(String, String)> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Chat { name, text } => Some((name, text)),
            Output::Stopped { .. } => None,
            o => panic!("unexpected {o:?}"),
        })
        .collect()
}

fn mode(mods: &mut Mods, mode: &str) {
    assert!(mods.command(&format!("cr85 {mode}")));
    assert!(lines(mods).is_empty());
}

fn world_colors(mods: &Mods, stage: S) -> Vec<u32> {
    mods.render_stage_world_layers(stage)
        .filter_map(|s| match s {
            WorldShape::Line { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn camera_colors(mods: &Mods) -> Vec<u32> {
    mods.render_stage_camera_layers()
        .filter_map(|s| match s {
            Shape::Fill(f) => Some(f.color),
            _ => None,
        })
        .collect()
}

#[test]
fn frames_fire_in_stage_order_and_layers_draw_in_mod_and_layer_order() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(false);
    assert!(mods.wants_render_stages());
    // Init layers: layer order within a mod, mods in load order.
    assert_eq!(world_colors(&mods, S::Sky), [0x1000_00A0; 2]);
    assert_eq!(
        world_colors(&mods, S::World),
        [0x1000_0001, 0x1000_0005, 0x1000_0001, 0x1000_0005]
    );
    assert!(world_colors(&mods, S::Terrain).is_empty());
    assert_eq!(
        camera_colors(&mods),
        [0x4000_0001, 0x4000_0005, 0x4000_0001, 0x4000_0005]
    );

    // subscribe marked all six stages dirty: one callback per subscribed stage
    // per mod in load order, in draw order.
    let mut order = Vec::new();
    for stage in [
        S::Sky,
        S::Terrain,
        S::Entities,
        S::World,
        S::Hand,
        S::Camera,
    ] {
        mods.render_stage_frame(stage);
        let told = lines(&mut mods);
        assert_eq!(
            told.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(),
            ["first_mod", "second_mod"],
            "{stage:?}"
        );
        order.push(told[0].1.clone());
    }
    assert_eq!(
        order,
        [
            "stage 0", "stage 1", "stage 2", "stage 3", "stage 4", "stage 5"
        ]
    );
    // The default callback refreshed layer 2, which joined in layer order.
    assert_eq!(
        world_colors(&mods, S::World),
        [
            0x1000_0001,
            0x3000_0003,
            0x1000_0005,
            0x1000_0001,
            0x3000_0003,
            0x1000_0005
        ]
    );
    assert_eq!(
        camera_colors(&mods),
        [
            0x4000_0001,
            0x3000_0005,
            0x4000_0005,
            0x4000_0001,
            0x3000_0005,
            0x4000_0005
        ]
    );
}

#[test]
fn a_quiet_stage_is_called_once_then_only_when_dirty_again_and_clear_drops_layers() {
    let fixture = Fixture::new(0, 2);
    let mut mods = fixture.load(false);
    mode(&mut mods, "quiet");
    mods.render_stage_frame(S::World);
    assert_eq!(
        lines(&mut mods)
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>(),
        ["stage 3"]
    );
    mods.render_stage_frame(S::World);
    assert!(lines(&mut mods).is_empty(), "a clean stage hears nothing");
    mods.render_stage_frame(S::Hand);
    assert_eq!(lines(&mut mods).len(), 1);
    mods.render_stage_frame(S::Hand);
    assert!(lines(&mut mods).is_empty());
    // The scene stays: its layers are still there.
    assert_eq!(world_colors(&mods, S::World), [0x1000_0001, 0x1000_0005]);
    // Leaving the scene clears layers; subscriptions stay.
    mods.clear_render_stages();
    assert!(world_colors(&mods, S::World).is_empty());
    assert!(camera_colors(&mods).is_empty());
    mods.render_stage_frame(S::World);
    assert!(lines(&mut mods).is_empty(), "cleared stages are not dirty");
}

#[test]
fn a_trap_discards_the_mod_its_outputs_and_its_layers_and_keeps_the_rest() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(false);
    mode(&mut mods, "trap");
    mods.render_stage_frame(S::World);
    let out = mods.drain();
    assert!(
        !out.iter()
            .any(|o| matches!(o, Output::Chat { name, .. } if name == "first_mod")),
        "the trapped mod's outputs are discarded: {out:?}"
    );
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Stopped { reason, .. } if reason.contains("panic"))),
        "the stop is reported: {out:?}"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
    // The stopped mod's world and camera layers went with its run; the
    // survivor keeps its own and answers alone.
    assert_eq!(
        world_colors(&mods, S::World),
        [0x1000_0001, 0x3000_0003, 0x1000_0005]
    );
    assert_eq!(camera_colors(&mods), [0x4000_0001, 0x4000_0005]);
    mods.render_stage_frame(S::World);
    assert_eq!(
        lines(&mut mods)
            .iter()
            .map(|(m, _)| m.as_str())
            .collect::<Vec<_>>(),
        ["second_mod"]
    );
}

#[test]
fn a_work_overrun_stops_only_that_mod_and_drops_its_layers() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(true);
    mode(&mut mods, "spin");
    mods.render_stage_frame(S::Camera);
    let out = mods.drain();
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Stopped { reason, .. } if !reason.is_empty())),
        "the overrun is reported: {out:?}"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert_eq!(world_colors(&mods, S::World), [0x1000_0001, 0x1000_0005]);
    assert_eq!(
        camera_colors(&mods),
        [0x4000_0001, 0x3000_0005, 0x4000_0005]
    );
}

#[test]
fn an_over_budget_world_stage_loses_only_its_layers_and_a_camera_flood_loses_all_camera_layers() {
    let fixture = Fixture::new(0, 2);
    let mut mods = fixture.load(false);
    mode(&mut mods, "flood");
    mods.render_stage_frame(S::World);
    let told = lines(&mut mods);
    assert_eq!(
        told.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(),
        ["stage 3 flood refused"],
        "the host refused the 65-shape layer"
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(
        world_colors(&mods, S::World).is_empty(),
        "the world stage's layers are gone"
    );
    assert_eq!(
        world_colors(&mods, S::Sky),
        [0x1000_00A0],
        "the mod's other stage keeps its layers"
    );
    assert_eq!(camera_colors(&mods), [0x4000_0001, 0x4000_0005]);
    mods.render_stage_frame(S::World);
    assert!(
        lines(&mut mods).is_empty(),
        "the dropped stage is no longer dirty"
    );

    mode(&mut mods, "flood-camera");
    mods.render_stage_frame(S::Camera);
    let told = lines(&mut mods);
    assert_eq!(
        told.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(),
        ["stage 5 camera refused"]
    );
    assert!(
        camera_colors(&mods).is_empty(),
        "all camera layers are gone"
    );
    assert_eq!(world_colors(&mods, S::Sky), [0x1000_00A0]);
}

#[test]
fn a_stripped_export_an_old_mod_and_a_capability_denied_mod_behave_honestly() {
    // A component without the events export keeps layers but gets no calls.
    let fixture = Fixture::new(1, 2);
    let mut mods = fixture.load(false);
    assert!(!mods.wants_render_stages());
    assert_eq!(world_colors(&mods, S::World), [0x1000_0001, 0x1000_0005]);
    for stage in [
        S::Sky,
        S::Terrain,
        S::Entities,
        S::World,
        S::Hand,
        S::Camera,
    ] {
        mods.render_stage_frame(stage);
    }
    assert!(lines(&mut mods).is_empty(), "no export, no stage callbacks");
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert_eq!(
        mods.entries()[1].status,
        Status::Running,
        "the old mod loads and runs"
    );
    // The pre-85 mod neither exports nor imports the new interface: only the
    // stripped mod's init sky layer is there.
    assert_eq!(world_colors(&mods, S::Sky), [0x1000_00A0]);

    // A component importing the interface without the manifest capability is
    // refused, with the missing capability named.
    let denied = Fixture::new(3, 2);
    let mods = Mods::load_for(Runs::Both, &denied.paths, |_| true, |_| false);
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(why) if why.contains("capability client-render-stages")),
        "{:?}",
        mods.entries()[0].status
    );
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert!(!mods.wants_render_stages());
    assert!(mods.render_stage_world_layers(S::World).next().is_none());
}
