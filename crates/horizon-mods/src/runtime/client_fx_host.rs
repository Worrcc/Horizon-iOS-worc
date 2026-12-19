//! Capability `client-fx` (API level 76, API 84 renderer and mixer): a client
//! mod's own particle kinds and mixer sounds, named by the sprite sets and
//! `sounds.json` events its pack already loads. The host checks names and
//! budgets and queues [`Output::ClientFxParticles`], [`Output::ClientFxSound`],
//! [`Output::ClientFxAmbient`] and [`Output::ClientFxMixer`]; the game draws
//! and mixes with its own code (`ParticleOptions`, `Audio::play`,
//! `Audio::play_ambient_layer`, `Audio::set_mod_mixer`).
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

/// Particle kinds (including renderers) and sounds one mod may register.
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

/// How a [`ClientFxParticleStyle`] walks its sprite set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientFxParticleAnimation {
    /// Ages from the first sprite to the last over the lifetime.
    Age,
    /// Cycles the set every `frame_ticks` ticks.
    Loop,
    /// Keeps one sprite picked at spawn.
    Random,
    /// Draws the first sprite.
    First,
}

/// API 84: the host-owned renderer style the game's particle engine applies
/// to a mod kind. Every field is bounds-checked on registration.
#[derive(Clone, Debug, PartialEq)]
pub struct ClientFxParticleStyle {
    pub animation: ClientFxParticleAnimation,
    pub frame_ticks: Option<u16>,
    pub lifetime: Option<u32>,
    pub gravity: Option<f32>,
    pub friction: Option<f32>,
    pub velocity: Option<[f32; 3]>,
    pub velocity_jitter: Option<[f32; 3]>,
    pub size: Option<[f32; 2]>,
    pub alpha: Option<[f32; 2]>,
    pub full_bright: bool,
}

/// One registered particle kind: the sprite set it draws and an optional
/// host-owned renderer style.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kind {
    name: String,
    sprite_set: String,
    style: Option<ClientFxParticleStyle>,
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
    /// API 84: the mod's last accepted mixer gains, if any.
    mixer: Option<[f32; 11]>,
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

    /// API 84: the host-owned renderer style of a mod's kind, when registered
    /// through `register-particle-renderer`.
    #[cfg(test)]
    pub fn style(&self, name: &str) -> Option<&ClientFxParticleStyle> {
        self.kind(name).and_then(|k| k.style.as_ref())
    }

    /// API 84: the mod's accepted mixer gains, if it set any.
    #[cfg(test)]
    pub fn mixer(&self) -> Option<[f32; 11]> {
        self.mixer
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

/// API 84: validate a renderer declaration and return its sprite set and
/// bounded style. Every rule matches the particle engine's own `horizon:behaviour`
/// bounds, plus `full-bright` and the explicit animation choice.
fn renderer_ok(
    renderer: client_fx::ParticleRenderer,
) -> Result<(String, ClientFxParticleStyle), String> {
    let animation = match renderer.animation {
        client_fx::ParticleAnimation::Age => ClientFxParticleAnimation::Age,
        client_fx::ParticleAnimation::Loop => ClientFxParticleAnimation::Loop,
        client_fx::ParticleAnimation::Random => ClientFxParticleAnimation::Random,
        client_fx::ParticleAnimation::First => ClientFxParticleAnimation::First,
    };
    if renderer.frame_ticks.is_some() && animation != ClientFxParticleAnimation::Loop {
        return Err("renderer frame-ticks is only allowed for loop animation".into());
    }
    if renderer
        .frame_ticks
        .is_some_and(|v| !(1..=200).contains(&v))
    {
        return Err("renderer frame-ticks must be 1..200".into());
    }
    if renderer.lifetime.is_some_and(|v| !(1..=12000).contains(&v)) {
        return Err("renderer lifetime must be 1..12000 ticks".into());
    }
    if renderer
        .gravity
        .is_some_and(|v| !v.is_finite() || v.abs() > 100.0)
    {
        return Err("renderer gravity must be finite and within +/-100".into());
    }
    if renderer
        .friction
        .is_some_and(|v| !v.is_finite() || !(0.0..=1.0).contains(&v))
    {
        return Err("renderer friction must be 0..1".into());
    }
    let axis_ok = |t: (f32, f32, f32), max: f32, min: f32| {
        [t.0, t.1, t.2]
            .iter()
            .all(|v| v.is_finite() && (*v >= min && *v <= max))
    };
    if renderer.velocity.is_some_and(|v| !axis_ok(v, 16.0, -16.0)) {
        return Err("renderer velocity must be finite and within +/-16".into());
    }
    if renderer
        .velocity_jitter
        .is_some_and(|v| !axis_ok(v, 16.0, 0.0))
    {
        return Err("renderer velocity-jitter must be finite and within 0..16".into());
    }
    let pair_ok = |t: (f32, f32), max: f32| {
        [t.0, t.1]
            .iter()
            .all(|v| v.is_finite() && (0.0..=max).contains(v))
    };
    if renderer.size.is_some_and(|v| !pair_ok(v, 16.0)) {
        return Err("renderer size must be finite and within 0..16".into());
    }
    if renderer.alpha.is_some_and(|v| !pair_ok(v, 1.0)) {
        return Err("renderer alpha must be finite and within 0..1".into());
    }
    Ok((
        renderer.sprite_set,
        ClientFxParticleStyle {
            animation,
            frame_ticks: renderer.frame_ticks,
            lifetime: renderer.lifetime,
            gravity: renderer.gravity,
            friction: renderer.friction,
            velocity: renderer.velocity.map(|v| [v.0, v.1, v.2]),
            velocity_jitter: renderer.velocity_jitter.map(|v| [v.0, v.1, v.2]),
            size: renderer.size.map(|v| [v.0, v.1]),
            alpha: renderer.alpha.map(|v| [v.0, v.1]),
            full_bright: renderer.full_bright,
        },
    ))
}

/// API 84: the WIT sound category as the settings/audio index (0..=10).
fn source_index(source: client_fx::SoundSource) -> usize {
    match source {
        client_fx::SoundSource::Master => 0,
        client_fx::SoundSource::Music => 1,
        client_fx::SoundSource::Record => 2,
        client_fx::SoundSource::Weather => 3,
        client_fx::SoundSource::Block => 4,
        client_fx::SoundSource::Hostile => 5,
        client_fx::SoundSource::Neutral => 6,
        client_fx::SoundSource::Player => 7,
        client_fx::SoundSource::Ambient => 8,
        client_fx::SoundSource::Voice => 9,
        client_fx::SoundSource::Ui => 10,
    }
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
            style: None,
        });
        Ok(self.client_fx.kinds.len() as u32)
    }

    fn register_particle_renderer(
        &mut self,
        name: String,
        renderer: client_fx::ParticleRenderer,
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
        let (sprite_set, style) = renderer_ok(renderer)?;
        let sets = self.snapshot.particle_sets.clone();
        self.owns_fx_resource(&sprite_set, &|r| sets.contains(r))?;
        if !self.spend_fx_call() {
            return Err(format!(
                "at most {CALLS_PER_TICK} client-fx calls per mod per tick"
            ));
        }
        self.client_fx.kinds.push(Kind {
            name,
            sprite_set,
            style: Some(style),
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
        let (sprite_set, style) = self
            .client_fx
            .kind(&name)
            .map(|k| (k.sprite_set.clone(), k.style.clone()))
            .ok_or_else(|| format!("no particle kind {name}"))?;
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
            style,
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

    fn set_mixer(&mut self, gains: Vec<client_fx::MixerGain>) -> Result<(), String> {
        if self.server {
            return Err("client-fx is client only".into());
        }
        if gains.len() > 11 {
            return Err("at most 11 mixer gains per call".into());
        }
        let mut mixer = [1.0f32; 11];
        let mut seen = [false; 11];
        for entry in gains {
            let index = source_index(entry.source);
            if seen[index] {
                return Err("each mixer sound source may appear once".into());
            }
            if !(entry.gain.is_finite() && (0.0..=2.0).contains(&entry.gain)) {
                return Err("mixer gain must be finite and within 0..2".into());
            }
            seen[index] = true;
            mixer[index] = entry.gain;
        }
        if !self.spend_fx_call() {
            return Err(format!(
                "at most {CALLS_PER_TICK} client-fx calls per mod per tick"
            ));
        }
        self.client_fx.mixer = Some(mixer);
        self.out.push(Output::ClientFxMixer {
            mod_id: self.id.clone(),
            gains: mixer,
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

    fn renderer(set: &str) -> client_fx::ParticleRenderer {
        client_fx::ParticleRenderer {
            sprite_set: set.into(),
            animation: client_fx::ParticleAnimation::Loop,
            frame_ticks: Some(2),
            lifetime: Some(6),
            gravity: Some(-0.5),
            friction: Some(0.8),
            velocity: Some((0.0, 1.0, 0.0)),
            velocity_jitter: Some((0.1, 0.0, 0.1)),
            size: Some((0.2, 0.8)),
            alpha: Some((1.0, 0.0)),
            full_bright: true,
        }
    }

    fn gain(source: client_fx::SoundSource, gain: f32) -> client_fx::MixerGain {
        client_fx::MixerGain { source, gain }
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
        assert!(s
            .register_particle("sparkle".into(), kind("mymod:spark"))
            .is_err());
        assert_eq!(s.client_fx.kinds.len(), 1);
        assert_eq!(s.spawn_particle("sparkle".into(), burst()), Ok(()));
        assert_eq!(
            s.out,
            [Output::ClientFxParticles {
                mod_id: "mymod".into(),
                sprite_set: "mymod:spark".into(),
                style: None,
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
        assert!(s
            .register_sound("ping".into(), sound("mymod:ping"))
            .is_err());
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
        assert!(s
            .register_sound("note".into(), sound("minecraft:block.note_block.pling"))
            .is_err());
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
        assert!(s
            .play_sound("ping".into(), Some((f64::NAN, 0.0, 0.0)))
            .is_err());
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
    fn a_registered_renderer_spawns_with_its_validated_style() {
        let mut s = state();
        assert_eq!(
            s.register_particle_renderer("styled".into(), renderer("mymod:spark")),
            Ok(1)
        );
        assert!(s.out.is_empty());
        let style = s.client_fx.style("styled").unwrap().clone();
        assert_eq!(style.animation, ClientFxParticleAnimation::Loop);
        assert_eq!(style.frame_ticks, Some(2));
        assert_eq!(style.lifetime, Some(6));
        assert_eq!(style.gravity, Some(-0.5));
        assert_eq!(style.friction, Some(0.8));
        assert_eq!(style.velocity, Some([0.0, 1.0, 0.0]));
        assert_eq!(style.velocity_jitter, Some([0.1, 0.0, 0.1]));
        assert_eq!(style.size, Some([0.2, 0.8]));
        assert_eq!(style.alpha, Some([1.0, 0.0]));
        assert!(style.full_bright);
        assert_eq!(s.client_fx.sprite_set("styled"), Some("mymod:spark"));
        assert_eq!(s.spawn_particle("styled".into(), burst()), Ok(()));
        assert_eq!(
            s.out,
            [Output::ClientFxParticles {
                mod_id: "mymod".into(),
                sprite_set: "mymod:spark".into(),
                style: Some(style.clone()),
                at: (1.0, 64.0, -3.0),
                delta: (0.25, 0.5, 0.25),
                count: 12,
                speed: 0.1,
            }]
        );
        let queued = s.out.len();
        // Every bound and the shared name table reject without changing state.
        for invalid in [
            client_fx::ParticleRenderer {
                animation: client_fx::ParticleAnimation::Age,
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                frame_ticks: Some(0),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                frame_ticks: Some(201),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                lifetime: Some(0),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                lifetime: Some(12001),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                gravity: Some(101.0),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                gravity: Some(f32::NAN),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                friction: Some(1.1),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                friction: Some(-0.1),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                velocity: Some((17.0, 0.0, 0.0)),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                velocity_jitter: Some((-0.1, 0.0, 0.0)),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                size: Some((0.0, 17.0)),
                ..renderer("mymod:spark")
            },
            client_fx::ParticleRenderer {
                alpha: Some((1.0, 1.1)),
                ..renderer("mymod:spark")
            },
            renderer("other:spark"),
            renderer("mymod:missing"),
        ] {
            assert!(s
                .register_particle_renderer("another".into(), invalid)
                .is_err());
        }
        assert!(s
            .register_particle_renderer("styled".into(), renderer("mymod:spark"))
            .is_err());
        assert!(s
            .register_particle_renderer("Bad Name".into(), renderer("mymod:spark"))
            .is_err());
        assert!(s
            .register_particle("sparkle".into(), kind("mymod:spark"))
            .is_ok());
        assert!(s
            .register_particle_renderer("sparkle".into(), renderer("mymod:spark"))
            .is_err());
        assert_eq!(s.out.len(), queued);
        assert_eq!(s.client_fx.kinds.len(), 2);
        // Renderers and plain kinds share the 16-kind limit.
        for i in 2..KINDS_PER_MOD {
            s.client_fx.calls = (Some(7), 0);
            assert!(s
                .register_particle(format!("p{i}").into(), kind("mymod:spark"))
                .is_ok());
        }
        s.client_fx.calls = (Some(7), 0);
        assert!(s
            .register_particle_renderer(
                format!("r{}", KINDS_PER_MOD).into(),
                renderer("mymod:spark")
            )
            .is_err());
    }

    #[test]
    fn mixer_gains_are_bounded_unique_and_replace_atomically() {
        let mut s = state();
        assert!(s.out.is_empty());
        assert_eq!(
            s.set_mixer(vec![
                gain(client_fx::SoundSource::Music, 0.5),
                gain(client_fx::SoundSource::Player, 1.5),
                gain(client_fx::SoundSource::Ui, 0.0),
            ]),
            Ok(())
        );
        let mut expected = [1.0; 11];
        expected[1] = 0.5;
        expected[7] = 1.5;
        expected[10] = 0.0;
        assert_eq!(s.client_fx.mixer(), Some(expected));
        assert_eq!(
            s.out,
            [Output::ClientFxMixer {
                mod_id: "mymod".into(),
                gains: expected,
            }]
        );
        let queued = s.out.len();
        let over = (0..12)
            .map(|_| gain(client_fx::SoundSource::Master, 1.0))
            .collect();
        for invalid in [
            vec![
                gain(client_fx::SoundSource::Music, 0.5),
                gain(client_fx::SoundSource::Music, 0.7),
            ],
            vec![gain(client_fx::SoundSource::Music, -0.1)],
            vec![gain(client_fx::SoundSource::Ui, 2.1)],
            vec![gain(client_fx::SoundSource::Ui, f32::NAN)],
            vec![gain(client_fx::SoundSource::Ui, f32::INFINITY)],
            over,
        ] {
            assert!(s.set_mixer(invalid).is_err());
        }
        assert_eq!(s.client_fx.mixer(), Some(expected));
        assert_eq!(s.out.len(), queued);
        // An empty list clears the mixer to neutral gains, not an error.
        assert_eq!(s.set_mixer(Vec::new()), Ok(()));
        assert_eq!(s.client_fx.mixer(), Some([1.0; 11]));
        assert_eq!(
            s.out.last(),
            Some(&Output::ClientFxMixer {
                mod_id: "mymod".into(),
                gains: [1.0; 11],
            })
        );
        // Mixer calls share the per-tick call budget.
        s.client_fx.calls = (Some(7), CALLS_PER_TICK);
        assert!(s
            .set_mixer(vec![gain(client_fx::SoundSource::Music, 0.5)])
            .is_err());
        assert!(s.client_fx.overrun);
        assert_eq!(s.client_fx.mixer(), Some([1.0; 11]));
        let snapshot = Arc::get_mut(&mut s.snapshot).unwrap();
        snapshot.tick = 8;
        assert_eq!(
            s.set_mixer(vec![gain(client_fx::SoundSource::Music, 0.5)]),
            Ok(())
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
        assert!(server
            .register_particle("s".into(), kind("mymod:spark"))
            .is_err());
        assert!(server
            .register_sound("p".into(), sound("mymod:ping"))
            .is_err());
        assert!(server.set_ambient(None, 0.0).is_err());
        // A title screen has packs and audio, so a renderer registers and a
        // mixer applies; a server has no client audio or particle engine.
        let title = state();
        let mut title = title;
        Arc::get_mut(&mut title.snapshot).unwrap().atmosphere = None;
        assert_eq!(
            title.register_particle_renderer("menu".into(), renderer("mymod:spark")),
            Ok(1)
        );
        assert_eq!(
            title.set_mixer(vec![gain(client_fx::SoundSource::Music, 0.5)]),
            Ok(())
        );
        assert_eq!(
            server.register_particle_renderer("menu".into(), renderer("mymod:spark")),
            Err("client-fx is client only".into())
        );
        assert_eq!(
            server.set_mixer(vec![gain(client_fx::SoundSource::Music, 0.5)]),
            Err("client-fx is client only".into())
        );
    }
}
