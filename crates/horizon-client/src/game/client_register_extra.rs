//! API 111: the engine's side of `client-register-extra` (entity renderers and
//! layers, map decoration renderers, item tooltip components) and of
//! `server-pick-item`.
use super::Game;
use super::native_block_entity_draw::BlockEntityDraw;
use super::native_mob_draw::NativeMobRender;
#[cfg(feature = "mods")]
use horizon_assets::{bake::default_uv, model::Direction};
use horizon_client::{hud::HudBatch, items::ItemStack};
#[cfg(feature = "mods")]
use horizon_mods::{
    BoxMotion, DecorationRender, ModelBox, PickDecision, PickEvent, PickTarget, TooltipPaint,
};

/// A face's UVs by its place in the block, as a model element's; a face past
/// the block (an entity's boxes are around x and z 0) takes the sprite from its
/// top left instead, not the sprites beside it in the atlas.
#[cfg(feature = "mods")]
fn box_uv(from: [f32; 3], to: [f32; 3], direction: Direction) -> [f32; 4] {
    let uv = default_uv(from, to, direction);
    if uv.iter().all(|v| (0.0..=16.0).contains(v)) {
        return uv;
    }
    [0.0, 0.0, (uv[2] - uv[0]).min(16.0), (uv[3] - uv[1]).min(16.0)]
}

/// What the mods decided about a pick.
#[cfg_attr(not(feature = "mods"), allow(dead_code))]
pub(super) enum ModPick {
    Vanilla,
    Cancel,
    Replace(ItemStack),
}

impl Game<'_> {
    #[cfg(feature = "mods")]
    fn draw_boxes<'a>(
        &self,
        draw: &mut BlockEntityDraw,
        boxes: impl IntoIterator<Item = &'a ModelBox>,
        render: &NativeMobRender<'_>,
    ) {
        use super::native_block_entity_draw::CubeFace;
        for b in boxes {
            let faces = std::array::from_fn(|i| {
                Some(CubeFace {
                    sprite: &b.sprite,
                    uv: Some(b.uv[i].unwrap_or_else(|| box_uv(b.from, b.to, Direction::ALL[i]))),
                })
            });
            draw.push();
            if let Some((pivot, motion)) = b.motion {
                // Pivots are texels; the pose is in blocks. +x is the left.
                let pivot = pivot.map(|v| v / 16.0);
                match motion {
                    BoxMotion::Head => {
                        draw.rotate_about([0.0, 1.0, 0.0], -render.head_yaw, pivot);
                        draw.rotate_about([1.0, 0.0, 0.0], render.pitch, pivot);
                    }
                    BoxMotion::Swing(phase, degrees) => {
                        let at = render.walk_position * 0.6662 + phase.to_radians();
                        let angle = at.cos() * degrees * render.walk_speed;
                        draw.rotate_about([1.0, 0.0, 0.0], angle, pivot);
                    }
                }
            }
            self.native_draw_cube(draw, b.from, b.to, faces, b.tint);
            draw.pop();
        }
    }

    /// Whether any mod registered entity boxes; they may reach past the
    /// vanilla bounds.
    pub(super) fn mod_has_entity_models(&self) -> bool {
        #[cfg(feature = "mods")]
        return self.mods.mods.wants_entity_models();
        #[cfg(not(feature = "mods"))]
        false
    }

    /// Whether a mod's `set-entity-layer` adds to this entity type.
    pub(super) fn mod_has_entity_layer(&self, entity_type: &str) -> bool {
        #[cfg(feature = "mods")]
        return self.mods.mods.entity_layers(entity_type).next().is_some();
        #[cfg(not(feature = "mods"))]
        {
            let _ = entity_type;
            false
        }
    }

    /// Whether a mod's `set-entity-renderer` replaces this entity type.
    pub(super) fn mod_replaces_model(&self, entity_type: &str) -> bool {
        #[cfg(feature = "mods")]
        return self.mods.mods.entity_renderer(entity_type).is_some();
        #[cfg(not(feature = "mods"))]
        {
            let _ = entity_type;
            false
        }
    }

    /// `EntityRenderersEvent.RegisterRenderers`: true when a mod's boxes stand
    /// in for the vanilla model of `entity_type`.
    pub(super) fn mod_entity_renderer(
        &self,
        entity_type: &str,
        render: &NativeMobRender<'_>,
        draw: &mut BlockEntityDraw,
    ) -> bool {
        #[cfg(feature = "mods")]
        if let Some(boxes) = self.mods.mods.entity_renderer(entity_type) {
            self.draw_boxes(draw, boxes, render);
            return true;
        }
        let _ = (entity_type, render, draw);
        false
    }

    /// `EntityRenderersEvent.AddLayers`: the mods' boxes over `entity_type`.
    pub(super) fn mod_entity_layers(
        &self,
        entity_type: &str,
        render: &NativeMobRender<'_>,
        draw: &mut BlockEntityDraw,
    ) {
        #[cfg(feature = "mods")]
        self.draw_boxes(draw, self.mods.mods.entity_layers(entity_type), render);
        let _ = (entity_type, render, draw);
    }

    /// API 123: whether `player` wears an item a mod draws.
    pub(super) fn mod_has_worn_layer(&self, player: &str) -> bool {
        #[cfg(feature = "mods")]
        return (self.mods.worn.get(player).into_iter().flatten())
            .any(|item| self.mods.mods.worn_layers(item).next().is_some());
        #[cfg(not(feature = "mods"))]
        {
            let _ = player;
            false
        }
    }

    /// API 123: the mods' boxes for what `player` wears in extra slots.
    pub(super) fn mod_worn_layers(
        &self,
        player: &str,
        render: &NativeMobRender<'_>,
        draw: &mut BlockEntityDraw,
    ) {
        #[cfg(feature = "mods")]
        for item in self.mods.worn.get(player).into_iter().flatten() {
            self.draw_boxes(draw, self.mods.mods.worn_layers(item), render);
        }
        let _ = (player, render, draw);
    }

    /// `RegisterMapDecorationRenderersEvent`: the sprite a vanilla decoration
    /// draws, or `None` when a mod hides it.
    pub(super) fn mod_decoration_sprite<'a>(&'a self, sprite: &'a str) -> Option<&'a str> {
        #[cfg(feature = "mods")]
        if self.mods.mods.wants_map_decorations()
            && let Some(kind) = super::maps::decoration_type(sprite)
        {
            match self.mods.mods.decoration_render(&format!("minecraft:{kind}")) {
                Some(DecorationRender::Hidden) => return None,
                Some(DecorationRender::Sprite(name)) => return Some(name),
                None => {}
            }
        }
        Some(sprite)
    }

    /// `RegisterClientTooltipComponentFactoriesEvent`: the size of the mod's
    /// component for `stack`.
    pub(super) fn mod_tooltip_image_size(&self, stack: &ItemStack) -> Option<[f32; 2]> {
        #[cfg(feature = "mods")]
        return self
            .mods
            .mods
            .tooltip_image(&stack.item)
            .map(|i| [i.width as f32, i.height as f32]);
        #[cfg(not(feature = "mods"))]
        {
            let _ = stack;
            None
        }
    }

    /// Draws that component with its top left at `origin`.
    pub(super) fn mod_tooltip_image_draw(
        &self,
        stack: &ItemStack,
        batch: &mut HudBatch,
        origin: [f32; 2],
    ) {
        #[cfg(feature = "mods")]
        if let Some(image) = self.mods.mods.tooltip_image(&stack.item) {
            for e in &image.elements {
                let (x, y) = (origin[0] + e.x as f32, origin[1] + e.y as f32);
                let (w, h) = (e.width as f32, e.height as f32);
                match &e.paint {
                    TooltipPaint::Fill(argb) => batch.fill(&self.gui.atlas, x, y, w, h, *argb),
                    TooltipPaint::Sprite(name) => {
                        if let Some(rect) = self.gui.atlas.sprites.get(name.as_str()).copied() {
                            batch.rect_uv(x, y, w, h, rect, u32::MAX);
                        }
                    }
                }
            }
        }
        let _ = (stack, batch, origin);
    }

    /// Fabric `PlayerPickItemEvents`: a server player's middle click in reach,
    /// before vanilla works out the stack. An unknown item or a count the item
    /// can't stack to leaves vanilla's result; a count of 0 picks nothing.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mod_pick_item(
        &mut self,
        player: u128,
        name: &str,
        from_entity: bool,
        pos: [i32; 3],
        entity_id: i32,
        include_data: bool,
    ) -> ModPick {
        #[cfg(feature = "mods")]
        if self.mods.server && self.remote.is_none() && self.mods.mods.wants_pick_item() {
            let target = if from_entity {
                PickTarget::Entity((self.picked_entity_type(entity_id), entity_id))
            } else {
                let state = self.world.block(pos[0], pos[1], pos[2]);
                PickTarget::Block((
                    self.res.facts().get(state).name.to_string(),
                    (pos[0], pos[1], pos[2]),
                ))
            };
            let event = PickEvent {
                player_uuid: super::server_mods::run::uuid_string(player),
                player_name: name.into(),
                dimension: self.dim.id().into(),
                target,
                include_data,
            };
            let (decision, components) = self.mods.mods.pick_item_stack(self.ticks, event);
            return match decision {
                PickDecision::Allow => ModPick::Vanilla,
                PickDecision::Cancel | PickDecision::Replace((_, 0)) => ModPick::Cancel,
                PickDecision::Replace((item, count)) => {
                    match self.items().get(&item).map(|i| i.max_stack) {
                        // A patch that does not decode leaves vanilla's result.
                        Some(max) if count <= max => match components {
                            None => ModPick::Replace(ItemStack::new(&item, count)),
                            components => super::server_mod_machines::decode_machine_stack(
                                &horizon_mods::MachineStack {
                                    item,
                                    count,
                                    components,
                                },
                            )
                            .map_or(ModPick::Vanilla, ModPick::Replace),
                        },
                        _ => ModPick::Vanilla,
                    }
                }
            };
        }
        let _ = (player, name, from_entity, pos, entity_id, include_data);
        ModPick::Vanilla
    }
}
