//! Integer-ID registries.
//!
//! Minecraft 1.12.2 serializes blocks, items and biomes as flat integer IDs
//! (block metadata was removed only in 1.13's "The Flattening"). We preserve
//! that layout so future protocol compatibility has the right shape. Vanilla
//! id spaces are sparse (unregistered ids inside 0..=255 for blocks), so
//! registries store `Option<T>` slots and support explicit id assignment.

/// Numeric id for a registry entry. Kept a plain alias to mirror 1.12.2's
/// flat integer-id serialization; cross-registry type safety is provided by
/// the `ids` const tables in each subsystem.
pub type Id = u16;

/// An id-keyed registry with canonical-name lookup.
///
/// Ids may be assigned explicitly (`register_at`) to reproduce vanilla's
/// sparse tables, or automatically in registration order (`register`).
pub struct Registry<T> {
    name: &'static str,
    entries: Vec<Option<T>>,
    /// Number of real (non-gap) entries.
    count: usize,
    /// Reverse lookup by canonical name.
    by_name: indexmap_lite::NameMap,
}

/// Tiny internal name->index map avoiding external dependencies.
mod indexmap_lite {
    use std::collections::HashMap;

    #[derive(Default)]
    pub struct NameMap {
        by_name: HashMap<&'static str, usize>,
        by_id: HashMap<usize, &'static str>,
    }

    impl NameMap {
        pub fn insert(&mut self, name: &'static str, index: usize) {
            self.by_name.insert(name, index);
            self.by_id.insert(index, name);
        }

        pub fn get(&self, name: &str) -> Option<usize> {
            self.by_name.get(name).copied()
        }

        pub fn name_at(&self, index: usize) -> Option<&'static str> {
            self.by_id.get(&index).copied()
        }
    }
}

impl<T> Registry<T> {
    /// Creates an empty registry. `name` is used for diagnostics only.
    pub fn new(name: &'static str) -> Self {
        Registry {
            name,
            entries: Vec::new(),
            count: 0,
            by_name: indexmap_lite::NameMap::default(),
        }
    }

    /// Registers an entry at an explicit id (vanilla-style sparse tables).
    /// Any ids below `id` not yet assigned become gaps.
    pub fn register_at(&mut self, id: Id, name: &'static str, entry: T) -> Id {
        let i = id as usize;
        if self.entries.len() <= i {
            self.entries.resize_with(i + 1, || None);
        }
        debug_assert!(
            self.entries[i].is_none(),
            "duplicate registration at id {id} ({name})"
        );
        self.entries[i] = Some(entry);
        self.count += 1;
        self.by_name.insert(name, i);
        id
    }

    /// Registers an entry under the next free id and returns it.
    pub fn register(&mut self, name: &'static str, entry: T) -> Id {
        let id = self.entries.len() as Id;
        self.register_at(id, name, entry)
    }

    pub fn get(&self, id: Id) -> Option<&T> {
        self.entries.get(id as usize).and_then(|s| s.as_ref())
    }

    pub fn get_mut(&mut self, id: Id) -> Option<&mut T> {
        self.entries.get_mut(id as usize).and_then(|s| s.as_mut())
    }

    /// Is `id` a registered id (not a gap and not out of range)?
    pub fn contains(&self, id: Id) -> bool {
        self.get(id).is_some()
    }

    pub fn id_of(&self, name: &str) -> Option<Id> {
        self.by_name.get(name).map(|i| i as Id)
    }

    pub fn name_of(&self, id: Id) -> Option<&'static str> {
        self.by_name.name_at(id as usize)
    }

    /// Number of real entries (gaps excluded).
    pub fn count(&self) -> usize {
        self.count
    }

    /// Highest allocated id slot (== `entries.len()`), i.e. registry span.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Iterates real entries (skipping gaps), in id order.
    pub fn iter(&self) -> impl Iterator<Item = (Id, &T)> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.is_some())
            .map(|(i, e)| (i as Id, e.as_ref().unwrap()))
    }

    pub fn registry_name(&self) -> &'static str {
        self.name
    }
}

impl<T> core::ops::Index<Id> for Registry<T> {
    type Output = T;
    fn index(&self, id: Id) -> &T {
        self.get(id).expect("registry id is a gap")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequential_ids_and_lookup() {
        let mut r = Registry::new("test");
        let air = r.register("air", 0u8);
        let stone = r.register("stone", 1u8);
        assert_eq!(air, 0);
        assert_eq!(stone, 1);
        assert_eq!(r.get(stone), Some(&1));
        assert_eq!(r.id_of("stone"), Some(stone));
        assert_eq!(r.name_of(stone), Some("stone"));
        assert_eq!(r.id_of("dirt"), None);
        assert_eq!(r.count(), 2);
    }

    #[test]
    fn sparse_ids_match_vanilla_layout() {
        let mut r = Registry::new("blocks");
        let torch = r.register_at(50, "torch", 7u8);
        assert_eq!(torch, 50);
        assert_eq!(r.len(), 51, "span covers 0..=50");
        assert_eq!(r.count(), 1, "one real entry");
        for gap in 0..50 {
            assert!(r.get(gap).is_none(), "gap at {gap}");
        }
        assert_eq!(r.get(torch), Some(&7));
        assert_eq!(r.id_of("torch"), Some(50));
        // Auto register fills the first free slot.
        assert_eq!(r.register("next", 9u8), 51);
    }
}
