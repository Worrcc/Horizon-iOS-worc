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

/// Run one mode on a fresh tick; it must reply and leave the mod running.
fn run(mods: &mut Mods, tick: u64, mode: &str) -> Vec<Output> {
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    });
    mods.drain();
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    assert!(mods.server_command(&player(), &format!("text52 {mode}")));
    let out = mods.drain();
    assert!(mods.is_running(), "{mode}: {out:?}");
    out
}

/// The text of the one reply to `mode`.
fn reply(mods: &mut Mods, tick: u64, mode: &str) -> String {
    let out = run(mods, tick, mode);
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
fn api52_format_substitutes_placeholders() {
    let mut mods = load("text52.hmod");
    assert_eq!(
        reply(&mut mods, 1, "format"),
        "Hi Alice, 7 and %x% and Alice"
    );
}

#[test]
fn api52_format_refuses_more_than_64_vars() {
    let mut mods = load("text52.hmod");
    assert_eq!(reply(&mut mods, 1, "format_many"), "refused");
}

#[test]
fn api52_tell_rich_sends_a_text_component() {
    let mut mods = load("text52.hmod");
    let out = run(&mut mods, 1, "rich");
    let rich = out
        .iter()
        .find_map(|o| match o {
            Output::TellRich { player, text, .. } => Some((player.clone(), text.plain())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{out:?}"));
    assert_eq!(rich, ("alice".to_string(), "Hi Alice".to_string()));
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Reply { text, .. } if text == "rich ok"))
    );
}

#[test]
fn api52_tell_rich_refuses_deep_and_bad_links() {
    let mut mods = load("text52.hmod");
    let deep = reply(&mut mods, 1, "rich_deep");
    assert!(
        deep.starts_with("rich err") && deep.contains("nests"),
        "{deep}"
    );
    let url = reply(&mut mods, 2, "rich_url");
    assert!(url.starts_with("rich err") && url.contains("http"), "{url}");
}

#[test]
fn api52_text_calls_are_capped_per_tick() {
    let mut mods = load("text52.hmod");
    assert_eq!(reply(&mut mods, 1, "calls"), "calls 64");
}

#[test]
fn api52_text_is_level_52() {
    let wasm = Package::read(&mods_dir().join("text52.hmod"))
        .unwrap()
        .wasm
        .unwrap();
    let imports = horizon_mods::api_level::imports(&wasm).unwrap();
    assert!(imports.iter().any(|i| i == "text.format"));
    assert_eq!(horizon_mods::api_level::level_of("text.format"), Some(52));
    assert_eq!(
        horizon_mods::api_level::level_of("players.tell-rich"),
        Some(52)
    );
    assert_eq!(
        horizon_mods::api_level::needed(imports.iter().map(String::as_str)).0,
        52
    );
}
