#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    GameMode, ModEntity, Mods, Output, Runs, ServerPlayer, Snapshot, Status, manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const DIM: &str = "minecraft:overworld";

fn components() -> &'static [Vec<u8>; 2] {
    static WASM: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    WASM.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("shared CARGO_TARGET_DIR"));
        let mut cores = [
            ("entity-ai78", "port_entity_ai78"),
            ("world-events60", "port_world_events60"),
        ]
        .map(|(dir, name)| {
            let result = Command::new(env!("CARGO"))
                .current_dir(&root)
                .args([
                    "build",
                    "--offline",
                    "--target",
                    "wasm32-unknown-unknown",
                    "--release",
                    "--manifest-path",
                ])
                .arg(root.join(format!("fixtures/ports/{dir}/Cargo.toml")))
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            fs::read(target.join(format!("wasm32-unknown-unknown/release/{name}.wasm"))).unwrap()
        });
        // An old mod built before API 78: remove the new optional event export
        // from its metadata.
        let (stripped, mut metadata) = wit_component::metadata::decode(&cores[1]).unwrap();
        for (_, interface) in metadata.resolve.interfaces.iter_mut() {
            if interface.name.as_deref() == Some("entity-ai-events") {
                interface.functions.retain(|name, _| name != "goal-tick");
            }
        }
        let mut legacy = stripped.unwrap();
        wit_component::embed_component_metadata(
            &mut legacy,
            &metadata.resolve,
            metadata.world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        cores[1] = legacy;
        cores.map(|core| componentize(&core).unwrap())
    })
}

struct Fixture {
    dir: PathBuf,
    paths: Vec<PathBuf>,
}
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-entityai78-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let mut paths = Vec::new();
        for id in ["first", "second"] {
            let path = dir.join(id);
            fs::create_dir(&path).unwrap();
            fs::write(
                path.join("horizon-mod.toml"),
                format!("id='{id}'\nname='{id}'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['players','entities','entity-ai']\nexperimental=['players','entities','entity-ai']\n"),
            )
            .unwrap();
            fs::write(path.join("mod.wasm"), &components()[0]).unwrap();
            paths.push(path);
        }
        let old = dir.join("legacy");
        fs::create_dir(&old).unwrap();
        fs::write(
            old.join("horizon-mod.toml"),
            "id='legacy'\nname='legacy'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['world','players','entities']\nexperimental=['world','players','entities']\n",
        )
        .unwrap();
        fs::write(old.join("mod.wasm"), &components()[1]).unwrap();
        paths.push(old);
        Self { dir, paths }
    }
    fn load(&self) -> Mods {
        let mods = Mods::load_for(Runs::Server, &self.paths, |_| true, |_| false);
        assert!(
            mods.entries().iter().all(|e| e.status == Status::Running),
            "{:?}",
            mods.entries()
                .iter()
                .map(|e| (&e.status, e.manifest.as_ref().map(|m| &m.id)))
                .collect::<Vec<_>>()
        );
        mods
    }
    fn snapshot(mobs: Vec<ModEntity>) -> Snapshot {
        Snapshot {
            tick: 1,
            players: vec![player()],
            entities: mobs.into(),
            mob_kinds: vec!["first:ghoul".into(), "second:ghoul".into()].into(),
            entity_templates: vec![
                "minecraft:zombie".into(),
                "first:ghoul".into(),
                "second:ghoul".into(),
            ]
            .into(),
            ..Default::default()
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).unwrap();
    }
}
fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: DIM.into(),
        x: 1.,
        y: 64.,
        z: 2.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}
fn mob(id: u32, kind: &str) -> ModEntity {
    ModEntity {
        id,
        kind: kind.into(),
        dimension: DIM.into(),
        x: 1.0,
        y: 64.0,
        z: 2.0,
        yaw: 0.0,
        health: 42.0,
        max_health: 42.0,
        on_ground: true,
        target: None,
        target_player: false,
        scale: 1.0,
        data: vec![],
        age: 0,
        animation: None,
        texture: None,
        rider: None,
    }
}
fn command(mods: &mut Mods, text: &str) -> Vec<Output> {
    assert!(mods.server_command(&player(), text));
    mods.drain()
}
fn broadcasts(out: &[Output]) -> Vec<(String, String)> {
    out.iter()
        .filter_map(|o| match o {
            Output::Broadcast { name, text } => Some((name.clone(), text.clone())),
            _ => None,
        })
        .collect()
}
fn goal_lines(out: &[Output]) -> Vec<(String, String)> {
    broadcasts(out)
        .into_iter()
        .filter(|(_, text)| text.starts_with("goal "))
        .collect()
}

#[test]
fn api78_entity_ai_registers_classes_runs_prioritized_goals_and_isolates_traps() {
    let fixture = Fixture::new();
    let mut mods = fixture.load();
    let loaded = mods.drain();
    let classes: Vec<_> = loaded
        .iter()
        .filter_map(|o| match o {
            Output::EntityClass { mod_id, class } => Some((mod_id.clone(), class.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(classes.len(), 2, "{loaded:?}");
    for (_mod_id, class) in &classes {
        assert_eq!(class.name, "ghoul");
        assert_eq!(class.template, "minecraft:zombie");
        assert_eq!(class.width, 0.8);
        assert_eq!(class.height, 2.1);
        assert_eq!(class.eye_height, 1.9);
        assert_eq!(class.category, "monster");
        assert!(class.fire_immune);
        assert_eq!(class.max_health, 42.0);
        assert_eq!(class.movement_speed, 0.31);
        assert_eq!(class.attack_damage, 5.5);
        assert_eq!(class.follow_range, 24.0);
    }
    assert_eq!(classes[0].0, "first");
    assert_eq!(classes[1].0, "second");

    // Query the registered class and its goals through the host.
    let out = command(&mut mods, "entityai-query");
    let lines = broadcasts(&out);
    assert_eq!(lines.len(), 1, "{out:?}");
    assert_backend_queries(&lines[0].1);

    mods.set_snapshot(Fixture::snapshot(vec![
        mob(7, "first:ghoul"),
        mob(8, "second:ghoul"),
    ]));
    assert!(mods.drain().is_empty());
    mods.server_tick(2);
    let out = mods.drain();
    let lines = goal_lines(&out);
    assert_eq!(lines.len(), 6, "{out:?}");
    assert_eq!(
        lines[0],
        (
            "first".into(),
            "goal mob=7 kind=first:ghoul name=hunt active=false health=42 max=42".into()
        )
    );
    assert_eq!(
        lines[1],
        (
            "first".into(),
            "goal mob=7 kind=first:ghoul name=guard active=false health=42 max=42".into()
        )
    );
    assert_eq!(
        lines[2],
        (
            "first".into(),
            "goal mob=7 kind=first:ghoul name=idle active=false health=42 max=42".into()
        )
    );
    assert_eq!(
        lines[3],
        (
            "second".into(),
            "goal mob=8 kind=second:ghoul name=hunt active=false health=42 max=42".into()
        )
    );

    // One goal, returning true: next tick it is active; it also gives an order.
    let out = command(&mut mods, "entityai one");
    assert!(broadcasts(&out).is_empty(), "{out:?}");
    mods.server_tick(3);
    let out = mods.drain();
    let lines = goal_lines(&out);
    assert_eq!(lines.len(), 4, "{out:?}");
    let first_lines: Vec<_> = lines.iter().filter(|(n, _)| n == "first").collect();
    assert_eq!(first_lines.len(), 1, "{lines:?}");
    assert!(
        first_lines[0].1.contains("name=hunt active=false"),
        "{first_lines:?}"
    );
    let orders: Vec<_> = out
        .iter()
        .filter_map(|o| match o {
            Output::Orders { name, orders } => Some((name.clone(), orders.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(orders.len(), 1, "{out:?}");
    assert_eq!(orders[0].0, "first");
    assert!(orders[0].1.len() == 1 && matches!(orders[0].1[0].1, horizon_mods::EntityOrder::Halt));
    mods.server_tick(4);
    let out = mods.drain();
    let lines = goal_lines(&out);
    assert_eq!(lines.len(), 4, "{out:?}");
    let first_lines: Vec<_> = lines.iter().filter(|(n, _)| n == "first").collect();
    assert_eq!(first_lines.len(), 1, "{lines:?}");
    assert!(
        first_lines[0].1.contains("name=hunt active=true"),
        "{first_lines:?}"
    );

    // With three goals kept, the lower-priority goal sharing a flag bit is
    // skipped, while the goal with no flags still runs.
    let out = command(&mut mods, "entityai three");
    assert!(broadcasts(&out).is_empty(), "{out:?}");
    mods.server_tick(5);
    let out = mods.drain();
    let lines = goal_lines(&out);
    let first_lines: Vec<_> = lines.iter().filter(|(n, _)| n == "first").collect();
    assert_eq!(first_lines.len(), 2, "{lines:?}");
    assert!(first_lines[0].1.contains("name=hunt active=true"));
    assert!(first_lines[1].1.contains("name=idle active=false"));

    // Toggle: returning !active flips on the next tick.
    let out = command(&mut mods, "entityai toggle");
    assert!(broadcasts(&out).is_empty(), "{out:?}");
    mods.server_tick(6);
    let out = mods.drain();
    let lines = goal_lines(&out);
    let first_lines: Vec<_> = lines.iter().filter(|(n, _)| n == "first").collect();
    assert_eq!(first_lines.len(), 3, "{lines:?}");
    assert!(first_lines[0].1.contains("name=hunt active=true"));
    assert!(first_lines[1].1.contains("name=guard active=false"));
    assert!(first_lines[2].1.contains("name=idle active=true"));
    mods.server_tick(7);
    let out = mods.drain();
    let lines = goal_lines(&out);
    let first_lines: Vec<_> = lines.iter().filter(|(n, _)| n == "first").collect();
    assert_eq!(first_lines.len(), 2, "{lines:?}");
    assert!(first_lines[0].1.contains("name=hunt active=false"));
    assert!(first_lines[1].1.contains("name=idle active=false"));

    // Register / remove outputs.
    let out = command(&mut mods, "entityai register");
    assert_eq!(
        out.iter()
            .filter(|o| matches!(o, Output::EntityClass { .. }))
            .count(),
        1,
        "{out:?}"
    );
    let out = command(&mut mods, "entityai remove");
    let removed: Vec<_> = out
        .iter()
        .filter_map(|o| match o {
            Output::EntityClassRemoved { mod_id, name } => Some((mod_id.clone(), name.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(removed, vec![("first".into(), "ghoul".into())]);
    let out = command(&mut mods, "entityai bad");
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Reply { error: true, .. })),
        "{out:?}"
    );
    let out = command(&mut mods, "entityai goals-missing");
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Reply { error: true, .. })),
        "{out:?}"
    );

    // A trapping goal discards its own output, stops only that mod, and the other
    // mod keeps running.
    for trap in ["trap-hunt", "spin-hunt"] {
        let mut mods = fixture.load();
        mods.drain();
        mods.set_snapshot(Fixture::snapshot(vec![
            mob(7, "first:ghoul"),
            mob(8, "second:ghoul"),
        ]));
        let out = command(&mut mods, &format!("entityai {trap}"));
        assert!(broadcasts(&out).is_empty());
        mods.server_tick(2);
        let out = mods.drain();
        assert!(
            out.iter()
                .any(|o| matches!(o, Output::Stopped { name, .. } if name == "first")),
            "{trap}: {out:?}"
        );
        assert!(
            !broadcasts(&out).iter().any(|(name, _)| name == "first"),
            "{trap}: {out:?}"
        );
        assert!(
            !broadcasts(&out)
                .iter()
                .any(|(_, text)| text.contains("from trapped goal")),
            "{trap}: {out:?}"
        );
        assert!(
            broadcasts(&out)
                .iter()
                .any(|(name, text)| name == "second" && text.contains("name=hunt")),
            "{trap}: {out:?}"
        );
        let entries = mods.entries();
        assert!(
            matches!(entries[0].status, Status::Failed(_)),
            "{trap}: {:?}",
            entries[0].status
        );
        assert_eq!(entries[1].status, Status::Running, "{trap}");
        assert_eq!(entries[2].status, Status::Running, "{trap}");
    }
}

fn assert_backend_queries(line: &str) {
    assert!(line.contains("classes=ghoul"), "{line}");
    assert!(line.contains("goals=hunt:0:1,guard:1:1,idle:2:0"), "{line}");
}

#[test]
fn api78_entity_ai_spawns_own_class_queries_near_and_rejects_capability_denied() {
    let fixture = Fixture::new();
    let mut mods = fixture.load();
    mods.drain();
    mods.set_snapshot(Fixture::snapshot(vec![mob(7, "first:ghoul")]));
    assert!(mods.drain().is_empty());

    let out = command(&mut mods, "entityai-spawn first:ghoul");
    let spawns: Vec<_> = out
        .iter()
        .filter_map(|o| match o {
            Output::Spawn { name, kind, .. } => Some((name.clone(), kind.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        spawns,
        vec![("first".into(), "first:ghoul".into())],
        "{out:?}"
    );

    let out = command(&mut mods, "entityai-near");
    let lines = broadcasts(&out);
    assert_eq!(lines.len(), 1, "{out:?}");
    assert_eq!(lines[0].1, "near=first:ghoul#7");

    // Capability-denied: manifest lacks `entity-ai` while the component imports it.
    let imports = horizon_mods::api_level::imports(&components()[0]).unwrap();
    assert!(
        imports.iter().any(|f| f.starts_with("entity-ai.")),
        "{imports:?}"
    );
    let denied_dir = fixture.dir.join("denied");
    fs::create_dir(&denied_dir).unwrap();
    fs::write(
        denied_dir.join("horizon-mod.toml"),
        "id='denied'\nname='denied'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['players','entities']\nexperimental=['players','entities']\n",
    )
    .unwrap();
    fs::write(denied_dir.join("mod.wasm"), &components()[0]).unwrap();
    let denied = Mods::load_for(
        Runs::Server,
        &[denied_dir, fixture.paths[2].clone()],
        |_| true,
        |_| false,
    );
    let entries = denied.entries();
    assert!(
        matches!(&entries[0].status, Status::Failed(reason) if reason.contains("entity-ai")),
        "{:?}",
        entries[0].status
    );
    assert_eq!(entries[1].status, Status::Running);

    // Old mod built before API 78 still loads and ticks without entity-ai.
    let old_imports = horizon_mods::api_level::imports(&components()[1]).unwrap();
    assert!(
        !old_imports.iter().any(|f| f.starts_with("entity-ai.")),
        "{old_imports:?}"
    );
    assert!(
        old_imports
            .iter()
            .all(|f| horizon_mods::api_level::level_of(f).is_some_and(|l| l <= 77))
    );
    let mut old_mods = Mods::load_for(
        Runs::Server,
        &[fixture.paths[2].clone()],
        |_| true,
        |_| false,
    );
    assert_eq!(old_mods.entries()[0].status, Status::Running);
    old_mods.set_snapshot(Fixture::snapshot(vec![]));
    old_mods.drain();
    old_mods.server_tick(2);
    assert!(
        !old_mods
            .drain()
            .iter()
            .any(|o| matches!(o, Output::EntityClass { .. }))
    );
}
