//! API 106 `level-load` through single player's own world open.
use super::*;
use horizon_mods::{Output, Package, manifest::componentize};
use std::fs;

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

struct Scratch(std::path::PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn single_player_tells_the_first_level_load_once() {
    let fixture = "fixtures/ports/server-world-extra";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let dir = Scratch(std::env::temp_dir().join(format!("level-load-{}", std::process::id())));
    fs::create_dir_all(&dir.0).unwrap();
    let package = dir.0.join("fixture.hmod");
    fs::write(&package, Package::write(&manifest, &wasm).unwrap()).unwrap();

    // What the window hands `serve`; an absolute folder keeps the world out of `saves/`.
    let window = super::super::client_view107_tests::client_game();
    let (res, pack, settings) = (
        window.res.clone(),
        window.pack.clone(),
        window.settings.clone(),
    );
    let mut options = window.options.clone();
    options.dedicated = Some(Vec::new());
    options.execution_role = ExecutionRole::IntegratedServer;
    options.dev_mods = vec![package];
    let launch = Launch {
        folder: dir.0.join("world").to_string_lossy().into_owned(),
        name: Some("Level load".into()),
        seed: Some(1),
        creative: false,
        create: None,
        owner: 1,
        player: "Owner".into(),
        owner_profile: None,
    };
    let flags = Arc::new(Flags::default());
    let request = WorldRequest::new(&launch.folder, None, launch.seed, false, None).unwrap();
    let world = WorldLoader::start(
        request,
        res.clone(),
        pack.clone(),
        options.clone(),
        settings.clone(),
        flags.upgrade.clone(),
    )
    .map(WorldStart::Preparing);
    let mut server = server_game(&res, pack, options, settings).unwrap();
    assert!(!server.mods.server, "no mod runs before the world opens");
    let (ready, _ready) = channel();
    let (_tasks, tasks) = channel();
    let opening = Opening { world, sync: None };
    server
        .integrated_open(&launch, &flags, tasks, &ready, opening)
        .unwrap();
    let levels = |server: &mut Game<'_>, event: &str| {
        let mut lines = server
            .mods
            .mods
            .drain()
            .into_iter()
            .filter_map(|o| match o {
                Output::Broadcast { text, .. } => Some(text),
                Output::Stopped { .. } => panic!("fixture stopped"),
                _ => None,
            });
        lines
            .by_ref()
            .filter(|l| l.contains(event))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        levels(&mut server, "LevelLoad"),
        ["minecraft:overworld ExtraEvent::LevelLoad(\"minecraft:overworld\")"]
    );
    server.stop_integrated().unwrap();
}
