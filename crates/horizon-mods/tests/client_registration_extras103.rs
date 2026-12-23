//! API 103: `client-extras` debug entries and loading backdrops, against a
//! real SDK guest (`fixtures/ports/client-extras`). Neither is an event, so
//! there is no veto path.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{Mods, Output, Runs, Status, TransitionBackdrop as B, manifest::componentize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const GUEST: &str = "fixtures/ports/client-extras";
/// A component from before API 103: it imports nothing new.
const OLD_GUEST: &str = "fixtures/ports/gap-lifecycle/client";

fn components() -> &'static [Vec<u8>; 2] {
    static WASM: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    WASM.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"));
        [
            (GUEST, "port_client_extras"),
            (OLD_GUEST, "port_gap_lifecycle_client"),
        ]
        .map(|(dir, name)| {
            let result = Command::new(env!("CARGO"))
                .current_dir(root.join(dir))
                .env("CARGO_NET_OFFLINE", "true")
                .args(["build", "--offline", "--release"])
                .args(["--target", "wasm32-unknown-unknown"])
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "building {dir} needs `rustup target add wasm32-unknown-unknown`: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            let release = target.join("wasm32-unknown-unknown/release");
            componentize(&fs::read(release.join(format!("{name}.wasm"))).unwrap()).unwrap()
        })
    })
}

const MANIFEST: &str = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                        capabilities = [\"chat\", \"client-extras\"]\n\
                        experimental = [\"client-extras\"]\n";
const OLD_MANIFEST: &str = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                            capabilities = [\"game-read\", \"chat\", \"world-read\"]\n\
                            experimental = [\"world-read\"]\n";

/// Loads one mod per `(id, component, manifest)`.
fn load(tag: &str, specs: &[(&str, usize, &str)]) -> (PathBuf, Mods) {
    let dir = std::env::temp_dir().join(format!("horizon-ce103-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let paths: Vec<PathBuf> = specs
        .iter()
        .map(|&(id, component, manifest)| {
            let path = dir.join(id);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("horizon-mod.toml"), manifest.replace("{id}", id)).unwrap();
            fs::write(path.join("mod.wasm"), &components()[component]).unwrap();
            path
        })
        .collect();
    let mods = Mods::load_for(Runs::Both, &paths, |_| true, |_| false);
    (dir, mods)
}

/// Runs a fixture command; the chat line it answered, if it lived to answer.
fn run(mods: &mut Mods, args: &str) -> Option<String> {
    assert!(mods.command(&format!("extras {args}")));
    mods.drain().into_iter().find_map(|o| match o {
        Output::Chat { text, .. } => Some(text),
        _ => None,
    })
}

fn lines(mods: &Mods, reduced: bool) -> Vec<&str> {
    mods.debug_entry_lines(reduced).collect()
}

#[test]
fn entries_and_backdrops_register_replace_and_remove() {
    let (dir, mut mods) = load("happy", &[("first_mod", 0, MANIFEST)]);
    assert!(lines(&mods, false).is_empty());
    assert_eq!(
        run(&mut mods, "set first_mod").as_deref(),
        Some("set ok ok ok ok")
    );
    assert_eq!(
        lines(&mods, false),
        ["first_mod first", "first_mod second"],
        "entry id order, not registration order"
    );
    assert_eq!(lines(&mods, true), ["first_mod first"]);
    assert_eq!(
        mods.transition_backdrop("minecraft:the_nether"),
        Some(B::Color(0xff10_2030))
    );
    assert_eq!(
        mods.transition_backdrop("minecraft:the_end"),
        Some(B::NetherPortal)
    );
    assert_eq!(mods.transition_backdrop("minecraft:elsewhere"), None);

    assert_eq!(
        run(&mut mods, "replace first_mod").as_deref(),
        Some("replace ok ok ok")
    );
    assert_eq!(lines(&mods, false), ["first_mod again"]);
    assert_eq!(mods.transition_backdrop("minecraft:the_nether"), None);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn foreign_malformed_and_over_limit_registrations_are_errors() {
    let (dir, mut mods) = load("bad", &[("first_mod", 0, MANIFEST)]);
    run(&mut mods, "set first_mod");
    let answer = run(&mut mods, "bad first_mod").unwrap();
    let expected = format!(
        "bad{}{}{}{}{}",
        " err".repeat(6),
        " ok".repeat(6),
        " err",
        " ok".repeat(13),
        " err".repeat(3),
    );
    assert_eq!(answer, expected);
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert_eq!(lines(&mods, false).len(), 8);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_trap_removes_only_that_mods_registrations() {
    let (dir, mut mods) = load(
        "trap",
        &[("first_mod", 0, MANIFEST), ("second_mod", 0, MANIFEST)],
    );
    // Both mods own the command; the first in load order answers.
    run(&mut mods, "set first_mod");
    assert_eq!(lines(&mods, false), ["first_mod first", "first_mod second"]);
    assert_eq!(run(&mut mods, "trap"), None);
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(lines(&mods, false).is_empty());
    assert_eq!(mods.transition_backdrop("minecraft:the_nether"), None);
    // The second mod, registered at init, is untouched.
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert_eq!(
        mods.transition_backdrop("minecraft:overworld"),
        Some(B::EndPortal)
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn import_requires_the_capability_and_old_mods_still_load() {
    let denied = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                  capabilities = [\"chat\"]\n";
    let (dir, mods) = load(
        "denied",
        &[("first_mod", 0, denied), ("old_mod", 1, OLD_MANIFEST)],
    );
    let status = &mods.entries()[0].status;
    assert!(
        matches!(status, Status::Failed(why) if why.contains("client-extras")),
        "{status:?}"
    );
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert!(mods.debug_entry_lines(false).next().is_none());
    let _ = fs::remove_dir_all(dir);
}
