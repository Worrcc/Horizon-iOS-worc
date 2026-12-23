use horizon_mod_sdk::{Mod, Registration, chat, client_player_state};

struct Port;
impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

impl client_player_state::Guest for Port {
    fn heart_type(kind: String, _hardcore: bool) -> String {
        match kind.as_str() {
            "poisoned" => "withered".into(),
            "normal" => "bogus".into(),
            _ => kind,
        }
    }
    fn game_type_change(_previous: String, current: String) -> bool {
        current == "spectator"
    }
    fn pause_change(paused: bool) -> bool {
        paused
    }
    fn resource_load_finished() {
        chat::show("resources loaded");
    }
    fn recipes_received(recipe_types: Vec<String>) {
        chat::show(&format!("recipes {}", recipe_types.join(",")));
    }
    fn debug_subscription_flags(flags: Vec<String>) -> Vec<String> {
        if flags.iter().any(|f| f == "replace") {
            vec!["fps".into(), "biome".into(), "fps".into()]
        } else if flags.iter().any(|f| f == "invalid") {
            vec!["Bad Flag".into()]
        } else {
            flags
        }
    }
    fn detached_camera_distance(_partial: f32, mirrored: bool, distance: f64) -> f64 {
        if distance == 2.0 {
            chat::show("discard");
            panic!("trap");
        }
        if distance >= 1024.0 {
            distance * 2.0
        } else if mirrored {
            distance / 2.0
        } else {
            distance + 1.0
        }
    }
    fn effect_tooltips(effect: String, amplifier: u32, lines: Vec<String>) -> Vec<String> {
        if effect == "bad" {
            return vec!["x".into(); 17];
        }
        let mut out = lines;
        out.push(format!("mod {effect} {amplifier}"));
        out
    }
    fn spectator_shaders(kind: String) -> Option<String> {
        match kind.as_str() {
            "minecraft:creeper" => Some("minecraft:spider".into()),
            "minecraft:zombie" => Some(String::new()),
            "minecraft:cow" => Some("bad:../path".into()),
            _ => None,
        }
    }
    fn toast(kind: String, id: String) -> bool {
        kind == "recipe" && id == "minecraft:cake"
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
client_player_state::export!(Port);
