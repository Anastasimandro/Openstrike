# M-5 — Collision queries and integrated broadphase

## 1. Identification

- ID: `M-5` · Phase 0 — Foundations and Rust migration · Status: ⬜ pending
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

- [ ] Golden parity within `1e-3` for every recorded floor, wall and step-up case.
- [ ] The broadphase equals brute force on all 10,000 random queries (identical hit triangle and `t` within `1e-4`).
- [ ] The 50,000-triangle synthetic map meets the 5 % candidate bound.
- [ ] Queries allocate nothing (`no_alloc`) and the map bounds are not hard-coded anywhere.
- [ ] An empty or null-like map (zero faces) returns "no hit" without panicking.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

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

