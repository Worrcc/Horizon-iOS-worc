//! Optional API 91 exports. Only commit a decision after Mods::call succeeds.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "render-events-host",
});

// Read arguments anew for each guest so a modifier sees the last accepted value.
macro_rules! dispatch {
    ($mods:ident, $method:ident($($arg:expr),*) => $result:pat => $body:block) => {
        for i in 0..$mods.entries.len() {
            if !$mods.entries[i].run.as_ref().is_some_and(|r| r.render_events.is_some()) {
                continue;
            }
            if let Some($result) = $mods.call(i, FUEL_FRAME, |run| {
                run.render_events.as_ref().unwrap().horizon_mods_client_render_events()
                    .$method(&mut run.store, $($arg),*)
            }) $body
        }
    };
}

macro_rules! veto {
    ($name:ident, $call:ident $(, $arg:ident: $ty:ty)*) => {
        pub fn $name(&mut self, $($arg: $ty),*) -> bool {
            dispatch!(self, $call($($arg),*) => true => { return true; });
            false
        }
    };
}

impl Mods {
    pub fn wants_render_events(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.render_events.is_some()))
    }

    veto!(living_pre, call_living_pre, id: u32, kind: &str);
    veto!(player_pre, call_player_pre, id: u32, local: bool);
    veto!(hand_pre, call_hand_pre, offhand: bool, item: &str);
    veto!(name_tag_pre, call_name_tag_pre, id: u32);
    veto!(screenshot, call_screenshot);
    veto!(toast, call_toast, kind: &str, id: &str);
    veto!(sound_play, call_sound_play, event: &str, volume: f32, pitch: f32);

    pub fn living_post(&mut self, id: u32, kind: &str) {
        dispatch!(self, call_living_post(id, kind) => () => {});
    }
    pub fn player_post(&mut self, id: u32, local: bool) {
        dispatch!(self, call_player_post(id, local) => () => {});
    }
    pub fn hand_post(&mut self, offhand: bool, item: &str) {
        dispatch!(self, call_hand_post(offhand, item) => () => {});
    }
    pub fn name_tag_post(&mut self, id: u32) {
        dispatch!(self, call_name_tag_post(id) => () => {});
    }
    pub fn fov_modifier(&mut self, mut factor: f32) -> f32 {
        dispatch!(self, call_fov_modifier(factor) => next => {
            if (0.01..=10.0).contains(&next) {
                factor = next;
            }
        });
        factor
    }
    pub fn camera_turn(&mut self, mut x: f64, mut y: f64) -> (f64, f64) {
        dispatch!(self, call_camera_turn(x, y) => (dx, dy) => {
            if dx.abs() <= 2400.0 && dy.abs() <= 2400.0 {
                (x, y) = (dx, dy);
            }
        });
        (x, y)
    }
    pub fn movement_input(
        &mut self,
        forward: f32,
        strafe: f32,
        jump: bool,
        sneak: bool,
    ) -> (f32, f32, bool, bool) {
        let mut keys = (forward, strafe, jump, sneak);
        dispatch!(self, call_movement_input(keys.0, keys.1, keys.2, keys.3) => next => {
            if next.0.abs() <= 1.0 && next.1.abs() <= 1.0 {
                keys = next;
            }
        });
        keys
    }
    pub fn music_select(&mut self, event: &str) -> Option<String> {
        let mut choice = None;
        dispatch!(self, call_music_select(choice.as_deref().unwrap_or(event)) => Some(next) => {
            if next.is_empty() || resource_id(&next) {
                choice = Some(next);
            }
        });
        choice
    }
}
