//! Chunk storage: a 16x16x256 column split into 16³ sections.
//!
//! Storage is a flat `u16`-per-block array (id+meta packed by `BlockState`),
//! matching the 1.12.2 on-disk/wire granularity without a palette.

use crate::block::{BlockState, AIR_STATE};
use crate::math::BlockPos;
use crate::world::{SECTIONS_PER_CHUNK, SECTION_BLOCKS};

/// One 16x16x16 cube of block states, at a fixed y-layer (section = y >> 4).
#[derive(Clone)]
pub struct Section {
    states: Box<[BlockState; SECTION_BLOCKS * SECTION_BLOCKS * SECTION_BLOCKS]>,
    /// Count of non-air blocks; sections at 0 can be skipped in scans.
    non_air: u16,
}

impl Section {
    pub fn new() -> Self {
        Section {
            states: Box::new([AIR_STATE; SECTION_BLOCKS * SECTION_BLOCKS * SECTION_BLOCKS]),
            non_air: 0,
        }
    }

    #[inline]
    fn index(x: usize, y: usize, z: usize) -> usize {
        debug_assert!(x < 16 && y < 16 && z < 16);
        (y << 8) | (z << 4) | x
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> BlockState {
        self.states[Self::index(x, y, z)]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, z: usize, state: BlockState) {
        let i = Self::index(x, y, z);
        let old = self.states[i];
        if old.is_air() && !state.is_air() {
            self.non_air += 1;
        } else if !old.is_air() && state.is_air() {
            self.non_air -= 1;
        }
        self.states[i] = state;
    }

    pub fn is_empty(&self) -> bool {
        self.non_air == 0
    }
}

impl Default for Section {
    fn default() -> Self {
        Self::new()
    }
}

/// A chunk column: 16 x 256 x 16 blocks at chunk coordinates (cx, cz).
#[derive(Clone)]
pub struct Chunk {
    pub cx: i32,
    pub cz: i32,
    sections: Box<[Section; SECTIONS_PER_CHUNK]>,
}

impl Chunk {
    pub fn new(cx: i32, cz: i32) -> Self {
        Chunk {
            cx,
            cz,
            sections: Box::new(core::array::from_fn(|_| Section::new())),
        }
    }

    /// Local y must be 0..=255.
    #[inline]
    pub fn get_block(&self, x: u8, y: u16, z: u8) -> BlockState {
        let s = &self.sections[(y >> 4) as usize];
        s.get((x & 15) as usize, (y & 15) as usize, (z & 15) as usize)
    }

    #[inline]
    pub fn set_block(&mut self, x: u8, y: u16, z: u8, state: BlockState) {
        let s = &mut self.sections[(y >> 4) as usize];
        s.set(
            (x & 15) as usize,
            (y & 15) as usize,
            (z & 15) as usize,
            state,
        );
    }

    /// Is the section containing local `y` empty of non-air blocks?
    pub fn section_empty(&self, y: u16) -> bool {
        self.sections[(y >> 4) as usize].is_empty()
    }

    /// Iterate all non-air block positions in this chunk (world coords).
    pub fn iter_non_air(&self) -> impl Iterator<Item = (BlockPos, BlockState)> + '_ {
        self.sections
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.is_empty())
            .flat_map(move |(si, s)| {
                let (cx, cz) = (self.cx, self.cz);
                s.states.iter().enumerate().filter_map(move |(i, st)| {
                    if st.is_air() {
                        return None;
                    }
                    let x = (i & 15) as i32;
                    let y = (i >> 8) as i32;
                    let z = ((i >> 4) & 15) as i32;
                    Some((
                        BlockPos::new(cx * 16 + x, si as i32 * 16 + y, cz * 16 + z),
                        *st,
                    ))
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::ids;

    #[test]
    fn set_get_roundtrip_all_axes() {
        let mut c = Chunk::new(-1, 3);
        let cases = [
            BlockPos::new(-16, 0, 48),  // chunk corner
            BlockPos::new(-1, 255, 63), // top corner
            BlockPos::new(-8, 128, 55), // middle
        ];
        for p in cases {
            let lx = (p.x - c.cx * 16) as u8;
            let lz = (p.z - c.cz * 16) as u8;
            c.set_block(lx, p.y as u16, lz, BlockState::new(ids::STONE, 0));
            assert_eq!(c.get_block(lx, p.y as u16, lz).block_id(), ids::STONE);
        }
    }

    #[test]
    fn meta_preserved() {
        let mut c = Chunk::new(0, 0);
        c.set_block(5, 70, 5, BlockState::new(ids::LOG, 7));
        assert_eq!(c.get_block(5, 70, 5).meta(), 7);
    }

    #[test]
    fn empty_section_tracking() {
        let mut c = Chunk::new(0, 0);
        assert!(c.section_empty(64));
        c.set_block(0, 64, 0, BlockState::new(ids::DIRT, 0));
        assert!(!c.section_empty(64));
        c.set_block(0, 64, 0, AIR_STATE);
        assert!(c.section_empty(64));
    }
}
