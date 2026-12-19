use super::*;
use horizon_mods::{DeathStack, RegistryReadData, ServerRegistries};

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        x: 0.0,
        y: 64.0,
        z: 0.0,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.0,
    }
}

fn setup(package: &str) -> (Mods, ServerPlayer) {
    let mut mods = load(package);
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    let player = player();
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player.clone()],
        ..Default::default()
    });
    mods.drain();
    (mods, player)
}

#[test]
fn api64_craft_hook_receives_context_and_can_cancel() {
    let (mut mods, player) = setup("api64.hmod");
    assert!(mods.server_command(&player, "api64 enable"));
    mods.drain();
    assert!(mods.wants_behaviour(horizon_mods::BehaviourFamily::CraftExecuting, ""));
    let grid = [
        Some(DeathStack {
            item: "minecraft:iron_ingot".into(),
            count: 2,
            components: None,
        }),
        None,
    ];
    assert!(!mods.craft_executing(&player, "minecraft:iron_ingot", &grid));
    let output = mods.drain();
    assert!(
        output
            .iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. }
            if text == "craft minecraft:iron_ingot alice minecraft:iron_ingotx2,-")),
        "{output:?}"
    );
    assert!(mods.craft_executing(&player, "test:cancel", &grid));
    assert!(mods.is_running());
}

#[test]
fn api64_craft_trap_and_fuel_overrun_allow_and_stop_only_that_mod() {
    for recipe in ["test:trap", "test:spin"] {
        let (mut mods, player) = setup("api64.hmod");
        assert!(mods.server_command(&player, "api64 enable"));
        mods.drain();
        assert!(!mods.craft_executing(&player, recipe, &[]));
        assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
        assert_eq!(
            mods.drain()
                .iter()
                .filter(|o| matches!(o, Output::Stopped { .. }))
                .count(),
            1
        );
        assert!(!mods.craft_executing(&player, recipe, &[]));
        assert!(mods.drain().is_empty());
    }
}

/// Builds `fixtures/ports/recipes-loot64` and returns its `.hmod`.
fn recipes64() -> &'static std::path::PathBuf {
    static FIXTURE: OnceLock<std::path::PathBuf> = OnceLock::new();
    FIXTURE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join("target"));
        let out = Command::new(env!("CARGO"))
            .current_dir(root.join("fixtures/ports/recipes-loot64"))
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_TARGET_DIR", &target)
            .args(["run", "--offline", "--quiet", "--manifest-path"])
            .arg(root.join("Cargo.toml"))
            .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        target.join("horizon-mod/recipes_loot64.hmod")
    })
}

/// The registries the loot hosts of both fixtures answer from: one table,
/// and the items their edits use.
fn loot_registries(table: &str) -> ServerRegistries {
    ServerRegistries {
        items: RegistryReadData::default(),
        loot_tables: [table.to_owned()].into(),
        max_stacks: [
            ("minecraft:diamond".to_owned(), 64),
            ("minecraft:bone".to_owned(), 64),
            ("minecraft:saddle".to_owned(), 1),
        ]
        .into(),
        ..Default::default()
    }
}

/// A fresh tick: each mode's loot calls start from a full 64-call budget.
fn next_tick(mods: &mut Mods, tick: u64, player: &ServerPlayer) {
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player.clone()],
        ..Default::default()
    });
}

fn ordered(mods: &mut Mods) -> Vec<(String, Vec<(i32, String)>)> {
    mods.take_ordered_loot_edits()
        .unwrap()
        .into_iter()
        .map(|(t, edits)| {
            (
                t,
                edits
                    .into_iter()
                    .map(|e| (e.order, e.mod_id))
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

/// The loot-order error paths a real guest wasm mod runs into (`loot-no-edit`,
/// `loot-bounds`), the 64-calls-per-tick cap (`loot-cap`), and the edits it
/// keeps (`loot-clear` undoes one). The fixture asserts the errors itself and
/// the command fails if one does not hold; the host test reads the handout.
#[test]
fn api64_loot_order_guest_errors_bounds_and_cap() {
    let path = recipes64();
    let table = "minecraft:chests/a".to_owned();
    let mut mods = Mods::load(std::slice::from_ref(path), |_| true, |c| c == "give");
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    mods.set_server_registries(loot_registries(&table));
    next_tick(&mut mods, 1, &player());
    // An order with no edit on the table is refused in the guest, then the
    // edit and the order 3 stand.
    assert!(mods.server_command(&player(), "recipes64 loot-no-edit"));
    assert_eq!(
        ordered(&mut mods),
        [(table.clone(), vec![(3, "recipes_loot64".into())])]
    );
    // The bounds are the host's ±1,000,000; the guest saw both refusals.
    next_tick(&mut mods, 2, &player());
    assert!(mods.server_command(&player(), "recipes64 loot-bounds"));
    assert_eq!(
        ordered(&mut mods),
        [(table.clone(), vec![(-1_000_000, "recipes_loot64".into())])]
    );
    // The tick's 64 loot calls: the guest's 65th was refused in the guest.
    next_tick(&mut mods, 3, &player());
    assert!(mods.server_command(&player(), "recipes64 loot-cap"));
    assert!(mods.is_running());
    // A cleared edit hands out nothing, and the order went with it.
    next_tick(&mut mods, 4, &player());
    assert!(mods.server_command(&player(), "recipes64 loot-clear"));
    assert_eq!(ordered(&mut mods), []);
}

/// Two mods editing one table get the game one list in apply order: their
/// `set-table-order` first, then the mod id. A stopped mod's edit leaves the
/// handout and the other mod's stays.
#[test]
fn api64_loot_order_is_sorted_across_mods_and_goes_with_the_mod() {
    let mut mods = Mods::load(
        &[recipes64().clone(), mods_dir().join("api64.hmod")],
        |_| true,
        |c| c == "give",
    );
    assert!(
        mods.is_running(),
        "{:?}",
        mods.entries()
            .iter()
            .map(|e| (e.manifest.as_ref().map(|m| m.id.clone()), e.status.clone()))
            .collect::<Vec<_>>()
    );
    let table = "minecraft:chests/a".to_owned();
    mods.set_server_registries(loot_registries(&table));
    next_tick(&mut mods, 1, &player());
    // recipes64 sets order -5, api64 order 10.
    assert!(mods.server_command(&player(), "recipes64 loot-b"));
    next_tick(&mut mods, 2, &player());
    assert!(mods.server_command(&player(), "api64 loot"));
    assert_eq!(
        ordered(&mut mods),
        [(
            table.clone(),
            vec![
                (-5, "recipes_loot64".into()),
                (10, "test_api20_server".into())
            ]
        )]
    );
    // Equal orders fall back to the load order (the mod id here):
    // recipes_loot64 comes before test_api20_server.
    next_tick(&mut mods, 3, &player());
    assert!(mods.server_command(&player(), "recipes64 loot-a"));
    assert_eq!(
        ordered(&mut mods),
        [(
            table.clone(),
            vec![
                (10, "recipes_loot64".into()),
                (10, "test_api20_server".into())
            ]
        )]
    );
    // A trap stops api64 alone (its craft hook panics on test:trap); its
    // edit goes, recipes_loot64's stays.
    next_tick(&mut mods, 4, &player());
    assert!(mods.server_command(&player(), "api64 enable"));
    mods.drain();
    assert!(!mods.craft_executing(&player(), "test:trap", &[]));
    assert!(matches!(
        mods.entries()
            .iter()
            .find(|e| e
                .manifest
                .as_ref()
                .is_some_and(|m| m.id == "test_api20_server"))
            .unwrap()
            .status,
        Status::Failed(_)
    ));
    assert!(mods.is_running(), "recipes_loot64 keeps running");
    assert_eq!(
        ordered(&mut mods),
        [(table, vec![(10, "recipes_loot64".into())])]
    );
}

#[test]
fn api64_old_mod_without_export_keeps_crafting() {
    let (mut mods, player) = setup("api50.hmod");
    assert!(!mods.wants_behaviour(horizon_mods::BehaviourFamily::CraftExecuting, ""));
    assert!(!mods.craft_executing(&player, "test:cancel", &[]));
    assert!(mods.is_running());
    assert!(mods.drain().is_empty());
}
