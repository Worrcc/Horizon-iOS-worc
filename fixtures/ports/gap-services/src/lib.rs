use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod, net, players, world};

const DIM: &str = "minecraft:overworld";

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        net::register("gap.payload")?;
        Ok((Self, Registration::new().command("gap_services")))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "services" => {
                world::give_item_with_components(
                    "Alice",
                    &world::Stack {
                        item: "minecraft:diamond".into(),
                        count: 2,
                        components: Some(vec![10, 11, 12]),
                    },
                )?;
                world::set_loot_table(DIM, 2, 64, 0, "minecraft:chests/simple_dungeon")?;
                net::send_to_mod("gap_receiver", "gap.payload", &[7, 0, 255])?;
                Ok(Some("services queued".into()))
            }
            "send-large" => {
                let result = net::send_to_mod("gap_receiver", "gap.payload", &vec![1; 65_537]);
                Ok(Some(format!("large rejected {}", result.is_err())))
            }
            "fluid" => {
                let flow = world::fluid_flow(DIM, world::BlockChangePos { x: 1, y: 64, z: 0 });
                let flow = flow.expect("loaded fluid position");
                assert!(
                    (flow.x - 0.6).abs() < 1e-6 && flow.y == 0.0 && (flow.z - 0.8).abs() < 1e-6
                );
                Ok(Some("fluid read".into()))
            }
            "receive" => Ok(Some("receiver idle".into())),
            _ => Err("unknown command".into()),
        }
    }

    fn net_message(&mut self, from: &str, name: &str, data: &[u8]) {
        players::broadcast(&format!(
            "received {from} {name} {}",
            data.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
        ));
    }
}

horizon_mod_sdk::export_server_mod!(Fixture);
