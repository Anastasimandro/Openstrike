# 02_TAREAS — Board of the 101 units

> Single status board. Every row links to its task file, which is the
> executable document. One AI session = one task = one file.
>
> This board **groups**; it does not replace the task files. Details, criteria
> and tests are in each file.

---

## 1. Inventory arithmetic

> Guide 3.10.0 recounts the board: it said 79 executable tasks while `M-6b`, `M-6c`, `M-6d` and
> `M-9b` were already listed (83); `HULL-1` and `HULL-2` make 85 and 101 units in total.

```text
Completed in legacy C (historical) ...... 15
Executable (Rust track) ................. 85
Deferred to v1.1 ........................  1
-------------------------------------------
Total units ............................. 101
```

- The 15 completed tasks are done **in C** (`legacy-c/`). They are listed in
  §3 and in `tareas/HISTORICO_1-5.md`; they are not re-executed, they are
  **ported** by the `M-*` tasks. (The previous board counted 12 as completed
  while three more — `2b`, `5c`, `6a` — were already ✅ inside the executable
  count; that inconsistency is fixed here.)
- The 85 executable tasks are: 18 foundation/migration tasks (`VER-01`, `M-0` … `M-10`, plus the later `M-6b`, `M-6c`, `M-6d`, `M-9b`, `HULL-1`, `HULL-2`), 22 from
  phase 2, 18 from phase 3, 23 from phase 4, 3 infrastructure tasks,
  1 release task. They are spread over the waves of
  `tareas/00_ORDEN_IMPLEMENTACION.md`.
- `8f` is deferred and does not count in the v1 waves.
- The reconciliation with the 96 requested sheets and the difference is in
  `RECONCILIACION.md`. Missing sheets are not invented.

Check by phase:

```text
Phase 0 (foundations + Rust) . 18
Phase 2 (systems) ........... 22
Phase 3 (network) ........... 18
Phase 4 (content) ........... 23
Infrastructure ..............  3
Release .....................  1
-----------------------------------
Total executable ............ 85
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
| `7c-1` | Radar and kill feed | `7b`, `M-4` | ⬜ | `tareas/fase2/7c-1_radar_killfeed.md` |
| `7c-2` | Round timer and scoreboard | `7b`, `10a` | ⬜ | `tareas/fase2/7c-2_timer_marcador.md` |
| `8a` | Weapon table | `06` | ⬜ | `tareas/fase2/8a_tabla_armas.md` |
| `8b-1` | Bullet raycast | `8a`, `M-6` | ⬜ | `tareas/fase2/8b-1_raycast.md` |
| `8b-2` | Damage | `8b-1`, `8a` | ⬜ | `tareas/fase2/8b-2_dano.md` |
| `8b-3` | Recoil and spread | `8b-2`, `8a`, `8b-1` | ⬜ | `tareas/fase2/8b-3_recoil_spread.md` |
| `8c` | Reload | `8a`, `8b-2` | ⬜ | `tareas/fase2/8c_recarga.md` |
| `8d` | Inventory and weapon switching | `8a`, `8c` | ⬜ | `tareas/fase2/8d_inventario.md` |
| `8e` | Health, death and respawn | `8b-2`, `M-4` | ⬜ | `tareas/fase2/8e_salud_muerte.md` |
| `9a` | Grenade physics | `M-6` | ⬜ | `tareas/fase2/9a_granadas_fisica.md` |
| `9b` | Grenade effects | `9a`, `8b-2`, `8e` | ⬜ | `tareas/fase2/9b_granadas_efectos.md` |
| `10a` | Round phases and timer | `8e`, `M-4` | ⬜ | `tareas/fase2/10a_rondas_fases.md` |
| `10b` | Economy and buying | `10a`, `8d` | ⬜ | `tareas/fase2/10b_economia_compra.md` |
| `10c` | C4 bomb | `10a`, `M-4` | ⬜ | `tareas/fase2/10c_bomba_c4.md` |
| `11` | Complete settings | `M-8`, `7a-1` | ⬜ | `tareas/fase2/11_ajustes.md` |
| `12a` | 3D menu scene | `M-7`, `7a-1` | ⬜ | `tareas/fase2/12a_menu_escena.md` |
| `12b` | Menu UI | `12a`, `11`, `7a-1`, `7a-2` | ⬜ | `tareas/fase2/12b_menu_ui.md` |
| `12c` | Multiplayer menu | `12b`, `13a-3` | ⬜ | `tareas/fase2/12c_menu_multiplayer.md` |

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

---

## 6. Executable v1 — Phase 3 (18)

| ID | Name | Depends on | Status | File |
|---|---|---|---|---|
| `13a-1` | Integrate ENet 1.3.18 through `rusty_enet` | — | ⬜ | `tareas/fase3/13a-1_vendor_enet.md` |
| `13a-2` | Host, peers and handshake | `13a-1` | ⬜ | `tareas/fase3/13a-2_host_peers.md` |
| `13a-3` | Send/receive packet API | `13a-2` | ⬜ | `tareas/fase3/13a-3_api_paquetes.md` |
| `13a-4` | Headless network test | `13a-3` | ⬜ | `tareas/fase3/13a-4_test_headless.md` |
| `13b-1` | Session, slots and join/leave | `13a-2`, `M-4` | ⬜ | `tareas/fase3/13b-1_sesion_slots.md` |
| `13b-2` | Input queue and application | `13a-3`, `13b-1` | ⬜ | `tareas/fase3/13b-2_cola_input.md` |
| `13b-3` | Snapshots and `lastInputTick` | `13b-2`, `D-15` | ⬜ | `tareas/fase3/13b-3_snapshots.md` |
| `13c-1` | Client input | `13a-3` | ⬜ | `tareas/fase3/13c-1_input_cliente.md` |
| `13c-2` | Local prediction | `13c-1`, `13b-2`, `M-6` | ⬜ | `tareas/fase3/13c-2_prediccion.md` |
| `13c-3` | Reconciliation | `13c-2`, `13b-3` | ⬜ | `tareas/fase3/13c-3_reconciliacion.md` |
| `13d-1` | Event protocol | `13a-3`, `13b-1` | ⬜ | `tareas/fase3/13d-1_eventos_protocolo.md` |
| `13d-2` | Host validation | `13d-1`, `13b-2`, `8c`, `8d`, `10c` | ⬜ | `tareas/fase3/13d-2_validacion_host.md` |
| `13e` | LAN vertical slice, 2 players | `13c-3`, `13d-2`, `14a` | ⬜ | `tareas/fase3/13e_vertical_lan.md` |
| `13g` | Basic reconnection | `13e`, `13b-1` | ⬜ | `tareas/fase3/13g_reconexion.md` |
| `14a` | Remote state | `13b-3`, `8e` | ⬜ | `tareas/fase3/14a_estado_remoto.md` |
| `14b-1` | Remote interpolation | `14a` | ⬜ | `tareas/fase3/14b-1_interpolacion.md` |
| `14b-2` | MD2 models | `14b-1` | ⬜ | `tareas/fase3/14b-2_modelos_md2.md` |
| `15` | Spectator | `13e`, `10a`, `8e` | ⬜ | `tareas/fase3/15_espectador.md` |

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
