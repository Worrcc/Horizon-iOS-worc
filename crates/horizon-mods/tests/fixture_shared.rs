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
