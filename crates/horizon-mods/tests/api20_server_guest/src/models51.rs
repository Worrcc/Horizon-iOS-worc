//! One sandbox command for API 51's `block-entities.set-model`, plus its
//! bounds. The host test's world is blockentities49's: (0,64,0) demo:machine
//! attached by this mod, (2,64,0) demo:other by another mod, (3,64,0)
//! demo:fresh with nothing.
use be::{BlockEntityModel as M, BlockEntityPos as P};
use horizon_mod_sdk::server::{Args, block_entities as be};
const DIM: &str = "minecraft:overworld";
const MINE: P = P { x: 0, y: 64, z: 0 };
const OTHER: P = P { x: 2, y: 64, z: 0 };
const FRESH: P = P { x: 3, y: 64, z: 0 };
fn model(model: &str, texture: &str) -> Option<M> {
    Some(M {
        model: model.into(),
        texture: texture.into(),
    })
}
pub fn run(args: &Args) -> Result<Option<String>, String> {
    match args.text().trim() {
        "set" => {
            be::set_model(DIM, MINE, model("demo:forge", "demo:entity/forge").as_ref())?;
            be::set_model(DIM, MINE, None)?;
            assert!(
                be::set_model(
                    DIM,
                    FRESH,
                    model("demo:forge", "demo:entity/forge").as_ref()
                )
                .is_err()
            );
            assert!(
                be::set_model(
                    DIM,
                    OTHER,
                    model("demo:forge", "demo:entity/forge").as_ref()
                )
                .is_err()
            );
            for (m, t) in [
                ("minecraft:forge", "demo:entity/forge"),
                ("demo:../forge", "demo:entity/forge"),
                ("forge", "demo:entity/forge"),
                ("demo:forge", "demo"),
            ] {
                assert!(
                    be::set_model(DIM, MINE, model(m, t).as_ref()).is_err(),
                    "{m} {t}"
                );
            }
        }
        // Two ticks (64 calls per tick): "cap 0" binds m0..m31, "cap 32" m32..m63.
        mode if mode.starts_with("cap ") => {
            let from: u32 = mode[4..].parse().map_err(|_| "cap <n>")?;
            for i in from..from + 32 {
                be::set_model(
                    DIM,
                    MINE,
                    model(&format!("demo:m{i}"), "demo:entity/a").as_ref(),
                )?;
            }
            if from == 32 {
                let e = be::set_model(DIM, MINE, model("demo:m64", "demo:entity/a").as_ref());
                assert!(e.unwrap_err().contains("64 distinct"));
                // A model it already bound is no new one.
                be::set_model(DIM, MINE, model("demo:m0", "demo:entity/b").as_ref())?;
            }
        }
        "trap" => {
            be::set_model(DIM, MINE, model("demo:forge", "demo:entity/forge").as_ref())?;
            be::set_slots(DIM, MINE, &[1])?;
            panic!("models51 trap");
        }
        _ => return Err("unknown mode".into()),
    }
    Ok(Some("models51 ok".into()))
}
