//! JNI bridge: exposes the headless `minecraft_rs` simulation to the Android
//! client.
//!
//! State model: the Java side owns an opaque `long` handle produced by
//! `simNew`; every other call takes it back. One `Sim` owns a `World` and the
//! local `Player`. Handles are not thread-safe — the client calls from a
//! single game-loop thread.
//!
//! Rendering: the client is a classic wall-column raycaster, so instead of
//! chatty per-block JNI calls, `simRaycastStrip` casts one ray per screen
//! column in a single call and packs results into an `IntArray`:
//! `bit 0..12 = block id | bit 12..28 = distance in mm | bit 28 = vertical face`.

use jni::objects::{JClass, JFloatArray, JIntArray};
use jni::sys::{jboolean, jdouble, jfloat, jint, jlong};
use jni::JNIEnv;

use minecraft_rs::block::ids;
use minecraft_rs::block::{registry, BlockState, AIR_STATE};
use minecraft_rs::entity::player::{EYE_HEIGHT, PLAYER_HEIGHT};
use minecraft_rs::math::{BlockPos, Vec3};
use minecraft_rs::world::{container::SEA_LEVEL, World};

/// Horizontal field of view of the client renderer (degrees).
const FOV_DEG: f64 = 70.0;
/// Max raycast distance for screen columns (blocks).
const VIEW_DISTANCE: f64 = 48.0;
/// Interaction reach (vanilla survival reach ~4.5).
const REACH: f64 = 5.0;

struct Sim {
    world: World,
    player: minecraft_rs::entity::Player,
}

impl Sim {
    fn new(seed: u64) -> Sim {
        let mut world = World::new(seed);
        let spawn = world.spawn_point();
        let player = minecraft_rs::entity::Player::new(Vec3::new(
            spawn.x as f64 + 0.5,
            spawn.y as f64,
            spawn.z as f64 + 0.5,
        ));
        Sim { world, player }
    }

    /// Casts a 3D voxel ray (Amanatides & Woo grid traversal) against loaded
    /// chunks only; never generates terrain as a side effect.
    fn raycast(&mut self, eye: Vec3, dir: Vec3, max_dist: f64) -> Option<RayHit> {
        let mut voxel = BlockPos::new(
            eye.x.floor() as i32,
            eye.y.floor() as i32,
            eye.z.floor() as i32,
        );
        let (dx, dy, dz) = (dir.x, dir.y, dir.z);
        let step = (dx.signum() as i32, dy.signum() as i32, dz.signum() as i32);
        let t_delta = (dt(dx), dt(dy), dt(dz));
        let mut t_max = (tm(eye.x, dx), tm(eye.y, dy), tm(eye.z, dz));

        // Which face was crossed last (0=x, 1=y, 2=z).
        let mut last_axis: i8;
        loop {
            let (axis, t) = next_axis(t_max);
            if t > max_dist {
                return None;
            }
            match axis {
                0 => {
                    voxel.x += step.0;
                    t_max.0 += t_delta.0;
                }
                1 => {
                    voxel.y += step.1;
                    t_max.1 += t_delta.1;
                }
                _ => {
                    voxel.z += step.2;
                    t_max.2 += t_delta.2;
                }
            }
            last_axis = axis;
            if !(0..256).contains(&voxel.y) {
                return None;
            }
            let state = self.world.get_block_if_loaded(voxel);
            if state.is_solid() {
                let dist = t;
                return Some(RayHit {
                    pos: voxel,
                    dist,
                    vertical: last_axis != 1,
                });
            }
        }
    }
}

struct RayHit {
    pos: BlockPos,
    dist: f64,
    vertical: bool,
}

#[inline]
fn dt(d: f64) -> f64 {
    if d == 0.0 {
        f64::INFINITY
    } else {
        (1.0 / d).abs()
    }
}

/// Distance along the ray to the first boundary on `axis`.
#[inline]
fn tm(p: f64, d: f64) -> f64 {
    if d == 0.0 {
        f64::INFINITY
    } else {
        let frac = p - p.floor();
        if d > 0.0 {
            (1.0 - frac) / d
        } else {
            -frac / d
        }
    }
}

#[inline]
fn next_axis(t_max: (f64, f64, f64)) -> (i8, f64) {
    if t_max.0 <= t_max.1 && t_max.0 <= t_max.2 {
        (0, t_max.0)
    } else if t_max.1 <= t_max.2 {
        (1, t_max.1)
    } else {
        (2, t_max.2)
    }
}

/// Safety: `handle` must come from `simNew` and not be used after `simFree`.
unsafe fn sim<'a>(handle: jlong) -> Option<&'a mut Sim> {
    if handle == 0 {
        return None;
    }
    (handle as usize as *mut Sim).as_mut()
}

/// Packs a strip result: `id | (mm << 12) | (vertical << 28)`.
#[inline]
fn pack(id: jint, dist: f64, vertical: bool) -> jint {
    let mm = (dist * 1000.0).min(65535.0) as i32;
    id & 0x0FFF | (mm << 12) | (if vertical { 1 << 28 } else { 0 })
}

#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simNew(
    _env: JNIEnv,
    _class: JClass,
    seed: jlong,
) -> jlong {
    let sim = Box::new(Sim::new(seed as u64));
    Box::into_raw(sim) as jlong
}

#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simFree(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle != 0 {
        unsafe {
            drop(Box::from_raw(handle as usize as *mut Sim));
        }
    }
}

/// Advances the simulation one 50 ms tick.
#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simTick(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    forward: jfloat,
    strafe: jfloat,
    jump: jboolean,
    sneak: jboolean,
    yaw: jfloat,
    pitch: jfloat,
) {
    let Some(sim) = (unsafe { sim(handle) }) else {
        return;
    };
    let Sim { world, player } = sim;
    player.yaw = yaw;
    player.pitch = pitch;
    let input = minecraft_rs::physics::MovementInput {
        forward,
        strafe,
        jump: jump != 0,
        sneaking: sneak != 0,
    };
    player.tick(world, &input);
}

/// Feet position `[x, y, z]` of the player, written into `out`.
#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simPlayerPos(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    out: JFloatArray,
) {
    let Some(sim) = (unsafe { sim(handle) }) else {
        return;
    };
    let p = &sim.player.entity.pos;
    let buf = [p.x as f32, p.y as f32, p.z as f32];
    let _ = _env.set_float_array_region(&out, 0, &buf);
}

/// Casts `cols` rays across the horizontal FOV at eye height and writes
/// packed column data into `out` (see module docs).
#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simRaycastStrip(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    eye_x: jdouble,
    eye_y: jdouble,
    eye_z: jdouble,
    yaw: jfloat,
    cols: jint,
    out: JIntArray,
) {
    let Some(sim) = (unsafe { sim(handle) }) else {
        return;
    };
    let n = _env.get_array_length(&out).unwrap_or(0) as usize;
    let n = n.min(cols.max(0) as usize);
    let eye = Vec3::new(eye_x, eye_y, eye_z);
    let yaw_rad = yaw as f64;
    let fov = FOV_DEG.to_radians();

    let mut buf = vec![0i32; n];
    for (col, slot) in buf.iter_mut().enumerate() {
        let t = if n > 1 {
            col as f64 / (n - 1) as f64 - 0.5
        } else {
            0.0
        };
        let dir_yaw = yaw_rad + t * fov;
        let dir = Vec3::new(-dir_yaw.sin(), 0.0, dir_yaw.cos());
        match sim.raycast(eye, dir, VIEW_DISTANCE) {
            Some(hit) => {
                let id = sim.world.get_block_if_loaded(hit.pos).block_id() as jint;
                *slot = pack(id, hit.dist, hit.vertical);
            }
            None => *slot = 0, // id 0 = air -> sky column
        }
    }
    let _ = _env.set_int_array_region(&out, 0, &buf);
}

/// Block id at a position, or -1 if outside the world.
#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simGetBlock(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    x: jint,
    y: jint,
    z: jint,
) -> jint {
    let Some(sim) = (unsafe { sim(handle) }) else {
        return -1;
    };
    if !(0..256).contains(&y) {
        return -1;
    }
    sim.world
        .get_block_if_loaded(BlockPos::new(x, y, z))
        .block_id() as jint
}

/// Sets a block directly (used by the place button).
#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simSetBlock(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    x: jint,
    y: jint,
    z: jint,
    id: jint,
) -> jboolean {
    let Some(sim) = (unsafe { sim(handle) }) else {
        return 0;
    };
    if !(0..256).contains(&y) {
        return 0;
    }
    let r = registry();
    if (id as usize) >= r.len() {
        return 0;
    }
    sim.world
        .set_block(BlockPos::new(x, y, z), BlockState::new(id as u16, 0));
    1
}

/// Breaks the block under the crosshair (vanilla reach). Bedrock is
/// unbreakable, matching 1.12.2. Returns true if a block was removed.
#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simBreakAt(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    yaw: jfloat,
    pitch: jfloat,
) -> jboolean {
    let Some(sim) = (unsafe { sim(handle) }) else {
        return 0;
    };
    let eye = Vec3::new(
        sim.player.entity.pos.x,
        sim.player.entity.pos.y + EYE_HEIGHT,
        sim.player.entity.pos.z,
    );
    let yaw_rad = (yaw as f64).to_radians();
    let pitch_rad = (pitch as f64).to_radians();
    let cp = pitch_rad.cos();
    let dir = Vec3::new(-yaw_rad.sin() * cp, -pitch_rad.sin(), yaw_rad.cos() * cp);
    match sim.raycast(eye, dir, REACH) {
        Some(hit) if sim.world.get_block_if_loaded(hit.pos).block_id() != ids::BEDROCK => {
            sim.world.set_block(hit.pos, AIR_STATE);
            1
        }
        _ => 0,
    }
}

/// Places a stone block against the face under the crosshair. Returns true
/// if placed (target must be air and not overlap the player).
#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simPlaceAt(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    yaw: jfloat,
    pitch: jfloat,
) -> jboolean {
    let Some(sim) = (unsafe { sim(handle) }) else {
        return 0;
    };
    let eye = Vec3::new(
        sim.player.entity.pos.x,
        sim.player.entity.pos.y + EYE_HEIGHT,
        sim.player.entity.pos.z,
    );
    let yaw_rad = (yaw as f64).to_radians();
    let pitch_rad = (pitch as f64).to_radians();
    let cp = pitch_rad.cos();
    let dir = Vec3::new(-yaw_rad.sin() * cp, -pitch_rad.sin(), yaw_rad.cos() * cp);
    let Some(hit) = sim.raycast(eye, dir, REACH) else {
        return 0;
    };
    // The placement cell is the voxel the ray was in just before the hit:
    // probe back from the hit voxel's center by half a block.
    let center = Vec3::new(
        hit.pos.x as f64 + 0.5,
        hit.pos.y as f64 + 0.5,
        hit.pos.z as f64 + 0.5,
    );
    let probe = center.add(dir.scale(-0.51));
    let place = BlockPos::new(
        probe.x.floor() as i32,
        probe.y.floor() as i32,
        probe.z.floor() as i32,
    );
    if place == hit.pos {
        return 0;
    }
    if !sim.world.get_block_if_loaded(place).is_air() {
        return 0;
    }
    // Do not place inside the player's bounding box.
    let bbox = sim.player.entity.bounding_box();
    if bbox.intersects(minecraft_rs::math::Aabb::block_cube(
        place.x, place.y, place.z,
    )) {
        return 0;
    }
    sim.world.set_block(place, BlockState::new(ids::STONE, 0));
    1
}

/// Water level constant for the client's HUD/debug overlay.
#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simSeaLevel(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    SEA_LEVEL
}

/// Player height (1.8) for the renderer's eye/wall math.
#[no_mangle]
pub extern "system" fn Java_com_minecraftrs_client_SimLib_simPlayerHeight(
    _env: JNIEnv,
    _class: JClass,
) -> jfloat {
    PLAYER_HEIGHT as jfloat
}
