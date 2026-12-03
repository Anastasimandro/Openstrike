# 12a — 3D menu scene

## 1. Identification

- ID: `12a` · Phase 2 · Status: ⬜ pending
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

- [ ] The menu shows a 3D scene in smooth motion.
- [ ] The scene does not load the complete game map.
- [ ] The transition to Game and back works.
- [ ] No allocations per frame.
- [ ] GL 2.1/GLSL 1.20 only, no VAOs/UBOs.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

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

