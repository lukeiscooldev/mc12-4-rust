//! The player entity: 1.12.2 movement constants and input handling.

use crate::entity::Entity;
use crate::math::Vec3;
use crate::physics::{self, MovementInput};

/// Player eye height above feet (1.12.2 constant).
pub const EYE_HEIGHT: f64 = 1.62;
/// Player width / height (1.12.2: 0.6 x 1.8).
pub const PLAYER_WIDTH: f64 = 0.6;
pub const PLAYER_HEIGHT: f64 = 1.8;

/// 1.12.2 jump velocity (applied on the tick after the jump input).
pub const JUMP_VELOCITY: f64 = 0.42;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameMode {
    Survival,
    #[default]
    Creative,
}

/// The player entity with look angles and movement input state.
#[derive(Debug, Clone)]
pub struct Player {
    pub entity: Entity,
    /// Look yaw in degrees (0 = +Z, increasing clockwise like vanilla).
    pub yaw: f32,
    /// Look pitch in degrees (-90 up, 90 down).
    pub pitch: f32,
    /// Sprinting flag (increases move strength 1.3x like vanilla).
    pub sprinting: bool,
    /// Sneaking flag (reduces move strength, narrows step).
    pub sneaking: bool,
    /// Creative flight (no gravity, vertical motion via jump/sneak).
    pub flying: bool,
    pub game_mode: GameMode,
    /// Ticks since last jump input, to avoid held-jump retriggering every tick.
    pub jump_cooldown: u32,
}

impl Player {
    pub fn new(pos: Vec3) -> Self {
        Player {
            entity: Entity::new(pos, PLAYER_WIDTH, PLAYER_HEIGHT),
            yaw: 0.0,
            pitch: 0.0,
            sprinting: false,
            sneaking: false,
            flying: false,
            game_mode: GameMode::Survival,
            jump_cooldown: 0,
        }
    }

    pub fn eye_pos(&self) -> Vec3 {
        Vec3::new(
            self.entity.pos.x,
            self.entity.pos.y + EYE_HEIGHT,
            self.entity.pos.z,
        )
    }

    /// Look direction vector from yaw/pitch (vanilla `getLook`).
    pub fn look_vec(&self) -> Vec3 {
        let yaw_rad = (self.yaw as f64).to_radians();
        let pitch_rad = (self.pitch as f64).to_radians();
        let cos_pitch = pitch_rad.cos();
        Vec3::new(
            -yaw_rad.sin() * cos_pitch,
            -pitch_rad.sin(),
            yaw_rad.cos() * cos_pitch,
        )
    }

    /// Movement strength for `moveRelative`, mirroring 1.12.2:
    /// ground `speed * 0.16277136 / slip^3` (speed 0.1, sprint x1.3,
    /// sneak x0.3), air `jumpMovementFactor` (0.02, sprint 0.026).
    fn move_strength(&self, on_ground: bool, slipperiness: f64) -> f64 {
        let sprint = if self.sprinting { 1.3 } else { 1.0 };
        if on_ground {
            let mut speed = 0.1 * sprint;
            if self.sneaking {
                speed *= 0.3;
            }
            crate::physics::ground_move_strength(speed, slipperiness)
        } else {
            if self.sprinting {
                0.026
            } else {
                0.02
            }
        }
    }

    /// Advance the player one 50ms tick inside `world`.
    pub fn tick(&mut self, world: &mut crate::world::World, input: &MovementInput) {
        let mut e = self.entity.clone();
        e.prev_pos = e.pos;
        e.ticks += 1;
        e.yaw = self.yaw as f64;

        if self.jump_cooldown > 0 {
            self.jump_cooldown -= 1;
        }

        // Creative flight: no gravity; jump/sneak move vertically.
        if self.flying {
            let strength = self.move_strength(false, 0.6);
            physics::move_relative(&mut e, strength, input.forward, input.strafe);
            e.motion.y = if input.jump {
                strength * 3.0
            } else if input.sneaking {
                -strength * 3.0
            } else {
                0.0
            };
            let motion = e.motion;
            physics::move_entity(world, &mut e, motion);
            e.motion = e.motion.scale(0.9);
            self.entity = e;
            self.entity.on_ground = false;
            return;
        }

        // Jump: vanilla triggers on jump input while on ground.
        if input.jump && self.entity.on_ground && self.jump_cooldown == 0 {
            e.motion.y = JUMP_VELOCITY;
            if self.sprinting {
                // Vanilla sprint-jump adds a forward boost.
                let yaw_rad = (self.yaw as f64).to_radians();
                e.motion.x -= yaw_rad.sin() * 0.2;
                e.motion.z += yaw_rad.cos() * 0.2;
            }
            self.jump_cooldown = 10;
        }

        // Living-entity travel (1.12.2 order): accelerate -> move -> friction
        // -> gravity. Friction samples the block below the (post-move) box.
        let slip = physics::slipperiness_at(world, &e);
        let strength = self.move_strength(self.entity.on_ground, slip);
        physics::move_relative(&mut e, strength, input.forward, input.strafe);
        let motion = e.motion;
        physics::move_entity(world, &mut e, motion);

        // Friction: ground uses block slipperiness * 0.91, air 0.91.
        let slip_after = if e.on_ground {
            physics::slipperiness_at(world, &e)
        } else {
            0.6
        };
        let horiz = slip_after * 0.91;
        e.motion.x *= horiz;
        e.motion.z *= horiz;
        e.motion.y = (e.motion.y - 0.08) * 0.98;

        // Stop micro-drift like vanilla.
        if e.motion.x.abs() < 0.003 {
            e.motion.x = 0.0;
        }
        if e.motion.y.abs() < 0.003 {
            e.motion.y = 0.0;
        }
        if e.motion.z.abs() < 0.003 {
            e.motion.z = 0.0;
        }

        self.entity = e;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_vec_yaw_pitch() {
        let mut p = Player::new(Vec3::ZERO);
        p.yaw = 0.0;
        p.pitch = 0.0;
        let l = p.look_vec();
        assert!((l.z - 1.0).abs() < 1e-9 && l.x.abs() < 1e-9 && l.y.abs() < 1e-9);

        p.pitch = 90.0; // looking straight down
        let l = p.look_vec();
        assert!((l.y + 1.0).abs() < 1e-9);

        p.pitch = 0.0;
        p.yaw = 90.0; // facing -X in vanilla convention
        let l = p.look_vec();
        assert!((l.x + 1.0).abs() < 1e-9);
    }

    #[test]
    fn player_dimensions() {
        let p = Player::new(Vec3::new(0.0, 64.0, 0.0));
        let b = p.entity.bounding_box();
        assert!((b.max_y - b.min_y - 1.8).abs() < 1e-9);
        assert!((b.max_x - b.min_x - 0.6).abs() < 1e-9);
    }
}
