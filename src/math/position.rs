/// Integer block position, mirroring vanilla's `net.minecraft.util.math.BlockPos`.
///
/// Vanilla 1.12.2 world coordinates are limited to ±29,999,984 on X/Z and
/// 0..=255 on Y by the world border and build height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        BlockPos { x, y, z }
    }

    pub const ORIGIN: BlockPos = BlockPos::new(0, 0, 0);

    pub fn offset(self, dx: i32, dy: i32, dz: i32) -> BlockPos {
        BlockPos::new(self.x + dx, self.y + dy, self.z + dz)
    }

    pub fn up(self) -> BlockPos {
        self.offset(0, 1, 0)
    }

    pub fn down(self) -> BlockPos {
        self.offset(0, -1, 0)
    }

    /// Center of the block in world coordinates (e.g. block center is +0.5).
    pub fn center(self) -> crate::math::Vec3 {
        crate::math::Vec3::new(
            self.x as f64 + 0.5,
            self.y as f64 + 0.5,
            self.z as f64 + 0.5,
        )
    }

    /// Pack into the 1.12.2 "long" serialized position format:
    /// X: 26 bits, Z: 26 bits, Y: 12 bits (two's complement, X/Z shifted by 64).
    pub fn to_long(self) -> i64 {
        ((self.x as i64 & 0x3FFFFFF) << 38)
            | ((self.z as i64 & 0x3FFFFFF) << 12)
            | (self.y as i64 & 0xFFF)
    }

    /// Unpack from the 1.12.2 "long" serialized position format.
    pub fn from_long(v: i64) -> BlockPos {
        let x = (v >> 38) as i32;
        let y = (v << 52 >> 52) as i32; // sign-extend low 12 bits
        let z = (v << 26 >> 38) as i32; // sign-extend middle 26 bits
        BlockPos::new(x, y, z)
    }

    /// Distance in blocks (Chebyshev-free, Euclidean, rounded like vanilla
    /// `getDistance`).
    pub fn distance_to(self, other: BlockPos) -> f64 {
        let dx = (self.x - other.x) as f64;
        let dy = (self.y - other.y) as f64;
        let dz = (self.z - other.z) as f64;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_roundtrip_positive() {
        let p = BlockPos::new(12345, 200, -9876);
        assert_eq!(BlockPos::from_long(p.to_long()), p);
    }

    #[test]
    fn long_roundtrip_negative() {
        let p = BlockPos::new(-30_000_000, 0, 29_999_984);
        assert_eq!(BlockPos::from_long(p.to_long()), p);
    }

    #[test]
    fn center_offset() {
        assert_eq!(
            BlockPos::new(1, 2, 3).center(),
            crate::math::Vec3::new(1.5, 2.5, 3.5)
        );
    }
}
