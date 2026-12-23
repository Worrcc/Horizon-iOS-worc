use horizon_mod_sdk::{Mod, Registration, chat, client_render_pipeline};

struct Port;
impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

impl client_render_pipeline::Guest for Port {
    fn frame_graph_setup(width: u32, height: u32) -> bool {
        chat::show(&format!("graph {width} {height}"));
        width == 640 && height == 480
    }
    fn viewport(x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
        chat::show(&format!("viewport {x} {y} {w} {h}"));
        if x == 999.0 {
            panic!("trap");
        }
        if w == 1024.0 {
            (x, y, 0.0, h)
        } else {
            (x + 1.0, y + 2.0, w * 2.0, h * 0.5)
        }
    }
    fn debug_renderer(name: String) -> bool {
        chat::show(&format!("debug {name}"));
        name == "water-levels"
    }
    fn picture_in_picture(kind: String, width: f32, height: f32) -> bool {
        chat::show(&format!("pip {kind} {width} {height}"));
        kind == "banner"
    }
    fn custom_geometry_submit(stage: String, vertices: u32) -> u32 {
        chat::show(&format!("geometry {stage} {vertices}"));
        if stage == "debug-lines" {
            vertices / 2
        } else {
            vertices.saturating_add(100)
        }
    }
    fn main_render_target(target: String, width: u32, height: u32) -> bool {
        chat::show(&format!("target {target} {width} {height}"));
        target == "shadow" || (target == "main" && width == 320)
    }
    fn section_geometry(x: i32, y: i32, z: i32, vertices: u32) -> u32 {
        chat::show(&format!("section {x} {y} {z} {vertices}"));
        if y == 0 { 0 } else { vertices.min(64) }
    }
    fn client_reload_listener(version: u64, kind: String) {
        chat::show(&format!("reload {version} {kind}"));
    }
    fn client_command(name: String, args: String) -> bool {
        chat::show(&format!("command {name} {args}"));
        name == "blocked"
    }
    fn hand_render(offhand: bool, item: String, arm: bool) -> bool {
        chat::show(&format!("hand {offhand} {item} {arm}"));
        if item == "minecraft:trap" {
            panic!("trap");
        }
        offhand && arm
    }
}

horizon_mod_sdk::export_mod!(Port);
#[cfg(target_arch = "wasm32")]
client_render_pipeline::export!(Port);
