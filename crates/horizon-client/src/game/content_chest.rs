//! API 124: a content mod's declared chests (`container.chest` and `container.screen` of a block
//! file): their screen, model, lid and displayed items, and the upgrade of a placed chest
//! (`server-container-upgrade`).
use super::{Game, native_block_entity_draw::BlockEntityDraw};
use horizon_client::{
    block_entity_render::{Paint, draw_part},
    containers::ModBlockEntity,
    hud::HudBatch,
    items::ItemStack,
    mod_api::NativeScreen,
};
use horizon_items::item_nbt::{item_from_nbt, item_to_nbt};
use horizon_mods::content::{ContainerChest, ContainerScreen};
use horizon_world::{
    nbt::{Compound, Tag},
    registry::BlockStateId,
};

/// The displayed stacks in a chest's update tag.
const DISPLAY: &str = "HorizonDisplayItems";
/// Iron Chests' `MODEL_ITEMS`: where the displayed stacks turn, in blocks.
const DISPLAY_AT: [[f32; 3]; 8] = [
    [0.3, 0.45, 0.3],
    [0.7, 0.45, 0.3],
    [0.3, 0.45, 0.7],
    [0.7, 0.45, 0.7],
    [0.3, 0.1, 0.3],
    [0.7, 0.1, 0.3],
    [0.3, 0.1, 0.7],
    [0.7, 0.1, 0.7],
];

/// The slots of a declared screen.
pub(super) fn layout(s: &ContainerScreen, slots: usize) -> NativeScreen {
    let [x, y] = s.slots_at.map(f32::from);
    let columns = usize::from(s.columns).max(1);
    NativeScreen {
        width: s.width.into(),
        height: s.height.into(),
        slots: (0..slots)
            .map(|i| {
                Some([
                    x + (i % columns) as f32 * 18.0,
                    y + (i / columns) as f32 * 18.0,
                ])
            })
            .collect(),
        inventory_x: s.inventory_at[0].into(),
        inventory_y: s.inventory_at[1].into(),
        own_background: true,
        ..Default::default()
    }
}

/// The eight most numerous stacks of `items`, the same items counted together.
fn most_numerous(items: &[Option<ItemStack>]) -> Vec<ItemStack> {
    let mut out: Vec<ItemStack> = Vec::new();
    for stack in items.iter().flatten() {
        match out.iter_mut().find(|s| s.same_item_same_components(stack)) {
            Some(same) => same.count += stack.count,
            None => out.push(stack.clone()),
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.count));
    out.truncate(DISPLAY_AT.len());
    out
}

pub(super) fn display_tag(items: &[Option<ItemStack>]) -> Compound {
    let shown = most_numerous(items)
        .into_iter()
        .map(|s| item_to_nbt(&ItemStack { count: 1, ..s }))
        .collect();
    Compound::from([(DISPLAY.into(), Tag::List(shown))])
}

impl super::GameLevel<'_> {
    /// Whether `state` is a content mod's trapped chest.
    pub(super) fn content_trapped_chest(&self, state: BlockStateId) -> bool {
        self.registry.state(state).is_some_and(|s| {
            !s.name.starts_with("minecraft:")
                && horizon_client::containers::is_trapped_chest(&s.name)
        })
    }
}

impl Game<'_> {
    pub(super) fn draw_content_screen(
        &self,
        s: &ContainerScreen,
        batch: &mut HudBatch,
        [x, y]: [f32; 2],
    ) {
        let atlas = &self.gui.atlas;
        if let Some(r) = atlas.sprites.get(&s.background) {
            let (w, h) = (f32::from(s.width), f32::from(s.height));
            batch.sprite_region(atlas, &s.background, [x, y, w, h], r.w as f32, r.h as f32);
        }
    }

    /// `ChestRenderer.submit` with the chest's own texture, then its displayed stacks.
    // shortcut: rebuilt every frame while in view; keep the closed ones when a base has hundreds.
    pub(super) fn draw_content_chest(
        &self,
        chest: &ContainerChest,
        pos: [i32; 3],
        state: BlockStateId,
        entity: &ModBlockEntity,
        draw: &mut BlockEntityDraw,
    ) {
        let yaw = match self.native_block_state_property(state, "facing") {
            Some("west") => 90.0,
            Some("north") => 180.0,
            Some("east") => 270.0,
            _ => 0.0f32,
        };
        if let (Some(part), Some(sprite)) = (
            self.pack.item_renderer.part("chest"),
            self.gui.atlas.sprites.get(&chest.texture).copied(),
        ) {
            let open = 1.0 - (1.0 - self.chest_lid(pos, draw.partial)).powi(3);
            draw.push();
            draw.rotate_about([0.0, 1.0, 0.0], -yaw, [0.5; 3]);
            let paint = Paint {
                sprite,
                tint: 0xFF_FFFF,
                light: draw.light,
                lights: draw.lights(),
                glow: None,
            };
            let pose = draw.pose();
            draw_part(
                part,
                "root",
                pose,
                &|name, p| {
                    if name == "lid" || name == "lock" {
                        p[3] = -(open * std::f32::consts::FRAC_PI_2);
                    }
                },
                paint,
                draw.vertices_mut(),
            );
            draw.pop();
        }
        if !chest.display_items {
            return;
        }
        let Some(Tag::List(shown)) = entity.nbt.get(&DISPLAY.into()) else {
            return;
        };
        // A turn every 0x3FFF milliseconds.
        let ticks = draw.game_time.rem_euclid(1 << 20) as f32 + draw.partial;
        let turn = (ticks * 360.0 / 327.68) % 360.0;
        for (i, (stack, at)) in shown.iter().zip(DISPLAY_AT).enumerate() {
            let Some(stack) = item_from_nbt(stack) else {
                continue;
            };
            draw.push();
            draw.translate(at);
            draw.rotate_about([0.0, 1.0, 0.0], turn, [0.0; 3]);
            draw.scale([3.0 / 16.0; 3]);
            self.native_draw_item(
                draw,
                &stack,
                horizon_assets::item_model::DisplayContext::None,
                None,
                i as i32,
            );
            draw.pop();
        }
    }
}

#[cfg(feature = "mods")]
mod upgrade {
    use super::super::{lan::LanHost, render_control::parse_state, server_mods::run::uuid_string};
    use super::*;
    use horizon_client::{
        containers::{BlockEntity, content_container},
        lan::menu::Slots,
    };
    use horizon_mods::ContainerUpgrade;

    impl Game<'_> {
        /// Turns the container at `plan.pos` into another block with every stack, its custom
        /// name and its facing kept, for one of the upgrade item in the player's hand. It is all
        /// or nothing: a refusal leaves the block, its items and the hand as they were.
        pub(in crate::game) fn apply_mod_container_upgrade(
            &mut self,
            plan: &ContainerUpgrade,
            mut host: Option<&mut LanHost>,
        ) -> Result<(), String> {
            let key = (plan.pos.x, plan.pos.y, plan.pos.z);
            // Anyone looking in, a spectator too: their menu has the old size.
            let open = |menu: &Slots| match menu {
                Slots::Block(k) => *k == key,
                Slots::Double(a, b) => *a == key || *b == key,
                _ => false,
            };
            if self.lid_openers.get(&key).is_some_and(|n| *n > 0)
                || self.container == Some(key)
                || host.as_deref().or(self.lan.as_ref()).is_some_and(|h| {
                    h.hub.guests.iter().any(|g| {
                        g.dimension == plan.dimension
                            && g.menu.as_ref().is_some_and(|m| open(&m.slots))
                    })
                })
            {
                return Err("the container is open".into());
            }
            let mut result = Err("unknown or offline player".into());
            self.with_mod_player(host.as_deref_mut(), &plan.player, |g| {
                result = g.upgrade_container(plan);
            });
            if result.is_ok()
                && let Some(host) = host.or(self.lan.as_mut())
                && let Some(i) = host
                    .hub
                    .guests
                    .iter()
                    .position(|g| g.placed && uuid_string(g.uuid) == plan.player)
            {
                host.hub.send_inventory(i);
            }
            result
        }

        /// The upgrade as the acting player.
        fn upgrade_container(&mut self, plan: &ContainerUpgrade) -> Result<(), String> {
            let pos = [plan.pos.x, plan.pos.y, plan.pos.z];
            let key = (pos[0], pos[1], pos[2]);
            if self.dim.id() != plan.dimension || !self.world.loaded(pos[0], pos[2]) {
                return Err(
                    "the player is in another dimension, or the chunk is not loaded".into(),
                );
            }
            let reach = self.reach() + 1.0;
            if self.spectator()
                || !self.eye_position().is_some_and(|eye| {
                    horizon_client::lan::guest::within_block_range(eye, reach, pos)
                })
            {
                return Err("the player cannot reach the container".into());
            }
            let registry = self.pack.assets.registry;
            let from = parse_state(registry, &plan.from_state).map_err(|e| e.to_string())?;
            let to = parse_state(registry, &plan.to_state).map_err(|e| e.to_string())?;
            if self.world.block(pos[0], pos[1], pos[2]) != from || from == to {
                return Err("the block changed".into());
            }
            let old_name = self.res.facts().get(from).name.clone();
            let new_name = self.res.facts().get(to).name.clone();
            let size = content_container(&new_name)
                .ok_or("the new block declares no container")?
                .container
                .slots;
            let hand = self.selected;
            if !self.inventory[hand]
                .as_ref()
                .is_some_and(|s| *s.item == *plan.item && s.count > 0)
            {
                return Err("the player does not hold the upgrade item".into());
            }
            if self.world.block_lock(key).is_some() {
                return Err("the container is locked".into());
            }
            let slots = match self.world.block_entities.get(&key) {
                Some(BlockEntity::Chest(items)) => items,
                Some(BlockEntity::Mod(m)) if content_container(&m.id).is_some() => &m.items,
                _ => return Err("no item container there".into()),
            };
            if slots.iter().skip(size).any(Option::is_some) {
                return Err("the new container is too small for the items".into());
            }
            // A generated chest's loot is rolled for this player and is plain items from here.
            self.unpack_opened_loot(key, &old_name);
            let name = self.world.block_names.get(&key).cloned();
            let Some(BlockEntity::Mod(mut new)) = self.new_block_entity(&new_name) else {
                return Err("the new block has no container".into());
            };
            // Taken out first, so removing the old block has nothing to drop.
            let mut items: Vec<_> = self
                .world
                .block_entities
                .get_mut(&key)
                .map(|e| e.slots_mut().iter_mut().map(Option::take).collect())
                .unwrap_or_default();
            if let Err(e) = self.level_set(pos, to) {
                log::warn!("Horizon: after a container upgrade at {pos:?}: {e:?}");
            }
            if self.world.block(pos[0], pos[1], pos[2]) != to {
                // Something refused or replaced the change: the items go back, or drop there.
                match self.world.block_entities.get_mut(&key) {
                    Some(e) if e.slots().len() == items.len() => {
                        e.slots_mut().swap_with_slice(&mut items);
                        if let Some(name) = name {
                            self.world.block_names.insert(key, name);
                        }
                    }
                    _ => {
                        let at = horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]);
                        self.with_level(|_, level, _| level.drop_lost_contents(at, items));
                    }
                }
                self.world.modified.insert((pos[0] >> 4, pos[2] >> 4));
                return Err("the block could not be replaced".into());
            }
            items.resize(size.max(items.len()), None);
            items.truncate(size);
            new.items = items;
            self.world.block_entities.insert(key, BlockEntity::Mod(new));
            if let Some(name) = name {
                self.world.block_names.insert(key, name);
            }
            self.container_changed(key);
            self.native_block_entity_sync(pos);
            if !self.creative
                && let Some(stack) = self.inventory[hand].as_mut()
            {
                stack.count -= 1;
                if stack.count == 0 {
                    self.inventory[hand] = None;
                }
            }
            Ok(())
        }
    }
}

#[cfg(all(test, feature = "mods"))]
#[path = "content_chest_tests.rs"]
mod tests;
