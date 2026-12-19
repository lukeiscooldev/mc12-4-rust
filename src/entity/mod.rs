//! Entities: the base movable entity and the player.

pub mod player;

pub use player::Player;

use crate::math::{Aabb, Vec3};

/// Base entity state shared by all entities (vanilla `Entity` subset).
#[derive(Debug, Clone)]
pub struct Entity {
    /// Position of the entity's feet (vanilla `posX/posY/posZ`).
    pub pos: Vec3,
    /// Position at the start of the current tick.
    pub prev_pos: Vec3,
    /// Velocity in blocks/tick (vanilla `motionX/Y/Z`).
    pub motion: Vec3,
    /// On the ground (y collision while falling).
    pub on_ground: bool,
    /// Entity collision width (x/z footprint).
    pub width: f64,
    /// Entity collision height.
    pub height: f64,
    /// Current tick count.
    pub ticks: u64,
    /// Yaw in degrees (0 = +Z, 90 = -X, vanilla convention).
    pub yaw: f64,
}

impl Entity {
    pub fn new(pos: Vec3, width: f64, height: f64) -> Self {
        Entity {
            pos,
            prev_pos: pos,
            motion: Vec3::ZERO,
            on_ground: false,
            width,
            height,
            ticks: 0,
            yaw: 0.0,
        }
    }

    /// Current collision box at `pos`.
    pub fn bounding_box(&self) -> Aabb {
        Aabb::player(self.width, self.height, self.pos)
    }

    pub fn bounding_box_at(&self, pos: Vec3) -> Aabb {
        Aabb::player(self.width, self.height, pos)
    }

    /// Distance fallen this tick, for fall-damage bookkeeping.
    pub fn fall_distance(&self) -> f64 {
        (self.prev_pos.y - self.pos.y).max(0.0)
    }
}
