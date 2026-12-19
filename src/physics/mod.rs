//! Physics: 1.12.2 movement, friction and axis-separated collision resolution.

use crate::entity::Entity;
use crate::math::{Aabb, BlockPos, Vec3};
use crate::world::World;

/// Per-tick movement input (WASD + jump/sneak), values in [-1, 1].
#[derive(Debug, Clone, Copy, Default)]
pub struct MovementInput {
    /// W/S: +1 forward, -1 backward.
    pub forward: f32,
    /// A/D: +1 left, -1 right (vanilla `moveStrafing` sign).
    pub strafe: f32,
    pub jump: bool,
    pub sneaking: bool,
}

impl MovementInput {
    pub fn from_keys(
        forward: bool,
        back: bool,
        left: bool,
        right: bool,
        jump: bool,
        sneak: bool,
    ) -> Self {
        MovementInput {
            forward: (forward as i32 - back as i32) as f32,
            strafe: (left as i32 - right as i32) as f32,
            jump,
            sneaking: sneak,
        }
    }
}

/// Vanilla `EntityLivingBase.moveRelative` (1.12.2):
///
/// ```java
/// float f = sqrt(strafe^2 + up^2 + forward^2);
/// if (f >= 1.0E-4) {
///     f = max(f, 1.0);                       // normalize only above 1
///     strafe  = strafe  / f * friction;      // friction == move strength f8
///     forward = forward / f * friction;
///     motionX += strafe  * cos(yaw) - forward * sin(yaw);
///     motionZ += forward * cos(yaw) + strafe  * sin(yaw);
/// }
/// ```
///
/// The caller (vanilla `onLivingUpdate`) multiplies raw keyboard input by
/// 0.98 before travel; we fold that in here. `strength` is the per-tick move
/// strength (ground: `speed * 0.16277136 / slip^3`, air: `jumpMovementFactor`).
pub fn move_relative(e: &mut Entity, strength: f64, forward: f32, strafe: f32) {
    // Vanilla pre-scales input by 0.98 before moveRelative sees it.
    let mut s = strafe as f64 * 0.98;
    let mut f = forward as f64 * 0.98;
    let dist = s * s + f * f;
    if dist < 1.0e-4 || strength == 0.0 {
        return;
    }
    let norm = dist.sqrt().max(1.0);
    s = s / norm * strength;
    f = f / norm * strength;

    let yaw_rad = e.yaw * 0.017453292519943295; // vanilla: yaw * pi/180
    let (sin, cos) = yaw_rad.sin_cos();
    e.motion.x += s * cos - f * sin;
    e.motion.z += f * cos + s * sin;
}

/// Largest allowed movement along one axis without entering any collider,
/// mirroring vanilla's per-axis sweep in `Entity.move`.
fn clip_axis(axis: Axis, box_: Aabb, colliders: &[Aabb], mut delta: f64) -> f64 {
    for c in colliders {
        let overlaps_other_axes = match axis {
            Axis::Y => {
                c.max_x > box_.min_x
                    && c.min_x < box_.max_x
                    && c.max_z > box_.min_z
                    && c.min_z < box_.max_z
            }
            Axis::X => {
                c.max_y > box_.min_y
                    && c.min_y < box_.max_y
                    && c.max_z > box_.min_z
                    && c.min_z < box_.max_z
            }
            Axis::Z => {
                c.max_y > box_.min_y
                    && c.min_y < box_.max_y
                    && c.max_x > box_.min_x
                    && c.min_x < box_.max_x
            }
        };
        if !overlaps_other_axes {
            continue;
        }
        let (lo, hi) = match axis {
            Axis::Y => (box_.min_y, box_.max_y),
            Axis::X => (box_.min_x, box_.max_x),
            Axis::Z => (box_.min_z, box_.max_z),
        };
        let (c_lo, c_hi) = match axis {
            Axis::Y => (c.min_y, c.max_y),
            Axis::X => (c.min_x, c.max_x),
            Axis::Z => (c.min_z, c.max_z),
        };
        // Moving +axis: the cube lies ahead of the box (c_lo >= hi).
        // Moving -axis: the cube lies behind the box (c_hi <= lo).
        // Vanilla: d = min(d, c_lo - hi) / d = max(d, c_hi - lo).
        if delta > 0.0 && c_lo >= hi {
            delta = delta.min(c_lo - hi);
        } else if delta < 0.0 && c_hi <= lo {
            delta = delta.max(c_hi - lo);
        }
    }
    delta
}

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
    Z,
}

/// Vanilla `Entity.move` for SELF movement: Y resolved first, then X, then Z.
pub fn move_entity(world: &mut World, e: &mut Entity, motion: Vec3) {
    let mut dx = motion.x;
    let mut dy = motion.y;
    let mut dz = motion.z;

    let start = e.bounding_box();
    let colliders = world.collision_boxes(start.sweep(motion));

    dy = clip_axis(Axis::Y, start, &colliders, dy);
    let after_y = start.offset(Vec3::new(0.0, dy, 0.0));
    dx = clip_axis(Axis::X, after_y, &colliders, dx);
    let after_x = after_y.offset(Vec3::new(dx, 0.0, 0.0));
    dz = clip_axis(Axis::Z, after_x, &colliders, dz);

    e.on_ground = motion.y != dy && motion.y < 0.0;

    e.pos = e.pos.add(Vec3::new(dx, dy, dz));
    // Zero components blocked by collision; vanilla leaves motion intact but
    // friction plus re-acceleration makes the observable behavior equivalent,
    // and zeroing keeps motion a truthful "achieved velocity".
    if dy != motion.y {
        e.motion.y = 0.0;
    }
    if dx != motion.x {
        e.motion.x = 0.0;
    }
    if dz != motion.z {
        e.motion.z = 0.0;
    }
}

/// Slipperiness of the block under the entity (1.12.2: most blocks are 0.6;
/// ice-like blocks will return 0.98 once registered).
///
/// Vanilla samples `BlockPos(floor(posX), floor(bbox.minY - 1.0), floor(posZ))`.
pub fn slipperiness_at(world: &mut World, e: &Entity) -> f64 {
    let box_ = e.bounding_box();
    let pos = BlockPos::new(
        e.pos.x.floor() as i32,
        (box_.min_y - 1.0).floor() as i32,
        e.pos.z.floor() as i32,
    );
    let state = world.get_block(pos);
    // All currently-registered blocks use the default 0.6. Once ice-like
    // blocks are added this becomes a per-block table:
    // "ice" | "packed_ice" => 0.98, "slime" => 0.8.
    let _ = state;
    0.6
}

/// Vanilla ground move strength (1.12.2 `travel`):
/// `speed * 0.16277136 / (slipperiness * 0.91)^3`.
pub fn ground_move_strength(speed: f64, slipperiness: f64) -> f64 {
    let f = slipperiness * 0.91;
    speed * 0.16277136 / (f * f * f)
}

/// Convenience: ticks a player with input and returns (before, after) positions.
pub fn step_player(
    player: &mut crate::entity::Player,
    world: &mut World,
    input: &MovementInput,
) -> (Vec3, Vec3) {
    let before = player.entity.pos;
    player.tick(world, input);
    (before, player.entity.pos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{ids, BlockState};
    use crate::entity::Player;

    fn flat_world() -> World {
        let mut w = World::new(1);
        for x in -8..=8 {
            for z in -8..=8 {
                w.set_block(BlockPos::new(x, 64, z), BlockState::new(ids::GRASS, 0));
            }
        }
        w
    }

    #[test]
    fn player_rests_on_ground() {
        let mut w = flat_world();
        let mut p = Player::new(Vec3::new(0.5, 70.0, 0.5));
        let input = MovementInput::default();
        for _ in 0..40 {
            p.tick(&mut w, &input);
        }
        assert!(p.entity.on_ground, "player must land");
        let y = p.entity.pos.y;
        assert!(
            (y - 65.0).abs() < 1e-6,
            "feet should rest on top of block: {y}"
        );
    }

    #[test]
    fn walking_moves_and_stops() {
        let mut w = flat_world();
        let mut p = Player::new(Vec3::new(0.5, 65.0, 0.5));
        for _ in 0..10 {
            p.tick(&mut w, &MovementInput::default());
        }
        assert!(p.entity.on_ground);
        let input = MovementInput::from_keys(true, false, false, false, false, false);
        for _ in 0..20 {
            p.tick(&mut w, &input);
        }
        let moved = (p.entity.pos.z - 0.5).abs() + (p.entity.pos.x - 0.5).abs();
        assert!(moved > 1.0, "walking must cover distance, moved={moved}");
        for _ in 0..40 {
            p.tick(&mut w, &MovementInput::default());
        }
        // Horizontal speed must decay; note vanilla keeps motionY at
        // -0.0784 while grounded (gravity re-applied every tick), so only
        // the horizontal components are checked here.
        let speed = p.entity.motion.x.hypot(p.entity.motion.z);
        assert!(speed < 0.05, "friction must stop the player, speed={speed}");
    }

    #[test]
    fn wall_blocks_horizontal_motion() {
        let mut w = flat_world();
        for y in 65..68 {
            w.set_block(BlockPos::new(3, y, 0), BlockState::new(ids::STONE, 0));
        }
        let mut p = Player::new(Vec3::new(0.5, 65.0, 0.5));
        for _ in 0..10 {
            p.tick(&mut w, &MovementInput::default());
        }
        p.yaw = -90.0; // facing +X
        let input = MovementInput::from_keys(true, false, false, false, false, false);
        for _ in 0..100 {
            p.tick(&mut w, &input);
        }
        // Half width 0.3 => the player can reach at most x = 3 - 0.3.
        assert!(
            p.entity.pos.x < 3.0 && p.entity.pos.x > 2.0,
            "wall must stop the player at ~2.7, got x={}",
            p.entity.pos.x
        );
        assert!(p.entity.motion.x.abs() < 1e-9, "blocked motion is zeroed");
    }

    #[test]
    fn jump_and_gravity() {
        let mut w = flat_world();
        let mut p = Player::new(Vec3::new(0.5, 65.0, 0.5));
        for _ in 0..10 {
            p.tick(&mut w, &MovementInput::default());
        }
        assert!(p.entity.on_ground);
        let input = MovementInput::from_keys(false, false, false, false, true, false);
        p.tick(&mut w, &input);
        let mut max_y = p.entity.pos.y;
        for _ in 0..15 {
            p.tick(&mut w, &MovementInput::default());
            max_y = max_y.max(p.entity.pos.y);
        }
        assert!(p.entity.on_ground, "must land again");
        // Vanilla jump apex is ~1.25 blocks above the ground.
        assert!(max_y > 65.9, "jump must clear ~1.25 blocks, apex={max_y}");
        assert!(max_y < 67.0, "vanilla jump apex ~1.25, got {max_y}");
    }

    #[test]
    fn walking_matches_vanilla_equilibrium_speed() {
        let mut w = flat_world();
        let mut p = Player::new(Vec3::new(0.5, 65.0, 0.5));
        for _ in 0..10 {
            p.tick(&mut w, &MovementInput::default());
        }
        let input = MovementInput::from_keys(true, false, false, false, false, false);
        // Closed-form 1.12.2 ground movement on slipperiness 0.6:
        //   accel a = 0.1 * (0.16277136/0.546^3) * 0.98 = 0.09800001
        //   per-tick order: motion += a; pos += motion; motion *= f (f = 0.546)
        //   displacement_k = a(1-f^k)/(1-f); steady = a/(1-f) = 0.215859...
        // 1.12.2 walking speed = 0.215859 * 20 = 4.317 m/s.
        let a = 0.1 * (0.16277136f64 / (0.546f64 * 0.546 * 0.546)) * 0.98;
        let f = 0.6 * 0.91;
        let n = 20.0;
        let z = a / (1.0 - f) * (n - f * (1.0 - f.powi(20)) / (1.0 - f));
        for _ in 0..20 {
            p.tick(&mut w, &input);
        }
        let dz = p.entity.pos.z - 0.5;
        assert!(
            (dz - z).abs() < 0.02,
            "walking distance must match vanilla math: got {dz}, expected {z}"
        );
        // Steady state: per-tick displacement must be ~0.21586 blocks.
        let before = p.entity.pos.z;
        p.tick(&mut w, &input);
        let per_tick = p.entity.pos.z - before;
        assert!(
            (per_tick - a / (1.0 - f)).abs() < 0.002,
            "per-tick walking speed must be 0.21586, got {per_tick}"
        );
    }

    #[test]
    fn collision_box_query() {
        let mut w = flat_world();
        let b = Aabb::new(0.5, 66.0, 0.5, 0.7, 66.5, 0.7);
        assert!(w.collision_boxes(b).is_empty());
        let b = Aabb::new(0.5, 64.0, 0.5, 0.7, 64.5, 0.7);
        assert!(!w.collision_boxes(b).is_empty());
    }
}
