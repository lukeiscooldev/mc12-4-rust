# 1.12.2 Parity

Honest status: what makes Minecraft "Minecraft", and where this rewrite
stands. The target of truth is the real 1.12.2 jar (`study/vanilla/`); the
method is the one Horizon (MIT, Minecraft 26.3 in Rust) proved: official jars
in, authoritative data dumps out, behavior checked against vanilla.

Legend: ✅ done · 🔶 partial/stub · ❌ not started

## World & terrain

| System | Status | Notes |
|---|---|---|
| Block registry (254 blocks, ids/properties) | ✅ | generated from the jar via reflection (`src/block/vanilla_blocks.rs`) |
| Chunk storage 16×256×16, id+meta states | ✅ | `src/world/chunk.rs` |
| Terrain columns (bedrock/stone/dirt/grass/sand/water) | 🔶 | own Perlin noise, not vanilla's octave stack yet |
| Vanilla worldgen pipeline (biomes, caves, trees, ores, structures) | ❌ | `ChunkGeneratorOverworld` in decompiled sources is the reference |
| Bedrock noise layers | ❌ | currently flat y=0 |
| Lighting (sky/block flood fill) | ❌ | light values already in the block table |
| Fluids (water/lava spread) | ❌ | ids + non-solid flag ready |
| Block ticking (sand gravity, torch support, fire, crops) | ❌ | |

## Player & physics

| System | Status | Notes |
|---|---|---|
| 1.12.2 movement constants & tick order | ✅ | walking equilibrium 4.317 m/s verified closed-form |
| Axis-ordered collision (Y→X→Z) | ✅ | vanilla `Entity.move` semantics |
| Jump/sprint/sneak multipliers | ✅ | incl. sprint-jump boost |
| Step height 0.6 (slabs/stairs) | ❌ | needs partial blocks |
| Fall damage, water/ladder/swim movement | ❌ | on ground friction + creative flight only |
| Entity base (mobs, AI, spawning) | ❌ | |

## Gameplay systems

| System | Status | Notes |
|---|---|---|
| Item registry (411 items, ids/max-stack) | ✅ | dumped from the jar (`src/item/vanilla_items.rs`), block items share block ids |
| ItemStacks (id/meta/count) | ✅ | `crafting::ItemStack` |
| Crafting (432 shaped+shapeless recipes) | ✅ | dumped from the jar; vanilla matching (offsets, mirror, wildcard meta, outside-cells-empty, first-match order) |
| Differential crafting corpus | ✅ | 22 grids with answers from the real jar (`study/crafting_vectors.csv`) |
| Furnace smelting (67 recipes + xp) | ✅ | dumped from the jar; wildcard-meta inputs |
| Special recipes (dyes, fireworks, map clone, tipped arrow) | ❌ | 11 skipped in the dump; need custom match logic |
| Inventory UI & stacks in world | ❌ | registry/data layer done first |
| Block interaction (break times, tools, drops) | 🔶 | hardness dumped; loot tables are JSON in the jar (extractable) |
| Hunger, health, damage | ❌ | |
| Redstone (dust, torches, repeaters, comparators, pistons) | ❌ | update-order-sensitive; hardest subsystem |
| Chests/containers/hoppers | ❌ | |
| Game rules & commands | ❌ | |

## Platform

| System | Status | Notes |
|---|---|---|
| Fixed 20 TPS tick loop | ✅ | accumulator with catch-up cap |
| Save format (Anvil regions, NBT) | ❌ | |
| 1.12.2 network protocol | ❌ | ids/state layout already wire-shaped |
| Rendering (GPU backend, chunk meshes) | ❌ | console + Android raycast clients exist behind the trait |
| Android client | ✅ | JNI + raycast view; built by CI and locally |

## Method going forward (per subsystem)

1. Read the system in `study/sources/` (decompiled, MCP-renamed 1.12.2).
2. Extract data the way the block table was extracted — run the jar, dump
   registries (items, recipes via `CraftingManager`, potions, enchantments).
3. Port behavior to Rust with tests pinning vanilla constants/cases
   (differential style where possible: same inputs → same outputs).
4. Keep the whole workspace compiling and green every step.
