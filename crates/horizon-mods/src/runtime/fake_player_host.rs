//! API 49: a machine's fake player. A mod's own block entity uses a stack
//! from its container on a block, or breaks one with a tool from it, on the
//! server's thread through the machine bridge (`ServerRequest::FakePlayer`).
use super::*;
use server_bindings::horizon::mods::{block_entities::BlockEntityPos, fake_player};

pub use fake_player::BlockFace as FakeFace;
use fake_player::BlockFace;
pub const API49_FAKE_USES: usize = 16;
/// How far, on each axis, a machine's fake player reaches.
pub const FAKE_PLAYER_REACH: i32 = 4;

#[derive(Clone, Debug, PartialEq)]
pub enum FakePlayerAction {
    Use { slot: u32, face: BlockFace },
    Break { tool_slot: Option<u32> },
}
/// The game rechecks the machine's owner, the slots and both blocks.
#[derive(Clone, Debug, PartialEq)]
pub struct FakePlayerRequest {
    pub mod_id: String,
    pub dimension: String,
    pub machine: BlockChangePos,
    pub pos: BlockChangePos,
    pub action: FakePlayerAction,
}

/// The checks that need no world: reach and slot bounds.
pub fn validate_fake_player(
    machine: BlockChangePos,
    pos: BlockChangePos,
    action: &FakePlayerAction,
) -> Result<(), String> {
    let reach = |a: i32, b: i32| (i64::from(a) - i64::from(b)).abs() <= FAKE_PLAYER_REACH.into();
    if machine == pos
        || !(reach(machine.x, pos.x) && reach(machine.y, pos.y) && reach(machine.z, pos.z))
    {
        return Err("target must be another block within 4 blocks of the machine".into());
    }
    match action {
        FakePlayerAction::Use { slot, .. }
        | FakePlayerAction::Break {
            tool_slot: Some(slot),
        } if *slot > 255 => Err("slot out of range".into()),
        _ => Ok(()),
    }
}

impl State {
    fn fake_player(
        &mut self,
        dimension: String,
        machine: BlockEntityPos,
        pos: BlockEntityPos,
        action: FakePlayerAction,
    ) -> Result<bool, String> {
        if !self.server {
            return Err("server only".into());
        }
        let at = |p: BlockEntityPos| BlockChangePos {
            x: p.x,
            y: p.y,
            z: p.z,
        };
        let (machine, pos) = (at(machine), at(pos));
        validate_fake_player(machine, pos, &action)?;
        let allowed = match action {
            FakePlayerAction::Use { .. } => channel_host::allowance(
                &mut self.machines.fake_use_budget,
                self.snapshot.tick,
                API49_FAKE_USES,
            ),
            // The same budget as `world.destroy-block`.
            FakePlayerAction::Break { .. } => {
                channel_host::allowance(&mut self.machines.destroy_budget, self.snapshot.tick, 64)
            }
        };
        if !allowed {
            return Err(match action {
                FakePlayerAction::Use { .. } => "at most 16 fake player uses per mod per tick",
                FakePlayerAction::Break { .. } => "at most 64 destroy requests per mod per tick",
            }
            .into());
        }
        self.block_entity_image(&dimension, machine)?
            .ok_or("no block entity attached by this mod at the machine")?;
        self.machine_position(&dimension, pos)?;
        match self.server_request(ServerRequest::FakePlayer(FakePlayerRequest {
            mod_id: self.id.clone(),
            dimension,
            machine,
            pos,
            action,
        }))? {
            ServerReply::FakePlayer(used) => Ok(used),
            _ => Err("unexpected machine reply".into()),
        }
    }
}

impl fake_player::Host for State {
    fn use_item_as(
        &mut self,
        dimension: String,
        machine: BlockEntityPos,
        slot: u32,
        pos: BlockEntityPos,
        face: BlockFace,
    ) -> Result<bool, String> {
        self.fake_player(
            dimension,
            machine,
            pos,
            FakePlayerAction::Use { slot, face },
        )
    }
    fn break_with(
        &mut self,
        dimension: String,
        machine: BlockEntityPos,
        tool_slot: Option<u32>,
        pos: BlockEntityPos,
    ) -> Result<(), String> {
        self.fake_player(
            dimension,
            machine,
            pos,
            FakePlayerAction::Break { tool_slot },
        )
        .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn api49_fake_player_reach_and_slots() {
        let p = |x, y, z| BlockChangePos { x, y, z };
        let at = p(0, 64, 0);
        let use_ = FakePlayerAction::Use {
            slot: 0,
            face: BlockFace::Up,
        };
        assert!(validate_fake_player(at, p(4, 60, -4), &use_).is_ok());
        assert!(validate_fake_player(at, at, &use_).is_err());
        assert!(validate_fake_player(at, p(5, 64, 0), &use_).is_err());
        assert!(validate_fake_player(p(i32::MIN, 0, 0), p(i32::MAX, 0, 0), &use_).is_err());
        let slot = |slot| FakePlayerAction::Use {
            slot,
            face: BlockFace::Down,
        };
        assert!(validate_fake_player(at, p(1, 64, 0), &slot(255)).is_ok());
        assert!(validate_fake_player(at, p(1, 64, 0), &slot(256)).is_err());
        let tool = |tool_slot| FakePlayerAction::Break { tool_slot };
        assert!(validate_fake_player(at, p(1, 64, 0), &tool(None)).is_ok());
        assert!(validate_fake_player(at, p(1, 64, 0), &tool(Some(256))).is_err());
        // Without a server nothing is asked; the caps count only on a server.
        let mut state = super::super::entity_tests::state();
        let be = |x| BlockEntityPos { x, y: 64, z: 0 };
        assert_eq!(
            fake_player::Host::use_item_as(
                &mut state,
                "minecraft:overworld".into(),
                be(0),
                0,
                be(1),
                BlockFace::Up
            )
            .unwrap_err(),
            "server only"
        );
        state.server = true;
        for _ in 0..API49_FAKE_USES {
            assert!(
                state
                    .fake_player("minecraft:overworld".into(), be(0), be(1), slot(0))
                    .is_err_and(|e| !e.starts_with("at most 16"))
            );
        }
        assert_eq!(
            state
                .fake_player("minecraft:overworld".into(), be(0), be(1), slot(0))
                .unwrap_err(),
            "at most 16 fake player uses per mod per tick"
        );
        // Breaks draw on the destroy budget, not the use budget.
        assert!(
            state
                .fake_player("minecraft:overworld".into(), be(0), be(1), tool(None))
                .is_err_and(|e| !e.starts_with("at most"))
        );
    }
}
