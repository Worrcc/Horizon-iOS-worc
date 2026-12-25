//! Server mods in the game (`docs/mods.md`, "Server mods"): the game that
//! simulates the world (in-frame single player, the server thread, a LAN
//! host, the dedicated server) runs them. At the end of each tick it tells
//! them who joined and left, then what players said, broke and placed since
//! the last one, then ticks them; a player's command reaches them at once.
//! Their lines go to the players they name. With no server mod on, each hook
//! here is one check.
use super::{Game, lan::LanHost};
#[cfg(not(feature = "mods"))]
use horizon_world::registry::BlockStateId;

/// Who did something a server mod hears about, resolved at the tick's end.
#[cfg_attr(not(feature = "mods"), allow(dead_code))]
pub(super) enum Who {
    /// The window's own player, in-frame.
    Local,
    /// A connection's player (the server thread's owner is one).
    Conn(u32),
    Uuid(u128),
}

/// What players did during a tick, for the server mods at its end.
#[cfg_attr(not(feature = "mods"), allow(dead_code))]
pub(super) enum ModEvent {
    Chat(Who, String),
    Block {
        who: Who,
        pos: [i32; 3],
        state: String,
        placed: bool,
        exclude: Option<String>,
    },
}

#[cfg(not(feature = "mods"))]
impl Game<'_> {
    pub(in crate::game) fn wasm_use_item_on(
        &mut self,
        _stack: &horizon_client::items::ItemStack,
        _pos: [i32; 3],
        _face: [i32; 3],
        _claimed: &mut bool,
    ) {
    }
    pub(in crate::game) fn wasm_use_item(
        &mut self,
        _stack: &horizon_client::items::ItemStack,
        _claimed: &mut bool,
    ) {
    }
    pub(in crate::game) fn wasm_item_use_finish(
        &mut self,
        _stack: &horizon_client::items::ItemStack,
        _entity: Option<i32>,
    ) {
    }
    pub(in crate::game) fn wasm_destroy_block(
        &mut self,
        _pos: [i32; 3],
        _state: horizon_world::registry::BlockStateId,
        _canceled: &mut bool,
    ) {
    }
    pub(in crate::game) fn wasm_attack_entity(
        &mut self,
        _entity: i32,
        _kind: &str,
        _canceled: &mut bool,
    ) {
    }
    pub(in crate::game) fn wasm_interact_entity(
        &mut self,
        _entity: i32,
        _stack: Option<&horizon_client::items::ItemStack>,
        _claimed: &mut bool,
    ) {
    }
    pub(in crate::game) fn mod_after_use_finished(
        &mut self,
        _stack: &horizon_client::items::ItemStack,
        _consumed: bool,
    ) {
    }
    pub(in crate::game) fn wasm_chunk_unloaded(&mut self, _dimension: &str, _chunk: [i32; 2]) {}
    pub(in crate::game) fn wasm_item_picked_up(&mut self, _item: &str, _canceled: &mut bool) {}
    pub(super) fn wasm_menu_event(
        &mut self,
        _uuid: u128,
        _window: i32,
        _click: Option<(i32, i32, i32)>,
    ) {
    }
    pub(super) fn clear_mod_behaviour_ticks(&mut self) {}
    pub(super) fn tick_server_mods(&mut self) {}
    pub(super) fn guest_mod_chat_filter(
        &mut self,
        _host: &mut LanHost,
        _sender: u128,
        text: &str,
    ) -> Option<String> {
        Some(text.into())
    }
    pub(super) fn guest_mod_block_used(
        &mut self,
        _host: &mut LanHost,
        _conn: u32,
        _hit: &super::Hit,
        _hand: horizon_client::first_person::Hand,
    ) -> (bool, bool) {
        (false, false)
    }
    pub(super) fn mod_use_consumed(&mut self, _conn: u32) -> bool {
        false
    }
    pub(super) fn mod_server_action(
        &mut self,
        _host: &mut LanHost,
        _conn: u32,
        _name: &str,
        _packet: u64,
    ) -> bool {
        false
    }
    pub(super) fn mod_may_grant(&mut self, _advancement: &str, _criteria: &[&str]) -> bool {
        true
    }
    pub(super) fn mod_block_event(&mut self, _pos: [i32; 3], _state: BlockStateId, _placed: bool) {}
    pub(super) fn mod_player_chat(&mut self, _who: Who, _text: &str) {}
    pub(super) fn local_server_mod_command(&mut self, _line: &str) -> bool {
        false
    }
    pub(super) fn guest_server_mod_command_quiet(
        &mut self,
        _host: &mut LanHost,
        _conn: u32,
        _line: &str,
    ) -> bool {
        false
    }
    pub(super) fn guest_server_mod_command(
        &mut self,
        _host: &mut LanHost,
        _conn: u32,
        _line: &str,
    ) -> bool {
        false
    }
    pub(super) fn apply_mod_block_writes(&mut self) {}
    pub(super) fn apply_mod_orders(&mut self) {}
    pub(super) fn mod_item_used(&mut self, _hit: Option<&super::Hit>) {}
    pub(super) fn mod_melee_hit(&mut self, _mob: u32, _damage: f32) {}
    pub(super) fn mod_mob_interacted(&mut self, _index: usize, _item: Option<String>) {}
    pub(in crate::game) fn wasm_wants_entity_tick_callbacks(&self) -> bool {
        false
    }
    #[cfg_attr(not(feature = "mods"), allow(dead_code))]
    pub(in crate::game) fn wasm_eta_attack(
        &mut self,
        _dimension: &str,
        _attacker: Option<i32>,
        _target: i32,
        _target_kind: &str,
        _item: &str,
    ) -> bool {
        true
    }
    pub(in crate::game) fn wasm_eta_travel(
        &mut self,
        _host: Option<&mut LanHost>,
        _dimension: &str,
        _entity: i32,
        _kind: &str,
        _to: &str,
        _redirect: &mut Option<String>,
    ) -> bool {
        true
    }
    pub(in crate::game) fn wasm_eta_tick_pre(
        &mut self,
        _dimension: &str,
        _entity: u32,
        _kind: &str,
    ) -> bool {
        true
    }
    pub(in crate::game) fn wasm_eta_tick_post(
        &mut self,
        _dimension: &str,
        _entity: u32,
        _kind: &str,
    ) {
    }
    pub(in crate::game) fn wasm_eta_finalize_spawn(
        &mut self,
        _dimension: &str,
        _kind: &str,
        _pos: [f64; 3],
        _reason: &str,
    ) -> bool {
        true
    }
    pub(in crate::game) fn wasm_eta_mob_spawn(
        &mut self,
        _dimension: &str,
        _kind: &str,
        _pos: [f64; 3],
        _reason: &str,
    ) -> bool {
        true
    }
    /// API 99: `finalize-spawn` then `mob-spawn` for one spawn, sharing one
    /// snapshot (only built if a running mod reads it) and one lent world.
    pub(in crate::game) fn wasm_eta_spawn_allowed(
        &mut self,
        _dimension: &str,
        _kind: &str,
        _pos: [f64; 3],
        _reason: &str,
    ) -> bool {
        true
    }
    pub(in crate::game) fn wasm_eta_block_entity_tick(
        &mut self,
        _dimension: &str,
        _pos: [i32; 3],
        _block: &str,
    ) -> bool {
        true
    }
}

#[cfg(feature = "mods")]
pub(super) mod run {
    use super::{Game, LanHost, ModEvent, Who};
    use horizon_client::chunk_map::ChunkMap;
    use horizon_client::mobs::orders::DATA_ENTRIES;
    use horizon_client::mobs::{Damage, DamageKind, Mob, Who as MobWho};
    use horizon_client::{
        command::args::GameMode as Mode,
        lan::data::component_nbt,
        text::{self, Text},
    };
    use horizon_core::geometry::Vec3;
    use horizon_mods::{
        ArgumentKind, BlockPos, EntityArea, EntityOrder, EntityTarget, GameMode, ModEntity, Output,
        ServerCommand, ServerPlayer, Snapshot, WorldView,
    };
    use horizon_protocol::packets::play::{self, Clientbound as C};
    use horizon_world::registry::{BlockRegistry, BlockStateId};
    use serde_json::{Value, json};

    pub(in crate::game) fn face_id(face: [i32; 3]) -> i32 {
        match face {
            [0, -1, 0] => 0,
            [0, 1, 0] => 1,
            [0, 0, -1] => 2,
            [0, 0, 1] => 3,
            [-1, 0, 0] => 4,
            _ => 5,
        }
    }
    pub(in crate::game) fn dimension_id(d: horizon_world::level::Dimension) -> &'static str {
        match d {
            horizon_world::level::Dimension::Overworld => "minecraft:overworld",
            horizon_world::level::Dimension::Nether => "minecraft:the_nether",
            horizon_world::level::Dimension::End => "minecraft:the_end",
        }
    }
    /// Blocks queued for levels that don't tick (another dimension, in-frame)
    /// are kept up to this many; the oldest go first.
    const MAX_QUEUED_WRITES: usize = 1 << 16;
    /// Orders to mobs in levels that don't tick are kept up to this many, as blocks are.
    const MAX_QUEUED_ORDERS: usize = 1 << 14;
    /// Spawns waiting for their level, at most.
    const MAX_QUEUED_SPAWNS: usize = 1024;
    /// Right clicks on content mods' mobs kept for one tick, at most.
    const MAX_INTERACTIONS: usize = 256;

    /// A server mod's `entities.spawn`, waiting for its dimension's level.
    pub(in crate::game) struct ModSpawn {
        dimension: String,
        kind: String,
        at: [f64; 3],
        yaw: f32,
        data: Vec<(String, String)>,
    }

    /// A mob as capability `entities` reads it.
    /// API 50: what `entity-attributes` reads of a mob; vanilla's own modifiers are left out.
    fn mob_attributes(m: &Mob) -> horizon_mods::MobAttributes {
        use horizon_client::mobs::finalize::{self, Attr, Op};
        use horizon_mods::AttributeOperation as O;
        let values = (horizon_mods::MOB_ATTRIBUTES.iter())
            .filter_map(|n| Some((n.to_string(), finalize::value(m, Attr::from_name(n)?))))
            .collect();
        let modifiers = (m.extra.attributes.iter())
            .flat_map(|s| &s.modifiers)
            .filter(|x| !x.id.starts_with("minecraft:"))
            .map(|x| horizon_mods::AttributeModifier {
                attribute: x.attr.name().into(),
                id: x.id.to_string(),
                amount: x.amount,
                operation: match x.op {
                    Op::AddValue => O::AddValue,
                    Op::AddMultipliedBase => O::AddMultipliedBase,
                    Op::AddMultipliedTotal => O::AddMultipliedTotal,
                },
            })
            .collect();
        horizon_mods::MobAttributes {
            mob: m.id,
            values,
            modifiers,
        }
    }
    /// A host-checked `loot-tables` edit as the loot engines take it.
    pub(in crate::game) fn loot_edit(
        edit: horizon_mods::LootEdit,
    ) -> horizon_world::loot::ModLootEdit {
        horizon_world::loot::ModLootEdit {
            remove: edit.remove,
            add: (edit.add.into_iter())
                .map(|a| (a.item, a.count.min(i32::MAX as u32) as i32, a.chance))
                .collect(),
        }
    }
    fn mod_entity(m: &Mob, dimension: &str, rider: Option<&String>) -> ModEntity {
        ModEntity {
            id: m.id,
            kind: m.kind.id.clone(),
            dimension: dimension.to_owned(),
            x: m.position.x,
            y: m.position.y,
            z: m.position.z,
            yaw: m.body_yaw,
            health: m.health,
            max_health: horizon_client::mobs::finalize::max_health(m),
            on_ground: m.on_ground,
            target: match m.ai.target {
                Some(MobWho::Mob(id)) => Some(id),
                _ => None,
            },
            target_player: m.ai.target == Some(MobWho::Player),
            scale: horizon_client::mobs::finalize::scale(m) as f32,
            data: (m.orders.data.iter())
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            age: m.age,
            texture: m.orders.texture.as_deref().map(str::to_owned),
            rider: rider.map(|player| {
                let input = m.rider.unwrap_or_default();
                horizon_mods::EntityRider {
                    player: player.clone(),
                    forward: input.forward,
                    strafe: input.strafe,
                    jumping: input.jumping,
                    sprinting: input.sprint,
                    yaw: input.yaw,
                    pitch: input.pitch,
                }
            }),
            animation: m
                .orders
                .animation
                .as_ref()
                .map(|(name, _)| name.to_string()),
        }
    }

    /// Capability `world`'s view during a call: the levels' chunks, moved out
    /// of the game for the call and back after it (no copy).
    struct LentWorld {
        registry: &'static BlockRegistry,
        properties: horizon_client::assets::Properties,
        block_tags:
            std::sync::Arc<std::collections::HashMap<String, std::collections::HashSet<String>>>,
        biomes: std::sync::Arc<horizon_client::biome::Biomes>,
        dims: Vec<(&'static str, ChunkMap)>,
        containers: super::super::server_mod_world::ContainerSnapshot,
        machine_stacks: super::super::server_mod_world::MachineStackSnapshot,
        energy: super::super::server_mod_world::EnergySnapshot,
        fluids: super::super::server_mod_fluids::FluidSnapshot,
        storage: horizon_mods::StorageView,
        block_data: std::collections::HashMap<
            (String, (i32, i32, i32), String),
            Result<horizon_mods::BlockDataImage, String>,
        >,
        block_entities: super::super::server_mod_block_entities::BlockEntitySnapshot,
        items: std::sync::Arc<std::collections::HashMap<String, u32>>,
        resources: std::path::PathBuf,
        world_root: std::path::PathBuf,
        res: std::sync::Arc<crate::game::Resources>,
        air: horizon_world::registry::BlockStateId,
        /// API 68: pending block tick due times of the lent level.
        block_tick_dues: std::collections::HashMap<(String, (i32, i32, i32)), u64>,
    }
    impl WorldView for LentWorld {
        fn block_data(
            &self,
            dimension: &str,
            pos: horizon_mods::BlockChangePos,
            mod_id: &str,
        ) -> Result<horizon_mods::BlockDataImage, String> {
            self.block_data
                .get(&(dimension.into(), (pos.x, pos.y, pos.z), mod_id.into()))
                .cloned()
                .unwrap_or_else(|| Err("no content block inventory at loaded position".into()))
        }
        fn block_entity(
            &self,
            dimension: &str,
            pos: horizon_mods::BlockChangePos,
        ) -> Result<Option<horizon_mods::BlockEntityImage>, String> {
            self.block_entities
                .get(&(dimension.into(), (pos.x, pos.y, pos.z)))
                .cloned()
                .transpose()
        }
        fn storage(&mut self) -> Option<&mut horizon_mods::StorageView> {
            Some(&mut self.storage)
        }
        fn block_has_tag(&self, block: &str, tag: &str) -> bool {
            let Ok(state) = crate::game::render_control::parse_state(self.registry, block) else {
                return false;
            };
            let Some(state) = self.registry.state(state) else {
                return false;
            };
            self.block_tags
                .get(tag)
                .is_some_and(|t| t.contains(&state.name))
        }
        fn container(
            &self,
            dimension: &str,
            x: i32,
            y: i32,
            z: i32,
        ) -> Option<Vec<Option<horizon_mods::ContainerItemStack>>> {
            self.containers
                .get(&(dimension.to_owned(), (x, y, z)))
                .cloned()
        }
        fn machine_stacks(
            &self,
            dimension: &str,
            pos: horizon_mods::BlockChangePos,
        ) -> Option<Vec<Option<horizon_mods::MachineStack>>> {
            self.machine_stacks
                .get(&(dimension.to_owned(), (pos.x, pos.y, pos.z)))
                .cloned()
        }
        fn fluid_store(
            &self,
            dimension: &str,
            x: i32,
            y: i32,
            z: i32,
        ) -> Option<horizon_mods::FluidStats> {
            self.fluids.get(&(dimension.to_owned(), x, y, z)).cloned()
        }
        fn energy_side(
            &self,
            dimension: &str,
            x: i32,
            y: i32,
            z: i32,
            _face: i32,
        ) -> Option<(u64, u64)> {
            self.energy.get(&(dimension.to_owned(), (x, y, z))).copied()
        }
        fn check_item_stack(&self, item: &str, count: u32) -> Result<(), String> {
            let max = self
                .items
                .get(item)
                .ok_or_else(|| format!("unknown item {item}"))?;
            if count == 0 || count > *max {
                return Err(format!("invalid count for {item}: {count} (max {max})"));
            }
            Ok(())
        }
        fn check_new_stack(&self, item: &str, count: u32) -> Result<(), String> {
            self.check_item_stack(&horizon_items::prototypes::item(item), count)
        }
        fn check_give_stack(&self, item: &str, count: u32) -> Result<(), String> {
            let max = self
                .items
                .get(&*horizon_items::prototypes::item(item))
                .ok_or_else(|| format!("unknown item {item}"))?;
            if *max == 0 || count > max.saturating_mul(100) {
                return Err("give-item is at most 100 stacks per call".into());
            }
            Ok(())
        }
        fn check_structure(&self, id: &str) -> Result<(), String> {
            if super::super::server_mod_world::structure_exists(
                &self.resources,
                &self.world_root,
                id,
            ) {
                Ok(())
            } else {
                Err(format!("no structure template {id}"))
            }
        }
        fn pending_block_tick(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<u64> {
            self.block_tick_dues
                .get(&(dimension.to_owned(), (x, y, z)))
                .copied()
        }
        fn block(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<String> {
            let (_, chunks) = self.dims.iter().find(|(d, _)| *d == dimension)?;
            let chunk = chunks.get(&(x >> 4, z >> 4))?;
            if y < chunk.min_y() || y >= chunk.max_y() {
                return None;
            }
            Some(state_string(self.registry, chunk.block(x & 15, y, z & 15)))
        }
        fn heightmap(&self, dimension: &str, x: i32, z: i32) -> Option<Vec<i32>> {
            let (_, chunks) = self.dims.iter().find(|(d, _)| *d == dimension)?;
            horizon_client::mod_world::heightmap(chunks, x, z, &self.properties)
        }
        fn top_block(&self, dimension: &str, x: i32, z: i32, below_y: i32) -> Option<i32> {
            let (_, chunks) = self.dims.iter().find(|(d, _)| *d == dimension)?;
            horizon_client::mod_world::top_block(
                chunks,
                x,
                z,
                below_y,
                self.air.0,
                &self.properties,
            )
        }
        fn biome(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<String> {
            let (_, chunks) = self.dims.iter().find(|(d, _)| *d == dimension)?;
            let chunk = chunks.get(&(x >> 4, z >> 4))?;
            Some(self.biomes.get(chunk.biome(x, y, z)).name.clone())
        }
        fn can_see_sky(&self, dimension: &str, x: i32, y: i32, z: i32) -> bool {
            self.dims
                .iter()
                .find(|(d, _)| *d == dimension)
                .is_some_and(|(_, chunks)| {
                    horizon_client::mod_world::can_see_sky(chunks, dimension, x, y, z)
                })
        }
        fn fluid_flow(
            &self,
            dimension: &str,
            pos: horizon_mods::BlockChangePos,
        ) -> Option<[f64; 3]> {
            let (_, chunks) = self.dims.iter().find(|(d, _)| *d == dimension)?;
            chunks.contains_key(&(pos.x >> 4, pos.z >> 4)).then(|| {
                horizon_client::entities::fluid_flow_in_chunks(
                    chunks,
                    self.air,
                    &self.res.motion().fluids,
                    [pos.x, pos.y, pos.z],
                )
            })
        }
        fn has_dimension(&self, dimension: &str) -> bool {
            matches!(
                dimension,
                "minecraft:overworld" | "minecraft:the_nether" | "minecraft:the_end"
            )
        }
        fn check_state(&self, state: &str) -> Result<(), String> {
            crate::game::render_control::parse_state(self.registry, state)
                .map(drop)
                .map_err(|e| format!("{state}: {e}"))
        }
    }

    /// Server mods' commands as a root of the commands report
    /// (`lan::commands`): a literal per command, then its arguments in a
    /// chain, each node runnable where only optional arguments follow.
    fn command_tree<'a>(commands: impl Iterator<Item = &'a ServerCommand>) -> Value {
        let mut root = serde_json::Map::new();
        for c in commands {
            let mut next: Option<(String, Value)> = None;
            for (i, a) in c.arguments.iter().enumerate().rev() {
                let executable = c.arguments.get(i + 1).is_none_or(|b| b.optional);
                let (parser, properties) = match a.kind {
                    ArgumentKind::Word => ("brigadier:string", json!({"type": "word"})),
                    ArgumentKind::Text => ("brigadier:string", json!({"type": "greedy"})),
                    ArgumentKind::Integer((min, max)) => {
                        let mut p = serde_json::Map::new();
                        if let Some(min) = min {
                            p.insert("min".into(), min.into());
                        }
                        if let Some(max) = max {
                            p.insert("max".into(), max.into());
                        }
                        ("brigadier:integer", Value::Object(p))
                    }
                    ArgumentKind::Number => ("brigadier:double", Value::Null),
                    ArgumentKind::Boolean => ("brigadier:bool", Value::Null),
                    ArgumentKind::Player => (
                        "minecraft:entity",
                        json!({"amount": "single", "type": "players"}),
                    ),
                    ArgumentKind::BlockPos => ("minecraft:block_pos", Value::Null),
                };
                let mut node = json!({
                    "type": "argument",
                    "parser": parser,
                    "properties": properties,
                    "executable": executable,
                });
                if let Some((name, child)) = next.take() {
                    node["children"] = json!({ name: child });
                }
                next = Some((a.name.clone(), node));
            }
            let executable = c.arguments.first().is_none_or(|a| a.optional);
            let mut literal = json!({"type": "literal", "executable": executable});
            if let Some((name, child)) = next {
                literal["children"] = json!({ name: child });
            }
            root.insert(c.name.clone(), literal);
        }
        if root.is_empty() {
            return Value::Null;
        }
        json!({"type": "root", "children": root})
    }

    /// `minecraft:oak_log[axis=y]`.
    pub(in crate::game) fn state_string(registry: &BlockRegistry, state: BlockStateId) -> String {
        let Some(s) = registry.state(state) else {
            return "minecraft:air".into();
        };
        if s.properties.is_empty() {
            return s.name.clone();
        }
        let props: Vec<String> = s
            .properties
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        format!("{}[{}]", s.name, props.join(","))
    }

    /// `UUID.toString()`.
    pub(in crate::game) fn uuid_string(u: u128) -> String {
        let h = format!("{u:032x}");
        format!(
            "{}-{}-{}-{}-{}",
            &h[..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..]
        )
    }

    fn mode(id: i32) -> GameMode {
        match id {
            1 => GameMode::Creative,
            2 => GameMode::Adventure,
            3 => GameMode::Spectator,
            _ => GameMode::Survival,
        }
    }

    impl Game<'_> {
        /// The window's own player when this game simulates it in-frame (a
        /// single player's server, a LAN host without a server thread).
        fn local_server_player(&self) -> Option<ServerPlayer> {
            if !(self.options.execution_role.is_client() && self.remote.is_none()) {
                return None;
            }
            let p = self.player.as_ref()?;
            Some(ServerPlayer {
                    id: self.player_uuid_string(),
                    name: crate::game::chat::PLAYER_NAME.to_owned(),
                    x: p.position.x,
                    y: p.position.y,
                    z: p.position.z,
                    dimension: self.dim.id().to_owned(),
                    game_mode: match self.mode {
                        Mode::Survival => GameMode::Survival,
                        Mode::Creative => GameMode::Creative,
                        Mode::Adventure => GameMode::Adventure,
                        Mode::Spectator => GameMode::Spectator,
                    },
                    health: p.health.health(),
            })
        }

        /// The players on this game's server: the window's own player
        /// in-frame, then every connection's. `host` is the hub when it is
        /// out of `self.lan`.
        pub(in crate::game) fn server_players(&self, host: Option<&LanHost>) -> Vec<ServerPlayer> {
            let mut out = Vec::new();
            if let Some(p) = self.local_server_player() {
                out.push(p);
            }
            let guests = host
                .or(self.lan.as_ref())
                .into_iter()
                .flat_map(|h| &h.hub.guests);
            out.extend(guests.filter(|g| g.placed).map(|g| ServerPlayer {
                id: uuid_string(g.uuid),
                name: g.name.clone(),
                x: g.position[0],
                y: g.position[1],
                z: g.position[2],
                dimension: g.dimension.clone(),
                game_mode: mode(g.game_mode),
                health: g.health,
            }));
            out
        }

        /// Food, experience and effects of every server player, for the
        /// snapshot's `players.vitals` and `players.effects`.
        fn player_vitals(
            &self,
            host: Option<&LanHost>,
        ) -> Vec<(
            String,
            horizon_mods::PlayerVitals,
            Vec<horizon_mods::ActiveEffect>,
        )> {
            fn effects(
                saved: Vec<(String, i32, i32, bool, bool)>,
            ) -> Vec<horizon_mods::ActiveEffect> {
                saved
                    .into_iter()
                    .take(64)
                    .map(|(id, ticks, amp, _, _)| horizon_mods::ActiveEffect {
                        id,
                        ticks,
                        amplifier: amp.clamp(0, 255) as u8,
                    })
                    .collect()
            }
            let mut out = Vec::new();
            if self.options.execution_role.is_client()
                && self.remote.is_none()
                && let Some(p) = &self.player
            {
                let food = &p.health.food;
                let vitals = horizon_mods::PlayerVitals {
                    food: food.food.max(0) as u32,
                    saturation: food.saturation,
                    xp_level: self.experience.level.max(0) as u32,
                    xp_progress: self.experience.progress,
                    xp_total: self.experience.total.max(0) as u32,
                };
                out.push((
                    self.player_uuid_string(),
                    vitals,
                    effects(self.potions.effects.saved()),
                ));
            }
            let guests = host
                .or(self.lan.as_ref())
                .into_iter()
                .flat_map(|h| &h.hub.guests);
            out.extend(guests.filter(|g| g.placed).map(|g| {
                let vitals = horizon_mods::PlayerVitals {
                    food: g.food.max(0) as u32,
                    saturation: g.saturation,
                    xp_level: g.xp_level.max(0) as u32,
                    xp_progress: g.xp_progress,
                    xp_total: g.xp_total.max(0) as u32,
                };
                (uuid_string(g.uuid), vitals, effects(g.effects.saved()))
            }));
            out
        }

        /// API 123: every server player's keys, ground state and last move.
        pub(in crate::game) fn player_movements(
            &self,
            host: Option<&LanHost>,
        ) -> Vec<(String, horizon_mods::PlayerMovement)> {
            let of = |p: &horizon_client::motion::PlayerMotion, jump, sneak, velocity| {
                horizon_mods::PlayerMovement {
                    jump_key: jump,
                    sneak_key: sneak,
                    on_ground: p.ground.on_ground,
                    in_water: p.fluids.was_touching_water,
                    sprinting: p.sprinting,
                    flying: p.flying,
                    gliding: p.fall_flying,
                    fall_distance: p.fall_distance,
                    velocity,
                }
            };
            let mut out = Vec::new();
            if self.options.execution_role.is_client()
                && self.remote.is_none()
                && let Some(p) = &self.player
            {
                let v = self.known_player_movement();
                let sneak = self.native_sneaking();
                out.push((
                    self.player_uuid_string(),
                    of(p, p.jumping, sneak, (v.x, v.y, v.z)),
                ));
            }
            let guests = host
                .or(self.lan.as_ref())
                .into_iter()
                .flat_map(|h| &h.hub.guests);
            out.extend(guests.filter(|g| g.placed).filter_map(|g| {
                let p = g.motion.as_deref()?;
                let mut m = of(p, g.input & 16 != 0, g.input & 32 != 0, g.known_movement.into());
                // What the client last said; the motion is the game's copy.
                m.on_ground = g.on_ground;
                m.sprinting = g.sprinting;
                m.flying = g.flying;
                m.gliding = g.fall_flying;
                Some((uuid_string(g.uuid), m))
            }));
            out
        }

        /// Whether what players do now reaches server mods: one is running
        /// and this game simulates the world.
        fn player_looks(&self, host: Option<&LanHost>) -> Vec<(String, horizon_mods::PlayerLook)> {
            let mut out = Vec::new();
            if self.options.execution_role.is_client()
                && self.remote.is_none()
                && self.player.is_some()
            {
                let look = horizon_mods::PlayerLook {
                    yaw: self.yaw,
                    pitch: self.pitch,
                };
                out.push((self.player_uuid_string(), look));
            }
            let guests = host
                .or(self.lan.as_ref())
                .into_iter()
                .flat_map(|h| &h.hub.guests);
            out.extend(guests.filter(|g| g.placed).map(|g| {
                let look = horizon_mods::PlayerLook {
                    yaw: g.yaw,
                    pitch: g.pitch,
                };
                (uuid_string(g.uuid), look)
            }));
            out
        }

        /// Whether what players do now reaches server mods: one is running
        /// and this game simulates the world.
        pub(in crate::game) fn hears_players(&self) -> bool {
            self.mods.server && self.remote.is_none()
        }

        pub(in crate::game) fn mod_use_consumed(&mut self, conn: u32) -> bool {
            self.mods
                .consumed_uses
                .retain(|_, tick| *tick == self.ticks);
            self.mods.consumed_uses.contains_key(&conn)
        }
        pub(in crate::game) fn guest_mod_block_used(
            &mut self,
            host: &mut LanHost,
            conn: u32,
            hit: &super::super::Hit,
            hand: horizon_client::first_person::Hand,
        ) -> (bool, bool) {
            if self.mod_use_consumed(conn) {
                return (true, true);
            }
            if !self.hears_players() {
                return (false, false);
            }
            let Some(g) = host.hub.guest(conn) else {
                return (false, false);
            };
            if g.spectator() {
                return (false, false);
            }
            let at = hit.pos;
            let main = hand == horizon_client::first_person::Hand::Main;
            let item = if main {
                g.inventory.get(g.selected).and_then(Option::as_ref)
            } else {
                g.offhand.as_ref()
            }
            .map(|s| s.item.to_string())
            .unwrap_or_else(|| "minecraft:air".into());
            let sneaking = g.sneaking;
            let holding = g
                .inventory
                .get(g.selected)
                .and_then(Option::as_ref)
                .is_some_and(|s| s.count > 0);
            let id = uuid_string(g.uuid);
            let Some(chunk) = self.world.chunks.get(&(at[0] >> 4, at[2] >> 4)) else {
                return (false, false);
            };
            let state = state_string(
                self.pack.assets.registry,
                chunk.block(at[0] & 15, at[1], at[2] & 15),
            );
            if !(main
                && self
                    .mods
                    .mods
                    .wants_block_uses(self.ticks, sneaking, holding))
                && !self
                    .mods
                    .mods
                    .wants_behaviour(horizon_mods::BehaviourFamily::Interacted, &state)
            {
                return (false, false);
            }
            let players = self.server_players(Some(host));
            let Some(player) = players.iter().find(|p| p.id == id).cloned() else {
                return (false, false);
            };
            let mut snapshot = self.server_snapshot(players, Some(host));
            snapshot.channel_peers = self.wasm_channel_peers(Some(host));
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(Some(host));
            self.lend_mod_inventories(Some(host));
            let pos = BlockPos {
                x: at[0],
                y: at[1],
                z: at[2],
            };
            let face = match hit.face {
                [0, -1, 0] => 0,
                [0, 1, 0] => 1,
                [0, 0, -1] => 2,
                [0, 0, 1] => 3,
                [-1, 0, 0] => 4,
                _ => 5,
            };
            let relative = std::array::from_fn(|i| hit.point[i] - f64::from(at[i]));
            let rich = self.with_machine_mods(Some(host), |mods| {
                mods.block_interacted(
                    &player,
                    pos,
                    &state,
                    face,
                    relative,
                    if main {
                        horizon_mods::BehaviourHand::Main
                    } else {
                        horizon_mods::BehaviourHand::Off
                    },
                    &item,
                    sneaking,
                )
            });
            let used = rich
                || (main
                    && self.with_machine_mods(Some(host), |mods| {
                        mods.block_used(
                            &player,
                            BlockPos {
                                x: at[0],
                                y: at[1],
                                z: at[2],
                            },
                            &state,
                            sneaking,
                            holding,
                        )
                    }));
            self.return_world();
            self.return_mod_inventories(Some(host));
            self.route_mod_output(Some(host));
            self.apply_mod_block_changes();
            self.apply_mod_loot_tables();
            self.apply_mod_world_operations(Some(host));
            if used {
                self.mods.consumed_uses.insert(conn, self.ticks);
                if rich {
                    self.mods.restore_uses.insert(conn);
                }
            }
            (used, rich)
        }

        pub(in crate::game) fn mod_server_action(
            &mut self,
            host: &mut LanHost,
            conn: u32,
            name: &str,
            packet: u64,
        ) -> bool {
            if !self.hears_players() {
                return false;
            }
            let Some(g) = host.hub.guest(conn) else {
                return false;
            };
            if g.spectator() {
                return false;
            }
            let id = uuid_string(g.uuid);
            let players = self.server_players(Some(host));
            let Some(player) = players.iter().find(|p| p.id == id).cloned() else {
                return false;
            };
            let snapshot = self.server_snapshot(players, Some(host));
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(Some(host));
            self.lend_mod_inventories(Some(host));
            let canceled = self.with_machine_mods(Some(host), |mods| {
                mods.server_action(&player.id, name, packet)
            });
            self.return_world();
            self.return_mod_inventories(Some(host));
            self.route_mod_output(Some(host));
            self.apply_mod_block_changes();
            self.apply_mod_loot_tables();
            self.apply_mod_world_operations(Some(host));
            canceled
        }

        /// API 68: whether the mods let a server-state change happen. Asked
        /// where the runtime is: inside a damage scope that is `server_damage`.
        /// A change a mod makes from its own callback asks no mod.
        pub(in crate::game) fn ask_server_state(
            &mut self,
            ask: impl FnOnce(&mut horizon_mods::Mods) -> bool,
        ) -> bool {
            if !self.hears_players() {
                return true;
            }
            let mut ask = Some(ask);
            let answer = horizon_client::server_damage::living(|mods, _| {
                ask.take().is_none_or(|ask| ask(mods))
            });
            if let Some(answer) = answer {
                return answer;
            }
            self.mods.mods.set_event_tick(self.ticks);
            ask.is_none_or(|ask| ask(&mut self.mods.mods))
        }
        /// API 68: whether the mods let the acting player gain `criteria`.
        pub(in crate::game) fn mod_may_grant(
            &mut self,
            advancement: &str,
            criteria: &[&str],
        ) -> bool {
            let player = self
                .lan_acting_uuid
                .map_or_else(|| self.player_uuid_string(), uuid_string);
            self.ask_server_state(|mods| {
                if !mods.wants_server_state(0) {
                    return true;
                }
                let criteria: Vec<String> = criteria.iter().map(|c| (*c).to_owned()).collect();
                mods.advancement_added(&player, advancement, &criteria)
            })
        }
        // Natural spawning, patrols and loot borrow the game while the simulation runs.
        pub(in crate::game) fn begin_mob_lifecycle(
            &mut self,
        ) -> Option<horizon_client::server_damage::Scope> {
            use horizon_client::server_damage;
            (server_damage::available()
                && self.hears_players()
                && self.mods.mods.wants_mob_lifecycle())
            .then(|| {
                self.mods.mods.set_event_tick(self.ticks);
                server_damage::enter(
                    std::mem::take(&mut self.mods.mods),
                    self.dim.id().into(),
                    None,
                )
            })
        }

        pub(in crate::game) fn begin_player_damage(
            &mut self,
        ) -> Option<super::super::server_mod_events::damage::Scope> {
            use super::super::server_mod_events::damage;
            use horizon_mods::BehaviourFamily as F;
            if !damage::available()
                || !self.hears_players()
                || !(self.mods.mods.wants_mob_lifecycle()
                    || self.mods.mods.wants_living_extra()
                    || self.mods.mods.wants_block_actions()
                    || self.mods.mods.wants_living(|c| *c != Default::default())
                    || [F::PlayerDamage, F::LivingDamage, F::LivingDamaged]
                        .iter()
                        .any(|f| self.mods.mods.wants_behaviour(*f, "")))
            {
                return None;
            }
            let player = self.player.as_ref().map(|p| {
                (
                    p.entity_id,
                    ServerPlayer {
                        id: self
                            .lan_acting_uuid
                            .map(uuid_string)
                            .unwrap_or_else(|| self.player_uuid_string()),
                        name: self.acting_player_name().to_owned(),
                        dimension: self.dim.id().to_owned(),
                        x: p.position.x,
                        y: p.position.y,
                        z: p.position.z,
                        game_mode: mode(self.mode_id()),
                        health: p.health.health(),
                    },
                )
            });
            let mut players = self.server_players(None);
            if let Some((_, player)) = &player {
                players.retain(|p| p.id != player.id);
                players.push(player.clone());
            }
            let snapshot = self.server_snapshot(players, None);
            self.mods.mods.set_snapshot(snapshot);
            Some(damage::enter(
                std::mem::take(&mut self.mods.mods),
                self.dim.id().into(),
                player,
            ))
        }
        pub(in crate::game) fn end_player_damage(
            &mut self,
            scope: Option<super::super::server_mod_events::damage::Scope>,
        ) {
            if let Some(scope) = scope {
                self.mods.mods = scope.finish();
            }
        }

        pub(in crate::game) fn mod_item_dropped(
            &mut self,
            stack: &horizon_client::items::ItemStack,
        ) -> bool {
            self.mod_behaviour(
                horizon_mods::BehaviourFamily::ItemDropped,
                "",
                |mods, player| {
                    let Some(stack) = super::super::server_mod_world::encode_machine_stack(stack)
                    else {
                        return false;
                    };
                    mods.item_dropped(
                        player,
                        &horizon_mods::DeathStack {
                            item: stack.item,
                            count: stack.count,
                            components: stack.components,
                        },
                    )
                },
            )
        }

        pub(in crate::game) fn mod_command_executing(
            &mut self,
            mut host: Option<&mut LanHost>,
            sender: Option<u128>,
            line: &str,
        ) -> horizon_mods::CommandDecision {
            use horizon_mods::{BehaviourFamily, CommandDecision};
            if !self.hears_players()
                || !self
                    .mods
                    .mods
                    .wants_behaviour(BehaviourFamily::CommandExecuting, "")
            {
                return CommandDecision::Allow;
            }
            let players = self.server_players(host.as_deref());
            let player = sender
                .and_then(|id| players.iter().find(|p| p.id == uuid_string(id)))
                .cloned();
            let snapshot = self.server_snapshot(players, host.as_deref());
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(host.as_deref());
            let result = self.with_machine_mods(host.as_deref_mut(), |mods| {
                mods.command_executing(player.as_ref(), line.trim_start_matches('/'))
            });
            self.return_world();
            self.route_mod_output(host);
            result
        }

        pub(in crate::game) fn mod_command_dispatch(
            &mut self,
            mut host: Option<&mut LanHost>,
            sender: Option<u128>,
            mod_id: Option<&str>,
            console: bool,
            line: &str,
        ) -> horizon_mods::DispatchDecision {
            use horizon_mods::BehaviourFamily;
            let line = line.trim_start_matches('/');
            let name = line.split(' ').next().unwrap_or_default().to_owned();
            if !self.hears_players()
                || name.is_empty()
                || !self
                    .mods
                    .mods
                    .wants_behaviour(BehaviourFamily::CommandDispatch, "")
            {
                return horizon_mods::DispatchDecision::Allow;
            }
            let players = self.server_players(host.as_deref());
            let player = sender
                .and_then(|id| players.iter().find(|p| p.id == uuid_string(id)))
                .cloned();
            let mod_registered = !super::super::mods::vanilla_command(name.as_str())
                && self.mods.mods.server_commands().any(|c| c.name == name);
            let dispatch = horizon_mods::CommandDispatch {
                source: horizon_mods::CommandSource {
                    player,
                    mod_id: mod_id.map(str::to_owned),
                    console,
                },
                args: line.split_once(' ').map_or("", |(_, rest)| rest).to_owned(),
                name,
                mod_registered,
            };
            let snapshot = self.server_snapshot(players, host.as_deref());
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(host.as_deref());
            let result = self.with_machine_mods(host.as_deref_mut(), |mods| {
                mods.command_dispatching(&dispatch)
            });
            self.return_world();
            self.route_mod_output(host);
            result
        }

        /// API 49: server mods' ticking block entities, with the world lent
        /// so the callback can read and write them.
        pub(in crate::game) fn mod_block_entity_ticks(&mut self) {
            if !self.mods.mods.wants_block_entity_ticks() {
                return;
            }
            let ticks = self.mod_block_entity_tick_snapshot();
            if ticks.is_empty() {
                return;
            }
            let players = self.server_players(self.lan.as_ref());
            let snapshot = self.server_snapshot(players, None);
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(None);
            self.with_machine_mods(None, |mods| mods.block_entity_ticks(ticks));
            self.return_world();
            self.show_mod_output();
        }

        pub(in crate::game) fn mod_entity_died(
            &mut self,
            mut host: Option<&mut LanHost>,
            id: i32,
            kind: &str,
        ) {
            use horizon_mods::BehaviourFamily;
            if !self.hears_players()
                || !self
                    .mods
                    .mods
                    .wants_behaviour(BehaviourFamily::EntityDied, "")
            {
                return;
            }
            let players = self.server_players(host.as_deref());
            let snapshot = self.server_snapshot(players, host.as_deref());
            self.mods.mods.set_snapshot(snapshot);
            let dimension = self.dim.id().to_owned();
            self.lend_world(host.as_deref());
            self.with_machine_mods(host.as_deref_mut(), |mods| {
                mods.entity_died(&dimension, id, kind)
            });
            self.return_world();
            self.route_mod_output(host);
        }

        pub(in crate::game) fn guest_mod_chat_filter(
            &mut self,
            host: &mut LanHost,
            sender: u128,
            text: &str,
        ) -> Option<String> {
            let players = self.server_players(Some(host));
            let Some(player) = players
                .iter()
                .find(|p| p.id == uuid_string(sender))
                .cloned()
            else {
                return Some(text.into());
            };
            let snapshot = self.server_snapshot(players, Some(host));
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(Some(host));
            let text =
                self.with_machine_mods(Some(host), |mods| mods.chat_sent_filter(&player, text));
            self.return_world();
            self.route_mod_output(Some(host));
            text
        }
        /// The acting player's state is swapped in by the existing native hook path.
        /// Outputs are queued until the ordinary server-mod flush, so a decision
        /// cannot change the candidate block or shrink the hand under the engine.
        pub(in crate::game) fn mod_behaviour(
            &mut self,
            family: horizon_mods::BehaviourFamily,
            id: &str,
            f: impl FnOnce(&mut horizon_mods::Mods, &ServerPlayer) -> bool + Send,
        ) -> bool {
            if !self.hears_players() || !self.mods.mods.wants_behaviour(family, id) {
                return false;
            }
            let Some(p) = self.player.as_ref() else {
                return false;
            };
            let player = ServerPlayer {
                id: self
                    .lan_acting_uuid
                    .map(uuid_string)
                    .unwrap_or_else(|| self.player_uuid_string()),
                name: self.acting_player_name().to_owned(),
                dimension: self.dim.id().to_owned(),
                x: p.position.x,
                y: p.position.y,
                z: p.position.z,
                game_mode: mode(self.mode_id()),
                health: p.health.health(),
            };
            let mut players = self.server_players(None);
            players.retain(|p| p.id != player.id);
            players.push(player.clone());
            let snapshot = self.server_snapshot(players, None);
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(None);
            let canceled = self.with_machine_mods(None, |mods| f(mods, &player));
            self.return_world();
            self.show_mod_output();
            canceled
        }
        pub(in crate::game) fn mod_consume_followups(&mut self) {
            if let Some(conn) = self.lan_acting {
                self.mods.consumed_uses.insert(conn, self.ticks);
                self.mods.restore_uses.insert(conn);
            }
        }
        fn server_use_context(
            &self,
            hit: Option<[f64; 3]>,
            face: i32,
        ) -> horizon_mods::ServerUseContext {
            horizon_mods::ServerUseContext {
                hand: match self.hand {
                    horizon_client::first_person::Hand::Main => 0,
                    horizon_client::first_person::Hand::Off => 1,
                },
                sneaking: self.keys.contains(&winit::keyboard::KeyCode::ShiftLeft),
                hit: hit.map(|h| (h[0], h[1], h[2])),
                face,
            }
        }
        fn server_use_player(
            &mut self,
            player_id: Option<&str>,
            host: Option<&LanHost>,
        ) -> Option<ServerPlayer> {
            let id = player_id
                .map(str::to_owned)
                .or_else(|| self.lan_acting_uuid.map(uuid_string))
                .unwrap_or_else(|| self.player_uuid_string());
            let players = self.server_players(host);
            players.into_iter().find(|p| p.id == id).or_else(|| {
                self.player.as_ref().map(|p| ServerPlayer {
                    id,
                    name: self.acting_player_name().to_owned(),
                    dimension: self.dim.id().to_owned(),
                    x: p.position.x,
                    y: p.position.y,
                    z: p.position.z,
                    game_mode: mode(self.mode_id()),
                    health: p.health.health(),
                })
            })
        }
        pub(in crate::game) fn server_use_before(
            &mut self,
            item: &str,
            block: Option<(String, [i32; 3])>,
            entity: Option<i32>,
            hit: Option<[f64; 3]>,
            face: i32,
        ) -> bool {
            if !self.hears_players() {
                return false;
            }
            let Some(player) = self.server_use_player(None, None) else {
                return false;
            };
            let mut players = self.server_players(None);
            players.retain(|p| p.id != player.id);
            players.push(player.clone());
            let snapshot = self.server_snapshot(players, None);
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(None);
            let ctx = self.server_use_context(hit, face);
            let block_ref = block
                .as_ref()
                .map(|(state, pos)| (state.as_str(), pos[0], pos[1], pos[2]));
            let decision = self.with_machine_mods(None, |mods| {
                mods.before_use(&player.id, item, block_ref, entity, &ctx)
            });
            self.return_world();
            self.show_mod_output();
            matches!(decision, horizon_mods::ServerUseDecision::Cancel)
        }
        /// One entity-hook callback (API 99) for the events that belong to
        /// the world (travel, ticks, spawns, block entities): any running
        /// mod that wants it hears it, and it is run with the world lent so
        /// a mod can write blocks or orders.
        fn with_eta_mods<R: Send>(
            &mut self,
            mut host: Option<&mut LanHost>,
            run: impl FnOnce(&mut horizon_mods::Mods) -> R + Send,
        ) -> R {
            if self.eta_wants_snapshot() {
                let players = self.server_players(host.as_deref());
                let snapshot = self.server_snapshot(players, host.as_deref());
                self.mods.mods.set_snapshot(snapshot);
            }
            self.lend_world(host.as_deref());
            let result = self.with_machine_mods(host.as_deref_mut(), run);
            self.return_world();
            self.route_mod_output(host.as_deref_mut());
            result
        }
        /// Whether some running server mod reads the snapshot the entity
        /// hooks set: a mod that only hears the event does not, so the
        /// snapshot (every player, every mob) is not rebuilt for it.
        fn eta_wants_snapshot(&self) -> bool {
            let mods = &self.mods.mods;
            mods.wants_players()
                || mods.wants_attributes()
                || mods.wants_machines()
                || mods.wants_advancements()
                || mods.wants_server_block_tick(horizon_mods::BlockTickKind::Scheduled, "")
                || (self.mods.world
                    && (mods.wants_machine_stacks()
                        || mods.wants_fluids()
                        || mods.wants_energy()
                        || mods.wants_storage()
                        || mods.wants_block_entities()))
                || (self.mods.entities
                    && (mods.wants_entity_raycast() || mods.wants_container()))
        }
        /// The player an attack belongs to: the guest whose action is
        /// swapped in, else the window's own player in-frame, else the shim
        /// player a use or command runs as. None for an attack no player
        /// made (mob against mob): those share one unnamed allowance.
        fn eta_attack_player(&mut self) -> Option<String> {
            if let Some(uuid) = self.lan_acting_uuid {
                return Some(uuid_string(uuid));
            }
            self.server_use_player(None, None).map(|p| p.id)
        }
        pub(in crate::game) fn wasm_wants_entity_tick_callbacks(&self) -> bool {
            let mods = &self.mods.mods;
            mods.wants_entity_tick_pre_callbacks() || mods.wants_entity_tick_post_callbacks()
        }
        pub(in crate::game) fn wasm_eta_attack(
            &mut self,
            dimension: &str,
            attacker: Option<i32>,
            target: i32,
            target_kind: &str,
            item: &str,
        ) -> bool {
            if !self.hears_players() || !self.mods.mods.wants_entity_attack_callbacks() {
                return true;
            }
            let player = self.eta_attack_player();
            let dimension = dimension.to_owned();
            let target_kind = target_kind.to_owned();
            let item = item.to_owned();
            self.with_eta_mods(None, |mods| {
                mods.attack_entity_for(
                    player.as_deref(),
                    &dimension,
                    attacker,
                    target,
                    &target_kind,
                    &item,
                )
            })
        }
        pub(in crate::game) fn wasm_eta_travel(
            &mut self,
            host: Option<&mut LanHost>,
            dimension: &str,
            entity: i32,
            kind: &str,
            to: &str,
            redirect: &mut Option<String>,
        ) -> bool {
            if !self.hears_players() || !self.mods.mods.wants_entity_travel_callbacks() {
                return true;
            }
            let dimension = dimension.to_owned();
            let kind = kind.to_owned();
            let to = to.to_owned();
            let decision = self.with_eta_mods(host, |mods| {
                mods.travel_to_dimension(&dimension, entity, &kind, &to)
            });
            match decision {
                horizon_mods::TravelDecision::Allow => true,
                horizon_mods::TravelDecision::Cancel => false,
                horizon_mods::TravelDecision::Redirect(next) => {
                    *redirect = Some(next);
                    true
                }
            }
        }
        pub(in crate::game) fn wasm_eta_tick_pre(
            &mut self,
            dimension: &str,
            entity: u32,
            kind: &str,
        ) -> bool {
            if !self.hears_players() || !self.mods.mods.wants_entity_tick_pre_callbacks() {
                return true;
            }
            let dimension = dimension.to_owned();
            let kind = kind.to_owned();
            self.with_eta_mods(None, |mods| {
                mods.entity_tick_pre(&dimension, entity as i32, &kind)
            })
        }
        pub(in crate::game) fn wasm_eta_tick_post(
            &mut self,
            dimension: &str,
            entity: u32,
            kind: &str,
        ) {
            if !self.hears_players() || !self.mods.mods.wants_entity_tick_post_callbacks() {
                return;
            }
            let dimension = dimension.to_owned();
            let kind = kind.to_owned();
            self.with_eta_mods(None, |mods| {
                mods.entity_tick_post(&dimension, entity as i32, &kind);
            });
        }
        pub(in crate::game) fn wasm_eta_finalize_spawn(
            &mut self,
            dimension: &str,
            kind: &str,
            pos: [f64; 3],
            reason: &str,
        ) -> bool {
            if !self.hears_players() || !self.mods.mods.wants_finalize_spawn_callbacks() {
                return true;
            }
            let dimension = dimension.to_owned();
            let kind = kind.to_owned();
            let reason = reason.to_owned();
            self.with_eta_mods(None, |mods| {
                mods.finalize_spawn(&dimension, &kind, pos, &reason)
            })
        }
        pub(in crate::game) fn wasm_eta_mob_spawn(
            &mut self,
            dimension: &str,
            kind: &str,
            pos: [f64; 3],
            reason: &str,
        ) -> bool {
            if !self.hears_players() || !self.mods.mods.wants_mob_spawn_callbacks() {
                return true;
            }
            let dimension = dimension.to_owned();
            let kind = kind.to_owned();
            let reason = reason.to_owned();
            self.with_eta_mods(None, |mods| mods.mob_spawn(&dimension, &kind, pos, &reason))
        }
        /// API 99: the spawn pair (`finalize-spawn` then `mob-spawn`) for
        /// one spawn, sharing one snapshot and one lent world.
        pub(in crate::game) fn wasm_eta_spawn_allowed(
            &mut self,
            dimension: &str,
            kind: &str,
            pos: [f64; 3],
            reason: &str,
        ) -> bool {
            if !self.hears_players()
                || (!self.mods.mods.wants_finalize_spawn_callbacks()
                    && !self.mods.mods.wants_mob_spawn_callbacks())
            {
                return true;
            }
            if self.eta_wants_snapshot() {
                let players = self.server_players(None);
                let snapshot = self.server_snapshot(players, None);
                self.mods.mods.set_snapshot(snapshot);
            }
            self.lend_world(None);
            let mut allowed = true;
            if self.mods.mods.wants_finalize_spawn_callbacks() {
                allowed = self.with_machine_mods(None, |mods| {
                    mods.finalize_spawn(dimension, kind, pos, reason)
                });
            }
            if allowed && self.mods.mods.wants_mob_spawn_callbacks() {
                allowed = self.with_machine_mods(None, |mods| {
                    mods.mob_spawn(dimension, kind, pos, reason)
                });
            }
            self.return_world();
            self.route_mod_output(None);
            allowed
        }
        pub(in crate::game) fn wasm_eta_block_entity_tick(
            &mut self,
            dimension: &str,
            pos: [i32; 3],
            block: &str,
        ) -> bool {
            if !self.hears_players() || !self.mods.mods.wants_block_entity_tick_callbacks() {
                return true;
            }
            let dimension = dimension.to_owned();
            let block = block.to_owned();
            self.with_eta_mods(None, |mods| {
                mods.block_entity_tick(&dimension, pos, &block)
            })
        }
        pub(in crate::game) fn server_use_before_attack(
            &mut self,
            entity: i32,
            item: &str,
        ) -> bool {
            if !self.hears_players() {
                return false;
            }
            let Some(player) = self.server_use_player(None, None) else {
                return false;
            };
            let mut players = self.server_players(None);
            players.retain(|p| p.id != player.id);
            players.push(player.clone());
            let snapshot = self.server_snapshot(players, None);
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(None);
            let decision =
                self.with_machine_mods(None, |mods| mods.before_attack(&player.id, entity, item));
            self.return_world();
            self.show_mod_output();
            matches!(decision, horizon_mods::ServerUseDecision::Cancel)
        }
        pub(in crate::game) fn server_use_after_use(
            &mut self,
            mut host: Option<&mut LanHost>,
            player_id: Option<&str>,
            item: &str,
            consumed: bool,
        ) {
            if !self.hears_players() {
                return;
            }
            let Some(player) = self.server_use_player(player_id, host.as_deref()) else {
                return;
            };
            let players = self.server_players(host.as_deref());
            let snapshot = self.server_snapshot(players, host.as_deref());
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(host.as_deref());
            self.with_machine_mods(host.as_deref_mut(), |mods| {
                mods.after_use(&player.id, item, consumed)
            });
            self.return_world();
            self.route_mod_output(host.as_deref_mut());
        }
        pub(in crate::game) fn server_use_after_interact(
            &mut self,
            mut host: Option<&mut LanHost>,
            player_id: &str,
            pos: [i32; 3],
            state: &str,
            changed: bool,
        ) {
            if !self.hears_players() {
                return;
            }
            let Some(player) = self.server_use_player(Some(player_id), host.as_deref()) else {
                return;
            };
            let players = self.server_players(host.as_deref());
            let snapshot = self.server_snapshot(players, host.as_deref());
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(host.as_deref());
            self.with_machine_mods(host.as_deref_mut(), |mods| {
                mods.after_interact(&player.id, (state, pos[0], pos[1], pos[2]), changed)
            });
            self.return_world();
            self.route_mod_output(host.as_deref_mut());
        }

        pub(in crate::game) fn dispatch_wasm_menu(
            &mut self,
            player: &ServerPlayer,
            click: Option<(i32, i32, i32)>,
        ) {
            let players = self.server_players(None);
            let snapshot = self.server_snapshot(players, None);
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(None);
            self.lend_mod_inventories(None);
            let closed = std::mem::take(&mut self.mods.menu_closed);
            self.with_machine_mods(None, |mods| {
                for lease in closed {
                    mods.close_menu_lease(&lease);
                }
                mods.menu_event(player, click);
            });
            self.return_world();
            self.return_mod_inventories(None);
            self.show_mod_output();
        }
        /// The tick's end: joins and leaves, the tick's events, the tick hook.
        pub(in crate::game) fn tick_server_mods(&mut self) {
            if !self.options.execution_role.is_client() {
                // A server has no frames to check its dev mods in.
                self.reload_dev_mods();
            }
            self.maintain_wasm_menus();
            self.send_server_mod_commands();
            self.announce_wasm_channels();
            if let Some(host) = &mut self.lan {
                self.mods.registrations.sync(host);
            }
            if !self.mods.server {
                self.mods.interactions.clear();
                self.mods.item_uses.clear();
                self.mods.use_fallbacks.clear();
                self.mods.attacks.clear();
                self.mods.foods_eaten.clear();
                self.mods.hurt_events.clear();
                self.mods.deaths.clear();
                self.mods.player_damage.clear();
                self.mods.player_deaths.clear();
                self.mods.player_respawns.clear();
                if let Some(p) = self.player.as_mut() {
                    p.mod_hurts.clear();
                }
                return;
            }
            if let Some(p) = self.player.as_mut() {
                let events = std::mem::take(&mut p.mod_hurts);
                let id = self.player_uuid_string();
                self.collect_mod_player_damage(&id, events);
            }
            self.mods.last_hurt_events = std::mem::take(&mut self.mods.hurt_events).into();
            self.mods.last_deaths = std::mem::take(&mut self.mods.deaths).into();
            self.mods.last_player_damage = std::mem::take(&mut self.mods.player_damage).into();
            self.mods.last_player_deaths = std::mem::take(&mut self.mods.player_deaths).into();
            self.mods.last_player_respawns = std::mem::take(&mut self.mods.player_respawns).into();
            self.mods.last_item_uses = std::mem::take(&mut self.mods.item_uses).into();
            self.mods.use_fallbacks.clear();
            self.mods.last_attacks = std::mem::take(&mut self.mods.attacks).into();
            self.mods.last_foods_eaten = std::mem::take(&mut self.mods.foods_eaten).into();
            let players = self.server_players(None);
            self.tell_score_changes(&players);
            let mut snapshot = self.server_snapshot(players.clone(), None);
            snapshot.interactions = self.take_mod_interactions();
            snapshot.generated_chunks = std::mem::take(&mut self.mods.generated_chunks).into();
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(None);
            self.lend_mod_inventories(None);
            let before = std::mem::take(&mut self.mods.players);
            for p in before
                .iter()
                .filter(|p| !players.iter().any(|q| q.id == p.id))
            {
                self.with_machine_mods(None, |mods| mods.player_left(p));
                self.mods.mods.forget_kept(Some(&p.id));
            }
            for p in players
                .iter()
                .filter(|p| !before.iter().any(|q| q.id == p.id))
            {
                self.with_machine_mods(None, |mods| mods.player_joined(p));
            }
            for event in std::mem::take(&mut self.mods.events) {
                let who = |w: &Who| {
                    let id = match w {
                        Who::Local => self.player_uuid_string(),
                        Who::Uuid(u) => uuid_string(*u),
                        Who::Conn(c) => {
                            let guests = self.lan.iter().flat_map(|h| &h.hub.guests);
                            let g = guests.into_iter().find(|g| g.conn == *c);
                            g.map_or_else(String::new, |g| uuid_string(g.uuid))
                        }
                    };
                    players.iter().chain(&before).find(|p| p.id == id).cloned()
                };
                match event {
                    ModEvent::Chat(w, text) => {
                        if let Some(p) = who(&w) {
                            self.with_machine_mods(None, |mods| mods.player_chat(&p, &text));
                        }
                    }
                    ModEvent::Block {
                        who: w,
                        pos,
                        state,
                        placed,
                        exclude,
                    } => {
                        let Some(p) = who(&w) else { continue };
                        let pos = BlockPos {
                            x: pos[0],
                            y: pos[1],
                            z: pos[2],
                        };
                        if placed {
                            self.with_machine_mods(None, |mods| mods.block_placed(&p, pos, &state));
                        } else {
                            self.with_machine_mods(None, |mods| {
                                mods.block_broken_except(&p, pos, &state, exclude.as_deref())
                            });
                        }
                    }
                }
            }
            self.run_wasm_channels(&players);
            let closed = std::mem::take(&mut self.mods.menu_closed);
            let tick = self.ticks;
            self.with_machine_mods(None, |mods| {
                for lease in closed {
                    mods.close_menu_lease(&lease);
                }
                mods.flush_behaviour_ticks();
                mods.flush_server_block_ticks();
                mods.server_tick(tick);
            });
            self.return_world();
            self.apply_server_block_tick_reschedules();
            self.return_mod_inventories(None);
            self.sync_mod_wearables();
            self.mods.players = players;
            self.show_mod_output();
            self.apply_mod_block_writes();
            self.apply_mod_orders();
        }

        /// Players' command trees list the running server mods' commands
        /// after vanilla's, whenever they change (or a hub opens).
        fn send_server_mod_commands(&mut self) {
            let key = self.mods.mods.generation();
            let Some(host) = self.lan.as_mut() else {
                return;
            };
            if host.hub.mod_commands_key() == Some(key) {
                return;
            }
            let tree = command_tree(self.mods.mods.server_commands());
            host.hub.set_mod_commands(key, tree);
        }

        /// Lends the levels' chunks to capability `world` for the calls up to
        /// [`Game::return_world`], when a running server mod has it.
        pub(in crate::game) fn lend_world(&mut self, host: Option<&LanHost>) {
            self.lend_mod_displays();
            if !self.mods.world {
                return;
            }
            let containers = self.mod_container_snapshot();
            let machine_stacks = if self.mods.mods.wants_machine_stacks() {
                self.mod_machine_stack_snapshot()
            } else {
                Default::default()
            };
            let fluids = if self.mods.mods.wants_fluids() {
                self.mod_fluid_snapshot()
            } else {
                Default::default()
            };
            let energy = if self.mods.mods.wants_energy() {
                self.mod_energy_snapshot()
            } else {
                Default::default()
            };
            let storage = if self.mods.mods.wants_storage() {
                self.mod_storage_snapshot(host)
            } else {
                Default::default()
            };
            let items = self
                .mods
                .item_limits
                .get_or_insert_with(|| {
                    std::sync::Arc::new(
                        self.res
                            .items()
                            .items
                            .iter()
                            .map(|(id, info)| (id.to_string(), info.max_stack))
                            .collect(),
                    )
                })
                .clone();
            let block_data = self.mod_block_data_snapshot(&self.mods.mods.block_data_mods());
            let block_entities = if self.mods.mods.wants_block_entities() {
                self.mod_block_entity_snapshot()
            } else {
                Default::default()
            };
            let mut dims = vec![(self.dim.id(), std::mem::take(&mut self.world.chunks))];
            for (dim, chunks) in self.levels.parked_chunks() {
                dims.push((dim.id(), std::mem::take(chunks)));
            }
            let registry = self.pack.assets.registry;
            let biomes = self.res.biomes().clone();
            self.mods.mods.lend_world(Box::new(LentWorld {
                registry,
                properties: self.pack.assets.properties.clone(),
                block_tags: self
                    .mods
                    .block_tags
                    .get_or_insert_with(|| std::sync::Arc::new(self.res.items().block_tags.clone()))
                    .clone(),
                biomes,
                block_data,
                block_entities,
                dims,
                containers,
                machine_stacks,
                energy,
                fluids,
                storage,
                items,
                resources: self.options.resources.clone(),
                world_root: self.world_root.clone(),
                res: self.res.clone(),
                air: self.world.air,
                block_tick_dues: {
                    let dimension = self.dim.id().to_owned();
                    self.block_ticks
                        .pending_block_ticks()
                        .map(|(pos, due)| {
                            (
                                (dimension.clone(), (pos.x, pos.y, pos.z)),
                                due.max(0) as u64,
                            )
                        })
                        .collect()
                },
            }));
        }

        pub(in crate::game) fn with_machine_mods<R: Send>(
            &mut self,
            mut host: Option<&mut LanHost>,
            run: impl FnOnce(&mut horizon_mods::Mods) -> R + Send,
        ) -> R {
            if !self.mods.mods.wants_machines() && !self.mods.mods.wants_advancements() {
                return run(&mut self.mods.mods);
            }
            let displays = self.mods.mods.server_display_loan();
            let mut mods = std::mem::take(&mut self.mods.mods);
            let result = mods.with_server_requests(
                |request, world| {
                    use horizon_mods::{ServerReply, ServerRequest};
                    let Some(world) = world else {
                        let data = displays.take();
                        let had_displays = data.is_some();
                        if let Some(data) = data {
                            self.restore_mod_displays(data);
                        }
                        let result = match request {
                            ServerRequest::Advancement(request) => self
                                .wasm_advancement(request, host.as_deref_mut())
                                .map(ServerReply::Advancement),
                            ServerRequest::Destroy(_) | ServerRequest::FakePlayer(_) => {
                                Err("world unavailable".into())
                            }
                        };
                        if had_displays {
                            displays.lend(self.take_mod_displays());
                        }
                        return result;
                    };
                    let world: &mut dyn std::any::Any = world;
                    let lent = world
                        .downcast_mut::<LentWorld>()
                        .ok_or("world unavailable")?;
                    // The guest is waiting on a rendezvous channel. Return the exact
                    // loan, run the existing engine helper on its owning thread, then
                    // refresh the loan. No Game reference enters a Wasmtime Store.
                    self.swap_lent_chunks(lent);
                    let had_displays = if let Some(data) = displays.take() {
                        self.restore_mod_displays(data);
                        true
                    } else {
                        false
                    };
                    let result = match request {
                        ServerRequest::Destroy(request) => self
                            .wasm_destroy(request, host.as_deref_mut())
                            .map(ServerReply::Destroyed),
                        ServerRequest::Advancement(request) => self
                            .wasm_advancement(request, host.as_deref_mut())
                            .map(ServerReply::Advancement),
                        ServerRequest::FakePlayer(request) => self
                            .wasm_fake_player(request, host.as_deref_mut())
                            .map(ServerReply::FakePlayer),
                    };
                    if had_displays {
                        displays.lend(self.take_mod_displays());
                    }
                    let ids: Vec<String> = lent
                        .block_data
                        .keys()
                        .map(|(_, _, id)| id.clone())
                        .collect::<std::collections::HashSet<_>>()
                        .into_iter()
                        .collect();
                    lent.block_data = self.mod_block_data_snapshot(&ids);
                    lent.containers = self.mod_container_snapshot();
                    // Reservations keep their preimages. A destroyed endpoint becomes
                    // unavailable now, and apply still checks all live endpoints.
                    lent.storage.slots.retain(|loc, _| match loc {
                        horizon_mods::StorageLocation::Container { dimension, pos } => {
                            lent.containers.contains_key(&(dimension.clone(), *pos))
                        }
                        _ => true,
                    });
                    self.swap_lent_chunks(lent);
                    result
                },
                run,
            );
            self.mods.mods = mods;
            result
        }
        fn swap_lent_chunks(&mut self, lent: &mut LentWorld) {
            if let Some((_, chunks)) = lent.dims.iter_mut().find(|(d, _)| *d == self.dim.id()) {
                std::mem::swap(chunks, &mut self.world.chunks);
            }
            for (dim, chunks) in self.levels.parked_chunks() {
                if let Some((_, loan)) = lent.dims.iter_mut().find(|(d, _)| *d == dim.id()) {
                    std::mem::swap(chunks, loan);
                }
            }
        }

        /// Puts back the chunks [`Game::lend_world`] lent.
        pub(in crate::game) fn return_world(&mut self) {
            self.return_mod_displays();
            let Some(view) = self.mods.mods.take_world() else {
                return;
            };
            let view: Box<dyn std::any::Any> = view;
            let Ok(lent) = view.downcast::<LentWorld>() else {
                return;
            };
            let mut dims = lent.dims;
            if let Some(i) = dims.iter().position(|(d, _)| *d == self.dim.id()) {
                self.world.chunks = dims.swap_remove(i).1;
            }
            for (dim, chunks) in self.levels.parked_chunks() {
                if let Some(i) = dims.iter().position(|(d, _)| *d == dim.id()) {
                    *chunks = dims.swap_remove(i).1;
                }
            }
        }

        /// The snapshot server mods read: the game's, the players, and the loaded mobs when a
        /// running mod has capability `entities`.
        /// API 38: offer a dying player's drops to the claimant. True means the
        /// mod kept them, so the caller must not spawn vanilla item entities.
        pub(in crate::game) fn mod_death_drops(
            &mut self,
            who: (u128, i32),
            at: [f64; 3],
            stacks: &[horizon_client::items::ItemStack],
        ) -> bool {
            let Some(claimant) = self.mods.mods.death_drop_claimant() else {
                return false;
            };
            if stacks.is_empty() {
                return false;
            }
            let encoded: Vec<_> = stacks
                .iter()
                .filter_map(super::super::server_mod_world::encode_machine_stack)
                .collect();
            if encoded.is_empty() {
                return false;
            }
            let offered: Vec<_> = encoded
                .iter()
                .map(|s| horizon_mods::DeathStack {
                    item: s.item.clone(),
                    count: s.count,
                    components: s.components.clone(),
                })
                .collect();
            let id = uuid_string(who.0);
            let players = self.server_players(self.lan.as_ref());
            let Some(player) = players.iter().find(|p| p.id == id).cloned() else {
                return false;
            };
            let snapshot = self.server_snapshot(players, None);
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(None);
            self.lend_mod_inventories(None);
            let point = horizon_mods::DeathPoint {
                x: at[0],
                y: at[1],
                z: at[2],
            };
            let dimension = self.dim.id().to_owned();
            let claimed = self
                .mods
                .mods
                .player_died(&player, &dimension, point, offered, &claimant);
            self.return_world();
            self.return_mod_inventories(None);
            self.show_mod_output();
            if claimed && self.mods.claimed_death_drops.len() < 256 {
                self.mods
                    .claimed_death_drops
                    .push(horizon_mods::PlayerDeathDrops {
                        player: id,
                        dimension,
                        at: horizon_mods::PlayerPoint {
                            x: at[0],
                            y: at[1],
                            z: at[2],
                        },
                        drops: encoded,
                    });
            }
            claimed
        }

        pub(in crate::game) fn server_snapshot(
            &mut self,
            players: Vec<ServerPlayer>,
            host: Option<&LanHost>,
        ) -> Snapshot {
            let mut snapshot = self.mod_snapshot_with(players);
            snapshot.channel_peers = self.wasm_channel_peers(host);
            snapshot.messaging_versions = self.wasm_messaging_versions(host);
            snapshot.player_looks = self.player_looks(host).into();
            if self.mods.mods.wants_players() {
                snapshot.player_vitals = self.player_vitals(host).into();
                snapshot.player_movements = self.player_movements(host).into();
            }
            if self.mods.mods.wants_wearables() {
                let items = self.res.items();
                let modifiers = self.mods.item_modifiers.get_or_insert_with(|| {
                    let own = items.items.iter().filter(|(_, i)| !i.modifiers.is_empty());
                    let list = own.map(|(id, info)| {
                        let list = info.modifiers.iter().map(|(attribute, _, amount, op, _)| {
                            horizon_mods::wearables_sync::SyncedModifier {
                                attribute: attribute.clone(),
                                amount: *amount,
                                operation: op.clone(),
                            }
                        });
                        (id.to_string(), list.collect())
                    });
                    std::sync::Arc::new(list.collect())
                });
                snapshot.item_modifiers = modifiers.clone();
            }
            if self.mods.mods.wants_entity_control() {
                self.entity_control_snapshot(&mut snapshot);
            }
            let host = host.or(self.lan.as_ref());
            self.bags_snapshot(&mut snapshot, host);
            snapshot.player_permissions = snapshot
                .players
                .iter()
                .map(|p| {
                    let level = host
                        .and_then(|h| {
                            h.hub
                                .guests
                                .iter()
                                .find(|g| g.placed && uuid_string(g.uuid) == p.id)
                                // Hub::refresh_permissions resolves ops and integrated-server
                                // command access, including the owner's level 4 with cheats.
                                .map(|g| g.permission)
                        })
                        .unwrap_or_else(|| if self.allow_commands() { 4 } else { 0 });
                    (p.id.clone(), level.min(4))
                })
                .collect::<Vec<_>>()
                .into();
            snapshot.teleport_borders = [
                "minecraft:overworld",
                "minecraft:the_nether",
                "minecraft:the_end",
            ]
            .into_iter()
            .map(|d| (d.to_owned(), self.border.bounds()))
            .collect();
            let [x, y, z] = self.level.world_spawn.unwrap_or([0, 64, 0]);
            snapshot.world_spawn = Some((
                "minecraft:overworld".into(),
                horizon_mods::WorldPoint {
                    x: f64::from(x),
                    y: f64::from(y),
                    z: f64::from(z),
                },
                self.level.world_spawn_angle[0],
            ));
            if self.mods.entities {
                let here = self.dim.id();
                // Who rides which mob: the server's players by their vehicle, and the
                // window's own player in-frame.
                let mut riders: std::collections::HashMap<u32, String> = (self.lan.iter())
                    .flat_map(|h| &h.hub.guests)
                    .filter_map(|g| Some((g.vehicle?, uuid_string(g.uuid))))
                    .collect();
                if self.options.execution_role.is_client()
                    && self.remote.is_none()
                    && let Some(id) = self.riding
                {
                    riders.insert(id, self.player_uuid_string());
                }
                let mut all: Vec<ModEntity> = (self.mobs.iter())
                    .filter(|m| m.alive() && !m.removed)
                    .map(|m| mod_entity(m, here, riders.get(&m.id)))
                    .collect();
                for (dim, mobs) in self.levels.all_parked_mobs() {
                    let alive = mobs.iter().filter(|m| m.alive() && !m.removed);
                    all.extend(alive.map(|m| mod_entity(m, dim.id(), riders.get(&m.id))));
                }
                snapshot.entities = all.into();
                snapshot.tamable_mobs = self
                    .mobs
                    .iter()
                    .chain(self.levels.all_parked_mobs().flat_map(|(_, ms)| ms.iter()))
                    .filter(|m| m.alive() && !m.removed && horizon_client::mobs::tame::can_tame(m))
                    .map(|m| m.id)
                    .collect::<Vec<_>>()
                    .into();
                let mut vehicles: Vec<(u32, u32)> = (self.mobs.iter())
                    .filter_map(|m| Some((m.id, m.extra.mount?)))
                    .collect();
                for (_, mobs) in self.levels.all_parked_mobs() {
                    vehicles.extend(mobs.iter().filter_map(|m| Some((m.id, m.extra.mount?))));
                }
                snapshot.vehicles = vehicles.into();
                let kinds = self
                    .res
                    .mob_types()
                    .keys()
                    .chain(self.mods.custom_mob_types.keys())
                    .filter(|k| !k.starts_with("minecraft:"))
                    .cloned();
                snapshot.mob_kinds = kinds.collect::<Vec<_>>().into();
                let templates = self
                    .res
                    .mob_types()
                    .keys()
                    .chain(self.mods.custom_mob_types.keys())
                    .cloned();
                snapshot.entity_templates = templates.collect::<Vec<_>>().into();
            }
            if self.mods.mods.wants_attributes() {
                let parked = self.levels.all_parked_mobs().flat_map(|(_, ms)| ms.iter());
                snapshot.mob_attributes = (self.mobs.iter().chain(parked))
                    .filter(|m| m.alive() && !m.removed)
                    .map(mob_attributes)
                    .collect::<Vec<_>>()
                    .into();
            }
            if self.mods.entities || self.mods.world || self.mods.mods.wants_players() {
                let root = &self.options.resources;
                if self
                    .mods
                    .entity_resources
                    .as_ref()
                    .is_none_or(|(p, _)| p != root)
                {
                    let namespaces = horizon_client::mod_content::namespaces(root);
                    let textures = horizon_client::atlas_sources::list_textures(root)
                        .into_iter()
                        .filter(|t| {
                            t.split_once(':')
                                .is_some_and(|(ns, _)| namespaces.iter().any(|n| n == ns))
                        })
                        .filter(|t| horizon_mods::content::entity_texture(t))
                        .collect();
                    let builtin = horizon_protocol::registry::Builtin::find(root)
                        .and_then(|p| horizon_protocol::registry::Builtin::load(&p).ok())
                        .unwrap_or_default();
                    let mut sounds: std::collections::HashSet<String> =
                        self.audio.engine.registry.names().cloned().collect();
                    if let Some(ids) = builtin.get("minecraft:sound_event") {
                        sounds.extend(ids.names.iter().cloned());
                    }
                    // Reading the codec with just its id succeeds exactly for types with no options.
                    let particles = builtin
                        .get("minecraft:particle_type")
                        .into_iter()
                        .flat_map(|ids| &ids.ids)
                        .filter(|(_, id)| {
                            let mut w = horizon_protocol::buf::Writer::new();
                            w.varint(**id);
                            horizon_protocol::entity_data::Particle::read(
                                &mut horizon_protocol::buf::Reader::new(&w.data),
                            )
                            .is_ok()
                        })
                        .map(|(name, id)| (name.clone(), *id))
                        .collect();
                    let resources = horizon_mods::EntityResources {
                        textures,
                        sounds,
                        particles,
                    };
                    self.mods.entity_resources =
                        Some((root.clone(), std::sync::Arc::new(resources)));
                }
                snapshot.entity_resources = self.mods.entity_resources.as_ref().unwrap().1.clone();
            }
            snapshot
        }

        /// API 99: hand the running mods' villager roles and item prototypes
        /// to the villagers and to `ItemStack::new` when they changed.
        fn sync_mod_roles_and_prototypes(&mut self) {
            use horizon_client::mobs::villager_roles::{self, Role};
            let Some((roles, prototypes)) = self.mods.mods.take_entity_registrations() else {
                return;
            };
            villager_roles::set(
                (roles.into_iter())
                    .map(|r| Role {
                        id: r.id,
                        name: r.name,
                        work_block: r.work_block,
                        biome: r.biome,
                    })
                    .collect(),
            );
            let items = self.res.items();
            let usable = prototypes.into_iter().filter_map(|p| {
                let made = if items.get(&p.id).is_some() {
                    Err("an item has that id".to_owned())
                } else if items.get(&p.item).is_none() {
                    Err(format!("unknown item {}", p.item))
                } else {
                    horizon_items::prototypes::decode(&p.item, p.components.as_deref())
                };
                match made {
                    Ok(stack) => Some((p.id, stack)),
                    Err(e) => {
                        log::warn!("Horizon: mod {}'s item prototype {}: {e}", p.owner, p.id);
                        None
                    }
                }
            });
            horizon_items::prototypes::set(usable.collect());
        }
        /// Carries out server mods' orders to the mobs of the level in place, in order;
        /// those to mobs of another level wait for it, and those to mobs gone are dropped.
        /// API 50, once per server tick: hand the running mods' loot edits to
        /// the loot engines when they changed, and remove the modifiers of
        /// mods that stopped (or lost `entity-attributes`) from loaded mobs.
        pub(in crate::game) fn sync_mod_loot_and_attributes(&mut self) {
            self.sync_mod_roles_and_prototypes();
            // API 64: each table's edits apply in the mods' set order, then by mod id.
            if let Some(edits) = self.mods.mods.take_ordered_loot_edits() {
                let by_table: std::collections::HashMap<_, Vec<_>> = edits
                    .into_iter()
                    .map(|(table, edits)| {
                        (
                            table,
                            (edits.into_iter()).map(|e| loot_edit(e.edit)).collect(),
                        )
                    })
                    .collect();
                horizon_world::loot::set_mod_loot_edits(by_table);
            }
            let owners = self.mods.mods.attribute_owners();
            let gone: Vec<String> = (self.mods.attribute_owners.iter())
                .filter(|o| !owners.contains(o))
                .cloned()
                .collect();
            self.mods.attribute_owners = owners;
            if gone.is_empty() {
                return;
            }
            let parked = self.levels.all_parked_mobs_mut();
            for m in self.mobs.iter_mut().chain(parked) {
                for id in &gone {
                    horizon_client::mobs::orders::strip_mod_modifiers(m, id);
                }
            }
        }

        pub(in crate::game) fn apply_mod_orders(&mut self) {
            self.apply_mod_item_drops();
            self.apply_mod_spawns();
            self.apply_mod_entity_operations();
            let orders = std::mem::take(&mut self.mods.mob_orders);
            let parked: std::collections::HashSet<u32> = (self.levels.all_parked_mobs())
                .flat_map(|(_, mobs)| mobs.iter().map(|m| m.id))
                .collect();
            for (id, order) in orders {
                match self.mobs.iter().position(|m| m.id == id && !m.removed) {
                    Some(i) => self.apply_mod_order(i, order),
                    None if parked.contains(&id) => self.mods.mob_orders.push((id, order)),
                    None => {}
                }
            }
            self.apply_mod_seatings();
            self.apply_mod_rides();
        }

        fn apply_mod_entity_operations(&mut self) {
            let parked: std::collections::HashSet<u32> = self
                .levels
                .all_parked_mobs()
                .flat_map(|(_, mobs)| mobs.iter().map(|m| m.id))
                .collect();
            for op in std::mem::take(&mut self.mods.entity_operations) {
                let id = match &op {
                    Output::Strike { mob, .. }
                    | Output::Tame { mob, .. }
                    | Output::MobEffect { mob, .. }
                    | Output::MobPush { mob, .. }
                    | Output::AttributeModifier { mob, .. } => *mob,
                    _ => continue,
                };
                if self
                    .mobs
                    .iter()
                    .any(|m| m.id == id && m.alive() && !m.removed)
                {
                    match op {
                        Output::Strike { mob, hit } => self.mod_strike(mob, &hit),
                        Output::MobEffect { mob, change } => {
                            if let Some(i) = self.mobs.iter().position(|m| m.id == mob) {
                                self.apply_mod_order(i, EntityOrder::Effect(change));
                            }
                        }
                        Output::MobPush { mob, velocity } => {
                            if let Some(i) = self.mobs.iter().position(|m| m.id == mob) {
                                self.apply_mod_order(i, EntityOrder::Push(velocity));
                            }
                        }
                        Output::AttributeModifier {
                            mob,
                            attribute,
                            id,
                            change,
                        } => {
                            use horizon_client::mobs::finalize::Op;
                            use horizon_mods::AttributeOperation as O;
                            let change = change.map(|(amount, op)| {
                                let op = match op {
                                    O::AddValue => Op::AddValue,
                                    O::AddMultipliedBase => Op::AddMultipliedBase,
                                    O::AddMultipliedTotal => Op::AddMultipliedTotal,
                                };
                                (amount, op)
                            });
                            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == mob) {
                                horizon_client::mobs::orders::mod_modifier(
                                    m, &attribute, id, change,
                                );
                            }
                        }
                        Output::Tame { mob, owner } => {
                            let owner = owner
                                .and_then(|s| u128::from_str_radix(&s.replace('-', ""), 16).ok())
                                .map(horizon_client::lan::playerdata::uuid_ints);
                            if let Some(m) = self.mobs.iter_mut().find(|m| m.id == mob)
                                && horizon_client::mobs::tame::can_tame(m)
                            {
                                horizon_client::mobs::tame::tame_with_owner(m, owner);
                            }
                        }
                        _ => unreachable!(),
                    }
                } else if parked.contains(&id) {
                    self.mods.entity_operations.push(op);
                }
            }
        }

        /// `entities.ride`: as `/ride` (`Entity.startRiding`/`stopRiding`), for mobs of
        /// the level in place; those of a parked level wait for it.
        fn apply_mod_rides(&mut self) {
            if self.mods.rides.is_empty() {
                return;
            }
            let parked: std::collections::HashSet<u32> = (self.levels.all_parked_mobs())
                .flat_map(|(_, mobs)| mobs.iter().map(|m| m.id))
                .collect();
            let live = |game: &Self, id: u32| {
                (game.mobs.iter()).position(|m| m.id == id && !m.removed && m.alive())
            };
            for (rider, vehicle) in std::mem::take(&mut self.mods.rides) {
                let Some(i) = live(self, rider) else {
                    if parked.contains(&rider) {
                        self.mods.rides.push((rider, vehicle));
                    }
                    continue;
                };
                let Some(v) = vehicle else {
                    self.dismount_mob(rider);
                    continue;
                };
                if self.mobs[i].extra.mount == Some(v) {
                    continue;
                }
                let Some(j) = live(self, v) else { continue };
                // A vehicle carries one: another mob, the window's player or a guest.
                let player_on = self.riding == Some(v)
                    || (self.lan.iter())
                        .flat_map(|h| &h.hub.guests)
                        .any(|g| g.vehicle == Some(v));
                if self.mobs[j].extra.rider.is_some_and(|r| r != rider) || player_on {
                    continue;
                }
                // No loop: the vehicle's vehicles must not include the rider.
                let mut at = self.mobs[j].extra.mount;
                let mut looped = false;
                for _ in 0..16 {
                    let Some(next) = at else { break };
                    if next == rider {
                        looped = true;
                        break;
                    }
                    at = self
                        .mobs
                        .iter()
                        .find(|m| m.id == next)
                        .and_then(|m| m.extra.mount);
                }
                if looped {
                    continue;
                }
                if self.mobs[i].extra.mount.is_some() {
                    self.dismount_mob(rider);
                }
                self.mount_mob(rider, v);
                self.position_riders();
            }
        }

        /// `mount` and `dismount`: a player gets on a content mod's mob (as a player
        /// mounts a horse: the game's `riding`, swapped in for a server's player) or off it.
        fn apply_mod_seatings(&mut self) {
            for (id, who) in std::mem::take(&mut self.mods.seatings) {
                let Some(i) = self.mobs.iter().position(|m| m.id == id && !m.removed) else {
                    continue;
                };
                if !self.mobs[i].alive() {
                    continue;
                }
                let at = self.mobs[i].position;
                let near = |p: [f64; 3]| {
                    (p[0] - at.x).powi(2) + (p[1] - at.y).powi(2) + (p[2] - at.z).powi(2)
                        <= 16.0 * 16.0
                };
                // The window's own player, in-frame.
                if self.options.execution_role.is_client()
                    && self.remote.is_none()
                    && let Some(p) = self.player.as_ref()
                {
                    let mine = who.as_deref() == Some(self.player_uuid_string().as_str());
                    if mine
                        && self.riding.is_none()
                        && near([p.position.x, p.position.y, p.position.z])
                    {
                        self.riding = Some(id);
                        self.mount.reset_jump();
                        self.position_rider();
                        continue;
                    }
                    if who.is_none() && self.riding == Some(id) {
                        self.dismount_mount();
                        continue;
                    }
                }
                let Some(mut host) = self.lan.take() else {
                    continue;
                };
                let here = self.dim.id().to_owned();
                match who {
                    Some(player) => {
                        let guest = host.hub.guests.iter().find(|g| {
                            g.placed
                                && g.health > 0.0
                                && g.vehicle.is_none()
                                && g.dimension == here
                                && uuid_string(g.uuid) == player
                                && near(g.position)
                        });
                        if let Some(conn) = guest.map(|g| g.conn) {
                            self.as_guest(&mut host, conn, |game| {
                                game.riding = Some(id);
                                game.mount.reset_jump();
                            });
                            self.guest_boarded(&mut host, conn, None);
                        }
                    }
                    None => {
                        let riders: Vec<u32> = (host.hub.guests.iter())
                            .filter(|g| g.vehicle == Some(id))
                            .map(|g| g.conn)
                            .collect();
                        for conn in riders {
                            self.as_guest(&mut host, conn, |game| game.dismount_mount());
                        }
                    }
                }
                self.lan = Some(host);
            }
        }

        /// Spawns server mods asked for in the level in place; those of a level that isn't
        /// in place wait for it, those of a dimension the server hasn't are dropped.
        fn apply_mod_spawns(&mut self) {
            if self.mods.mob_spawns.is_empty() {
                return;
            }
            let here = self.dim.id();
            let parked: Vec<&str> = self.levels.parked_dims().iter().map(|d| d.id()).collect();
            for s in std::mem::take(&mut self.mods.mob_spawns) {
                if s.dimension != here {
                    if parked.contains(&s.dimension.as_str()) {
                        self.mods.mob_spawns.push(s);
                    }
                    continue;
                }
                let Some(id) = self.spawn_mob(&s.kind, s.at, true) else {
                    log::debug!("Horizon: a server mod's {} did not spawn", s.kind);
                    continue;
                };
                if let Some(m) = self.mobs.iter_mut().find(|m| m.id == id) {
                    (m.yaw, m.body_yaw, m.head_yaw) = (s.yaw, s.yaw, s.yaw);
                    m.orders.data.extend(s.data);
                }
            }
        }

        fn apply_mod_order(&mut self, i: usize, order: EntityOrder) {
            let chosen_player = if let EntityOrder::Target(EntityTarget::Player(id)) = &order {
                if !self.server_players(None).iter().any(|p| p.id == *id) {
                    return;
                }
                let Ok(uuid) = u128::from_str_radix(&id.replace('-', ""), 16) else {
                    return;
                };
                Some(horizon_client::lan::playerdata::uuid_ints(uuid))
            } else {
                None
            };
            let m = &mut self.mobs[i];
            match order {
                EntityOrder::WalkTo(w) => m.orders.walk = Some(([w.to.x, w.to.y, w.to.z], w.speed)),
                EntityOrder::Halt => (m.orders.walk, m.orders.look) = (None, None),
                EntityOrder::LookAt(p) => m.orders.look = Some([p.x, p.y, p.z]),
                EntityOrder::Push(p) => {
                    m.velocity = Vec3::new(p.x, p.y, p.z);
                    m.needs_sync = true;
                }
                EntityOrder::Gravity(on) => m.no_gravity = !on,
                EntityOrder::Mount(seat) => {
                    m.orders.seat = Some((seat.height, seat.forward));
                    let id = m.id;
                    self.mods.seatings.push((id, Some(seat.player)));
                }
                EntityOrder::Dismount => {
                    let id = m.id;
                    self.mods.seatings.push((id, None));
                }
                EntityOrder::Texture(name) => m.orders.texture = name.map(std::sync::Arc::from),
                EntityOrder::Sound(sound) => {
                    let at = [m.position.x, m.position.y, m.position.z];
                    self.mod_play_sound(at, &sound);
                }
                EntityOrder::Particles(p) => self.mod_particles(&p),
                EntityOrder::Animate(name) => {
                    let age = m.age;
                    m.orders.animation = name.map(|n| (std::sync::Arc::from(n), age));
                }
                EntityOrder::HurtArea(area) => {
                    let id = m.id;
                    self.mod_hurt_area(id, &area);
                }
                // Entity.discard: gone, no death, no drops.
                EntityOrder::Discard => m.removed = true,
                EntityOrder::Target(t) => {
                    let target = match t {
                        EntityTarget::None => None,
                        EntityTarget::Mob(id) => Some(MobWho::Mob(id)),
                        EntityTarget::NearestPlayer | EntityTarget::Player(_) => {
                            Some(MobWho::Player)
                        }
                    };
                    if self.change_mob_target(i, target, chosen_player) {
                        self.mobs[i].orders.target_player = chosen_player;
                    }
                }
                EntityOrder::Attribute(a) => {
                    horizon_client::mobs::orders::attribute(m, &a.name, a.value)
                }
                EntityOrder::Heal(amount) => crate::game::server_world_events::damage_call(
                    &mut self.mods,
                    self.dim.id(),
                    self.ticks,
                    || m.heal(amount),
                ),
                EntityOrder::Effect(effect) => {
                    if let Some(id) = super::super::potions::mob_effect_id(&effect.id) {
                        if effect.seconds == 0 {
                            crate::game::server_world_events::damage_call(
                                &mut self.mods,
                                self.dim.id(),
                                self.ticks,
                                || m.remove_effects(Some(id)),
                            );
                        } else {
                            let ticks =
                                effect.seconds.saturating_mul(20).min(i32::MAX as u32) as i32;
                            crate::game::server_world_events::damage_call(
                                &mut self.mods,
                                self.dim.id(),
                                self.ticks,
                                || m.add_effect(id, ticks, i32::from(effect.amplifier)),
                            );
                        }
                        m.needs_sync = true;
                    }
                }
                EntityOrder::Scale(s) => {
                    use horizon_client::mobs::finalize::{Attr, set_base};
                    set_base(m, Attr::Scale, f64::from(s));
                }
                EntityOrder::SetData(entries) => {
                    for (key, value) in entries {
                        match value {
                            Some(v) => {
                                let full = m.orders.data.len() >= DATA_ENTRIES;
                                if !full || m.orders.data.contains_key(&key) {
                                    m.orders.data.insert(key, v);
                                }
                            }
                            None => {
                                m.orders.data.remove(&key);
                            }
                        }
                    }
                }
            }
        }

        fn mod_play_sound(&mut self, at: [f64; 3], sound: &horizon_mods::EntitySound) {
            if let Some(host) = &self.lan {
                let source = horizon_client::settings::sound_source(&sound.name) as i32;
                host.hub
                    .sound(&sound.name, at, sound.volume, sound.pitch, source, None);
            }
            if self.options.execution_role.is_client()
                && self.remote.is_none()
                && self.player.as_ref().is_some_and(|p| {
                    let d = [
                        p.position.x - at[0],
                        p.position.y - at[1],
                        p.position.z - at[2],
                    ];
                    d.iter().map(|d| d * d).sum::<f64>()
                        <= (f64::from(sound.volume.max(1.0)) * 16.0).powi(2)
                })
            {
                self.audio
                    .play_unshared(&sound.name, Some(at), sound.volume, sound.pitch);
            }
        }

        fn mod_particles(&mut self, p: &horizon_mods::EntityParticles) {
            use horizon_client::particles::{ParticleOptions, ParticleType};
            let Some((_, resources)) = &self.mods.entity_resources else {
                return;
            };
            let Some(&id) = resources.particles.get(&p.name) else {
                return;
            };
            let at = [p.at.x, p.at.y, p.at.z];
            let delta = [p.delta.x, p.delta.y, p.delta.z];
            self.lan_particle_packet(&play::LevelParticles {
                particle: horizon_protocol::entity_data::Particle { id, data: None },
                override_limiter: false,
                always_show: false,
                pos: at,
                dist: delta.map(|d| d as f32),
                max_speed: [p.speed; 3],
                count: p.count as i32,
                randomization: 0,
            });
            if self.options.execution_role.is_client()
                && self.remote.is_none()
                && self.player.as_ref().is_some_and(|p| {
                    let pos = [p.position.x, p.position.y, p.position.z];
                    (0..3)
                        .map(|k| (pos[k].floor() + 0.5 - at[k]).powi(2))
                        .sum::<f64>()
                        < 32.0 * 32.0
                })
                && let Some(ty) = ParticleType::from_name(&p.name)
            {
                self.particles.send_particles(
                    &ParticleOptions::simple(ty),
                    at,
                    delta,
                    f64::from(p.speed),
                    p.count,
                );
            }
        }

        /// `hurt-area`: every living thing in the ball but the mob takes the amount as the
        /// mob's attack (`mob_attack`), then burns: mobs of the level, the player and the
        /// level's other players.
        fn mod_hurt_area(&mut self, source: u32, area: &EntityArea) {
            self.mod_strike_from(
                source,
                &horizon_mods::StrikeHit {
                    center: area.center,
                    radius: area.radius,
                    amount: area.amount,
                    fire: area.fire,
                    skip_kinds: vec![],
                    knockback: 0.0,
                    credit_player: None,
                },
                [area.center.x, area.center.y, area.center.z],
            );
        }

        fn mod_strike(&mut self, source: u32, area: &horizon_mods::StrikeHit) {
            let Some(source_pos) = self
                .mobs
                .iter()
                .find(|m| m.id == source)
                .map(|m| [m.position.x, m.position.y, m.position.z])
            else {
                return;
            };
            self.mod_strike_from(source, area, source_pos);
        }
        fn mod_strike_from(
            &mut self,
            source: u32,
            area: &horizon_mods::StrikeHit,
            source_pos: [f64; 3],
        ) {
            // A queued player credit is never silently changed into a mob attack.
            let credit = area.credit_player.as_deref();
            if credit.is_some_and(|id| !self.server_players(None).iter().any(|p| p.id == id)) {
                return;
            }
            let killer = credit.and_then(|id| {
                self.lan
                    .as_ref()?
                    .hub
                    .guests
                    .iter()
                    .find(|g| uuid_string(g.uuid) == id)
                    .map(|g| g.conn)
            });
            let center = [area.center.x, area.center.y, area.center.z];
            let reaches = |feet, half, height| {
                horizon_client::mobs::orders::area_reaches(center, area.radius, feet, half, height)
            };
            let (amount, fire) = (area.amount, area.fire as i32 * 20);
            let attack = Damage {
                kind: if credit.is_some() {
                    DamageKind::PlayerAttack
                } else {
                    DamageKind::MobAttack
                },
                attacker: Some(if credit.is_some() {
                    MobWho::Player
                } else {
                    MobWho::Mob(source)
                }),
                attacker_species: self.mobs.iter().find(|m| m.id == source).map(Mob::species),
                from: Some(source_pos),
            };

            let mut mobs = std::mem::take(&mut self.mobs);
            for m in mobs.iter_mut().filter(|m| {
                m.alive() && !m.removed && m.id != source && !area.skip_kinds.contains(&m.kind.id)
            }) {
                let (w, h, _) = m.dims();
                if !reaches([m.position.x, m.position.y, m.position.z], w / 2.0, h) {
                    continue;
                }
                if amount > 0.0 {
                    let landed = crate::game::server_world_events::damage_call(
                        &mut self.mods,
                        self.dim.id(),
                        self.ticks,
                        || m.damage(amount, attack),
                    );
                    if landed && credit.is_some() {
                        self.last_hurt_by_player.insert(m.id, killer);
                        if let Some(player) = credit {
                            m.credit_mod_hurts(player);
                        }
                    }
                }
                if area.knockback > 0.0 {
                    crate::game::server_world_events::damage_call(
                        &mut self.mods,
                        self.dim.id(),
                        self.ticks,
                        || {
                            m.knockback(
                                f64::from(area.knockback),
                                source_pos[0] - m.position.x,
                                source_pos[2] - m.position.z,
                                &attack,
                            )
                        },
                    );
                    m.needs_sync = true;
                }
                if fire > 0 {
                    m.ignite_for_ticks(fire);
                }
            }
            self.mobs = mobs;
            let hurt = |g: &mut Self| {
                let id = g
                    .lan_acting_uuid
                    .map_or_else(|| g.player_uuid_string(), uuid_string);
                if credit == Some(id.as_str())
                    || area.skip_kinds.iter().any(|k| k == "minecraft:player")
                {
                    return;
                }
                let Some(p) = g.player.as_ref().map(|p| p.position) else {
                    return;
                };
                if !reaches([p.x, p.y, p.z], 0.3, 1.8) {
                    return;
                }
                if amount > 0.0 {
                    g.hurt_player_from(
                        amount,
                        Some(source_pos),
                        if credit.is_some() {
                            "minecraft:player_attack"
                        } else {
                            "minecraft:mob_attack"
                        },
                        Some(if credit.is_some() { None } else { Some(source) }),
                    );
                }
                if area.knockback > 0.0 {
                    g.knock_back_player(
                        f64::from(area.knockback),
                        source_pos[0] - p.x,
                        source_pos[2] - p.z,
                        horizon_client::health::HurtSource {
                            damage_type: "minecraft:mob_attack",
                            causing: source as i32,
                            direct: source as i32,
                        },
                    );
                    if let Some(p) = g.player.as_mut() {
                        p.health.sync_velocity = true;
                    }
                }
                if fire > 0
                    && let Some(p) = g.player.as_mut()
                    && let Err(e) = p.ignite_for_ticks(fire)
                {
                    log::debug!("Horizon: a server mod's fire: {e}");
                }
            };
            if self.options.execution_role.is_client() && self.remote.is_none() {
                hurt(self);
            }
            self.each_guest_hit(hurt);
        }

        /// Makes the blocks server mods set in the level in place, in order,
        /// as `/setblock` does. Those of other dimensions wait for their level.
        pub(in crate::game) fn apply_mod_block_writes(&mut self) {
            self.apply_mod_block_changes();
            self.apply_mod_loot_tables();
            self.apply_mod_world_operations(None);
        }

        /// Apply containers and templates only once their dimension is in place.
        fn apply_mod_world_operations(&mut self, mut host: Option<&mut LanHost>) {
            if self.mods.world_operations.is_empty() {
                return;
            }
            let dim = self.dim.id();
            let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.mods.world_operations)
                .into_iter()
                .partition(|op| match op {
                    Output::GiveItemWithData { .. } => true,
                    Output::GiveItemWithComponents { .. } => true,
                    Output::StorageDataWrite(plan) => match &plan.location {
                        horizon_mods::StorageLocation::Container { dimension, .. } => {
                            dimension == dim
                        }
                        _ => true,
                    },
                    Output::StorageMove(plan) => {
                        [&plan.from, &plan.to].iter().all(|loc| match loc {
                            horizon_mods::StorageLocation::Container { dimension, .. } => {
                                dimension == dim
                            }
                            _ => true,
                        })
                    }
                    Output::BlockDataWrite(plan) => plan.dimension == dim,
                    Output::BlockEntityWrite(plan) => plan.dimension == dim,
                    Output::MachineStackWrite(plan) => plan.dimension == dim,
                    Output::ContainerUpgrade(plan) => plan.dimension == dim,
                    Output::ItemTransfer(plan) => plan.dimension == dim,
                    Output::TransferGroup(legs) => legs.iter().all(|p| p.dimension == dim),
                    Output::EnergyChange(plan) => plan.dimension == dim,
                    Output::FluidChange(plan) => plan.from.0 == dim,
                    Output::BreakProgress { dimension, .. }
                    | Output::SetContainer { dimension, .. }
                    | Output::PlaceStructure { dimension, .. }
                    | Output::SetSpawner { dimension, .. }
                    | Output::PlaySound { dimension, .. }
                    | Output::SpawnItemWithData { dimension, .. }
                    | Output::SpawnItem { dimension, .. }
                    | Output::SpawnParticles { dimension, .. }
                    | Output::Explode { dimension, .. }
                    | Output::MakeBlockFall { dimension, .. }
                    | Output::BreakBlocksAs { dimension, .. } => dimension == dim,
                    _ => false,
                });
            self.mods.world_operations = later;
            for op in now {
                let result = match op {
                    Output::BreakBlocksAs {
                        mod_id,
                        player,
                        blocks,
                        options,
                        ..
                    } => {
                        self.apply_mod_breaks(
                            host.as_deref_mut(),
                            &mod_id,
                            &player,
                            blocks,
                            options,
                        );
                        Ok(())
                    }
                    Output::SpawnItem {
                        at, item, count, ..
                    } => {
                        self.spawn_item(
                            horizon_client::items::ItemStack::new(&item, count),
                            [at.x, at.y, at.z],
                            [0.0, 0.1, 0.0],
                            10,
                        );
                        Ok(())
                    }
                    Output::GiveItemWithData {
                        player,
                        item,
                        count,
                        mod_id,
                        data,
                    } => self.apply_mod_give_data(
                        &player,
                        &item,
                        count,
                        &mod_id,
                        data.as_deref(),
                        host.as_deref_mut(),
                    ),
                    Output::SpawnItemWithData {
                        at,
                        item,
                        count,
                        mod_id,
                        data,
                        ..
                    } => {
                        let mut stack = horizon_client::items::ItemStack::new(&item, count);
                        match stack.set_mod_data(&mod_id, data.as_deref()) {
                            Ok(()) => {
                                self.spawn_item(stack, [at.x, at.y, at.z], [0.0, 0.1, 0.0], 10);
                                Ok(())
                            }
                            Err(error) => Err(error),
                        }
                    }
                    Output::GiveItemWithComponents { player, stack } => {
                        self.apply_mod_give_components(&player, stack, host.as_deref_mut())
                    }
                    Output::StorageDataWrite(plan) => {
                        self.apply_mod_stack_data(plan, host.as_deref_mut())
                    }
                    Output::PlaySound { at, sound, .. } => {
                        self.mod_play_sound([at.x, at.y, at.z], &sound);
                        Ok(())
                    }
                    Output::StorageMove(plan) => {
                        self.apply_mod_storage_move(plan, host.as_deref_mut())
                    }
                    Output::BlockDataWrite(plan) => self.apply_mod_block_data(plan),
                    Output::BlockEntityWrite(plan) => self.apply_mod_block_entity(plan),
                    Output::TransferGroup(legs) => {
                        let result = self.move_item_group(&legs);
                        if result.is_ok()
                            && let Some(host) = host.as_deref_mut().or(self.lan.as_mut())
                        {
                            host.hub.sync_containers(&self.world);
                        }
                        result
                    }
                    Output::ItemTransfer(plan) => {
                        self.apply_mod_item_transfer(plan, host.as_deref_mut())
                    }
                    Output::ContainerUpgrade(plan) => {
                        self.apply_mod_container_upgrade(&plan, host.as_deref_mut())
                    }
                    Output::MachineStackWrite(plan) => {
                        self.apply_mod_machine_stacks(plan, host.as_deref_mut())
                    }
                    Output::EnergyChange(plan) => self.apply_mod_energy(plan),
                    Output::FluidChange(plan) => self.apply_mod_fluid(plan),
                    Output::NetMessage(message) => {
                        self.mods.mods.receive_net(message);
                        Ok(())
                    }
                    Output::BreakProgress {
                        mod_id, pos, stage, ..
                    } => {
                        let next = -1_000_000_000 - self.mods.crack_ids.len() as i32;
                        let id = *self.mods.crack_ids.entry(mod_id).or_insert(next);
                        self.native_set_break_progress(id, [pos.0, pos.1, pos.2], stage);
                        Ok(())
                    }
                    Output::SetContainer { pos, slots, .. } => self.apply_mod_container(pos, slots),
                    Output::PlaceStructure {
                        id,
                        pos,
                        rotation,
                        mirror,
                        ..
                    } => self.place_mod_template(&id, [pos.0, pos.1, pos.2], rotation, mirror),
                    Output::SetSpawner { pos, entity, .. } => {
                        self.apply_mod_spawner([pos.0, pos.1, pos.2], &entity)
                    }
                    Output::SpawnParticles { particles, .. } => {
                        self.apply_mod_particles(&particles);
                        Ok(())
                    }
                    Output::Explode {
                        dimension,
                        center,
                        radius,
                        fire,
                        blast,
                    } => {
                        self.apply_mod_explode(&dimension, center, radius, fire, blast);
                        Ok(())
                    }
                    Output::MakeBlockFall {
                        dimension,
                        pos,
                        expected,
                        velocity,
                        hurts,
                    } => {
                        self.apply_mod_block_fall(&dimension, pos, &expected, velocity, hurts);
                        Ok(())
                    }
                    _ => unreachable!(),
                };
                if let Err(error) = result {
                    log::warn!("Horizon: server mod world operation: {error}");
                }
            }
            if let Some(host) = host.or(self.lan.as_mut()) {
                host.hub.sync_containers(&self.world);
            }
        }

        /// `world.set-loot-table`, after the tick's blocks: the container rolls the table as a
        /// generated or `/setblock {LootTable:...}` one does (`take_loot_table`).
        fn apply_mod_loot_tables(&mut self) {
            if self.mods.loot_writes.is_empty() {
                return;
            }
            let dim = self.dim.id().to_owned();
            let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.mods.loot_writes)
                .into_iter()
                .partition(|(d, _, _)| *d == dim);
            self.mods.loot_writes = later;
            for (_, key, table) in now {
                let Some(mut entity) = self.world.block_entities.remove(&key) else {
                    continue;
                };
                if let horizon_client::containers::BlockEntity::Chest(slots) = &mut entity {
                    slots.iter_mut().for_each(|s| *s = None);
                }
                let tag = horizon_world::nbt::Tag::compound([(
                    "LootTable",
                    horizon_world::nbt::Tag::String(table.as_str().into()),
                )]);
                self.take_loot_table(key, &tag, &mut entity);
                self.world.block_entities.insert(key, entity);
                self.world.modified.insert((key.0 >> 4, key.2 >> 4));
            }
        }

        fn apply_mod_block_changes(&mut self) {
            if self.mods.block_writes.is_empty() {
                return;
            }
            let dim = self.dim.id();
            let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.mods.block_writes)
                .into_iter()
                .partition(|(d, _)| d == dim);
            self.mods.block_writes = later;
            let registry = self.pack.assets.registry;
            for (_, b) in now {
                let state = match crate::game::render_control::parse_state(registry, &b.state) {
                    Ok(state) => state,
                    Err(e) => {
                        log::warn!("Horizon: a server mod set {}: {e}", b.state);
                        continue;
                    }
                };
                if let Err(e) = self.place_state([b.x, b.y, b.z], state, false) {
                    log::debug!(
                        "Horizon: a server mod's block at {} {} {}: {e:?}",
                        b.x,
                        b.y,
                        b.z
                    );
                }
            }
        }

        /// A player's right click on a mob: a content mod's, for capability `entities`.
        pub(in crate::game) fn mod_mob_interacted(&mut self, index: usize, item: Option<String>) {
            let m = &self.mobs[index];
            if !self.hears_players()
                || !self.mods.entities
                || m.kind.id.starts_with("minecraft:")
                || self.mods.interactions.len() >= MAX_INTERACTIONS
            {
                return;
            }
            let player = self
                .lan_acting_uuid
                .map_or_else(|| self.player_uuid_string(), uuid_string);
            self.mods
                .interactions
                .push(horizon_mods::EntityInteraction {
                    player,
                    mob: m.id,
                    kind: m.kind.id.clone(),
                    item,
                    sneaking: self.keys.contains(&winit::keyboard::KeyCode::ShiftLeft),
                    hand: match self.hand {
                        horizon_client::first_person::Hand::Main => "main_hand",
                        horizon_client::first_person::Hand::Off => "off_hand",
                    }
                    .into(),
                });
        }

        fn take_mod_interactions(&mut self) -> std::sync::Arc<[horizon_mods::EntityInteraction]> {
            std::mem::take(&mut self.mods.interactions).into()
        }

        /// A player broke (or placed) `state` at `pos`: the player acting now.
        pub(in crate::game) fn mod_block_event(
            &mut self,
            pos: [i32; 3],
            state: BlockStateId,
            placed: bool,
        ) {
            if !self.hears_players() {
                return;
            }
            let who = self.lan_acting.map_or(Who::Local, Who::Conn);
            let state = self.state_string(state);
            self.mods.events.push(ModEvent::Block {
                who,
                pos,
                state,
                placed,
                exclude: self.mods.break_caller.clone(),
            });
        }

        /// A chat message a player sent.
        pub(in crate::game) fn mod_player_chat(&mut self, who: Who, text: &str) {
            if self.hears_players() {
                self.mods.events.push(ModEvent::Chat(who, text.to_owned()));
            }
        }

        /// `/line` typed by the window's own player in-frame: true when a
        /// server mod owns it.
        pub(in crate::game) fn local_server_mod_command(&mut self, line: &str) -> bool {
            self.local_server_mod_command_mode(line, false)
        }
        pub(in crate::game) fn local_server_mod_command_quiet(
            &mut self,
            mod_id: Option<&str>,
            line: &str,
        ) -> bool {
            #[cfg(feature = "mods")]
            // API 65: the line is a mod's own dispatch; a cancel or reply
            // drops it quietly.
            if !matches!(
                self.mod_command_dispatch(None, None, mod_id, false, line),
                horizon_mods::DispatchDecision::Allow
            ) {
                return false;
            }
            self.local_server_mod_command_mode(line, true)
        }
        fn local_server_mod_command_mode(&mut self, line: &str, quiet: bool) -> bool {
            if quiet && !self.mod_quiet_registered(line) {
                return false;
            }
            if !self.hears_players() {
                return false;
            }
            let players = self.server_players(None);
            let Some(me) = players.first().cloned() else {
                return false;
            };
            let snapshot = self.server_snapshot(players, None);
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(None);
            self.lend_mod_inventories(None);
            let owned = self.with_machine_mods(None, |mods| {
                if quiet {
                    mods.server_command_quiet(&me, line)
                } else {
                    mods.server_command(&me, line)
                }
            });
            self.return_world();
            self.return_mod_inventories(None);
            self.show_mod_output();
            self.apply_mod_block_writes();
            self.apply_mod_orders();
            owned
        }

        /// `/line` typed by a connection's player: true when a server mod
        /// owns it, whatever the player's permission level.
        pub(in crate::game) fn guest_server_mod_command(
            &mut self,
            host: &mut LanHost,
            conn: u32,
            line: &str,
        ) -> bool {
            self.guest_server_mod_command_mode(host, conn, line, false)
        }
        pub(in crate::game) fn guest_server_mod_command_quiet(
            &mut self,
            host: &mut LanHost,
            conn: u32,
            line: &str,
        ) -> bool {
            self.guest_server_mod_command_mode(host, conn, line, true)
        }
        fn mod_quiet_registered(&self, line: &str) -> bool {
            let name = line.split(' ').next().unwrap_or_default();
            !super::super::mods::vanilla_command(name)
                && self.mods.mods.server_commands().any(|c| c.name == name)
        }
        fn guest_server_mod_command_mode(
            &mut self,
            host: &mut LanHost,
            conn: u32,
            line: &str,
            quiet: bool,
        ) -> bool {
            if quiet && !self.mod_quiet_registered(line) {
                return false;
            }
            if !self.hears_players() {
                return false;
            }
            let Some(g) = host.hub.guest(conn) else {
                return false;
            };
            let id = uuid_string(g.uuid);
            if quiet {
                let (uuid, name) = (g.uuid, g.name.clone());
                if matches!(
                    self.mod_command_executing(Some(host), Some(uuid), line),
                    horizon_mods::CommandDecision::Veto(_)
                ) {
                    return false;
                }
                let mut canceled = false;
                self.native_player_command(uuid, &name, line, &mut canceled, &mut Vec::new());
                if canceled {
                    return false;
                }
            }
            let players = self.server_players(Some(host));
            let Some(me) = players.iter().find(|p| p.id == id).cloned() else {
                return false;
            };
            let mut snapshot = self.server_snapshot(players, Some(host));
            snapshot.channel_peers = self.wasm_channel_peers(Some(host));
            self.mods.mods.set_snapshot(snapshot);
            self.lend_world(Some(host));
            self.lend_mod_inventories(Some(host));
            let owned = self.with_machine_mods(Some(host), |mods| {
                if quiet {
                    mods.server_command_quiet(&me, line)
                } else {
                    mods.server_command(&me, line)
                }
            });
            self.return_world();
            self.return_mod_inventories(Some(host));
            if !owned {
                return false;
            }
            self.route_mod_output(Some(host));
            self.apply_mod_block_changes();
            self.apply_mod_loot_tables();
            self.apply_mod_world_operations(Some(host));
            host.hub.sync_containers(&self.world);
            // Orders wait for the level's next tick: an area's hurt reaches the players through
            // the hub, which is out of `self.lan` until this returns.
            true
        }

        /// Sends a server mod's line to the player with this id: the
        /// window's own chat for the local player, a system message for a
        /// connection's. `host` is the hub when it is out of `self.lan`.
        pub(in crate::game) fn tell_server_player(
            &mut self,
            host: Option<&mut LanHost>,
            id: &str,
            line: Text,
        ) {
            let local = self.options.execution_role.is_client()
                && self.remote.is_none()
                && self.player.is_some();
            if local && self.player_uuid_string() == id {
                self.add_mod_chat_line(line);
                return;
            }
            let Some(host) = host.or(self.lan.as_mut()) else {
                return;
            };
            let to = host
                .hub
                .guests
                .iter()
                .find(|g| g.placed && uuid_string(g.uuid) == id);
            if let Some(conn) = to.map(|g| g.conn) {
                host.hub.send_to(
                    conn,
                    &C::SystemChat(play::SystemChat {
                        content: component_nbt(&line.component()),
                        overlay: false,
                    }),
                );
            }
        }

        /// Routes a server mod's output: `Tell` and `Reply` to their player,
        /// `Broadcast` to everyone and the log.
        pub(in crate::game) fn route_server_output(
            &mut self,
            mut host: Option<&mut LanHost>,
            output: Output,
        ) {
            let named = |name: &str, text: String| {
                let mut line = Text::literal(format!("[{name}] ")).with_color(text::GRAY);
                line.push(Text::literal(text));
                line
            };
            match output {
                Output::Tell { name, player, text } => {
                    self.tell_server_player(host, &player, named(&name, text));
                }
                Output::TellRich { name, player, text } => {
                    let mut line = Text::literal(format!("[{name}] ")).with_color(text::GRAY);
                    line.push(text);
                    self.tell_server_player(host, &player, line);
                }
                Output::Reply {
                    player,
                    text,
                    error,
                } => {
                    let line = Text::literal(text);
                    let line = if error {
                        line.with_color(text::RED)
                    } else {
                        line
                    };
                    self.tell_server_player(host, &player, line);
                }
                Output::Broadcast { name, text } => {
                    let plain = format!("[{name}] {text}");
                    if self.options.execution_role
                        == super::super::execution_role::ExecutionRole::DedicatedServer
                    {
                        super::super::dedicated::log("INFO", &plain);
                    } else {
                        log::info!("{plain}");
                    }
                    for p in self.server_players(host.as_deref()) {
                        let line = named(&name, text.clone());
                        self.tell_server_player(host.as_deref_mut(), &p.id, line);
                    }
                }
                Output::PlayerHeal { player, amount } => {
                    self.with_mod_player(host, &player, |g| {
                        g.apply_effect_action(horizon_client::effects::EffectAction::Heal(amount))
                    });
                }
                Output::DamageItem {
                    player,
                    hand,
                    amount,
                } => {
                    self.apply_mod_damage_item(host, &player, &hand, amount);
                }
                Output::PlayerKnockback {
                    player,
                    strength,
                    dx,
                    dz,
                } => {
                    self.with_mod_player(host, &player, |g| {
                        g.knock_back_player(
                            f64::from(strength),
                            -dx,
                            -dz,
                            horizon_client::health::HurtSource {
                                damage_type: "minecraft:generic",
                                causing: 0,
                                direct: 0,
                            },
                        );
                        if let Some(p) = g.player.as_mut() {
                            p.health.sync_velocity = true;
                        }
                    });
                }
                Output::PlayerTeleport { player, target } => {
                    self.with_mod_player(host, &player, |g| {
                        // Use TeleportCommand itself: it owns same-level placement and
                        // the cross-level ServerPlayer transfer queue. An explicit decimal
                        // prevents Vec3Argument from centering integer x/z coordinates.
                        let number = |v: f64| {
                            let mut text = v.to_string();
                            if !text.contains('.') {
                                text.push_str(".0");
                            }
                            text
                        };
                        let at = &target.at;
                        let mut line =
                            format!("tp @s {} {} {}", number(at.x), number(at.y), number(at.z));
                        if target.yaw.is_some() || target.pitch.is_some() {
                            let angle = |v: Option<f32>| {
                                v.map_or_else(|| "~".into(), |v| number(f64::from(v)))
                            };
                            line.push_str(&format!(
                                " {} {}",
                                angle(target.yaw),
                                angle(target.pitch)
                            ));
                        }
                        let source = super::super::commands::execute::Source {
                            silent: true,
                            rot: [g.yaw, g.pitch],
                            level: Some(super::super::Dim::from_id(&target.dimension)),
                            ..g.player_source()
                        };
                        // Capability players authorizes this operation independently of
                        // the destination player's command permissions. Restore the caller's
                        // command state, including when called inside a mod command hook.
                        let permission = g.ui.registries.permission;
                        g.ui.registries.permission = 4;
                        let exec = std::mem::take(&mut g.exec);
                        let result = g.execute_line(&line, source);
                        g.exec = exec;
                        g.ui.registries.permission = permission;
                        if let Err(error) = result {
                            log::warn!("server mod teleport: {error:?}");
                        }
                    });
                }
                Output::PlayerPush { player, velocity } => {
                    self.with_mod_player(host, &player, |g| {
                        if let Some(p) = g.player.as_mut() {
                            p.velocity = Vec3::new(
                                p.velocity.x + velocity.x,
                                p.velocity.y + velocity.y,
                                p.velocity.z + velocity.z,
                            );
                            p.health.sync_velocity = true;
                        }
                    });
                }
                Output::PlayerVelocity { player, velocity } => {
                    self.with_mod_player(host, &player, |g| {
                        if let Some(p) = g.player.as_mut() {
                            p.velocity = Vec3::new(velocity.x, velocity.y, velocity.z);
                            p.health.sync_velocity = true;
                        }
                    });
                }
                op @ (Output::Strike { .. }
                | Output::Tame { .. }
                | Output::MobEffect { .. }
                | Output::MobPush { .. }
                | Output::AttributeModifier { .. }) => {
                    if self.mods.entity_operations.len() < MAX_QUEUED_ORDERS {
                        self.mods.entity_operations.push(op);
                    }
                }
                Output::PlayerEffect { player, effect } => {
                    self.apply_mod_player_effect(host, &player, effect);
                }
                Output::PlayerSetHealth { player, health } => {
                    self.apply_mod_set_health(host, &player, health);
                }
                Output::PlayerHurt {
                    player,
                    amount,
                    damage_type,
                } => {
                    self.apply_mod_hurt(host, &player, amount, &damage_type);
                }
                Output::PlayerSetFood {
                    player,
                    food,
                    saturation,
                } => {
                    self.apply_mod_set_food(host, &player, food, saturation);
                }
                Output::PlayerGiveExperience { player, points } => {
                    self.apply_mod_give_experience(host, &player, points);
                }
                Output::PlayerGiveLevels { player, levels } => {
                    self.apply_mod_give_levels(host, &player, levels);
                }
                Output::PlayerClearEffects { player, ids } => {
                    self.apply_mod_clear_effects(host, &player, ids);
                }
                Output::PlaySoundTo { player, sound } => {
                    self.apply_mod_sound_to(host, &player, &sound);
                }
                Output::NetMessage(message) => {
                    self.mods.mods.receive_net(message);
                }
                operation @ (Output::BlockDataWrite(_)
                | Output::BlockEntityWrite(_)
                | Output::MachineStackWrite(_)
                | Output::ContainerUpgrade(_)
                | Output::ItemTransfer(_)
                | Output::TransferGroup(_)
                | Output::EnergyChange(_)
                | Output::FluidChange(_)
                | Output::BreakProgress { .. }
                | Output::GiveItemWithData { .. }
                | Output::GiveItemWithComponents { .. }
                | Output::StorageDataWrite(_)
                | Output::SpawnItemWithData { .. }
                | Output::StorageMove(_)
                | Output::BreakBlocksAs { .. }
                | Output::SetContainer { .. }
                | Output::PlaceStructure { .. }
                | Output::SetSpawner { .. }
                | Output::PlaySound { .. }
                | Output::SpawnParticles { .. }
                | Output::Explode { .. }
                | Output::MakeBlockFall { .. }
                | Output::SpawnItem { .. }) => {
                    if self.mods.world_operations.len() < MAX_QUEUED_WRITES {
                        self.mods.world_operations.push(operation);
                    }
                }
                Output::Bag(op) => self.queue_bag_op(op),
                Output::Menu(operation) => {
                    self.apply_wasm_menu(host, operation);
                }
                Output::SetLootTable {
                    dimension,
                    pos,
                    table,
                } => {
                    if self.mods.loot_writes.len() < MAX_QUEUED_WRITES {
                        self.mods.loot_writes.push((dimension, pos, table));
                    }
                }
                Output::SetBlocks {
                    name,
                    dimension,
                    blocks,
                } => {
                    let queued = &mut self.mods.block_writes;
                    queued.extend(blocks.into_iter().map(|b| (dimension.clone(), b)));
                    if queued.len() > MAX_QUEUED_WRITES {
                        let over = queued.len() - MAX_QUEUED_WRITES;
                        queued.drain(..over);
                        log::warn!(
                            "Horizon: mod {name} set more blocks than wait for their level: {over} dropped"
                        );
                    }
                }
                Output::Spawn {
                    name,
                    kind,
                    dimension,
                    at,
                    yaw,
                    data,
                } => {
                    if self.mods.mob_spawns.len() >= MAX_QUEUED_SPAWNS {
                        log::warn!("Horizon: mod {name} spawned more than wait for their level");
                        return;
                    }
                    let spawn = ModSpawn {
                        dimension,
                        kind,
                        at,
                        yaw,
                        data,
                    };
                    self.mods.mob_spawns.push(spawn);
                }
                Output::Ride { rider, vehicle } => {
                    if self.mods.rides.len() < MAX_QUEUED_ORDERS {
                        self.mods.rides.push((rider, vehicle));
                    }
                }
                Output::Orders { name, orders } => {
                    let queued = &mut self.mods.mob_orders;
                    queued.extend(orders);
                    if queued.len() > MAX_QUEUED_ORDERS {
                        let over = queued.len() - MAX_QUEUED_ORDERS;
                        queued.drain(..over);
                        log::warn!(
                            "Horizon: mod {name} gave more orders than wait for their level: {over} dropped"
                        );
                    }
                }
                op @ (Output::HurtMobAs { .. }
                | Output::IgniteMob { .. }
                | Output::PlayerLightning { .. }
                | Output::PushItem { .. }) => self.apply_entity_control(host, op),
                Output::EntityClass { mod_id, class } => {
                    self.apply_mod_entity_class(&mod_id, &class);
                }
                Output::EntityClassRemoved { mod_id, name } => {
                    self.mods
                        .custom_mob_types
                        .remove(&format!("{mod_id}:{name}"));
                }
                Output::RegistryEditsChanged => {
                    self.apply_mod_registry_overlay();
                }
                Output::WearablesCleared { stacks, .. } => {
                    // A stopped wearables mod's stored stacks go back to
                    // their players; its slots and attributes are gone.
                    for (player, stack) in stacks {
                        if let Err(e) =
                            self.apply_mod_give_components(&player, stack, host.as_deref_mut())
                        {
                            log::warn!("Horizon: could not return a stopped mod's wearable: {e}");
                        }
                    }
                    self.mods.wearables_ui.clear();
                }
                _ => {}
            }
        }

        /// API 78: install a registered custom class as a cloned template mob
        /// type under `<mod id>:<name>`, with the class's size and stats.
        fn apply_mod_entity_class(&mut self, mod_id: &str, class: &horizon_mods::EntityClass) {
            let template = self
                .res
                .mob_types()
                .get(&class.template)
                .or_else(|| self.mods.custom_mob_types.get(&class.template))
                .cloned();
            let Some(mut t) = template.map(|t| (*t).clone()) else {
                log::warn!(
                    "Horizon: mod {mod_id}'s class {} uses unknown template {}",
                    class.name,
                    class.template
                );
                return;
            };
            t.id = format!("{mod_id}:{}", class.name);
            t.width = class.width;
            t.height = class.height;
            t.eye_height = class.eye_height;
            t.category = class.category.clone();
            t.flags.fire_immune = class.fire_immune;
            t.max_health = class.max_health as f32;
            t.speed = class.movement_speed;
            t.attack_damage = class.attack_damage as f32;
            t.follow_range = class.follow_range;
            let attrs = std::sync::Arc::make_mut(&mut t.attributes);
            attrs.insert("minecraft:max_health".into(), class.max_health);
            attrs.insert("minecraft:movement_speed".into(), class.movement_speed);
            attrs.insert("minecraft:attack_damage".into(), class.attack_damage);
            attrs.insert("minecraft:follow_range".into(), class.follow_range);
            self.mods
                .custom_mob_types
                .insert(t.id.clone(), std::sync::Arc::new(t));
        }

        pub(in crate::game) fn remove_mod_entity_classes(&mut self, mod_id: &str) {
            let prefix = format!("{mod_id}:");
            self.mods
                .custom_mob_types
                .retain(|kind, _| !kind.starts_with(&prefix));
        }
    }
}

#[cfg(feature = "mods")]
impl super::GameLevel<'_> {
    pub(in crate::game) fn observe_wasm_tick(
        &self,
        family: horizon_mods::BehaviourFamily,
        dimension: horizon_world::level::Dimension,
        pos: horizon_core::position::BlockPos,
        state: horizon_world::registry::BlockStateId,
        from: &str,
    ) {
        let Some(s) = self.registry.state(state) else {
            return;
        };
        let state_string = run::state_string(self.registry, state);
        if self.behaviour_mods.wants_behaviour(family, &s.name) {
            self.behaviour_mods.observe_behaviour_block(
                family,
                self.behaviour_tick,
                run::dimension_id(dimension),
                horizon_mods::BlockPos {
                    x: pos.x,
                    y: pos.y,
                    z: pos.z,
                },
                &state_string,
                from,
            );
        }
        let dimension = run::dimension_id(dimension).to_owned();
        let event = match family {
            horizon_mods::BehaviourFamily::Neighbour => horizon_mods::BlockTickEvent::Neighbour {
                dimension,
                x: pos.x,
                y: pos.y,
                z: pos.z,
                state: state_string,
                from: from.to_owned(),
            },
            horizon_mods::BehaviourFamily::Random => horizon_mods::BlockTickEvent::Random {
                dimension,
                x: pos.x,
                y: pos.y,
                z: pos.z,
                state: state_string,
            },
            _ => return,
        };
        if self
            .behaviour_mods
            .wants_server_block_tick(event.kind(), event.state())
        {
            self.behaviour_mods
                .observe_server_block_tick(self.behaviour_tick, event);
        }
    }
    pub(in crate::game) fn observe_wasm_scheduled_tick(
        &self,
        pos: horizon_core::position::BlockPos,
        state: horizon_world::registry::BlockStateId,
        due: i64,
    ) {
        let state = run::state_string(self.registry, state);
        if !self
            .behaviour_mods
            .wants_server_block_tick(horizon_mods::BlockTickKind::Scheduled, &state)
        {
            return;
        }
        self.behaviour_mods.observe_server_block_tick(
            self.behaviour_tick,
            horizon_mods::BlockTickEvent::Scheduled {
                dimension: run::dimension_id(self.dimension).to_owned(),
                x: pos.x,
                y: pos.y,
                z: pos.z,
                state,
                due: due.max(0) as u64,
            },
        );
    }
    pub(in crate::game) fn observe_wasm_ticked_tick(
        &self,
        pos: horizon_core::position::BlockPos,
        state: horizon_world::registry::BlockStateId,
        late: u32,
    ) {
        let state = run::state_string(self.registry, state);
        if !self
            .behaviour_mods
            .wants_server_block_tick(horizon_mods::BlockTickKind::Ticked, &state)
        {
            return;
        }
        self.behaviour_mods.observe_server_block_tick(
            self.behaviour_tick,
            horizon_mods::BlockTickEvent::Ticked {
                dimension: run::dimension_id(self.dimension).to_owned(),
                x: pos.x,
                y: pos.y,
                z: pos.z,
                state,
                late,
            },
        );
    }
}

#[cfg(feature = "mods")]
impl Game<'_> {
    pub(in crate::game) fn wasm_use_item_on(
        &mut self,
        stack: &horizon_client::items::ItemStack,
        pos: [i32; 3],
        face: [i32; 3],
        claimed: &mut bool,
    ) {
        if !*claimed {
            let state = crate::game::server_mods::run::state_string(
                self.pack.assets.registry,
                self.world.block(pos[0], pos[1], pos[2]),
            );
            let face_id = crate::game::server_mods::run::face_id(face);
            if self.server_use_before(&stack.item, Some((state.clone(), pos)), None, None, face_id)
            {
                *claimed = true;
                self.use_failed = true;
                self.mod_consume_followups();
                return;
            }
            *claimed = self.mod_behaviour(
                horizon_mods::BehaviourFamily::ItemOn,
                &stack.item,
                |mods, p| {
                    mods.item_used_on_block(
                        p,
                        &stack.item,
                        horizon_mods::BlockPos {
                            x: pos[0],
                            y: pos[1],
                            z: pos[2],
                        },
                        &state,
                        crate::game::server_mods::run::face_id(face),
                    )
                },
            );
            if *claimed {
                self.use_failed = true;
                self.mod_consume_followups();
            }
        }
    }
    pub(in crate::game) fn wasm_interact_entity(
        &mut self,
        entity: i32,
        stack: Option<&horizon_client::items::ItemStack>,
        claimed: &mut bool,
    ) {
        if !*claimed {
            let item = stack
                .map(|s| s.item.to_string())
                .unwrap_or_else(|| "minecraft:air".into());
            *claimed = self.server_use_before(&item, None, Some(entity), None, 0);
            if *claimed {
                self.use_failed = true;
                self.mod_consume_followups();
            }
        }
    }
    pub(in crate::game) fn mod_after_use_finished(
        &mut self,
        stack: &horizon_client::items::ItemStack,
        consumed: bool,
    ) {
        self.server_use_after_use(None, None, &stack.item, consumed);
    }
    pub(in crate::game) fn wasm_use_item(
        &mut self,
        stack: &horizon_client::items::ItemStack,
        claimed: &mut bool,
    ) {
        if !*claimed {
            if self.server_use_before(&stack.item, None, None, None, 0) {
                *claimed = true;
                self.use_failed = true;
                self.mod_consume_followups();
                return;
            }
            *claimed = self.mod_behaviour(
                horizon_mods::BehaviourFamily::ItemUse,
                &stack.item,
                |mods, p| mods.item_used(p, &stack.item),
            );
            if *claimed {
                self.use_failed = true;
                self.mod_consume_followups();
            }
        }
    }
    pub(in crate::game) fn wasm_item_use_finish(
        &mut self,
        stack: &horizon_client::items::ItemStack,
        entity: Option<i32>,
    ) {
        if entity.is_none() {
            self.mod_behaviour(
                horizon_mods::BehaviourFamily::ItemFinish,
                &stack.item,
                |mods, p| {
                    mods.item_use_finished(p, &stack.item);
                    false
                },
            );
        }
    }
    pub(in crate::game) fn wasm_destroy_block(
        &mut self,
        pos: [i32; 3],
        state: horizon_world::registry::BlockStateId,
        canceled: &mut bool,
    ) {
        if !*canceled {
            let state =
                crate::game::server_mods::run::state_string(self.pack.assets.registry, state);
            *canceled = self.mod_behaviour(
                horizon_mods::BehaviourFamily::Breaking,
                &state,
                |mods, player| {
                    mods.block_breaking(
                        player,
                        horizon_mods::BlockPos {
                            x: pos[0],
                            y: pos[1],
                            z: pos[2],
                        },
                        &state,
                    )
                },
            );
        }
    }
    pub(in crate::game) fn wasm_attack_entity(
        &mut self,
        entity: i32,
        kind: &str,
        canceled: &mut bool,
    ) {
        if !*canceled {
            let item = self
                .held()
                .map(|s| s.item.to_string())
                .unwrap_or_else(|| "minecraft:air".into());
            let dimension = self.dim.id().to_owned();
            let attacker = self.player.as_ref().map(|p| p.entity_id);
            if !self.wasm_eta_attack(&dimension, attacker, entity, kind, &item) {
                *canceled = true;
                return;
            }
            if self.server_use_before_attack(entity, &item) {
                *canceled = true;
                return;
            }
            *canceled =
                self.mod_behaviour(horizon_mods::BehaviourFamily::ItemHit, &item, |mods, p| {
                    mods.item_hit_entity(p, &item, kind, entity)
                });
        }
    }
    pub(in crate::game) fn wasm_chunk_unloaded(&mut self, dimension: &str, chunk: [i32; 2]) {
        if self.mods.server && self.remote.is_none() {
            self.mods.mods.set_event_tick(self.ticks);
            self.mods.mods.chunk_unloaded(dimension, chunk);
        }
    }
    pub(in crate::game) fn wasm_item_picked_up(&mut self, item: &str, canceled: &mut bool) {
        if !*canceled {
            *canceled = self.mod_behaviour(horizon_mods::BehaviourFamily::Pickup, "", |mods, p| {
                mods.item_picked_up(p, item)
            });
        }
    }
    pub(super) fn clear_mod_behaviour_ticks(&mut self) {
        self.mods.mods.clear_behaviour_ticks();
        self.mods.mods.clear_living();
        self.mods.mods.clear_player_misc();
        self.mods.mods.clear_player_extra();
        self.mods.mods.clear_data_sync();
        self.mods.mods.forget_kept(None);
        self.mods.mods.clear_server_block_ticks();
        self.mods.mods.clear_server_use();
        self.mods.mods.clear_entity_travel_attack();
    }
    /// API 68: apply validated shortening requests from successful mod calls
    /// to the real vanilla scheduler. Requests for another dimension are
    /// dropped; a trapped call already discarded its list.
    pub(super) fn apply_server_block_tick_reschedules(&mut self) {
        let requests = self.mods.mods.take_server_block_tick_reschedules();
        if requests.is_empty() {
            return;
        }
        let dimension = self.dim.id();
        for request in requests {
            if request.dimension != dimension {
                continue;
            }
            let pos =
                horizon_core::position::BlockPos::new(request.pos.x, request.pos.y, request.pos.z);
            self.block_ticks
                .blocks
                .shorten_at(pos, request.due.min(i64::MAX as u64) as i64);
        }
    }
}

#[cfg(feature = "mods")]
impl super::GameLevel<'_> {
    pub(in crate::game) fn wasm_block_changed(
        &self,
        dimension: horizon_world::level::Dimension,
        pos: horizon_core::position::BlockPos,
    ) {
        self.behaviour_mods.behaviour_block_changed(
            crate::game::server_mods::run::dimension_id(dimension),
            horizon_mods::BlockPos {
                x: pos.x,
                y: pos.y,
                z: pos.z,
            },
        );
    }
    pub(in crate::game) fn wasm_neighbor_changed(
        &self,
        dimension: horizon_world::level::Dimension,
        pos: horizon_core::position::BlockPos,
        state: horizon_world::registry::BlockStateId,
        changed: horizon_world::level::BlockId,
    ) {
        self.observe_wasm_tick(
            horizon_mods::BehaviourFamily::Neighbour,
            dimension,
            pos,
            state,
            self.behaviours
                .table
                .name(self.behaviours.table.default_state(changed)),
        );
    }
    pub(in crate::game) fn wasm_random_tick(
        &self,
        dimension: horizon_world::level::Dimension,
        pos: horizon_core::position::BlockPos,
        state: horizon_world::registry::BlockStateId,
    ) {
        self.observe_wasm_tick(
            horizon_mods::BehaviourFamily::Random,
            dimension,
            pos,
            state,
            "",
        );
    }
}

#[cfg(not(feature = "mods"))]
impl super::GameLevel<'_> {
    pub(in crate::game) fn wasm_block_changed(
        &self,
        _dimension: horizon_world::level::Dimension,
        _pos: horizon_core::position::BlockPos,
    ) {
    }
    pub(in crate::game) fn wasm_neighbor_changed(
        &self,
        _dimension: horizon_world::level::Dimension,
        _pos: horizon_core::position::BlockPos,
        _state: horizon_world::registry::BlockStateId,
        _changed: horizon_world::level::BlockId,
    ) {
    }
    pub(in crate::game) fn wasm_random_tick(
        &self,
        _dimension: horizon_world::level::Dimension,
        _pos: horizon_core::position::BlockPos,
        _state: horizon_world::registry::BlockStateId,
    ) {
    }
}

/// API 48: the server mods' player-damage hook for `native_hooks::hurt_server`.
/// Lives here (a helper file, not a hook file) so the calling site in
/// `native_hooks.rs` stays free of `cfg` and macros, which horizon-mixins
/// forbids (`tests::hook_points_stay_hookable`).
#[cfg(feature = "mods")]
pub(super) fn hurt_player(
    kind: &str,
    entity: i32,
    causing: i32,
    source: &str,
    amount: &mut f32,
    canceled: &mut bool,
) {
    if !*canceled {
        *canceled = super::server_mod_events::damage::hurt(entity, kind, causing, source, amount);
    }
}

#[cfg(not(feature = "mods"))]
pub(super) fn hurt_player(
    _kind: &str,
    _entity: i32,
    _causing: i32,
    _source: &str,
    _amount: &mut f32,
    _canceled: &mut bool,
) {
}

#[cfg(feature = "mods")]
pub(super) fn living_damaged(entity: i32, kind: &str, causing: i32, source: &str, amount: f32) {
    super::server_mod_events::damage::damaged(entity, kind, causing, source, amount);
}
#[cfg(not(feature = "mods"))]
pub(super) fn living_damaged(
    _entity: i32,
    _kind: &str,
    _causing: i32,
    _source: &str,
    _amount: f32,
) {
}

#[cfg(all(test, feature = "mods"))]
mod tests {
    use super::*;
    use crate::game::{Audio, Options, Progress, Settings, load_resources};
    use horizon_client::{chunk::Chunk, items::ItemStack, motion::PlayerMotion};
    use horizon_core::geometry::Vec3;
    use std::sync::Arc;

    /// The gap-world fixture: it watches minecraft:stone, vetoes barrier
    /// placements and traps on a `gap_world:trap` item.
    fn gap_world_package() -> std::path::PathBuf {
        static HMOD: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        HMOD.get_or_init(|| {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let output = std::process::Command::new(env!("CARGO"))
                .current_dir(root.join("fixtures/ports/gap-world"))
                .args(["run", "--offline", "--quiet", "--manifest-path"])
                .arg(root.join("Cargo.toml"))
                .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
                .env("CARGO_NET_OFFLINE", "true")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            std::path::PathBuf::from(
                std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()),
            )
            .join("horizon-mod/gap_world.hmod")
        })
        .clone()
    }

    /// server-events.block-placing through the engine's own use path:
    /// `use_hand` fires the hook after the candidate is resolved and before
    /// the placement commits, so a cancelled placement leaves the world and
    /// the hand exactly as they were, and an allowed one places and consumes.
    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_placing_veto_preserves_the_world_and_the_hand() {
        let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
        let settings = Settings::default();
        let loaded = load_resources(
            root.clone(),
            None,
            &root,
            &settings,
            std::time::Instant::now(),
            false,
            true,
            &Progress::new(),
            &mut |_, _| unreachable!(),
        )
        .unwrap();
        let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
        options.resources = root.clone();
        options.execution_role = crate::game::execution_role::ExecutionRole::IntegratedServer;
        let mut game = Game::new(
            &loaded.resources,
            loaded.pack,
            loaded.gui.unwrap(),
            options,
            settings,
            Audio::silent(&root),
            None,
        )
        .unwrap();
        let scratch =
            std::env::temp_dir().join(format!("horizon-server-blocks-{}", std::process::id()));
        std::fs::create_dir_all(&scratch).unwrap();
        game.world_root = scratch.clone();
        game.title = None;
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        game.creative = false;
        game.mode = horizon_client::command::args::GameMode::Survival;
        game.level.ensure_player_uuid();
        game.mods.mods = horizon_mods::Mods::load_for(
            horizon_mods::Runs::Server,
            &[gap_world_package()],
            |_| true,
            |_| false,
        );
        assert_eq!(
            game.mods.mods.entries()[0].status,
            horizon_mods::Status::Running
        );
        game.mods.server = game.mods.mods.runs_server();
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        game.world.set(0, 64, 0, stone).unwrap();
        // A right click on the stone's top face: the candidate is the block
        // above it (the same hit `use_item` picks for the local player).
        let hit = super::super::Hit {
            pos: [0, 64, 0],
            face: [0, 1, 0],
            point: [0.5, 65.0, 0.5],
        };

        // The fixture vetoes barriers: nothing is written and the stack stays.
        game.inventory[game.selected] = Some(ItemStack::new("minecraft:barrier", 8));
        assert!(game.use_hand(Some(&hit)).unwrap());
        assert!(game.res.facts().is_air(game.world.block(0, 65, 0)));
        assert_eq!(game.held().unwrap().count, 8);
        assert!(game.use_failed);

        // The allowed stone places, consumes one, and the mod is told.
        game.inventory[game.selected] = Some(ItemStack::new("minecraft:stone", 8));
        assert!(game.use_hand(Some(&hit)).unwrap());
        assert_eq!(game.world.block(0, 65, 0).0, stone.0);
        assert_eq!(game.held().unwrap().count, 7);

        let _ = std::fs::remove_dir_all(&scratch);
    }
}

/// Shared setup for the engine-path dispatch tests here and in
/// `game::dedicated` and `game::lan_quiet`: the command65 fixture
/// (`fixtures/ports/command65`), whose `command65 <mode>` sets its mode,
/// where `only:<NAME>` silently cancels just `NAME`'s dispatch and
/// `reply:<NAME>` answers it instead of running.
#[cfg(all(test, feature = "mods"))]
pub(in crate::game) mod engine_test_support {
    use super::Game;
    use crate::game::{
        Audio, Options, Progress, Settings, execution_role::ExecutionRole, load_resources,
    };
    use std::{path::PathBuf, sync::Arc};

    /// The fixture packed as an `.hmod`.
    pub(in crate::game) fn command65_package() -> PathBuf {
        static HMOD: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        HMOD.get_or_init(|| {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let output = std::process::Command::new(env!("CARGO"))
                .current_dir(root.join("fixtures/ports/command65"))
                .args(["run", "--offline", "--quiet", "--manifest-path"])
                .arg(root.join("Cargo.toml"))
                .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
                .env("CARGO_NET_OFFLINE", "true")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()))
                .join("horizon-mod/command65.hmod")
        })
        .clone()
    }

    /// A server game (no window, no world open) with the given server mod
    /// packages running.
    pub(in crate::game) fn server_game_with(
        role: ExecutionRole,
        packages: &[PathBuf],
    ) -> Game<'static> {
        let root =
            PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").expect("prepared resources"));
        server_game_at(role, root, packages)
    }
    /// [`server_game_with`] over another resource root (a content mod's).
    pub(in crate::game) fn server_game_at(
        role: ExecutionRole,
        root: PathBuf,
        packages: &[PathBuf],
    ) -> Game<'static> {
        let settings = Settings::default();
        let loaded = load_resources(
            root.clone(),
            None,
            &root,
            &settings,
            std::time::Instant::now(),
            false,
            true,
            &Progress::new(),
            &mut |_, _| unreachable!(),
        )
        .unwrap();
        let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
        options.resources = root.clone();
        options.execution_role = role;
        let res: &'static Arc<_> = Box::leak(Box::new(loaded.resources.clone()));
        let mut game = Game::new(
            res,
            loaded.pack,
            loaded.gui.unwrap(),
            options,
            settings,
            Audio::silent(&root),
            None,
        )
        .unwrap();
        game.world_root =
            std::env::temp_dir().join(format!("horizon-server-game-{}", std::process::id()));
        std::fs::create_dir_all(&game.world_root).unwrap();
        game.title = None;
        game.level.ensure_player_uuid();
        game.mods.mods =
            horizon_mods::Mods::load_for(horizon_mods::Runs::Server, packages, |_| true, |_| false);
        assert!(
            game.mods
                .mods
                .entries()
                .iter()
                .take(1)
                .all(|e| e.status == horizon_mods::Status::Running)
        );
        game.mods.server = game.mods.mods.runs_server();
        game
    }

    /// A server game (no window, no world open) with the fixture running.
    pub(in crate::game) fn dispatch_game(role: ExecutionRole) -> Game<'static> {
        server_game_with(role, &[command65_package()])
    }

    /// Tells the fixture its mode through its own server command, as a
    /// player's or a quiet line would (the dispatch of `command65` itself is
    /// heard by the hook, which is why the mode words are chosen to keep the
    /// gate consistent).
    pub(in crate::game) fn set_mode(game: &mut Game, mode: &str) {
        use horizon_mods::{GameMode, ServerPlayer, Snapshot};
        let player = ServerPlayer {
            id: "engine".into(),
            name: "Engine".into(),
            dimension: "minecraft:overworld".into(),
            x: 0.,
            y: 64.,
            z: 0.,
            game_mode: GameMode::Survival,
            health: 20.,
        };
        game.mods.mods.set_snapshot(Snapshot {
            tick: 7,
            players: vec![player.clone()],
            ..Default::default()
        });
        assert!(
            game.mods
                .mods
                .server_command(&player, &format!("command65 {mode}")),
            "the fixture took its mode"
        );
        game.mods.mods.drain();
    }

    /// Everything a guest's connection received since the last call, decoded.
    pub(in crate::game) fn packets(
        rx: &std::sync::mpsc::Receiver<horizon_client::lan::Out>,
    ) -> Vec<String> {
        use horizon_protocol::packets::play::Clientbound as C;
        let mut out = Vec::new();
        while let Ok(o) = rx.try_recv() {
            let bodies = match o {
                horizon_client::lan::Out::Packet(body) => vec![body],
                horizon_client::lan::Out::Packets(bodies) => bodies,
                horizon_client::lan::Out::Disconnect(tag) => {
                    panic!("the guest was disconnected: {tag:?}")
                }
            };
            for body in bodies {
                let mut r = horizon_protocol::buf::Reader::new(&body);
                let id = r.varint().unwrap();
                out.push(format!("{:?}", C::decode(id, r.rest()).unwrap()));
            }
        }
        out
    }
}

/// API 65 through the engine's own LAN paths: `guest_command` runs the
/// dispatch hook before any routing, so a cancel or a reply leaves the guest
/// with the decision's message and nothing the command would have done —
/// Horizon's own moderation commands included.
#[cfg(all(test, feature = "mods"))]
mod dispatch_engine_tests {
    use super::engine_test_support::{dispatch_game, packets, set_mode};
    use crate::game::execution_role::ExecutionRole;
    use crate::game::lan::LanHost;
    use std::sync::{Arc, Mutex};

    /// `/tempban`'s lists in a scratch folder, so a ban saves and is seen.
    fn server_lists(dir: &std::path::Path) -> Arc<Mutex<super::super::dedicated::Lists>> {
        use horizon_server_files::user_lists::{BanList, IpBanList, OpList, WhiteList};
        Arc::new(Mutex::new(super::super::dedicated::Lists {
            ops: OpList::new(dir.join("ops.json")),
            white: WhiteList::new(dir.join("whitelist.json")),
            bans: BanList::new(dir.join("banned-players.json")),
            ip_bans: IpBanList::new(dir.join("banned-ips.json")),
            use_whitelist: false,
            enforce_whitelist: false,
            op_level: 4,
            player_idle_timeout: 0,
            stop: false,
            autosave: true,
            whitelist_bypass: Vec::new(),
        }))
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_guest_command_cancelled_or_replied_runs_nothing() {
        let mut game = dispatch_game(ExecutionRole::IntegratedServer);
        game.set_allow_commands(true);
        let mut host = LanHost::engine_test_host(true);
        let rx = host.connect_engine_test_guest(1, "Alex", 2);
        game.lan = Some(host);

        // Control: an allowed dispatch is heard, the command runs and its
        // reply reaches the guest.
        let mut host = game.lan.take().unwrap();
        game.guest_command(&mut host, 1, "list", None);
        game.lan = Some(host);
        let seen = packets(&rx);
        assert!(
            seen.iter().any(|p| p.contains("dispatch list")),
            "the hook did not hear the dispatch: {seen:?}"
        );
        assert!(
            seen.iter().any(|p| p.contains("commands.list.players")),
            "the command did not run: {seen:?}"
        );

        // Cancelled: the guest hears nothing at all — no broadcast, no
        // command feedback, no execution.
        set_mode(&mut game, "only:list");
        let mut host = game.lan.take().unwrap();
        game.guest_command(&mut host, 1, "list", None);
        game.lan = Some(host);
        assert!(packets(&rx).is_empty(), "a cancelled command ran");

        // Replied: the answer is the message, the command still does not run.
        set_mode(&mut game, "");
        let mut host = game.lan.take().unwrap();
        game.guest_command(&mut host, 1, "reply65", None);
        game.lan = Some(host);
        let seen = packets(&rx);
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(
            seen.iter().any(|p| p.contains("fixture reply")),
            "the reply did not reach its source: {seen:?}"
        );
        assert!(
            seen.iter().all(|p| !p.contains("Unknown")),
            "the replied command ran anyway: {seen:?}"
        );
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_cancelled_dispatch_keeps_horizons_moderation_commands_off() {
        let mut game = dispatch_game(ExecutionRole::IntegratedServer);
        game.set_allow_commands(true);
        let lists = server_lists(&game.world_root);
        game.server_lists = Some(lists.clone());
        let mut host = LanHost::engine_test_host(true);
        let rx = host.connect_engine_test_guest(1, "Op", 3);
        // Bob is here, so `/tempban Bob` names a player the hub knows.
        let _bob = host.connect_engine_test_guest(2, "Bob", 0);
        game.lan = Some(host);
        let banned = |name: &str| {
            lists
                .lock()
                .unwrap()
                .bans
                .entries()
                .iter()
                .any(|e| e.user.name == name)
        };

        // Control: the hook hears the moderation command, which then runs.
        let mut host = game.lan.take().unwrap();
        game.guest_command(&mut host, 1, "tempban Bob 5m testing", None);
        game.lan = Some(host);
        let seen = packets(&rx);
        assert!(
            seen.iter().any(|p| p.contains("dispatch tempban")),
            "the hook did not hear the moderation dispatch: {seen:?}"
        );
        assert!(banned("Bob"), "the allowed ban did not run");

        // Cancelled: the ban never happens — the hook decides before
        // Horizon's own command is reached.
        set_mode(&mut game, "only:tempban");
        let mut host = game.lan.take().unwrap();
        game.guest_command(&mut host, 1, "tempban Steve 5m testing", None);
        game.lan = Some(host);
        assert!(packets(&rx).is_empty(), "a cancelled ban answered");
        assert!(!banned("Steve"), "a cancelled moderation command ran");
    }
}
