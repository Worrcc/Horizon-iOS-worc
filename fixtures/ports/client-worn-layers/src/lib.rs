//! `client-worn-layers` (API 123). Whoever wears a diamond in an extra slot
//! has a hat that turns with the head and a box on the left leg.
use horizon_mod_sdk::{
    Mod, Registration,
    client_register_extra::{BoxSide, ModelBox, Motion, WornBox, set_worn_layer},
};

struct Port;

fn hat() -> WornBox {
    WornBox {
        box_: ModelBox {
            from: (-4.0, 32.0, -4.0),
            to: (4.0, 36.0, 4.0),
            sprite: "minecraft:block/stone".into(),
            tint: 0x00ff_ffff,
        },
        motion: Some(((0.0, 24.0, 0.0), Motion::Head)),
        faces: vec![(BoxSide::Up, (0.0, 0.0, 8.0, 8.0))],
    }
}

impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        let diamond = "minecraft:diamond";
        let mut leg = hat();
        leg.box_.from = (0.0, 0.0, -2.0);
        leg.box_.to = (4.0, 12.0, 2.0);
        leg.motion = Some(((2.0, 12.0, 0.0), Motion::Swing((180.0, 80.0))));
        leg.faces.clear();
        set_worn_layer(diamond, &[hat(), leg])?;
        // Refused, and the boxes above stay.
        let bad = |change: fn(&mut WornBox)| {
            let mut b = hat();
            change(&mut b);
            assert!(set_worn_layer(diamond, &[b]).is_err());
        };
        bad(|b| b.box_.to.1 = f32::NAN);
        bad(|b| b.motion = Some(((0.0, 999.0, 0.0), Motion::Head)));
        bad(|b| b.faces[0].1.0 = 17.0);
        bad(|b| b.faces = vec![b.faces[0]; 7]);
        assert!(set_worn_layer(diamond, &vec![hat(); 33]).is_err());
        assert!(set_worn_layer("no id", &[hat()]).is_err());
        // 128 items at most; no boxes gives the place back.
        for i in 1..128 {
            set_worn_layer(&format!("test:i{i}"), &[hat()])?;
        }
        assert!(set_worn_layer("test:over", &[hat()]).is_err());
        for i in 1..128 {
            set_worn_layer(&format!("test:i{i}"), &[])?;
        }
        Ok((Self, Registration::new()))
    }
}

horizon_mod_sdk::export_mod!(Port);
