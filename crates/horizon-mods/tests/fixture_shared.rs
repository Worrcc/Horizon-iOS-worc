//! Two independently packaged guests; assertions cover the runtime boundary, not game commits.
use horizon_mods::{
    BlockChangePos, BlockPos, EnergyKind, GameMode, MachineStack, Mods, Output, Runs, ServerPlayer,
    Snapshot, Status, WorldView,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

const DIM: &str = "minecraft:overworld";

fn packages() -> &'static [PathBuf; 2] {
    static PACKAGES: OnceLock<[PathBuf; 2]> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target =
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"));
        ["a", "b"].map(|id| {
            let result = Command::new(env!("CARGO"))
                .current_dir(root.join(format!("fixtures/ports/shared-{id}")))
                .env("CARGO_NET_OFFLINE", "true")
                .args(["run", "--offline", "--manifest-path"])
                .arg(root.join("Cargo.toml"))
                .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let path = target.join(format!("horizon-mod/shared_{id}.hmod"));
            assert!(path.is_file(), "{}", path.display());
            path
        })
    })
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("horizon-shared-{}-{nonce}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for (id, package) in ["a", "b"].into_iter().zip(packages()) {
            fs::copy(package, dir.join(format!("shared_{id}.hmod"))).unwrap();
        }
        Self(dir)
    }
    fn load(&self, reverse: bool) -> Mods {
        let mut paths = ["a", "b"].map(|id| self.0.join(format!("shared_{id}.hmod")));
        if reverse {
            paths.reverse();
        }
        let mut mods = Mods::load_for(Runs::Server, &paths, |_| true, |_| false);
        running(&mods);
        mods.set_snapshot(Snapshot {
            tick: 1,
            players: vec![player()],
            ..Default::default()
        });
        mods.lend_world(Box::new(View([4, 0, 0])));
        assert!(mods.drain().is_empty());
        mods
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

struct View([u32; 3]);
impl WorldView for View {
    fn block(&self, dim: &str, x: i32, y: i32, z: i32) -> Option<String> {
        (dim == DIM && matches!(x, 0 | 2 | 4) && y == 64 && z == 0)
            .then(|| "minecraft:chest".into())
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
    fn machine_stacks(&self, dim: &str, pos: BlockChangePos) -> Option<Vec<Option<MachineStack>>> {
        self.block(dim, pos.x, pos.y, pos.z)?;
        let count = self.0[pos.x as usize / 2];
        Some(vec![
            (count > 0).then(|| MachineStack {
                item: "minecraft:stick".into(),
                count,
                components: None,
            }),
            None,
        ])
    }
    fn fluid_store(&self, dim: &str, x: i32, y: i32, z: i32) -> Option<horizon_mods::FluidStats> {
        self.block(dim, x, y, z)?;
        Some(horizon_mods::FluidStats {
            fluid: None,
            amount: 0,
            capacity: 0,
        })
    }
    fn energy_side(&self, dim: &str, x: i32, y: i32, z: i32, _: i32) -> Option<(u64, u64)> {
        self.block(dim, x, y, z)?;
        Some((if x == 0 { 10 } else { 0 }, 20))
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
fn running(mods: &Mods) {
    assert_eq!(mods.entries().len(), 2);
    for entry in mods.entries() {
        assert_eq!(entry.status, Status::Running);
    }
}
fn command(mods: &mut Mods, line: &str, expected: &str) -> Vec<Output> {
    assert!(mods.server_command(&player(), line));
    running(mods);
    let outputs = mods.drain();
    assert_eq!(
        outputs
            .iter()
            .filter_map(|o| match o {
                Output::Reply { text, error, .. } => Some((text.as_str(), *error)),
                _ => None,
            })
            .collect::<Vec<_>>(),
        [(expected, false)],
        "{outputs:?}"
    );
    outputs
}
fn transfers(outputs: &[Output], owner: &str, from: i32, to: i32, amount: u32) {
    let plans = outputs
        .iter()
        .filter_map(|o| match o {
            Output::ItemTransfer(t) => Some(t),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(plans.len(), 1, "{outputs:?}");
    let t = plans[0];
    assert_eq!((t.mod_id.as_str(), t.dimension.as_str()), (owner, DIM));
    assert_eq!(
        (t.from.x, t.from.y, t.from.z, t.to.x, t.to.y, t.to.z),
        (from, 64, 0, to, 64, 0)
    );
    assert_eq!((t.from_face, t.to_face, t.amount), (1, 0, amount));
}
fn messages(mods: &mut Mods) -> Vec<String> {
    running(mods);
    mods.drain()
        .into_iter()
        .map(|o| match o {
            Output::Broadcast { text, .. } => text,
            other => panic!("unexpected output: {other:?}"),
        })
        .collect()
}

#[test]
fn items_queue_across_independent_mods_and_read_supplied_before_after_views() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    let out = command(&mut mods, "shared_a move", "shared_a move 4");
    transfers(&out, "shared_a", 0, 2, 4);
    assert!(out.iter().any(
        |o| matches!(o, Output::ItemTransfer(t) if t.item.as_deref() == Some("minecraft:stick"))
    ));
    let out = command(&mut mods, "shared_b move", "shared_b move 0");
    assert!(!out.iter().any(|o| matches!(o, Output::ItemTransfer(_))));
    command(&mut mods, "shared_b probe", "shared_b items 4:0:0");
    // Supplied snapshots exercise reads; this harness does not apply game outputs.
    mods.lend_world(Box::new(View([0, 4, 0])));
    command(&mut mods, "shared_a probe", "shared_a items 0:4:0");
    let out = command(&mut mods, "shared_b move", "shared_b move 4");
    transfers(&out, "shared_b", 2, 4, 4);
    mods.lend_world(Box::new(View([0, 0, 4])));
    for id in ["a", "b"] {
        command(
            &mut mods,
            &format!("shared_{id} probe"),
            &format!("shared_{id} items 0:0:4"),
        );
    }
}

#[test]
fn energy_reservations_are_shared_across_both_mods() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    for (id, from, to, amount, before) in [("a", 0, 2, 6, (10, 20)), ("b", 2, 4, 4, (0, 20))] {
        let out = command(
            &mut mods,
            &format!("shared_{id} energy"),
            &format!("shared_{id} ok"),
        );
        let plans = out
            .iter()
            .filter_map(|o| match o {
                Output::EnergyChange(e) => Some(e),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(plans.len(), 1);
        let e = plans[0];
        assert_eq!(e.mod_id, format!("shared_{id}"));
        assert_eq!(
            (e.dimension.as_str(), e.pos, e.before, e.amount),
            (DIM, (from, 64, 0), before, amount)
        );
        assert_eq!(e.kind, EnergyKind::Transfer);
        assert_eq!(e.to, Some((DIM.into(), (to, 64, 0))));
    }
    for id in ["a", "b"] {
        command(
            &mut mods,
            &format!("shared_{id} energy-probe"),
            &format!("shared_{id} ok"),
        );
    }
}

#[test]
fn listener_order_follows_load_order_and_cancel_shortcircuits() {
    let fixture = Fixture::new();
    for reverse in [false, true] {
        let mut mods = fixture.load(reverse);
        let order = if reverse { ["b", "a"] } else { ["a", "b"] };
        let pos = BlockPos { x: 0, y: 64, z: 0 };
        assert!(!mods.block_breaking(&player(), pos, "minecraft:stone"));
        assert_eq!(
            messages(&mut mods),
            order.map(|id| format!("shared_{id} before 0"))
        );
        mods.block_broken(&player(), pos, "minecraft:stone");
        assert_eq!(
            messages(&mut mods),
            order.map(|id| format!("shared_{id} after 0"))
        );
        for x in [1, 2] {
            assert!(mods.block_breaking(&player(), BlockPos { x, ..pos }, "minecraft:stone"));
            let stop = if x == 1 { "a" } else { "b" };
            let expected: Vec<_> = order
                .iter()
                .take_while(|&&id| id != stop)
                .chain(std::iter::once(&stop))
                .map(|id| format!("shared_{id} before {x}"))
                .collect();
            // No post callback emitted by the pre call; engine cancellation routing is not exercised.
            assert_eq!(messages(&mut mods), expected);
        }
    }
}

/// The behaviour config is the opt-in gate: shared_a watches minecraft:stone
/// and answers block-breaking, but neither mod opted into block-placing, so
/// a placement is never referred to either mod and no veto can exist.
#[test]
fn placement_denied_by_the_config_leaves_breaking_working() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    let pos = BlockPos { x: 0, y: 64, z: 0 };
    for item in ["minecraft:stone", "minecraft:barrier"] {
        assert!(!mods.block_placing(&player(), pos, "minecraft:stone", item));
        assert!(mods.drain().is_empty());
    }
    running(&mods);
    // The same watched state does reach the opted-in breaking hook.
    assert!(!mods.block_breaking(&player(), pos, "minecraft:stone"));
    assert_eq!(
        messages(&mut mods),
        ["shared_a before 0", "shared_b before 0"]
    );
    running(&mods);
}

#[test]
fn invalid_second_transfer_does_not_roll_back_first_queued_transfer() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    assert!(mods.server_command(&player(), "shared_a invalid-second"));
    running(&mods);
    let out = mods.drain();
    transfers(&out, "shared_a", 0, 2, 4);
    assert!(
        out.iter().any(
            |o| matches!(o, Output::Reply { text, error: true, .. } if text == "a side is 0..5")
        ),
        "{out:?}"
    );
    command(&mut mods, "shared_a probe", "shared_a items 4:0:0");
    let out = command(&mut mods, "shared_a write-invalid", "shared_a ok");
    assert!(
        !out.iter()
            .any(|o| matches!(o, Output::MachineStackWrite(_) | Output::ItemTransfer(_)))
    );
}

#[test]
fn saved_storage_and_attachments_restore_in_fresh_runtime_from_bytes() {
    let original = Fixture::new();
    let mut mods = original.load(false);
    for id in ["a", "b"] {
        command(
            &mut mods,
            &format!("shared_{id} save"),
            &format!("shared_{id} ok"),
        );
    }
    mods.save_attachments();
    drop(mods);
    let reopened = Fixture::new();
    let data = Path::new(horizon_mods::manifest::STORAGE_DIR);
    for (id, byte) in [("a", 161), ("b", 178)] {
        let state = data.join(format!("shared_{id}/state"));
        let bytes = fs::read(original.0.join(&state)).unwrap();
        assert_eq!(bytes, [byte, 0, 255]);
        fs::create_dir_all(reopened.0.join(&state).parent().unwrap()).unwrap();
        fs::write(reopened.0.join(&state), bytes).unwrap();
        let attachments = data.join(format!("shared_{id}.attachments"));
        let bytes = fs::read(original.0.join(&attachments)).unwrap();
        assert!(!bytes.is_empty());
        fs::write(reopened.0.join(attachments), bytes).unwrap();
    }
    drop(original);
    let mut fresh = reopened.load(true);
    for id in ["a", "b"] {
        command(
            &mut fresh,
            &format!("shared_{id} restored"),
            &format!("shared_{id} ok"),
        );
    }
}

#[test]
fn api61_provider_lookup_reply_decline_and_call_order_across_two_builds() {
    let fixture = Fixture::new();
    for reverse in [false, true] {
        let mut mods = fixture.load(reverse);
        for (caller, provider) in [("shared_a", "shared_b"), ("shared_b", "shared_a")] {
            for method in ["quote", "nested"] {
                let out = command(
                    &mut mods,
                    &format!("{caller} {method}"),
                    &format!("{caller} ok"),
                );
                let messages: Vec<_> = out
                    .iter()
                    .filter_map(|o| match o {
                        Output::Broadcast { text, .. } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    messages,
                    [
                        format!("{provider} quote {caller}"),
                        format!("{caller} returned")
                    ]
                );
            }
            let out = command(
                &mut mods,
                &format!("{caller} decline"),
                &format!("{caller} ok"),
            );
            assert_eq!(
                out.iter()
                    .filter(|o| matches!(o, Output::Broadcast { .. }))
                    .count(),
                1
            );
            assert!(!out.iter().any(|o| matches!(o, Output::TransferGroup(_))));
        }
    }
}

#[test]
fn api61_groups_queue_in_leg_order_or_cancel_every_leg() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    for mode in ["batch-invalid", "batch-empty"] {
        let out = command(&mut mods, &format!("shared_a {mode}"), "shared_a ok");
        assert!(
            !out.iter()
                .any(|o| matches!(o, Output::TransferGroup(_) | Output::ItemTransfer(_)))
        );
    }
    let out = command(&mut mods, "shared_a batch", "shared_a ok");
    let plans: Vec<_> = out
        .iter()
        .filter_map(|o| match o {
            Output::TransferGroup(legs) => Some(legs),
            _ => None,
        })
        .collect();
    assert_eq!(plans.len(), 1);
    assert_eq!(
        plans[0]
            .iter()
            .map(|p| (p.from.x, p.to.x, p.amount))
            .collect::<Vec<_>>(),
        [(0, 2, 2), (0, 4, 2)]
    );
}

#[test]
fn api61_provider_failure_isolated_and_reservations_rolled_back() {
    let fixture = Fixture::new();
    for method in ["provider-trap", "provider-spin", "provider-fluid-trap"] {
        let mut mods = fixture.load(false);
        assert!(mods.server_command(&player(), &format!("shared_a {method}")));
        let out = mods.drain();
        assert_eq!(mods.entries()[0].status, Status::Running);
        assert!(matches!(mods.entries()[1].status, Status::Failed(_)));
        assert!(out.iter().any(
            |o| matches!(o, Output::Reply { text, error: false, .. } if text == "shared_a ok")
        ));
        assert!(!out.iter().any(|o| matches!(o, Output::FluidChange(_))));
        // The failed provider's pending capacity=999 must not leak into A.
        assert!(mods.server_command(&player(), "shared_a fluids"));
        assert_eq!(mods.entries()[0].status, Status::Running);
        assert!(
            mods.drain()
                .iter()
                .any(|o| matches!(o, Output::FluidChange(_)))
        );
    }
    let mut mods = fixture.load(false);
    command(&mut mods, "shared_a oversize", "shared_a ok");
    command(&mut mods, "shared_a request-bounds", "shared_a ok");
}

#[test]
fn api62_all_fluid_symbols_share_reservations_and_apply_atomically() {
    use horizon_mods::{FluidAction, FluidStats};
    let fixture = Fixture::new();
    for reverse in [false, true] {
        let mut mods = fixture.load(reverse);
        let first = if reverse { "shared_b" } else { "shared_a" };
        let second = if reverse { "shared_a" } else { "shared_b" };
        let mut out = command(
            &mut mods,
            &format!("{first} fluids"),
            &format!("{first} ok"),
        );
        out.extend(command(
            &mut mods,
            &format!("{second} fluid-drain"),
            &format!("{second} ok"),
        ));
        let empty = || FluidStats {
            fluid: None,
            amount: 0,
            capacity: 0,
        };
        let mut stores = [empty(), empty()];
        let mut owners = vec![];
        for op in out {
            let Output::FluidChange(plan) = op else {
                continue;
            };
            owners.push(plan.mod_id.clone());
            let index = plan.from.1 as usize / 2;
            if matches!(plan.action, FluidAction::Transfer(..)) {
                let [source, target] = &mut stores;
                assert_eq!(plan.apply(source, Some(target)).unwrap(), 500);
                // Changed target kind fails atomically, including the source.
                let mut wrong = FluidStats {
                    fluid: Some("minecraft:lava".into()),
                    amount: 1,
                    capacity: 1000,
                };
                let before = (source.clone(), wrong.clone());
                assert!(plan.apply(source, Some(&mut wrong)).is_err());
                assert_eq!((source.clone(), wrong), before);
            } else {
                plan.apply(&mut stores[index], None).unwrap();
            }
        }
        assert_eq!(owners, [first, first, first, first, first, second]);
        assert_eq!(
            (stores[0].amount, stores[1].amount, stores[1].fluid.clone()),
            (250, 0, None)
        );
    }
}

#[test]
fn api62_invalid_attempts_consume_budget_and_reset_next_tick() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    command(&mut mods, "shared_a fluid-budget", "shared_a ok");
    mods.set_snapshot(Snapshot {
        tick: 2,
        players: vec![player()],
        ..Default::default()
    });
    command(&mut mods, "shared_a fluids", "shared_a ok");
}

#[test]
fn api61_missing_optional_request_export_is_silent_and_capabilities_are_required() {
    use horizon_mods::manifest::{Package, componentize};
    let fixture = Fixture::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap());
    let core = fs::read(target.join("wasm32-unknown-unknown/release/port_shared_b.wasm")).unwrap();
    let manifest =
        fs::read_to_string(root.join("fixtures/ports/shared-b/horizon-mod.toml")).unwrap();
    for remove_interface in [false, true] {
        let (stripped, mut metadata) = wit_component::metadata::decode(&core).unwrap();
        for (_, interface) in metadata.resolve.interfaces.iter_mut() {
            if interface.name.as_deref() == Some("net-events") {
                if remove_interface {
                    interface.functions.clear();
                } else {
                    interface.functions.shift_remove("request");
                }
            }
        }
        let mut legacy = stripped.unwrap();
        wit_component::embed_component_metadata(
            &mut legacy,
            &metadata.resolve,
            metadata.world,
            wit_component::StringEncoding::UTF8,
        )
        .unwrap();
        let component = componentize(&legacy).unwrap();
        fs::write(
            fixture.0.join("shared_b.hmod"),
            Package::write(&manifest, &component).unwrap(),
        )
        .unwrap();
        let mut mods = fixture.load(false);
        let out = command(&mut mods, "shared_a silent", "shared_a ok");
        assert_eq!(
            out.iter()
                .filter(|o| matches!(o, Output::Broadcast { .. }))
                .count(),
            1
        );
    }
    let component = Package::read(&packages()[1]).unwrap().wasm.unwrap();
    for cap in ["net", "fluids"] {
        let denied = manifest.replace(&format!(", \"{cap}\""), "");
        fs::write(
            fixture.0.join("shared_b.hmod"),
            Package::write(&denied, &component).unwrap(),
        )
        .unwrap();
        let mods = Mods::load_for(
            Runs::Server,
            &[fixture.0.join("shared_b.hmod")],
            |_| true,
            |_| false,
        );
        assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    }
}

#[test]
fn api63_shared_entries_are_visible_across_mods_and_watch_fires_in_write_order() {
    let fixture = Fixture::new();
    for reverse in [false, true] {
        let mut mods = fixture.load(reverse);
        // A writes its own key; only B hears it (own writes are not echoed).
        command(&mut mods, "shared_a shared-write", "shared_a ok");
        mods.deliver_shared_changes();
        assert_eq!(
            messages(&mut mods),
            ["shared_b saw shared_a shared_a:count"]
        );
        // B reads A's entry, whichever mod wrote it.
        command(
            &mut mods,
            "shared_b shared-read",
            "shared_b read shared_a 7",
        );
        // The second write is queued after the first delivery, in write order.
        command(&mut mods, "shared_b shared-write", "shared_b ok");
        mods.deliver_shared_changes();
        assert_eq!(
            messages(&mut mods),
            ["shared_a saw shared_b shared_b:count"]
        );
        command(
            &mut mods,
            "shared_a shared-read",
            "shared_a read shared_b 7",
        );
    }
}

#[test]
fn api63_shared_remove_keeps_other_mods_entries_and_clears_own_keys() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    command(&mut mods, "shared_a shared-write", "shared_a ok");
    mods.deliver_shared_changes();
    mods.drain();
    command(&mut mods, "shared_b shared-write", "shared_b ok");
    mods.deliver_shared_changes();
    mods.drain();
    command(&mut mods, "shared_b shared-remove", "shared_b ok");
    // B's own command asserted A's entry survived, its own is gone and its
    // key list is empty. A still reads and writes fine.
    command(&mut mods, "shared_a shared-write", "shared_a ok");
    command(
        &mut mods,
        "shared_b shared-read",
        "shared_b read shared_a 7",
    );
}

#[test]
fn api63_a_trapped_watcher_stops_alone_and_writes_keep_working() {
    let fixture = Fixture::new();
    let mut mods = fixture.load(false);
    assert!(mods.server_command(&player(), "shared_a shared-boom"));
    mods.deliver_shared_changes();
    let out = mods.drain();
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(matches!(mods.entries()[1].status, Status::Failed(_)));
    assert!(out.iter().any(|o| matches!(o, Output::Stopped { .. })));
    // The writer is unaffected: further shared writes still succeed. `command`
    // would demand both mods running, and B is deliberately stopped.
    assert!(mods.server_command(&player(), "shared_a shared-write"));
    assert_eq!(mods.entries()[0].status, Status::Running);
    mods.deliver_shared_changes();
}

#[test]
fn api63_missing_shared_changed_export_is_silent_and_capability_is_required() {
    use horizon_mods::manifest::{Package, componentize};
    let fixture = Fixture::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap());
    let core = fs::read(target.join("wasm32-unknown-unknown/release/port_shared_b.wasm")).unwrap();
    let manifest =
        fs::read_to_string(root.join("fixtures/ports/shared-b/horizon-mod.toml")).unwrap();
    // Without the optional `shared-changed` export the watcher hears nothing
    // and nothing else complains.
    let (stripped, mut metadata) = wit_component::metadata::decode(&core).unwrap();
    for (_, interface) in metadata.resolve.interfaces.iter_mut() {
        if interface.name.as_deref() == Some("server-events") {
            interface.functions.shift_remove("shared-changed");
        }
    }
    let mut legacy = stripped.unwrap();
    wit_component::embed_component_metadata(
        &mut legacy,
        &metadata.resolve,
        metadata.world,
        wit_component::StringEncoding::UTF8,
    )
    .unwrap();
    let component = componentize(&legacy).unwrap();
    fs::write(
        fixture.0.join("shared_b.hmod"),
        Package::write(&manifest, &component).unwrap(),
    )
    .unwrap();
    let mut mods = fixture.load(false);
    command(&mut mods, "shared_a shared-write", "shared_a ok");
    mods.deliver_shared_changes();
    assert!(messages(&mut mods).is_empty());
    // Without the capability the mod is refused at load.
    let denied = manifest.replace(", \"shared-attachments\"", "");
    fs::write(
        fixture.0.join("shared_b.hmod"),
        Package::write(&denied, &component).unwrap(),
    )
    .unwrap();
    let mods = Mods::load_for(
        Runs::Server,
        &[fixture.0.join("shared_b.hmod")],
        |_| true,
        |_| false,
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
}

#[test]
fn api63_shared_entries_round_trip_through_each_mods_saved_data() {
    let original = Fixture::new();
    let mut mods = original.load(false);
    for id in ["a", "b"] {
        command(
            &mut mods,
            &format!("shared_{id} shared-save"),
            &format!("shared_{id} ok"),
        );
    }
    mods.save_attachments();
    drop(mods);
    let reopened = Fixture::new();
    let data = Path::new(horizon_mods::manifest::STORAGE_DIR);
    for id in ["a", "b"] {
        let shared = data.join(format!("shared_{id}.shared-attachments"));
        let bytes = fs::read(original.0.join(&shared)).unwrap();
        assert!(!bytes.is_empty());
        fs::create_dir_all(reopened.0.join(&shared).parent().unwrap()).unwrap();
        fs::write(reopened.0.join(shared), bytes).unwrap();
    }
    drop(original);
    let mut fresh = reopened.load(true);
    for id in ["a", "b"] {
        command(
            &mut fresh,
            &format!("shared_{id} shared-restore"),
            &format!("shared_{id} ok"),
        );
    }
}
