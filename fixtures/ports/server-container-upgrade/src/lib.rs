//! `server-container-upgrade` (API 124): 17 calls in one command, the last over the budget.
use horizon_mod_sdk::{
    server::{Args, Player, Registration, ServerMod},
    server_container_upgrade::{ContainerPos, upgrade_container},
};

struct Fixture;
impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new().command("upgrade")))
    }
    fn command(
        &mut self,
        player: &Player,
        _name: &str,
        _args: &Args,
    ) -> Result<Option<String>, String> {
        let refused: Vec<String> = (0..17)
            .filter_map(|x| {
                let at = ContainerPos { x, y: 64, z: 0 };
                let to = "ruby:big_chest[facing=north]";
                let (dim, from) = (&player.dimension, "minecraft:chest");
                upgrade_container(&player.id, "ruby:upgrade", dim, at, from, to).err()
            })
            .collect();
        Ok(Some(refused.join("|")))
    }
}
horizon_mod_sdk::export_server_mod!(Fixture);
