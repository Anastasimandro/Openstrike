# 7a-2 — 2D shapes

## 1. Identification

- ID: `7a-2` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/7a-2_formas_2d.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Provide reusable 2D primitives (solid rectangle, border, line and bar) for the HUD and menus, with an orthographic projection and without affecting the 3D render.

## 3. Context and initial state

- `7a-1` left text and the orthographic projection. There are no 2D drawing primitives; the HUD will need panels, bars and backgrounds.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\07_HUD_MENUS_AJUSTES.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\text.rs`

## 5. Dependencies

- `7a-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `Draw2d::rect(x, y, w, h, color)`, `border(x, y, w, h, thickness, color)`, `line(x1, y1, x2, y2, thickness, color)`, `bar(x, y, w, h, fraction, bg, fill)`.
- Orthographic projection in pixels, independent of the internal resolution (uniform scale or logical pixels).
- One small dynamic VBO or immediate drawing with a fixed vertex buffer; no allocation per frame; shapes batched into one buffer.
- Restore the GL state after drawing.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\draw2d.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\gl.rs`

## 8. Out of scope

- The full HUD (`7b`), menus (`12b`).
- New shaders or advanced effects; vector graphics, curves or icons.

## 9. Implementation plan

1. Read the orthographic path of `7a-1`.
2. Implement a fixed-capacity vertex batch and the four primitives.
3. Test at 1280×720 and 1024×768.

## 10. Acceptance criteria

- [ ] Rectangle, border, line and bar render correctly.
- [ ] The bar respects fractions 0, 0.5 and 1 (pure-function test of the geometry).
- [ ] The UI aligns identically at 1280×720 and 1024×768.
- [ ] No allocations per frame; the 3D state is restored and the map is still visible.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Geometry unit tests (no GL); `gl-smoke` pixel checks; no-alloc steady-state frames.

## 12. Risks and findings

- The aspect ratio may distort; use uniform scale or logical pixels.
- Do not abuse draw calls: batch into one buffer.
- Watch the blending order (text over panels).

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/07_HUD_MENUS_AJUSTES.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

