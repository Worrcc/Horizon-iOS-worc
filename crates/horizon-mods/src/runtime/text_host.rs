//! API 52: `players.tell-rich` (a JSON text component, validated and built
//! into the engine's [`Text`]) and `text.format` (placeholders from a map).
use super::*;
use crate::runtime::channel_host;
use horizon_client_core::text::{ClickEvent, Style, Text, named_color};
use serde_json::Value;
use server_bindings::horizon::mods::text;

/// The deepest a rich text component nests (the root is 1).
pub const RICH_DEPTH: usize = 8;
/// Components in one rich text, and characters of text plus click values.
pub const RICH_NODES: usize = 256;
pub const RICH_CHARS: usize = 4096;
/// The JSON a rich text may carry, in bytes.
pub const RICH_BYTES: usize = 64 << 10;
/// Placeholder pairs `format` takes, and the characters it returns.
pub const FORMAT_VARS: usize = 64;
pub const FORMAT_CHARS: usize = 4096;
/// Text calls (`format` and `tell-rich`) per mod per tick.
pub const TEXT_CALLS: usize = 64;

const KEYS: [&str; 8] = [
    "text",
    "color",
    "bold",
    "italic",
    "underlined",
    "click_event",
    "hover_event",
    "extra",
];

struct Budget {
    nodes: usize,
    chars: usize,
}

/// Parses a rich text (a JSON text component) into the engine's text.
pub fn parse_rich(json: &str) -> Result<Text, String> {
    if json.len() > RICH_BYTES {
        return Err("rich text over 64 KiB".into());
    }
    let value: Value =
        serde_json::from_str(json).map_err(|e| format!("rich text is not JSON: {e}"))?;
    let mut budget = Budget { nodes: 0, chars: 0 };
    component(&value, &Style::default(), 1, &mut budget)
}

fn count_chars(b: &mut Budget, s: &str) -> Result<(), String> {
    b.chars += s.chars().count();
    if b.chars > RICH_CHARS {
        return Err(format!("rich text over {RICH_CHARS} characters"));
    }
    Ok(())
}

/// One component (a string, or an object with the keys in `KEYS`), with
/// `base` as the style it inherits.
fn component(v: &Value, base: &Style, depth: usize, b: &mut Budget) -> Result<Text, String> {
    if depth > RICH_DEPTH {
        return Err(format!("rich text nests deeper than {RICH_DEPTH}"));
    }
    b.nodes += 1;
    if b.nodes > RICH_NODES {
        return Err(format!("rich text over {RICH_NODES} components"));
    }
    let (text, own, extra) = match v {
        Value::String(s) => (s.clone(), Style::default(), None),
        Value::Object(o) => {
            if let Some(k) = o.keys().find(|k| !KEYS.contains(&k.as_str())) {
                return Err(format!("unknown rich text key {k}"));
            }
            let text = match o.get("text") {
                None => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(_) => return Err("rich text text must be a string".into()),
            };
            let own = Style {
                color: o.get("color").map(color).transpose()?,
                bold: flag(o, "bold")?,
                italic: flag(o, "italic")?,
                underlined: flag(o, "underlined")?,
                click: o.get("click_event").map(|c| click(c, b)).transpose()?,
                hover: o
                    .get("hover_event")
                    .map(|h| hover(h, depth, b))
                    .transpose()?
                    .map(Box::new),
                ..Style::default()
            };
            let extra = match o.get("extra") {
                None => None,
                Some(Value::Array(a)) => Some(a),
                Some(_) => return Err("rich text extra must be a list".into()),
            };
            (text, own, extra)
        }
        _ => return Err("a rich text component is a string or an object".into()),
    };
    count_chars(b, &text)?;
    let mut eff = own;
    eff.inherit(base);
    let mut out = Text::literal(text);
    for child in extra.into_iter().flatten() {
        out.push(component(child, &eff, depth + 1, b)?);
    }
    Ok(out.with_style(&eff))
}

fn color(v: &Value) -> Result<u32, String> {
    let s = v.as_str().ok_or("rich text color must be a string")?;
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 && hex.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Ok(u32::from_str_radix(hex, 16).unwrap_or(0));
        }
        return Err(format!("bad rich text color {s}"));
    }
    named_color(s).ok_or_else(|| format!("unknown rich text color {s}"))
}

fn flag(o: &serde_json::Map<String, Value>, key: &str) -> Result<Option<bool>, String> {
    match o.get(key) {
        None => Ok(None),
        Some(Value::Bool(f)) => Ok(Some(*f)),
        Some(_) => Err(format!("rich text {key} must be true or false")),
    }
}

/// An object whose keys are `action` and the `keys` given, and nothing else.
fn event<'a>(
    v: &'a Value,
    keys: &[&str],
) -> Result<(&'a str, &'a serde_json::Map<String, Value>), String> {
    let o = v.as_object().ok_or("a rich text event is an object")?;
    if let Some(k) = o
        .keys()
        .find(|k| *k != "action" && !keys.contains(&k.as_str()))
    {
        return Err(format!("unknown rich text event key {k}"));
    }
    let name = o
        .get("action")
        .and_then(Value::as_str)
        .ok_or("a rich text event needs an action")?;
    Ok((name, o))
}

fn text_of(
    o: &serde_json::Map<String, Value>,
    key: &str,
    b: &mut Budget,
) -> Result<String, String> {
    let s = o
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("a rich text event needs {key}"))?;
    if s.is_empty() {
        return Err(format!("empty {key} in a rich text event"));
    }
    count_chars(b, s)?;
    Ok(s.to_owned())
}

fn click(v: &Value, b: &mut Budget) -> Result<ClickEvent, String> {
    let (name, o) = event(v, &["command", "url"])?;
    Ok(match name {
        "run_command" => ClickEvent::RunCommand(text_of(o, "command", b)?),
        "suggest_command" => ClickEvent::SuggestCommand(text_of(o, "command", b)?),
        "open_url" => {
            let url = text_of(o, "url", b)?;
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err("open_url needs an http or https link".into());
            }
            ClickEvent::OpenUrl(url)
        }
        _ => return Err("click_event is run_command, suggest_command or open_url".into()),
    })
}

fn hover(v: &Value, depth: usize, b: &mut Budget) -> Result<Text, String> {
    let (name, o) = event(v, &["value"])?;
    if name != "show_text" {
        return Err("hover_event is show_text".into());
    }
    let value = o.get("value").ok_or("hover_event needs a value")?;
    component(value, &Style::default(), depth + 1, b)
}

/// The placeholder starting at byte `at` of `t` and the name it holds, with
/// the byte after it: `%name%` or `${name}`, `name` ASCII letters, digits, `_`, `.`, `-`.
fn placeholder(t: &str, at: usize) -> Option<(usize, &str)> {
    let b = t.as_bytes();
    let (close, start) = match b[at] {
        b'%' => (b'%', at + 1),
        b'$' if b.get(at + 1) == Some(&b'{') => (b'}', at + 2),
        _ => return None,
    };
    let len = b.get(start..)?.iter().position(|&c| c == close)?;
    let name = &t[start..start + len];
    let valid = !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'));
    valid.then_some((start + len + 1, name))
}

/// `template` with each placeholder whose name is in `vars` replaced (the last
/// pair with a name wins); other text stays as written. Values are not expanded again.
pub fn format_placeholders(template: &str, vars: &[(String, String)]) -> Result<String, String> {
    if vars.len() > FORMAT_VARS {
        return Err(format!("at most {FORMAT_VARS} vars"));
    }
    if template.chars().count() > FORMAT_CHARS {
        return Err(format!("template over {FORMAT_CHARS} characters"));
    }
    let mut out = String::new();
    let mut chars = 0usize;
    let mut at = 0;
    while at < template.len() {
        if let Some((end, name)) = placeholder(template, at)
            && let Some((_, value)) = vars.iter().rev().find(|(k, _)| k == name)
        {
            chars += value.chars().count();
            if chars > FORMAT_CHARS {
                return Err(format!("text over {FORMAT_CHARS} characters"));
            }
            out.push_str(value);
            at = end;
            continue;
        }
        let Some(c) = template[at..].chars().next() else {
            break;
        };
        chars += 1;
        if chars > FORMAT_CHARS {
            return Err(format!("text over {FORMAT_CHARS} characters"));
        }
        out.push(c);
        at += c.len_utf8();
    }
    Ok(out)
}

impl State {
    /// API 52: one text call of this mod's per tick (`TEXT_CALLS`).
    pub(super) fn text_call(&mut self) -> Result<(), String> {
        if channel_host::allowance(&mut self.text_budget, self.snapshot.tick, TEXT_CALLS) {
            Ok(())
        } else {
            Err(format!("at most {TEXT_CALLS} text calls per mod per tick"))
        }
    }
}

impl text::Host for State {
    fn format(&mut self, template: String, vars: Vec<(String, String)>) -> Result<String, String> {
        self.text_call()?;
        format_placeholders(&template, &vars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(json: &str) -> Result<String, String> {
        parse_rich(json).map(|t| t.plain())
    }

    fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn rich_builds_nested_text_with_style() {
        let t = parse_rich(
            r##"{"text":"a","color":"#ff0000","extra":[{"text":"b","bold":true},"c"]}"##,
        )
        .unwrap();
        assert_eq!(t.plain(), "abc");
        let kinds: Vec<_> = t.chars().map(|(_, s)| (s.color, s.bold)).collect();
        assert_eq!(kinds[0], (Some(0xFF0000), None));
        assert_eq!(kinds[1], (Some(0xFF0000), Some(true)));
        assert_eq!(kinds[2], (Some(0xFF0000), None));
    }

    #[test]
    fn rich_click_and_hover_parse() {
        let t = parse_rich(
            r#"{"text":"x","click_event":{"action":"suggest_command","command":"/a"},"hover_event":{"action":"show_text","value":"hi"}}"#,
        )
        .unwrap();
        let (_, style) = t.chars().next().unwrap();
        assert!(matches!(style.click, Some(ClickEvent::SuggestCommand(ref c)) if c == "/a"));
        assert_eq!(style.hover.as_ref().unwrap().plain(), "hi");
    }

    #[test]
    fn rich_refuses_bad_input() {
        assert!(plain("not json").is_err());
        assert!(plain(r#"{"text":"x","script":"y"}"#).is_err());
        assert!(plain(r#"{"text":"x","color":"nope"}"#).is_err());
        assert!(plain(r#"{"text":"x","bold":"yes"}"#).is_err());
        assert!(
            plain(r#"{"text":"x","click_event":{"action":"open_url","url":"file:///etc"}}"#)
                .is_err()
        );
        assert!(plain(r#"{"text":"x","click_event":{"action":"nope","command":"/a"}}"#).is_err());
        assert!(plain(r#"{"text":"x","hover_event":{"action":"show_entity"}}"#).is_err());
    }

    #[test]
    fn rich_caps_depth_nodes_and_chars() {
        // The root is depth 1; the string leaf sits one level under the last wrapper.
        let deep = format!("{}\"x\"{}", "{\"extra\":[".repeat(7), "]}".repeat(7));
        assert!(plain(&deep).is_ok());
        let deeper = format!("{}\"x\"{}", "{\"extra\":[".repeat(8), "]}".repeat(8));
        assert!(plain(&deeper).unwrap_err().contains("nests"));
        // The root counts too: 1 + 255 children is the most that fits.
        let fits = format!(
            "{{\"extra\":[{}]}}",
            vec!["\"a\""; RICH_NODES - 2].join(",")
        );
        assert!(plain(&fits).is_ok());
        let wide = format!("{{\"extra\":[{}]}}", vec!["\"a\""; RICH_NODES].join(","));
        assert!(plain(&wide).unwrap_err().contains("components"));
        let long = format!("\"{}\"", "a".repeat(RICH_CHARS + 1));
        assert!(plain(&long).unwrap_err().contains("characters"));
        assert!(plain(&format!("\"{}\"", "a".repeat(RICH_BYTES))).is_err());
    }

    #[test]
    fn format_replaces_both_syntaxes_and_keeps_unknown() {
        let v = pairs(&[("name", "Ann"), ("n.1", "2")]);
        assert_eq!(
            format_placeholders("%name% ${name} %n.1% %x% ${y} 100%", &v).unwrap(),
            "Ann Ann 2 %x% ${y} 100%"
        );
        assert_eq!(format_placeholders("%%", &v).unwrap(), "%%");
        assert_eq!(format_placeholders("%name%", &[]).unwrap(), "%name%");
    }

    #[test]
    fn format_last_duplicate_wins_and_no_second_expansion() {
        let v = pairs(&[("a", "1"), ("a", "2"), ("b", "%a%")]);
        assert_eq!(format_placeholders("%a% %b%", &v).unwrap(), "2 %a%");
    }

    #[test]
    fn format_caps_vars_and_output() {
        let many: Vec<_> = (0..=FORMAT_VARS)
            .map(|i| (format!("v{i}"), "x".to_string()))
            .collect();
        assert!(format_placeholders("x", &many).is_err());
        let v = pairs(&[("a", &"x".repeat(FORMAT_CHARS))]);
        assert!(format_placeholders("%a%", &v).is_ok());
        assert!(format_placeholders("%a%%a%", &v).is_err());
        assert!(format_placeholders(&"y".repeat(FORMAT_CHARS + 1), &[]).is_err());
    }
}
