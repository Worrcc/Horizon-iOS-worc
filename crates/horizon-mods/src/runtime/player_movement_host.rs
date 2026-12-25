//! API 123: a server player's keys, ground state and velocity
//! (`server-player-movement`, capability `players`).
use super::{EntityOrder, EntityPoint, Output, State, check_order};
use wasmtime::component::{HasSelf, Linker};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "server-player-movement-host",
    });
}
use bindings::horizon::mods::server_player_movement as wit;
pub use wit::Movement as PlayerMovement;

impl wit::Host for State {
    fn get_movement(&mut self, player: String) -> Option<PlayerMovement> {
        (self.snapshot.player_movements.iter())
            .find(|(id, _)| *id == player)
            .map(|(_, movement)| *movement)
    }
    fn set_velocity(&mut self, player: String, velocity: (f64, f64, f64)) -> Result<(), String> {
        if !self.snapshot.players.iter().any(|p| p.id == player) {
            return Err("no such player is online".into());
        }
        let (x, y, z) = velocity;
        let velocity = EntityPoint { x, y, z };
        check_order(&EntityOrder::Push(velocity))?;
        self.out.push(Output::PlayerVelocity { player, velocity });
        Ok(())
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    wit::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}
