//! Block state: block id + 4-bit metadata, packed into a `u16`.
//!
//! 1.12.2 stores chunks as id+meta nibble arrays; keeping this packed layout
//! matches both the on-disk format and the wire format.

use crate::block::{registry, Block};
use crate::registry::Id;

/// Packed block state: low 12 bits block id, high 4 bits metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct BlockState(u16);

pub const AIR_STATE: BlockState = BlockState(0);

impl BlockState {
    pub const fn new(block_id: Id, meta: u8) -> Self {
        BlockState((block_id & 0x0FFF) | ((meta as u16 & 0x0F) << 12))
    }

    pub const fn air() -> Self {
        AIR_STATE
    }

    pub fn block_id(self) -> Id {
        self.0 & 0x0FFF
    }

    pub fn meta(self) -> u8 {
        (self.0 >> 12) as u8
    }

    pub fn block(self) -> &'static Block {
        &registry()[self.block_id()]
    }

    pub fn is_air(self) -> bool {
        self.0 == 0
    }

    /// Does this state block entity movement? (vanilla `isNormalCube`-ish)
    pub fn is_solid(self) -> bool {
        self.block().is_solid
    }
}

impl From<u16> for BlockState {
    fn from(v: u16) -> Self {
        BlockState(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::ids;

    #[test]
    fn pack_unpack() {
        let s = BlockState::new(ids::LOG, 0b1010);
        assert_eq!(s.block_id(), ids::LOG);
        assert_eq!(s.meta(), 0b1010);
        assert_eq!(s.0, ids::LOG | (0b1010 << 12));
    }

    #[test]
    fn air_state() {
        assert!(AIR_STATE.is_air());
        assert!(!AIR_STATE.is_solid());
        assert_eq!(BlockState::default(), AIR_STATE);
    }

    #[test]
    fn solid_lookup() {
        assert!(BlockState::new(ids::STONE, 0).is_solid());
        assert!(!BlockState::new(ids::TORCH, 0).is_solid());
    }
}
