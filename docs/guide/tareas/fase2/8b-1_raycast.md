# 8b-1 — Bullet raycast

## 1. Identification

- ID: `8b-1` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/8b-1_raycast.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement the bullet trace from the camera against geometry and players, returning impact, normal, distance and entity, without applying damage yet.

## 3. Context and initial state

- `ray_triangle` exists in the ported collision module (`M-5`) with the integrated broadphase. There is no shooting or player hitboxes. `8a` left the weapon table.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\02_FISICA_Y_COLISIONES.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\broadphase.rs`

## 5. Dependencies

- `8a` ✅.
- `M-6` ✅ (Rust port of the legacy `5b`).
- `M-6` ✅ (Rust port of the legacy `3`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `raycast_bullet(origin, direction, max_dist, ignore_id, &mut RaycastHit) -> bool`.
- Intersection with map triangles (through the broadphase).
- Intersection with player hitboxes (standing/crouched box).
- Return the nearest hit and its kind (map/player); normal, distance and hit point.
- No damage, no effects, no sound.
- Unit tests with a wall, the floor and a player box.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\raycast.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\raycast.rs`

## 8. Out of scope

- Damage (`8b-2`), recoil/spread (`8b-3`).
- Material penetration; lag compensation; visual effects or sound.

## 9. Implementation plan

1. Read the collision API (`t` units, normal) and the player box sizes (72/36).
2. Implement the map hit through the broadphase `closest_hit`; add the player-box hit (slab test).
3. Return the nearest of both; write the tests.

## 10. Acceptance criteria

- [ ] A ray against a wall returns the right point and normal.
- [ ] A ray against the floor returns normal +Y.
- [ ] A ray against a player box returns the right id.
- [ ] The nearest hit is always chosen.
- [ ] No out-of-range reads with empty maps.
- [ ] No allocations (`no_alloc` test).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; fuzz-free but property test: random rays equal brute-force triangle iteration.

## 12. Risks and findings

- Check whether `t` is in world units or normalised before using it.
- Hitboxes must match the crouch box (72/36 u).
- No `f64`; keep `f32` and an epsilon.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`: only if behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

