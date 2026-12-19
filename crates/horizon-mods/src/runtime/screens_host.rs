//! API 83: capability `screens` exposes a shared, bounded model of the
//! vanilla screen the game has open and queues clicks or a close. The game
//! builds [`ScreenSnapshot`] from its shared widget tree each tick; the host
//! clips that model for mods and queues [`Output::ScreenPress`] and
//! [`Output::ScreenClose`] for the game to apply through its own input path.
use super::{Mods, Output, State, Status};
use wasmtime::component::{HasSelf, Linker};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "screens-host",
        additional_derives: [PartialEq],
    });
}
pub(super) use bindings::horizon::mods::screens;

/// Labelled widgets a screen snapshot exposes to mods.
pub const SCREEN_WIDGETS: usize = 64;
/// Characters of a screen id, title or widget label kept.
pub const SCREEN_TEXT_CHARS: usize = 256;
/// Press and close calls one hook call may queue.
pub const SCREEN_MUTATIONS_PER_CALL: u32 = 16;
/// Largest widget coordinate or size kept, in GUI pixels.
const SCREEN_COORD_MAX: f32 = 1_000_000.0;

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    screens::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

/// What kind of widget the game recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenWidgetKind {
    Button,
    Slider,
    Field,
    Row,
    Slot,
    Tab,
}

/// One widget of the open vanilla screen, from the game's shared widget tree.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenWidget {
    pub id: u32,
    pub kind: ScreenWidgetKind,
    pub label: String,
    pub enabled: bool,
    pub selected: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The open vanilla screen, copied into the mod snapshot each tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenSnapshot {
    pub id: String,
    pub title: String,
    pub widgets: Vec<ScreenWidget>,
}

fn clip_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-SCREEN_COORD_MAX, SCREEN_COORD_MAX)
    } else {
        0.0
    }
}

fn size(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, SCREEN_COORD_MAX)
    } else {
        0.0
    }
}

impl ScreenSnapshot {
    /// The bounded WIT copy a mod reads with `screens.current`.
    pub(super) fn to_wit(&self) -> screens::Screen {
        screens::Screen {
            id: clip_chars(&self.id, 64),
            title: clip_chars(&self.title, SCREEN_TEXT_CHARS),
            widgets: self
                .widgets
                .iter()
                .take(SCREEN_WIDGETS)
                .map(|w| screens::Widget {
                    id: w.id,
                    kind: match w.kind {
                        ScreenWidgetKind::Button => screens::WidgetKind::Button,
                        ScreenWidgetKind::Slider => screens::WidgetKind::Slider,
                        ScreenWidgetKind::Field => screens::WidgetKind::Field,
                        ScreenWidgetKind::Row => screens::WidgetKind::Row,
                        ScreenWidgetKind::Slot => screens::WidgetKind::Slot,
                        ScreenWidgetKind::Tab => screens::WidgetKind::Tab,
                    },
                    label: clip_chars(&w.label, SCREEN_TEXT_CHARS),
                    enabled: w.enabled,
                    selected: w.selected,
                    x: finite(w.x),
                    y: finite(w.y),
                    width: size(w.width),
                    height: size(w.height),
                })
                .collect(),
        }
    }
}

impl State {
    fn screens_active(&self) -> bool {
        !self.server && self.screens_allowed
    }

    fn spend_screen_mutation(&mut self) -> bool {
        if self.screen_calls >= SCREEN_MUTATIONS_PER_CALL {
            return false;
        }
        self.screen_calls += 1;
        true
    }
}

impl screens::Host for State {
    fn current(&mut self) -> Option<screens::Screen> {
        if !self.screens_active() {
            return None;
        }
        self.snapshot.screen.as_ref().map(ScreenSnapshot::to_wit)
    }

    fn press(&mut self, id: u32) -> bool {
        if !self.screens_active() {
            return false;
        }
        let Some(screen) = self.snapshot.screen.as_ref() else {
            return false;
        };
        let Some(widget) = screen.widgets.iter().find(|w| w.id == id) else {
            return false;
        };
        if !widget.enabled
            || !matches!(
                widget.kind,
                ScreenWidgetKind::Button | ScreenWidgetKind::Row | ScreenWidgetKind::Tab
            )
        {
            return false;
        }
        let screen = clip_chars(&screen.id, 64);
        if !self.spend_screen_mutation() {
            return false;
        }
        self.out.push(Output::ScreenPress {
            mod_id: self.id.clone(),
            screen,
            widget: id,
        });
        true
    }

    fn close(&mut self) -> bool {
        if !self.screens_active() {
            return false;
        }
        let Some(screen) = self.snapshot.screen.as_ref() else {
            return false;
        };
        let screen = clip_chars(&screen.id, 64);
        if !self.spend_screen_mutation() {
            return false;
        }
        self.out.push(Output::ScreenClose {
            mod_id: self.id.clone(),
            screen,
        });
        true
    }
}

impl Mods {
    /// Whether a running client mod has capability `screens`; the game
    /// builds the screen snapshot only then.
    pub fn wants_screens(&self) -> bool {
        self.entries.iter().any(|e| {
            e.status == Status::Running
                && e.manifest
                    .as_ref()
                    .is_some_and(|m| m.capabilities.contains(&crate::Capability::Screens))
        })
    }
}
