# Architecture

`minecraft-rs` reimplements Minecraft Java Edition 1.12.2 in Rust.
Accuracy to 1.12.2 behavior outranks feature completeness or modernization.

## Design principles

1. **Headless simulation core.** The library (`minecraft_rs`) is a pure
   simulation with no I/O or GPU dependencies. Rendering backends and input
   sources are pluggable adapters around a fixed 20 TPS tick loop.
2. **Vanilla constants, vanilla order.** Movement and physics replicate
   1.12.2's per-tick operation order (`moveRelative` → `move` → friction →
   gravity) and constants (gravity −0.08, drag ×0.98, slipperiness 0.6,
   ground accel `speed · 0.16277136 / slip³`, jump 0.42). Tests assert the
   closed-form equilibrium speeds (walking 4.317 m/s) so drift is caught.
3. **1.12.2 data layout.** Blocks use flat integer ids + 4-bit metadata packed
   into a `u16` (pre-"Flattening" layout), chunk columns are 16×256×16 split
   into 16³ sections, and block positions serialize to the 1.12.2 long format.
4. **No unnecessary dependencies.** The simulation core is `std`-only: math,
   noise, registries and RNG are implemented in-tree.

## Module map

| Module        | Responsibility |
|---------------|----------------|
| `math`        | `Vec3` (f64), `BlockPos` (i32, with 1.12.2 long packing), `Aabb` (vanilla offset/grow/sweep/intersect semantics) |
| `registry`    | Dense insertion-ordered id→entry registry with canonical-name lookup; mirrors 1.12.2's flat integer ids |
| `block`       | `Block` definitions with 1.12.2 ids/properties (torch = id 50, wool = 35, …), `BlockState` (id+meta in u16) |
| `world`       | `Section` (16³ `u16` states + non-air count), `Chunk` (16×256×16), `World` (chunk map, block access, collision-box queries), `gen` (seeded Perlin terrain: bedrock/stone/dirt/grass/sand/water to sea level 62) |
| `entity`      | Base `Entity` (pos/motion/bbox/yaw/on_ground), `Player` (0.6×1.8 box, eye 1.62, yaw/pitch look vector, game modes, creative flight) |
| `physics`     | `MovementInput`, vanilla `moveRelative`, axis-ordered (Y→X→Z) collision clipping against world boxes, friction/gravity application |
| `render`      | `Renderer` trait + `Frame` snapshot; `ConsoleRenderer` top-down ASCII backend for development |
| `tick`        | Fixed 20 TPS accumulator scheduler with catch-up cap (vanilla tick cadence) |

## Hardest systems to reproduce (engineering risks)

1. **Lighting** — flood-fill sky/block light with per-block opacity and
   cross-chunk propagation; interacts with every block update.
2. **World generation** — the vanilla overworld pipeline (multi-octave noise,
   biomes, caves/ravines, decorations, structures) is large and finely tuned;
   exact parity requires replicating the 1.12.2 noise stacks seed-for-seed.
3. **Redstone** — update-order-sensitive (BUD behavior, quasi-connectivity,
   comparator timing) and deeply tied to block-update ordering.
4. **Entity AI & pathfinding** — villager/zombie behaviors and the
   hierarchical pathfinder.
5. **Fluid simulation** — vanilla water/lava spread rules and tick scheduling.
6. **Chunk streaming & persistence** — Anvil region format (incl. zlib
   sectors), 1.12.2 network serialization, and correct chunk load/unload
   ordering with lighting recalculations.

## Development roadmap

Phased so the project always compiles and tests stay green.

- **Phase 1 — foundation (done):** math, registry, blocks+states, chunk/world
  storage, Perlin terrain columns, player physics (grounded movement, jumping,
  wall collision) with vanilla-formula tests, render abstraction + console
  backend, tick scheduler, headless binary.
- **Phase 2 — world completeness:** worldgen stage parity (biome selection,
  caves via 3D noise, trees/decorations), block ticking (sand/gravel gravity,
  torch support checks), fluid spreading, day/night sky light propagation.
- **Phase 3 — interaction:** inventory + item stacks, crafting/smelting
  recipes, block interaction (breaking times, tool speed), entity item drops.
- **Phase 4 — persistence & networking:** Anvil region save/load, 1.12.2
  protocol server (login, play packets, chunk serialization) for vanilla
  client compatibility.
- **Phase 5 — entities & redstone:** mob AI, pathfinding, spawning rules;
  redstone power model with vanilla update ordering.
- **Phase 6 — rendering parity:** GPU backend (wgpu) behind the existing
  `Renderer` trait, chunk meshing, block-model JSON support.

## Dependencies policy

Core: none beyond `std`. Future, only where justified:

- `flate2` — zlib for Anvil region I/O (Phase 4).
- `byteorder`/`bytes` — 1.12.2 protocol framing (Phase 4).
- `winit` + `wgpu` — windowed GPU renderer (Phase 6), behind the trait.

## Licensing & assets

- Code license: Apache-2.0 (this is a clean-room reimplementation; no Mojang
  code is copied — behavior is reproduced from public documentation and
  observation).
- Mojang's assets (textures, sounds, translations) are **not** distributable;
  the project must never vendor them. The `Renderer` abstraction accepts
  user-provided resource packs installed by the end user, and the game should
  gracefully fall back to self-authored placeholder assets.
