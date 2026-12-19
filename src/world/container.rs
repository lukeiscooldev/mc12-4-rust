//! The World: chunk container plus block and collision queries.

use std::collections::HashMap;

use crate::block::{BlockState, AIR_STATE};
use crate::math::{Aabb, BlockPos, Vec3};
use crate::world::gen::{self, WorldGen};
use crate::world::Chunk;

/// Sea level used by 1.12.2 overworld generation.
pub const SEA_LEVEL: i32 = 62;

pub struct World {
    chunks: HashMap<(i32, i32), Chunk>,
    /// Incremented on every block change; renderers/tickers use it to
    /// detect when chunk meshes need rebuilding.
    pub change_counter: u64,
    generator: WorldGen,
    seed: u64,
}

impl World {
    pub fn new(seed: u64) -> Self {
        World {
            chunks: HashMap::new(),
            change_counter: 0,
            generator: WorldGen::new(seed),
            seed,
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// Gets the chunk at chunk coords, generating it (and its neighbors'
    /// terrain data) if absent.
    pub fn chunk(&mut self, cx: i32, cz: i32) -> &mut Chunk {
        self.chunks
            .entry((cx, cz))
            .or_insert_with(|| gen::generate_chunk(&self.generator, cx, cz))
    }

    pub fn chunk_if_loaded(&self, cx: i32, cz: i32) -> Option<&Chunk> {
        self.chunks.get(&(cx, cz))
    }

    #[inline]
    pub fn get_block(&mut self, pos: BlockPos) -> BlockState {
        if pos.y < 0 || pos.y >= 256 {
            return AIR_STATE;
        }
        let (cx, cz) = (pos.x >> 4, pos.z >> 4);
        self.chunk(cx, cz)
            .get_block((pos.x & 15) as u8, pos.y as u16, (pos.z & 15) as u8)
    }

    /// Like `get_block` but never generates chunks: unloaded areas read as
    /// air. Used by renderers/raycasts, which must not trigger generation.
    #[inline]
    pub fn get_block_if_loaded(&mut self, pos: BlockPos) -> BlockState {
        if pos.y < 0 || pos.y >= 256 {
            return AIR_STATE;
        }
        let (cx, cz) = (pos.x >> 4, pos.z >> 4);
        match self.chunks.get(&(cx, cz)) {
            Some(chunk) => chunk.get_block((pos.x & 15) as u8, pos.y as u16, (pos.z & 15) as u8),
            None => AIR_STATE,
        }
    }

    #[inline]
    pub fn set_block(&mut self, pos: BlockPos, state: BlockState) {
        if pos.y < 0 || pos.y >= 256 {
            return;
        }
        let (cx, cz) = (pos.x >> 4, pos.z >> 4);
        self.chunk(cx, cz)
            .set_block((pos.x & 15) as u8, pos.y as u16, (pos.z & 15) as u8, state);
        self.change_counter += 1;
    }

    /// Vanilla `World.isBlockNormalCube`-style solidity check.
    pub fn is_solid_at(&mut self, pos: BlockPos) -> bool {
        self.get_block(pos).is_solid()
    }

    /// Collect collision boxes of solid blocks intersecting `query`.
    ///
    /// Mirrors vanilla `World.getCollisionBoxes`: solid blocks within the
    /// query box (grown by 1 block margin) contribute their cube.
    pub fn collision_boxes(&mut self, query: Aabb) -> Vec<Aabb> {
        let mut boxes = Vec::new();
        let margin = query.grow(1.0, 1.0, 1.0);
        let min = margin.min();
        let max = margin.max();
        let bx0 = min.x.floor() as i32;
        let by0 = min.y.floor().max(0.0) as i32;
        let bz0 = min.z.floor() as i32;
        let bx1 = max.x.floor() as i32;
        let by1 = max.y.floor().clamp(0.0, 255.0) as i32;
        let bz1 = max.z.floor() as i32;

        for x in bx0..=bx1 {
            for z in bz0..=bz1 {
                for y in by0..=by1 {
                    let pos = BlockPos::new(x, y, z);
                    let state = self.get_block(pos);
                    if !state.is_solid() {
                        continue;
                    }
                    let cube = Aabb::block_cube(x, y, z);
                    if cube.intersects(query) {
                        boxes.push(cube);
                    }
                }
            }
        }
        boxes
    }

    /// Highest non-air y at (x, z), scanning from build height down.
    /// Returns 0 if the column is empty (vanilla returns 0 for empty columns).
    pub fn height_at(&mut self, x: i32, z: i32) -> i32 {
        let (cx, cz) = (x >> 4, z >> 4);
        let lx = (x & 15) as u8;
        let lz = (z & 15) as u8;
        let chunk = self.chunk(cx, cz);
        for y in (0..=255u16).rev() {
            if !chunk.get_block(lx, y, lz).is_air() {
                return y as i32;
            }
        }
        0
    }

    /// Does `box` overlap any solid block? (vanilla `checkNoEntityCollision`
    /// counterpart for blocks)
    pub fn collides(&mut self, b: Aabb) -> bool {
        !self.collision_boxes(b).is_empty()
    }

    /// Vanilla-style spawn point: x=z=0 column's surface + 1, at world center.
    pub fn spawn_point(&mut self) -> BlockPos {
        let surface = self.height_at(0, 0);
        BlockPos::new(0, surface + 1, 0)
    }

    /// Player eye position helper: feet at `pos`, eyes 1.62 up (1.12.2).
    pub fn eye_pos(pos: Vec3) -> Vec3 {
        Vec3::new(pos.x, pos.y + 1.62, pos.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::ids;

    #[test]
    fn get_generates_chunk() {
        let mut w = World::new(42);
        let pos = BlockPos::new(10, 40, -20);
        // Bedrock must exist at y=0 by generation contract.
        assert_eq!(
            w.get_block(BlockPos::new(10, 0, -20)).block_id(),
            ids::BEDROCK
        );
        let _ = pos;
        assert!(w.chunk_count() >= 1);
    }

    #[test]
    fn set_get_roundtrip() {
        let mut w = World::new(1);
        let p = BlockPos::new(33, 100, -17);
        w.set_block(p, BlockState::new(ids::GLASS, 3));
        let s = w.get_block(p);
        assert_eq!(s.block_id(), ids::GLASS);
        assert_eq!(s.meta(), 3);
        assert_eq!(w.change_counter, 1);
    }

    #[test]
    fn collision_boxes_hit_solid_ground() {
        let mut w = World::new(7);
        // Find a column whose surface block is solid (not water).
        let mut found = None;
        'outer: for x in -8..=8 {
            for z in -8..=8 {
                let y = w.height_at(x, z);
                if w.get_block(BlockPos::new(x, y, z)).is_solid() {
                    found = Some((x, y, z));
                    break 'outer;
                }
            }
        }
        let (x, y, z) = found.expect("seed 7 must have land somewhere");
        let above = Aabb::block_cube(x, y + 1, z);
        assert!(!w.collides(above), "air above surface must be free");
        let on_ground = Aabb::block_cube(x, y, z);
        assert!(w.collides(on_ground));
    }

    #[test]
    fn y_out_of_bounds_is_air() {
        let mut w = World::new(2);
        assert!(w.get_block(BlockPos::new(0, -1, 0)).is_air());
        assert!(w.get_block(BlockPos::new(0, 256, 0)).is_air());
        // Set outside bounds is a no-op.
        w.set_block(BlockPos::new(0, 300, 0), BlockState::new(ids::STONE, 0));
        assert_eq!(w.change_counter, 0);
    }
}
