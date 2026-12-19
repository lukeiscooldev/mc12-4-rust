//! Axis-aligned bounding boxes, mirroring vanilla's `net.minecraft.util.math.AxisAlignedBB`.

use crate::math::Vec3;

/// Inclusive min / exclusive max world-space AABB (vanilla semantics).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min_x: f64,
    pub min_y: f64,
    pub min_z: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub max_z: f64,
}

impl Aabb {
    pub fn new(min_x: f64, min_y: f64, min_z: f64, max_x: f64, max_y: f64, max_z: f64) -> Self {
        Aabb {
            min_x,
            min_y,
            min_z,
            max_x,
            max_y,
            max_z,
        }
    }

    /// Vanilla entity default box: 0.6 wide, 1.8 tall (player, zombie, ...).
    pub fn player(width: f64, height: f64, pos: Vec3) -> Self {
        let hw = width / 2.0;
        Aabb::new(
            pos.x - hw,
            pos.y,
            pos.z - hw,
            pos.x + hw,
            pos.y + height,
            pos.z + hw,
        )
    }

    /// Unit cube for a block at integer position (x, y, z).
    pub fn block_cube(x: i32, y: i32, z: i32) -> Self {
        Aabb::new(
            x as f64,
            y as f64,
            z as f64,
            x as f64 + 1.0,
            y as f64 + 1.0,
            z as f64 + 1.0,
        )
    }

    pub fn min(self) -> Vec3 {
        Vec3::new(self.min_x, self.min_y, self.min_z)
    }

    pub fn max(self) -> Vec3 {
        Vec3::new(self.max_x, self.max_y, self.max_z)
    }

    pub fn center(self) -> Vec3 {
        Vec3::new(
            (self.min_x + self.max_x) / 2.0,
            (self.min_y + self.max_y) / 2.0,
            (self.min_z + self.max_z) / 2.0,
        )
    }

    /// Vanilla `AxisAlignedBB.offset`.
    pub fn offset(self, v: Vec3) -> Aabb {
        Aabb::new(
            self.min_x + v.x,
            self.min_y + v.y,
            self.min_z + v.z,
            self.max_x + v.x,
            self.max_y + v.y,
            self.max_z + v.z,
        )
    }

    /// Grow by xyz amounts in every direction (vanilla `grow`).
    pub fn grow(self, x: f64, y: f64, z: f64) -> Aabb {
        Aabb::new(
            self.min_x - x,
            self.min_y - y,
            self.min_z - z,
            self.max_x + x,
            self.max_y + y,
            self.max_z + z,
        )
    }

    /// Expand to include another box (vanilla `union`).
    pub fn union(self, other: Aabb) -> Aabb {
        Aabb::new(
            self.min_x.min(other.min_x),
            self.min_y.min(other.min_y),
            self.min_z.min(other.min_z),
            self.max_x.max(other.max_x),
            self.max_y.max(other.max_y),
            self.max_z.max(other.max_z),
        )
    }

    /// Inclusive interval intersection test (vanilla `intersects`).
    pub fn intersects(self, other: Aabb) -> bool {
        self.min_x < other.max_x
            && self.max_x > other.min_x
            && self.min_y < other.max_y
            && self.max_y > other.min_y
            && self.min_z < other.max_z
            && self.max_z > other.min_z
    }

    /// Whether `p` lies inside the box (inclusive bounds check as in vanilla).
    pub fn contains(self, p: Vec3) -> bool {
        p.x >= self.min_x
            && p.x <= self.max_x
            && p.y >= self.min_y
            && p.y <= self.max_y
            && p.z >= self.min_z
            && p.z <= self.max_z
    }

    /// Sweep of `self` by movement `motion`, used to gather candidate
    /// colliders (vanilla `addCoord` semantics simplified for axis sweep).
    pub fn sweep(self, motion: Vec3) -> Aabb {
        let lo = Vec3::new(
            self.min_x.min(self.min_x + motion.x),
            self.min_y.min(self.min_y + motion.y),
            self.min_z.min(self.min_z + motion.z),
        );
        let hi = Vec3::new(
            self.max_x.max(self.max_x + motion.x),
            self.max_y.max(self.max_y + motion.y),
            self.max_z.max(self.max_z + motion.z),
        );
        Aabb::new(lo.x, lo.y, lo.z, hi.x, hi.y, hi.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersect_touching_edges() {
        let a = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let b = Aabb::new(1.0, 0.0, 0.0, 2.0, 1.0, 1.0);
        // Strict overlap required; edge-touching is not a collision.
        assert!(!a.intersects(b));
        let c = Aabb::new(0.5, 0.0, 0.0, 1.5, 1.0, 1.0);
        assert!(a.intersects(c));
    }

    #[test]
    fn player_box_dimensions() {
        let pos = Vec3::new(10.0, 64.0, -3.0);
        let b = Aabb::player(0.6, 1.8, pos);
        assert_eq!(b.min_x, 9.7);
        assert_eq!(b.max_x, 10.3);
        assert_eq!(b.max_y, 65.8);
        assert!(b.contains(pos));
    }

    #[test]
    fn sweep_expands_toward_motion() {
        let a = Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let s = a.sweep(Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(s.max_x, 3.0);
        assert_eq!(s.min_x, 0.0);
    }
}
