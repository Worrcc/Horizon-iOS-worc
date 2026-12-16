//! Observable guest checks for service APIs.
use horizon_mods::{
    BlockChangePos, GameMode, Mods, NetMessage, Output, Runs, ServerPlayer, Snapshot, Status,
    WorldView,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const DIM: &str = "minecraft:overworld";

fn packages() -> &'static [PathBuf; 2] {
    static PACKAGES: OnceLock<[PathBuf; 2]> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        ["gap-services", "gap-services/receiver"].map(|fixture| {
            let out = Command::new(env!("CARGO"))
                .current_dir(root.join("fixtures/ports").join(fixture))
                .env("CARGO_NET_OFFLINE", "true")
                .args(["run", "--offline", "--quiet", "--manifest-path"])
                .arg(root.join("Cargo.toml"))
                .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let id = if fixture.ends_with("receiver") {
                "gap_receiver"
            } else {
                "gap_services"
            };
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"))
                .join(format!("horizon-mod/{id}.hmod"))
        })
    })
}

struct View;
impl WorldView for View {
    fn block(&self, dim: &str, x: i32, y: i32, z: i32) -> Option<String> {
        (dim == DIM && x == 2 && y == 64 && z == 0).then(|| "minecraft:chest".into())
    }
    fn biome(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
        None
    }
    fn has_dimension(&self, dim: &str) -> bool {
        dim == DIM
    }
    fn check_state(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn fluid_flow(&self, dim: &str, pos: BlockChangePos) -> Option<[f64; 3]> {
        (dim == DIM && pos == BlockChangePos { x: 1, y: 64, z: 0 }).then_some([0.6, 0.0, 0.8])
    }
}

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: DIM.into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}
fn setup() -> Mods {
    let mut mods = Mods::load_for(Runs::Server, packages(), |_| true, |_| false);
    assert_eq!(mods.entries().len(), 2);
    assert!(
        mods.entries().iter().all(|e| e.status == Status::Running),
        "{:?}",
        mods.entries()
            .iter()
            .map(|e| (e.manifest.as_ref().map(|m| &m.id), &e.status))
            .collect::<Vec<_>>()
    );
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player()],
        ..Default::default()
    });
    mods.lend_world(Box::new(View));
    assert!(mods.drain().is_empty());
    mods
}
fn command(mods: &mut Mods, line: &str) {
    assert!(mods.server_command(&player(), line));
    assert!(
        mods.entries().iter().all(|e| e.status == Status::Running),
        "{:?}",
        mods.entries()
            .iter()
            .map(|e| (e.manifest.as_ref().map(|m| &m.id), &e.status))
            .collect::<Vec<_>>()
    );
}

#[test]
fn give_item_with_components_and_set_loot_table_queue_exact_outputs() {
    let mut mods = setup();
    command(&mut mods, "gap_services services");
    let out = mods.drain();
    assert!(out.iter().any(|o| matches!(o, Output::GiveItemWithComponents { player, stack } if player == "alice" && stack.item == "minecraft:diamond" && stack.count == 2 && stack.components.as_deref() == Some(&[10, 11, 12][..]))), "{out:?}");
    assert!(out.iter().any(|o| matches!(o, Output::SetLootTable { dimension, pos: (2, 64, 0), table } if dimension == DIM && table == "minecraft:chests/simple_dungeon")), "{out:?}");
}

#[test]
fn send_to_mod_delivers_registered_message_and_enforces_payload_bound() {
    let mut mods = setup();
    command(&mut mods, "gap_services services");
    let queued = mods.drain();
    let message = queued
        .iter()
        .find_map(|o| match o {
            Output::NetMessage(m) => Some(m.clone()),
            _ => None,
        })
        .expect("queued net message");
    assert_eq!(
        (message.to.as_deref(), message.name.as_str()),
        (Some("gap_receiver"), "gap.payload")
    );
    assert_eq!(message.data, [7, 0, 255]);
    mods.receive_net(NetMessage {
        from: message.from,
        to: message.to,
        name: message.name,
        data: message.data,
    });
    mods.deliver_net();
    let received = mods.drain();
    assert!(received.iter().any(|o| matches!(o, Output::Broadcast { text, .. } if text == "received gap_services gap.payload 7,0,255")), "{received:?}");
    command(&mut mods, "gap_services send-large");
    assert!(mods.drain().iter().any(
        |o| matches!(o, Output::Reply { text, error: false, .. } if text == "large rejected true")
    ));
}

#[test]
fn fluid_flow_returns_supplied_current_and_none_for_unmatched_position() {
    let mut mods = setup();
    command(&mut mods, "gap_services fluid");
    let out = mods.drain();
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Reply { text, error: false, .. } if text == "fluid read")),
        "{out:?}"
    );
}

// http_events_response_is_not_exercisable: deliver_http is private and is only driven by the
// runtime tick; the public Mods test API has no client tick driver for an asynchronous fetch.
