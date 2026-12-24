# 02_TAREAS — Board of the 102 units

> Single status board. Every row links to its task file, which is the
> executable document. One AI session = one task = one file.
>
> This board **groups**; it does not replace the task files. Details, criteria
> and tests are in each file.

---

## 1. Inventory arithmetic

> Guide 3.10.0 recounts the board: it said 79 executable tasks while `M-6b`, `M-6c`, `M-6d` and
> `M-9b` were already listed (83); `HULL-1` and `HULL-2` make 85 and 101 units in total.
> Guide 3.10.35 adds `13e-1` (app network loop wiring, from blocked `13e`): 86 executable and 102 total.

```text
Completed in legacy C (historical) ...... 15
Executable (Rust track) ................. 86
Deferred to v1.1 ........................  1
-------------------------------------------
Total units ............................. 102
```

- The 15 completed tasks are done **in C** (`legacy-c/`). They are listed in
  §3 and in `tareas/HISTORICO_1-5.md`; they are not re-executed, they are
  **ported** by the `M-*` tasks. (The previous board counted 12 as completed
  while three more — `2b`, `5c`, `6a` — were already ✅ inside the executable
  count; that inconsistency is fixed here.)
- The 86 executable tasks are: 18 foundation/migration tasks (`VER-01`, `M-0` … `M-10`, plus the later `M-6b`, `M-6c`, `M-6d`, `M-9b`, `HULL-1`, `HULL-2`), 22 from
  phase 2, 19 from phase 3, 23 from phase 4, 3 infrastructure tasks,
  1 release task. They are spread over the waves of
  `tareas/00_ORDEN_IMPLEMENTACION.md`.
- `8f` is deferred and does not count in the v1 waves.
- The reconciliation with the 96 requested sheets and the difference is in
  `RECONCILIACION.md`. Missing sheets are not invented.

Check by phase:

```text
Phase 0 (foundations + Rust) . 18
Phase 2 (systems) ........... 22
Phase 3 (network) ........... 19
Phase 4 (content) ........... 23
Infrastructure ..............  3
Release .....................  1
-----------------------------------
Total executable ............ 86
```

---

## 2. Status legend

| Symbol | Status | Meaning |
|---|---|---|
| ✅ | Completed | Implemented and verified; not re-executed |
| ⬜ | Pending | Ready to run when its dependencies are ✅ |
| 🟡 | In progress | A session is working on it |
| ⛔ | Blocked | A decision or a hard dependency is missing |
| ⏸ | Deferred | Out of v1; requires opening v1.1 |

Rules:

1. A task is not started while any dependency is not ✅.
2. Two tasks are never executed in the same session.
3. When finished, this row is updated and the agent stops.
4. A block is documented here and in the task file.
5. **Global gate:** no task of phases 2, 3, 4 or release starts before
   `M-9` (parity gate) is ✅. The infrastructure tasks `I-1`/`I-2` only need
   `M-1`/`I-1`. A dependency on a legacy ID (`3`, `5b`, `4c`, …) is always
   satisfied by its Rust port, shown in the tables below.

---

## 3. Completed in legacy C (15)

| ID | Name | Evidence / known gap | Rust port | File |
|---|---|---|---|---|
| `1` | Window, 64 Hz loop and input | CI green | `M-9` | `tareas/HISTORICO_1-5.md` |
| `2` | Basic OpenGL 2.1 renderer | 1 draw call | `M-7` | `tareas/HISTORICO_1-5.md` |
| `3` | Own `pmove` | Linux CI | `M-6` | `tareas/HISTORICO_1-5.md` |
| `3-b` | CS:GO-style bhop rework | run 43883205389 | `M-6` | `tareas/HISTORICO_1-5.md` |
| `4a` | JSON format and loader | test room | `M-4` | `tareas/HISTORICO_1-5.md` |
| `4b` | Map render | 1 draw call | `M-7` | `tareas/HISTORICO_1-5.md` |
| `4c` | Zones | queryable zones | `M-4` | `tareas/HISTORICO_1-5.md` |
| `4d` | Waypoints and A* | routes in the room | `M-4` | `tareas/HISTORICO_1-5.md` |
| `5a-1` | Real floor | player stands on the floor | `M-5` | `tareas/HISTORICO_1-5.md` |
| `5a-2` | Walls: sliding | run 43850248285 | `M-5` | `tareas/HISTORICO_1-5.md` |
| `5a-3` | Step-up of 18 u | run 43893788963 | `M-6` | `tareas/HISTORICO_1-5.md` |
| `5b` | Ramps and slopes | run 43924050506 | `M-6` | `tareas/HISTORICO_1-5.md` |
| `2b` | Real textures with `stb_image` | merged on `origin/main` only; not in the audited checkout | `M-7` | `tareas/fase2/2b_texturas.md` |
| `5c` | Real crouching | CI green; the low-ceiling test was SKIPPED, so it is unverified | `M-6` | `tareas/fase2/5c_agachado.md` |
| `6a` | Audio init (SDL2_mixer) | CI green; init failure aborts the game (bug) | `M-8` | `tareas/fase2/6a_audio_init.md` |

> "Known gap" cells are findings of the audit of 2026-11-30 against the real
> repository. They are inputs of the corresponding `M-*` task, not new work.

---

## 4. Executable v1 — Phase 0: foundations and Rust migration (12)

| ID | Name | Depends on | Status | File |
|---|---|---|---|---|
| `VER-01` | Versioning system for the guide, the repository and the builds folder | — | ✅ | `tareas/fase0/VER-01_sistema_versiones.md` |
| `M-0` | Sync with origin/main, freeze the C baseline and record golden traces | `VER-01` | ✅ | `tareas/fase0/M-0_baseline_congelado.md` |
| `M-1` | Cargo workspace, pinned toolchain and quality-gate CI | `M-0` | ✅ | `tareas/fase0/M-1_workspace_ci.md` |
| `M-2` | Windows 7 build pipeline (win7 target, import gate, Wine smoke, artifact) | `M-1` | ✅ | `tareas/fase0/M-2_pipeline_win7.md` |
| `M-3` | Core foundations: math, types, fixed containers, deterministic trig, no-alloc harness | `M-1` | ✅ | `tareas/fase0/M-3_fundamentos_core.md` |
| `M-4` | Map loader, zones and waypoints/A* in Rust | `M-3` | ✅ | `tareas/fase0/M-4_mapa_zonas_waypoints.md` |
| `M-5` | Collision queries and integrated broadphase | `M-4` | ✅ | `tareas/fase0/M-5_colision_broadphase.md` |
| `M-6` | `pmove`, step-up, ramps and crouch with golden parity | `M-5` | ✅ | `tareas/fase0/M-6_pmove_paridad.md` |
| `M-6b` | Test room: geometry vs the waypoint graph (the 32 u box crossed the edge `3 ↔ 4`) | `M-4`, `M-5`, `M-6` | ✅ | `tareas/fase0/M-6b_cuarto_pruebas_geometria.md` |
| `M-6c` | Head clearance: a standing player cannot walk into a low space (`F-31`) | `M-6b`, **PD-5** | ⛔ | `tareas/fase0/M-6c_holgura_techo.md` |
| `M-6d` | Positional resolution: a player inside geometry is pushed out (`F-32`) | `M-6b` | ✅ | `tareas/fase0/M-6d_resolucion_spawn.md` |
| `HULL-1` | Hull pass: the box collides as a box (corners, slope limit, ledge, head, fast fall, step clearance) behind `hull_pass` (`D-50`) | `M-6d` | ✅ | `tareas/fase0/HULL-1_pasada_cilindro.md` |
| `HULL-2` | Close `HULL-1`: CI check, observable 1,024-candidate cut, corner test on the real room | `HULL-1` | ✅ | `tareas/fase0/HULL-2_cierre_colision.md` |
| `M-7` | Platform glue and renderer: window, GL 2.1 loader, shaders, map draw, PNG textures | `M-4`, `M-2` | ✅ | `tareas/fase0/M-7_plataforma_renderer.md` |
| `M-8` | Audio port with non-fatal initialisation | `M-7` | ✅ | `tareas/fase0/M-8_audio.md` |
| `M-9` | Main loop at 64 Hz, input and the parity gate | `M-6`, `M-7`, `M-8` | ✅ | `tareas/fase0/M-9_bucle_y_puerta_paridad.md` |
| `M-9b` | `H-13` measurement: C benchmark vs Rust `--bench` (`PD-6` -> `D-48`) | `M-9` (item 5) | ✅ | `tareas/fase0/M-9b_medicion_h13.md` |
| `M-10` | Retire the frozen C code (requires user authorisation) | `M-9`, `W7-1` | ⬜ | `tareas/fase0/M-10_retirar_c.md` |

> `M-9` is 🟡 with the code, the tests and CI run `47646361853` green: gate items 1–4 and 7
> are checked, **item 5 (H-13, Rust vs C tick and frame time, three runs each on one
> machine) is pending** because the session could only build on GitHub. The instrument is
> `openstrike --selftest` (`us/tick`, headless); the Rust half already reads 1.029 µs/tick
> under Wine on the `ubuntu-latest` runner (provisional, not the target hardware). One
> measurement session on one machine closes the gate and flips this row to ✅. Until then the
> global gate keeps phases 2–4 closed.
>
> **2026-12-07 — nothing startable (guide 3.7.0).** A session with the pinned local toolchain
> installed re-checked the board: `M-6c` is ⛔ (`PD-5`), `M-10` and `W7-1` need `M-9` ✅, and
> phases 2–4 plus `REL-01` sit behind the global gate, so the only open unit is this gate
> item 5. It cannot be closed in scope: `legacy-c/src/main.c` prints no tick or frame time,
> `legacy-c/tests` are untimed regression harnesses, `legacy-c/**` is frozen and not in §7 of
> the task, and no frame time is instrumented on the Rust side either. Open decision `PD-6`
> records the three exits; the row stays 🟡 and the gate stays closed.
>
> **2026-12-07 — `PD-6` resolved as option A (`D-48`).** The user authorises the measurement
> task **`M-9b`**: it may add `legacy-c/tests/bench.c` plus one CMake target (the frozen
> sources are compiled, never edited) and a `--bench` flag next to `--selftest` in
> `crates/openstrike/src/main.rs`; the three-run table goes to `08_HIPOTESIS_PRUEBAS.md`.
> Tick and frame time compare the CPU loop only — no renderer on either side — and GPU frame
> pacing stays with `V-12`. `M-9` stays 🟡 until the table is in and Rust ≤ 1.10 × C.
>
> **2026-12-11 — `HULL-2` done (guide 3.10.1, repo `0.0.30`).** Steps 1–5 of the card:
> `collision::block_walls_checked` carries the overflow flag (`block_walls` is its wrapper with the
> same signature and result), `PhysPlayer::wall_overflows` counts the ticks that hit
> `BLOCK_MAX_CANDIDATES`, and `tests/hull.rs` gains the 1,300-triangle overflow test, the
> 900-triangle control and the corner test on the real `sala_prueba` box. The 14 golden traces and
> `EXPECTED_TRACE_HASH` are unchanged. **Deviation:** the card expected repo `0.0.26`, but `main`
> was already at `0.0.29` (frame stats `0.0.27`, two clippy fixes), so the PATCH bump is `0.0.30`.
> CI run `48876603455` on `b2c92aa` is green in all 15 jobs; build
> `v0.0.30_2026-12-11_run-48876603455`. Next unit in board order is `7c-1` (radar and kill feed,
> needs `7b` and `M-4`, both ✅).

> **2026-12-07 — gate closed (guide 3.8.0, repo `0.0.16`).** `M-9b` measured H-13 on the
> target hardware (i3-330M @ 2.13 GHz, 4 GB, Windows 10 19044): median 2.698 µs/tick Rust vs
> 6.549 µs/tick C (0.41×) and 2.641 µs/frame vs 6.487 µs/frame (0.41×), 7 runs each, well
> under the 1.10× threshold. Table in `08_HIPOTESIS_PRUEBAS.md` §2. **`M-9` is ✅**, so the
> global gate of `D-36` opens `PD-3` (user authorisation of phases 2–4), `W7-1` and `M-10`;
> the session that measured stopped there and started none of them.

---

## 5. Executable v1 — Phase 2 (22)

> **Open since 2026-12-08 — `PD-3` resolved as `D-49` by the user.** The game
> waves of `tareas/00_ORDEN_IMPLEMENTACION.md` §2 may now be executed, starting
> with `6b` in this table's order. `W7-1` stays ⛔ on the missing Windows 7
> environment and is still required before `M-10` and `REL-01`; `M-6c` stays
> behind `PD-5`.

| ID | Name | Depends on | Status | File |
|---|---|---|---|---|
| `6b` | Positional audio | `M-8` | ✅ | `tareas/fase2/6b_audio_posicional.md` |
| `7a-1` | TTF text | `M-7` | ✅ | `tareas/fase2/7a-1_texto_ttf.md` |
| `7a-2` | 2D shapes | `7a-1` | ✅ | `tareas/fase2/7a-2_formas_2d.md` |
| `7b` | Basic HUD | `7a-2`, `M-6` | ✅ | `tareas/fase2/7b_hud_basico.md` |
| `7c-1` | Radar and kill feed | `7b`, `M-4` | ✅ | `tareas/fase2/7c-1_radar_killfeed.md` |
| `7c-2` | Round timer and scoreboard | `7b`, `10a` | ✅ | `tareas/fase2/7c-2_timer_marcador.md` |
| `8a` | Weapon table | `06` | ✅ | `tareas/fase2/8a_tabla_armas.md` |
| `8b-1` | Bullet raycast | `8a`, `M-6` | ✅ | `tareas/fase2/8b-1_raycast.md` |
| `8b-2` | Damage | `8b-1`, `8a` | ✅ | `tareas/fase2/8b-2_dano.md` |
| `8b-3` | Recoil and spread | `8b-2`, `8a`, `8b-1` | ✅ | `tareas/fase2/8b-3_recoil_spread.md` |
| `8c` | Reload | `8a`, `8b-2` | ✅ | `tareas/fase2/8c_recarga.md` |
| `8d` | Inventory and weapon switching | `8a`, `8c` | ✅ | `tareas/fase2/8d_inventario.md` |
| `8e` | Health, death and respawn | `8b-2`, `M-4` | ✅ | `tareas/fase2/8e_salud_muerte.md` |
| `9a` | Grenade physics | `M-6` | ✅ | `tareas/fase2/9a_granadas_fisica.md` |
| `9b` | Grenade effects | `9a`, `8b-2`, `8e` | ✅ | `tareas/fase2/9b_granadas_efectos.md` |
| `10a` | Round phases and timer | `8e`, `M-4` | ✅ | `tareas/fase2/10a_rondas_fases.md` |
| `10b` | Economy and buying | `10a`, `8d` | ✅ | `tareas/fase2/10b_economia_compra.md` |
| `10c` | C4 bomb | `10a`, `M-4` | ✅ | `tareas/fase2/10c_bomba_c4.md` |
| `11` | Complete settings | `M-8`, `7a-1` | ✅ | `tareas/fase2/11_ajustes.md` |
| `12a` | 3D menu scene | `M-7`, `7a-1` | ✅ | `tareas/fase2/12a_menu_escena.md` |
| `12b` | Menu UI | `12a`, `11`, `7a-1`, `7a-2` | ✅ | `tareas/fase2/12b_menu_ui.md` |
| `12c` | Multiplayer menu | `12b`, `13a-3` | ✅ | `tareas/fase2/12c_menu_multiplayer.md` |

> `2b`, `5c` and `6a` (formerly in this table) are now in §3 as legacy
> completed; their Rust ports are `M-7`, `M-6` and `M-8`.

> **2026-12-08 — `6b` done (guide 3.9.1, repo `0.0.17`, first unit of `D-49`).**
> Positional audio inside `crates/openstrike/src/platform/audio.rs`: `Position`
> (the `Mix_SetPosition` angle 0–360 / distance 0–255 pair), the pure
> `angle_degrees`/`distance_value` helpers on `core::math` (`libm`), the fixed
> `channel_entity[32]` table behind `play_positioned`/`set_entity_position`/
> `release_entity`, and the per-material step/jump table with a default
> fallback. Interface and radio sounds keep using `play`, which registers no
> entity and is therefore never positioned; the whole surface is a no-op while
> audio is disabled (`D-39`). New `crates/openstrike/tests/audio_positional.rs`
> (dummy driver, 0 heap allocations for 64 repositionings and 8 positional
> plays) plus unit tests for the maths, the wrap at 0/360, the material names
> and the disabled instance. No value of `06` and no invariant moved. Next unit
> in board order is `7a-1` (TTF text, `M-7` ✅).
>
> **2026-12-08 — `7a-1` done (guide 3.9.2, repo `0.0.18`, CI run `48057731926` green,
> build `v0.0.18_2026-12-08_run-48057731926`).** TTF text in
> `crates/openstrike/src/renderer/text.rs`: the `SDL2_ttf` context sits in a
> `OnceLock`, so `Font<'static, 'static>` is an ordinary owned field — no
> self-referential struct and no `unsafe` outside `platform/gl.rs`. One
> `Rajdhani-Regular.ttf` (OFL 1.1, credited in `assets/fonts/CREDITS.md`) at 20 pt,
> `render(text).blended` → `PixelFormatEnum::RGBA32` → rows copied with the SDL
> pitch into a fixed 512×128 staging buffer → one `GL_NEAREST` +
> `GL_CLAMP_TO_EDGE` texture per line, drawn as a `GL_TRIANGLE_STRIP` of one static
> unit quad under an orthographic projection with the origin at the top left. A
> fixed cache of 32 lines (`MAX_CACHED_TEXT_LEN` 48, LRU) answers a repeat with four
> uniforms and one draw call and **zero** allocations; a line wider than 512 px or
> taller than 128 px is refused instead of breaking the 512×512 rule. A missing font
> or a missing `SDL2_ttf` only warns (`available() == false`, every call a no-op),
> and the 2D state (depth and culling off, `SRC_ALPHA` blending) is restored by hand
> because GL 2.1 has no `glPushAttrib` in this path. New wrappers in
> `platform/gl.rs`: `create_float_buffer`, `enable_float_vertex_attribute`,
> `disable_vertex_attribute`, `set_float4`, `draw_triangle_strip`,
> `configure_text_state`, `restore_world_state`, `create_text_texture`;
> `renderer::Renderer` gains `draw_text`, `measure_text` and `text_stats`.
> `tests/gl_smoke.rs` draws a line over the test room and asserts the repaint inside
> the quad, `misses` 1 / `hits` 10 for eleven draws, 0 allocations over ten cached
> draws, one texture for a new line and an unchanged `LiveObjects` afterwards. No
> value of `06`, no invariant, no tick rate and no frequency moved. `main.rs` is
> outside the scope, so wiring the HUD stays with `7b`. Next unit in board order is
> `7a-2` (2D shapes, `7a-1` ✅).
>
> **2026-12-08 — `7a-2` done (guide 3.9.3, repo `0.0.19`, third unit of `D-49`).**
> 2D shapes in `crates/openstrike/src/renderer/draw2d.rs` (new): one GLSL 1.20
> solid-colour program over a fixed interleaved `Box<[f32]>` (position + RGBA,
> 4 096 vertices = 682 quads = 96 KiB) allocated once. `rect`, `border`, `line`
> and `bar` only append triangles; `flush` uploads the batch once and draws it
> with **one** `glDrawArrays`, so a whole panel layer costs one draw call, not one
> per rectangle. `bar` draws its background and clamps the fraction to `0..=1`
> (0 draws the background alone); a border clamps its thickness to half the
> smaller side and drops the side quads when no inner gap is left. The projection
> is the pixel one of `7a-1` with the origin at the top left — one unit is one
> pixel at every drawable size, so an element covers the same pixels at 1280×720
> and 1024×768 — and is repeated in `draw2d.rs` because `text.rs` is outside §7.
> Geometry stays pure and unit-tested (`rect_quad`, `border_quads`, `line_quad`,
> `bar_fill`, `Quad::area`); `platform/gl.rs` gains
> `create_dynamic_float_buffer`, `upload_floats` and the public
> `enable_interleaved_vertex_attribute` (the map and text wrappers now call it
> with their own offset); `Renderer` gains `begin_2d`, `end_2d` (flush +
> `restore_world_state` + draw-call accounting) and `shapes()`. `tests/gl_smoke.rs`
> draws a panel, its border, a half-full bar and a separator: 8 quads → 1 draw
> call, no new GL object, one pixel of each primitive at its layout position, a
> pixel outside them unchanged and **0** allocations over 60 frames. No value of
> `06`, no invariant, no tick rate and no frequency moved. CI run `48071357973`
> on `2f671a5` is green in all 15 jobs (the first run, `48068299172`, failed
> only `GL smoke` because the test never closed the batch; fixed in `2f671a5`),
> build `v0.0.19_2026-12-08_run-48071357973`. Next unit in board order is `7b`
> (basic HUD, needs `7a-2` and `M-6`, both ✅).
>
> **2026-12-08 — `7b` done (guide 3.9.4, repo `0.0.20`, fourth unit of `D-49`).** Basic
> HUD. `crates/openstrike-core/src/hud_state.rs` (new) is the read-only state one interface
> frame draws — `hp`/`hp_max`, `armour`/`armour_max` (`u8`), `money` (`u16`, the range of
> `DINERO_INICIAL`/`DINERO_MAXIMO`), `ammo_mag`/`ammo_reserve` (`u8`, the `cargador`/
> `reserva` of `DatosArma`), the weapon name (`FixedStr<24>`), the crouch flag of the
> physics, the `HudPhase` of `10a` (`None` until it exists) and the C4 flag of `10c` — plus
> the two pure timers: `Crosshair` (opens with speed and shots at 3 px/tick, closes at
> 2 px/tick, resting gap 4 px, widest 20 px of a 26 px defensive ceiling) and
> `DamageFlash` (16 ticks = 0.25 s, linear fade from 0.42). `format_i32` writes every
> number into a `FixedStr` on the stack, so no `format!` runs in the loop, and
> `HudState::tick` moves only the timers: the HUD never writes the state.
> `crates/openstrike/src/renderer/hud.rs` (new) draws the bottom bar, its frame line, both
> bar tracks and fills, the four arms of the crosshair, the C4 panel and the full-screen
> flash in **one** draw call of the `7a-2` batch, plus one per cached text line of `7a-1`
> (8 calls for a full frame, of the 150 budget); `HudLayout` anchors everything to the
> bottom edge so the layout lands on the same pixels at 1280×720 and 1024×768, and
> `crosshair_arms` keeps the middle of the screen free to aim. `main.rs` feeds the state
> from the confirmed state (the crouch flag of `M-6` and the horizontal speed of the tick)
> and draws it after the world frame; no weapon (`8b-1`), health rule (`8e`), round (`10a`)
> or bomb (`10c`) exists, so the phase, the flash and the C4 stay empty in the game and the
> rest comes from the documented stub (`HudState::stub`: 800 money and the AK-47 30/90 of
> the VERIFIED row of `06`, plus two 100-point full-bar scales that `8e` replaces).
> `core/tests/no_alloc.rs` gains the HUD scenario (1 000 ticks of state, timers and
> formatting with 0 allocations) and `tests/gl_smoke.rs` draws the HUD over the test room
> (the bar, the health bar, a crosshair arm and the C4 panel paint the pixels they own,
> the middle of the crosshair stays clear, the flash paints the screen and disappears
> after its 16 ticks, 60 steady frames allocate nothing). The two module declarations the
> new files need (`pub mod hud_state;` in `core/src/lib.rs`, `pub mod hud;` in
> `renderer/mod.rs`) are one line each and are outside §7 of the task; recorded in its
> Result. No value of `06`, no invariant, no tick rate and no frequency moved. Next unit
> in board order is `7c-1` (radar and kill feed, needs `7b` and `M-4`, both ✅).
>
> **2026-12-12 — `8b-1` done (guide 3.10.4, repo `0.0.33`, seventh unit of `D-49`).** Bullet trace.
> New `core/src/weapons/raycast.rs`: `raycast_bullet(broadphase, targets, origin, direction,
> max_dist, ignore_id, &mut hit) -> bool` reuses `collision::closest_hit` (broadphase grid, nearest
> triangle of `M-5`) and adds an axis-aligned slab test for the player boxes (`PlayerBox`: id, feet,
> crouch flag; `PLAYER_RADIUS` half-width, the 72/36 u heights of `06`). `RaycastHit` carries
> `kind` (`RaycastKind::Map` / `Player`), `entity`, `point`, `normal`, `distance` (world units) and
> `triangle`. The nearest of both kinds wins; the map wins a tie and two boxes resolve in slice
> order, so the tree order cannot change a shot. The shooter is skipped by `ignore_id`, a box the
> ray starts inside is not a hit, and a miss clears the hit to `NO_ENTITY`/`NO_TRIANGLE`. No damage
> (`8b-2`), spread (`8b-3`), penetration, effect or sound. `pub use` in `weapons/mod.rs` only: no
> other file is touched, so `main.rs` still has no shot. Tests: `core/tests/raycast.rs` (9: wall
> point and normal, floor `+Y`, player id, crouch box passes a 50 u shot, nearest of both kinds, a
> short shot clears the hit, empty map and a NaN box, 2 000 random rays equal to the brute-force
> grid, 1 000 traces with **0** allocations), 3 unit tests in `raycast.rs` and one doc example; the
> whole `openstrike-core` suite is green (53 unit + 12 integration files, golden traces unchanged).
> Local gates on the `x86_64-pc-windows-gnu` target of the pinned `nightly-2026-10-14`:
> `clippy --all-targets -- -D warnings` clean and `cargo test -p openstrike-core` green; the MSVC
> linker is absent on this machine (`AGENTS.md` §6), so the official verdict is CI: run
> `48950495634` on `d7b74e6` is **green in all 15 jobs**; build
> `v0.0.33_2026-12-12_run-48950495634`. No `06` value, invariant, tick rate or frequency moved. Next
> unit in board order is `8b-2` (damage, needs `8b-1` ✅ and `8a` ✅).
>
> **2026-12-12 — `8b-2` done (guide 3.10.5, repo `0.0.34`, eighth unit of `D-49`).** Damage.
> New `core/src/weapons/damage.rs`: `calculate(weapon, zone, distance, armour, helmet) -> DamageResult`
> is pure and total. `HitZone` (head, body, legs): head is the `head_damage` row of `06`, body is
> `body_damage` and legs are 0.75 of it — the table already holds the "≈ 4× body" value, so no
> second multiplier is applied. Distance fall-off is one application per 500 u of a per-category
> range modifier (pistol 0.85, SMG 0.84, rifle 0.97, shotgun 0.70, LMG 0.97; knife and C4 none),
> evaluated as the whole power of every completed step plus a straight line inside it (no platform
> maths library, so Miri runs it). Armour: the `penetracion` column sets the fraction that reaches the health
> (1 → 0.50, 2 → 0.70, 3 → 0.85), the armour spends 0.5 points per absorbed point, a head hit is
> protected only with the helmet, and an armour too small absorbs 2 per point, breaks and lets the
> rest through. `DamageResult` carries `damage`, `armour_used`, `absorbed`, `zone`, `hit_armour`
> and `armour_broken`; HP, death and respawn stay with `8e`. A non-finite distance is a no-damage
> result and a negative one counts as 0. The fall-off, penetration and armour curves are TUNING:
> `06` leaves them to this task; recorded in `sistemas/05_ARMAS_GRANADAS.md` §4. Tests:
> `core/tests/damage.rs` (14, with the mutation check: changing `ARMOUR_COST_SCALE` fails three of
> them) and 3 unit tests in `damage.rs`; `no_alloc` is unchanged because the module adds no
> per-tick code. `pub mod damage;` plus the re-exports in `weapons/mod.rs` are outside §7 of the
> card (one line per module, like `7b`/`7c-1`) and are recorded. No `06` value, invariant, tick
> rate or frequency moved. The first run (`48956101883`) failed only `Miri (UB check)`:
> `libm::powf` is inline assembly on x86, so the fall-off is now the whole power of every
> completed 500 u step plus a straight line inside it. CI run `48957318545` on `8cbbf2d` is green
> in all 15 jobs; build `v0.0.34_2026-12-12_run-48957318545`. Next unit in board order is `8b-3`
> (recoil and spread, needs `8b-2`, `8a` and `8b-1`, all ✅).
>
> **2026-12-12 — `8b-3` done (guide 3.10.6, repo `0.0.35`, ninth unit of `D-49`).** Recoil and
> spread. New `core/src/weapons/recoil.rs`: `RecoilPattern` holds `RECOIL_PATTERN_MAX` 30 yaw and
> pitch increments per weapon and `step(k)` returns the **sum** of the increments `0..=k`, so the
> first shot of a burst is accurate (step 0 is zero) and automatic fire climbs; a step past the
> pattern keeps the last one. The AK-47, the M4A4, the Desert Eagle, the sniper rifles and the LMGs
> have their own learnable pattern, every other weapon takes the one of its category, and the knife
> and the C4 have none. `spread_degrees(weapon, speed, airborne, crouched, shots)` is the cone: the
> base spread of the category (0.10° rifle … 1.00° shotgun) plus a speed term (2.5° at
> `SPEED_SPREAD_REFERENCE` 250 u/s), plus 0.25° per earlier shot capped at 1.5°, plus `SPREAD_AIR`
> 5° and the full speed term in the air, times `SPREAD_CROUCH_SCALE` 0.75 while crouched, clamped
> to `SPREAD_MAX` 12°. `shot_direction(...)` applies the step and a cone drawn from xorshift32 on
> `recoil_seed(server_tick, player_id)`, with the pitch clamped to 89°; `Recoil` keeps the burst and
> a 32-tick (0.5 s) idle timer that restarts it, so the pattern recovers. No `rand` crate, no
> `f64`, no allocation, no `unsafe`; trigonometry stays on `core::math`. Tests: 11 in
> `core/tests/recoil.rs` (including the `H-19` hash of 1,000 shots and 1,000 shots at 0
> allocations) and 5 unit tests; the mutation check (non-zero first increment) fails three of them.
> Local gates on the `x86_64-pc-windows-gnu` target of the pinned `nightly-2026-10-14`: clippy
> `--all-targets -- -D warnings` clean and the whole `openstrike-core` suite green (61 unit tests
> plus the integration files, golden traces unchanged). The pattern and spread numbers are TUNING
> values recorded in `sistemas/05_ARMAS_GRANADAS.md` §5. No `06` value, invariant, tick rate or
> frequency moved. Next unit in board order is `8c` (reload, needs `8a` and `8b-2`, both ✅).
>
> **2026-12-12 — `8c` done (guide 3.10.7, repo `0.0.36`, tenth unit of `D-49`).** Reload.
> New `core/src/weapons/reload.rs`: `WeaponState` (`Ready`, `Drawing`, `Reloading`,
> `Switching`) and `Reload`, a 12 B `Copy` state of the weapon, the ammo and the phase
> timer. Every phase counts ticks at 64 Hz: `start()` begins a reload, `tick()` fills the
> magazine at the end of `RELOAD_TICKS[weapon]`, `cancel()` drops the phase after a switch or
> a death, and `switch_to(weapon)` spends `SWITCH_TICKS` switching plus `DRAW_TICKS` drawing
> before the weapon can fire. `consume_round()` spends one round and returns false in every
> busy phase, so the machine itself forbids a shot during a draw, a reload or a switch; the
> transfer moves `min(missing, reserve)` rounds, so it never creates ammo and never passes
> the `cargador` of `06`. A full magazine, an empty reserve, the knife and the C4 start no
> reload. `RELOAD_TICKS` has one value per weapon (2.2 s pistols 141 ticks … AK-47 160, AWP
> 237, LMGs 365; knife and C4 at 0); `DRAW_TICKS` 12 and `SWITCH_TICKS` 26 are TUNING values
> of this task (`06` has no reload column), recorded in `sistemas/05_ARMAS_GRANADAS.md` §6.
> Tests: 12 in `core/tests/reload.rs` (the busy phases, the transfer, the reserve that runs
> out, the tick-exact timers, the death and the switch, every weapon with a magazine, the
> module functions, the 12 B state and 1,000 reloads at **0** allocations) and 5 unit tests.
> The session machine has no MSVC linker (`AGENTS.md` §6) and the MinGW import libraries
> cannot link the MSVC std, so the module and its tests were type-checked with
> `rustc --emit=metadata` against a stub of the `8a` table; the real crate is verified by CI.
> CI run `48969416942` (all 15 jobs green, Miri included); build
> `v0.0.36_2026-12-12_run-48969416942`. No `06` value, invariant, tick rate or
> frequency moved. Next unit in board order is `8d` (inventory and switching, needs `8a` ✅
> and `8c` ✅).
>
> **2026-12-13 — `8d` done (guide 3.10.9, repo `0.0.37`, eleventh unit of `D-49`).**
> Inventory and weapon switching. New `core/src/weapons/inventory.rs`: `Slot` (primary, secondary,
> knife, grenades, C4 in the order of keys 1–5, with `key()`, `label()`, `from_index` and the
> category rule `accepts`) and `Inventory` — the five slots, the slot in hand and the switch
> timer, all fixed arrays and ticks at 64 Hz. Each owned weapon keeps its **own** `Reload` state of
> `8c`, so the magazine, the reserve and the phase survive a switch; a switch cancels the reload of
> the weapon left behind (`Reload::cancel`) and creates no ammo, and the transition is
> `SWITCH_DRAW_TICKS` 38 (the `SWITCH_TICKS` 26 plus the `DRAW_TICKS` 12 of `8c`, 0.59 s).
> `can_fire`/`consume_round`/`start_reload` refuse the trigger during the transition, `equip`
> refuses a weapon of the wrong category (host API of `13d-2`), `validate_switch` is the host check
> of a switch, `cycle` is the wheel (skips empty slots, wraps) and `write_hud` fills the weapon and
> the ammo of `HudState`. The grenade slot accepts nothing because no `WeaponId` is a grenade
> (`9a`). `main.rs` maps keys 1–5 and `Event::MouseWheel` to the switches and feeds the HUD from
> the inventory; the starting loadout (AK-47, Glock-18, knife) is a TUNING placeholder of the demo
> loop that `10b` replaces, and no value of `06` moves. Dropping and picking up stay with `8f`
> (v1.1). Tests: 10 in `core/tests/inventory.rs` (the five keys, the category rule, the empty slot,
> no firing during the switch, the ammo kept per weapon, the cancelled reload, the wheel, the HUD
> fields, the host validation, 1 000 switches at **0** allocations) and 9 unit tests in
> `inventory.rs`. `pub mod inventory;` and the re-exports of `weapons/mod.rs` are outside §7 of the
> card (one line per module, like `7b`/`7c-1`/`8a`/`8c`) and are recorded in its Result. Local
> gates on the `x86_64-pc-windows-gnu` target of the pinned `nightly-2026-10-14`: clippy
> `--all-targets -- -D warnings` clean, the whole `openstrike-core` suite green (75 unit tests plus
> the integration files, golden traces unchanged) and `cargo check -p openstrike --bins` clean. CI run
> `49177997680` on `959b294` is green in all 15 jobs (Miri included); build
> `v0.0.37_2026-12-14_run-49177997680`. The first push (`1e23d43`) failed only `Generate lockfile`
> because `Cargo.lock` still carried `0.0.36`; `959b294` fixes the two lines. Next unit in board order
> is `8e` (health, death and respawn, needs `8b-2` ✅ and `M-4` ✅).
>
> **2026-12-15 — `9a` done (guide 3.10.11, repo `0.0.40`, thirteenth unit of `D-49`).** Grenade
> flight. New `core/src/game/grenades.rs`: `GrenadeKind` (the six rows of `06` with their
> `duracion_s` 0/3/18/7/7/15), `Grenade` (`position`, `velocity`, `kind`, `state`, `timer_ticks`,
> `Copy`) and the fixed `Grenades` table of `GRENADE_SLOTS` 16 with `throw`/`throw_from_camera`/
> `tick`/`remove`/`clear`. `Grenade::tick` is the exact pattern of `06`: `vel.y -= SV_GRAVITY ·
> 0.5 · TICK_DT`, the segment of the tick swept with `collision::closest_hit` (so a fast grenade
> cannot cross a thin wall or the floor), then a reflection on the face normal scaled by
> `BOUNCE_COEFFICIENT` 0.45 with the position unchanged, as in `06`. A walkable hit that leaves
> less than `REST_SPEED` 30 u/s sets `Resting` and stops the integration, so a grenade on the
> floor does not vibrate. A full table **rejects** the 17th throw and counts it instead of
> recycling a live grenade (the card allows either; the choice is documented). `REST_SPEED`,
> `THROW_SPEED` 750 u/s and `THROW_FORWARD_OFFSET` 16 u are TUNING values recorded in
> `sistemas/05_ARMAS_GRANADAS.md` §8; no value of `06` moves. **Finding:** `06` has no fuse row
> (`GRANADA_HE` has `duracion_s` 0, which cannot be a fuse), so `9a` implements no fuse; the
> timer is the effect lifetime of `06` that `9b` reads. Tests: 10 in
> `core/tests/grenades_physics.rs` (the parabola tick by tick, the 0.45 bounce ratio, the rest
> state, 6 000 u/s that does not cross the floor or the wall, the 16-slot cap, the six kinds,
> the `H-19` hash `1_030_839_618_050_519_675` and 16 grenades × 1 000 ticks at **0**
> allocations) and 8 unit tests. Local gates on `x86_64-pc-windows-gnu` of the pinned
> `nightly-2026-10-14`: clippy `--all-targets -- -D warnings` clean and the whole
> `openstrike-core` suite green (91 unit tests plus the integration files, golden traces
> unchanged). `main.rs` is outside §7, so the demo has no throw key yet. CI run
> `49433386622` on `4a99f72` is green in all 15 jobs (Linux and Windows printed the same
> `H-19` hash); build `v0.0.40_2026-12-15_run-49433386622`. Next unit in board order is `9b`
> (grenade effects, needs `9a` ✅, `8b-2` ✅ and `8e` ✅).
>
> **2026-12-15 — `9b` done (guide 3.10.12, repo `0.0.41`, fourteenth unit of `D-49`).** Grenade
> effects. New `core/src/game/grenade_effects.rs`: the six rows of `06` as constants (HE 350 / 98,
> flash 500 / 3 s, smoke 144 / 18 s, fire 120 / 40 / 7 s, decoy 15 s), the pure `he_damage`
> (linear fall-off through `8e::explosion_damage`), `fire_damage`, `flash_strength` (angle ×
> distance, 0 behind the viewer or past the radius) and `flash_ticks` (bounded to 3 s), plus the
> fixed `GrenadeEffects` table with 16 smoke, 16 fire, 16 decoy and 16 blindness slots,
> `activate`, `flash`, `tick`, `blocks_vision` (sphere test, cheap), `decoy_distracts`,
> `decoy_pulse` and rejection counters. `Fire` and `Decoy` pulse in ticks, `Blindness` fades to
> zero; all state is `Copy` and allocates nothing. New `app/src/renderer/effects.rs`: one
> translucent square per active smoke/fire/decoy projected with the frame camera plus the
> full-screen blindness overlay, all in one shape batch (one draw call) with pure
> `project_point`/`pixel_radius` helpers. TUNING values: fire pulse interval 64 ticks, decoy
> radius 1 024 u and sound interval 16 ticks. Tests: 7 in `core/tests/grenade_effects.rs`
> (including 1 000 ticks at **0** allocations), 3 unit tests in `grenade_effects.rs` and 3 in
> `renderer/effects.rs`; the whole `openstrike-core` suite is green (95 unit tests plus every
> integration file, golden traces unchanged) and `no_alloc` passes. **Deviation:** `pub mod
> effects;` in `app/src/renderer/mod.rs` is one line outside §7 (as in `7b`/`7c-1`); `main.rs`
> and `gl_smoke.rs` are outside §7, so the demo loop does not draw the effects yet and the GL
> smoke block was not extended. CI run `49681335094` on `2a298f1` is green in all 15 jobs; build
> `v0.0.41_2026-12-16_run-49681335094`. Next unit in board order is `10a` (round phases and timer,
> needs `8e` ✅ and `M-4` ✅).
>
> **2026-12-16 — `7c-2` done (guide 3.10.14, repo `0.0.43`, sixteenth unit of `D-49`).** Round
> timer and scoreboard. `HudState` gains `round_ticks_left: u32`, `ct_score: u8`, `t_score: u8`
> and `bomb_ticks_left: u32`, plus `read_rounds(&mut self, &Rounds)` that copies the phase, the
> phase timer and both scores from `10a` without ticking or editing the machine; `HudState::tick`
> still moves only the crosshair, the flash and the kill feed. The pure stack formatters
> `format_timer(ticks, out)` (`M:SS`, seconds rounded up so one tick reads `0:01`) and
> `score_line(state, scratch, out)` (`CT n — n T`) allocate nothing (`HUD_TIMER_MAX` 12,
> `HUD_SCORE_MAX` 24). `renderer/hud.rs` draws the round timer under the phase pill
> (`HUD_TIMER_Y` 42), the score under it (`HUD_SCORE_Y` 68) and the bomb timer inside the C4
> panel (now 66×56 with `HUD_BOMB_LABEL_Y` 4 and `HUD_BOMB_TIMER_Y` 30) while `bomb_active`;
> none of the new lines is measured or drawn while `phase` is `HudPhase::None`, so the `7b`
> placeholder and the `gl_smoke` steady frame keep their cost. No value of `06`, invariant, tick
> rate or frequency moved. Tests: unit tests in `hud_state.rs` for the `M:SS` formatting (0, 1,
> 64, 65, the phase times and the 40 s bomb), the score line, `read_rounds` leaving `Rounds`
> unchanged, and the timer following the freeze → buy countdown without restarting; one layout
> test in `hud.rs`; the `openstrike-core` suite and `no_alloc` are green. `main.rs` is outside
> §7, so the game loop does not call `read_rounds` yet and the C4 fields stay with `10c`. CI run
> `49759520671` on `1b0794c` is green in all 15 jobs; build
> `v0.0.43_2026-12-16_run-49759520671`. Next unit in board order is `10b` (economy and buying,
> needs `10a` ✅ and `8d` ✅).
>
> **2026-12-16 — `10b` done (guide 3.10.15, repo `0.0.44`, seventeenth unit of `D-49`).** Economy
> and buying. New `core/src/game/economy.rs`: the `06` constants (`START_MONEY` 800, `MAX_MONEY`
> 16 000, `WIN_BONUS` 3 250, `WEAPON_KILL_BONUS` 300, `KNIFE_KILL_BONUS` 1 500, `PLANT_BONUS`
> 300, `LOSS_BONUS` `[1 400, 1 900, 2 400, 2 900, 3 400]`), the `Copy` `Economy` (balance and loss
> streak) with `add` (clamped to `0..=16 000`), `spend`, `can_afford`, `award_win` (resets the
> streak), `award_loss` (streak saturates at index 4), `award_kill` (knife or firearm), `award_plant`,
> `reset` and `write_hud`; `BuyCategory` (pistols, SMGs, rifles, shotguns, LMGs, equipment) with
> `items` into a fixed array of 11, `BuyItem` (`Weapon` or `Equipment`) whose weapon price comes
> from `weapons::table::weapon_price`, never from a second list, `Equipment` (armour, helmet, kit,
> six grenades) with TUNING prices, `BuyConditions` (buy phase, buy zone, free slot) and `BuyError`
> (`PhaseClosed`, `OutsideBuyZone`, `NoSlot`, `SlotOccupied`, `InsufficientFunds`); `validate`,
> `buy` and the host entry `buy_weapon(&mut Inventory, WeaponId, BuyConditions)` that spends the
> table price and equips through `8d`. New `app/src/renderer/buy_menu.rs`: the simple menu panel
> over the HUD (title with the balance, six tabs, one row per item with its table price, selected
> row and tab highlight in one shape batch, colour by affordability), closed by default. No value
> of `06`, invariant, tick rate or frequency moved; the equipment prices are TUNING recorded in
> `sistemas/06_RONDAS_ECONOMIA_C4.md` §10. Tests: 10 in `core/tests/economy.rs` (the `06` values,
> the clamp at both ends, the win/loss bonuses, kills and plant, the single price source, zone and
> phase through `Rounds::can_buy`, money and slot, the AWP purchase, the HUD balance and 1 000
> turns at **0** allocations), 6 unit tests in `economy.rs` and 5 in `buy_menu.rs`. `pub mod
> buy_menu;` in `app/src/renderer/mod.rs` is one line outside §7 (as in `7b`/`9b`) and is recorded
> in the card Result. `main.rs` is outside §7, so the demo loop does not open the menu yet. CI
> run `49771471217` on `a9c690b` is green in all 16 jobs; build
> `v0.0.44_2026-12-16_run-49771471217`. Next unit in board order is `10c` (C4 bomb, needs `10a`
> ✅ and `M-4` ✅).
>
> **2026-12-16 — `10c` done (guide 3.10.16, repo `0.0.45`, seventeenth unit of `D-49`).** C4
> bomb. New `core/src/game/bomb.rs`: `Bomb` with `Carried -> Planted -> Exploded/Defused`,
> the values of `06` in 64 Hz ticks (`PLANT_TICKS` 192 = 3 s in site A/B, `BOMB_TIMER_TICKS`
> 2 560 = 40 s, `DEFUSE_TICKS` 640 = 10 s, `DEFUSE_KIT_TICKS` 320 = 5 s);
> `DEFUSE_KEEPS_PROGRESS = false` (`D-42`, still provisional under `PD-4`); `validate_plant`
> (`NotTerrorist`, `Dead`, `OutsideBombSite`); `BombInput` (team, alive, pos, keys, move, kit)
> and `BombEvents::apply` into `RoundInput` so `10a` ends the round with `BombExploded` or
> `BombDefused`; `RoundReset` resets the C4 to the T team at round start; explosion damage via
> `health::explosion_damage` (radius 500, damage 500 TUNING). `HudState` gains `bomb_defusing`,
> `bomb_progress` and `read_bomb(&Bomb)`. Tests: 11 in `core/tests/bomb.rs` (including 0
> allocations and the `Rounds` victory integration). No value of `06`, invariant, tick rate or
> frequency moved. CI run `49791560436` on `7d977df` is green in all 16 jobs; build
> `v0.0.45_2026-12-16_run-49791560436`. Next unit in board order is `11` (settings, needs `M-8` ✅ and `7a-1` ✅;
> note that `PD-4` still asks the user to confirm `D-42`).
>
> **2026-12-16 — `11` done (guide 3.10.17, repo `0.0.47`, eighteenth unit of `D-49`).**
> Complete settings. New `core/src/settings.rs`: `Settings` (video resolution/fullscreen/vsync,
> master and effects volume, mouse sensitivity/invert/raw, the 12 rebindable `Action`s with the
> stable `KEY_NAMES` table, crosshair size/colour/style, player name/port/last IP), the own
> `key=value` parser and serializer, `normalize` that resets out-of-range values to defaults,
> `rebind` with duplicate-key swap, and `load`/`save` of `config/settings.cfg` (temporary file
> + rename). New `app/src/ui/settings_screen.rs`: the settings panel over the game with six
> tabs, one shape batch and stack-formatted lines. `main.rs` loads the settings at start-up,
> opens the screen with ESC, applies the resolution, sensitivity, inversion and volumes, and
> saves on close and at exit; `Renderer::resize` rebuilds the perspective for the drawable
> size. Tests: 9 in `core/tests/settings.rs`, 2 unit tests in `settings.rs` and 5 in
> `settings_screen.rs`; the `fuzz_settings` target and its 60 s `fuzz-smoke` step. No value of
> `06`, invariant, tick rate or frequency moved. CI run `49835490228` green; build
> `v0.0.47_2026-12-16_run-49835490228`. Next unit in board order is `12a` (3D menu
> scene, needs `M-7` ✅ and `7a-1` ✅).
>
> **2026-12-16 — `12a` done (guide 3.10.18, repo `0.0.48`, nineteenth unit of `D-49`).**
> 3D menu scene. New `app/src/ui/state.rs`: `AppState` (`Menu` default ↔ `Game`) with
> `StateEvent::StartGame`/`ReturnToMenu` and an `apply` that ignores unrelated or repeated
> events. New `app/src/ui/menu_scene.rs`: `MenuScene` with an allocation-free frame-time
> orbital camera (radius 100, height 96 around `(0, 40, 0)`, 6°/s via `openstrike_core::math`,
> steps clamped to 0.25 s, wrapped at 360°) under `MENU_SCENE_DRAW_CALL_BUDGET` 10 and
> `MENU_SCENE_PATH` `assets/maps/menu_scene.json`. New light map `assets/maps/menu_scene.json`
> (8 faces, 66 vertices, 8 materials). `main.rs` starts in `Menu` with only the menu map
> loaded and no simulation; `Enter`/`Space` lazy-loads the complete game map and `Simulation`
> on `Menu -> Game`, `Backspace` drops it and reloads the menu map; `Menu` runs no ticks and
> draws only the orbital scene, while `Game` keeps the 64 Hz loop, HUD, settings and F3.
> Tests: 2 unit tests each in `state.rs` and `menu_scene.rs`; `gl_smoke` menu block (lighter
> than the test room, budget respected, 60 frames at 0 allocations, motion, pixels, state
> both ways); `menu_scene.json` in `map_validation`. `gl_smoke.rs` and `map_validation.rs`
> are recorded as outside-§7 deviations in the card Result. No value of `06`, invariant,
> tick rate or frequency moved. CI run `49850107031` green on `2ee1486`; build
> `v0.0.48_2026-12-16_run-49850107031`. Next unit in board order is `12b` (menu UI, needs
> `12a` ✅, `11` ✅, `7a-1` ✅ and `7a-2` ✅).
>
> **2026-12-17 — `12b` done (guide 3.10.19, repo `0.0.49`, twentieth unit of `D-49`).**
> Menu UI. New `app/src/ui/menu.rs`: `MainMenu` side panel with the four `MenuAction`
> buttons (Play, Settings, Credits, Quit), a visible focus/hover highlight, keyboard
> navigation (arrows/WASD move, Enter/Space activate, auto-repeat ignored), mouse hover
> and left click, the fixed credits overlay (`CREDITS_LINES`: GPLv3, SDL2, OpenGL,
> Rajdhani font, authors) and the pure `MenuLayout` rebuilt from the drawable size so the
> focus survives a resolution change and the panel aligns at 1280×720 and 1024×768.
> `main.rs` wires the four actions: Play loads the game map and `Simulation`, Settings
> opens the screen of `11` over the menu scene and returns on Escape, Credits toggles the
> overlay (Escape or a click closes it), Quit ends the loop cleanly, `Game -> Menu`
> resets the focus to Play. One shape batch plus cached text lines, zero allocations in
> steady frames. Tests: 4 unit tests in `menu.rs`,
> `menu_keys_move_the_focus_and_activate_without_repeat` in `main.rs`, and `gl_smoke`
> pixel, budget, focus and zero-allocation checks at 1280×720 and 1024×768. `gl_smoke.rs`
> is recorded as an outside-§7 deviation in the card Result. The first run
> (`49944051956`, `a10fc16`) failed the new credits test in Linux/Windows/ASan and
> `close_credits` as dead code in GL smoke; both fixed in `961e9c7`. No value of `06`,
> invariant, tick rate or frequency moved. CI run `49945785186` green on `961e9c7`; build
> `v0.0.49_2026-12-17_run-49945785186`. Next startable unit in board order is `13a-1`
> (ENet integration, no dependency; `12c` waits for `13a-3`).
>
> **2026-12-16 — `10a` done (guide 3.10.13, repo `0.0.42`, fifteenth unit of `D-49`).** Round
> phases and timer. New `core/src/game/rounds.rs`: `RoundPhase` (`Freeze`, `Buy`, `Active`,
> `Post`), `Rounds` with the phase timer in 64 Hz ticks from `06` (`FREEZE_TICKS` 448, `BUY_TICKS`
> 1 280 as the first 20 s of the 1:55 round, `ACTIVE_TICKS` 6 080), the five `RoundResult`
> values with their `winner()`, the best-of-30 score (`ROUNDS_TO_WIN` 16, `MAX_ROUNDS` 30), the
> side swap at the start of round 16 (`SIDE_SWAP_ROUND` 16, `side_for`), the `RoundReset` trait
> (players, grenades, bomb) with `NullReset` as the documented no-op, the fixed `RoundEvent`
> queue drained with `pop_event` for the reliable round event of the host, the query API
> (`phase`, `hud_phase`, `phase_ticks_left`, `round`, `ct_score`, `t_score`, `swapped`,
> `result`, `is_match_over`, `match_winner`, `can_buy`, `round_ticks_left`) and `start`/
> `tick(input, reset)`. `POST_TICKS` 320 (5 s) is TUNING because `06` defines no `POST` time;
> recorded in `sistemas/06_RONDAS_ECONOMIA_C4.md` §9. `game/mod.rs` re-exports the module; the
> `HudPhase` of `7b` maps `Active` to `Live`. Tests: 10 in `core/tests/rounds.rs` (exact phase
> durations, the five results, score and 16-round match end, side swap on round 16, reset
> through the host callback with HP, spawns, grenades and bomb, the event queue, a full match
> at **0** allocations, plus helper units) and 3 unit tests in `rounds.rs`. No value of `06`,
> invariant, tick rate or frequency moved. CI run `49750747185` on `3a40b2d` is green in all 15
> jobs; build `v0.0.42_2026-12-16_run-49750747185`. Seven red runs of the same patch were fixed
> before it (missing `Default` derive, `Rounds` not `Copy`, test assumptions), listed in the card
> Result. Next unit in board order is `7c-2` (round timer and scoreboard, needs `7b` ✅ and `10a` ✅).
>
> **2026-12-14 — `8e` done (guide 3.10.10, repo `0.0.38`, twelfth unit of `D-49`).** Health, death
> and respawn. New `core/src/game/health.rs`: `Health` is four bytes of `Copy` state (`hp`,
> `armour`, `helmet`, `dead`); `apply_damage(&DamageResult) -> bool` spends the `armour_used` that
> `8b-2` charged, subtracts the damage, saturates both at 0 and returns `true` on the death tick
> only, so a corpse takes nothing and the death is reported once; the helmet leaves with the last
> point of armour. `take_damage(u16)` is the raw form and `apply_damage_with_hud` also writes the
> two HUD bars of `7b` and starts the red flash. `is_dead`/`is_alive` are the spectator API (`15`)
> and `can_move`/`can_fire`/`can_buy` answer `false` from the death on. `respawn(&Map, Team,
> index)` reads the `spawns_ct`/`spawns_t` of `M-4`, restores `HEALTH_MAX` 100 HP and the rule
> values `SPAWN_ARMOUR` 0 and `SPAWN_HELMET` false (armour is bought by `10b`), and returns `None`
> without touching the state when the map defines no such spawn; `respawn_with(.., armour, helmet)`
> is the explicit kit that `10a` calls when a round restores the armour. `fall_damage` (580 u/s
> safe, 400 u/s to 100 points, armour never pays) and `explosion_damage` (max at the centre,
> linear fall-off, armour at `EXPLOSION_ARMOUR_RATIO` 0.50 and `ARMOUR_COST_SCALE`) are the two
> functions `9b`/`10c` and the physics call; both are TUNING, recorded in
> `sistemas/05_ARMAS_GRANADAS.md` §7, because `06` has no maximum-health, fall or explosion row.
> `HEALTH_MAX` 100 is the base value the card names (§12). Tests: 8 in `core/tests/health.rs` (the
> HP drop and the death at 0, the armour spent (AK 36 → 25 HP, 94 armour), the lost helmet, the dead
> player, both spawn lists and the missing index, the HUD plus the flash, the fall curve and 1 000
> hits at **0** allocations) and 8 unit tests. `pub mod game;` in `core/src/lib.rs` is one line
> outside §7 (same practice as `7b`/`7c-1`/`8d`) and is recorded; `main.rs` is outside §7, so the
> demo loop still draws `HudState::stub()` and no key kills a player yet. Local gates on the
> `x86_64-pc-windows-gnu` target of the pinned `nightly-2026-10-14`: `clippy --all-targets --
> -D warnings` clean and the whole `openstrike-core` suite green (83 unit tests plus the integration
> files, golden traces unchanged). CI run `49186376122` on `b834a83` is green in all 15 jobs (Miri
> included); build `v0.0.38_2026-12-14_run-49186376122` (`exe` sha256 `986000e6…df75f3`). Miri was
> not run on this machine: the local toolchain asked to install `rust-src`, so the `miri` job is the
> evidence. No `06` value, invariant, tick rate or frequency moved. Next unit in board order is `9a`
> (grenade physics, needs `M-6` ✅); `7c-2` still waits for `10a`.

> **2026-12-11 — `7c-1` done (guide 3.10.2, repo `0.0.31`, fifth unit of `D-49`).** Team radar
> and kill feed. `core/src/hud_state.rs` gains `Radar` (the map bounds of `M-4` reduced to the
> XZ plane plus a fixed table of `RADAR_MAX_POINTS` 10 blips; `push_enemy(x, z, visible)`
> refuses an enemy the host has not confirmed, so the client cannot turn the radar into a
> wallhack) and `KillFeed` (ring of `KILL_FEED_CAPACITY` 5 entries, `KILL_FEED_TICKS` 320 =
> 5 s with a `KILL_FEED_FADE_TICKS` 64 linear fade, `add(killer, victim, weapon)`; names are
> `FixedStr<24>`, the line is `killer  >  victim (weapon)` built on the stack). `HudState`
> carries both and `tick` advances the feed timer — `9b`/`8e` call `add` when they exist.
> New `app/src/renderer/radar.rs`: `RadarLayout` (150 px square at the top-left margin, shrinks
> on a tiny drawable), `KillFeedLayout` (right-aligned rows from the top-right margin), the
> pure `project` transform (one scale for both axes so a wide map keeps its shape, result
> clamped inside the panel, `None` for broken input), `fade` and `draw_radar` (panel, grid,
> map outline and blips). `Hud::draw` calls the radar inside its one shape batch and draws at
> most five feed lines after the text layer. The `pub mod radar;` line of
> `renderer/mod.rs` is outside §7 (one line, like `7b`'s module declarations); recorded in the
> card. Tests: 5 new `hud_state` tests (radar capacity/bounds, unconfirmed enemy refused, ring
> of five and the drop of the oldest, 5 s fade, stack line and truncation), 7 in `radar.rs`
> (corner layout clear of the crosshair and the panels, small drawable, centre and corners of
> the transform, wide map, clamped stray blip, feed rows and fade), the `no_alloc` radar/feed
> scenario and the `gl_smoke` radar/feed pixel block with 60 steady frames at 0 allocations.
> No `06` value, invariant, tick rate or frequency moved. CI run `48896250688` on `493ed9f` is
> green in all 15 jobs; build `v0.0.31_2026-12-12_run-48896250688`. Next unit in board order is
> `7c-2` (round timer and scoreboard), which needs `10a` (✅ since 2026-12-16), so it stays closed: `8a` (weapon
> table) is the first startable unit after this one.
>
> **2026-12-11 — `8a` done (guide 3.10.3, repo `0.0.32`, sixth unit of `D-49`).** Weapon table.
> New `core/src/weapons/{mod,table}.rs`: `WeaponId` (33 variants — the 31 firearms, the knife and
> the C4 of `06`, in the order of `ArmaID`; `COUNT` derived from the last variant, so a new
> weapon without a row does not compile), `WeaponCategory` (the seven groups of `06`),
> `WeaponData` (`name`, `category`, `price`, `rpm`, `head_damage`, `body_damage`, `penetration`,
> `magazine`, `reserve`, `speed`; 40 B, compile-time bound 64 B) and the `const` array
> `WEAPONS: [WeaponData; 33]`. The five VERIFIED rows of `06` are literal (a test compares all
> nine fields); the other 28 rows are public CS:GO figures marked `// TUNING`. Lookups:
> `weapon_data(WeaponId)`, `weapon_name`, `weapon_price`, plus the bounds-checked
> `weapon_data_at(usize) -> Option` and `WeaponId::from_index(usize) -> Option` for an id from a
> file or the network. `pub mod weapons;` in `core/src/lib.rs` is one line outside §7 (same
> practice as `7b`/`7c-1`) and is recorded in the card.
> **Deviation from `06`:** `DatosArma` declares `u8 dano_cabeza`, but the VERIFIED AWP row has
> 459 head damage, which does not fit `u8`; the field is `u16` in Rust. The protected value wins
> over the declared C width and no value of `06` changed.
> Tests: `core/tests/weapons_table.rs` (7: completeness and order, the five verified rows,
> names and categories, 7+7+11+4+2+1+1, sane values, out-of-range ids, repeated lookups) and 3
> unit tests in `table.rs`; `no_alloc` is unchanged because the module adds no per-tick code. The
> session machine has no MSVC linker (`AGENTS.md` §6), so the module was compiled, linted with
> the crate's lint set and tested in a dependency-free copy of it (10/10 green); the real crate
> is verified by CI. No `06` value, invariant, tick rate or frequency moved. CI run
> `48902494165` on `8001b55` is green in all 15 jobs (`Miri (UB check)` took about 30 min); build
> `v0.0.32_2026-12-12_run-48902494165`. Next unit in board order is `8b-1` (bullet raycast,
> needs `8a` ✅ and `M-6` ✅).
>
> **2026-12-08 — `7b` CI and build.** Two runs were needed after the first push:
> `48087439118` (`0f3d401`) failed `GL smoke` and `ASan` on `unused_mut` in the new
> `gl-smoke` block (that test is `cfg(target_os = "linux")`, so the Windows clippy
> pass never compiles it) and `48089597990` (`9f1bbf0`) failed `GL smoke` on the
> steady-state allocation check — 60 allocations over 60 frames, one per frame,
> because the empty phase line was measured and `Renderer::measure_text` asks the
> font for a line it has not cached. Run **`48091783749` on `8f6ffd9`, all 15 jobs
> green** (`fmt`, `clippy`, `Tests (Linux)`, `Tests (Windows)`, `miri`, `asan`,
> `no-alloc`, `deny`, `fuzz-smoke`, `gl-smoke`, `version-check`, `win7-build`,
> `wine-smoke`, `Legacy C Build` and the lockfile job). Build downloaded as
> `v0.0.20_2026-12-08_run-48091783749`.

> **2026-12-17 — `12c` done (guide 3.10.23, repo `0.0.53`, twenty-first unit of `D-49`).**
> Multiplayer menu. New `app/src/ui/multiplayer_screen.rs`: `MultiplayerScreen` with the
> Choose / Create / Join pages, single-line fields (name, port, map, address, token) with
> keyboard editing, and `ConnectionState` (`Idle`, `Hosting`, `Connecting`, `Connected`,
> `Error(ConnectionError)`). Create binds `HostSession::on_port` (getrandom 128-bit token,
> shown as 32 hex characters, plus an independent 6-character invite code that identifies
> only), shows the LAN IP, port and token to share, and reports a busy port;
> Join resolves the IPv4 address or hostname, parses the 32-hex token and drives
> `ClientSession`; every rejection of `13a-2` maps to the message of `multiplayer/05` §5
> (version, wrong token, host full, timeout, host closed). `service()` is non-blocking and
> called once per frame in `main.rs`, so the renderer never stalls; manual retry is Enter.
> `menu.rs` gains the `MenuAction::Multiplayer` button (5 buttons); `main.rs` wires keys,
> Escape, drawing and the session lifecycle, and logs only the endpoint, never the token.
> No value of `06`, invariant, tick rate or frequency moved. Tests: 9 unit tests in
> `multiplayer_screen.rs` (navigation and field validation, filtering and backspace, token
> hex round trip, error messages and rejection mapping, busy port, loopback host+client
> reaching `Accepted`/`Connected` with the token absent from both `ConnectionLog`s, wrong
> token message, non-blocking `service` with a silent host), `menu.rs` and `main.rs` tests
> updated, workspace green locally (GNU target). Dependency additions in
> `app/Cargo.toml` (`openstrike-net`, `getrandom`) and the `Cargo.lock` update are recorded
> in the card Result. The first CI run `50106404004` on `7cad40d` was red in `GL smoke`
> and `ASan` only because `gl_smoke.rs` still indexed Credits at 2 (now 3 with five
> buttons); fixed in `f7e3b11`. CI run `50107753719` on `f7e3b11` is green in all jobs;
> build `v0.0.53_2026-12-17_run-50107753719`. Next startable unit in board order is `13a-4`
> (headless network test, needs `13a-3` ✅).

> **2026-12-17 — `13a-4` done (guide 3.10.24, repo `0.0.54`, twenty-second unit of `D-49`).**
> Headless network test. New `crates/openstrike-net/tests/loopback.rs`: host and client on
> `127.0.0.1` with ephemeral ports connect, exchange bytes on channel 0 (reliable) and
> channel 1 (unreliable sequenced), reassemble an 8,000 B reliable message, reject a
> 1,201 B real-time payload at the source, detect a clean disconnect on both sides,
> report the connect timeout with the caller clock, and discard and count unknown type,
> wrong channel, truncated, oversize and foreign UDP datagrams without a panic. New
> `tests/decoder_smoke.rs`: deterministic 4,000-iteration smoke over `PacketType`,
> `Reader`/`Writer` and both `PKT_CONEXION` decoders (the `fuzz_decode_connection`
> libFuzzer target stays in `fuzz-smoke`; `fuzz/**` is outside §7). New
> `ci/interop/enet_client.c` and `tests/interop.rs` (`H-16`): the C client built in the
> new `net-interop` job from the pinned official ENet 1.3.18 tarball (URL + SHA-256 in
> `ci/pins.env`) connects to the Rust host, exchanges both channels in both directions
> and disconnects cleanly. `ci.yml` gains `net-loopback` (Linux and Windows matrix) and
> `net-interop`, both added to the summary gate. Local gates on the
> `x86_64-pc-windows-gnu` target of the pinned `nightly-2026-10-14`: `openstrike-net`
> clippy clean, all 5 test binaries green (35 tests, interop included against a local
> C build of ENet 1.3.18). CI run `50141741981` on `37081b9` is green in all jobs
> (`net-loopback` on Linux and Windows, `net-interop`); build
> `v0.0.54_2026-12-17_run-50141741981`. No value of `06`, invariant, tick rate or frequency
> moved. Next startable unit in board order is `13b-1` (session, slots and join/leave,
> needs `13a-2` ✅ and `M-4` ✅).

---

## 6. Executable v1 - Phase 3 (19)

| ID | Name | Depends on | Status | File |
|---|---|---|---|---|
| `13a-1` | Integrate ENet 1.3.18 through `rusty_enet` | — | ✅ | `tareas/fase3/13a-1_vendor_enet.md` |
| `13a-2` | Host, peers and handshake | `13a-1` | ✅ | `tareas/fase3/13a-2_host_peers.md` |
| `13a-3` | Send/receive packet API | `13a-2` | ✅ | `tareas/fase3/13a-3_api_paquetes.md` |
| `13a-4` | Headless network test | `13a-3` | ✅ | `tareas/fase3/13a-4_test_headless.md` |
| `13b-1` | Session, slots and join/leave | `13a-2`, `M-4` | ✅ | `tareas/fase3/13b-1_sesion_slots.md` |
| `13b-2` | Input queue and application | `13a-3`, `13b-1` | ✅ | `tareas/fase3/13b-2_cola_input.md` |
| `13b-3` | Snapshots and `lastInputTick` | `13b-2`, `D-15` | ✅ | `tareas/fase3/13b-3_snapshots.md` |
| `13c-1` | Client input | `13a-3` | ✅ | `tareas/fase3/13c-1_input_cliente.md` |
| `13c-2` | Local prediction | `13c-1`, `13b-2`, `M-6` | ✅ | `tareas/fase3/13c-2_prediccion.md` |
| `13c-3` | Reconciliation | `13c-2`, `13b-3` | ✅ | `tareas/fase3/13c-3_reconciliacion.md` |
| `13d-1` | Event protocol | `13a-3`, `13b-1` | ✅ | `tareas/fase3/13d-1_eventos_protocolo.md` |
| `13d-2` | Host validation | `13d-1`, `13b-2`, `8c`, `8d`, `10c` | ✅ | `tareas/fase3/13d-2_validacion_host.md` |
| `13e-1` | App network loop wiring (host and client) | `12c`, `13b-1`, `13b-2`, `13b-3`, `13c-1`, `13c-2`, `13c-3`, `13d-1`, `13d-2`, `14a`, `8c`, `8d` | ✅ | `tareas/fase3/13e-1_app_network_loop.md` |
| `13e` | LAN vertical slice, 2 players | `13c-3`, `13d-2`, `14a`, `13e-1` | ⛔ | `tareas/fase3/13e_vertical_lan.md` |
| `13g` | Basic reconnection | `13e`, `13b-1` | ⬜ | `tareas/fase3/13g_reconexion.md` |
| `14a` | Remote state | `13b-3`, `8e` | ✅ | `tareas/fase3/14a_estado_remoto.md` |
| `14b-1` | Remote interpolation | `14a` | ✅ | `tareas/fase3/14b-1_interpolacion.md` |
| `14b-2` | MD2 models | `14b-1` | ✅ | `tareas/fase3/14b-2_modelos_md2.md` |
| `15` | Spectator | `13e`, `10a`, `8e` | ⬜ | `tareas/fase3/15_espectador.md` |

> **2026-12-24 — `14b-2` done (guide 3.10.38, repo `0.0.66`, thirty-fourth unit of `D-49`).**
> MD2 player models. New `core/src/md2.rs`: safe bounds-checked MD2 v8 parser
> (header, skins, texture coordinates, triangles, frames; `MD2_MAX_*` caps;
> finite/positive frame scale and translation; MD2 +X/+Y/+Z → game -Z/+X/+Y axis
> map), four frame-name clips (`idle`, `run`, `shoot`, `die`),
> `select_animation(speed, shooting, hp)` and `frame_pose(animation, tick)` with
> 64 Hz frame ticks (idle 16, run 6, shoot 5, die 8; looping clips wrap, `die`
> holds its last frame). New `app/src/renderer/md2.rs`: GLSL 1.20 shader (no
> VAO/UBO), one dynamic vertex buffer, flat face normals, CPU frame blending,
> one draw call per model with its own matrix and CT/T colour, and the `13e-1`
> placeholder fallback when a model is missing or corrupt (`is_placeholder`).
> New generated assets `assets/models/player_{ct,t}.md2` (144 vertices, 72
> triangles, 12 frames; original GPLv3 work documented in
> `assets/models/README.md`). New `core/tests/md2.rs` (10 tests: parse, axis and
> scale, four clips/pose, selection, corrupt/truncated/random input, zero
> allocations), fuzz target `fuzz_md2` with corpus and 60 s CI step, `md2` in
> the Miri matrix and a `gl_smoke` block (draw, four animations, ten models = 10
> draw calls, 0 allocations, corrupt fallback, memory under 1 MiB). `pub mod md2`
> lines, tests, `gl_smoke.rs`, `fuzz/Cargo.toml` and `ci.yml` are bookkeeping and
> tests outside §7 and are recorded. No value of `06`, invariant, tick rate or
> frequency moved. CI run `51631798390` on `de65523` is green in all jobs (Tests
> Linux/Windows, GL smoke, Fuzz smoke including the 60 s `fuzz_md2`, Miri md2,
> Windows 7 Build + import gate, Wine smoke, no-alloc); build
> `v0.0.66_2026-12-24_run-51631798390`. Next startable unit in board order is
> `16a` (bot navigation, needs `M-4` ✅, `13b-1` ✅ and `8e` ✅).
>
> **2026-12-24 — `14b-1` done (guide 3.10.37, repo `0.0.65`, thirty-third unit of `D-49`).**
> Remote interpolation. New `core/src/net/interpolate.rs`: `REMOTE_RENDER_DELAY_MS`
> 100 ms (provisional H-05) = `REMOTE_RENDER_DELAY_TICKS` 6.4 at 64 Hz;
> `RemoteRenderClock` estimates the render time from the latest snapshot tick,
> injected milliseconds and the delay (never the local renderer's `alpha`), with
> wrap-safe newer-only recording and `u32` wrap arithmetic; `RenderTick { tick,
> fraction }`; `InterpolatedPose { pos, yaw, pitch }` in degrees; linear
> `interpolate_position`; shortest-path `interpolate_angle_deg` across `±180°`;
> `interpolate_between` for two `RemoteSnapshot`s and `interpolate_at` over
> `RemotePlayer` (before the oldest snapshot keeps the oldest pose, with no next
> snapshot keeps the last pose, nothing is extrapolated). All fixed `Copy`
> values, no `unsafe`, no allocation. Tests: 10 in `core/tests/interpolate.rs`
> (100 ms/6.4 ticks clock, clock wrap, continuity, shortest angles including
> seams, property tests for the angle seam and `u32` tick wrap, no
> extrapolation, 20 Hz snapshots rendered smoothly at 64 Hz, 1,000 cycles at
> **0** allocations with Miri cut to 8). The `interpolate` entry in the Miri
> matrix and `pub mod interpolate` + re-exports in `net/mod.rs` are bookkeeping
> outside §7 and are recorded in the card. Wiring the client renderer to this
> module stays out of scope. No value of `06`, invariant, tick rate or frequency
> moved. CI run `51622272219` green in all 48 jobs (Miri interpolate included);
> build `v0.0.65_2026-12-24_run-51622272219`. Next startable unit in board order
> is `14b-2` (MD2 models, needs `14b-1` ✅).
>
> **2026-12-24 — `13e-1` done (guide 3.10.36, repo `0.0.64`, thirty-second unit of `D-49`).**
> App network loop wiring (host and client). New `net/src/match_loop.rs`: fixed-array
> `HostMatch` (non-blocking handshake poll + `SessionGlue` joins/leaves and announcements,
> `InputQueues` + per-slot `PhysPlayer` physics at 64 Hz, 20 Hz `SnapshotScheduler` /
> `build_snapshot` / `SnapshotHistory`, `Validator` + `EventWindows` over channel-0
> `PKT_EVENTO`, accepted event broadcast, `Correction::NextSnapshot` immediate snapshot,
> bounded `ReasonLog`/counters exposed) and `ClientMatch` (`ClientInput` 30 Hz, 64 Hz
> `Prediction`/`Reconciler`, per-slot `RemotePlayer`, `EventSeq`/`EventWindows` and fixed
> sent-event echo matching, counters + `NetStats`). Minimal
> `HostSession`/`ClientSession` poll/send/flush/stats surface (`MatchPacket`) with the old
> `service` path intact; `SessionGlue::from_host`/`sync_match` hand-off. App:
> `MultiplayerScreen` hand-off clears the token, `main.rs` enters `Game` on the same map,
> services networking once per frame outside the 64 Hz tick, keeps offline `Play`
> unchanged, wires fire/reload/switch through the existing core APIs/event path, writes
> the HUD from predicted/reconciled or authoritative state, cleans up Backspace/disconnect,
> and adds an off-by-default once-per-second token-free summary log (F2). New
> `renderer/remote.rs` placeholders (one batch, no texture/new GL object, zero steady
> allocations); `gl_smoke.rs` extended. Tests: `net/tests/vertical_slice.rs` loopback over
> `127.0.0.1` (connect → match → movement/jump → 30 Hz input → 20 Hz snapshots →
> prediction/reconciliation within 1.0 u → no wall crossing → remote state → accepted and
> rejected events → leave/disconnect) plus zero-allocation deterministic steps, new
> hand-off test in `multiplayer_screen.rs` and placeholder unit tests. The single-PC
> two-instance loopback smoke (build `v0.0.64_2026-12-24_run-51611958732`) exposed a
> Windows peer-reset bug and verified its fix: `Transport::poll`/`service` now ignore
> transient peer-reset socket errors, so the host stays in Game and players drops 2→1
> when the client leaves; the smoke is recorded in the card Result as functional evidence
> only, `08_HIPOTESIS_PRUEBAS.md` was not changed and V-01 is not claimed. `13e` remains
> ⛔ on `F-13e-2` (real 2-PC LAN / Windows 7 client). Next startable unit: none in phase 3
> until the 2-PC LAN environment exists; do not start another task.
>
> **2026-12-23 — `13e-1` created as the next startable unit (guide 3.10.35, repo unchanged `0.0.63+edc0cda`).**
> App network loop wiring (host and client), from finding `F-13e-1` of blocked `13e`. New card
> `tareas/fase3/13e-1_app_network_loop.md`: connect the `12c` menu handshake to `AppState::Game`
> and wire a fixed-size `openstrike-net` match loop (host: `SessionGlue`, `InputQueues` 30 Hz,
> `SnapshotScheduler`/`build_snapshot` 20 Hz, `Validator` over `PKT_EVENTO` channel 0, per-slot
> `PhysPlayer` physics; client: `ClientInput` 30 Hz, `Prediction`/`Reconciler`, `RemotePlayer`
> latest pose, reliable events; both: fire/reload/switch wiring for the V-01 slice, remote
> placeholder, once-per-second switchable counters, headless `vertical_slice` loopback test and
> single-PC two-instance smoke as functional evidence only). All its dependencies are ✅. `13e`
> remains ⛔ on `F-13e-2` (real 2-PC LAN / Windows 7 client) and now also depends on `13e-1`;
> `13e-1` does not claim `V-01` and does not remove the need for the second machine. Next
> startable unit in board order is `13e-1`. No code, tests or values changed.
>
> **2026-12-23 — `13e` blocked (guide 3.10.34, repo unchanged `0.0.63+edc0cda`, environment + wiring).**
> Manual real-LAN validation, 2 players (Windows 10 host / Windows 7 SP1 x64 client): no second
> PC, no Windows 7 client and no real LAN exist in this session, so V-01 was not run, no §10
> criterion is checkable and nothing is claimed as verified. Second hard blocker found by code
> inspection: the app has handshake-only multiplayer (`MultiplayerScreen::service()` runs only in
> `AppState::Menu`, `multiplayer_screen.rs` keeps its sessions private); `main.rs`/`openstrike-net`
> have no in-game session wiring, input/snapshot/event loop, remote players or `net-stats` log,
> and those files are outside §7. `08_HIPOTESIS_PRUEBAS.md` records V-01 as not measured (no
> invented numbers); no code, tests or values changed. Findings F-13e-1 (needs a new task for
> app/net wiring), F-13e-2 (needs 2-PC LAN/Win7 environment), F-13e-3 (§7 vs §13/board
> bookkeeping). Row is ⛔ until the wiring task exists and the environment/evidence are provided.
> Full report in the card's Result section (`tareas/fase3/13e_vertical_lan.md`).
>
> **2026-12-23 — `14a` done (guide 3.10.33, repo `0.0.63`, thirty-first unit of `D-49`).**
> Remote state. New `core/src/net/remote.rs`: `RemotePlayer` with a fixed ring of
> `REMOTE_SNAPSHOT_CAPACITY` 3 `RemoteSnapshot` entries (`server_tick`, `pos`, `vel`,
> `yaw`, `pitch`, `hp`, `flags`, `alive = hp > 0`; team/slot identity stays in
> `Session`; snapshot wire format unchanged). Insertion ordered by tick with the
> wrap-safe signed `u32` difference: duplicate ticks, snapshots older than the stored
> window and invalid `PlayerState`s discarded, out-of-order snapshots inside the
> window inserted in tick order, oldest overwritten when full. `pose_at(tick)`
> returns the stored snapshot at or before `tick` (oldest before the window, newest
> after it; no interpolation/extrapolation until `14b-1`); `latest()` returns the
> newest. Injected milliseconds (`record(..., now_ms)`, `advance_time(now_ms)`):
> after `REMOTE_UNSTABLE_MS` 500 ms without an accepted snapshot the last pose stays
> frozen and the player is marked unstable (`is_unstable`/`is_frozen`), cleared by a
> newer accepted snapshot. Tests: 6 in `core/tests/remote.rs` (3-snapshot bound,
> field mapping and `pose_at`, duplicate/old discard and tick-ordered reinsertion,
> `u32` wrap, 499/500 ms freeze/unstable and recovery, invalid states and 1,000
> cycles at 0 allocations); `remote` in the Miri matrix. No value of `06`, invariant,
> tick rate or frequency moved. Next startable unit in board order is `13e` (LAN
> vertical slice, needs `13c-3` ✅, `13d-2` ✅ and `14a` ✅).

> **2026-12-23 — `13d-2` done (guide 3.10.32, repo `0.0.62`, thirtieth unit of `D-49`).**
> Host validation. New `core/src/net/validate.rs`: pure checks per `PKT_EVENTO`
> (`check_fire`, `check_reload`, `check_switch`, `check_grenade`, `check_plant`,
> `check_defuse`, `check_buy`, `check_radio`) over `HostView`/`PlayerView` copied
> from the host state of the current tick; `Validator` adds fixed per-player,
> per-event-type rate windows (`EVENT_RATE_MAX` [32, 4, 8, 8, 4, 8, 16, 1], 64-tick
> windows, Radio 128 ticks), the fire interval from the weapon `rpm`, a 26-tick
> grenade lock and 4-per-round limit, and a bounded 64-entry reason log (newest kept,
> dropped counted) with counters and no automatic ban. A rejected event is not
> applied and returns `Correction::NextSnapshot { host_tick }`, which carries no
> hidden state. Wire mapping: Buy item `0–32` `WeaponId` index and `33–41`
> `Equipment::ALL` index (Knife/C4 refused as `NoSlot`), quantity 1 for weapons and
> 1–4 for equipment with the total price checked; Radio messages `0–7`; Fire mode
> `0–1`; Defuse reach 80.0 u and 320/640 ticks with/without kit; the knife may swing
> and the C4 cannot fire; switching cancels a reload as in `8c`/`8d`. Tests: 17 in
> `core/tests/validate.rs` (one per §8 row, §10 criteria, rate limit, bounded log,
> no ban, host-tick state, no hidden info and 50 cycles at 0 allocations); `validate`
> in the Miri matrix. No value of `06`, invariant, tick rate or frequency moved. Next
> startable unit in board order is `14a` (remote state, needs `13b-3` ✅ and `8e` ✅).

> **2026-12-18 — `13d-1` done (guide 3.10.31, repo `0.0.61`, twenty-ninth unit of `D-49`).**
> Event protocol. New `core/src/net/events.rs`: `Event` with the 8 B `PKT_EVENTO`
> header (`tipo`, `seq`, `tick_cliente`, `evento`) and the eight payloads of
> `multiplayer/03` §6 (1 `DISPARO` 2 B, 2 `RECARGA` 0 B, 3 `CAMBIO_ARMA` 1 B,
> 4 `GRANADA` 5 B, 5 `PLANTA` 0 B, 6 `DEFUSE` 1 B, 7 `COMPRA` 2 B, 8 `RADIO` 1 B;
> 13 B maximum), little-endian codec with `EventError` (`Wire`, `UnknownEvent`,
> `WrongLength`), `EventSeq` per-player per-session counter from 0 with `u16` wrap,
> and `EventWindows` with one fixed 64-bit bitmap per player slot (bit 0 = highest
> accepted seq): duplicates inside the window discarded, old seqs outside it late,
> unseen out-of-order seqs inside the window accepted once, `tick_cliente` outside
> the 128-tick window discarded without replay (`D-24`), wrong length/unknown
> event/malformed bytes discarded and counted. Channel 0 reliable (`EVENT_CHANNEL`,
> `PacketType::Event.channel()`); the payload table has no position and no
> client-computed damage. `core/src/net/protocol.rs` adds `EVENT_HEADER_LEN` 8,
> `EVENT_MAX_LEN` 13, `EVENT_CHANNEL`, the `EVENT_*` ids and payload lengths. Tests:
> 13 in `core/tests/events.rs` and 4 unit tests in `events.rs`; new fuzz target
> `fuzz_decode_event` with 4 corpus seeds and its 60 s `ci.yml` step; `events` in
> the Miri matrix. No value of `06`, invariant, tick rate or frequency moved. Next
> startable unit in board order is `13d-2` (host validation, needs `13d-1` ✅,
> `13b-2` ✅, `8c` ✅, `8d` ✅ and `10c` ✅).

> **2026-12-18 — `13c-3` done (guide 3.10.30, repo `0.0.60`, twenty-eighth unit of `D-49`).**
> Reconciliation. New `core/src/net/reconcile.rs`: pure `decide(prediction, header,
> local_state) -> ReconcileDecision` implements the decision table of `multiplayer/04` §6
> (`Waiting` for `lastInputTick == 0`, `Discarded` for a future `lastInputTick` or invalid
> header/local state, `NoHistory`, `Ignore { error }` below `RECONCILE_THRESHOLD` 1.0 u
> and `Resimulate { error }` at or above it). `Reconciler` wraps the 128-tick
> `Prediction` ring of `13c-2` and `ReconcileCounters` (`corrections` = re-simulations
> plus snaps, `snaps`, `ignored`, `discarded`, `errors`, `mean_error`, `max_error`); an
> error ≥ 1.0 u starts from the host position, velocity and flags at `lastInputTick`
> (internal timers from the predicted player, because the 31 B snapshot does not carry
> them) and re-simulates the stored inputs to the current tick with wrapping tick
> arithmetic; a missing input or failed replay snaps to the host state without
> smoothing. A successful correction rebuilds the ring; the `u32` wrap is covered.
> Tests: 12 in `core/tests/reconcile.rs` (micro-error ignored, threshold, replay
> convergence, `lastInputTick == 0`, future/invalid discards, no-history and
> overwritten-history snap, missing-input snap, counters sequence, `u32` wrap, simulated
> host/client pair with injected loss and reordering converges, 0 allocations) and 3
> unit tests in `reconcile.rs`. One-line bookkeeping outside §7: `pub mod reconcile;` +
> re-exports in `core/src/net/mod.rs` and the `reconcile` entry in the Miri matrix of
> `ci.yml`, recorded in the card Result. No value of `06`, invariant, tick rate or
> frequency moved. Next startable unit in board order is `13d-1` (event protocol, needs
> `13a-3` ✅ and `13b-1` ✅).
>
> **2026-12-18 — `13c-2` done (guide 3.10.29, repo `0.0.59`, twenty-seventh unit of `D-49`).**
> Local prediction. New `core/src/net/predict.rs`: `Prediction` keeps the local `PhysPlayer`
> and a fixed 128-entry ring of `PredictionEntry { tick, pos, vel, input }`; `predict(cmd, map,
> broadphase)` validates the command, refuses a tick that is equal to or older than the last
> one with a wrapping signed difference (counted in `rejected`), runs the same 64 Hz
> `PhysPlayer::tick` as the host at `TICK_DT` and stores the entry, overwriting the oldest
> slot on wrap and counting it in `overwritten`. `state_at(tick)` and `input_at(tick)` return
> the entry only when the stored tick matches, so an old or never written slot is `None`.
> `phys_input_from_cmd(cmd, jump_held_before)` maps the 17 B `InputCmd` of `13c-1` to
> `PhysInput` (world-space wish normalised like `Look::wish`, bit 0 `saltar_held` as the rising
> edge, crouch and walk held, fire/reload/use ignored). The local render reads `player()`/
> `pos()`/`vel()` at once with no host, snapshot or wait; damage, death, economy and rounds
> are not predicted. Tests: 12 in `core/tests/predict.rs` (movement without host, 128-tick
> ring and overwrite counter, lookup gaps, `u32` wrap with order check across it, bit-identical
> host `tick` over the same inputs, invalid and out-of-order commands leaving state and ring
> untouched, fire/reload/use flags ignored, held jump as one edge, `ClientInput` commands
> driving the prediction and matching `history_at`, 0 allocations, `H-19` hash
> `0xAAC8_B3A8_9597_99F8`) and 4 unit tests in `predict.rs`. One-line bookkeeping outside §7:
> `pub mod predict;` + re-exports in `core/src/net/mod.rs` and the `predict` entry in the Miri
> matrix of `ci.yml`, recorded in the card Result. No value of `06`, invariant, tick rate or
> frequency moved. Next startable unit in board order is `13c-3` (reconciliation, needs `13c-2`
> ✅ and `13b-3` ✅).
>
> **2026-12-17 — `13b-2` done (guide 3.10.26, repo `0.0.56`, twenty-fourth unit of `D-49`).**
> Input queue and application. `core/src/net/protocol.rs` adds `InputCmd` (17 B: `tick`,
> `wish_x`, `wish_z`, `yaw`, `pitch`, `flags`), the 18 B `PKT_INPUT` codec (`encode_into`/
> `decode`, `encode_packet_into`/`decode_packet` through `Reader`/`Writer`), the `INPUT_FLAG_*`
> constants with reserved mask `0xC0`, `INPUT_CMD_LEN` 17 and `InputError` (`NonFinite`,
> `WishTooLong`, `ReservedBits`). New `core/src/net/input_queue.rs`: `InputQueues` with a fixed
> 8-command queue per remote slot (1–9; host slot 0 and unknown slots refused and counted),
> validation (length, finite wish ≤ 1, reserved bits, duplicate/late tick, `INPUT_MAX_AHEAD`
> 128 with a wrapping signed difference, rate limit 60 commands per 64-tick window, queue
> full), `InputCounters` per slot, `apply_tick` (4-tick repeat, then zero movement/buttons and
> `starved`, never blocking), `last_input_tick` per slot for the snapshot, `remove_player` and
> zero heap allocations. Tests: 11 in `core/tests/input_queue.rs` and 3 unit tests in
> `input_queue.rs`; new fuzz target `fuzz_decode_input` with its 60 s `ci.yml` step, and
> `input_queue` added to the Miri matrix. One-line bookkeeping outside §7: `pub mod
> input_queue;` + re-exports in `core/src/net/mod.rs`, the `fuzz/Cargo.toml` bin entry and the
> `ci.yml` steps, recorded in the card Result. No value of `06`, invariant, tick rate or
> frequency moved. Next startable unit in board order is `13b-3` (snapshots and
> `lastInputTick`, needs `13b-2` ✅ and `D-15`).
>
> **2026-12-18 — `13b-3` done (guide 3.10.27, repo `0.0.57`, twenty-fifth unit of `D-49`).**
> Snapshots and `lastInputTick`. `core/src/net/protocol.rs` adds `SNAPSHOT_HEADER_LEN` 15,
> `SNAPSHOT_PLAYER_LEN` 31, `SNAPSHOT_MAX_PLAYERS` 10, `SNAPSHOT_MAX_LEN` 325, the
> `SNAPSHOT_FLAG_*` bits with reserved mask `0xF0` and `SNAPSHOT_MAX_HP` 100. New
> `core/src/net/snapshot.rs`: `SnapshotHeader` (15 B: `num_players`, `round`,
> `server_tick`, `phase` as `SnapshotPhase`, `score_ct`, `score_t`, `last_input_tick`),
> `PlayerState` (31 B at the offsets of `multiplayer/04`: id 0, pos 1–12, vel 13–24, yaw
> 25–26, pitch 27–28, hp 29, flags 30), `Snapshot` with payload `15 + N * 31`
> (15/46/170/325 B for N = 0/1/5/10), ascending slot order and decoding that discards a
> truncated buffer, N > 10, duplicate/out-of-order/out-of-range slots, NaN/Inf, reserved
> flags, hp > 100 and unknown phases through `SnapshotError`; `SnapshotHistory` keeps the
> 128-tick ring per slot in fixed arrays (35,840 B of entries plus a 160 B validity mask,
> 36,000 B total, allocated at session creation); `build_snapshot` builds one unicast
> packet per recipient with that recipient's state at `lastInputTick` and the rest at
> `server_tick` (current state when there is no history or a future tick);
> `SnapshotScheduler` is the 20 Hz accumulator over the 64 Hz tick (16 units of 1/320 s per
> snapshot, 5 per tick, 20 per 64 ticks, no drift). Channel 1 stays `CHANNEL_REALTIME`; the
> 325 B maximum is inside the 1,200 B real-time budget; no `PKT_ACK_INPUT`. Tests: 10 in
> `core/tests/snapshot.rs` (including the 46 B golden bytes and 1,000 cycles at **0**
> allocations) and 3 unit tests in `snapshot.rs`; fuzz target `fuzz_decode_snapshot` with
> its 60 s `ci.yml` step, and `snapshot` added to the Miri matrix. One-line bookkeeping
> outside §7: `pub mod snapshot;` + re-exports in `core/src/net/mod.rs`, the `fuzz/Cargo.toml`
> bin entry and the `ci.yml` steps, recorded in the card Result. The socket send itself
> stays with `openstrike-net` (`send_realtime`) and the host loop. No value of `06`,
> invariant, tick rate or frequency moved. Next startable unit in board order is `13c-1`
> (client input, needs `13a-3` ✅).
>
> **2026-12-18 — `13c-1` done (guide 3.10.28, repo `0.0.58`, twenty-sixth unit of `D-49`).**
> Client input. New `core/src/net/client_input.rs`: `InputClock` exact 30 Hz accumulator
> driven by injected microseconds (300 commands over 10 s, no drift, no `f64`),
> `LocalInput` (wish, angles in degrees, flags), `ClientInput` with `connected` gate
> (nothing sent or buffered while disconnected), monotonic `u32` local tick with wrap,
> `poll(dt_us, sample, &mut [u8; 18])` that builds the `InputCmd`, encodes the 18 B
> `PKT_INPUT` (type `0x02`), stores the copy in the 128-entry prediction ring and
> counts the send, `history_at`, `last_sent`, `sent_commands`, `pending_sends`, and
> `ClientInputError` (`Invalid(InputError)`, `Wire(WireError)`). `core/src/net/protocol.rs`
> adds `INPUT_RATE_HZ` 30, `INPUT_ANGLE_SCALE` 100 and the ×100 helpers
> `encode_yaw_x100` (wraps into [-180, 180)) and `encode_pitch_x100` (clamps to `i16`).
> Channel 1 stays `CHANNEL_REALTIME` (sequenced unreliable via `Transport::send_realtime`).
> **Finding:** wiring the send into the app client loop is blocked: `main.rs` cannot reach
> the private `ClientSession` inside `ui/multiplayer_screen.rs`, and neither that file nor
> `openstrike-net` is in §7; the core API is ready for the 13c-2/13e wiring. Tests: 10 in
> `core/tests/client_input.rs` (including 300 sends over 10 s, 18 B round trip, stored copy
> equals sent, tick wrap, 128-entry ring, invalid input, angles, 0 allocations) and 4 unit
> tests in `client_input.rs`. One-line bookkeeping outside §7: `pub mod client_input;` +
> re-exports in `core/src/net/mod.rs`. CI run `50197167004` on `bc77e3d` is green in all
> jobs (the first run `50196934174` failed only the lockfile gate because `Cargo.lock`
> still listed 0.0.57; fixed in `bc77e3d`); build
> `v0.0.58_2026-12-18_run-50197167004`. No value of `06`, invariant, tick rate or frequency
> moved. Next startable unit in board order is `13c-2` (local prediction, needs `13c-1` ✅,
> `13b-2` ✅ and `M-6` ✅).
>
> **2026-12-17 — `13b-1` done (guide 3.10.25, repo `0.0.55`, twenty-third unit of `D-49`).**
> Session, slots and join/leave. New `core/src/net/session.rs`: `SessionPlayer` (id, name,
> team, peer, connected, alive, slot, spawn, `Health` of `8e`), `Session` with slot 0 for the
> host and slots 1–9 for remote players (10 real players maximum, the `ENet` transient slot
> is not modelled), balanced team assignment (host CT, ties CT) that never changes an existing
> player's team, spawn index cycling through the `Team` spawn list of `M-4`, `join` with
> requested-then-first-free slot, `leave`/`leave_peer` releasing the slot and cleaning the
> entity, a fixed 16-entry announcement queue (`SessionEvent::Joined`/`Left`, drop counter)
> and read-only queries for slots, ids, peers, team counts, free slots and the full flag.
> Uniform map spawn data comes from `sala_prueba.json`; a missing team spawn is
> `SessionError::NoSpawn` instead of the origin. New `net/src/session_glue.rs`: `SessionGlue`
> wraps `HostSession` + `Session`, mirrors accepted/departed handshake players into the
> session after every non-blocking `service` (a pending handshake occupies no player slot),
> exposes `pop_event` for the reliable announcement of `13d-1`. Tests: 9 in
> `core/tests/session.rs` (host slot 0, unique slots and the 10-player limit, requested/first
> free slot, team spawns and wrap, leave cleanup and announcements, invalid joins, bounded
> queue, missing spawn, 1,000 cycles at **0** allocations), 9 unit tests in `session.rs` and
> 4 loopback tests in `session_glue.rs` (accepted join with team/spawn, transient slot,
> disconnect and slot reuse, 9 clients + host with the 11th rejected `HostFull`).
> `pub mod session;` + re-exports in `core/src/net/mod.rs` and `pub mod session_glue;` +
> re-exports in `net/src/lib.rs` are one-line bookkeeping outside §7 and are recorded in the
> card Result. No value of `06`, invariant, tick rate or frequency moved. Local gates on the
> GNU-hosted pinned `nightly-2026-10-14`: clippy `--all-targets -- -D warnings` clean, core
> lib 134 tests, session 9, `no_alloc` 7, net lib 13. First CI run `50150334727` on `53f0fda`
> failed only `Lint (clippy)` (three test lints); fixed in `09bc3b4`. CI run `50152221508` on
> `09bc3b4` is green in all 40 jobs; build
> `v0.0.55_2026-12-17_run-50152221508`. Finding: the `miri` matrix of `ci.yml` does not list
> the new `tests/session` binary (the `lib` Miri job runs the session unit tests). Next
> startable unit in board order is `13b-2` (input queue and application, needs `13a-3` ✅ and
> `13b-1` ✅).
>
> **2026-12-17 — `13a-1` done (guide 3.10.20, repo `0.0.50`, first unit of phase 3).**
> ENet integration. New crate `crates/openstrike-net` (workspace member, `#![forbid(unsafe_code)]`)
> depending on `openstrike-core` and `rusty_enet = "=0.4.0"` (MIT, ENet 1.3.18, `Version::current()`
> asserted). `transport.rs` holds the only import of `rusty_enet`: `Transport::new()` binds
> `0.0.0.0:27015` (`DEFAULT_PORT`, `PEER_LIMIT` 10, `CHANNEL_LIMIT` 2), `Transport::bind(addr)`
> binds an explicit address, errors are returned as `TransportError::Bind` / `TransportError::Host`,
> and `Drop` of the owned `Host` destroys the ENet host and releases the socket. No host connection,
> packet or service API yet (`13a-2`/`13a-3`). Tests: 3 unit tests in `transport.rs` (default
> construction and drop; second bind fails with `AddrInUse` and the same address binds after drop;
> ENet version 1.3.18). `deny.toml` already allows MIT; no third-party licence file exists in CI
> yet (REL-01), recorded as a finding. Local: isolated copy of the crate on the pinned nightly with
> `x86_64-pc-windows-gnu` passed tests and clippy; CI run `50074594877` on `fd4b470` is green in
> all jobs (Linux, Windows, `deny`, `win7-build` import gate, `wine-smoke`, Miri); build
> `v0.0.50_2026-12-17_run-50074594877`. No value of
> `06`, invariant, tick rate or frequency moved. Next startable unit in board order is `13a-2`
> (host, peers and handshake, needs `13a-1` ✅).
>
> **2026-12-17 — `13a-2` done (guide 3.10.21, repo `0.0.51`).** Host, peers and handshake.
> New `core/src/net/{mod,protocol}.rs`: `PKT_CONEXION` request (52 B exact layout, `Reader`/`Writer`,
> `Token` with constant-time compare and `Token(..)` `Debug`, name validation and truncation) and
> reply (3 B: status + assigned slot), `WireError` for every malformed input. `openstrike-net`:
> `Transport` gains `PeerId`, `TransportEvent`, non-blocking `service`, `connect`, `send_reliable`,
> `disconnect`/`disconnect_later`/`disconnect_now`, `set_peer_timeout` (5,000 ms) and the new
> `TransportError` variants; `handshake.rs` adds `HostSession` (UDP 27015 configurable, 9 remote
> player slots + 1 transient slot, local client host never connected to itself, version → token →
> slot checks, rejections, 5 s handshake/connect timeouts, 3 s disconnect timeout, release on
> disconnect, fixed `ConnectionLog`, counters) and `ClientSession` (state machine driven by the
> caller clock). Tests: 10 protocol unit tests, 9 loopback integration tests in
> `crates/openstrike-net/tests/handshake_loopback.rs`; `fuzz_decode_connection` target with 3 seeds
> and its 60 s `fuzz-smoke` step. One-line deviations outside §7: `net/mod.rs`, `pub mod net;` in
> `core/src/lib.rs`, `pub mod handshake;` in `net/src/lib.rs`, the `fuzz/Cargo.toml` bin entry and
> the `ci.yml` fuzz step. Token generation with `getrandom` and real session slots stay with
> `13b-1`. No value of `06`, invariant, tick rate or frequency moved. CI run `50083754791` on
> `b471622` is green in all jobs (Linux, Windows, clippy, fmt, deny, `fuzz-smoke` with the new
> 60 s connection run, `win7-build` import gate, `wine-smoke`, Miri, ASan, `no-alloc`); build
> `v0.0.51_2026-12-17_run-50083754791`. Next startable unit in board order is `13a-3`
> (send/receive packet API, needs `13a-2` ✅).
>
> **2026-12-17 — `13a-3` done (guide 3.10.22, repo `0.0.52`).** Send/receive packet API.
> New `core/src/net/wire.rs` holds the bounds-checked little-endian `Reader`/`Writer`
> (`u8`, `u16`, `u32`, `i16`, `f32`, `bytes`, `finish`, `written`, `remaining`) and
> `WireError`; `protocol.rs` re-exports them and adds `PacketType` (`TryFrom<u8>`,
> `as_u8`, `channel`, `is_realtime`, `minimum_len`), the `PKT_*` constants of `06` plus
> `PKT_EVENTO`, the channel constants and `SNAPSHOT_MIN_LEN` 15, `INPUT_PACKET_LEN` 18,
> `EVENT_MIN_LEN` 8. `openstrike-net`: `send_reliable(peer, kind, data)` on channel 0,
> `send_realtime(peer, kind, data)` on channel 1 with `Packet::unreliable` (sequenced
> only), `poll() -> Result<Option<NetEvent<'_>>, TransportError>` with a fixed 64 KiB
> receive buffer, type/channel/minimum-size checks and discards counted; limits
> `REALTIME_PAYLOAD_MAX` 1200 and `RELIABLE_MESSAGE_MAX` 65 536 rejected at the source;
> `TransportError` gains `WrongChannel`, `TooShort`, `TooLarge`, `KindMismatch`; new
> `stats.rs` behind the default-on `net-stats` feature (`NetStats`: packets, bytes,
> discards by size/type, one-second bytes/s window). The handshake uses
> `PacketType::Connection`. Tests: 5 `wire.rs` units (Miri target), 3 `stats.rs` units,
> 3 new `transport.rs` units (mode flags, limits, discard counter), 8 loopback tests in
> `tests/packet_api.rs` (channel 1 sequenced input/snapshot, channel 0 reliable events,
> 1 201 B rejected / 1 200 B sent, 8 000 B reassembled and 64 KiB + 1 rejected, minimum
> lengths, `poll` discards, counters and bytes/s, codec and rejected sends at **0**
> allocations, accepted send = crate packet copy + one queue allocation); `no_alloc` of
> core unchanged and green. **Finding:** `rusty_enet` 0.4.0 `Packet::kind()` reports
> `Reliable` for every packet (mask `| !ENET_PACKET_FLAG_SENT`), so the mode test reads the
> flag value from `Debug` (`flags: 4`, not `6`). One-line bookkeeping outside §7:
> `pub mod wire;`, `pub mod stats;` and re-exports in `net/src/lib.rs`, the
> `[features]` entry in `net/Cargo.toml`, and the two `send_reliable` calls of
> `handshake.rs` / `handshake_loopback.rs` (required by the new signature). No value of
> `06`, invariant, tick rate or frequency moved. CI run `50093828362` on `984eda9` is green
> in all jobs; build `v0.0.52_2026-12-17_run-50093828362`. Next startable unit in board
> order is `13a-4` (headless network test, needs `13a-3` ✅).

---

## 7. Executable v1 — Phase 4 (23)

| ID | Name | Depends on | Status | File |
|---|---|---|---|---|
| `16a` | Bot navigation | `M-4`, `13b-1`, `8e` | ⬜ | `tareas/fase4/16a_bots_navegacion.md` |
| `16b-1` | Bot vision | `16a`, `8b-1` | ⬜ | `tareas/fase4/16b-1_bots_vision.md` |
| `16b-2` | Bot shooting | `16b-1`, `8b-2`, `8d` | ⬜ | `tareas/fase4/16b-2_bots_disparo.md` |
| `16b-3` | Bot cover | `16b-1`, `16a`, `16b-2` | ⬜ | `tareas/fase4/16b-3_bots_cobertura.md` |
| `16c` | Bot round behaviour | `16b-2`, `16b-3`, `10a`, `10b`, `10c` | ⬜ | `tareas/fase4/16c_bots_ronda.md` |
| `17` | Radio | `7b`, `13d-1`, `M-8` | ⬜ | `tareas/fase4/17_radio.md` |
| `18` | Local stats | `10a`, `8e` | ⬜ | `tareas/fase4/18_stats.md` |
| `19-inferno-1` | Inferno geometry | `M-7`, `M-4` | ⬜ | `tareas/fase4/19-inferno-1_geometria.md` |
| `19-inferno-2` | Inferno zones | `19-inferno-1`, `M-4` | ⬜ | `tareas/fase4/19-inferno-2_zonas.md` |
| `19-inferno-3` | Inferno waypoints | `19-inferno-2`, `16a` | ⬜ | `tareas/fase4/19-inferno-3_waypoints.md` |
| `19-mirage-1` | Mirage geometry | `M-7`, `M-4` | ⬜ | `tareas/fase4/19-mirage-1_geometria.md` |
| `19-mirage-2` | Mirage zones | `19-mirage-1`, `M-4` | ⬜ | `tareas/fase4/19-mirage-2_zonas.md` |
| `19-mirage-3` | Mirage waypoints | `19-mirage-2`, `16a` | ⬜ | `tareas/fase4/19-mirage-3_waypoints.md` |
| `19-nuke-1` | Nuke geometry | `M-7`, `M-4` | ⬜ | `tareas/fase4/19-nuke-1_geometria.md` |
| `19-nuke-2` | Nuke zones | `19-nuke-1`, `M-4` | ⬜ | `tareas/fase4/19-nuke-2_zonas.md` |
| `19-nuke-3` | Nuke waypoints | `19-nuke-2`, `16a` | ⬜ | `tareas/fase4/19-nuke-3_waypoints.md` |
| `19-overpass-1` | Overpass geometry | `M-7`, `M-4` | ⬜ | `tareas/fase4/19-overpass-1_geometria.md` |
| `19-overpass-2` | Overpass zones | `19-overpass-1`, `M-4` | ⬜ | `tareas/fase4/19-overpass-2_zonas.md` |
| `19-overpass-3` | Overpass waypoints | `19-overpass-2`, `16a` | ⬜ | `tareas/fase4/19-overpass-3_waypoints.md` |
| `19-vertigo-1` | Vertigo geometry | `M-7`, `M-4` | ⬜ | `tareas/fase4/19-vertigo-1_geometria.md` |
| `19-vertigo-2` | Vertigo zones | `19-vertigo-1`, `M-4` | ⬜ | `tareas/fase4/19-vertigo-2_zonas.md` |
| `19-vertigo-3` | Vertigo waypoints | `19-vertigo-2`, `16a` | ⬜ | `tareas/fase4/19-vertigo-3_waypoints.md` |
| `20` | Final optimisation | all functional tasks, V-12 | ⬜ | `tareas/fase4/20_optimizacion.md` |

---

## 8. Infrastructure (3) and release (1)

| ID | Name | Depends on | Status | File |
|---|---|---|---|---|
| `I-1` | Rust quality gates: ASan, Miri, no-alloc test | `M-1` | ✅ | `tareas/infra/I-1_asan.md` |
| `I-2` | Reproducible local toolchain (optional) | `I-1` | ✅ | `tareas/infra/I-2_toolchain.md` |
| `W7-1` | Manual Windows 7 verification on a real machine or VM | `M-9` | ⛔ | `tareas/infra/W7-1_verificacion_win7.md` |
| `REL-01` | Portable packaging | `20`, the 5 maps, `12c`, `W7-1` | ⬜ | `tareas/release/REL-01_empaquetado.md` |

> **2026-12-07 — first startable unit is `W7-1`, blocked on the environment (guide 3.8.1).**
> With `M-9` ✅ the board was re-walked in order: `M-6c` is ⛔ (`PD-5`), `M-10` needs `W7-1` ✅
> and the user's authorisation, phases 2–4 stay behind `PD-3`, and `REL-01` needs `20` and
> `W7-1`. The only unit whose dependencies are complete is `W7-1`, but it is a **manual check on
> a real Windows 7 SP1 x64 machine or VM with OpenGL 2.1** and the evidence is human: the
> machine here is Windows 10, so the session could only record the block, the build to test
> (`v0.0.16_2026-12-07_run-47777151661`, `exe` sha256 `0542f256…7bcae3`) and the fill-in table in
> the task file. No checklist item was run and nothing is claimed as verified; the row is ⛔
> until the user provides the environment or the evidence.
>
> **2026-12-08 — `PD-3` resolved (`D-49`).** The user authorised phases 2–4, so
> they are no longer gated; `W7-1` remains ⛔ on its environment and still gates
> `M-10` and `REL-01`.

---

## 9. Deferred (1)

| ID | Name | Status | File |
|---|---|---|---|
| `8f` | Drop and pick up weapons | ⏸ v1.1 | `tareas/fase2/8f_soltar_recoger.md` |

`8f` is **not** executed in v1. It is not implemented "on the way" during `8d`.

---

## 10. Blocks and decision status

| Block | Affects | Status |
|---|---|---|
| Player snapshot size | `13b-3`, `13e` and the network | **Resolved**: 31 B serialized; payload 46/170/325 B (D-15) |
| "30 weapons" vs 31 firearms in `06` | `8a`, `10b` | **Resolved**: 31 firearms + knife; C4 is not a weapon (D-31) |
| 96 requested sheets vs 82 located | Inventory | Difference documented in `RECONCILIACION.md` |
| Language: C → Rust | Everything | **Decided** (D-32); executed by `M-0` … `M-10` |
| Versioning system | Every task report | **Decided** (D-45); created by `VER-01` |
| Windows 7 support | Build, release | **Decided** (D-33); verified by `M-2` and `W7-1` |
| `SV_STEPSIZE` 18 vs 32 | `M-6`, `5a-3` semantics, maps | **Resolved**: **18** u, the value of `06` (PD-1 closed by `D-47`) |
| Nightly pin date | `M-1`, `M-2` | **Resolved**: `nightly-2026-10-14` (`D-46`, chosen by the `M-2` spike; PD-2 closed) |
| Windows 7 environment for the manual checklist | `W7-1`, and through it `M-10` and `REL-01` | **OPEN**: needs a real Windows 7 SP1 x64 machine or VM with GL 2.1, or the user's own run of the checklist; no agent can produce that evidence |
| In-game network wiring for V-01 | `13e-1`, `13e`, and through them `13g`, `15` | **Resolved**: `13e-1` ✅ (repo `0.0.64`) wired the host/client match loop in `openstrike-net` + `main.rs`/`multiplayer_screen.rs`/renderer with the headless `vertical_slice` loopback test, zero-allocation checks and single-PC two-instance smoke (functional only); only the 2-PC LAN/Windows 7 environment remains (`F-13e-2` on `13e`) |
| 2-PC LAN / Windows 7 client for V-01 evidence | `13e`, and through it `13g`, `15` | **OPEN** (F-13e-2): a real 2-PC LAN with a Windows 7 SP1 x64 client (or VM) is required for the manual `13e` validation; no agent can produce that evidence |
| Game implementation beyond the migration (former "Phase H") | Phases 2–4 | **Resolved**: authorised by the user 2026-12-08 (`D-49`); phases 2–4 open, first unit `6b` |

> Task, phase and project closing criteria: `tareas/00_ORDEN_IMPLEMENTACION.md` §6.
> The v1 closing is authorised by the user; no agent declares it on its own
> initiative.

---

## 11. How to update a row

1. Change the status symbol in the corresponding table.
2. Add the commit and the CI run in the task file ("Result" section).
3. Update `03_CODIGO_MAP.md` if code changed.
4. If something was measured, update `08_HIPOTESIS_PRUEBAS.md`.
5. Do not start the next task in the same session.

---

## 12. Related documents

- `tareas/00_PLANTILLA.md` — mandatory 15 sections.
- `tareas/00_ORDEN_IMPLEMENTACION.md` — waves, dependencies and critical path.
- `tareas/HISTORICO_1-5.md` — the 12 legacy tasks 1–5b (plus `2b`, `5c`, `6a` in their own files).
- `RECONCILIACION.md` — inventory and ID correspondence.
- `07_DECISIONES.md` — decisions and pending items.
