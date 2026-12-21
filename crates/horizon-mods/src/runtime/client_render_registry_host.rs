//! Capability `client-render-registry` (API 93, experimental): declarative
//! client rendering registrations validated and stored per mod. No engine
//! pointers, shader source, filesystem paths or network access cross the
//! boundary; the game reads [`Mods::client_render_registry_snapshot`].
use super::{Mods, State};
use crate::client_render_registry::{
    ClientRenderRegistrySnapshot, ColorHandler, DecorationKind, ItemDecoration, ItemModelProperty,
    ModRenderRegistry, ModelBinding, ModelKind, ModelPropertyCase, ParticleBlend, ParticleGroup,
    PipelineBlend, PipelineProgram, PropertyKind, RenderPipeline, SpecialModelRenderer,
    SpecialRendererKind, SpritePermutation, SpriteRegion, SpriteSource, SpriteSourceKind,
    TextureAtlas,
};
use wasmtime::component::{HasSelf, Linker};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "client-render-registry-host",
    });
}
use bindings::horizon::mods::client_render_registry as wit;

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    wit::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

fn color(handler: wit::ColorHandler) -> ColorHandler {
    ColorHandler {
        target: handler.target,
        tint_index: handler.tint_index,
        color: handler.color,
        property: handler.property,
        value: handler.value,
    }
}

fn model(model: wit::Model) -> ModelBinding {
    ModelBinding {
        target: model.target,
        model: model.model,
    }
}

fn special_kind(kind: wit::SpecialRendererKind) -> SpecialRendererKind {
    match kind {
        wit::SpecialRendererKind::Chest => SpecialRendererKind::Chest,
        wit::SpecialRendererKind::Bed => SpecialRendererKind::Bed,
        wit::SpecialRendererKind::Banner => SpecialRendererKind::Banner,
        wit::SpecialRendererKind::Shield => SpecialRendererKind::Shield,
        wit::SpecialRendererKind::Sign => SpecialRendererKind::Sign,
        wit::SpecialRendererKind::DecoratedPot => SpecialRendererKind::DecoratedPot,
        wit::SpecialRendererKind::Skull => SpecialRendererKind::Skull,
        wit::SpecialRendererKind::Bell => SpecialRendererKind::Bell,
        wit::SpecialRendererKind::Conduit => SpecialRendererKind::Conduit,
        wit::SpecialRendererKind::Trident => SpecialRendererKind::Trident,
    }
}

fn sprite_kind(kind: wit::SpriteSourceKind) -> SpriteSourceKind {
    match kind {
        wit::SpriteSourceKind::Directory => SpriteSourceKind::Directory,
        wit::SpriteSourceKind::Single => SpriteSourceKind::Single,
        wit::SpriteSourceKind::Filter => SpriteSourceKind::Filter,
        wit::SpriteSourceKind::Unstitch => SpriteSourceKind::Unstitch,
        wit::SpriteSourceKind::PalettedPermutations => SpriteSourceKind::PalettedPermutations,
    }
}

fn program(program: wit::PipelineProgram) -> PipelineProgram {
    match program {
        wit::PipelineProgram::Solid => PipelineProgram::Solid,
        wit::PipelineProgram::Cutout => PipelineProgram::Cutout,
        wit::PipelineProgram::Translucent => PipelineProgram::Translucent,
        wit::PipelineProgram::Entity => PipelineProgram::Entity,
        wit::PipelineProgram::Item => PipelineProgram::Item,
        wit::PipelineProgram::Gui => PipelineProgram::Gui,
        wit::PipelineProgram::Text => PipelineProgram::Text,
        wit::PipelineProgram::Lines => PipelineProgram::Lines,
        wit::PipelineProgram::Sky => PipelineProgram::Sky,
    }
}

fn blend(blend: wit::PipelineBlend) -> PipelineBlend {
    match blend {
        wit::PipelineBlend::Opaque => PipelineBlend::Opaque,
        wit::PipelineBlend::Cutout => PipelineBlend::Cutout,
        wit::PipelineBlend::Translucent => PipelineBlend::Translucent,
        wit::PipelineBlend::Additive => PipelineBlend::Additive,
        wit::PipelineBlend::Overlay => PipelineBlend::Overlay,
        wit::PipelineBlend::Invert => PipelineBlend::Invert,
        wit::PipelineBlend::None => PipelineBlend::None,
    }
}

fn particle_blend(blend: wit::ParticleBlend) -> ParticleBlend {
    match blend {
        wit::ParticleBlend::Opaque => ParticleBlend::Opaque,
        wit::ParticleBlend::Translucent => ParticleBlend::Translucent,
        wit::ParticleBlend::Additive => ParticleBlend::Additive,
    }
}

fn property_kind(kind: wit::PropertyKind) -> PropertyKind {
    match kind {
        wit::PropertyKind::Boolean => PropertyKind::Boolean,
        wit::PropertyKind::Select => PropertyKind::Select,
    }
}

fn decoration_kind(kind: wit::DecorationKind) -> DecorationKind {
    match kind {
        wit::DecorationKind::Bar => DecorationKind::Bar,
        wit::DecorationKind::Border => DecorationKind::Border,
        wit::DecorationKind::Badge => DecorationKind::Badge,
    }
}

impl State {
    fn client_registry(&mut self, what: &str) -> Result<&mut ModRenderRegistry, String> {
        if self.server {
            return Err(format!("{what} is client only"));
        }
        Ok(&mut self.client_render_registry)
    }
}

impl wit::Host for State {
    fn register_block_color_handler(
        &mut self,
        name: String,
        handler: wit::ColorHandler,
    ) -> Result<u32, String> {
        self.client_registry("client-render-registry")?
            .register_block_color_handler(name, color(handler))
    }

    fn register_item_color_handler(
        &mut self,
        name: String,
        handler: wit::ColorHandler,
    ) -> Result<u32, String> {
        self.client_registry("client-render-registry")?
            .register_item_color_handler(name, color(handler))
    }

    fn register_item_model(&mut self, name: String, m: wit::Model) -> Result<u32, String> {
        self.client_registry("client-render-registry")?
            .register_model(ModelKind::Item, name, model(m))
    }

    fn register_block_model(&mut self, name: String, m: wit::Model) -> Result<u32, String> {
        self.client_registry("client-render-registry")?
            .register_model(ModelKind::Block, name, model(m))
    }

    fn register_fluid_model(&mut self, name: String, m: wit::Model) -> Result<u32, String> {
        self.client_registry("client-render-registry")?
            .register_model(ModelKind::Fluid, name, model(m))
    }

    fn register_special_model_renderer(
        &mut self,
        name: String,
        renderer: wit::SpecialRenderer,
    ) -> Result<u32, String> {
        let renderer = SpecialModelRenderer {
            target: renderer.target,
            kind: special_kind(renderer.kind),
            texture: renderer.texture,
        };
        self.client_registry("client-render-registry")?
            .register_special_model_renderer(name, renderer)
    }

    fn register_texture_atlas(
        &mut self,
        name: String,
        atlas: wit::TextureAtlas,
    ) -> Result<u32, String> {
        let atlas = TextureAtlas {
            id: atlas.id,
            sprites: atlas.sprites,
        };
        self.client_registry("client-render-registry")?
            .register_texture_atlas(name, atlas)
    }

    fn register_sprite_source(
        &mut self,
        name: String,
        source: wit::SpriteSource,
    ) -> Result<u32, String> {
        let source = SpriteSource {
            atlas: source.atlas,
            kind: sprite_kind(source.kind),
            source: source.source,
            sprite: source.sprite,
            prefix: source.prefix,
            pattern: source.pattern,
            separator: source.separator,
            textures: source.textures,
            permutations: source
                .permutations
                .into_iter()
                .map(|p| SpritePermutation {
                    key: p.key,
                    palette: p.palette,
                })
                .collect(),
            regions: source
                .regions
                .into_iter()
                .map(|r| SpriteRegion {
                    sprite: r.sprite,
                    x: r.x,
                    y: r.y,
                    width: r.width,
                    height: r.height,
                    divisor_x: r.divisor_x,
                    divisor_y: r.divisor_y,
                })
                .collect(),
        };
        self.client_registry("client-render-registry")?
            .register_sprite_source(name, source)
    }

    fn register_render_pipeline(
        &mut self,
        name: String,
        pipeline: wit::RenderPipeline,
    ) -> Result<u32, String> {
        let pipeline = RenderPipeline {
            program: program(pipeline.program),
            blend: blend(pipeline.blend),
            depth_test: pipeline.depth_test,
            depth_write: pipeline.depth_write,
            cull: pipeline.cull,
        };
        self.client_registry("client-render-registry")?
            .register_render_pipeline(name, pipeline)
    }

    fn register_particle_group(
        &mut self,
        name: String,
        group: wit::ParticleGroup,
    ) -> Result<u32, String> {
        let group = ParticleGroup {
            sprite_set: group.sprite_set,
            max: group.max,
            blend: particle_blend(group.blend),
        };
        self.client_registry("client-render-registry")?
            .register_particle_group(name, group)
    }

    fn register_item_model_property(
        &mut self,
        name: String,
        property: wit::ItemModelProperty,
    ) -> Result<u32, String> {
        let property = ItemModelProperty {
            property: property.property,
            item: property.item,
            kind: property_kind(property.kind),
            threshold: property.threshold,
            fallback: property.fallback,
            cases: property
                .cases
                .into_iter()
                .map(|c| ModelPropertyCase {
                    when: c.when,
                    model: c.model,
                })
                .collect(),
        };
        self.client_registry("client-render-registry")?
            .register_item_model_property(name, property)
    }

    fn register_item_decoration(
        &mut self,
        name: String,
        decoration: wit::ItemDecoration,
    ) -> Result<u32, String> {
        let decoration = ItemDecoration {
            item: decoration.item,
            kind: decoration_kind(decoration.kind),
            color: decoration.color,
            x: decoration.x,
            y: decoration.y,
            width: decoration.width,
            height: decoration.height,
            threshold: decoration.threshold,
        };
        self.client_registry("client-render-registry")?
            .register_item_decoration(name, decoration)
    }

    fn clear(&mut self) -> Result<u32, String> {
        Ok(self.client_registry("client-render-registry")?.clear())
    }
}

impl Mods {
    /// A running client mod has capability `client-render-registry`.
    pub fn wants_client_render_registry(&self) -> bool {
        self.entries.iter().any(|e| {
            e.status == crate::Status::Running
                && e.manifest.as_ref().is_some_and(|m| {
                    m.capabilities
                        .contains(&crate::Capability::ClientRenderRegistry)
                })
        })
    }

    /// Every running client mod's validated render registrations, in manifest
    /// load order, then stable id order for shared pipeline selection.
    pub fn client_render_registry_snapshot(&self) -> ClientRenderRegistrySnapshot {
        let mut out = ClientRenderRegistrySnapshot::default();
        for entry in &self.entries {
            if let Some(run) = &entry.run {
                let data = run.store.data();
                if !data.server {
                    data.client_render_registry
                        .snapshot_into(&data.id, &mut out);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bindings::horizon::mods::client_render_registry::Host as _;

    fn state() -> State {
        let mut s = super::super::entity_tests::state();
        s.id = "mymod".into();
        s.server = false;
        s.client_render_registry = ModRenderRegistry::new(vec!["mymod".into()]);
        s
    }

    fn handler(color: u32) -> wit::ColorHandler {
        wit::ColorHandler {
            target: "mymod:block/glow".into(),
            tint_index: 0,
            color,
            property: None,
            value: None,
        }
    }

    #[test]
    fn all_registration_categories_validate_and_store() {
        let mut s = state();
        assert_eq!(
            s.register_block_color_handler("tint".into(), handler(0x112233))
                .unwrap(),
            1
        );
        let item_tint = wit::ColorHandler {
            target: "mymod:item/gem".into(),
            tint_index: 1,
            color: 0x00FF00,
            property: Some("custom".into()),
            value: Some("charged".into()),
        };
        assert_eq!(
            s.register_item_color_handler("item_tint".into(), item_tint)
                .unwrap(),
            2
        );
        let model = |target: &str, model: &str| wit::Model {
            target: target.into(),
            model: model.into(),
        };
        assert!(
            s.register_item_model(
                "item".into(),
                model("mymod:item/gem", "mymod:item/gem_model")
            )
            .unwrap()
                > 2
        );
        assert!(
            s.register_block_model(
                "block".into(),
                model("mymod:block/glow", "minecraft:block/stone")
            )
            .is_ok()
        );
        assert!(
            s.register_fluid_model(
                "fluid".into(),
                model("mymod:fluid/glow", "mymod:block/glow")
            )
            .is_ok()
        );
        assert!(
            s.register_special_model_renderer(
                "chest".into(),
                wit::SpecialRenderer {
                    target: "mymod:block/glow".into(),
                    kind: wit::SpecialRendererKind::Chest,
                    texture: Some("minecraft:textures/entity/chest/normal".into()),
                },
            )
            .is_ok()
        );
        assert!(
            s.register_texture_atlas(
                "blocks".into(),
                wit::TextureAtlas {
                    id: "mymod:blocks".into(),
                    sprites: vec!["minecraft:block/stone".into(), "mymod:block/glow".into()],
                },
            )
            .is_ok()
        );
        assert!(
            s.register_sprite_source(
                "dir".into(),
                wit::SpriteSource {
                    atlas: "mymod:blocks".into(),
                    kind: wit::SpriteSourceKind::Directory,
                    source: Some("block".into()),
                    sprite: None,
                    prefix: Some("block/".into()),
                    pattern: None,
                    separator: None,
                    textures: vec![],
                    permutations: vec![],
                    regions: vec![],
                },
            )
            .is_ok()
        );
        assert!(
            s.register_render_pipeline(
                "cutout".into(),
                wit::RenderPipeline {
                    program: wit::PipelineProgram::Cutout,
                    blend: wit::PipelineBlend::Cutout,
                    depth_test: true,
                    depth_write: true,
                    cull: true,
                },
            )
            .is_ok()
        );
        assert!(
            s.register_particle_group(
                "spark".into(),
                wit::ParticleGroup {
                    sprite_set: "mymod:spark".into(),
                    max: 512,
                    blend: wit::ParticleBlend::Translucent,
                },
            )
            .is_ok()
        );
        assert!(
            s.register_item_model_property(
                "charged".into(),
                wit::ItemModelProperty {
                    property: "mymod:charged".into(),
                    item: "mymod:item/gem".into(),
                    kind: wit::PropertyKind::Boolean,
                    threshold: None,
                    fallback: Some("mymod:item/gem_off".into()),
                    cases: vec![wit::ModelPropertyCase {
                        when: "true".into(),
                        model: "mymod:item/gem_on".into(),
                    }],
                },
            )
            .is_ok()
        );
        assert!(
            s.register_item_decoration(
                "bar".into(),
                wit::ItemDecoration {
                    item: "mymod:item/gem".into(),
                    kind: wit::DecorationKind::Bar,
                    color: 0x00AAFF,
                    x: 2,
                    y: 8,
                    width: 13,
                    height: 2,
                    threshold: Some(5),
                },
            )
            .is_ok()
        );
        let mut snap = ClientRenderRegistrySnapshot::default();
        s.client_render_registry.snapshot_into("mymod", &mut snap);
        assert_eq!(snap.len(), 12);
        assert_eq!(snap.block_color_handlers[0].value.color, 0x112233);
        assert_eq!(snap.item_color_handlers[0].value.tint_index, 1);
        assert_eq!(snap.item_models[0].value.model, "mymod:item/gem_model");
        assert_eq!(snap.fluid_models[0].value.target, "mymod:fluid/glow");
        assert!(matches!(
            snap.special_model_renderers[0].value.kind,
            SpecialRendererKind::Chest
        ));
        assert_eq!(snap.texture_atlases[0].value.sprites.len(), 2);
        assert!(matches!(
            snap.sprite_sources[0].value.kind,
            SpriteSourceKind::Directory
        ));
        assert_eq!(
            snap.render_pipelines[0].value.program,
            PipelineProgram::Cutout
        );
        assert_eq!(snap.particle_groups[0].value.max, 512);
        assert!(matches!(
            snap.item_model_properties[0].value.kind,
            PropertyKind::Boolean
        ));
        assert_eq!(snap.item_decorations[0].value.width, 13);
    }

    #[test]
    fn invalid_values_are_refused_without_changing_the_registry() {
        let mut s = state();
        assert_eq!(
            s.register_block_color_handler("tint".into(), handler(1))
                .unwrap(),
            1
        );
        // Out-of-range colour and tint index.
        let mut bad = handler(0x1_000000);
        assert!(
            s.register_block_color_handler("other".into(), bad.clone())
                .is_err()
        );
        bad = handler(1);
        bad.tint_index = 2;
        assert!(s.register_block_color_handler("other".into(), bad).is_err());
        // Foreign target and paired condition.
        let foreign = wit::ColorHandler {
            target: "other:block/glow".into(),
            ..handler(1)
        };
        assert!(
            s.register_block_color_handler("foreign".into(), foreign)
                .is_err()
        );
        let mut half = handler(1);
        half.property = Some("facing".into());
        assert!(s.register_block_color_handler("half".into(), half).is_err());
        // Invalid model target/model.
        let model = |target: &str, model: &str| wit::Model {
            target: target.into(),
            model: model.into(),
        };
        assert!(
            s.register_item_model("m".into(), model("mymod:item/gem", "other:item/gem"))
                .is_err()
        );
        assert!(
            s.register_block_model(
                "m".into(),
                model("minecraft:stone", "minecraft:block/stone")
            )
            .is_err()
        );
        // Atlas duplicates and traversal.
        assert!(
            s.register_texture_atlas(
                "a".into(),
                wit::TextureAtlas {
                    id: "mymod:blocks".into(),
                    sprites: vec![
                        "minecraft:block/stone".into(),
                        "minecraft:block/stone".into()
                    ],
                },
            )
            .is_err()
        );
        assert!(
            s.register_texture_atlas(
                "a".into(),
                wit::TextureAtlas {
                    id: "mymod:blocks".into(),
                    sprites: vec!["mymod:../escape".into()],
                },
            )
            .is_err()
        );
        // Sprite source kind rules.
        let mut source = wit::SpriteSource {
            atlas: "mymod:blocks".into(),
            kind: wit::SpriteSourceKind::Directory,
            source: Some("block".into()),
            sprite: None,
            prefix: Some("block/".into()),
            pattern: None,
            separator: None,
            textures: vec![],
            permutations: vec![],
            regions: vec![],
        };
        assert!(s.register_sprite_source("s".into(), source.clone()).is_ok());
        source.kind = wit::SpriteSourceKind::Single;
        assert!(
            s.register_sprite_source("s".into(), source.clone())
                .is_err()
        );
        source.kind = wit::SpriteSourceKind::Unstitch;
        assert!(s.register_sprite_source("s".into(), source).is_err());
        // Particle max and item decoration bounds.
        assert!(
            s.register_particle_group(
                "p".into(),
                wit::ParticleGroup {
                    sprite_set: "mymod:spark".into(),
                    max: 0,
                    blend: wit::ParticleBlend::Opaque,
                },
            )
            .is_err()
        );
        assert!(
            s.register_item_decoration(
                "d".into(),
                wit::ItemDecoration {
                    item: "mymod:item/gem".into(),
                    kind: wit::DecorationKind::Border,
                    color: 0,
                    x: 17,
                    y: 0,
                    width: 16,
                    height: 16,
                    threshold: None,
                },
            )
            .is_err()
        );
        // Item model property rules.
        assert!(
            s.register_item_model_property(
                "p".into(),
                wit::ItemModelProperty {
                    property: "mymod:charged".into(),
                    item: "mymod:item/gem".into(),
                    kind: wit::PropertyKind::Select,
                    threshold: Some(1.0),
                    fallback: None,
                    cases: vec![wit::ModelPropertyCase {
                        when: "on".into(),
                        model: "mymod:item/gem".into(),
                    }],
                },
            )
            .is_err()
        );
        let mut snap = ClientRenderRegistrySnapshot::default();
        s.client_render_registry.snapshot_into("mymod", &mut snap);
        // Only the initial tint and the one valid directory source survived.
        assert_eq!(snap.len(), 2);
        assert_eq!(snap.sprite_sources.len(), 1);
        assert_eq!(snap.block_color_handlers[0].id, 1);
    }

    #[test]
    fn re_registering_replaces_and_clear_removes_everything() {
        let mut s = state();
        let id = s
            .register_block_color_handler("tint".into(), handler(0x111111))
            .unwrap();
        assert_eq!(
            s.register_block_color_handler("tint".into(), handler(0x222222))
                .unwrap(),
            id
        );
        let mut snap = ClientRenderRegistrySnapshot::default();
        s.client_render_registry.snapshot_into("mymod", &mut snap);
        assert_eq!(snap.len(), 1);
        assert_eq!(snap.block_color_handlers[0].value.color, 0x222222);
        assert_eq!(s.clear().unwrap(), 1);
        assert_eq!(s.clear().unwrap(), 0);
        let mut snap = ClientRenderRegistrySnapshot::default();
        s.client_render_registry.snapshot_into("mymod", &mut snap);
        assert!(snap.is_empty());
        // Ids restart after clear.
        assert_eq!(
            s.register_block_color_handler("tint".into(), handler(3))
                .unwrap(),
            1
        );
    }

    #[test]
    fn server_state_refuses_client_registry_calls() {
        let mut s = state();
        s.server = true;
        assert!(
            s.register_block_color_handler("tint".into(), handler(1))
                .is_err()
        );
        assert!(s.clear().is_err());
    }
}
