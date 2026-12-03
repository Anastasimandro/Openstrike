# 7a-1 — TTF text

## 1. Identification

- ID: `7a-1` · Phase 2 · Status: ⬜ pending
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

