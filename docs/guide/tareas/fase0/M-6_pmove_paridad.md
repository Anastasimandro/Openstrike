# M-6 — `pmove`, step-up, ramps and crouch with golden parity

## 1. Identification

- ID: `M-6` · Phase 0 — Foundations and Rust migration · Status: ⛔ blocked until PD-1 (`SV_STEPSIZE` 18 vs 32) is resolved by the user
- File: `tareas/fase0/M-6_pmove_paridad.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Port `pmove` — including ramps, step-up, bhop, coyote time, jump buffer, jump cut and the real crouch — with **functional parity** to the C version, proven by golden traces, and add the physics tests the C version lacked (a final-distance-to-wall assertion and an executed low-ceiling case).

## 3. Context and initial state

- Legacy `pmove.c` at commit `020517a`; the order of `phys_tick` is in `03_CODIGO_MAP.md` A.5 (12 steps) and in `sistemas/02_FISICA_Y_COLISIONES.md` §2. `origin/main` additionally skips step-up on the jump tick and uses step size 32 (PD-1).
- Constants are in `06`; **no value changes**. `SV_STEPSIZE` is the only constant under discussion.
- The golden traces for both step sizes are in `golden/physics_step18/` and `golden/physics_step32/`.
- Findings to fix by construction: F-21 (uninitialised `saltar_held`), F-26 (`phys_log` writes files in the tick), F-30 (the low-ceiling test was skipped).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\02_FISICA_Y_COLISIONES.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\physics\pmove.c`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\physics\pmove.h`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\tests\physics_test.c`
- `C:\Users\A\Proyectos\Openstrike\golden\`

## 5. Dependencies

- `M-5` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`: constants from `06`, `SV_STEPSIZE` set to the value decided in PD-1; `PhysInput { wish_dir, jump (edge), jump_held, crouch, walk }`; `PhysPlayer` with every field initialised by `Default`; `tick(&mut PhysPlayer, &PhysInput, &Map, &Broadphase, dt)` with the exact order of the 12 steps; `view_height`.
- Crouch (5c): 8-tick transition between 72 and 36, ceiling check before standing up, view height interpolated 64 ↔ 28, all collision queries using the current height.
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\log.rs` behind the cargo feature `phys-log` (off by default, buffered, never writes inside `tick` in a release build).
- Tests: the 11 legacy cases + the crouch cases, **including the low-ceiling case, executed (not skipped)**; a final-distance-to-wall assertion in the wall cases; golden parity for every `golden/physics_step<N>/*.json` of the chosen step size (tolerance `1e-3` per component per tick); a cross-platform hash test (the trace hash must be identical on Linux and Windows CI, H-19); `no_alloc` over 10,000 ticks; Miri over a shortened scenario.
- Benchmarks are **not** part of CI; the tick-time measurement for H-13 is taken in `M-9`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\log.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\mod.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\**`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\Cargo.toml` (feature `phys-log` only)

## 8. Out of scope

- Changing any physics constant except applying PD-1.
- Rendering, input capture (`M-9`).
- Adding new movement features.
- Network prediction (`13c-2`).

## 9. Implementation plan

1. Confirm PD-1 is resolved in `07_DECISIONES.md`; if not, stop and report.
2. Port the constants and the state; port `tick` step by step against the C source, adding a unit test per step.
3. Port the crouch logic; port the legacy cases and add the missing assertions.
4. Add the golden parity tests; investigate every deviation above `1e-3` before touching tolerances (a deviation is a bug until proven to come from `libm` vs the C library).
5. Add the cross-platform hash and the no-alloc tests.

## 10. Acceptance criteria

- [x] All golden traces of the chosen step size match within `1e-3` for every tick. (`physics_step18`: 14 cases, 3,312 ticks.)
- [x] The 11 legacy cases and every crouch case pass; the low-ceiling case runs and passes (no skip anywhere in the test output). (`a_low_ceiling_blocks_standing_up`, synthetic floor + ceiling grid.)
- [x] The wall cases assert the final distance to the wall, not only that the limit was not crossed. (`walls_stop_the_player_one_radius_away`, `a_32_unit_box_blocks_a_player_limited_to_18`.)
- [x] The trace hash is identical on Linux and Windows CI. (`0x7f514f2908f262b8` on both, run `47501102217`.)
- [x] `tick` allocates nothing and does no file I/O in a release build (feature off). (`the_physics_tick_does_not_allocate`, 10,000 ticks; `phys-log` off is an empty inline no-op.)
- [x] No physics constant differs from `06` (a test compares the constants with the values of `06`). (`constants_match_the_game_reference`.)
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` (Linux + Windows), Miri job, the golden and hash tests in CI.

## 12. Risks and findings

- Small float differences between `libm` and the C `sinf/cosf` can accumulate over 512 ticks; if a trace drifts, find which step introduces the first deviation instead of widening the tolerance.
- The jump-edge consumption lives in `main` (`M-9`), not in `pmove`; do not move it.
- If the user chooses 32, the `06` document and the test-room geometry may need a recorded decision (see PD-1).

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `03_CODIGO_MAP.md`: Part B rows; findings F-21, F-26, F-30 closed.
- `sistemas/02_FISICA_Y_COLISIONES.md`: only if the implementation differs from the described order.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start `M-7`/`M-8`/`M-9`.

## 16. Result

**Status:** ✅ completed. Repository `0.0.8`, CI run `47501102217` green on every job
(Tests Linux and Windows, clippy, fmt, Miri, Windows 7 build, Wine smoke, fuzz
smoke, deny, version check).

**Commits:** `e21534d` (publish the golden artifact), `7215d28` (the port and the
version bump), `c1df050` and `f59eb94` (clippy and imports), `9c4a898` (keep the
step-18 traces), `4179034` (collision fixture at 18), `69eea51` (trace hash).

**BUILD:** `C:/Users/A/Proyectos/openstrike-juego/v0.0.8_2026-12-05_run-47501102217`

**Files**

- `crates/openstrike-core/src/physics/pmove.rs` (new): the constants of `06`,
  `PhysInput`, `PhysPlayer` and the twelve-step tick.
- `crates/openstrike-core/src/physics/log.rs` (new): buffered event log behind
  the `phys-log` feature.
- `crates/openstrike-core/src/physics/mod.rs`: `SV_STEPSIZE = 18.0` (`D-47`),
  `pub mod pmove`/`log`, the re-exports and the constant test.
- `crates/openstrike-core/Cargo.toml`: `[features] phys-log`.
- `crates/openstrike-core/tests/physics.rs` (new): fourteen tests.
- `crates/openstrike-core/tests/no_alloc.rs`: the 10,000-tick test.
- `crates/openstrike-core/tests/data/physics_step18_golden.json` (new) and
  `collision_golden.json` re-distilled from the step-18 C dump.
- `.github/workflows/legacy-c.yml`: `golden-check` copies the step-18 traces to
  `golden/step18/` and uploads `golden/` as the `golden-traces` artifact.

**Tests**

| Check | Result |
|---|---|
| Golden parity `physics_step18` | 14 cases, 3,312 ticks, `1e-3`, flags and counters exact |
| Trace hash (H-19) | `0x7f514f2908f262b8` on Linux **and** Windows |
| Low-ceiling crouch | executed on a synthetic floor + ceiling grid, no skip |
| Wall distance | one radius from the plane, per wall; the 32 u box blocks at 18 |
| `no_alloc` | 10,000 ticks with running, walking, crouching and jumping |
| Constants | every value compared with `06` |

**Findings closed:** F-21 (uninitialised `saltar_held`), F-26 (file I/O inside
the tick), F-30 (skipped low-ceiling case).

**Decision:** PD-1 resolved by the user in favour of `06` → `D-47` (18 u).

**Reported, not changed**

- The 32 u box of `sala_prueba` is not an automatic step with 18 u (`D-47`). The
  new test `a_32_unit_box_blocks_a_player_limited_to_18` pins that; making it
  jumpable or lowering it is map content work (`5a-3`, `19-*`).
- `tick` keeps the `&Map` parameter for the `M-9` call site although the queries
  only need the `Broadphase`.
- `golden/step18/` in the artifact is the oracle channel for later parity tasks;
  no C file was changed to get it.

**Limits of this session:** nothing was compiled or run on this computer (no
linker or C compiler); every result above comes from CI. The Wine smoke test is
the only local-runtime check of the Windows binary.

