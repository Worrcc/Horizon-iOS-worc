//! API 66: the `client-hud` stages, layers and per-stage `frame` hook,
//! against a real SDK guest (`fixtures/ports/client-hud`), a copy whose
//! `client-hud-events` export is stripped, and a mod from before API 66.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    HudStage as S, Mods, Output, Package, Runs, Shape, Status, manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const GUEST: &str = "fixtures/ports/client-hud";
const OLD_GUEST: &str = "fixtures/ports/gap-lifecycle/client";

/// The fixture's component, a copy without `client-hud-events`, and a
/// pre-66 component.
fn components() -> &'static [Vec<u8>; 3] {
    static WASM: OnceLock<[Vec<u8>; 3]> = OnceLock::new();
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
        let core = fs::read(release.join("port_client_hud.wasm")).unwrap();
        // A copy whose `client-hud-events` export is genuinely absent: it may
        // still keep layers, and the game must call no hook for it.
        let (stripped, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world]
            .exports
            .retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-hud-events"))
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
        ]
    })
}

const MANIFEST: &str = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                        capabilities = [\"chat\", \"client-hud\"]\nexperimental = [\"client-hud\"]\n";
/// A component from before API 66: it imports nothing new.
const OLD_MANIFEST: &str = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                            capabilities = [\"game-read\", \"chat\", \"world-read\"]\n\
                            experimental = [\"world-read\"]\n";

struct Fixture {
    dir: PathBuf,
    paths: Vec<PathBuf>,
}
impl Fixture {
    /// `first` then `second`, each from `component(i)`.
    fn new(first: usize, second: usize) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-ch66-{}-{}",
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
            let manifest = if component == 2 {
                OLD_MANIFEST
            } else {
                MANIFEST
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
    /// `fuel` runs the mods in the fuel mode, where the fixture's `spin`
    /// overruns its work limit.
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

/// `(mod, text)` per chat line, in drain order; a stop is dropped.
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
    assert!(mods.command(&format!("ch66 {mode}")));
    assert!(lines(mods).is_empty());
}

/// The fixture's fill colours for one stage, in draw order.
fn colors(mods: &Mods, stage: S) -> Vec<u32> {
    mods.hud_stage_layers(stage)
        .filter_map(|s| match s {
            Shape::Fill(f) => Some(f.color),
            _ => None,
        })
        .collect()
}

#[test]
fn frames_fire_for_dirty_stages_and_layers_draw_in_order() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(false);
    assert!(mods.wants_client_hud());
    // The init layers, before any frame: the hud stage's layer 1 then 5,
    // the world stage's layer 3, mods in load order.
    assert_eq!(
        colors(&mods, S::Hud),
        [0x1000_0001, 0x1000_0005, 0x1000_0001, 0x1000_0005],
        "each mod's layers in layer order, mods in load order"
    );
    assert_eq!(colors(&mods, S::World), [0x1000_0003; 2]);
    assert!(colors(&mods, S::Overlay).is_empty());

    // subscribe marked every stage dirty: the first pass fires for all six,
    // each mod in load order, and reports the stage it was called with.
    let mut order = Vec::new();
    for stage in [
        S::UnderWorld,
        S::World,
        S::UnderHud,
        S::Hud,
        S::Screen,
        S::Overlay,
    ] {
        mods.hud_frame(stage);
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
        ],
        "one frame call per subscribed, dirty stage"
    );
    // The default frame refreshes layer 2, so the stage stays dirty and the
    // next pass calls again.
    mods.hud_frame(S::Hud);
    assert_eq!(lines(&mut mods).len(), 2);
    assert_eq!(
        colors(&mods, S::Hud),
        [
            0x1000_0001,
            0x3000_0003,
            0x1000_0005,
            0x1000_0001,
            0x3000_0003,
            0x1000_0005
        ],
        "layer 2 joined, in layer order"
    );
}

#[test]
fn a_quiet_stage_is_called_once_and_then_only_when_dirty_again() {
    let fixture = Fixture::new(0, 2);
    let mut mods = fixture.load(false);
    mode(&mut mods, "quiet");
    // Subscribed and dirty from init: exactly one call, then silence until
    // the mod (or its layers) change.
    mods.hud_frame(S::Hud);
    assert_eq!(
        lines(&mut mods)
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>(),
        ["stage 3"]
    );
    mods.hud_frame(S::Hud);
    assert!(lines(&mut mods).is_empty(), "a clean stage hears nothing");
    // A stage the mod never kept layers in was dirty only from subscribing.
    mods.hud_frame(S::Overlay);
    assert_eq!(lines(&mut mods).len(), 1);
    mods.hud_frame(S::Overlay);
    assert!(lines(&mut mods).is_empty());
}

#[test]
fn a_trap_stops_the_mod_drops_its_layers_and_keeps_the_rest() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(false);
    mode(&mut mods, "trap");
    mods.hud_frame(S::Hud);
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
    // The stopped mod's layers went with its run; the survivor keeps its own
    // and answers the next pass alone.
    assert_eq!(
        colors(&mods, S::Hud),
        [0x1000_0001, 0x3000_0003, 0x1000_0005]
    );
    mods.hud_frame(S::Hud);
    assert_eq!(
        lines(&mut mods)
            .iter()
            .map(|(m, _)| m.as_str())
            .collect::<Vec<_>>(),
        ["second_mod"]
    );
}

#[test]
fn a_work_overrun_stops_only_that_mod() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(true);
    mode(&mut mods, "spin");
    mods.hud_frame(S::Hud);
    let out = mods.drain();
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Stopped { reason, .. } if !reason.is_empty())),
        "the overrun is reported: {out:?}"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert_eq!(colors(&mods, S::Hud).len(), 3, "only the survivor's layers");
}

#[test]
fn an_over_budget_stage_loses_only_its_layers() {
    let fixture = Fixture::new(0, 2);
    let mut mods = fixture.load(false);
    mode(&mut mods, "flood");
    mods.hud_frame(S::Hud);
    let told = lines(&mut mods);
    assert_eq!(
        told.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(),
        ["stage 3 flood refused"],
        "the host refused the 65-shape layer"
    );
    assert_eq!(
        mods.entries()[0].status,
        Status::Running,
        "a refusal is no trap"
    );
    assert!(
        colors(&mods, S::Hud).is_empty(),
        "the stage's layers are gone"
    );
    assert_eq!(
        colors(&mods, S::World),
        [0x1000_0003],
        "the mod's other stage keeps its layers"
    );
    // The dropped stage is dirty no more: the next pass hears nothing.
    mods.hud_frame(S::Hud);
    assert!(lines(&mut mods).is_empty());
}

#[test]
fn a_component_without_the_export_and_an_old_mod_are_silent() {
    // The stripped copy still imports `client-hud` (its init layers exist),
    // but with no `client-hud-events` export the game calls no hook; the
    // pre-66 mod links and runs with neither.
    let fixture = Fixture::new(1, 2);
    let mut mods = fixture.load(false);
    assert!(!mods.wants_client_hud());
    assert_eq!(colors(&mods, S::Hud), [0x1000_0001, 0x1000_0005]);
    for stage in [
        S::UnderWorld,
        S::World,
        S::UnderHud,
        S::Hud,
        S::Screen,
        S::Overlay,
    ] {
        mods.hud_frame(stage);
    }
    assert!(lines(&mut mods).is_empty(), "no export, no frame calls");
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert_eq!(mods.entries()[1].status, Status::Running);
}
