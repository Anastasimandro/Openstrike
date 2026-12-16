# 12a — 3D menu scene

## 1. Identification

- ID: `12a` · Phase 2 · Status: ✅ done
- File: `tareas/fase2/12a_menu_escena.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Create a light 3D background scene for the main menu, with an orbital camera and the same renderer, separate from the game map and the simulation.

## 3. Context and initial state

- `M-7` (real textures) and `7a-1` (text) are done. There is no menu or global state machine; the current renderer draws the game map.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\07_HUD_MENUS_AJUSTES.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\01_RENDER_Y_RECURSOS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\mod.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`

## 5. Dependencies

- `M-7` ✅ (Rust port of the legacy `2b`).
- `7a-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A background 3D scene with light geometry (not the full map).
- A slow orbital camera.
- Lighting consistent with the style of the game.
- A global state machine `Menu` ↔ `Game`.
- The menu simulates no physics or network.
- Rendering with the same GL 2.1/GLSL 1.20.
- No per-frame allocations.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\state.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\menu_scene.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`, `C:\Users\A\Proyectos\Openstrike\assets\maps\menu_scene.json` (a light scene in the map format)

## 8. Out of scope

- Buttons and UI (`12b`).
- The multiplayer menu (`12c`).
- Loading the complete game map.
- Cinematics or video; changing the renderer to GL 3+.

## 9. Implementation plan

1. Design a light scene as a small map file reusing the existing loader.
2. Add the global state machine without touching the 64 Hz game loop.
3. Add the orbital camera.

## 10. Acceptance criteria

- [x] The menu shows a 3D scene in smooth motion.
- [x] The scene does not load the complete game map.
- [x] The transition to Game and back works.
- [x] No allocations per frame.
- [x] GL 2.1/GLSL 1.20 only, no VAOs/UBOs.
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `gl-smoke` renders the menu scene; no-alloc steady-state frames; unit test of the state machine transitions.

## 12. Risks and findings

- The global state must not break the 64 Hz game loop.
- Do not reuse the game map as the background if it costs memory/loading time.
- Avoid UI dependencies in this task.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/07_HUD_MENUS_AJUSTES.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

- **Status:** done (repo `0.0.48`, guide `3.10.18`).
- **Files:** `crates/openstrike/src/ui/state.rs` (new), `crates/openstrike/src/ui/menu_scene.rs`
  (new), `assets/maps/menu_scene.json` (new), `crates/openstrike/src/main.rs`,
  `VERSION`, `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`. Required deviations outside §7:
  `crates/openstrike/tests/gl_smoke.rs` (declares the two new binary modules with `#[path]`
  and adds the menu scene render, orbit motion, zero-allocation steady frames and state
  machine transitions required by §11) and `crates/openstrike-core/tests/map_validation.rs`
  (adds `menu_scene.json` to `EMBEDDED_MAPS`, because that test scans `assets/maps/*.json`).
- **What was done:** `AppState` (`Menu` default, `Game`) and `StateEvent` (`StartGame`,
  `ReturnToMenu`) with an `apply` that ignores unrelated or repeated events; `MenuScene`
  with an allocation-free, frame-time orbital camera (6°/s around `(0, 40, 0)`, radius 100,
  height 96, clamped to `MENU_MAX_STEP_S` 0.25 s, wrapped at 360°, looking at the centre
  through `openstrike_core::math`); `assets/maps/menu_scene.json` as a light map in the
  usual format (8 faces, 66 vertices, 8 textures/materials). `main.rs` starts in `Menu`
  loading only the menu scene into the renderer and no simulation; `Enter`/`Space` loads
  the complete game map and `Simulation` (owning `Box<Map>`, `Broadphase`, `PhysPlayer`)
  on the first `Menu -> Game`; `Backspace` drops it and reloads the menu map; transitions
  reset input, look, clock, inventory and HUD, and relative mouse is off in `Menu`.
  `Menu` runs no simulation ticks, advances the orbit from frame time and draws only the
  scene; `Game` keeps the 64 Hz accumulator, ticks, interpolated camera, HUD, settings and
  F3 telemetry/debug panel. No renderer/shader change: same GL 2.1/GLSL 1.20 path, one map
  batch per material, no VAOs or UBOs.
- **Tests:** 2 unit tests in `state.rs` (start in `Menu` and both transitions; unrelated
  events ignored); 2 in `menu_scene.rs` (orbit keeps looking at the centre; bad steps
  clamped and one turn wrapped); `crates/openstrike/tests/gl_smoke.rs` menu block (loads
  and validates `menu_scene.json`, lighter than the test room, batches and draw calls
  within `MENU_SCENE_DRAW_CALL_BUDGET`, 60 steady frames at **0 allocations**, camera
  moves, more than 25 % of pixels are non-clear, state transitions both ways);
  `core/tests/map_validation.rs` runs `menu_scene.json` through load/validate/symmetry/A*.
- **Criteria:**
  - [x] The menu shows a 3D scene in smooth motion — `camera_orbits_and_keeps_looking_at_the_centre` and the `gl_smoke` menu block (nonzero non-clear pixels, moving camera, orbit update).
  - [x] The scene does not load the complete game map — `main.rs` loads only `menu_scene.json` at start-up; `load_simulation(TEST_ROOM)` runs only on `Menu -> Game`; `gl_smoke` asserts the menu scene has fewer faces and vertices than the test room.
  - [x] The transition to Game and back works — `starts_in_menu_and_switches_between_menu_and_game`, `unrelated_events_are_ignored`, `gl_smoke` both ways, wired to `Enter`/`Space` and `Backspace` in `main.rs`.
  - [x] No allocations per frame — `gl_smoke` measures **0** heap allocations over 60 steady menu frames; `MenuScene::update` and `camera` use only stack values.
  - [x] GL 2.1/GLSL 1.20 only, no VAOs/UBOs — no renderer or shader change; the menu uses the existing `Renderer::load_map`/`draw_frame`; GL smoke under Mesa and the Windows 7 build are green.
  - [x] Common Rust gates — CI run `49850107031` green on `2ee1486` (fmt, clippy, tests Linux and Windows, GL smoke, no-alloc, Miri matrix, fuzz smoke, Wine smoke, Windows 7 build with import gate); no `unsafe` in `openstrike-core`; `no_alloc` passes.
- **Findings:** `gl_smoke.rs` and `map_validation.rs` are outside §7 but required by §11 / the embedded map registry; the menu has no buttons or text yet (`12b`), and ESC settings plus F3 telemetry/debug panel are restricted to `Game`; the light menu map stays loaded while in `Game` so returning is immediate.
- **CI / build:** implementation `33ea75d` (`12a: 3D menu scene (0.0.48)`), clippy fix
  `2ee1486`; Rust CI run `49850107031` green; `scripts/download_build.sh ci.yml 49850107031`
  → `BUILD: C:/Users/A/Proyectos/openstrike-juego/v0.0.48_2026-12-16_run-49850107031`.

