//! Capability `client-extras` (API level 103): a client mod's own F3 debug
//! entries and the backdrop of the loading screen into a dimension. Both are
//! plain data kept in the mod's store, so a stopped or reloaded mod takes its
//! registrations with it; the game reads them through [`Mods`].
use super::{Mods, State};
use std::collections::BTreeMap;
use wasmtime::component::{HasSelf, Linker};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "client-extras-host",
    });
}
use bindings::horizon::mods::client_extras;

/// Debug entries one mod may keep, and lines and characters per line in each.
pub const ENTRIES_PER_MOD: usize = 8;
pub const LINES_PER_ENTRY: usize = 8;
pub const LINE_CHARS: usize = 160;
/// Dimensions one mod may give a backdrop, and the length of an id.
pub const BACKDROPS_PER_MOD: usize = 16;
const ID_CHARS: usize = 128;

/// What the loading screen into a dimension draws behind its progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionBackdrop {
    /// A solid `0xAARRGGBB` fill.
    Color(u32),
    NetherPortal,
    EndPortal,
}

#[derive(Default)]
pub(super) struct ClientExtrasState {
    namespaces: Vec<String>,
    /// Entry id to its lines and whether reduced debug info keeps it.
    entries: BTreeMap<String, (Vec<String>, bool)>,
    backdrops: BTreeMap<String, TransitionBackdrop>,
}

impl ClientExtrasState {
    pub(super) fn new(namespaces: Vec<String>) -> Self {
        Self {
            namespaces,
            ..Self::default()
        }
    }
}

/// `namespace:path`, both parts non-empty and in the resource-id alphabet.
fn split_id(id: &str) -> Result<(&str, &str), String> {
    let ok = |s: &str, slash: bool| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b"_-.".contains(&b)
                    || (slash && b == b'/')
            })
    };
    match id.split_once(':') {
        Some((ns, path)) if id.len() <= ID_CHARS && ok(ns, false) && ok(path, true) => {
            Ok((ns, path))
        }
        _ => Err("id must be a namespace:path of at most 128 characters".into()),
    }
}

impl client_extras::Host for State {
    fn set_debug_entry(
        &mut self,
        id: String,
        lines: Vec<String>,
        reduced: bool,
    ) -> Result<(), String> {
        let (namespace, _) = split_id(&id)?;
        let extras = &mut self.client_extras;
        if namespace != self.id && !extras.namespaces.iter().any(|n| n == namespace) {
            return Err(format!("{namespace} is not this mod's namespace"));
        }
        if lines.is_empty() {
            extras.entries.remove(&id);
            return Ok(());
        }
        if lines.len() > LINES_PER_ENTRY
            || lines
                .iter()
                .any(|l| l.chars().count() > LINE_CHARS || l.chars().any(char::is_control))
        {
            return Err("at most 8 lines of 160 characters without control characters".into());
        }
        if extras.entries.len() >= ENTRIES_PER_MOD && !extras.entries.contains_key(&id) {
            return Err("at most 8 debug entries".into());
        }
        extras.entries.insert(id, (lines, reduced));
        Ok(())
    }

    fn set_transition_backdrop(
        &mut self,
        dimension: String,
        backdrop: Option<client_extras::Backdrop>,
    ) -> Result<(), String> {
        let extras = &mut self.client_extras;
        split_id(&dimension)?;
        let Some(backdrop) = backdrop else {
            extras.backdrops.remove(&dimension);
            return Ok(());
        };
        if extras.backdrops.len() >= BACKDROPS_PER_MOD && !extras.backdrops.contains_key(&dimension)
        {
            return Err("at most 16 dimension backdrops".into());
        }
        let backdrop = match backdrop {
            client_extras::Backdrop::Color(argb) => TransitionBackdrop::Color(argb),
            client_extras::Backdrop::NetherPortal => TransitionBackdrop::NetherPortal,
            client_extras::Backdrop::EndPortal => TransitionBackdrop::EndPortal,
        };
        extras.backdrops.insert(dimension, backdrop);
        Ok(())
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    client_extras::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl Mods {
    fn client_extras(&self) -> impl Iterator<Item = &ClientExtrasState> {
        self.entries
            .iter()
            .filter_map(|e| Some(&e.run.as_ref()?.store.data().client_extras))
    }

    /// The running mods' F3 lines, in load order then entry id. Under reduced
    /// debug info only the entries registered for it.
    pub fn debug_entry_lines(&self, reduced: bool) -> impl Iterator<Item = &str> {
        self.client_extras()
            .flat_map(|x| x.entries.values())
            .filter(move |(_, keep)| *keep || !reduced)
            .flat_map(|(lines, _)| lines.iter().map(String::as_str))
    }

    /// The backdrop for loading into `dimension`; the first mod in load order wins.
    pub fn transition_backdrop(&self, dimension: &str) -> Option<TransitionBackdrop> {
        self.client_extras()
            .find_map(|x| x.backdrops.get(dimension).copied())
    }
}
