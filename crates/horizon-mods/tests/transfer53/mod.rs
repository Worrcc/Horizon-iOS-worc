use super::*;
use horizon_mods::{BlockChangePos, ItemTransfer, MachineStack, WorldView};

const ID: &str = "test_api20_server";

/// (0,64,0) holds 4 sticks in slot 0, (2,64,0) is empty with room, (4,64,0)
/// is unloaded and (6,64,0) is a block with no container.
struct View;
impl WorldView for View {
    fn block(&self, dim: &str, x: i32, y: i32, z: i32) -> Option<String> {
        if !self.has_dimension(dim) || y != 64 || z != 0 {
            return None;
        }
        matches!(x, 0 | 2 | 6).then(|| "demo:crate".into())
    }
    fn biome(&self, _: &str, _: i32, _: i32, _: i32) -> Option<String> {
        None
    }
    fn has_dimension(&self, dim: &str) -> bool {
        dim == "minecraft:overworld"
    }
    fn check_state(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn check_item_stack(&self, item: &str, count: u32) -> Result<(), String> {
        if matches!(item, "minecraft:stick" | "minecraft:diamond_block")
            && (1..=64).contains(&count)
        {
            Ok(())
        } else {
            Err("invalid item".into())
        }
    }
    fn machine_stacks(&self, dim: &str, pos: BlockChangePos) -> Option<Vec<Option<MachineStack>>> {
        if dim != "minecraft:overworld" || pos.y != 64 || pos.z != 0 {
            return None;
        }
        match pos.x {
            0 => Some(vec![
                Some(MachineStack {
                    item: "minecraft:stick".into(),
                    count: 4,
                    components: None,
                }),
                None,
            ]),
            2 => Some(vec![None, None]),
            _ => None,
        }
    }
}

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

/// Run one mode on `tick`; it must reply ok and leave the mod running.
/// Returns the transfers it queued.
fn run(mods: &mut Mods, tick: u64, mode: &str) -> Vec<ItemTransfer> {
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        ..Default::default()
    });
    mods.lend_world(Box::new(View));
    mods.drain();
    assert!(mods.server_command(&player(), &format!("transfer53 {mode}")));
    let out = mods.drain();
    assert!(
        out.iter().any(
            |o| matches!(o, Output::Reply { text, error: false, .. } if text == "transfer53 ok")
        ),
        "{mode}: {out:?}"
    );
    assert!(mods.is_running());
    out.into_iter()
        .filter_map(|o| match o {
            Output::ItemTransfer(t) => Some(t),
            _ => None,
        })
        .collect()
}

fn fresh() -> Mods {
    let mods = load("transfer53.hmod");
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    mods
}

#[test]
fn api53_transfer_queues_at_most_what_the_source_holds() {
    let mut mods = fresh();
    let plans = run(&mut mods, 1, "move");
    assert_eq!(plans.len(), 2);
    let first = &plans[0];
    assert_eq!(first.mod_id, ID);
    assert_eq!(first.dimension, "minecraft:overworld");
    assert_eq!((first.from.x, first.from.y, first.from.z), (0, 64, 0));
    assert_eq!((first.to.x, first.to.y, first.to.z), (2, 64, 0));
    assert_eq!((first.from_face, first.to_face), (1, 0));
    assert_eq!(first.item.as_deref(), Some("minecraft:stick"));
    assert_eq!(first.amount, 3);
    // The second call asks for 64 of any item: only the 4 held are queued.
    assert_eq!(plans[1].item, None);
    assert_eq!(plans[1].amount, 4);
}

#[test]
fn api53_empty_source_queues_nothing() {
    let mut mods = fresh();
    assert!(run(&mut mods, 1, "empty").is_empty());
}

#[test]
fn api53_refusals_queue_nothing() {
    let mut mods = fresh();
    assert!(run(&mut mods, 1, "refuse").is_empty());
}

#[test]
fn api53_rejects_bad_amounts_faces_and_items() {
    let mut mods = fresh();
    assert!(run(&mut mods, 1, "bounds").is_empty());
}

#[test]
fn api53_at_most_64_calls_per_mod_per_tick_reset_next_tick() {
    let mut mods = fresh();
    assert_eq!(run(&mut mods, 1, "calls").len(), 64);
    assert_eq!(run(&mut mods, 2, "calls").len(), 64);
}

#[test]
fn api53_at_most_256_moved_items_per_mod_per_tick_reset_next_tick() {
    let mut mods = fresh();
    let plans = run(&mut mods, 1, "slots");
    assert_eq!(plans.len(), 4);
    assert!(plans.iter().all(|p| p.amount == 4));
    assert_eq!(run(&mut mods, 2, "slots").len(), 4);
}

#[test]
fn api53_transfer_is_level_53() {
    let wasm = Package::read(&mods_dir().join("transfer53.hmod"))
        .unwrap()
        .wasm
        .unwrap();
    let imports = horizon_mods::api_level::imports(&wasm).unwrap();
    assert!(imports.iter().any(|i| i == "world.transfer-items"));
    assert_eq!(
        horizon_mods::api_level::level_of("world.transfer-items"),
        Some(53)
    );
    assert_eq!(
        horizon_mods::api_level::needed(imports.iter().map(String::as_str)).0,
        53
    );
}
