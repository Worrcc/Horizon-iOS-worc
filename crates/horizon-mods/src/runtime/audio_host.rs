//! API 75: the client's current Music & Sound options.
use super::State;
use wasmtime::component::{HasSelf, Linker};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "audio-host",
    });
}

use bindings::horizon::mods::audio_mix;

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    audio_mix::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl audio_mix::Host for State {
    fn current(&mut self) -> Option<audio_mix::MixState> {
        if self.server {
            return None;
        }
        self.snapshot.audio_mix.map(|mix| audio_mix::MixState {
            master: mix.master,
            music: mix.music,
            sound: mix.sound,
            ambient: mix.ambient,
            weather: mix.weather,
        })
    }
}
