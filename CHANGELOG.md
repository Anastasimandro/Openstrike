# CHANGELOG

## [0.0.19] — 2026-12-08
- 7a-2: 2D shapes. `renderer/draw2d.rs` (new) owns one GLSL 1.20 solid-colour program and a fixed interleaved `Box<[f32]>` (position + RGBA, 4 096 vertices = 682 quads = 96 KiB) allocated once; `rect`, `border`, `line` and `bar` only append triangles and `flush` uploads the batch once and draws it with one `glDrawArrays`, so a whole panel layer costs one draw call, not one per rectangle. `bar` draws its background and clamps the fraction to `0..=1` (0 leaves the background alone), a border clamps its thickness to half the smaller side, and a zero-size or `NaN` quad is skipped. The projection is the pixel matrix of `7a-1` with the origin at the top left — one unit is one pixel at every drawable size, so an element covers the same pixels at 1280×720 and 1024×768 — repeated here because `text.rs` is outside the file list of `7a-2`.
- Geometry stays pure and unit-tested (`rect_quad`, `border_quads`, `line_quad`, `bar_fill`, `Quad::area`); `platform/gl.rs` gains `create_dynamic_float_buffer`, `upload_floats` and the public `enable_interleaved_vertex_attribute` (the map and text wrappers now call it with their own offset, and the private `create_static_buffer` delegates to `create_buffer(size, pointer, usage)`); `renderer::Renderer` gains `begin_2d`, `end_2d` (flush + `restore_world_state` + draw-call accounting) and `shapes()`. `tests/gl_smoke.rs` draws a panel, its border, a half-full bar and a separator: 8 quads → 1 draw call, no new GL object, one pixel of each primitive at its layout position, a pixel outside them unchanged and 0 allocations over 60 frames. `main.rs` is outside the scope, so the window still draws no panels; `7b` is the first consumer.

## [0.0.18] — 2026-12-08
- 7a-1: TTF text. `renderer/text.rs` (new) owns the font, the 2D program, one static unit-quad VBO and a fixed LRU cache of 32 lines: the `SDL2_ttf` context sits in a `static OnceLock` because `Font<'ttf, 'rwops>` borrows it for its whole life, which keeps the font an ordinary owned `Font<'static, 'static>` field (no self-referential struct and no `unsafe` outside `platform/gl.rs`). `Rajdhani-Regular.ttf` (OFL 1.1, credited and hash-pinned in `assets/fonts/`) at 20 pt; `render(...).blended` → `PixelFormatEnum::RGBA32` → rows copied with the SDL pitch into a fixed 512×128 staging buffer → one `GL_NEAREST`/`GL_CLAMP_TO_EDGE` texture per line, drawn as one `GL_TRIANGLE_STRIP` over a single unit-quad VBO under an orthographic projection with the origin at the top left. A repeat costs four uniforms and one draw call with zero allocations; a line wider than 512 px or taller than 128 px is refused instead of breaking the 512×512 rule; a missing font warns and every call becomes a no-op.
- `platform/gl.rs` gains `create_float_buffer`, `enable_float_vertex_attribute`, `disable_vertex_attribute`, `set_float4`, `draw_triangle_strip`, `configure_text_state`, `restore_world_state` and `create_text_texture` (the private `sampled_texture` takes filter and wrap; `create_texture` keeps `NEAREST`/`REPEAT`). `renderer::Renderer` gains `draw_text`, `measure_text` and `text_stats`, and restores the world state by hand because GL 2.1 has no `glPushAttrib` in this path.
- `tests/gl_smoke.rs` draws `"OpenStrike 0123"` over the test room: the repaint stays inside the line's own quad, eleven draws give `misses` 1 / `hits` 10, ten cached draws allocate nothing, a new line uploads exactly one texture and `LiveObjects` is unchanged afterwards. `main.rs` is outside the scope, so the window still draws no text; the HUD (`7b`) is the first consumer.

## [0.0.17] — 2026-12-08
- 6b: positional audio — `platform/audio.rs` gains `Position` (the `Mix_SetPosition` pair: angle 0–360 relative to the camera, distance 0–255 with 255 as silence, from a world distance of at most 1500 u), the pure `angle_degrees`/`distance_value` helpers on `core::math` (`libm`; the negative branch of `atan2` adds the full turn, 360 wraps to 0, and only the horizontal offset attenuates), the fixed `channel_entity[32]` table (`play_positioned`, `set_entity_position`, `release_channel`, `release_entity`, `positioned_channels`, `channel_entity`) and the per-material step/jump table with a default fallback (`SurfaceMaterial`, `SurfaceSounds`, `play_step`, `play_jump`). `Audio::play` keeps its `&self` contract and never positions, so interface and radio sounds stay flat, and a disabled instance makes every new call a no-op (`D-39`).
- New `tests/audio_positional.rs` on the `dummy` driver: the channel follows its entity, 64 repositionings and 8 positional plays make **0** heap allocations, 40 sounds fill at most the 32 channels, `release_entity` frees the slot and a flat `play` leaves the table untouched. `main.rs` is outside the task scope, so the loop still plays the single test WAV.

## [0.0.16] — 2026-12-07
- M-9b: the `H-13` instruments. `legacy-c/tests/bench.c` plus the `h13_bench` CMake target time the C reference's per-tick body (`update`: yaw/pitch, wish, `phys_tick`, jump-edge consumption, camera) inside its 64 Hz accumulator, built `-O2` with `SV_STEPSIZE=18`; the frozen `legacy-c/src/**` files are compiled, never edited (`D-48`). `openstrike --bench` times the same workload over the real `Simulation`, `Look`, `InputState`, `Accumulator` and `Camera`: 10,000 ticks, 3,840 frames, 1 px of mouse per tick and 500 untimed warm-up ticks.
- Result on the target hardware (i3-330M @ 2.13 GHz, 4 GB, Windows 10 19044), 7 runs each: median **2.698 µs/tick** Rust vs **6.549 µs/tick** C and **2.641 µs/frame** vs **6.487 µs/frame**, i.e. **0.41×** on both, so `H-13` holds well inside its 1.10× threshold and the parity gate of `M-9` closes (guide 3.8.0). Both binaries end at the same position and yaw, which is what makes the two workloads comparable; the renderer is excluded on both sides and GPU frame pacing stays with `V-12`.

## [0.0.15] — 2026-12-07
- I-2: the optional local toolchain is documented and checked, never installed. `docs/BUILD.md` lists the pinned versions and one command per target (Linux build and tests, Windows 10/11 through vcpkg, the Windows 7 cross build) plus the local equivalent of every CI job; `scripts/bootstrap.sh` and `scripts/bootstrap.ps1` report each required, Windows-7-only and optional tool as `ok`/`MISS`/`todo`/`warn` with the command to run yourself, and `--checks` / `-Checks` runs fmt, clippy, the workspace tests, the release `no_alloc` test, `cargo deny` and `scripts/check_version.sh` in one command; `cargo check-all` was added beside `cargo win7`.
- No crate, asset or workflow changed: the task adds two check-only scripts, one document and one alias, so every gate keeps its previous result.

## [0.0.14] — 2026-12-06
- I-1: the gates the compiler cannot give. Job `asan` runs the `openstrike` crate (the only `unsafe` is `platform/gl.rs`) with `-Zsanitizer=address` and `-Zbuild-std` under Xvfb + Mesa, `halt_on_error=1`, leak detection on with LSan suppressions that name system libraries only; `tests/gl_asan.rs` drives the vertex buffer, the texture, both shader sources with their 1 KiB info logs, one draw and a full framebuffer readback.
- Job `no-alloc` runs the allocation harness in **release** (the profile the game ships) and `miri` now covers `--lib --tests`, i.e. every module of the core, with the long randomised sweeps cut under `cfg(miri)`. Both are part of the `summary` gate.
- New `.github/workflows/fuzz.yml`: weekly 10-minute run per target (600 s, `rss_limit_mb=2048`), the matrix read from `fuzz/fuzz_targets/*.rs` so a new target needs no workflow edit, and the crashing input uploaded as `fuzz-crash-<target>`.
- New `scripts/new_fuzz_target.sh` (target + `[[bin]]` + seed corpus, GPLv3 header) and `docs/QUALITY.md` (every gate, its command and the suppression policy); `04_REFERENCIA_C99.md` §12 makes the per-task fuzz target a rule.

## [0.0.13] — 2026-12-06
- M-9: the real loop — `main.rs` ports `main.c`: `SDL` handle, window and GL context, renderer, map, textures, optional audio, player, then the 64 Hz accumulator with the 250 ms frame clamp (a 60 s pause owes 16 ticks, not 3,840), event-driven input (W/A/S/D, LCTRL, LSHIFT, ESC, focus loss releases the keys) and the **jump edge consumed after the physics tick**, so two ticks in one frame cannot jump twice. Camera from `pos.y + view_height()`, and `resolve_penetration` on spawn (`F-32` wired where `M-6d` asked).
- `platform/file_log.rs`: `openstrike.log` next to the exe, truncated at every start (first line = version banner), and a panic hook that writes `crash.txt` with thread, location and message; both are best effort, a read-only folder only costs the log. `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]` keeps the console out of the Windows release (finding A.7).
- `--version` now prints the game version, the commit and the pinned toolchain (CI sets `OPENSTRIKE_GIT_COMMIT`/`OPENSTRIKE_TOOLCHAIN`, `option_env!` falls back to "unknown"); `--selftest` runs 640 ticks of the real loop headless (no SDL, no GL), fails if holding SPACE jumps more than once, and prints the time per tick for H-13. The `wine-smoke` job runs it.
- `README.md` rewritten (finding `F-32` label reused for the stale README): what it is, run, controls, flags, logs, CI-only build, Windows 7 note, licence.

## [0.0.12] — 2026-12-06
- M-8: audio ported with a non-fatal contract (finding F-25 closed) — `platform/audio.rs` `Audio::new` cannot fail: no device, a busy device or an unknown driver logs one warning and makes every call a no-op; a fixed 64-slot sound table so `play` allocates nothing, 32 mixer channels at 44.1 kHz stereo, and `Drop` frees the chunks then closes the device exactly once. New `audio_optional`/`audio_dummy` tests (`SDL_AUDIODRIVER=dummy` and an unknown driver, plus the allocation check), and the Windows 7 import gate now examines the packaged exe **and** the four shipped DLLs. Finding F-36 recorded: `assets/sounds/test.wav` is not a WAV file.

## [0.0.11] — 2026-12-06
- M-7: platform glue and renderer ported to Rust — SDL2 window and GL 2.1 context, `platform/gl.rs` safe wrappers with object counters, GLSL 1.20 program, one static VBO grouped into one batch per material (test room: 9 draw calls, budget ≤ 10), PNG textures with the 512×512 limit and the visible checkerboard fallback, the test room renamed to its nine PNGs (finding F-29), and the `gl-smoke` CI job under Xvfb + Mesa (non-background pixels, screenshot, zero allocation in `draw_frame`, ten reloads without a GL leak).

## [0.0.10] — 2026-12-05
- M-6d: `collision::resolve_penetration` pushes a box that overlaps the map out through the nearest face (finding F-32), `PhysPlayer::resolve_penetration` applies the push with the velocity filter and a fresh floor probe, and the tick keeps the frozen behaviour; the query is allocation-free and bounded.

## [0.0.9] — 2026-12-05
- M-6b: the 32 u box of `sala_prueba` moves 104 u west (to `x -220..-188`, same `z` band and height) off the complete waypoint graph, the `physics_step18` fixture is re-distilled from the CI dump, and `every_waypoint_edge_is_walkable_at_floor_level` walks all 36 edges with the real tick so geometry above the step height can never hide on an edge again.

## [0.0.8] — 2026-12-04
- M-6: `pmove` port with the twelve-step tick, ramps, step-up, bhop window, coyote time, jump buffer, jump cut and the real crouch; `SV_STEPSIZE` kept at the 18 of `06` (PD-1 resolved, D-47); golden parity against the real C `physics_step18` trace, low-ceiling case executed, `phys-log` feature and the 10,000-tick no-alloc check.

## [0.0.7] — 2026-12-04
- M-5: collision queries (`ray_triangle`, floor, walls, step-up, ceiling) over the integrated broadphase grid derived from the map bounds, golden parity with the C collision trace, grid/brute-force equivalence and the 50,000-triangle bound.

## [0.0.6] — 2026-12-04
- M-4: map loader (`serde_json`, hard limits, unknown keys ignored), zones and waypoint graph with caller-owned A*, golden parity for `sala_prueba` and the 81 A* pairs, `map_validation` and `fuzz_map_load` (+ `fuzz-smoke` CI job).

## [0.0.5] — 2026-12-04
- M-3: core foundations: `Vec3`/`Mat4` ported from `math.h`, `libm` trig helpers, `TICK_RATE`/`TICK_DT`, fixed containers (`FixedVec`, `Ring`, `FixedStr`), no-alloc harness with negative control, golden math parity and the cross-platform determinism hash (H-19).

## [0.0.4] — 2026-12-03
- M-2: Windows 7 build pipeline (win7 target, import gate, Wine smoke, artifact), nightly-2026-10-14 confirmed (D-46).

## [0.0.3] — 2026-12-03
- M-1: Cargo workspace, pinned toolchain (nightly-2026-10-14), quality-gate CI (fmt, clippy, test Linux/Windows, miri, deny), openstrike-core and openstrike crates with placeholder code.

## [0.0.2] — 2026-12-03
- M-0: Freeze C baseline in legacy-c/, add golden_dump harness, make SV_STEPSIZE overridable.

## [0.0.1] — 2026-12-03
- VER-01: Versioning system for the guide, the repository and the builds folder.