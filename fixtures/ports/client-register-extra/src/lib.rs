//! `client-register-extra` (API 111). Cows are one box, pigs and players wear
//! one, the red X is hidden, the red marker draws as a banner and diamonds
//! have an image in their tooltip. With `player-model`, only the player's
//! model is replaced.
use horizon_mod_sdk::{
    Mod, Registration,
    client_register_extra::{
        DecorationRender, ModelBox, TooltipComponent, TooltipElement, TooltipPaint,
        set_entity_layer, set_entity_renderer, set_map_decoration_renderer, set_tooltip_component,
    },
};

struct Port;

fn cube() -> ModelBox {
    ModelBox {
        from: (-8.0, 0.0, -8.0),
        to: (8.0, 16.0, 8.0),
        sprite: "minecraft:block/stone".into(),
        tint: 0x00ff_0000,
    }
}

/// Refused registrations: each must answer an error and keep nothing.
fn bounds() {
    assert!(set_entity_renderer("cow", &[cube()]).is_err());
    assert!(set_entity_renderer("minecraft:bat", &vec![cube(); 33]).is_err());
    let mut far = cube();
    far.to.0 = f32::INFINITY;
    assert!(set_entity_layer("minecraft:bat", &[far]).is_err());
    for i in 0..16 {
        set_entity_layer(&format!("test:e{i}"), &[cube()]).unwrap();
    }
    assert!(set_entity_layer("test:e16", &[cube()]).is_err());
    for i in 0..16 {
        set_entity_layer(&format!("test:e{i}"), &[]).unwrap();
    }
    let outside = TooltipComponent {
        width: 8,
        height: 8,
        elements: vec![TooltipElement {
            x: 4,
            y: 0,
            width: 8,
            height: 8,
            paint: TooltipPaint::Fill(0),
        }],
    };
    assert!(set_tooltip_component("minecraft:stick", Some(&outside)).is_err());
}

impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        if cfg!(feature = "player-model") {
            set_entity_renderer("minecraft:player", &[cube()])?;
            return Ok((Self, Registration::new()));
        }
        bounds();
        set_entity_renderer("minecraft:cow", &[cube()])?;
        set_entity_layer("minecraft:pig", &[cube()])?;
        set_entity_layer("minecraft:player", &[cube()])?;
        set_map_decoration_renderer("minecraft:red_x", &DecorationRender::Hidden)?;
        set_map_decoration_renderer(
            "minecraft:red_marker",
            &DecorationRender::Sprite("map/decorations/white_banner".into()),
        )?;
        set_tooltip_component(
            "minecraft:diamond",
            Some(&TooltipComponent {
                width: 200,
                height: 40,
                elements: vec![
                    TooltipElement {
                        x: 0,
                        y: 0,
                        width: 200,
                        height: 40,
                        paint: TooltipPaint::Fill(0xff12_3456),
                    },
                    TooltipElement {
                        x: 4,
                        y: 4,
                        width: 16,
                        height: 16,
                        paint: TooltipPaint::Sprite("minecraft:block/stone".into()),
                    },
                ],
            }),
        )?;
        Ok((Self, Registration::new()))
    }
}

horizon_mod_sdk::export_mod!(Port);
