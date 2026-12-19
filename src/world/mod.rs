//! World: sections, chunks, the world container, and generation.

pub mod chunk;
pub mod container;
pub mod gen;

pub use chunk::Chunk;
pub use container::{World, SEA_LEVEL};

/// Height of a chunk in blocks (1.12.2: 0..=255).
pub const WORLD_HEIGHT: usize = 256;
/// Chunks are 16x16x256; sections are the 16³ sub-cubes.
pub const SECTION_BLOCKS: usize = 16;
pub const SECTIONS_PER_CHUNK: usize = WORLD_HEIGHT / SECTION_BLOCKS;
