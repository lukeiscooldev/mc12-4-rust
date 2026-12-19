//! Blocks: definitions with authoritative 1.12.2 properties, and block states.
//!
//! The registry is generated from the real Minecraft 1.12.2 jar (see
//! `study/README.md`): ids, hardness, resistance, light values and material
//! solidity come from vanilla's own `Bootstrap.register()` via reflection.
//! Numeric ids match Minecraft 1.12.2's flat block ids (`Block.getIdFromBlock`).

pub mod state;
pub mod vanilla_blocks;

pub use state::{BlockState, AIR_STATE};
pub use vanilla_blocks::ids;

use crate::registry::Registry;
use vanilla_blocks::VanillaBlock;

/// Static description of a block type, mirroring vanilla `Block` fields.
#[derive(Debug, Clone)]
pub struct Block {
    /// Canonical registry name, e.g. `"stone"`.
    pub name: &'static str,
    /// Blast resistance (1.12.2 stored these 3x on disk; we store the value
    /// vanilla's `setResistance` argument produced, like the wiki reports).
    pub resistance: f32,
    /// Hardness; -1 = unbreakable (bedrock).
    pub hardness: f32,
    /// Blocks entity movement (from the block's Material `blocksMovement`).
    pub is_solid: bool,
    /// Blocks sky/light using vanilla's field semantics: 0 = fully
    /// transparent, 255 = fully opaque (15 attenuation levels per block).
    pub light_opacity: u8,
    /// Light emitted (0..=15).
    pub light_value: u8,
}

impl Block {
    pub fn is_air(&self) -> bool {
        self.name == "air"
    }

    /// Builds a `Block` from a generated vanilla table row.
    const fn from_vanilla(v: &'static VanillaBlock) -> Block {
        Block {
            name: v.name,
            resistance: v.resistance,
            hardness: v.hardness,
            is_solid: v.is_solid,
            light_opacity: v.light_opacity,
            light_value: v.light_value,
        }
    }
}

/// Builds the block registry with ids and properties matching 1.12.2.
///
/// Every id in vanilla's sparse 0..=255 space is present; unregistered ids
/// hold `unused_<id>` placeholders that behave as air.
pub fn build_registry() -> Registry<Block> {
    let mut r: Registry<Block> = Registry::new("block");
    for v in &vanilla_blocks::VANILLA_BLOCKS {
        r.register_at(v.id, v.name, Block::from_vanilla(v));
    }
    r
}

/// Convenience accessor for the global block registry.
///
/// The registry is immutable after startup (same as vanilla's static blocks).
pub fn registry() -> &'static Registry<Block> {
    use core::sync::atomic::{AtomicPtr, Ordering};
    static REG: AtomicPtr<Registry<Block>> = AtomicPtr::new(core::ptr::null_mut());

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_match_1_12_2() {
        let r = registry();
        // Anchors straight from vanilla 1.12.2 (Block.getIdFromBlock).
        assert_eq!(r.id_of("air"), Some(0));
        assert_eq!(r.id_of("stone"), Some(1));
        assert_eq!(r.id_of("grass"), Some(2));
        assert_eq!(r.id_of("cobblestone"), Some(4));
        assert_eq!(r.id_of("planks"), Some(5));
        assert_eq!(r.id_of("wool"), Some(35));
        assert_eq!(r.id_of("torch"), Some(50));
        assert_eq!(r.id_of("water"), Some(9));
        assert_eq!(r.id_of("stonebrick"), Some(98));
        // Registry name round-trips for every real entry.
        for (id, block) in r.iter() {
            assert_eq!(r.name_of(id), Some(block.name));
        }
    }

    #[test]
    fn vanilla_properties_survive_the_roundtrip() {
        let r = registry();
        let stone = &r[ids::STONE];
        assert_eq!(stone.hardness, 1.5);
        assert_eq!(stone.resistance, 10.0);
        assert_eq!(stone.light_opacity, 255);
        assert!(stone.is_solid);

        let torch = &r[ids::TORCH];
        assert_eq!(torch.light_value, 14);
        assert!(!torch.is_solid);

        assert_eq!(r[ids::BEDROCK].hardness, -1.0);
        assert!(r[ids::AIR].is_air());
        assert!(!r[ids::WATER].is_solid);
        assert!(r[ids::GLASS].is_solid, "glass blocks movement in vanilla");
        assert_eq!(r[ids::GLASS].light_opacity, 0, "glass passes light");
    }

    #[test]
    fn gap_ids_behave_like_air() {
        let r = registry();
        // Every slot 0..=255 resolves; vanilla's only unregistered ids are
        // 253 and 254, which hold unused placeholders.
        let mut real = 0;
        for id in 0..=255u16 {
            let b = &r[id];
            if b.name.starts_with("unused_") {
                assert_eq!(b.light_value, 0, "unused slots emit no light");
                assert_eq!(b.light_opacity, 0);
                assert!(!b.is_solid);
            } else {
                real += 1;
            }
        }
        assert_eq!(real, 254, "vanilla 1.12.2 registers 254 blocks");
    }
}
