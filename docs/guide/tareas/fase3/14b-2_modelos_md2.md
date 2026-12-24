# 14b-2 — MD2 models

## 1. Identification

- ID: `14b-2` · Phase 3 · Status: ✅ done (repo `0.0.66`, 2026-12-24)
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

## 16. Result

```text
RESULT  14b-2 — done
COMMITS de65523  ·  CI 51631798390: green (all jobs, including Tests
        Linux/Windows, GL smoke, Fuzz smoke with 60 s fuzz_md2, Miri md2,
        Windows 7 Build + import gate, Wine smoke, no-alloc)
FILES   crates/openstrike-core/src/md2.rs (new)
        crates/openstrike-core/tests/md2.rs (new)
        crates/openstrike-core/src/lib.rs (module line; outside §7)
        crates/openstrike/src/renderer/md2.rs (new)
        crates/openstrike/src/renderer/mod.rs (module line; outside §7)
        crates/openstrike/tests/gl_smoke.rs (model block; outside §7, required by §11)
        assets/models/player_ct.md2, player_t.md2, README.md (new)
        fuzz/fuzz_targets/fuzz_md2.rs (new), fuzz/Cargo.toml, fuzz/corpus/fuzz_md2/*
          (outside §7 bookkeeping)
        .github/workflows/ci.yml (Miri md2 + 60 s fuzz_md2; outside §7)
        VERSION, GUIDE_VERSION, Cargo.toml, Cargo.lock, CHANGELOG.md
        docs/guide/** (bookkeeping + guide copy)
TESTS   local pinned nightly-2026-10-14 (GNU windows target):
        cargo test -p openstrike-core --locked --test md2 -> 10 passed
        cargo test -p openstrike-core --locked -> all suites green,
          no_alloc 7 passed, golden traces unchanged
        cargo clippy -p openstrike-core --all-targets --locked -- -D warnings -> clean
        cargo check -p openstrike --lib --target x86_64-pc-windows-gnu -> clean
        gl_smoke type-checked with the Linux cfg forced on the same target;
          its actual run is CI run 51631798390 (job GL smoke, green)
        CI: 51631798390 green (Linux/Windows tests, Miri md2, fuzz_md2 60 s,
        GL smoke, Windows 7 Build + import gate, Wine smoke, no-alloc)
CRITERIA
[x] 1. A valid MD2 loads and is drawn.
    evidence: core test valid_team_models_load_with_four_clips (both team
    files parse: 144 vertices, 72 triangles, 12 frames, four clips); gl_smoke
    loads both models, draws one instance (1 draw call, 216 vertices) and
    reads back >100 changed pixels.
[x] 2. The four animations are seen and change with the state.
    evidence: core tests frame_pose_interpolates_loops_and_holds_die and
    animation_selection_follows_state; gl_smoke draws idle/run/shoot/die
    states, each 1 draw call, >100 pixels painted and each frame differs from
    the previous one.
[x] 3. A corrupt file does not crash: placeholder.
    evidence: core tests malformed_inputs_return_errors,
    every_truncation_of_a_valid_model_is_rejected_without_panicking,
    random_bytes_never_panic; gl_smoke rejects b"not an MD2 model",
    is_placeholder(T) is true, one draw call, >100 placeholder pixels and
    0 allocations over 30 steady frames.
[ ] 4. 10 models do not sink the FPS on modern hardware.
    evidence: gl_smoke draws ten instances = 10 draw calls (<= 150 budget),
    2,160 vertices, 0 allocations over 30 frames; real GPU FPS was not
    measured in CI/software GL (V-12 owns hardware measurements).
    partial: draw-call/vertex/allocation budget verified, FPS not measured.
[x] 5. GL 2.1/GLSL 1.20, no VAOs.
    evidence: inline shaders start with #version 120 (attribute/varying,
    gl_FragColor), renderer/md2.rs calls no GenVertexArrays/UBO, only the
    existing platform/gl.rs wrappers.
[x] 6. Common Rust gates.
    evidence: local core clippy -D warnings clean; header GPLv3 in new files;
    core keeps #![forbid(unsafe_code)]; no_alloc 7 passed locally; CI run
    51631798390 on de65523 green in all jobs (Format, Lint, Tests Linux and
    Windows, Miri md2, GL smoke, Fuzz smoke, Windows 7 Build + import gate,
    Wine smoke, no-alloc).
FINDINGS
1. `pub mod md2;` in core/src/lib.rs and app/src/renderer/mod.rs, core/tests/md2.rs,
   gl_smoke.rs, fuzz/Cargo.toml, fuzz/corpus/fuzz_md2 and ci.yml are outside §7
   (same bookkeeping/test practice as previous tasks; required by §11).
2. main.rs/client-loop wiring of Md2Instance is outside §7: the live loop
   still draws RemoteLayer placeholders; renderer/md2.rs exposes the complete
   API and gl_smoke proves it.
3. The renderer computes flat face normals from frame geometry; the MD2 normal
   byte is validated (<162) but not mapped through the standard normal table.
4. Local `cargo clippy -p openstrike --all-targets` on the Windows GNU target
   reports pre-existing warnings in platform/sysinfo.rs (Windows-only code not
   compiled by the ubuntu clippy job); renderer/md2.rs and the gl_smoke block
   themselves have no warning.
NOT VERIFIED Real 310M GPU FPS (V-12); local gl_smoke cannot run (no
             display/Linux target installed); the CI GL smoke job is the
             evidence for the Linux drawing path.
VERSIONS: guide 3.10.38 · repo 0.0.66+de65523 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.66_2026-12-24_run-51631798390
NEXT     16a (bot navigation, needs M-4 ✅, 13b-1 ✅, 8e ✅); do NOT start it
```

