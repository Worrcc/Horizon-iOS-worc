//! Capability `client-fx` (API level 66) in the game: a client mod's own
//! particle kinds and mixer sounds, spawned and played with the game's own
//! engine code. Particles are the particles' sprite-set path
//! (`ParticleOptions::named`, as native mods use), sounds go through
//! [`horizon_client::audio::Audio::play`] and an ambient layer through
//! [`horizon_client::audio::Audio::play_ambient_layer`], kept by its
//! instance id and stopped when the mod clears or stops it.
#![cfg(feature = "mods")]
use super::Game;
use horizon_client::particles::ParticleOptions;
use horizon_client::sound_engine::InstanceId;
use horizon_core::random::RandomSource;
use std::collections::HashMap;

/// One running mod's looping ambient layer.
#[derive(Default)]
pub(super) struct ModAmbient {
    layers: HashMap<String, ModAmbientLayer>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ModAmbientLayer {
    id: InstanceId,
}

impl Game<'_> {
    /// Whether this mod has a layer (a stopping mod's is stopped by id).
    pub(super) fn mod_ambient_has(&self, mod_id: &str) -> bool {
        self.mods.ambient.layers.contains_key(mod_id)
    }
}

impl ModAmbient {
    /// The ids the layers hold, for whoever must not reuse them.
    pub(super) fn ids(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.layers.values().map(|l| l.id)
    }
}

impl Game<'_> {
    /// `client-fx.spawn-particle`: a burst of the mod's own sprite-set
    /// particles, spread by vanilla's Gaussian delta. Nothing spawns on the
    /// title screen (the game can only act in a world), beyond 64 blocks of
    /// the camera or with Particles: Minimal, as `ParticleEngine::add` decides.
    pub(super) fn mod_particle_burst(
        &mut self,
        sprite_set: &str,
        at: (f64, f64, f64),
        delta: (f64, f64, f64),
        count: u32,
        speed: f32,
    ) {
        if self.player.is_none() || self.title.is_some() {
            return;
        }
        let options = ParticleOptions::named(sprite_set);
        let delta = [delta.0, delta.1, delta.2];
        let n = count.max(1);
        for _ in 0..n {
            let random = &mut self.world.random;
            let offset: [f64; 3] = [0, 1, 2].map(|i| delta[i] * random.next_gaussian());
            let v: [f64; 3] =
                [0, 1, 2].map(|i| delta[i] * random.next_gaussian() * f64::from(speed));
            let p = [at.0 + offset[0], at.1 + offset[1], at.2 + offset[2]];
            self.particles.add(&options, p, v);
        }
    }

    /// `client-fx.play-sound`: the mod's own event, at a world position
    /// (heard with distance) or to this player only (`None`).
    pub(super) fn mod_player_sound(
        &mut self,
        event: &str,
        at: Option<(f64, f64, f64)>,
        volume: f32,
        pitch: f32,
    ) {
        self.audio
            .play(event, at.map(|a| [a.0, a.1, a.2]), volume, pitch);
    }

    /// `client-fx.set-ambient`: the mod's looping layer at `volume`, or none
    /// to stop it. Restarting the same event keeps its instance and only
    /// changes its gain, so a per-tick call does not stutter.
    pub(super) fn mod_set_ambient(&mut self, mod_id: &str, event: Option<&str>, volume: f32) {
        let current = self
            .mods
            .ambient
            .layers
            .get(mod_id)
            .map(|l| l.id)
            .filter(|id| self.audio.engine.instance(*id).is_some());
        let Some(event) = event.filter(|e| !e.is_empty()) else {
            if let Some(id) = current {
                self.audio.stop_held(id);
            }
            self.mods.ambient.layers.remove(mod_id);
            return;
        };
        if let Some(id) = current {
            if self
                .audio
                .engine
                .instance(id)
                .is_some_and(|i| i.identifier == event)
            {
                self.audio.set_ambient_volume(id, volume);
                return;
            }
            self.audio.stop_held(id);
        }
        self.mods.ambient.layers.remove(mod_id);
        if let Some(id) = self.audio.play_ambient_layer(event, volume, 1.0) {
            self.mods
                .ambient
                .layers
                .insert(mod_id.to_owned(), ModAmbientLayer { id });
        }
    }

    /// A stopped or reloaded mod's ambient layer goes with it; `None` stops
    /// every layer (the mods are restarting).
    pub(super) fn clear_mod_ambient(&mut self, mod_id: Option<&str>) {
        let ids: Vec<InstanceId> = match mod_id {
            Some(id) => {
                let layer = self.mods.ambient.layers.remove(id);
                layer.map(|l| l.id).into_iter().collect()
            }
            None => {
                let ids = self.mods.ambient.ids().collect();
                self.mods.ambient.layers.clear();
                ids
            }
        };
        for id in ids {
            self.audio.stop_held(id);
        }
    }
}
