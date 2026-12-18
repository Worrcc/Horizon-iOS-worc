//! API 59: real SDK guests, independent instances, and a pre-59 export surface.
use super::{packages, player};
use horizon_mods::{Mods, Output, Package, Runs, Snapshot, Status, manifest::componentize};
use std::{fs, path::PathBuf};

struct Fixture {
    dir: PathBuf,
    paths: Vec<PathBuf>,
    server: bool,
}
impl Fixture {
    fn new(server: bool) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("horizon-api59-{}-{nonce}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let side = if server { "server" } else { "client" };
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let manifest = fs::read_to_string(root.join(format!(
            "fixtures/ports/gap-lifecycle/{side}/horizon-mod.toml"
        )))
        .unwrap();
        let package = Package::read(&packages()[usize::from(server)]).unwrap();
        let wasm = package.wasm.unwrap();
        let target = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap());
        let core = target.join(format!(
            "wasm32-unknown-unknown/release/port_gap_lifecycle_{side}.wasm"
        ));
        let (stripped, mut metadata) =
            wit_component::metadata::decode(&fs::read(core).unwrap()).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world].exports.retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface {id, ..}
                if matches!(interfaces[*id].name.as_deref(), Some("client-events" | "reload-events" | "server-reload-events")))
        });
        let mut legacy = stripped.unwrap();
        wit_component::embed_component_metadata(
            &mut legacy,
            &metadata.resolve,
            metadata.world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        let legacy = componentize(&legacy).unwrap();
        let mut paths = Vec::new();
        for (id, bytes) in [
            ("first", wasm.as_slice()),
            ("second", &wasm),
            ("legacy", &legacy),
            ("broken", b"malformed component".as_slice()),
        ] {
            let path = dir.join(id);
            fs::create_dir(&path).unwrap();
            fs::write(
                path.join("horizon-mod.toml"),
                manifest
                    .replace(&format!("gap_{side}"), id)
                    .lines()
                    .map(|line| {
                        if line.starts_with("name = ") {
                            format!("name = {id:?}")
                        } else {
                            line.into()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
            .unwrap();
            fs::write(path.join("mod.wasm"), bytes).unwrap();
            paths.push(path);
        }
        if server {
            let core = fs::read(
                target.join("wasm32-unknown-unknown/release/port_gap_lifecycle_server.wasm"),
            )
            .unwrap();
            let (stripped, mut metadata) = wit_component::metadata::decode(&core).unwrap();
            for (_, interface) in metadata.resolve.interfaces.iter_mut() {
                if interface.name.as_deref() == Some("server-events") {
                    interface.functions.retain(|name, _| {
                        !matches!(
                            name.as_str(),
                            "server-tick-start" | "server-tick-end" | "before-save" | "after-save"
                        )
                    });
                }
            }
            let mut old = stripped.unwrap();
            wit_component::embed_component_metadata(
                &mut old,
                &metadata.resolve,
                metadata.world,
                wit_component::StringEncoding::UTF8,
            )
            .unwrap();
            let old = componentize(&old).unwrap();
            let path = dir.join("old-server");
            fs::create_dir(&path).unwrap();
            fs::write(
                path.join("horizon-mod.toml"),
                manifest
                    .replace("gap_server", "old_server")
                    .replace("Gap lifecycle server fixture", "Old server fixture"),
            )
            .unwrap();
            fs::write(path.join("mod.wasm"), old).unwrap();
            paths.push(path);
        }
        Self { dir, paths, server }
    }
    fn load(&self, reverse: bool) -> Mods {
        let mut paths = self.paths[..4].to_vec();
        if reverse {
            paths.swap(0, 1);
        }
        let mut mods = Mods::load_for(
            if self.server {
                Runs::Server
            } else {
                Runs::Client
            },
            &paths,
            |_| true,
            |_| false,
        );
        assert!(
            mods.entries()[..3]
                .iter()
                .all(|e| e.status == Status::Running)
        );
        assert!(matches!(mods.entries()[3].status, Status::Failed(_)));
        mods.set_snapshot(Snapshot {
            world_id: Some("sp:Fixture".into()),
            ..Default::default()
        });
        assert!(mods.drain().is_empty());
        mods
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).unwrap();
    }
}
fn lines(mods: &mut Mods) -> Vec<(usize, String)> {
    let names: Vec<_> = mods
        .entries()
        .iter()
        .map(|e| e.manifest.as_ref().unwrap().name.clone())
        .collect();
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Chat { name, text } | Output::Broadcast { name, text } => {
                Some((names.iter().position(|n| *n == name).unwrap(), text))
            }
            Output::Stopped { .. } => None,
            other => panic!("unexpected {other:?}"),
        })
        .collect()
}
fn pair(mods: &mut Mods, text: &str) {
    assert_eq!(lines(mods), [(0, text.into()), (1, text.into())]);
}
fn fire(mods: &mut Mods, name: &str) {
    match name {
        "start" => mods.client_start_tick(7),
        "end" => mods.client_end_tick(7),
        "shutdown" => mods.client_shutdown(),
        "connect" => mods.client_connected("sp:Fixture".into()),
        "disconnect" => mods.client_disconnected(),
        "unload" => mods.client_world_unload(),
        "reload" => mods.resources_reloaded(),
        _ => unreachable!(),
    }
}

#[test]
fn api59_client_callbacks_fire_once_in_load_order_and_legacy_exports_are_silent() {
    let fixture = Fixture::new(false);
    for reverse in [false, true] {
        let mut mods = fixture.load(reverse);
        assert_eq!(
            mods.entries()[0].manifest.as_ref().unwrap().id,
            if reverse { "second" } else { "first" }
        );
        mods.client_start_tick(7);
        mods.tick(7);
        mods.client_end_tick(7);
        assert_eq!(
            lines(&mut mods),
            [
                (0, "start 7"),
                (1, "start 7"),
                (0, "tick 7"),
                (1, "tick 7"),
                (2, "tick 7"),
                (0, "end 7"),
                (1, "end 7")
            ]
            .map(|(i, s)| (i, s.into()))
        );
        mods.client_connected("sp:Fixture".into());
        mods.client_connected("sp:Fixture".into());
        pair(&mut mods, "connect sp:Fixture");
        mods.client_world_unload();
        mods.client_world_unload();
        pair(&mut mods, "unload sp:Fixture");
        // Another dimension, same world-id: another unload, no reconnect.
        mods.client_connected("sp:Fixture".into());
        assert!(lines(&mut mods).is_empty());
        mods.client_disconnected();
        mods.client_disconnected();
        assert_eq!(
            lines(&mut mods),
            [
                (0, "unload sp:Fixture"),
                (1, "unload sp:Fixture"),
                (0, "disconnect sp:Fixture"),
                (1, "disconnect sp:Fixture")
            ]
            .map(|(i, s)| (i, s.into()))
        );
        mods.set_snapshot(Snapshot {
            world_id: Some("mp:example.test:25565".into()),
            ..Default::default()
        });
        mods.client_connected("mp:example.test:25565".into());
        pair(&mut mods, "connect mp:example.test:25565");
        mods.client_shutdown();
        mods.client_shutdown();
        assert_eq!(
            lines(&mut mods),
            [
                (0, "unload mp:example.test:25565"),
                (1, "unload mp:example.test:25565"),
                (0, "disconnect mp:example.test:25565"),
                (1, "disconnect mp:example.test:25565"),
                (0, "shutdown done"),
                (1, "shutdown done")
            ]
            .map(|(i, s)| (i, s.into()))
        );
        assert!(
            mods.entries()[..3]
                .iter()
                .all(|e| e.status == Status::Running)
        );
    }
}

#[test]
fn api59_every_client_callback_isolates_traps_and_fuel_overruns() {
    let fixture = Fixture::new(false);
    for name in [
        "start",
        "end",
        "shutdown",
        "connect",
        "disconnect",
        "unload",
        "reload",
    ] {
        for spin in [false, true] {
            let mut mods = fixture.load(false);
            if matches!(name, "unload" | "disconnect") {
                mods.client_connected("sp:Fixture".into());
                mods.drain();
            }
            let mode = if spin {
                format!("spin-{name}")
            } else {
                name.into()
            };
            assert!(mods.command(&format!("gap_dim mode {mode}")));
            assert!(mods.drain().is_empty());
            fire(&mut mods, name);
            assert!(
                matches!(mods.entries()[0].status, Status::Failed(_)),
                "{name}"
            );
            assert_eq!(mods.entries()[1].status, Status::Running, "{name}");
            assert_eq!(mods.entries()[2].status, Status::Running, "{name}");
            let out = lines(&mut mods);
            assert!(
                out.iter()
                    .any(|(owner, line)| *owner == 1 && line.starts_with(name)),
                "{name}: {out:?}"
            );
            assert!(out.iter().all(|(owner, _)| *owner != 2));
        }
    }
}

#[test]
fn api59_reload_versions_reach_both_sides_in_load_order_and_traps_are_isolated() {
    for server in [false, true] {
        let fixture = Fixture::new(server);
        for reverse in [false, true] {
            let mut mods = fixture.load(reverse);
            mods.resources_reloaded();
            pair(&mut mods, "reload 1");
            mods.resources_reloaded();
            pair(&mut mods, "reload 2");
            let file = std::fs::File::open(fixture.paths[0].join("mod.wasm")).unwrap();
            file.set_times(
                std::fs::FileTimes::new()
                    .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(1)),
            )
            .unwrap();
            assert!(mods.reload_changed(|_| false));
            assert!(lines(&mut mods).is_empty());
            if server {
                assert!(mods.server_command(&player("u1", "Alice"), "gap_lifecycle trap-reload"));
            } else {
                assert!(mods.command("gap_dim mode reload"));
            }
            mods.drain();
            mods.resources_reloaded();
            assert_eq!(lines(&mut mods), [(1, "reload 3".into())]);
            assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
            assert_eq!(mods.entries()[1].status, Status::Running);
            assert_eq!(mods.entries()[2].status, Status::Running);
            mods.resources_reloaded();
            assert_eq!(lines(&mut mods), [(1, "reload 4".into())]);
        }
    }
}

#[test]
fn api59_server_reload_fuel_overrun_does_not_break_other_listeners() {
    let fixture = Fixture::new(true);
    let mut mods = fixture.load(false);
    assert!(mods.server_command(&player("u1", "Alice"), "gap_lifecycle spin-reload"));
    mods.drain();
    mods.resources_reloaded();
    assert_eq!(lines(&mut mods), [(1, "reload 1".into())]);
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert_eq!(mods.entries()[2].status, Status::Running);
}

#[test]
fn old_server_mod_without_lifecycle_exports_still_loads_and_runs() {
    let fixture = Fixture::new(true);
    let mut mods = Mods::load_for(
        Runs::Server,
        &[fixture.paths[4].clone()],
        |_| true,
        |_| false,
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(mods.server_command(&player("u1", "Alice"), "gap_lifecycle on"));
    mods.drain();
    mods.lifecycle_tick(true, 3);
    mods.lifecycle_tick(false, 3);
    mods.server_save(true, true);
    mods.server_save(false, true);
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(mods.drain().is_empty());
}
