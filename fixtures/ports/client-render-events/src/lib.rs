use horizon_mod_sdk::{Mod, Registration, chat, client_render_events};

struct Port;
impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

impl client_render_events::Guest for Port {
    fn living_pre(id: u32, kind: String) -> bool {
        chat::show(&format!("living {id} {kind}"));
        kind == "minecraft:pig"
    }
    fn living_post(id: u32, kind: String) {
        chat::show(&format!("lived {id} {kind}"));
    }
    fn player_pre(id: u32, local: bool) -> bool {
        chat::show(&format!("player {id} {local}"));
        !local
    }
    fn player_post(id: u32, local: bool) {
        chat::show(&format!("played {id} {local}"));
    }
    fn hand_pre(offhand: bool, item: String) -> bool {
        chat::show(&format!("hand {offhand} {item}"));
        offhand
    }
    fn hand_post(offhand: bool, item: String) {
        chat::show(&format!("held {offhand} {item}"));
    }
    fn name_tag_pre(id: u32) -> bool {
        chat::show(&format!("tag {id}"));
        id == 9
    }
    fn name_tag_post(id: u32) {
        chat::show(&format!("tagged {id}"));
    }
    fn fov_modifier(factor: f32) -> f32 {
        if factor == 2.0 {
            chat::show("discard");
            panic!("trap");
        }
        factor * 1.5
    }
    fn camera_turn(x: f64, y: f64) -> (f64, f64) {
        (-y, x * 2.0)
    }
    fn movement_input(f: f32, s: f32, jump: bool, sneak: bool) -> (f32, f32, bool, bool) {
        (s, -f * 2.0, !jump, !sneak)
    }
    fn screenshot() -> bool {
        true
    }
    fn toast(kind: String, id: String) -> bool {
        kind == "recipe" && id == "minecraft:bread"
    }
    fn sound_play(event: String, volume: f32, pitch: f32) -> bool {
        event == "minecraft:entity.cat.ambient" && volume > 0.5 && pitch < 1.0
    }
    fn music_select(event: String) -> Option<String> {
        match event.as_str() {
            "minecraft:music.menu" => Some("minecraft:music.game".into()),
            "minecraft:music.end" => Some(String::new()),
            "minecraft:music.nether" => Some("bad:../path".into()),
            _ => None,
        }
    }
}

horizon_mod_sdk::export_mod!(Port);
#[cfg(target_arch = "wasm32")]
client_render_events::export!(Port);
