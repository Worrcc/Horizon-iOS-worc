use horizon_mod_sdk::{Mod, Registration, chat, client_world_events};

struct Port;
impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

impl client_world_events::Guest for Port {
    fn hotbar_scroll(current: u32, next: u32) -> u32 {
        chat::show(&format!("scroll {current} {next}"));
        match current {
            1 => panic!("trap"),
            2 => 9,
            3 => current,
            _ => (next + 2) % 9,
        }
    }
    fn window_resize(width: u32, height: u32) {
        chat::show(&format!("size {width}x{height}"));
    }
    fn chunk_load(chunks: Vec<(i32, i32)>) {
        chat::show(&format!("load {}", sorted(chunks)));
    }
    fn chunk_unload(chunks: Vec<(i32, i32)>) {
        chat::show(&format!("unload {}", sorted(chunks)));
    }
}

fn sorted(mut chunks: Vec<(i32, i32)>) -> String {
    chunks.sort_unstable();
    format!("{chunks:?}")
}

horizon_mod_sdk::export_mod!(Port);
#[cfg(target_arch = "wasm32")]
client_world_events::export!(Port);
