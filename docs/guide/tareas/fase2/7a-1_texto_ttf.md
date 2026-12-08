# 7a-1 — TTF text

## 1. Identification

- ID: `7a-1` · Phase 2 · Status: ✅ done (2026-12-08)
- File: `tareas/fase2/7a-1_texto_ttf.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Load a TTF font with SDL2_ttf, render text to a GL texture and draw it on a 2D quad with an orthographic projection, caching what does not change and restoring the OpenGL state.

## 3. Context and initial state

- There is no text module and SDL2_ttf is not integrated. The renderer is 3D with GL 2.1/GLSL 1.20. There is no HUD yet.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\07_HUD_MENUS_AJUSTES.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\mod.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\gl.rs`

## 5. Dependencies

- `M-7` ✅ (Rust port of the legacy `2`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Initialise SDL2_ttf (the `ttf` feature of the `sdl2` crate) and load a font from `assets/fonts/`.
- Render a string to a surface and convert it to a GL texture.
- Draw a 2D quad with an orthographic projection; depth test off and correct blending; restore the state by hand (no `glPushAttrib` in the core GL 2.1 path).
- Cache text textures that do not change; measure the text size for HUD alignment.
- A missing font gives a warning and the game continues (text calls become no-ops).
- Free the font and textures on exit.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\text.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\gl.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\Cargo.toml` (feature `ttf` of `sdl2`)
- `C:\Users\A\Proyectos\Openstrike\assets\fonts\` (a font with a GPLv3-compatible licence, credited)
- `C:\Users\A\Proyectos\Openstrike\ci\pins.env`, `C:\Users\A\Proyectos\Openstrike\scripts\fetch_pins.sh` (SDL2_ttf for Windows)

## 8. Out of scope

- The full HUD (`7b`), 2D shapes (`7a-2`), menus (`12b`).
- Bitmap fonts or glyph atlases; 3D text in the world.

## 9. Implementation plan

1. Read the renderer and the GL wrapper; add an orthographic path.
2. Add `Text::new(font)`, `Text::render(&str) -> TextTexture` with a small fixed cache keyed by string.
3. Draw with a quad; restore the GL state.
4. Screenshot-based decision of `GL_NEAREST` vs `GL_LINEAR` for readability.

## 10. Acceptance criteria

- [ ] Readable text appears on screen; it does not flicker or cover the 3D scene incorrectly.
- [ ] Static text is not regenerated every frame (cache hit counter).
- [ ] No TTF or GL texture leaks (object counters).
- [ ] A missing font warns and the game keeps running.
- [ ] SDL2_ttf DLL for Windows comes from a pinned URL with SHA-256 and passes the Windows 7 import gate.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `gl-smoke` renders a text and asserts non-background pixels in its area; cache test with the counting allocator for steady-state frames.

## 12. Risks and findings

- SDL2_ttf may need extra DLLs on Windows (FreeType); list and pin them.
- Choose `GL_NEAREST` or `GL_LINEAR` from a screenshot, not by preference.
- State is saved by hand because `glPushAttrib` is not part of the project's GL path.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/07_HUD_MENUS_AJUSTES.md`: only if behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

---

## Result

**TASK:** `7a-1` — TTF text
**STATUS:** ✅ done (2026-12-08) · repo `0.0.18` (`d899347`) · guide 3.9.2 ·
CI run `48057731926` green

### What was done

- `crates/openstrike/src/renderer/text.rs` (new): `Text` owns the font, the 2D
  program, one static unit-quad VBO and a fixed cache of 32 lines. The
  `SDL2_ttf` context is a `static OnceLock<Sdl2TtfContext>` because
  `Font<'ttf, 'rwops>` borrows it for its whole life: that keeps the font an
  ordinary owned field, avoids a self-referential struct and keeps `unsafe` out
  of the module (`04_REFERENCIA_C99.md` §3).
- `renderer/mod.rs`: `draw_text`, `measure_text`, `text_stats`; `Renderer::new`
  creates the `Text` after the textures. The 2D state is selected around one
  line and the world state is restored by hand (no `glPushAttrib` in GL 2.1).
- `platform/gl.rs`: `create_float_buffer`, `enable_float_vertex_attribute`,
  `disable_vertex_attribute`, `set_float4`, `draw_triangle_strip`,
  `configure_text_state`, `restore_world_state`, `create_text_texture` (the
  private `sampled_texture` takes filter and wrap; `create_texture` keeps its
  `NEAREST`/`REPEAT` contract).
- `assets/fonts/`: `Rajdhani-Regular.ttf` (OFL 1.1), `OFL.txt` and `CREDITS.md`
  with the origin and the SHA-256 `6e1fc228…039b98`. CI never downloads it.
- `tests/gl_smoke.rs`: a line drawn over the test room, with the checks listed
  under "Tests".

### Acceptance criteria

| # | Criterion | Evidence |
|---|---|---|
| 1 | Readable text on screen, no flicker, does not cover the 3D scene wrongly | `gl-smoke` repaints only pixels inside the line's own quad (`changed <= area`) and leaves the map coverage in place; the line is drawn after `draw_frame`, which owns the clear. Readability of the shipped filter is checked on the CI screenshot (`gl-smoke-screenshot`) |
| 2 | Static text is not regenerated every frame | `TextStats`: 11 draws of one line give `misses` 1 and `hits` 10 (asserted in `gl-smoke`) |
| 3 | No TTF or GL texture leak | `gl::live_objects()` unchanged across ten cached draws; one texture for a new line; `Text::drop` deletes every cached texture, the buffer and the program |
| 4 | A missing font warns and the game keeps running | `Text::new` logs one warning, `available()` is false and every call is a no-op; `Renderer::new` only fails on GL |
| 5 | SDL2_ttf for Windows from a pinned URL with SHA-256, import gate green | Already in place from `M-2`: `ci/pins.env` `SDL2_TTF_MINGW_URL` (2.22.0, SHA-256), `scripts/fetch_pins.sh` `extract_sdl2_ttf`, `win7-build` copies `SDL2_ttf.dll` and `check_win7_imports.sh` covers the four DLLs. No change was needed |
| 6 | Common Rust gates | `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean locally on the pinned nightly; `cargo test --workspace --lib` green (33 + 32); no `unsafe` outside `platform/gl.rs`; the `no_alloc` harness untouched |

### Tests executed

- Local (pinned `nightly-2026-10-14`, GNU host, vendored `deps/windows` SDL2):
  `cargo fmt --all --check` ok · `cargo clippy --workspace --all-targets --locked -- -D warnings`
  ok · `cargo test --workspace --lib --locked` → `openstrike` 33 passed,
  `openstrike-core` 32 passed (four of the 33 are the new text unit tests).
- Local pipeline check of the font (throwaway test, deleted before commit):
  `"OpenStrike 0123"` at 20 pt measures 129×26, `blended` + `RGBA32` gives
  pitch 516 and 311 opaque white texels of 3,354 — the channel order of the
  upload is R, G, B, A as the shader expects.
- CI: run `48057731926` on `d899347`, **all 15 jobs green** (`fmt`, `clippy`,
  `test-linux`, `test-windows`, `miri`, `asan`, `no-alloc`, `deny`,
  `fuzz-smoke`, `gl-smoke`, `version-check`, `win7-build`, `wine-smoke`,
  `legacy-c` and the lockfile job).
- `gl-smoke` measured on llvmpipe at 1280×720: 114 vertices, 9 batches,
  10 materials; the text line changed **669** pixels of its **3,354**-pixel quad;
  731,064 of 921,600 pixels are not the clear colour; 1 test passed.
- **Filter decision (`GL_NEAREST` kept):** the job's screenshot artifact
  `gl-smoke-screenshot` shows `OpenStrike 0123` crisp and legible at 1:1, with no
  resampling blur; `GL_LINEAR` would only interpolate a quad that is never scaled,
  so it would soften the glyph edges for nothing.
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.18_2026-12-08_run-48057731926`
  (`SDL2_ttf.dll` and `assets/fonts/` included; `exe` sha256
  `9e6c790d…d7c8bb`).
- **Version record:** guide `3.9.2` · repo `0.0.18` + `d899347` · builds-layout `1`.

### Findings (out of scope, not fixed here)

1. Section 7 of this task lists `renderer/text.rs`, `renderer/mod.rs`,
   `platform/gl.rs`, `Cargo.toml`, `assets/fonts/`, `ci/pins.env` and
   `scripts/fetch_pins.sh`, but **not** `crates/openstrike/tests/gl_smoke.rs`,
   while §11 requires that test to change. The test file was updated on that
   basis and nothing outside §7 plus that file was touched.
2. The `ttf` feature was already enabled on the workspace `sdl2` dependency and
   `SDL2_ttf` was already pinned, fetched and shipped by `M-2`, so `Cargo.toml`,
   `ci/pins.env` and `scripts/fetch_pins.sh` needed no change at all.
3. `main.rs` is not in §7, so the game window still draws no text; the first
   consumer is the HUD (`7b`). `Renderer::draw_text` is the entry point it uses.
4. `TTF_Quit` never runs: the context lives in a `OnceLock` for the process
   lifetime (a `Font` borrows it). Nothing is leaked into the frame path; the
   font, textures, program and buffer are freed in `Text::drop`. A future task
   that needs an explicit shutdown can add one, but GL 2.1 plus SDL2 make the
   library teardown a no-op in practice.

