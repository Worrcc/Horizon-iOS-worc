//! Capability `client-fx` (API level 66): a client mod's own particle kinds
//! and mixer sounds, named by the sprite sets and `sounds.json` events its
//! pack already loads. The host checks names and budgets and queues
//! [`Output::ClientFxParticles`], [`Output::ClientFxSound`] and
//! [`Output::ClientFxAmbient`]; the game draws and mixes with its own code
//! (`ParticleOptions::named`, `Audio::play`, `Audio::play_ambient_layer`).
use super::player_world::{self, PARTICLES};
use super::{Mods, Output, State, Status};
use crate::atmosphere_fx::sprite_namespace;
use wasmtime::component::{HasSelf, Linker};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "client-fx-host",
    });
}
use bindings::horizon::mods::client_fx;

/// Particle kinds and sounds one mod may register.
pub const KINDS_PER_MOD: usize = 16;
/// Spawn, play and ambient calls, and registrations, per mod per tick.
pub const CALLS_PER_TICK: usize = 64;
/// Particles in one burst.
pub const BURST_MAX: u32 = 256;
/// How far from the origin a particle or sound position may be.
pub const POSITION_MAX: f64 = 30_000_000.0;

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    client_fx::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

/// One registered particle kind: the sprite set it draws.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kind {
    name: String,
    sprite_set: String,
}

/// One registered sound: its `sounds.json` event, volume and pitch.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sound {
    name: String,
    event: String,
    volume: f32,
    pitch: f32,
}

/// A mod's registrations and its per-tick call budget.
#[derive(Default)]
pub(super) struct ClientFxState {
    /// The mod's owned namespaces (its id and the manifest's `namespaces`).
    namespaces: Vec<String>,
    kinds: Vec<Kind>,
    sounds: Vec<Sound>,
    /// First tick of the current budget window and the calls in it.
    calls: (Option<u64>, usize),
    /// A caught API budget error still stops the mod after its hook returns.
    pub(super) overrun: bool,
}

impl ClientFxState {
    pub(super) fn new(namespaces: Vec<String>) -> Self {
        Self {
            namespaces,
            ..Self::default()
        }
    }

    /// Whether a registered name exists in either table.
    fn has(&self, name: &str) -> bool {
        self.kinds.iter().any(|k| k.name == name) || self.sounds.iter().any(|s| s.name == name)
    }

    /// The registered kind, for the game and the tests.
    pub fn kind(&self, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.name == name)
    }

    /// The sprite set a mod's kind draws (`<namespace>:<path>`).
    pub fn sprite_set(&self, name: &str) -> Option<&str> {
        self.kind(name).map(|k| k.sprite_set.as_str())
    }
}

/// A mod-local name: `[a-z0-9_.-]{1,32}`.
fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

fn position_ok(p: (f64, f64, f64)) -> bool {
    [p.0, p.1, p.2]
        .iter()
        .all(|c| c.is_finite() && c.abs() <= POSITION_MAX)
}

impl State {
    /// Spend one of the mod's per-tick calls, `false` when they are gone.
    fn spend_fx_call(&mut self) -> bool {
        let allowed = player_world::spend(
            &mut self.client_fx.calls,
            self.snapshot.tick,
            1,
            CALLS_PER_TICK,
        );
        self.client_fx.overrun |= !allowed;
        allowed
    }

    /// A sprite set or event from an owned namespace, loaded in this tick's
    /// snapshot.
    fn owns_fx_resource(
        &self,
        resource: &str,
        loaded: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let ns = sprite_namespace(resource)
            .ok_or_else(|| format!("{resource} is not namespace:path"))?;
        if ns != self.id && !self.client_fx.namespaces.iter().any(|n| n == ns) {
            return Err(format!(
                "{resource}: namespace {ns} is not this mod's (use its own pack assets)"
            ));
        }
        if !loaded(resource) {
            return Err(format!(
                "{resource} is not loaded (the mod's own assets/<ns>/particles/<path>.json or its sounds.json)"
            ));
        }
        Ok(())
    }
}

impl client_fx::Host for State {
    fn register_particle(
        &mut self,
        name: String,
        kind: client_fx::ParticleKind,
    ) -> Result<u32, String> {
        if self.server {
            return Err("client-fx is client only".into());
        }
        if !name_ok(&name) {
            return Err("particle name must be [a-z0-9_.-]{1,32}".into());
        }
        if self.client_fx.has(&name) {
            return Err(format!("{name} is already registered"));
        }
        if self.client_fx.kinds.len() >= KINDS_PER_MOD {
            return Err(format!("at most {KINDS_PER_MOD} particle kinds per mod"));
        }
        let sets = self.snapshot.particle_sets.clone();
        self.owns_fx_resource(&kind.sprite_set, &|r| sets.contains(r))?;
        if !self.spend_fx_call() {
            return Err(format!(
                "at most {CALLS_PER_TICK} client-fx calls per mod per tick"
            ));
        }
        self.client_fx.kinds.push(Kind {
            name,
            sprite_set: kind.sprite_set,
        });
        Ok(self.client_fx.kinds.len() as u32)
    }

    fn spawn_particle(
        &mut self,
        name: String,
        burst: client_fx::ParticleBurst,
    ) -> Result<(), String> {
        if self.server {
            return Err("client-fx is client only".into());
        }
        let sprite_set = self
            .client_fx
            .sprite_set(&name)
            .ok_or_else(|| format!("no particle kind {name}"))?
            .to_owned();
        if self.snapshot.atmosphere.is_none() {
            return Err("no world loaded".into());
        }
        if !position_ok(burst.at) || !position_ok(burst.delta) {
            return Err("particle position and spread must be finite and within 30,000,000".into());
        }
        if [burst.delta.0, burst.delta.1, burst.delta.2]
            .iter()
            .any(|d| !(0.0..=64.0).contains(d))
        {
            return Err("particle spread must be within 64 blocks".into());
        }
        if !(burst.speed.is_finite() && (0.0..=16.0).contains(&burst.speed)) {
            return Err("particle speed must be 0..16".into());
        }
        if burst.count > BURST_MAX {
            return Err(format!("at most {BURST_MAX} particles per burst"));
        }
        if !self.spend_fx_call() {
            return Err(format!(
                "at most {CALLS_PER_TICK} client-fx calls per mod per tick"
            ));
        }
        if !player_world::spend(
            &mut self.player_world.particles,
            self.snapshot.tick,
            (burst.count as usize).max(1),
            PARTICLES,
        ) {
            self.client_fx.overrun = true;
            return Err(format!("at most {PARTICLES} particles per mod per tick"));
        }
        self.out.push(Output::ClientFxParticles {
            mod_id: self.id.clone(),
            sprite_set,
            at: burst.at,
            delta: burst.delta,
            count: burst.count,
            speed: burst.speed,
        });
        Ok(())
    }

    fn register_sound(&mut self, name: String, sound: client_fx::Sound) -> Result<u32, String> {
        if self.server {
            return Err("client-fx is client only".into());
        }
        if !name_ok(&name) {
            return Err("sound name must be [a-z0-9_.-]{1,32}".into());
        }
        if self.client_fx.has(&name) {
            return Err(format!("{name} is already registered"));
        }
        if self.client_fx.sounds.len() >= KINDS_PER_MOD {
            return Err(format!("at most {KINDS_PER_MOD} sounds per mod"));
        }
        let events = self.snapshot.sound_events.clone();
        self.owns_fx_resource(&sound.event, &|r| events.contains(r))?;
        if !(sound.volume.is_finite() && (0.0..=1.0).contains(&sound.volume)) {
            return Err("sound volume must be 0..1".into());
        }
        if !(sound.pitch.is_finite() && (0.5..=2.0).contains(&sound.pitch)) {
            return Err("sound pitch must be 0.5..2".into());
        }
        if !self.spend_fx_call() {
            return Err(format!(
                "at most {CALLS_PER_TICK} client-fx calls per mod per tick"
            ));
        }
        self.client_fx.sounds.push(Sound {
            name,
            event: sound.event,
            volume: sound.volume,
            pitch: sound.pitch,
        });
        Ok(self.client_fx.sounds.len() as u32)
    }

    fn play_sound(&mut self, name: String, at: Option<(f64, f64, f64)>) -> Result<(), String> {
        if self.server {
            return Err("client-fx is client only".into());
        }
        let sound = self
            .client_fx
            .sounds
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| format!("no sound {name}"))?
            .clone();
        if let Some(at) = at {
            if self.snapshot.atmosphere.is_none() {
                return Err("no world loaded".into());
            }
            if !position_ok(at) {
                return Err("sound position must be finite and within 30,000,000".into());
            }
        }
        if !self.spend_fx_call() {
            return Err(format!(
                "at most {CALLS_PER_TICK} client-fx calls per mod per tick"
            ));
        }
        self.out.push(Output::ClientFxSound {
            mod_id: self.id.clone(),
            event: sound.event,
            at,
            volume: sound.volume,
            pitch: sound.pitch,
        });
        Ok(())
    }

    fn set_ambient(&mut self, name: Option<String>, volume: f32) -> Result<(), String> {
        if self.server {
            return Err("client-fx is client only".into());
        }
        if !(volume.is_finite() && (0.0..=1.0).contains(&volume)) {
            return Err("ambient volume must be 0..1".into());
        }
        let event = match name.as_deref().filter(|n| !n.is_empty()) {
            Some(name) => {
                let sound = &self
                    .client_fx
                    .sounds
                    .iter()
                    .find(|s| s.name == name)
                    .ok_or_else(|| format!("no sound {name}"))?;
                Some(sound.event.clone())
            }
            None => None,
        };
        if !self.spend_fx_call() {
            return Err(format!(
                "at most {CALLS_PER_TICK} client-fx calls per mod per tick"
            ));
        }
        self.out.push(Output::ClientFxAmbient {
            mod_id: self.id.clone(),
            event,
            volume,
        });
        Ok(())
    }
}

impl Mods {
    /// A running mod has capability `client-fx`: the game fills
    /// [`crate::Snapshot::particle_sets`] and `sound_events` for it.
    pub fn wants_client_fx(&self) -> bool {
        self.entries.iter().any(|e| {
            e.status == Status::Running
                && e.manifest
                    .as_ref()
                    .is_some_and(|m| m.capabilities.contains(&crate::Capability::ClientFx))
        })
    }

    /// The sprite set a running mod's registered particle kind draws.
    pub fn client_fx_kind(&self, mod_id: &str, name: &str) -> Option<String> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.manifest.as_ref().is_some_and(|m| m.id == mod_id))?;
        entry
            .run
            .as_ref()?
            .store
            .data()
            .client_fx
            .sprite_set(name)
            .map(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bindings::horizon::mods::client_fx::Host as _;
    use std::collections::HashSet;
    use std::sync::Arc;

    fn state() -> State {
        let mut s = super::super::entity_tests::state();
        s.id = "mymod".into();
        s.server = false;
        s.snapshot = Arc::new(crate::Snapshot {
            particle_sets: Arc::new(HashSet::from(["mymod:spark".to_owned()])),
            ..crate::Snapshot::default()
        });
        let snapshot = Arc::get_mut(&mut s.snapshot).unwrap();
        snapshot.sound_events = Arc::new(HashSet::from([
            "mymod:ping".to_owned(),
            "minecraft:block.note_block.pling".to_owned(),
        ]));
        snapshot.tick = 7;
        snapshot.atmosphere = Some(crate::AtmosphereScene {
            rain: 0.0,
            thunder: 0.0,
            day_time: 1000,
            moon_phase: 0,
            camera_x: 0.0,
            camera_y: 64.0,
            camera_z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            eye: crate::EyeMedium::Air,
            sky_light: 15,
            block_light: 0,
            sky_visible: true,
        });
        s
    }

    fn kind(set: &str) -> client_fx::ParticleKind {
        client_fx::ParticleKind {
            sprite_set: set.into(),
        }
    }

    fn sound(event: &str) -> client_fx::Sound {
        client_fx::Sound {
            event: event.into(),
            volume: 0.8,
            pitch: 1.2,
        }
    }

    fn burst() -> client_fx::ParticleBurst {
        client_fx::ParticleBurst {
            at: (1.0, 64.0, -3.0),
            delta: (0.25, 0.5, 0.25),
            count: 12,
            speed: 0.1,
        }
    }

    #[test]
    fn a_registered_kind_spawns_the_mods_own_sprite_set() {
        let mut s = state();
        assert_eq!(
            s.register_particle("sparkle".into(), kind("mymod:spark")),
            Ok(1)
        );
        // Another mod's or vanilla's sprite set is refused, and so is one that
        // is not loaded, an unowned name, a duplicate and a malformed name.
        for (name, set) in [
            ("x", "other:spark"),
            ("y", "mymod:missing"),
            ("z", "minecraft:flame"),
            ("Bad Name", "mymod:spark"),
        ] {
            assert!(
                s.register_particle(name.into(), kind(set)).is_err(),
                "{name} {set}"
            );
        }
        assert!(
            s.register_particle("sparkle".into(), kind("mymod:spark"))
                .is_err()
        );
        assert_eq!(s.client_fx.kinds.len(), 1);
        assert_eq!(s.spawn_particle("sparkle".into(), burst()), Ok(()));
        assert_eq!(
            s.out,
            [Output::ClientFxParticles {
                mod_id: "mymod".into(),
                sprite_set: "mymod:spark".into(),
                at: (1.0, 64.0, -3.0),
                delta: (0.25, 0.5, 0.25),
                count: 12,
                speed: 0.1,
            }]
        );
    }

    #[test]
    fn spawn_checks_the_name_ranges_and_budget_without_queuing() {
        let mut s = state();
        s.register_particle("sparkle".into(), kind("mymod:spark"))
            .unwrap();
        let mut bad = burst();
        bad.delta = (0.0, 65.0, 0.0);
        assert!(s.spawn_particle("sparkle".into(), bad).is_err());
        let mut bad = burst();
        bad.delta = (-0.1, 0.0, 0.0);
        assert!(s.spawn_particle("sparkle".into(), bad).is_err());
        let mut bad = burst();
        bad.count = BURST_MAX + 1;
        assert!(s.spawn_particle("sparkle".into(), bad).is_err());
        let mut bad = burst();
        bad.at = (f64::INFINITY, 0.0, 0.0);
        assert!(s.spawn_particle("sparkle".into(), bad).is_err());
        assert!(s.spawn_particle("unknown".into(), burst()).is_err());
        assert!(s.out.is_empty());
        // The tick's particle budget is shared with the older particle action.
        assert!(player_world::spend(
            &mut s.player_world.particles,
            7,
            0,
            PARTICLES
        ));
        s.player_world.particles = (Some(7), PARTICLES - 4);
        assert!(s.spawn_particle("sparkle".into(), burst()).is_err());
        assert!(s.out.is_empty());
        // And the calls: registrations count.
        s.player_world.particles = (None, 0);
        // Registration and a failed earlier call already spent this tick's window.
        let spent = s.client_fx.calls.1;
        for i in spent..CALLS_PER_TICK {
            assert!(s.spawn_particle("sparkle".into(), burst()).is_ok(), "{i}");
        }
        let before = s.out.len();
        assert!(s.spawn_particle("sparkle".into(), burst()).is_err());
        assert!(s.client_fx.overrun);
        assert!(
            s.register_sound("ping".into(), sound("mymod:ping"))
                .is_err()
        );
        assert_eq!(s.out.len(), before);
        // A new tick starts a new window.
        let snapshot = Arc::get_mut(&mut s.snapshot).unwrap();
        snapshot.tick = 8;
        assert!(s.spawn_particle("sparkle".into(), burst()).is_ok());
    }

    #[test]
    fn sounds_play_where_asked_and_among_the_loaded_events() {
        let mut s = state();
        assert_eq!(s.register_sound("ping".into(), sound("mymod:ping")), Ok(1));
        assert!(
            s.register_sound("note".into(), sound("minecraft:block.note_block.pling"))
                .is_err()
        );
        assert!(s.register_sound("no".into(), sound("mymod:none")).is_err());
        let loud = client_fx::Sound {
            volume: 1.5,
            ..sound("mymod:ping")
        };
        assert!(s.register_sound("loud".into(), loud).is_err());
        let fast = client_fx::Sound {
            pitch: 4.0,
            ..sound("mymod:ping")
        };
        assert!(s.register_sound("fast".into(), fast).is_err());
        assert!(s.out.is_empty(), "two registrations queue nothing");
        assert_eq!(s.play_sound("ping".into(), Some((0.0, 70.0, 0.0))), Ok(()));
        assert!(s.play_sound("note".into(), None).is_err());
        assert!(s.play_sound("nope".into(), None).is_err());
        assert!(
            s.play_sound("ping".into(), Some((f64::NAN, 0.0, 0.0)))
                .is_err()
        );
        assert_eq!(
            s.out,
            [Output::ClientFxSound {
                mod_id: "mymod".into(),
                event: "mymod:ping".into(),
                at: Some((0.0, 70.0, 0.0)),
                volume: 0.8,
                pitch: 1.2,
            },]
        );
    }

    #[test]
    fn ambient_loops_a_registered_sound_and_none_stops_it() {
        let mut s = state();
        s.register_sound("ping".into(), sound("mymod:ping"))
            .unwrap();
        assert_eq!(s.set_ambient(Some("ping".into()), 0.4), Ok(()));
        assert!(s.set_ambient(Some("ping".into()), 2.0).is_err());
        assert!(s.set_ambient(Some("nope".into()), 0.4).is_err());
        assert_eq!(s.set_ambient(None, 0.0), Ok(()));
        assert_eq!(s.set_ambient(Some(String::new()), 0.0), Ok(()));
        let queued = s.out.len();
        assert!(s.set_ambient(None, f32::NAN).is_err());
        assert!(s.set_ambient(Some(String::new()), 1.1).is_err());
        assert_eq!(s.out.len(), queued);
        assert_eq!(
            s.out,
            [
                Output::ClientFxAmbient {
                    mod_id: "mymod".into(),
                    event: Some("mymod:ping".into()),
                    volume: 0.4,
                },
                Output::ClientFxAmbient {
                    mod_id: "mymod".into(),
                    event: None,
                    volume: 0.0,
                },
                Output::ClientFxAmbient {
                    mod_id: "mymod".into(),
                    event: None,
                    volume: 0.0,
                },
            ]
        );
    }

    #[test]
    fn a_title_screen_or_a_server_has_nothing_to_draw_or_mix() {
        let mut s = state();
        Arc::get_mut(&mut s.snapshot).unwrap().atmosphere = None;
        s.register_particle("sparkle".into(), kind("mymod:spark"))
            .unwrap();
        // Registration needs no world: the packs are loaded on the title screen.
        s.register_sound("ping".into(), sound("mymod:ping"))
            .unwrap();
        assert!(s.spawn_particle("sparkle".into(), burst()).is_err());
        assert!(s.play_sound("ping".into(), Some((0.0, 64.0, 0.0))).is_err());
        // A menu sound has no position and plays anywhere.
        assert_eq!(s.play_sound("ping".into(), None), Ok(()));
        assert_eq!(s.set_ambient(Some("ping".into()), 0.2), Ok(()));
        let mut server = state();
        server.server = true;
        assert!(
            server
                .register_particle("s".into(), kind("mymod:spark"))
                .is_err()
        );
        assert!(
            server
                .register_sound("p".into(), sound("mymod:ping"))
                .is_err()
        );
        assert!(server.set_ambient(None, 0.0).is_err());
    }
}
