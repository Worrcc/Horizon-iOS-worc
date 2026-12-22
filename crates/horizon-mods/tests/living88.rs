//! Behavioural tests for API 88 living-entity combat callbacks: exact
//! arguments and decisions, subscription filtering, veto and replace
//! composition, trap isolation, per-tick budgets, capability denial and
//! legacy instantiation.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    GameMode, Mods, Output, Package, Runs, ServerPlayer, Snapshot, Status, manifest::componentize,
};
use std::{fs, path::PathBuf, sync::OnceLock};

const FIXTURE: &str = "fixtures/ports/living88";
const LEGACY: &str = "fixtures/ports/living88-legacy";

#[path = "../../../fixtures/ports/living88/test_support.rs"]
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
        let second_manifest = manifest.replace("id = \"living_fixture\"", "id = \"living_second\"");
        let second = Package::write(&second_manifest, &wasm).unwrap();
        let denied_manifest = manifest
            .replace(
                "capabilities = [\"players\", \"living\"]",
                "capabilities = [\"players\"]",
            )
            .replace(
                "experimental = [\"players\", \"living\"]",
                "experimental = [\"players\"]",
            );
        let denied = Package::write(&denied_manifest, &wasm).unwrap();
        let trap_core = build_wasm(FIXTURE, Some("trap"));
        let trap_manifest = manifest.replace("id = \"living_fixture\"", "id = \"living_trap\"");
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
            "horizon-living88-{name}-{}-{}",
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
    assert!(mods.server_command(&player(), &format!("living88 {text}")));
}

#[test]
fn living_callbacks_deliver_exact_arguments_and_decisions() {
    let temp = Temp::new("callbacks");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 1);

    // Veto families observe by default and rewrite on replace.
    assert!(mods.living_knockback("minecraft:overworld", 7, "minecraft:zombie", Some(3), 0.4));
    assert_eq!(
        broadcasts(&mut mods),
        ["living88 knockback minecraft:overworld 7 minecraft:zombie 3 0.4"]
    );
    assert!(
        !mods.living_knockback("minecraft:overworld", 7, "minecraft:cancel", Some(3), 0.4),
        "cancel removes the knockback"
    );
    assert!(mods.living_knockback("minecraft:overworld", 7, "minecraft:quiet", None, 0.4));

    assert_eq!(
        mods.living_falling("minecraft:overworld", 8, "minecraft:zombie", 4.0),
        Some(4.0)
    );
    assert_eq!(
        mods.living_falling("minecraft:overworld", 8, "minecraft:replace", 4.0),
        Some(0.5),
        "replace rewrites the fall distance"
    );
    assert_eq!(
        mods.living_falling("minecraft:overworld", 8, "minecraft:cancel", 4.0),
        None,
        "cancel skips the fall damage"
    );

    assert_eq!(
        mods.living_healing("minecraft:overworld", 8, "minecraft:zombie", 2.0),
        Some(2.0)
    );
    assert_eq!(
        mods.living_healing("minecraft:overworld", 8, "minecraft:replace", 2.0),
        Some(1.0)
    );
    assert_eq!(
        mods.living_healing("minecraft:overworld", 8, "minecraft:cancel", 2.0),
        None
    );

    assert!(
        !mods.living_shield_block("minecraft:overworld", 9, "minecraft:cancel", Some(3), 6.0),
        "cancel pierces the block"
    );
    assert!(mods.living_shield_block("minecraft:overworld", 9, "minecraft:zombie", None, 6.0));

    assert!(
        !mods.living_critical_hit("minecraft:overworld", Some(3), 10, "minecraft:cancel"),
        "cancel makes the hit a normal hit"
    );
    assert!(mods.living_critical_hit("minecraft:overworld", None, 10, "minecraft:zombie"));
    assert!(!mods.living_sweep_attack("minecraft:overworld", Some(3), 10, "minecraft:cancel"));
    assert!(mods.living_sweep_attack("minecraft:overworld", None, 10, "minecraft:zombie"));

    assert!(
        !mods.living_projectile_impact(
            "minecraft:overworld",
            11,
            "minecraft:cancel",
            Some(12),
            None
        ),
        "cancel ignores the projectile hit"
    );
    assert!(mods.living_projectile_impact(
        "minecraft:overworld",
        11,
        "minecraft:arrow",
        Some(12),
        Some((4, 65, -2))
    ));
    assert!(
        !mods.living_target_changed(
            "minecraft:overworld",
            13,
            "minecraft:cancel",
            Some(1),
            Some(2)
        ),
        "cancel keeps the old target"
    );
    assert!(mods.living_target_changed(
        "minecraft:overworld",
        13,
        "minecraft:zombie",
        Some(1),
        Some(2)
    ));
    assert!(mods.living_target_changed(
        "minecraft:overworld",
        13,
        "minecraft:zombie",
        Some(1),
        None
    ));

    // Observe families deliver their exact arguments.
    mods.living_breathe(
        "minecraft:overworld",
        14,
        "minecraft:zombie",
        300,
        300,
        false,
    );
    mods.living_breathe("minecraft:overworld", 14, "minecraft:zombie", 0, 300, true);
    mods.living_totem_used(
        "minecraft:overworld",
        14,
        "minecraft:zombie",
        "minecraft:totem_of_undying",
    );
    mods.living_equipment_changed(
        "minecraft:overworld",
        14,
        "minecraft:zombie",
        "mainhand",
        "-",
        "minecraft:iron_sword",
    );
    mods.living_mob_effect_changed(
        "minecraft:overworld",
        14,
        "minecraft:zombie",
        "minecraft:speed",
        true,
    );
    mods.living_mob_effect_changed(
        "minecraft:overworld",
        14,
        "minecraft:zombie",
        "minecraft:speed",
        false,
    );
    mods.living_arrow_nocked("alice", "minecraft:bow");
    mods.living_arrow_loosed("alice", "minecraft:bow", 0.75);
    assert_eq!(
        broadcasts(&mut mods),
        [
            "living88 knockback minecraft:overworld 7 minecraft:cancel 3 0.4",
            "living88 falling minecraft:overworld 8 minecraft:zombie 4",
            "living88 falling minecraft:overworld 8 minecraft:replace 4",
            "living88 falling minecraft:overworld 8 minecraft:cancel 4",
            "living88 healing minecraft:overworld 8 minecraft:zombie 2",
            "living88 healing minecraft:overworld 8 minecraft:replace 2",
            "living88 healing minecraft:overworld 8 minecraft:cancel 2",
            "living88 shield-block minecraft:overworld 9 minecraft:cancel 3 6",
            "living88 shield-block minecraft:overworld 9 minecraft:zombie -1 6",
            "living88 critical-hit minecraft:overworld 3 10 minecraft:cancel",
            "living88 critical-hit minecraft:overworld -1 10 minecraft:zombie",
            "living88 sweep-attack minecraft:overworld 3 10 minecraft:cancel",
            "living88 sweep-attack minecraft:overworld -1 10 minecraft:zombie",
            "living88 projectile-impact minecraft:overworld 11 minecraft:cancel 12 -",
            "living88 projectile-impact minecraft:overworld 11 minecraft:arrow 12 4,65,-2",
            "living88 target-changed minecraft:overworld 13 minecraft:cancel 1 2",
            "living88 target-changed minecraft:overworld 13 minecraft:zombie 1 2",
            "living88 target-changed minecraft:overworld 13 minecraft:zombie 1 -1",
            "living88 breathe minecraft:overworld 14 minecraft:zombie 300/300 false",
            "living88 breathe minecraft:overworld 14 minecraft:zombie 0/300 true",
            "living88 totem-used minecraft:overworld 14 minecraft:zombie minecraft:totem_of_undying",
            "living88 equipment-changed minecraft:overworld 14 minecraft:zombie mainhand -->minecraft:iron_sword",
            "living88 mob-effect-changed minecraft:overworld 14 minecraft:zombie minecraft:speed true",
            "living88 mob-effect-changed minecraft:overworld 14 minecraft:zombie minecraft:speed false",
            "living88 arrow-nocked alice minecraft:bow",
            "living88 arrow-loosed alice minecraft:bow 0.75",
        ]
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn living_subscriptions_filter_families_and_cancel_short_circuits_load_order() {
    let temp = Temp::new("subscriptions");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 1);

    command(&mut mods, "none");
    mods.drain();
    assert!(mods.living_knockback("minecraft:overworld", 7, "minecraft:zombie", None, 0.4));
    assert_eq!(
        mods.living_falling("minecraft:overworld", 8, "minecraft:cancel", 4.0),
        Some(4.0)
    );
    mods.living_breathe(
        "minecraft:overworld",
        14,
        "minecraft:zombie",
        300,
        300,
        false,
    );
    assert!(
        broadcasts(&mut mods).is_empty(),
        "unsubscribed families stay silent"
    );

    command(&mut mods, "knockback");
    mods.drain();
    mods.living_knockback("minecraft:overworld", 7, "minecraft:zombie", None, 0.4);
    assert_eq!(
        broadcasts(&mut mods),
        ["living88 knockback minecraft:overworld 7 minecraft:zombie -1 0.4"]
    );
    mods.living_falling("minecraft:overworld", 8, "minecraft:replace", 4.0);
    assert_eq!(
        mods.living_falling("minecraft:overworld", 8, "minecraft:replace", 4.0),
        Some(4.0),
        "unsubscribed falling is never replaced"
    );
    assert!(broadcasts(&mut mods).is_empty());

    command(&mut mods, "arrows");
    mods.drain();
    mods.living_arrow_nocked("alice", "minecraft:crossbow");
    assert_eq!(
        broadcasts(&mut mods),
        ["living88 arrow-nocked alice minecraft:crossbow"]
    );
    mods.living_arrow_loosed("alice", "minecraft:crossbow", 1.0);
    assert_eq!(
        broadcasts(&mut mods),
        ["living88 arrow-loosed alice minecraft:crossbow 1"]
    );

    // Load order: the first cancel wins and later mods hear nothing; the
    // second mod sees the first mod's replacement.
    let temp2 = Temp::new("order");
    let mut mods = load(&temp2, &[("first", &p.normal), ("second", &p.second)], 1);
    assert_eq!(
        mods.living_falling("minecraft:overworld", 8, "minecraft:replace", 4.0),
        Some(0.5)
    );
    assert_eq!(broadcasts(&mut mods).len(), 2);
    assert!(
        !mods.living_knockback("minecraft:overworld", 7, "minecraft:cancel", None, 0.4),
        "the first cancel wins"
    );
    assert_eq!(broadcasts(&mut mods).len(), 1);
    assert!(
        mods.living_knockback("minecraft:overworld", 7, "minecraft:zombie", None, 0.4),
        "an allow reaches both mods"
    );
    assert_eq!(broadcasts(&mut mods).len(), 2);
}

fn trapped(case: &str) {
    let temp = Temp::new(case);
    let p = packages();
    let mut mods = load(&temp, &[("trap", &p.trap), ("normal", &p.normal)], 1);
    match case {
        "knockback" => assert!(mods.living_knockback("d", 1, "k", None, 0.4)),
        "breathe" => mods.living_breathe("d", 1, "k", 300, 300, false),
        "shield" => assert!(mods.living_shield_block("d", 1, "k", None, 6.0)),
        "arrows" => mods.living_arrow_nocked("alice", "minecraft:bow"),
        _ => unreachable!(),
    }
    let entries = mods.entries();
    assert!(
        matches!(entries[0].status, Status::Failed(_)),
        "{:?}",
        entries[0].status
    );
    assert_eq!(entries[1].status, Status::Running);
    let outputs = mods.drain();
    assert!(
        outputs.iter().any(|o| matches!(o, Output::Stopped { .. })),
        "{outputs:?}"
    );
    assert!(
        !outputs.iter().any(|o| matches!(
            o,
            Output::Broadcast { text, .. } if text.contains("trap output")
        )),
        "trapped output must be discarded: {outputs:?}"
    );
}

#[test]
fn living_veto_trap_fails_open_stops_only_that_mod_and_discards_outputs() {
    trapped("knockback");
    trapped("shield");
}

#[test]
fn living_observe_trap_stops_only_that_mod_and_discards_outputs() {
    trapped("breathe");
    trapped("arrows");
}

#[test]
fn living_budget_overrun_keeps_the_mod_and_cancels_what_players_can_flood() {
    let temp = Temp::new("budget");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 1);
    let limit = horizon_mods::LIVING_CALLS_PER_TICK;
    let quiet = "minecraft:quiet";
    for _ in 0..limit {
        assert!(mods.living_knockback("d", 1, quiet, None, 0.4));
        assert!(mods.living_critical_hit("d", None, 1, quiet));
        assert!(mods.living_sweep_attack("d", None, 1, quiet));
        assert!(mods.living_projectile_impact("d", 1, quiet, None, None));
        assert_eq!(mods.living_falling("d", 1, "minecraft:cancel", 4.0), None);
    }
    // Attacks and shots: a flood gains nothing.
    assert!(!mods.living_knockback("d", 1, quiet, None, 0.4));
    assert!(!mods.living_critical_hit("d", None, 1, quiet));
    assert!(!mods.living_sweep_attack("d", None, 1, quiet));
    assert!(!mods.living_projectile_impact("d", 1, quiet, None, None));
    // The world's doing: skipped.
    assert_eq!(mods.living_falling("d", 1, "minecraft:cancel", 4.0), Some(4.0));
    // Another family has its own budget.
    assert_eq!(mods.living_healing("d", 1, "minecraft:cancel", 1.0), None);
    let outputs = mods.drain();
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(!outputs.iter().any(|o| matches!(o, Output::Stopped { .. })));
    mods.set_snapshot(Snapshot {
        tick: 2,
        ..Default::default()
    });
    assert!(mods.living_knockback("d", 1, quiet, None, 0.4));
    assert_eq!(mods.living_falling("d", 1, "minecraft:cancel", 4.0), None);
}

#[test]
fn breathe_hears_a_busy_world_and_leaves_the_vetoes_their_budget() {
    let temp = Temp::new("breathe");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal)], 1);
    let limit = horizon_mods::BREATHE_CALLS_PER_TICK;
    for entity in 0..limit as i32 + 10 {
        mods.living_breathe("d", entity, "minecraft:cow", 300, 300, false);
    }
    assert_eq!(broadcasts(&mut mods).len(), limit);
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(!mods.living_knockback("d", 1, "minecraft:cancel", None, 0.4));
}

#[test]
fn missing_living_capability_is_refused_at_load() {
    let temp = Temp::new("denied");
    let p = packages();
    let path = temp.path("denied");
    fs::write(&path, &p.denied).unwrap();
    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    let status = &mods.entries()[0].status;
    assert!(
        matches!(status, Status::Failed(reason) if reason.contains("uses capability living, missing from horizon-mod.toml")),
        "{status:?}"
    );
}

#[test]
fn legacy_component_still_instantiates_and_runs_alongside_living_events() {
    let temp = Temp::new("legacy");
    let p = packages();
    let mut mods = load(&temp, &[("normal", &p.normal), ("legacy", &p.legacy)], 1);
    assert_eq!(mods.entries().len(), 2);
    assert!(mods.living_knockback("minecraft:overworld", 7, "minecraft:zombie", None, 0.4));
    let lines = broadcasts(&mut mods);
    assert_eq!(
        lines,
        ["living88 knockback minecraft:overworld 7 minecraft:zombie -1 0.4"]
    );
    assert!(mods.server_command(&player(), "legacy ping"));
    let outputs = mods.drain();
    assert!(
        outputs
            .iter()
            .any(|o| matches!(o, Output::Reply { text, .. } if text == "pong")),
        "{outputs:?}"
    );
    assert!(
        outputs
            .iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. } if text == "legacy ok")),
        "{outputs:?}"
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert_eq!(mods.entries()[1].status, Status::Running);
}
