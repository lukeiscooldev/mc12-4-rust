//! `minecraft-rs` — a Rust reimplementation of Minecraft Java Edition 1.12.2.
//!
//! Architecture overview (see ARCHITECTURE.md):
//!
//! * [`math`]      — vector and AABB primitives used everywhere else.
//! * [`registry`]  — integer-ID registries that mirror 1.12.2's ID system.
//! * [`block`]     — block definitions, states and behaviour.
//! * [`world`]     — chunks, sections, the world, and world generation.
//! * [`entity`]    — entities and the player.
//! * [`physics`]   — 1.12.2-accurate movement and collision resolution.
//! * [`render`]    — rendering abstraction (backends plug in here).
//! * [`tick`]      — the fixed-point 20 TPS simulation loop.

pub mod block;
pub mod crafting;
pub mod entity;
pub mod item;
pub mod math;
pub mod physics;
pub mod registry;
pub mod render;
pub mod tick;
pub mod world;
