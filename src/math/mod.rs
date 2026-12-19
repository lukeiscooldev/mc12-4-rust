//! Math primitives: double-precision vectors (as used by vanilla 1.12.2),
//! integer block positions, and axis-aligned bounding boxes.

mod aabb;
mod position;
mod vec3;

pub use aabb::Aabb;
pub use position::BlockPos;
pub use vec3::Vec3;
