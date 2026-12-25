//! `client-register-extra-faces` (API 118). Cows are one box around the feet
//! whose south face is mirrored and whose up face is a corner of the sprite.
use horizon_mod_sdk::{
    Mod, Registration,
    client_register_extra::{
        BoxFace, BoxMotion, BoxSide, ModelBox, Motion, set_box_faces, set_box_motions,
        set_entity_renderer,
    },
};

struct Port;

impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        let cow = "minecraft:cow";
        let south = BoxFace {
            index: 0,
            side: BoxSide::South,
            uv: (16.0, 0.0, 0.0, 16.0),
        };
        let up = BoxFace {
            side: BoxSide::Up,
            uv: (0.0, 0.0, 4.0, 8.0),
            ..south
        };
        // Refused: no boxes yet, a bad index, a UV off the sprite or not a number.
        assert!(set_box_faces(cow, false, &[south]).is_err());
        set_entity_renderer(
            cow,
            &[ModelBox {
                from: (-4.0, 0.0, -4.0),
                to: (4.0, 24.0, 4.0),
                sprite: "minecraft:block/stone".into(),
                tint: 0x00ff_ffff,
            }],
        )?;
        set_box_faces(cow, false, &[south, up])?;
        assert!(set_box_faces(cow, true, &[south]).is_err());
        for bad in [
            BoxFace { index: 1, ..south },
            BoxFace {
                uv: (0.0, 0.0, 16.5, 16.0),
                ..south
            },
            BoxFace {
                uv: (f32::NAN, 0.0, 16.0, 16.0),
                ..south
            },
        ] {
            assert!(set_box_faces(cow, false, &[bad]).is_err());
        }
        assert!(set_box_faces(cow, false, &[south; 7]).is_err());
        // Motions leave the faces alone.
        let still = BoxMotion {
            index: 0,
            pivot: (0.0, 0.0, 0.0),
            motion: Motion::Swing((0.0, 0.0)),
        };
        set_box_motions(cow, false, &[still])?;
        Ok((Self, Registration::new()))
    }
}

horizon_mod_sdk::export_mod!(Port);
