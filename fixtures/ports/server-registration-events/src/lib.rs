use horizon_mod_sdk::server::server_registration_events as reg;
use horizon_mod_sdk::server::server_registration_events::{
    BlockEntityBlock, CauldronInteraction, ContextKind, CreativeTabContent, DefaultDataComponent,
    GameTest, Heightmap, LootContextParam, PackFinder, PoiType, RecipeProperty, RegistrationKind,
    SpawnPlacement, StructureConversion, ValueKind,
};
use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod, players};

struct Registration92;

impl ServerMod for Registration92 {
    fn init() -> Result<(Self, Registration), String> {
        let mut count;
        count = reg::register_game_test(&GameTest {
            id: "registration92:game_test".into(),
            structure: "minecraft:village_plains".into(),
            max_ticks: 200,
            required_successes: 3,
        })?;
        assert_eq!(count, 1);
        count = reg::register_loot_context_param(&LootContextParam {
            id: "registration92:loot_param".into(),
            kind: ContextKind::Number,
        })?;
        assert_eq!(count, 2);
        count = reg::register_recipe_property(&RecipeProperty {
            id: "registration92:recipe_property".into(),
            value_kind: ValueKind::Flag,
        })?;
        assert_eq!(count, 3);
        count = reg::register_cauldron_interaction(&CauldronInteraction {
            id: "registration92:cauldron".into(),
            cauldron: "minecraft:cauldron".into(),
            item: "minecraft:glass_bottle".into(),
            output: "minecraft:potion".into(),
        })?;
        assert_eq!(count, 4);
        count = reg::register_spawn_placement(&SpawnPlacement {
            id: "registration92:spawn".into(),
            entity: "minecraft:cow".into(),
            block: "minecraft:grass_block".into(),
            heightmap: Heightmap::MotionBlocking,
        })?;
        assert_eq!(count, 5);
        count = reg::register_poi_type(&PoiType {
            id: "registration92:poi".into(),
            block: "minecraft:composter".into(),
            ticket_count: 4,
            search_radius: 16,
        })?;
        assert_eq!(count, 6);
        count = reg::register_structure_conversion(&StructureConversion {
            id: "registration92:conversion".into(),
            source: "minecraft:village_plains".into(),
            target: "minecraft:village_desert".into(),
        })?;
        assert_eq!(count, 7);
        count = reg::add_creative_tab_contents(&CreativeTabContent {
            id: "registration92:creative".into(),
            tab: "minecraft:building_blocks".into(),
            item: "minecraft:stone".into(),
            position: 7,
        })?;
        assert_eq!(count, 8);
        count = reg::register_pack_finder(&PackFinder {
            id: "registration92:pack".into(),
            pack: "registration92:default_pack".into(),
            priority: 5,
            required: false,
        })?;
        assert_eq!(count, 9);
        count = reg::set_default_data_component(&DefaultDataComponent {
            id: "registration92:component".into(),
            item: "minecraft:stone".into(),
            component: "minecraft:custom_name".into(),
            value: "{\"text\":\"registered\"}".into(),
        })?;
        assert_eq!(count, 10);
        count = reg::register_block_entity_block(&BlockEntityBlock {
            id: "registration92:block_entity".into(),
            block: "registration92:registered_block".into(),
            entity_type: "registration92:registered_entity".into(),
            ticking: true,
        })?;
        assert_eq!(count, 11);
        Ok((Self, Registration::new().command("reg92")))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        match args.text().trim() {
            "modify" => {
                let count = reg::register_game_test(&GameTest {
                    id: "registration92:game_test".into(),
                    structure: "minecraft:village_snowy".into(),
                    max_ticks: 500,
                    required_successes: 5,
                })?;
                if count != 11 {
                    return Err(format!("replace changed count to {count}"));
                }
                let foreign = reg::register_poi_type(&PoiType {
                    id: "minecraft:poi".into(),
                    block: "minecraft:composter".into(),
                    ticket_count: 4,
                    search_radius: 16,
                })
                .unwrap_err();
                if !foreign.contains("own namespace") {
                    return Err(foreign);
                }
                let bad = reg::register_poi_type(&PoiType {
                    id: "registration92:poi_bad".into(),
                    block: "minecraft:composter".into(),
                    ticket_count: 4,
                    search_radius: 0,
                })
                .unwrap_err();
                if !bad.contains("search-radius") {
                    return Err(bad);
                }
                let locked = reg::unregister(RegistrationKind::PoiType, "not-an-id").unwrap_err();
                if !locked.contains("resource ids") {
                    return Err(locked);
                }
                players::broadcast("reg92 modified");
                Ok(Some("modified ok".into()))
            }
            "remove" => {
                if !reg::unregister(RegistrationKind::GameTest, "registration92:game_test")? {
                    return Err("game test was not registered".into());
                }
                if reg::unregister(RegistrationKind::GameTest, "registration92:game_test")? {
                    return Err("game test removed twice".into());
                }
                let removed = reg::clear()?;
                if removed != 10 {
                    return Err(format!("clear removed {removed}, expected 10"));
                }
                players::broadcast("reg92 cleared");
                Ok(Some(format!("removed {removed}")))
            }
            "budget" => {
                for _ in 0..64 {
                    if reg::register_poi_type(&PoiType {
                        id: "invalid".into(),
                        block: "minecraft:composter".into(),
                        ticket_count: 4,
                        search_radius: 16,
                    })
                    .is_ok()
                    {
                        return Err("invalid registration accepted".into());
                    }
                }
                let err = reg::clear().unwrap_err();
                if !err.contains("64") {
                    return Err(err);
                }
                players::broadcast("reg92 budget");
                Ok(Some("budget ok".into()))
            }
            "trap" => {
                let count = reg::register_pack_finder(&PackFinder {
                    id: "registration92:pack_trap".into(),
                    pack: "registration92:trap_pack".into(),
                    priority: 9,
                    required: true,
                })?;
                if count != 12 {
                    return Err(format!("trap count {count}"));
                }
                players::broadcast("reg92 trapped output");
                panic!("registration fixture trap");
            }
            _ => Err("unknown command".into()),
        }
    }
}

horizon_mod_sdk::export_server_mod!(Registration92);
