use super::*;
use horizon_core::random::LegacyRandom;
use horizon_world::loot::{EntityLootParams, LootData, LootEntity, PackOverlay};
use serde_json::{Value, json};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn content_mod(dir: &Path, id: &str, files: &[(&str, Vec<u8>)]) -> ContentMod {
    let toml = format!(
        "id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0\"\napi = \"0.2\"\ncapabilities = [\"registries\"]\n"
    );
    for (name, bytes) in files
        .iter()
        .map(|(n, b)| (*n, b.as_slice()))
        .chain([("horizon-mod.toml", toml.as_bytes())])
    {
        let path = dir.join(id).join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let package = horizon_mods::Package::read(&dir.join(id)).unwrap();
    ContentMod {
        id: id.into(),
        content: Content::read(&dir.join(id), &package.manifest).unwrap(),
    }
}

fn one(item: &str) -> Vec<u8> {
    let entry = json!({"type": "minecraft:item", "name": item});
    json!({"pools": [{"rolls": 1, "entries": [entry]}]})
        .to_string()
        .into_bytes()
}

fn modifier(kind: &str, target: &str, table: &str, conditions: Value) -> Vec<u8> {
    let mut all = vec![json!({"condition": "neoforge:loot_table_id", "loot_table_id": target})];
    all.extend(conditions.as_array().unwrap().iter().cloned());
    json!({"type": kind, "conditions": all, "table": table})
        .to_string()
        .into_bytes()
}

/// A mod's loot modifiers change the game's chest, mob and archaeology tables
/// in both loot engines; what cannot be read is skipped with a warning.
#[test]
#[ignore = "requires prepared resources in HORIZON_TEST_RESOURCES"]
fn loot_modifiers_add_to_and_replace_vanilla_tables() {
    let base = PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let scratch =
        Scratch(std::env::temp_dir().join(format!("horizon-loot-mod-{}", std::process::id())));
    let (add, replace) = ("neoforge:add_table", "horizon:replace_with_table");
    let well = "minecraft:archaeology/desert_well";
    let file = |name: &str| format!("data/relics/loot_modifiers/inject/{name}.json");
    let files = [
        (
            "data/relics/loot_table/chest.json".to_owned(),
            one("minecraft:elytra"),
        ),
        (
            "data/relics/loot_table/beef.json".to_owned(),
            one("minecraft:beacon"),
        ),
        (
            "data/relics/loot_table/first.json".to_owned(),
            one("minecraft:trident"),
        ),
        (
            "data/relics/loot_table/second.json".to_owned(),
            one("minecraft:mace"),
        ),
        (
            file("dungeon"),
            modifier(
                add,
                "minecraft:chests/simple_dungeon",
                "relics:chest",
                json!([]),
            ),
        ),
        (
            file("never"),
            modifier(
                add,
                "minecraft:chests/simple_dungeon",
                "relics:beef",
                json!([{"condition": "minecraft:random_chance", "chance": 0.0}]),
            ),
        ),
        (
            file("cow"),
            modifier(
                add,
                "minecraft:entities/cow",
                "relics:beef",
                json!([{"condition": "minecraft:killed_by_player"}]),
            ),
        ),
        // Two replacements of one table: the original is inline twice over.
        (
            file("well_a"),
            modifier(
                replace,
                well,
                "relics:first",
                json!([{"condition": "minecraft:random_chance", "chance": 0.3}]),
            ),
        ),
        (
            file("well_b"),
            modifier(
                replace,
                well,
                "relics:second",
                json!([{"condition": "minecraft:random_chance", "chance": 0.3}]),
            ),
        ),
        (
            file("foreign"),
            modifier(
                add,
                well,
                "relics:first",
                json!([{"condition": "relics:config"}]),
            ),
        ),
        (
            file("gone"),
            modifier(add, "minecraft:nope", "relics:first", json!([])),
        ),
        (
            file("custom"),
            modifier("relics:smelt", well, "relics:first", json!([])),
        ),
    ];
    let files: Vec<(&str, Vec<u8>)> = files.iter().map(|(n, b)| (&**n, b.clone())).collect();
    let mods = [content_mod(&scratch.0, "relics", &files)];
    let root = scratch.0.join("root");
    let warnings = build(&base, &mods, &root).unwrap();
    for name in ["foreign", "gone", "custom"] {
        assert_eq!(
            warnings
                .iter()
                .filter(|w| w.contains(&file(name)) && w.contains("skipped"))
                .count(),
            1,
            "{name}: {warnings:?}"
        );
    }
    assert_eq!(warnings.len(), 3, "{warnings:?}");

    let data = LootData::load(&root, &PackOverlay::NONE).unwrap();
    let assets = crate::assets::Assets::load(&root).unwrap();
    let facts = crate::blocks::BlockFacts::load(&root, assets.registry).unwrap();
    let items =
        crate::items::Items::load(&root, assets.registry, &facts, &PackOverlay::NONE).unwrap();
    let count = |list: &[String], item: &str| list.iter().filter(|i| *i == item).count();
    // Both engines' rolls of a table.
    let rolls = |table: &str, seed: i64, killed: bool| -> [Vec<String>; 2] {
        let mut random = LegacyRandom::new(seed);
        let b = items.loot_table(table, killed, None, &mut random);
        let a = if table.contains("entities/") {
            let who = |kind: &str| LootEntity {
                kind: kind.into(),
                living: true,
                ..LootEntity::default()
            };
            let params = EntityLootParams {
                this: who("minecraft:cow"),
                damage: None,
                player: killed.then(|| who("minecraft:player")),
                luck: 0.0,
            };
            data.roll_entity(table, &mut LegacyRandom::new(seed), &params)
        } else {
            data.roll_split(table, &mut LegacyRandom::new(seed))
        };
        [
            a.into_iter().map(|s| s.item).collect(),
            b.into_iter().map(|s| s.item.to_string()).collect(),
        ]
    };
    let mut wells = [[0usize; 3]; 2];
    for seed in 0..200i64 {
        // Neighbouring small seeds all draw nearly the same first float.
        let seed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15u64 as i64);
        for list in rolls("minecraft:chests/simple_dungeon", seed, false) {
            assert_eq!(count(&list, "minecraft:elytra"), 1);
            assert_eq!(count(&list, "minecraft:beacon"), 0);
            assert!(list.len() > 1, "vanilla's loot stays");
        }
        for (killed, want) in [(true, 1), (false, 0)] {
            for list in rolls("minecraft:entities/cow", seed, killed) {
                assert_eq!(count(&list, "minecraft:beacon"), want);
            }
        }
        for (engine, list) in rolls(well, seed, false).iter().enumerate() {
            assert_eq!(list.len(), 1, "one stack to brush out: {list:?}");
            let kind = match list[0].as_str() {
                "minecraft:trident" => 0,
                "minecraft:mace" => 1,
                _ => 2,
            };
            wells[engine][kind] += 1;
        }
    }
    for kinds in wells {
        assert!(kinds.iter().all(|n| *n > 20), "{kinds:?}");
    }
    // Tables no modifier names keep their file.
    let zombie = "data/minecraft/loot_table/entities/zombie.json";
    assert_eq!(
        fs::read(root.join(zombie)).unwrap(),
        fs::read(base.join(zombie)).unwrap()
    );
}

/// A mod's campsite: a weighted `minecraft:template` feature with a loot chest
/// or the mod's own mob in it, on cave floors, from data alone.
#[test]
#[ignore = "requires prepared resources in HORIZON_TEST_RESOURCES"]
fn a_template_feature_places_a_mods_chest_and_mob() {
    use crate::streaming::{ChunkGenerator, Proto};
    use horizon_world::nbt::{JavaString, NamedTag, Tag, parse_snbt, write_named};
    use std::io::Write;
    let base = PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let scratch =
        Scratch(std::env::temp_dir().join(format!("horizon-camp-mod-{}", std::process::id())));
    let template = |block: &str, entities: &str| {
        let text = format!(
            "{{size:[I;3,1,3],palette:[{{Name:\"minecraft:campfire\"}},{block}],entities:[{entities}],DataVersion:4790}}"
        );
        let (mut tag, _) = parse_snbt(&text).unwrap();
        let Tag::Compound(root) = &mut tag else {
            panic!()
        };
        // Lists of ints, as the game saves them.
        let ints = |v: [i32; 3]| Tag::List(v.map(Tag::Int).to_vec());
        root.insert("size".into(), ints([3, 1, 3]));
        let block = |state: i32, pos: [i32; 3], nbt: Option<&str>| {
            let mut b = horizon_world::nbt::Compound::default();
            b.insert("state".into(), Tag::Int(state));
            b.insert("pos".into(), ints(pos));
            if let Some(nbt) = nbt {
                b.insert("nbt".into(), parse_snbt(nbt).unwrap().0);
            }
            Tag::Compound(b)
        };
        let mut blocks = vec![block(0, [1, 0, 1], None)];
        if entities.is_empty() {
            blocks.push(block(
                1,
                [1, 0, 0],
                Some("{id:\"minecraft:chest\",LootTable:\"relics:camp\"}"),
            ));
        }
        root.insert("blocks".into(), Tag::List(blocks));
        let named = NamedTag {
            name: JavaString::from(""),
            tag,
        };
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), Default::default());
        gz.write_all(&write_named(&named, Default::default()).unwrap())
            .unwrap();
        gz.finish().unwrap()
    };
    let chest = "{Name:\"minecraft:chest\",Properties:{facing:\"south\"}}";
    let mimic =
        "{pos:[1.5d,0.0d,0.5d],blockPos:[1,0,0],nbt:{id:\"relics:mimic\",PersistenceRequired:1b}}";
    let files = [
        (
            "data/relics/horizon/entity/mimic.json",
            br#"{"template": "minecraft:slime", "width": 0.875, "height": 0.875,
                "persistent": true, "attributes": {"max_health": 60}}"#
                .to_vec(),
        ),
        ("data/relics/loot_table/camp.json", one("minecraft:elytra")),
        ("data/relics/structure/camp_chest.nbt", template(chest, "")),
        (
            "data/relics/structure/camp_mimic.nbt",
            template(chest, mimic),
        ),
        (
            "data/relics/worldgen/configured_feature/camp.json",
            br#"{"type": "minecraft:template", "templates": [
                {"data": {"id": "relics:camp_chest"}, "weight": 1},
                {"data": {"id": "relics:camp_mimic"}, "weight": 1}]}"#
                .to_vec(),
        ),
        (
            "data/relics/worldgen/placed_feature/camp.json",
            br#"{"feature": "relics:camp", "placement": [
                {"type": "minecraft:count", "count": 24}, {"type": "minecraft:in_square"},
                {"type": "minecraft:height_range", "height": {"type": "minecraft:uniform",
                    "min_inclusive": {"absolute": -56}, "max_inclusive": {"absolute": 40}}},
                {"type": "minecraft:environment_scan", "direction_of_search": "down",
                    "max_steps": 8, "target_condition": {"type": "minecraft:solid"},
                    "allowed_search_condition": {"type": "minecraft:matching_block_tag",
                        "tag": "minecraft:air"}},
                {"type": "minecraft:offset", "x": 0, "y": 1, "z": 0},
                {"type": "minecraft:biome"}]}"#
                .to_vec(),
        ),
        (
            "data/relics/neoforge/biome_modifier/camp.json",
            br##"{"type": "neoforge:add_features", "biomes": "#minecraft:is_overworld",
                "features": "relics:camp", "step": "underground_structures"}"##
                .to_vec(),
        ),
    ];
    let mods = [content_mod(&scratch.0, "relics", &files)];
    let root = resource_root(&base, &mods, &scratch.0.join("cache")).unwrap();
    let assets = crate::assets::Assets::load(&root).unwrap();
    let biomes = crate::biome::Biomes::load(&root).unwrap();
    let terrain = crate::vanillagen::VanillaTerrain::new(
        &root.join("worldgen"),
        assets.registry,
        &biomes,
        1234,
    )
    .unwrap();
    let mut worker = terrain.worker();
    let (mut chests, mut mimics) = (0, 0);
    // How a string's UTF-16 units print.
    let units = |s: &str| format!("{:?}", s.encode_utf16().collect::<Vec<_>>());
    for at in 0..4 {
        let mut region: [Proto; 9] = std::array::from_fn(|i| {
            terrain.proto(&mut worker, at * 3 + i as i32 % 3 - 1, i as i32 / 3 - 1)
        });
        terrain.decorate(&mut worker, &mut region);
        for proto in &region {
            let saved = terrain.saved_proto(proto).unwrap();
            let text = |tags: &[Tag], what: &str| {
                tags.iter()
                    .filter(|t| format!("{t:?}").contains(&units(what)))
                    .count()
            };
            chests += text(&saved.block_entities, "relics:camp");
            mimics += text(&saved.entities, "relics:mimic");
        }
    }
    assert!(chests > 0 && mimics > 0, "{chests} chests, {mimics} mimics");
}
