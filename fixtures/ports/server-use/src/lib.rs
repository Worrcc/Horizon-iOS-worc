use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod, players};
use horizon_mod_sdk::server_use::{self, Decision, UseContext};

struct Fixture;

fn trap() -> bool {
    cfg!(feature = "trap")
}

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        server_use::subscribe(true, true, true);
        Ok((Self, Registration::new().command("su")))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        let text = args.text().trim();
        match text {
            "all" => {
                server_use::subscribe(true, true, true);
                Ok(Some("su all".into()))
            }
            "none" => {
                server_use::subscribe(false, false, false);
                Ok(Some("su none".into()))
            }
            "use" => {
                server_use::subscribe(true, false, false);
                Ok(Some("su use".into()))
            }
            "interact" => {
                server_use::subscribe(false, true, false);
                Ok(Some("su interact".into()))
            }
            "attack" => {
                server_use::subscribe(false, false, true);
                Ok(Some("su attack".into()))
            }
            _ => Err("unknown command".into()),
        }
    }

    fn before_use(
        &mut self,
        player: &str,
        item: &str,
        block: Option<(&str, i32, i32, i32)>,
        entity: Option<i32>,
        ctx: &UseContext,
    ) -> Decision {
        if item == "minecraft:quiet" && !trap() {
            return Decision::Allow;
        }
        if trap() || item == "minecraft:trap" {
            players::broadcast("trap output");
            panic!("before-use trap");
        }
        let block = match block {
            Some((state, x, y, z)) => format!("{state}@{x},{y},{z}"),
            None => "-".into(),
        };
        let entity = entity.map_or("-".into(), |e| e.to_string());
        let hit = ctx
            .hit
            .map_or("-".into(), |(x, y, z)| format!("{x},{y},{z}"));
        players::broadcast(&format!(
            "before-use {player} {item} {block} {entity} {} {} {hit} {}",
            ctx.hand, ctx.sneaking, ctx.face
        ));
        match item {
            "minecraft:cancel" => Decision::Cancel,
            "minecraft:finish" => Decision::Finish,
            _ => Decision::Allow,
        }
    }

    fn after_use(&mut self, player: &str, item: &str, consumed: bool) {
        if trap() || item == "minecraft:trap" {
            players::broadcast("trap output");
            panic!("after-use trap");
        }
        players::broadcast(&format!("after-use {player} {item} {consumed}"));
    }

    fn before_attack(&mut self, player: &str, entity: i32, item: &str) -> Decision {
        if trap() || item == "minecraft:trap" {
            players::broadcast("trap output");
            panic!("before-attack trap");
        }
        players::broadcast(&format!("before-attack {player} {entity} {item}"));
        match item {
            "minecraft:cancel" => Decision::Cancel,
            "minecraft:finish" => Decision::Finish,
            _ => Decision::Allow,
        }
    }

    fn after_interact(&mut self, player: &str, block: (&str, i32, i32, i32), changed: bool) {
        let (state, x, y, z) = block;
        if trap() || state == "minecraft:trap" {
            players::broadcast("trap output");
            panic!("after-interact trap");
        }
        players::broadcast(&format!(
            "after-interact {player} {state}@{x},{y},{z} {changed}"
        ));
    }
}

horizon_mod_sdk::export_server_use_mod!(Fixture);
