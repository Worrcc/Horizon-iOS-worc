#![cfg(all(feature = "runtime", feature = "pack"))]

use horizon_mods::{
    DataSyncDecision as D, DataSyncEvent::*, Mods, Output, Package, Runs, Status, api_level,
    manifest::componentize,
};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const UUID: &str = "00000000-0000-0000-0000-000000000001";

fn build(name: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let result = Command::new(env!("CARGO"))
        .current_dir(&root)
        .env("CARGO_TARGET_DIR", &target)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(format!("fixtures/ports/{name}/Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let file = format!("port_{}.wasm", name.replace('-', "_"));
    componentize(&fs::read(target.join("wasm32-unknown-unknown/release").join(file)).unwrap())
        .unwrap()
}

fn load(name: &str, denied: bool) -> Mods {
    static GUEST: OnceLock<Vec<u8>> = OnceLock::new();
    let (component, manifest) = if name == "legacy" {
        (
            build("server-use-legacy"),
            include_str!("../../../fixtures/ports/server-use-legacy/horizon-mod.toml"),
        )
    } else {
        let guest = GUEST.get_or_init(|| build("server-data-sync"));
        let imports = api_level::imports(guest).unwrap();
        assert!(
            imports.iter().any(|s| s == "server-data-sync.subscribe"),
            "{imports:?}"
        );
        assert!(
            imports
                .iter()
                .any(|s| s == "server-data-sync-hooks.on-event"),
            "{imports:?}"
        );
        assert_eq!(api_level::needed(imports.iter().map(String::as_str)).0, 109);
        (
            guest.clone(),
            include_str!("../../../fixtures/ports/server-data-sync/horizon-mod.toml"),
        )
    };
    let manifest = if denied {
        manifest.replace(", \"server-data-sync\"", "")
    } else {
        manifest.to_owned()
    };
    static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "horizon-data-sync-{}-{name}-{}",
        std::process::id(),
        LOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("test.hmod");
    fs::write(&path, Package::write(&manifest, &component).unwrap()).unwrap();
    let mut paths = vec![path];
    // A second mod that owns the fixture's data map namespace.
    if name == "squatted" {
        let other = include_str!("../../../fixtures/ports/server-use-legacy/horizon-mod.toml");
        let other: String = (other.lines())
            .map(|l| if l.starts_with("id =") { "id = \"fixture\"" } else { l })
            .flat_map(|l| [l, "\n"])
            .collect();
        let path = dir.join("other.hmod");
        fs::write(&path, Package::write(&other, &build("server-use-legacy")).unwrap()).unwrap();
        paths.push(path);
    }
    let mods = Mods::load_for(Runs::Server, &paths, |_| true, |_| false);
    fs::remove_dir_all(dir).unwrap();
    mods
}

fn messages(mods: &mut Mods) -> Vec<String> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

fn chat(player: &str, name: &str, kind: &str, text: &str) -> horizon_mods::DataSyncEvent {
    ChatDecoration((player.into(), name.into(), kind.into(), text.into()))
}

#[test]
fn data_sync_events_deliver_payloads_and_apply_only_valid_decisions() {
    let mut mods = load("events", false);
    assert!(mods.wants_data_sync());
    assert!(matches!(
        mods.data_sync_event(0, UUID, DatapackSync((UUID.into(), "Alex".into()))),
        D::Allow
    ));
    assert!(matches!(
        mods.data_sync_event(0, "", RegisterDataMapTypes),
        D::RegisterDataMaps(list)
            if list.len() == 1
                && list[0].id == "fixture:fuel"
                && list[0].registry == "minecraft:item"
    ));
    // Invalid replacements are ignored; valid replacements chain and return.
    assert!(matches!(
        mods.data_sync_event(0, UUID, chat(UUID, "Alex", "chat", "long")),
        D::Allow
    ));
    assert!(matches!(
        mods.data_sync_event(0, UUID, chat(UUID, "Alex", "chat", "hello")),
        D::Replace(text) if text == "hello [chat]"
    ));
    assert!(matches!(
        mods.data_sync_event(0, UUID, chat(UUID, "Alex", "say", "hi")),
        D::Replace(text) if text == "hi [say]"
    ));
    assert!(matches!(
        mods.data_sync_event(0, "", TagsUpdated(false)),
        D::Allow
    ));
    assert!(matches!(
        mods.data_sync_event(0, "", TagsUpdated(true)),
        D::Allow
    ));
    let lines = messages(&mut mods);
    for event in [
        "DatapackSync",
        "RegisterDataMapTypes",
        "ChatDecoration",
        "TagsUpdated",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(event)),
            "{event} in {lines:?}"
        );
    }
    assert!(
        lines
            .iter()
            .any(|line| line.contains("Alex") && line.contains(UUID))
    );
    assert!(lines.iter().any(|line| line.contains("TagsUpdated(true)")));

    // Unsubscribing stops delivery; the mod stays running.
    assert!(matches!(
        mods.data_sync_event(0, UUID, DatapackSync((UUID.into(), "off".into()))),
        D::Allow
    ));
    assert!(!mods.wants_data_sync());
    assert!(matches!(
        mods.data_sync_event(0, UUID, chat(UUID, "Alex", "chat", "hello")),
        D::Allow
    ));
    assert_eq!(messages(&mut mods).len(), 1);
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn observation_and_modify_budgets_are_per_player_and_refuse_on_overrun() {
    let mut mods = load("budget", false);
    // 300 observations for Alex at tick 0: 256 reach the mod, the rest skip.
    for _ in 0..300 {
        assert!(matches!(
            mods.data_sync_event(0, UUID, DatapackSync((UUID.into(), "Alex".into()))),
            D::Allow
        ));
    }
    assert_eq!(messages(&mut mods).len(), 256);
    // Modifications keep their own per-player budget at the same tick.
    for _ in 0..256 {
        assert!(matches!(
            mods.data_sync_event(0, UUID, chat(UUID, "Alex", "chat", "hello")),
            D::Replace(text) if text == "hello [chat]"
        ));
    }
    // Past the modification budget the replacement and registration are refused.
    assert!(matches!(
        mods.data_sync_event(0, UUID, chat(UUID, "Alex", "chat", "hello")),
        D::Allow
    ));
    assert!(matches!(
        mods.data_sync_event(0, UUID, RegisterDataMapTypes),
        D::Allow
    ));
    // Another player still has their own budget.
    assert!(matches!(
        mods.data_sync_event(0, "bob", chat("bob", "Bob", "chat", "hello")),
        D::Replace(text) if text == "hello [chat]"
    ));
    assert!(matches!(
        mods.data_sync_event(0, "bob", RegisterDataMapTypes),
        D::RegisterDataMaps(list) if list.len() == 1
    ));
    // The budget recovers next tick.
    assert!(matches!(
        mods.data_sync_event(1, UUID, chat(UUID, "Alex", "chat", "hello")),
        D::Replace(text) if text == "hello [chat]"
    ));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn console_say_flood_leaves_the_registration_budget() {
    let mut mods = load("console", false);
    for _ in 0..256 {
        mods.data_sync_event(0, "", chat("", "Server", "say", "x"));
    }
    assert!(matches!(
        mods.data_sync_event(0, "", chat("", "Server", "say", "x")),
        D::Allow
    ));
    assert!(matches!(
        mods.data_sync_event(0, "", RegisterDataMapTypes),
        D::RegisterDataMaps(_)
    ));
}

#[test]
fn data_sync_trap_discards_broadcast_and_stops_guest() {
    let mut mods = load("trap", false);
    assert!(matches!(
        mods.data_sync_event(0, UUID, chat(UUID, "Alex", "chat", "trap")),
        D::Allow
    ));
    let outputs = mods.drain();
    assert!(outputs.iter().any(|o| matches!(o, Output::Stopped { .. })));
    assert!(
        !outputs
            .iter()
            .any(|o| matches!(o, Output::Broadcast { .. }))
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(!mods.wants_data_sync());
    assert!(matches!(
        mods.data_sync_event(0, UUID, DatapackSync((UUID.into(), "Alex".into()))),
        D::Allow
    ));
}

#[test]
fn data_sync_import_requires_capability() {
    let mods = load("denied", true);
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(s) if s.contains("uses capability server-data-sync, missing from horizon-mod.toml"))
    );
}

#[test]
fn old_server_without_data_sync_hooks_still_runs() {
    let mut mods = load("legacy", false);
    assert!(!mods.wants_data_sync());
    assert!(matches!(
        mods.data_sync_event(0, UUID, DatapackSync((UUID.into(), "Alex".into()))),
        D::Allow
    ));
    assert!(matches!(
        mods.data_sync_event(0, UUID, chat(UUID, "Alex", "chat", "hello")),
        D::Allow
    ));
    assert!(messages(&mut mods).is_empty());
    assert_eq!(mods.entries()[0].status, Status::Running);
}

/// API 120: values, pages, bad ids and the call budget of `server-data-maps`.
#[test]
fn data_maps_are_read_with_pages_and_a_call_budget() {
    let guest = build("server-data-maps");
    let imports = api_level::imports(&guest).unwrap();
    assert_eq!(api_level::needed(imports.iter().map(String::as_str)).0, 120);
    let manifest = include_str!("../../../fixtures/ports/server-data-maps/horizon-mod.toml");
    let path = std::env::temp_dir().join(format!("horizon-data-maps-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(manifest, &guest).unwrap()).unwrap();
    let mut mods = Mods::load_for(
        Runs::Server,
        std::slice::from_ref(&path),
        |_| true,
        |_| false,
    );
    fs::remove_file(path).unwrap();
    let mut tick = 0;
    let mut ask = |mods: &mut Mods, text: &str| {
        tick += 1;
        mods.data_sync_event(tick, UUID, chat(UUID, "Alex", "chat", text));
        messages(mods).pop().unwrap()
    };
    // Before the server's tables: no values, no error.
    assert_eq!(ask(&mut mods, "second"), "Ok([])");
    let mut fill = |mods: &mut Mods, values: &[(&str, String)]| {
        let values = values
            .iter()
            .map(|(k, v)| ((*k).into(), v.clone()))
            .collect();
        let key = ("minecraft:item".to_owned(), "fixture:fuel".to_owned());
        mods.set_server_registries(horizon_mods::ServerRegistries {
            data_maps: std::sync::Arc::new([(key, values)].into()),
            ..Default::default()
        });
    };
    let coal = ("minecraft:coal", "{\"burn\":1600}".to_owned());
    fill(&mut mods, &[coal, ("minecraft:stick", "100".into())]);
    mods.data_sync_event(0, "", TagsUpdated(true));
    let lines = messages(&mut mods);
    assert_eq!(lines[0], r#"coal Ok(Some("{\"burn\":1600}"))"#);
    assert_eq!(lines[1], "stone Ok(None)");
    assert!(lines[2].contains("minecraft:stick"), "{lines:?}");
    assert_eq!(
        ask(&mut mods, "second"),
        r#"Ok([("minecraft:stick", "100")])"#
    );
    assert_eq!(ask(&mut mods, "end"), "Ok([])");
    assert!(ask(&mut mods, "zero").starts_with("Err"));
    assert_eq!(ask(&mut mods, "unknown"), "Ok(None)");
    assert!(ask(&mut mods, "bad").starts_with("Err"));
    assert_eq!(ask(&mut mods, "flood"), "4096");
    // A page ends once its values pass 1 MiB.
    let big = "7".repeat(600 * 1024);
    fill(
        &mut mods,
        &[("a:a", big.clone()), ("a:b", big.clone()), ("a:c", big)],
    );
    assert_eq!(ask(&mut mods, "count"), "2");
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn another_mods_data_map_namespace_is_refused() {
    let mut mods = load("squatted", false);
    assert_eq!(mods.entries().len(), 2);
    assert!(mods.entries().iter().all(|e| e.status == Status::Running));
    assert!(matches!(
        mods.data_sync_event(0, "", RegisterDataMapTypes),
        D::Allow
    ));
}
