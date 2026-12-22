//! API 63: typed shared persistence across server mods, capability
//! `shared-attachments`. Entries live in one engine-wide store (every mod
//! with the capability reads all of them); each mod writes only under its
//! own `<id>:` prefix, and its entries are saved beside its own storage.
use super::*;
use server_bindings::horizon::mods::attachment_types::{
    AttachmentTarget as SharedAttachmentTarget, BlockRef as SharedBlockRef,
    ChunkRef as SharedChunkRef,
};
use server_bindings::horizon::mods::attachments::{
    AttachmentTarget, BlockRef as AttachmentBlockRef, ChunkRef as AttachmentChunkRef,
};
use server_bindings::horizon::mods::shared_attachments::{self, SharedValue};
use std::io::Read;

/// The target side of a key: kind, dimension, three coordinates.
type TargetKey = (u8, String, i32, i32, i32);

/// The capability-free copy (`attachment-types`) to the gated
/// `attachments` type the store and its change notices use.
fn attachment_target(target: SharedAttachmentTarget) -> AttachmentTarget {
    match target {
        SharedAttachmentTarget::Entity(id) => AttachmentTarget::Entity(id),
        SharedAttachmentTarget::Chunk(c) => AttachmentTarget::Chunk(AttachmentChunkRef {
            dimension: c.dimension,
            x: c.x,
            z: c.z,
        }),
        SharedAttachmentTarget::World(d) => AttachmentTarget::World(d),
        SharedAttachmentTarget::Block(b) => AttachmentTarget::Block(AttachmentBlockRef {
            dimension: b.dimension,
            x: b.x,
            y: b.y,
            z: b.z,
        }),
    }
}

/// The gated `attachments` type to the capability-free copy the
/// `shared-changed` export takes.
pub(super) fn shared_target(target: &AttachmentTarget) -> SharedAttachmentTarget {
    match target {
        AttachmentTarget::Entity(id) => SharedAttachmentTarget::Entity(*id),
        AttachmentTarget::Chunk(c) => SharedAttachmentTarget::Chunk(SharedChunkRef {
            dimension: c.dimension.clone(),
            x: c.x,
            z: c.z,
        }),
        AttachmentTarget::World(d) => SharedAttachmentTarget::World(d.clone()),
        AttachmentTarget::Block(b) => SharedAttachmentTarget::Block(SharedBlockRef {
            dimension: b.dimension.clone(),
            x: b.x,
            y: b.y,
            z: b.z,
        }),
    }
}

fn target_key(target: &AttachmentTarget) -> TargetKey {
    match target {
        AttachmentTarget::Entity(id) => (0, String::new(), *id as i32, 0, 0),
        AttachmentTarget::Chunk(c) => (1, c.dimension.clone(), c.x, c.z, 0),
        AttachmentTarget::World(d) => (2, d.clone(), 0, 0, 0),
        AttachmentTarget::Block(b) => (3, b.dimension.clone(), b.x, b.y, b.z),
    }
}

/// One shared entry: its value, whether clients watching the target are told
/// of changes, and the write counter for `shared-keys`' order.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SharedEntry {
    pub value: SharedValue,
    pub sync: bool,
    pub seq: u64,
}

/// Every shared entry, owned by the engine and shared by all running mods.
#[derive(Default)]
pub(super) struct SharedStore {
    entries: HashMap<(TargetKey, String), SharedEntry>,
    next_seq: u64,
}

pub(super) type SharedAttachments = Arc<Mutex<SharedStore>>;

/// A change queued for the watchers' `shared-changed` exports.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedChange {
    pub writer: String,
    pub target: AttachmentTarget,
    pub key: String,
}

const MAX_KEYS_PER_MOD: usize = 256;
const MAX_BYTES_PER_MOD: u64 = 4 << 20;
const MAX_KEY: usize = 256;
const MAX_TEXT: usize = 256;
const MAX_BYTES: usize = 4096;

/// The key part after `<api>:`: 1..64 bytes of [a-z0-9_.-/].
fn key_body_ok(key: &str) -> bool {
    let body = key.split_once(':').map_or("", |(_, rest)| rest);
    !body.is_empty()
        && body.len() <= 64
        && body
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-/".contains(&b))
}

/// A readable key: any mod's `<api>:<key>`, bounded, without controls.
fn read_key_ok(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY
        && !key.chars().any(char::is_control)
        && key.contains(':')
}

fn value_ok(value: &SharedValue) -> bool {
    match value {
        SharedValue::Flag(_) => true,
        SharedValue::Number(n) => n.is_finite(),
        SharedValue::Text(t) => t.len() <= MAX_TEXT,
        SharedValue::Bytes(b) => b.len() <= MAX_BYTES,
    }
}

fn size(value: &SharedValue) -> u64 {
    match value {
        SharedValue::Flag(_) => 1,
        SharedValue::Number(_) => 8,
        SharedValue::Text(t) => t.len() as u64,
        SharedValue::Bytes(b) => b.len() as u64,
    }
}

/// The owner (manifest id) of a key, from its `<api>:` prefix.
fn owner(key: &str) -> &str {
    key.split(':').next().unwrap_or(key)
}

/// Does a `watch-shared` list cover `key`? A watch is a mod id; it covers
/// the key's owner, the part before the first `:`.
pub(super) fn shared_watch_hit(watches: &[String], key: &str) -> bool {
    let owner = owner(key);
    watches.iter().any(|p| p == owner)
}

fn write_u32(raw: &mut Vec<u8>, n: u32) {
    raw.extend_from_slice(&n.to_be_bytes());
}
fn write_string(raw: &mut Vec<u8>, s: &str) {
    write_u32(raw, s.len() as u32);
    raw.extend_from_slice(s.as_bytes());
}
fn write_value(raw: &mut Vec<u8>, value: &SharedValue) {
    match value {
        SharedValue::Flag(v) => {
            raw.push(0);
            raw.push(*v as u8);
        }
        SharedValue::Number(v) => {
            raw.push(1);
            raw.extend_from_slice(&v.to_be_bytes());
        }
        SharedValue::Text(v) => {
            raw.push(2);
            write_string(raw, v);
        }
        SharedValue::Bytes(v) => {
            raw.push(3);
            write_u32(raw, v.len() as u32);
            raw.extend_from_slice(v);
        }
    }
}

/// Reads `(kind, dimension, a, b, c, key, sync, value)` records written by
/// [`save`]; stops at the first malformed one.
fn read_record(raw: &[u8], at: &mut usize) -> Option<(TargetKey, String, bool, SharedValue)> {
    let kind = *raw.get(*at)?;
    *at += 1;
    let dimension = read_string(raw, at)?;
    let a = read_i32(raw, at)?;
    let b = read_i32(raw, at)?;
    let c = read_i32(raw, at)?;
    let key = read_string(raw, at)?;
    let sync = *raw.get(*at)? != 0;
    *at += 1;
    let value = match raw.get(*at)? {
        0 => {
            *at += 1;
            let v = *raw.get(*at)? != 0;
            *at += 1;
            SharedValue::Flag(v)
        }
        1 => {
            *at += 1;
            let bytes = raw.get(*at..*at + 8)?;
            *at += 8;
            SharedValue::Number(f64::from_be_bytes(bytes.try_into().ok()?))
        }
        2 => {
            *at += 1;
            SharedValue::Text(read_string(raw, at)?)
        }
        3 => {
            *at += 1;
            let len = read_u32(raw, at)? as usize;
            let bytes = raw.get(*at..*at + len)?.to_vec();
            *at += len;
            SharedValue::Bytes(bytes)
        }
        _ => return None,
    };
    Some(((kind, dimension, a, b, c), key, sync, value))
}

fn read_u32(raw: &[u8], at: &mut usize) -> Option<u32> {
    let bytes = raw.get(*at..*at + 4)?;
    *at += 4;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}
fn read_i32(raw: &[u8], at: &mut usize) -> Option<i32> {
    read_u32(raw, at).map(|v| v as i32)
}
fn read_string(raw: &[u8], at: &mut usize) -> Option<String> {
    let len = read_u32(raw, at)? as usize;
    let bytes = raw.get(*at..*at + len)?;
    *at += len;
    String::from_utf8(bytes.to_vec()).ok()
}

impl SharedStore {
    /// Adds one mod's saved entries to the store: only this mod's own prefix,
    /// within the same per-mod quota as `set_shared`, and a key already in
    /// memory keeps its live copy (a reload must not revert newer writes).
    pub(super) fn load(&mut self, owner_id: &str, path: &Path) {
        let Ok(mut file) = std::fs::File::open(path) else {
            return;
        };
        let mut raw = Vec::new();
        if file.read_to_end(&mut raw).is_err() {
            return;
        }
        let mut at = 0;
        let (mut keys, mut bytes) = (0usize, 0u64);
        while at < raw.len() {
            let Some((target, key, sync, value)) = read_record(&raw, &mut at) else {
                // Keep the original bytes beside the file: a malformed tail
                // must not silently shrink what a later save writes back.
                let _ = std::fs::copy(path, path.with_extension("corrupt"));
                break;
            };
            if !read_key_ok(&key)
                || !key_body_ok(&key)
                || !value_ok(&value)
                || target.0 == 0
                || size(&value) > MAX_BYTES as u64
                // A saved file holds one writer's entries; a crafted file
                // under another mod's prefix is not this mod's to load.
                || owner(&key) != owner_id
            {
                continue;
            }
            // A key already in memory keeps its live copy: the seq of a
            // loaded record is always fresh, so it would otherwise win.
            if self.entries.contains_key(&(target.clone(), key.clone())) {
                continue;
            }
            // The same per-mod quota a crafted `set_shared` stream would face.
            if keys >= MAX_KEYS_PER_MOD
                || bytes + size(&value) + target.1.len() as u64 > MAX_BYTES_PER_MOD
            {
                continue;
            }
            self.next_seq += 1;
            keys += 1;
            bytes += size(&value) + target.1.len() as u64;
            self.entries.insert(
                (target, key),
                SharedEntry {
                    value,
                    sync,
                    seq: self.next_seq,
                },
            );
        }
    }

    /// Writes each writer's entries beside that writer's storage.
    pub(super) fn save(&self, dirs: &HashMap<String, PathBuf>) {
        let mut by_writer: HashMap<&str, Vec<u8>> = HashMap::new();
        for writer in dirs.keys() {
            by_writer.entry(writer).or_default();
        }
        for ((target, key), entry) in &self.entries {
            if target.0 == 0 {
                continue;
            }
            let raw = by_writer.entry(owner(key)).or_default();
            raw.push(target.0);
            write_string(raw, &target.1);
            for n in [target.2, target.3, target.4] {
                write_u32(raw, n as u32);
            }
            write_string(raw, key);
            raw.push(entry.sync as u8);
            write_value(raw, &entry.value);
        }
        for (writer, raw) in by_writer {
            let Some(dir) = dirs.get(writer) else {
                continue;
            };
            let path = SharedStore::path(dir);
            let Some(parent) = path.parent() else {
                continue;
            };
            if std::fs::create_dir_all(parent).is_err() {
                continue;
            }
            let pending = path.with_extension("pending");
            if std::fs::write(&pending, &raw).is_ok() {
                let _ = std::fs::rename(pending, &path);
            }
        }
    }

    /// The saved entries' file, beside the mod's storage.
    pub(super) fn path(data_dir: &Path) -> PathBuf {
        data_dir.with_extension("shared-attachments")
    }
}

impl State {
    /// A checked shared-attachment call: capability, side and budget.
    fn shared_call(&mut self) -> Result<(), String> {
        if !self.server || !self.shared_allowed {
            return Err("shared-attachments capability required on server".into());
        }
        if !channel_host::allowance(&mut self.shared_budget, self.snapshot.tick, 64) {
            return Err("at most 64 shared-attachment calls per mod per tick".into());
        }
        Ok(())
    }

    /// The store's per-mod quota use: keys and value bytes of this mod.
    fn shared_quota(&self, store: &SharedStore) -> (usize, u64) {
        let prefix = format!("{}:", self.id);
        store
            .entries
            .iter()
            .filter(|((_, key), _)| key.starts_with(&prefix))
            .fold((0, 0), |(keys, bytes), ((target, _), entry)| {
                (keys + 1, bytes + size(&entry.value) + target.1.len() as u64)
            })
    }
}

impl shared_attachments::Host for State {
    fn set_shared(
        &mut self,
        target: SharedAttachmentTarget,
        key: String,
        value: Option<SharedValue>,
        sync: bool,
    ) -> Result<(), String> {
        self.shared_call()?;
        let target = attachment_target(target);
        if matches!(&target, AttachmentTarget::Chunk(c) if !resource_id(&c.dimension))
            || matches!(&target, AttachmentTarget::World(d) if !resource_id(d))
            || matches!(&target, AttachmentTarget::Block(b) if !resource_id(&b.dimension))
        {
            return Err("attachment dimension must be a resource id".into());
        }
        let prefix = format!("{}:", self.id);
        if !key.starts_with(&prefix) {
            return Err("shared keys must start with this mod's id (\"<api>:<key>\")".into());
        }
        if !key_body_ok(&key) || key.len() > MAX_KEY {
            return Err(
                "shared key must be \"<api>:<key>\", the part after ':' 1..64 bytes".into(),
            );
        }
        let mut store = self
            .shared_attachments
            .lock()
            .map_err(|_| "shared attachments unavailable")?;
        let k = (target_key(&target), key);
        match value {
            Some(value) => {
                if !value_ok(&value) {
                    return Err(
                        "shared value must be a finite number, at most 256 text bytes or 4096 bytes"
                            .into(),
                    );
                }
                let (keys, bytes) = self.shared_quota(&store);
                let replacing = store.entries.contains_key(&k);
                if !replacing && keys >= MAX_KEYS_PER_MOD {
                    return Err("at most 256 shared keys per mod".into());
                }
                let old = store.entries.get(&k).map_or(0, |e| size(&e.value));
                if bytes - old + size(&value) + if replacing { 0 } else { k.0.1.len() as u64 }
                    > MAX_BYTES_PER_MOD
                {
                    return Err("shared attachment quota of 4 MiB exceeded".into());
                }
                store.next_seq += 1;
                let entry = SharedEntry {
                    value,
                    sync,
                    seq: store.next_seq,
                };
                store.entries.insert(k.clone(), entry);
            }
            None => {
                store.entries.remove(&k);
            }
        }
        self.shared_events.push(SharedChange {
            writer: self.id.clone(),
            target,
            key: k.1,
        });
        Ok(())
    }

    fn shared(
        &mut self,
        target: SharedAttachmentTarget,
        key: String,
    ) -> Option<(String, SharedValue)> {
        if self.shared_call().is_err() || !read_key_ok(&key) {
            return None;
        }
        let target = attachment_target(target);
        let store = self.shared_attachments.lock().ok()?;
        let entry = store.entries.get(&(target_key(&target), key.clone()))?;
        Some((owner(&key).to_owned(), entry.value.clone()))
    }

    fn shared_keys(&mut self, target: SharedAttachmentTarget) -> Vec<String> {
        if self.shared_call().is_err() {
            return Vec::new();
        }
        let target = attachment_target(target);
        let store = match self.shared_attachments.lock() {
            Ok(store) => store,
            Err(_) => return Vec::new(),
        };
        let prefix = format!("{}:", self.id);
        let mut keys: Vec<(u64, String)> = store
            .entries
            .iter()
            .filter(|((t, key), _)| *t == target_key(&target) && key.starts_with(&prefix))
            .map(|((_, key), entry)| (entry.seq, key.clone()))
            .collect();
        keys.sort();
        keys.into_iter()
            .map(|(_, key)| key)
            .take(MAX_KEYS_PER_MOD)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One `save`-format record for a world target under the given key.
    fn record(key: &str, value: SharedValue) -> Vec<u8> {
        let mut raw = Vec::new();
        raw.push(2); // world target
        write_string(&mut raw, ""); // dimension
        for n in [0u32, 0, 0] {
            write_u32(&mut raw, n);
        }
        write_string(&mut raw, key);
        raw.push(1); // sync
        write_value(&mut raw, &value);
        raw
    }

    fn temp_base(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "horizon-shared-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    // H2: a watcher only hears keys under the prefixes it watched.
    #[test]
    fn watched_prefixes_filter_shared_changes() {
        let watches = vec!["m".to_string(), "other".to_string()];
        assert!(shared_watch_hit(&watches, "m:k"));
        assert!(shared_watch_hit(&watches, "other:k"));
        // An id-prefix of the owner is not the owner.
        assert!(!shared_watch_hit(&watches, "m2:k"));
        assert!(!shared_watch_hit(&["other".to_string()], "m:k"));
    }

    // H3: a crafted file loads at most the per-mod quota, and only its
    // own prefix.
    #[test]
    fn load_enforces_quota_and_ignores_foreign_prefixes() {
        let base = temp_base("quota");
        let path = SharedStore::path(&base);
        let mut raw = record("other:x", SharedValue::Number(1.0));
        for i in 0..300 {
            raw.extend(record(&format!("m:k{i}"), SharedValue::Number(i as f64)));
        }
        std::fs::create_dir_all(base.parent().unwrap()).unwrap();
        std::fs::write(&path, &raw).unwrap();
        let mut store = SharedStore::default();
        store.load("m", &path);
        assert_eq!(store.entries.len(), MAX_KEYS_PER_MOD);
        assert!(store.entries.keys().all(|(_, k)| k.starts_with("m:")));
        let _ = std::fs::remove_file(&path);
    }

    // v-save 2: a live write beats what the (older) file holds, and the
    // seq counter must not move for a skipped key.
    #[test]
    fn load_keeps_the_memory_copy_of_a_key() {
        let base = temp_base("seq");
        let path = SharedStore::path(&base);
        let raw = record("m:k", SharedValue::Text("disk".into()));
        std::fs::create_dir_all(base.parent().unwrap()).unwrap();
        std::fs::write(&path, &raw).unwrap();
        let mut store = SharedStore {
            next_seq: 7,
            ..Default::default()
        };
        store.entries.insert(
            ((2, String::new(), 0, 0, 0), "m:k".into()),
            SharedEntry {
                value: SharedValue::Text("memory".into()),
                sync: true,
                seq: 7,
            },
        );
        store.load("m", &path);
        let entry = &store.entries[&((2, String::new(), 0, 0, 0), "m:k".into())];
        assert_eq!(entry.value, SharedValue::Text("memory".into()));
        assert_eq!(entry.seq, 7);
        assert_eq!(store.next_seq, 7);
        let _ = std::fs::remove_file(&path);
    }

    // v-save 3: a malformed tail is backed up whole, not lost to the next
    // save rewriting the file from the parsed prefix.
    #[test]
    fn malformed_record_backs_up_the_file_instead_of_truncating_it() {
        let base = temp_base("corrupt");
        let path = SharedStore::path(&base);
        let mut raw = record("m:good", SharedValue::Number(2.0));
        raw.push(9); // no valid record can start with this
        std::fs::create_dir_all(base.parent().unwrap()).unwrap();
        std::fs::write(&path, &raw).unwrap();
        let mut store = SharedStore::default();
        store.load("m", &path);
        assert_eq!(store.entries.len(), 1);
        assert_eq!(
            store.entries[&((2, String::new(), 0, 0, 0), "m:good".into())].value,
            SharedValue::Number(2.0)
        );
        let corrupt = base.with_extension("corrupt");
        assert_eq!(std::fs::read(&corrupt).unwrap(), raw);
        assert_eq!(std::fs::read(&path).unwrap(), raw);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&corrupt);
    }

    #[test]
    fn saving_after_deleting_an_owners_last_entry_clears_its_file() {
        let base = temp_base("deleted");
        let path = SharedStore::path(&base);
        std::fs::create_dir_all(base.parent().unwrap()).unwrap();
        std::fs::write(&path, record("m:k", SharedValue::Flag(true))).unwrap();
        let mut store = SharedStore::default();
        store.load("m", &path);
        store.entries.clear();
        store.save(&HashMap::from([("m".to_string(), base.clone())]));
        let mut loaded = SharedStore::default();
        loaded.load("m", &path);
        assert!(loaded.entries.is_empty());
        let _ = std::fs::remove_file(path);
    }
}
