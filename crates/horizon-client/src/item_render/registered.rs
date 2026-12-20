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

fn special(binding: &SpecialModelRenderer) -> Option<SpecialKind> {
    Some(match binding.kind {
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
        Kind::Bed | Kind::Sign => return None,
    })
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
        .and_then(|e| special(&e.value));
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
) {
    for entry in &registry.item_decorations {
        let d = &entry.value;
        if d.item != item || count < d.threshold.unwrap_or_default() {
            continue;
        }
        let (x, y) = (d.x, d.y);
        let (right, bottom) = (x + d.width as i32, y + d.height as i32);
        let color = 0xff00_0000 | d.color;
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
    }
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
}
