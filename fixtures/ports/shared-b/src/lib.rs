use horizon_mod_sdk::{
    server::{
        Args, AttachmentTarget, BehaviourConfig, BlockChangePos, BlockPos, Decision, EnergyPos,
        MachineStack, Player, Registration, ServerMod, SharedAttachmentTarget, SharedValue,
        attachments, energy, fluids, lookup, net, players, server_hooks, shared_attachments, world,
    },
    storage,
};

const DIM: &str = "minecraft:overworld";
const ID: &str = "shared_b";
const FROM: i32 = 2;
const TO: i32 = 4;
const BYTE: u8 = 178;
const OTHER: &str = "shared_a";
const OTHER_BYTE: u8 = 161;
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
fn shared_target() -> SharedAttachmentTarget {
    SharedAttachmentTarget::World(DIM.into())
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
        lookup::register(
            lookup::TargetKind::Block,
            &format!("{ID}:tank"),
            "horizon:transfer",
            "tank",
        )?;
        server_hooks::watch_blocks(&["minecraft:stone".into()])?;
        server_hooks::watch_shared(&["shared_a".to_string(), "shared_b".to_string()])?;
        server_hooks::set_behaviour_hooks(BehaviourConfig {
            block_breaking: true,
            ..Default::default()
        });
        Ok((Self, Registration::new().on_blocks().command(ID)))
    }
    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "quote"
            | "decline"
            | "silent"
            | "nested"
            | "provider-trap"
            | "provider-spin"
            | "provider-fluid-trap"
            | "oversize" => {
                let other = if ID == "shared_a" {
                    "shared_b"
                } else {
                    "shared_a"
                };
                let (owner, label) = lookup::find(
                    lookup::TargetKind::Block,
                    &format!("{other}:tank"),
                    "horizon:transfer",
                )
                .unwrap();
                assert_eq!((owner.as_str(), label.as_str()), (other, "tank"));
                let method = args.text().trim().to_owned();
                let reply = net::call_mod(&owner, &method, &[0, 255]);
                match method.as_str() {
                    "quote" | "nested" => assert_eq!(reply?, Some(vec![42, 0, 255])),
                    "decline" | "silent" => assert_eq!(reply?, None),
                    _ => assert!(reply.is_err()),
                }
                players::broadcast(&format!("{ID} returned"));
            }
            "request-bounds" => {
                for _ in 0..16 {
                    assert!(net::call_mod("shared_b", "BAD", &[]).is_err());
                }
                assert!(
                    net::call_mod("shared_b", "quote", &[])
                        .unwrap_err()
                        .contains("16")
                );
            }
            "batch" | "batch-invalid" | "batch-empty" => {
                let leg = |source, target, face| world::TransferSpec {
                    source: at(source),
                    source_face: 1,
                    target: at(target),
                    target_face: face,
                    item: Some("minecraft:stick".into()),
                    amount: 2,
                };
                let mode = args.text().trim().to_owned();
                let legs = [
                    leg(0, 2, 0),
                    leg(
                        if mode == "batch-empty" { 2 } else { 0 },
                        4,
                        if mode == "batch-invalid" { 6 } else { 0 },
                    ),
                ];
                let result = world::transfer_items_batch(DIM, &legs);
                if mode == "batch" {
                    assert_eq!(result?, 4);
                } else {
                    assert!(result.is_err());
                }
            }
            "fluids" => {
                let fp = |x| fluids::FluidPos { x, y: 64, z: 0 };
                fluids::set_fluid_capacity(DIM, fp(0), 1000)?;
                fluids::set_fluid_capacity(DIM, fp(2), 1000)?;
                assert!(fluids::set_fluid_capacity(DIM, fp(0), 999).is_err());
                assert_eq!(
                    fluids::insert_fluid(DIM, fp(0), "minecraft:water", 750)?,
                    750
                );
                assert!(fluids::insert_fluid(DIM, fp(0), "minecraft:lava", 1).is_err());
                assert_eq!(fluids::transfer_fluid(DIM, fp(0), DIM, fp(2), 500)?, 500);
                assert_eq!(
                    fluids::extract_fluid(DIM, fp(2), Some("minecraft:lava"), 1)?,
                    0
                );
                assert_eq!(fluids::extract_fluid(DIM, fp(2), None, 100)?, 100);
                let stats = fluids::fluid_side(DIM, fp(2), -1).unwrap();
                assert_eq!((stats.amount, stats.capacity), (400, 1000));
                assert_eq!(
                    fluids::stored_fluid(DIM, fp(2)),
                    Some("minecraft:water".into())
                );
                assert!(fluids::transfer_fluid(DIM, fp(2), DIM, fp(2), 1).is_err());
                assert!(fluids::transfer_fluid(DIM, fp(2), "missing:dim", fp(4), 1).is_err());
                assert!(fluids::insert_fluid(DIM, fp(4), "minecraft:milk", 1).is_err());
                assert!(fluids::insert_fluid(DIM, fp(99), "minecraft:water", 1).is_err());
            }
            "fluid-drain" => {
                let pos = fluids::FluidPos { x: 2, y: 64, z: 0 };
                assert_eq!(fluids::extract_fluid(DIM, pos, None, 1000)?, 400);
            }
            "fluid-budget" => {
                let pos = || fluids::FluidPos { x: 99, y: 64, z: 0 };
                for _ in 0..64 {
                    assert!(fluids::insert_fluid(DIM, pos(), "BAD", 1).is_err());
                }
                assert!(
                    fluids::insert_fluid(DIM, pos(), "minecraft:water", 1)
                        .unwrap_err()
                        .contains("64")
                );
                assert!(fluids::fluid_side(DIM, pos(), 0).is_none());
                assert_eq!(fluids::stored_fluid(DIM, pos()), None);
            }
            "shared-write" => {
                shared_attachments::set_shared(
                    &shared_target(),
                    &format!("{ID}:count"),
                    Some(&SharedValue::Number(7.0)),
                    true,
                )?;
                assert!(
                    shared_attachments::set_shared(
                        &shared_target(),
                        &format!("{OTHER}:count"),
                        Some(&SharedValue::Number(1.0)),
                        false
                    )
                    .is_err()
                );
                assert!(
                    shared_attachments::set_shared(
                        &shared_target(),
                        "no-prefix",
                        Some(&SharedValue::Number(1.0)),
                        false
                    )
                    .is_err()
                );
                let long = "x".repeat(257);
                assert!(
                    shared_attachments::set_shared(
                        &shared_target(),
                        &format!("{ID}:long"),
                        Some(&SharedValue::Text(long)),
                        false
                    )
                    .is_err()
                );
                assert_eq!(
                    shared_attachments::shared_keys(&shared_target()),
                    vec![format!("{ID}:count")]
                );
            }
            "shared-read" => {
                let (owner, value) =
                    shared_attachments::shared(&shared_target(), &format!("{OTHER}:count"))
                        .unwrap();
                assert_eq!(owner, OTHER);
                match value {
                    SharedValue::Number(n) => assert_eq!(n, 7.0),
                    _ => panic!("wrong shared value"),
                }
                return Ok(Some(format!("{ID} read {OTHER} 7")));
            }
            "shared-remove" => {
                shared_attachments::set_shared(
                    &shared_target(),
                    &format!("{ID}:count"),
                    None,
                    false,
                )?;
                match shared_attachments::shared(&shared_target(), &format!("{OTHER}:count")) {
                    Some((owner, value)) => {
                        assert_eq!(owner, OTHER);
                        match value {
                            SharedValue::Number(n) => assert_eq!(n, 7.0),
                            _ => panic!("wrong shared value"),
                        }
                    }
                    _ => panic!("other mod's entry vanished"),
                }
                assert!(
                    shared_attachments::shared(&shared_target(), &format!("{ID}:count")).is_none()
                );
                assert!(shared_attachments::shared_keys(&shared_target()).is_empty());
            }
            "shared-boom" => {
                // A target of its own, so the trap test's later `shared-write`
                // still sees only its `count` key on the world.
                shared_attachments::set_shared(
                    &SharedAttachmentTarget::Entity(1),
                    &format!("{ID}:boom"),
                    Some(&SharedValue::Flag(true)),
                    false,
                )?;
            }
            "shared-save" => {
                shared_attachments::set_shared(
                    &shared_target(),
                    &format!("{ID}:saved"),
                    Some(&SharedValue::Bytes(vec![BYTE, 42])),
                    false,
                )?;
            }
            "shared-restore" => {
                for (writer, expected) in [(ID, BYTE), (OTHER, OTHER_BYTE)] {
                    let (owner, value) =
                        shared_attachments::shared(&shared_target(), &format!("{writer}:saved"))
                            .unwrap();
                    assert_eq!(owner, writer);
                    match value {
                        SharedValue::Bytes(bytes) => assert_eq!(bytes, vec![expected, 42]),
                        _ => panic!("wrong shared value"),
                    }
                }
            }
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
    fn request(&mut self, from: &str, method: &str, data: &[u8]) -> Option<Vec<u8>> {
        assert_ne!(from, ID);
        assert_eq!(data, &[0, 255]);
        match method {
            "decline" => return None,
            "provider-trap" => panic!("provider trap"),
            "provider-spin" => loop {
                std::hint::spin_loop();
            },
            "provider-fluid-trap" => {
                fluids::set_fluid_capacity(DIM, fluids::FluidPos { x: 0, y: 64, z: 0 }, 999)
                    .unwrap();
                panic!("provider fluid trap");
            }
            "oversize" => return Some(vec![0; 4097]),
            "nested" => assert!(net::call_mod(from, "quote", data).is_err()),
            _ => {}
        }
        players::broadcast(&format!("{ID} quote {from}"));
        Some(vec![42, 0, 255])
    }
    fn shared_changed(&mut self, _: &SharedAttachmentTarget, key: &str, writer: &str) {
        assert_ne!(writer, ID);
        if key.ends_with(":boom") {
            panic!("watcher trap");
        }
        players::broadcast(&format!("{ID} saw {writer} {key}"));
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
