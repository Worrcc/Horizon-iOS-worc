use horizon_mod_sdk::server::{
    Args, BehaviourConfig, BlockChangePos, BlockPos, Decision, Player, Registration, ServerMod,
    block_watch_ext, players, server_hooks, world, worldgen_events,
};

const DIM: &str = "minecraft:overworld";
const ID: &str = "gap_world";

struct Port;

fn pos(x: i32) -> BlockChangePos {
    BlockChangePos { x, y: 64, z: 0 }
}

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        server_hooks::watch_blocks(&["minecraft:stone".into()])?;
        server_hooks::watch_items(&["minecraft:apple".into()])?;
        server_hooks::set_behaviour_hooks(BehaviourConfig {
            block_breaking: true,
            block_placing: true,
            block_interacted: true,
            block_scheduled_tick: true,
            item_use_finished: true,
            ..Default::default()
        });
        Ok((Self, Registration::new().on_blocks().command(ID)))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "all-on" => {
                block_watch_ext::watch_all_blocks(true);
                Ok(Some(format!("{ID} all on")))
            }
            "read" => {
                let biome = world::get_biome(DIM, 1, 64, 2);
                let wrong_layer = world::get_biome(DIM, 1, 65, 2);
                let heights = world::heightmap(DIM, 0, 0);
                let unloaded = world::heightmap(DIM, 3, 7);
                match (biome, wrong_layer, heights, unloaded) {
                    (Some(biome), None, Some(heights), unloaded) => {
                        assert_eq!(heights.len(), 256, "a heightmap is 256 columns");
                        assert_eq!(unloaded, None, "unloaded chunk has no heightmap");
                        Ok(Some(format!(
                            "{ID} {biome} {} {} {} none",
                            heights[0], heights[17], heights[255]
                        )))
                    }
                    _ => Err("unexpected world reads".into()),
                }
            }
            "schedule" => {
                // Two real, due-next-tick schedules (x 0 and x 2, watched stone).
                world::schedule_tick(DIM, pos(0), 1)?;
                world::schedule_tick(DIM, pos(2), 1)?;
                // The bounds: delay 0 and past 72000 are refused.
                assert!(world::schedule_tick(DIM, pos(0), 0).is_err());
                assert!(world::schedule_tick(DIM, pos(0), 72001).is_err());
                // Unknown dimension, unloaded block, loaded-but-unwatched block.
                assert!(world::schedule_tick("minecraft:the_end", pos(0), 1).is_err());
                assert!(world::schedule_tick(DIM, pos(8), 1).is_err());
                assert!(world::schedule_tick(DIM, pos(4), 1).is_err());
                Ok(Some(format!("{ID} sched ok")))
            }
            "flood" => {
                // The bound is 256 pending ticks per mod (the WIT contract's number).
                let mut queued = 0;
                for _ in 0..300 {
                    if world::schedule_tick(DIM, pos(0), 72000).is_ok() {
                        queued += 1;
                    } else {
                        break;
                    }
                }
                assert_eq!(queued, 256, "at most 256 pending ticks per mod");
                assert!(world::schedule_tick(DIM, pos(0), 72000).is_err());
                Ok(Some(format!("{ID} full {queued}")))
            }
            "new-chunks" => {
                let chunks = worldgen_events::new_chunks();
                let chunks = if chunks.is_empty() {
                    "none".into()
                } else {
                    chunks
                        .iter()
                        .map(|chunk| format!("{}:{}:{}", chunk.dimension, chunk.x, chunk.z))
                        .collect::<Vec<_>>()
                        .join(",")
                };
                Ok(Some(format!("{ID} {chunks}")))
            }
            "new-chunks-count" => Ok(Some(format!(
                "{ID} {}",
                worldgen_events::new_chunks().len()
            ))),
            "trap-after-output" => {
                let _ = worldgen_events::new_chunks();
                players::broadcast("discard this trapped output");
                loop {
                    std::hint::spin_loop();
                }
            }
            _ => Err("unknown fixture command".into()),
        }
    }

    fn block_placing(&mut self, _: &Player, _: BlockPos, _: &str, item: &str) -> Decision {
        players::broadcast(&format!("{ID} placing {item}"));
        if item == "gap_world:trap" {
            loop {
                std::hint::spin_loop();
            }
        }
        if item == "minecraft:barrier" {
            Decision::Cancel
        } else {
            Decision::Allow
        }
    }

    fn block_breaking(&mut self, _: &Player, _: BlockPos, state: &str) -> Decision {
        players::broadcast(&format!("{ID} breaking {state}"));
        Decision::Cancel
    }

    fn block_interacted(
        &mut self,
        _: &Player,
        _: BlockPos,
        state: &str,
        _: i32,
        _: f64,
        _: f64,
        _: f64,
        _: horizon_mod_sdk::server::BehaviourHand,
        _: &str,
        _: bool,
    ) -> Decision {
        players::broadcast(&format!("{ID} interacted {state}"));
        Decision::Cancel
    }

    fn block_placed(&mut self, _: &Player, p: BlockPos, state: &str) {
        players::broadcast(&format!("{ID} placed {} {} {} {state}", p.x, p.y, p.z));
    }

    fn block_scheduled_tick(&mut self, dimension: &str, p: BlockPos, state: &str) {
        players::broadcast(&format!(
            "{ID} scheduled {} {} {} {dimension} {state}",
            p.x, p.y, p.z
        ));
    }

    fn item_use_finished(&mut self, _: &Player, item: &str) {
        players::broadcast(&format!("{ID} finished {item}"));
    }
}

horizon_mod_sdk::export_server_mod!(Port);
