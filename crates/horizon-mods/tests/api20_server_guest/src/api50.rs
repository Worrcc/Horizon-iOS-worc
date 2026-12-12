//! One sandbox command per API 50 area. The host test's registries have the
//! table `minecraft:chests/a` and items `minecraft:diamond` (64) and
//! `minecraft:saddle` (1); its snapshot has mob 7 with max_health 20 and one
//! modifier of this mod (`m0`) and one of another mod.
use horizon_mod_sdk::server::{
    Args, entity_attributes as ea,
    loot_tables::{self as lt, LootAddition, LootEdit},
};
const TABLE: &str = "minecraft:chests/a";
fn edit(item: &str, count: u32, chance: f32) -> LootEdit {
    LootEdit {
        remove: vec!["minecraft:bone".into()],
        add: vec![LootAddition {
            item: item.into(),
            count,
            chance,
        }],
    }
}
fn modifier(attribute: &str, id: &str, amount: f64) -> ea::AttributeModifier {
    ea::AttributeModifier {
        attribute: attribute.into(),
        id: id.into(),
        amount,
        operation: ea::Operation::AddMultipliedBase,
    }
}
pub fn run(args: &Args) -> Result<Option<String>, String> {
    match args.text().trim() {
        "loot" => {
            assert!(lt::set_table_edit("minecraft:chests/nope", None).is_err());
            assert!(lt::set_table_edit(TABLE, Some(&edit("minecraft:nope", 1, 1.0))).is_err());
            assert!(lt::set_table_edit(TABLE, Some(&edit("minecraft:saddle", 2, 1.0))).is_err());
            assert!(lt::set_table_edit(TABLE, Some(&edit("minecraft:diamond", 1, 2.0))).is_err());
            lt::set_table_edit(TABLE, Some(&edit("minecraft:diamond", 3, 0.5)))?;
        }
        "loot-clear" => lt::set_table_edit(TABLE, None)?,
        "loot-cap" => {
            let mut ok = 0;
            while lt::set_table_edit(TABLE, None).is_ok() {
                ok += 1;
                assert!(ok <= 64);
            }
            assert_eq!(ok, 64);
        }
        "attributes" => {
            assert_eq!(ea::value(7, "max_health")?, 20.0);
            assert!(ea::value(7, "armor").is_err());
            assert!(ea::value(8, "max_health").is_err());
            let own = ea::modifiers(7)?;
            assert_eq!(own.len(), 1);
            assert_eq!(own[0].id, "m0");
            ea::add_modifier(7, &modifier("max_health", "boost", 0.5))?;
            assert!(ea::add_modifier(7, &modifier("armor", "x", 1.0)).is_err());
            assert!(ea::add_modifier(7, &modifier("max_health", "Bad", 1.0)).is_err());
            assert!(ea::add_modifier(7, &modifier("max_health", "x", f64::INFINITY)).is_err());
            assert!(ea::add_modifier(8, &modifier("max_health", "x", 1.0)).is_err());
            ea::remove_modifier(7, "max_health", "m0")?;
        }
        "trap" => panic!("api50 trap"),
        _ => return Err("unknown mode".into()),
    }
    Ok(Some("api50 ok".into()))
}
