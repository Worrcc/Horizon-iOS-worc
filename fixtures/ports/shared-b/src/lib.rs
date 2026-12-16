use horizon_mod_sdk::{
    server::{
        Args, AttachmentTarget, BehaviourConfig, BlockChangePos, BlockPos, Decision, EnergyPos,
        MachineStack, Player, Registration, ServerMod, attachments, energy, players, server_hooks,
        world,
    },
    storage,
};

const DIM: &str = "minecraft:overworld";
const ID: &str = "shared_b";
const FROM: i32 = 2;
const TO: i32 = 4;
const BYTE: u8 = 178;
struct Port;
fn at(x: i32) -> BlockChangePos {
    BlockChangePos { x, y: 64, z: 0 }
}
fn ep(x: i32) -> EnergyPos {
    EnergyPos { x, y: 64, z: 0 }
}
fn target() -> AttachmentTarget {
    AttachmentTarget::World(DIM.into())
}
fn count(x: i32) -> u32 {
    world::machine_stacks(DIM, at(x))
        .unwrap()
        .iter()
        .flatten()
        .map(|s| s.count)
        .sum()
}
impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        server_hooks::watch_blocks(&["minecraft:stone".into()])?;
        server_hooks::set_behaviour_hooks(BehaviourConfig {
            block_breaking: true,
            ..Default::default()
        });
        Ok((Self, Registration::new().on_blocks().command(ID)))
    }
    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "move" => {
                let before = count(FROM);
                let moved =
                    world::transfer_items(DIM, at(FROM), 1, at(TO), 0, Some("minecraft:stick"), 4)?;
                assert_eq!(moved, before.min(4));
                assert_eq!(count(FROM), before);
                return Ok(Some(format!("{ID} move {moved}")));
            }
            "probe" => {
                return Ok(Some(format!(
                    "{ID} items {}:{}:{}",
                    count(0),
                    count(2),
                    count(4)
                )));
            }
            "invalid-second" => {
                assert_eq!(
                    world::transfer_items(DIM, at(FROM), 1, at(TO), 0, None, 4)?,
                    4
                );
                world::transfer_items(DIM, at(FROM), 6, at(TO), 0, None, 1)?;
                panic!("invalid face accepted");
            }
            "write-invalid" => {
                let changes = [4, 0]
                    .into_iter()
                    .enumerate()
                    .map(|(slot, count)| world::MachineSlotChange {
                        slot: slot as u32,
                        expect: None,
                        write: Some(MachineStack {
                            item: "minecraft:stick".into(),
                            count,
                            components: None,
                        }),
                    })
                    .collect::<Vec<_>>();
                assert!(world::set_machine_stacks(DIM, at(TO), &changes).is_err());
            }
            "energy" => {
                let moved = energy::transfer_energy(DIM, ep(FROM), DIM, ep(TO), 4)?;
                assert_eq!(moved, 4);
            }
            "energy-probe" => {
                let values = [0, 2, 4].map(|x| energy::energy_side(DIM, ep(x), -1).unwrap().amount);
                assert_eq!(values, [4, 2, 4]);
            }
            "save" => {
                assert_eq!(storage::get("state"), None);
                assert_eq!(attachments::attachment(&target(), "state"), None);
                storage::set("state", &[BYTE, 0, 255])?;
                attachments::set_attachment(&target(), "state", Some(&[BYTE, 42]))?;
            }
            "restored" => {
                assert_eq!(storage::get("state"), Some(vec![BYTE, 0, 255]));
                assert_eq!(
                    attachments::attachment(&target(), "state"),
                    Some(vec![BYTE, 42])
                );
            }
            _ => return Err("unknown fixture command".into()),
        }
        Ok(Some(format!("{ID} ok")))
    }
    fn block_breaking(&mut self, _: &Player, pos: BlockPos, _: &str) -> Decision {
        players::broadcast(&format!("{ID} before {}", pos.x));
        if pos.x == 2 {
            Decision::Cancel
        } else {
            Decision::Allow
        }
    }
    fn block_broken(&mut self, _: &Player, pos: BlockPos, _: &str) {
        players::broadcast(&format!("{ID} after {}", pos.x));
    }
}
horizon_mod_sdk::export_server_mod!(Port);
