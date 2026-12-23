//! Declarative item overrides applied before baking, and icon overlays.
use crate::hud_layout::{GuiDraw, fill};
use horizon_assets::item_model::{
    Context, ItemEnv, ItemModelNode, ItemModels, ModelLeaf, ResolvedItem, SpecialKind,
    SpecialModel, StackView,
};
use horizon_mods::{
    ClientRenderRegistrySnapshot, DecorationKind, PropertyKind, SpecialModelRenderer,
    SpecialRendererKind as Kind,
};
use serde_json::Value;

fn special(binding: &SpecialModelRenderer) -> SpecialKind {
    match binding.kind {
        Kind::Chest => SpecialKind::Chest {
            texture: binding
                .texture
                .clone()
                .unwrap_or_else(|| "minecraft:normal".into()),
            openness: 0.,
            chest_type: "single".into(),
        },
        Kind::Skull => SpecialKind::Head {
            kind: "skeleton".into(),
            texture: binding.texture.clone(),
            animation: 0.,
        },
        Kind::Banner => SpecialKind::Banner {
            color: "white".into(),
            wall: false,
        },
        Kind::Bell => SpecialKind::Bell,
        Kind::Conduit => SpecialKind::Conduit,
        Kind::DecoratedPot => SpecialKind::DecoratedPot,
        Kind::Shield => SpecialKind::Shield,
        Kind::Trident => SpecialKind::Trident,
        Kind::Bed => SpecialKind::Bed {
            texture: binding
                .texture
                .clone()
                .unwrap_or_else(|| "minecraft:block/red_wool".into()),
        },
        Kind::Sign => SpecialKind::Sign {
            texture: binding
                .texture
                .clone()
                .unwrap_or_else(|| "minecraft:block/oak_planks".into()),
        },
    }
}

pub(super) fn resolve(
    registry: &ClientRenderRegistrySnapshot,
    models: &ItemModels,
    stack: &StackView,
    ctx: &Context,
    env: &dyn ItemEnv,
) -> ResolvedItem {
    if stack.count <= 0 || stack.item.starts_with("minecraft:") || registry.is_empty() {
        return models.resolve(stack, ctx, env);
    }
    let components = models.components(stack);
    let mut selected = registry
        .item_models
        .iter()
        .rev()
        .find(|e| e.value.target == stack.item)
        .map(|e| &e.value.model);
    let mut fallback = None;
    for entry in &registry.item_model_properties {
        let p = &entry.value;
        if p.item != stack.item {
            continue;
        }
        let value = match p.property.as_str() {
            "minecraft:count" => Value::from(stack.count),
            "minecraft:display_context" => Value::from(ctx.display.name()),
            "minecraft:using_item" => Value::Bool(ctx.owner.is_some_and(|o| o.using_this_item)),
            key => components
                .get(key)
                .or_else(|| components.get("minecraft:custom_data")?.get(key))
                .cloned()
                .unwrap_or_default(),
        };
        let key = match p.kind {
            PropertyKind::Boolean => p
                .threshold
                .map_or_else(
                    || value.as_bool().unwrap_or(false),
                    |t| value.as_f64().is_some_and(|n| n >= f64::from(t)),
                )
                .to_string(),
            PropertyKind::Select => match value {
                Value::String(s) => s,
                Value::Bool(_) | Value::Number(_) => value.to_string(),
                _ => String::new(),
            },
        };
        fallback = p.fallback.as_ref().or(fallback);
        if let Some(case) = p.cases.iter().find(|c| c.when == key) {
            selected = Some(&case.model);
            fallback = None;
            break;
        }
    }
    let base = fallback.or(selected);
    let kind = registry
        .special_model_renderers
        .iter()
        .rev()
        .find(|e| e.value.target == stack.item)
        .map(|e| special(&e.value));
    let node = if let Some(kind) = kind {
        Some(ItemModelNode::Special {
            base: base
                .cloned()
                .unwrap_or_else(|| stack.item.replacen(':', ":item/", 1)),
            transformation: None,
            model: SpecialModel { kind },
        })
    } else {
        base.map(|model| {
            ItemModelNode::Model(ModelLeaf {
                model: model.clone(),
                transformation: None,
                tints: Vec::new(),
            })
        })
    };
    let mut out = if node.is_some() {
        let mut out = ResolvedItem::default();
        models.append_node(&mut out, stack, ctx, env, &components, node.as_ref());
        out
    } else {
        models.resolve(stack, ctx, env)
    };
    for entry in &registry.item_color_handlers {
        let h = &entry.value;
        if h.matches(&stack.item, |key| {
            components.get("minecraft:block_state")?.get(key)?.as_str()
        }) {
            for layer in &mut out.layers {
                let index = h.tint_index as usize;
                if layer.tints.len() <= index {
                    layer.tints.resize(index + 1, -1);
                }
                layer.tints[index] = (0xff00_0000 | h.color) as i32;
            }
        }
    }
    out
}

pub fn registered_decorations(
    draws: &mut Vec<GuiDraw>,
    registry: &ClientRenderRegistrySnapshot,
    item: &str,
    count: u32,
) -> std::collections::BTreeMap<usize, horizon_mods::RenderPipeline> {
    let mut pipelines = std::collections::BTreeMap::new();
    for (index, entry) in registry.item_decorations.iter().enumerate() {
        let d = &entry.value;
        if d.item != item || count < d.threshold.unwrap_or_default() {
            continue;
        }
        let (x, y) = (d.x, d.y);
        let (right, bottom) = (x + d.width as i32, y + d.height as i32);
        let color = 0xff00_0000 | d.color;
        let start = draws.len();
        if d.kind == DecorationKind::Border && d.width > 2 && d.height > 2 {
            draws.extend([
                fill(x, y, right, y + 1, color),
                fill(x, bottom - 1, right, bottom, color),
                fill(x, y + 1, x + 1, bottom - 1, color),
                fill(right - 1, y + 1, right, bottom - 1, color),
            ]);
        } else {
            draws.push(fill(x, y, right, bottom, color));
        }
        if let Some(&pipeline) = registry.decoration_pipelines.get(&index) {
            pipelines.extend((start..draws.len()).map(|i| (i, pipeline)));
        }
    }
    pipelines
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_assets::item_model::{DisplayContext, LayerContent, NoEnv};
    use horizon_mods::{
        ColorHandler, ItemDecoration, ItemModelProperty, ModRenderRegistry, ModelBinding,
        ModelKind, ModelPropertyCase,
    };

    #[test]
    fn registered_item_layers_follow_components_and_clear() {
        let mut r = ModRenderRegistry::new(vec!["demo".into()]);
        let mut stack = StackView::new("demo:wand", 1);
        let target = stack.item.clone();
        r.register_model(
            ModelKind::Item,
            "base".into(),
            ModelBinding {
                target: target.clone(),
                model: "demo:item/base".into(),
            },
        )
        .unwrap();
        r.register_item_color_handler(
            "tint".into(),
            ColorHandler {
                target: target.clone(),
                tint_index: 1,
                color: 0xabcdef,
                property: Some("lit".into()),
                value: Some("true".into()),
            },
        )
        .unwrap();
        let draw = |r: &ModRenderRegistry, stack: &StackView| {
            let mut registry = ClientRenderRegistrySnapshot::default();
            r.snapshot_into("demo", &mut registry);
            resolve(
                &registry,
                &ItemModels::default(),
                stack,
                &Context {
                    display: DisplayContext::Gui,
                    owner: None,
                    level: None,
                    seed: 0,
                },
                &NoEnv,
            )
        };
        let initial = draw(&r, &stack);
        assert!(initial.layers[0].tints.is_empty());
        assert_eq!(
            initial.layers[0].content,
            LayerContent::Model {
                model: "demo:item/base".into()
            }
        );
        for (name, property, kind, threshold, when) in [
            (
                "charged",
                "minecraft:count",
                PropertyKind::Boolean,
                Some(3.),
                "true",
            ),
            ("stage", "demo:stage", PropertyKind::Select, None, "ready"),
        ] {
            r.register_item_model_property(
                name.into(),
                ItemModelProperty {
                    item: target.clone(),
                    property: property.into(),
                    kind,
                    threshold,
                    fallback: Some("demo:item/idle".into()),
                    cases: vec![ModelPropertyCase {
                        when: when.into(),
                        model: format!("demo:item/{name}"),
                    }],
                },
            )
            .unwrap();
        }
        assert_eq!(
            draw(&r, &stack).layers[0].content,
            LayerContent::Model {
                model: "demo:item/idle".into()
            }
        );
        stack.patch.insert(
            "minecraft:block_state".into(),
            Some(serde_json::json!({"lit":"true"})),
        );
        stack.patch.insert(
            "minecraft:custom_data".into(),
            Some(serde_json::json!({"demo:stage":"ready"})),
        );
        let layer = &draw(&r, &stack).layers[0];
        assert_eq!(
            layer.content,
            LayerContent::Model {
                model: "demo:item/stage".into()
            }
        );
        assert_eq!(layer.tints, [-1, 0xffabcdefu32 as i32]);
        stack.count = 3;
        assert_eq!(
            draw(&r, &stack).layers[0].content,
            LayerContent::Model {
                model: "demo:item/charged".into()
            }
        );
        r.register_special_model_renderer(
            "special".into(),
            SpecialModelRenderer {
                target,
                kind: Kind::Shield,
                texture: None,
            },
        )
        .unwrap();
        assert!(
            matches!(&draw(&r,&stack).layers[0].content, LayerContent::Special{base,model:SpecialModel{kind:SpecialKind::Shield},..} if base=="demo:item/charged")
        );
        r.clear();
        assert!(draw(&r, &stack).layers.is_empty());
    }

    #[test]
    fn registered_bed_and_sign_submit_textured_geometry_and_bounds() {
        use super::super::{ItemRenderer, NoHost};
        use crate::hud::Rect;
        let root = std::env::temp_dir().join(format!("horizon-special93-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("items.json"), "{}").unwrap();
        let library = crate::model_library::ParsedModels::default().into_item_library();
        let mut renderer = ItemRenderer::load_with_library(&root, library).unwrap();
        std::fs::remove_dir_all(root).unwrap();
        let mut registry = ModRenderRegistry::new(vec!["demo".into()]);
        let stack = StackView::new("demo:display", 1);
        for (kind, texture, sprite, faces) in [
            (Kind::Bed, None, "block/red_wool", 36),
            (
                Kind::Sign,
                Some("demo:textures/entity/sign.png".into()),
                "demo:entity/sign",
                12,
            ),
        ] {
            registry
                .register_special_model_renderer(
                    "display".into(),
                    SpecialModelRenderer {
                        target: stack.item.clone(),
                        kind,
                        texture,
                    },
                )
                .unwrap();
            let mut snapshot = ClientRenderRegistrySnapshot::default();
            registry.snapshot_into("demo", &mut snapshot);
            renderer.registrations = snapshot.into();
            let item = renderer.resolve(&stack, DisplayContext::Gui, None, None, 0, &NoEnv);
            let mut quads = Vec::new();
            let rect = Rect {
                u0: 0.25,
                v0: 0.,
                u1: 0.75,
                v1: 0.5,
                w: 16,
                h: 16,
            };
            item.submit(
                &renderer,
                &[(sprite.to_owned(), rect)].into(),
                &NoHost,
                glam::Mat4::IDENTITY,
                &mut quads,
            );
            assert_eq!(quads.len(), faces);
            assert_eq!(quads[0].uv[0], [0.25, 0.5]);
            let mut vertices = Vec::new();
            item.submit(
                &renderer,
                &[(sprite.to_owned(), rect)].into(),
                &NoHost,
                glam::Mat4::IDENTITY,
                &mut super::super::WorldSink {
                    out: &mut vertices,
                    light: 0,
                    lights: None,
                    glint: None,
                    tier: 3,
                },
            );
            assert_eq!(vertices.len(), faces * 4);
            assert!(
                vertices
                    .iter()
                    .all(|v| v.layer == crate::gfx::ITEM_QUAD | (3 << 16))
            );
            let (lo, hi) = item.bounding_box();
            assert!(lo.cmplt(hi).all());
            for point in quads.iter().flat_map(|q| q.pos) {
                assert!(point.cmpge(lo).all() && point.cmple(hi).all());
            }
        }
    }

    #[test]
    fn registered_border_uses_stack_threshold_and_icon_coordinates() {
        let mut r = ModRenderRegistry::new(vec!["demo".into()]);
        r.register_item_decoration(
            "edge".into(),
            ItemDecoration {
                item: "demo:wand".into(),
                kind: DecorationKind::Border,
                color: 0x123456,
                x: 1,
                y: 2,
                width: 6,
                height: 5,
                threshold: Some(3),
            },
        )
        .unwrap();
        let mut registry = ClientRenderRegistrySnapshot::default();
        r.snapshot_into("demo", &mut registry);
        let mut draws = vec![];
        registered_decorations(&mut draws, &registry, "demo:wand", 2);
        registered_decorations(&mut draws, &registry, "demo:other", 3);
        assert!(draws.is_empty());
        registered_decorations(&mut draws, &registry, "demo:wand", 3);
        assert_eq!(draws.len(), 4);
        assert_eq!(draws[0], fill(1, 2, 7, 3, 0xff123456));
        assert_eq!(draws[3], fill(6, 3, 7, 6, 0xff123456));
    }

    #[test]
    fn registered_gui_pipeline_only_blends_its_owners_matching_decoration() {
        use crate::hud::{Blend, HudAtlas, HudBatch};
        use horizon_mods::{PipelineBlend, PipelineProgram, RenderPipeline};
        let gui = RenderPipeline {
            program: PipelineProgram::Gui,
            blend: PipelineBlend::Additive,
            depth_test: false,
            depth_write: false,
            cull: false,
        };
        let mut snapshot = ClientRenderRegistrySnapshot::default();
        let mut other = ModRenderRegistry::new(vec!["other".into()]);
        other.register_render_pipeline("plain".into(), gui).unwrap();
        other.snapshot_into("other", &mut snapshot);
        let mut r = ModRenderRegistry::new(vec!["demo".into()]);
        for name in ["plain", "shine", "text"] {
            r.register_item_decoration(
                name.into(),
                ItemDecoration {
                    item: "demo:wand".into(),
                    kind: DecorationKind::Border,
                    color: 0x223344,
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 2,
                    threshold: None,
                },
            )
            .unwrap();
        }
        r.register_render_pipeline("shine".into(), gui).unwrap();
        r.register_render_pipeline(
            "text".into(),
            RenderPipeline {
                program: PipelineProgram::Text,
                ..gui
            },
        )
        .unwrap();
        r.snapshot_into("demo", &mut snapshot);
        let mut draws = vec![fill(0, 0, 1, 1, 0xffffffff)];
        let pipelines = registered_decorations(&mut draws, &snapshot, "demo:wand", 1);
        let atlas =
            HudAtlas::fonts(std::path::Path::new("/nonexistent-horizon-registry-test")).unwrap();
        let mut batch = HudBatch::new([320, 240]);
        crate::hud_layout::paint_with_pipelines(&mut batch, &atlas, &draws, &pipelines);
        assert_eq!(
            batch.runs(),
            [
                (0..12, Blend::Alpha),
                (12..18, Blend::Registered(gui)),
                (18..24, Blend::Alpha),
            ]
        );
    }
}
