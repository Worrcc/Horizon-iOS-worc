//! API 124: a placed container turned into another with its items kept. The game checks and
//! applies it after the hook; this only bounds and queues the call.
use super::*;

const CALLS_PER_TICK: usize = 16;

mod bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "server-container-upgrade-host" });
}
use bindings::horizon::mods::server_container_upgrade as api;

/// A queued `server-container-upgrade.upgrade-container`.
#[derive(Clone, Debug, PartialEq)]
pub struct ContainerUpgrade {
    pub player: String,
    pub item: String,
    pub dimension: String,
    pub pos: BlockChangePos,
    pub from_state: String,
    pub to_state: String,
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    api::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl api::Host for State {
    fn upgrade_container(
        &mut self,
        player: String,
        item: String,
        dimension: String,
        pos: api::ContainerPos,
        from_state: String,
        to_state: String,
    ) -> Result<(), String> {
        if !channel_host::allowance(
            &mut self.machines.container_upgrade_budget,
            self.snapshot.tick,
            CALLS_PER_TICK,
        ) {
            return Err(format!(
                "at most {CALLS_PER_TICK} upgrades per mod per tick"
            ));
        }
        if [&player, &item, &from_state, &to_state]
            .iter()
            .any(|s| s.len() > 1024)
        {
            return Err("an id or state is over 1024 bytes".into());
        }
        let pos = BlockChangePos {
            x: pos.x,
            y: pos.y,
            z: pos.z,
        };
        self.machine_position(&dimension, pos)?;
        self.out.push(Output::ContainerUpgrade(ContainerUpgrade {
            player,
            item,
            dimension,
            pos,
            from_state,
            to_state,
        }));
        Ok(())
    }
}
