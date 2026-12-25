//! Real SDK components for API 111 through the runtime.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    BoxMotion, DecorationRender, Mods, Output, Package, PickDecision, PickEvent, PickTarget, Runs, Status,
    api_level, manifest::componentize,
};
use std::fs;

#[path = "../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

fn load(fixture: &str, runs: Runs, denied: Option<&str>) -> Mods {
    let dir = format!("fixtures/ports/{fixture}");
    let wasm = componentize(&test_support::build_wasm(&dir, None)).unwrap();
    let mut manifest =
        fs::read_to_string(test_support::root().join(&dir).join("horizon-mod.toml")).unwrap();
    if let Some(capability) = denied {
        manifest = manifest
            .replace(&format!(", \"{capability}\""), "")
            .replace(&format!("\"{capability}\""), "");
    }
    let symbols = api_level::imports(&wasm).unwrap();
    assert_eq!(
        api_level::needed(symbols.iter().map(String::as_str)).0,
        111,
        "{symbols:?}"
    );
    let path = std::env::temp_dir().join(format!(
        "{fixture}-{}-{}.hmod",
        denied.is_some(),
        std::process::id()
    ));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mods = Mods::load_for(runs, std::slice::from_ref(&path), |_| true, |_| false);
    fs::remove_file(path).unwrap();
    mods
}

#[test]
fn client_registrations_are_kept_and_bounded() {
    let mods = load("client-register-extra", Runs::Client, None);
    // The fixture's init traps if a refused registration is accepted.
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(mods.wants_entity_models());
    assert_eq!(mods.entity_renderer("minecraft:cow").unwrap().len(), 1);
    assert!(mods.entity_renderer("minecraft:pig").is_none());
    assert_eq!(mods.entity_layers("minecraft:pig").count(), 1);
    assert_eq!(mods.entity_layers("test:e0").count(), 0);
    assert_eq!(
        mods.decoration_render("minecraft:red_x"),
        Some(&DecorationRender::Hidden)
    );
    let image = mods.tooltip_image("minecraft:diamond").unwrap();
    assert_eq!((image.width, image.height, image.elements.len()), (200, 40, 2));
    assert!(mods.tooltip_image("minecraft:stick").is_none());

    let denied = load(
        "client-register-extra",
        Runs::Client,
        Some("client-register-extra"),
    );
    assert_ne!(denied.entries()[0].status, Status::Running);
    assert!(!denied.wants_entity_models());
}

fn pick(name: &str) -> PickEvent {
    PickEvent {
        player_uuid: "00000000-0000-0000-0000-000000000001".into(),
        player_name: name.into(),
        dimension: "minecraft:overworld".into(),
        target: PickTarget::Block(("minecraft:stone".into(), (1, 2, 3))),
        include_data: false,
    }
}

#[test]
fn pick_decisions_budget_and_trap() {
    let mut mods = load("server-pick-item", Runs::Server, None);
    assert!(mods.wants_pick_item());
    assert!(matches!(mods.pick_item(0, pick("Alex")), PickDecision::Allow));
    assert!(matches!(mods.pick_item(0, pick("cancel")), PickDecision::Cancel));
    assert!(matches!(
        mods.pick_item(0, pick("replace")),
        PickDecision::Replace((item, 3)) if item == "minecraft:diamond"
    ));
    // The budget is per player and tick; over it the pick is refused and the
    // mod keeps running.
    for _ in 0..horizon_mods::PICK_CALLS_PER_PLAYER_TICK {
        assert!(matches!(mods.pick_item(1, pick("Alex")), PickDecision::Allow));
    }
    assert!(matches!(mods.pick_item(1, pick("Alex")), PickDecision::Cancel));
    assert!(matches!(mods.pick_item(1, pick("Sam")), PickDecision::Allow));
    assert!(matches!(mods.pick_item(2, pick("Alex")), PickDecision::Allow));
    assert!(mods.drain().iter().all(|o| !matches!(o, Output::Stopped { .. })));
    // A trap leaves vanilla's result and ends the subscription.
    assert!(matches!(mods.pick_item(3, pick("trap")), PickDecision::Allow));
    assert!(!mods.wants_pick_item());

    let denied = load("server-pick-item", Runs::Server, Some("server-pick-item"));
    assert_ne!(denied.entries()[0].status, Status::Running);
    assert!(!denied.wants_pick_item());
}

fn load_level(level: u32, fixture: &str, runs: Runs, denied: Option<&str>) -> Mods {
    let dir = format!("fixtures/ports/{fixture}");
    let wasm = componentize(&test_support::build_wasm(&dir, None)).unwrap();
    let mut manifest =
        fs::read_to_string(test_support::root().join(&dir).join("horizon-mod.toml")).unwrap();
    if let Some(capability) = denied {
        manifest = manifest
            .replace(&format!(", \"{capability}\""), "")
            .replace(&format!("\"{capability}\""), "");
    }
    let symbols = api_level::imports(&wasm).unwrap();
    assert_eq!(
        api_level::needed(symbols.iter().map(String::as_str)).0,
        level,
        "{symbols:?}"
    );
    let path = std::env::temp_dir().join(format!(
        "{fixture}-{}-{}.hmod",
        denied.is_some(),
        std::process::id()
    ));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mods = Mods::load_for(runs, std::slice::from_ref(&path), |_| true, |_| false);
    fs::remove_file(path).unwrap();
    mods
}

#[test]
fn box_motions_are_kept_and_bounded() {
    let mods = load_level(115, "client-register-extra-motion", Runs::Client, None);
    // The fixture's init traps if a refused motion list is accepted.
    assert_eq!(mods.entries()[0].status, Status::Running);
    let boxes = mods.entity_renderer("minecraft:cow").unwrap();
    // The refused lists left the accepted one.
    assert_eq!(boxes[0].motion, Some(([0.0, 8.0, 0.0], BoxMotion::Head)));
    assert_eq!(
        boxes[1].motion,
        Some(([0.0, 8.0, 8.0], BoxMotion::Swing(0.0, 80.0)))
    );
    let denied = load_level(
        115,
        "client-register-extra-motion",
        Runs::Client,
        Some("client-register-extra"),
    );
    assert_ne!(denied.entries()[0].status, Status::Running);
}

#[test]
fn pick_replacements_carry_components() {
    let mut mods = load_level(115, "server-pick-item-stack", Runs::Server, None);
    let (decision, components) = mods.pick_item_stack(0, pick("Alex"));
    assert!(matches!(decision, PickDecision::Replace(_)));
    assert!(components.is_some_and(|c| c.starts_with(&[0x0a, 0x03])));
    // One call's components never carry into the next.
    assert_eq!(mods.pick_item_stack(0, pick("plain")).1, None);
    assert_eq!(mods.pick_item_stack(0, pick("huge")).1, None);
    for _ in 0..horizon_mods::PICK_CALLS_PER_PLAYER_TICK {
        mods.pick_item_stack(1, pick("Alex"));
    }
    assert!(matches!(
        mods.pick_item_stack(1, pick("Alex")),
        (PickDecision::Cancel, None)
    ));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn box_faces_are_kept_and_bounded() {
    let mods = load_level(118, "client-register-extra-faces", Runs::Client, None);
    // The fixture's init traps if a refused face list is accepted.
    assert_eq!(mods.entries()[0].status, Status::Running);
    let boxes = mods.entity_renderer("minecraft:cow").unwrap();
    // Down, up, north, south, west, east; the refused lists left these.
    let (up, south) = ([0.0, 0.0, 4.0, 8.0], [16.0, 0.0, 0.0, 16.0]);
    assert_eq!(boxes[0].uv, [None, Some(up), None, Some(south), None, None]);
    assert!(boxes[0].motion.is_some());
    assert!(!mods.wants_map_decorations());
}

#[test]
fn worn_layers_are_kept_and_bounded() {
    let mods = load_level(123, "client-worn-layers", Runs::Client, None);
    // The fixture's init traps if a refused layer is accepted.
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(mods.wants_entity_models());
    let boxes: Vec<_> = mods.worn_layers("minecraft:diamond").collect();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0].motion, Some(([0.0, 24.0, 0.0], BoxMotion::Head)));
    assert_eq!(boxes[0].uv[1], Some([0.0, 0.0, 8.0, 8.0]));
    assert!(matches!(boxes[1].motion, Some((_, BoxMotion::Swing(180.0, 80.0)))));
    assert_eq!(mods.worn_layers("test:i1").count(), 0);
    let denied = load_level(123, "client-worn-layers", Runs::Client, Some("client-register-extra"));
    assert_ne!(denied.entries()[0].status, Status::Running);
}
