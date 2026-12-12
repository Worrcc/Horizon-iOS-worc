//! API 53 guest checks for `world.transfer-items`: the call-time answer, the
//! refusals and the per-tick call and item caps. The host test's world has
//! (0,64,0) holding 4 sticks in slot 0, (2,64,0) empty with room, (4,64,0)
//! unloaded and (6,64,0) a block with no container.
use horizon_mod_sdk::server::{Args, BlockChangePos, world};

const DIM: &str = "minecraft:overworld";
const STICKS: i32 = 0;
const EMPTY: i32 = 2;
const UNLOADED: i32 = 4;
const NO_CONTAINER: i32 = 6;
const STICK: &str = "minecraft:stick";

fn at(x: i32) -> BlockChangePos {
    BlockChangePos { x, y: 64, z: 0 }
}

fn xfer(
    from: i32,
    from_face: i32,
    to: i32,
    to_face: i32,
    item: Option<&str>,
    amount: u32,
) -> Result<u32, String> {
    world::transfer_items(DIM, at(from), from_face, at(to), to_face, item, amount)
}

pub fn run(args: &Args) -> Result<Option<String>, String> {
    match args.text().trim() {
        // Both calls are answered from the source's 4 sticks at call time.
        "move" => {
            assert_eq!(xfer(STICKS, 1, EMPTY, 0, Some(STICK), 3), Ok(3));
            assert_eq!(xfer(STICKS, 1, EMPTY, 0, None, 64), Ok(4));
        }
        // Nothing to move from an empty source: 0, and no move is queued.
        "empty" => {
            assert_eq!(xfer(EMPTY, 1, STICKS, 0, None, 8), Ok(0));
            assert_eq!(
                xfer(STICKS, 1, EMPTY, 0, Some("minecraft:diamond_block"), 8),
                Ok(0)
            );
        }
        "refuse" => {
            assert!(
                xfer(STICKS, 1, STICKS, 0, None, 1)
                    .unwrap_err()
                    .contains("within one container")
            );
            assert!(xfer(STICKS, 1, UNLOADED, 0, None, 1).is_err());
            assert!(xfer(UNLOADED, 1, STICKS, 0, None, 1).is_err());
            assert!(
                xfer(STICKS, 1, NO_CONTAINER, 0, None, 1)
                    .unwrap_err()
                    .contains("no container")
            );
            assert!(
                xfer(NO_CONTAINER, 1, STICKS, 0, None, 1)
                    .unwrap_err()
                    .contains("no container")
            );
            assert!(xfer(STICKS, 1, EMPTY, 0, Some("minecraft:nope"), 1).is_err());
        }
        "bounds" => {
            assert!(
                xfer(STICKS, 1, EMPTY, 0, None, 0)
                    .unwrap_err()
                    .contains("1..64")
            );
            assert!(
                xfer(STICKS, 1, EMPTY, 0, None, 65)
                    .unwrap_err()
                    .contains("1..64")
            );
            assert!(xfer(STICKS, 6, EMPTY, 0, None, 1).is_err());
            assert!(xfer(STICKS, -1, EMPTY, 0, None, 1).is_err());
            assert!(xfer(STICKS, 1, EMPTY, 6, None, 1).is_err());
        }
        // 64 calls per tick: the 65th is refused.
        "calls" => {
            for _ in 0..64 {
                assert_eq!(xfer(STICKS, 1, EMPTY, 0, None, 1), Ok(1));
            }
            assert!(
                xfer(STICKS, 1, EMPTY, 0, None, 1)
                    .unwrap_err()
                    .contains("64 item transfers")
            );
        }
        // 256 items per tick: four 64-item calls, then the fifth is refused.
        "slots" => {
            for _ in 0..4 {
                assert_eq!(xfer(STICKS, 1, EMPTY, 0, None, 64), Ok(4));
            }
            assert!(
                xfer(STICKS, 1, EMPTY, 0, None, 64)
                    .unwrap_err()
                    .contains("256 moved items")
            );
        }
        _ => return Err("unknown mode".into()),
    }
    Ok(Some("transfer53 ok".into()))
}
