//! Declarative client render registration data and validation (API 93).
//!
//! Mods register data, never engine pointers, shader source, file paths or
//! network handles: block and item tint handlers, item/block/fluid model
//! bindings, built-in special model renderer families, texture atlases, atlas
//! sprite sources, bounded render-pipeline descriptions, particle groups,
//! conditional/select item model properties and item decorations. Each mod's
//! entries live in its runtime state and disappear when it stops, reloads or
//! traps. The game reads [`ClientRenderRegistrySnapshot`] from
//! [`crate::Mods::client_render_registry_snapshot`].
use std::collections::{BTreeMap, HashSet};

/// Most entries one mod may hold in each registration category.
pub const MAX_REGISTRATIONS_PER_CATEGORY: usize = 64;
/// Longest list in one registration record.
pub const MAX_LIST_ENTRIES: usize = 64;

/// Which engine model registry a binding targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModelKind {
    Item,
    Block,
    Fluid,
}

/// A block or item tint handler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorHandler {
    pub target: String,
    pub tint_index: u32,
    pub color: u32,
    pub property: Option<String>,
    pub value: Option<String>,
}

impl ColorHandler {
    pub fn matches<'a>(
        &self,
        target: &str,
        property: impl FnOnce(&str) -> Option<&'a str>,
    ) -> bool {
        self.target == target
            && self.tint_index < 2
            && self
                .property
                .as_deref()
                .is_none_or(|key| property(key) == self.value.as_deref())
    }
}

/// A model resource id bound to an owned item, block or fluid id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelBinding {
    pub target: String,
    pub model: String,
}

/// Built-in special model renderer families.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialRendererKind {
    Chest,
    Bed,
    Banner,
    Shield,
    Sign,
    DecoratedPot,
    Skull,
    Bell,
    Conduit,
    Trident,
}

/// A special model renderer binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecialModelRenderer {
    pub target: String,
    pub kind: SpecialRendererKind,
    pub texture: Option<String>,
}

/// A named texture atlas and the sprites it contains.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextureAtlas {
    pub id: String,
    pub sprites: Vec<String>,
}

/// The kinds of atlas sprite source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpriteSourceKind {
    Directory,
    Single,
    Filter,
    Unstitch,
    PalettedPermutations,
}

/// One unstitch region in divisor units.
#[derive(Clone, Debug, PartialEq)]
pub struct SpriteRegion {
    pub sprite: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub divisor_x: f32,
    pub divisor_y: f32,
}

/// One palette permutation entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpritePermutation {
    pub key: String,
    pub palette: String,
}

/// One atlas sprite source.
#[derive(Clone, Debug, PartialEq)]
pub struct SpriteSource {
    pub atlas: String,
    pub kind: SpriteSourceKind,
    pub source: Option<String>,
    pub sprite: Option<String>,
    pub prefix: Option<String>,
    pub pattern: Option<String>,
    pub separator: Option<String>,
    pub textures: Vec<String>,
    pub permutations: Vec<SpritePermutation>,
    pub regions: Vec<SpriteRegion>,
}

/// Built-in render program families a pipeline may describe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PipelineProgram {
    Solid,
    Cutout,
    Translucent,
    Entity,
    Item,
    Gui,
    Text,
    Lines,
    Sky,
}

impl PipelineProgram {
    /// Shared draws use the last matching owner in load order, then its highest
    /// stable id. GUI draws always resolve by owner and decoration name instead.
    pub fn selected(self, registrations: &[Registered<RenderPipeline>]) -> Option<RenderPipeline> {
        if self == Self::Gui {
            return None;
        }
        registrations
            .iter()
            .rfind(|entry| entry.value.program == self)
            .map(|entry| entry.value)
    }
}

/// Blend modes a pipeline description may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PipelineBlend {
    Opaque,
    Cutout,
    Translucent,
    Additive,
    Overlay,
    Invert,
    None,
}

/// A bounded render-pipeline description.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RenderPipeline {
    pub program: PipelineProgram,
    pub blend: PipelineBlend,
    pub depth_test: bool,
    pub depth_write: bool,
    pub cull: bool,
}

/// Particle blending for a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleBlend {
    Opaque,
    Translucent,
    Additive,
}

/// A particle render group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParticleGroup {
    pub sprite_set: String,
    pub max: u32,
    pub blend: ParticleBlend,
}

/// How an item model property selects models.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyKind {
    Boolean,
    Select,
}

/// One value-to-model case of an item model property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelPropertyCase {
    pub when: String,
    pub model: String,
}

/// A conditional/select item model property.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemModelProperty {
    pub property: String,
    pub item: String,
    pub kind: PropertyKind,
    pub threshold: Option<f32>,
    pub fallback: Option<String>,
    pub cases: Vec<ModelPropertyCase>,
}

/// The shapes an item icon decoration may draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorationKind {
    Bar,
    Border,
    Badge,
}

/// An item icon decoration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemDecoration {
    pub item: String,
    pub kind: DecorationKind,
    pub color: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub threshold: Option<u32>,
}

/// One mod's registration value with its owner and stable id.
#[derive(Clone, Debug, PartialEq)]
pub struct Registered<T> {
    pub owner: String,
    pub id: u32,
    pub value: T,
}

/// What every running client mod registered, in manifest load order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientRenderRegistrySnapshot {
    pub block_color_handlers: Vec<Registered<ColorHandler>>,
    pub item_color_handlers: Vec<Registered<ColorHandler>>,
    pub item_models: Vec<Registered<ModelBinding>>,
    pub block_models: Vec<Registered<ModelBinding>>,
    pub fluid_models: Vec<Registered<ModelBinding>>,
    pub special_model_renderers: Vec<Registered<SpecialModelRenderer>>,
    pub texture_atlases: Vec<Registered<TextureAtlas>>,
    pub sprite_sources: Vec<Registered<SpriteSource>>,
    pub render_pipelines: Vec<Registered<RenderPipeline>>,
    pub particle_groups: Vec<Registered<ParticleGroup>>,
    pub item_model_properties: Vec<Registered<ItemModelProperty>>,
    pub item_decorations: Vec<Registered<ItemDecoration>>,
    /// GUI pipelines matched by local name within one owner, keyed by decoration index.
    pub decoration_pipelines: BTreeMap<usize, RenderPipeline>,
}

impl ClientRenderRegistrySnapshot {
    /// Total entries across every category.
    pub fn len(&self) -> usize {
        self.block_color_handlers.len()
            + self.item_color_handlers.len()
            + self.item_models.len()
            + self.block_models.len()
            + self.fluid_models.len()
            + self.special_model_renderers.len()
            + self.texture_atlases.len()
            + self.sprite_sources.len()
            + self.render_pipelines.len()
            + self.particle_groups.len()
            + self.item_model_properties.len()
            + self.item_decorations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A mod-local registration name: `[a-z0-9_.-]{1,32}`.
pub fn valid_local_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

fn valid_namespace(ns: &str) -> bool {
    (1..=64).contains(&ns.len())
        && !matches!(ns, "." | "..")
        && ns
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

/// A resource id `namespace:path` with safe path segments (no traversal).
pub fn valid_resource_id(id: &str) -> bool {
    let Some((ns, path)) = id.split_once(':') else {
        return false;
    };
    if !valid_namespace(ns)
        || path.is_empty()
        || path.len() > 128
        || !path
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"/._-".contains(&b))
    {
        return false;
    }
    !path
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
}

/// Vanilla's or this mod's own namespace (its id or manifest `namespaces`).
pub fn allowed_resource(id: &str, namespaces: &[String]) -> bool {
    match id.split_once(':') {
        Some((ns, _)) if valid_resource_id(id) => {
            ns == "minecraft" || namespaces.iter().any(|n| n == ns)
        }
        _ => false,
    }
}

/// This mod's own namespace (its id or manifest `namespaces`).
pub fn owned_resource(id: &str, namespaces: &[String]) -> bool {
    match id.split_once(':') {
        Some((ns, _)) if valid_resource_id(id) => namespaces.iter().any(|n| n == ns),
        _ => false,
    }
}

fn valid_plain_path(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"/._-".contains(&b))
        && !s.split('/').any(|part| part == "." || part == "..")
}

fn valid_pattern(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"/._-*?:".contains(&b))
        && !s.split('/').any(|part| part == "." || part == "..")
}

fn valid_property_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Validate a colour handler's bounds, ownership and optional state condition.
pub fn validate_color_handler(h: &ColorHandler, namespaces: &[String]) -> Result<(), String> {
    if !owned_resource(&h.target, namespaces) {
        return Err(format!(
            "color handler target {} must be in this mod's own namespace",
            h.target
        ));
    }
    if h.tint_index > 1 {
        return Err("color handler tint-index must be 0 or 1".into());
    }
    if h.color > 0x00FF_FFFF {
        return Err("color handler color must be 0x000000..=0xFFFFFF".into());
    }
    match (&h.property, &h.value) {
        (None, None) => {}
        (Some(p), Some(v)) => {
            if !valid_property_name(p) {
                return Err("color handler property must be [a-z0-9_]{1,32}".into());
            }
            if !valid_local_name(v) {
                return Err("color handler value must be [a-z0-9_.-]{1,32}".into());
            }
        }
        _ => return Err("color handler property and value must be given together".into()),
    }
    Ok(())
}

pub fn validate_model_binding(
    b: &ModelBinding,
    namespaces: &[String],
    what: &str,
) -> Result<(), String> {
    if !owned_resource(&b.target, namespaces) {
        return Err(format!(
            "{what} target {} must be in this mod's own namespace",
            b.target
        ));
    }
    if !allowed_resource(&b.model, namespaces) {
        return Err(format!(
            "{what} model {} must be a vanilla or this mod's resource id",
            b.model
        ));
    }
    Ok(())
}

pub fn validate_special_renderer(
    r: &SpecialModelRenderer,
    namespaces: &[String],
) -> Result<(), String> {
    if !owned_resource(&r.target, namespaces) {
        return Err(format!(
            "special renderer target {} must be in this mod's own namespace",
            r.target
        ));
    }
    if let Some(texture) = &r.texture
        && !allowed_resource(texture, namespaces)
    {
        return Err(format!(
            "special renderer texture {texture} must be a vanilla or this mod's resource id"
        ));
    }
    Ok(())
}

pub fn validate_texture_atlas(a: &TextureAtlas, namespaces: &[String]) -> Result<(), String> {
    if !allowed_resource(&a.id, namespaces) {
        return Err(format!(
            "texture atlas id {} must be a vanilla or this mod's resource id",
            a.id
        ));
    }
    if a.sprites.is_empty() || a.sprites.len() > 256 {
        return Err("texture atlas needs 1..=256 sprites".into());
    }
    let mut seen = HashSet::new();
    for sprite in &a.sprites {
        if !allowed_resource(sprite, namespaces) {
            return Err(format!(
                "texture atlas sprite {sprite} must be a vanilla or this mod's resource id"
            ));
        }
        if !seen.insert(sprite.as_str()) {
            return Err(format!("texture atlas lists sprite {sprite} twice"));
        }
    }
    Ok(())
}

fn require_none(value: &Option<String>, field: &str) -> Result<(), String> {
    if value.is_some() {
        return Err(format!(
            "{field} is not allowed for this sprite source kind"
        ));
    }
    Ok(())
}

fn require_empty<T>(value: &[T], field: &str) -> Result<(), String> {
    if !value.is_empty() {
        return Err(format!(
            "{field} is not allowed for this sprite source kind"
        ));
    }
    Ok(())
}

pub fn validate_sprite_source(s: &SpriteSource, namespaces: &[String]) -> Result<(), String> {
    if !allowed_resource(&s.atlas, namespaces) {
        return Err(format!(
            "sprite source atlas {} must be a vanilla or this mod's resource id",
            s.atlas
        ));
    }
    match s.kind {
        SpriteSourceKind::Directory => {
            match &s.source {
                Some(dir) if valid_plain_path(dir, 128) => {}
                _ => return Err("directory sprite source needs a valid source".into()),
            }
            match &s.prefix {
                Some(p) if p.is_empty() || valid_plain_path(p, 128) => {}
                _ => return Err("directory sprite source needs a valid prefix".into()),
            }
            require_none(&s.sprite, "sprite")?;
            require_none(&s.pattern, "pattern")?;
            require_none(&s.separator, "separator")?;
            require_empty(&s.textures, "textures")?;
            require_empty(&s.permutations, "permutations")?;
            require_empty(&s.regions, "regions")?;
        }
        SpriteSourceKind::Single => {
            match &s.source {
                Some(r) if allowed_resource(r, namespaces) => {}
                _ => return Err("single sprite source needs a vanilla or own resource id".into()),
            }
            if let Some(sprite) = &s.sprite
                && !allowed_resource(sprite, namespaces)
            {
                return Err(
                    "single sprite source sprite must be a vanilla or own resource id".into(),
                );
            }
            require_none(&s.prefix, "prefix")?;
            require_none(&s.pattern, "pattern")?;
            require_none(&s.separator, "separator")?;
            require_empty(&s.textures, "textures")?;
            require_empty(&s.permutations, "permutations")?;
            require_empty(&s.regions, "regions")?;
        }
        SpriteSourceKind::Filter => {
            match &s.pattern {
                Some(p) if valid_pattern(p) => {}
                _ => return Err("filter sprite source needs a valid pattern".into()),
            }
            require_none(&s.source, "source")?;
            require_none(&s.sprite, "sprite")?;
            require_none(&s.prefix, "prefix")?;
            require_none(&s.separator, "separator")?;
            require_empty(&s.textures, "textures")?;
            require_empty(&s.permutations, "permutations")?;
            require_empty(&s.regions, "regions")?;
        }
        SpriteSourceKind::Unstitch => {
            match &s.source {
                Some(r) if allowed_resource(r, namespaces) => {}
                _ => return Err("unstitch sprite source needs a vanilla or own resource id".into()),
            }
            if s.regions.is_empty() || s.regions.len() > 32 {
                return Err("unstitch sprite source needs 1..=32 regions".into());
            }
            for r in &s.regions {
                if !allowed_resource(&r.sprite, namespaces) {
                    return Err(format!(
                        "unstitch region sprite {} must be a vanilla or own resource id",
                        r.sprite
                    ));
                }
                let finite_nonneg = |v: f32| v.is_finite() && (0.0..=1_000_000.0).contains(&v);
                if ![r.x, r.y].iter().all(|v| finite_nonneg(*v))
                    || ![r.width, r.height]
                        .iter()
                        .all(|v| v.is_finite() && *v > 0.0 && *v <= 1_000_000.0)
                {
                    return Err("unstitch region geometry must be finite and non-negative".into());
                }
                if ![r.divisor_x, r.divisor_y]
                    .iter()
                    .all(|v| v.is_finite() && *v > 0.0 && *v <= 1024.0)
                {
                    return Err("unstitch divisors must be finite and in 0..=1024".into());
                }
            }
            require_none(&s.sprite, "sprite")?;
            require_none(&s.prefix, "prefix")?;
            require_none(&s.pattern, "pattern")?;
            require_none(&s.separator, "separator")?;
            require_empty(&s.textures, "textures")?;
            require_empty(&s.permutations, "permutations")?;
        }
        SpriteSourceKind::PalettedPermutations => {
            match &s.source {
                Some(r) if allowed_resource(r, namespaces) => {}
                _ => {
                    return Err(
                        "paletted sprite source needs a vanilla or own palette key id".into(),
                    );
                }
            }
            if s.textures.is_empty() || s.textures.len() > MAX_LIST_ENTRIES {
                return Err("paletted sprite source needs 1..=64 textures".into());
            }
            for t in &s.textures {
                if !allowed_resource(t, namespaces) {
                    return Err(format!(
                        "paletted sprite source texture {t} must be a vanilla or own resource id"
                    ));
                }
            }
            if s.permutations.is_empty() || s.permutations.len() > MAX_LIST_ENTRIES {
                return Err("paletted sprite source needs 1..=64 permutations".into());
            }
            let mut keys = HashSet::new();
            for p in &s.permutations {
                if !valid_local_name(&p.key) {
                    return Err("sprite permutation key must be [a-z0-9_.-]{1,32}".into());
                }
                if !keys.insert(p.key.as_str()) {
                    return Err(format!("sprite permutation key {} is listed twice", p.key));
                }
                if !allowed_resource(&p.palette, namespaces) {
                    return Err(format!(
                        "sprite permutation palette {} must be a vanilla or own resource id",
                        p.palette
                    ));
                }
            }
            if let Some(sep) = &s.separator
                && !(sep.len() <= 8
                    && sep.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b)
                    }))
            {
                return Err("paletted sprite source separator must be [a-z0-9_.-]{0,8}".into());
            }
            require_none(&s.sprite, "sprite")?;
            require_none(&s.prefix, "prefix")?;
            require_none(&s.pattern, "pattern")?;
            require_empty(&s.regions, "regions")?;
        }
    }
    Ok(())
}

pub fn validate_particle_group(g: &ParticleGroup, namespaces: &[String]) -> Result<(), String> {
    if !allowed_resource(&g.sprite_set, namespaces) {
        return Err(format!(
            "particle group sprite-set {} must be a vanilla or this mod's resource id",
            g.sprite_set
        ));
    }
    if !(1..=4096).contains(&g.max) {
        return Err("particle group max must be 1..=4096".into());
    }
    Ok(())
}

pub fn validate_item_model_property(
    p: &ItemModelProperty,
    namespaces: &[String],
) -> Result<(), String> {
    if !allowed_resource(&p.property, namespaces) {
        return Err(format!(
            "item model property {} must be a vanilla or this mod's resource id",
            p.property
        ));
    }
    if !owned_resource(&p.item, namespaces) {
        return Err(format!(
            "item model property item {} must be in this mod's own namespace",
            p.item
        ));
    }
    if let Some(t) = p.threshold
        && !(t.is_finite() && (0.0..=1_000_000_000.0).contains(&t))
    {
        return Err("item model property threshold must be finite and non-negative".into());
    }
    if let Some(f) = &p.fallback
        && !allowed_resource(f, namespaces)
    {
        return Err(format!(
            "item model property fallback {f} must be a vanilla or own resource id"
        ));
    }
    if p.cases.len() > 16 {
        return Err("item model property has at most 16 cases".into());
    }
    let mut seen = HashSet::new();
    for c in &p.cases {
        match p.kind {
            PropertyKind::Boolean => {
                if c.when != "true" && c.when != "false" {
                    return Err("boolean item model property case must be true or false".into());
                }
            }
            PropertyKind::Select => {
                if c.when.is_empty()
                    || c.when.len() > 64
                    || !c.when.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.:-".contains(&b)
                    })
                {
                    return Err("select item model property case value is invalid".into());
                }
            }
        }
        if !seen.insert(c.when.as_str()) {
            return Err(format!(
                "item model property case {} is listed twice",
                c.when
            ));
        }
        if !allowed_resource(&c.model, namespaces) {
            return Err(format!(
                "item model property case model {} must be a vanilla or own resource id",
                c.model
            ));
        }
    }
    match p.kind {
        PropertyKind::Boolean => {
            if p.cases.is_empty() && p.fallback.is_none() {
                return Err("boolean item model property needs a case or fallback".into());
            }
        }
        PropertyKind::Select => {
            if p.threshold.is_some() {
                return Err("select item model property cannot have a threshold".into());
            }
            if p.cases.is_empty() {
                return Err("select item model property needs at least one case".into());
            }
        }
    }
    Ok(())
}

pub fn validate_item_decoration(d: &ItemDecoration, namespaces: &[String]) -> Result<(), String> {
    if !owned_resource(&d.item, namespaces) {
        return Err(format!(
            "item decoration item {} must be in this mod's own namespace",
            d.item
        ));
    }
    if d.color > 0x00FF_FFFF {
        return Err("item decoration color must be 0x000000..=0xFFFFFF".into());
    }
    if !(-16..=16).contains(&d.x) || !(-16..=16).contains(&d.y) {
        return Err("item decoration offset must be -16..=16".into());
    }
    if !(1..=16).contains(&d.width) || !(1..=16).contains(&d.height) {
        return Err("item decoration size must be 1..=16".into());
    }
    if let Some(t) = d.threshold
        && t > 1_000_000
    {
        return Err("item decoration threshold must be at most 1,000,000".into());
    }
    Ok(())
}

/// One mod's registrations, keyed by category and local name.
#[derive(Clone, Debug, Default)]
pub struct ModRenderRegistry {
    namespaces: Vec<String>,
    next_id: u32,
    block_color_handlers: BTreeMap<String, (u32, ColorHandler)>,
    item_color_handlers: BTreeMap<String, (u32, ColorHandler)>,
    item_models: BTreeMap<String, (u32, ModelBinding)>,
    block_models: BTreeMap<String, (u32, ModelBinding)>,
    fluid_models: BTreeMap<String, (u32, ModelBinding)>,
    special_model_renderers: BTreeMap<String, (u32, SpecialModelRenderer)>,
    texture_atlases: BTreeMap<String, (u32, TextureAtlas)>,
    sprite_sources: BTreeMap<String, (u32, SpriteSource)>,
    render_pipelines: BTreeMap<String, (u32, RenderPipeline)>,
    particle_groups: BTreeMap<String, (u32, ParticleGroup)>,
    item_model_properties: BTreeMap<String, (u32, ItemModelProperty)>,
    item_decorations: BTreeMap<String, (u32, ItemDecoration)>,
}

impl ModRenderRegistry {
    /// A mod's registry with its owned namespaces (id first, then aliases).
    pub fn new(namespaces: Vec<String>) -> Self {
        Self {
            namespaces,
            ..Self::default()
        }
    }

    fn namespaces(&self) -> &[String] {
        &self.namespaces
    }

    fn check_name(name: &str) -> Result<(), String> {
        if !valid_local_name(name) {
            return Err("registration name must be [a-z0-9_.-]{1,32}".into());
        }
        Ok(())
    }

    fn insert<T>(
        next_id: &mut u32,
        map: &mut BTreeMap<String, (u32, T)>,
        name: String,
        value: T,
    ) -> Result<u32, String> {
        if let Some((id, slot)) = map.get_mut(&name) {
            *slot = value;
            return Ok(*id);
        }
        if map.len() >= MAX_REGISTRATIONS_PER_CATEGORY {
            return Err(format!(
                "at most {MAX_REGISTRATIONS_PER_CATEGORY} registrations per category"
            ));
        }
        *next_id += 1;
        let id = *next_id;
        map.insert(name, (id, value));
        Ok(id)
    }

    pub fn register_block_color_handler(
        &mut self,
        name: String,
        handler: ColorHandler,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        validate_color_handler(&handler, self.namespaces())?;
        Self::insert(
            &mut self.next_id,
            &mut self.block_color_handlers,
            name,
            handler,
        )
    }

    pub fn register_item_color_handler(
        &mut self,
        name: String,
        handler: ColorHandler,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        validate_color_handler(&handler, self.namespaces())?;
        Self::insert(
            &mut self.next_id,
            &mut self.item_color_handlers,
            name,
            handler,
        )
    }

    pub fn register_model(
        &mut self,
        kind: ModelKind,
        name: String,
        binding: ModelBinding,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        let what = match kind {
            ModelKind::Item => "item model",
            ModelKind::Block => "block model",
            ModelKind::Fluid => "fluid model",
        };
        validate_model_binding(&binding, self.namespaces(), what)?;
        let map = match kind {
            ModelKind::Item => &mut self.item_models,
            ModelKind::Block => &mut self.block_models,
            ModelKind::Fluid => &mut self.fluid_models,
        };
        Self::insert(&mut self.next_id, map, name, binding)
    }

    pub fn register_special_model_renderer(
        &mut self,
        name: String,
        renderer: SpecialModelRenderer,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        validate_special_renderer(&renderer, self.namespaces())?;
        Self::insert(
            &mut self.next_id,
            &mut self.special_model_renderers,
            name,
            renderer,
        )
    }

    pub fn register_texture_atlas(
        &mut self,
        name: String,
        atlas: TextureAtlas,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        validate_texture_atlas(&atlas, self.namespaces())?;
        Self::insert(&mut self.next_id, &mut self.texture_atlases, name, atlas)
    }

    pub fn register_sprite_source(
        &mut self,
        name: String,
        source: SpriteSource,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        validate_sprite_source(&source, self.namespaces())?;
        Self::insert(&mut self.next_id, &mut self.sprite_sources, name, source)
    }

    pub fn register_render_pipeline(
        &mut self,
        name: String,
        pipeline: RenderPipeline,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        Self::insert(
            &mut self.next_id,
            &mut self.render_pipelines,
            name,
            pipeline,
        )
    }

    pub fn register_particle_group(
        &mut self,
        name: String,
        group: ParticleGroup,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        validate_particle_group(&group, self.namespaces())?;
        Self::insert(&mut self.next_id, &mut self.particle_groups, name, group)
    }

    pub fn register_item_model_property(
        &mut self,
        name: String,
        property: ItemModelProperty,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        validate_item_model_property(&property, self.namespaces())?;
        Self::insert(
            &mut self.next_id,
            &mut self.item_model_properties,
            name,
            property,
        )
    }

    pub fn register_item_decoration(
        &mut self,
        name: String,
        decoration: ItemDecoration,
    ) -> Result<u32, String> {
        Self::check_name(&name)?;
        validate_item_decoration(&decoration, self.namespaces())?;
        Self::insert(
            &mut self.next_id,
            &mut self.item_decorations,
            name,
            decoration,
        )
    }

    /// Remove every entry and return how many went; ids start at 1 again.
    pub fn clear(&mut self) -> u32 {
        let count = self.len() as u32;
        self.block_color_handlers.clear();
        self.item_color_handlers.clear();
        self.item_models.clear();
        self.block_models.clear();
        self.fluid_models.clear();
        self.special_model_renderers.clear();
        self.texture_atlases.clear();
        self.sprite_sources.clear();
        self.render_pipelines.clear();
        self.particle_groups.clear();
        self.item_model_properties.clear();
        self.item_decorations.clear();
        self.next_id = 0;
        count
    }

    pub fn len(&self) -> usize {
        self.block_color_handlers.len()
            + self.item_color_handlers.len()
            + self.item_models.len()
            + self.block_models.len()
            + self.fluid_models.len()
            + self.special_model_renderers.len()
            + self.texture_atlases.len()
            + self.sprite_sources.len()
            + self.render_pipelines.len()
            + self.particle_groups.len()
            + self.item_model_properties.len()
            + self.item_decorations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Append this mod's entries under `owner` to a combined snapshot.
    pub fn snapshot_into(&self, owner: &str, out: &mut ClientRenderRegistrySnapshot) {
        fn push<T: Clone>(
            dst: &mut Vec<Registered<T>>,
            owner: &str,
            map: &BTreeMap<String, (u32, T)>,
        ) {
            let mut entries: Vec<_> = map.values().collect();
            entries.sort_by_key(|(id, _)| *id);
            for (id, value) in entries {
                dst.push(Registered {
                    owner: owner.to_owned(),
                    id: *id,
                    value: value.clone(),
                });
            }
        }
        push(
            &mut out.block_color_handlers,
            owner,
            &self.block_color_handlers,
        );
        push(
            &mut out.item_color_handlers,
            owner,
            &self.item_color_handlers,
        );
        push(&mut out.item_models, owner, &self.item_models);
        push(&mut out.block_models, owner, &self.block_models);
        push(&mut out.fluid_models, owner, &self.fluid_models);
        push(
            &mut out.special_model_renderers,
            owner,
            &self.special_model_renderers,
        );
        push(&mut out.texture_atlases, owner, &self.texture_atlases);
        push(&mut out.sprite_sources, owner, &self.sprite_sources);
        push(&mut out.render_pipelines, owner, &self.render_pipelines);
        push(&mut out.particle_groups, owner, &self.particle_groups);
        push(
            &mut out.item_model_properties,
            owner,
            &self.item_model_properties,
        );
        let start = out.item_decorations.len();
        push(&mut out.item_decorations, owner, &self.item_decorations);
        for (name, (id, _)) in &self.item_decorations {
            if let Some((_, pipeline)) = self.render_pipelines.get(name)
                && pipeline.program == PipelineProgram::Gui
                && let Some(index) = out.item_decorations[start..]
                    .iter()
                    .position(|e| e.id == *id)
            {
                out.decoration_pipelines.insert(start + index, *pipeline);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ns() -> Vec<String> {
        vec!["mymod".into()]
    }

    #[test]
    fn resource_ids_reject_traversal_and_foreign_namespaces() {
        assert!(valid_resource_id("mymod:block/glow"));
        assert!(!valid_resource_id("mymod:block/../secret"));
        assert!(!valid_resource_id("mymod:"));
        assert!(!valid_resource_id("mymod:block//glow"));
        assert!(!valid_resource_id("Mymod:Block"));
        assert!(allowed_resource("minecraft:block/stone", &ns()));
        assert!(allowed_resource("mymod:block/glow", &ns()));
        assert!(!allowed_resource("other:block/glow", &ns()));
        assert!(owned_resource("mymod:block/glow", &ns()));
        assert!(!owned_resource("minecraft:block/stone", &ns()));
    }

    #[test]
    fn shared_pipeline_selection_follows_owner_order_and_stable_ids() {
        use PipelineProgram::*;
        let mut first = ModRenderRegistry::new(ns());
        let mut last = ModRenderRegistry::new(ns());
        let base = RenderPipeline {
            program: Solid,
            blend: PipelineBlend::Opaque,
            depth_test: true,
            depth_write: true,
            cull: true,
        };
        let programs = [Solid, Cutout, Translucent, Entity, Item, Lines, Sky, Text];
        for (i, program) in programs.into_iter().enumerate() {
            first
                .register_render_pipeline(format!("pass{i}"), RenderPipeline { program, ..base })
                .unwrap();
        }
        first
            .register_render_pipeline(
                "gui".into(),
                RenderPipeline {
                    program: Gui,
                    ..base
                },
            )
            .unwrap();
        let older = RenderPipeline {
            blend: PipelineBlend::Invert,
            ..base
        };
        let newer = RenderPipeline {
            blend: PipelineBlend::Additive,
            ..base
        };
        last.register_render_pipeline("z".into(), base).unwrap();
        last.register_render_pipeline("a".into(), newer).unwrap();
        assert_eq!(last.register_render_pipeline("z".into(), older), Ok(1));
        let mut snapshot = ClientRenderRegistrySnapshot::default();
        first.snapshot_into("first", &mut snapshot);
        last.snapshot_into("last", &mut snapshot);
        assert_eq!(Gui.selected(&snapshot.render_pipelines), None);
        for program in programs {
            let expected = if program == Solid {
                newer
            } else {
                RenderPipeline { program, ..base }
            };
            assert_eq!(program.selected(&snapshot.render_pipelines), Some(expected));
        }
        last.clear();
        let mut snapshot = ClientRenderRegistrySnapshot::default();
        first.snapshot_into("first", &mut snapshot);
        last.snapshot_into("last", &mut snapshot);
        assert_eq!(Solid.selected(&snapshot.render_pipelines), Some(base));
        assert_eq!(Solid.selected(&[]), None);
    }

    #[test]
    fn registry_replaces_by_name_and_clears_with_count() {
        let mut r = ModRenderRegistry::new(ns());
        let handler = ColorHandler {
            target: "mymod:block/glow".into(),
            tint_index: 0,
            color: 0x00FF00,
            property: None,
            value: None,
        };
        let first = r
            .register_block_color_handler("tint".into(), handler.clone())
            .unwrap();
        assert_eq!(first, 1);
        let changed = ColorHandler {
            color: 0x0000FF,
            ..handler.clone()
        };
        assert_eq!(
            r.register_block_color_handler("tint".into(), changed.clone())
                .unwrap(),
            first
        );
        let mut snap = ClientRenderRegistrySnapshot::default();
        r.snapshot_into("mymod", &mut snap);
        assert_eq!(snap.block_color_handlers.len(), 1);
        assert_eq!(snap.block_color_handlers[0].value, changed);
        assert!(
            r.register_block_color_handler("../bad".into(), handler)
                .is_err()
        );
        assert_eq!(r.clear(), 1);
        assert!(r.is_empty());
    }
}
