//! Shared item prototypes registered by server mods: an id that stands for an
//! item with preset components. `ItemStack::new` with a prototype's id makes
//! that item, so no stack, save or packet ever holds the prototype's id.
use crate::items::ItemStack;
use horizon_world::nbt::{Tag, read_network};
use std::{
    collections::HashMap,
    sync::{
        Arc, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// Whether any prototype is registered: most games have none, and every new
/// stack asks.
static ANY: AtomicBool = AtomicBool::new(false);
static PROTOTYPES: RwLock<Option<HashMap<String, ItemStack>>> = RwLock::new(None);

/// Replaces every registered prototype.
pub fn set(prototypes: HashMap<String, ItemStack>) {
    let any = !prototypes.is_empty();
    *PROTOTYPES.write().unwrap_or_else(PoisonError::into_inner) = Some(prototypes);
    ANY.store(any, Ordering::Release);
}

/// One of the prototype `id`, or `None` when `id` names none.
pub fn get(id: &str) -> Option<ItemStack> {
    if !ANY.load(Ordering::Acquire) {
        return None;
    }
    let prototypes = PROTOTYPES.read().unwrap_or_else(PoisonError::into_inner);
    prototypes.as_ref()?.get(id).cloned()
}

/// The item a stack made with `id` holds: the prototype's, else `id` itself.
pub fn item(id: &str) -> Arc<str> {
    get(id).map_or_else(|| Arc::from(id), |stack| stack.item)
}

/// The prototype of `item` with the component patch `components`: a compound
/// as network NBT, the form mods' other stacks carry.
pub fn decode(item: &str, components: Option<&[u8]>) -> Result<ItemStack, String> {
    let tag = components
        .map(|bytes| match read_network(bytes, Default::default()) {
            Ok((tag @ Tag::Compound(_), used)) if used == bytes.len() => Ok(tag),
            _ => Err("invalid item component patch"),
        })
        .transpose()?;
    let (damage, extra) = crate::item_data::decode_components(tag.as_ref());
    Ok(ItemStack {
        item: Arc::from(item),
        count: 1,
        damage,
        extra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_world::nbt::{Limits, write_network};

    #[test]
    fn a_new_stack_of_a_prototype_is_its_item_with_its_components() {
        let patch = Tag::compound([
            ("minecraft:damage", Tag::Int(7)),
            ("minecraft:custom_name", Tag::String("Ruby".into())),
        ]);
        let bytes = write_network(&patch, Limits::default()).unwrap();
        let ruby = decode("minecraft:diamond_pickaxe", Some(&bytes)).unwrap();
        set([("prototest:ruby".to_owned(), ruby)].into());

        let stack = ItemStack::new("prototest:ruby", 3);
        assert_eq!(&*stack.item, "minecraft:diamond_pickaxe");
        assert_eq!((stack.count, stack.damage), (3, 7));
        assert_eq!(
            stack.data().unwrap().custom_name_plain().as_deref(),
            Some("Ruby")
        );
        // The saved form names the real item, and reads back the same.
        let saved = crate::item_nbt::item_to_nbt(&stack);
        assert_eq!(
            saved.get("id"),
            Some(&Tag::String("minecraft:diamond_pickaxe".into()))
        );
        assert_eq!(crate::item_nbt::item_from_nbt(&saved), Some(stack));
        // Other ids, and the prototype's once it is gone, make plain stacks.
        let plain = ItemStack::new("minecraft:diamond_pickaxe", 1);
        assert_eq!((plain.damage, plain.extra.is_none()), (0, true));
        set(HashMap::new());
        assert_eq!(&*ItemStack::new("prototest:ruby", 1).item, "prototest:ruby");
    }

    #[test]
    fn a_malformed_component_patch_makes_no_prototype() {
        let mut trailing =
            write_network(&Tag::Compound(Default::default()), Limits::default()).unwrap();
        trailing.push(0);
        let list = write_network(&Tag::List(Vec::new()), Limits::default()).unwrap();
        for bytes in [&[1, 2, 3][..], &[], &trailing, &list] {
            assert!(decode("minecraft:stick", Some(bytes)).is_err(), "{bytes:?}");
        }
        assert!(decode("minecraft:stick", None).unwrap().extra.is_none());
    }
}
