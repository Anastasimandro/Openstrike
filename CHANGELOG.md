# CHANGELOG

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