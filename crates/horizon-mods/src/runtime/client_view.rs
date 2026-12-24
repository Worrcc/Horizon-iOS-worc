//! Optional API 107 exports (capability `client-view-events`): camera angles,
//! fog, block outline, item frame contents and tooltips. Only commit a
//! decision after [`Mods::call`] succeeds.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "client-view-events-host",
});

pub use exports::horizon::mods::client_view_events::FogPlanes;

macro_rules! dispatch {
    ($mods:ident, $method:ident($($arg:expr),*) => $result:pat => $body:block) => {
        for i in 0..$mods.entries.len() {
            if !$mods.entries[i].run.as_ref().is_some_and(|r| r.client_view.is_some()) {
                continue;
            }
            if let Some($result) = $mods.call(i, FUEL_FRAME, |run| {
                run.client_view.as_ref().unwrap().horizon_mods_client_view_events()
                    .$method(&mut run.store, $($arg),*)
            }) $body
        }
    };
}

fn valid_planes(p: &FogPlanes) -> bool {
    [
        p.environmental_start,
        p.environmental_end,
        p.render_distance_start,
        p.render_distance_end,
        p.sky_end,
        p.cloud_end,
    ]
    .iter()
    .all(|v| v.is_finite())
        && p.environmental_end > p.environmental_start
        && p.render_distance_end > p.render_distance_start
        && p.sky_end >= 0.0
        && p.cloud_end >= 0.0
}

impl Mods {
    /// Whether any mod hears these: the game builds no arguments otherwise.
    pub fn wants_client_view(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.client_view.is_some()))
    }

    /// Yaw, pitch and roll in degrees.
    pub fn camera_angles(&mut self, partial: f32, mut angles: [f32; 3]) -> [f32; 3] {
        dispatch!(self, call_camera_angles(partial, angles[0], angles[1], angles[2]) => (y, p, r) => {
            if [y, p, r].iter().all(|v| v.is_finite()) {
                angles = [y, p, r];
            }
        });
        angles
    }

    pub fn fog_color(&mut self, partial: f32, medium: &str, mut rgb: [f32; 3]) -> [f32; 3] {
        dispatch!(self, call_fog_color(partial, medium, rgb[0], rgb[1], rgb[2]) => (r, g, b) => {
            if [r, g, b].iter().all(|v| (0.0..=1.0).contains(v)) {
                rgb = [r, g, b];
            }
        });
        rgb
    }

    pub fn fog_distances(
        &mut self,
        partial: f32,
        medium: &str,
        mut planes: FogPlanes,
    ) -> FogPlanes {
        dispatch!(self, call_fog_distances(partial, medium, planes) => answer => {
            if valid_planes(&answer) {
                planes = answer;
            }
        });
        planes
    }

    /// Whether a mod hides the outline of the block at `pos`.
    pub fn block_outline_hidden(&mut self, pos: [i32; 3], block: &str) -> bool {
        let [x, y, z] = pos;
        dispatch!(self, call_block_outline(x, y, z, block) => hide => {
            if hide {
                return true;
            }
        });
        false
    }

    /// Whether a mod hides what the item frame holds.
    pub fn item_in_frame_hidden(&mut self, entity: u32, pos: [i32; 3], item: &str) -> bool {
        let [x, y, z] = pos;
        dispatch!(self, call_item_in_frame(entity, x, y, z, item) => hide => {
            if hide {
                return true;
            }
        });
        false
    }

    /// Whether a mod hides the tooltip of `item` (empty: a text tooltip).
    pub fn tooltip_hidden(&mut self, item: &str, x: f32, y: f32) -> bool {
        dispatch!(self, call_tooltip_pre(item, x, y) => hide => {
            if hide {
                return true;
            }
        });
        false
    }

    /// Background, top border and bottom border, `0xAARRGGBB`.
    pub fn tooltip_colors(&mut self, item: &str, mut colors: [u32; 3]) -> [u32; 3] {
        dispatch!(self, call_tooltip_color(item, colors[0], colors[1], colors[2]) => (a, b, c) => {
            colors = [a, b, c];
        });
        colors
    }
}
