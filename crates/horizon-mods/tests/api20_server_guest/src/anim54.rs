//! One sandbox command for API 54's `block-entities.set-animation`, plus its
//! bounds, in models51's world: (0,64,0) attached by this mod, (2,64,0) by
//! another mod, (3,64,0) with nothing.
use be::{AnimationLoop, BlockEntityAnimation as A, BlockEntityPos as P};
use horizon_mod_sdk::server::{Args, block_entities as be};
const DIM: &str = "minecraft:overworld";
const MINE: P = P { x: 0, y: 64, z: 0 };
const OTHER: P = P { x: 2, y: 64, z: 0 };
const FRESH: P = P { x: 3, y: 64, z: 0 };
fn anim(name: &str, speed: f32, loop_mode: Option<AnimationLoop>) -> A {
    A {
        name: name.into(),
        speed,
        loop_mode,
    }
}
pub fn run(args: &Args) -> Result<Option<String>, String> {
    match args.text().trim() {
        "set" => {
            let spin = anim("animation.forge.spin", 1.0, Some(AnimationLoop::Repeat));
            be::set_animation(DIM, MINE, Some(&spin))?;
            be::set_animation(DIM, MINE, None)?;
            assert!(be::set_animation(DIM, FRESH, Some(&spin)).is_err());
            assert!(be::set_animation(DIM, OTHER, Some(&spin)).is_err());
            let long = "a".repeat(257);
            for bad in [
                anim("", 1.0, None),
                anim(&long, 1.0, None),
                anim("a", -1.0, None),
                anim("a", 16.5, None),
                anim("a", f32::NAN, None),
            ] {
                assert!(
                    be::set_animation(DIM, MINE, Some(&bad)).is_err(),
                    "{}",
                    bad.name
                );
            }
        }
        // Two ticks (64 calls per tick): "cap 0" plays a0..a31, "cap 32" a32..a63.
        mode if mode.starts_with("cap ") => {
            let from: u32 = mode[4..].parse().map_err(|_| "cap <n>")?;
            for i in from..from + 32 {
                be::set_animation(DIM, MINE, Some(&anim(&format!("a{i}"), 1.0, None)))?;
            }
            if from == 32 {
                let e = be::set_animation(DIM, MINE, Some(&anim("a64", 1.0, None)));
                assert!(e.unwrap_err().contains("64 distinct"));
                // A name it already played is no new one.
                let hold = anim("a0", 2.0, Some(AnimationLoop::Hold));
                be::set_animation(DIM, MINE, Some(&hold))?;
            }
        }
        "trap" => {
            let spin = anim("animation.forge.spin", 1.0, Some(AnimationLoop::Repeat));
            be::set_animation(DIM, MINE, Some(&spin))?;
            be::set_slots(DIM, MINE, &[1])?;
            panic!("anim54 trap");
        }
        _ => return Err("unknown mode".into()),
    }
    Ok(Some("anim54 ok".into()))
}
