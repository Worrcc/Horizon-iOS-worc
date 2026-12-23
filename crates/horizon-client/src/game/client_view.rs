//! API 107 (`client-view-events`): the engine's side of the view callbacks.
//! Each asks nothing and allocates nothing while no mod subscribes.
use super::Game;
use horizon_client::{
    camera::CameraEntity,
    fog::{FogData, FogType},
    items::ItemStack,
};

/// Item frames a frame asks mods about; the rest draw as vanilla.
// shortcut: one cap for all mods, per frame; per-mod fuel already bounds a call.
#[cfg(feature = "mods")]
pub(super) const FRAME_ITEMS_ASKED: usize = 256;

impl Game<'_> {
    /// `ViewportEvent.ComputeCameraAngles`, inside `Camera.alignWithEntity`: mods turn
    /// the entity's rotation before the camera mirrors and pulls back along it.
    /// Returns the roll to multiply in before the view matrix, or None unasked.
    pub(super) fn mod_camera_angles(
        &mut self,
        partial: f32,
        entity: &mut CameraEntity,
        mirrored: bool,
    ) -> Option<f32> {
        #[cfg(feature = "mods")]
        if self.mods.mods.wants_client_view() && !self.shows_panorama() {
            let own = [entity.view_y_rot(partial), entity.view_x_rot(partial), 0.0];
            let [yaw, pitch, roll] = self.mods.mods.camera_angles(partial, own);
            (entity.y_rot, entity.y_rot_o) = (yaw, yaw);
            (entity.x_rot, entity.x_rot_o) = (pitch, pitch);
            return Some(if mirrored { -roll } else { roll });
        }
        let _ = (partial, entity, mirrored);
        None
    }

    /// `ViewportEvent.ComputeFogColor`, then `ViewportEvent.RenderFog`.
    pub(super) fn mod_fog(&mut self, partial: f32, fog_type: FogType, fog: &mut FogData) {
        #[cfg(feature = "mods")]
        if self.mods.mods.wants_client_view() {
            let medium = match fog_type {
                FogType::Water => "water",
                FogType::Lava => "lava",
                FogType::PowderSnow => "powder-snow",
                FogType::Atmospheric => "atmospheric",
            };
            let [r, g, b, a] = fog.color;
            let [r, g, b] = self.mods.mods.fog_color(partial, medium, [r, g, b]);
            fog.color = [r, g, b, a];
            let planes = self.mods.mods.fog_distances(
                partial,
                medium,
                horizon_mods::FogPlanes {
                    environmental_start: fog.environmental_start,
                    environmental_end: fog.environmental_end,
                    render_distance_start: fog.render_distance_start,
                    render_distance_end: fog.render_distance_end,
                    sky_end: fog.sky_end,
                    cloud_end: fog.cloud_end,
                },
            );
            fog.environmental_start = planes.environmental_start;
            fog.environmental_end = planes.environmental_end;
            fog.render_distance_start = planes.render_distance_start;
            fog.render_distance_end = planes.render_distance_end;
            fog.sky_end = planes.sky_end;
            fog.cloud_end = planes.cloud_end;
        }
        let _ = (partial, fog_type, fog);
    }

    /// `ExtractBlockOutlineRenderStateEvent`, cancelled.
    pub(super) fn mod_hides_block_outline(&mut self, pos: [i32; 3]) -> bool {
        #[cfg(feature = "mods")]
        if self.mods.mods.wants_client_view() {
            let state = self.world.block(pos[0], pos[1], pos[2]);
            let name = &self.res.facts().get(state).name;
            return self.mods.mods.block_outline_hidden(pos, name);
        }
        let _ = pos;
        false
    }

    /// `RenderTooltipEvent.Pre`, cancelled.
    pub(super) fn mod_hides_tooltip(&mut self, stack: Option<&ItemStack>, x: f32, y: f32) -> bool {
        #[cfg(feature = "mods")]
        if self.mods.mods.wants_client_view() {
            let item = stack.map_or("", |s| &s.item);
            return self.mods.mods.tooltip_hidden(item, x, y);
        }
        let _ = (stack, x, y);
        false
    }

    /// `RenderTooltipEvent.Color`: background, top and bottom border, ARGB.
    pub(super) fn mod_tooltip_colors(&mut self, stack: Option<&ItemStack>, colors: &mut [u32; 3]) {
        #[cfg(feature = "mods")]
        if self.mods.mods.wants_client_view() {
            let item = stack.map_or("", |s| &s.item);
            *colors = self.mods.mods.tooltip_colors(item, *colors);
        }
        let _ = (stack, colors);
    }
}
