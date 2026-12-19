# minecraft-rs

A Rust reimplementation of **Minecraft Java Edition 1.12.2** — native, modular,
and accuracy-first. See [PROJECT.md](PROJECT.md) for the charter,
[PARITY.md](PARITY.md) for an honest subsystem-by-subsystem status against
vanilla, and [ARCHITECTURE.md](ARCHITECTURE.md) for design decisions.

The block registry (254 blocks: ids, hardness, resistance, light, solidity)
is generated from the real 1.12.2 jar — Mojang's official download, dumped by
running the game's own registration code ([study/README.md](study/README.md)).

## Status

Phase 1 (simulation foundation) is implemented and tested:

- 1.12.2-accurate player physics: per-tick order (`moveRelative` → `move` →
  friction → gravity), axis-ordered (Y→X→Z) collision resolution, walking
  equilibrium 4.317 m/s verified against the closed-form vanilla math.
- Block registry with real 1.12.2 ids (stone=1, …, wool=35, torch=50) and
  packed id+meta block states.
- Chunks (16×256×16 sections), seeded Perlin terrain with sea level 62,
  collision queries, and a headless 20 TPS tick loop.
- Renderer abstraction with a development console backend.

## Android client

`client-android/` is a native Android app (minSdk 26) that embeds the Rust
simulation through a JNI bridge (`client-android/rust-jni/`) and renders a
first-person wall-column raycast view with touch controls: left-thumb
joystick, drag to look, on-screen jump / break / place buttons.

**Build in GitHub Actions:** the `Android` workflow (`.github/workflows/client-android.yml`)
cross-compiles the native lib for arm64, armv7 and x86_64 with the NDK and
uploads the APK as a build artifact on every push.

**Build locally in Termux (on-device):**

```sh
pkg install rust openjdk-21 aapt2 aapt d8 apksigner
./client-android/build-apk.sh            # -> client-android/out/minecraft-rs.apk
termux-open client-android/out/minecraft-rs.apk   # open in the installer
```

**Build locally on a desktop:** needs JDK 17+, Rust, and an Android SDK
(`ANDROID_HOME`) with NDK 26 — the same `./client-android/build-apk.sh` handles
both environments (it detects Termux vs. SDK and picks the right tools).

The APK is signed with the committed `client-android/debug.keystore`
(standard debug credentials) so local and CI builds are upgrade-compatible.

## Build & run (desktop simulation demo)

Requires Rust 1.63+ (edition 2021; enforced by the [MSRV CI job](.github/workflows/ci.yml)).
No external dependencies.

```sh
cargo run            # headless demo: generate a world, walk the player, render
cargo test           # 36 tests covering math, blocks, worldgen, physics
```

Optional seed argument:

```sh
cargo run -- 1122
```

## Layout

```
src/               headless simulation library + demo binary
  math/            vectors, block positions, AABBs
  registry/        integer-id registries (1.12.2 style)
  block/           block definitions + packed states
  world/           chunks, world container, terrain generation
  entity/          base entity + player
  physics/         1.12.2 movement and collision
  render/          Renderer trait + console backend
  tick/            fixed 20 TPS scheduler
client-android/    Android client (APK)
  rust-jni/        JNI bridge crate (libminecraft_jni.so)
  java/            MainActivity, GameView, SimLib
  build-apk.sh     unified Termux/CI APK build script
```

## License

Apache-2.0. Game assets from Mojang are not included and must never be
committed to this repository (see ARCHITECTURE.md → Licensing).
