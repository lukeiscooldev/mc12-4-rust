//! Items: the authoritative 1.12.2 item registry.
//!
//! Generated from the real jar via reflection (see `study/README.md`): ids,
//! canonical names and max stack sizes come from vanilla's own
//! `Bootstrap.register()` → `Item.REGISTRY`. Item ids 0..=255 are the block
//! items (same id as the block); 256+ are pure items.

pub mod vanilla_items;

pub use vanilla_items::{item_ids, VanillaItem, ITEM_ID_SPAN};

use crate::registry::{Id, Registry};

/// Static description of an item type, mirroring vanilla `Item` fields.
#[derive(Debug, Clone)]
pub struct Item {
    /// Canonical registry name, e.g. `"stick"`.
    pub name: &'static str,
    /// Vanilla max stack size (64, 16, or 1 for tools/uniqes).
    pub max_stack: u8,
}

impl Item {
    const fn from_vanilla(v: &'static VanillaItem) -> Item {
        Item {
            name: v.name,
            max_stack: v.max_stack,
        }
    }
}

/// Builds the item registry with ids matching 1.12.2.
pub fn build_registry() -> Registry<Item> {
    let mut r: Registry<Item> = Registry::new("item");
    for v in vanilla_items::VANILLA_ITEMS.iter().flatten() {
        r.register_at(v.id, v.name, Item::from_vanilla(v));
    }
    r
}

/// Global immutable item registry (set once at startup, like vanilla).
pub fn registry() -> &'static Registry<Item> {
    use core::sync::atomic::{AtomicPtr, Ordering};
    static REG: AtomicPtr<Registry<Item>> = AtomicPtr::new(core::ptr::null_mut());

    let ptr = REG.load(Ordering::Acquire);
    if !ptr.is_null() {
        // SAFETY: set once below with a leaked Box; never mutated afterwards.
        return unsafe { &*ptr };
    }
    let boxed = Box::into_raw(Box::new(build_registry()));
    match REG.compare_exchange(
        core::ptr::null_mut(),
        boxed,
        Ordering::AcqRel,
        Ordering::Acquire,
    ) {
        Ok(_) => unsafe { &*boxed },
        Err(existing) => unsafe {
            drop(Box::from_raw(boxed));
            &*existing
        },
    }
}

/// Item ids 0..=255 are block items sharing the block's id (1.12.2).
pub fn block_id_of_item(id: Id) -> Option<Id> {
    (id < 256).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_match_1_12_2() {
        let r = registry();
        assert_eq!(r.id_of("air"), Some(0));
        assert_eq!(r.id_of("iron_shovel"), Some(256));
        assert_eq!(r.id_of("stick"), Some(280));
        assert_eq!(r.id_of("coal"), Some(263));
        assert_eq!(r.id_of("diamond"), Some(264));
        // Round-trip every real entry.
        for (id, it) in r.iter() {
            assert_eq!(r.name_of(id), Some(it.name));
        }
    }

    #[test]
    fn vanilla_properties() {
        let r = registry();
        assert_eq!(r[280].max_stack, 64, "sticks stack to 64");
        // Tools stack to 1: iron pickaxe is id 257 in 1.12.2.
        assert_eq!(r[257].max_stack, 1);
        assert_eq!(r[257].name, "iron_pickaxe");
    }

    #[test]
    fn block_items_share_block_ids() {
        assert_eq!(block_id_of_item(1), Some(1), "item stone -> block stone");
        assert_eq!(block_id_of_item(280), None, "sticks are not blocks");
    }
}
