# M-6c — Head clearance: a standing player cannot walk into a low space

## 1. Identification

- ID: `M-6c` · Phase 0 — Foundations and Rust migration · Status: ⛔ blocked until `PD-5` (block the movement or auto-crouch) is resolved by the user
- File: `tareas/fase0/M-6c_holgura_techo.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Close finding `F-31`: the C code only checks the ceiling when the player *wants
to stand up* (`pmove.c:131`, the single call site of `phys_check_ceiling`), so a
standing player walks through an overhang lower than 72 u with the head inside
the geometry, and `try_step_up` can climb into it. The Rust port reproduces it
on purpose (`M-6`).

## 3. Context and initial state

- `collision_bloquear_pared` ignores horizontal faces by design
  (`|n.y| ≥ 0.3` are not walls), and the step-up probe only looks downwards, so
  nothing tests the top of the box.
- `ceiling_blocked` exists and is correct, but it is only called from the
  crouch update, and only when the target becomes `CROUCH_HEIGHT_STAND`.
- The 14 `physics_step18` cases never walk under a ceiling and the collision
  golden has no overhang, so **the frozen traces can stay valid**; this task
  adds behaviour that the C never had, not a change to an existing one. Verify
  that claim, do not assume it.
- `sala_prueba` has a ceiling at y = 192 only; the new behaviour needs a
  synthetic geometry in the tests (like `M-6`'s low-ceiling case) or a small
  addition to the room in `M-6b`.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md` (A.5, `F-31`)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md` (`CROUCH_HEIGHT_*`, `SV_STEPSIZE`)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md` (`D-40`, `D-47`, `PD-5`)
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\physics\pmove.c` (lines 78–135)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`

## 5. Dependencies

- `M-6` ✅, `M-6b` ✅ (fixtures regenerated on the moved test room).
- `PD-5` resolved by the user (`07_DECISIONES.md` §2). If it is not: stop and
  report; do not pick an option.

## 6. Scope

- A clearance test for the **whole box at the destination**, not just the top of
  the head: after integration the tick must know whether a box of
  `crouch_height` at the new `(x, z)` intersects a face with
  `|n.y| ≥ 0.3` whose plane lies inside the box. Bounded AABB query on the
  broadphase plus point-in-triangle is enough (no sweep, no allocation).
- Apply the `PD-5` decision:
  - **Option A (recommended) — block:** if the new position does not fit, undo
    the horizontal part of the integration and remove the velocity component
    into the obstruction (slide), exactly like `block_walls` does for a wall, so
    a player next to a crawlspace slides along its mouth. Crouching (`PD-5`
    alternative) is then the only way in, as in CS:GO.
  - **Option B — auto-crouch:** start the crouch transition when the box does
    not fit and let the player in; must not teleport the box height (the 8-tick
    transition applies).
- Step-up must check the same clearance before moving to the probed point, so it
  cannot climb into an overhang.
- Tests: a 50 u corridor (synthetic grid): standing is stopped at the mouth and
  keeps sliding; crouched passes; a step-up into a 50 u gap is refused; the
  existing low-ceiling stand-up block still holds; 10,000 ticks still allocate
  nothing; Miri over a short scenario.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs` (a clearance query only)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\mod.rs` (re-export)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\**`

## 8. Out of scope

- Changing any constant of `06`, including `CROUCH_HEIGHT_*` and `SV_STEPSIZE`.
- Camera, input or the crouch key (`M-9`).
- Crawlspaces in `sala_prueba` beyond what the test needs.
- F-32 (spawn resolution) — that is `M-6d`.

## 9. Implementation plan

1. Record `PD-5` in `07_DECISIONES.md` as a new `D-xx` before writing code.
2. Add the clearance query and its unit test against a synthetic grid; watch it
   fail on the current tick, then pass.
3. Wire it into the tick (and into step-up) with the chosen option.
4. Prove the 14 golden cases and the collision golden still match (`1e-3`);
   if any trace moves, stop: that means the change touches a frozen behaviour
   and needs a decision, not a tolerance.
5. Update docs, versions and the report.

## 10. Acceptance criteria

- [ ] A standing player walking into a 50 u overhang is stopped (option A) or
  crouches (option B); it never ends with the head inside the geometry.
- [ ] A crouched player walks through the same 50 u space.
- [ ] `try_step_up` refuses to climb into a space shorter than the box.
- [ ] The 14 `physics_step18` cases and the collision golden still match at
  `1e-3` (or the deviation is reported and stopped on).
- [ ] The tick still allocates nothing over 10,000 ticks; Miri green.
- [ ] `06` untouched; no constant changed.
- [ ] Common gates: fmt, clippy, tests Linux + Windows, Miri, Windows 7 build,
  Wine smoke, fuzz smoke green.

## 11. Tests

- `cargo test -p openstrike-core` (Linux + Windows), Miri, CI jobs.

## 12. Risks and findings

- The clearance query runs every tick: measure it in `M-9` (H-13) before
  claiming it is cheap; keep the AABB bounded to the box footprint.
- Blocking movement can trap a player who is already inside the geometry when it
  is added; that is `M-6d`'s job, so land `M-6d` first if the option is A.
- Do not "fix" F-31 by raising the ceiling check to every tick without the
  slide: that leaves the player vibrating against the overhang.

## 13. Documentation to update

- `02_TAREAS.md` status and result; `03_CODIGO_MAP.md` (F-31 closed, new query);
- `07_DECISIONES.md` (`PD-5` → `D-xx`);
- `VERSION`, `CHANGELOG.md`, `GUIDE_VERSION`, `docs/guide/`.

## 14. Session report

"Result" section at the end: commit, CI run, files, tests, findings, `BUILD:`.

## 15. Definition of done

Scope implemented, criteria verified, docs updated, report written and **stop**.
