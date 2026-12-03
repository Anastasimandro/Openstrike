# 2b — Real textures

## 1. Identification

- ID: `2b` · Phase 2 · Status: ✅ completed in the legacy C — Rust port: `M-7`
- File: `tareas/fase2/2b_texturas.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Replace the single procedural texture with real textures loaded with `stb_image` (Rust port: the `image` crate), associated with the material of each map face, without exceeding the GeForce 310M budget and without leaking memory or GL textures.

## 3. Context and initial state

- The renderer drew the map with a 64×64 procedural checkerboard; `MapFace` already stored `textura[64]` but ignored it; `stb_image` was vendored but unused.
- **Real state found by the audit (finding F-29):** the commit with the PNGs (`6ed4d42`) exists only on `origin/main`; the audited checkout had no `assets/textures/` and its test map used only the texture `checker`. The Rust port (`M-7`) re-proves every criterion below.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\01_RENDER_Y_RECURSOS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\renderer\textures.c`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\renderer\renderer.c`

## 5. Dependencies

- None.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Texture manager with a fixed maximum of 64 materials.
- Loading from `assets/textures/<name>.<ext>`, conversion to RGBA, vertical flip, `GL_NEAREST`, wrap `REPEAT`.
- Reject or warn for images larger than 512×512 and use the fallback.
- Association `MapFace.texture` → material index → GL texture.
- Drawing grouped by material to limit draw calls.
- Visible fallback texture if a material is missing.
- Release of CPU pixels and GL textures on reload/exit.

## 7. Allowed files

- Legacy C: `src/renderer/textures.c/h`, `renderer.c/h`, `main.c`, `csrc/stb_image.c`, `assets/textures/`, `assets/maps/sala_prueba.json`.
- Rust port: see `M-7`.

## 8. Out of scope

- Normal maps, TBN, advanced mipmaps or anisotropic filtering.
- Texture atlases or compression.
- A material editor.
- Player model textures (`14b-2`).

## 9. Implementation plan

1. Read the renderer, `map.h` and the loader to confirm the real layout.
2. Create the texture manager; load each material once at map load; cache by name.
3. Validate dimensions; convert to RGBA; free the loader buffer.
4. Group faces by material; draw each batch with its texture; fallback if missing.
5. Measure the draw calls and check visually.

## 10. Acceptance criteria

- [ ] The test room shows different textures per material.
- [ ] The map is drawn with ≤ 10 draw calls.
- [ ] No texture exceeds 512×512; if it does, a warning and the fallback are used.
- [ ] No leaks after loading/unloading the map 10 times.
- [ ] A missing material does not crash: the fallback is shown.
- [ ] Windows and Linux load the same relative path.

## 11. Tests

- Build in CI (Linux and Windows jobs); run the test map and attach a screenshot; reload the map 10 times; temporarily delete a texture and check the fallback; check the draw-call counter.

## 12. Risks and findings

- `stb_image` needs its implementation defined in exactly one compilation unit (C only).
- Path separators differ on Windows and Linux; use normalised relative paths.
- One VBO per material multiplies draw calls; group faces.
- If the real map uses more than 64 materials, stop and document before enlarging.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `sistemas/01_RENDER_Y_RECURSOS.md`: final texture pipeline.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task; the Rust port is `M-7`.

---

## Legacy result (C implementation)

**Commit:** pending push at the time of the old report (the audit found it on `origin/main` as `6ed4d42`, not in the audited checkout).
**CI run:** #44595612549 — Linux ✅, Windows ✅.
**Files:** `textures.h/c` (new), `renderer.h/c` (batch drawing), `main.c` (init/shutdown), `csrc/stb_image.c` (`STBI_ONLY_PNG`), 9 test PNGs, `sala_prueba.json` (reported as updated to real names).
**Reported results:** 9 distinct materials, 9 draw calls (target ≤ 10), all textures ≤ 256×256, fallback verified by deleting a texture, relative paths OK on Windows and Linux, GL textures freed on shutdown.
**Findings:** the JSON parser already skips unknown keys; grouping consecutive faces by material reduced the draw calls from 18 faces to 9 materials; textures over 512×512 produce a warning and use the fallback (implemented, not tested).

