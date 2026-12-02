//! One sandbox command for each API 49 import, plus boundary checks. The
//! host test's world has: (0,64,0) demo:machine attached by this mod,
//! (2,64,0) demo:other attached by another mod, (3,64,0) demo:fresh with
//! nothing, (1,64,0) minecraft:stone.
use be::BlockEntityPos as P;
use fp::BlockFace as F;
use horizon_mod_sdk::server::{Args, BlockPos, block_entities as be, fake_player as fp, players};
const DIM: &str = "minecraft:overworld";
const MINE: P = P { x: 0, y: 64, z: 0 };
const STONE: P = P { x: 1, y: 64, z: 0 };
const OTHER: P = P { x: 2, y: 64, z: 0 };
const FRESH: P = P { x: 3, y: 64, z: 0 };
pub fn run(args: &Args) -> Result<Option<String>, String> {
    match args.text().trim() {
        "attach" => {
            be::attach(DIM, FRESH, true)?;
            // Pending in this call: writes may follow at once.
            be::set_slots(DIM, FRESH, &[1])?;
            be::attach(DIM, MINE, false)?;
            assert!(be::attach(DIM, STONE, true).is_err());
            assert!(be::attach(DIM, OTHER, true).is_err());
        }
        "detach" => {
            be::detach(DIM, MINE)?;
            assert!(be::detach(DIM, FRESH).is_err());
            assert!(be::detach(DIM, OTHER).is_err());
        }
        "get" => {
            let state = be::get(DIM, MINE)?.ok_or("no state")?;
            assert_eq!(state.slots, [1, 2]);
            assert_eq!(state.data, [9]);
            assert!(state.ticking);
            assert!(be::get(DIM, FRESH)?.is_none());
            assert!(be::get(DIM, OTHER).is_err());
        }
        "slots" => {
            be::set_slots(DIM, MINE, &[5; 8])?;
            assert!(be::set_slots(DIM, MINE, &[5; 9]).is_err());
            assert!(be::set_slots(DIM, FRESH, &[1]).is_err());
            assert!(be::set_slots(DIM, OTHER, &[1]).is_err());
        }
        "data" => {
            be::set_data(DIM, MINE, &[7; 4096])?;
            assert!(be::set_data(DIM, MINE, &[7; 4097]).is_err());
            assert!(be::set_data(DIM, FRESH, &[1]).is_err());
        }
        "errors" => {
            assert!(be::get(DIM, P { x: 0, y: 10, z: 0 }).is_err());
            assert!(be::get("test:nowhere", MINE).is_err());
            assert!(
                be::attach(
                    DIM,
                    P {
                        x: 40_000_000,
                        y: 64,
                        z: 0
                    },
                    true
                )
                .is_err()
            );
        }
        "bind" => {
            be::bind_menu(DIM, MINE, 4)?;
            be::bind_menu(DIM, MINE, 0)?;
            assert!(be::bind_menu(DIM, MINE, 9).is_err());
            assert!(be::bind_menu(DIM, FRESH, 1).is_err());
            assert!(be::bind_menu(DIM, OTHER, 1).is_err());
        }
        // Run inside the host's request loop: the replies are the test's.
        "use" => {
            assert!(fp::use_item_as(DIM, MINE, 2, STONE, F::Up)?);
            for (machine, slot, pos) in [
                (OTHER, 0, STONE),
                (FRESH, 0, STONE),
                (MINE, 256, STONE),
                (MINE, 0, MINE),
                (MINE, 0, P { x: 5, y: 64, z: 0 }),
                (MINE, 0, P { x: 1, y: 63, z: 0 }),
            ] {
                assert!(fp::use_item_as(DIM, machine, slot, pos, F::Up).is_err());
            }
            assert!(fp::use_item_as("test:nowhere", MINE, 0, STONE, F::Up).is_err());
        }
        "break" => {
            fp::break_with(DIM, MINE, Some(1), STONE)?;
            fp::break_with(DIM, MINE, None, FRESH)?;
            assert!(fp::break_with(DIM, OTHER, None, STONE).is_err());
            assert!(fp::break_with(DIM, MINE, Some(256), STONE).is_err());
            assert!(fp::break_with(DIM, MINE, None, P { x: 0, y: 64, z: 9 }).is_err());
        }
        "use-cap" => {
            let mut ok = 0;
            while fp::use_item_as(DIM, MINE, 0, STONE, F::North).is_ok() {
                ok += 1;
                assert!(ok <= 16);
            }
            assert_eq!(ok, 16);
        }
        "break-cap" => {
            let mut ok = 0;
            while fp::break_with(DIM, MINE, None, STONE).is_ok() {
                ok += 1;
                assert!(ok <= 64);
            }
            assert_eq!(ok, 64);
        }
        "budget" => {
            let mut ok = 0;
            while be::get(DIM, MINE).is_ok() {
                ok += 1;
                assert!(ok <= 64);
            }
            assert_eq!(ok, 64);
        }
        _ => return Err("unknown mode".into()),
    }
    Ok(Some("blockentities49 ok".into()))
}
pub fn ticked(dimension: &str, pos: BlockPos, state: &str) {
    if state == "demo:trap" {
        panic!("blockentities49 trap");
    }
    if state == "demo:spin" {
        loop {
            core::hint::spin_loop();
        }
    }
    players::broadcast(&format!("be {dimension} {} {state}", pos.x));
}
