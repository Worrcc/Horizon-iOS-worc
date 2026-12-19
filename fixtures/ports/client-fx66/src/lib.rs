//! `client-fx` (API 76 and 84): registers and uses resources from the mod's
//! own pack; the host rejects a loaded vanilla sound too. API 84 renders a
//! host-owned particle style and sets per-category mixer gains; invalid
//! renderers and gains are errors, never traps. Each command reports what the
//! host answered in chat.
use horizon_mod_sdk::{chat, client_fx, client_fx_burst, Mod, Registration};

fn line(text: String) {
    chat::show(&text);
}

impl Mod for ClientFx66 {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new().command("fx66")))
    }

    fn command(&mut self, name: &str, args: &str) -> Result<Option<String>, String> {
        let mode = args.trim();
        // `register` reports each registration's answer, ok or error.
        let mut out = format!("register {name}");
        let answers = [
            client_fx::register_particle("sparkle", &client_fx_burst::kind("client_fx66:spark")),
            client_fx::register_sound(
                "ping",
                &client_fx_burst::sound("client_fx66:ping", 0.5, 1.0),
            ),
            client_fx::register_sound(
                "note",
                &client_fx_burst::sound("minecraft:block.note_block.pling", 1.0, 1.0),
            ),
            client_fx::register_sound(
                "loud",
                &client_fx_burst::sound("client_fx66:ping", 4.0, 1.0),
            ),
        ];
        for answer in answers {
            match answer {
                Ok(id) => out.push_str(&format!(" ok{id}")),
                Err(_) => out.push_str(" err"),
            }
        }
        line(out);
        // API 84: a host-owned particle renderer with bounded style fields.
        let mut renderer = client_fx_burst::renderer("client_fx66:spark");
        renderer.animation = client_fx::ParticleAnimation::Loop;
        renderer.frame_ticks = Some(2);
        renderer.lifetime = Some(6);
        renderer.gravity = Some(-0.5);
        renderer.friction = Some(0.8);
        renderer.velocity = Some((0.0, 1.0, 0.0));
        renderer.velocity_jitter = Some((0.1, 0.0, 0.1));
        renderer.size = Some((0.2, 0.8));
        renderer.alpha = Some((1.0, 0.0));
        renderer.full_bright = true;
        let styled = client_fx::register_particle_renderer("styled", &renderer);
        let mut bad_loop = client_fx_burst::renderer("client_fx66:spark");
        bad_loop.animation = client_fx::ParticleAnimation::Age;
        bad_loop.frame_ticks = Some(2);
        let mut bad_range = client_fx_burst::renderer("client_fx66:spark");
        bad_range.size = Some((0.2, 17.0));
        let bad = client_fx::register_particle_renderer("bad_loop", &bad_loop).is_err()
            && client_fx::register_particle_renderer("bad_range", &bad_range).is_err()
            && client_fx::register_particle_renderer(
                "foreign",
                &client_fx_burst::renderer("minecraft:flame"),
            )
            .is_err()
            && client_fx::register_particle_renderer("styled", &renderer).is_err();
        line(format!(
            "renderer {} refused {bad}",
            styled.map_or_else(|_| "err".to_string(), |id| format!("ok{id}"))
        ));
        // API 84: mixer gains are multipliers over the player's volume options.
        let mixer = client_fx::set_mixer(&[
            client_fx_burst::mixer_gain(client_fx::SoundSource::Music, 0.5),
            client_fx_burst::mixer_gain(client_fx::SoundSource::Player, 1.5),
        ]);
        let bad_mixer = client_fx::set_mixer(&[
            client_fx_burst::mixer_gain(client_fx::SoundSource::Music, 0.5),
            client_fx_burst::mixer_gain(client_fx::SoundSource::Music, 0.7),
        ])
        .is_err()
            && client_fx::set_mixer(&[client_fx_burst::mixer_gain(
                client_fx::SoundSource::Ui,
                2.5,
            )])
            .is_err();
        line(format!(
            "mixer {} refused {bad_mixer}",
            mixer.map_or_else(|_| "err".to_string(), |()| "ok".to_string())
        ));
        if mode == "clear" {
            let cleared = client_fx::set_mixer(&[]).is_ok();
            line(format!("mixer clear {cleared}"));
            return Ok(None);
        }
        // A valid burst then a play, reported by ok or error.
        let burst = client_fx_burst::cloud((4.0, 70.0, 4.0), (0.5, 0.5, 0.5), 3, 0.1);
        let spawn = client_fx::spawn_particle("sparkle", burst).is_ok();
        let styled_spawn = client_fx::spawn_particle("styled", burst).is_ok();
        let play = client_fx::play_sound("ping", Some((4.0, 70.0, 4.0))).is_ok();
        let near = client_fx::play_sound("ping", None).is_ok();
        let ambient = client_fx::set_ambient(Some("ping"), 0.25).is_ok();
        line(format!(
            "fx spawn {spawn} styled {styled_spawn} play {play} near {near} ambient {ambient}"
        ));
        // Unknown names and out-of-range values are errors, never traps.
        let unknown = client_fx::spawn_particle("nope", burst).is_err()
            && client_fx::play_sound("nope", None).is_err()
            && client_fx::set_ambient(Some("nope"), 0.1).is_err();
        line(format!("refused {unknown}"));
        // The trap mode: real particle, styled particle and mixer work queued,
        // then the export panics; the host must discard all of it.
        if mode == "trap" {
            client_fx::spawn_particle("sparkle", burst).unwrap();
            client_fx::spawn_particle("styled", burst).unwrap();
            client_fx::set_mixer(&[client_fx_burst::mixer_gain(
                client_fx::SoundSource::Music,
                0.5,
            )])
            .unwrap();
            panic!("fx66 trap");
        }
        Ok(None)
    }
}

pub struct ClientFx66;

horizon_mod_sdk::export_mod!(ClientFx66);
