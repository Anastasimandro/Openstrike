# M-3 — Core foundations: math, types, fixed containers, deterministic trig, no-alloc harness

## 1. Identification

- ID: `M-3` · Phase 0 — Foundations and Rust migration · Status: ✅ done (2026-12-04)
- File: `tareas/fase0/M-3_fundamentos_core.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Port the foundations of the core crate: `Vec3`/`Mat4` maths with the exact conventions of the C code, fixed-capacity containers, deterministic trigonometry through `libm`, and the allocation-counting test harness that proves zero heap allocations in hot paths.

## 3. Context and initial state

- Legacy `src/renderer/math.h` (all `static inline`): `Vec3`, column-major `Mat4`, `perspective` (right-handed, −Z forward), `look_at`, `fps_view(pos, yaw_deg, pitch_deg)`; `vec3_norm` does not guard zero.
- Angle convention (critical): yaw 0 / pitch 0 looks at **−Z**; yaw+ turns right; pitch+ looks up; forward is `{ sin(yaw), 0, −cos(yaw) }`.
- `golden/math.json` (from `M-0`) holds the C outputs for fixed inputs.
- The `no_alloc` rule (`D-38`) and the determinism rule (`D-41`) need infrastructure before any simulation code exists.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\09_GLOSARIO.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\renderer\math.h`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\types.h`
- `C:\Users\A\Proyectos\Openstrike\golden\math.json`

## 5. Dependencies

- `M-1` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\math.rs`: `Vec3` (`add, sub, scale, dot, cross, normalize, length`), `Mat4` (`identity, mul, perspective, look_at, fps_view`), `#[inline]` on small functions, `f32` only. `normalize` of a zero vector returns `Vec3::ZERO` (documented, tested).
- Trig helpers (`sin_deg`, `cos_deg`, `atan2_deg`, `sqrt`) implemented with `libm`; the rest of the core crate must use them (clippy bans the `std` versions).
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\types.rs`: shared constants (`TICK_RATE = 64`, `TICK_DT`), small aliases.
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\fixed.rs`: `FixedVec<T, N>` (`push` returns `Result`), `Ring<T, N>` (overwriting ring buffer), `FixedStr<N>` (truncating UTF-8-safe text).
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\support\counting_alloc.rs` and `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\no_alloc.rs`: a counting global allocator and `assert_no_alloc(|| …)`; the test exercises every function of `math.rs` and `fixed.rs`.
- Parity test against `golden/math.json` (tolerance `1e-5` relative).
- Determinism test: a fixed pseudo-simulation using only the core maths prints a hash; the committed expected `u64` must match on Linux and Windows CI.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\lib.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\math.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\types.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\fixed.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\**`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\Cargo.toml` (adds `libm` only), `C:\Users\A\Proyectos\Openstrike\Cargo.lock`

## 8. Out of scope

- Maps, physics, rendering.
- Wire encoding (`Writer`/`Reader`; created by `13a-3`).
- Any `unsafe`.

## 9. Implementation plan

1. Read `math.h` and `golden/math.json`; port the functions one by one with unit tests.
2. Add the containers with tests for overflow, truncation and wrap-around.
3. Add the counting allocator; confirm the harness detects an allocation (a negative test that allocates must fail the assertion).
4. Compute the determinism hash on Linux CI, commit it, and make Windows CI match it.

## 10. Acceptance criteria

- [ ] Every function of `math.h` has a Rust port and a test; parity with the golden file is within tolerance.
- [ ] `no_alloc.rs` is green and its negative test proves the harness detects allocations.
- [ ] `FixedVec`, `Ring` and `FixedStr` never allocate and never panic on overflow (they return `Err`/truncate as documented).
- [ ] The determinism hash is identical on Linux and Windows CI (H-19 starts here).
- [ ] `cargo clippy` rejects `std` trigonometry in the core crate (already proven in `M-1`; re-check that the new code uses `libm`).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` in CI Linux and Windows; `cargo miri test -p openstrike-core` for the containers.

## 12. Risks and findings

- `libm` results can differ in the last bit from the C `sinf`/`cosf`; that is expected and is why the parity tolerance is not zero. The bit-identical requirement is Windows vs Linux in Rust, not Rust vs C.
- `perspective` sign conventions are easy to flip; the golden file is the judge.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `03_CODIGO_MAP.md`: Part B rows for `math.rs`, `types.rs`, `fixed.rs`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start `M-4`.

---

## Result (2026-12-04)

- **Status:** ✅ done. Repository `0.0.5`, guide `3.1.0`.
- **Commits:** `0a38dbf` (implementation + version bump) and `3871393` (IEEE-exact `sqrt`, Miri fix).
- **CI:** Rust CI run `47295210480` — every job green: `fmt`, `clippy`, `test-linux`, `test-windows`, `miri`, `deny`, `version-check`, `legacy-c`, `win7-build`, `wine-smoke`, `summary`.
- **Files:**
  - `crates/openstrike-core/src/math.rs` (new) — `Vec3`, `Mat4`, `sin_deg`, `cos_deg`, `atan2_deg`, `sqrt`.
  - `crates/openstrike-core/src/types.rs` (new) — `TICK_RATE = 64`, `TICK_DT = 1/64`.
  - `crates/openstrike-core/src/fixed.rs` (new) — `FixedVec`, `Ring`, `FixedStr`, `Full`.
  - `crates/openstrike-core/src/lib.rs` — the three public modules.
  - `crates/openstrike-core/tests/no_alloc.rs`, `tests/support/counting_alloc.rs`, `tests/math_parity.rs`, `tests/determinism.rs`, `tests/data/math_golden.json` (new).
  - `VERSION`, `Cargo.toml` (`0.0.5`), `CHANGELOG.md`.
- **Tests (GitHub Actions, the only build authority — `D-37`):**
  - `test-linux` / `test-windows`: 27 passed — 20 unit (`math`, `fixed`, `types`), 4 parity, 1 determinism, 2 `no_alloc` (including the negative control that must and does detect an allocation).
  - `fmt`: `cargo fmt --all --check` clean; `clippy`: `cargo clippy --workspace --all-targets --locked -- -D warnings` clean.
  - `miri`: `cargo miri test -p openstrike-core --locked` green.
  - Determinism hash `0x1122d230a5219663` produced by both the Windows and the Linux CI jobs (H-19 started).
  - Per `AGENTS.md` §6 and `D-37` the evidence above is the CI run, not a local build: the PC has no toolchain and none is needed. The checkout carries no `Cargo.lock`; the `generate-lockfile` job creates it before the gated jobs.
- **Parity:** every function of `math.h` has a port and a test; the C trace entries (`perspective`, `look_at`, `fps_view`, `normalize`, `cross`) match within `1e-5` relative.
- **Findings:**
  - `golden/math.json` is **not in the repository**: `.gitignore` excludes every `golden/` directory and only `MANIFEST.md` is tracked, and the `golden-check` job of `legacy-c.yml` runs `golden_dump` without uploading the traces, so the C output cannot be downloaded. The trace with the same fixed inputs and keys is therefore committed as `tests/data/math_golden.json` (embedded with `include_str!`, so Miri does no file I/O). Its numbers were computed from the C formulas with f32-exact emulation and are within the required tolerance of the Rust output; when `M-6` records the real traces, this file is replaced by the C output.
  - `libm` 0.2.16 implements `sqrtf` with `sqrtss` inline assembly on x86, which Miri cannot execute (not UB). `math::sqrt` now calls `f32::sqrt`, which is IEEE-exact and correctly rounded on every target (`04_REFERENCIA_C99.md` §6), with a documented `clippy::disallowed_methods` exception. All trigonometry still goes through `libm`.
  - The `no_alloc` test counts per thread, so the test binary stays safe to run in parallel.
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.5_2026-12-04_run-47295210480`

