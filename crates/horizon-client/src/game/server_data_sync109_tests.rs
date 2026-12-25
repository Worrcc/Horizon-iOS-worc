use crate::game::{
    execution_role::ExecutionRole,
    lan::LanHost,
    server_mods::engine_test_support::{packets, server_game_with},
};
use horizon_client::lan::hub::{HostEvent, chat::ChatMessage};
use horizon_mods::{Output, Package, manifest::componentize};
use std::fs;

#[path = "../../../../fixtures/ports/living88/test_support.rs"]
mod test_support;

/// Packet dumps print NBT strings as byte lists; turn them back into text.
fn readable(packet: &str) -> String {
    let mut parts = packet.split("JavaString([");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (bytes, rest) = part.split_once("])").unwrap_or((part, ""));
        let bytes: Vec<u8> = bytes.split(", ").filter_map(|b| b.parse().ok()).collect();
        out.push_str(&String::from_utf8_lossy(&bytes));
        out.push_str(rest);
    }
    out
}

#[test]
#[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
fn data_sync_engine_call_sites_deliver_and_decorate() {
    let fixture = "fixtures/ports/server-data-sync";
    let wasm = componentize(&test_support::build_wasm(fixture, None)).unwrap();
    let manifest =
        fs::read_to_string(test_support::root().join(fixture).join("horizon-mod.toml")).unwrap();
    let path =
        std::env::temp_dir().join(format!("data-sync-server-{}.hmod", std::process::id()));
    fs::write(&path, Package::write(&manifest, &wasm).unwrap()).unwrap();
    let mut game = server_game_with(ExecutionRole::DedicatedServer, std::slice::from_ref(&path));
    fs::remove_file(path).unwrap();
    game.options.dedicated = Some(Vec::new());
    assert!(game.mods.mods.wants_data_sync());

    // Data map types: the valid WIT registration reaches the table builder;
    // foreign and unsupported entries are left out.
    let mut types = Vec::new();
    game.wasm_data_map_types(&mut types);
    assert_eq!(types.len(), 1, "{types:?}");
    assert_eq!(types[0].id, "fixture:fuel");
    assert_eq!(types[0].registry, "minecraft:item");

    // Datapack sync through the engine adapter, and tags updated(false) and
    // data map types through the single-player replay path.
    let uuid = horizon_protocol::crypto::uuid_string(7);
    game.wasm_datapack_sync(&uuid, "Alex");
    game.wasm_replay_server_data_sync();

    // The console's `say` is decorated too, as a sender without a uuid.
    let mut console = LanHost::engine_test_host(true);
    let console_rx = console.connect_engine_test_guest(1, "Alex", 2);
    game.lan = Some(console);
    game.console_say("notice");
    game.lan = None;
    let said: Vec<_> = packets(&console_rx).iter().map(|p| readable(p)).collect();
    assert!(
        said.iter().any(|packet| packet.contains("notice [say]")),
        "{said:?}"
    );

    // Chat decoration through the real guest chat path (BehaviourChat).
    let mut host = LanHost::engine_test_host(true);
    let rx = host.connect_engine_test_guest(1, "Alex", 2);
    let message = ChatMessage {
        sender: 1,
        index: 0,
        signature: None,
        content: "hello".into(),
        timestamp: 0,
        salt: 0,
        last_seen: Vec::new(),
        unsigned_content: None,
    };
    game.lan = Some(host);
    let host = game.lan.take().unwrap();
    let host = game
        .lan_process_events(
            host,
            [HostEvent::BehaviourChat {
                name: "Alex".into(),
                message: Box::new(message),
            }],
            &[],
            [0.5, 64.0, 0.5],
        )
        .unwrap();
    game.lan = Some(host);
    let mut seen: Vec<_> = packets(&rx).iter().map(|p| readable(p)).collect();
    assert!(
        seen.iter().any(|packet| packet.contains("hello [chat]")),
        "the decorated message did not reach the guest: {seen:?}"
    );

    // The real reload path sends data to placed guests and fires tags
    // updated with reload=true, and the runtime keeps working.
    game.reload_world_tables();

    // The game sends the fixture's broadcasts to the guest as it runs; take
    // those packets and whatever is still queued.
    seen.extend(packets(&rx).iter().map(|p| readable(p)));
    let mut lines: Vec<_> = game
        .mods
        .mods
        .drain()
        .into_iter()
        .filter_map(|o| match o {
            Output::Broadcast { text, .. } => Some(text),
            Output::Stopped { .. } => panic!("fixture stopped"),
            _ => None,
        })
        .collect();
    lines.extend(seen);
    for needle in [
        "RegisterDataMapTypes",
        "DatapackSync",
        "ChatDecoration",
        "TagsUpdated",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(needle)),
            "{needle} in {lines:?}"
        );
    }
    assert!(
        lines
            .iter()
            .any(|line| line.contains("DatapackSync") && line.contains("Alex")),
        "{lines:?}"
    );
    // `/reload` through the engine sends data to every placed guest.
    let guest_uuid = horizon_protocol::crypto::uuid_string(1);
    assert!(
        lines
            .iter()
            .any(|line| line.contains("DatapackSync") && line.contains(&guest_uuid)),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("TagsUpdated(false)")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("TagsUpdated(true)")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("hello [chat]")),
        "{lines:?}"
    );
    assert_eq!(
        game.mods.mods.entries()[0].status,
        horizon_mods::Status::Running
    );
}
