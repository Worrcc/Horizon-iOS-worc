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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{AudioMix, Snapshot};
    use std::sync::Arc;

    fn state() -> State {
        super::super::entity_tests::state()
    }

    #[test]
    fn audio_mix_current_mirrors_the_snapshot_on_the_client_only() {
        let mut s = state();
        assert!(audio_mix::Host::current(&mut s).is_none());
        let mix = |m| {
            Arc::new(Snapshot {
                audio_mix: Some(m),
                ..Snapshot::default()
            })
        };
        s.snapshot = mix(AudioMix {
            master: 0.9,
            music: 0.8,
            sound: 0.7,
            ambient: 0.6,
            weather: 0.5,
        });
        let got = audio_mix::Host::current(&mut s).expect("mix on the client");
        assert_eq!(
            (got.master, got.music, got.sound, got.ambient, got.weather),
            (0.9, 0.8, 0.7, 0.6, 0.5)
        );
        assert!(s.out.is_empty(), "a read queues nothing");
        // A server has no client options to report even with a snapshot mix.
        s.server = true;
        assert!(audio_mix::Host::current(&mut s).is_none());
        s.server = false;
        s.snapshot = Arc::new(Snapshot::default());
        assert!(audio_mix::Host::current(&mut s).is_none());
    }

    #[test]
    fn pre_audio_mix_components_still_link_and_current_is_additive() {
        use wit_parser::Resolve;
        // The horizon-client-mod world before API 75 had no audio-mix import.
        let mut resolve = Resolve::default();
        let package = resolve
            .push_str(
                "horizon.wit",
                include_str!("../../../horizon-mod-sdk/wit/horizon.wit"),
            )
            .unwrap();
        let world = resolve
            .select_world(&[package], Some("horizon-browser-mod"))
            .unwrap();
        let legacy = &resolve.worlds[world];
        assert!(
            !legacy.imports.values().any(|item| matches!(
                item,
                wit_parser::WorldItem::Interface { id, .. }
                    if resolve.interfaces[*id].name.as_deref() == Some("audio-mix")
            )),
            "every older component (without audio-mix) stays valid"
        );
        // And the audio-host world exists as its own additive world.
        let host = resolve
            .select_world(&[package], Some("audio-host"))
            .unwrap();
        assert!(resolve.worlds[host].imports.values().any(|item| matches!(
            item,
            wit_parser::WorldItem::Interface { id, .. }
                if resolve.interfaces[*id].name.as_deref() == Some("audio-mix")
        )));
    }
}
