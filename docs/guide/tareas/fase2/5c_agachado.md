# 5c — Real crouching

## 1. Identification

- ID: `5c` · Phase 2 · Status: ✅ completed in the legacy C — Rust port: `M-6`
- File: `tareas/fase2/5c_agachado.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement real crouching: a 36 u collision box, reduced view height, smooth transition, blocked stand-up under a ceiling and coherent speed, without passing through walls or breaking the existing movement.

## 3. Context and initial state

- `PhysInput.agacharse` existed and was read, but the box and the view did not change completely. The order of `phys_tick` is critical (`sistemas/02_FISICA_Y_COLISIONES.md`).
- **Audit finding F-30:** the low-ceiling test case was reported as SKIPPED in the C test output, so one acceptance criterion was never executed although the task was marked ✅. The Rust port (`M-6`) must execute it.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\02_FISICA_Y_COLISIONES.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\physics\pmove.c`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\physics\collision.c`

## 5. Dependencies

- None.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Standing height 72 u; crouched 36 u, according to `06`.
- Fixed-time transition (not instantaneous), no teleport.
- View height interpolated between the two heights.
- Reduced movement speed while crouching.
- Ceiling check before standing up: if there is an obstacle, stay crouched.
- Box consistency with walls, ramps and step-up.
- Physics test cases for crouching.

## 7. Allowed files

- Legacy C: `src/physics/pmove.c/h`, `collision.c/h`, `main.c` (camera height), `tests/physics_test.c`.
- Rust port: see `M-6`.

## 8. Out of scope

- Changing the values of `06` (72/36, speeds).
- Slide or dash; model animations.
- Crouching on the network beyond sending the flag (`13c-1`).

## 9. Implementation plan

1. Read `pmove.c` completely; find where the box and the view are used.
2. Add current and target height state; interpolate per tick.
3. Change the collision box consistently with the `collision_*` functions.
4. Implement the ceiling ray that prevents standing up.
5. Adjust speed and `wish_dir` while crouched.
6. Add test cases: low box, low ceiling, ramp, wall.

## 10. Acceptance criteria

- [ ] Under a 36 u gap you pass crouched; standing you do not.
- [ ] Under a low ceiling you cannot stand up.
- [ ] The camera lowers smoothly and does not go through the ceiling.
- [ ] Crouched speed is lower and coherent.
- [ ] Walls are not crossed when the height changes.
- [ ] The previous 11 cases and the new ones pass in CI.

## 11. Tests

- `tests/physics_test.c` in Linux CI; manual test: box, low corridor, ramp, corner, ceiling.

## 12. Risks and findings

- The order of `phys_tick` is critical; do not move step-up or floor detection.
- Changing the box can leave the player trapped; test the way out.
- `saltar_held` was not initialised in the test (F-21).

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `sistemas/02_FISICA_Y_COLISIONES.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task; the Rust port is `M-6`.

---

## Legacy result (C implementation)

**Commit:** `e756c8b`. **CI run:** 44645777494 — Linux ✅ + Windows ✅.
**Reported implementation:** `PhysPlayer` gained `crouch_height`, `crouch_target`, `crouch_transition`; constants `CROUCH_TRANSITION_TICKS = 8`, `CROUCH_HEIGHT_STAND = 72`, `CROUCH_HEIGHT_DUCK = 36`; `phys_check_ceiling` (ray upwards, blocks standing if `normal.y < -0.7` and the distance is below `(72 − crouch_height) + 4`); the collision functions take the box height; `ray_triangulo` became public (`collision_ray_triangulo`); view height interpolated 28…64.
**Reported tests:** 11 previous cases + 6 new crouch cases = 17 tests OK in Linux CI; Windows compiled and linked.
**Findings:** `saltar_held` initialised to 0 in the tests; no `malloc` in the tick.
**Audit note (2026-11-30):** the low-ceiling case is reported as SKIPPED in the real test output — see F-30.

