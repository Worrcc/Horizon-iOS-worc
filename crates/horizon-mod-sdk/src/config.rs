//! Typed mod config (capability `storage`; the page needs `ui`): entries with a
//! default, bounds and a comment, kept in one storage file per scope.
//!
//! Scopes are `common`, `client` and `server` (`config.common`, `config.client`,
//! `config.server`). Each side keeps its own files: a mod loads the scopes its
//! side reads, and nothing is synced between the client and the server. The
//! file is text: a `# comment` line, then `name = value` per entry. A line that
//! does not parse, or a value out of bounds, keeps the default (numbers are
//! clamped), so a hand-edited file cannot stop the mod.
//!
//! The settings page is built with [`Config::widgets`]; the mod calls
//! `ui::set_settings` with them and passes each `ui-events::select` to
//! [`Config::click`]. A click steps a value (flip, next choice, next number,
//! wrapping at the max), so text entries are shown but cannot be edited there.

use crate::{storage, ui};

/// Most entries a scope holds: the page has one widget for each.
pub const MAX_ENTRIES: usize = 64;
/// Longest text value kept (a page label holds 256 characters).
pub const MAX_TEXT: usize = 128;
/// Bytes of a scope's file read; the rest is ignored.
const MAX_FILE: usize = 16 * 1024;

/// Which storage file the entries live in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Common,
    Client,
    Server,
}

impl Scope {
    fn key(self) -> &'static str {
        match self {
            Scope::Common => "config.common",
            Scope::Client => "config.client",
            Scope::Server => "config.server",
        }
    }
}

/// An entry's type, default and bounds.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Bool(bool),
    /// A click adds `step` (at least 1), wrapping from `max` to `min`.
    Int {
        default: i64,
        min: i64,
        max: i64,
        step: i64,
    },
    /// A click adds `step` (above 0), wrapping from `max` to `min`.
    Float {
        default: f64,
        min: f64,
        max: f64,
        step: f64,
    },
    /// Read and written in the file; shown on the page, not editable there.
    Text(&'static str),
    /// One of `choices`, stored by name; a click moves to the next one.
    Choice {
        default: &'static str,
        choices: &'static [&'static str],
    },
}

/// One config entry. `name` is the file key: `[a-z0-9_]`, unique in its scope.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub name: &'static str,
    /// Written above the entry in the file; each line is one `#` line.
    pub comment: &'static str,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Choice(usize),
}

/// A scope's entries and their current values.
#[derive(Debug)]
pub struct Config {
    scope: Scope,
    id_base: u32,
    entries: &'static [Entry],
    values: Vec<Value>,
}

fn default_of(kind: &Kind) -> Value {
    match *kind {
        Kind::Bool(b) => Value::Bool(b),
        Kind::Int { default, .. } => Value::Int(default),
        Kind::Float { default, .. } => Value::Float(default),
        Kind::Text(t) => Value::Text(t.into()),
        Kind::Choice { default, choices } => {
            Value::Choice(choices.iter().position(|c| *c == default).unwrap_or(0))
        }
    }
}

fn parse_value(kind: &Kind, raw: &str) -> Option<Value> {
    match *kind {
        Kind::Bool(_) => match raw {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            _ => None,
        },
        // `max`/`min` rather than `clamp`: a bad author-given range must not panic.
        Kind::Int { min, max, .. } => raw
            .parse::<i64>()
            .ok()
            .map(|v| Value::Int(v.max(min).min(max))),
        Kind::Float { min, max, .. } => raw
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| Value::Float(v.max(min).min(max))),
        Kind::Text(_) => Some(Value::Text(raw.chars().take(MAX_TEXT).collect())),
        Kind::Choice { choices, .. } => choices.iter().position(|c| *c == raw).map(Value::Choice),
    }
}

fn value_text(entry: &Entry, value: &Value) -> String {
    match (value, entry.kind) {
        (Value::Bool(b), _) => b.to_string(),
        (Value::Int(v), _) => v.to_string(),
        (Value::Float(v), _) => v.to_string(),
        (Value::Text(t), _) => t.replace(['\n', '\r'], " "),
        (Value::Choice(i), Kind::Choice { choices, .. }) => {
            choices.get(*i).copied().unwrap_or("").into()
        }
        (Value::Choice(_), _) => String::new(),
    }
}

/// Loads `scope` from storage: the stored values where they parse, else the defaults.
/// `id_base` is the first page widget id; the entries take `id_base..id_base + len`.
pub fn load(scope: Scope, id_base: u32, entries: &'static [Entry]) -> Config {
    let bytes = storage::get(scope.key()).unwrap_or_default();
    parse(scope, id_base, entries, &bytes)
}

fn parse(scope: Scope, id_base: u32, entries: &'static [Entry], bytes: &[u8]) -> Config {
    let mut values: Vec<Value> = entries.iter().map(|e| default_of(&e.kind)).collect();
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_FILE)]);
    for line in text.lines() {
        let Some((name, raw)) = line.split_once('=') else {
            continue;
        };
        let (name, raw) = (name.trim(), raw.trim());
        if let Some(i) = entries.iter().position(|e| e.name == name)
            && let Some(v) = parse_value(&entries[i].kind, raw)
        {
            values[i] = v;
        }
    }
    Config {
        scope,
        id_base,
        entries,
        values,
    }
}

impl Config {
    /// Writes the scope's file: one storage `set`.
    pub fn save(&self) -> Result<(), String> {
        storage::set(self.scope.key(), &self.serialize())
    }

    fn serialize(&self) -> Vec<u8> {
        let mut out = String::new();
        for (e, v) in self.entries.iter().zip(&self.values) {
            for line in e.comment.lines() {
                out.push_str("# ");
                out.push_str(line);
                out.push('\n');
            }
            out.push_str(e.name);
            out.push_str(" = ");
            out.push_str(&value_text(e, v));
            out.push('\n');
        }
        out.into_bytes()
    }

    fn index(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    /// The bool `name`; false if there is no such entry.
    pub fn flag(&self, name: &str) -> bool {
        matches!(
            self.index(name).map(|i| &self.values[i]),
            Some(Value::Bool(true))
        )
    }

    /// The integer `name`; 0 if there is no such entry.
    pub fn int(&self, name: &str) -> i64 {
        match self.index(name).map(|i| &self.values[i]) {
            Some(Value::Int(v)) => *v,
            _ => 0,
        }
    }

    /// The float `name`; 0 if there is no such entry.
    pub fn float(&self, name: &str) -> f64 {
        match self.index(name).map(|i| &self.values[i]) {
            Some(Value::Float(v)) => *v,
            _ => 0.0,
        }
    }

    /// The text `name`; empty if there is no such entry.
    pub fn text(&self, name: &str) -> &str {
        match self.index(name).map(|i| &self.values[i]) {
            Some(Value::Text(t)) => t,
            _ => "",
        }
    }

    /// The chosen name of the choice `name`; empty if there is no such entry.
    pub fn choice(&self, name: &str) -> &str {
        match self.index(name) {
            Some(i) => match (&self.values[i], self.entries[i].kind) {
                (Value::Choice(c), Kind::Choice { choices, .. }) => {
                    choices.get(*c).copied().unwrap_or("")
                }
                _ => "",
            },
            None => "",
        }
    }

    /// One widget per entry, as the settings page shows them: a button for
    /// each bool, number and choice, and a text widget for each text entry.
    /// Labels read `name: value`.
    pub fn widgets(&self) -> Result<Vec<ui::Widget>, String> {
        if self.entries.len() > MAX_ENTRIES {
            return Err(format!("a config holds at most {MAX_ENTRIES} entries"));
        }
        Ok(self
            .entries
            .iter()
            .zip(&self.values)
            .enumerate()
            .map(|(i, (e, v))| {
                let id = self.id_base.wrapping_add(i as u32);
                let label: String = format!("{}: {}", e.name, value_text(e, v))
                    .chars()
                    .take(256)
                    .collect();
                match e.kind {
                    Kind::Text(_) => ui::Widget::Text(ui::TextWidget {
                        id,
                        text: label,
                        color: 0,
                    }),
                    _ => ui::Widget::Button(ui::ButtonWidget { id, label }),
                }
            })
            .collect())
    }

    /// A click on widget `id`: steps its value as described on [`Kind`]. True
    /// if `id` is one of this config's widgets and its value changed (then
    /// `save` it and refresh the page).
    pub fn click(&mut self, id: u32) -> bool {
        let Some(i) = id
            .checked_sub(self.id_base)
            .map(|d| d as usize)
            .filter(|&i| i < self.entries.len())
        else {
            return false;
        };
        let next = match (self.entries[i].kind, &self.values[i]) {
            (Kind::Bool(_), Value::Bool(b)) => Some(Value::Bool(!b)),
            (Kind::Int { min, max, step, .. }, Value::Int(v)) => {
                let n = v.saturating_add(step.max(1));
                Some(Value::Int(if n > max { min } else { n }))
            }
            (Kind::Float { min, max, step, .. }, Value::Float(v)) if step > 0.0 => {
                let n = ((v + step) * 1e6).round() / 1e6;
                Some(Value::Float(if n > max { min } else { n }))
            }
            (Kind::Choice { choices, .. }, Value::Choice(c)) if !choices.is_empty() => {
                Some(Value::Choice((c + 1) % choices.len()))
            }
            _ => None,
        };
        match next {
            Some(v) if v != self.values[i] => {
                self.values[i] = v;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static ENTRIES: &[Entry] = &[
        Entry {
            name: "enabled",
            comment: "On or off.",
            kind: Kind::Bool(false),
        },
        Entry {
            name: "radius",
            comment: "Blocks.\nTwo lines.",
            kind: Kind::Int {
                default: 5,
                min: 1,
                max: 7,
                step: 1,
            },
        },
        Entry {
            name: "scale",
            comment: "Multiplier.",
            kind: Kind::Float {
                default: 1.0,
                min: 0.5,
                max: 2.0,
                step: 0.5,
            },
        },
        Entry {
            name: "motd",
            comment: "Text.",
            kind: Kind::Text("hello"),
        },
        Entry {
            name: "mode",
            comment: "Pick.",
            kind: Kind::Choice {
                default: "easy",
                choices: &["easy", "hard"],
            },
        },
    ];

    fn parsed(text: &str) -> Config {
        parse(Scope::Server, 100, ENTRIES, text.as_bytes())
    }

    #[test]
    fn missing_or_empty_file_gives_defaults() {
        let c = parsed("");
        assert!(!c.flag("enabled"));
        assert_eq!(c.int("radius"), 5);
        assert_eq!(c.float("scale"), 1.0);
        assert_eq!(c.text("motd"), "hello");
        assert_eq!(c.choice("mode"), "easy");
        assert_eq!(c.int("nope"), 0);
    }

    #[test]
    fn bad_lines_keep_defaults_and_numbers_clamp() {
        let c = parsed(
            "enabled = maybe\nradius = 99\nscale = NaN\nmode = nope\nno equals here\nmotd = hi\n",
        );
        assert!(!c.flag("enabled"));
        assert_eq!(c.int("radius"), 7);
        assert_eq!(c.float("scale"), 1.0);
        assert_eq!(c.choice("mode"), "easy");
        assert_eq!(c.text("motd"), "hi");
        assert_eq!(parsed("scale = 0.01").float("scale"), 0.5);
        assert_eq!(parsed("radius = -4").int("radius"), 1);
    }

    #[test]
    fn save_round_trips_through_the_file_text() {
        let mut c = parsed("");
        assert!(c.click(100));
        assert!(c.click(101));
        assert!(c.click(104));
        let text = String::from_utf8(c.serialize()).unwrap();
        assert!(
            text.contains("# Blocks.\n# Two lines.\nradius = 6\n"),
            "{text}"
        );
        let back = parse(Scope::Server, 100, ENTRIES, text.as_bytes());
        assert!(back.flag("enabled"));
        assert_eq!(back.int("radius"), 6);
        assert_eq!(back.choice("mode"), "hard");
    }

    #[test]
    fn clicks_step_and_wrap() {
        let mut c = parsed("radius = 6");
        assert!(c.click(101));
        assert_eq!(c.int("radius"), 7);
        assert!(c.click(101));
        assert_eq!(c.int("radius"), 1);
        assert!(c.click(102));
        assert_eq!(c.float("scale"), 1.5);
        assert!(c.click(102));
        assert!(c.click(102));
        assert_eq!(c.float("scale"), 0.5);
        assert!(c.click(104));
        assert_eq!(c.choice("mode"), "hard");
        assert!(c.click(104));
        assert_eq!(c.choice("mode"), "easy");
    }

    #[test]
    fn clicks_ignore_text_and_foreign_ids() {
        let mut c = parsed("");
        assert!(!c.click(103));
        assert!(!c.click(99));
        assert!(!c.click(105));
    }

    #[test]
    fn widgets_label_each_entry_and_ids_follow_the_base() {
        let c = parsed("enabled = true");
        let w = c.widgets().unwrap();
        assert_eq!(w.len(), 5);
        match &w[0] {
            ui::Widget::Button(b) => {
                assert_eq!(b.id, 100);
                assert_eq!(b.label, "enabled: true");
            }
            _ => panic!("button expected"),
        }
        assert!(matches!(&w[3], ui::Widget::Text(t) if t.id == 103 && t.text == "motd: hello"));
    }

    #[test]
    fn too_many_entries_are_refused_for_the_page() {
        static MANY: [Entry; MAX_ENTRIES + 1] = [Entry {
            name: "a",
            comment: "",
            kind: Kind::Bool(false),
        }; MAX_ENTRIES + 1];
        let c = parse(Scope::Common, 0, &MANY, b"");
        assert!(c.widgets().is_err());
    }
}
