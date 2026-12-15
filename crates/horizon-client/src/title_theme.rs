//! A content mod's custom title screen, from `assets/<ns>/title.json`: slideshow
//! background, name, tagline, accent colour and extra buttons. Drawn by
//! [`crate::title`] in place of the vanilla title layout.

use horizon_client_render::gfx::slideshow::Slides;
use serde::Deserialize;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// The last theme decoded, keyed by its `title.json` path and that file's mtime, so the
/// title's eight rebuilds do not decode the PNGs again.
static CACHE: Mutex<Option<(PathBuf, SystemTime, Arc<TitleTheme>)>> = Mutex::new(None);

/// The default accent, `#F5B820`, as ARGB.
/// Each slide costs up to 16 MB on the GPU.
const MAX_SLIDES: usize = 16;
const DEFAULT_ACCENT: u32 = 0xFFF5_B820;
const DEFAULT_TEXT: u32 = 0xFFE8_E2D6;
const DEFAULT_BAND: u32 = 0x804C_7A8C;

/// A loaded theme. `accent` is ARGB.
pub struct TitleTheme {
    pub slides: Slides,
    pub name: String,
    pub tagline: String,
    pub accent: u32,
    pub buttons: Vec<ThemeButton>,
    /// HUD sprites (`<ns>:gui/...`): the wordmark drawn in place of `name`, and the hover bullet.
    pub logo: Option<String>,
    pub bullet: Option<String>,
    /// Font ids for the menu labels and the hovered label; the default font when unset.
    pub font: Option<String>,
    pub font_bold: Option<String>,
    /// Label colour and the hovered row's band, ARGB.
    pub text: u32,
    pub band: u32,
}

/// One extra title button. Clicking it connects to `address`, then sends
/// `after_join` as a command after `after_join_ticks` game ticks when set.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeButton {
    pub id: String,
    pub label: String,
    pub address: String,
    pub after_join: Option<String>,
    pub after_join_ticks: u32,
    pub primary: bool,
}

#[derive(Deserialize)]
struct ThemeDef {
    #[serde(default)]
    slides: Vec<String>,
    #[serde(default = "default_dwell")]
    dwell: f32,
    #[serde(default = "default_fade")]
    fade: f32,
    #[serde(default = "default_zoom")]
    zoom: f32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    tagline: String,
    #[serde(default)]
    accent: Option<String>,
    #[serde(default)]
    buttons: Vec<ButtonDef>,
    #[serde(default)]
    logo: Option<String>,
    #[serde(default)]
    bullet: Option<String>,
    #[serde(default)]
    font: Option<String>,
    #[serde(default)]
    font_bold: Option<String>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    band: Option<String>,
}

#[derive(Deserialize)]
struct ButtonDef {
    id: String,
    label: String,
    address: String,
    #[serde(default)]
    after_join: Option<String>,
    #[serde(default = "default_ticks")]
    after_join_ticks: u32,
    #[serde(default)]
    primary: bool,
}

fn default_dwell() -> f32 {
    9.0
}
fn default_fade() -> f32 {
    1.5
}
fn default_zoom() -> f32 {
    0.08
}
fn default_ticks() -> u32 {
    60
}

/// Parses a `title.json` text: the slide list, timing, text and buttons.
/// Slide paths are left as written; [`TitleTheme::load`] reads them.
fn parse_theme(text: &str) -> Result<ThemeDef, serde_json::Error> {
    serde_json::from_str(text)
}

/// `#RRGGBB` or `#AARRGGBB` as ARGB; `None` for anything else.
fn parse_accent(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(0xFF00_0000 | value),
        8 => Some(value),
        _ => None,
    }
}

fn cache_get(path: &Path, mtime: SystemTime) -> Option<Arc<TitleTheme>> {
    let cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    match cache.as_ref() {
        Some((p, m, theme)) if p == path && *m == mtime => Some(theme.clone()),
        _ => None,
    }
}

fn cache_put(path: &Path, mtime: SystemTime, theme: Arc<TitleTheme>) {
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((path.to_owned(), mtime, theme));
}

/// A slide path that stays inside its `title.json`'s folder: relative, no `..`.
fn safe_relative(rel: &str) -> bool {
    Path::new(rel)
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
}

impl TitleTheme {
    /// The first valid `resources/assets/<ns>/title.json` (namespaces sorted),
    /// with its slides decoded. `None` when there is none, or it has no slide
    /// that decodes.
    pub fn load(resources: &Path) -> Option<Arc<TitleTheme>> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(resources.join("assets"))
            .ok()?
            .filter_map(|e| Some(e.ok()?.path().join("title.json")))
            .filter(|p| p.is_file())
            .collect();
        files.sort();
        files.iter().find_map(|path| Self::load_file(path))
    }

    /// The cached theme when `path` and its mtime match the last decode, else a new one.
    fn load_file(path: &Path) -> Option<Arc<TitleTheme>> {
        let mtime = std::fs::metadata(path).ok()?.modified().ok()?;
        if let Some(theme) = cache_get(path, mtime) {
            return Some(theme);
        }
        let theme = Arc::new(Self::decode_file(path)?);
        cache_put(path, mtime, theme.clone());
        Some(theme)
    }

    fn decode_file(path: &Path) -> Option<TitleTheme> {
        let text = std::fs::read_to_string(path).ok()?;
        let def = match parse_theme(&text) {
            Ok(def) => def,
            Err(e) => {
                log::warn!("Horizon: {} not loaded: {e}", path.display());
                return None;
            }
        };
        let dir = path.parent()?;
        let mut images = Vec::new();
        for rel in def.slides.iter().take(MAX_SLIDES) {
            if !safe_relative(rel) {
                log::warn!("Horizon: title slide {rel} is not a path under its folder");
                continue;
            }
            match horizon_client_render::hud::decode(&dir.join(rel)) {
                Ok(image) => images.push(image),
                Err(e) => log::warn!("Horizon: title slide {rel} not loaded: {e}"),
            }
        }
        if images.is_empty() {
            return None;
        }
        let accent = def
            .accent
            .as_deref()
            .and_then(parse_accent)
            .unwrap_or_else(|| {
                if def.accent.is_some() {
                    log::warn!("Horizon: title accent is not #RRGGBB, using the default");
                }
                DEFAULT_ACCENT
            });
        let color = |v: &Option<String>, default: u32| v.as_deref().and_then(parse_accent).unwrap_or(default);
        Some(TitleTheme {
            text: color(&def.text, DEFAULT_TEXT),
            band: color(&def.band, DEFAULT_BAND),
            logo: def.logo,
            bullet: def.bullet,
            font: def.font,
            font_bold: def.font_bold,
            slides: Slides {
                images,
                dwell: def.dwell,
                fade: def.fade,
                zoom: def.zoom.clamp(0.0, 1.0),
            },
            name: def.name,
            tagline: def.tagline,
            accent,
            buttons: def
                .buttons
                .into_iter()
                .map(|b| ThemeButton {
                    id: b.id,
                    label: b.label,
                    address: b.address,
                    after_join: b
                        .after_join
                        .filter(|c| !c.is_empty() && c.len() <= 256 && !c.chars().any(char::is_control)),
                    after_join_ticks: b.after_join_ticks,
                    primary: b.primary,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_theme_json_with_defaults() {
        let def = parse_theme(
            r##"{"slides":["title/a.png"],"name":"SKYBLOCK","accent":"#F5B820",
                "buttons":[{"id":"join","label":"JOIN SKYBLOCK","address":"mc.hypixel.net",
                "after_join":"play skyblock","after_join_ticks":40,"primary":true},
                {"id":"x","label":"X","address":"a.b"}],
                "logo":"m:gui/title/logo","font":"m:menu","band":"#804C7A8C"}"##,
        )
        .unwrap();
        assert_eq!(def.slides, ["title/a.png"]);
        assert_eq!(def.name, "SKYBLOCK");
        assert_eq!(def.dwell, 9.0);
        assert_eq!(def.fade, 1.5);
        assert_eq!(def.zoom, 0.08);
        assert_eq!(def.buttons.len(), 2);
        assert!(def.buttons[0].primary);
        assert_eq!(def.buttons[0].after_join_ticks, 40);
        assert_eq!(def.buttons[1].after_join, None);
        assert_eq!(def.buttons[1].after_join_ticks, 60);
        assert_eq!(def.logo.as_deref(), Some("m:gui/title/logo"));
        assert_eq!(def.font.as_deref(), Some("m:menu"));
        assert_eq!(def.bullet, None);
        assert_eq!(parse_accent(def.band.as_deref().unwrap()), Some(0x804C7A8C));
        assert_eq!(
            parse_accent(def.accent.as_deref().unwrap()),
            Some(0xFFF5B820)
        );
    }

    #[test]
    fn rejects_bad_json_and_accents() {
        assert!(parse_theme("{\"slides\": 3}").is_err());
        assert_eq!(parse_accent("F5B820"), None);
        assert_eq!(parse_accent("#F5B82"), None);
        assert_eq!(parse_accent("#80F5B820"), Some(0x80F5B820));
    }

    #[test]
    fn cache_hits_only_on_same_path_and_mtime() {
        let path = Path::new("/nonexistent-title-cache-test/title.json");
        let mtime = SystemTime::UNIX_EPOCH;
        let theme = Arc::new(TitleTheme {
            slides: Slides {
                images: Vec::new(),
                dwell: 9.0,
                fade: 1.5,
                zoom: 0.08,
            },
            name: String::new(),
            tagline: String::new(),
            accent: DEFAULT_ACCENT,
            buttons: Vec::new(),
            logo: None,
            bullet: None,
            font: None,
            font_bold: None,
            text: DEFAULT_TEXT,
            band: DEFAULT_BAND,
        });
        cache_put(path, mtime, theme.clone());
        assert!(Arc::ptr_eq(&cache_get(path, mtime).unwrap(), &theme));
        assert!(cache_get(path, SystemTime::now()).is_none());
        assert!(cache_get(Path::new("/nonexistent-title-cache-test/other.json"), mtime).is_none());
    }

    #[test]
    fn slide_paths_must_stay_in_their_folder() {
        assert!(safe_relative("title/a.png"));
        assert!(!safe_relative("../secret.png"));
        assert!(!safe_relative("/etc/a.png"));
    }
}
