//! Optional API 98 exports. Only commit a decision after Mods::call succeeds.
use super::*;

wasmtime::component::bindgen!({
    path: "../horizon-mod-sdk/wit",
    world: "player-state-host",
});

macro_rules! dispatch {
    ($mods:ident, $method:ident($($arg:expr),*) => $result:pat => $body:block) => {
        for i in 0..$mods.entries.len() {
            if !$mods.entries[i].run.as_ref().is_some_and(|r| r.player_state.is_some()) {
                continue;
            }
            if let Some($result) = $mods.call(i, FUEL_FRAME, |run| {
                run.player_state.as_ref().unwrap().horizon_mods_client_player_state()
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

fn valid_flag(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn valid_line(s: &str) -> bool {
    s.chars().count() <= 256 && !s.chars().any(char::is_control)
}

impl Mods {
    pub fn wants_player_state(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.run.as_ref().is_some_and(|r| r.player_state.is_some()))
    }

    /// Replace the local player's heart type; unknown values keep the current one.
    pub fn heart_type(&mut self, kind: &str, hardcore: bool) -> String {
        let mut current = kind.to_owned();
        dispatch!(self, call_heart_type(&current, hardcore) => next => {
            if matches!(next.as_str(), "normal" | "poisoned" | "withered" | "frozen") {
                current = next;
            }
        });
        current
    }

    veto!(game_type_change, call_game_type_change, previous: &str, current: &str);
    pub fn pause_change(&mut self, paused: bool) -> bool {
        if self.pause_veto_cache == Some(paused) {
            return true;
        }
        let vetoed = {
            let mut vetoed = false;
            dispatch!(self, call_pause_change(paused) => true => { vetoed = true; break; });
            vetoed
        };
        self.pause_veto_cache = vetoed.then_some(paused);
        vetoed
    }

    /// The game no longer asks to change pause state, so ask mods again next time.
    pub fn pause_settled(&mut self) {
        self.pause_veto_cache = None;
    }

    pub fn resource_load_finished(&mut self) {
        dispatch!(self, call_resource_load_finished() => () => {});
    }

    pub fn recipes_received(&mut self, recipe_types: &[String]) {
        dispatch!(self, call_recipes_received(recipe_types) => () => {});
    }

    /// Replace the active debug overlay entry names.
    pub fn debug_subscription_flags(&mut self, flags: &[String]) -> Vec<String> {
        let mut current = flags.to_vec();
        dispatch!(self, call_debug_subscription_flags(&current) => next => {
            if next.len() <= 64 && next.iter().all(|f| valid_flag(f)) {
                let mut seen = std::collections::HashSet::new();
                current = next.into_iter().filter(|f| seen.insert(f.clone())).collect();
            }
        });
        current
    }

    /// Replace the detached camera distance; finite values in 0..=1024 are accepted.
    pub fn detached_camera_distance(
        &mut self,
        partial: f32,
        mirrored: bool,
        mut distance: f64,
    ) -> f64 {
        dispatch!(self, call_detached_camera_distance(partial, mirrored, distance) => next => {
            if next.is_finite() && (0.0..=1024.0).contains(&next) {
                distance = next;
            }
        });
        distance
    }

    /// Extra tooltip lines for a status effect; bounded to 16 lines of 256 chars.
    pub fn effect_tooltips(
        &mut self,
        effect: &str,
        amplifier: u32,
        lines: &[String],
    ) -> Vec<String> {
        let mut current = lines.to_vec();
        dispatch!(self, call_effect_tooltips(effect, amplifier, &current) => next => {
            if next.len() <= 16 && next.iter().all(|l| valid_line(l)) {
                current = next;
            }
        });
        current
    }

    /// Select the spectator screen shader; None keeps current, "" clears it.
    pub fn spectator_shaders(&mut self, kind: &str) -> Option<String> {
        let mut choice = None;
        dispatch!(self, call_spectator_shaders(kind) => Some(next) => {
            if next.is_empty() || resource_id(&next) {
                choice = Some(next);
            }
        });
        choice
    }

    veto!(player_state_toast, call_toast, kind: &str, id: &str);

    pub fn player_state_music_select(&mut self, event: &str) -> Option<String> {
        let mut choice = None;
        dispatch!(self, call_music_select(choice.as_deref().unwrap_or(event)) => Some(next) => {
            if next.is_empty() || resource_id(&next) {
                choice = Some(next);
            }
        });
        choice
    }
}
