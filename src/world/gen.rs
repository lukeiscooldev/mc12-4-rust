//! World generation: seedable noise terrain approximating 1.12.2 overworld
//! surface generation (grass/dirt/stone/bedrock layers, water to sea level).
//!
//! Note: vanilla 1.12.2 terrain is a multi-stage pipeline (noise octaves,
//! biomes, carvers, decorations). This module implements the terrain column
//! stage with our own Perlin implementation; biome and decoration stages are
//! planned milestones (see ARCHITECTURE.md roadmap).

use crate::block::{ids, BlockState};
use crate::world::chunk::Chunk;
use crate::world::container::SEA_LEVEL;

/// A seeded Perlin-noise source (2D) with a Ken Perlin permutation table
/// shuffled by our own splitmix64 RNG.
pub struct Perlin {
    perm: [u8; 512],
}

impl Perlin {
    pub fn new(seed: u64) -> Self {
        let mut rng = SplitMix64::new(seed);
        let mut p = [0u8; 256];
        for (i, v) in p.iter_mut().enumerate() {
            *v = i as u8;
        }
        // Fisher-Yates shuffle.
        for i in (1..256).rev() {
            let j = (rng.next_u64() % (i as u64 + 1)) as usize;
            p.swap(i, j);
        }
        let mut perm = [0u8; 512];
        for i in 0..512 {
            perm[i] = p[i & 255];
        }
        Perlin { perm }
    }

    /// Perlin gradient noise in [-1, 1].
    pub fn noise2(&self, x: f64, y: f64) -> f64 {
        let xi = x.floor() as i32 & 255;
        let yi = y.floor() as i32 & 255;
        let xf = x - x.floor();
        let yf = y - y.floor();

        let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let (u, v) = (fade(xf), fade(yf));

        let g = |hash: u8, x: f64, y: f64| -> f64 {
            // 8 gradient directions (vanilla-style 2D subset of 3D grads).
            match hash & 7 {
                0 => x + y,
                1 => -x + y,
                2 => x - y,
                3 => -x - y,
                4 => x,
                5 => -x,
                6 => y,
                _ => -y,
            }
        };

        // perm has 512 entries so perm[perm[a & 255] + (b & 255)] stays in range.
        let h = |a: i32, b: i32| {
            self.perm[self.perm[(a as usize) & 255] as usize + ((b as usize) & 255)]
        };

        let aa = h(xi, yi);
        let ab = h(xi, yi + 1);
        let ba = h(xi + 1, yi);
        let bb = h(xi + 1, yi + 1);

        let lerp = |t: f64, a: f64, b: f64| a + t * (b - a);
        let x1 = lerp(u, g(aa, xf, yf), g(ba, xf - 1.0, yf));
        let x2 = lerp(u, g(ab, xf, yf - 1.0), g(bb, xf - 1.0, yf - 1.0));
        lerp(v, x1, x2)
    }

    /// Fractal (octave) noise in roughly [-1, 1].
    pub fn fbm2(&self, x: f64, y: f64, octaves: u32, lacunarity: f64, gain: f64) -> f64 {
        let mut amp = 1.0;
        let mut freq = 1.0;
        let mut sum = 0.0;
        let mut norm = 0.0;
        for _ in 0..octaves {
            sum += amp * self.noise2(x * freq, y * freq);
            norm += amp;
            amp *= gain;
            freq *= lacunarity;
        }
        sum / norm
    }
}

/// Small deterministic RNG for seeding (no external deps).
pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
}

/// The overworld generator: holds noise sources derived from one seed.
pub struct WorldGen {
    seed: u64,
    height_noise: Perlin,
    detail_noise: Perlin,
}

impl WorldGen {
    pub fn new(seed: u64) -> Self {
        WorldGen {
            seed,
            height_noise: Perlin::new(seed),
            detail_noise: Perlin::new(seed ^ 0x5DEECE66D),
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Surface height (top solid block y) for a world column.
    pub fn surface_height(&self, x: i32, z: i32) -> i32 {
        let base = self
            .height_noise
            .fbm2(x as f64 / 180.0, z as f64 / 180.0, 5, 2.0, 0.5);
        let detail = self
            .detail_noise
            .fbm2(x as f64 / 40.0, z as f64 / 40.0, 3, 2.0, 0.5);
        // Continental shelf around sea level with hills up to ~y=100.
        let h = SEA_LEVEL as f64 + base * 24.0 + detail * 6.0;
        h.round().clamp(4.0, 240.0) as i32
    }
}

const STONE: BlockState = BlockState::new(ids::STONE, 0);
const DIRT: BlockState = BlockState::new(ids::DIRT, 0);
const GRASS: BlockState = BlockState::new(ids::GRASS, 0);
const SAND: BlockState = BlockState::new(ids::SAND, 0);
const WATER: BlockState = BlockState::new(ids::WATER, 0);
const BEDROCK: BlockState = BlockState::new(ids::BEDROCK, 0);

/// Generates a full chunk column deterministically from the generator.
pub fn generate_chunk(gen: &WorldGen, cx: i32, cz: i32) -> Chunk {
    let mut chunk = Chunk::new(cx, cz);
    for lx in 0..16i32 {
        for lz in 0..16i32 {
            let wx = cx * 16 + lx;
            let wz = cz * 16 + lz;
            let surface = gen.surface_height(wx, wz);

            // Bedrock: flat layer at y=0 (vanilla has a noisy 0..4 layer; we
            // use the flat variant until the bedrock stage is implemented).
            chunk.set_block(lx as u8, 0, lz as u8, BEDROCK);

            for y in 1..=surface {
                let state = if y == surface {
                    if surface < SEA_LEVEL {
                        SAND // underwater floors are sandy
                    } else {
                        GRASS
                    }
                } else if y >= surface - 3 {
                    if surface < SEA_LEVEL {
                        SAND
                    } else {
                        DIRT
                    }
                } else {
                    STONE
                };
                chunk.set_block(lx as u8, y as u16, lz as u8, state);
            }

            // Fill water up to sea level.
            for y in (surface + 1)..=SEA_LEVEL {
                chunk.set_block(lx as u8, y as u16, lz as u8, WATER);
            }
        }
    }
    chunk
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::container::SEA_LEVEL;

    #[test]
    fn perlin_deterministic_and_bounded() {
        let a = Perlin::new(12345);
        let b = Perlin::new(12345);
        for i in 0..200 {
            let x = i as f64 * 0.137;
            let y = i as f64 * 0.271;
            let (na, nb) = (a.noise2(x, y), b.noise2(x, y));
            assert_eq!(na, nb, "same seed must give same noise");
            assert!((-1.5..=1.5).contains(&na), "noise out of range: {na}");
        }
    }

    #[test]
    fn perlin_seed_changes_output() {
        let a = Perlin::new(1);
        let b = Perlin::new(2);
        let mut differs = false;
        for i in 0..100 {
            // Avoid y=0: gradients there depend only on hash parity.
            let x = i as f64 * 0.137 + 0.5;
            let y = i as f64 * 0.271 + 0.25;
            if (a.noise2(x, y) - b.noise2(x, y)).abs() > 1e-9 {
                differs = true;
                break;
            }
        }
        assert!(differs);
    }

    #[test]
    fn heights_reasonable_and_stable() {
        let gen = WorldGen::new(999);
        let h = gen.surface_height(0, 0);
        assert!((4..=240).contains(&h));
        assert_eq!(h, gen.surface_height(0, 0), "height must be stable");
    }

    #[test]
    fn chunk_layer_contract() {
        let gen = WorldGen::new(4242);
        let chunk = generate_chunk(&gen, 0, 0);
        assert_eq!(chunk.get_block(0, 0, 0).block_id(), ids::BEDROCK);
        let surface = gen.surface_height(0, 0) as u16;
        let top = chunk.get_block(0, surface, 0);
        if surface >= SEA_LEVEL as u16 {
            assert_eq!(top.block_id(), ids::GRASS);
            // Water never above sea level here.
            let above = chunk.get_block(0, surface + 1, 0);
            assert!(above.is_air() || above.block_id() == ids::WATER);
        } else {
            assert_eq!(top.block_id(), ids::SAND);
            assert_eq!(
                chunk.get_block(0, SEA_LEVEL as u16, 0).block_id(),
                ids::WATER
            );
        }
    }
}
