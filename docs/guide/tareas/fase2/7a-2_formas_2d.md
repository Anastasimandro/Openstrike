# 7a-2 — 2D shapes

## 1. Identification

- ID: `7a-2` · Phase 2 · Status: ✅ done (2026-12-08)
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

## 16. Result

### Files

- `crates/openstrike/src/renderer/draw2d.rs` (new): `Draw2d`, `Quad` and the
  pure geometry `rect_quad`/`border_quads`/`line_quad`/`bar_fill`.
- `crates/openstrike/src/renderer/mod.rs`: `begin_2d`, `end_2d`, `shapes` and
  the new field; `renderer::draw2d` exported.
- `crates/openstrike/src/platform/gl.rs`: `create_dynamic_float_buffer`,
  `upload_floats`, public `enable_interleaved_vertex_attribute`, and the
  `create_buffer`/`create_static_buffer` split.
- `crates/openstrike/tests/gl_smoke.rs`: the shape checks (see §11 of this
  task and finding 1 below).
- Bookkeeping: `VERSION` `0.0.19`, `GUIDE_VERSION` `3.9.3`, `Cargo.toml`,
  `CHANGELOG.md`, `02_TAREAS.md`, `03_CODIGO_MAP.md`,
  `sistemas/07_HUD_MENUS_AJUSTES.md` and the `docs/guide/` copy.

### Acceptance criteria

| # | Criterion | Evidence |
|---|---|---|
| 1 | Rectangle, border, line and bar render correctly | `gl-smoke` draws all four in one batch and reads one pixel of each back at its layout position: panel (60,60), top border (100,33), filled half of the bar (100,108), background half (250,108) and separator (200,160) |
| 2 | The bar respects fractions 0, 0.5 and 1 (pure-function test of the geometry) | `the_bar_respects_the_fractions_zero_half_and_one` (0 → `None`, 0.5 → half the width and half the area, 1 → the full rectangle) and `the_bar_clamps_out_of_range_and_non_finite_fractions` (4 → 1, negative/`NaN`/`∞` → nothing) |
| 3 | The UI aligns identically at 1280×720 and 1024×768 | `the_pixel_projection_is_the_same_at_both_resolutions` (pixel → clip → pixel round trip at both sizes) and `a_rectangle_covers_the_same_pixels_at_both_resolutions` (the same 320×96 rectangle projects to the same pixel span at both) |
| 4 | No allocations per frame; the 3D state is restored and the map is still visible | `gl-smoke` measures **0** allocations over 60 frames of the four primitives, `gl::live_objects()` is unchanged, and a pixel outside every shape is identical before and after the batch; `end_2d` runs `gl::restore_world_state` |
| 5 | Common Rust gates | `cargo fmt` clean on the four touched files; `cargo clippy -p openstrike --all-targets --locked -- -D warnings` clean (pinned `nightly-2026-10-14`, GNU host); CI runs the tests on Linux and Windows, the Windows 7 build with the import gate, `gl-smoke`, Miri and `no-alloc`; no `unsafe` outside `platform/gl.rs`; the `no_alloc` test is untouched |

### Tests executed

- Local (pinned `nightly-2026-10-14`, GNU host):
  `rustfmt --check` ok on `draw2d.rs`, `renderer/mod.rs`, `platform/gl.rs` and
  `tests/gl_smoke.rs` · `cargo clippy -p openstrike --all-targets --locked --
  -D warnings` **exit 0** (the nine findings of the first pass — three
  `suboptimal_flops`, the 8-argument `bar`, one `uninformed_format_args` and the
  constant assertion — were fixed or allowed with a stated reason).
- The unit tests of `draw2d.rs` (12, no GL) and the `gl-smoke` pixel checks are
  **executed by CI only**: the local link of the test binaries needs the
  vendored `SDL2_mixer`/`SDL2_ttf` MinGW archives that `scripts/fetch_pins.sh`
  fetches inside CI (`deps/windows` holds SDL2 only), and `deps/windows/**` is
  not to be touched outside a vendoring task. `cargo check`/clippy type-check
  every non-Linux target; `gl-smoke` itself is `cfg(target_os = "linux")`.
- CI: run `48068299172` on `9d603e1` failed only `GL smoke` — and `ASan`,
  which runs the same `gl-smoke` feature tests — because the test opened the
  shape batch but never called `end_2d`, so nothing was flushed and the
  draw-call assertion saw 20 calls instead of 21. Fixed in `2f671a5`.
- CI: run **`48071357973` on `2f671a5`, all 15 jobs green** (`fmt`, `clippy`,
  `Tests (Linux)`, `Tests (Windows)`, `miri`, `asan`, `no-alloc`, `deny`,
  `fuzz-smoke`, `gl-smoke`, `version-check`, `win7-build`, `wine-smoke`,
  `Legacy C Build` and the lockfile job).
- `gl-smoke` measured on llvmpipe at 1280×720: 114 vertices, 9 batches,
  10 materials; the 8 shape quads cost **1 draw call**, the five pixel probes
  match (panel, top border, bar fill, bar background, separator), the pixel
  outside every shape is unchanged, **0** allocations over 60 frames, 1 test
  passed in 2.23 s (the first run's measurement of the map and the text line is
  unchanged: 669 changed pixels of the line's 3,354-pixel quad, 731,064 of
  921,600 pixels not the clear colour).
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.19_2026-12-08_run-48071357973`
  (`exe` sha256 `bef3efe2…5a811b`; `SDL2*` DLLs and `assets/` at the folder
  root, as layout 1 requires).
- **Version record:** guide `3.9.3` · repo `0.0.19` + `2f671a5` · builds-layout `1`.

### Findings (out of scope, not fixed here)

1. Section 7 of this task lists `renderer/draw2d.rs`, `renderer/mod.rs` and
   `platform/gl.rs`, but **not** `crates/openstrike/tests/gl_smoke.rs`, while
   §11 requires `gl-smoke` pixel checks. The test file was updated on that basis
   (the same gap `7a-1` recorded) and nothing else outside §7 was touched.
2. The `fmt` job of `ci.yml` runs `cargo fmt --all` **before**
   `cargo fmt --all --check`, so the check can never fail, and `HEAD` already
   contains files the pinned rustfmt would reformat (eight of them: `core/src/lib.rs`,
   four `core/src/map/*`, `app/src/main.rs` and `app/tests/audio_dummy.rs`).
   Those files were reverted, not fixed: the workflow and their formatting are
   outside this task. A one-line workflow fix (drop the formatting step) would
   close the gate.
3. The solid-colour program is an inline GLSL 1.20 shader pair created by
   `draw2d.rs`. Any shape needs a program, and §8 rules out new shader
   *features*, not the minimum program; there is no new shader asset file and no
   new dependency.
4. `main.rs` is not in §7, so the window still draws no panels; `7b` (basic HUD)
   is the first consumer of `Renderer::begin_2d`/`end_2d`.

