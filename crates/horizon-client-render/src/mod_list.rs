//! Which of the installed Horizon mods are on (`docs/mods.md`), kept in
//! `horizon-mods.txt` beside `options.txt` as `mod.<id>:true` lines. Every
//! mod is off until the player turns it on in Options > Mods. A native mod is
//! built in, so on until turned off (`mod.<id>:false`); the launcher builds
//! only the native mods whose line is `true`.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub const FILE: &str = "horizon-mods.txt";
/// The folder holding mods, beside `options.txt`.
pub const DIR: &str = "mods";
/// Where earlier builds kept them; moved to [`DIR`] by [`migrate`].
const LEGACY_DIR: &str = "horizon-mods";

/// Moves a pre-`mods/` `horizon-mods/` folder in `home` to `mods/`, unless
/// `mods/` already exists (then both stay as they are).
pub fn migrate(home: &Path) {
    let (old, new) = (home.join(LEGACY_DIR), home.join(DIR));
    if old.is_dir()
        && !new.exists()
        && let Err(e) = fs::rename(&old, &new)
    {
        log::warn!(
            "Horizon: could not move {} to {}: {e}",
            old.display(),
            new.display()
        );
    }
}
/// Where the launcher installs native mods (`<id>.hnmod`), beside [`DIR`]. They run only in a
/// game the launcher built with them.
pub const NATIVE_DIR: &str = "horizon-native-mods";
/// Why a native mod installed in [`NATIVE_DIR`] doesn't run in this game.
pub const NOT_BUILT: &str = "Installed, not built into this game: build the game with it in the launcher (Settings > Native mods), then play the instance that build is in.";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModList {
    /// Ids of the mods the player turned on.
    pub enabled: BTreeSet<String>,
    /// Ids of the native mods the player turned off: they rest
    /// (`native_on`) until the launcher's next build leaves them out.
    pub disabled: BTreeSet<String>,
    /// The keys the player chose for mods' keys, mod id → key name → key
    /// (`key.<id>.<name>:key.keyboard.x` lines).
    pub keys: BTreeMap<String, BTreeMap<String, String>>,
    /// The `http-hosts` the player approved when turning each mod on
    /// (`grant.<id>:host,host` lines). A mod whose manifest asks for other
    /// hosts stays off until the player turns it on again.
    pub granted: BTreeMap<String, BTreeSet<String>>,
    /// What the Mods page shows, filled by the game from the mods it found.
    pub installed: Vec<Installed>,
}

/// One installed mod as the Mods page shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub id: String,
    /// `Name 1.0` (the file name when the manifest is unreadable).
    pub title: String,
    pub description: String,
    /// Why it is not running, when it failed.
    pub problem: Option<String>,
    /// Loaded with `--dev-mod`: always on, reloaded when rebuilt.
    pub dev: bool,
    /// The running mod set a page of widgets (capability `ui`): its row
    /// gains a Settings button.
    pub has_settings: bool,
    /// Changes content registries, which are frozen while a world is open.
    pub content: bool,
    /// A native mod (`game/native_hooks.rs`): built into the game, on until
    /// the player turns it off, and its settings page.
    pub native: Option<NativePage>,
    /// The `http-hosts` the manifest asks for; turning the mod on approves them.
    pub http_hosts: BTreeSet<String>,
}

/// A native mod's settings page: its keys as Key Binds rows, then its
/// buttons. The keys the player chooses are kept in `ModList::keys`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NativePage {
    /// Each key's name, label and default key (`key.keyboard.z`).
    pub keys: Vec<[String; 3]>,
    pub buttons: Vec<String>,
}

impl ModList {
    pub fn load(dir: &Path) -> Self {
        fs::read_to_string(dir.join(FILE))
            .map(|t| Self::parse(&t))
            .unwrap_or_default()
    }
    pub fn parse(text: &str) -> Self {
        let ids = |value: &str| -> BTreeSet<String> {
            text.lines()
                .filter_map(|l| l.split_once(':'))
                .filter(|(_, v)| v.trim() == value)
                .filter_map(|(k, _)| k.trim().strip_prefix("mod."))
                .map(str::to_owned)
                .collect()
        };
        let (enabled, disabled) = (ids("true"), ids("false"));
        let mut keys: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        for (k, v) in text.lines().filter_map(|l| l.split_once(':')) {
            // Mod ids have no dots; a key's name may.
            if let Some((id, name)) = k
                .trim()
                .strip_prefix("key.")
                .and_then(|r| r.split_once('.'))
            {
                let entry = keys.entry(id.to_owned()).or_default();
                entry.insert(name.to_owned(), v.trim().to_owned());
            }
        }
        let granted = text
            .lines()
            .filter_map(|l| l.split_once(':'))
            .filter_map(|(k, v)| {
                let id = k.trim().strip_prefix("grant.")?;
                let hosts: BTreeSet<String> = v
                    .split(',')
                    .map(str::trim)
                    .filter(|h| !h.is_empty())
                    .map(str::to_owned)
                    .collect();
                (!hosts.is_empty()).then(|| (id.to_owned(), hosts))
            })
            .collect();
        Self {
            enabled,
            disabled,
            keys,
            granted,
            installed: Vec::new(),
        }
    }
    pub fn serialize(&self) -> String {
        let on = self.enabled.iter().map(|id| format!("mod.{id}:true\n"));
        let off = self.disabled.iter().map(|id| format!("mod.{id}:false\n"));
        let granted = self.granted.iter().map(|(id, hosts)| {
            let hosts: Vec<&str> = hosts.iter().map(String::as_str).collect();
            format!("grant.{id}:{}\n", hosts.join(","))
        });
        let keys = self.keys.iter().flat_map(|(id, keys)| {
            keys.iter()
                .map(move |(name, key)| format!("key.{id}.{name}:{key}\n"))
        });
        on.chain(off).chain(granted).chain(keys).collect()
    }
    /// Mod `id`'s chosen keys, for `Mods::set_bindings`.
    pub fn keys_of(&self, id: &str) -> Vec<(&str, &str)> {
        self.keys.get(id).map_or_else(Vec::new, |k| {
            k.iter().map(|(n, k)| (n.as_str(), k.as_str())).collect()
        })
    }
    pub fn save(&self, dir: &Path) {
        let path = dir.join(FILE);
        if self.enabled.is_empty()
            && self.disabled.is_empty()
            && self.keys.is_empty()
            && self.granted.is_empty()
            && !path.exists()
        {
            return;
        }
        let _ = fs::write(path, self.serialize());
    }
    pub fn is_on(&self, i: usize) -> bool {
        self.installed.get(i).is_some_and(|m| {
            m.dev
                || if m.native.is_some() {
                    !self.disabled.contains(&m.id)
                } else {
                    self.enabled.contains(&m.id) && self.consented(&m.id, &m.http_hosts)
                }
        })
    }
    /// Whether the player approved exactly `hosts` for mod `id` (none when the
    /// manifest asks for no hosts).
    pub fn consented(&self, id: &str, hosts: &BTreeSet<String>) -> bool {
        self.granted
            .get(id)
            .map_or(hosts.is_empty(), |g| g == hosts)
    }
    /// Records the hosts the player approves by turning `m` on.
    fn approve(granted: &mut BTreeMap<String, BTreeSet<String>>, m: &Installed) {
        if m.http_hosts.is_empty() {
            granted.remove(&m.id);
        } else {
            granted.insert(m.id.clone(), m.http_hosts.clone());
        }
    }
    /// Turns installed mod `i` on or off (a dev mod stays on). A native mod's
    /// line says `false` when off, so that the launcher's next build leaves
    /// it out, and `true` when on again.
    /// Turn the installed mod `id` on (nothing when it isn't installed).
    pub fn turn_on(&mut self, id: &str) {
        let Some(m) = self.installed.iter().find(|m| m.id == id && !m.dev) else {
            return;
        };
        if m.native.is_some() {
            self.disabled.remove(&m.id);
        }
        Self::approve(&mut self.granted, m);
        self.enabled.insert(m.id.clone());
    }
    pub fn toggle(&mut self, i: usize) {
        let on = self.is_on(i);
        let Some(m) = self.installed.get(i).filter(|m| !m.dev) else {
            return;
        };
        if m.native.is_some() {
            if self.disabled.remove(&m.id) {
                self.enabled.insert(m.id.clone());
            } else {
                self.enabled.remove(&m.id);
                self.disabled.insert(m.id.clone());
            }
        } else if on {
            self.enabled.remove(&m.id);
        } else {
            Self::approve(&mut self.granted, m);
            self.enabled.insert(m.id.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_ignores_the_rest() {
        let list = ModList::parse("mod.coords_hud:true\nmod.other:false\nzoom:true\n");
        assert_eq!(list.enabled.iter().collect::<Vec<_>>(), ["coords_hud"]);
        assert_eq!(ModList::parse(&list.serialize()), list);
        assert_eq!(ModList::default().serialize(), "");
    }

    #[test]
    fn keeps_the_keys_players_chose() {
        let text = "mod.zoom:true\nkey.zoom.zoom.in:key.mouse.4\nkey.zoom.out:key.keyboard.x\n";
        let list = ModList::parse(text);
        assert_eq!(
            list.keys_of("zoom"),
            [("out", "key.keyboard.x"), ("zoom.in", "key.mouse.4")]
        );
        assert!(list.keys_of("other").is_empty());
        assert_eq!(ModList::parse(&list.serialize()), list);
    }

    #[test]
    fn toggles_installed_and_native_mods_but_not_dev_ones() {
        let installed = |id: &str, dev| Installed {
            id: id.into(),
            title: id.into(),
            description: String::new(),
            problem: None,
            dev,
            has_settings: false,
            content: false,
            native: None,
            http_hosts: Default::default(),
        };
        let mut list = ModList {
            installed: vec![installed("a", false), installed("b", true)],
            ..Default::default()
        };
        assert!(!list.is_on(0) && list.is_on(1));
        list.toggle(0);
        list.toggle(1);
        assert!(list.is_on(0) && list.is_on(1));
        assert_eq!(list.serialize(), "mod.a:true\n");
        list.toggle(0);
        assert!(!list.is_on(0));
        list.installed.push(Installed {
            native: Some(NativePage::default()),
            ..installed("c", false)
        });
        // On until turned off; off, the launcher leaves it out.
        assert!(list.is_on(2));
        list.toggle(2);
        assert!(!list.is_on(2));
        assert_eq!(list.serialize(), "mod.c:false\n");
        assert_eq!(ModList::parse(&list.serialize()).disabled, list.disabled);
        list.toggle(2);
        assert!(list.is_on(2));
        assert_eq!(list.serialize(), "mod.c:true\n");
    }

    #[test]
    fn a_changed_host_list_leaves_the_mod_off_until_turned_on_again() {
        let hosts = |h: &[&str]| h.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        let mut list = ModList::default();
        list.installed.push(Installed {
            id: "net".into(),
            title: "net".into(),
            description: String::new(),
            problem: None,
            dev: false,
            has_settings: false,
            content: false,
            native: None,
            http_hosts: hosts(&["a.example", "b.example"]),
        });
        list.toggle(0);
        assert!(list.is_on(0));
        assert_eq!(
            list.serialize(),
            "mod.net:true\ngrant.net:a.example,b.example\n"
        );
        let mut saved = ModList::parse(&list.serialize());
        saved.installed = list.installed.clone();
        assert_eq!(saved, list);
        // The manifest now asks for another host: off until turned on again.
        saved.installed[0].http_hosts = hosts(&["a.example", "c.example"]);
        assert!(!saved.is_on(0));
        saved.toggle(0);
        assert!(saved.is_on(0));
        assert!(saved.consented("net", &hosts(&["a.example", "c.example"])));
        // A mod with no hosts keeps no grant line.
        saved.installed[0].http_hosts.clear();
        saved.toggle(0);
        saved.toggle(0);
        assert!(!saved.granted.contains_key("net"));
    }
}

/// Transient state shared by the startup and in-game Mods pages.
#[derive(Default)]
pub struct ImportView {
    pub archives: Vec<std::path::PathBuf>,
    pub running: bool,
    pub done: usize,
    pub total: usize,
    pub summary: Option<(usize, usize, usize)>,
    pub skipped: Vec<(String, String)>,
    pub error: Option<String>,
    pub ids: Vec<String>,
}
impl ImportView {
    pub fn scan(&mut self, dir: &Path) {
        self.archives = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")))
            .collect();
        self.archives.sort();
    }
}
