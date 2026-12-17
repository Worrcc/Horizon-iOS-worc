//! API 66: the `client-hud` hook. The mod subscribes to all six stages in
//! `init` and keeps a layer in two of them. `ch66 <mode>` sets this mod's
//! mode; `frame` chats one line per call (`stage <n>`), so a test reads the
//! calls straight off the drain.
use horizon_mod_sdk::{
    Mod, Registration, chat,
    client_hud::{self, Stage},
};

/// Every stage, in the game's draw order.
const ALL: [Stage; 6] = [
    Stage::UnderWorld,
    Stage::World,
    Stage::UnderHud,
    Stage::Hud,
    Stage::Screen,
    Stage::Overlay,
];

fn index(stage: Stage) -> usize {
    match stage {
        Stage::UnderWorld => 0,
        Stage::World => 1,
        Stage::UnderHud => 2,
        Stage::Hud => 3,
        Stage::Screen => 4,
        Stage::Overlay => 5,
    }
}

fn fill(color: u32) -> client_hud::Shape {
    client_hud::Shape::Fill(client_hud::FillShape {
        rect: client_hud::Rect {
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
        client_hud::subscribe(&ALL)?;
        // Two layers in the hud stage (layer order in a test's draw), one in
        // the world stage (a flood on the hud stage must not touch it).
        client_hud::set_layer(Stage::Hud, 5, &[fill(0x1000_0005)])?;
        client_hud::set_layer(Stage::Hud, 1, &[fill(0x1000_0001)])?;
        client_hud::set_layer(Stage::World, 3, &[fill(0x1000_0003)])?;
        Ok((
            Self {
                mode: String::new(),
            },
            Registration::new().command("ch66"),
        ))
    }

    fn command(&mut self, _name: &str, args: &str) -> Result<Option<String>, String> {
        self.mode = args.trim().into();
        Ok(None)
    }

    fn hud_frame(&mut self, stage: Stage) {
        match self.mode.as_str() {
            "trap" => panic!("fixture trap"),
            "spin" => loop {
                std::hint::black_box(0);
            },
            "flood" => {
                // 65 shapes: past the stage's budget, so the call refuses
                // and this stage's layers are dropped.
                let shapes: Vec<_> = (0..65).map(|i| fill(0x2000_0000 | i as u32)).collect();
                let ok = client_hud::set_layer(stage, 6, &shapes).is_ok();
                chat::show(&format!(
                    "stage {} flood {}",
                    index(stage),
                    if ok { "ok" } else { "refused" }
                ));
                self.mode.clear();
                return;
            }
            // A quiet frame redraws nothing: the stage goes clean and the
            // next frame's pass hears nothing of it.
            "quiet" => {}
            // The default refreshes a layer, so the stage stays dirty and
            // the game calls again on its next pass.
            _ => {
                let _ = client_hud::set_layer(stage, 2, &[fill(0x3000_0000 | index(stage) as u32)]);
            }
        }
        chat::show(&format!("stage {}", index(stage)));
    }
}

horizon_mod_sdk::export_mod!(Port);
