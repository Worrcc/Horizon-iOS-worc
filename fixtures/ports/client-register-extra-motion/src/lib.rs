//! `client-register-extra-motion` (API 115). Cows are a head box that looks
//! and a leg box that swings.
use horizon_mod_sdk::{
    Mod, Registration,
    client_register_extra::{BoxMotion, ModelBox, Motion, set_box_motions, set_entity_renderer},
};

struct Port;

impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        let cube = ModelBox {
            from: (-4.0, 0.0, 4.0),
            to: (4.0, 8.0, 12.0),
            sprite: "minecraft:block/stone".into(),
            tint: 0x00ff_ffff,
        };
        let head = BoxMotion {
            index: 0,
            pivot: (0.0, 8.0, 0.0),
            motion: Motion::Head,
        };
        let leg = BoxMotion {
            index: 1,
            pivot: (0.0, 8.0, 8.0),
            motion: Motion::Swing((0.0, 80.0)),
        };
        // Refused: no boxes yet, a bad index, a non-finite pivot or angle.
        assert!(set_box_motions("minecraft:cow", false, &[head]).is_err());
        set_entity_renderer("minecraft:cow", &[cube.clone(), cube])?;
        set_box_motions("minecraft:cow", false, &[head, leg])?;
        assert!(set_box_motions("minecraft:cow", true, &[head]).is_err());
        for bad in [
            BoxMotion { index: 2, ..head },
            BoxMotion {
                pivot: (f32::NAN, 0.0, 0.0),
                ..head
            },
            BoxMotion {
                motion: Motion::Swing((0.0, f32::INFINITY)),
                ..head
            },
        ] {
            assert!(set_box_motions("minecraft:cow", false, &[bad]).is_err());
        }
        assert!(set_box_motions("minecraft:cow", false, &[head; 3]).is_err());
        Ok((Self, Registration::new()))
    }
}

horizon_mod_sdk::export_mod!(Port);
