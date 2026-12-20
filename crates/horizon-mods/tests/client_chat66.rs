//! API 66: the `client-chat` hook and the player's own sends, against a real
//! SDK guest (`fixtures/ports/client-chat`, built twice), a copy whose
//! `client-chat-events` export is stripped, and a mod from before API 66.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    ClientChatDecision as D, ClientChatMessage, Mods, Output, Package, Runs, Status,
    manifest::componentize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const GUEST: &str = "fixtures/ports/client-chat";
const OLD_GUEST: &str = "fixtures/ports/gap-lifecycle/client";

/// The fixture's component, a copy without `client-chat-events`, and a
/// pre-66 component.
fn components() -> &'static [Vec<u8>; 3] {
    static WASM: OnceLock<[Vec<u8>; 3]> = OnceLock::new();
    WASM.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"));
        for dir in [GUEST, OLD_GUEST] {
            let result = Command::new(env!("CARGO"))
                .current_dir(root.join(dir))
                .env("CARGO_NET_OFFLINE", "true")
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
                result.status.success(),
                "building {dir} needs `rustup target add wasm32-unknown-unknown`: {}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
        let release = target.join("wasm32-unknown-unknown/release");
        let core = fs::read(release.join("port_client_chat.wasm")).unwrap();
        // A copy whose `client-chat-events` export is genuinely absent: it
        // may still send, and the game must call no hook for it.
        let (stripped, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        let interfaces = &metadata.resolve.interfaces;
        metadata.resolve.worlds[metadata.world]
            .exports
            .retain(|_, item| {
                !matches!(item, wit_parser::WorldItem::Interface { id, .. }
                if interfaces[*id].name.as_deref() == Some("client-chat-events"))
            });
        let mut legacy = stripped.unwrap();
        wit_component::embed_component_metadata(
            &mut legacy,
            &metadata.resolve,
            metadata.world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        [
            componentize(&core).unwrap(),
            componentize(&legacy).unwrap(),
            fs::read(release.join("port_gap_lifecycle_client.wasm"))
                .map(|core| componentize(&core).unwrap())
                .unwrap(),
        ]
    })
}

const MANIFEST: &str = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                        capabilities = [\"chat\", \"client-chat\"]\nexperimental = [\"client-chat\"]\n";
/// A component from before API 66: it reports its dimension and imports
/// nothing new.
const OLD_MANIFEST: &str = "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\napi = \"0.1\"\n\
                            capabilities = [\"game-read\", \"chat\", \"world-read\"]\n\
                            experimental = [\"world-read\"]\n";

struct Fixture {
    dir: PathBuf,
    paths: Vec<PathBuf>,
}
impl Fixture {
    /// `first` then `second`, each from `component(i)`.
    fn new(first: usize, second: usize) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "horizon-cc66-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let mut paths = Vec::new();
        for (id, component) in [("first", first), ("second", second)] {
            let path = dir.join(id);
            fs::create_dir(&path).unwrap();
            let manifest = if component == 2 {
                OLD_MANIFEST
            } else {
                MANIFEST
            };
            fs::write(
                path.join("horizon-mod.toml"),
                manifest.replace("{id}", &format!("{id}_mod")),
            )
            .unwrap();
            fs::write(path.join("mod.wasm"), &components()[component]).unwrap();
            paths.push(path);
        }
        Self { dir, paths }
    }
    /// `fuel` runs the mods in the fuel mode, where the fixture's `spin`
    /// overruns its work limit.
    fn load(&self, fuel: bool) -> Mods {
        let runs = if fuel { Runs::Client } else { Runs::Both };
        let mut mods = Mods::load_for(runs, &self.paths, |_| true, |_| false);
        for entry in mods.entries() {
            assert_eq!(
                entry.status,
                Status::Running,
                "{:?}",
                entry.manifest.as_ref().map(|m| &m.id)
            );
        }
        assert!(mods.drain().is_empty());
        mods
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn message(plain: &str) -> ClientChatMessage {
    ClientChatMessage {
        sender: "00000000-0000-0000-0000-00000000c0de".into(),
        kind: "minecraft:say_command".into(),
        signed: true,
        plain: plain.into(),
        component: format!("{{\"text\":\"{plain}\"}}"),
        narration: format!("<Steve> {plain}"),
        secure: Some("secure".into()),
    }
}

/// `(mod, text)` per chat line, in drain order; a stop is dropped.
fn lines(mods: &mut Mods) -> Vec<(String, String)> {
    mods.drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Chat { name, text } => Some((name, text)),
            Output::Stopped { .. } => None,
            o => panic!("unexpected {o:?}"),
        })
        .collect()
}

fn mode(mods: &mut Mods, mode: &str) {
    assert!(mods.command(&format!("cc66 {mode}")));
    assert!(lines(mods).is_empty());
}

#[test]
fn incoming_chains_filters_in_load_order_and_a_cancel_is_final() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(false);
    assert!(mods.wants_client_chat());
    assert!(matches!(mods.client_incoming_chat(message("hi")), D::Allow));
    let out = lines(&mut mods);
    assert_eq!(
        out.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(),
        ["first_mod", "second_mod"],
        "load order"
    );
    assert_eq!(
        out[0].1,
        "incoming hi kind=minecraft:say_command signed=true secure=secure \
         sender=00000000-0000-0000-0000-00000000c0de narration=<Steve> hi"
    );
    assert_eq!(
        out[1].1,
        "incoming hi kind=minecraft:say_command signed=true secure=secure \
         sender=00000000-0000-0000-0000-00000000c0de narration=<Steve> hi"
    );

    // A replacement is the next mod's plain text, in load order.
    let decision = mods.client_incoming_chat(message("replace66"));
    assert!(
        matches!(decision, D::Replace(ref t) if t == "replaced66"),
        "{decision:?}"
    );
    let out = lines(&mut mods);
    assert_eq!(
        out[0].1,
        "incoming replace66 kind=minecraft:say_command signed=true secure=secure \
         sender=00000000-0000-0000-0000-00000000c0de narration=<Steve> replace66"
    );
    assert_eq!(
        out[1].1,
        "incoming replaced66 kind=minecraft:say_command signed=true secure=secure \
         sender=00000000-0000-0000-0000-00000000c0de narration=<Steve> replaced66",
        "the first mod's replacement is the second mod's plain text"
    );

    assert!(matches!(
        mods.client_incoming_chat(message("cancel66")),
        D::Cancel
    ));
    let out = lines(&mut mods);
    assert_eq!(out.len(), 1, "a cancel reaches no later mod");
    assert_eq!(out[0].0, "first_mod");
}

#[test]
fn a_replacement_is_the_line_unless_a_later_mod_cancels() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(false);
    // `cc66 replace` is dispatched to the first owner, and `replace` makes
    // the fixture's incoming decide `Replace` for any line.
    assert!(mods.command("cc66 replace"));
    assert!(lines(&mut mods).is_empty());
    let mut decision = mods.client_incoming_chat(message("hello"));
    assert!(
        matches!(decision, D::Replace(ref t) if t == "replaced66"),
        "{decision:?}"
    );
    let out = lines(&mut mods);
    assert!(
        out.iter()
            .any(|(m, t)| m == "second_mod" && t.starts_with("incoming replaced66 ")),
        "{out:?}"
    );
    // A replacement is not final: a later cancel still hides the line.
    mode(&mut mods, "cancel");
    decision = mods.client_incoming_chat(message("hello"));
    assert!(matches!(decision, D::Cancel), "{decision:?}");
}

#[test]
fn a_trap_lets_the_line_show_stops_that_mod_and_keeps_the_rest() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(false);
    assert!(mods.command("cc66 trap"));
    assert!(lines(&mut mods).is_empty());
    let decision = mods.client_incoming_chat(message("hi"));
    assert!(matches!(decision, D::Allow), "a trap lets the line show");
    let out = mods.drain();
    assert!(
        !out.iter().any(|o| matches!(o, Output::Chat { text, .. }
            if text == "before trap66")),
        "the trapped mod's outputs are discarded: {out:?}"
    );
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Stopped { reason, .. } if reason.contains("panic"))),
        "the stop is reported: {out:?}"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
    // The mod still running answers the next line alone.
    assert!(matches!(mods.client_incoming_chat(message("hi")), D::Allow));
    let told = lines(&mut mods);
    assert_eq!(
        told.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(),
        ["second_mod"]
    );
}

#[test]
fn a_trap_discards_a_queued_send_and_the_rest_still_answers() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(false);
    assert!(mods.command("cc66 trap_send"));
    assert!(lines(&mut mods).is_empty());
    let decision = mods.client_incoming_chat(message("hi"));
    assert!(matches!(decision, D::Allow), "a trap lets the line show");
    let out = mods.drain();
    assert!(
        !out.iter()
            .any(|o| matches!(o, Output::ClientChatSend { text, .. } if text == "trap66 sent")),
        "the trapped mod's queued send is discarded: {out:?}"
    );
    assert!(
        !out.iter().any(|o| matches!(o, Output::Chat { text, .. }
            if text == "before trap66")),
        "the trapped mod's line is discarded: {out:?}"
    );
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Stopped { reason, .. } if reason.contains("panic"))),
        "the stop is reported: {out:?}"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
    assert!(matches!(mods.client_incoming_chat(message("hi")), D::Allow));
    let told = lines(&mut mods);
    assert_eq!(
        told.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(),
        ["second_mod"]
    );
}

#[test]
fn a_work_overrun_lets_the_line_show_and_stops_only_that_mod() {
    let fixture = Fixture::new(0, 0);
    let mut mods = fixture.load(true);
    assert!(mods.command("cc66 spin"));
    assert!(lines(&mut mods).is_empty());
    let decision = mods.client_incoming_chat(message("hi"));
    let out = mods.drain();
    assert!(
        matches!(decision, D::Allow),
        "an overrun lets the line show: {out:?}"
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert_eq!(mods.entries()[1].status, Status::Running);
    let told: Vec<_> = out
        .iter()
        .filter_map(|o| match o {
            Output::Chat { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(told, ["second_mod"], "only the surviving mod's line");
}

#[test]
fn sends_ride_the_hook_trimmed_and_past_the_budget_are_refused() {
    // Only the first mod (the command owner, mode `rate66`) sends: five
    // messages (the fifth past the budget) and two commands (the second
    // past its own). The old mod has no `client-chat` capability.
    let fixture = Fixture::new(0, 2);
    let mut mods = fixture.load(false);
    assert!(matches!(
        mods.client_incoming_chat(message("rate66")),
        D::Allow
    ));
    let (mut verdicts, mut sent) = (Vec::new(), Vec::new());
    for o in mods.drain() {
        match o {
            Output::ClientChatSend { mod_id, text } => sent.push(format!("{mod_id}: {text}")),
            Output::ClientChatSendCommand { mod_id, line } => {
                sent.push(format!("{mod_id}: /{line}"))
            }
            Output::Chat { name, text }
                if text.starts_with("send ") || text.starts_with("cmd ") =>
            {
                assert_eq!(name, "first_mod");
                verdicts.push(text.rsplit(' ').next().unwrap().to_owned());
            }
            _ => {}
        }
    }
    assert_eq!(
        verdicts,
        ["ok", "ok", "ok", "ok", "refused", "ok", "refused"]
    );
    assert_eq!(
        sent,
        [
            "first_mod: cc 0",
            "first_mod: cc 1",
            "first_mod: cc 2",
            "first_mod: cc 3",
            "first_mod: /help"
        ],
        "the fifth message and the second command are over the budgets"
    );
}

#[test]
fn a_component_without_the_export_and_an_old_mod_are_silent() {
    // The fixture's copy has capability `client-chat` and `send`, but no
    // `client-chat-events`: nothing calls it and the hook is off.
    let fixture = Fixture::new(1, 2);
    let mut mods = fixture.load(false);
    assert!(!mods.wants_client_chat());
    assert!(matches!(mods.client_incoming_chat(message("hi")), D::Allow));
    assert!(mods.drain().is_empty());
    assert!(
        mods.entries().iter().all(|e| e.status == Status::Running),
        "both components instantiated"
    );
    // The full copy next to an old mod: only the new one hears the line.
    let fixture = Fixture::new(0, 2);
    let mut mods = fixture.load(false);
    assert!(matches!(mods.client_incoming_chat(message("hi")), D::Allow));
    assert_eq!(
        lines(&mut mods)
            .iter()
            .map(|(m, _)| m.as_str())
            .collect::<Vec<_>>(),
        ["first_mod"]
    );
    assert!(mods.entries().iter().all(|e| e.status == Status::Running));
}

#[test]
fn the_capability_is_a_new_import_and_old_mods_keep_their_contract() {
    // The composed component's imports, as the game checks them: only a mod
    // that opted into `client-chat` imports it.
    let package = Package::read(&Fixture::new(0, 0).paths[0]).unwrap();
    let imports = horizon_mods::manifest::component_imports(&package.wasm.unwrap()).unwrap();
    assert!(
        imports
            .iter()
            .any(|i| i.starts_with("horizon:mods/client-chat@")),
        "{imports:?}"
    );
    assert!(
        !horizon_mods::manifest::component_imports(&components()[2])
            .unwrap()
            .iter()
            .any(|i| i.starts_with("horizon:mods/client-chat@"))
    );
}
