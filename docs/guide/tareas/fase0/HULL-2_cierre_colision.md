# HULL-2 — Close the hull pass: CI, observable overflow, a test on the real room

## 1. Identification

- ID: `HULL-2` · Phase 0 — Foundations and Rust migration · Status: ⬜
- File: `tareas/fase0/HULL-2_cierre_colision.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.
- Written for an executor that follows instructions literally (a smaller model):
  every step is closed, every command is spelled out, and §9.0 lists what **not**
  to do. If a step cannot be done as written, **stop and report**; do not invent a
  workaround.

## 2. Objective

`HULL-1` (commit `6020013`, repo `0.0.25`) shipped without anyone seeing CI, and
left three loose ends. This task closes exactly these, in this order:

1. **Know whether CI is green** for `6020013`; if it is red, repair only what is red.
2. **Make the 1,024-candidate cut observable.** `block_walls` stops collecting
   triangles at `BLOCK_MAX_CANDIDATES = 1024` and says nothing, although the
   comment at `collision.rs:96` promises "a finding instead of dropping triangles
   silently". After this task the player carries a counter and a test proves it.
3. **Test the hull pass on the real room.** `tests/hull.rs` only uses small
   synthetic geometry. Add one test that walks diagonally into the corner of the
   32 u box of `sala_prueba` and must not enter it.

## 3. Context and initial state

- Read `HULL-1_pasada_cilindro.md` completely first (it lists the design and six
  mistakes already made).
- `block_walls` is `pub fn block_walls(broadphase, pos: &mut Vec3, vel: &mut Vec3,
  _dt: f32, crouch_height: f32) -> bool` in `physics/collision.rs` (~line 713).
  It collects candidates with `broadphase.for_each_in_aabb(mins, maxs, |index,
  _triangle| { ... })` into a stack array `candidates: [u32; 1024]`; the closure
  returns `gathered < BLOCK_MAX_CANDIDATES`, so it stops silently when full.
  **All triangles in the box count, floors included, not only walls.**
- `PhysPlayer::tick` calls `block_walls` in step 8 (`pmove.rs`, search for
  `// 8. Walls`). `PhysPlayer` has `#[derive(Clone, Copy, Debug, PartialEq)]` and a
  `Default` impl and an `at(pos)` constructor; every field must be set in `Default`; `at` copies the rest from it.
- The 14 golden traces and `EXPECTED_TRACE_HASH` must stay identical. No golden
  scenario gathers more than 1,024 triangles, so a counter that only counts does not
  move them.
- The query box is `WALL_QUERY_REACH = 2 · PLAYER_RADIUS + 1 = 33` on each side in
  X and Z, so it is 66 × 66 u on the plane.
- This machine may have no linker (see `M-6d` §16): if `cargo test` cannot run
  locally, push and use CI (`AGENTS.md` §6: CI is the build authority).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\tareas\fase0\HULL-1_pasada_cilindro.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md` (`D-50`)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md` (`HULL-1` table)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\hull.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\no_alloc.rs`

## 5. Dependencies

- `HULL-1` ✅ (code) — its CI is checked by step 1 of this task.
- No user decision is needed: nothing here changes a gameplay value, a constant of
  `06`, a golden trace or the tick's behaviour.

## 6. Scope

1. CI check and repair of `6020013` (only if red).
2. `collision::block_walls_checked(broadphase, pos, vel, dt, crouch_height,
   overflowed: &mut bool) -> bool`: the body of today's `block_walls`, which sets
   `*overflowed = true` when a triangle arrives and the candidate array is full.
   `block_walls` stays, with the same signature and result, as a thin wrapper that
   passes a throw-away `bool`. Behaviour is identical; only the flag is new.
3. `PhysPlayer::wall_overflows: u32` — number of ticks whose wall gather overflowed,
   saturating (`saturating_add(1)`). `tick` calls `block_walls_checked` and bumps it.
4. Tests: one in `tests/hull.rs` that overflows the cap and one that stays below it;
   one on the real room (the pillar-corner walk); the new function inside
   `tests/no_alloc.rs`.
5. Docs: `03_CODIGO_MAP.md` (a row), board, `CHANGELOG.md`, versions.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\collision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\mod.rs` (only the re-export of `block_walls_checked`)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\hull.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\no_alloc.rs`
- `C:\Users\A\Proyectos\Openstrike\CHANGELOG.md`, `VERSION`, `GUIDE_VERSION`, root `Cargo.toml` (version line only)
- `docs/guide/` copies of `02_TAREAS.md`, `03_CODIGO_MAP.md`, `CHANGELOG.md`, `VERSION`
- Step 1 only, and only the file CI names as failing.

## 8. Out of scope

- The 20 u step-up jump (`try_step_up`). Smoothing it changes how the game feels:
  it needs a new decision from the user. **Do not touch it.**
- Raising `BLOCK_MAX_CANDIDATES`, or changing which triangles are kept. Only report.
- Any golden JSON, `EXPECTED_TRACE_HASH`, `legacy-c/**`, `06_REFERENCIA_GAME.md`.
- Player–player collision, the renderer, the HUD, `main.rs`.
- Rewriting `block_walls`, the cylinder pass or any `HULL-1` constant.

## 9. Implementation plan

### 9.0 Rules for this session (read before touching anything)

- One step at a time. After each step run the command written in it and read the
  output. Do not batch steps.
- Never edit a golden file, never change `EXPECTED_TRACE_HASH`. If a golden test
  fails after your change, **your change is wrong**: revert it (`git checkout --
  <file>`) and rethink.
- Never weaken a test to make it pass (no looser tolerance, no `#[ignore]`, no
  deleting an assertion). If a new test fails, either the code or the geometry of
  the test is wrong: find out which.
- Never overwrite a file with a command that also reads it (a Python
  `open(p,'w').write(open(p).read())` empties the file first). Use the editor tool.
- `Cargo.lock` is committed (D-51). This task changes no dependency, so it must not
  appear in the diff: if a local build modified it, restore it with
  `git checkout -- Cargo.lock`.
- No `unsafe`, no `unwrap`/`expect` outside tests, no `Vec`/`Box`/`String`/`format!`
  in the tick path. Stack arrays only.
- No new dependency. No `f32::sqrt` (use `openstrike_core::math::sqrt`); clippy
  forbids it.
- Run from `C:\Users\A\Proyectos\Openstrike`. Use stable Rust if the pinned
  nightly is not installed: `cargo +stable ...`.

### 9.1 Step 1 — CI of `6020013`

1. `gh run list --commit 6020013 --limit 5` (or open the Actions page of the repo).
2. If every job is green: write "CI of `6020013`: green, run `<id>`" in the report
   and go to step 2.
3. If a job is red: `gh run view <id> --log-failed`. Fix **only** that error, in the
   file the log names, with the smallest edit. Likely causes, in order:
   - **Miri** timeout: `a_fast_fall_cannot_tunnel_through_a_thin_floor` runs about
     120 starts × 2 modes. Shorten it under `cfg(miri)` the way `tests/collision.rs`
     does (search that file for `cfg(miri)`), keeping a few starts including 540 and 599.5.
   - **clippy** on the pinned nightly: a new lint in a `HULL-1` line. Fix the line;
     do not add a blanket `#![allow]`.
   - **fmt**: run `cargo fmt --all` and keep only the diff in files of this task.
4. Commit that fix alone (`HULL-2: repair CI of HULL-1 (0.0.26)`), push, wait green,
   then continue. If you cannot read CI (no `gh`, no network), say so in the report,
   mark the criterion "not verified" and continue.

### 9.2 Step 2 — the failing tests first (`tests/hull.rs`)

Add these two tests at the end of the file. They must **fail to compile** now
(`wall_overflows` does not exist); that is the red state.

```rust
#[test]
fn more_triangles_than_the_candidate_cap_are_counted_not_hidden() {
    // 1,300 floor triangles inside the 66 × 66 u query box of the player.
    let triangles = dense_floor(1_300);
    let grid = Broadphase::build_from_vertices(&triangles);
    let map = map();
    let mut player = PhysPlayer::at(v(0.0, 1.0, 0.0));
    player.vel = v(200.0, 0.0, 0.0);
    player.tick(&moving(1.0, 0.0), &map, &grid, TICK_DT);
    assert!(player.wall_overflows >= 1, "the cut must be counted");
}

#[test]
fn fewer_triangles_than_the_candidate_cap_are_not_counted() {
    let triangles = dense_floor(900);
    let grid = Broadphase::build_from_vertices(&triangles);
    let map = map();
    let mut player = PhysPlayer::at(v(0.0, 1.0, 0.0));
    player.vel = v(200.0, 0.0, 0.0);
    for _ in 0..10 {
        player.tick(&moving(1.0, 0.0), &map, &grid, TICK_DT);
    }
    assert_eq!(player.wall_overflows, 0);
}
```

and this helper next to the other helpers (`quad`, `flat`, ...):

```rust
/// `count` tiny floor triangles packed inside the player's wall query box.
/// Each is 1 u wide, so 60 per row fit in 66 u; rows are 1 u apart.
fn dense_floor(count: usize) -> Vec<[Vec3; 3]> {
    (0..count)
        .map(|i| {
            let x = -30.0 + (i % 60) as f32;
            let z = -30.0 + (i / 60) as f32;
            [v(x, 0.0, z), v(x + 1.0, 0.0, z), v(x, 0.0, z + 1.0)]
        })
        .collect()
}
```

`1,300 / 60 = 22` rows, so z reaches −8 and everything stays inside `±33`. The helper
builds the `Vec` with `collect()` on purpose: `Vec::push` is a *disallowed method* in
clippy (`clippy.toml`), the other helpers of the file avoid it the same way. If clippy
complains about the `as f32` casts, add the same `#[allow(clippy::cast_precision_loss)]`
that other tests of the file use (search for `cast_` in `tests/`).

Check: `cargo test -p openstrike-core --test hull` → compile error on `wall_overflows`.

### 9.3 Step 3 — the code

1. In `collision.rs`, rename today's `pub fn block_walls(` to
   `pub fn block_walls_checked(` and add the last parameter `overflowed: &mut bool`.
   Update its doc comment: "sets `*overflowed` when more candidates arrived than
   `BLOCK_MAX_CANDIDATES`".
2. Replace the gather closure so it records the overflow and stops one triangle
   after the cap (deterministic, no extra storage). Write it with an early `return`,
   **not** `if let ... else`: clippy (`option_if_let_else`) rejects the `else` form.

   ```rust
   broadphase.for_each_in_aabb(mins, maxs, |index, _triangle| {
       if let Some(slot) = candidates.get_mut(gathered) {
           *slot = index;
           gathered += 1;
           return true;
       }
       *overflowed = true;
       false
   });
   ```

   Keep the `index` / `_triangle` names of the existing closure if they differ, and
   keep everything after the closure (the sort and the loops) **unchanged**.
3. Add, right below it, the wrapper with the old name and signature. It needs a `///`
   doc comment (`missing_docs` is a warning promoted to an error by `-D warnings`):

   ```rust
   /// [`block_walls_checked`] without the overflow flag.
   pub fn block_walls(
       broadphase: &Broadphase,
       pos: &mut Vec3,
       vel: &mut Vec3,
       dt: f32,
       crouch_height: f32,
   ) -> bool {
       let mut overflowed = false;
       block_walls_checked(broadphase, pos, vel, dt, crouch_height, &mut overflowed)
   }
   ```

4. Fix the stale comment at `collision.rs:96` so it says what now happens: the cut is
   reported through `block_walls_checked` and `PhysPlayer::wall_overflows`.
5. `physics/mod.rs`: add `block_walls_checked` next to `block_walls` in the `pub use`.
6. `pmove.rs`: add the field (with a doc comment: "ticks whose wall gather hit
   `BLOCK_MAX_CANDIDATES`; a map with more than 1,024 triangles in a 66 u cell is a
   map error"), `wall_overflows: 0` in `Default` (`at` builds on `..Self::default()`, so it needs nothing), and in step 8:

   ```rust
   let mut overflowed = false;
   let blocked = block_walls_checked(
       broadphase, &mut self.pos, &mut self.vel, dt, self.crouch_height, &mut overflowed,
   );
   if overflowed {
       self.wall_overflows = self.wall_overflows.saturating_add(1);
   }
   ```

   Add `block_walls_checked` to the `use` line of `pmove.rs`.
7. Run: `cargo test -p openstrike-core --test hull` → the two new tests pass.
8. Run the golden gate **now**: `cargo test -p openstrike-core --test physics`.
   Must be green with no edit. Red means the closure change altered the order or
   count of candidates: revert step 3.2 and redo it exactly as above.

### 9.4 Step 4 — the test on the real room

Add to `tests/hull.rs` (it already imports `Broadphase`, `sqrt`, `block_walls`,
`CROUCH_HEIGHT_STAND`, `PLAYER_RADIUS`, `TICK_DT` and has `map()`,
`distance_to_rect`, `walk`):

```rust
#[test]
fn the_32u_box_of_the_test_room_cannot_be_cut_across_its_corner() {
    // The box of `sala_prueba` (`M-6b`): x in [-220, -188], z in [-16, 16], 32 u tall,
    // above the 18 u step, so it is a wall for a walking player.
    let room = map();
    let grid = Broadphase::build(&room);
    // Diagonal run at the corner (-188, 16) from the +x +z side.
    for (vx, vz) in [(-160.0, -160.0), (-160.0, -150.0), (-150.0, -160.0)] {
        let mut closest = f32::MAX;
        walk(&grid, v(-150.0, 1.0, 54.0), v(vx, 0.0, vz), 60, |pos| {
            closest = closest.min(distance_to_rect(pos.x, pos.z, -220.0, -188.0, -16.0, 16.0));
        });
        assert!(
            closest >= PLAYER_RADIUS - 0.1,
            "velocity ({vx}, {vz}) sank into the box: closest {closest}"
        );
    }
}
```

If the test fails, first check the geometry (print `pos` per tick once, remove the
print): another face of the room may stop the player before the box, which makes the
test pass trivially, or the start may already be inside something. You may change the
start point and the velocities so the walk really reaches the corner. You may **not**
lower `PLAYER_RADIUS - 0.1`. Mutation check: temporarily make
`push_out_of_corners` return immediately; this test must fail. Restore it.

### 9.5 Step 5 — allocation test

In `tests/no_alloc.rs`, next to the existing calls of `block_walls`, call
`block_walls_checked` with a `&mut bool` inside `assert_no_alloc`, and pass the result
through `std::hint::black_box` like its neighbours. Run
`cargo test -p openstrike-core --test no_alloc`.

### 9.6 Step 6 — documentation and versions

1. `docs/guide/03_CODIGO_MAP.md`: in the `HULL-1` table add the row
   `collision::block_walls_checked` and `PhysPlayer::wall_overflows`, and change the
   "Not covered" row (the cut is observable now).
2. `docs/guide/02_TAREAS.md`: `HULL-2` ⬜ → ✅ and, if CI was red in step 1, a line
   saying what was repaired. Fill §16 below.
3. Repo: `VERSION`, root `Cargo.toml` `[workspace.package] version` and the top
   entry of `CHANGELOG.md` → `0.0.26` (`## [0.0.26] — <date>`, one bullet
   `- HULL-2: ...`). Guide: `docs/guide/VERSION` and root `GUIDE_VERSION` → the next
   patch of the guide, plus its `docs/guide/CHANGELOG.md` entry.
4. `bash scripts/check_version.sh` must print `version-check OK`.

### 9.7 Already dry-run

The session that wrote this card applied steps 2–5 on a scratch copy: all of
`openstrike-core` passed (14 golden, 14 `hull`, 6 `no_alloc`), clippy showed nothing new
in the touched files except the two points fixed above, and the mutations of §11 failed
the tests they should (counter test; five tests including the real-room one). If your
results differ, you deviated from the text: compare line by line before changing a test.

## 10. Acceptance criteria

- [ ] CI of `6020013` known (green, or repaired and green), or "not verified" stated.
- [ ] `block_walls` keeps its signature and behaviour; the 14 golden traces and
  `EXPECTED_TRACE_HASH` are unchanged (`cargo test -p openstrike-core --test physics` green).
- [ ] `PhysPlayer::wall_overflows` counts a tick that gathered more than 1,024
  triangles and stays `0` for 900.
- [ ] The real-room corner test passes, and fails when `push_out_of_corners` is disabled.
- [ ] `tests/no_alloc.rs` covers `block_walls_checked`; the tick still allocates nothing.
- [ ] No `unsafe`, no new dependency, no file outside §7 touched, `06` and `legacy-c/**` untouched.
- [ ] Common gates: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  tests green on Linux and Windows CI, Miri job green.

## 11. Tests

- `cargo test -p openstrike-core` (whole crate), then CI.
- Mutation checks of §9.4 and, for the counter, make the closure never set
  `*overflowed`: the 1,300-triangle test must fail.

## 12. Risks and findings

- The closure now stops at triangle 1,025 instead of 1,024; the candidate array
  and the order of the first 1,024 do not change, so nothing downstream moves.
- If `dense_floor(1_300)` does not overflow, the broadphase culled triangles outside
  the query box: check the grid positions against `WALL_QUERY_REACH` (33) before
  changing the cap or the count.
- `PhysPlayer` is `Copy` and compared with `PartialEq` in determinism tests; the new
  field must be in `Default` or nothing compiles.
- Known and untouched: the 20 u step-up jump; silent loss of every triangle beyond the
  cap (reported now, still dropped); no player–player collision.

## 13. Documentation to update

`02_TAREAS.md`, `03_CODIGO_MAP.md`, `CHANGELOG.md` (repo and guide), `VERSION`,
`GUIDE_VERSION`, `docs/guide/`.

## 14. Session report

"Result" section below: commit, CI run, files, tests, findings, `BUILD:`.
Also say, in one line each: what step 1 found, and anything you could not verify.

## 15. Definition of done

Scope implemented, criteria verified, docs updated, report written and **stop**.
Do not start `7c-1` or any other task in the same session.

## 16. Result

**Status: done (2026-12-11).** Repo `0.0.30`, guide `3.10.1`.

- **Step 1 — CI of `6020013`:** known. `main` had already advanced to `0.0.29` with two clippy
  repairs of `HULL-1` (`0.0.28`, `0.0.29`), so the red job was repaired before this session; the
  Rust CI run `48642804469` on `67f7b12` (`0.0.29`) is green. This session repaired nothing.
  The checklist step 1 is checked as "green, run `48642804469`".
- **Step 2–3 — code:** `collision::block_walls_checked(bp, &mut pos, &mut vel, dt, box,
  &mut overflowed) -> bool` is the body of the old `block_walls`; the gather closure sets
  `*overflowed` and stops at triangle 1,025. `block_walls` stays as the wrapper (same signature,
  same result). `BLOCK_MAX_CANDIDATES` is now `pub`. `PhysPlayer::wall_overflows: u32` counts
  overflowing ticks with `saturating_add(1)`; `Default` sets `0`. Step 8 of `tick` calls the
  checked query. `physics/mod.rs` re-exports `block_walls_checked`.
- **Step 4 — real room:** `the_32u_box_of_the_test_room_cannot_be_cut_across_its_corner` walks
  three diagonals at the corner `(-188, 16)` of the 32 u box of `sala_prueba`; the closest
  distance stays `>= PLAYER_RADIUS - 0.1` in all three runs.
- **Step 5 — allocation:** `tests/no_alloc.rs` runs `block_walls_checked` with a stack `bool`
  inside `assert_no_alloc`; the tick still allocates nothing.
- **Tests:** CI run **`48876603455`** on `b2c92aa`, all 15 jobs green: `Tests (Linux)` and
  `Tests (Windows)` (the 14 `hull` tests, the 14 golden traces of `physics` with the unchanged
  `EXPECTED_TRACE_HASH`, and the 6 `no_alloc` tests), `Miri (UB check)`, `No allocation (release)`,
  `Lint (clippy)`, `Format (fmt)`, `GL smoke`, `ASan`, `Deny`, `Fuzz smoke`, `Version check`,
  `Windows 7 Build`, `Wine Smoke Test`, `Legacy C Build`, `Generate lockfile`. The local machine
  has a nightly toolchain but no linker (`link.exe`), so the compile and the tests were run by CI
  (`AGENTS.md` §6). Build `v0.0.30_2026-12-11_run-48876603455`.
- **Files:** `crates/openstrike-core/src/physics/collision.rs`, `physics/pmove.rs`,
  `physics/mod.rs`, `tests/hull.rs`, `tests/no_alloc.rs`, `CHANGELOG.md`, `VERSION`,
  `GUIDE_VERSION`, `Cargo.toml`, `docs/guide/{02_TAREAS,03_CODIGO_MAP,CHANGELOG,VERSION}.md`.
- **Findings:** the card expected repo `0.0.26`; `main` was at `0.0.29`, so the PATCH bump is
  `0.0.30`. The extra triangles are still dropped — only reported, as §8 requires.
- **Next unit in board order:** `7c-1` (radar and kill feed). Not started here.
