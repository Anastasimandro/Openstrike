# 14b-2 — MD2 models

## 1. Identification

- ID: `14b-2` · Phase 3 · Status: ⬜ pending
- File: `tareas/fase3/14b-2_modelos_md2.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Load and draw MD2 models for remote players, with basic animations (idle, run, shoot, die), respecting GL 2.1/GLSL 1.20 and the GeForce 310M budget.

## 3. Context and initial state

- `14b-1` leaves remote interpolation. There are no models or animations; the renderer draws only the map geometry.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\01_RENDER_Y_RECURSOS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\mod.rs`

## 5. Dependencies

- `14b-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- An MD2 parser in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` (header, frames, triangles, texture coordinates) — safe code that returns `Err` on any malformed input.
- One model per team (or a colour variant).
- Animations: idle, run, shoot, die.
- Animation selection by speed, the `shooting` flag and `hp`.
- Drawing per model with its own matrix; no VAO/UBO.
- Interpolation between animation frames.
- Measured memory and draw-call limits.
- A placeholder if the asset is missing.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\md2.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\md2.rs` (new), `C:\Users\A\Proyectos\Openstrike\assets\models\**`, `C:\Users\A\Proyectos\Openstrike\fuzz\fuzz_targets\fuzz_md2.rs`

## 8. Out of scope

- Procedural animation or ragdoll.
- Skinning, bones or modern formats.
- First-person weapons.
- Shadows or advanced lighting.
- Bot models (they may share the placeholder).

## 9. Implementation plan

1. Read the MD2 format; write the parser with bounds-checked reads.
2. Add the renderer path and the frame-interpolation.
3. Add the fuzz target and the corrupt-file test.

## 10. Acceptance criteria

- [ ] A valid MD2 loads and is drawn.
- [ ] The four animations are seen and change with the state.
- [ ] A corrupt file does not crash: placeholder.
- [ ] 10 models do not sink the FPS on modern hardware.
- [ ] GL 2.1/GLSL 1.20, no VAOs.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Parser tests with fixtures; fuzz 60 s; `gl-smoke` draws a model.

## 12. Risks and findings

- MD2 uses its own axes and frames: validate the axis and the scale.
- A model with many triangles can exceed the 310M budget.
- Asset licences: record the origin.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/01_RENDER_Y_RECURSOS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

