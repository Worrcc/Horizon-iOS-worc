//! Prepare local worlds without blocking the window's event loop.
use super::*;
use horizon_world::worldgen::overrides::WorldgenOverrides;

pub(super) struct WorldRequest {
    pub conversions: Arc<HashMap<String, String>>,
    pub pack_finders: Vec<(horizon_client::datapack::ModPackRef, bool)>,
    pub save_root: PathBuf,
    pub folder: String,
    pub name: Option<String>,
    pub seed: Option<i64>,
    pub creative: bool,
    pub create: Option<horizon_client::title::WorldOptions>,
}

pub(super) struct PreparedWorld {
    pub save_root: PathBuf,
    pub overrides: WorldgenOverrides,
    pub worldgen_source: WorldgenSource,
    pub biomes: Arc<Biomes>,
    /// The levels' shapes, from the world's dimension types.
    pub shapes: horizon_client::chunk::LevelShapes,
    pub level: Level,
    pub world: World,
    pub streaming: Streaming,
    pub save: Arc<SaveDir>,
    pub session_lock: horizon_client::save::SessionLock,
    pub rand_sequences: horizon_client::random_sequences::RandomSequences,
    pub locator: Option<Arc<VanillaTerrain>>,
}

/// What a world's `WorldgenOverrides` were made from, beside its pack files.
#[derive(Default)]
#[cfg_attr(not(feature = "mods"), allow(dead_code))]
pub(super) struct WorldgenSource {
    /// The enabled packs of mods.
    mod_packs: Vec<String>,
    /// The API 86 entries saved when the world opened: later ones wait for the next open.
    saved: Option<horizon_mods::WorldgenFile>,
}

impl WorldRequest {
    pub fn new(
        folder: &str,
        name: Option<&str>,
        seed: Option<i64>,
        creative: bool,
        create: Option<&horizon_client::title::WorldOptions>,
    ) -> Result<Self> {
        Ok(Self {
            conversions: Arc::default(),
            pack_finders: Vec::new(),
            save_root: std::env::current_dir()?.join("saves").join(folder),
            folder: folder.to_owned(),
            name: name.map(str::to_owned),
            seed,
            creative,
            create: create.cloned(),
        })
    }

    pub fn prepare(
        self,
        res: &Resources,
        pack: &PackResources,
        options: &Options,
        settings: &Settings,
        upgrade: &horizon_world::datafix::progress::UpgradeProgress,
    ) -> Result<PreparedWorld> {
        let _prepare_step = startup::step("world.prepare");
        // Before any chunk is read: a loaded container with a loot table is rolled as its chunk
        // is decoded (`save::roll_loaded_loot`), and the spawn chunks are read while the world
        // opens. Every world opens here: on the server thread, on a dedicated server.
        let loot = || {
            horizon_client::structure_blocks::loot_data(
                &options.resources,
                &horizon_world::loot::PackOverlay::NONE,
            );
        };
        // Bone meal's and saplings' features, over the plain worldgen bundle.
        let live_features = || growth::install_live_features(res, pack, options);
        if res.threads() <= 1 {
            loot();
            let prepared = self.prepare_world(res, pack, options, settings, upgrade)?;
            live_features();
            return Ok(prepared);
        }
        // Neither needs the world: they load beside it (the generator's decoration keeps one
        // core busy) and are done before it opens. A bundle both read loads once.
        std::thread::scope(|scope| {
            let loot = scope.spawn(loot);
            let live_features = scope.spawn(live_features);
            let prepared = self.prepare_world(res, pack, options, settings, upgrade);
            for helper in [loot, live_features] {
                helper
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            }
            prepared
        })
    }

    fn prepare_world(
        self,
        res: &Resources,
        pack: &PackResources,
        options: &Options,
        settings: &Settings,
        upgrade: &horizon_world::datafix::progress::UpgradeProgress,
    ) -> Result<PreparedWorld> {
        let Self {
            conversions,
            pack_finders,
            save_root,
            folder,
            name,
            seed,
            creative,
            create,
        } = self;
        let name = name.as_deref();
        let create = create.as_ref();
        // openWorldLoadLevelData: level data that does not read is RecoverWorldDataScreen's to
        // handle (the title screen shows it); a world opened another way must not become a
        // new one with a random seed under the same name.
        // The dedicated server's `Main` takes level.dat_old without asking
        // (`getUnfixedDataTagWithFallback`): there is no world list to recover from.
        if options.dedicated.is_some()
            && horizon_client::save::fall_back_to_level_dat_old(&save_root)
        {
            log::warn!(
                "Horizon: level.dat of \"{folder}\" did not read; level.dat_old took its place"
            );
        }
        if let Some(issue) = horizon_client::save::level_data_needs_recovery(&save_root) {
            let why = match issue {
                horizon_client::save::DatIssue::Missing => "level.dat is missing".to_owned(),
                horizon_client::save::DatIssue::Unreadable(why) => why,
            };
            return Err(format!(
                "Failed to load world \"{folder}\": its level data does not read ({why}). \
                 Open it from the world list to try restoring level.dat_old."
            )
            .into());
        }
        // LevelSummary.isCompatible, which the dedicated server's `Main` checks before it fixes
        // a world: a world from another series is refused, never upgraded in place.
        if let Some(version) = horizon_client::save::incompatible_version(&save_root) {
            let version = if version.is_empty() {
                "unknown".to_owned()
            } else {
                version
            };
            return Err(format!(
                "Failed to load world \"{folder}\": it was last played in version {version}, \
                 which cannot be opened in this version."
            )
            .into());
        }
        horizon_client::save::upgrade_older_world_with_conversions(
            &save_root,
            upgrade,
            &conversions,
        )?;
        horizon_client::save::migrate_legacy(&save_root)?;
        let session_lock = horizon_client::save::SessionLock::acquire(&save_root)?;
        // RandomSequences: the world's data/minecraft/random_sequences.dat.
        let rand_sequences =
            horizon_client::save::read_dat(&save_root.join("data/minecraft/random_sequences.dat"))
                .and_then(|t| t.get("data").cloned())
                .map(|d| horizon_client::random_sequences::RandomSequences::from_nbt(&d))
                .unwrap_or_default();
        let existing = Level::read(&save_root);
        let created = existing.is_none();
        let level = existing.unwrap_or_else(|| Level {
            name: name.unwrap_or(&folder).to_owned(),
            // WorldOptions.randomSeed when no seed was given.
            seed: seed.unwrap_or_else(|| {
                let t = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos() as u64);
                (t ^ (t >> 29)).wrapping_mul(0x9E37_79B9_7F4A_7C15) as i64
            }),
            creative,
            day_time: 0,
            health: 20.0,
            food: 20,
            saturation: 5.0,
            ..Level::default()
        });
        let mut level = level;
        // CreateWorldScreen's choices, before streaming reads the generator.
        if created && let Some(o) = create {
            level.hardcore = o.hardcore;
            level.difficulty = horizon_client::title::DIFFICULTIES[o.difficulty()].into();
            level.allow_commands = Some(o.commands(creative));
            horizon_client::save::write_world_gen_settings_with(
                &save_root,
                level.seed,
                o.world_gen(),
                o.flat_settings(),
                o.single_biome(),
            )?;
            // The DataPackConfig the screen chose: the picked packs on,
            // everything else disabled — the feature packs left out, and the
            // world packs the Data Packs screen held back (`install` copies
            // every pack of the folder, selected or not).
            let packs = horizon_client::datapack::feature_packs(&options.resources);
            level.data_packs = Some({
                let mut disabled: Vec<String> = packs
                    .iter()
                    .map(|p| p.id.clone())
                    .filter(|f| !o.data_packs.contains(f))
                    .collect();
                if let Some(dir) = o.pack_dir.as_deref() {
                    disabled.extend(
                        horizon_client::packs::folder(
                            std::path::Path::new(dir),
                            horizon_core::version::DATA_PACK_FORMAT,
                        )
                        .into_iter()
                        .map(|p| p.id)
                        .filter(|id| !o.data_packs.contains(id)),
                    );
                }
                (o.data_packs.clone(), disabled)
            });
            // WorldDataConfiguration's `enabled_features`: the flags of the
            // picked feature packs over vanilla's (`FeatureFlags.REGISTRY`'s
            // codec writes the whole set, `minecraft:vanilla` included, and
            // omits the tag when it is the default).
            level.enabled_features = o.enabled_features(&options.resources);
            // CreateWorldScreen copies the edited rules with the final flags,
            // even when the player never opened the rules screen.
            level.game_rules = o
                .rules
                .copy_with_features(&level.enabled_features)
                .by_name();
        }
        // Worlds made without the Create New World screen (--world, the
        // control socket) take its default: commands on for Creative only.
        if created {
            level.allow_commands.get_or_insert(creative);
        }
        if let Some(d) = &options.dimension {
            level.dimension = d.clone();
            level.position = None;
        }
        let dim = Dim::from_id(&level.dimension);
        let stack = functions::pack_stack(
            &save_root,
            &options.resources,
            true,
            &level.enabled_features,
            &pack_finders,
        );
        let worldgen_source = WorldgenSource {
            mod_packs: enabled_mod_packs(&stack),
            saved: saved_mod_worldgen(&save_root),
        };
        let (overrides, biomes) =
            finished_overrides(&stack, worldgen_source.saved.as_ref(), res.biomes());
        let shapes = level_shapes(&overrides);
        let shape = shapes.get(dim.id());
        let streaming_step = startup::step("world.make_streaming");
        let (mut streaming, save, locator) = make_streaming(
            res, pack, options, settings, &save_root, dim, shape, level.seed, &overrides, &biomes,
        )?;
        drop(streaming_step);
        save.set_structure_conversions(conversions);
        streaming.radius = settings.render_distance;
        let mut world = World::new(res.facts().air, level.seed);
        world.attachments = save.load_attachments();
        world.shape = shape;
        world.fast_lava = dim == Dim::Nether;
        world.game_time = level.time;
        world.day_time = options.time.unwrap_or(level.day_time);
        world.weather = level.weather;
        if let Some(w) = options.weather.as_deref() {
            // /weather: clear, rain or thunder for a long duration.
            let (rain, thunder) = (w != "clear", w == "thunder");
            world.weather = horizon_client::world::Weather {
                clear_time: if w == "clear" { 6000 } else { 0 },
                rain_time: 6000,
                thunder_time: 6000,
                raining: rain,
                thundering: thunder,
                rain_level: if rain { (1.0, 1.0) } else { (0.0, 0.0) },
                thunder_level: if thunder { (1.0, 1.0) } else { (0.0, 0.0) },
            };
        }

        // Persist new metadata on the worker too, before publishing the world.
        if !save_root.join("level.dat").exists() {
            level.write(&save_root)?;
        }
        Ok(PreparedWorld {
            save_root,
            overrides,
            worldgen_source,
            biomes,
            shapes,
            level,
            world,
            streaming,
            save,
            session_lock,
            rand_sequences,
            locator,
        })
    }
}

pub(super) struct WorldLoader {
    handle: JoinHandle<std::result::Result<PreparedWorld, String>>,
}

impl WorldLoader {
    /// Prepare the world on its own thread. `upgrade` is what its upgrade has done
    /// (`UpgradeProgress`), which the window's `FileFixerProgressScreen` shows while the
    /// file fixers run, and where its Cancel stops them.
    pub fn start(
        request: WorldRequest,
        res: Arc<Resources>,
        pack: PackResources,
        options: Options,
        settings: Settings,
        upgrade: Arc<horizon_world::datafix::progress::UpgradeProgress>,
    ) -> Result<Self> {
        let handle = std::thread::Builder::new()
            .name("World initialization".into())
            .spawn(move || {
                request
                    .prepare(&res, &pack, &options, &settings, &upgrade)
                    .map_err(|e| e.to_string())
            })?;
        Ok(Self { handle })
    }

    pub fn finish(self) -> Result<PreparedWorld> {
        self.handle
            .join()
            .map_err(|_| "world initialization worker panicked")?
            .map_err(Into::into)
    }
}

/// How long the preloaded world data outlives the world screens: a player
/// who goes back to the title or to Multiplayer and opens no world for this
/// long gets the memory back.
const PRELOAD_KEPT: std::time::Duration = std::time::Duration::from_secs(60);

enum Preload {
    Idle,
    /// Read, or being read, on the "World data preload" thread. `left`: when
    /// the player last left the world screens.
    Started {
        thread: std::thread::JoinHandle<()>,
        left: Option<std::time::Instant>,
    },
    /// A world opened: the data is the world's now, and stays.
    Used,
}

static PRELOAD: std::sync::Mutex<Preload> = std::sync::Mutex::new(Preload::Idle);

/// Each frame of the title: read what every world opening loads and keeps
/// for the rest of the process (the worldgen bundle, the loot tables and the
/// registries the server sends) on a helper thread while the player is on the
/// world screens (`on_world_screens`: Singleplayer, Create World and their
/// dialogs), so it overlaps the time spent choosing a world. A world opened
/// meanwhile waits for the part being read instead of reading it again. Not
/// at the title screen itself: many players only go to Multiplayer, and
/// small machines need the memory. Dropped after `PRELOAD_KEPT` away from
/// the world screens without a world opening.
pub(super) fn preload_world_data(
    on_world_screens: bool,
    resources: &std::path::Path,
    registry: &'static horizon_world::registry::BlockRegistry,
) {
    let mut preload = PRELOAD.lock().unwrap_or_else(|e| e.into_inner());
    match &mut *preload {
        Preload::Used => {}
        Preload::Idle if on_world_screens => {
            let resources = resources.to_owned();
            let spawned = std::thread::Builder::new()
                .name("World data preload".into())
                .spawn(move || {
                    horizon_threads::behind_server();
                    let sync = spawn_sync_preload(&resources, true);
                    // Errors are left for the world opening to report.
                    if let Ok(data) = horizon_client::vanillagen::shared_data(
                        &resources.join("worldgen"),
                        registry,
                    ) {
                        // The Overworld's feature decoration, which every
                        // seed shares: about 140 ms off opening the world.
                        let _ = data.prepare_decoration("minecraft:normal", "minecraft:overworld");
                    }
                    // The loot data's item tables and the server's data both
                    // read the recipe folder: held here, it is read once.
                    let _recipe_files =
                        horizon_client::json_folder::read(&resources.join("data/minecraft/recipe"));
                    // The preload is the game's own data; the world's packs'
                    // tables are built when it opens (finish_open_world).
                    let _ = horizon_client::structure_blocks::loot_data(
                        &resources,
                        &horizon_world::loot::PackOverlay::NONE,
                    );
                    join_sync_preload(sync, &resources);
                });
            match spawned {
                Ok(thread) => *preload = Preload::Started { thread, left: None },
                Err(e) => log::warn!("Horizon: world data preload: {e}"),
            }
        }
        Preload::Idle => {}
        Preload::Started { left, .. } if on_world_screens => *left = None,
        Preload::Started { thread, left } => {
            let left = *left.get_or_insert_with(std::time::Instant::now);
            if left.elapsed() >= PRELOAD_KEPT && thread.is_finished() {
                horizon_client::vanillagen::forget_shared_data();
                horizon_client::structure_blocks::forget_loot_data();
                super::lan::forget_sync_data();
                horizon_threads::release_free_memory();
                *preload = Preload::Idle;
                log::info!("Horizon: preloaded world data dropped, no world opened");
            }
        }
    }
}

/// A launch that names a world (`--world`, `--quickPlaySingleplayer`): the
/// same preload, started as soon as the block registry and the biomes are
/// loaded, so it overlaps the rest of the startup instead of the world's
/// opening. Read for the world's own data packs and preset, the bundle and
/// decoration `make_streaming` asks for; a world they don't fit (one its
/// upgrade rewrites) reads its own when it opens.
pub(super) fn preload_launch_world(
    folder: &str,
    resources: &std::path::Path,
    registry: &'static horizon_world::registry::BlockRegistry,
    biomes: Arc<horizon_client::biome::Biomes>,
) {
    let mut preload = PRELOAD.lock().unwrap_or_else(|e| e.into_inner());
    if !matches!(*preload, Preload::Idle) {
        return;
    }
    let Ok(dir) = std::env::current_dir() else {
        return;
    };
    let world_root = dir.join("saves").join(folder);
    let resources = resources.to_owned();
    let spawned = std::thread::Builder::new()
        .name("World data preload".into())
        .spawn(move || {
            // Not behind the server: the world's opening waits for it.
            let started = std::time::Instant::now();
            let sync = spawn_sync_preload(&resources, false);
            // Errors are left for the world opening to report. The world's
            // flags from its level.dat: the feature packs a flag forces on.
            let enabled_features = horizon_client::save::Level::read(&world_root)
                .map(|l| l.enabled_features)
                .unwrap_or_default();
            let stack =
                functions::pack_stack(&world_root, &resources, true, &enabled_features, &[]);
            let (mut overrides, _) = worldgen_overrides_of(&world_root, &stack);
            overrides.finish(|b| biomes.contains(b));
            if let Ok(data) = horizon_client::vanillagen::shared_data_with(
                &resources.join("worldgen"),
                &overrides,
                registry,
            ) {
                let preset = horizon_client::save::WorldGen::preset(&world_root);
                let _ = data.prepare_decoration(preset, "minecraft:overworld");
            }
            // As in `preload_world_data`: the loot data and the server's
            // data share one read of the recipe folder.
            let _recipe_files =
                horizon_client::json_folder::read(&resources.join("data/minecraft/recipe"));
            let _ = horizon_client::structure_blocks::loot_data(
                &resources,
                &horizon_world::loot::PackOverlay::NONE,
            );
            join_sync_preload(sync, &resources);
            log::info!(
                "Horizon: world data preloaded for the launch's world in {} ms",
                started.elapsed().as_millis()
            );
        });
    match spawned {
        Ok(thread) => *preload = Preload::Started { thread, left: None },
        Err(e) => log::warn!("Horizon: world data preload: {e}"),
    }
}

/// The registries, tags, recipes and advancements the server sends
/// (`lan::sync_data`), read on a thread of their own beside the worldgen and
/// loot reads: they share nothing, and read after them they came too late
/// for the server thread, which then read them a second time.
fn spawn_sync_preload(
    resources: &std::path::Path,
    behind_server: bool,
) -> Option<std::thread::JoinHandle<()>> {
    let resources = resources.to_owned();
    std::thread::Builder::new()
        .name("Sync data preload".into())
        .spawn(move || {
            if behind_server {
                horizon_threads::behind_server();
            }
            let _ = super::lan::sync_data(&resources, &horizon_world::loot::PackOverlay::NONE);
        })
        .ok()
}

/// Waits for [`spawn_sync_preload`]'s thread, so the preload is over when
/// its own thread is; reads the data here if that thread did not start.
fn join_sync_preload(sync: Option<std::thread::JoinHandle<()>>, resources: &std::path::Path) {
    match sync {
        Some(thread) => {
            let _ = thread.join();
        }
        None => {
            let _ = super::lan::sync_data(resources, &horizon_world::loot::PackOverlay::NONE);
        }
    }
}

/// A world opens: what `preload_world_data` read is the world's from now on.
pub(super) fn world_data_used() {
    *PRELOAD.lock().unwrap_or_else(|e| e.into_inner()) = Preload::Used;
}

/// A server's world opens: the loot tables its first placed block or broken
/// container needs (`loot_data`) are read on a helper thread while the
/// connection is made, so the game thread never waits on them (~0.6 s on a
/// phone). Kept from then on, as a local world keeps them.
pub(super) fn preload_server_loot(resources: &std::path::Path) {
    world_data_used();
    if horizon_client::structure_blocks::loaded_loot_data().is_some() {
        return;
    }
    let resources = resources.to_owned();
    let spawned = std::thread::Builder::new()
        .name("Loot preload".into())
        .spawn(move || {
            horizon_threads::behind_server();
            let _ = horizon_client::structure_blocks::loot_data(
                &resources,
                &horizon_world::loot::PackOverlay::NONE,
            );
        });
    if let Err(e) = spawned {
        log::warn!("Horizon: loot preload: {e}");
    }
}

/// The game's biomes with the world's enabled packs over them, from the same
/// pack list its worldgen is built from (`WorldgenOverrides` keeps only the
/// biomes this table knows).
fn packed_biomes(
    overrides: &WorldgenOverrides,
    base: &Arc<horizon_client::biome::Biomes>,
) -> Arc<horizon_client::biome::Biomes> {
    let packed: Vec<(String, serde_json::Value)> = overrides
        .entries("biomes")
        .filter_map(|(id, json)| Some((id.to_owned(), serde_json::from_str(json).ok()?)))
        .collect();
    if packed.is_empty() {
        return base.clone();
    }
    Arc::new(base.with_packs(packed.iter().map(|(i, v)| (i.as_str(), v))))
}
/// The Create screen's chosen packs' worldgen entries over the game's own
/// (`applyNewPackConfig` reloads the world with the new pack config): the
/// packs the temp folder and the resources root hold, the selection the
/// Create screen made.
pub(super) fn creation_worldgen_overrides(
    pack_dir: Option<&std::path::Path>,
    resources: &std::path::Path,
    data_packs: &[String],
    biomes: &horizon_client::biome::Biomes,
) -> horizon_world::worldgen::overrides::WorldgenOverrides {
    let empty = std::path::PathBuf::new();
    let mut packs =
        horizon_client::datapack::discover_with_features(pack_dir.unwrap_or(&empty), resources);
    // The mods' packs, so the preview sees a pick that is not extracted yet.
    packs.extend(horizon_client::datapack::mod_data_packs(
        &horizon_client::datapack::mod_packs(),
    ));
    let enabled: Vec<_> = data_packs
        .iter()
        .filter_map(|id| packs.iter().find(|p| &p.id == id))
        .collect();
    let (overrides, _) =
        horizon_client::datapack::worldgen_overrides(&enabled, |b| biomes.contains(b));
    overrides
}
/// The world's saved mod registrations (API 86).
fn saved_mod_worldgen(world_root: &std::path::Path) -> Option<horizon_mods::WorldgenFile> {
    horizon_mods::WorldgenFile::read(&world_root.join(horizon_mods::WORLDGEN_FILE))
}

/// Layer a world's saved mod registrations (API 86) over the pack overrides.
fn merge_mod_worldgen(
    overrides: &mut WorldgenOverrides,
    saved: Option<&horizon_mods::WorldgenFile>,
) {
    for entry in saved.iter().flat_map(|file| &file.entries) {
        overrides.set(entry.kind.bundle(), &entry.id, entry.json.clone());
    }
}

/// Keep new biomes until the world's biome table is built and can validate them.
pub(super) fn worldgen_overrides_of(
    world_root: &std::path::Path,
    stack: &functions::PackStack,
) -> (WorldgenOverrides, Vec<String>) {
    stack_overrides(stack, saved_mod_worldgen(world_root).as_ref())
}

fn stack_overrides(
    stack: &functions::PackStack,
    saved: Option<&horizon_mods::WorldgenFile>,
) -> (WorldgenOverrides, Vec<String>) {
    let enabled: Vec<_> = stack.enabled_packs().collect();
    let (mut overrides, warnings) =
        horizon_client::datapack::worldgen_overrides(&enabled, |_| true);
    merge_mod_worldgen(&mut overrides, saved);
    (overrides, warnings)
}

/// The overrides a world generates with, and its biome table over `base`.
fn finished_overrides(
    stack: &functions::PackStack,
    saved: Option<&horizon_mods::WorldgenFile>,
    base: &Arc<Biomes>,
) -> (WorldgenOverrides, Arc<Biomes>) {
    let (mut overrides, mut warnings) = stack_overrides(stack, saved);
    let biomes = packed_biomes(&overrides, base);
    warnings.extend(overrides.finish(|b| biomes.contains(b)));
    for warning in warnings {
        log::warn!("Horizon: data pack worldgen: {warning}");
    }
    (overrides, biomes)
}

fn enabled_mod_packs(stack: &functions::PackStack) -> Vec<String> {
    let mods = stack.enabled.iter().filter(|id| id.starts_with("mod/"));
    mods.cloned().collect()
}

/// Whether an open world can generate with `new` instead of `old`, or why that
/// waits for the next open: `Ok(false)` when they are the same.
#[cfg(any(feature = "mods", test))]
pub(super) fn worldgen_change(
    old: &WorldgenOverrides,
    new: &WorldgenOverrides,
) -> std::result::Result<bool, &'static str> {
    if old == new {
        return Ok(false);
    }
    // Loaded chunks hold biome ids, and the players were sent the registry.
    if !old.entries("biomes").eq(new.entries("biomes")) {
        return Err("the packs change biomes");
    }
    // Loaded chunks, the save and the players hold each level's dimension type.
    let types = |o: &WorldgenOverrides| -> Vec<(String, serde_json::Value)> {
        o.entries("dimensions")
            .map(|(id, json)| {
                let stem: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
                // Without a stem of its own, a level's type has the level's name.
                (id.to_owned(), stem["type"].clone())
            })
            .filter(|(id, ty)| ty.as_str() != Some(id))
            .collect()
    };
    if !old
        .entries("dimension_types")
        .eq(new.entries("dimension_types"))
        || types(old) != types(new)
        || level_shapes(old) != level_shapes(new)
    {
        return Err("the packs change a dimension type");
    }
    Ok(true)
}

/// A mod's pack that `old` had and `new` lacks though the mod no longer runs:
/// a crashed mod's, whose world keeps generating as it did until it opens again.
#[cfg(any(feature = "mods", test))]
pub(super) fn orphaned_pack<'a>(
    old: &'a [String],
    new: &[String],
    runs: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    old.iter()
        .filter(|id| !new.contains(id))
        .find(|id| !id.split('/').nth(1).is_some_and(&runs))
        .map(String::as_str)
}

#[cfg(feature = "mods")]
impl Game<'_> {
    /// API 92: the chunks not generated yet follow a pack finder change, in
    /// every open level or in none. What exists stays: the loaded columns, the
    /// save, and the proto chunks a neighbour's decoration already wrote to.
    // shortcut: the bundle is read on the server thread, move it to a worker if finders change often.
    pub(super) fn apply_worldgen_changes(&mut self) {
        if self.world_root.as_os_str().is_empty() {
            self.mods.registrations.worldgen_dirty = false;
            return;
        }
        let stack = self.server_pack_stack(&self.level.enabled_features);
        let mod_packs = enabled_mod_packs(&stack);
        let entries = self.mods.mods.entries();
        let runs = |id: &str| {
            entries
                .iter()
                .any(|e| e.is_running() && e.manifest.as_ref().is_some_and(|m| m.id == id))
        };
        if let Some(pack) = orphaned_pack(&self.worldgen_source.mod_packs, &mod_packs, runs) {
            self.mods.registrations.worldgen_dirty = false;
            log::warn!(
                "Horizon: world generation keeps {pack} until the world reopens: its mod stopped"
            );
            return;
        }
        let (overrides, _) = finished_overrides(
            &stack,
            self.worldgen_source.saved.as_ref(),
            self.res.biomes(),
        );
        match worldgen_change(&self.worldgen_overrides, &overrides) {
            Ok(true) => {}
            Ok(false) => {
                self.mods.registrations.worldgen_dirty = false;
                self.worldgen_source.mod_packs = mod_packs;
                return;
            }
            Err(why) => {
                self.mods.registrations.worldgen_dirty = false;
                log::warn!(
                    "Horizon: the pack finder change reaches world generation when the world \
                     reopens: {why}"
                );
                return;
            }
        }
        match self.swap_generators(&overrides) {
            Ok(()) => {
                self.mods.registrations.worldgen_dirty = false;
                log::info!("Horizon: new chunks generate with the changed pack finders");
                self.worldgen_overrides = overrides;
                self.worldgen_source.mod_packs = mod_packs;
                self.debug_density.borrow_mut().clear();
                self.share_spawn_conditions();
                // The worldgen ids commands complete.
                self.sync_function_registries();
            }
            Err(e) => {
                if e.to_string() != "chunks were still being generated" {
                    self.mods.registrations.worldgen_dirty = false;
                }
                log::warn!(
                    "Horizon: the pack finder change reaches world generation when the world \
                     reopens: {e}"
                );
            }
        }
    }
}

/// The shapes of the world's levels: their dimension types, the world's
/// enabled data packs' over vanilla's. A type the codec refuses keeps the
/// vanilla shape, with a warning.
pub(super) fn level_shapes(overrides: &WorldgenOverrides) -> horizon_client::chunk::LevelShapes {
    use horizon_client::chunk::{LevelShape, LevelShapes};
    let mut shapes = LevelShapes::VANILLA;
    for level in [
        "minecraft:overworld",
        "minecraft:the_nether",
        "minecraft:the_end",
    ] {
        let shape = overrides.level_height(level).and_then(|h| {
            LevelShape::new(
                h.min_y,
                h.height,
                h.logical_height,
                h.has_skylight,
                h.has_ceiling,
            )
            .ok()
        });
        match shape {
            Some(shape) => *shapes.get_mut(level) = shape,
            None => log::warn!(
                "Horizon: data pack worldgen: the dimension type of {level} is not one the \
                 game accepts; the level keeps the vanilla build height"
            ),
        }
    }
    shapes
}

pub(super) fn make_streaming(
    res: &Resources,
    pack: &PackResources,
    options: &Options,
    settings: &Settings,
    world_root: &std::path::Path,
    dim: Dim,
    shape: horizon_client::chunk::LevelShape,
    seed: i64,
    overrides: &WorldgenOverrides,
    biomes: &Arc<Biomes>,
) -> Result<(Streaming, Arc<SaveDir>, Option<Arc<VanillaTerrain>>)> {
    let save = Arc::new(SaveDir::new(
        horizon_client::save::dimension_dir(world_root, dim.id()),
        shape,
    ));
    if dim == Dim::End {
        // Migrate before any chunk reader can cache the old block entities. A side file it
        // can't read stays where it is and costs only its old exits: the End still opens.
        if let Err(e) = save.migrate_end_gateway_exits() {
            log::warn!("Horizon: End gateway exits not migrated: {e}");
        }
    }
    let (streaming, locator) = make_streaming_over(
        &save, res, pack, options, settings, world_root, dim, shape, seed, overrides, biomes,
    )?;
    Ok((streaming, save, locator))
}

/// `make_streaming` over a level's own `SaveDir`: a level has one at a time.
pub(super) fn make_streaming_over(
    save: &Arc<SaveDir>,
    res: &Resources,
    pack: &PackResources,
    options: &Options,
    settings: &Settings,
    world_root: &std::path::Path,
    dim: Dim,
    shape: horizon_client::chunk::LevelShape,
    seed: i64,
    overrides: &WorldgenOverrides,
    biomes: &Arc<Biomes>,
) -> Result<(Streaming, Option<Arc<VanillaTerrain>>)> {
    let mut locator = None;
    let flat = (dim == Dim::Overworld)
        .then(|| horizon_client::save::world_gen_settings(world_root))
        .flatten()
        .and_then(|s| {
            horizon_client::flatgen::FlatTerrain::from_settings(
                &s,
                pack.assets.registry,
                biomes,
                shape,
            )
        });
    // `DebugLevelSource`: the overworld of the Debug preset.
    let debug = (dim == Dim::Overworld)
        .then(|| horizon_client::save::world_gen_settings(world_root))
        .flatten()
        .and_then(|s| {
            horizon_client::debugworld::DebugTerrain::from_settings(
                &s,
                pack.assets.registry,
                biomes,
                shape,
            )
        });
    // PlaceCommand.placeJigsaw/placeStructure generate directly, independently
    // of WorldOptions.generateStructures. Keep their flat locator available
    // even when automatic structure starts are disabled.
    let automatic_structures =
        horizon_client::save::WorldGen::read(world_root).is_none_or(|w| w.structures);
    let flat_settings = (dim == Dim::Overworld)
        .then(|| horizon_client::save::world_gen_settings(world_root))
        .flatten()
        .and_then(|s| horizon_client::flatgen::FlatTerrain::pipeline_settings(&s));
    // `adjustGenerationSettings`: a superflat world with features or lakes is decorated
    // whether or not its structures generate.
    let flat_decorates = flat_settings
        .as_ref()
        .is_some_and(|s| s.features || s.lakes);
    // A generator that cannot be built (a layer block the registry lacks, a level shorter
    // than the noise) leaves the world on its flat ground, as it was before.
    let flat_vanilla = flat_settings.and_then(|settings| {
        match VanillaTerrain::for_flat(
            &options.resources.join("worldgen"),
            overrides,
            pack.assets.registry,
            biomes,
            seed,
            &settings,
            automatic_structures,
        ) {
            Ok(mut terrain) => {
                terrain.add_mod_signs(res.facts());
                Some(Arc::new(terrain))
            }
            Err(e) => {
                log::warn!("Horizon: the superflat structures and features are unavailable: {e}");
                None
            }
        }
    });
    let mut streaming = if let Some(inner) = debug {
        Streaming::new(
            Arc::new(Persistent {
                inner: Arc::new(inner),
                save: save.clone(),
                registry: pack.assets.clone(),
                biomes: biomes.clone(),
            }),
            pack.context_with(biomes.clone()),
            res.threads(),
        )
    } else if let Some(inner) = flat_vanilla
        .as_ref()
        .filter(|_| automatic_structures || flat_decorates)
        .cloned()
    {
        if automatic_structures {
            inner.search_rings_behind();
        }
        inner.set_reference_file(world_root.join("data").join(format!(
            "horizon_structure_references_{}.json",
            dim.id().replace(':', "_")
        )));
        {
            let save = save.clone();
            inner.set_saved_references(Arc::new(move |name, x, z| {
                save.start_references(x, z, name)
            }));
        }
        locator = Some(inner.clone());
        Streaming::new(
            Arc::new(Persistent {
                inner,
                save: save.clone(),
                registry: pack.assets.clone(),
                biomes: biomes.clone(),
            }),
            pack.context_with(biomes.clone()),
            res.threads(),
        )
    } else if let Some(inner) = flat {
        // A superflat world that neither decorates nor generates structures: its
        // layers alone. Only manual commands use the locator.
        locator = flat_vanilla;
        Streaming::new(
            Arc::new(Persistent {
                inner: Arc::new(inner),
                save: save.clone(),
                registry: pack.assets.clone(),
                biomes: biomes.clone(),
            }),
            pack.context_with(biomes.clone()),
            res.threads(),
        )
    } else if options.test_terrain && dim == Dim::Overworld {
        let inner = Arc::new(TestTerrain::new(pack.assets.registry, res.biomes())?);
        Streaming::new(
            Arc::new(Persistent {
                inner,
                save: save.clone(),
                registry: pack.assets.clone(),
                biomes: biomes.clone(),
            }),
            pack.context_with(biomes.clone()),
            res.threads(),
        )
    } else {
        // WorldOptions.generateStructures, from the world's settings.
        let structures =
            horizon_client::save::WorldGen::read(world_root).is_none_or(|w| w.structures);
        let preset = horizon_client::save::WorldGen::preset(world_root);
        let saved_stem = horizon_client::save::world_gen_settings(world_root)
            .and_then(|s| s.get("dimensions")?.get(dim.id()).cloned())
            .map(|stem| horizon_client::scoreboard::tag_to_json(&stem));
        let mut inner = VanillaTerrain::for_world_with_settings(&options.resources.join("worldgen"), overrides, pack.assets.registry, biomes, seed, preset, dim.id(), structures, saved_stem.as_ref()).map_err(|e| {
                if overrides.is_empty() {
                    format!("{e}\nPrepare the worldgen bundle with the launcher, or: horizon-prepare --prepare")
                } else {
                    format!("{e}\nThe world's data packs change its world generation: one of them may not be made for this version")
                }
            })?;
        inner.add_mod_signs(res.facts());
        let inner = Arc::new(inner);
        if dim == Dim::Overworld && structures {
            inner.search_rings_behind();
        }
        // Chunks an older version saved: the new chunks around them blend in.
        if dim == Dim::Overworld {
            inner.set_old_world(Arc::new(horizon_client::old_world::SavedOldWorld::new(
                save.clone(),
                pack.assets.clone(),
                biomes.clone(),
                inner.generator_data().clone(),
            )));
        }
        inner.set_reference_file(world_root.join("data").join(format!(
            "horizon_structure_references_{}.json",
            dim.id().replace(':', "_")
        )));
        {
            let save = save.clone();
            inner.set_saved_references(Arc::new(move |name, x, z| {
                save.start_references(x, z, name)
            }));
        }
        locator = Some(inner.clone());
        Streaming::new(
            Arc::new(Persistent {
                inner,
                save: save.clone(),
                registry: pack.assets.clone(),
                biomes: biomes.clone(),
            }),
            pack.context_with(biomes.clone()),
            res.threads(),
        )
    };
    streaming.forced = save.load_forced_chunks();
    streaming.radius = settings.render_distance;
    streaming.biome_blend = settings.biome_blend;
    streaming.smooth_lighting = settings.smooth_lighting;
    streaming.cutout_leaves = settings.cutout_leaves;
    streaming.leaf_culling = settings
        .horizon
        .leaf_culling_effective(&settings.resource_packs);
    streaming.biome_zoom = BiomeZoom::new(obfuscate_seed(seed));
    streaming.sky_light = dim != Dim::Nether;
    streaming.nether_shading = dim == Dim::Nether;
    // A server draws nothing: neither the integrated server nor the
    // dedicated one meshes sections.
    streaming.mesh = options.execution_role.is_client();
    Ok((streaming, locator))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_panics_reach_the_client() {
        let loader = WorldLoader {
            handle: std::thread::spawn(|| panic!("broken world initialization")),
        };
        assert_eq!(
            loader.finish().err().unwrap().to_string(),
            "world initialization worker panicked"
        );
    }

    #[test]
    fn prepared_world_can_cross_threads() {
        fn send<T: Send>() {}
        send::<PreparedWorld>();
    }

    #[test]
    fn only_worldgen_an_open_world_can_take_applies_before_it_reopens() {
        let with = |entries: &[(&str, &str, &str)]| {
            let mut o = WorldgenOverrides::default();
            for (bundle, id, json) in entries {
                o.set(bundle, id, (*json).to_owned());
            }
            o
        };
        let ow = "minecraft:overworld";
        let vanilla = with(&[]);
        assert_eq!(worldgen_change(&vanilla, &vanilla), Ok(false));
        // What only new chunks are made from, added, changed and taken away.
        let ore = with(&[("features", "example:ore", "{}"), ("settings", ow, "{}")]);
        assert_eq!(worldgen_change(&vanilla, &ore), Ok(true));
        assert_eq!(worldgen_change(&ore, &vanilla), Ok(true));
        let stem = r#"{"type":"minecraft:overworld","generator":{"type":"minecraft:noise"}}"#;
        assert_eq!(
            worldgen_change(&vanilla, &with(&[("dimensions", ow, stem)])),
            Ok(true)
        );
        // What loaded chunks, the save and the players already hold.
        for refused in [
            ("biomes", "minecraft:plains", r#"{"temperature":2.0}"#),
            ("biomes", "example:new", "{}"),
            (
                "dimension_types",
                ow,
                r#"{"min_y":0,"height":256,"has_skylight":true}"#,
            ),
            (
                "dimensions",
                ow,
                r#"{"type":"minecraft:overworld_caves","generator":{}}"#,
            ),
        ] {
            let pack = with(&[refused]);
            assert!(worldgen_change(&vanilla, &pack).is_err(), "{refused:?}");
            assert!(worldgen_change(&pack, &vanilla).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn a_stopped_mods_pack_stays_until_the_world_reopens() {
        let packs = |ids: &[&str]| -> Vec<String> { ids.iter().map(|s| s.to_string()).collect() };
        let old = packs(&["mod/alive/ores", "mod/dead/caves"]);
        let runs = |id: &str| id == "alive";
        assert_eq!(orphaned_pack(&old, &old, runs), None);
        // Unregistered by a mod that runs: a change like any other.
        assert_eq!(orphaned_pack(&old, &packs(&["mod/dead/caves"]), runs), None);
        assert_eq!(
            orphaned_pack(&old, &packs(&["mod/alive/ores", "mod/alive/new"]), runs),
            Some("mod/dead/caves")
        );
    }

    #[test]
    fn saved_mod_worldgen_entries_merge_into_the_engine_bundles() {
        let dir = std::env::temp_dir().join(format!(
            "horizon-mod-worldgen-merge-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let world = dir.join("world");
        let file = horizon_mods::WorldgenFile {
            version: horizon_mods::WORLDGEN_SAVE_VERSION,
            entries: horizon_mods::WorldgenKind::ALL
                .iter()
                .enumerate()
                .map(|(i, kind)| horizon_mods::WorldgenEntry {
                    kind: *kind,
                    id: format!("mod:entry{i}"),
                    json: format!("{{\"n\":{i}}}"),
                    owner: "mod".into(),
                })
                .collect(),
            sites: Vec::new(),
        };
        let path = world.join(horizon_mods::WORLDGEN_FILE);
        file.write(&path).unwrap();
        let mut overrides = horizon_world::worldgen::overrides::WorldgenOverrides::default();
        merge_mod_worldgen(&mut overrides, saved_mod_worldgen(&world).as_ref());
        for (i, kind) in horizon_mods::WorldgenKind::ALL.iter().enumerate() {
            let id = format!("mod:entry{i}");
            let json = format!("{{\"n\":{i}}}");
            assert_eq!(
                overrides.entries(kind.bundle()).collect::<Vec<_>>(),
                vec![(id.as_str(), json.as_str())],
                "{kind:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
