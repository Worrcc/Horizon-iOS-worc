//! API 49: server mods' block entity attachments on content blocks. The data
//! lives in the mod block entity's saved compound (`ModBlockEntity::attachment`),
//! so chunk saves, unloads and loads carry it with the block's items.
use super::{Game, lan::LanHost, server_mods::run::state_string};
use glam::Mat4;
use horizon_client::{
    containers::{
        AttachedAnimation, BlockEntity, ModAttachment, ModBlockEntity, ModBlockEntityFields,
    },
    fast_hash::FxHashMap,
    items::ItemStack,
    mesher::Vertex,
    mobs::{Part, anim::Poses, keyframes::Animation},
    mod_api::NativeUseTarget,
    world::World,
};
use horizon_core::geometry::Direction;
use horizon_mods::{
    BlockChangePos, BlockEntityImage, BlockEntityOp, BlockEntityState, BlockEntityTick, FakeFace,
    FakePlayerAction, FakePlayerRequest,
};
use std::{collections::HashMap, path::Path, sync::Arc};

/// API 51: the most bones, cube faces and file bytes a block entity's model may have.
const MODEL_BONES: usize = 128;
const MODEL_FACES: usize = 6 * 1024;
const MODEL_BYTES: u64 = 1 << 20;
/// Models baked at once (`KeptGeometry::models`); past it the cache starts over.
const MODELS_KEPT: usize = 256;

/// API 54: the most animations, keyframes per bone's channel and file bytes
/// of a block entity model's animation file (bones as `MODEL_BONES`).
const ANIMATIONS: usize = 64;
const ANIMATION_KEYFRAMES: usize = 256;
const ANIMATION_BYTES: u64 = 1 << 20;
/// API 54: a model's animations by name, never looping themselves (the
/// sampler wraps time), with the file's own mode: 1 once, 2 repeat, 3 hold.
pub(super) type ModelAnimations = HashMap<String, (Animation, u8)>;

/// API 54: `model`'s `assets/<ns>/animations/<path>.animation.json`, within
/// the caps, every time and value finite.
fn load_model_animations(root: &Path, model: &str) -> Result<ModelAnimations, String> {
    let (ns, path) = model.split_once(':').ok_or("model is <namespace>:<path>")?;
    let file = format!("assets/{ns}/animations/{path}.animation.json");
    horizon_mods::content::check_path(&file)?;
    let file = root.join(file);
    let len = std::fs::metadata(&file).map_err(|e| e.to_string())?.len();
    if len > ANIMATION_BYTES {
        return Err("animation file over 1 MiB".into());
    }
    let bytes = std::fs::read(&file).map_err(|e| e.to_string())?;
    let json: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    parse_model_animations(&json)
}
fn parse_model_animations(json: &serde_json::Value) -> Result<ModelAnimations, String> {
    let all = horizon_client::mobs::bedrock_anim::parse(json)?;
    if all.len() > ANIMATIONS {
        return Err("over 64 animations".into());
    }
    let finite = |v: [f32; 3]| v.iter().all(|x| x.is_finite());
    let mut out = HashMap::new();
    for (name, mut a) in all {
        if a.bones.len() > MODEL_BONES {
            return Err(format!("{name}: over 128 bones"));
        }
        if !(a.length.is_finite() && a.length >= 0.0) {
            return Err(format!("{name}: bad animation_length"));
        }
        for k in a.bones.iter().flat_map(|b| &b.1) {
            if k.keyframes.len() > ANIMATION_KEYFRAMES {
                return Err(format!("{name}: over 256 keyframes in a channel"));
            }
            if !k
                .keyframes
                .iter()
                .all(|f| f.time.is_finite() && f.time >= 0.0 && finite(f.pre) && finite(f.post))
            {
                return Err(format!(
                    "{name}: a keyframe time or value is not a finite number"
                ));
            }
        }
        let mode = match &json["animations"][&name]["loop"] {
            serde_json::Value::Bool(true) => 2,
            serde_json::Value::String(s) if s == "hold_on_last_frame" => 3,
            _ => 1,
        };
        a.looping = false;
        out.insert(name, (a, mode));
    }
    Ok(out)
}

/// API 54: where in an animation `length` seconds long (ms) a block entity's
/// `a` is at game time `now` plus `partial`, played as `a.mode` or else the
/// file's `file_mode`; None once it ended playing once.
fn animation_millis(
    a: &AttachedAnimation,
    file_mode: u8,
    length: f32,
    now: i64,
    partial: f32,
) -> Option<i64> {
    // f64: an animation started days of game time ago still moves smoothly.
    let ticks = (now.wrapping_sub(a.start) as f64 + f64::from(partial)).max(0.0);
    let ms = ticks * 50.0 * f64::from(a.speed);
    let end = f64::from(length) * 1000.0;
    match if a.mode == 0 { file_mode } else { a.mode } {
        2 if end > 0.0 => Some((ms % end) as i64),
        _ if ms <= end => Some(ms as i64),
        2 | 3 => Some(end as i64),
        _ => None,
    }
}

/// API 51: a loaded content mod's `assets/<ns>/geo/<path>.geo.json` for `model`.
fn attached_model_file(root: &Path, model: &str) -> Result<std::path::PathBuf, String> {
    let (ns, path) = model.split_once(':').ok_or("model is <namespace>:<path>")?;
    let file = format!("assets/{ns}/geo/{path}.geo.json");
    horizon_mods::content::check_path(&file)?;
    if !horizon_client::mod_content::namespaces(root)
        .iter()
        .any(|n| n == ns)
    {
        return Err(format!("{ns} is no loaded content mod's namespace"));
    }
    let file = root.join(file);
    if !file.is_file() {
        return Err(format!("no model {model}"));
    }
    Ok(file)
}

/// API 51: `model` baked as an entity's own model is (`mobs::geo`), within the caps.
fn load_attached_model(root: &Path, model: &str) -> Result<Part, String> {
    let file = attached_model_file(root, model)?;
    let len = std::fs::metadata(&file).map_err(|e| e.to_string())?.len();
    if len > MODEL_BYTES {
        return Err("model file over 1 MiB".into());
    }
    let bytes = std::fs::read(&file).map_err(|e| e.to_string())?;
    let json = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let part = horizon_client::mobs::geo::parse(&json)?;
    fn count(p: &Part) -> (usize, usize) {
        p.children
            .iter()
            .map(count)
            .fold((1, p.polygons.len()), |a, b| (a.0 + b.0, a.1 + b.1))
    }
    let (bones, faces) = count(&part);
    // The root part holds the root bones and is no bone itself.
    if bones - 1 > MODEL_BONES || faces > MODEL_FACES {
        return Err("model over 128 bones or 1024 cubes".into());
    }
    Ok(part)
}

/// API 54: `part` posed by `animation` (played from `file`, when that holds its
/// name) at game time `now` plus `partial`, then drawn at `base` into `out`. A
/// name not in the file draws the model in its rest pose.
#[allow(clippy::too_many_arguments)]
fn draw_attached(
    part: &Part,
    file: Option<&ModelAnimations>,
    animation: Option<&AttachedAnimation>,
    now: i64,
    partial: f32,
    base: Mat4,
    uv: [f32; 4],
    light: u32,
    out: &mut Vec<Vertex>,
) {
    let mut poses = Poses::new(part);
    if let (Some(a), Some(file)) = (animation, file)
        && let Some((anim, mode)) = file.get(&a.name)
        && let Some(ms) = animation_millis(a, *mode, anim.length, now, partial)
    {
        anim.apply(ms, 1.0, &mut poses);
    }
    horizon_client::mobs::render::draw(part, base, &poses, uv, 0xFFFF_FFFF, light, 0, out);
}

/// API 51: where a block entity's model sits in the block (blocks from its
/// lower north-west corner): the Bedrock origin at the middle of its floor,
/// x mirrored as GeckoLib draws, in vanilla's y-down model space.
fn attached_model_base() -> Mat4 {
    Mat4::from_translation(glam::Vec3::new(0.5, 1.5, 0.5))
        * Mat4::from_scale(glam::Vec3::new(-1.0, -1.0, 1.0))
}

pub(super) type BlockEntitySnapshot =
    HashMap<(String, (i32, i32, i32)), Result<BlockEntityImage, String>>;

/// Every loaded attachment of `world`, readable or not (a newer version
/// errors for every mod, so none can overwrite it).
fn attachments(
    world: &World,
) -> impl Iterator<Item = ((i32, i32, i32), Result<ModAttachment, String>)> + '_ {
    world.block_entities.iter().filter_map(|(&pos, entity)| {
        let BlockEntity::Mod(m) = entity else {
            return None;
        };
        if !world.loaded(pos.0, pos.2) {
            return None;
        }
        m.attachment().transpose().map(|a| (pos, a))
    })
}

impl Game<'_> {
    pub(super) fn mod_block_entity_snapshot(&self) -> BlockEntitySnapshot {
        let mut out = HashMap::new();
        let mut add = |dimension: &str, world: &World| {
            for (pos, a) in attachments(world) {
                let image = a.map(|a| BlockEntityImage {
                    owner: a.owner,
                    state: BlockEntityState {
                        slots: a.slots,
                        data: a.data,
                        ticking: a.ticking,
                    },
                });
                out.insert((dimension.to_owned(), pos), image);
            }
        };
        add(self.dim.id(), &self.world);
        for (dimension, world) in self.levels.all_parked_worlds() {
            add(dimension.id(), world);
        }
        out
    }
    pub(super) fn mod_block_entity_tick_snapshot(&self) -> Vec<BlockEntityTick> {
        let mut out = Vec::new();
        let mut add = |dimension: &str, world: &World| {
            for (pos, a) in attachments(world) {
                if let Ok(a) = a
                    && a.ticking
                {
                    out.push(BlockEntityTick {
                        dimension: dimension.to_owned(),
                        pos,
                        state: state_string(
                            self.pack.assets.registry,
                            world.block(pos.0, pos.1, pos.2),
                        ),
                        owner: a.owner,
                    });
                }
            }
        };
        add(self.dim.id(), &self.world);
        for (dimension, world) in self.levels.all_parked_worlds() {
            add(dimension.id(), world);
        }
        out
    }
    /// Recheck and apply one queued change in the current level.
    pub(super) fn apply_mod_block_entity(
        &mut self,
        write: horizon_mods::BlockEntityWrite,
    ) -> Result<(), String> {
        let p = write.pos;
        if !self.world.loaded(p.x, p.z) {
            return Err("block entity unloaded".into());
        }
        let state = state_string(self.pack.assets.registry, self.world.block(p.x, p.y, p.z));
        let block = state.split('[').next().unwrap_or(&state);
        if let BlockEntityOp::Model(Some((model, _))) = &write.op {
            attached_model_file(&self.options.resources, model)?;
        }
        if let BlockEntityOp::Menu(n) = write.op
            && n as usize > menu_data_slots(block)
        {
            return Err(format!("{block}'s menu has fewer than {n} data slots"));
        }
        apply(
            &mut self.world,
            (p.x, p.y, p.z),
            block,
            &write.mod_id,
            write.op,
        )?;
        self.world.modified.insert((p.x >> 4, p.z >> 4));
        Ok(())
    }
}

/// API 51/54: `entity`'s bound model and animation (`set-model`,
/// `set-animation`) drawn under `draw`'s pose, with its texture's atlas rect
/// from `sprite`; false when there is no model, the texture is absent or the
/// model does not load (logged once per model). True when it is animated, so
/// it is drawn again each frame. Kept apart from `Game` so tests can run the
/// renderer without a GPU or a window.
fn draw_attached_model_with(
    entity: &ModBlockEntity,
    sprite: impl FnOnce(&str) -> Option<horizon_client::hud::Rect>,
    root: &Path,
    models: &mut FxHashMap<String, Option<Arc<Part>>>,
    animations: &mut FxHashMap<String, Option<Arc<ModelAnimations>>>,
    draw: &mut super::native_block_entity_draw::BlockEntityDraw,
) -> bool {
    let Ok(Some(ModAttachment {
        model: Some((model, texture)),
        animation,
        ..
    })) = entity.attachment()
    else {
        return false;
    };
    let Some(r) = sprite(&texture) else {
        return false;
    };
    if models.len() >= MODELS_KEPT && !models.contains_key(&model) {
        models.clear();
    }
    let part = models.entry(model.clone()).or_insert_with_key(|model| {
        load_attached_model(root, model)
            .inspect_err(|e| log::warn!("Horizon: block entity model {model}: {e}"))
            .ok()
            .map(Arc::new)
    });
    let Some(part) = part.clone() else {
        return false;
    };
    let animated = animation.is_some();
    let mut file = None;
    if animation.is_some() {
        if animations.len() >= MODELS_KEPT && !animations.contains_key(&model) {
            animations.clear();
        }
        // The file loads (or fails) once per model.
        let loaded = animations.entry(model).or_insert_with_key(|model| {
            load_model_animations(root, model)
                .inspect_err(|e| log::warn!("Horizon: block entity animations {model}: {e}"))
                .ok()
                .map(Arc::new)
        });
        file = loaded.clone();
    }
    let base = draw.pose() * attached_model_base();
    draw_attached(
        &part,
        file.as_deref(),
        animation.as_ref(),
        draw.game_time,
        draw.partial,
        base,
        [r.u0, r.v0, r.u1, r.v1],
        draw.light,
        draw.vertices_mut(),
    );
    animated
}

impl Game<'_> {
    /// API 51: the model a server mod bound to `entity` (`set-model`), drawn
    /// under `draw`'s pose; nothing when there is none, its texture is not
    /// in the atlas or it does not load (logged once per model).
    /// API 54: posed by its animation (`set-animation`), if one plays.
    /// True when it is animated, so it is drawn again each frame.
    pub(super) fn draw_attached_model(
        &self,
        models: &mut FxHashMap<String, Option<Arc<Part>>>,
        animations: &mut FxHashMap<String, Option<Arc<ModelAnimations>>>,
        entity: &ModBlockEntity,
        draw: &mut super::native_block_entity_draw::BlockEntityDraw,
    ) -> bool {
        let sprites = &self.gui.atlas.sprites;
        draw_attached_model_with(
            entity,
            |texture| sprites.get(texture).copied(),
            &self.options.resources,
            models,
            animations,
            draw,
        )
    }
}

impl Game<'_> {
    /// API 49: a machine's fake player use or break, on the server's thread
    /// while the guest waits. Never while a player acts: the fake player
    /// borrows the server's player state (`native_use_as_player`).
    pub(super) fn wasm_fake_player(
        &mut self,
        request: FakePlayerRequest,
        mut host: Option<&mut LanHost>,
    ) -> Result<bool, String> {
        if self.player.is_some() || self.lan_acting.is_some() {
            return Err("a player is acting: use the fake player from block-entity-ticked".into());
        }
        let old = self.dim;
        self.enter_level(host.as_deref_mut(), super::Dim::from_id(&request.dimension))
            .map_err(|e| format!("{e:?}"))?;
        let result = self.fake_player_here(request);
        self.enter_level(host, old).map_err(|e| format!("{e:?}"))?;
        result
    }
    fn fake_player_here(&mut self, r: FakePlayerRequest) -> Result<bool, String> {
        let (m, p) = (r.machine, r.pos);
        let key = (m.x, m.y, m.z);
        if !self.world.loaded(m.x, m.z) || !self.world.loaded(p.x, p.z) {
            return Err("unloaded position".into());
        }
        let Some(BlockEntity::Mod(e)) = self.world.block_entities.get(&key) else {
            return Err("no machine block entity".into());
        };
        if !matches!(e.attachment(), Ok(Some(a)) if a.owner == r.mod_id) {
            return Err("no block entity attached by this mod at the machine".into());
        }
        let slots = e.items.len();
        let slot = |s: u32| {
            (s as usize)
                .lt(&slots)
                .then_some(s as usize)
                .ok_or_else(|| "slot out of range".to_owned())
        };
        let toward = toward(m, p);
        let target = [p.x, p.y, p.z];
        match r.action {
            FakePlayerAction::Use { slot: s, face } => {
                let s = slot(s)?;
                let face = direction(face);
                let Some(BlockEntity::Mod(e)) = self.world.block_entities.get_mut(&key) else {
                    unreachable!("checked above");
                };
                let stack = e.items[s].take().ok_or("empty slot")?;
                self.container_changed(key);
                let (eye, yaw, pitch, point) = fake_view(target, face);
                let used = self.native_use_as_player(
                    stack.clone(),
                    eye,
                    yaw,
                    pitch,
                    NativeUseTarget::Block {
                        pos: target,
                        face,
                        point,
                    },
                    false,
                );
                // Nothing used: the whole stack goes back.
                let (held, other, consumed) = match &used {
                    Some(u) => (u.held.clone(), u.other.clone(), Ok(u.consumed)),
                    None => (
                        Some(stack),
                        Vec::new(),
                        Err("fake player unavailable here".into()),
                    ),
                };
                let entity = match self.world.block_entities.get_mut(&key) {
                    Some(BlockEntity::Mod(e)) => Some(&mut e.items),
                    _ => None,
                };
                let rest = put_back(entity, s, held, other);
                self.container_changed(key);
                self.store_or_drop(key, toward, rest, [m.x, m.y, m.z]);
                consumed
            }
            FakePlayerAction::Break { tool_slot } => {
                let tool: Option<ItemStack> = match tool_slot {
                    Some(s) => e.items[slot(s)?].clone(),
                    None => None,
                };
                if self
                    .res
                    .facts()
                    .get(self.world.block(p.x, p.y, p.z))
                    .hardness
                    < 0.
                {
                    return Err("unbreakable block".into());
                }
                let drops = self
                    .native_machine_destroy_block(target, tool.as_ref(), true)
                    .ok_or("air or unavailable block")?;
                self.store_or_drop(key, toward, drops, target);
                Ok(true)
            }
        }
    }
    /// Into the machine through its side `face` as a hopper would, else
    /// dropped at `spill` (`pop_resource`, the destroy path's own).
    fn store_or_drop(
        &mut self,
        machine: (i32, i32, i32),
        face: Direction,
        stacks: Vec<ItemStack>,
        spill: [i32; 3],
    ) {
        for stack in stacks {
            if let Some(rest) =
                self.insert_stack_through([machine.0, machine.1, machine.2], face, stack)
            {
                self.pop_resource(spill, rest);
            }
        }
    }
}

/// What a fake use leaves: `held` back into its emptied slot when that slot is
/// still there and empty; the rest (with `other`) for the caller to store or
/// drop. Every stack given comes back once, in the slot or in the list.
fn put_back(
    items: Option<&mut Vec<Option<ItemStack>>>,
    slot: usize,
    held: Option<ItemStack>,
    mut other: Vec<ItemStack>,
) -> Vec<ItemStack> {
    let held = held.filter(|s| s.count > 0);
    match (items.and_then(|i| i.get_mut(slot)), held) {
        (Some(place @ None), Some(held)) => *place = Some(held),
        (_, Some(held)) => other.insert(0, held),
        (_, None) => {}
    }
    other.retain(|s| s.count > 0);
    other
}
fn direction(face: FakeFace) -> Direction {
    match face {
        FakeFace::Down => Direction::Down,
        FakeFace::Up => Direction::Up,
        FakeFace::North => Direction::North,
        FakeFace::South => Direction::South,
        FakeFace::West => Direction::West,
        FakeFace::East => Direction::East,
    }
}
/// The machine's side facing `to`, along the longest axis.
fn toward(from: BlockChangePos, to: BlockChangePos) -> Direction {
    let d = [to.x - from.x, to.y - from.y, to.z - from.z];
    let axis = (0..3).max_by_key(|&i| (d[i].abs(), 2 - i)).unwrap_or(1);
    match (axis, d[axis] > 0) {
        (0, true) => Direction::East,
        (0, false) => Direction::West,
        (1, true) => Direction::Up,
        (1, false) => Direction::Down,
        (_, true) => Direction::South,
        (_, false) => Direction::North,
    }
}
/// Where a fake player clicks block `pos` on `face`: that face's centre, its
/// eyes out along the face far enough that its body (0.6 wide, 1.8 tall, eyes
/// at 1.62) keeps clear of the block a placement fills, looking straight at
/// it (Minecraft yaw: 0 south, 90 west; pitch 90 down). Within 4.5 reach.
fn fake_view(pos: [i32; 3], face: Direction) -> ([f64; 3], f32, f32, [f64; 3]) {
    let n = face.normal();
    let point = [0, 1, 2].map(|i| f64::from(pos[i]) + 0.5 + f64::from(n[i]) * 0.5);
    let out = match face {
        Direction::Up => 2.7,
        Direction::Down => 1.3,
        _ => 1.5,
    };
    let eye = [0, 1, 2].map(|i| point[i] + f64::from(n[i]) * out);
    let (yaw, pitch) = match face {
        Direction::Down => (0., -90.),
        Direction::Up => (0., 90.),
        Direction::North => (0., 0.),
        Direction::South => (180., 0.),
        Direction::West => (-90., 0.),
        Direction::East => (90., 0.),
    };
    (eye, yaw, pitch, point)
}

/// How many data slots the menu of content block `block`'s container takes:
/// a furnace menu's 4, a content menu type's own count, else none. More would
/// reach a client's menu past its `ContainerData` and fail there.
fn menu_data_slots(block: &str) -> usize {
    let Some(menu) = horizon_client::containers::content_container(block)
        .and_then(|c| c.container.menu.as_deref())
    else {
        return 0;
    };
    match menu {
        "minecraft:furnace" | "minecraft:blast_furnace" | "minecraft:smoker" => 4,
        menu => horizon_client::containers::mod_menu_type(menu).map_or(0, |t| t.data_slots),
    }
}

/// The world-side rules, apart from `Game` so tests can run them.
fn apply(
    world: &mut World,
    key: (i32, i32, i32),
    block: &str,
    owner: &str,
    op: BlockEntityOp,
) -> Result<(), String> {
    let made = match world.block_entities.get(&key) {
        _ if block.starts_with("minecraft:") || block.is_empty() => {
            return Err("not a content mod block".into());
        }
        None if matches!(op, BlockEntityOp::Attach { .. }) => {
            let fields = ModBlockEntityFields {
                id: block.to_owned(),
                ..Default::default()
            };
            world
                .block_entities
                .insert(key, BlockEntity::Mod(Box::new(fields.into())));
            true
        }
        Some(BlockEntity::Mod(_)) => false,
        None => return Err("no block entity".into()),
        Some(_) => return Err("block has another kind of block entity".into()),
    };
    let now = world.game_time;
    let Some(BlockEntity::Mod(m)) = world.block_entities.get_mut(&key) else {
        unreachable!("checked above");
    };
    let old = match m.attachment() {
        Ok(Some(a)) if a.owner != owner => Err("block entity attached by another mod".to_owned()),
        Ok(None) if !made && !matches!(op, BlockEntityOp::Attach { .. }) => {
            Err("no block entity attached by this mod".to_owned())
        }
        old => old,
    };
    let old = match old {
        Ok(old) => old,
        Err(e) => {
            if made {
                world.block_entities.remove(&key);
            }
            return Err(e);
        }
    };
    let mut a = old.unwrap_or_else(|| ModAttachment {
        owner: owner.to_owned(),
        made,
        ..Default::default()
    });
    match op {
        BlockEntityOp::Attach { ticking } => a.ticking = ticking,
        BlockEntityOp::Slots(slots) => a.slots = slots,
        BlockEntityOp::Data(data) => a.data = data,
        BlockEntityOp::Menu(n) => a.menu = n,
        BlockEntityOp::Model(model) => {
            if a.model != model {
                a.animation = None;
            }
            a.model = model;
        }
        BlockEntityOp::Animation(Some(_)) if a.model.is_none() => {
            return Err("no model bound to animate".into());
        }
        BlockEntityOp::Animation(anim) => {
            a.animation = anim.map(|x| AttachedAnimation {
                name: x.name,
                start: now,
                speed: x.speed,
                mode: match x.loop_mode {
                    None => 0,
                    Some(horizon_mods::AnimationLoop::Once) => 1,
                    Some(horizon_mods::AnimationLoop::Repeat) => 2,
                    Some(horizon_mods::AnimationLoop::Hold) => 3,
                },
            })
        }
        BlockEntityOp::Detach => {
            m.set_attachment(None)?;
            // Only an entity made for this attachment and left empty goes.
            if a.made && m.nbt.is_empty() && m.items.iter().all(Option::is_none) {
                world.block_entities.remove(&key);
            }
            return Ok(());
        }
    }
    m.set_attachment(Some(&a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::{
        items::ItemStack,
        save::{decode_block_entity, encode_block_entity},
    };
    use horizon_world::nbt::Tag;

    const KEY: (i32, i32, i32) = (1, 64, 2);
    fn world() -> World {
        World::new(horizon_world::registry::BlockStateId(0), 0)
    }
    fn items() -> Vec<Option<ItemStack>> {
        vec![
            Some(ItemStack::new("minecraft:diamond", 7)),
            None,
            Some(ItemStack::new("minecraft:iron_ingot", 64)),
        ]
    }
    fn container(world: &mut World) {
        let fields = ModBlockEntityFields {
            id: "demo:crusher".into(),
            items: items(),
            ..Default::default()
        };
        world
            .block_entities
            .insert(KEY, BlockEntity::Mod(Box::new(fields.into())));
    }
    fn get(world: &World) -> Option<&horizon_client::containers::ModBlockEntity> {
        match world.block_entities.get(&KEY) {
            Some(BlockEntity::Mod(m)) => Some(m),
            _ => None,
        }
    }
    /// Through the chunk save codec and the network NBT bytes and back.
    fn save_and_load(entity: &BlockEntity) -> BlockEntity {
        let saved = encode_block_entity(KEY, entity, "demo:crusher");
        let bytes = horizon_world::nbt::write_network(&saved, Default::default()).unwrap();
        let (tag, _) = horizon_world::nbt::read_network(&bytes, Default::default()).unwrap();
        let (pos, back) = decode_block_entity(&tag).unwrap();
        assert_eq!(pos, KEY);
        back
    }

    #[test]
    fn api49_attach_write_detach_on_a_plain_content_block() {
        let mut w = world();
        let op = |w: &mut World, owner: &str, op| apply(w, KEY, "demo:lamp", owner, op);
        assert!(op(&mut w, "a", BlockEntityOp::Slots(vec![1])).is_err());
        assert!(
            apply(
                &mut w,
                KEY,
                "minecraft:stone",
                "a",
                BlockEntityOp::Attach { ticking: true }
            )
            .is_err()
        );
        op(&mut w, "a", BlockEntityOp::Attach { ticking: true }).unwrap();
        assert_eq!(get(&w).unwrap().id, "demo:lamp");
        // Nothing to drop when it breaks: no items appear from nowhere.
        assert!(w.block_entities.get(&KEY).unwrap().slots().is_empty());
        op(&mut w, "a", BlockEntityOp::Slots(vec![3, 4])).unwrap();
        op(&mut w, "a", BlockEntityOp::Data(vec![1, 2, 3])).unwrap();
        assert!(op(&mut w, "b", BlockEntityOp::Slots(vec![9])).is_err());
        assert!(op(&mut w, "b", BlockEntityOp::Attach { ticking: false }).is_err());
        let a = get(&w).unwrap().attachment().unwrap().unwrap();
        assert_eq!(
            (a.owner.as_str(), a.slots, a.data, a.ticking, a.made),
            ("a", vec![3, 4], vec![1, 2, 3], true, true)
        );
        // Re-attaching changes only the tick flag.
        op(&mut w, "a", BlockEntityOp::Attach { ticking: false }).unwrap();
        let a = get(&w).unwrap().attachment().unwrap().unwrap();
        assert_eq!((a.slots, a.ticking), (vec![3, 4], false));
        // The entity made for it goes with it.
        op(&mut w, "a", BlockEntityOp::Detach).unwrap();
        assert!(w.block_entities.get(&KEY).is_none());
        assert!(op(&mut w, "a", BlockEntityOp::Detach).is_err());
    }

    #[test]
    fn api49_items_are_conserved_across_attach_save_load_and_detach() {
        let mut w = world();
        container(&mut w);
        let op = |w: &mut World, op| apply(w, KEY, "demo:crusher", "a", op);
        op(&mut w, BlockEntityOp::Attach { ticking: true }).unwrap();
        op(&mut w, BlockEntityOp::Slots(vec![50, 200])).unwrap();
        op(&mut w, BlockEntityOp::Data(vec![7; 4096])).unwrap();
        // What a break drops (`remove_entity` spills `BlockEntity::slots`).
        assert_eq!(w.block_entities.get(&KEY).unwrap().slots(), items());
        // Save then load (a chunk unload and reload uses the same codec).
        let entity = w.block_entities.get(&KEY).unwrap().clone();
        let back = save_and_load(&entity);
        let BlockEntity::Mod(m) = &back else {
            panic!("not a mod block entity")
        };
        assert_eq!(m.items, items());
        let a = m.attachment().unwrap().unwrap();
        assert_eq!(
            (a.slots, a.data.len(), a.made),
            (vec![50, 200], 4096, false)
        );
        // Twice over: nothing grows or shrinks.
        let BlockEntity::Mod(again) = save_and_load(&back) else {
            panic!("not a mod block entity")
        };
        assert_eq!(&again, m);
        // Detaching keeps the container and every item.
        w.block_entities.insert(KEY, back);
        op(&mut w, BlockEntityOp::Detach).unwrap();
        let m = get(&w).unwrap();
        assert_eq!(m.items, items());
        assert_eq!(m.attachment(), Ok(None));
    }

    #[test]
    fn api49_a_bound_menu_follows_the_slots_through_save_and_load() {
        let mut w = world();
        container(&mut w);
        let op = |w: &mut World, op| apply(w, KEY, "demo:crusher", "a", op);
        assert!(op(&mut w, BlockEntityOp::Menu(4)).is_err());
        op(&mut w, BlockEntityOp::Attach { ticking: false }).unwrap();
        op(&mut w, BlockEntityOp::Slots(vec![10, 20, 30, 40])).unwrap();
        assert!(get(&w).unwrap().data.is_empty());
        op(&mut w, BlockEntityOp::Menu(4)).unwrap();
        assert_eq!(get(&w).unwrap().data, [10, 20, 30, 40]);
        // What `sync_container_data` sends next tick follows each write.
        op(&mut w, BlockEntityOp::Slots(vec![11])).unwrap();
        assert_eq!(get(&w).unwrap().data, [11, 0, 0, 0]);
        assert!(apply(&mut w, KEY, "demo:crusher", "b", BlockEntityOp::Menu(1)).is_err());
        // A load rebuilds the unsaved menu data from the saved binding.
        let back = save_and_load(w.block_entities.get(&KEY).unwrap());
        let BlockEntity::Mod(m) = &back else {
            panic!("not a mod block entity")
        };
        assert_eq!(
            (m.data.as_slice(), &m.items),
            ([11, 0, 0, 0].as_slice(), &items())
        );
        w.block_entities.insert(KEY, back);
        op(&mut w, BlockEntityOp::Detach).unwrap();
        let m = get(&w).unwrap();
        assert!(m.data.is_empty());
        assert_eq!(m.items, items());
        // A block with no registered container menu takes no data slots.
        assert_eq!(menu_data_slots("demo:crusher"), 0);
    }

    fn count(stacks: impl IntoIterator<Item = Option<ItemStack>>) -> u32 {
        stacks.into_iter().flatten().map(|s| s.count).sum()
    }
    /// A fake use takes the slot's stack and hands back what the hand and the
    /// inventory hold: whatever the world kept (a placed block) is the only
    /// difference, and nothing is doubled whatever became of the machine.
    #[test]
    fn api49_fake_use_leftovers_are_conserved() {
        let bowl = |n| ItemStack::new("minecraft:bowl", n);
        let stew = ItemStack::new("minecraft:mushroom_stew", 1);
        // The slot was emptied for the use: the rest of the stack goes back.
        let mut slots = items();
        slots[1] = None;
        let before = count(slots.clone()) + 5;
        let rest = put_back(Some(&mut slots), 1, Some(bowl(4)), vec![stew.clone()]);
        assert_eq!(slots[1], Some(bowl(4)));
        assert_eq!(rest.first(), Some(&stew));
        // One bowl became one stew: as many items as before.
        assert_eq!(
            count(slots.clone()) + count(rest.into_iter().map(Some)),
            before
        );
        // Something filled the slot meanwhile, or the machine went: nothing
        // is overwritten or lost, it all comes back to store or drop.
        let mut full = items();
        let rest = put_back(Some(&mut full), 0, Some(bowl(4)), vec![stew.clone()]);
        assert_eq!(full, items());
        assert_eq!(rest, [bowl(4), stew.clone()]);
        assert_eq!(put_back(None, 0, Some(bowl(2)), vec![]), [bowl(2)]);
        let mut short = vec![None];
        assert_eq!(
            put_back(Some(&mut short), 3, Some(bowl(1)), vec![]),
            [bowl(1)]
        );
        // A used-up stack leaves nothing, and empty stacks are not handed on.
        let mut slots = vec![None; 3];
        assert!(put_back(Some(&mut slots), 0, Some(bowl(0)), vec![bowl(0)]).is_empty());
        assert_eq!(slots, [None, None, None]);
    }
    #[test]
    fn api49_fake_view_faces_the_clicked_side_within_reach() {
        let p = |x, y, z| BlockChangePos { x, y, z };
        assert_eq!(toward(p(0, 0, 0), p(3, 1, 0)), Direction::East);
        assert_eq!(toward(p(0, 0, 0), p(0, -2, 1)), Direction::Down);
        assert_eq!(toward(p(0, 0, 0), p(1, 0, -4)), Direction::North);
        for face in Direction::ALL {
            let (eye, yaw, pitch, point) = fake_view([10, 64, -3], face);
            let n = face.normal();
            for i in 0..3 {
                // The clicked point is on the face, the eye in front of it.
                assert_eq!(point[i], [10.5, 64.5, -2.5][i] + f64::from(n[i]) * 0.5);
                assert_eq!(
                    (eye[i] - point[i]).signum() * f64::from(n[i]).abs(),
                    f64::from(n[i])
                );
            }
            let reach = (0..3)
                .map(|i| (eye[i] - point[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(reach < 4.5, "{face:?}");
            // The look runs from the eye into the face.
            let (y, x) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
            let look = [-y.sin() * x.cos(), -x.sin(), y.cos() * x.cos()];
            for i in 0..3 {
                assert!((look[i] + f64::from(n[i])).abs() < 1e-9, "{face:?}");
            }
            // Clear of the block a placement against this face fills.
            let cell = [0, 1, 2].map(|i| f64::from([10, 64, -3][i] + n[i]));
            let body = [
                (eye[0] - 0.3, eye[0] + 0.3),
                (eye[1] - 1.62, eye[1] + 0.18),
                (eye[2] - 0.3, eye[2] + 0.3),
            ];
            assert!(
                (0..3).any(|i| body[i].1 <= cell[i] || body[i].0 >= cell[i] + 1.),
                "{face:?}"
            );
        }
        assert_eq!(direction(FakeFace::West), Direction::West);
    }

    #[test]
    fn api49_a_newer_version_survives_save_load_and_every_write() {
        let mut w = world();
        container(&mut w);
        let newer = Tag::compound([("version", Tag::Int(2)), ("future", Tag::Long(9))]);
        if let Some(BlockEntity::Mod(m)) = w.block_entities.get_mut(&KEY) {
            m.nbt.insert("horizon:block_entity".into(), newer.clone());
        }
        for op in [
            BlockEntityOp::Attach { ticking: true },
            BlockEntityOp::Slots(vec![1]),
            BlockEntityOp::Data(vec![1]),
            BlockEntityOp::Detach,
        ] {
            assert!(apply(&mut w, KEY, "demo:crusher", "a", op).is_err());
        }
        let back = save_and_load(w.block_entities.get(&KEY).unwrap());
        let BlockEntity::Mod(m) = &back else {
            panic!("not a mod block entity")
        };
        assert_eq!(m.nbt.get(&"horizon:block_entity".into()), Some(&newer));
        assert_eq!(m.items, items());
        assert!(m.attachment().is_err());
    }

    fn geo(bones: serde_json::Value) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({"format_version": "1.12.0", "minecraft:geometry": [{
            "description": {"identifier": "geometry.forge", "texture_width": 64, "texture_height": 64},
            "bones": bones}]}))
        .unwrap()
    }
    #[test]
    fn api51_models_load_from_content_mods_within_caps_and_fill_the_block() {
        let root = std::env::temp_dir().join(format!("horizon-be-models-{}", std::process::id()));
        let geo_dir = root.join("assets/demo/geo");
        std::fs::create_dir_all(&geo_dir).unwrap();
        std::fs::write(root.join("horizon-mod-content.json"), br#"["demo"]"#).unwrap();
        let cube = serde_json::json!([{"name": "body", "pivot": [0, 0, 0],
            "cubes": [{"origin": [-8, 0, -8], "size": [16, 16, 16], "uv": [0, 0]}]}]);
        std::fs::write(geo_dir.join("forge.geo.json"), geo(cube)).unwrap();
        let many: Vec<_> = (0..=MODEL_BONES)
            .map(|i| serde_json::json!({"name": format!("b{i}")}))
            .collect();
        std::fs::write(geo_dir.join("many.geo.json"), geo(many.into())).unwrap();
        std::fs::create_dir_all(root.join("assets/other/geo")).unwrap();
        std::fs::write(
            root.join("assets/other/geo/x.geo.json"),
            geo(serde_json::json!([])),
        )
        .unwrap();

        assert!(attached_model_file(&root, "demo:forge").is_ok());
        for bad in ["demo:missing", "other:x", "demo:../forge", "forge"] {
            assert!(attached_model_file(&root, bad).is_err(), "{bad}");
        }
        assert!(
            load_attached_model(&root, "demo:many")
                .unwrap_err()
                .contains("128 bones")
        );
        let part = load_attached_model(&root, "demo:forge").unwrap();
        let mut out = Vec::new();
        horizon_client::mobs::render::draw(
            &part,
            attached_model_base(),
            &Poses::new(&part),
            [0.0, 0.0, 1.0, 1.0],
            0xFFFF_FFFF,
            0,
            0,
            &mut out,
        );
        assert_eq!(out.len(), 24);
        for axis in 0..3 {
            let at = |v: &horizon_client::mesher::Vertex| v.pos[axis];
            let lo = out.iter().map(at).fold(f32::MAX, f32::min);
            let hi = out.iter().map(at).fold(f32::MIN, f32::max);
            assert!(
                lo.abs() < 1e-5 && (hi - 1.0).abs() < 1e-5,
                "axis {axis}: {lo}..{hi}"
            );
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn api51_a_bound_model_is_saved_and_cleared() {
        let mut world = world();
        container(&mut world);
        apply(
            &mut world,
            KEY,
            "demo:crusher",
            "machine",
            BlockEntityOp::Attach { ticking: false },
        )
        .unwrap();
        let model = Some(("demo:forge".to_owned(), "demo:entity/forge".to_owned()));
        apply(
            &mut world,
            KEY,
            "demo:crusher",
            "machine",
            BlockEntityOp::Model(model.clone()),
        )
        .unwrap();
        let loaded = save_and_load(&world.block_entities[&KEY]);
        let BlockEntity::Mod(m) = loaded else {
            panic!("not a mod block entity")
        };
        assert_eq!(m.attachment().unwrap().unwrap().model, model);
        assert!(
            apply(
                &mut world,
                KEY,
                "demo:crusher",
                "else",
                BlockEntityOp::Model(None)
            )
            .is_err()
        );
        apply(
            &mut world,
            KEY,
            "demo:crusher",
            "machine",
            BlockEntityOp::Model(None),
        )
        .unwrap();
        assert_eq!(
            get(&world).unwrap().attachment().unwrap().unwrap().model,
            None
        );
    }

    fn anim(json: serde_json::Value) -> Result<ModelAnimations, String> {
        parse_model_animations(&serde_json::json!({ "animations": json }))
    }
    fn played(mode: u8, speed: f32) -> AttachedAnimation {
        AttachedAnimation {
            name: "a".into(),
            start: 100,
            speed,
            mode,
        }
    }
    #[test]
    fn api54_animation_files_keep_their_loop_modes_and_never_loop_themselves() {
        let a = anim(serde_json::json!({
            "rep": {"loop": true, "animation_length": 1},
            "hold": {"loop": "hold_on_last_frame"},
            "once": {"loop": false},
            "none": {},
        }))
        .unwrap();
        let mode = |n: &str| (a[n].0.looping, a[n].1);
        assert_eq!(mode("rep"), (false, 2));
        assert_eq!(mode("hold"), (false, 3));
        assert_eq!(mode("once"), (false, 1));
        assert_eq!(mode("none"), (false, 1));
    }
    #[test]
    fn api54_malformed_or_oversized_animation_files_are_errors() {
        assert!(parse_model_animations(&serde_json::json!({})).is_err());
        let rot = |frames: serde_json::Value| serde_json::json!({"a": {"bones": {"b": {"rotation": frames}}}});
        assert!(
            anim(rot(serde_json::json!({"nan": [0, 0, 0]})))
                .unwrap_err()
                .contains("finite")
        );
        assert!(
            anim(rot(serde_json::json!({"0": [1e39, 0, 0]})))
                .unwrap_err()
                .contains("finite")
        );
        assert!(
            anim(rot(serde_json::json!({"-1": [0, 0, 0]})))
                .unwrap_err()
                .contains("finite")
        );
        let frames = |n: usize| {
            serde_json::Value::Object(
                (0..n)
                    .map(|i| (format!("{i}"), serde_json::json!([0, i, 0])))
                    .collect(),
            )
        };
        assert!(anim(rot(frames(ANIMATION_KEYFRAMES))).is_ok());
        assert!(
            anim(rot(frames(ANIMATION_KEYFRAMES + 1)))
                .unwrap_err()
                .contains("256 keyframes")
        );
        let bones = |n: usize| {
            let b: serde_json::Map<_, _> = (0..n)
                .map(|i| (format!("b{i}"), serde_json::json!({"scale": 2})))
                .collect();
            serde_json::json!({"a": {"bones": b}})
        };
        assert!(anim(bones(MODEL_BONES)).is_ok());
        assert!(
            anim(bones(MODEL_BONES + 1))
                .unwrap_err()
                .contains("128 bones")
        );
        let many = |n: usize| {
            serde_json::Value::Object(
                (0..n)
                    .map(|i| (format!("a{i}"), serde_json::json!({})))
                    .collect(),
            )
        };
        assert!(anim(many(ANIMATIONS)).is_ok());
        assert!(
            anim(many(ANIMATIONS + 1))
                .unwrap_err()
                .contains("64 animations")
        );
        assert!(anim(serde_json::json!({"a": {"animation_length": -1}})).is_err());
        // Molang it cannot evaluate counts as 0 (logged), never an error.
        assert!(
            anim(rot(
                serde_json::json!({"0": ["math.sin(query.anim_time)", 0, 0]})
            ))
            .is_ok()
        );
    }
    #[test]
    fn api54_animation_time_by_loop_mode_speed_and_endpoints() {
        let ms = |a: &AttachedAnimation, file: u8, now: i64, partial: f32| {
            animation_millis(a, file, 2.0, now, partial)
        };
        // 40 ticks is the 2 s end; mode 0 takes the file's.
        for mode in [1, 2, 3] {
            assert_eq!(ms(&played(mode, 1.0), 1, 100, 0.0), Some(0));
            assert_eq!(ms(&played(0, 1.0), mode, 100, 0.5), Some(25));
        }
        assert_eq!(ms(&played(1, 1.0), 0, 140, 0.0), Some(2000));
        assert_eq!(ms(&played(1, 1.0), 0, 141, 0.0), None);
        assert_eq!(ms(&played(3, 1.0), 0, 141, 0.0), Some(2000));
        assert_eq!(ms(&played(3, 1.0), 0, 100_000, 0.0), Some(2000));
        assert_eq!(ms(&played(2, 1.0), 0, 140, 0.0), Some(0));
        assert_eq!(ms(&played(2, 1.0), 0, 150, 0.0), Some(500));
        assert_eq!(ms(&played(0, 1.0), 2, 150, 0.0), Some(500));
        // An override wins over the file.
        assert_eq!(ms(&played(1, 1.0), 2, 150, 0.0), None);
        // Speed scales time; 0 holds the first frame; before its start is its start.
        assert_eq!(ms(&played(1, 2.0), 0, 110, 0.0), Some(1000));
        assert_eq!(ms(&played(1, 0.0), 0, 1_000_000, 0.0), Some(0));
        assert_eq!(ms(&played(2, 1.0), 0, 50, 0.0), Some(0));
        // A zero-length repeat stays at 0 instead of dividing by zero.
        assert_eq!(animation_millis(&played(2, 1.0), 0, 0.0, 500, 0.0), Some(0));
        // Days of game time on, a repeat still lands on the tick.
        let long = 100 + 24000 * 365 + 10;
        assert_eq!(ms(&played(2, 1.0), 0, long, 0.0), Some(500));
    }
    #[test]
    fn api54_linear_and_catmullrom_hit_their_keyframes_and_lerp_between() {
        let a = anim(serde_json::json!({
            "lin": {"bones": {"b": {"rotation": {"0": [0, 0, 0], "1": [0, 90, 0]}}}},
            "cat": {"bones": {"b": {"position": {
                "0": {"post": [0, 0, 0], "lerp_mode": "catmullrom"},
                "1": {"post": [4, 0, 0], "lerp_mode": "catmullrom"},
                "2": {"post": [0, 0, 0], "lerp_mode": "catmullrom"}}}}},
        }))
        .unwrap();
        let bone = Part {
            name: "b".into(),
            pose: [0., 0., 0., 0., 0., 0., 1., 1., 1.],
            polygons: vec![],
            children: vec![],
        };
        let root = Part {
            name: "root".into(),
            pose: [0., 0., 0., 0., 0., 0., 1., 1., 1.],
            polygons: vec![],
            children: vec![bone.clone()],
        };
        let at = |name: &str, ms: i64| {
            let mut p = Poses::new(&root);
            a[name].0.apply(ms, 1.0, &mut p);
            p.pose(&bone)
        };
        assert_eq!(at("lin", 0)[4], 0.0);
        assert!((at("lin", 500)[4] - 45f32.to_radians()).abs() < 1e-6);
        assert!((at("lin", 1000)[4] - 90f32.to_radians()).abs() < 1e-6);
        assert!((at("lin", 5000)[4] - 90f32.to_radians()).abs() < 1e-6);
        assert!(at("cat", 0)[0].abs() < 1e-6);
        assert!((at("cat", 1000)[0] - 4.0).abs() < 1e-5);
        assert!(at("cat", 2000)[0].abs() < 1e-5);
        // Between keys a spline overshoots a straight line's midpoint.
        assert!(at("cat", 500)[0] > 2.0);
    }
    #[test]
    fn api54_the_posed_model_moves_with_its_animation_and_strangers_stay_at_rest() {
        let root = std::env::temp_dir().join(format!("horizon-be-posed-{}", std::process::id()));
        std::fs::create_dir_all(root.join("assets/demo/geo")).unwrap();
        std::fs::create_dir_all(root.join("assets/demo/animations")).unwrap();
        std::fs::write(root.join("horizon-mod-content.json"), br#"["demo"]"#).unwrap();
        let cube = serde_json::json!([{"name": "body", "pivot": [0, 0, 0],
            "cubes": [{"origin": [-8, 0, -8], "size": [16, 16, 16], "uv": [0, 0]}]}]);
        std::fs::write(root.join("assets/demo/geo/forge.geo.json"), geo(cube)).unwrap();
        // One second: 0 to 90 degrees about the pivot, which is the cube's centre in x and z.
        let spin = serde_json::json!({"animations": {"spin": {"animation_length": 1.0, "loop": true,
            "bones": {"body": {"rotation": {"0": [0, 0, 0], "1": [0, 90, 0]}}}}}});
        std::fs::write(
            root.join("assets/demo/animations/forge.animation.json"),
            serde_json::to_vec(&spin).unwrap(),
        )
        .unwrap();
        let part = load_attached_model(&root, "demo:forge").unwrap();
        let file = load_model_animations(&root, "demo:forge").unwrap();
        let draw = |animation: Option<&AttachedAnimation>, now: i64| {
            let mut out = Vec::new();
            draw_attached(
                &part,
                Some(&file),
                animation,
                now,
                0.0,
                attached_model_base(),
                [0.0, 0.0, 1.0, 1.0],
                0,
                &mut out,
            );
            out
        };
        // The x extent of the drawn cube, in blocks: a full cube is 1, a 45-degree turn is sqrt 2.
        let x_extent = |out: &[Vertex]| {
            let lo = out.iter().map(|v| v.pos[0]).fold(f32::MAX, f32::min);
            let hi = out.iter().map(|v| v.pos[0]).fold(f32::MIN, f32::max);
            hi - lo
        };
        let played_spin = |name: &str| AttachedAnimation {
            name: name.into(),
            start: 100,
            speed: 1.0,
            mode: 0,
        };
        let rest = draw(None, 0);
        assert!((x_extent(&rest) - 1.0).abs() < 1e-5);
        // Start of the animation is rest; 10 ticks (half a second) is a 45-degree turn.
        let positions = |out: &[Vertex]| out.iter().map(|v| v.pos).collect::<Vec<_>>();
        assert_eq!(
            positions(&draw(Some(&played_spin("spin")), 100)),
            positions(&rest)
        );
        let half = draw(Some(&played_spin("spin")), 110);
        assert!((x_extent(&half) - std::f32::consts::SQRT_2).abs() < 1e-4);
        // A name the file lacks draws the model at rest, as does a model with no animation file.
        assert_eq!(
            positions(&draw(Some(&played_spin("missing")), 110)),
            positions(&rest)
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn api54_an_animation_needs_a_model_starts_now_is_saved_and_stops_with_it() {
        let mut world = world();
        container(&mut world);
        world.game_time = 1234;
        let op = |a: Option<&str>| {
            BlockEntityOp::Animation(a.map(|name| horizon_mods::BlockEntityAnimation {
                name: name.into(),
                speed: 1.5,
                loop_mode: Some(horizon_mods::AnimationLoop::Hold),
            }))
        };
        let run = |w: &mut World, op| apply(w, KEY, "demo:crusher", "machine", op);
        run(&mut world, BlockEntityOp::Attach { ticking: false }).unwrap();
        assert!(
            run(&mut world, op(Some("spin")))
                .unwrap_err()
                .contains("no model")
        );
        let model =
            || BlockEntityOp::Model(Some(("demo:forge".into(), "demo:entity/forge".into())));
        run(&mut world, model()).unwrap();
        run(&mut world, op(Some("spin"))).unwrap();
        let want = Some(AttachedAnimation {
            name: "spin".into(),
            start: 1234,
            speed: 1.5,
            mode: 3,
        });
        let BlockEntity::Mod(m) = save_and_load(&world.block_entities[&KEY]) else {
            panic!("not a mod block entity")
        };
        assert_eq!(m.attachment().unwrap().unwrap().animation, want);
        // The same model again keeps it; none stops it.
        run(&mut world, model()).unwrap();
        assert_eq!(
            get(&world)
                .unwrap()
                .attachment()
                .unwrap()
                .unwrap()
                .animation,
            want
        );
        run(&mut world, op(None)).unwrap();
        assert_eq!(
            get(&world)
                .unwrap()
                .attachment()
                .unwrap()
                .unwrap()
                .animation,
            None
        );
        run(&mut world, op(Some("spin"))).unwrap();
        run(&mut world, BlockEntityOp::Model(None)).unwrap();
        assert_eq!(
            get(&world)
                .unwrap()
                .attachment()
                .unwrap()
                .unwrap()
                .animation,
            None
        );
    }
    #[test]
    fn api51_and_api54_the_bound_model_and_animation_reach_the_renderer() {
        let root = std::env::temp_dir().join(format!("horizon-be-render-{}", std::process::id()));
        std::fs::create_dir_all(root.join("assets/demo/geo")).unwrap();
        std::fs::create_dir_all(root.join("assets/demo/animations")).unwrap();
        std::fs::write(root.join("horizon-mod-content.json"), br#"["demo"]"#).unwrap();
        let cube = serde_json::json!([{"name": "body", "pivot": [0, 0, 0],
            "cubes": [{"origin": [-8, 0, -8], "size": [16, 16, 16], "uv": [0, 0]}]}]);
        std::fs::write(root.join("assets/demo/geo/forge.geo.json"), geo(cube)).unwrap();
        // One second: 0 to 90 degrees about the pivot, the cube's centre in x and z.
        let spin = serde_json::json!({"animations": {"spin": {"animation_length": 1.0, "loop": true,
            "bones": {"body": {"rotation": {"0": [0, 0, 0], "1": [0, 90, 0]}}}}}});
        std::fs::write(
            root.join("assets/demo/animations/forge.animation.json"),
            serde_json::to_vec(&spin).unwrap(),
        )
        .unwrap();

        let mut world = world();
        container(&mut world);
        apply(
            &mut world,
            KEY,
            "demo:crusher",
            "machine",
            BlockEntityOp::Attach { ticking: false },
        )
        .unwrap();
        apply(
            &mut world,
            KEY,
            "demo:crusher",
            "machine",
            BlockEntityOp::Model(Some(("demo:forge".into(), "demo:entity/forge".into()))),
        )
        .unwrap();
        world.game_time = 100;
        apply(
            &mut world,
            KEY,
            "demo:crusher",
            "machine",
            BlockEntityOp::Animation(Some(horizon_mods::BlockEntityAnimation {
                name: "spin".into(),
                speed: 1.0,
                loop_mode: Some(horizon_mods::AnimationLoop::Repeat),
            })),
        )
        .unwrap();
        let sprite = || horizon_client::hud::Rect {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            w: 16,
            h: 16,
        };
        let mut models = FxHashMap::default();
        let mut animations = FxHashMap::default();
        let draw = |entity: &ModBlockEntity,
                    models: &mut FxHashMap<String, Option<Arc<Part>>>,
                    animations: &mut FxHashMap<String, Option<Arc<ModelAnimations>>>,
                    now: i64,
                    in_atlas: bool| {
            let mut frame = super::super::native_block_entity_draw::BlockEntityDraw::posed(
                0.0,
                now,
                0,
                [0; 3],
                glam::Mat4::IDENTITY,
                (glam::Vec3::ZERO, glam::Vec3::ZERO),
                Vec::new(),
            );
            let r = sprite();
            let animated = draw_attached_model_with(
                entity,
                |texture| (in_atlas && texture == "demo:entity/forge").then_some(r),
                &root,
                models,
                animations,
                &mut frame,
            );
            (animated, frame.into_vertices())
        };
        let x_extent = |out: &[Vertex]| {
            let lo = out.iter().map(|v| v.pos[0]).fold(f32::MAX, f32::min);
            let hi = out.iter().map(|v| v.pos[0]).fold(f32::MIN, f32::max);
            hi - lo
        };
        let BlockEntity::Mod(entity) = &world.block_entities[&KEY] else {
            panic!("not a mod block entity")
        };
        // The bound model is drawn at the animation's start...
        let (animated, rest) = draw(entity, &mut models, &mut animations, 100, true);
        assert!(animated);
        assert!(!rest.is_empty());
        assert!((x_extent(&rest) - 1.0).abs() < 1e-5);
        // ...and posed by its bound animation half a second later.
        let (animated, turned) = draw(entity, &mut models, &mut animations, 110, true);
        assert!(animated);
        assert!((x_extent(&turned) - std::f32::consts::SQRT_2).abs() < 1e-4);
        // Stopping the animation leaves the bound model drawn at rest.
        apply(
            &mut world,
            KEY,
            "demo:crusher",
            "machine",
            BlockEntityOp::Animation(None),
        )
        .unwrap();
        let BlockEntity::Mod(entity) = &world.block_entities[&KEY] else {
            panic!("not a mod block entity")
        };
        let (animated, stopped) = draw(entity, &mut models, &mut animations, 110, true);
        assert!(!animated);
        assert!((x_extent(&stopped) - 1.0).abs() < 1e-5);
        // Without the texture in the atlas nothing is drawn.
        let (animated, none) = draw(entity, &mut models, &mut animations, 110, false);
        assert!(!animated && none.is_empty());
        // Clearing the bound model stops drawing it.
        apply(
            &mut world,
            KEY,
            "demo:crusher",
            "machine",
            BlockEntityOp::Model(None),
        )
        .unwrap();
        let BlockEntity::Mod(entity) = &world.block_entities[&KEY] else {
            panic!("not a mod block entity")
        };
        let (animated, cleared) = draw(entity, &mut models, &mut animations, 110, true);
        assert!(!animated && cleared.is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
