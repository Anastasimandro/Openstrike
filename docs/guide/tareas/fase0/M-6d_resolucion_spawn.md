# M-6d — Positional resolution: a player inside geometry is pushed out

## 1. Identification

- ID: `M-6d` · Phase 0 — Foundations and Rust migration · Status: ✅
- File: `tareas/fase0/M-6d_resolucion_spawn.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Close finding `F-32`: `collision_bloquear_pared` returns early when
`|vel_xz| < 0.001` (`collision.c:140`), so a player standing still inside
geometry is never pushed out. The frozen `step_32u_box` trace shows it: it starts
at x = −100, y = 0 — inside the 32 u box — and walks out without any correction.
The Rust port reproduces it (`M-6`).

## 3. Context and initial state

- The tick integrates, then blocks walls **only if the player is moving**, then
  steps up, then snaps to the floor. There is no "am I inside something?" step,
  which is correct for the tick's cost but leaves spawns and teleports unsafe.
- Consequence today: a spawn point inside a brush, or a future teleport, leaves
  the player stuck inside solid geometry with no way out except walking out
  through a face (the box is not closed, so this "works" and hides the bug).
- Nothing in the game spawns inside geometry right now (the test room's spawns
  are at z = ±180 and the box is at z ≤ 16 after `M-6b`), so this is a latent
  defect, not a live one.
- **Constraint:** the tick must not change. The 14 `physics_step18` traces
  include the case that starts inside the box; making the tick resolve
  penetration would change that trace and destroy the parity oracle.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md` (A.5, `F-32`)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (§4 allocations, §6 determinism)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md` (`D-38`, `D-47`)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\physics.rs`

## 5. Dependencies

- `M-5` ✅, `M-6` ✅, `M-6b` ✅ (fixtures on the moved test room).
- No user decision needed: this does not change a gameplay value.

## 6. Scope

- New query in `collision`: given a box (`pos`, `crouch_height`) that intersects
  the map, find the smallest push that puts it outside, using the broadphase AABB
  of the box and the same normal convention as `block_walls` (walls) plus floors
  and ceilings. Bounded, allocation-free, returns `Option<Vec3>` (the push) and
  how many triangles it looked at for the test to bound.
- `PhysPlayer::resolve_penetration(&mut self, before: &Broadphase) -> bool`
  (name and shape are open): applies the push to `pos`, zeroes the velocity
  component into the face and leaves the state consistent (`on_ground` from a
  fresh floor probe). **It is not called from `tick`.**
- Who calls it: `M-9` on spawn and on every teleport, and the map tasks on a
  loaded spawn list. This task wires the function and its tests, not the caller.
- Tests: spawning at (−100, 0, 0) inside the 32 u box is pushed out to the
  nearest face (x = −116 or −84, depending on the smallest penetration) and then
  stands on the floor; a spawn in the open is untouched; a spawn half inside a
  wall is pushed exactly one radius; the tick's 14 golden traces are unchanged;
  10,000 ticks still allocate nothing.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\mod.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\**`

## 8. Out of scope

- Calling it from the tick (parity) or from `M-9` (that task wires it).
- Moving spawns, changing the map, or validating spawn lists (`M-4` owns the
  loader; `M-9` owns the spawn).
- F-31 (head clearance) — that is `M-6c`.

## 9. Implementation plan

1. Write the failing test first: spawn at (−100, 0, 0), expect a push out of the
   box and `on_ground` true afterwards.
2. Implement the query over the broadphase AABB; assert it never allocates.
3. Prove the 14 golden traces are byte-identical before and after (the function
   is not called by `tick`).
4. Document the call site for `M-9`, update docs and versions, report.

## 10. Acceptance criteria

- [ ] A player placed inside the 32 u box is pushed out along the smallest
  penetration and ends standing on the floor.
- [ ] A player placed in the open is not moved at all.
- [ ] The 14 `physics_step18` traces are unchanged by this task.
- [ ] The query allocates nothing; 10,000 ticks and the new test run under Miri.
- [ ] `06` untouched, no constant changed, `legacy-c/**` untouched.
- [ ] Common gates: fmt, clippy, tests Linux + Windows, Miri, Windows 7 build,
  Wine smoke, fuzz smoke green.

## 11. Tests

- `cargo test -p openstrike-core` (Linux + Windows), Miri, CI jobs.

## 12. Risks and findings

- Choosing "smallest push" can pop a player through a thin wall into a closed
  room; the task must state which side it resolves to (the side of the face whose
  normal points away from the box centre) and test both faces of the box.
- This does not make the tick safe against being crushed by moving geometry;
  there is no moving geometry yet (`M-8`/future). Record it if it appears.

## 13. Documentation to update

- `02_TAREAS.md` status and result; `03_CODIGO_MAP.md` (`F-32` closed, new query);
- `VERSION`, `CHANGELOG.md`, `GUIDE_VERSION`, `docs/guide/`.

## 14. Session report

"Result" section at the end: commit, CI run, files, tests, findings, `BUILD:`.

## 15. Definition of done

Scope implemented, criteria verified, docs updated, report written and **stop**.

## 16. Result

- **Commits:** `29901ce` (first implementation, CI red: an unused constant in
  the new test plus the far-face flaw below) and `b262841`
  (`M-6d: bound the resolution to faces the box straddles (0.0.10)`), which is
  the one this result describes.
- **CI:** `Rust CI` run `47521063365` on `b262841` — **success**, all twelve
  jobs: `version-check`, `generate-lockfile`, `fmt`, `clippy`,
  `test-linux`, `test-windows`, `miri`, `deny`, `fuzz-smoke`,
  `win7-build`, `wine-smoke`, `linux-build`.
  The first run (`47518866558` on `29901ce`) was red in `clippy`,
  `test-linux`, `test-windows` and `miri`: the single error was
  `constant BOX_TOP_Y is never used` in the new test file (`-D warnings`).
- **Files:**
  - `crates/openstrike-core/src/physics/collision.rs` — `resolve_penetration`,
    `Penetration`, `face_penetration`, the straddle rule and the bounds
    (`PENETRATION_MAX_ITERATIONS`, `PENETRATION_QUERY_REACH`).
  - `crates/openstrike-core/src/physics/pmove.rs` —
    `PhysPlayer::resolve_penetration` and the private `rest_on_floor`. `tick`
    is untouched.
  - `crates/openstrike-core/src/physics/mod.rs` — re-export.
  - `crates/openstrike-core/tests/penetration.rs` (new) — 7 tests.
  - `crates/openstrike-core/tests/no_alloc.rs` — the query inside
    `assert_no_alloc`.
- **Tests:** `cargo test -p openstrike-core` on Linux and Windows, `cargo miri
  test -p openstrike-core`, and the whole pipeline, all in CI: this machine has
  no linker (no MSVC build tools, no MinGW), so `cargo check` and `cargo test`
  cannot run locally (`AGENTS.md` §6: CI is the only build authority). Only
  `cargo fmt` ran here.
- **Criteria:**
  - Inside the 32 u box → out through the nearest face, then standing on the
    floor (`a_spawn_inside_the_box_leaves_through_the_nearest_x_face`,
    `a_spawn_inside_the_box_leaves_through_a_z_face`).
  - An open spawn is untouched (`a_spawn_in_the_open_is_untouched`).
  - The 14 `physics_step18` traces are unchanged: `tick` is not modified and
    `golden_physics_step18_matches_the_c_trace` still replays them.
  - The query allocates nothing (`tests/no_alloc.rs`) and 10,000 ticks still
    allocate nothing (same file, unchanged scenario); both run under Miri.
  - `06_REFERENCIA_GAME.md`, every constant and `legacy-c/**` are untouched.
- **Findings:**
  - **The first implementation was wrong and CI caught it:** the wall probe
    started one radius behind the axis and measured the plane distance, so the
    *far* face of a thin brush also reported a penetration (64 u for a player
    standing 0 u from the near face). The rule is now "only a face the box
    straddles counts": a wall correction is bounded by `2 · PLAYER_RADIUS`, a
    floor/ceiling one by the box height, and the query box shrinks to one radius.
    A box buried deeper than one radius inside a face is a map error and is left
    alone instead of being pushed through the brush; `M-9` reports it.
  - §6 of this file still names `(-100, 0, 0)` as the spawn inside the 32 u
    box. `M-6b` moved the box to `x ∈ [−220, −188]`, so that point is open floor
    now; the tests use the real geometry (`(-210, 0, 0)` leaves through the west
    face, `(-198, 0, 0)` through the east one).
  - `cargo fmt --all` with the pinned nightly rewrites nine files outside this
    task (`lib.rs`, `map/*`, `app/src/main.rs`, `tests/map_*`); they are left
    untouched. The `fmt` job runs `cargo fmt --all` before `--check`, so it
    never reports them (finding already in guide 3.5.0).
  - `03_CODIGO_MAP.md` uses the labels `F-31` and `F-32` twice each for
    unrelated findings; only the `F-32` this task closes was updated.
    Renumbering the rest is a documentation task.
  - `Cargo.lock` is untracked and not ignored in the working copy; CI generates
    it (`generate-lockfile`), so it is not committed here.
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.10_2026-12-05_run-47521063365`
  (`BUILD.json`: game `0.0.10`, guide `3.5.1`, commit `b262841`, run
  `47521063365`, `exe_sha256` `22ef5f52…`).
