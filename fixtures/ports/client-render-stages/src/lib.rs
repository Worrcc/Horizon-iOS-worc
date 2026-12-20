//! API 85: `client-render-stages` engine-stage callbacks and world/camera
//! layers. All six stages are subscribed in `init`; layers are kept in the
//! `sky` and `world` world stages and two camera layers. `cr85 <mode>` changes
//! this mod's mode; `frame` refreshes a layer (keeping the stage dirty) and
//! chats `stage <n> <shape-count>` so tests read callback order and state off
//! the drain.
use horizon_mod_sdk::{
    Mod, Registration, chat,
    client_render_stages::{self, CameraShape, FillShape, Rect, Stage, WorldShape},
};

const ALL: [Stage; 6] = [
    Stage::Sky,
    Stage::Terrain,
    Stage::Entities,
    Stage::World,
    Stage::Hand,
    Stage::Camera,
];

fn index(stage: Stage) -> usize {
    match stage {
        Stage::Sky => 0,
        Stage::Terrain => 1,
        Stage::Entities => 2,
        Stage::World => 3,
        Stage::Hand => 4,
        Stage::Camera => 5,
    }
}

fn world_line(color: u32) -> WorldShape {
    WorldShape::Line(client_render_stages::WorldLine {
        from: client_render_stages::Point3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        to: client_render_stages::Point3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        },
        color,
        width: 2.0,
        through_walls: false,
    })
}

fn fill(color: u32) -> CameraShape {
    CameraShape::Fill(FillShape {
        rect: Rect {
            x: 0.0,
            y: 0.0,
            w: 8.0,
            h: 8.0,
        },
        color,
    })
}

struct Port {
    mode: String,
}

impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        client_render_stages::subscribe(&ALL)?;
        client_render_stages::set_world_layer(Stage::World, 5, &[world_line(0x1000_0005)])?;
        client_render_stages::set_world_layer(Stage::World, 1, &[world_line(0x1000_0001)])?;
        client_render_stages::set_world_layer(Stage::Sky, 0, &[world_line(0x1000_00A0)])?;
        client_render_stages::set_camera_layer(5, &[fill(0x4000_0005)])?;
        client_render_stages::set_camera_layer(1, &[fill(0x4000_0001)])?;
        Ok((
            Self {
                mode: String::new(),
            },
            Registration::new().command("cr85"),
        ))
    }

    fn command(&mut self, _name: &str, args: &str) -> Result<Option<String>, String> {
        self.mode = args.trim().into();
        Ok(None)
    }

    fn render_stage(&mut self, stage: Stage) {
        match self.mode.as_str() {
            "trap" => panic!("fixture trap"),
            "spin" => loop {
                std::hint::black_box(0);
            },
            "flood" => {
                // 65 shapes is past one stage's budget: refused, and this
                // stage's layers are dropped.
                let shapes: Vec<_> = (0..65)
                    .map(|i| world_line(0x2000_0000 | i as u32))
                    .collect();
                let ok = client_render_stages::set_world_layer(stage, 6, &shapes).is_ok();
                chat::show(&format!(
                    "stage {} flood {}",
                    index(stage),
                    if ok { "ok" } else { "refused" }
                ));
                self.mode.clear();
                return;
            }
            "flood-camera" => {
                let shapes: Vec<_> = (0..65).map(|i| fill(0x4000_0000 | i as u32)).collect();
                let ok = client_render_stages::set_camera_layer(6, &shapes).is_ok();
                chat::show(&format!(
                    "stage {} camera {}",
                    index(stage),
                    if ok { "ok" } else { "refused" }
                ));
                self.mode.clear();
                return;
            }
            "quiet" => {}
            _ => {
                // A world stage refreshes layer 2; the camera stage refreshes
                // camera layer 2.
                if stage == Stage::Camera {
                    let _ = client_render_stages::set_camera_layer(
                        2,
                        &[fill(0x3000_0000 | index(stage) as u32)],
                    );
                } else {
                    let _ = client_render_stages::set_world_layer(
                        stage,
                        2,
                        &[world_line(0x3000_0000 | index(stage) as u32)],
                    );
                }
            }
        }
        chat::show(&format!("stage {}", index(stage)));
    }
}

horizon_mod_sdk::export_mod!(Port);
