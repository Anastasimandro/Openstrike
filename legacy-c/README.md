# legacy-c/ — Frozen C Reference Implementation

> **This directory is a frozen reference. Read, never extend.**

Contains the complete C99 implementation of OpenStrike as it existed before the Rust migration (task `M-0`). It is preserved to:

1. **Prove parity** — the Rust port (`M-1`…`M-9`) must match the C behaviour bit-for-bit.
2. **Generate golden traces** — `golden_dump` produces deterministic JSON traces (math, map, A*, collision, physics) that the Rust tests assert against.
3. **Stay buildable** — `legacy-c.yml` CI job compiles and runs the C code on every push.

---

## Structure

```
legacy-c/
├── src/              # All game systems (renderer, physics, map, audio, main)
├── tests/            # physics_test.c (headless physics regression) + golden_dump.c
├── csrc/             # stb_image.c/h (vendored)
├── cmake/            # mingw-w64.cmake toolchain
├── CMakeLists.txt    # Builds: openstrike, physics_test, golden_dump
└── README.md         # This file
```

---

## Building

### Linux (SDL2 from system packages)

```bash
cd legacy-c
cmake -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build
./build/openstrike              # Full game (needs display)
./build/physics_test            # Headless physics regression
./build/golden_dump             # Generates golden/ traces
```

### Windows cross-compile (mingw-w64)

```bash
cd legacy-c
cmake -B build-win -DCMAKE_TOOLCHAIN_FILE=cmake/mingw-w64.cmake -DCMAKE_BUILD_TYPE=Release
cmake --build build-win
# Copy DLLs from ../deps/windows/... to build-win/ and run build-win/openstrike.exe
```

### SV_STEPSIZE override

The step height is a compile-time constant (default `32.0f`, matches current C code).
To generate traces for the `06_REFERENCIA_GAME.md` value (`18.0f`):

```bash
cmake -B build18 -DCMAKE_BUILD_TYPE=Release -DSV_STEPSIZE=18
cmake --build build18 --target golden_dump
./build18/golden_dump
```

---

## Golden Traces

`golden_dump` writes JSON files to the repo root `golden/`:

| File | Contents |
|------|----------|
| `math.json` | `perspective`, `look_at`, `fps_view`, `normalize`, `cross` with fixed inputs |
| `map_sala_prueba.json` | Counts, bounds, spawns, zones, waypoint adjacency |
| `astar.json` | Path for **every ordered pair** of the 9 waypoints |
| `collision.json` | Floor grid hits, wall-block results, step-up results |
| `physics_step18/*.json` | Per-tick `pos, vel, on_ground, crouched, crouch_height, ticks_on_ground, coyote, jump_buffer` for each scripted case |
| `physics_step32/*.json` | Same cases, compiled with `SV_STEPSIZE=32` |

All floats printed with `%.9g` (round-trip exact for `f32`). Built with `-O0`, no `-ffast-math`.

The CI job `golden-check` regenerates both step-size sets and verifies **two consecutive generations are byte-identical**.

---

## Physics Test Cases (mirrored in `golden_dump`)

Each case runs 256–512 ticks at 64 Hz:

1. Straight into east wall
2. Diagonal into corner
3. Grazing a wall
4. Walking up the ramp and down
5. Stepping onto a 16 u box
6. Stepping onto a 32 u box (only with `SV_STEPSIZE=32`)
7. Bhop chain of 8 jumps
8. Coyote jump
9. Jump buffer on landing
10. Jump cut
11. Crouch transition (stand → crouch → stand)
12. Crouch under low ceiling (stand-up blocked)
13. Crouched walk into wall
14. Crouched step-up

---

## CI

`.github/workflows/legacy-c.yml` runs on every push:

- `version-check` — validates `VERSION`/`CHANGELOG.md`/`GUIDE_VERSION`
- `linux` — builds `openstrike`, `physics_test`, uploads artifact
- `windows` — cross-builds Windows exe, uploads artifact
- `golden-check` — builds `golden_dump` for both step sizes, runs twice, compares hashes

---

## Rules

- **Do not modify** any `.c`/`.h` files in `legacy-c/`. Fixes belong in the Rust port.
- **Do not add** new features here.
- The only permitted change to C behaviour is the compile-time `SV_STEPSIZE` override (guard in `collision.h`).
- `deps/windows/` and `assets/` remain at the repo root and are shared with the Rust build.