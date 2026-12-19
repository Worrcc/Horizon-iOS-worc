//! API 79: runtime registry and tag editing, capability `registries-edit`.
//! Its own host world keeps the import additive: legacy components never
//! mention `registries-edit` and keep instantiating unchanged.
use super::*;

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "registries-edit-host",
    });
}
use bindings::horizon::mods::registries_edit;
use registries_host::EditKind;

fn edit_kind(kind: registries_edit::RegistryKind) -> EditKind {
    match kind {
        registries_edit::RegistryKind::Block => EditKind::Block,
        registries_edit::RegistryKind::Item => EditKind::Item,
        registries_edit::RegistryKind::Entity => EditKind::Entity,
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    registries_edit::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl registries_edit::Host for State {
    fn register_id(
        &mut self,
        kind: registries_edit::RegistryKind,
        id: String,
    ) -> Result<(), String> {
        self.registry_edit_register(edit_kind(kind), id)
    }
    fn unregister_id(
        &mut self,
        kind: registries_edit::RegistryKind,
        id: String,
    ) -> Result<(), String> {
        self.registry_edit_unregister(edit_kind(kind), id)
    }
    fn set_tag_member(
        &mut self,
        kind: registries_edit::RegistryKind,
        tag: String,
        id: String,
        present: bool,
    ) -> Result<bool, String> {
        self.registry_edit_set_tag_member(edit_kind(kind), tag, id, present)
    }
    fn clear(&mut self) -> Result<bool, String> {
        self.registry_edit_clear()
    }
}
