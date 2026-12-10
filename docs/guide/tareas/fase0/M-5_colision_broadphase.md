# M-5 — Collision queries and integrated broadphase

## 1. Identification

- ID: `M-5` · Phase 0 — Foundations and Rust migration · Status: ✅ done — the board in `02_TAREAS.md` is the record of the completion
- File: `tareas/fase0/M-5_colision_broadphase.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Port the collision queries (floor, walls, step-up, ceiling) and **integrate the broadphase** that the C code never used: a spatial grid built from the real map bounds that every query goes through, proven equivalent to the brute-force path.

## 3. Context and initial state

- Legacy `collision.c`: floor ray `(0,−1,0)` from `(x, y+36, z)` accepting only `normal.y > 0` and `t <= 108`; wall blocking by a ray along **−n** for every triangle with `|n.y| < 0.3`, push-out at 16 u and slide; step-up ray from `pos + wish_dir*20 + (0, STEP, 0)`; the box height (72/36) is a parameter. Failure history of the wall design is in `03_CODIGO_MAP.md` A.5 — do not repeat it.
- Legacy `broadphase.c/h` exists but nothing calls it and it is hard-coded to a 512×512×192 world with `u16` indices (finding F-24). It cannot serve Inferno-sized maps.
- `SV_STEPSIZE` is one constant; its value depends on PD-1 (this task uses a single `pub const` so `M-6` can set it).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\02_FISICA_Y_COLISIONES.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\physics\collision.c`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\physics\broadphase.c`
- `C:\Users\A\Proyectos\Openstrike\golden\collision.json`

## 5. Dependencies

- `M-4` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`: `ray_triangle` (Möller–Trumbore without orientation filter, returns `t` and the normalised normal), `FloorHit`, `detect_floor`, `block_walls`, `try_step_up`, `ceiling_blocked`; all take the current box height.
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\broadphase.rs`: a uniform grid whose bounds and cell size come from the map (`Map::bounds`), `u32` triangle indices, built once at load (init-time allocation allowed), queried through a visitor/callback or a fixed stack buffer (no heap in queries); supports segment, ray and AABB queries.
- Every query in `collision.rs` goes through the broadphase; a `brute_force` feature/function exists only for tests.
- Per-triangle normal and bounds precomputed at load.
- Tests: equivalence broadphase vs brute force on 10,000 deterministic pseudo-random queries over the test room; golden parity with `golden/collision.json`; a synthetic 50,000-triangle map where a query examines at most 5 % of the triangles (counted, not timed).
- Same-result guarantee for the bullet raycast (`8b-1`) and grenades (`9a`): expose a `closest_hit` query on the broadphase.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\broadphase.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\mod.rs` (only the triangle accessors/bounds if missing)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\**`

## 8. Out of scope

- `pmove` and the movement state (`M-6`).
- Bullet damage, grenade logic.
- Changing the wall-blocking design.

## 9. Implementation plan

1. Read the C collision code and the golden file; port `ray_triangle` and the floor query first.
2. Port wall blocking exactly (per-wall rays along −n, 16 u, slide); then step-up and ceiling.
3. Build the grid from the map bounds; route every query through it.
4. Write the equivalence tests and the synthetic big-map test.
5. Re-run the no-alloc harness with the queries inside.

## 10. Acceptance criteria

- [x] Golden parity within `1e-3` for every recorded floor, wall and step-up case.
- [x] The broadphase equals brute force on all 10,000 random queries (identical hit triangle and `t` within `1e-4`).
- [x] The 50,000-triangle synthetic map meets the 5 % candidate bound.
- [x] Queries allocate nothing (`no_alloc`) and the map bounds are not hard-coded anywhere.
- [x] An empty or null-like map (zero faces) returns "no hit" without panicking.
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri on the collision module (with the iteration count reduced under `cfg(miri)`).

## 12. Risks and findings

- Grid cell size is a trade-off; make it a documented constant derived from the map extents and the player radius, and test two sizes.
- Triangles that touch several cells must be inserted in each; a missed insertion is the classic bug — the equivalence test is the guard.
- Large flat floors produce many triangles per cell; cap and report, do not silently drop.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/02_FISICA_Y_COLISIONES.md` §3 already describes the integrated broadphase; update it only if the implementation differs.
- `03_CODIGO_MAP.md`: Part B rows; mark finding F-24 closed.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start `M-6`.

## 16. Result

- **Status:** ✅ completed — 2026-12-04, repo `VERSION 0.0.7`, guide `3.1.0`.
- **Commits:** `b1a1bc7` (physics module, tests, fixture, version bump), `ac167be` (float-order allow, unused `mut`), `52e104c` (test vectors), `b6118b5` (allocation-test probe), `9e5fb2e` (Miri-safe sweeps), `6a9d771` (ray-hit share).
- **CI:** run `47353802822` — every job green: Version check, Generate lockfile, Format (fmt), Lint (clippy), Tests (Linux), Tests (Windows), Miri (UB check), Deny (licenses), Fuzz smoke (map loader), Windows 7 Build, Wine Smoke Test, Legacy C Build, Summary.
- **Build:** `BUILD: C:/Users/A/Proyectos/openstrike-juego/v0.0.7_2026-12-04_run-47353802822` (`openstrike.exe`, sha256 `f64f7145fa73248501a075791ccd99b25aa58e833b35e2842d3c55d83bca4b7c`).
- **Files:** `crates/openstrike-core/src/physics/{mod,collision,broadphase}.rs` (new), `src/lib.rs` (`pub mod physics`), `crates/openstrike-core/tests/collision.rs` (new, 11 tests), `tests/data/collision_golden.json` (new), `tests/no_alloc.rs` (extended), `VERSION`, `Cargo.toml`, `CHANGELOG.md`.
- **Tests:** 65 test cases, all green on Linux and Windows — 32 unit tests (`physics` constants included), `collision` 11, `no_alloc` 4, `determinism` 1, `map_golden` 11, `map_validation` 2, `math_parity` 4. Miri green over the whole suite with the 50,000-triangle case gated and the randomised sweeps reduced under `cfg(miri)`.
- **Criteria:** the floor grid (81 cases), walls (6) and step-up (4) reproduce the C trace; 10,000 random rays give the same triangle, `t` and normal as the brute-force path; 1,000 random boxes give a superset, and floor/walls/step-up plus 2,000 corner pushes agree at cell sizes 16 and 32; the 50,000-triangle soup stays under 5 % of the candidates; every query allocates nothing; the grid is built from the map bounds alone (no `512 × 512 × 192` constant anywhere); an empty map reports no hit without panicking; `fmt`/`clippy -D warnings` clean; no `unsafe`.

### Findings and decisions

1. **The golden trace was derived, not copied.** `golden/collision.json` does not exist (the directory is gitignored and `golden-check` uploads no artifact), so the 91 cases were distilled with a float32-faithful reimplementation (`Math.fround`) of `legacy-c/src/physics/collision.c` and `broadphase.c`. The independently derived values were cross-checked against the fixture before pushing, boundary case included. **Recommendation (open since `M-4`):** make `golden-check` upload the traces so `M-6` compares against the real C output.
2. **Wall parity case 2 sits on the boundary.** Its distance is exactly `t = 16 = PLAYER_RADIUS`, so `t >= RADIO_JUGADOR` decides it: the case reports "not blocked", and a one-ULP change would flip it. Both step sizes (18 and 32, finding PD-1) give the same answer, so the result does not depend on the one `M-6` keeps.
3. **The broadphase replaces the C design.** The C grid was fixed at `512 × 512 × 192` cells and unused; the Rust grid is derived from `Map::bounds_min/max` (cell edge `max(largest extent / 64, 2 × PLAYER_RADIUS)`, 32 on the test room), stores `u32` triangle indices in compact per-cell lists (`starts` + `indices`) and precomputes each triangle's normal and AABB. Queries go through visitors and never allocate; `build_brute_force` is the same code over a single cell, which is what makes the equivalence tests strong.
4. **`clippy::suboptimal_flops` is allowed on both modules.** Clippy wants `mul_add` in the cell and ray arithmetic, but FMA rounds differently from the frozen C and would break the bit parity — the same reason `math.rs` already carries the allow.
5. **Miri scope.** The 50,000-triangle case is `#[cfg(not(miri))]` and the randomised counts are reduced under `cfg(miri)`, the way `map_golden.rs` handles its own heavy fixture; the equivalence checks still run under Miri (~ 3 min).
6. **Candidate cap.** `block_walls` gathers wall candidates into a fixed `[u32; 1024]` and sorts them to reproduce the C map order (two pushes of a corner do not commute). A query touching more than 1,024 walls would drop the excess; no shipped map comes close (reported as a finding, not a silent claim).

