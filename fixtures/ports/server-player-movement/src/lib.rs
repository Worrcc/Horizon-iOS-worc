//! `server-player-movement` (API 123): a double jump and a sneak sound, as
//! Artifacts' Cloud in a Bottle and Whoopee Cushion, for whoever wears a
//! diamond. The first diamond a player carries is put on.
use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::{server_player_movement as movement, wearables};
use std::collections::HashMap;

#[derive(Clone, Copy, Default)]
struct Keys {
    /// Off the ground with a jump left.
    ready: bool,
    jump: bool,
    sneak: bool,
}

struct Fixture {
    slot: String,
    keys: HashMap<String, Keys>,
}

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        wearables::register_slot(&wearables::SlotKind {
            name: "belt".into(),
            slots: 1,
            tags: vec![],
            order: 0,
        })?;
        assert!(movement::get_movement("nobody").is_none());
        assert!(movement::set_velocity("nobody", (0.0, 0.5, 0.0)).is_err());
        Ok((
            Self {
                slot: "belt".into(),
                keys: HashMap::new(),
            },
            Registration::new().on_tick(),
        ))
    }
    fn tick(&mut self, _tick: u64) {
        for player in players::online() {
            let _ = wearables::equip(&player.id, &self.slot, 0, "minecraft:diamond", 1);
            let Some(now) = movement::get_movement(&player.id) else {
                continue;
            };
            let old = self.keys.entry(player.id.clone()).or_default();
            if now.on_ground {
                old.ready = true;
            } else if now.jump_key && !old.jump && old.ready && !now.flying {
                old.ready = false;
                let (x, _, z) = now.velocity;
                assert!(movement::set_velocity(&player.id, (x, 5.0, z)).is_err());
                movement::set_velocity(&player.id, (x, 0.5, z)).unwrap();
            }
            if now.sneak_key && !old.sneak {
                players::broadcast(&format!("{} sneaks", player.name));
            }
            (old.jump, old.sneak) = (now.jump_key, now.sneak_key);
        }
    }
}

horizon_mod_sdk::export_wearables_mod!(Fixture);
