# M-7 — Platform glue and renderer: window, GL 2.1 loader, shaders, map draw, PNG textures

## 1. Identification

- ID: `M-7` · Phase 0 — Foundations and Rust migration · Status: ⬜ pending
- File: `tareas/fase0/M-7_plataforma_renderer.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Port the platform layer and the renderer to the app crate: SDL2 window and OpenGL 2.1 context, the GL wrapper (the only `unsafe` in the project besides FFI), shaders, the map draw in material batches, and PNG textures with the `image` crate. A headless GL smoke test in CI proves the renderer produces pixels.

## 3. Context and initial state

- Legacy: `gl.c` (26 hand-loaded function pointers), `renderer.c` (clear → `fps_view` → uniforms → one `DrawArrays` per material batch; fixed projection `perspective(90, 1280/720, 4, 4096)`; `alpha` ignored), `textures.c` (fallback checkerboard 64×64 at index 0, `<name>.png`, RGBA, vertical flip, `GL_NEAREST`, wrap `REPEAT`, max 64 materials, > 512×512 → warning + fallback), shaders `world.vert/.frag` (GLSL 1.20).
- `MapVertex` (32 bytes) is the VBO layout: position 3f, UV 2f, light 3f.
- The 9 PNGs exist after `M-0`; the test map may still reference only `checker` (finding F-29): if so, updating the texture names of `assets/maps/sala_prueba.json` to the PNG names is part of this task (assets are allowed here) because the acceptance criterion needs distinct textures.
- The Windows build links SDL2 dynamically; `M-2` provides the `-L` paths and the pinned DLLs.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\01_RENDER_Y_RECURSOS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\renderer\`
- `C:\Users\A\Proyectos\Openstrike\assets\shaders\`
- `C:\Users\A\Proyectos\Openstrike\assets\textures\`

## 5. Dependencies

- `M-4` ✅.
- `M-2` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Dependencies in `crates/openstrike/Cargo.toml`: `sdl2` (0.38.x), `gl` (0.14.x), `image` (`default-features = false`, `features = ["png"]`); `#![deny(unsafe_code)]` with `#[allow(unsafe_code)]` only on `platform/gl.rs`.
- `platform/window.rs`: SDL init (video + events), GL 2.1 attributes, double buffer, depth 24, window 1280×720, context, `gl::load_with` **after** the context exists, vsync, viewport/clear/depth/cull-back state, relative mouse mode, safe shutdown through `Drop`.
- `platform/gl.rs`: safe wrappers for shader compile/link (info log to the log), buffer create/upload, texture create/upload, `draw_arrays`, state setters; a GL-error check in debug builds; `// SAFETY:` on every block.
- `renderer/mod.rs`: `Renderer::new`, `load_map(&Map)` (static VBO + material batches, at most 64 materials), `draw_frame(&Camera, alpha)`, a `draw_calls()` counter; no per-frame allocation.
- `renderer/textures.rs`: `Textures::{new, load_for_map, index_by_name, bind}` with the exact legacy behaviour and a visible fallback; PNG decoded with the `image` crate (flip vertical, RGBA), the CPU buffer dropped right after upload.
- Pure parts unit-tested without GL: the batch builder, name → index table, fallback selection, `MapVertex` layout (`size_of == 32`, `offset_of!` asserts).
- CI job `gl-smoke` (Linux): `xvfb-run` + Mesa software GL (`LIBGL_ALWAYS_SOFTWARE=1`, version override to 2.1 if needed) that loads the test room, renders frames and reads back pixels with `glReadPixels`, asserting that the image is not the clear colour and that the draw-call counter is ≤ 10; the test binary installs `CountingAlloc` and asserts zero Rust-side allocations over frames 10–20.
- `SDL2` link paths and DLLs for the `win7` target verified by a link-only smoke test (`M-2` pins).

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs` (only the minimum to open a window and draw, until `M-9`), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\**`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\**`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\Cargo.toml`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\tests\**`
- `C:\Users\A\Proyectos\Openstrike\Cargo.lock`, `C:\Users\A\Proyectos\Openstrike\.cargo\config.toml`
- `C:\Users\A\Proyectos\Openstrike\assets\maps\sala_prueba.json` (texture names only, if F-29 applies)
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml` (job `gl-smoke`)

## 8. Out of scope

- HUD, text, 2D shapes (`7a-1`, `7a-2`).
- Game loop, physics integration, audio (`M-8`, `M-9`).
- Normal maps, mipmaps, VAOs, GL 3+.
- Using `alpha` (`14b-1`).

## 9. Implementation plan

1. Read the legacy renderer files and the shaders; port `gl.rs` with the safe wrappers first.
2. Port the window init (order matters: attributes → window → context → loader → vsync).
3. Port textures, then the map upload and batching, then `draw_frame`.
4. Write the pure-part tests, then the `gl-smoke` test and job.
5. Run the link-only smoke test for the `win7` target.

## 10. Acceptance criteria

- [ ] The test room is drawn with distinct textures per material (screenshot attached) and **≤ 10 draw calls**; the counter value is in the report.
- [ ] A texture larger than 512×512 or a missing file shows the fallback and a warning, never a crash (tests with fixture files).
- [ ] Reloading the map 10 times leaves no GL texture or buffer leaked (object counters in the wrapper).
- [ ] `gl-smoke` is green and asserts non-background pixels and zero Rust allocations in steady-state frames.
- [ ] All `unsafe` is in `platform/gl.rs` (and FFI wrappers) with `// SAFETY:` comments; `cargo geiger`-style count recorded in the report.
- [ ] The `win7` build links and passes the import gate with SDL2.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- CI runs: `test-linux`, `test-windows`, `gl-smoke`, `win7-build`; the screenshot comes from the `gl-smoke` artifact.

## 12. Risks and findings

- Mesa software GL may not expose exactly 2.1 behaviour; use the override and note any difference.
- The `image` crate must stay PNG-only to keep Windows 7 import and licence surface small; check the gate after adding it.
- SDL2 init order mistakes are silent on some drivers; log the GL version/renderer strings at startup.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `03_CODIGO_MAP.md`: Part B rows; finding F-29 closed.
- `sistemas/01_RENDER_Y_RECURSOS.md`: update the draw-call figures with the measured ones.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start `M-8` or `M-9`.

