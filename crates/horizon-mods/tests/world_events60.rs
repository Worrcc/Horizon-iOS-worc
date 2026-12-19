#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    DeathPoint, DeathStack, GameMode, Mods, Output, Runs, ServerPlayer, Snapshot, Status,
    manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};
const DIM: &str = "minecraft:the_nether";
const KIND: &str = "minecraft:zombie";

fn components() -> &'static [Vec<u8>; 2] {
    static WASM: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    WASM.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("shared CARGO_TARGET_DIR"));
        let mut cores = ["world-events60", "gap-lifecycle/server"].map(|dir| {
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
            let name = if dir == "world-events60" {
                "port_world_events60"
            } else {
                "port_gap_lifecycle_server"
            };
            fs::read(target.join(format!("wasm32-unknown-unknown/release/{name}.wasm"))).unwrap()
        });
        let (stripped, mut metadata) = wit_component::metadata::decode(&cores[1]).unwrap();
        for (_, interface) in metadata.resolve.interfaces.iter_mut() {
            if interface.name.as_deref() == Some("server-events") {
                interface.functions.retain(|name, _| {
                    ![
                        "player-logging-in",
                        "player-changed-dimension",
                        "chunk-loaded",
                        "chunk-unloaded",
                        "entity-spawned",
                        "entity-untracked",
                        "living-damage",
                        "living-damaged",
                        "entity-loot",
                    ]
                    .contains(&name.as_str())
                });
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
            "horizon-world60-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let mut paths = Vec::new();
        for (id, wasm) in [
            ("first", &components()[0]),
            ("second", &components()[0]),
            ("legacy", &components()[1]),
        ] {
            let path = dir.join(id);
            fs::create_dir(&path).unwrap();
            fs::write(path.join("horizon-mod.toml"), format!(
                "id='{id}'\nname='{id}'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['world','players']\nexperimental=['world','players']\n")).unwrap();
            fs::write(path.join("mod.wasm"), wasm).unwrap();
            paths.push(path);
        }
        Self { dir, paths }
    }
    fn load(&self, reverse: bool) -> Mods {
        let mut paths = self.paths.clone();
        if reverse {
            paths.swap(0, 1);
        }
        let mut mods = Mods::load_for(Runs::Server, &paths, |_| true, |_| false);
        assert!(mods.entries().iter().all(|e| e.status == Status::Running));
        mods.set_snapshot(Snapshot {
            tick: 7,
            players: vec![player()],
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
fn stack(item: &str, count: u32) -> DeathStack {
    DeathStack {
        item: item.into(),
        count,
        components: None,
    }
}
fn lines(mods: &mut Mods) -> Vec<(String, String)> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { name, text } => Some((name, text)),
            Output::Stopped { .. } => None,
            o => panic!("unexpected {o:?}"),
        })
        .collect()
}
fn mode(mods: &mut Mods, mode: &str) {
    assert!(mods.server_command(&player(), &format!("world60 {mode}")));
    assert!(mods.drain().is_empty());
}
fn fire(mods: &mut Mods, event: &str) {
    match event {
        "login" => {
            mods.player_logging_in("Alice", "127.0.0.1:1234");
        }
        "dimension" => mods.player_changed_dimension(
            &player(),
            "minecraft:overworld",
            DIM,
            DeathPoint {
                x: 1.,
                y: 64.,
                z: 2.,
            },
        ),
        "load" => mods.chunk_loaded(DIM, [-2, 3], true),
        "unload" => mods.chunk_unloaded(DIM, [-2, 3]),
        "spawn" => mods.entity_spawned(DIM, 42, KIND, false),
        "untrack" => mods.entity_untracked(DIM, 42, KIND),
        "before" => {
            mods.living_damage(DIM, 42, KIND, Some(7), 20., "minecraft:magic");
        }
        "after" => mods.living_damaged(DIM, 42, KIND, Some(7), 5., "minecraft:magic"),
        "loot" => mods.entity_loot(DIM, 42, KIND, &mut vec![stack("minecraft:stone", 3)]),
        _ => unreachable!(),
    }
}
const EVENTS: [&str; 9] = [
    "login",
    "dimension",
    "load",
    "unload",
    "spawn",
    "untrack",
    "before",
    "after",
    "loot",
];

#[test]
fn all_symbols_fire_in_load_order_and_old_exports_are_silent() {
    let fixture = Fixture::new();
    assert!(
        horizon_mods::api_level::imports(&components()[1])
            .unwrap()
            .iter()
            .all(|f| horizon_mods::api_level::level_of(f).is_some_and(|l| l <= 59))
    );
    for reverse in [false, true] {
        let mut mods = fixture.load(reverse);
        for event in EVENTS {
            fire(&mut mods, event);
            let out = lines(&mut mods);
            assert_eq!(out.len(), 2, "{event}: {out:?}");
            assert_eq!(
                out.iter().map(|o| o.0.as_str()).collect::<Vec<_>>(),
                if reverse {
                    vec!["second", "first"]
                } else {
                    vec!["first", "second"]
                }
            );
            assert!(out.iter().all(|o| o.1.starts_with(event)));
            let expected = match event {
                "login" => "login Alice 127.0.0.1:1234".into(),
                "dimension" => format!("dimension alice minecraft:overworld {DIM} 1 64 2"),
                "load" => format!("load {DIM} -2 3 true"),
                "unload" => format!("unload {DIM} -2 3"),
                "spawn" => format!("spawn {DIM} 42 {KIND} false"),
                "untrack" => format!("untrack {DIM} 42 {KIND}"),
                "before" => format!("before {DIM} 42 {KIND} Some(7) 20 minecraft:magic"),
                "after" => format!("after {DIM} 42 {KIND} Some(7) 5 minecraft:magic"),
                "loot" => format!("loot {DIM} 42 {KIND} 1"),
                _ => unreachable!(),
            };
            assert_eq!(out[0].1, expected);
        }
    }
}
#[test]
fn cancel_modify_and_loot_composition_feed_the_api38_claimant() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    assert_eq!(
        mods.living_damage(DIM, 42, KIND, None, 20., "minecraft:magic"),
        Some(5.)
    );
    let out = lines(&mut mods);
    assert!(out[1].1.contains("None 10 minecraft:magic"));
    for invalid in ["nan", "infinite", "negative"] {
        mode(&mut mods, invalid);
        assert_eq!(
            mods.living_damage(DIM, 42, KIND, None, 20., "minecraft:magic"),
            Some(10.)
        );
        mods.drain();
    }
    mode(&mut mods, "cancel");
    assert_eq!(
        mods.living_damage(DIM, 42, KIND, None, 20., "minecraft:magic"),
        None
    );
    assert_eq!(lines(&mut mods).len(), 1);
    let mut drops = vec![stack("minecraft:stone", 3)];
    mods.entity_loot(DIM, 42, KIND, &mut drops);
    assert!(drops.is_empty());
    assert_eq!(lines(&mut mods).len(), 1);
    mode(&mut mods, "deny");
    assert_eq!(
        mods.player_logging_in("Alice", "local"),
        Some("fixture denial".into())
    );
    assert_eq!(lines(&mut mods).len(), 1);
    mode(&mut mods, "bad-deny");
    assert_eq!(
        mods.player_logging_in("Alice", "local"),
        Some(String::new())
    );
    mods.drain();
    mode(&mut mods, "claim");
    let mut drops = vec![stack("minecraft:stone", 3), stack("minecraft:dirt", 2)];
    mods.entity_loot(DIM, 42, KIND, &mut drops);
    assert_eq!(
        drops,
        vec![stack("minecraft:diamond", 3), stack("minecraft:diamond", 3)]
    );
    assert!(mods.player_died(
        &player(),
        DIM,
        DeathPoint {
            x: 1.,
            y: 64.,
            z: 2.
        },
        drops,
        "first"
    ));
    assert!(lines(&mut mods).iter().any(|o| o.1 == "claimed 2 3"));
}
#[test]
fn invalid_edits_are_atomic_and_large_vanilla_lists_bypass_unchanged() {
    let fixture = Fixture::new();
    for invalid in [
        "oversized",
        "invalid-count",
        "invalid-id",
        "too-many",
        "overflow",
    ] {
        let mut mods = fixture.load(false);
        mode(&mut mods, invalid);
        let mut drops = vec![stack("minecraft:stone", 3), stack("minecraft:dirt", 2)];
        mods.entity_loot(DIM, 42, KIND, &mut drops);
        assert_eq!(
            drops,
            vec![stack("minecraft:dirt", 2), stack("minecraft:diamond", 3)],
            "{invalid}"
        );
    }
    let mut mods = fixture.load(false);
    let original = vec![stack("minecraft:stone", 3); 257];
    let mut drops = original.clone();
    mods.entity_loot(DIM, 42, KIND, &mut drops);
    assert_eq!(drops, original);
    assert!(mods.drain().is_empty());
}
#[test]
fn host_validation_rejects_one_edit_without_losing_the_input() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    let mut drops = vec![stack("minecraft:stone", 3)];
    mods.entity_loot_checked(DIM, 42, KIND, &mut drops, |_| false);
    assert_eq!(drops, [stack("minecraft:stone", 3)]);
    assert_eq!(lines(&mut mods).len(), 2);
    mode(&mut mods, "oversized");
    let validations = std::cell::Cell::new(0);
    mods.entity_loot_checked(DIM, 42, KIND, &mut drops, |_| {
        validations.set(validations.get() + 1);
        true
    });
    assert_eq!(
        validations.get(),
        1,
        "oversized patches never reach the host decoder"
    );
    assert_eq!(drops, [stack("minecraft:diamond", 2)]);
}
#[test]
fn every_family_is_opt_in_bounded_and_resets_next_tick() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    mode(&mut mods, "off");
    for event in EVENTS {
        fire(&mut mods, event);
        assert_eq!(
            lines(&mut mods)
                .iter()
                .map(|o| o.0.as_str())
                .collect::<Vec<_>>(),
            ["second"]
        );
    }
    mode(&mut mods, "on");
    mods.set_snapshot(Snapshot {
        tick: 8,
        ..Default::default()
    });
    for _ in 0..33 {
        for event in EVENTS {
            fire(&mut mods, event);
        }
    }
    assert_eq!(lines(&mut mods).len(), 32 * 9 * 2);
    for event in EVENTS {
        fire(&mut mods, event);
    }
    assert!(mods.drain().is_empty());
    mods.set_snapshot(Snapshot {
        tick: 9,
        ..Default::default()
    });
    for event in EVENTS {
        fire(&mut mods, event);
        assert_eq!(lines(&mut mods).len(), 2);
    }
}
#[test]
fn every_optional_callback_isolates_traps_and_fuel_exhaustion() {
    let fixture = Fixture::new();
    for event in EVENTS {
        for failure in ["trap", "spin"] {
            let mut mods = fixture.load(false);
            mode(&mut mods, &format!("{failure}-{event}"));
            if event == "before" {
                assert_eq!(
                    mods.living_damage(DIM, 42, KIND, Some(7), 20., "minecraft:magic"),
                    Some(10.)
                );
            } else if event == "loot" {
                let mut drops = vec![stack("minecraft:stone", 3), stack("minecraft:dirt", 2)];
                mods.entity_loot(DIM, 42, KIND, &mut drops);
                assert_eq!(
                    drops,
                    [stack("minecraft:dirt", 2), stack("minecraft:diamond", 3)]
                );
            } else {
                fire(&mut mods, event);
            }
            assert!(
                matches!(mods.entries()[0].status, Status::Failed(_)),
                "{failure}-{event}"
            );
            assert_eq!(mods.entries()[1].status, Status::Running);
            assert_eq!(mods.entries()[2].status, Status::Running);
            assert_eq!(
                lines(&mut mods)
                    .iter()
                    .map(|o| o.0.as_str())
                    .collect::<Vec<_>>(),
                ["second"]
            );
        }
    }
}

#[test]
fn api74_entity_family_opt_ins_are_selective_and_cover_leave() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    mode(&mut mods, "families");
    for (id, kind) in [
        (10, "minecraft:tnt"),
        (11, "minecraft:falling_block"),
        (12, "minecraft:arrow"),
        (13, "minecraft:zombie"),
    ] {
        mods.entity_spawned(DIM, id, kind, false);
        mods.entity_untracked(DIM, id, kind);
    }
    let events = lines(&mut mods);
    for kind in [
        "minecraft:tnt",
        "minecraft:falling_block",
        "minecraft:arrow",
    ] {
        assert_eq!(
            events
                .iter()
                .filter(|(name, line)| name == "first" && line.contains(kind))
                .count(),
            2
        );
    }
    assert!(
        !events
            .iter()
            .any(|(name, line)| name == "first" && line.contains("minecraft:zombie"))
    );
    assert!(
        events
            .iter()
            .any(|(name, line)| name == "second" && line.contains("minecraft:zombie"))
    );
}
#[test]
fn world_capability_is_required_for_opt_in() {
    let fixture = Fixture::new();
    let manifest = fixture.paths[0].join("horizon-mod.toml");
    let text = fs::read_to_string(&manifest)
        .unwrap()
        .replace("'world',", "");
    fs::write(manifest, text).unwrap();
    let mods = Mods::load_for(Runs::Server, &fixture.paths, |_| true, |_| false);
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
}
