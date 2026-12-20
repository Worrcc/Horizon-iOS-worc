#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Runs, Status, api_level, manifest::componentize};
use std::{fs, path::Path, process::Command, sync::OnceLock};

const MAIN: &str = "fixtures/ports/client-render-registry";
const LEGACY: &str = "fixtures/ports/client-render-registry-legacy";

fn build(dir: &str, package: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let target = std::path::absolute(target).unwrap();
    let output = Command::new(env!("CARGO"))
        .current_dir(root.join(dir))
        .env("CARGO_TARGET_DIR", &target)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let core =
        fs::read(target.join(format!("wasm32-unknown-unknown/release/{package}.wasm"))).unwrap();
    componentize(&core).unwrap()
}

fn components() -> &'static [Vec<u8>; 2] {
    static BUILT: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    BUILT.get_or_init(|| {
        [
            build(MAIN, "port_client_render_registry"),
            build(LEGACY, "port_client_render_registry_legacy"),
        ]
    })
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "horizon-client-render-registry93-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn load_main() -> Mods {
    let dir = temp_dir("main");
    let manifest = include_str!("../../../fixtures/ports/client-render-registry/horizon-mod.toml");
    fs::write(dir.join("horizon-mod.toml"), manifest).unwrap();
    fs::write(dir.join("mod.wasm"), &components()[0]).unwrap();
    let mods = Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&dir),
        |_| true,
        |_| false,
    );
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods
}

fn load_both() -> Mods {
    let dir = temp_dir("both");
    fs::write(
        dir.join("main.toml"),
        include_str!("../../../fixtures/ports/client-render-registry/horizon-mod.toml"),
    )
    .unwrap();
    fs::write(
        dir.join("legacy.toml"),
        include_str!("../../../fixtures/ports/client-render-registry-legacy/horizon-mod.toml"),
    )
    .unwrap();
    let main = dir.join("main");
    let legacy = dir.join("legacy");
    fs::create_dir_all(&main).unwrap();
    fs::create_dir_all(&legacy).unwrap();
    fs::rename(dir.join("main.toml"), main.join("horizon-mod.toml")).unwrap();
    fs::rename(dir.join("legacy.toml"), legacy.join("horizon-mod.toml")).unwrap();
    fs::write(main.join("mod.wasm"), &components()[0]).unwrap();
    fs::write(legacy.join("mod.wasm"), &components()[1]).unwrap();
    let mods = Mods::load_for(
        Runs::Client,
        &[main.clone(), legacy.clone()],
        |_| true,
        |_| false,
    );
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(mods.entries().len(), 2);
    for entry in mods.entries() {
        assert_eq!(entry.status, Status::Running);
    }
    mods
}

fn chat_texts(output: &[Output]) -> Vec<&str> {
    output
        .iter()
        .filter_map(|o| match o {
            Output::Chat { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn all_categories_register_modify_and_invalid_are_refused() {
    let mut mods = load_main();
    let imports = api_level::imports(&components()[0]).unwrap();
    assert_eq!(api_level::needed(imports.iter().map(String::as_str)).0, 93);
    assert!(
        imports
            .iter()
            .any(|f| f == "client-render-registry.register-block-color-handler")
    );
    assert!(
        imports
            .iter()
            .any(|f| f == "client-render-registry.register-item-decoration")
    );
    assert!(mods.wants_client_render_registry());
    assert!(mods.client_render_registry_snapshot().is_empty());

    assert!(mods.command("rr"));
    let output = mods.drain();
    let chats = chat_texts(&output);
    assert!(
        chats.contains(&"ok 17 err 4 same true"),
        "unexpected chat: {chats:?}"
    );
    let snap = mods.client_render_registry_snapshot();
    assert_eq!(snap.len(), 17);
    assert_eq!(snap.block_color_handlers.len(), 1);
    assert_eq!(
        snap.block_color_handlers[0].owner,
        "client_render_registry93"
    );
    // Re-registration modified the colour and kept id 1.
    assert_eq!(snap.block_color_handlers[0].id, 1);
    assert_eq!(snap.block_color_handlers[0].value.color, 0x0000FF);
    assert_eq!(
        snap.block_color_handlers[0].value.property.as_deref(),
        Some("lit")
    );
    assert_eq!(
        snap.block_color_handlers[0].value.value.as_deref(),
        Some("true")
    );
    assert_eq!(snap.item_color_handlers.len(), 1);
    assert_eq!(snap.item_color_handlers[0].value.tint_index, 1);
    assert_eq!(snap.item_models.len(), 1);
    assert_eq!(
        snap.item_models[0].value.model,
        "client_render_registry93:item/gem_model"
    );
    assert_eq!(snap.block_models.len(), 1);
    assert_eq!(snap.block_models[0].value.model, "minecraft:block/stone");
    assert_eq!(snap.fluid_models.len(), 1);
    assert_eq!(
        snap.fluid_models[0].value.target,
        "client_render_registry93:fluid/glow"
    );
    assert_eq!(snap.special_model_renderers.len(), 1);
    assert_eq!(snap.special_model_renderers[0].value.kind as u8, 0);
    assert_eq!(snap.texture_atlases.len(), 1);
    assert_eq!(snap.texture_atlases[0].value.sprites.len(), 2);
    assert_eq!(snap.sprite_sources.len(), 5);
    assert_eq!(snap.render_pipelines.len(), 1);
    assert_eq!(snap.render_pipelines[0].value.blend as u8, 1);
    assert_eq!(snap.particle_groups.len(), 1);
    assert_eq!(snap.particle_groups[0].value.max, 512);
    assert_eq!(snap.item_model_properties.len(), 2);
    assert_eq!(snap.item_model_properties[0].value.cases.len(), 1);
    assert_eq!(snap.item_decorations.len(), 1);
    assert_eq!(snap.item_decorations[0].value.color, 0x00AAFF);
    assert_eq!(snap.item_decorations[0].value.x, 2);
    // Invalid registrations changed nothing and did not stop the mod.
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn clear_removes_all_registrations_and_restarts_ids() {
    let mut mods = load_main();
    assert!(mods.command("rr"));
    mods.drain();
    assert_eq!(mods.client_render_registry_snapshot().len(), 17);
    assert!(mods.command("rr clear"));
    let output = mods.drain();
    assert!(chat_texts(&output).contains(&"cleared 17"));
    assert!(mods.client_render_registry_snapshot().is_empty());
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(mods.command("rr"));
    mods.drain();
    let snap = mods.client_render_registry_snapshot();
    assert_eq!(snap.len(), 17);
    assert_eq!(snap.block_color_handlers[0].id, 1);
}

#[test]
fn trap_discards_registrations_and_stops_only_that_mod() {
    let mut mods = load_both();
    assert!(mods.command("rr"));
    mods.drain();
    assert_eq!(mods.client_render_registry_snapshot().len(), 17);
    assert!(mods.command("rr trap"));
    let output = mods.drain();
    assert!(
        matches!(output.as_slice(), [Output::Stopped { name, .. }] if name == "Client render registry 93 fixture"),
        "{output:?}"
    );
    let failed = mods
        .entries()
        .iter()
        .find(|e| {
            e.manifest
                .as_ref()
                .is_some_and(|m| m.id == "client_render_registry93")
        })
        .unwrap();
    assert!(matches!(failed.status, Status::Failed(_)));
    let legacy = mods
        .entries()
        .iter()
        .find(|e| {
            e.manifest
                .as_ref()
                .is_some_and(|m| m.id == "client_render_registry_legacy")
        })
        .unwrap();
    assert_eq!(legacy.status, Status::Running);
    // The failed call's new registration and the mod's earlier ones are gone.
    assert!(mods.client_render_registry_snapshot().is_empty());
}

#[test]
fn capability_denied_mod_is_refused_and_old_mod_still_instantiates() {
    let dir = temp_dir("denied");
    let manifest = include_str!("../../../fixtures/ports/client-render-registry/horizon-mod.toml")
        .lines()
        .filter(|line| !line.starts_with("capabilities") && !line.starts_with("experimental"))
        .chain(std::iter::once("capabilities = [\"chat\"]"))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(dir.join("horizon-mod.toml"), format!("{manifest}\n")).unwrap();
    fs::write(dir.join("mod.wasm"), &components()[0]).unwrap();
    let denied = Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&dir),
        |_| true,
        |_| false,
    );
    fs::remove_dir_all(&dir).unwrap();
    assert!(
        matches!(&denied.entries()[0].status, Status::Failed(reason) if reason.contains("capability client-render-registry")),
        "{:?}",
        denied.entries()[0].status
    );

    let imports = api_level::imports(&components()[1]).unwrap();
    assert!(api_level::needed(imports.iter().map(String::as_str)).0 < 93);
    let dir = temp_dir("legacy");
    fs::write(
        dir.join("horizon-mod.toml"),
        include_str!("../../../fixtures/ports/client-render-registry-legacy/horizon-mod.toml"),
    )
    .unwrap();
    fs::write(dir.join("mod.wasm"), &components()[1]).unwrap();
    let legacy = Mods::load_for(
        Runs::Client,
        std::slice::from_ref(&dir),
        |_| true,
        |_| false,
    );
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(legacy.entries()[0].status, Status::Running);
    assert!(!legacy.wants_client_render_registry());
    assert!(legacy.client_render_registry_snapshot().is_empty());
}
