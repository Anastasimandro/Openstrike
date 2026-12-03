# HISTORICO_1-5 — Completed tasks of systems 1–5 (legacy C)

> These 12 sheets were implemented and verified **in the C code**, which is now
> frozen in `legacy-c/`. **They are not re-executed.** They are kept for
> traceability and because many pending tasks depend on them; the dependencies are
> satisfied by their **Rust ports** (`M-4` … `M-9`, see `02_TAREAS.md` §3). The
> real code wins over this summary: `03_CODIGO_MAP.md`.
>
> The paths below are the legacy C paths. Three more legacy-completed tasks have
> their own files: `2b`, `5c` and `6a` (in `tareas/fase2/`).

---

## 1. System 1 — Base

### `1` — Window, 64 Hz loop and input

- **Status:** ✅ completed (C). Rust port: `M-9`.
- **What was done:** SDL2 window, main loop with a fixed 64 Hz tick accumulator,
  keyboard/mouse capture and clean shutdown.
- **Code:** `src/main.c` (the input handling lives in `main.c`; **there is no
  `src/input.*`** — the previous guide listed one by mistake).
- **Evidence:** builds in Linux/Windows CI; the game opens a window.
- **Note:** the accumulator remains the base of the simulation and of the render
  with alpha. It is not replaced by a variable delta.

## 2. System 2 — Render

### `2` — Basic OpenGL 2.1 renderer

- **Status:** ✅ completed (C). Rust port: `M-7`.
- **What was done:** GL 2.1 context, `world.vert`/`world.frag` shader, static VBO,
  procedural 64×64 texture, map drawing.
- **Code:** `src/renderer/`, `assets/shaders/`.
- **Evidence:** the map is drawn in 1 draw call.
- **Note:** `renderer_draw_frame(alpha)` accepts `alpha` but does not use it yet.
  Remote interpolation (`14b-1`) needs its own render time.

## 3. System 3 — Physics

### `3` — Own `pmove`

- **Status:** ✅ completed (C). Rust port: `M-6`.
- **What was done:** movement with acceleration, friction, gravity, jump and basic
  collision; `phys_tick` at 64 Hz.
- **Code:** `src/physics/pmove.*`, `src/physics/collision.*`.
- **Evidence:** `tests/physics_test.c` in Linux CI.

### `3-b` — CS:GO-style bhop rework

- **Status:** ✅ completed (CI green, run 43883205389). Rust port: `M-6`.
- **What was done:** jump edge, 6-tick grace window, air strafe with
  `AIR_WISH_SPEED`, XZ cap of 320 and speed conservation on landing.
- **Code:** `src/physics/pmove.c`, `src/main.c`.
- **Evidence:** run 43883205389; the jump does not auto-repeat when holding SPACE.
- **Note:** the values are protected in `06`; they are not adjusted without
  measurement.

## 4. System 4 — Maps

### `4a` — JSON format and loader

- **Status:** ✅ completed (C). Rust port: `M-4`.
- **What was done:** own map parser, `Map`, `MapFace`, `MapVertex`, vertex/face
  limits and loading from `assets/maps/`.
- **Code:** `src/map/map.h`, `src/map/map_load.c`.
- **Evidence:** the test room loads without errors.

### `4b` — Map render

- **Status:** ✅ completed (C). Rust port: `M-7`.
- **What was done:** direct upload of the geometry to the VBO and drawing with the
  world shader.
- **Code:** `src/renderer/renderer.c`, `src/map/map_load.c`.
- **Evidence:** visible map; 1 draw call.
- **Note:** the faces have a material (`textura[64]`), but a single procedural
  texture was used. `2b` introduced real textures.

### `4c` — Zones

- **Status:** ✅ completed (C). Rust port: `M-4`.
- **What was done:** AABBs for CT/T spawns, bomb sites A/B and buy zones;
  `map_zones.*` with O(1) queries.
- **Code:** `src/map/map_zones.*`.
- **Evidence:** the test room has queryable zones.
- **Note:** the zones are used in `8e`, `10a`, `10b`, `10c` and `19-*-2`.

### `4d` — Waypoints and A*

- **Status:** ✅ completed (C). Rust port: `M-4`.
- **What was done:** waypoint graph, `wp_mas_cercano`, `wp_buscar_camino` with A*
  and static state; 9 nodes in the test room.
- **Code:** `src/map/waypoints.*`.
- **Evidence:** the test/usage on the test map finds paths.
- **Note:** A* is only called when the target changes. `16a` consumes this graph.
  The Rust port removes the static state (the work area is owned by the caller).

## 5. System 5 — Advanced collisions

### `5a-1` — Real floor

- **Status:** ✅ completed (C). Rust port: `M-5`.
- **What was done:** floor detection with a downward ray and +Y-normal triangles;
  `en_suelo` and `ticks_en_suelo`.
- **Code:** `src/physics/collision.*`, `src/physics/pmove.c`.
- **Evidence:** the player stays on the floor and falls if there is none.

### `5a-2` — Walls: slide instead of passing through

- **Status:** ✅ completed (CI green, run 43850248285). Rust port: `M-5`.
- **What was done:** perpendicular blocking at 16 u with sliding; the distance is
  not measured with the velocity direction.
- **Code:** `src/physics/collision.*`, `src/physics/pmove.c`.
- **Evidence:** run 43850248285; the player does not go through walls.
- **Note:** the test detects limit crossing, not the final distance to the wall
  radius (the Rust port adds that assertion).

### `5a-3` — Step-up of up to 18 u

- **Status:** ✅ completed (CI green, run 43893788963). Rust port: `M-6`.
- **What was done:** ray from `pos + wish_dir*20 + (0,18,0)` downwards; climbs
  between 0.5 and 18 u if it was on the ground; runs before floor detection.
- **Code:** `src/physics/pmove.c`.
- **Evidence:** run 43893788963; 18 u steps are climbed.
- **Note:** the order in `phys_tick` is critical; it is not changed without
  reviewing 5a-2 and 5b. **Later C commits** (not in the original task) made
  step-up run only after a wall block and skip it on the jump tick (`b8202dc`),
  and `fb05b03` changed the step size to 32 (PD-1 — conflicts with `06`).

### `5b` — Ramps and slopes + jump polish

- **Status:** ✅ completed (commit 5889a79, CI green, run 43924050506). Rust port: `M-6`.
- **What was done:** projection of velocity and `wish_dir` onto the ramp plane,
  with no tangential gravity; polish of the automatic jump.
- **Code:** `src/physics/pmove.c`, `tests/physics_test.c`.
- **Evidence:** run 43924050506; 11 test cases (10 wall cases + ramp).
- **Note:** the HEAD verified when the guide was consolidated was `5889a79`; the
  audit of 2026-11-30 found the checkout at `020517a` and `origin/main` 4 commits
  ahead.

---

## 6. What this implies for the pending tasks

- These 12 tasks are not repeated (and neither are `2b`, `5c`, `6a`).
- Any task that touches physics must read `sistemas/02_FISICA_Y_COLISIONES.md` and
  keep the golden-parity tests and the physics cases green.
- `5c` (crouching) started from `5b`; its Rust port (`M-6`) must **execute** the
  low-ceiling test that the C version skipped.
- `2b` started from the renderer of `2` and the loader of `4a`.
- `13b-1` starts from `4c` and from `8e` when it exists; the slots may use a
  default HP while `8e` is not there.
- `16a` starts from `4d`; it does not reimplement A*.
