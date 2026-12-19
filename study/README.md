# Vanilla study lab

This directory is how `minecraft-rs` stays **authoritative**: game data and
behavior come from the real Minecraft 1.12.2 jar, downloaded from Mojang's
own servers, and everything generated from it lands in checked-in, reviewable
files. Nothing Mojang-owned (jars, decompiled sources, assets) is committed.

## Layout

| Path | Committed? | What it is |
|------|-----------|------------|
| `vanilla/` | no (gitignored) | official `client.jar` + `server.jar` (SHA1-verified against Mojang's version manifest), MCP 1.12.2 mappings, Vineflower |
| `vanilla/1.12.2.json` | no | Mojang's version descriptor with the jar URLs + SHA1s |
| `game/`, `libs/` | no | extracted unsigned classes + runtime libs for running dumps |
| `DumpBlocks.java` | yes | reflection dump: runs the real `Bootstrap.register()` and reads the block registry |
| `blocks_1.12.2.csv` | yes | the dump output: id, name, hardness, resistance, light opacity, light value, material-solidity for all 254 registered blocks |
| `gen_blocks.sh` | yes | turns the CSV into `src/block/vanilla_blocks.rs` |
| `DumpItems.java` | yes | dumps the item registry (411), furnace smelting (67 + xp) and crafting recipes (432 shaped/shapeless, with exact ingredient cells) |
| `items/smelting/recipes_1.12.2.csv` | yes | those dump outputs |
| `DifferentialCrafting.java` | yes | builds real `InventoryCrafting` grids and runs vanilla's `CraftingManager.findMatchingRecipe` — used to capture expected crafting outputs |
| `crafting_vectors.csv` | yes | 22 differential crafting cases with answers captured from the real jar; the Rust test replays them |
| `gen_items.sh` | yes | generates `src/item/vanilla_items.rs` + copies recipe CSVs into `src/crafting/` |
| `horizon/` | no | reference clone of Horizon (MIT, Minecraft 26.3 in Rust) — methodology source, not code to port |
| `sources/` | no | Vineflower output (decompiled vanilla, MCP-renamed) for reading |

## Reproducing the dump

```sh
# 1. jars (already verified): study/vanilla/{client,server}.jar
# 2. unsigned classpath
unzip -oq vanilla/client.jar -x 'META-INF/*' -d game
# 3. runtime libs (from vanilla/1.12.2.json "libraries")
#    game needs at least: log4j-api/core, guava, fastutil, gson, commons-lang3,
#    netty-all, authlib, icu4j, httpclient/core, jopt-simple, commons-compress
# 4. dump + generate
javac -cp game DumpBlocks.java
java -cp "game:libs/*:." DumpBlocks blocks_1.12.2.csv
./gen_blocks.sh
```

The dump uses obfuscated names resolved from `vanilla/srg/joined.srg`
(official MCP 1.12.2 SRG mappings, Forge maven) so it survives without
decompilation: `Bootstrap.register` = `ni/c`, `Block` = `aow`,
`Block.REGISTRY` = `h`, hardness = `q`, resistance = `r` (stored ×3),
lightOpacity = `m`, lightValue = `o`, `getIDForObject` = `a(Object)I`,
`getNameForObject` = `b(Object)`, material (solidity) = `x` +
`Material.blocksMovement` = `c()`.

## Decompiled sources (for study only)

```sh
java -Xmx2g -jar vanilla/vineflower.jar --silent vanilla/server.jar sources/
# then apply MCP renames (fields/methods CSVs) with study/rename.sh
```

Never commit `sources/` — it contains Mojang decompiled code. It exists only
so behavior can be studied locally; the Rust code reimplements behavior, it
does not translate code (the project charter and the MIT-licensed
[Horizon](https://github.com/horizon-rust/horizon) project — Minecraft 26.3 in
Rust, which validated this exact methodology: official jars in, Vineflower +
data dumps out, differential tests against vanilla — follow the same rule).

## Item/recipe dump mapping (obf -> SRG)

Same technique as the block dump: `Item` = `ain` (REGISTRY `g`,
maxStackSize `k`), `ItemStack` = `aip` (item `e`, stackSize `c`,
itemDamage `h`), `CraftingManager` = `aku` (REGISTRY `a`),
`ShapedRecipes` = `akw` (width `a`, height `b`, items `c`, output `d`),
`ShapelessRecipes` = `akx` (output `a`, items `b`), `FurnaceRecipes` = `akp`
(instance `a()`, smeltingList `b`, experienceList `c` — keyed by the OUTPUT
stack), `Ingredient` = `akq` (matchingStacks `b`).

Note: the crafting dump encodes one recipe per line with cells separated by
`;`, multi-accept ingredient variants by `|`, and `w:` marks ingredients
accepting multiple variants. Cell counts are exact (w*h); empty cells are
`""`. The Rust parser must mirror this exactly.
