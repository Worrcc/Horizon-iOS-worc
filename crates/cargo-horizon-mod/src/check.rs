//! `cargo horizon-mod check <file>`: what the registry checks of a submission,
//! run anywhere: its kind's own checks (docs/api/mod-index.md), its signature
//! when given a key, and for a mod a trial run in the sandbox: it must start,
//! survive ticks, frames, a chat line and each of its commands (a server mod:
//! a player joining, chatting, typing them and leaving), and import no more
//! than its capabilities.
use horizon_mods::{
    Clock, GameMode, Mods, Output, Package, Player, ServerPlayer, Snapshot, Status,
    index::{self, Facts, Kind},
    manifest::component_imports,
};
use serde_json::{Value, json};
use std::path::Path;

/// How long the trial run plays: two seconds of game.
const TICKS: u64 = 40;
const FRAMES_PER_TICK: u64 = 3;

pub struct Report {
    pub kind: Kind,
    pub facts: Facts,
    pub sha256: String,
    pub size: u64,
    pub signed: bool,
    /// A mod has code to run (a content mod may have none).
    pub code: bool,
    /// The data packs a mod lists.
    pub datapacks: Vec<String>,
    /// A mod's component imports.
    pub imports: Vec<String>,
    /// A mod's commands, each run once.
    pub commands: Vec<String>,
    /// What the mod showed during the trial run.
    pub output: Vec<String>,
}

impl Report {
    pub fn json(&self) -> Value {
        let requires: Vec<Value> = self
            .facts
            .requires
            .iter()
            .map(|r| json!({"id": r.id, "version": r.version, "sha256": r.sha256}))
            .collect();
        json!({
            "kind": self.kind.name(),
            "id": self.facts.id,
            "version": self.facts.version,
            "api": self.facts.api,
            "side": self.facts.side,
            "capabilities": self.facts.capabilities,
            "storage_mb": self.facts.storage_mb,
            "api_level": self.facts.api_level,
            "game": self.facts.game,
            "requires": requires,
            "sha256": self.sha256,
            "size": self.size,
            "signed": self.signed,
            "code": self.code,
            "datapacks": self.datapacks,
            "imports": self.imports,
            "commands": self.commands,
            "output": self.output,
        })
    }

    pub fn text(&self) -> String {
        let f = &self.facts;
        let mut out = format!(
            "{} {} ({}",
            f.id.as_deref().unwrap_or("resource pack"),
            f.version.as_deref().unwrap_or(""),
            self.kind.name()
        );
        if let Some(side) = f.side {
            let side = serde_json::to_value(side).unwrap_or_default();
            out += &format!(", API {}, {}", f.api, side.as_str().unwrap_or("?"));
        } else if self.kind == Kind::Shader {
            out += &format!(", shader API {}", f.api);
        } else if !f.api.is_empty() {
            out += &format!(", format {}", f.api);
        }
        if let Some(game) = &f.game {
            out += &format!(", for {game}");
        }
        let signed = if self.signed {
            "signature verified"
        } else {
            "unsigned"
        };
        out += &format!(
            ")\n  {} bytes, SHA-256 {}, {signed}\n",
            self.size, self.sha256
        );
        if let Some(level) = f.api_level {
            out += &format!("  needs mod API level {level} or newer\n");
        }
        for c in &f.capabilities {
            out += &format!("  may {}\n", c.describe_with_storage(f.storage_mb));
        }
        for r in &f.requires {
            out += &format!("  needs {} {} ({})\n", r.id, r.version, &r.sha256[..12]);
        }
        if !self.datapacks.is_empty() {
            out += &format!("  data packs: {}\n", self.datapacks.join(", "));
        }
        if self.kind == Kind::NativeMod {
            out += "  native source: unsandboxed; not executed by the registry check. Compile and test against the exact pinned Horizon and Mixins revisions before review.\n";
        }
        if self.kind == Kind::Mod && !self.code {
            let content = f
                .capabilities
                .contains(&horizon_mods::Capability::Registries);
            out += match (content, self.datapacks.is_empty()) {
                (_, true) => "  no code: content only, nothing to run\n",
                (true, false) => "  no code: content and data packs, nothing to run\n",
                (false, false) => "  no code: data packs only, nothing to run\n",
            };
        } else if self.kind == Kind::Mod {
            let commands = if self.commands.is_empty() {
                String::new()
            } else {
                format!(", /{}", self.commands.join(", /"))
            };
            out += &format!(
                "  trial run: started, {TICKS} ticks, {} frames, a chat line{commands}: ok\n",
                TICKS * FRAMES_PER_TICK
            );
        }
        out
    }
}

/// The kind a file's extension says.
pub fn kind_of(path: &Path) -> Option<Kind> {
    match path.extension()?.to_str()? {
        "hmod" => Some(Kind::Mod),
        "hnmod" => Some(Kind::NativeMod),
        "hpack" => Some(Kind::Modpack),
        "zip" => Some(horizon_mods::index::zip_kind(path)),
        "hshader" => Some(Kind::Shader),
        _ => None,
    }
}

/// Checks the file at `path` as `kind`; `key` and `signature` (the
/// `.minisig` text) check its signature.
pub fn check(
    path: &Path,
    kind: Kind,
    key: Option<&str>,
    signature: Option<&str>,
) -> Result<Report, String> {
    let size = std::fs::metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .len();
    if size > index::MAX_FILE {
        return Err(format!("over {} MiB", index::MAX_FILE >> 20));
    }
    index::open(&kind)?;
    let facts = index::inspect(&kind, path)?;
    let signed = match (key, signature) {
        (Some(key), Some(sig)) => {
            index::verify_signature(key, sig, path)?;
            true
        }
        (None, None) => false,
        _ => return Err("--key and --signature go together".into()),
    };
    let mut report = Report {
        kind,
        facts,
        sha256: index::sha256_file(path)?,
        size,
        signed,
        code: false,
        datapacks: Vec::new(),
        imports: Vec::new(),
        commands: Vec::new(),
        output: Vec::new(),
    };
    if matches!(report.kind, Kind::Mod | Kind::NativeMod)
        && Package::has_manifest(path)
        && let Ok(package) = Package::read(path)
    {
        report.datapacks = package.manifest.datapacks;
    }
    if report.kind == Kind::Mod {
        trial_run(path, &mut report)?;
    }
    Ok(report)
}

/// Runs a mod in the sandbox, as the game does, from a scratch copy so its
/// storage lands in a folder removed afterwards. A content mod has no code to
/// run: `inspect` already read its content as the game does.
fn trial_run(path: &Path, report: &mut Report) -> Result<(), String> {
    let package = Package::read(path)?;
    let Some(wasm) = package.wasm.as_deref() else {
        return Ok(());
    };
    report.code = true;
    report.imports = component_imports(wasm)?;
    package.manifest.check_code_imports(
        report.imports.iter().map(String::as_str),
        &horizon_mods::api_level::imports(wasm)?,
    )?;
    let dir = std::env::temp_dir().join(format!("horizon-mod-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let copy = dir.join("mod.hmod");
    let result = std::fs::copy(path, &copy)
        .map_err(|e| e.to_string())
        .and_then(|_| play(&copy, report));
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn play(path: &Path, report: &mut Report) -> Result<(), String> {
    let mut mods = Mods::load(&[path.to_path_buf()], |_| true, |_| false);
    let failed = |mods: &Mods| match &mods.entries()[0].status {
        Status::Failed(reason) => Some(reason.clone()),
        _ => None,
    };
    if let Some(reason) = failed(&mods) {
        return Err(format!("it didn't start: {reason}"));
    }
    let client: Vec<String> = mods.commands().map(str::to_owned).collect();
    let server: Vec<String> = mods.server_commands().map(|c| c.name.clone()).collect();
    report.commands = [client.clone(), server.clone()].concat();
    // A server mod plays with one player on, who joins, chats and leaves.
    let steve = ServerPlayer {
        id: "00000000-0000-4000-8000-000000000001".into(),
        name: "Steve".into(),
        x: 0.5,
        y: 64.0,
        z: 0.5,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.0,
    };
    // Shared authoritative counts for inventory calls during the resource-free trial.
    let inventories = horizon_mods::testing::InventoryFixture {
        players: [(steve.id.clone(), false)].into(),
        ..Default::default()
    };
    mods.lend_inventories(Box::new(inventories));
    let snapshot = |t: u64| Snapshot {
        player: Some(Player {
            x: 0.5 + t as f64 * 0.1,
            y: 64.0,
            z: 0.5,
            yaw: 90.0,
            pitch: 0.0,
            health: 20.0,
            food: 20,
            dimension: "minecraft:overworld".into(),
        }),
        clock: Some(Clock {
            game_time: t,
            day_time: 1000 + t,
        }),
        players: vec![steve.clone()],
        game_rules: [("mob_griefing".into(), "true".into())].into(),
        difficulty: "normal".into(),
        world_times: [
            "minecraft:overworld",
            "minecraft:the_nether",
            "minecraft:the_end",
        ]
        .into_iter()
        .map(|dimension| {
            (
                dimension.into(),
                horizon_mods::WorldTime {
                    day_time: 1000 + t,
                    game_time: t,
                    is_day: dimension == "minecraft:overworld",
                    raining: false,
                    thundering: false,
                },
            )
        })
        .collect(),
        // The GUI of a 1280 x 720 window at scale 3.
        gui_size: (427.0, 240.0),
        ..Snapshot::default()
    };
    mods.set_snapshot(snapshot(0));
    mods.player_joined(&steve);
    for t in 0..TICKS {
        mods.set_snapshot(snapshot(t));
        mods.tick(t);
        mods.server_tick(t);
        for _ in 0..FRAMES_PER_TICK {
            mods.frame(1.0 / 60.0);
        }
    }
    mods.chat("<Steve> hello");
    mods.player_chat(&steve, "hello");
    for name in &client {
        mods.command(name);
    }
    for name in &server {
        mods.server_command(&steve, name);
    }
    mods.set_snapshot(Snapshot::default());
    mods.player_left(&steve);
    for out in mods.drain() {
        report.output.push(match out {
            Output::PlayerVelocity { player, .. } => format!("queued a velocity for {player}"),
            Output::HurtMobAs { player, mob, amount, .. } => {
                format!("queued {amount} damage on mob {mob} by {player}")
            }
            Output::IgniteMob { mob, ticks } => format!("queued {ticks} fire ticks on mob {mob}"),
            Output::PlayerLightning { player, .. } => format!("queued lightning by {player}"),
            Output::PushItem { item, .. } => format!("queued a push for item {item}"),
            Output::PlayerSetHealth { player, health } => {
                format!("queued health {health} for {player}")
            }
            Output::PlayerHurt { player, amount, .. } => {
                format!("queued {amount} damage for {player}")
            }
            Output::PlayerSetFood { player, food, .. } => {
                format!("queued food {food} for {player}")
            }
            Output::PlayerGiveExperience { player, points } => {
                format!("queued {points} experience for {player}")
            }
            Output::PlayerGiveLevels { player, levels } => {
                format!("queued {levels} levels for {player}")
            }
            Output::PlayerClearEffects { player, ids } => {
                format!("queued clearing {} effects for {player}", ids.len())
            }
            Output::PlaySoundTo { player, sound } => {
                format!("queued sound {} for {player}", sound.name)
            }
            Output::SpawnParticles { particles, .. } => {
                format!("queued particles {}", particles.name)
            }
            Output::Explode { radius, .. } => format!("queued explosion r{radius}"),
            Output::MakeBlockFall { pos, .. } => format!("queued falling block at {pos:?}"),
            Output::Menu(operation) => format!("queued menu: {operation:?}"),
            Output::Bag(op) => format!("queued bag work: {op:?}"),
            Output::BlockDataWrite(plan) => format!("queued block data for {}", plan.mod_id),
            Output::BlockEntityWrite(plan) => {
                format!("queued block entity {:?} at {:?}", plan.op, plan.pos)
            }
            Output::BreakProgress { pos, stage, .. } => {
                format!("queued break progress {pos:?}: {stage}")
            }
            Output::AttributeModifier {
                mob, id, change, ..
            } => format!("queued attribute modifier {id} on mob {mob}: {change:?}"),
            Output::StorageMove(plan) => format!("reserved {} items for transfer", plan.count),
            Output::StorageDataWrite(plan) => format!("queued stack data for {}", plan.mod_id),
            Output::GiveItemWithData { item, count, .. } => {
                format!("queued giving {count} {item} with data")
            }
            Output::GiveItemWithComponents { stack, .. } => {
                format!(
                    "queued giving {} {} with components",
                    stack.count, stack.item
                )
            }
            Output::ContainerUpgrade(plan) => {
                format!(
                    "queued container upgrade to {} at {:?}",
                    plan.to_state, plan.pos
                )
            }
            Output::MachineStackWrite(plan) => {
                format!("queued {} machine slot write(s)", plan.changes.len())
            }
            Output::TellRich { player, .. } => format!("queued a rich message for {player}"),
            Output::TransferGroup(legs) => {
                format!("queued atomic group of {} item transfers", legs.len())
            }
            Output::FluidChange(plan) => format!("queued fluid operation {:?}", plan.action),
            Output::ItemTransfer(plan) => {
                format!("queued a transfer of up to {} item(s)", plan.amount)
            }
            Output::EnergyChange(plan) => {
                format!("queued {:?} of {} energy", plan.kind, plan.amount)
            }
            Output::NetMessage(message) => {
                format!(
                    "queued net message {} ({} bytes)",
                    message.name,
                    message.data.len()
                )
            }
            Output::SpawnItemWithData { item, count, .. } => {
                format!("queued dropping {count} {item} with data")
            }
            Output::Channel { name, data, .. } => format!("channel {name}: {} bytes", data.len()),
            Output::Chat { text, .. } => format!("chat: {text}"),
            Output::Tell { text, .. } => format!("tell: {text}"),
            Output::Broadcast { text, .. } => format!("broadcast: {text}"),
            Output::Feedback { text, error } | Output::Reply { text, error, .. } => {
                format!("{}: {text}", if error { "error" } else { "feedback" })
            }
            Output::Command { line } => format!("command: /{line}"),
            Output::ModQuietCommands { lines, .. } => {
                format!("{} quiet server-mod command(s)", lines.len())
            }
            Output::QuietCommands { lines, .. } => {
                format!("{} quiet command(s)", lines.len())
            }
            Output::Stopped { reason, .. } => return Err(format!("it stopped: {reason}")),
            Output::SetBlocks {
                dimension, blocks, ..
            } => {
                format!("set {} block(s) in {dimension}", blocks.len())
            }
            Output::OpenChat { text, .. } => format!("opened chat with: {text}"),
            Output::ClientChatSend { text, .. } => format!("sent chat as the player: {text}"),
            Output::ClientChatSendCommand { line, .. } => {
                format!("sent a command as the player: /{line}")
            }
            Output::BreakBlocksAs { player, blocks, .. } => {
                format!("broke {} block(s) as {player}", blocks.len())
            }
            Output::SetLootTable { table, pos, .. } => {
                format!(
                    "gave the container at {} {} {} loot table {table}",
                    pos.0, pos.1, pos.2
                )
            }
            Output::PlayerEffect { player, effect } => {
                format!(
                    "effect {} on {player}: {} s, amplifier {}",
                    effect.id, effect.seconds, effect.amplifier
                )
            }
            Output::SetContainer { pos, slots, .. } => {
                format!(
                    "set {} container slots at {} {} {}",
                    slots.len(),
                    pos.0,
                    pos.1,
                    pos.2
                )
            }
            Output::MobEffect { mob, change } => format!("effect {} on mob {mob}", change.id),
            Output::MobPush { mob, .. } => format!("pushed mob {mob}"),
            Output::PlayerHeal { player, amount } => format!("healed {player} by {amount}"),
            Output::SpawnItem { item, count, .. } => format!("dropped {count} {item}"),
            Output::Tame { mob, .. } => format!("tamed mob {mob}"),
            Output::DamageItem { player, amount, .. } => {
                format!("damaged {player}'s held item by {amount}")
            }
            Output::Strike { mob, .. } => format!("strike from mob {mob}"),
            Output::PlayerKnockback { player, .. } => format!("knockback on {player}"),
            Output::PlayerPush { player, .. } => format!("pushed {player}"),
            Output::PlayerTeleport { player, .. } => format!("teleported {player}"),
            Output::PlaySound { sound, .. } => format!("played {}", sound.name),
            Output::ClientFxParticles {
                sprite_set, count, ..
            } => {
                format!("spawned {count} particle(s) of {sprite_set}")
            }
            Output::ClientFxSound { event, .. } => format!("played {event}"),
            Output::ClientFxAmbient { event, .. } => match event {
                Some(event) => format!("looped {event}"),
                None => "stopped its ambient layer".to_string(),
            },
            Output::ClientFxMixer { gains, .. } => {
                format!("set mixer gains {gains:?}")
            }
            Output::Ride { rider, vehicle } => match vehicle {
                Some(v) => format!("seated mob {rider} on mob {v}"),
                None => format!("let mob {rider} off its vehicle"),
            },
            Output::SetSpawner { entity, pos, .. } => {
                format!(
                    "set the spawner at {} {} {} to {entity}",
                    pos.0, pos.1, pos.2
                )
            }
            Output::PlaceStructure { id, pos, .. } => {
                format!("placed structure {id} at {} {} {}", pos.0, pos.1, pos.2)
            }
            Output::Orders { orders, .. } => format!("gave {} mob order(s)", orders.len()),
            Output::EntityClass { mod_id, class } => {
                format!(
                    "registered entity class {mod_id}:{} from {}",
                    class.name, class.template
                )
            }
            Output::EntityClassRemoved { mod_id, name } => {
                format!("removed entity class {mod_id}:{name}")
            }
            Output::RegistryEditsChanged => "registry edits changed".to_string(),
            Output::WearablesCleared { mod_id, stacks } => {
                format!("cleared wearables for {mod_id}: {} stacks returned", stacks.len())
            }
            Output::Spawn { kind, .. } => format!("spawned {kind}"),
            Output::OpenScreen { .. } => "opened a screen".to_string(),
            Output::CloseScreen { .. } => "closed its screen".to_string(),
            Output::ScreenPress { screen, widget, .. } => {
                format!("pressed widget {widget} on screen {screen}")
            }
            Output::ScreenClose { screen, .. } => format!("closed screen {screen}"),
            Output::PlaceRecipe { book_id, all } => {
                format!("placed recipe {book_id}{}", if all { " (all)" } else { "" })
            }
            Output::Give { item, count, .. } => format!("gave {count} {item}"),
            Output::Shake { strength, seconds } => {
                format!("shook the camera: {strength:.2} for {seconds:.1} s")
            }
        });
    }
    let shapes = mods.hud_shapes().count();
    if shapes > 0 {
        report.output.push(format!("drew {shapes} HUD shape(s)"));
    }
    match failed(&mods) {
        Some(reason) => Err(format!("it stopped: {reason}")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../horizon-mods/tests/index")
            .join(name)
    }

    #[test]
    fn checks_each_kind_its_own_way() {
        let pack = fixture("cozy-1.0.0.hpack");
        let report = check(&pack, kind_of(&pack).unwrap(), None, None).unwrap();
        assert_eq!(report.facts.requires[0].id, "coords_hud");
        assert!(
            report
                .text()
                .contains("cozy 1.0.0 (modpack, format 1, for 26.3)")
        );
        // The fixture mod's code is a stand-in: its manifest reads, its run fails.
        let hmod = fixture("coords_hud-0.1.0.hmod");
        let key = std::fs::read_to_string(fixture("test.pub")).unwrap();
        let sig = std::fs::read_to_string(fixture("coords_hud-0.1.0.hmod.minisig")).unwrap();
        let key = key.lines().last().unwrap();
        let e = check(&hmod, Kind::Mod, Some(key), Some(&sig))
            .err()
            .unwrap();
        assert!(e.contains("didn't start"), "{e}");
        let e = check(
            &hmod,
            Kind::Mod,
            Some(key),
            Some("untrusted comment: x\nRUQ=\n"),
        )
        .err()
        .unwrap();
        assert!(e.contains("signature"), "{e}");
        let e = check(&pack, Kind::Shader, None, None).err().unwrap();
        assert!(e.contains("horizon-shaders.toml"), "{e}");
        assert!(check(&pack, Kind::Mod, None, None).is_err());
    }

    #[test]
    fn reports_the_declared_disk_permission() {
        let mut report = check(&fixture("cozy-1.0.0.hpack"), Kind::Modpack, None, None).unwrap();
        report.facts.capabilities = vec![horizon_mods::Capability::Storage];
        report.facts.storage_mb = Some(1024);
        assert!(report.text().contains("may save up to 1024 MB to disk"));
        assert_eq!(report.json()["storage_mb"], 1024);
    }
}
