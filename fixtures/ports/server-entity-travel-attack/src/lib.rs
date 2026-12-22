use horizon_mod_sdk::server_entity_travel_attack::Guest;
use horizon_mod_sdk::{
    server::{Args, Player, Registration, ServerMod, players},
    server_entity_travel_attack::{
        self, Decision, EntityConfig, ItemPrototype, TravelDecision, VillagerRole,
    },
};

use std::sync::Mutex;

struct Fixture;

/// What the engine tests ask of the callbacks: a family to veto and a
/// dimension to redirect travel to, and the lines heard since `log`.
static VETO: Mutex<String> = Mutex::new(String::new());
static REDIRECT: Mutex<String> = Mutex::new(String::new());
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn vetoed(family: &str) -> bool {
    *VETO.lock().unwrap() == family
}

fn heard(line: String) {
    players::broadcast(&line);
    LOG.lock().unwrap().push(line);
}

fn config(
    attack: bool,
    travel: bool,
    tick_pre: bool,
    tick_post: bool,
    finalize_spawn: bool,
    mob_spawn: bool,
    block_entity_tick: bool,
) -> EntityConfig {
    EntityConfig {
        attack,
        travel,
        tick_pre,
        tick_post,
        finalize_spawn,
        mob_spawn,
        block_entity_tick,
    }
}

fn set_subscriptions(config: EntityConfig) {
    server_entity_travel_attack::subscribe(config);
}

fn trap() {
    if cfg!(feature = "trap") {
        players::broadcast("trap output");
        core::arch::wasm32::unreachable();
    }
}

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        let role = VillagerRole {
            id: "server_entity_travel_attack_fixture:farmer_role".into(),
            name: "Fixture Farmer".into(),
            work_block: "minecraft:composter".into(),
            biome: "minecraft:plains".into(),
        };
        let _ = server_entity_travel_attack::register_villager_role(&role);
        let prototype = ItemPrototype {
            id: "server_entity_travel_attack_fixture:ruby_pick".into(),
            item: "minecraft:diamond_pickaxe".into(),
            components: Some(vec![1, 2, 3]),
        };
        let _ = server_entity_travel_attack::register_item_prototype(&prototype);
        set_subscriptions(config(true, true, true, true, true, true, true));
        Ok((Self, Registration::new().command("eta")))
    }
    fn command(&mut self, _: &Player, name: &str, args: &Args) -> Result<Option<String>, String> {
        if name != "eta" {
            return Ok(None);
        }
        let text = args.text();
        if let Some(family) = text.trim().strip_prefix("veto:") {
            *VETO.lock().unwrap() = family.into();
            return Ok(Some("ok".into()));
        }
        if let Some(dimension) = text.trim().strip_prefix("redirect:") {
            *REDIRECT.lock().unwrap() = dimension.into();
            return Ok(Some("ok".into()));
        }
        match text.trim() {
            "log" => {
                let lines = std::mem::take(&mut *LOG.lock().unwrap());
                return Ok(Some(lines.join("|")));
            }
            // A role at a block no vanilla villager works at, and a prototype
            // whose patch is a real one: `{"minecraft:damage": 7}`.
            "register" => {
                server_entity_travel_attack::register_villager_role(&VillagerRole {
                    id: "server_entity_travel_attack_fixture:archer".into(),
                    name: "Fixture Archer".into(),
                    work_block: "minecraft:target".into(),
                    biome: String::new(),
                })?;
                let mut patch = vec![10, 3, 0, 16];
                patch.extend(b"minecraft:damage");
                patch.extend([0, 0, 0, 7, 0]);
                server_entity_travel_attack::register_item_prototype(&ItemPrototype {
                    id: "server_entity_travel_attack_fixture:worn_pick".into(),
                    item: "minecraft:diamond_pickaxe".into(),
                    components: Some(patch),
                })?;
                return Ok(Some("ok".into()));
            }
            _ => {}
        }
        let all = config(true, true, true, true, true, true, true);
        let none = config(false, false, false, false, false, false, false);
        let selected = match text.trim() {
            "none" => none,
            "all" => all,
            "attack" => config(true, false, false, false, false, false, false),
            "travel" => config(false, true, false, false, false, false, false),
            "tick-pre" => config(false, false, true, false, false, false, false),
            "tick-post" => config(false, false, false, true, false, false, false),
            "finalize-spawn" => config(false, false, false, false, true, false, false),
            "mob-spawn" => config(false, false, false, false, false, true, false),
            "block-entity-tick" => config(false, false, false, false, false, false, true),
            _ => return Err("unknown eta subscription".into()),
        };
        set_subscriptions(selected);
        Ok(Some("ok".into()))
    }
}

impl Guest for Fixture {
    fn attack_entity(
        dimension: String,
        attacker: Option<i32>,
        target: i32,
        target_kind: String,
        item: String,
    ) -> Decision {
        trap();
        let attacker = attacker.map_or_else(|| "-".to_owned(), |id| id.to_string());
        heard(format!(
            "eta attack {dimension} {attacker} {target} {target_kind} {item}"
        ));
        if target_kind == "minecraft:trap" {
            core::arch::wasm32::unreachable();
        }
        if target_kind == "minecraft:cancel" || vetoed("attack") {
            Decision::Cancel
        } else {
            Decision::Allow
        }
    }

    fn travel_to_dimension(
        dimension: String,
        entity_id: i32,
        entity_kind: String,
        to: String,
    ) -> TravelDecision {
        trap();
        heard(format!(
            "eta travel {dimension} {entity_id} {entity_kind} {to}"
        ));
        if entity_kind == "minecraft:trap" {
            core::arch::wasm32::unreachable();
        }
        let redirect = REDIRECT.lock().unwrap().clone();
        match entity_kind.as_str() {
            _ if vetoed("travel") => TravelDecision::Cancel,
            _ if !redirect.is_empty() => TravelDecision::Redirect(redirect),
            "minecraft:cancel" => TravelDecision::Cancel,
            "minecraft:redirect" => TravelDecision::Redirect("minecraft:the_end".into()),
            "minecraft:badredirect" => TravelDecision::Redirect("bad:../path".into()),
            _ => TravelDecision::Allow,
        }
    }

    fn entity_tick_pre(dimension: String, entity_id: i32, entity_kind: String) -> Decision {
        trap();
        heard(format!(
            "eta tick-pre {dimension} {entity_id} {entity_kind}"
        ));
        if entity_kind == "minecraft:trap" {
            core::arch::wasm32::unreachable();
        }
        if entity_kind == "minecraft:cancel" || vetoed("tick-pre") {
            Decision::Cancel
        } else {
            Decision::Allow
        }
    }

    fn entity_tick_post(dimension: String, entity_id: i32, entity_kind: String) {
        trap();
        heard(format!(
            "eta tick-post {dimension} {entity_id} {entity_kind}"
        ));
        if entity_kind == "minecraft:trap" {
            core::arch::wasm32::unreachable();
        }
    }

    fn finalize_spawn(
        dimension: String,
        entity_kind: String,
        pos: (f64, f64, f64),
        reason: String,
    ) -> Decision {
        trap();
        heard(format!(
            "eta finalize-spawn {dimension} {entity_kind} {},{},{} {reason}",
            pos.0, pos.1, pos.2
        ));
        if reason == "trap" || entity_kind == "minecraft:trap" {
            core::arch::wasm32::unreachable();
        }
        if entity_kind == "minecraft:cancel" || vetoed("finalize-spawn") {
            Decision::Cancel
        } else {
            Decision::Allow
        }
    }

    fn mob_spawn(
        dimension: String,
        entity_kind: String,
        pos: (f64, f64, f64),
        reason: String,
    ) -> Decision {
        trap();
        heard(format!(
            "eta mob-spawn {dimension} {entity_kind} {},{},{} {reason}",
            pos.0, pos.1, pos.2
        ));
        if reason == "trap" || entity_kind == "minecraft:trap" {
            core::arch::wasm32::unreachable();
        }
        if entity_kind == "minecraft:cancel" || vetoed("mob-spawn") {
            Decision::Cancel
        } else {
            Decision::Allow
        }
    }

    fn block_entity_tick(dimension: String, x: i32, y: i32, z: i32, block: String) -> Decision {
        trap();
        heard(format!(
            "eta block-entity-tick {dimension} {x} {y} {z} {block}"
        ));
        if block == "minecraft:trap" {
            core::arch::wasm32::unreachable();
        }
        if block == "minecraft:cancel" || vetoed("block-entity-tick") {
            Decision::Cancel
        } else {
            Decision::Allow
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture);
#[cfg(target_arch = "wasm32")]
server_entity_travel_attack::export!(Fixture);
