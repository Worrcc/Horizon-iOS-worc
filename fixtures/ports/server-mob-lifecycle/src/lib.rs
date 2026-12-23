use horizon_mod_sdk::{
    server::{Registration, ServerMod, players},
    server_mob_lifecycle,
};

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

type Pos = (i32, i32, i32);
type Fpos = (f64, f64, f64);

impl server_mob_lifecycle::Guest for Fixture {
    fn conversion(entity: u32, source: String, target: String) -> bool {
        players::broadcast(&format!("convert {entity} {source} -> {target}"));
        if source == "trap" {
            core::arch::wasm32::unreachable();
        }
        source == "minecraft:zombie" && target == "minecraft:drowned"
    }

    fn split(entity: u32, kind: String, size: i32, child_size: i32, count: u32) -> Option<u32> {
        players::broadcast(&format!(
            "split {entity} {kind} {size} {child_size} {count}"
        ));
        match count {
            2 => Some(3),
            99 => Some(99),
            77 => Some(0),
            _ => None,
        }
    }

    fn despawn(entity: u32, kind: String) -> bool {
        entity == 7 && kind == "minecraft:cow"
    }

    fn spawn_cluster_size(kind: String, _pos: Pos, proposed: u32) -> Option<u32> {
        match (kind.as_str(), proposed) {
            ("minecraft:bat", 4) => Some(6),
            ("minecraft:bat", 99) => Some(100),
            _ => None,
        }
    }

    fn baby_spawn(parent: u32, partner: u32, player: String, kind: String) -> bool {
        parent == 10 && partner == 11 && player.is_empty() && kind == "minecraft:mule"
    }

    fn animal_tame(player: String, entity: u32, kind: String, item: String) -> bool {
        player == "Alex" && entity == 12 && kind == "minecraft:wolf" && item == "minecraft:bone"
    }

    fn enderman_anger(entity: u32, player: String) -> bool {
        entity == 13 && player == "Steve"
    }

    fn armor_hurt(
        entity: u32,
        kind: String,
        slot: String,
        item: String,
        damage: i32,
    ) -> Option<i32> {
        (entity == 14
            && kind == "minecraft:zombie"
            && slot == "chest"
            && item == "minecraft:iron_chestplate")
            .then_some(damage - 1)
            .filter(|damage| *damage >= 0)
    }

    fn equipment_drop_chance(
        entity: u32,
        kind: String,
        slot: String,
        item: String,
        chance: f32,
    ) -> Option<f32> {
        if entity == 15
            && kind == "minecraft:zombie"
            && slot == "mainhand"
            && item == "minecraft:iron_sword"
        {
            if chance == -1.0 {
                Some(3.0)
            } else {
                Some(chance + 0.5)
            }
        } else {
            None
        }
    }

    fn village_siege(dimension: String, player: String, _pos: Fpos) -> bool {
        dimension == "minecraft:overworld" && player == "Alex"
    }

    fn custom_spawners(kind: String, _pos: Pos, count: i32) -> Option<i32> {
        match (kind.as_str(), count) {
            ("minecraft:zombie", 3) => Some(count + 1),
            ("minecraft:zombie", 99) => Some(100),
            _ => None,
        }
    }

    fn mob_griefing(entity: u32, kind: String, _pos: Pos, action: String) -> bool {
        entity == 16 && kind == "minecraft:zombie" && action == "break"
    }

    fn invulnerability_check(entity: u32, kind: String, source: String, amount: f32) -> bool {
        entity == 17 && kind == "minecraft:zombie" && source == "minecraft:fall" && amount > 0.0
    }

    fn item_expire(entity: u32, item: String, count: u32, extra_life: i32) -> Option<i32> {
        (entity == 18 && item == "minecraft:stone" && count == 2).then_some(extra_life + 100)
    }
}

horizon_mod_sdk::export_server_mod!(Fixture);
server_mob_lifecycle::export!(Fixture);
