//! Block entity data: what a chunk stores for its block entities (`BlockEntity`
//! and its payloads). Plain data, as vanilla's block entities are world data;
//! their behaviour lives with the features that use them (`containers`,
//! `brewing`, `signs`, ...), which re-export these types under their old paths.
use horizon_client_core::{text::Text, who::Who};
use horizon_items::{banner_layer::BannerLayer, items::ItemStack};
use horizon_world::{
    level::sculk::SculkSpreader,
    nbt::{Compound, Tag},
};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

/// An entity's UUID as its four ints (`UUIDUtil.CODEC`).
pub type Uuid = [i32; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FurnaceKind {
    Furnace,
    BlastFurnace,
    Smoker,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Furnace {
    pub kind: FurnaceKind,
    /// input, fuel, result
    pub items: [Option<ItemStack>; 3],
    pub lit_remaining: i32,
    pub lit_total: i32,
    pub cooking_timer: i32,
    pub cooking_total: i32,
    pub speed: f32,
    /// `AbstractFurnaceBlockEntity.recipesUsed`: how many of each recipe this furnace has
    /// made since a player last took from its output. The experience is owed per recipe
    /// rather than per item, and a save keeps it as the `RecipesUsed` compound.
    pub recipes_used: HashMap<String, u32>,
}
#[derive(Clone, Debug)]
pub enum BlockEntity {
    Chest(Vec<Option<ItemStack>>),
    Furnace(Furnace),
    Brewing(Box<BrewingStand>),
    /// Signs and hanging signs (`SignBlockEntity`).
    Sign(SignData),
    /// `JukeboxBlockEntity`: the record and its `JukeboxSongPlayer`.
    Jukebox(Jukebox),
    /// `BeaconBlockEntity`.
    Beacon(Box<Beacon>),
    /// `LecternBlockEntity`: the book and the open page.
    Lectern(Lectern),
    /// Sculk sensors, shriekers and catalysts (`crate::sculk`).
    Sculk(Box<SculkEntity>),
    /// `CreakingHeartBlockEntity`: its protector and the hurt emitter.
    CreakingHeart(Box<CreakingHeart>),
    /// `BannerBlockEntity`: the pattern layers.
    Banner(Banner),
    /// `CrafterBlockEntity`.
    Crafter(Crafter),
    /// `SpawnerBlockEntity` (`crate::mobs::spawner`).
    Spawner(Box<Spawner>),
    /// `TrialSpawnerBlockEntity` (`crate::mobs::trial_spawner`).
    TrialSpawner(Box<TrialSpawner>),
    /// `VaultBlockEntity` (`crate::vault`).
    Vault(Box<Vault>),
    /// `BeehiveBlockEntity` of beehives and bee nests (`crate::beehive`).
    Beehive(Box<Beehive>),
    /// `CommandBlockEntity` of the three command blocks (`crate::command_block`).
    CommandBlock(Box<CommandBlock>),
    /// `CampfireBlockEntity` of campfires and soul campfires.
    Campfire(Box<Campfire>),
    /// `SkullBlockEntity` of every skull and head block.
    Skull(Skull),
    /// `TheEndGatewayBlockEntity`: its age and configured destination.
    EndGateway(EndGateway),
    /// `DaylightDetectorBlockEntity`: no data, only the ticker
    /// (`DaylightDetectorBlock.tickEntity`).
    DaylightDetector,
    /// Suspicious sand and gravel: saved loot and the transient brushed face.
    Brushable(Box<Brushable>),
    /// A shelf holds three displayed item stacks.
    Shelf(Box<Shelf>),
    /// `ChiseledBookShelfBlockEntity`: a `Container` of six one-book slots.
    ChiseledBookshelf(Box<ChiseledBookshelf>),
    /// A block entity of a mod (`native_block_entity`), kept as its saved
    /// compound for the mod to read and change.
    Mod(Box<ModBlockEntity>),
    /// `PotentSulfurBlockEntity` (`game/potent_sulfur.rs`).
    PotentSulfur(PotentSulfur),
    /// `StructureBlockEntity` (`structure_block.rs`).
    StructureBlock(Box<crate::structure_block::StructureBlock>),
    /// `JigsawBlockEntity` (`jigsaw_block.rs`).
    JigsawBlock(Box<crate::jigsaw_block::JigsawBlock>),
    /// `TestBlockEntity` (`test_block.rs`).
    TestBlock(Box<crate::test_block::TestBlock>),
    /// `TestInstanceBlockEntity` (`test_instance_block.rs`).
    TestInstanceBlock(Box<crate::test_instance_block::TestInstanceBlock>),
}
/// A mod's block entity, read and changed through its fields
/// (`ModBlockEntityFields`) as a struct's: `entity.nbt`. Each change goes
/// through `DerefMut` and gives it a new `revision`, so a client tells
/// whether what it kept of it (`BlockEntityDraw::keep`) is still right
/// without comparing the whole entity, and no write can skip that.
pub struct ModBlockEntity {
    fields: ModBlockEntityFields,
    revision: ModRevision,
}
/// What a `ModBlockEntity` holds: its type id (`mymod:machine`), its saved
/// compound without `id`, `x`, `y`, `z` and `Items`, its item slots
/// (`Items`) when its block has a container (`ModContainer`), and the data
/// slots its menu shows (`ContainerData`: a furnace menu's flame and arrow),
/// which the mod sets and nothing saves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModBlockEntityFields {
    pub id: String,
    pub nbt: Compound,
    pub items: Vec<Option<ItemStack>>,
    pub data: Vec<i32>,
}
/// API 49: where a WASM server mod's block entity attachment is saved.
pub const ATTACHMENT_KEY: &str = "horizon:block_entity";
pub const ATTACHMENT_SLOTS: usize = 8;
pub const ATTACHMENT_DATA: usize = 4096;
/// API 49: one WASM server mod's data on a mod block entity. `made` says the
/// host created the block entity for it, so detaching may remove it again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModAttachment {
    pub owner: String,
    pub slots: Vec<i32>,
    pub data: Vec<u8>,
    pub ticking: bool,
    pub made: bool,
    /// How many of `slots` the block's menu shows as its data (0..=8),
    /// saved as `menu` only when set.
    pub menu: u32,
    /// API 51: the geometry and texture ids the client draws at the block,
    /// saved as `model` and `texture` only when set.
    pub model: Option<(String, String)>,
    /// API 54: the animation the client plays on `model`, saved as
    /// `animation` only when set.
    pub animation: Option<AttachedAnimation>,
}
/// API 54: an animation of the bound model's animation file, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct AttachedAnimation {
    pub name: String,
    /// The game time it started at.
    pub start: i64,
    /// 0..=16, 1 real time.
    pub speed: f32,
    /// 0 as the file says, 1 once, 2 repeat, 3 hold.
    pub mode: u8,
}
impl ModAttachment {
    /// The menu data its bound slots show: zero-padded, clamped to what a
    /// `ClientboundContainerSetData` carries (a short).
    pub fn menu_data(&self) -> Vec<i32> {
        (0..self.menu as usize)
            .map(|i| {
                self.slots
                    .get(i)
                    .map_or(0, |&v| v.clamp(i16::MIN.into(), i16::MAX.into()))
            })
            .collect()
    }
}
/// Which contents a `ModBlockEntity` has had: one per entity made (a clone
/// is another), counted on by each change. Equal revisions, equal contents.
/// Neither saved nor compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModRevision {
    born: u64,
    changes: u64,
}
static MOD_BLOCK_ENTITIES_MADE: AtomicU64 = AtomicU64::new(0);
impl ModBlockEntity {
    /// Saved API 30 values, isolated by the host-supplied manifest id.
    pub fn mod_data(&self, mod_id: &str) -> Result<Option<String>, String> {
        use horizon_world::nbt::{JavaString, Tag};
        let Some(tag) = self.nbt.get(&JavaString::from("horizon:mod_data")) else {
            return Ok(None);
        };
        let Tag::Compound(values) = tag else {
            return Err("block mod data is not a compound".into());
        };
        let Some(value) = values.get(&JavaString::from(mod_id)) else {
            return Ok(None);
        };
        let Tag::String(value) = value else {
            return Err("block mod data is not a string".into());
        };
        if value.0.len() > 4096 {
            return Err("block data exceeds 4096 bytes".into());
        }
        let value = value.to_string().map_err(|_| "block data is not UTF-8")?;
        if value.len() > 4096 {
            return Err("block data exceeds 4096 bytes".into());
        }
        Ok(Some(value))
    }
    pub fn set_mod_data(&mut self, mod_id: &str, value: Option<&str>) -> Result<(), String> {
        use horizon_world::nbt::{JavaString, Tag};
        if value.is_some_and(|s| s.len() > 4096) {
            return Err("block data exceeds 4096 bytes".into());
        }
        let key = JavaString::from("horizon:mod_data");
        let mut values = match self.nbt.get(&key) {
            None => Default::default(),
            Some(Tag::Compound(values)) => values.clone(),
            Some(_) => return Err("block mod data is not a compound".into()),
        };
        if let Some(value) = value {
            values.insert(mod_id.into(), Tag::String(value.into()));
        } else {
            values.remove(&JavaString::from(mod_id));
        }
        if values.is_empty() {
            self.nbt.remove(&key);
        } else {
            self.nbt.insert(key, Tag::Compound(values));
        }
        Ok(())
    }

    /// API 39/44: the saved energy state on this block, as (amount, capacity).
    /// A content block with no energy compound yet reports an empty store
    /// `(0, 0)`, so a mod can initialize it once. A malformed compound is not
    /// silently treated as empty.
    pub fn energy(&self) -> Option<(u64, u64)> {
        use horizon_world::nbt::{JavaString, Tag};
        let Some(energy) = self.nbt.get(&JavaString::from("horizon:energy")) else {
            return Some((0, 0));
        };
        let Tag::Compound(values) = energy else {
            return None;
        };
        let (Some(Tag::Long(amount)), Some(Tag::Long(capacity))) = (
            values.get(&JavaString::from("amount")),
            values.get(&JavaString::from("capacity")),
        ) else {
            return None;
        };
        if *amount < 0 || *capacity < 0 {
            return None;
        }
        Some((*amount as u64, *capacity as u64))
    }
    /// API 39: replace the saved energy state. Going through DerefMut gives
    /// the entity a new revision, so clients and mods see the change.
    pub fn set_energy(&mut self, amount: u64, capacity: u64) -> Result<(), String> {
        use horizon_world::nbt::{JavaString, Tag};
        if capacity > 1_000_000_000 || amount > capacity {
            return Err("energy outside its bounds".into());
        }
        self.nbt.insert(
            JavaString::from("horizon:energy"),
            Tag::compound([
                ("amount", Tag::Long(amount as i64)),
                ("capacity", Tag::Long(capacity as i64)),
            ]),
        );
        Ok(())
    }

    /// API 49: the WASM server mod attachment saved under
    /// `horizon:block_entity`, version 1. None when there is none. An unknown
    /// version or a malformed compound is an error, and stays as saved.
    pub fn attachment(&self) -> Result<Option<ModAttachment>, String> {
        use horizon_world::nbt::JavaString;
        let Some(tag) = self.nbt.get(&JavaString::from(ATTACHMENT_KEY)) else {
            return Ok(None);
        };
        let Tag::Compound(c) = tag else {
            return Err("block entity attachment is not a compound".into());
        };
        let get = |k: &str| c.get(&JavaString::from(k));
        match get("version") {
            Some(Tag::Int(1)) => {}
            Some(Tag::Int(v)) => return Err(format!("unsupported block entity version {v}")),
            _ => return Err("block entity attachment has no version".into()),
        }
        let (
            Some(Tag::String(owner)),
            Some(Tag::IntArray(slots)),
            Some(Tag::ByteArray(data)),
            Some(Tag::Byte(ticking)),
            Some(Tag::Byte(made)),
        ) = (
            get("owner"),
            get("slots"),
            get("data"),
            get("ticking"),
            get("made"),
        )
        else {
            return Err("malformed block entity attachment".into());
        };
        let owner = owner.to_string().map_err(|_| "owner is not UTF-8")?;
        let menu = match get("menu") {
            None => 0,
            Some(Tag::Int(n)) if (0..=ATTACHMENT_SLOTS as i32).contains(n) => *n as u32,
            Some(_) => return Err("malformed block entity attachment".into()),
        };
        let model = match (get("model"), get("texture")) {
            (None, None) => None,
            (Some(Tag::String(m)), Some(Tag::String(t))) => Some((
                m.to_string().map_err(|_| "model is not UTF-8")?,
                t.to_string().map_err(|_| "texture is not UTF-8")?,
            )),
            _ => return Err("malformed block entity attachment".into()),
        };
        let animation = match get("animation") {
            None => None,
            Some(Tag::Compound(a)) => {
                let get = |k: &str| a.get(&JavaString::from(k));
                let (
                    Some(Tag::String(name)),
                    Some(Tag::Long(start)),
                    Some(Tag::Float(speed)),
                    Some(Tag::Byte(mode @ 0..=3)),
                ) = (get("name"), get("start"), get("speed"), get("mode"))
                else {
                    return Err("malformed block entity attachment".into());
                };
                let speed = f32::from_bits(*speed);
                if !(0.0..=16.0).contains(&speed) {
                    return Err("malformed block entity attachment".into());
                }
                Some(AttachedAnimation {
                    name: name.to_string().map_err(|_| "animation is not UTF-8")?,
                    start: *start,
                    speed,
                    mode: *mode as u8,
                })
            }
            Some(_) => return Err("malformed block entity attachment".into()),
        };
        if owner.is_empty() || slots.len() > ATTACHMENT_SLOTS || data.len() > ATTACHMENT_DATA {
            return Err("malformed block entity attachment".into());
        }
        Ok(Some(ModAttachment {
            owner,
            slots: slots.clone(),
            data: data.clone(),
            ticking: *ticking != 0,
            made: *made != 0,
            menu,
            model,
            animation,
        }))
    }
    /// API 49: replace (or with None remove) the attachment. Refuses to
    /// overwrite one it cannot read, so a newer save's data is never lost.
    /// A bound menu's data (`ModAttachment::menu`) follows the slots: set
    /// here, cleared when the binding or attachment goes.
    pub fn set_attachment(&mut self, value: Option<&ModAttachment>) -> Result<(), String> {
        use horizon_world::nbt::JavaString;
        let was_bound = self.attachment()?.is_some_and(|a| a.menu > 0);
        let key = JavaString::from(ATTACHMENT_KEY);
        let Some(a) = value else {
            self.nbt.remove(&key);
            if was_bound {
                self.data.clear();
            }
            return Ok(());
        };
        if a.owner.is_empty()
            || a.slots.len() > ATTACHMENT_SLOTS
            || a.data.len() > ATTACHMENT_DATA
            || a.menu as usize > ATTACHMENT_SLOTS
            || a.animation
                .as_ref()
                .is_some_and(|x| !(0.0..=16.0).contains(&x.speed) || x.mode > 3)
        {
            return Err("block entity attachment out of bounds".into());
        }
        let mut tag = Tag::compound([
            ("version", Tag::Int(1)),
            ("owner", Tag::String(a.owner.as_str().into())),
            ("slots", Tag::IntArray(a.slots.clone())),
            ("data", Tag::ByteArray(a.data.clone())),
            ("ticking", Tag::Byte(a.ticking.into())),
            ("made", Tag::Byte(a.made.into())),
        ]);
        if let Tag::Compound(c) = &mut tag {
            if a.menu > 0 {
                c.insert("menu".into(), Tag::Int(a.menu as i32));
            }
            if let Some((model, texture)) = &a.model {
                c.insert("model".into(), Tag::String(model.as_str().into()));
                c.insert("texture".into(), Tag::String(texture.as_str().into()));
            }
            if let Some(a) = &a.animation {
                let anim = Tag::compound([
                    ("name", Tag::String(a.name.as_str().into())),
                    ("start", Tag::Long(a.start)),
                    ("speed", Tag::Float(a.speed.to_bits())),
                    ("mode", Tag::Byte(a.mode as i8)),
                ]);
                c.insert("animation".into(), anim);
            }
        }
        self.nbt.insert(key, tag);
        if was_bound || a.menu > 0 {
            self.data = a.menu_data();
        }
        Ok(())
    }
    /// API 49: after a load, a bound attachment's menu data again (`data` is
    /// never saved).
    pub fn refresh_menu_data(&mut self) {
        if let Ok(Some(a)) = self.attachment()
            && a.menu > 0
        {
            self.data = a.menu_data();
        }
    }

    pub fn new(fields: ModBlockEntityFields) -> Self {
        Self {
            fields,
            revision: ModRevision {
                born: MOD_BLOCK_ENTITIES_MADE.fetch_add(1, Ordering::Relaxed),
                changes: 0,
            },
        }
    }
    pub fn incarnation(&self) -> u64 {
        self.revision.born
    }
    pub fn revision(&self) -> ModRevision {
        self.revision
    }
    /// A client's copy loads the tag the server sent (`loadWithComponents`
    /// in `ClientPacketListener.handleBlockEntityData`): `tag`'s fields
    /// replace its own of the same names. One it already has as sent is
    /// left alone, so a tag sent again unchanged keeps its revision.
    pub fn merge_update_tag(&mut self, tag: &Compound) {
        for (k, v) in tag {
            if self.nbt.get(k) != Some(v) {
                self.nbt.insert(k.clone(), v.clone());
            }
        }
    }
}
impl From<ModBlockEntityFields> for ModBlockEntity {
    fn from(fields: ModBlockEntityFields) -> Self {
        Self::new(fields)
    }
}
impl Default for ModBlockEntity {
    fn default() -> Self {
        Self::new(ModBlockEntityFields::default())
    }
}
impl Clone for ModBlockEntity {
    fn clone(&self) -> Self {
        Self::new(self.fields.clone())
    }
}
impl PartialEq for ModBlockEntity {
    fn eq(&self, other: &Self) -> bool {
        self.fields == other.fields
    }
}
impl std::fmt::Debug for ModBlockEntity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.fields.fmt(f)
    }
}
impl std::ops::Deref for ModBlockEntity {
    type Target = ModBlockEntityFields;
    fn deref(&self) -> &ModBlockEntityFields {
        &self.fields
    }
}
impl std::ops::DerefMut for ModBlockEntity {
    fn deref_mut(&mut self) -> &mut ModBlockEntityFields {
        self.revision.changes += 1;
        &mut self.fields
    }
}
/// The container of a mod block's block entity, as a `WorldlyContainer`
/// says it: its slot count, the slots each face reaches
/// (`getSlotsForFace`, by `Direction`: down, up, north, south, west, east),
/// and the slots hoppers may put into (`canPlaceItemThroughFace`) and take
/// from (`canTakeItemThroughFace`); and the vanilla menu that shows its
/// slots when the block is used, if any (`MOD_MENUS`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModContainer {
    pub slots: usize,
    pub faces: [Vec<usize>; 6],
    pub inputs: Vec<usize>,
    pub outputs: Vec<usize>,
    pub menu: Option<String>,
}
/// The fluid tanks of a mod block's block entity, in the container's shape:
/// each tank's capacity in millibuckets, the tanks each face reaches, and
/// the tanks a fill may reach and a drain may take. The tanks' contents are
/// not here: they live in the entity's saved compound, under `fluids`, so
/// they survive restarts and the block's own tick reads them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModFluidTanks {
    /// Each tank's capacity in millibuckets, in tank order.
    pub tanks: Vec<i32>,
    pub faces: [Vec<usize>; 6],
    /// The tanks a fill may reach (`canPlaceItemThroughFace`).
    pub inputs: Vec<usize>,
    /// The tanks a drain may take from (`canTakeItemThroughFace`).
    pub outputs: Vec<usize>,
}
/// The energy buffer of a mod block's block entity (NeoForge's
/// `SimpleEnergyHandler`): its capacity, the most one insert and one extract
/// moves, and the faces a fill may come through and a drain may leave by.
/// The amount is not here: it lives in the entity's saved compound, under
/// `energy`, so it survives restarts and the block's own tick reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModEnergyBuffer {
    pub capacity: i32,
    /// The most one insert moves; 0 takes none.
    pub max_insert: i32,
    /// The most one extract moves; 0 gives none.
    pub max_extract: i32,
    /// The faces, by `Direction` number, a fill may come through.
    pub insert_faces: [bool; 6],
    /// The faces a drain may leave by.
    pub extract_faces: [bool; 6],
}
/// The vanilla menus a mod container can open, with the slot count each
/// shows: slot grids, and the furnaces' (input, fuel, result), whose four
/// data slots draw the flame (`data[0]` of `data[1]`) and the arrow
/// (`data[2]` of `data[3]`), as `AbstractFurnaceBlockEntity.dataAccess`.
pub const MOD_MENUS: [(&str, usize); 11] = [
    ("minecraft:furnace", 3),
    ("minecraft:blast_furnace", 3),
    ("minecraft:smoker", 3),
    ("minecraft:hopper", 5),
    ("minecraft:generic_3x3", 9),
    ("minecraft:generic_9x1", 9),
    ("minecraft:generic_9x2", 18),
    ("minecraft:generic_9x3", 27),
    ("minecraft:generic_9x4", 36),
    ("minecraft:generic_9x5", 45),
    ("minecraft:generic_9x6", 54),
];
/// `PotentSulfurBlockEntity`: the seconds left to the geyser's next change of
/// state (`waitingCountdown`, saved as `countdown`) and the game time of its
/// last eruption block event, which the client's plume counts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PotentSulfur {
    pub waiting_countdown: i32,
    pub eruption_tick: i64,
}
impl Default for PotentSulfur {
    fn default() -> Self {
        Self {
            waiting_countdown: -1,
            eruption_tick: -1,
        }
    }
}
/// `BrushableBlockEntity`: the loot table is resolved on the first brush.
#[derive(Clone, Debug, Default)]
pub struct Brushable {
    pub loot_table: Option<horizon_world::nbt::Tag>,
    pub loot_seed: Option<horizon_world::nbt::Tag>,
    pub item: Option<ItemStack>,
    /// Direction's legacy network id; not saved to disk by vanilla.
    pub hit_direction: Option<i32>,
}
/// `ShelfBlockEntity`'s displayed slots and alignment flag.
#[derive(Clone, Debug, Default)]
pub struct Shelf {
    pub items: [Option<ItemStack>; 3],
    pub align_to_bottom: bool,
}
/// `ChiseledBookShelfBlockEntity`: six slots and `lastInteractedSlot`.
#[derive(Clone, Debug, PartialEq)]
pub struct ChiseledBookshelf {
    pub items: [Option<ItemStack>; 6],
    pub last_slot: i32,
}
impl Default for ChiseledBookshelf {
    fn default() -> Self {
        Self {
            items: Default::default(),
            last_slot: -1,
        }
    }
}
/// `TheEndGatewayBlockEntity`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndGateway {
    pub age: i64,
    pub exit_portal: Option<[i32; 3]>,
    pub exact_teleport: bool,
}
/// `CampfireBlockEntity`: four cooking slots, each with its
/// `cookingProgress` and `cookingTime` (the recipe's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Campfire {
    pub items: [Option<ItemStack>; 4],
    pub progress: [i32; 4],
    pub total: [i32; 4],
}
/// `SkullBlockEntity`: the player profile the head shows (kept as loaded:
/// a compound, or a string when it names a player only), the note block
/// sound and `custom_name`.
#[derive(Clone, Debug, Default)]
pub struct Skull {
    pub profile: Option<horizon_world::nbt::Tag>,
    pub note_block_sound: Option<String>,
    pub custom_name: Option<horizon_world::nbt::Tag>,
    /// What `profile` draws, read from it once rather than every frame.
    pub skin: Option<SkullSkin>,
}
/// `SkullBlockRenderer.getPlayerSkin` of a head's profile: its skin's URL
/// with the `skins/<sha1>` sprite it downloads to, and the
/// `DefaultPlayerSkin` drawn until that sprite is there (steve for a
/// profile with no id).
#[derive(Clone, Debug)]
pub struct SkullSkin {
    pub download: Option<(String, String)>,
    /// `ResolvableProfile.nameOrId` when the profile is `Dynamic` (a name or
    /// an id only): the key `skins::Resolver` resolves it by.
    pub dynamic: Option<NameOrId>,
    /// `PlayerSkin.Patch.body`: the profile's `texture`, a resource pack
    /// texture drawn instead of any skin.
    pub texture: Option<String>,
    pub fallback: &'static str,
}
/// `Either<String, UUID>`: the key a `Dynamic` `ResolvableProfile` resolves
/// by (`ResolvableProfile.nameOrId`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NameOrId {
    Name(String),
    Id(u128),
}
/// `CrafterBlockEntity`: nine slots that can be disabled, the powered flag
/// and the ticks left in the crafting animation.
#[derive(Clone, Debug, Default)]
pub struct Crafter {
    pub items: [Option<ItemStack>; 9],
    pub disabled: [bool; 9],
    pub triggered: bool,
    pub crafting_ticks: i32,
    /// The block state's `triggered` when last ticked (not saved): the block
    /// entity flag follows it only when it changes (`CrafterBlock.neighborChanged`).
    pub state_triggered: Option<bool>,
}
#[derive(Clone, Debug, Default)]
pub struct Banner {
    pub layers: Vec<BannerLayer>,
    pub name: Option<String>,
    /// Components not consumed by BannerBlockEntity's implicit fields.
    pub components: horizon_world::nbt::Compound,
}
/// `CreakingHeartBlockEntity` (the logic is in `game/creaking.rs`).
#[derive(Clone, Debug, Default)]
pub struct CreakingHeart {
    /// The protector: its entity id once resolved, and its UUID (the saved form).
    pub creaking: Option<(Option<u32>, [i32; 4])>,
    pub ticks_existed: i64,
    pub ticker: i32,
    /// Ticks left of the hurt effect (`emitter`) and where it heads.
    pub emitter: i32,
    pub emitter_target: Option<[f64; 3]>,
    pub output_signal: i32,
}
#[derive(Clone, Debug, Default)]
pub struct Lectern {
    pub book: Option<ItemStack>,
    pub page: i32,
}
#[derive(Clone, Debug, Default)]
pub struct Beacon {
    pub levels: i32,
    /// Effect ids (`minecraft:speed`).
    pub primary: Option<String>,
    pub secondary: Option<String>,
    /// Beam sections (RGB colour, height) and the ones being rebuilt.
    pub sections: Vec<(u32, i32)>,
    pub checking: Vec<(u32, i32)>,
    pub last_check_y: i32,
}
#[derive(Clone, Debug, Default)]
pub struct Jukebox {
    /// `JukeboxBlockEntity`'s one slot (`ContainerSingleItem`), so a hopper or
    /// a dropper reaches it as it reaches any container.
    pub items: [Option<ItemStack>; 1],
    /// `ticks_since_song_started`, while a song plays.
    pub ticks: i64,
    pub playing: bool,
}
impl Jukebox {
    /// `JukeboxBlockEntity.getTheItem`: the disc it holds.
    pub fn record(&self) -> Option<&ItemStack> {
        self.items[0].as_ref()
    }
}
/// `BrewingStandBlockEntity` state. Slots: 0-2 bottles, 3 ingredient, 4 fuel.
#[derive(Clone, Debug, Default)]
pub struct BrewingStand {
    pub items: [Option<ItemStack>; 5],
    pub brew_time: i32,
    pub total_brew_time: i32,
    pub fuel: i32,
    pub total_fuel: i32,
    pub speed: f32,
    pub ingredient: Option<Arc<str>>,
    pub last_bottles: Option<[bool; 3]>,
}
/// One sign side (`SignText`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignText {
    pub lines: [String; 4],
    /// `DyeColor` id.
    pub color: u8,
    pub glowing: bool,
    /// The `click_event` in each line's component style, as saved.
    pub click: [Option<Tag>; 4],
    /// Each line's saved component when it is more than plain text (a colour,
    /// siblings, a list), so its style survives loading, saving and the
    /// network. See `SignText::message` for a line edited since.
    pub saved: [Option<SavedLine>; 4],
}
/// A sign line's saved component and the text it showed when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedLine {
    pub text: String,
    pub component: Tag,
}
/// `SignBlockEntity` / `HangingSignBlockEntity` data.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SignData {
    pub hanging: bool,
    pub front: SignText,
    pub back: SignText,
    pub waxed: bool,
    /// `allow_op_features`: the sign's click events may run commands.
    pub allow_op_features: bool,
}
/// `VibrationInfo`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Info {
    pub event: &'static str,
    pub distance: f32,
    pub pos: [f64; 3],
    pub source: Option<Who>,
    pub owner: Option<Who>,
}
/// `VibrationSelector`: the closest, then highest-frequency candidate of a tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selector {
    pub current: Option<(Info, i64)>,
}
/// `VibrationSystem.Data`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub current: Option<Info>,
    pub travel: i32,
    pub selector: Selector,
}
/// Which sculk block entity this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SculkKind {
    Sensor,
    Calibrated,
    Shrieker,
    Catalyst,
}
/// `SculkSensorBlockEntity`, `CalibratedSculkSensorBlockEntity`,
/// `SculkShriekerBlockEntity` and `SculkCatalystBlockEntity`.
#[derive(Clone, Debug)]
pub struct SculkEntity {
    pub kind: SculkKind,
    pub vibration: Data,
    /// `last_vibration_frequency` (sensors).
    pub last_frequency: i32,
    /// `warning_level` (shriekers).
    pub warning_level: i32,
    /// The catalyst's charge cursors.
    pub spreader: SculkSpreader,
}
/// `SpawnData.CustomSpawnRules`: the block and sky light the spawn block
/// must have (inclusive ranges within 0..=15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CustomSpawnRules {
    pub block: (i32, i32),
    pub sky: (i32, i32),
}
/// `SpawnData`: the entity to spawn, optional light rules and an equipment
/// table (kept as loaded).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpawnData {
    pub entity: Compound,
    pub custom_spawn_rules: Option<CustomSpawnRules>,
    pub equipment: Option<Tag>,
}
/// Which `SpawnData` is next: one of the potentials (the same object in
/// vanilla, so changing it changes the potential) or its own.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Potential(usize),
    Own(SpawnData),
}
/// `BaseSpawner`.
#[derive(Clone, Debug, PartialEq)]
pub struct Spawner {
    pub spawn_delay: i32,
    /// `SpawnPotentials`: data and weight.
    pub potentials: Vec<(SpawnData, i32)>,
    pub next: Option<Next>,
    pub min_spawn_delay: i32,
    pub max_spawn_delay: i32,
    pub spawn_count: i32,
    pub max_nearby_entities: i32,
    pub required_player_range: i32,
    pub spawn_range: i32,
    /// The client copy's delay (`spawnDelay` on the client level), which
    /// speeds the spin up as the next spawn nears.
    pub client_delay: i32,
    pub spin: f64,
    pub o_spin: f64,
}
impl Default for Spawner {
    fn default() -> Self {
        Self {
            spawn_delay: 20,
            potentials: Vec::new(),
            next: None,
            min_spawn_delay: 200,
            max_spawn_delay: 800,
            spawn_count: 4,
            max_nearby_entities: 6,
            required_player_range: 16,
            spawn_range: 4,
            client_delay: 20,
            spin: 0.0,
            o_spin: 0.0,
        }
    }
}
/// `TrialSpawnerConfig`.
#[derive(Clone, Debug, PartialEq)]
pub struct TrialConfig {
    pub spawn_range: i32,
    pub total_mobs: f32,
    pub simultaneous_mobs: f32,
    pub total_mobs_added_per_player: f32,
    pub simultaneous_mobs_added_per_player: f32,
    pub ticks_between_spawn: i32,
    pub spawn_potentials: Vec<(SpawnData, i32)>,
    pub loot_tables_to_eject: Vec<(String, i32)>,
    pub items_to_drop_when_ominous: String,
}
impl Default for TrialConfig {
    /// `TrialSpawnerConfig.Builder`'s defaults.
    fn default() -> Self {
        Self {
            spawn_range: 4,
            total_mobs: 6.0,
            simultaneous_mobs: 2.0,
            total_mobs_added_per_player: 2.0,
            simultaneous_mobs_added_per_player: 1.0,
            ticks_between_spawn: 40,
            spawn_potentials: Vec::new(),
            loot_tables_to_eject: vec![
                ("minecraft:spawners/trial_chamber/consumables".into(), 1),
                ("minecraft:spawners/trial_chamber/key".into(), 1),
            ],
            items_to_drop_when_ominous:
                "minecraft:spawners/trial_chamber/items_to_drop_when_ominous".into(),
        }
    }
}
/// A `Holder<TrialSpawnerConfig>` as saved: a registry id
/// (`minecraft:trial_chamber/breeze/normal`) or an inline config.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfigSlot {
    /// The value as loaded, written back as is; None for the default.
    pub saved: Option<Tag>,
    pub config: TrialConfig,
}
/// `TrialSpawner` with its `TrialSpawnerStateData`.
#[derive(Clone, Debug, PartialEq)]
pub struct TrialSpawner {
    pub normal: ConfigSlot,
    pub ominous: ConfigSlot,
    pub target_cooldown_length: i32,
    pub required_player_range: i32,
    pub detected_players: Vec<Uuid>,
    pub current_mobs: Vec<Uuid>,
    pub cooldown_ends_at: i64,
    pub next_mob_spawns_at: i64,
    pub total_mobs_spawned: i32,
    pub next_spawn_data: Option<SpawnData>,
    pub ejecting_loot_table: Option<String>,
    /// `isOminous`, set from the block on every server tick.
    pub is_ominous: bool,
    /// The server's display entity exists (`getOrCreateDisplayEntity`): it is
    /// made once per loaded block entity and kept.
    pub has_display: bool,
    pub spin: f64,
    pub o_spin: f64,
    /// `getDispensingItems`, kept once rolled (not saved): the ominous items
    /// and their weights (the rolled counts).
    pub dispensing: Option<Vec<ItemStack>>,
}
impl Default for TrialSpawner {
    fn default() -> Self {
        Self {
            normal: ConfigSlot::default(),
            ominous: ConfigSlot::default(),
            target_cooldown_length: 36000,
            required_player_range: 14,
            detected_players: Vec::new(),
            current_mobs: Vec::new(),
            cooldown_ends_at: 0,
            next_mob_spawns_at: 0,
            total_mobs_spawned: 0,
            next_spawn_data: None,
            ejecting_loot_table: None,
            is_ominous: false,
            has_display: false,
            spin: 0.0,
            o_spin: 0.0,
            dispensing: None,
        }
    }
}
/// `VaultConfig`.
#[derive(Clone, Debug, PartialEq)]
pub struct VaultConfig {
    pub loot_table: String,
    pub activation_range: f64,
    pub deactivation_range: f64,
    /// None when the config has no key (`ItemStack.EMPTY`): the vault never opens.
    pub key_item: Option<ItemStack>,
    pub override_loot_table_to_display: Option<String>,
}
/// `VaultBlockEntity`: its config, server data and shared data.
#[derive(Clone, Debug, PartialEq)]
pub struct Vault {
    pub config: VaultConfig,
    /// `VaultServerData`, oldest rewarded player first.
    pub rewarded_players: Vec<Uuid>,
    pub state_updating_resumes_at: i64,
    /// Popped from the end.
    pub items_to_eject: Vec<ItemStack>,
    pub total_ejections_needed: i32,
    pub last_insert_fail_timestamp: i64,
    /// `VaultSharedData`.
    pub display_item: Option<ItemStack>,
    pub connected_players: Vec<Uuid>,
    pub connected_particles_range: f64,
    /// The shared data changed since the last tick sent it.
    pub shared_dirty: bool,
    /// `VaultClientData`: the display item's spin and the previous tick's, in degrees.
    pub spin: f32,
    pub o_spin: f32,
}
/// `BeehiveBlockEntity`: the bees inside and the flower one of them knew.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beehive {
    pub bees: Vec<Occupant>,
    pub flower: Option<[i32; 3]>,
}
/// `BeehiveBlockEntity.Occupant`: a bee's tag (with its `id`), its time in
/// the hive and the time it stays at least.
#[derive(Clone, Debug, PartialEq)]
pub struct Occupant {
    pub entity_data: Tag,
    pub ticks_in_hive: i32,
    pub min_ticks_in_hive: i32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct CommandBlock {
    pub command: String,
    pub success_count: i32,
    /// `CustomName` as saved (a text component).
    pub custom_name: Option<Tag>,
    pub track_output: bool,
    pub last_output: Option<Text>,
    pub update_last_execution: bool,
    /// The game time of the last run, -1 for none.
    pub last_execution: i64,
    pub powered: bool,
    pub auto: bool,
    pub condition_met: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api49_attachment_roundtrips_and_newer_versions_stay_as_saved() {
        let mut m = ModBlockEntity::default();
        assert_eq!(m.attachment(), Ok(None));
        let a = ModAttachment {
            owner: "machine".into(),
            slots: vec![1, -2, i32::MAX],
            data: vec![0, 255, 7],
            ticking: true,
            made: false,
            menu: 0,
            model: None,
            animation: None,
        };
        m.set_attachment(Some(&a)).unwrap();
        assert_eq!(m.attachment(), Ok(Some(a.clone())));
        let mut modelled = a.clone();
        modelled.model = Some(("ruby:forge".into(), "ruby:entity/forge".into()));
        m.set_attachment(Some(&modelled)).unwrap();
        assert_eq!(m.attachment(), Ok(Some(modelled.clone())));
        // API 54: its animation, saved; out of bounds it is never written.
        let mut animated = modelled.clone();
        animated.animation = Some(AttachedAnimation {
            name: "animation.forge.spin".into(),
            start: -5,
            speed: 0.25,
            mode: 2,
        });
        m.set_attachment(Some(&animated)).unwrap();
        assert_eq!(m.attachment(), Ok(Some(animated.clone())));
        for (speed, mode) in [(f32::NAN, 0), (17.0, 0), (1.0, 4)] {
            let mut bad = animated.clone();
            bad.animation.as_mut().unwrap().speed = speed;
            bad.animation.as_mut().unwrap().mode = mode;
            assert!(m.set_attachment(Some(&bad)).is_err());
        }
        assert_eq!(m.attachment(), Ok(Some(animated)));
        let mut big = a.clone();
        big.slots = vec![0; 9];
        assert!(m.set_attachment(Some(&big)).is_err());
        big.slots.clear();
        big.data = vec![0; 4097];
        assert!(m.set_attachment(Some(&big)).is_err());
        m.set_attachment(None).unwrap();
        assert_eq!(m.attachment(), Ok(None));
        // A newer save: kept byte for byte, never read or overwritten.
        let newer = Tag::compound([("version", Tag::Int(2)), ("x", Tag::Long(5))]);
        m.nbt.insert(ATTACHMENT_KEY.into(), newer.clone());
        assert!(m.attachment().unwrap_err().contains("version 2"));
        assert!(m.set_attachment(Some(&a)).is_err());
        assert!(m.set_attachment(None).is_err());
        assert_eq!(m.nbt.get(&ATTACHMENT_KEY.into()), Some(&newer));
        m.nbt.insert(
            ATTACHMENT_KEY.into(),
            Tag::compound([("version", Tag::Int(1))]),
        );
        assert!(m.attachment().is_err());
    }

    #[test]
    fn api49_a_bound_menu_shows_clamped_slots_and_unbinding_clears_them() {
        let mut m = ModBlockEntity::default();
        let mut a = ModAttachment {
            owner: "machine".into(),
            slots: vec![200, 40_000, -40_000],
            ..Default::default()
        };
        m.set_attachment(Some(&a)).unwrap();
        // Unbound: the block's own menu data stays the block's.
        m.data = vec![5];
        m.set_attachment(Some(&a)).unwrap();
        assert_eq!(m.data, [5]);
        a.menu = 4;
        m.set_attachment(Some(&a)).unwrap();
        assert_eq!(m.data, [200, 32767, -32768, 0]);
        assert_eq!(m.attachment().unwrap().unwrap().menu, 4);
        // Slots move, the menu data follows.
        a.slots = vec![1, 2, 3, 4, 5];
        m.set_attachment(Some(&a)).unwrap();
        assert_eq!(m.data, [1, 2, 3, 4]);
        // `data` is not saved: a load rebuilds it from the saved binding.
        m.data.clear();
        m.refresh_menu_data();
        assert_eq!(m.data, [1, 2, 3, 4]);
        a.menu = 9;
        assert!(m.set_attachment(Some(&a)).is_err());
        m.nbt.insert(
            ATTACHMENT_KEY.into(),
            Tag::compound([
                ("version", Tag::Int(1)),
                ("owner", Tag::String("machine".into())),
                ("slots", Tag::IntArray(vec![])),
                ("data", Tag::ByteArray(vec![])),
                ("ticking", Tag::Byte(0)),
                ("made", Tag::Byte(0)),
                ("menu", Tag::Int(9)),
            ]),
        );
        assert!(m.attachment().is_err());
        a.menu = 4;
        m.nbt.remove(&ATTACHMENT_KEY.into());
        m.set_attachment(Some(&a)).unwrap();
        a.menu = 0;
        m.set_attachment(Some(&a)).unwrap();
        assert!(m.data.is_empty());
        a.menu = 2;
        m.set_attachment(Some(&a)).unwrap();
        m.set_attachment(None).unwrap();
        assert!(m.data.is_empty());
    }

    #[test]
    fn a_mod_block_entitys_revision_moves_with_each_change_and_only_then() {
        let mut machine = ModBlockEntity::new(ModBlockEntityFields {
            id: "mymod:machine".into(),
            data: vec![0],
            ..Default::default()
        });
        let made = machine.revision();
        // Reads leave it.
        assert_eq!(machine.data[0] + machine.nbt.len() as i32, 0);
        assert_eq!(machine.revision(), made);
        // Every way to change a field moves it.
        let mut seen = vec![made];
        let changes: [fn(&mut ModBlockEntity); 4] = [
            |m| m.data[0] = 1,
            |m| _ = m.nbt.insert("progress".into(), Tag::Int(3)),
            |m| m.items.push(None),
            |m| m.id.push('s'),
        ];
        for change in changes {
            change(&mut machine);
            assert!(!seen.contains(&machine.revision()));
            seen.push(machine.revision());
        }
        // Another entity, or a clone, never shares one, even with equal
        // contents; equality is the contents' alone.
        let copy = machine.clone();
        assert_eq!(copy, machine);
        assert!(!seen.contains(&copy.revision()));
        let fresh = ModBlockEntity::default();
        assert_ne!(fresh.revision(), ModBlockEntity::default().revision());
    }

    #[test]
    fn an_update_tag_sent_again_unchanged_keeps_the_revision() {
        let mut machine = ModBlockEntity::default();
        let tag = Compound::from([
            ("progress".into(), Tag::Int(3)),
            ("fuel".into(), Tag::Int(9)),
        ]);
        machine.merge_update_tag(&tag);
        let merged = machine.revision();
        machine.merge_update_tag(&tag);
        assert_eq!(machine.revision(), merged);
        // One field changed: replaced, the other kept, the revision moved.
        machine.merge_update_tag(&Compound::from([("progress".into(), Tag::Int(4))]));
        assert_ne!(machine.revision(), merged);
        assert_eq!(
            machine.nbt,
            Compound::from([
                ("progress".into(), Tag::Int(4)),
                ("fuel".into(), Tag::Int(9)),
            ])
        );
    }
}
