# HULL-1 — Hull pass: the collision stops being a set of rays

## 1. Identification

- ID: `HULL-1` · Phase 0 — Foundations and Rust migration · Status: ✅
- File: `tareas/fase0/HULL-1_pasada_cilindro.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.
- Decision: `D-50` (`07_DECISIONES.md`). The user authorised it on 2026-12-09
  ("Arreglarlo hazlo lo mejor posible") after a review of the ray-based collision.
- This card was written **after** the code (retrospective): it records what the
  session did, why, and every mistake it made on the way, so the next session
  (`HULL-2`) does not repeat them.

## 2. Objective

Make the player box collide like a box instead of like three rays, **without
touching the 14 golden traces** of the frozen C tick. The review of
`collision.rs` / `pmove.rs` found these defects (all reproduced or read in code):

1. **Convex corners.** `block_walls` casts rays along `−normal`; at the outer
   corner of a pillar a diagonal walk slips between two faces. A throw-away test
   (player walking diagonally into a pillar) ended at (240, 240), inside the
   pillar's footprint, and with a slightly different angle the axis came within
   6.6 u of the corner although the radius is 16 u.
2. **Wall ends and thin bands.** A wall that only touches the side of the box, or
   a band between two of the three probe heights (`y+2`, `y+box/2`, `y+box−2`),
   gave no collision.
3. **Floor = one centre ray.** The player fell the moment the axis left an edge,
   with 16 u of box still over the floor. CS stays on the ledge.
4. **No slope limit.** Any face with `normal.y > 0` was floor; a 53° ramp could be
   climbed with the 18 u ramp snap. CS limits walkable slopes to about 45°.
5. **Head.** A jump went through a low ceiling (the ceiling test only ran when
   standing up).
6. **Fast falls.** The floor ray was 0.5 · box + 20 long, so at terminal velocity
   (3,500 u/s = 54 u per tick) a thin floor could be skipped.
7. **Step-up teleport.** `try_step_up` moved the player 20 u ahead without asking
   whether the destination was free: a step under a low ceiling put the head in
   the ceiling, a step with a wall right behind put the box inside the wall.

## 3. Context and initial state

- `tick` (`pmove.rs`) is a port of `legacy-c/src/physics/pmove.c`. Its output is
  frozen by 14 traces (`tests/data/physics_step18_golden.json`, 3,312 ticks) and a
  hash (`EXPECTED_TRACE_HASH` in `tests/physics.rs`). **They must not change.**
- Some of the defects above are *recorded in those traces*: `crouched_step_up`
  walks off the edge of a box (the C tick falls when the axis leaves the edge) and
  `jump_buffer_jump` goes through a 192 u ceiling. A fix for those two cannot be
  bit-identical to C, so it must be switchable.
- The other fixes only act where the C tick was *wrong* (inside geometry, on a
  too-steep slope, past a thin floor), which the traces never visit, so they can
  stay on.
- `openstrike-core` is `forbid(unsafe_code)`, deterministic (square roots go
  through `libm` in `math::sqrt`) and the tick allocates nothing (`tests/no_alloc.rs`).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\02_FISICA_Y_COLISIONES.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (§4 allocations, §6 determinism)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md` (`D-38`, `D-47`, `D-50`)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\physics.rs`

## 5. Dependencies

- `M-5` ✅, `M-6` ✅, `M-6b` ✅, `M-6d` ✅.
- User decision: `D-50` (given). No gameplay constant of `06` changes
  (`SV_STEPSIZE` 18, `PLAYER_RADIUS` 16, gravity, speeds: untouched).

## 6. Scope

A **second pass layered on the C tick**, never a rewrite of it:

- **Cylinder pass** in `block_walls` (`push_out_of_corners`, `wall_contact`,
  `horizontal_gap`). Every face with `|normal.y| < 0.7` is clipped to the height
  range `[feet + 2, feet + box − 2]` into a `Polygon` (at most 5 vertices, on the
  stack, Sutherland–Hodgman). The point of the polygon closest to the axis on the
  XZ plane decides a horizontal push of `PLAYER_RADIUS − gap`. It only acts when
  the axis is **in front of** the face plane and the player moves into it.
- **Walkable limit** `WALKABLE_NORMAL_Y_MIN = 0.7` (about 45°). Floor rays ignore
  faces below it; faces in `[0.3, 0.7)` are walls for the cylinder pass.
- **Rim support** (`rim_floor`): flat floors (`normal.y ≥ 0.95`) within
  `FLOOR_SUPPORT_RADIUS = 15` of the axis hold the player up. Gated by
  `PhysPlayer::hull_pass`.
- **Head** (`block_ceiling`): five vertical rays (`HEAD_RAY_SPREAD = 11`) from the
  top of the box; clamps the head under the ceiling and zeroes `vel.y`. Gated by
  `hull_pass`.
- **Fast fall** (`detect_floor_swept`): the floor ray origin is raised to
  `max(box · 0.5, fall + 1)`, so only falls longer than 35 u change anything.
- **Step clearance** (`has_room` in `try_step_up`): the destination needs the
  crouch height of free space above it (`lowest_ceiling_above`) and no wall
  overlap above `STEP_CLEARANCE_TOLERANCE = 1.0` (`max_wall_overlap`).
- **`PhysPlayer::hull_pass: bool`** (default `true`): the switch for rim support
  and head only. The golden/hash tests set it to `false`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\mod.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\hull.rs` (new)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\physics.rs` (the `hull_pass = false` lines and one longer walk)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\no_alloc.rs`

## 8. Out of scope

- Any change to the frozen C code, the golden JSON files or `EXPECTED_TRACE_HASH`.
- A swept-box (Quake `pm_move`) rewrite: it would change every trace and needs a
  new decision plus re-distilled traces. Not done.
- The 20 u step-up jump, the silent 1,024-candidate cut, player–player collision
  (all three stay as they were; `HULL-2` handles the second one).
- The renderer, the HUD and the game loop.

## 9. Implementation plan

1. Write `tests/hull.rs` first with the failing cases (corner, wall end, thin band,
   doorway, rim, slope, head, fast fall, step under a ceiling).
2. Add the cylinder pass and the walkable limit; get the corner, wall-end, band and
   slope tests green.
3. Add the rim, the head, the swept ray and the step clearance, each with its test.
4. Run the 14 golden traces. They turned red in two places (see §12). Add
   `hull_pass` and set it to `false` in the golden and hash tests.
5. Add the new functions to `tests/no_alloc.rs`.
6. Mutation-check the new tests (see §11), then docs and versions.

## 10. Acceptance criteria

- [x] A player cannot be walked through the convex corner of a pillar by a
  diagonal approach (the axis stays at least ~15.5 u from the rectangle).
- [x] A wall end that only touches the side of the box blocks; a band between two
  probe heights blocks; a doorway does **not** block a standing player.
- [x] A player stands on the edge of a ledge until the axis is 15 u past it.
- [x] A 53° ramp (`normal.y` 0.6) cannot be climbed; a 30° one still can.
- [x] The head stops under a low ceiling; a fall of more than 35 u per tick lands
  on a thin floor.
- [x] A step under a low ceiling, or with a wall right behind it, is refused.
- [x] The 14 `physics_step18` traces and `EXPECTED_TRACE_HASH` are **unchanged**
  (with `hull_pass = false`); with the default the game gets the full pass.
- [x] No allocation in the tick (`no_alloc.rs`), no `unsafe`, `06` and
  `legacy-c/**` untouched.
- [ ] CI with the pinned nightly and on Windows **not observed by this session**
  (everything ran with Rust stable on Linux). `HULL-2` step 1 closes this.

## 11. Tests

- `cargo test -p openstrike-core` (all green with Rust stable on Linux).
- `tests/hull.rs` (11 tests): `a_convex_corner_cannot_be_walked_through`,
  `a_wall_end_blocks_a_player_that_passes_beside_it`,
  `a_thin_wall_between_the_three_ray_heights_blocks`,
  `a_doorway_does_not_block_a_standing_player`,
  `the_rim_of_the_player_holds_it_on_a_ledge`,
  `a_player_stands_on_the_edge_through_the_tick`,
  `a_slope_steeper_than_the_walkable_limit_cannot_be_climbed`,
  `a_walkable_slope_is_still_climbed`, `the_head_stops_under_a_low_ceiling`,
  `a_fast_fall_cannot_tunnel_through_a_thin_floor`,
  `a_step_under_a_low_ceiling_is_refused`.
- **Mutation checks** (how to know a test is worth anything): with the cylinder
  pass disabled four tests fail (corner, wall end, thin band, steep slope); with
  the fall extension removed the fast-fall test fails; with the clearance check
  removed the ceiling-step test fails. Do the same for any new test.

## 12. Risks and findings

- **Mistakes this session made, so nobody repeats them:**
  1. *Front-side test missing.* The first cylinder pass pushed a player who was
     over a box (axis behind the side faces) into the box: golden `bhop_chain_8`
     tick 237 failed. Fix: a face only acts when
     `normal · (middle − v0) > 0` (the axis is in front of it).
  2. *Rim support on ramps.* Using it on any floor made `bhop_chain_8` tick 425
     differ (y 8.71 vs 7.57) because of a seam point of the neighbouring triangle.
     Fix: only flat floors (`normal.y ≥ 0.95`) count for the rim.
  3. *Two golden traces contradict the fix by construction* (edge fall,
     jump through the ceiling). Fix: `hull_pass`, **not** editing the traces.
  4. *A Python one-liner truncated `physics/mod.rs`*
     (`open(p,'w').write(open(p).read())` empties the file before reading it).
     Restored with `git checkout`. Never write a file with the same expression
     that reads it.
  5. *A test passed for the wrong reason.* The first fast-fall test was saved by
     rim support, so removing the fix did not fail it. Fix: run it with both values
     of `hull_pass`. The step-ceiling control test walked off the far edge of the
     box; fix: assert on the peak height.
  6. *`ramps_are_climbed_and_descended`* now needs 100 ticks instead of 60 because
     the player lingers on the box edge. Documented in the test.
- Clippy with stable shows errors that already existed on `main`
  (`manual_range_contains` in `ray_triangle`, `collision.rs` ~line 414). They are
  not from this task; the pinned nightly may differ.
- Still wrong or open: the step-up still moves 20 u in one tick (as in C);
  `BLOCK_MAX_CANDIDATES = 1024` drops triangles silently (the comment at
  `collision.rs:96` promises a finding that does not exist); no player–player
  collision; the tests use small synthetic geometry, not a hand test in
  `sala_prueba`.

## 13. Documentation to update

- `07_DECISIONES.md` (`D-50`), `02_TAREAS.md`, `03_CODIGO_MAP.md` (the `HULL-1`
  table), `CHANGELOG.md`, `VERSION`, `GUIDE_VERSION`, `docs/guide/`.

## 14. Session report

"Result" section below.

## 15. Definition of done

Scope implemented, criteria verified, docs updated, report written and **stop**.

## 16. Result

- **Commit:** `6020013` on `main` (`HULL-1: hull pass ... (0.0.25)`), repo `0.0.25`.
- **CI:** **not observed.** Verified locally with Rust stable on Linux:
  `cargo test --workspace` green, `scripts/check_version.sh` OK. The pinned
  nightly (`nightly-2026-10-14`) could not be installed in that sandbox.
- **Files:** `physics/collision.rs` (cylinder pass, `Polygon`, `wall_contact`,
  `push_out_of_corners`, `max_wall_overlap`, `has_room`, `lowest_ceiling_above`,
  `rim_floor`, `detect_floor_swept`, `block_ceiling`), `physics/pmove.rs`
  (`hull_pass`, `feet_before`, the two new calls, `#[allow(clippy::struct_excessive_bools)]`),
  `physics/mod.rs` (constants `WALKABLE_NORMAL_Y_MIN`, `STEEP_NORMAL_Y_MAX`,
  `FLOOR_SUPPORT_RADIUS`, `HEAD_RAY_SPREAD`, `STEP_CLEARANCE_TOLERANCE`, exports),
  `tests/hull.rs` (new), `tests/physics.rs`, `tests/no_alloc.rs`.
- **Not verified:** CI on Linux/Windows with the pinned nightly; Miri; a hand test
  in the real game.
- **BUILD:** none (no green CI run was downloaded for this commit).
