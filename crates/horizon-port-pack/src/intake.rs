//! The intake report: what one mod jar (or a hand-written `profile.json` for a
//! jar that cannot be shared) declares about itself, as one JSON document.
//!
//! The input is data. Only zip entries are read (never executed, no scripts,
//! no Gradle), each at most [`MAX_ENTRY`] bytes, names that could escape the
//! jar are rejected, and class bytes are never opened: mixin injection targets
//! live in annotations, so they stay `"unread"`. Identity, licence text and
//! the asset/data census come from [`crate::jar`]; only the fields that module
//! does not expose (ranges, entrypoints, mixins, side) are read from the same
//! metadata files, so the two never disagree about who the mod is.
use crate::{
    jar::{self, Census},
    report::license_kind,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Digest;
use std::{fs, io::Read, path::Path};
use zip::ZipArchive;

/// The most a single entry may be read as.
const MAX_ENTRY: u64 = 1 << 20;
/// A bound on the entry names looked at, so a zip of empty entries cannot
/// keep the scan busy.
const MAX_ENTRIES: usize = 50_000;
const METADATA: [&str; 5] = [
    "fabric.mod.json",
    "quilt.mod.json",
    "META-INF/neoforge.mods.toml",
    "META-INF/mods.toml",
    "mcmod.info",
];
const LOADERS: [&str; 6] = [
    "fabric",
    "quilt",
    "neoforge",
    "forge",
    "legacy-forge",
    "unknown",
];
const SIDES: [&str; 4] = ["client", "server", "both", "unknown"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Intake {
    pub schema: u32,
    pub source: Source,
    pub mod_id: String,
    pub name: String,
    pub version: String,
    pub loader: String,
    pub minecraft: String,
    pub depends: Vec<Depend>,
    pub entrypoints: Vec<Entrypoint>,
    pub side: String,
    pub mixin_configs: Vec<MixinConfig>,
    /// What the jar carries under `assets/` and `data/` (jar::Census).
    pub census: Census,
    pub license: License,
    /// Every field the metadata did not determine, one note each.
    pub unknown: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub kind: String,
    pub file_name: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Depend {
    pub id: String,
    pub range: String,
    pub mandatory: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entrypoint {
    pub kind: String,
    pub class: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixinConfig {
    pub file: String,
    pub package: String,
    pub client: Vec<String>,
    pub server: Vec<String>,
    pub common: Vec<String>,
    /// Injection targets are class annotations; never guessed from config.
    pub targets: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct License {
    pub declared: String,
    pub kind: String,
    pub decision: String,
    pub reason: String,
}

/// Read a jar or a `profile.json` into one report.
pub fn read(path: &Path) -> Result<Intake, String> {
    let (sha256, size) = digest(path)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let source = |kind: &str| Source {
        kind: kind.into(),
        file_name: file_name.clone(),
        sha256: sha256.clone(),
        size,
    };
    let is_profile = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    let mut report = if is_profile {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        profile(&text, source("profile"))?
    } else {
        jar(path, source("jar"))?
    };
    report.unknown.sort();
    report.unknown.dedup();
    Ok(report)
}

fn digest(path: &Path) -> Result<(String, u64), String> {
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hasher = sha2::Sha256::new();
    let mut size = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size += n as u64;
    }
    let hex = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok((hex, size))
}

// ---------------------------------------------------------------- jars

struct Raw {
    texts: [Option<String>; 5],
}

/// Check every entry name and read the metadata files (each capped).
fn scan(path: &Path) -> Result<Raw, String> {
    let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut zip = ZipArchive::new(file).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut count = 0;
    for name in zip.file_names() {
        let name = name.map_err(|e| format!("{}: {e}", path.display()))?;
        if !safe_name(&name) {
            return Err(format!("{}: unsafe entry name {name:?}", path.display()));
        }
        count += 1;
        if count > MAX_ENTRIES {
            return Err(format!(
                "{}: more than {MAX_ENTRIES} entries; not read",
                path.display()
            ));
        }
    }
    let mut texts: [Option<String>; 5] = Default::default();
    for (slot, name) in texts.iter_mut().zip(METADATA) {
        *slot = metadata_text(&mut zip, name)?;
    }
    Ok(Raw { texts })
}

fn metadata_text(zip: &mut ZipArchive<fs::File>, name: &str) -> Result<Option<String>, String> {
    let f = match zip.by_name(name) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(format!("{name}: {e}")),
    };
    if f.size() > MAX_ENTRY {
        return Err(format!("{name}: larger than 1 MiB; not read"));
    }
    let mut bytes = Vec::new();
    f.take(MAX_ENTRY + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{name}: {e}"))?;
    if bytes.len() as u64 > MAX_ENTRY {
        return Err(format!("{name}: larger than 1 MiB; not read"));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| format!("{name}: not UTF-8"))
}

fn jar(path: &Path, source: Source) -> Result<Intake, String> {
    let raw = scan(path)?;
    let info = jar::read(path)?;
    let loader = match &raw.texts {
        [Some(_), ..] => "fabric",
        [None, Some(_), ..] => "quilt",
        [None, None, Some(_), ..] => "neoforge",
        [None, None, None, Some(_), ..] => "forge",
        [None, None, None, None, Some(_)] => "legacy-forge",
        _ => "unknown",
    };
    let mut draft = Draft::default();
    match loader {
        "fabric" => fabric_details(raw.texts[0].as_deref().unwrap_or(""), &mut draft)?,
        "quilt" => {
            draft.note(
                "loader",
                "quilt.mod.json detected; Quilt metadata is not parsed, identity may fall back to the file name",
            );
            draft.missing("minecraft", "quilt metadata is not read");
            draft.missing("depends", "quilt metadata is not read");
            draft.missing("entrypoints", "quilt metadata is not read");
            draft.missing("side", "quilt metadata is not read");
            draft.missing("mixin_configs", "quilt metadata is not read");
        }
        "neoforge" | "forge" => {
            let text = raw.texts[2]
                .as_deref()
                .or(raw.texts[3].as_deref())
                .unwrap_or("");
            forge_details(text, &info.mod_id, &mut draft);
        }
        "legacy-forge" => {
            draft.missing("minecraft", "legacy mcmod.info declares no version range");
            draft.missing("depends", "legacy dependency fields are not interpreted");
            draft.missing(
                "entrypoints",
                "forge-family Mod classes are found by annotation scanning, not metadata; not read",
            );
            draft.missing("side", "legacy metadata declares no side");
        }
        _ => {
            for field in [
                "mod_id",
                "minecraft",
                "depends",
                "entrypoints",
                "side",
                "mixin_configs",
            ] {
                draft.missing(field, "no recognised mod metadata file");
            }
            draft.note(
                "loader",
                "no recognised metadata file (fabric.mod.json, quilt.mod.json, META-INF/neoforge.mods.toml, META-INF/mods.toml, mcmod.info)",
            );
        }
    }
    let mixin_configs = read_mixins(path, &draft.mixins, &mut draft.unknown)?;
    if !mixin_configs.is_empty() {
        draft.note(
            "mixin_configs",
            "injection targets live in class annotations; targets are \"unread\", not guessed",
        );
    }
    let name = or_unknown(&info.name, &mut draft, "name");
    let version = or_unknown(&info.version, &mut draft, "version");
    let license = license(&info.license, &mut draft);
    Ok(Intake {
        schema: 1,
        source,
        mod_id: info.mod_id,
        name,
        version,
        loader: loader.into(),
        minecraft: draft.minecraft,
        depends: draft.depends,
        entrypoints: draft.entrypoints,
        side: draft.side,
        mixin_configs,
        census: info.census,
        license,
        unknown: draft.unknown,
    })
}

fn or_unknown(value: &str, draft: &mut Draft, field: &str) -> String {
    if value.is_empty() {
        draft.missing(field, "not declared in metadata");
        "unknown".into()
    } else {
        value.into()
    }
}

fn license(declared: &str, draft: &mut Draft) -> License {
    let kind = license_kind(declared);
    let (decision, reason) = match kind {
        "permissive" => (
            "carry",
            "permissive license: data and assets can be carried over with attribution",
        ),
        "unknown" => (
            "unknown",
            "no license declared: ask the author before carrying its data",
        ),
        _ => (
            "ask-author",
            "license is not permissive: ask the author before carrying its data",
        ),
    };
    if kind == "unknown" {
        draft.missing("license", "no license declared in metadata");
    }
    License {
        declared: if declared.is_empty() {
            "unknown".into()
        } else {
            declared.into()
        },
        kind: kind.into(),
        decision: decision.into(),
        reason: reason.into(),
    }
}

struct Draft {
    minecraft: String,
    depends: Vec<Depend>,
    entrypoints: Vec<Entrypoint>,
    side: String,
    mixins: Vec<String>,
    unknown: Vec<String>,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            minecraft: "unknown".into(),
            depends: Vec::new(),
            entrypoints: Vec::new(),
            side: "unknown".into(),
            mixins: Vec::new(),
            unknown: Vec::new(),
        }
    }
}

impl Draft {
    fn note(&mut self, field: &str, why: &str) {
        self.unknown.push(format!("{field}: {why}"));
    }

    fn missing(&mut self, field: &str, why: &str) {
        self.note(field, why);
    }
}

fn fabric_details(text: &str, draft: &mut Draft) -> Result<(), String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("fabric.mod.json: {e}"))?;
    draft.minecraft = match get(&v, "depends")
        .and_then(|d| get(d, "minecraft"))
        .and_then(Value::as_str)
    {
        Some(range) if !range.is_empty() => range.into(),
        _ => {
            draft.missing("minecraft", "no minecraft dependency declared");
            "unknown".into()
        }
    };
    draft.side = match get(&v, "environment").and_then(Value::as_str) {
        Some("client") => "client",
        Some("server") => "server",
        Some("*") | None => "both", // Fabric's default is both sides.
        Some(_) => {
            draft.missing("side", "fabric environment is not client, server or *");
            "unknown"
        }
    }
    .into();
    if let Some(deps) = get(&v, "depends").and_then(Value::as_object) {
        for (id, range) in deps {
            if id == "minecraft" || loader_dep(id) {
                continue;
            }
            let range = range_text(range);
            if range.is_empty() {
                draft.missing(&format!("depends.{id}"), "no version range declared");
            }
            draft.depends.push(Depend {
                id: id.clone(),
                range: if range.is_empty() {
                    "unknown".into()
                } else {
                    range
                },
                mandatory: true,
            });
        }
    }
    if let Some(kinds) = get(&v, "entrypoints").and_then(Value::as_object) {
        for kind in ["main", "client", "server"] {
            for class in kinds.get(kind).map(classes).unwrap_or_default() {
                draft.entrypoints.push(Entrypoint {
                    kind: kind.into(),
                    class,
                });
            }
        }
    }
    for entry in get(&v, "mixins")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let file = match entry {
            Value::String(s) => Some(s.clone()),
            Value::Object(o) => o.get("config").and_then(Value::as_str).map(str::to_owned),
            _ => None,
        };
        match file {
            Some(file) if !file.is_empty() => draft.mixins.push(file),
            _ => draft.missing("mixin_configs", "a fabric mixin entry names no config"),
        }
    }
    Ok(())
}

/// A member, or `None`: indexing a `Value` panics on a missing key.
fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object()?.get(key)
}

fn forge_details(text: &str, mod_id: &str, draft: &mut Draft) {
    let doc: toml::Table = match toml::from_str(text) {
        Ok(doc) => doc,
        Err(_) => {
            for field in [
                "minecraft",
                "depends",
                "entrypoints",
                "side",
                "mixin_configs",
            ] {
                draft.missing(field, "metadata TOML could not be parsed");
            }
            return;
        }
    };
    let first = doc
        .get("mods")
        .and_then(|m| m.as_array())
        .and_then(|m| m.first())
        .and_then(|m| m.as_table());
    if let Some(class) = first
        .and_then(|m| m.get("class"))
        .and_then(|c| c.as_str())
        .filter(|c| !c.is_empty())
    {
        draft.entrypoints.push(Entrypoint {
            kind: "mod".into(),
            class: class.into(),
        });
    } else {
        draft.missing(
            "entrypoints",
            "forge-family Mod classes are found by annotation scanning, not metadata; not read",
        );
    }
    let mut sides = Vec::new();
    let deps = doc
        .get("dependencies")
        .and_then(|d| d.get(mod_id))
        .and_then(|d| d.as_array());
    for dep in deps.into_iter().flatten().filter_map(|d| d.as_table()) {
        let id = dep.get("modId").and_then(|v| v.as_str()).unwrap_or("");
        let range = dep
            .get("versionRange")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if let Some(side) = dep.get("side").and_then(|v| v.as_str()) {
            sides.push(side.to_ascii_uppercase());
        }
        if id == "minecraft" {
            if range.is_empty() {
                draft.missing("minecraft", "no version range declared");
            } else {
                draft.minecraft = range.into();
            }
            continue;
        }
        if id.is_empty() || loader_dep(id) {
            continue;
        }
        let mandatory = dep
            .get("type")
            .and_then(|v| v.as_str())
            .is_some_and(|t| t.eq_ignore_ascii_case("required"))
            || dep.get("mandatory").and_then(|v| v.as_bool()) == Some(true);
        if range.is_empty() {
            draft.missing(&format!("depends.{id}"), "no version range declared");
        }
        draft.depends.push(Depend {
            id: id.into(),
            range: if range.is_empty() {
                "unknown".into()
            } else {
                range.into()
            },
            mandatory,
        });
    }
    if draft.minecraft.is_empty() {
        draft.missing("minecraft", "no minecraft dependency declared");
        draft.minecraft = "unknown".into();
    }
    if sides.is_empty() {
        draft.missing("side", "no dependency side declared");
        draft.side = "unknown".into();
    } else {
        sides.sort();
        sides.dedup();
        draft.side = match sides.as_slice() {
            [one] => match one.as_str() {
                "CLIENT" => "client",
                "SERVER" => "server",
                "BOTH" => "both",
                _ => {
                    draft.missing("side", "dependency side is not CLIENT, SERVER or BOTH");
                    "unknown"
                }
            },
            _ => {
                draft.missing("side", "dependencies declare different sides");
                "unknown"
            }
        }
        .into();
    }
    for mixin in doc
        .get("mixins")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| m.as_table())
    {
        match mixin.get("config").and_then(|c| c.as_str()) {
            Some(config) if !config.is_empty() => draft.mixins.push(config.into()),
            _ => draft.missing("mixin_configs", "a [[mixins]] block names no config"),
        }
    }
}

fn range_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => {
            let parts: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            if parts.len() == a.len() && !parts.is_empty() {
                parts.join(" ")
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

fn classes(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().flat_map(classes).collect(),
        Value::Object(o) => o
            .get("value")
            .or_else(|| o.get("class"))
            .map(classes)
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().map(str::to_owned))
        .collect()
}

fn loader_dep(id: &str) -> bool {
    matches!(
        id,
        "minecraft"
            | "java"
            | "fabricloader"
            | "fabric-loader"
            | "quilt_loader"
            | "quilt-loader"
            | "forge"
            | "neoforge"
            | "javafml"
            | "lowcodefml"
    )
}

fn read_mixins(
    path: &Path,
    files: &[String],
    unknown: &mut Vec<String>,
) -> Result<Vec<MixinConfig>, String> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    for file in files {
        if !safe_name(file) {
            return Err(format!(
                "{}: unsafe mixin config name {file:?}",
                path.display()
            ));
        }
    }
    let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut zip = ZipArchive::new(file).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(files
        .iter()
        .map(|name| mixin_entry(&mut zip, name, unknown))
        .collect())
}

fn mixin_entry(
    zip: &mut ZipArchive<fs::File>,
    name: &str,
    unknown: &mut Vec<String>,
) -> MixinConfig {
    let mut config = MixinConfig {
        file: name.into(),
        package: String::new(),
        client: Vec::new(),
        server: Vec::new(),
        common: Vec::new(),
        targets: "unread".into(),
    };
    let f = match zip.by_name(name) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => {
            unknown.push(format!("mixin_configs: {name}: not in the jar"));
            return config;
        }
        Err(e) => {
            unknown.push(format!("mixin_configs: {name}: {e}"));
            return config;
        }
    };
    if f.size() > MAX_ENTRY {
        unknown.push(format!(
            "mixin_configs: {name}: larger than 1 MiB; not read"
        ));
        return config;
    }
    let mut bytes = Vec::new();
    if f.take(MAX_ENTRY + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_ENTRY {
        unknown.push(format!("mixin_configs: {name}: not readable"));
        return config;
    }
    let v: Value = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(_) => {
            unknown.push(format!(
                "mixin_configs: {name}: not plain JSON (comments or trailing text); contents unread"
            ));
            return config;
        }
    };
    config.package = get(&v, "package")
        .and_then(Value::as_str)
        .unwrap_or("")
        .into();
    if config.package.is_empty() {
        unknown.push(format!("mixin_configs: {name}: no package declared"));
    }
    config.common = strings(get(&v, "mixins").unwrap_or(&Value::Null));
    config.client = strings(get(&v, "client").unwrap_or(&Value::Null));
    config.server = strings(get(&v, "server").unwrap_or(&Value::Null));
    config
}

// ---------------------------------------------------------------- profiles

/// A hand-written report for a jar that cannot be shared. Every field is
/// optional but `mod_id`; absent ones are filled with `"unknown"` and a note.
/// `license` is the text, or `{"declared": ...}`; `census` is a full
/// [`Census`] object.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    #[serde(default)]
    mod_id: String,
    name: Option<String>,
    version: Option<String>,
    loader: Option<String>,
    minecraft: Option<String>,
    depends: Option<Vec<Depend>>,
    entrypoints: Option<Vec<Entrypoint>>,
    side: Option<String>,
    mixin_configs: Option<Vec<MixinConfig>>,
    license: Option<ProfileLicense>,
    /// The full report's census, every count.
    census: Option<Census>,
    #[serde(default)]
    unknown: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ProfileLicense {
    Text(String),
    Full { declared: String },
}

fn profile(text: &str, source: Source) -> Result<Intake, String> {
    let p: Profile = serde_json::from_str(text).map_err(|e| format!("profile.json: {e}"))?;
    if p.mod_id.trim().is_empty() {
        return Err("profile.json: mod_id is required".into());
    }
    let mut draft = Draft {
        unknown: p.unknown,
        ..Draft::default()
    };
    let loader = match p.loader {
        Some(loader) if LOADERS.contains(&loader.as_str()) => loader,
        Some(loader) => return Err(format!("profile.json: unknown loader {loader:?}")),
        None => {
            draft.missing("loader", "not given in profile");
            "unknown".into()
        }
    };
    let side = match p.side {
        Some(side) if SIDES.contains(&side.as_str()) => side,
        Some(side) => return Err(format!("profile.json: unknown side {side:?}")),
        None => {
            draft.missing("side", "not given in profile");
            "unknown".into()
        }
    };
    let name = p.name.unwrap_or_else(|| {
        draft.missing("name", "not given in profile");
        "unknown".into()
    });
    let version = p.version.unwrap_or_else(|| {
        draft.missing("version", "not given in profile");
        "unknown".into()
    });
    let minecraft = p.minecraft.unwrap_or_else(|| {
        draft.missing("minecraft", "not given in profile");
        "unknown".into()
    });
    let depends = p.depends.unwrap_or_else(|| {
        draft.missing("depends", "not given in profile");
        Vec::new()
    });
    for dep in &depends {
        if dep.id.trim().is_empty() {
            return Err("profile.json: a dependency has no id".into());
        }
    }
    let entrypoints = p.entrypoints.unwrap_or_else(|| {
        draft.missing("entrypoints", "not given in profile");
        Vec::new()
    });
    for e in &entrypoints {
        if e.class.trim().is_empty() {
            return Err("profile.json: an entrypoint has no class".into());
        }
    }
    let mut mixin_configs = p.mixin_configs.unwrap_or_else(|| {
        draft.missing("mixin_configs", "not given in profile");
        Vec::new()
    });
    for config in &mut mixin_configs {
        if !safe_name(&config.file) {
            return Err(format!(
                "profile.json: unsafe mixin config name {:?}",
                config.file
            ));
        }
        // Never echo a guess: targets are annotation data.
        config.targets = "unread".into();
    }
    if !mixin_configs.is_empty() {
        draft.note(
            "mixin_configs",
            "injection targets live in class annotations; targets are \"unread\", not guessed",
        );
    }
    if p.census.is_none() {
        draft.missing("census", "not given in profile");
    }
    let declared = match &p.license {
        Some(ProfileLicense::Text(text)) => text.clone(),
        Some(ProfileLicense::Full { declared }) => declared.clone(),
        None => {
            draft.missing("license", "not given in profile");
            String::new()
        }
    };
    let license = license(&declared, &mut draft);
    Ok(Intake {
        schema: 1,
        source,
        mod_id: p.mod_id,
        name,
        version,
        loader,
        minecraft,
        depends,
        entrypoints,
        side,
        mixin_configs,
        census: p.census.unwrap_or_default(),
        license,
        unknown: draft.unknown,
    })
}

/// A relative, forward-slash zip entry name inside the jar.
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && !(name.len() >= 2 && name.as_bytes()[1] == b':')
        && name.split('/').all(|part| part != "..")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        io::Write,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TempJar(PathBuf, PathBuf);

    impl Drop for TempJar {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
            let _ = fs::remove_dir_all(&self.1);
        }
    }

    fn temp_jar(name: &str, entries: &[(&str, &str)]) -> TempJar {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "horizon-intake-{}-{}-{n}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        let mut archive = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (entry, contents) in entries {
            archive
                .start_file(*entry, zip::write::SimpleFileOptions::default())
                .unwrap();
            archive.write_all(contents.as_bytes()).unwrap();
        }
        archive.finish().unwrap();
        TempJar(path, dir)
    }

    /// Everything except the file hash, which depends on zip timestamps.
    fn stable(report: &Intake) -> Value {
        let mut v = serde_json::to_value(report).unwrap();
        v["source"]["sha256"] = json!("<sha256>");
        v
    }

    #[test]
    fn reads_a_fabric_jar_with_entrypoint_and_mixin_config() {
        let jar = temp_jar(
            "gem-1.0.jar",
            &[
                (
                    "fabric.mod.json",
                    r#"{"schemaVersion":1,"id":"gem","name":"Gem","version":"1.0.0","license":"MIT",
                        "environment":"client",
                        "depends":{"minecraft":">=1.21 <1.22","fabricloader":">=0.15",
                                   "fabric-api":"*","cloth-config":">=13"},
                        "entrypoints":{"main":["com.example.Gem"],
                                       "client":[{"value":"com.example.GemClient"}],"server":[]},
                        "mixins":[{"config":"gem.mixins.json","environment":"client"}]}"#,
                ),
                (
                    "gem.mixins.json",
                    r#"{"required":true,"package":"com.example.mixin",
                        "mixins":["CommonMixin"],"client":["TitleMixin"],"server":["ServerMixin"]}"#,
                ),
                ("com/example/Gem.class", "not really a class"),
                ("assets/gem/lang/en_us.json", "{}"),
            ],
        );
        let report = read(&jar.0).unwrap();
        assert_eq!(
            stable(&report),
            json!({
                "schema": 1,
                "source": {"kind": "jar", "file_name": "gem-1.0.jar",
                           "sha256": "<sha256>", "size": report.source.size},
                "mod_id": "gem", "name": "Gem", "version": "1.0.0",
                "loader": "fabric", "minecraft": ">=1.21 <1.22",
                "depends": [
                    {"id": "cloth-config", "range": ">=13", "mandatory": true},
                    {"id": "fabric-api", "range": "*", "mandatory": true}
                ],
                "entrypoints": [
                    {"kind": "main", "class": "com.example.Gem"},
                    {"kind": "client", "class": "com.example.GemClient"}
                ],
                "side": "client",
                "mixin_configs": [{
                    "file": "gem.mixins.json", "package": "com.example.mixin",
                    "client": ["TitleMixin"], "server": ["ServerMixin"],
                    "common": ["CommonMixin"], "targets": "unread"
                }],
                "census": {"blockstates": 0, "item_models": 0, "recipes": 0,
                           "loot_tables": 0, "tags": 0, "worldgen": 0, "structures": 0,
                           "languages": 1, "textures": 0, "sounds": 0, "classes": 1,
                           "mixin_configs": 1},
                "license": {
                    "declared": "MIT", "kind": "permissive", "decision": "carry",
                    "reason": "permissive license: data and assets can be carried over with attribution"
                },
                "unknown": [
                    "mixin_configs: injection targets live in class annotations; targets are \"unread\", not guessed"
                ]
            })
        );
    }

    #[test]
    fn reads_a_neoforge_mixins_block_and_dependency_ranges() {
        let jar = temp_jar(
            "ruby.jar",
            &[
                (
                    "META-INF/neoforge.mods.toml",
                    r#"modLoader = "javafml"
license = "LGPL-3.0-only"
[[mods]]
modId = "ruby"
version = "1.2.0"
displayName = "Ruby"
[[dependencies.ruby]]
modId = "neoforge"
type = "required"
versionRange = "[21,)"
side = "BOTH"
[[dependencies.ruby]]
modId = "minecraft"
type = "required"
versionRange = "[1.21,1.22)"
side = "BOTH"
[[dependencies.ruby]]
modId = "geckolib"
type = "required"
versionRange = "[4,)"
[[dependencies.ruby]]
modId = "jei"
type = "optional"
versionRange = "[19,)"
[[mixins]]
config = "ruby.mixins.json"
"#,
                ),
                (
                    "ruby.mixins.json",
                    r#"{"package":"com.example.ruby.mixin","mixins":["RubyMixin"]}"#,
                ),
            ],
        );
        let report = read(&jar.0).unwrap();
        assert_eq!(
            (
                report.loader.as_str(),
                report.minecraft.as_str(),
                report.side.as_str(),
                report.license.kind.as_str(),
                report.license.decision.as_str(),
            ),
            ("neoforge", "[1.21,1.22)", "both", "copyleft", "ask-author")
        );
        assert_eq!(
            report.depends,
            [
                Depend {
                    id: "geckolib".into(),
                    range: "[4,)".into(),
                    mandatory: true
                },
                Depend {
                    id: "jei".into(),
                    range: "[19,)".into(),
                    mandatory: false
                }
            ]
        );
        assert!(report.entrypoints.is_empty());
        assert_eq!(report.mixin_configs[0].common, ["RubyMixin"]);
        assert_eq!(report.mixin_configs[0].targets, "unread");
        assert!(report.unknown.iter().any(|n| n.starts_with("entrypoints:")));
        assert!(
            report
                .unknown
                .iter()
                .any(|n| n.starts_with("mixin_configs: injection targets"))
        );
    }

    #[test]
    fn a_jar_without_metadata_is_all_unknown() {
        let jar = temp_jar("plain.jar", &[("com/example/Thing.class", "x")]);
        let report = read(&jar.0).unwrap();
        assert_eq!(
            (
                report.mod_id.as_str(),
                report.name.as_str(),
                report.version.as_str(),
                report.loader.as_str(),
                report.minecraft.as_str(),
                report.side.as_str(),
                report.license.declared.as_str(),
                report.license.kind.as_str(),
                report.license.decision.as_str(),
                report.census.classes,
            ),
            (
                "plain", "unknown", "unknown", "unknown", "unknown", "unknown", "unknown",
                "unknown", "unknown", 1
            )
        );
        assert!(report.depends.is_empty());
        assert!(report.entrypoints.is_empty());
        assert!(report.mixin_configs.is_empty());
        assert_eq!(
            report.unknown,
            [
                "depends: no recognised mod metadata file",
                "entrypoints: no recognised mod metadata file",
                "license: no license declared in metadata",
                "loader: no recognised metadata file (fabric.mod.json, quilt.mod.json, META-INF/neoforge.mods.toml, META-INF/mods.toml, mcmod.info)",
                "minecraft: no recognised mod metadata file",
                "mixin_configs: no recognised mod metadata file",
                "mod_id: no recognised mod metadata file",
                "name: not declared in metadata",
                "side: no recognised mod metadata file",
                "version: not declared in metadata",
            ]
        );
    }

    #[test]
    fn rejects_a_traversal_entry() {
        let jar = temp_jar("evil.jar", &[("../outside.txt", "x")]);
        let error = read(&jar.0).unwrap_err();
        assert!(error.contains("unsafe entry name"), "{error}");
    }

    #[test]
    fn a_mixin_config_with_comments_becomes_an_unknown_note() {
        let jar = temp_jar(
            "commented.jar",
            &[
                (
                    "fabric.mod.json",
                    r#"{"id":"commented","name":"Commented","version":"1","license":"Apache-2.0",
                        "depends":{"minecraft":"1.21"},"mixins":["commented.mixins.json"]}"#,
                ),
                (
                    "commented.mixins.json",
                    "// a comment\n{\"package\":\"a.b\",\"mixins\":[]} trailing",
                ),
            ],
        );
        let report = read(&jar.0).unwrap();
        assert_eq!(report.mixin_configs.len(), 1);
        assert!(report.mixin_configs[0].common.is_empty());
        assert_eq!(report.mixin_configs[0].targets, "unread");
        assert!(report.unknown.iter().any(|n| n.contains("not plain JSON")));
        assert_eq!(report.side, "both");
    }

    #[test]
    fn reads_and_fills_a_profile() {
        let profile = r#"{"mod_id":"shared","name":"Shared Mod","license":"MIT"}"#;
        let dir = std::env::temp_dir().join(format!(
            "horizon-intake-profile-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.json");
        fs::write(&path, profile).unwrap();
        let report = read(&path).unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(
            (
                report.source.kind.as_str(),
                report.source.file_name.as_str(),
                report.source.size,
                report.source.sha256.len(),
                report.mod_id.as_str(),
                report.name.as_str(),
                report.version.as_str(),
                report.loader.as_str(),
                report.minecraft.as_str(),
                report.side.as_str(),
                report.license.kind.as_str(),
                report.license.decision.as_str(),
            ),
            (
                "profile",
                "profile.json",
                profile.len() as u64,
                64,
                "shared",
                "Shared Mod",
                "unknown",
                "unknown",
                "unknown",
                "unknown",
                "permissive",
                "carry"
            )
        );
        assert_eq!(report.census, Census::default());
        assert!(report.depends.is_empty());
        assert_eq!(
            report.unknown,
            [
                "census: not given in profile",
                "depends: not given in profile",
                "entrypoints: not given in profile",
                "loader: not given in profile",
                "minecraft: not given in profile",
                "mixin_configs: not given in profile",
                "side: not given in profile",
                "version: not given in profile",
            ]
        );
    }

    fn temp_profile(text: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "horizon-intake-profile-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.json");
        fs::write(&path, text).unwrap();
        (path, dir)
    }

    #[test]
    fn a_profile_rejects_misspelled_fields_and_echoes_the_rest() {
        let (path, dir) = temp_profile(
            r#"{"mod_id":"m2","loader":"neoforge","side":"both","minecraft":"1.21.1",
                "depends":[{"id":"geckolib","range":"[4,)","mandatory":true}],
                "entrypoints":[{"kind":"mod","class":"com.example.M2"}],
                "license":{"declared":"MIT"},
                "census":{"blockstates":0,"item_models":0,"recipes":0,"loot_tables":0,
                          "tags":0,"worldgen":0,"structures":0,"languages":0,"textures":0,
                          "sounds":0,"classes":3,"mixin_configs":0},
                "unknown":["targets: class bytes not shared"]}"#,
        );
        let report = read(&path).unwrap();
        fs::write(&path, r#"{"mod_id":"m2","licence":"MIT"}"#).unwrap();
        assert!(read(&path).unwrap_err().contains("unknown field `licence`"));
        let _ = fs::remove_dir_all(dir);
        assert_eq!(
            (
                report.loader.as_str(),
                report.side.as_str(),
                report.minecraft.as_str(),
                report.census.classes,
                report.license.decision.as_str(),
                report.unknown.as_slice(),
            ),
            (
                "neoforge",
                "both",
                "1.21.1",
                3,
                "carry",
                [
                    "mixin_configs: not given in profile".to_owned(),
                    "name: not given in profile".to_owned(),
                    "targets: class bytes not shared".to_owned(),
                    "version: not given in profile".to_owned(),
                ]
                .as_slice()
            )
        );
        assert_eq!(report.depends[0].range, "[4,)");
        assert_eq!(report.entrypoints[0].class, "com.example.M2");
    }

    #[test]
    fn a_profile_needs_a_mod_id_and_never_echoes_mixin_targets() {
        let dir = std::env::temp_dir().join(format!(
            "horizon-intake-profile-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.json");
        fs::write(&path, r#"{"name":"No Id"}"#).unwrap();
        assert!(read(&path).unwrap_err().contains("mod_id is required"));
        fs::write(
            &path,
            r#"{"mod_id":"m","loader":"fabric","side":"client",
                "license":{"declared":"all-rights-reserved"},
                "mixin_configs":[{"file":"m.mixins.json","package":"p","client":[],
                                  "server":[],"common":["A"],"targets":"guessed"}]}"#,
        )
        .unwrap();
        let report = read(&path).unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(report.mixin_configs[0].targets, "unread");
        assert_eq!(report.license.kind, "all-rights-reserved");
        assert_eq!(report.license.decision, "ask-author");
    }
}
