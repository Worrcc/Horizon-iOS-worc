//! `client-render-registry` (API 93): registers every declarative client render
//! category, replaces one entry, checks invalid registrations are refused,
//! clears its entries and traps after registering to prove outputs are dropped.
use horizon_mod_sdk::{Mod, Registration, chat, client_render_registry as rr};

struct Port;

impl Mod for Port {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new().command("rr")))
    }

    fn command(&mut self, _name: &str, args: &str) -> Result<Option<String>, String> {
        match args.trim() {
            "clear" => {
                let removed = rr::clear().unwrap_or(0);
                chat::show(&format!("cleared {removed}"));
            }
            "trap" => {
                rr::register_block_color_handler(
                    "trap_tint",
                    &rr::ColorHandler {
                        target: "client_render_registry93:block/glow".into(),
                        tint_index: 0,
                        color: 0x00FF00,
                        property: None,
                        value: None,
                    },
                )
                .unwrap();
                panic!("registry trap");
            }
            _ => {
                let handler = rr::ColorHandler {
                    target: "client_render_registry93:block/glow".into(),
                    tint_index: 0,
                    color: 0x112233,
                    property: Some("lit".into()),
                    value: Some("true".into()),
                };
                let mut ok = 0u32;
                let mut errs = 0u32;
                let mut count = |r: Result<u32, String>, ok: &mut u32, errs: &mut u32| match r {
                    Ok(_) => *ok += 1,
                    Err(_) => *errs += 1,
                };
                count(
                    rr::register_block_color_handler("tint", &handler),
                    &mut ok,
                    &mut errs,
                );
                // Same name and category modifies the color and keeps its id.
                let first = rr::register_block_color_handler("tint", &handler).unwrap();
                let changed = rr::ColorHandler {
                    color: 0x0000FF,
                    ..handler.clone()
                };
                let same_id = rr::register_block_color_handler("tint", &changed) == Ok(first);
                count(
                    rr::register_item_color_handler(
                        "item_tint",
                        &rr::ColorHandler {
                            target: "client_render_registry93:item/gem".into(),
                            tint_index: 1,
                            color: 0x00FF00,
                            property: None,
                            value: None,
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_item_model(
                        "item_model",
                        &rr::Model {
                            target: "client_render_registry93:item/gem".into(),
                            model: "client_render_registry93:item/gem_model".into(),
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_block_model(
                        "block_model",
                        &rr::Model {
                            target: "client_render_registry93:block/glow".into(),
                            model: "minecraft:block/stone".into(),
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_fluid_model(
                        "fluid_model",
                        &rr::Model {
                            target: "client_render_registry93:fluid/glow".into(),
                            model: "client_render_registry93:block/glow".into(),
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_special_model_renderer(
                        "chest_special",
                        &rr::SpecialRenderer {
                            target: "client_render_registry93:block/glow".into(),
                            kind: rr::SpecialRendererKind::Chest,
                            texture: Some("minecraft:textures/entity/chest/normal".into()),
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_texture_atlas(
                        "blocks_atlas",
                        &rr::TextureAtlas {
                            id: "client_render_registry93:blocks".into(),
                            sprites: vec![
                                "minecraft:block/stone".into(),
                                "client_render_registry93:block/glow".into(),
                            ],
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                let base_source = rr::SpriteSource {
                    atlas: "client_render_registry93:blocks".into(),
                    kind: rr::SpriteSourceKind::Directory,
                    source: Some("block".into()),
                    sprite: None,
                    prefix: Some("block/".into()),
                    pattern: None,
                    separator: None,
                    textures: vec![],
                    permutations: vec![],
                    regions: vec![],
                };
                count(
                    rr::register_sprite_source("dir", &base_source),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_sprite_source(
                        "single",
                        &rr::SpriteSource {
                            kind: rr::SpriteSourceKind::Single,
                            source: Some("minecraft:block/stone".into()),
                            sprite: Some("client_render_registry93:block/stone_alias".into()),
                            prefix: None,
                            ..base_source.clone()
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_sprite_source(
                        "filter",
                        &rr::SpriteSource {
                            kind: rr::SpriteSourceKind::Filter,
                            source: None,
                            prefix: None,
                            pattern: Some("minecraft:block/*".into()),
                            ..base_source.clone()
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_sprite_source(
                        "unstitch",
                        &rr::SpriteSource {
                            kind: rr::SpriteSourceKind::Unstitch,
                            source: Some("minecraft:textures/atlas/blocks".into()),
                            prefix: None,
                            regions: vec![rr::SpriteRegion {
                                sprite: "client_render_registry93:block/part".into(),
                                x: 0.0,
                                y: 0.0,
                                width: 16.0,
                                height: 16.0,
                                divisor_x: 16.0,
                                divisor_y: 16.0,
                            }],
                            ..base_source.clone()
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_sprite_source(
                        "paletted",
                        &rr::SpriteSource {
                            kind: rr::SpriteSourceKind::PalettedPermutations,
                            source: Some("client_render_registry93:palette/key".into()),
                            prefix: None,
                            separator: Some("_".into()),
                            textures: vec!["minecraft:block/stone".into()],
                            permutations: vec![rr::SpritePermutation {
                                key: "ruby".into(),
                                palette: "client_render_registry93:palette/ruby".into(),
                            }],
                            ..base_source.clone()
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_render_pipeline(
                        "cutout_pipeline",
                        rr::RenderPipeline {
                            program: rr::PipelineProgram::Cutout,
                            blend: rr::PipelineBlend::Cutout,
                            depth_test: true,
                            depth_write: true,
                            cull: true,
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_particle_group(
                        "spark_group",
                        &rr::ParticleGroup {
                            sprite_set: "client_render_registry93:spark".into(),
                            max: 512,
                            blend: rr::ParticleBlend::Translucent,
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_item_model_property(
                        "charged",
                        &rr::ItemModelProperty {
                            property: "client_render_registry93:charged".into(),
                            item: "client_render_registry93:item/gem".into(),
                            kind: rr::PropertyKind::Boolean,
                            threshold: None,
                            fallback: Some("client_render_registry93:item/gem_off".into()),
                            cases: vec![rr::ModelPropertyCase {
                                when: "true".into(),
                                model: "client_render_registry93:item/gem_on".into(),
                            }],
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_item_model_property(
                        "stage_select",
                        &rr::ItemModelProperty {
                            property: "client_render_registry93:stage".into(),
                            item: "client_render_registry93:item/gem".into(),
                            kind: rr::PropertyKind::Select,
                            threshold: None,
                            fallback: None,
                            cases: vec![rr::ModelPropertyCase {
                                when: "charged".into(),
                                model: "client_render_registry93:item/gem_on".into(),
                            }],
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_item_decoration(
                        "bar",
                        &rr::ItemDecoration {
                            item: "client_render_registry93:item/gem".into(),
                            kind: rr::DecorationKind::Bar,
                            color: 0x00AAFF,
                            x: 2,
                            y: 8,
                            width: 13,
                            height: 2,
                            threshold: Some(5),
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                // Invalid registrations are errors, never traps: out-of-range
                // color, foreign target, duplicate atlas sprites, bad max.
                count(
                    rr::register_block_color_handler(
                        "bad_color",
                        &rr::ColorHandler {
                            color: 0x1_000000,
                            ..handler.clone()
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_block_model(
                        "bad_target",
                        &rr::Model {
                            target: "minecraft:stone".into(),
                            model: "minecraft:block/stone".into(),
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_texture_atlas(
                        "bad_atlas",
                        &rr::TextureAtlas {
                            id: "client_render_registry93:blocks".into(),
                            sprites: vec![
                                "minecraft:block/stone".into(),
                                "minecraft:block/stone".into(),
                            ],
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                count(
                    rr::register_particle_group(
                        "bad_group",
                        &rr::ParticleGroup {
                            sprite_set: "client_render_registry93:spark".into(),
                            max: 0,
                            blend: rr::ParticleBlend::Opaque,
                        },
                    ),
                    &mut ok,
                    &mut errs,
                );
                chat::show(&format!("ok {ok} err {errs} same {same_id}"));
            }
        }
        Ok(None)
    }
}

horizon_mod_sdk::export_mod!(Port);
