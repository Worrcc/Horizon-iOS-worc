//! API 94: optional capability `client-render-pipeline` callbacks. Only commit
//! a decision after `Mods::call` succeeds: a trap discards that call's outputs
//! and stops the mod, leaving the previous viewport or geometry budget intact.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "render-pipeline-host",
});

// Read arguments anew for each guest so a modifier sees the last accepted value.
macro_rules! dispatch {
    ($mods:ident, $method:ident($($arg:expr),*) => $result:pat => $body:block) => {
        for i in 0..$mods.entries.len() {
            if !$mods.entries[i]
                .run
                .as_ref()
                .is_some_and(|r| r.render_pipeline.is_some())
            {
                continue;
            }
            if let Some($result) = $mods.call(i, FUEL_FRAME, |run| {
                run.render_pipeline
                    .as_ref()
                    .unwrap()
                    .horizon_mods_client_render_pipeline()
                    .$method(&mut run.store, $($arg),*)
            }) $body
        }
    };
}

/// A finite viewport value within the host's accepted range.
fn viewport_value(v: f32, min: f32, max: f32) -> bool {
    v.is_finite() && (min..=max).contains(&v)
}

impl Mods {
    /// Resolve the main draw before acquiring a surface. A veto skips the
    /// remaining callbacks for this frame and returns `None`, which vetoes only
    /// the world pass: the HUD and menus still draw.
    pub fn pipeline_frame(&mut self, width: u32, height: u32) -> Option<[f32; 4]> {
        if !self.wants_render_pipeline() {
            return Some([0., 0., width as f32, height as f32]);
        }
        if self.pipeline_frame_graph_setup(width, height)
            || self.pipeline_main_render_target("main", width, height)
        {
            return None;
        }
        Some(
            self.pipeline_viewport(0., 0., width as f32, height as f32)
                .into(),
        )
    }

    /// True when at least one running mod exported `client-render-pipeline`
    /// with the capability declared.
    pub fn wants_render_pipeline(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.render_pipeline.is_some()))
    }

    /// Frame graph setup for a frame of `width` by `height` pixels. Returns
    /// true when a mod vetoed the default frame graph pass. Mods run in load
    /// order; the first veto ends dispatch.
    pub fn pipeline_frame_graph_setup(&mut self, width: u32, height: u32) -> bool {
        dispatch!(self, call_frame_graph_setup(width, height) => true => { return true; });
        false
    }

    /// Viewport modifier in frame pixels. Invalid replacements are ignored;
    /// each accepted replacement feeds the next mod in load order.
    pub fn pipeline_viewport(&mut self, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
        let mut viewport = (x, y, w, h);
        dispatch!(self, call_viewport(viewport.0, viewport.1, viewport.2, viewport.3) => next => {
            if viewport_value(next.0, -1_000_000.0, 1_000_000.0)
                && viewport_value(next.1, -1_000_000.0, 1_000_000.0)
                && viewport_value(next.2, 1.0, 1_000_000.0)
                && viewport_value(next.3, 1.0, 1_000_000.0)
            {
                viewport = next;
            }
        });
        viewport
    }

    /// True when a mod hides the named debug renderer for this frame.
    pub fn pipeline_debug_renderer(&mut self, name: &str) -> bool {
        dispatch!(self, call_debug_renderer(name) => true => { return true; });
        false
    }

    /// True when a mod hides a picture-in-picture preview of `kind` drawn at
    /// `width` by `height` GUI pixels.
    pub fn pipeline_picture_in_picture(&mut self, kind: &str, width: f32, height: f32) -> bool {
        dispatch!(self, call_picture_in_picture(kind, width, height) => true => { return true; });
        false
    }

    /// Custom geometry submit for `stage`: returns the number of vertices a
    /// mod keeps. A lower count wins; 0 cancels and ends dispatch. Counts
    /// above the input clamp to the input.
    pub fn pipeline_custom_geometry_submit(&mut self, stage: &str, vertices: u32) -> u32 {
        let mut allowed = vertices;
        dispatch!(self, call_custom_geometry_submit(stage, allowed) => next => {
            allowed = allowed.min(next);
            if allowed == 0 {
                break;
            }
        });
        allowed
    }

    /// True when a mod cancels drawing the named main render target at
    /// `width` by `height` pixels.
    pub fn pipeline_main_render_target(&mut self, target: &str, width: u32, height: u32) -> bool {
        dispatch!(self, call_main_render_target(target, width, height) => true => { return true; });
        false
    }

    /// Section geometry submit for the chunk section at `x`, `y`, `z`:
    /// returns the number of vertices a mod keeps. A lower count wins; 0
    /// culls the section and ends dispatch. Counts above the input clamp.
    pub fn pipeline_section_geometry(&mut self, x: i32, y: i32, z: i32, vertices: u32) -> u32 {
        let mut allowed = vertices;
        dispatch!(self, call_section_geometry(x, y, z, allowed) => next => {
            allowed = allowed.min(next);
            if allowed == 0 {
                break;
            }
        });
        allowed
    }

    /// Observe a completed client resource reload: version and resource kind.
    pub fn pipeline_client_reload_listener(&mut self, version: u64, kind: &str) {
        dispatch!(self, call_client_reload_listener(version, kind) => () => {});
    }

    /// True when a mod cancels a client command `name` with `args`.
    pub fn pipeline_client_command(&mut self, name: &str, args: &str) -> bool {
        dispatch!(self, call_client_command(name, args) => true => { return true; });
        false
    }

    /// True when a mod hides a first-person hand, arm or held item draw.
    pub fn pipeline_hand_render(&mut self, offhand: bool, item: &str, arm: bool) -> bool {
        dispatch!(self, call_hand_render(offhand, item, arm) => true => { return true; });
        false
    }
}
