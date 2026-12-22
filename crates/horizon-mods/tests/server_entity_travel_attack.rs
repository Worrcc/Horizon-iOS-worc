//! Behavioural tests for API 99 entity travel, attack, entity ticks, spawn
//! vetoes, block-entity ticks, custom villager roles, shared item prototypes,
//! subscriptions, trap isolation, per-tick budgets (per-player for attacks),
//! capability denial and legacy instantiation.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    ENTITY_TICK_CALLS_PER_TICK, ENTITY_TRAVEL_ATTACK_CALLS_PER_TICK,
    ENTITY_TRAVEL_SPAWN_CALLS_PER_TICK, GameMode, Mods, Output, Package, Runs, ServerPlayer,
    Snapshot, Status, TravelDecision, manifest::componentize,
};
use std::{fs, path::PathBuf, sync::OnceLock};

const FIXTURE: &str = "fixtures/ports/server-entity-travel-attack";
const LEGACY: &str = "fixtures/ports/server-entity-travel-attack-legacy";

#[path = "../../../fixtures/ports/server-entity-travel-attack/test_support.rs"]
mod test_support;
use test_support::{build_wasm, root};

struct Packages {
    normal: Vec<u8>,
    second: Vec<u8>,
    trap: Vec<u8>,
    denied: Vec<u8>,
    legacy: Vec<u8>,
}

fn packages() -> &'static Packages {
    static PACKAGES: OnceLock<Packages> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let root = root();
        let manifest = fs::read_to_string(root.join(FIXTURE).join("horizon-mod.toml")).unwrap();
        let core = build_wasm(FIXTURE, None);
        let wasm = componentize(&core).unwrap();
        let normal = Package::write(&manifest, &wasm).unwrap();
        let second_manifest = manifest.replace(
            "id = \"server_entity_travel_attack_fixture\"",
            "id = \"server_entity_travel_attack_second\"",
        );
        let second = Package::write(&second_manifest, &wasm).unwrap();
        let denied_manifest = manifest
            .replace(
                "capabilities = [\"players\", \"server-entity-travel-attack\"]",
                "capabilities = [\"players\"]",
            )
            .replace("experimental = [\"server-entity-travel-attack\"]", "");
        let denied = Package::write(&denied_manifest, &wasm).unwrap();
        let trap_core = build_wasm(FIXTURE, Some("trap"));
        let trap_manifest = manifest.replace(
            "id = \"server_entity_travel_attack_fixture\"",
            "id = \"server_entity_travel_attack_trap\"",
        );
        let trap = Package::write(&trap_manifest, &componentize(&trap_core).unwrap()).unwrap();
        let legacy_manifest =
            fs::read_to_string(root.join(LEGACY).join("horizon-mod.toml")).unwrap();
        let legacy_core = build_wasm(LEGACY, None);
        let legacy =
            Package::write(&legacy_manifest, &componentize(&legacy_core).unwrap()).unwrap();
        Packages {
            normal,
            second,
            trap,
            denied,
            legacy,
        }
    })
}

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-eta-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, id: &str) -> PathBuf {
        self.0.join(format!("{id}.hmod"))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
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

fn load(temp: &Temp, packages: &[(&str, &[u8])], tick: u64) -> Mods {
    let mut paths = Vec::new();
    for (name, bytes) in packages {
        let path = temp.path(name);
        fs::write(&path, bytes).unwrap();
        paths.push(path);
    }
    let mut mods = Mods::load_for(Runs::Server, &paths, |_| true, |_| false);
    assert!(
        mods.entries().iter().all(|e| e.status == Status::Running),
        "{:?}",
        mods.entries()
            .iter()
            .map(|e| (e.manifest.as_ref().map(|m| m.id.clone()), &e.status))
            .collect::<Vec<_>>()
    );
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    });
    mods.drain();
    mods
}

fn broadcasts(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

fn command(mods: &mut Mods, text: &str) {
    assert!(mods.server_command(&player(), &format!("eta {text}")));
}

fn next_tick(mods: &mut Mods, tick: u64) {
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    });
    mods.drain();
}

#[test]
fn registries_and_all_hooks_deliver_exact_arguments_and_decisions() {
    let temp = Temp::new("callbacks");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 1);
    let mut tick = 1;

    let roles = mods.villager_roles();
    assert_eq!(roles.len(), 1);
    assert_eq!(
        roles[0].id,
        "server_entity_travel_attack_fixture:farmer_role"
    );
    assert_eq!(roles[0].name, "Fixture Farmer");
    assert_eq!(roles[0].work_block, "minecraft:composter");
    assert_eq!(roles[0].biome, "minecraft:plains");
    let prototypes = mods.item_prototypes();
    assert_eq!(prototypes.len(), 1);
    assert_eq!(
        prototypes[0].id,
        "server_entity_travel_attack_fixture:ruby_pick"
    );
    assert_eq!(prototypes[0].item, "minecraft:diamond_pickaxe");
    assert_eq!(prototypes[0].components, Some(vec![1, 2, 3]));

    assert!(mods.attack_entity(
        "minecraft:overworld",
        Some(7),
        42,
        "minecraft:zombie",
        "minecraft:iron_sword"
    ));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta attack minecraft:overworld 7 42 minecraft:zombie minecraft:iron_sword"]
    );
    assert!(!mods.attack_entity(
        "minecraft:overworld",
        None,
        43,
        "minecraft:cancel",
        "minecraft:air"
    ));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta attack minecraft:overworld - 43 minecraft:cancel minecraft:air"]
    );

    let allow = mods.travel_to_dimension(
        "minecraft:overworld",
        5,
        "minecraft:zombie",
        "minecraft:the_nether",
    );
    assert!(matches!(allow, TravelDecision::Allow));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta travel minecraft:overworld 5 minecraft:zombie minecraft:the_nether"]
    );
    let cancel = mods.travel_to_dimension(
        "minecraft:overworld",
        5,
        "minecraft:cancel",
        "minecraft:the_nether",
    );
    assert!(matches!(cancel, TravelDecision::Cancel));
    let redirect = mods.travel_to_dimension(
        "minecraft:overworld",
        5,
        "minecraft:redirect",
        "minecraft:the_nether",
    );
    assert!(matches!(redirect, TravelDecision::Redirect(ref to) if to == "minecraft:the_end"));
    assert_eq!(broadcasts(&mut mods).len(), 2);
    let bad = mods.travel_to_dimension(
        "minecraft:overworld",
        5,
        "minecraft:badredirect",
        "minecraft:the_nether",
    );
    assert!(matches!(bad, TravelDecision::Allow));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta travel minecraft:overworld 5 minecraft:badredirect minecraft:the_nether"]
    );

    tick += 1;
    next_tick(&mut mods, tick);
    assert!(mods.entity_tick_pre("minecraft:overworld", 11, "minecraft:zombie"));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta tick-pre minecraft:overworld 11 minecraft:zombie"]
    );
    assert!(!mods.entity_tick_pre("minecraft:overworld", 11, "minecraft:cancel"));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta tick-pre minecraft:overworld 11 minecraft:cancel"]
    );
    mods.entity_tick_post("minecraft:overworld", 11, "minecraft:zombie");
    assert_eq!(
        broadcasts(&mut mods),
        ["eta tick-post minecraft:overworld 11 minecraft:zombie"]
    );

    tick += 1;
    next_tick(&mut mods, tick);
    assert!(mods.finalize_spawn(
        "minecraft:overworld",
        "minecraft:cow",
        [1.0, 64.0, 2.0],
        "natural"
    ));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta finalize-spawn minecraft:overworld minecraft:cow 1,64,2 natural"]
    );
    assert!(!mods.finalize_spawn(
        "minecraft:overworld",
        "minecraft:cancel",
        [1.5, 64.5, -2.5],
        "natural"
    ));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta finalize-spawn minecraft:overworld minecraft:cancel 1.5,64.5,-2.5 natural"]
    );
    assert!(mods.mob_spawn(
        "minecraft:overworld",
        "minecraft:cow",
        [3.0, 70.0, 4.0],
        "scripted"
    ));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta mob-spawn minecraft:overworld minecraft:cow 3,70,4 scripted"]
    );
    assert!(!mods.mob_spawn(
        "minecraft:overworld",
        "minecraft:cancel",
        [3.0, 70.0, 4.0],
        "other"
    ));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta mob-spawn minecraft:overworld minecraft:cancel 3,70,4 other"]
    );

    tick += 1;
    next_tick(&mut mods, tick);
    assert!(mods.block_entity_tick("minecraft:overworld", [4, 65, -2], "minecraft:chest"));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta block-entity-tick minecraft:overworld 4 65 -2 minecraft:chest"]
    );
    assert!(!mods.block_entity_tick("minecraft:overworld", [4, 65, -2], "minecraft:cancel"));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta block-entity-tick minecraft:overworld 4 65 -2 minecraft:cancel"]
    );
}

#[test]
fn subscriptions_filter_families_and_first_cancel_short_circuits() {
    let temp = Temp::new("subs");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal), ("second", &p.second)], 2);
    assert!(mods.attack_entity("d", Some(1), 2, "k", "i"));
    assert!(mods.entity_tick_pre("d", 2, "k"));
    assert!(mods.block_entity_tick("d", [1, 2, 3], "b"));
    assert_eq!(broadcasts(&mut mods).len(), 6);

    assert!(!mods.attack_entity("d", Some(1), 2, "minecraft:cancel", "i"));
    let lines = broadcasts(&mut mods);
    assert_eq!(
        lines,
        ["eta attack d 1 2 minecraft:cancel i"],
        "first cancel stops later mods"
    );

    let temp_sub = Temp::new("subs-single");
    let mut mods = load(&temp_sub, &[("normal", &p.normal)], 9);
    let mut tick = 9;
    command(&mut mods, "none");
    assert!(mods.attack_entity("d", Some(1), 2, "k", "i"));
    assert!(matches!(
        mods.travel_to_dimension("d", 2, "k", "t"),
        TravelDecision::Allow
    ));
    assert!(mods.entity_tick_pre("d", 2, "k"));
    mods.entity_tick_post("d", 2, "k");
    assert!(mods.finalize_spawn("d", "k", [0., 0., 0.], "natural"));
    assert!(mods.mob_spawn("d", "k", [0., 0., 0.], "natural"));
    assert!(mods.block_entity_tick("d", [0, 0, 0], "b"));
    let lines = broadcasts(&mut mods);
    assert!(lines.is_empty(), "all disabled: {lines:?}");

    for family in [
        "attack",
        "travel",
        "tick-pre",
        "tick-post",
        "finalize-spawn",
        "mob-spawn",
        "block-entity-tick",
    ] {
        tick += 1;
        next_tick(&mut mods, tick);
        command(&mut mods, family);
        for call_index in 0..7 {
            match call_index {
                0 => assert!(mods.attack_entity("d", Some(1), 2, "k", "i")),
                1 => assert!(matches!(
                    mods.travel_to_dimension("d", 2, "k", "t"),
                    TravelDecision::Allow
                )),
                2 => assert!(mods.entity_tick_pre("d", 2, "k")),
                3 => mods.entity_tick_post("d", 2, "k"),
                4 => assert!(mods.finalize_spawn("d", "k", [0., 0., 0.], "natural")),
                5 => assert!(mods.mob_spawn("d", "k", [0., 0., 0.], "natural")),
                _ => assert!(mods.block_entity_tick("d", [0, 0, 0], "b")),
            }
        }
        let lines = broadcasts(&mut mods);
        assert_eq!(lines.len(), 1, "{family} only: {lines:?}");
    }
}

#[test]
fn trap_discards_outputs_stops_only_that_mod_and_fails_open() {
    let temp = Temp::new("trap");
    let p = packages();
    let mut mods = load(&temp, &[("trap", &p.trap), ("normal", &p.normal)], 3);
    let trap_id = "server_entity_travel_attack_trap".to_owned();

    assert!(
        mods.attack_entity(
            "minecraft:overworld",
            Some(1),
            2,
            "minecraft:zombie",
            "stone"
        ),
        "trapped decision fails open"
    );
    let outputs = mods.drain();
    let lines = outputs
        .iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        lines,
        ["eta attack minecraft:overworld 1 2 minecraft:zombie stone"],
        "trapped mod output is discarded"
    );
    assert!(!lines.contains(&"trap output"));
    assert!(outputs.iter().any(|o| matches!(o, Output::Stopped { .. })));
    let entries = mods.entries();
    assert!(
        entries
            .iter()
            .any(|e| e.manifest.as_ref().is_some_and(|m| m.id == trap_id)
                && matches!(e.status, Status::Failed(_)))
    );
    assert!(entries.iter().any(
        |e| e.manifest.as_ref().is_some_and(|m| m.id != trap_id) && e.status == Status::Running
    ));
    assert!(
        !mods.attack_entity(
            "minecraft:overworld",
            Some(1),
            2,
            "minecraft:cancel",
            "stone"
        ),
        "remaining mod still cancels"
    );
    let lines = broadcasts(&mut mods);
    assert_eq!(
        lines,
        ["eta attack minecraft:overworld 1 2 minecraft:cancel stone"]
    );

    // Observe callbacks discard trapped output too.
    let temp2 = Temp::new("trap-observe");
    let mut mods = load(&temp2, &[("trap", &p.trap), ("normal", &p.normal)], 4);
    mods.entity_tick_post("minecraft:overworld", 9, "minecraft:zombie");
    let outputs = mods.drain();
    let lines = outputs
        .iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        lines,
        ["eta tick-post minecraft:overworld 9 minecraft:zombie"]
    );
    assert!(!lines.contains(&"trap output"));
    assert!(outputs.iter().any(|o| matches!(o, Output::Stopped { .. })));
}

/// Attacking is a player's doing: a player who attacks faster than the
/// allowance stops hearing the attack hook for the rest of the tick (their
/// attack is refused, fail-closed), the mod keeps running, and another
/// player's allowance is untouched.
#[test]
fn one_players_attack_flood_refuses_only_that_player_and_keeps_the_mod() {
    let temp = Temp::new("budget");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 5);
    for _ in 0..ENTITY_TRAVEL_ATTACK_CALLS_PER_TICK {
        assert!(mods.attack_entity_for(Some("alice"), "d", None, 1, "k", "i"));
    }
    assert_eq!(broadcasts(&mut mods).len(), ENTITY_TRAVEL_ATTACK_CALLS_PER_TICK);
    assert!(
        !mods.attack_entity_for(Some("alice"), "d", None, 1, "k", "i"),
        "past the allowance the call is refused"
    );
    let outputs = mods.drain();
    assert!(
        outputs
            .iter()
            .all(|o| !matches!(o, Output::Broadcast { .. })),
        "the refused attack never reaches the mod"
    );
    assert!(
        !outputs.iter().any(|o| matches!(o, Output::Stopped { .. })),
        "the mod is not stopped"
    );
    assert_eq!(mods.entries()[0].status, Status::Running, "mod keeps running");

    // Another player's attack in the same tick still reaches the mod.
    assert!(mods.attack_entity_for(Some("bob"), "d", None, 2, "k", "i"));
    assert_eq!(
        broadcasts(&mut mods),
        ["eta attack d - 2 k i"],
        "bob's allowance is his own"
    );
    for _ in 0..ENTITY_TRAVEL_ATTACK_CALLS_PER_TICK - 1 {
        assert!(mods.attack_entity_for(Some("bob"), "d", None, 2, "k", "i"));
    }
    mods.drain();
    assert!(!mods.attack_entity_for(Some("bob"), "d", None, 2, "k", "i"));
    assert_eq!(mods.entries()[0].status, Status::Running);

    // The next tick starts both allowances afresh.
    next_tick(&mut mods, 6);
    assert!(mods.attack_entity_for(Some("alice"), "d", None, 1, "k", "i"));
    assert!(mods.attack_entity_for(Some("bob"), "d", None, 1, "k", "i"));
}

#[test]
fn capability_denied_refuses_load_and_legacy_mod_still_instantiates() {
    let temp = Temp::new("denied");
    let p = packages();
    let denied_path = temp.path("denied");
    fs::write(&denied_path, &p.denied).unwrap();
    let mods = Mods::load_for(Runs::Server, &[denied_path], |_| true, |_| false);
    let entry = &mods.entries()[0];
    assert!(
        matches!(&entry.status, Status::Failed(reason) if reason.contains("uses capability server-entity-travel-attack")),
        "{:?}",
        entry.status
    );
    assert!(mods.villager_roles().is_empty());
    assert!(mods.item_prototypes().is_empty());

    let temp2 = Temp::new("legacy");
    let mut mods = load(&temp2, &[("legacy", &p.legacy)], 6);
    assert!(mods.server_command(&player(), "eta-legacy"));
    let outputs = mods.drain();
    assert!(
        outputs
            .iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. } if text == "legacy ok"))
    );
}

/// The number of entities, spawns and trips is the world's: a mod that hears
/// them all keeps running, and only misses those past the tick's budget.
#[test]
fn a_busy_world_skips_callbacks_past_the_budget_and_keeps_the_mod() {
    let temp = Temp::new("busy");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 7);
    // More than 129 entities, told before and after they tick.
    for id in 0..1000 {
        assert!(mods.entity_tick_pre("d", id, "k"));
    }
    for id in 0..1000 {
        mods.entity_tick_post("d", id, "k");
    }
    assert_eq!(broadcasts(&mut mods).len(), 2000);
    assert!(!mods.entity_tick_pre("d", 0, "minecraft:cancel"));

    let cancelled = |mods: &mut Mods, family: &str| match family {
        "tick" => !mods.entity_tick_pre("d", 0, "minecraft:cancel"),
        "block" => !mods.block_entity_tick("d", [0; 3], "minecraft:cancel"),
        "spawn" => !mods.mob_spawn("d", "minecraft:cancel", [0.; 3], "natural"),
        _ => matches!(
            mods.travel_to_dimension("d", 0, "minecraft:cancel", "t"),
            TravelDecision::Cancel
        ),
    };
    let limits = [
        ("tick", ENTITY_TICK_CALLS_PER_TICK),
        ("block", ENTITY_TICK_CALLS_PER_TICK),
        ("spawn", ENTITY_TRAVEL_SPAWN_CALLS_PER_TICK),
        ("travel", ENTITY_TRAVEL_SPAWN_CALLS_PER_TICK),
    ];
    next_tick(&mut mods, 8);
    for (family, limit) in limits {
        for _ in 0..limit {
            assert!(cancelled(&mut mods, family), "{family} within the budget");
        }
        assert!(!cancelled(&mut mods, family), "{family} past the budget");
        assert_eq!(broadcasts(&mut mods).len(), limit, "{family}");
    }
    assert!(!mods.attack_entity("d", None, 1, "minecraft:cancel", "i"));
    assert_eq!(mods.entries()[0].status, Status::Running);
    next_tick(&mut mods, 9);
    for (family, _) in limits {
        assert!(cancelled(&mut mods, family), "{family} in the next tick");
    }
}

#[test]
fn registrations_are_handed_to_the_engine_once_per_change() {
    let temp = Temp::new("take");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 10);
    let (roles, prototypes) = mods.take_entity_registrations().unwrap();
    assert_eq!((roles.len(), prototypes.len()), (1, 1));
    assert!(mods.take_entity_registrations().is_none());
    command(&mut mods, "register");
    let (roles, prototypes) = mods.take_entity_registrations().unwrap();
    assert_eq!((roles.len(), prototypes.len()), (2, 2));
    assert!(mods.clear_entity_travel_attack_edits("server_entity_travel_attack_fixture"));
    let (roles, prototypes) = mods.take_entity_registrations().unwrap();
    assert!(roles.is_empty() && prototypes.is_empty());
    assert!(mods.take_entity_registrations().is_none());
}

/// The game asks before it builds a snapshot for a callback.
#[test]
fn each_family_is_wanted_only_while_it_is_subscribed() {
    let temp = Temp::new("wants");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 11);
    let wants = |mods: &Mods| {
        [
            mods.wants_entity_attack_callbacks(),
            mods.wants_entity_travel_callbacks(),
            mods.wants_entity_tick_pre_callbacks(),
            mods.wants_entity_tick_post_callbacks(),
            mods.wants_finalize_spawn_callbacks(),
            mods.wants_mob_spawn_callbacks(),
            mods.wants_block_entity_tick_callbacks(),
        ]
    };
    assert_eq!(wants(&mods), [true; 7]);
    command(&mut mods, "none");
    assert_eq!(wants(&mods), [false; 7]);
    for (i, family) in [
        "attack",
        "travel",
        "tick-pre",
        "tick-post",
        "finalize-spawn",
        "mob-spawn",
        "block-entity-tick",
    ]
    .into_iter()
    .enumerate()
    {
        command(&mut mods, family);
        assert_eq!(wants(&mods), std::array::from_fn(|k| k == i), "{family}");
    }
}
