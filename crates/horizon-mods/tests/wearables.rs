//! Behavioural tests for API 80 wearables slots: transfers, persistence, trap,
//! capability denial and old server components.
use horizon_mods::{
    GameMode, MachineStack, Mods, Output, Package, PlayerInventories, Runs, ServerPlayer, Snapshot,
    Status, manifest::componentize,
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, OnceLock},
};

const NORMAL_ID: &str = "wearables_fixture";
const TRAP_ID: &str = "wearables_trap";
const LEGACY_ID: &str = "server_state_legacy";

struct Packages {
    normal: Vec<u8>,
    trap: Vec<u8>,
    denied: Vec<u8>,
    legacy: Vec<u8>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target"))
        .join("wearables-fixture")
}

fn build_wasm(dir: &str, features: Option<&str>) -> Vec<u8> {
    let root = root();
    let target = target_dir();
    let mut cmd = Command::new(env!("CARGO"));
    cmd.current_dir(&root)
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TARGET_DIR", &target)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(root.join("fixtures/ports").join(dir).join("Cargo.toml"));
    if let Some(features) = features {
        cmd.args(["--features", features]);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "building {dir} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let crate_name = format!("port_{}.wasm", dir.replace('-', "_"));
    fs::read(
        target
            .join("wasm32-unknown-unknown/release")
            .join(crate_name),
    )
    .unwrap()
}

fn packages() -> &'static Packages {
    static PACKAGES: OnceLock<Packages> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        let root = root();
        let normal_manifest =
            fs::read_to_string(root.join("fixtures/ports/wearables/horizon-mod.toml")).unwrap();
        let normal_core = build_wasm("wearables", None);
        let normal =
            Package::write(&normal_manifest, &componentize(&normal_core).unwrap()).unwrap();
        let denied_manifest = normal_manifest
            .replace(
                "capabilities = [\"wearables\", \"storage\", \"players\", \"channel\"]",
                "capabilities = [\"storage\", \"players\", \"channel\"]",
            )
            .replace(
                "experimental = [\"wearables\", \"storage\", \"players\", \"channel\"]",
                "experimental = [\"storage\", \"players\", \"channel\"]",
            );
        let denied =
            Package::write(&denied_manifest, &componentize(&normal_core).unwrap()).unwrap();
        let trap_core = build_wasm("wearables", Some("trap"));
        let trap_manifest = normal_manifest.replace(
            &format!("id = \"{NORMAL_ID}\""),
            &format!("id = \"{TRAP_ID}\""),
        );
        let trap = Package::write(&trap_manifest, &componentize(&trap_core).unwrap()).unwrap();
        let legacy_manifest =
            fs::read_to_string(root.join("fixtures/ports/server-state-legacy/horizon-mod.toml"))
                .unwrap();
        let legacy_core = build_wasm("server-state-legacy", None);
        let legacy =
            Package::write(&legacy_manifest, &componentize(&legacy_core).unwrap()).unwrap();
        Packages {
            normal,
            trap,
            denied,
            legacy,
        }
    })
}

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "horizon-wearables-{name}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn path(&self, id: &str) -> PathBuf {
        self.0.join(format!("{id}.hmod"))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Debug, PartialEq)]
struct TestStack {
    item: String,
    count: u32,
    components: Option<Vec<u8>>,
}

#[derive(Default)]
struct InventoryData {
    stacks: Vec<TestStack>,
    tags: HashMap<String, HashSet<String>>,
}

#[derive(Clone, Default)]
struct TestInventories(Arc<Mutex<InventoryData>>);

impl TestInventories {
    fn with_stacks(stacks: Vec<TestStack>) -> Self {
        let mut tags = HashMap::new();
        tags.insert(
            "minecraft:head_armor".to_owned(),
            ["minecraft:diamond_helmet", "minecraft:iron_helmet"]
                .into_iter()
                .map(str::to_owned)
                .collect::<HashSet<_>>(),
        );
        Self(Arc::new(Mutex::new(InventoryData { stacks, tags })))
    }
    fn stacks(&self) -> Vec<TestStack> {
        self.0.lock().unwrap().stacks.clone()
    }
}

fn known_item(item: &str) -> bool {
    matches!(
        item,
        "minecraft:diamond_helmet" | "minecraft:iron_helmet" | "minecraft:stick"
    )
}

impl PlayerInventories for TestInventories {
    fn take_item(&mut self, player: &str, item: &str, count: u32) -> Result<u32, String> {
        if player != "alice" {
            return Err(format!("no online player {player}"));
        }
        let mut data = self.0.lock().unwrap();
        let taken = data
            .stacks
            .iter_mut()
            .find(|s| s.item == item && s.count > 0)
            .map(|s| {
                let n = s.count.min(count);
                s.count -= n;
                n
            })
            .unwrap_or(0);
        data.stacks.retain(|s| s.count > 0);
        Ok(taken)
    }
    fn give_item(&mut self, player: &str, item: &str, count: u32) -> Result<(), String> {
        if player != "alice" {
            return Err(format!("no online player {player}"));
        }
        self.0.lock().unwrap().stacks.push(TestStack {
            item: item.to_owned(),
            count,
            components: None,
        });
        Ok(())
    }
    fn wearable_item_allowed(&self, item: &str, tags: &[String]) -> Result<bool, String> {
        if !known_item(item) {
            return Err(format!("unknown item {item}"));
        }
        let data = self.0.lock().unwrap();
        for tag in tags {
            let members = data
                .tags
                .get(tag)
                .ok_or_else(|| format!("unknown item tag {tag}"))?;
            if members.contains(item) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn take_wearable_stack(
        &mut self,
        player: &str,
        item: &str,
        count: u32,
    ) -> Result<Option<MachineStack>, String> {
        if player != "alice" {
            return Err(format!("no online player {player}"));
        }
        let mut data = self.0.lock().unwrap();
        let Some(pos) = data
            .stacks
            .iter()
            .position(|s| s.item == item && s.count > 0)
        else {
            return Ok(None);
        };
        let taken = data.stacks[pos].count.min(count);
        let stack = MachineStack {
            item: item.to_owned(),
            count: taken,
            components: data.stacks[pos].components.clone(),
        };
        data.stacks[pos].count -= taken;
        data.stacks.retain(|s| s.count > 0);
        Ok(Some(stack))
    }
    fn give_wearable_stack(&mut self, player: &str, stack: MachineStack) -> Result<(), String> {
        if player != "alice" {
            return Err(format!("no online player {player}"));
        }
        self.0.lock().unwrap().stacks.push(TestStack {
            item: stack.item,
            count: stack.count,
            components: stack.components,
        });
        Ok(())
    }
}

fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        dimension: "minecraft:overworld".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        game_mode: GameMode::Survival,
        health: 20.,
    }
}

fn load_packages(
    temp: &Temp,
    packages: &[(&str, &[u8])],
    inventories: Option<TestInventories>,
) -> Mods {
    let mut paths = Vec::new();
    for (name, bytes) in packages {
        let path = temp.path(name);
        fs::write(&path, bytes).unwrap();
        paths.push(path);
    }
    let mut mods = Mods::load_for(Runs::Server, &paths, |_| true, |_| false);
    assert!(
        mods.entries().iter().all(|e| e.status == Status::Running),
        "{:?}",
        mods.entries()
            .iter()
            .map(|e| (e.manifest.as_ref().map(|m| m.id.clone()), &e.status))
            .collect::<Vec<_>>()
    );
    mods.set_snapshot(Snapshot {
        tick: 1,
        players: vec![player()],
        ..Default::default()
    });
    if let Some(inventories) = inventories {
        mods.lend_inventories(Box::new(inventories));
    }
    mods.drain();
    mods
}

fn command(mods: &mut Mods, line: &str) -> String {
    assert!(mods.server_command(&player(), line), "no mod owned {line}");
    let outputs = mods.drain();
    for output in outputs {
        if let Output::Reply { text, .. } = output {
            return text;
        }
    }
    panic!("no reply for {line}");
}

#[test]
fn wearables_register_equip_unequip_preserve_components_and_tags() {
    let temp = Temp::new("basic");
    let p = packages();
    let inv = TestInventories::with_stacks(vec![
        TestStack {
            item: "minecraft:diamond_helmet".into(),
            count: 1,
            components: Some(vec![1, 2, 3, 4]),
        },
        TestStack {
            item: "minecraft:stick".into(),
            count: 5,
            components: None,
        },
    ]);
    let mut mods = load_packages(&temp, &[(NORMAL_ID, &p.normal)], Some(inv.clone()));
    assert_eq!(command(&mut mods, "wear register-demo"), "ok:1");
    assert_eq!(command(&mut mods, "wear slots"), "ok:1:0=;1:1=");

    assert_eq!(
        command(&mut mods, "wear equip charm 0 minecraft:diamond_helmet 1"),
        "ok:minecraft:diamond_helmet x1 4:1"
    );
    assert_eq!(
        inv.stacks(),
        vec![TestStack {
            item: "minecraft:stick".into(),
            count: 5,
            components: None,
        }]
    );
    assert_eq!(
        command(&mut mods, "wear slots"),
        "ok:1:0=minecraft:diamond_helmet x1 4:1;1:1="
    );

    // Tag refusal and slot allocation errors leave the inventory and slots untouched.
    assert_eq!(
        command(&mut mods, "wear equip charm 1 minecraft:stick 1"),
        "err:item minecraft:stick does not fit slot charm"
    );
    assert_eq!(
        command(&mut mods, "wear equip charm 0 minecraft:diamond_helmet 1"),
        "err:slot charm[0] is not empty"
    );
    assert_eq!(inv.stacks().len(), 1);
    assert_eq!(
        command(&mut mods, "wear slots"),
        "ok:1:0=minecraft:diamond_helmet x1 4:1;1:1="
    );
    // The same kind again is what a restarting mod asks for while it is worn.
    assert_eq!(
        command(&mut mods, "wear register charm 2 minecraft:head_armor 1"),
        "ok:1"
    );
    for change in ["1 minecraft:head_armor 1", "2 none 1", "2 minecraft:head_armor 2"] {
        assert!(
            command(&mut mods, &format!("wear register charm {change}"))
                .starts_with("err:slot kind charm holds items")
        );
    }
    assert!(
        command(&mut mods, "wear unregister charm").starts_with("err:slot kind charm holds items")
    );

    assert_eq!(
        command(&mut mods, "wear unequip charm 0 1"),
        "ok:minecraft:diamond_helmet x1 4:1"
    );
    assert_eq!(command(&mut mods, "wear slots"), "ok:1:0=;1:1=");
    assert!(
        inv.stacks()
            .iter()
            .any(|s| s.item == "minecraft:diamond_helmet"
                && s.count == 1
                && s.components == Some(vec![1, 2, 3, 4]))
    );
    assert_eq!(command(&mut mods, "wear unregister charm"), "ok");
    assert_eq!(command(&mut mods, "wear slots"), "ok:");
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn wearables_persist_across_reload_and_split_existing_stacks() {
    let temp = Temp::new("persist");
    let p = packages();
    let inv = TestInventories::with_stacks(vec![
        TestStack {
            item: "minecraft:iron_helmet".into(),
            count: 3,
            components: Some(vec![7, 8]),
        },
        TestStack {
            item: "minecraft:stick".into(),
            count: 1,
            components: None,
        },
    ]);
    {
        let mut mods = load_packages(&temp, &[(NORMAL_ID, &p.normal)], Some(inv.clone()));
        assert_eq!(command(&mut mods, "wear register ring 1 none 2"), "ok:1");
        assert_eq!(
            command(&mut mods, "wear equip ring 0 minecraft:iron_helmet 2"),
            "ok:minecraft:iron_helmet x2 2:7"
        );
        assert!(
            inv.stacks()
                .iter()
                .any(|s| s.item == "minecraft:iron_helmet" && s.count == 1)
        );
        // Bad registration changes nothing.
        assert!(
            command(&mut mods, "wear register 'bad' 1 minecraft:head_armor 3").starts_with("err:")
        );
        assert!(command(&mut mods, "wear register other 9 none 3").starts_with("err:"));
        assert_eq!(
            command(&mut mods, "wear slots"),
            "ok:1:0=minecraft:iron_helmet x2 2:7"
        );
    }

    // A fresh server process reloads the saved slot state and moves it back with
    // components intact into a fresh inventory.
    let fresh = TestInventories::with_stacks(vec![TestStack {
        item: "minecraft:stick".into(),
        count: 1,
        components: None,
    }]);
    let mut mods = load_packages(&temp, &[(NORMAL_ID, &p.normal)], None);
    assert_eq!(
        command(&mut mods, "wear slots"),
        "ok:1:0=minecraft:iron_helmet x2 2:7"
    );
    mods.lend_inventories(Box::new(fresh.clone()));
    assert_eq!(
        command(&mut mods, "wear unequip ring 0 1"),
        "ok:minecraft:iron_helmet x1 2:7"
    );
    assert_eq!(
        command(&mut mods, "wear slots"),
        "ok:1:0=minecraft:iron_helmet x1 2:7"
    );
    assert_eq!(
        command(&mut mods, "wear unequip ring 0 5"),
        "ok:minecraft:iron_helmet x1 2:7"
    );
    assert_eq!(command(&mut mods, "wear slots"), "ok:1:0=");
    let returned: Vec<_> = fresh
        .stacks()
        .into_iter()
        .filter(|s| s.item == "minecraft:iron_helmet")
        .collect();
    assert_eq!(returned.len(), 2);
    assert!(
        returned
            .iter()
            .all(|s| s.count == 1 && s.components == Some(vec![7, 8]))
    );
}

#[test]
fn wearables_trap_discards_outputs_and_stops_only_that_mod() {
    let temp = Temp::new("trap");
    let p = packages();
    let mut mods = load_packages(
        &temp,
        &[(TRAP_ID, &p.trap), (NORMAL_ID, &p.normal)],
        Some(TestInventories::with_stacks(Vec::new())),
    );
    assert!(mods.server_command(&player(), "weartrap trap"));
    let entries = mods.entries();
    assert!(
        matches!(entries[0].status, Status::Failed(_)),
        "{:?}",
        entries[0].status
    );
    assert_eq!(entries[1].status, Status::Running);
    let outputs = mods.drain();
    assert!(
        outputs.iter().any(|o| matches!(o, Output::Stopped { .. })),
        "{outputs:?}"
    );
    assert!(
        !outputs
            .iter()
            .any(|o| matches!(o, Output::Broadcast { text, .. } if text.contains("trap output"))),
        "queued output before trap must be discarded: {outputs:?}"
    );
    assert_eq!(command(&mut mods, "wear register-demo"), "ok:1");
    assert_eq!(command(&mut mods, "wear slots"), "ok:1:0=;1:1=");
}

#[test]
fn wearables_budget_overrun_stops_mod_and_discards_its_reply() {
    let temp = Temp::new("budget");
    let p = packages();
    let mut mods = load_packages(
        &temp,
        &[(NORMAL_ID, &p.normal)],
        Some(TestInventories::with_stacks(Vec::new())),
    );
    for _ in 0..64 {
        assert!(mods.server_command(&player(), "wear slots"));
        let outputs = mods.drain();
        assert!(
            outputs
                .iter()
                .any(|o| matches!(o, Output::Reply { text, .. } if text == "ok:")),
            "{outputs:?}"
        );
    }
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(mods.server_command(&player(), "wear slots"));
    let outputs = mods.drain();
    assert!(
        matches!(mods.entries()[0].status, Status::Failed(_)),
        "{:?}",
        mods.entries()[0].status
    );
    assert!(
        outputs.iter().any(|o| matches!(o, Output::Stopped { .. })),
        "{outputs:?}"
    );
    assert!(
        !outputs
            .iter()
            .any(|o| matches!(o, Output::Reply { text, .. } if text == "ok:")),
        "overrun must discard the reply: {outputs:?}"
    );
}

#[test]
fn missing_wearables_capability_is_refused_at_load() {
    let temp = Temp::new("denied");
    let p = packages();
    let path = temp.path(NORMAL_ID);
    fs::write(&path, &p.denied).unwrap();
    let mods = Mods::load_for(Runs::Server, &[path], |_| true, |_| false);
    let status = &mods.entries()[0].status;
    assert!(
        matches!(status, Status::Failed(reason) if reason.contains("uses capability wearables, missing from horizon-mod.toml")),
        "{status:?}"
    );
}

#[test]
fn legacy_server_component_coexists_with_wearables_mod() {
    let temp = Temp::new("legacy");
    let p = packages();
    let mut mods = load_packages(
        &temp,
        &[(LEGACY_ID, &p.legacy), (NORMAL_ID, &p.normal)],
        Some(TestInventories::with_stacks(Vec::new())),
    );
    assert_eq!(command(&mut mods, "legacy ping"), "pong");
    assert_eq!(command(&mut mods, "wear register-demo"), "ok:1");
    assert_eq!(command(&mut mods, "wear slots"), "ok:1:0=;1:1=");
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert_eq!(mods.entries()[1].status, Status::Running);
}

fn attribute_patch(attribute: &str, amount: f64, operation: &str) -> Vec<u8> {
    use horizon_world::nbt::{Tag, write_network};
    let modifier = Tag::compound([
        ("type", Tag::String(attribute.into())),
        ("id", Tag::String("minecraft:test_bonus".into())),
        ("amount", Tag::Double(amount.to_bits())),
        ("operation", Tag::String(operation.into())),
        ("slot", Tag::String("any".into())),
    ]);
    let tag = Tag::compound([("minecraft:attribute_modifiers", Tag::List(vec![modifier]))]);
    write_network(&tag, Default::default()).unwrap()
}

#[test]
fn wearables_synced_slots_expose_attributes_for_client_sync() {
    let temp = Temp::new("synced");
    let p = packages();
    let patch = attribute_patch("minecraft:armor", 4.0, "add_value");
    let inv = TestInventories::with_stacks(vec![TestStack {
        item: "minecraft:diamond_helmet".into(),
        count: 1,
        components: Some(patch.clone()),
    }]);
    let mut mods = load_packages(&temp, &[(NORMAL_ID, &p.normal)], Some(inv));
    assert_eq!(command(&mut mods, "wear register-demo"), "ok:1");
    assert_eq!(
        command(&mut mods, "wear equip charm 0 minecraft:diamond_helmet 1"),
        format!(
            "ok:minecraft:diamond_helmet x1 {}:{}",
            patch.len(),
            patch[0]
        )
    );
    assert_eq!(
        command(&mut mods, "wear synced"),
        format!(
            "ok:1:0=minecraft:diamond_helmet x1 {}:{}[minecraft:armor=4:add_value];1:1=[]",
            patch.len(),
            patch[0]
        )
    );

    // The host's merged protocol snapshot decodes on a client and round-trips.
    let sync = mods.wearables_sync_for("Alice").unwrap();
    assert_eq!(sync.player, "alice");
    assert_eq!(sync.slots.len(), 2);
    assert_eq!(sync.slots[0].name, format!("{NORMAL_ID}:charm"));
    assert_eq!(sync.slots[0].modifiers.len(), 1);
    assert_eq!(sync.slots[0].modifiers[0].attribute, "minecraft:armor");
    assert_eq!(sync.slots[0].modifiers[0].amount, 4.0);
    assert_eq!(sync.slots[0].modifiers[0].operation, "add_value");
    assert!(sync.slots[1].stack.is_none());
    assert!(sync.slots[1].modifiers.is_empty());
    let bytes = horizon_mods::wearables_sync::encode(&sync).unwrap();
    assert_eq!(horizon_mods::wearables_sync::decode(&bytes).unwrap(), sync);

    // Unequipping clears both the synced modifiers and the protocol snapshot.
    assert!(command(&mut mods, "wear unequip charm 0 1").starts_with("ok:"));
    let sync = mods.wearables_sync_for("alice").unwrap();
    assert!(
        sync.slots
            .iter()
            .all(|s| s.stack.is_none() && s.modifiers.is_empty())
    );
    assert_eq!(
        horizon_mods::wearables_sync::decode(&horizon_mods::wearables_sync::encode(&sync).unwrap())
            .unwrap(),
        sync
    );
    // Unknown/offline players have no snapshot.
    assert!(mods.wearables_sync_for("nobody").is_none());
}

#[test]
fn wearables_stop_clears_synced_attributes_and_returns_stored_items() {
    let temp = Temp::new("stop-cleanup");
    let p = packages();
    let patch = attribute_patch("minecraft:armor", 3.0, "add_value");
    let inv = TestInventories::with_stacks(vec![TestStack {
        item: "minecraft:diamond_helmet".into(),
        count: 1,
        components: Some(patch),
    }]);
    let mut mods = load_packages(&temp, &[(TRAP_ID, &p.trap)], Some(inv));
    assert!(mods.server_command(&player(), "weartrap trapwear"));
    let outputs = mods.drain();
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
    assert!(outputs.iter().any(|o| matches!(o, Output::Stopped { .. })));
    assert!(!outputs.iter().any(|o| matches!(
        o,
        Output::Broadcast { text, .. } if text.contains("trap output")
    )));
    let cleared = outputs
        .iter()
        .find_map(|o| match o {
            Output::WearablesCleared { mod_id, stacks } => Some((mod_id, stacks)),
            _ => None,
        })
        .expect("stopped mod's wearables are cleared");
    assert_eq!(cleared.0, TRAP_ID);
    assert_eq!(cleared.1.len(), 1);
    assert_eq!(cleared.1[0].0, "alice");
    assert_eq!(cleared.1[0].1.item, "minecraft:diamond_helmet");
    assert_eq!(cleared.1[0].1.count, 1);
    let sync = mods.wearables_sync_for("alice").unwrap();
    assert!(sync.slots.is_empty());

    // A fresh load sees the cleared state, not the stopped mod's kinds or items.
    let mut reloaded = load_packages(&temp, &[(TRAP_ID, &p.trap)], None);
    let sync = reloaded.wearables_sync_for("alice").unwrap();
    assert!(sync.slots.is_empty());
    reloaded.drain();
}

#[test]
fn wearables_sync_protocol_rejects_malformed_and_unsafe_snapshots() {
    use horizon_mods::wearables_sync::{
        self, SyncedModifier, SyncedSlot, SyncedStack, WearablesSync,
    };
    let slot = |stack: Option<SyncedStack>, modifiers: Vec<SyncedModifier>| SyncedSlot {
        mod_id: "demo".into(),
        kind: 1,
        name: "demo:charm".into(),
        index: 0,
        stack,
        modifiers,
    };
    let modifier = SyncedModifier {
        attribute: "minecraft:armor".into(),
        amount: 1.0,
        operation: "add_value".into(),
    };
    let stack = SyncedStack {
        item: "minecraft:diamond_helmet".into(),
        count: 1,
        components: None,
    };
    let good = WearablesSync {
        player: "alice".into(),
        slots: vec![slot(Some(stack.clone()), vec![modifier.clone()])],
    };
    let bytes = wearables_sync::encode(&good).unwrap();
    assert_eq!(wearables_sync::decode(&bytes).unwrap(), good);

    // An empty slot cannot carry attributes: cleanup must have happened.
    let bad = WearablesSync {
        player: "alice".into(),
        slots: vec![slot(None, vec![modifier])],
    };
    assert!(wearables_sync::encode(&bad).is_err());
    // Invalid operation, bogus item and payload/version limits are refused.
    let bad_op = WearablesSync {
        player: "alice".into(),
        slots: vec![slot(
            Some(stack),
            vec![SyncedModifier {
                attribute: "minecraft:armor".into(),
                amount: 1.0,
                operation: "set".into(),
            }],
        )],
    };
    assert!(wearables_sync::encode(&bad_op).is_err());
    assert!(wearables_sync::decode(b"not json").is_err());
    assert!(wearables_sync::decode(br#"{"version":99,"player":"alice","slots":[]}"#).is_err());
    let mut huge = vec![b' '; wearables_sync::MAX_PAYLOAD + 1];
    huge[0] = b'{';
    assert!(wearables_sync::decode(&huge).is_err());
}

#[test]
fn wearables_ui_extra_slots_put_and_take_keep_tags_and_sync() {
    use horizon_mods::wearables_sync::SyncedStack;
    let temp = Temp::new("ui");
    let p = packages();
    let inv = TestInventories::with_stacks(Vec::new());
    let mut mods = load_packages(&temp, &[(NORMAL_ID, &p.normal)], Some(inv));
    assert_eq!(command(&mut mods, "wear register-demo"), "ok:1");
    let kind = 1;
    // A stick does not fit the tagged charm kind: the UI refuses it.
    assert!(
        mods.wearables_ui_put(
            "alice",
            NORMAL_ID,
            kind,
            0,
            SyncedStack {
                item: "minecraft:stick".into(),
                count: 1,
                components: None,
            },
        )
        .is_err()
    );
    assert!(
        mods.wearables_sync_for("alice")
            .unwrap()
            .slots
            .iter()
            .all(|s| s.stack.is_none())
    );
    // A tagged item stores, syncs, and comes back through the UI take action.
    let stack = SyncedStack {
        item: "minecraft:diamond_helmet".into(),
        count: 1,
        components: None,
    };
    mods.wearables_ui_put("alice", NORMAL_ID, kind, 0, stack.clone())
        .unwrap();
    let sync = mods.wearables_sync_for("alice").unwrap();
    assert_eq!(
        sync.slots[0]
            .stack
            .as_ref()
            .map(|s| (s.item.as_str(), s.count)),
        Some((stack.item.as_str(), 1))
    );
    // A second put on the same occupied slot is refused unchanged.
    assert!(
        mods.wearables_ui_put("alice", NORMAL_ID, kind, 0, stack.clone())
            .is_err()
    );
    let taken = mods.wearables_ui_take("alice", NORMAL_ID, kind, 0).unwrap();
    assert_eq!(taken.item, "minecraft:diamond_helmet");
    assert_eq!(taken.count, 1);
    assert!(
        mods.wearables_sync_for("alice")
            .unwrap()
            .slots
            .iter()
            .all(|s| s.stack.is_none())
    );
    // Unknown mods and offline players are refused.
    assert!(
        mods.wearables_ui_take("nobody", NORMAL_ID, kind, 0)
            .is_err()
    );
    assert!(mods.wearables_ui_take("alice", LEGACY_ID, kind, 0).is_err());
}
