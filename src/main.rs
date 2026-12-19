//! Headless entry point: boots a world, spawns the player and ticks the
//! simulation while printing a console view. A windowed backend will replace
//! this once the render abstraction gains a GPU implementation.

use minecraft_rs::entity::player::Player;
use minecraft_rs::math::{BlockPos, Vec3};
use minecraft_rs::physics::MovementInput;
use minecraft_rs::render::{ConsoleRenderer, Frame, Renderer};
use minecraft_rs::tick::TickScheduler;
use minecraft_rs::world::World;

fn main() {
    let seed = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(1_122);

    println!("minecraft-rs 0.1.0 — headless simulation (seed {seed})");

    let mut world = World::new(seed);
    let spawn = world.spawn_point();
    println!("spawn: {}", format_pos(spawn));

    let mut player = Player::new(Vec3::new(
        spawn.x as f64 + 0.5,
        spawn.y as f64,
        spawn.z as f64 + 0.5,
    ));

    let mut renderer = ConsoleRenderer::new(12);
    let mut scheduler = TickScheduler::new();

    // Demo: walk forward for 3 seconds on flat ground, then render a view.
    let demo_ticks = 60u32;
    let mut ticks_run = 0u32;
    while ticks_run < demo_ticks {
        scheduler.advance(|_| {
            ticks_run += 1;
            let input = MovementInput::from_keys(true, false, false, false, false, false);
            player.tick(&mut world, &input);
        });
    }

    println!(
        "after {ticks_run} ticks: pos={} on_ground={} motion=({:.3},{:.3},{:.3})",
        format_pos(BlockPos::new(
            player.entity.pos.x.floor() as i32,
            player.entity.pos.y.floor() as i32,
            player.entity.pos.z.floor() as i32
        )),
        player.entity.on_ground,
        player.entity.motion.x,
        player.entity.motion.y,
        player.entity.motion.z,
    );
    println!(
        "chunks generated: {} | blocks changed: {}",
        world.chunk_count(),
        world.change_counter
    );

    let mut frame = Frame {
        world: &mut world,
        eye: player.eye_pos(),
        look: player.look_vec(),
    };
    renderer.render(&mut frame);
    println!("renderer: {}", renderer.name());
}

fn format_pos(p: BlockPos) -> String {
    format!("({}, {}, {})", p.x, p.y, p.z)
}
