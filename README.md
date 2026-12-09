# OpenStrike

Open-source tactical multiplayer shooter that reproduces the feel of CS:GO with
graphics between CS 1.6 and CS:Source. Built to run on 2010 hardware (GeForce
310M, 16 shaders, 512 MB VRAM, i3-330M, 4 GB RAM) with no install, no account
and no telemetry.

- **Language:** Rust (the old C99 implementation is frozen in `legacy-c/`)
- **Renderer:** OpenGL 2.1 (GLSL 1.20), one static VBO, no VAOs
- **Window / input / audio / text:** SDL2 (+ SDL2_mixer, SDL2_ttf)
- **Physics:** fixed 64 Hz, own `pmove` port with CS:GO constants
- **Licence:** GPL v3
- **Assets:** our own — no Valve content

## Requirements

- Windows 7 SP1 x64 or newer, or Linux x64
- A GPU/driver with OpenGL 2.1 (the target is a GeForce 310M)
- SDL2, SDL2_mixer, SDL2_ttf at run time: on Windows the four DLLs ship next to
  the executable, on Linux install the distribution packages

Nothing else: no runtime, no installer, no network service.

## Run

The game loads its assets with paths relative to the working directory, so start
it from the folder that contains `assets/`:

```bash
cd openstrike
./openstrike.exe        # Windows
./openstrike            # Linux
```

Command-line flags:

| Flag | What it does |
|---|---|
| `--version` | Prints the game version, the commit and the pinned toolchain, then exits without touching SDL |
| `--selftest` | Runs 640 ticks of the real loop headless (no window, no GL), checks that holding SPACE jumps exactly once and prints the time per tick, then exits |
| `--bench` | Headless timing of the CPU loop (10,000 ticks, 3,840 frames), the instrument of the Rust-vs-C measurement (`H-13`) |

`--version` is used by the Wine gate in CI and `--selftest` by the `wine-smoke`
job.

## Controls

| Input | Action |
|---|---|
| `W` `A` `S` `D` | Move |
| Mouse | Look (relative mode, ±89° pitch) |
| `SPACE` | Jump — the key is an **edge**: holding it does not auto-jump (bhop nerf) |
| `LCTRL` | Crouch (smooth 8-tick transition, blocked under a low ceiling) |
| `LSHIFT` | Walk (130 u/s instead of 250) |
| `ESC`, window close | Quit |

## Logs

The Windows release has no console, so the game writes `openstrike.log` next to
the executable. The file is truncated at every start and its first line is the
version banner. A panic also writes `crash.txt` with the thread, the location
and the message. Neither write is required to play: a read-only folder only
costs the log.

Audio is optional by design: a missing device, a busy device or an unknown
driver logs one warning and the game keeps running without sound.

## Build

**There is no local toolchain requirement.** GitHub Actions is the only build
authority: formatting, clippy, unit tests on Linux and Windows, Miri,
`cargo-deny`, the fuzz smoke run, the headless GL smoke test under Xvfb + Mesa,
the Windows 7 cross build (with the import-table gate), the Wine smoke test and
the legacy C build.

```bash
# trigger the pipeline if a push did not
gh workflow run ci.yml -R Anastasimandro/Openstrike --ref main

# follow it
gh run list -R Anastasimandro/Openstrike --limit 5
```

After a green run, `scripts/download_build.sh ci.yml` downloads the Windows
artifact into `C:\Users\A\Proyectos\openstrike-juego\v<game-version>_<date>_run-<id>\`
with a `BUILD.json` manifest (`10_VERSIONES.md` §8).

Everything a contributor needs to know about the code is in the guide
(`docs/guide/` in this repository, or the `PLAN_MAESTRO_ECC` folder).

## Windows 7

Windows 7 SP1 x64 is a supported target, not a leftover. The pipeline
cross-builds for `x86_64-win7-windows-gnu` with `-Zbuild-std`, fails the build
if the executable or any shipped DLL imports an API that Windows 7 lacks
(`scripts/check_win7_imports.sh`), and runs the binary under Wine. The manual
checklist on a real machine or VM is task `W7-1`.

## Status

| System | State |
|---|---|
| Window, 64 Hz loop, accumulator and input (`M-9`) | ✅ |
| Renderer: GL 2.1, static VBO, PNG textures, 9 draw calls (`M-7`) | ✅ |
| Physics `pmove`: step-up, ramps, crouch, bhop window, coyote time (`M-6`) | ✅ |
| Collision queries and integrated broadphase (`M-5`) | ✅ |
| Map JSON: geometry, zones, spawns, waypoints and A* (`M-4`) | ✅ |
| Audio with non-fatal initialisation (`M-8`) | ✅ |
| Positional audio, per-surface footsteps (`6b`) | ✅ |
| TTF text and 2D shapes, one draw call per shape batch (`7a-1`, `7a-2`) | ✅ |
| CS:GO-style HUD: large health, armour and magazine figures on flat panels with progress lines, bullet icon, money and weapon rows, round-phase pill, outlined dynamic crosshair, low-health/ammo warning, damage flash (`7b`) | ✅ (weapon, health and round data are stubs until `8*`/`10*`) |
| Radar, kill feed, scoreboard, weapons, grenades, rounds, economy, menus | planned (phase 2, next unit `7c-1`) |
| Multiplayer (ENet host/client, prediction), bots, the five maps | planned (phases 3–4) |

The Rust loop takes about 0.41× the CPU time of the frozen C reference
(measured on the target i3-330M, `H-13`). Windows 7 on a real machine (`W7-1`) is
still unverified.

## Licence

GPL v3 or later. See the header of every source file.
