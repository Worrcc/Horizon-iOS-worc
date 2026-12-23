use horizon_mod_sdk::{
    Mod, Registration, chat,
    client_sound_engine::{self, bind},
};

struct Port;

impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        assert!(!bind("demo:early", "minecraft:a"));
        Ok((Self, Registration::new()))
    }
}

impl client_sound_engine::Guest for Port {
    fn load(reload: bool) {
        chat::show(if reload { "reload" } else { "load" });
        assert!(bind("demo:ping", "minecraft:a"));
        assert!(!bind("demo:../bad", "minecraft:a"));
        assert!(!bind("demo:bad", "demo:missing"));
        assert!(!bind("demo:chain", "demo:ping"));
        if bind("demo:trigger", "demo:trap") {
            panic!("discard this batch");
        }
        if reload {
            assert!(bind("minecraft:a", "minecraft:b"));
            assert!(bind("minecraft:b", "minecraft:a"));
        }
        if bind("demo:limit", "demo:quota") {
            for i in 2..64 {
                assert!(bind(&format!("demo:note{i}"), "minecraft:a"));
            }
            assert!(!bind("demo:overflow", "minecraft:a"));
        }
    }
}

horizon_mod_sdk::export_mod!(Port);
#[cfg(target_arch = "wasm32")]
client_sound_engine::export!(Port);
