//! `client-view-events` (API 107). Stone has no outline; diamonds are hidden
//! from item frames and tooltips. A partial tick of -1 traps and one of 2
//! answers out of range.
use horizon_mod_sdk::{
    Mod, Registration,
    client_view_events::{self, FogPlanes},
};

struct Port;
impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

impl client_view_events::Guest for Port {
    fn camera_angles(partial: f32, yaw: f32, pitch: f32, roll: f32) -> (f32, f32, f32) {
        if partial < 0.0 {
            panic!("trap");
        }
        if partial == 2.0 {
            return (f32::NAN, 0.0, 0.0);
        }
        (yaw + 10.0, pitch + 5.0, roll + 30.0)
    }
    fn fog_color(partial: f32, _medium: String, _r: f32, _g: f32, _b: f32) -> (f32, f32, f32) {
        if partial == 2.0 {
            (2.0, 0.0, 0.0)
        } else {
            (0.25, 0.5, 0.75)
        }
    }
    fn fog_distances(partial: f32, _medium: String, planes: FogPlanes) -> FogPlanes {
        if partial == 2.0 {
            return FogPlanes {
                environmental_end: -1.0,
                ..planes
            };
        }
        FogPlanes {
            environmental_start: 1.0,
            environmental_end: 2.0,
            render_distance_start: 3.0,
            render_distance_end: 4.0,
            sky_end: 5.0,
            cloud_end: 6.0,
        }
    }
    fn block_outline(_x: i32, _y: i32, _z: i32, block: String) -> bool {
        block == "minecraft:stone"
    }
    fn item_in_frame(_entity: u32, _x: i32, _y: i32, _z: i32, item: String) -> bool {
        item == "minecraft:diamond"
    }
    fn tooltip_pre(item: String, x: f32, y: f32) -> bool {
        item == "minecraft:diamond" || item.is_empty() && (x, y) == (1.0, 1.0)
    }
    fn tooltip_color(_item: String, _bg: u32, _top: u32, _bottom: u32) -> (u32, u32, u32) {
        (0xff11_2233, 0xff44_5566, 0xff77_8899)
    }
}

horizon_mod_sdk::export_mod!(Port);
#[cfg(target_arch = "wasm32")]
client_view_events::export!(Port);
