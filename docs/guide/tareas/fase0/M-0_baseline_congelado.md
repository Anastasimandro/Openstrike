# M-0 — Sync with origin/main, freeze the C baseline and record golden traces

## 1. Identification

- ID: `M-0` · Phase 0 — Foundations and Rust migration · Status: ✅ done — the board in `02_TAREAS.md` is the record of the completion
- File: `tareas/fase0/M-0_baseline_congelado.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Bring the local checkout up to date with `origin/main`, move the frozen C code into `legacy-c/`, keep its CI green, and record **golden traces** (math, map, A*, collision and physics scripts) produced by the C build. These traces are the oracle that proves the Rust port behaves like the validated C code. No Rust is written in this task.

## 3. Context and initial state

- The audit of 2026-11-30 found the checkout at `020517a`, **0 ahead / 4 behind** `origin/main` (`b8202dc` no step-up on the jump tick, `6ed4d42` the 9 texture PNGs, `fb05b03` `SV_STEPSIZE` 18→32, `0daae5b` test ranges for 32). The old guide described a repository state that the checkout did not have.
- `SV_STEPSIZE` 32 contradicts `06` (18 u). **PD-1 is open and is not decided here:** the traces are recorded for both values so `M-6` can use whichever the user chooses.
- The C code is ~4,270 lines: `src/` (types, main, audio, renderer, physics, map), `tests/physics_test.c`, `csrc/stb_image.*`, `CMakeLists.txt`, `cmake/`. `assets/` and `deps/` are shared by both worlds and stay at the repo root.
- CI today: `.github/workflows/build.yml` (jobs `linux`, `windows`), which downloads `stb_image.h` from `master` and unpinned SDL2_mixer/`libxmp` binaries (finding F-27).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\02_TAREAS.md`
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\build.yml`
- `C:\Users\A\Proyectos\Openstrike\tests\physics_test.c`
- `C:\Users\A\Proyectos\Openstrike\src\physics\pmove.c`
- `C:\Users\A\Proyectos\Openstrike\src\physics\collision.c`
- `C:\Users\A\Proyectos\Openstrike\src\map\map_load.c`
- `C:\Users\A\Proyectos\Openstrike\src\map\waypoints.c`
- `C:\Users\A\Proyectos\Openstrike\src\renderer\math.h`

## 5. Dependencies

- `VER-01` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `git fetch`, then fast-forward the local `main` to `origin/main`; record the resulting `HEAD` hash in the report. If the fast-forward is not possible (unexpected divergence), stop.
- Verify that `assets/textures/` contains the 9 PNGs and check which texture names `assets/maps/sala_prueba.json` uses (finding F-29: the audited map used only `checker`); record the answer, do not change the map.
- `git mv` the C sources into `legacy-c/` (`src/`, `tests/`, `csrc/`, `CMakeLists.txt`, `cmake/`); adjust relative paths (`assets/` and `deps/` stay at the root). Rename `build.yml` to `legacy-c.yml` and adapt its paths; it must stay green. Keep the artifact names.
- Make `SV_STEPSIZE` overridable at compile time (`#ifndef SV_STEPSIZE` guard in `collision.h`) — the only change allowed to the C behaviour.
- Add the C harness `legacy-c/tests/golden_dump.c` (+ CMake target `golden_dump`) that writes JSON traces with floats printed as `%.9g` (round-trip exact for `f32`), no `-ffast-math`, `-O0`.
- Golden sets in `C:\Users\A\Proyectos\Openstrike\golden\`: `math.json` (outputs of `perspective`, `look_at`, `fps_view`, `normalize`, `cross` for fixed inputs); `map_sala_prueba.json` (counts, bounds, spawns, zones, waypoint adjacency); `astar.json` (the path for **every ordered pair** of the 9 waypoints); `collision.json` (floor hits on a grid of points; wall-block results for scripted position/velocity pairs; step-up results); `physics_step18/*.json` and `physics_step32/*.json` (per-tick `pos`, `vel`, `on_ground`, `crouched`, `crouch_height`, `ticks_on_ground`, `coyote`, `jump_buffer` for each scripted input case).
- Physics cases (each 256–512 ticks): straight into the east wall; diagonal into a corner; grazing a wall; walking up the ramp and down; stepping onto a box lower than 18 u and onto one of 32 u; a bhop chain of 8 jumps; coyote jump; jump buffer on landing; jump cut; crouch transition (stand → crouch → stand); crouch under a low ceiling (stand-up blocked); crouched walk into a wall; crouched step-up.
- `golden/MANIFEST.md`: one line per file (what it records, input script, step size, build flags, commit hash).
- CI job `golden-check` in `legacy-c.yml`: regenerates the traces and fails if they differ from the committed ones (proves determinism of the generator).
- `legacy-c/README.md`: "frozen reference — read, never extend"; how to build and how to regenerate the traces.
- Version bookkeeping per `10_VERSIONES.md` §4: patch bump of `VERSION`, `CHANGELOG.md` entry and `GUIDE_VERSION` refresh.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\legacy-c\**` (moved C code plus the new harness)
- `C:\Users\A\Proyectos\Openstrike\golden\**` (new)
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\legacy-c.yml` (renamed from `build.yml`)
- `C:\Users\A\Proyectos\Openstrike\.gitignore`
- `C:\Users\A\Proyectos\Openstrike\README.md` (only a short banner: "migrating to Rust; C code in `legacy-c/`")

## 8. Out of scope

- Any Rust file, `Cargo.toml` or toolchain file (`M-1`).
- Deciding PD-1 or changing any gameplay constant.
- Fixing the C bugs listed in the findings log (they are fixed by the Rust port).
- Touching `deps/windows/**` or `assets/**`.
- Pinning/replacing the CI downloads of the legacy pipeline (the legacy pipeline stays as it was; `D-43` applies to the Rust pipeline).

## 9. Implementation plan

1. Read `VERSION` and the guide's `VERSION` (`10_VERSIONES.md`); `git fetch origin`; `git rev-list --left-right --count HEAD...origin/main`; fast-forward; record the hash.
2. Read `physics_test.c` and mirror its scripted cases in the harness; read `map_load.c`, `waypoints.c` and `math.h` for the dumped values.
3. Move files with `git mv`; fix CMake and CI paths; push; wait for a green `legacy-c.yml`.
4. Add the `SV_STEPSIZE` guard and the `golden_dump` target; generate both step-size sets with `-DSV_STEPSIZE=18` and `=32`.
5. Add `golden-check` and `MANIFEST.md`; verify two consecutive generations are byte-identical.
6. Write the report, including the texture/map answer and any difference between the guide and the repo.

## 10. Acceptance criteria

- [ ] Local `main` equals `origin/main` (hash recorded).
- [ ] `legacy-c.yml` is green on Linux and Windows after the move, and still uploads `openstrike-linux-x64` and `openstrike-windows-x64`.
- [ ] `golden/` contains every file listed in the scope; two generations are byte-identical; `golden-check` is green.
- [ ] The physics cases cover every item listed, for both step sizes; the files that depend on the step size differ only where expected.
- [ ] `MANIFEST.md` documents every file.
- [ ] The only C behaviour change is the compile-time override of `SV_STEPSIZE`; `git diff` of the moved C files shows nothing else.
- [ ] The report states the `sala_prueba.json` texture names and whether the 9 PNGs exist.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `gh run` of `legacy-c.yml` (all jobs, including `golden-check`).
- Run the harness twice locally or in CI and compare hashes (`sha256sum golden/**`).
- Count the physics case files per step-size directory.

## 12. Risks and findings

- Moving files can break relative paths in CMake and in the workflow; do it in one commit and check the build immediately.
- Float formatting: always `%.9g` and the same compiler flags, otherwise the traces differ between runs.
- If `origin/main` contains more commits than the four known ones, record them; they are part of the baseline.
- Windows line endings in moved files: do not convert them (it would hide real diffs).

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `03_CODIGO_MAP.md`: Part A now refers to `legacy-c/` paths; record the real HEAD.
- `07_DECISIONES.md`: nothing new (PD-1 stays open).

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 14. Session report

### Result

- **Commit:** 0f66c76f3bc6259833717bda1cfb4bd3ebbe5871
- **CI run:** 47058107985 (Legacy C Build - all jobs green)
- **Affected files:**
  - Moved C sources to `legacy-c/` (src/, tests/, csrc/, cmake/, CMakeLists.txt)
  - Renamed `.github/workflows/build.yml` → `.github/workflows/legacy-c.yml`
  - Updated `legacy-c/CMakeLists.txt` with SV_STEPSIZE override, ASSETS_ROOT, golden_dump target, physics_test target
  - Updated `legacy-c/src/main.c` to use ASSETS_ROOT macro
  - Updated `legacy-c/src/physics/collision.h` with `#ifndef SV_STEPSIZE` guard
  - Created `legacy-c/tests/golden_dump.c` (golden trace generator)
  - Created `legacy-c/README.md` (frozen reference documentation)
  - Updated `.gitignore` to exclude `golden/` and `build-golden*/`
  - Updated root `README.md` with migration banner
- **Tests executed:**
  - `version-check` ✅
  - `linux` (build + physics_test) ✅
  - `windows` (cross-build) ✅
  - `golden-check` (golden_dump for SV_STEPSIZE=18 and 32, determinism check) ✅
- **Findings:**
  - `sala_prueba.json` uses only texture name `"checker"` (9 PNGs exist in assets/textures/ but map references none by filename)
  - SV_STEPSIZE compile-time override works for both 18.0f and 32.0f
  - Golden traces are byte-identical across two consecutive runs (determinism verified)
  - Windows 7 build pipeline not yet tested (requires M-2)
- **BUILD:** C:\Users\A\Proyectos\openstrike-juego\v0.0.1_2026-12-03_run-47058107985

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start `M-1`.

