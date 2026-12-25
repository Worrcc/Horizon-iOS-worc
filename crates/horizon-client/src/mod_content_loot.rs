//! Loot modifiers: a content mod's loot in tables it does not own (vanilla's,
//! another mod's), as NeoForge's global loot modifiers add it. Each is a file
//! in `data/<ns>/loot_modifiers/`.
//!
//! They rewrite the tables when the content root builds, so both loot engines
//! roll them as any table: `neoforge:add_table` appends a pool that rolls its
//! `table`, and `horizon:replace_with_table` rolls its `table` instead of the
//! whole original when its condition holds. A table no modifier names keeps
//! its file.
use super::{Overlay, Result, out_path};
use serde_json::{Value, json};

/// Whether a mod file is a loot modifier.
pub(super) fn is_modifier(file: &str) -> bool {
    file.ends_with(".json")
        && (file.strip_prefix("data/"))
            .and_then(|f| f.split_once('/'))
            .is_some_and(|(_, rest)| rest.starts_with("loot_modifiers/"))
}

/// One loot modifier file.
pub(super) struct Modifier {
    /// `<mod>: <file>`, for warnings.
    name: String,
    /// The table it changes.
    target: String,
    /// The table it rolls.
    table: String,
    replace: bool,
    /// Its conditions besides the target's, in 26.3's shape.
    conditions: Vec<Value>,
    priority: i64,
}

/// `minecraft:` for an id written without a namespace.
fn full(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// A condition's kind in `type`, as 26.3 has it (older files: `condition`).
fn kind_in_type(c: &mut Value) {
    if let Some(o) = c.as_object_mut() {
        if let Some(Value::String(kind)) = o.remove("condition") {
            o.insert("type".into(), kind.into());
        }
        if let Some(Value::String(kind)) = o.get_mut("type") {
            *kind = full(kind);
        }
        for key in ["term", "terms"] {
            match o.get_mut(key) {
                Some(Value::Array(terms)) => terms.iter_mut().for_each(kind_in_type),
                Some(term) => kind_in_type(term),
                None => {}
            }
        }
    }
}

/// The conditions that must all hold, from a list or nested `all_of`s.
fn flatten(c: Value, out: &mut Vec<Value>) {
    match c {
        Value::Null => {}
        Value::Array(list) => list.into_iter().for_each(|c| flatten(c, out)),
        mut c if c["type"] == "minecraft:all_of" => flatten(c["terms"].take(), out),
        c => out.push(c),
    }
}

/// The first condition kind the loot engines cannot answer: it would never
/// hold, so the loot would silently never drop.
fn unread(c: &Value) -> Option<&str> {
    let own = c["type"]
        .as_str()
        .filter(|kind| !kind.starts_with("minecraft:") && *kind != "horizon:context_param");
    own.or_else(|| unread_in(&c["term"]))
        .or_else(|| c["terms"].as_array()?.iter().find_map(unread))
}
fn unread_in(c: &Value) -> Option<&str> {
    c.is_object().then(|| unread(c)).flatten()
}

impl Modifier {
    /// The modifier in `text`. One of a type or with a condition Horizon does
    /// not read is skipped with a line in `warnings`; a malformed one of a
    /// type that is read is an error.
    pub(super) fn read(
        mod_id: &str,
        file: &str,
        text: &str,
        warnings: &mut Vec<String>,
    ) -> Result<Option<Self>> {
        let name = format!("mod {mod_id}: {file}");
        let mut doc: Value = serde_json::from_str(text).map_err(|e| format!("{name}: {e}"))?;
        let replace = match doc["type"].as_str() {
            Some("neoforge:add_table") => false,
            Some("horizon:replace_with_table") => true,
            Some(other) => {
                warnings.push(format!(
                    "{name}: skipped, loot modifier type {other} is not read"
                ));
                return Ok(None);
            }
            None => return Err(format!("{name}: no type").into()),
        };
        let table = full(doc["table"].as_str().ok_or(format!("{name}: no table"))?);
        let priority = match &doc["priority"] {
            Value::Null => 1000,
            p => p
                .as_i64()
                .ok_or(format!("{name}: priority: not an integer"))?,
        };
        let mut all = Vec::new();
        for key in ["condition", "conditions"] {
            let mut c = doc[key].take();
            match &mut c {
                Value::Array(list) => list.iter_mut().for_each(kind_in_type),
                c => kind_in_type(c),
            }
            flatten(c, &mut all);
        }
        let (ids, conditions): (Vec<_>, Vec<_>) =
            (all.into_iter()).partition(|c| c["type"] == "neoforge:loot_table_id");
        let [id] = ids.as_slice() else {
            warnings.push(format!(
                "{name}: skipped, it needs one neoforge:loot_table_id"
            ));
            return Ok(None);
        };
        let target = (id["loot_table_id"].as_str()).ok_or(format!("{name}: no loot_table_id"))?;
        if let Some(kind) = conditions.iter().find_map(unread) {
            warnings.push(format!("{name}: skipped, condition {kind} is not read"));
            return Ok(None);
        }
        Ok(Some(Self {
            target: full(target),
            name,
            table,
            replace,
            conditions,
            priority,
        }))
    }

    fn change(&self, original: &mut Value) {
        let mut entry = json!({"type": "minecraft:loot_table", "value": self.table});
        let mut pool = json!({"rolls": 1});
        let condition = json!({"type": "minecraft:all_of", "terms": self.conditions});
        // The original's pools and modifier, rolled as one entry.
        let inline = |original: &mut Value| {
            let mut table = json!({"pools": original["pools"].take()});
            if let Some(modifier) = original.as_object_mut().and_then(|o| o.remove("modifier")) {
                table["modifier"] = modifier;
            }
            json!({"type": "minecraft:loot_table", "value": table})
        };
        if self.replace {
            entry["condition"] = condition;
            pool["entries"] = json!([{"type": "minecraft:alternatives",
                "children": [entry, inline(original)]}]);
            original["pools"] = json!([pool]);
            return;
        }
        pool["condition"] = condition;
        pool["entries"] = json!([entry]);
        // The table's own modifier must not change the added loot.
        if original.get("modifier").is_some_and(|m| !m.is_null()) {
            let kept = inline(original);
            original["pools"] = json!([{"rolls": 1, "entries": [kept]}]);
        }
        match original["pools"].as_array_mut() {
            Some(pools) => pools.push(pool),
            None => original["pools"] = json!([pool]),
        }
    }
}

/// `data/<ns>/loot_table/<path>.json` of a table id.
fn table_file(id: &str) -> Option<String> {
    let (ns, path) = id.split_once(':')?;
    let file = format!("data/{ns}/loot_table/{path}.json");
    horizon_mods::content::check_path(&file).ok()?;
    Some(file)
}

/// Changes the tables in the overlay, which holds every mod's files by now:
/// lower `priority` first, then in mod and file order.
pub(super) fn apply(
    overlay: &Overlay<'_>,
    modifiers: &mut [Modifier],
    warnings: &mut Vec<String>,
) -> Result<()> {
    modifiers.sort_by_key(|m| m.priority);
    for m in modifiers {
        let known = |id| table_file(id).filter(|f| out_path(overlay, f).is_file());
        if known(&m.table).is_none() {
            warnings.push(format!("{}: skipped, no loot table {}", m.name, m.table));
            continue;
        }
        let Some(file) = known(&m.target) else {
            warnings.push(format!("{}: skipped, no loot table {}", m.name, m.target));
            continue;
        };
        let mut table: Value = serde_json::from_slice(&std::fs::read(out_path(overlay, &file))?)
            .map_err(|e| format!("{file}: {e}"))?;
        if !table.is_object() {
            return Err(format!("{file}: not an object").into());
        }
        m.change(&mut table);
        overlay.write(&file, &serde_json::to_vec(&table)?)?;
    }
    Ok(())
}
