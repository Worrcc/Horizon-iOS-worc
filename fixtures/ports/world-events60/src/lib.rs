use horizon_mod_sdk::server::*;

struct Port {
    mode: String,
}
fn config(on: bool) -> WorldEventConfig {
    WorldEventConfig {
        player_logging_in: on,
        player_changed_dimension: on,
        chunk_loaded: on,
        chunk_unloaded: on,
        entity_spawned: on,
        entity_untracked: on,
        living_damage: on,
        living_damaged: on,
        entity_loot: on,
        tnt: on,
        falling_blocks: on,
        projectiles: on,
    }
}
impl Port {
    fn event(&self, family: &str, text: String) {
        assert!(self.mode != format!("trap-{family}"), "fixture trap");
        if self.mode == format!("spin-{family}") {
            loop {
                std::hint::black_box(0);
            }
        }
        players::broadcast(&format!("{family} {text}"));
    }
}
impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        server_hooks::set_world_hooks(config(true));
        Ok((
            Self {
                mode: String::new(),
            },
            Registration::new().command("world60"),
        ))
    }
    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        self.mode = args.text().trim().into();
        let mut hooks = config(self.mode != "off" && self.mode != "families");
        if self.mode == "families" {
            hooks.tnt = true;
            hooks.falling_blocks = true;
            hooks.projectiles = true;
        }
        server_hooks::set_world_hooks(hooks);
        if self.mode == "claim" {
            server_hooks::set_death_drops(true);
        }
        Ok(None)
    }
    fn player_logging_in(&mut self, name: &str, address: &str) -> LoginDecision {
        self.event("login", format!("{name} {address}"));
        if self.mode == "deny" {
            LoginDecision::Deny("fixture denial".into())
        } else if self.mode == "bad-deny" {
            LoginDecision::Deny("\n".into())
        } else {
            LoginDecision::Allow
        }
    }
    fn player_changed_dimension(&mut self, player: &Player, from: &str, to: &str, at: DeathPoint) {
        self.event(
            "dimension",
            format!("{} {from} {to} {} {} {}", player.id, at.x, at.y, at.z),
        );
    }
    fn chunk_loaded(&mut self, dimension: &str, chunk: ChunkCoord, generated: bool) {
        self.event(
            "load",
            format!("{dimension} {} {} {generated}", chunk.x, chunk.z),
        );
    }
    fn chunk_unloaded(&mut self, dimension: &str, chunk: ChunkCoord) {
        self.event("unload", format!("{dimension} {} {}", chunk.x, chunk.z));
    }
    fn entity_spawned(&mut self, dimension: &str, id: i32, kind: &str, loaded: bool) {
        self.event("spawn", format!("{dimension} {id} {kind} {loaded}"));
    }
    fn entity_untracked(&mut self, dimension: &str, id: i32, kind: &str) {
        self.event("untrack", format!("{dimension} {id} {kind}"));
    }
    fn living_damage(
        &mut self,
        dimension: &str,
        id: i32,
        kind: &str,
        attacker: Option<i32>,
        amount: f32,
        source: &str,
    ) -> DamageDecision {
        self.event(
            "before",
            format!("{dimension} {id} {kind} {attacker:?} {amount} {source}"),
        );
        match self.mode.as_str() {
            "cancel" => DamageDecision::Cancel,
            "nan" => DamageDecision::Replace(f32::NAN),
            "infinite" => DamageDecision::Replace(f32::INFINITY),
            "negative" => DamageDecision::Replace(-1.),
            _ => DamageDecision::Replace(amount / 2.),
        }
    }
    fn living_damaged(
        &mut self,
        dimension: &str,
        id: i32,
        kind: &str,
        attacker: Option<i32>,
        amount: f32,
        source: &str,
    ) {
        self.event(
            "after",
            format!("{dimension} {id} {kind} {attacker:?} {amount} {source}"),
        );
    }
    fn entity_loot(
        &mut self,
        dimension: &str,
        id: i32,
        kind: &str,
        drops: &[DeathStack],
    ) -> LootDecision {
        self.event("loot", format!("{dimension} {id} {kind} {}", drops.len()));
        if self.mode == "cancel" {
            return LootDecision::Cancel;
        }
        let mut stack = DeathStack {
            item: "minecraft:diamond".into(),
            count: drops.len() as u32 + 1,
            components: None,
        };
        match self.mode.as_str() {
            "oversized" => stack.components = Some(vec![0; 513]),
            "invalid-count" => stack.count = 100,
            "invalid-id" => stack.item = "bad id".into(),
            "too-many" => {
                return LootDecision::Edit(LootEdit {
                    removed: vec![],
                    appended: vec![stack; 257],
                });
            }
            "overflow" => {
                return LootDecision::Edit(LootEdit {
                    removed: vec![],
                    appended: vec![stack; 256],
                });
            }
            _ => {}
        }
        LootDecision::Edit(LootEdit {
            removed: vec![0, 0, u32::MAX],
            appended: vec![stack],
        })
    }
    fn player_died(&mut self, _: &Player, _: &str, _: DeathPoint, drops: &[DeathStack]) -> bool {
        players::broadcast(&format!(
            "claimed {} {}",
            drops.len(),
            drops.last().unwrap().count
        ));
        true
    }
}
horizon_mod_sdk::export_server_mod!(Port);
