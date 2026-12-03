# 02_FISICA_Y_COLISIONES — Movement, collisions and crouching

> Systems 3 and 5. Protected values: `06_REFERENCIA_GAME.md`.
> Real code: `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\` (Rust, port in `M-5`/`M-6`); legacy:
> `src/physics/pmove.*`, `collision.*`, `broadphase.*`, `phys_log.*`.

---

## 1. Simulation model

- Fixed 64 Hz tick; `tick` receives `dt = 1/64`.
- `main.rs` accumulates time and runs ticks; the render uses alpha.
- The movement state is **deterministic** for the same inputs, **bit-identical on
  Windows and Linux** (trig through `libm`, see `04` §6; this is what makes
  client prediction and host reconciliation agree).
- No `f64` and no fast-math (there is no fast-math in Rust; do not add
  `target-cpu=native`).
- The player is represented by position, velocity and state flags.
- The tick performs **no heap allocation and no file I/O** in release builds
  (`D-38`, `D-40`).

## 2. Order of `tick` (verified against legacy commit `020517a`)

1. Save `on_ground_before`; set `walking`.
2. **Crouch update** (transition over 8 ticks, ceiling check before standing up).
3. Jump buffer.
4. Jump cut.
5. Decide jump (`can_jump`, `must_jump`).
6. Jump, or on ground: friction (with the bhop window) + acceleration, or in
   air: gravity + air strafe + XZ cap.
7. Integrate position.
8. Block walls (with the current crouch height).
9. **Step-up only if a wall blocked this tick** (and not on the jump tick: see
   `b8202dc` on `origin/main`).
10. Detect floor (snap 0.5 u on flat floor, `SV_STEPSIZE` on a ramp); landing;
    jump buffer on landing.
11. Coyote time.
12. Update the ticks-on-ground counter.

The order is critical. Changing it requires reviewing 5a-2, 5a-3 and 5b at the
same time. (The previous guide listed step-up as unconditional and without the
crouch update; that was out of date.)

## 3. Collisions

- `ray_triangle` is a generalised Möller–Trumbore; it returns `t` and a normal.
- Floor: ray downwards, only triangles with `normal.y > 0`.
- Wall: ray in the direction opposite to the normal, only `|normal.y| < 0.3`.
- Perpendicular blocking at 16 u + slide; the velocity direction is never used
  to measure the distance.
- Step-up: ray down from `pos + wish_dir*20 + (0, STEP, 0)`; climbs between 0.5
  and `SV_STEPSIZE` u if it was on the ground.
- Ramps: project `wish_dir` and velocity onto the plane; no tangential gravity.
- Tolerate an empty map without crashing.
- Collision queries take the **current crouch height** (72/36).
- **Broadphase:** a uniform grid over the triangles, computed from the map
  bounds at load time, used by every query (floor, wall, step-up, bullet
  raycast, grenade). It must return exactly the same hits as the brute-force
  path (`M-5` proves it with an equivalence test over many random queries).
  `SV_STEPSIZE` is a single constant (PD-1 pending: 18 vs 32).

## 4. Bhop

- Grace window after landing; friction only outside the window.
- `AIR_WISH_SPEED` limits air gain.
- XZ cap on every air tick.
- The jump is an edge detected in `main.rs`; holding SPACE does not auto-jump.
- Values are in `06`; they are not adjusted without a runtime test and a recorded
  decision.

## 5. Crouching (task `5c`, legacy ✅; Rust port in `M-6`)

Behaviour (verified in the C code):

- Standing bounding box 72 u; crouched 36 u.
- Smooth transition (crouch time over 8 ticks, not instantaneous).
- Do not stand up if there is a low ceiling (ray upwards).
- Speed and view height are consistent (view height interpolated 28 ↔ 64 from the
  box height 36 ↔ 72).
- The camera does not go through the ceiling.
- Changing the box does not allow passing through walls.

Tests: low box, low ceiling, ramp, wall; stand/crouch round trip. **The
low-ceiling case must be executed, not skipped** (finding F-30).

## 6. Known findings

- `tests/physics_test.c` did not initialise `PhysInput.saltar_held` (F-21): in
  Rust all fields are initialised by construction.
- The test detects limit crossing, not the final distance to the wall radius.
  `M-6` adds a final-distance assertion.
- `draw_frame(alpha)` ignores alpha (F-22); remote interpolation uses its own
  time (14b-1).
- `broadphase` existed but was unused and hard-coded to a 512×512×192 world
  (F-24): fixed in `M-5`.
- `phys_log` wrote files in the tick (F-26): feature-gated in `M-6`.
- The code map may have outdated micro-details; the real code wins.

## 7. Tests

- `crates/openstrike-core/tests/physics.rs` (Rust) in CI on Linux **and**
  Windows: the 11 legacy cases + the step-size cases + the crouch cases.
- **Golden traces** recorded from the C build (`M-0`): positions/velocities/flags
  per tick for fixed input scripts; Rust must match within `1e-3`, and the
  Windows and Linux Rust runs must be bit-identical to each other (H-19).
- `no_alloc` test: N ticks, zero allocations (H-18).
- `cargo miri test` on the physics module.
- Manual cases: walls, corners, ramps, step-up, bhop, crouch.
- Any physics change must keep the tests green and add a case if it covers a
  new behaviour.

## 8. Related documents

- `06_REFERENCIA_GAME.md` — constants and behaviour.
- `03_CODIGO_MAP.md` — signatures, order and implementation notes.
- `tareas/fase0/M-5_colision_broadphase.md`, `tareas/fase0/M-6_pmove_paridad.md`
- `tareas/fase2/5c_agachado.md`
- `tareas/fase2/8b-1_raycast.md` — reuses `ray_triangle`.
