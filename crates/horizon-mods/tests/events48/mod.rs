use super::*;
use horizon_mods::{BehaviourFamily as F, CommandDecision as C, DeathStack};

fn setup(family: &str) -> (Mods, ServerPlayer) {
    let mut mods = load("events48.hmod");
    let player = ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: "minecraft:overworld".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    };
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player.clone()],
        ..Default::default()
    });
    assert!(mods.server_command(&player, &format!("events48 {family}")));
    mods.drain();
    (mods, player)
}
fn stack(item: &str) -> DeathStack {
    DeathStack {
        item: item.into(),
        count: 3,
        components: Some(vec![1, 2, 3]),
    }
}
#[test]
fn damage_allow_cancel_replace_and_invalid_replacements() {
    let (mut mods, p) = setup("damage");
    assert_eq!(
        mods.player_damage(&p, None, 8.0, "minecraft:fall"),
        Some(8.0)
    );
    assert_eq!(mods.player_damage(&p, Some(42), 8.0, "test:cancel"), None);
    assert_eq!(
        mods.player_damage(&p, Some(42), 8.0, "test:replace"),
        Some(4.0)
    );
    for source in ["test:nan", "test:infinite", "test:negative"] {
        assert_eq!(mods.player_damage(&p, None, 8.0, source), Some(8.0));
    }
    assert!(mods.drain().iter().any(
        |o| matches!(o, Output::Tell { text, .. } if text == "damage Some(42) 8 test:replace")
    ));
}
#[test]
fn command_allow_veto_optional_message_and_console() {
    let (mut mods, p) = setup("command");
    assert!(matches!(
        mods.command_executing(Some(&p), "allow"),
        C::Allow
    ));
    assert!(matches!(
        mods.command_executing(Some(&p), "veto"),
        C::Veto(None)
    ));
    assert!(
        matches!(mods.command_executing(None, "message"), C::Veto(Some(text)) if text == "denied")
    );
    for text in ["large", "control"] {
        assert!(matches!(
            mods.command_executing(Some(&p), text),
            C::Veto(None)
        ));
    }
    assert!(
        mods.drain().iter().any(
            |o| matches!(o, Output::Broadcast { text, .. } if text == "command console message")
        )
    );
}
#[test]
fn item_drop_allow_cancel_and_full_stack() {
    let (mut mods, p) = setup("drop");
    assert!(!mods.item_dropped(&p, &stack("minecraft:stone")));
    assert!(mods.item_dropped(&p, &stack("test:cancel")));
    assert_eq!(mods.entries()[0].status, Status::Running);
}
#[test]
fn entity_death_observes_vanilla_and_content_entities() {
    let (mut mods, _) = setup("death");
    for kind in ["minecraft:zombie", "test:mob"] {
        mods.entity_died("minecraft:the_nether", 42, kind);
    }
    assert_eq!(mods.drain().iter().filter(|o| matches!(o, Output::Broadcast { text, .. } if text.starts_with("death minecraft:the_nether 42 "))).count(), 2);
}
#[test]
fn independent_family_caps_reset_next_tick() {
    let (mut mods, p) = setup("all");
    for _ in 0..32 {
        assert_eq!(mods.player_damage(&p, None, 8.0, "test:cancel"), None);
        assert!(matches!(
            mods.command_executing(Some(&p), "veto"),
            C::Veto(None)
        ));
        assert!(mods.item_dropped(&p, &stack("test:cancel")));
        mods.entity_died("minecraft:overworld", 42, "test:mob");
    }
    assert_eq!(
        mods.drain()
            .iter()
            .filter(|o| matches!(o, Output::Broadcast { text, .. } if text.starts_with("death ")))
            .count(),
        32
    );
    assert_eq!(mods.player_damage(&p, None, 8.0, "test:cancel"), Some(8.0));
    assert!(matches!(mods.command_executing(None, "veto"), C::Allow));
    assert!(!mods.item_dropped(&p, &stack("test:cancel")));
    mods.entity_died("minecraft:overworld", 42, "test:mob");
    assert!(mods.drain().is_empty());
    mods.set_snapshot(Snapshot {
        tick: 2,
        players: vec![p.clone()],
        ..Default::default()
    });
    assert_eq!(mods.player_damage(&p, None, 8.0, "test:cancel"), None);
    assert!(matches!(
        mods.command_executing(None, "veto"),
        C::Veto(None)
    ));
    assert!(mods.item_dropped(&p, &stack("test:cancel")));
    mods.entity_died("minecraft:overworld", 42, "test:mob");
    assert_eq!(
        mods.drain()
            .iter()
            .filter(|o| matches!(o, Output::Broadcast { text, .. } if text.starts_with("death ")))
            .count(),
        1
    );
}
#[test]
fn disabled_hooks_make_no_guest_calls() {
    let (mut mods, p) = setup("off");
    for family in [
        F::PlayerDamage,
        F::CommandExecuting,
        F::ItemDropped,
        F::EntityDied,
    ] {
        assert!(!mods.wants_behaviour(family, ""));
    }
    assert_eq!(mods.player_damage(&p, None, 8.0, "test:trap"), Some(8.0));
    assert!(matches!(
        mods.command_executing(None, "test:trap"),
        C::Allow
    ));
    assert!(!mods.item_dropped(&p, &stack("test:trap")));
    mods.entity_died("minecraft:overworld", 42, "test:trap");
    assert!(mods.drain().is_empty());
    assert_eq!(mods.entries()[0].status, Status::Running);
}
#[test]
fn every_family_fails_open_on_trap_and_fuel_exhaustion() {
    for fault in ["test:trap", "test:spin"] {
        for family in ["damage", "command", "drop", "death"] {
            let (mut mods, p) = setup(family);
            match family {
                "damage" => assert_eq!(mods.player_damage(&p, None, 8.0, fault), Some(8.0)),
                "command" => assert!(matches!(mods.command_executing(None, fault), C::Allow)),
                "drop" => assert!(!mods.item_dropped(&p, &stack(fault))),
                _ => mods.entity_died("minecraft:overworld", 42, fault),
            }
            assert!(
                matches!(mods.entries()[0].status, Status::Failed(_)),
                "{family} {fault}"
            );
            assert_eq!(
                mods.drain()
                    .iter()
                    .filter(|o| matches!(o, Output::Stopped { .. }))
                    .count(),
                1
            );
            assert_eq!(mods.player_damage(&p, None, 8.0, fault), Some(8.0));
            assert!(matches!(mods.command_executing(None, fault), C::Allow));
            assert!(!mods.item_dropped(&p, &stack(fault)));
            mods.entity_died("minecraft:overworld", 42, fault);
            assert!(mods.drain().is_empty());
        }
    }
}

#[test]
fn head_behaviour_guest_without_event_exports_still_loads() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let source = target.join("mods-test/head48");
    std::fs::create_dir_all(&source).unwrap();
    let head = |path: &str| {
        let output = Command::new("git")
            .current_dir(&root)
            .args(["show", &format!("0ff6f665c:{path}")])
            .output()
            .unwrap();
        assert!(output.status.success());
        output.stdout
    };
    let paths = Command::new("git")
        .current_dir(&root)
        .args([
            "ls-tree",
            "-r",
            "--name-only",
            "0ff6f665c",
            "crates/horizon-mod-sdk/src",
            "crates/horizon-mod-sdk/wit",
            "mods/official/behaviour-demo/src",
        ])
        .output()
        .unwrap();
    assert!(paths.status.success());
    for path in std::str::from_utf8(&paths.stdout).unwrap().lines() {
        let relative = path
            .strip_prefix("crates/horizon-mod-sdk/")
            .map(|p| format!("sdk/{p}"))
            .unwrap_or_else(|| {
                format!(
                    "guest/{}",
                    path.strip_prefix("mods/official/behaviour-demo/").unwrap()
                )
            });
        let destination = source.join(relative);
        std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
        std::fs::write(destination, head(path)).unwrap();
    }
    std::fs::write(
        source.join("sdk/Cargo.toml"),
        head("crates/horizon-mod-sdk/Cargo.toml"),
    )
    .unwrap();
    let guest = String::from_utf8(head("mods/official/behaviour-demo/Cargo.toml"))
        .unwrap()
        .replace(
            "name = \"behaviour-demo\"",
            "name = \"head48-behaviour-demo\"",
        )
        .replace("../../../crates/horizon-mod-sdk", "../sdk");
    std::fs::write(source.join("guest/Cargo.toml"), guest).unwrap();
    std::fs::write(source.join("Cargo.toml"), "[workspace]\nmembers = [\"sdk\", \"guest\"]\nresolver = \"3\"\n[workspace.package]\nedition = \"2024\"\nlicense = \"MIT\"\n[workspace.lints]\n").unwrap();
    std::fs::copy(root.join("Cargo.lock"), source.join("Cargo.lock")).unwrap();
    let built = Command::new(env!("CARGO"))
        .current_dir(&source)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "-p",
            "head48-behaviour-demo",
        ])
        .env("CARGO_TARGET_DIR", &target)
        .status()
        .unwrap();
    assert!(built.success());
    let wasm =
        std::fs::read(target.join("wasm32-unknown-unknown/release/head48_behaviour_demo.wasm"))
            .unwrap();
    let (_, metadata) = wit_component::metadata::decode(&wasm).unwrap();
    let events = metadata
        .resolve
        .interfaces
        .iter()
        .find(|(_, i)| i.name.as_deref() == Some("server-events"))
        .unwrap()
        .1;
    for name in [
        "player-damage",
        "command-executing",
        "item-dropped",
        "entity-died",
    ] {
        assert!(!events.functions.contains_key(name));
    }
    let component = componentize(&wasm).unwrap();
    let imports = horizon_mods::api_level::imports(&component).unwrap();
    assert_eq!(
        horizon_mods::api_level::level_of("server-hooks.set-behaviour-hooks"),
        Some(29)
    );
    assert!(horizon_mods::api_level::needed(imports.iter().map(String::as_str)).0 <= 47);
    let manifest =
        String::from_utf8(head("mods/official/behaviour-demo/horizon-mod.toml")).unwrap();
    let package = source.join("legacy.hmod");
    std::fs::write(&package, Package::write(&manifest, &component).unwrap()).unwrap();
    let mut mods = Mods::default();
    mods.load_into(Runs::Server, &[package], |_| true, |_| false);
    assert_eq!(mods.entries()[0].status, Status::Running);
    let player = ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: "minecraft:overworld".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    };
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player.clone()],
        ..Default::default()
    });
    assert!(mods.block_breaking(
        &player,
        BlockPos { x: 0, y: 64, z: 0 },
        "minecraft:obsidian"
    ));
    assert_eq!(
        mods.chat_sent_filter(&player, "heck").as_deref(),
        Some("hmm")
    );
    assert!(!mods.wants_behaviour(F::PlayerDamage, ""));
}

#[test]
fn event_and_behaviour_opt_ins_are_independent() {
    let (mut mods, player) = setup("damage");
    assert!(mods.server_command(&player, "behaviour29"));
    assert!(mods.wants_behaviour(F::PlayerDamage, ""));
    assert!(mods.wants_behaviour(F::ChatFilter, ""));
    assert!(mods.server_command(&player, "events48 off"));
    assert!(!mods.wants_behaviour(F::PlayerDamage, ""));
    assert!(mods.wants_behaviour(F::ChatFilter, ""));
    let package = Package::read(&mods_dir().join("events48.hmod")).unwrap();
    let imports = horizon_mods::api_level::imports(package.wasm.as_deref().unwrap()).unwrap();
    assert!(
        imports
            .iter()
            .any(|name| name == "server-hooks.set-event-hooks")
    );
    assert_eq!(
        horizon_mods::api_level::needed(imports.iter().map(String::as_str)).0,
        48
    );
}
