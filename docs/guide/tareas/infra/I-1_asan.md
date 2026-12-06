# I-1 — Rust quality gates: ASan, Miri, no-alloc test

## 1. Identification

- ID: `I-1` · Infrastructure · Status: ✅ completed (2026-12-06, repo `0.0.14`)
- File: `tareas/infra/I-1_asan.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Add the Rust quality gates that catch what the compiler cannot: AddressSanitizer on the `unsafe` glue, Miri on the safe core, the allocation-counting test as a required job, and a scheduled fuzz run for every parser.

## 3. Context and initial state

- The original task added ASan/UBSan to the C build. In Rust the safe core cannot have memory errors by construction (`#![forbid(unsafe_code)]`), so the gates move to: (a) the `unsafe` code in `platform/gl.rs` and FFI wrappers (ASan), (b) undefined behaviour and aliasing in the core's tests (Miri), (c) hot-path allocation (the `no_alloc` tests), (d) malformed input (fuzzing).
- `M-1` created `fmt`, `clippy`, `test-*`, `miri` and `deny`; `M-3` created the `no_alloc` harness; `M-4` created the first fuzz target.
- The legacy finding F-21 (`saltar_held` uninitialised in the C test) cannot occur in Rust; it is closed by `M-6`.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\08_HIPOTESIS_PRUEBAS.md`
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml`

## 5. Dependencies

- `M-1` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Job `asan` (Linux): `RUSTFLAGS=-Zsanitizer=address`, `-Zbuild-std`, runs the tests of the `openstrike` crate (platform glue) and fails on any report; `ASAN_OPTIONS=detect_leaks=1:halt_on_error=1` with justified suppressions for system libraries only.
- Make `miri` a required job covering every module of the core crate with a reduced iteration count under `cfg(miri)`.
- A required job `no-alloc` that runs the `no_alloc` tests in release mode.
- Workflow `fuzz.yml`: scheduled weekly long runs (10 minutes per target) of every fuzz target that exists, uploading any crashing input as an artifact; the 60-second `fuzz-smoke` of PRs stays in `ci.yml`.
- A script `scripts/new_fuzz_target.sh` and a rule in `04_REFERENCIA_C99.md` §12: every new decoder or parser adds its fuzz target in its own task.
- `docs/QUALITY.md` explaining each gate and how to reproduce it locally (when a toolchain exists).

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml`, `C:\Users\A\Proyectos\Openstrike\.github\workflows\fuzz.yml`
- `C:\Users\A\Proyectos\Openstrike\scripts\new_fuzz_target.sh`, `C:\Users\A\Proyectos\Openstrike\docs\QUALITY.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\tests\**` (only to add an ASan-relevant test of the GL wrappers)

## 8. Out of scope

- Sanitizers on Windows.
- Changing the release profile.
- Fixing production bugs found: new tasks are opened.

## 9. Implementation plan

1. Read the workflow and the fuzz setup.
2. Add `asan`, then make `miri` and `no-alloc` required; add `fuzz.yml`.
3. Prove each gate: introduce on purpose an out-of-bounds write in an `unsafe` test (ASan must fail), a hidden `Vec::push` in a hot path (`no-alloc` must fail) and a panic on a fuzz seed (fuzz must report) — on a throw-away branch.
4. Write `docs/QUALITY.md`.

## 10. Acceptance criteria

- [x] `asan`, `miri`, `no-alloc` and the scheduled fuzz run exist; `main` is green.
- [x] Each gate is proven to fail on a deliberately introduced defect (run links in the report).
- [x] The normal build is unchanged.
- [x] `docs/QUALITY.md` documents every gate.
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- CI runs of `main` and of the throw-away branch; the weekly `fuzz.yml` run (or a manual `workflow_dispatch`).

## 12. Risks and findings

- ASan slows the job 2–3×.
- Miri cannot run FFI or GL code; only the core crate is covered.
- UBSan-like findings on values of `06` must not be "fixed" without a decision.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `08_HIPOTESIS_PRUEBAS.md`: H-18 evidence.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

---

## Result

- Status: ✅ completed, repo `0.0.14` (guide `3.6.0`).
- Commits: `edab0a6` (the two jobs, `gl_asan.rs`, `fuzz.yml`, `new_fuzz_target.sh`, `QUALITY.md`, the version bump) and `d5e98a1` (the `runner.temp` fix of the workflow); the bookkeeping of this session follows them.
- CI: run `47653218801` on `d5e98a1` is **green in all sixteen jobs**, including `ASan (unsafe glue)` — its log shows `the_gl_wrappers_are_clean_under_asan ... ok` and `the_test_room_draws_without_leaks_or_allocations ... ok` — the extended `Miri (UB check)` and `No allocation (release)`. `Summary` reports success.
- Proof that each gate fails (throw-away branch `i1-proof`, never merged):
  - a `Vec::push` inside `PhysPlayer::tick` → `No allocation (release)` fails with *body made 10000 heap allocation(s); the game loop must not allocate* (run `47653337329`);
  - one byte written past a stack buffer in `tests/gl_asan.rs` → `AddressSanitizer: stack-buffer-overflow` in the `gl_asan` binary (same run);
  - a panic on any JSON object in `fuzz_map_load` → `fuzz.yml` reports `libFuzzer: deadly signal` and writes `fuzz/artifacts/fuzz_map_load/crash-102580adf98dfe05115f17dd6a3ae3edc475c92f`, uploaded as the `fuzz-crash-fuzz_map_load` artifact (run `47653340715`).
- Files: `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml`, `C:\Users\A\Proyectos\Openstrike\.github\workflows\fuzz.yml`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\tests\gl_asan.rs`, `C:\Users\A\Proyectos\Openstrike\scripts\new_fuzz_target.sh`, `C:\Users\A\Proyectos\Openstrike\docs\QUALITY.md`, plus `VERSION`, `Cargo.toml`, `CHANGELOG.md`, `GUIDE_VERSION`, `docs/guide/**`.
- Tests: the normal pipeline (fmt, clippy, both test jobs, Miri, deny, fuzz smoke, GL smoke, Windows 7 build with the import gate, Wine, legacy C) plus the two jobs added here; the proof runs above are the negative controls.
- Findings:
  - the first push (`edab0a6`) was rejected by GitHub in 0 s with no jobs: `runner.temp` is **not** an available context in `jobs.<id>.env`. The file is now written through `$RUNNER_TEMP` and `LSAN_OPTIONS` is set on the step. `gh run view` showed nothing; the signature is a run with zero jobs.
  - the LSan suppression file is written inside the job, not committed, so it cannot grow without a visible change to `ci.yml`; every entry names a system library (`docs/QUALITY.md` §2).
  - `scripts/new_fuzz_target.sh` is committed with mode `100644`, like `scripts/download_build.sh`, so it is invoked as `bash scripts/new_fuzz_target.sh`; changing the mode of the scripts is a repository-wide decision, not this task's.
  - `fuzz-smoke` still runs only `fuzz_map_load` (the 60 s per-push run is unchanged); the weekly `fuzz.yml` is the one that discovers every target, so a future task that adds a decoder still adds its smoke line there.
- Not covered: sanitizers on Windows (out of scope), the `sdl2`/`SDL2_mixer` internals, and the frame path of `Renderer::draw_frame` (covered by the allocation check of `gl-smoke`).
- Build: `C:\Users\A\Proyectos\openstrike-juego\v0.0.14_2026-12-06_run-47653218801` (`scripts/download_build.sh ci.yml 47653218801`).

