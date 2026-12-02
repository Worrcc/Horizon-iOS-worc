use super::*;

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

/// A fresh data directory with its own copy of the config guest.
fn fresh(name: &str) -> (Mods, PathBuf) {
    let dir = mods_dir().join(format!("config_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.hmod");
    std::fs::copy(mods_dir().join("config.hmod"), &path).unwrap();
    let mods = Mods::load(std::slice::from_ref(&path), |_| true, |_| false);
    (mods, path)
}

/// Run one `config` mode on a fresh tick; the mod must reply and keep running.
fn reply(mods: &mut Mods, tick: u64, mode: &str) -> String {
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    });
    mods.drain();
    assert!(mods.server_command(&player(), &format!("config {mode}")));
    let out = mods.drain();
    assert!(mods.is_running(), "{mode}: {out:?}");
    out.iter()
        .find_map(|o| match o {
            Output::Reply {
                text, error: false, ..
            } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{mode}: {out:?}"))
}

#[test]
fn config_defaults_when_nothing_is_saved() {
    let (mut mods, _) = fresh("defaults");
    assert_eq!(reply(&mut mods, 1, "defaults"), "false 5 1.5 hello easy");
}

#[test]
fn config_saved_values_survive_a_reload() {
    let (mut mods, path) = fresh("reload");
    assert_eq!(reply(&mut mods, 1, "change"), "saved true 7 1.5 hello easy");

    // A rebuild: a fresh Store on the same data directory (storage_persists_across_reload).
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert!(mods.reload_changed(|_| false));
    assert_eq!(reply(&mut mods, 2, "defaults"), "true 7 1.5 hello easy");
}

#[test]
fn config_bad_file_falls_back_and_clamps() {
    let (mut mods, _) = fresh("corrupt");
    // Bad bool and choice, NaN, a line with no '=': the defaults; radius 99 clamps to 16.
    assert_eq!(reply(&mut mods, 1, "corrupt"), "false 16 1.5 hi easy");
}

#[test]
fn config_guest_uses_storage_and_no_ui() {
    let wasm = Package::read(&mods_dir().join("config.hmod"))
        .unwrap()
        .wasm
        .unwrap();
    let imports = horizon_mods::api_level::imports(&wasm).unwrap();
    assert!(
        imports.iter().any(|i| i.starts_with("storage.")),
        "{imports:?}"
    );
    assert!(!imports.iter().any(|i| i.starts_with("ui.")), "{imports:?}");
}
