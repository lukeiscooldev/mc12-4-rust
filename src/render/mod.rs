//! Rendering abstraction.
//!
//! The simulation is fully headless: backends implement [`Renderer`] and
//! consume world snapshots each frame. A console backend is provided for
//! development and CI; GPU backends (wgpu) plug in behind the same trait.

use crate::math::{BlockPos, Vec3};
use crate::world::World;

/// What a backend needs each frame (a view of the world + camera).
pub struct Frame<'a> {
    pub world: &'a mut World,
    /// Camera eye position.
    pub eye: Vec3,
    /// Camera look direction.
    pub look: Vec3,
}

/// A rendering backend.
pub trait Renderer {
    /// Backend name, for diagnostics.
    fn name(&self) -> &'static str;
    /// Draw one frame. Called at the render rate (not the tick rate).
    fn render(&mut self, frame: &mut Frame<'_>);
}

/// A crude top-down ASCII renderer for development and tests.
pub struct ConsoleRenderer {
    /// View radius in blocks.
    pub radius: u8,
}

impl ConsoleRenderer {
    pub fn new(radius: u8) -> Self {
        ConsoleRenderer { radius }
    }

    fn tile_for(&self, c: char) -> char {
        c
    }
}

impl Renderer for ConsoleRenderer {
    fn name(&self) -> &'static str {
        "console"
    }

    fn render(&mut self, frame: &mut Frame<'_>) {
        let cx = frame.eye.x as i32;
        let cz = frame.eye.z as i32;
        let r = self.radius as i32;
        let mut out = String::with_capacity(((2 * r + 2) * (2 * r + 3)) as usize);
        out.push('\n');
        for z in (cz - r)..=(cz + r) {
            for x in (cx - r)..=(cx + r) {
                let y = frame.world.height_at(x, z);
                let state = frame.world.get_block(BlockPos::new(x, y, z));
                let ch = if x == cx && z == cz {
                    '@' // player marker
                } else {
                    match state.block().name {
                        "air" => self.tile_for('.'),
                        "water" => '~',
                        "grass" => ',',
                        "sand" => ':',
                        "stone" => '#',
                        "bedrock" => 'B',
                        "log" => 'T',
                        "leaves" => '*',
                        "dirt" => 'd',
                        "torch" => 'i',
                        _ => '?',
                    }
                };
                out.push(ch);
                out.push(' ');
            }
            out.push('\n');
        }
        println!("{out}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    #[test]
    fn console_renderer_smoke() {
        let mut w = World::new(3);
        let spawn = w.spawn_point();
        let mut r = ConsoleRenderer::new(3);
        let mut frame = Frame {
            world: &mut w,
            eye: spawn.center(),
            look: Vec3::new(0.0, 0.0, 1.0),
        };
        r.render(&mut frame); // must not panic
    }
}
