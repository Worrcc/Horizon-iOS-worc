//! API 65: the `command-dispatching` hook against a real guest
//! (`fixtures/ports/command65`), built twice for the two-mod order, plus a
//! copy whose `command-dispatching` export is stripped (flag still on).
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    CommandDispatch, CommandSource, DispatchDecision as D, GameMode, Mods, Output, Runs,
    ServerPlayer, Snapshot, Status, manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const KIND_CANCEL: &str = "cancel65";

fn components() -> &'static [Vec<u8>; 2] {
    static WASM: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    WASM.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"));
        let result = Command::new(env!("CARGO"))
            .current_dir(&root)
            .args([
                "build",
                "--offline",
                "--target",
                "wasm32-unknown-unknown",
                "--release",
                "--manifest-path",
            ])
            .arg(root.join("fixtures/ports/command65/Cargo.toml"))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let core =
            fs::read(target.join("wasm32-unknown-unknown/release/port_command65.wasm")).unwrap();
        // A copy whose `command-dispatching` export is genuinely absent:
        // the mod still opts in at init, and the host must skip it silently
        // instead of failing it.
        let component = componentize(&core).unwrap();
        let text = wasmprinter::print_bytes(&component).unwrap();
        let mut hit = false;
        let mut out = String::new();
        for line in text.lines() {
            // The lifted function's export in the adapter instance (the core
            // module's own export stays: its alias would dangle).
            if line.starts_with("    (export (") && line.contains("\"command-dispatching\"") {
                hit = true;
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        assert!(hit, "the wat has no command-dispatching export");
        let silent = wat::parse_str(&out).unwrap();
        [component, silent]
    })
}

struct Fixture {
    dir: PathBuf,
    paths: Vec<PathBuf>,
}
impl Fixture {
    /// `count` entries load; `legacy` swaps the second for the copy
    /// without the export.
    fn new(legacy: bool) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-command65-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let mut paths = Vec::new();
        for (id, core) in [
            ("first", &components()[0]),
            ("second", &components()[if legacy { 1 } else { 0 }]),
        ] {
            let path = dir.join(id);
            fs::create_dir(&path).unwrap();
            fs::write(path.join("horizon-mod.toml"), format!(
                "id='{id}'\nname='{id}'\nversion='1.0.0'\napi='0.3'\nside='server'\ncapabilities=['world','players','attachments']\nexperimental=['world','players','attachments']\n")).unwrap();
            fs::write(path.join("mod.wasm"), core).unwrap();
            paths.push(path);
        }
        Self { dir, paths }
    }
    fn load(&self, count: usize) -> Mods {
        let mut mods = Mods::load_for(Runs::Server, &self.paths[..count], |_| true, |_| false);
        assert!(
            mods.entries().iter().all(|e| e.status == Status::Running),
            "entries: {:?}",
            mods.entries()
                .iter()
                .map(|e| (e.path.display().to_string(), e.status.clone()))
                .collect::<Vec<_>>()
        );
        mods.set_snapshot(Snapshot {
            tick: 7,
            players: vec![player()],
            ..Default::default()
        });
        assert!(mods.drain().is_empty());
        mods
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).unwrap();
    }
}
fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: "minecraft:overworld".into(),
        x: 1.,
        y: 64.,
        z: 2.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}
/// `(name, text)` per broadcast, in drain order.
fn lines(mods: &mut Mods) -> Vec<(String, String)> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { name, text } => Some((name, text)),
            Output::Stopped { .. } => None,
            o => panic!("unexpected {o:?}"),
        })
        .collect()
}
fn mode(mods: &mut Mods, mode: &str) {
    assert!(mods.server_command(&player(), &format!("command65 {mode}")));
    assert!(mods.drain().is_empty());
}
fn dispatch(name: &str) -> CommandDispatch {
    CommandDispatch {
        source: CommandSource {
            player: Some(player()),
            mod_id: None,
            console: false,
        },
        name: name.into(),
        args: "now".into(),
        mod_registered: name == "command65",
    }
}

#[test]
fn the_hook_fires_for_every_dispatch_with_its_source() {
    let fixture = Fixture::new(false);
    let mut mods = fixture.load(1);
    assert!(matches!(
        mods.command_dispatching(&dispatch("say")),
        D::Allow
    ));
    assert_eq!(
        lines(&mut mods),
        [(
            "first".into(),
            "dispatch say now player alice mod-registered false".into()
        )]
    );
    assert!(matches!(
        mods.command_dispatching(&dispatch("command65")),
        D::Allow
    ));
    assert!(
        lines(&mut mods)
            .iter()
            .any(|(_, text)| text.contains("mod-registered true"))
    );
    // Off: the flag costs the mod nothing and the host hears nothing.
    mode(&mut mods, "off");
    assert!(matches!(
        mods.command_dispatching(&dispatch("say")),
        D::Allow
    ));
    assert!(lines(&mut mods).is_empty());
}

#[test]
fn mods_are_called_in_load_order_and_an_allow_defers() {
    let fixture = Fixture::new(false);
    let mut mods = fixture.load(2);
    assert!(matches!(
        mods.command_dispatching(&dispatch("say")),
        D::Allow
    ));
    let out = lines(&mut mods);
    assert_eq!(
        out.iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["first", "second"]
    );
}

#[test]
fn a_cancel_stops_the_walk_and_later_mods_hear_nothing() {
    let fixture = Fixture::new(false);
    let mut mods = fixture.load(2);
    mode(&mut mods, "cancel");
    assert!(matches!(
        mods.command_dispatching(&dispatch(KIND_CANCEL)),
        D::Cancel
    ));
    assert!(lines(&mut mods).is_empty(), "the second mod must not run");
}

#[test]
fn a_reply_answers_the_source_instead_of_running() {
    let fixture = Fixture::new(false);
    let mut mods = fixture.load(1);
    assert!(matches!(
        mods.command_dispatching(&dispatch("reply65")),
        D::Reply(Some(text)) if text == "fixture reply"
    ));
    assert_eq!(
        lines(&mut mods),
        [(
            "first".into(),
            "dispatch reply65 now player alice mod-registered false".into()
        )]
    );
    // Over 256 characters or with control characters: discarded, and the
    // command still does not run.
    for name in ["large65", "control65"] {
        assert!(matches!(
            mods.command_dispatching(&dispatch(name)),
            D::Cancel
        ));
    }
}

#[test]
fn a_missing_export_is_silent_and_not_fatal() {
    // The second entry opts in at init but its component has no
    // `command-dispatching` export: it is skipped, still running.
    let fixture = Fixture::new(true);
    let mut mods = fixture.load(2);
    assert!(mods.entries().iter().all(|e| e.status == Status::Running));
    assert!(matches!(
        mods.command_dispatching(&dispatch("say")),
        D::Allow
    ));
    let out = lines(&mut mods);
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].0, "first");
}

#[test]
fn a_trap_stops_only_its_mod() {
    let fixture = Fixture::new(false);
    let mut mods = fixture.load(2);
    mode(&mut mods, "trap");
    assert!(matches!(
        mods.command_dispatching(&dispatch("say")),
        D::Allow
    ));
    let out = lines(&mut mods);
    assert_eq!(
        out.iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["second"],
        "only the first mod trapped; the second still answered"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
}
