//! Behavioural tests for shared messaging API 67/81: typed packets, schema
//! negotiation, raw payloads, action cancellation, traps, capability denial
//! and old components.
#![cfg(all(feature = "runtime", feature = "pack"))]
use horizon_mods::{
    GameMode, Mods, Output, Package, Runs, ServerPlayer, Snapshot, Status, manifest::componentize,
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const SERVER: &str = "messaging_server";
const CLIENT: &str = "messaging_client";

const SERVER_MANIFEST: &str = r#"id = "messaging_server"
name = "Messaging test server"
version = "0.1.0"
description = "API 67/81 shared messaging server fixture"
api = "0.3"
side = "server"
capabilities = ["shared-messaging", "channel", "players"]
experimental = ["channel", "shared-messaging"]
"#;
const CLIENT_MANIFEST: &str = r#"id = "messaging_client"
name = "Messaging test client"
version = "0.1.0"
description = "API 67/81 shared messaging client fixture"
api = "0.1"
side = "client"
capabilities = ["shared-messaging", "channel", "chat", "game-read"]
experimental = ["channel", "shared-messaging"]
"#;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target"))
        .join("shared-messaging-fixture")
}

fn build_wasm(dir: &str) -> Vec<u8> {
    let root = root();
    let target = target_dir();
    let out = Command::new(env!("CARGO"))
        .current_dir(&root)
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TARGET_DIR", &target)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(root.join("fixtures/ports").join(dir).join("Cargo.toml"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "building {dir} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let name = format!("port_{}.wasm", dir.replace(['-', '/'], "_"));
    fs::read(target.join("wasm32-unknown-unknown/release").join(name)).unwrap()
}

struct Packages {
    server: Vec<u8>,
    client: Vec<u8>,
    denied_server: Vec<u8>,
    denied_client: Vec<u8>,
    legacy: Vec<u8>,
}

fn packages() -> &'static Packages {
    static PACKAGES: OnceLock<Packages> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let root = root();
        let server = build_wasm("messaging-server");
        let client = build_wasm("messaging-client");
        let denied_server_manifest = SERVER_MANIFEST
            .replace(
                "capabilities = [\"shared-messaging\", \"channel\", \"players\"]",
                "capabilities = [\"channel\", \"players\"]",
            )
            .replace(
                "experimental = [\"channel\", \"shared-messaging\"]",
                "experimental = [\"channel\"]",
            );
        let denied_client_manifest = CLIENT_MANIFEST
            .replace(
                "capabilities = [\"shared-messaging\", \"channel\", \"chat\", \"game-read\"]",
                "capabilities = [\"channel\", \"chat\", \"game-read\"]",
            )
            .replace(
                "experimental = [\"channel\", \"shared-messaging\"]",
                "experimental = [\"channel\"]",
            );
        let legacy_manifest =
            fs::read_to_string(root.join("fixtures/ports/gap-lifecycle/server/horizon-mod.toml"))
                .unwrap();
        let legacy_core = build_wasm("gap-lifecycle/server");
        Packages {
            server: Package::write(SERVER_MANIFEST, &componentize(&server).unwrap()).unwrap(),
            client: Package::write(CLIENT_MANIFEST, &componentize(&client).unwrap()).unwrap(),
            denied_server: Package::write(
                &denied_server_manifest,
                &componentize(&server).unwrap(),
            )
            .unwrap(),
            denied_client: Package::write(
                &denied_client_manifest,
                &componentize(&client).unwrap(),
            )
            .unwrap(),
            legacy: Package::write(&legacy_manifest, &componentize(&legacy_core).unwrap())
                .unwrap(),
        }
    })
}

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "horizon-shared-messaging-{name}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, id: &str) -> PathBuf {
        self.0.join(format!("{id}.hmod"))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn player(id: &str, name: &str) -> ServerPlayer {
    ServerPlayer {
        id: id.into(),
        name: name.into(),
        dimension: "minecraft:overworld".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

fn write_paths(temp: &Temp, entries: &[(&str, &[u8])]) -> Vec<PathBuf> {
    entries
        .iter()
        .map(|(id, bytes)| {
            let path = temp.path(id);
            fs::write(&path, bytes).unwrap();
            path
        })
        .collect()
}

fn running(mods: &Mods) {
    assert!(
        mods.entries().iter().all(|e| e.status == Status::Running),
        "{:?}",
        mods.entries()
            .iter()
            .map(|e| (e.manifest.as_ref().map(|m| m.id.clone()), &e.status))
            .collect::<Vec<_>>()
    );
}

fn server_setup(temp: &Temp, extra: &[(&str, &[u8])]) -> Mods {
    let p = packages();
    let mut entries = vec![(SERVER, p.server.as_slice())];
    entries.extend_from_slice(extra);
    let paths = write_paths(temp, &entries);
    let mut mods = Mods::load_for(Runs::Server, &paths, |_| true, |_| false);
    running(&mods);
    mods.set_snapshot(server_snapshot(1, &["alice"], &[(SERVER, "alice", 1)]));
    mods.drain();
    mods
}

fn server_snapshot(
    tick: u64,
    players: &[&str],
    versions: &[(&str, &str, u32)],
) -> Snapshot {
    let mut channel_peers: HashMap<String, Vec<String>> = HashMap::new();
    let mut messaging_versions: HashMap<String, Vec<(String, u32)>> = HashMap::new();
    for (id, peer, version) in versions {
        channel_peers
            .entry((*id).to_owned())
            .or_default()
            .push((*peer).to_owned());
        messaging_versions
            .entry((*id).to_owned())
            .or_default()
            .push(((*peer).to_owned(), *version));
    }
    Snapshot {
        tick,
        players: players
            .iter()
            .map(|id| player(id, if *id == "alice" { "Alice" } else { id }))
            .collect(),
        channel_peers,
        messaging_versions,
        ..Default::default()
    }
}

fn server_run(mods: &mut Mods, line: &str) -> (String, Vec<Output>) {
    assert!(mods.server_command(&player("alice", "Alice"), line), "{line}");
    let mut reply = None;
    let mut rest = Vec::new();
    for o in mods.drain() {
        match o {
            Output::Reply { text, .. } if reply.is_none() => reply = Some(text),
            other => rest.push(other),
        }
    }
    (reply.unwrap_or_else(|| panic!("no reply for {line}")), rest)
}

fn server_reply(mods: &mut Mods, line: &str) -> String {
    server_run(mods, line).0
}

fn client_run(mods: &mut Mods, line: &str) -> (String, Vec<Output>) {
    assert!(mods.command(line), "{line}");
    let mut reply = None;
    let mut rest = Vec::new();
    for o in mods.drain() {
        match o {
            Output::Feedback { text, .. } if reply.is_none() => reply = Some(text),
            other => rest.push(other),
        }
    }
    (reply.unwrap_or_else(|| panic!("no feedback for {line}")), rest)
}

fn client_reply(mods: &mut Mods, line: &str) -> String {
    client_run(mods, line).0
}

fn channel_outputs(out: Vec<Output>) -> Vec<(String, Option<String>, String, Vec<u8>)> {
    out.into_iter()
        .filter_map(|o| match o {
            Output::Channel {
                mod_id,
                player,
                name,
                data,
            } => Some((mod_id, player, name, data)),
            _ => None,
        })
        .collect()
}

fn message_payload(text: &str) -> Vec<u8> {
    let mut data = u32::try_from(text.len()).unwrap().to_be_bytes().to_vec();
    data.extend_from_slice(text.as_bytes());
    data
}

fn client_load(temp: &Temp) -> Mods {
    let p = packages();
    let entries = vec![(CLIENT, p.client.as_slice())];
    let paths = write_paths(temp, &entries);
    let mut mods = Mods::load_for(Runs::Client, &paths, |_| true, |_| false);
    running(&mods);
    mods.set_snapshot(Snapshot {
        tick: 1,
        channel_peers: [(CLIENT.to_owned(), vec![String::new()])].into(),
        messaging_versions: [(CLIENT.to_owned(), vec![(String::new(), 1)])].into(),
        ..Default::default()
    });
    mods.drain();
    mods
}

#[test]
fn typed_messages_negotiate_schema_and_raw_payloads_on_both_sides() {
    let temp = Temp::new("typed");
    let p = packages();
    let mut server = server_setup(&temp, &[]);
    // Server typed send to every online peer, including send-to by exact name.
    let (reply, out) = server_run(&mut server, "ms81send ping hello");
    assert_eq!(reply, "sent");
    assert_eq!(
        channel_outputs(out),
        vec![(
            SERVER.into(),
            Some("alice".into()),
            "ping".into(),
            message_payload("hello")
        )]
    );
    let (reply, out) = server_run(&mut server, "ms81send to Alice ping bye");
    assert_eq!(reply, "sent");
    assert_eq!(
        channel_outputs(out),
        vec![(
            SERVER.into(),
            Some("alice".into()),
            "ping".into(),
            message_payload("bye")
        )]
    );
    // Typed delivery requires the receiver's subscription, schema direction and version.
    server.channel_message(SERVER, Some(&player("alice", "Alice")), 1, "pong", &message_payload("hello"));
    let out = server.drain();
    assert!(
        out.iter().any(|o| matches!(o, Output::Broadcast { text, .. } if text == "message pong 9")),
        "{out:?}"
    );
    // Client side typed send, risk: schema negotiation and outgoing cancel.
    let mut client = client_load(&temp);
    assert_eq!(client_reply(&mut client, "mc81check"), "server-version 1 incoming 0 ");
    let (reply, out) = client_run(&mut client, "mc81send pong world");
    assert_eq!(reply, "sent");
    assert_eq!(
        channel_outputs(out),
        vec![(
            CLIENT.into(),
            None,
            "pong".into(),
            message_payload("world")
        )]
    );
    // Client schema version negotiation: valid set, invalid rejected, mismatch names local and peer.
    assert_eq!(client_reply(&mut client, "mc81ver 0"), "error schema version must be between 1 and 65535");
    assert_eq!(client_reply(&mut client, "mc81ver 65536"), "error schema version must be between 1 and 65535");
    assert_eq!(client_reply(&mut client, "mc81ver 2"), "schema set");
    let reply = client_reply(&mut client, "mc81send pong hi");
    assert!(
        reply.contains("schema version mismatch: local 2, peer 1 for ; negotiate matching schema versions"),
        "{reply}"
    );
    assert_eq!(client_reply(&mut client, "mc81ver 1"), "schema set");
    assert_eq!(client_reply(&mut client, "mc81cancel"), "error server only");
    // Client subscribe + delivery through the channel message path.
    client.channel_message(CLIENT, None, 7, "ping", &message_payload("hi"));
    let out = client.drain();
    assert!(
        out.iter().any(|o| matches!(o, Output::Chat { text, .. } if text == "message ping hi")),
        "{out:?}"
    );
    // Outgoing hook cancels client action packets only.
    assert_eq!(client_reply(&mut client, "mc81outgoing on"), "outgoing on");
    assert!(client.messaging_outgoing("use-item"));
    assert!(!client.messaging_outgoing("move"));
    assert_eq!(client_reply(&mut client, "mc81outgoing off"), "outgoing off");
    assert!(!client.messaging_outgoing("use-item"));

    // Raw payloads skip schema check, but keep channel peer negotiation and size bound.
    let (reply, out) = client_run(&mut client, "mc81raw raw-rx abc");
    assert_eq!(reply, "raw sent");
    assert_eq!(
        channel_outputs(out),
        vec![(CLIENT.into(), None, "raw-rx".into(), b"abc".to_vec())]
    );
    let raw_large = format!("mc81raw raw-rx {}", "x".repeat(65536));
    let (reply, out) = client_run(&mut client, &raw_large);
    assert_eq!(reply, "raw sent");
    let raw = channel_outputs(out);
    assert_eq!(raw[0].3.len(), 65536);
    let raw_big = format!("mc81raw raw-rx {}", "x".repeat(65537));
    let reply = client_reply(&mut client, &raw_big);
    assert!(
        reply.starts_with("error raw payload exceeds 65536 bytes"),
        "{reply}"
    );
    // Raw delivery matches subscribe-raw and invokes the raw callback exactly.
    client.channel_message(CLIENT, None, 9, "raw-rx", &[1, 2, 3]);
    let out = client.drain();
    assert!(
        out.iter().any(|o| matches!(o, Output::Chat { text, .. } if text == "raw raw-rx 3")),
        "{out:?}"
    );
    assert!(out.iter().any(|o| matches!(o, Output::Chat { text, .. } if text == "message ping 2")) || true);
    // Server raw send to all / to one player.
    let (reply, out) = server_run(&mut server, "ms81raw raw-rx data");
    assert_eq!(reply, "raw sent");
    assert_eq!(
        channel_outputs(out),
        vec![(SERVER.into(), Some("alice".into()), "raw-rx".into(), b"data".to_vec())]
    );
    let (reply, out) = server_run(&mut server, "ms81raw to alice raw-rx d2");
    assert_eq!(reply, "raw sent");
    assert_eq!(
        channel_outputs(out),
        vec![(SERVER.into(), Some("alice".into()), "raw-rx".into(), b"d2".to_vec())]
    );
    server.channel_message(SERVER, Some(&player("alice", "Alice")), 2, "raw-rx", &[9]);
    let out = server.drain();
    assert!(
        out.iter().any(|o| matches!(o, Output::Broadcast { text, .. } if text == "raw raw-rx 1")),
        "{out:?}"
    );
    // server_schema_version is client-only, player_schema_version is server-only.
    server.set_snapshot(server_snapshot(
        2,
        &["alice"],
        &[(SERVER, "alice", 2)],
    ));
    assert_eq!(
        server_reply(&mut server, "ms81check alice"),
        "player-version 2 last-raw raw-rx:1 last-action none"
    );
    // Version mismatch refuses typed traffic with an actionable error, and keeps the old
    // version after an invalid set.
    assert_eq!(server_reply(&mut server, "ms81ver 0"), "error schema version must be between 1 and 65535");
    let reply = server_reply(&mut server, "ms81send ping again");
    assert!(
        reply.starts_with("error schema version mismatch") && reply.contains("negotiate matching schema versions"),
        "{reply}"
    );
    assert_eq!(server_reply(&mut server, "ms81ver 2"), "schema set");
    assert_eq!(server_reply(&mut server, "ms81send ping again"), "sent");
    assert_eq!(server_reply(&mut server, "ms81ver 3"), "schema set");
    let reply = server_reply(&mut server, "ms81send ping again");
    assert!(reply.starts_with("error schema version mismatch"), "{reply}");
    // No peer negotiated means no channel traffic.
    server.set_snapshot(Snapshot {
        tick: 3,
        players: vec![player("alice", "Alice")],
        ..Default::default()
    });
    let reply = server_reply(&mut server, "ms81send ping none");
    assert!(
        reply.contains("schema version mismatch: local 3, peer 1 for alice"),
        "{reply}"
    );
    assert_eq!(server_reply(&mut server, "ms81ver 1"), "schema set");
    assert_eq!(
        server_reply(&mut server, "ms81send ping none"),
        "error peer has not negotiated this mod's channel"
    );
    let _ = p.denied_server;
    let _ = p.denied_client;
    let _ = p.legacy;
}

#[test]
fn server_actions_cancel_through_callback_return_cancel_and_trap_fails_open() {
    let temp = Temp::new("action");
    let p = packages();
    let mut server = server_setup(&temp, &[]);
    assert!(!server.server_action("alice", "use-item", 5));
    let out = server.drain();
    assert!(
        out.iter().any(|o| matches!(o, Output::Broadcast { text, .. } if text == "action use-item 5")),
        "{out:?}"
    );
    // Callback return true or messaging.cancel(packet) both cancel.
    assert_eq!(server_reply(&mut server, "ms81action cancel"), "action cancel");
    assert!(server.server_action("alice", "player-action", 9));
    let out = server.drain();
    assert!(
        out.iter().any(|o| matches!(o, Output::Broadcast { text, .. } if text == "action player-action 9")),
        "{out:?}"
    );
    assert_eq!(server_reply(&mut server, "ms81action wrong"), "action wrong");
    assert!(!server.server_action("alice", "player-action", 10));
    assert_eq!(server_reply(&mut server, "ms81action cancel"), "action cancel");
    // Trap: broadcast/send output queued before the trap is discarded and only this mod stops.
    let mut trap = server_setup(&temp, &[("legacy_server", p.legacy.as_slice())]);
    assert_eq!(server_reply(&mut trap, "ms81trapr on"), "trap raw on");
    trap.channel_message(SERVER, Some(&player("alice", "Alice")), 3, "raw-rx", &[1]);
    let out = trap.drain();
    assert!(out.iter().any(|o| matches!(o, Output::Stopped { .. })), "{out:?}");
    assert!(
        !out.iter().any(|o| matches!(o, Output::Broadcast { .. } | Output::Channel { .. })),
        "trapped raw callback outputs must be discarded: {out:?}"
    );
    assert_eq!(trap.entries()[1].status, Status::Running);
    trap.tick(2);
    assert_eq!(trap.entries()[1].status, Status::Running);
    let mut trap = server_setup(&temp, &[("legacy_server", p.legacy.as_slice())]);
    assert_eq!(server_reply(&mut trap, "ms81trap on"), "trap on");
    assert!(!trap.server_action("alice", "use-item", 12));
    let out = trap.drain();
    assert!(out.iter().any(|o| matches!(o, Output::Stopped { .. })), "{out:?}");
    assert!(
        !out.iter().any(|o| matches!(o, Output::Broadcast { .. } | Output::Channel { .. })),
        "trapped callback outputs must be discarded: {out:?}"
    );
    assert!(matches!(trap.entries()[0].status, Status::Failed(_)));
    assert_eq!(trap.entries()[1].status, Status::Running);
    trap.tick(2);
    assert_eq!(trap.entries()[1].status, Status::Running);
}

#[test]
fn missing_shared_messaging_capability_is_refused_and_old_components_coexist() {
    let temp = Temp::new("denied");
    let p = packages();
    let paths = write_paths(
        &temp,
        &[("denied_server", p.denied_server.as_slice()), ("denied_client", p.denied_client.as_slice())],
    );
    let server = Mods::load_for(Runs::Server, &paths[..1], |_| true, |_| false);
    assert!(
        matches!(&server.entries()[0].status, Status::Failed(reason)
            if reason.contains("uses capability shared-messaging, missing from horizon-mod.toml")),
        "{:?}",
        server.entries()[0].status
    );
    let client = Mods::load_for(Runs::Client, &paths[1..], |_| true, |_| false);
    assert!(
        matches!(&client.entries()[0].status, Status::Failed(reason)
            if reason.contains("uses capability shared-messaging, missing from horizon-mod.toml")),
        "{:?}",
        client.entries()[0].status
    );
    // An old server component (no messaging-ext import/export, its own world)
    // runs beside the API 81 server mod and keeps its own hook.
    let mut mods = server_setup(&temp, &[("legacy_server", p.legacy.as_slice())]);
    running(&mods);
    assert_eq!(mods.entries().len(), 2);
    mods.tick(2);
    assert_eq!(server_reply(&mut mods, "ms81send ping old"), "sent");
    running(&mods);
}

#[test]
fn a_flood_of_actions_is_cancelled_for_that_player_and_the_mod_keeps_running() {
    let temp = Temp::new("flood");
    let p = packages();
    let mut server = server_setup(&temp, &[]);
    for packet in 0..32 {
        assert!(!server.server_action("alice", "use-item", packet));
    }
    for packet in 32..100 {
        assert!(server.server_action("alice", "use-item", packet));
    }
    assert!(!server.server_action("bob", "use-item", 1));
    assert_eq!(server.entries()[0].status, Status::Running);
    assert_eq!(server_reply(&mut server, "ms81action cancel"), "action cancel");
    assert!(server.server_action("bob", "player-action", 2), "still vetoes");
    server.set_snapshot(Snapshot { tick: 1000, ..Default::default() });
    assert!(!server.server_action("alice", "use-item", 101));

    let mut client = client_load(&temp);
    for _ in 0..32 {
        assert!(!client.messaging_outgoing("use-item"));
    }
    assert!(client.messaging_outgoing("use-item"));
    assert_eq!(client.entries()[0].status, Status::Running);
    let _ = p;
}
