use super::*;
use horizon_mods::{
    AdvancementOperation as Op, AdvancementProgress, AdvancementReply as Reply, RegistryReadData,
    ServerRegistries, ServerReply, ServerRequest,
};

fn registry() -> RegistryReadData {
    RegistryReadData {
        ids: ["example:z".into(), "example:a".into()].into(),
        tags: [("example:tag".into(), ["example:z".into()].into())].into(),
    }
}
fn call(operation: &str) -> bool {
    let mut mods = Mods::default();
    mods.set_server_registries(ServerRegistries {
        blocks: registry(),
        items: registry(),
        entities: registry(),
        ..Default::default()
    });
    mods.load_into(
        Runs::Server,
        &[mods_dir().join("horizon_mods_test_api20_server_guest.hmod")],
        |_| true,
        |_| false,
    );
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    let player = ServerPlayer {
        id: "00000000-0000-0000-0000-000000000001".into(),
        name: "Alice".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.,
    };
    mods.set_snapshot(Snapshot {
        players: vec![player.clone()],
        ..Default::default()
    });
    mods.drain();
    let mut done = false;
    let mut calls = 0;
    mods.with_server_requests(
        |request, _| {
            calls += 1;
            let ServerRequest::Advancement(request) = request else {
                panic!("unexpected machine request")
            };
            assert_eq!(request.player, player.id);
            let reply = match request.operation {
                Op::List { offset, limit } => Reply::Progress(
                    [AdvancementProgress {
                        id: "example:custom".into(),
                        done,
                    }]
                    .into_iter()
                    .skip(offset as usize)
                    .take(limit as usize)
                    .collect(),
                ),
                Op::Award { id, criterion } | Op::Revoke { id, criterion }
                    if id != "example:custom" || criterion != "first" =>
                {
                    return Err("unknown advancement or criterion".into());
                }
                Op::Award { .. } => {
                    let changed = !done;
                    done = true;
                    Reply::Changed(changed)
                }
                Op::Revoke { .. } => {
                    let changed = done;
                    done = false;
                    Reply::Changed(changed)
                }
                Op::Has { id } if id == "example:custom" => Reply::Changed(done),
                _ => return Err("unknown advancement".into()),
            };
            Ok(ServerReply::Advancement(reply))
        },
        |mods| {
            assert!(mods.server_command(&player, &format!("advancements47 {operation}")));
        },
    );
    let output = mods.drain();
    assert!(
        output.iter().any(
            |o| matches!(o, Output::Reply { text, error: false, .. } if text == "advancements47 ok")
        ),
        "{operation}: {output:?}"
    );
    assert!(mods.is_running());
    if operation == "caps" {
        assert_eq!(calls, 0);
    }
    done
}
#[test]
fn api47_award_criterion() {
    assert!(call("award"));
}
#[test]
fn api47_revoke_criterion() {
    assert!(!call("revoke"));
}
#[test]
fn api47_has_advancement() {
    assert!(call("has"));
}
#[test]
fn api47_list_progress() {
    assert!(call("progress"));
}
#[test]
fn api47_registry_list_ids() {
    call("ids");
}
#[test]
fn api47_tag_contains() {
    call("contains");
}
#[test]
fn api47_tag_members() {
    call("members");
}
#[test]
fn api47_errors() {
    call("errors");
}
#[test]
fn api47_invalid_calls_consume_caps() {
    call("caps");
}

#[test]
fn api47_capabilities_and_experimental_opt_in_are_required() {
    let package =
        Package::read(&mods_dir().join("horizon_mods_test_api20_server_guest.hmod")).unwrap();
    let all: Vec<_> = package
        .manifest
        .capabilities
        .iter()
        .map(ToString::to_string)
        .collect();
    for cap in ["advancements", "registries-read"] {
        let without: Vec<_> = all.iter().filter(|c| c.as_str() != cap).collect();
        let base = "id = \"api47_gating\"\nname = \"Gating\"\nversion = \"1\"\napi = \"0.3\"\nside = \"server\"\n";
        let manifest = format!(
            "{base}capabilities = {}\nexperimental = {}\n",
            serde_json::to_string(&without).unwrap(),
            serde_json::to_string(&all).unwrap()
        );
        let path = mods_dir().join(format!("api47_without_{cap}.hmod"));
        std::fs::write(
            &path,
            Package::write(&manifest, package.wasm.as_ref().unwrap()).unwrap(),
        )
        .unwrap();
        let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
        assert_eq!(
            mods.entries()[0].status,
            Status::Failed(format!(
                "uses capability {cap}, missing from horizon-mod.toml"
            ))
        );
        let manifest = format!(
            "{base}capabilities = {}\nexperimental = {}\n",
            serde_json::to_string(&all).unwrap(),
            serde_json::to_string(&without).unwrap()
        );
        assert!(
            horizon_mods::Manifest::parse(&manifest)
                .unwrap_err()
                .to_string()
                .contains(cap)
        );
    }
}
