# 03_CODIGO_MAP — Verified map of the real code

> **Last audit against the real repository: 2026-12-03 (after M-0).**
> Repo: `C:\Users\A\Proyectos\Openstrike` — branch `main` at commit `992f51a` (includes M-0).
> The C code is frozen in `legacy-c/` (moved by M-0). The audited checkout was at
> commit `020517a` (2026-11-22) and was **0 ahead / 4 behind `origin/main`**
> (`b8202dc`, `6ed4d42`, `fb05b03`, `0daae5b`). The previous version of this map
> described commit `a78135c` (2026-11-20).
>
> This document has **two parts**:
> - **Part A — Legacy C code (frozen reference).** What exists today, verified
>   by reading the real files. It stays valid until `M-10` retires the C code.
> - **Part B — Rust target layout.** Where each legacy module goes, and the
>   status of every Rust file. Every task that creates or changes a Rust file
>   must update the table of Part B.
>
> The real code always wins over this map: if they differ, update the map.

---

# PART B — Rust target layout (the new source of truth)

```text
Openstrike/
├── VERSION                     ← repo version (0.M.P) — created by VER-01
├── GUIDE_VERSION               ← guide version the repo last followed
├── CHANGELOG.md                ← repo changelog (top entry = VERSION)
├── scripts/{check_version,download_build}.sh   ← versioning scripts (VER-01)
├── Cargo.toml                  ← workspace (members: crates/*), resolver = "2"; workspace version = VERSION
├── Cargo.lock                  ← COMMITTED; CI always uses --locked
├── rust-toolchain.toml         ← pinned nightly (PD-2), components, targets
├── deny.toml                   ← cargo-deny: licences (GPLv3-compatible), advisories
├── .cargo/config.toml          ← aliases (e.g. `cargo win7`), linker for mingw
├── .github/workflows/
│   ├── ci.yml                  ← fmt, clippy, test (Linux+Windows), miri, deny, win7-build, wine-smoke, linux-build
│   ├── fuzz.yml                ← scheduled long fuzz runs
│   └── legacy-c.yml            ← the old C pipeline (until M-10)
├── crates/
│   ├── openstrike-core/        ← SAFE, deterministic game logic. #![forbid(unsafe_code)]
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── math.rs                 ← Vec3, Mat4, helpers; trig via `libm`
│   │       ├── types.rs                ← shared aliases/constants
│   │       ├── fixed.rs                ← FixedVec<T, N>, ring buffers (no heap)
│   │       ├── map/{mod,load,zones,waypoints}.rs
│   │       ├── physics/{mod,pmove,collision,broadphase,log}.rs
│   │       ├── weapons/{table,raycast,damage,recoil,reload,inventory}.rs   (phase 2)
│   │       ├── game/{health,rounds,economy,bomb,grenades}.rs               (phase 2)
│   │       ├── net/{protocol,session,input_queue,snapshot,client_input,events,predict,reconcile,validate,remote,interpolate}.rs (phase 3)
│   │       ├── md2.rs                   ← MD2 v8 parser, animation clips and selection
│   │       ├── bots/…                                                       (phase 4)
│   │       └── settings.rs, stats.rs
│   ├── openstrike-net/         ← transport over `rusty_enet` (no SDL); created by 13a-1
│   │   └── src/{lib,transport,handshake,session_glue,stats}.rs
│   └── openstrike/             ← binary: SDL2 + OpenGL + audio glue
│       └── src/
│           ├── main.rs                 ← 64 Hz accumulator, input, glue
│           ├── platform/{window,gl,audio}.rs  ← the ONLY `unsafe` lives here (gl.rs and FFI)
│           ├── renderer/{mod,textures,draw2d,hud,md2}.rs
│           └── ui/…                    ← menus, settings screens
├── fuzz/                       ← cargo-fuzz targets (map loader, packet parsers); not a workspace member
├── assets/                     ← maps/, shaders/, textures/*.png, sounds/, fonts/
├── deps/windows/               ← vendored SDL2/SDL2_mixer/SDL2_ttf MinGW libs (DO NOT TOUCH)
├── docs/                       ← BUILD.md (I-2), guide copy recommended in docs/guide/
├── legacy-c/                   ← FROZEN C code + CMake (moved by M-0; removed by M-10)
└── tests data: crates/openstrike-core/tests/golden/*.json  ← traces recorded from the C build (M-0)
```

### Legacy module → Rust module map

| Legacy C | Rust target | Crate | Ported by |
|---|---|---|---|
| `src/types.h` | `types.rs` | core | `M-3` |
| `src/renderer/math.h` | `math.rs` | core | `M-3` |
| `src/map/map.h`, `map_load.c` | `map/mod.rs`, `map/load.rs` (serde_json) | core | `M-4` |
| `src/map/map_zones.*` | `map/zones.rs` | core | `M-4` |
| `src/map/waypoints.*` | `map/waypoints.rs` | core | `M-4` |
| `src/physics/collision.*` | `physics/collision.rs` | core | `M-5` |
| `src/physics/broadphase.*` (unused in C) | `physics/broadphase.rs` (**integrated**) | core | `M-5` |
| `src/physics/pmove.*` | `physics/pmove.rs` | core | `M-6` |
| `src/physics/phys_log.*` | `physics/log.rs` (feature `phys-log`, buffered) | core | `M-6` |
| `src/renderer/gl.*` | `platform/gl.rs` (`gl` crate bindings) | app | `M-7` |
| `src/renderer/renderer.*` | `renderer/mod.rs` | app | `M-7` |
| `src/renderer/textures.*`, `csrc/stb_image.*` | `renderer/textures.rs` (`image` crate, PNG) | app | `M-7` |
| `assets/shaders/*` | unchanged (GLSL 1.20) | app | `M-7` |
| `src/audio/audio.*` | `platform/audio.rs` (positional sound added by `6b`) | app | `M-8` |
| `src/main.c` | `main.rs` | app | `M-9` |
| `tests/physics_test.c` | `crates/openstrike-core/tests/physics.rs` + golden traces | core | `M-6` |

### Rust file status table (updated by every task)

| File | Status | Task |
|---|---|---|
| `Cargo.toml`, `rust-toolchain.toml`, `deny.toml`, `rustfmt.toml`, `clippy.toml`, `.cargo/config.toml` | ✅ created | `M-1` |
| `.github/workflows/ci.yml` | ✅ created | `M-1` / `M-2` |
| `core/src/lib.rs` | ✅ created | `M-1` |
| `app/src/main.rs` | ✅ created | `M-1` |
| `core/src/{math,types,fixed}.rs` | ✅ created | `M-3` |
| `core/tests/{no_alloc,math_parity,determinism}.rs`, `tests/support/counting_alloc.rs`, `tests/data/math_golden.json` | ✅ created | `M-3` |
| `core/src/map/{mod,load,zones,waypoints}.rs` | ✅ created | `M-4` |
| `core/tests/{map_golden,map_validation}.rs`, `tests/data/{map_golden,astar_golden}.json` | ✅ created | `M-4` |
| `fuzz/{Cargo.toml,fuzz_targets/fuzz_map_load.rs,corpus/fuzz_map_load/*}` (outside the workspace) | ✅ created | `M-4` |
| `core/src/physics/{mod,collision,broadphase}.rs` | ✅ created | `M-5` |
| `core/src/physics/{pmove,log}.rs` | ✅ created | `M-6` |
| `core/tests/penetration.rs` | ✅ created | `M-6d` |
| `core/tests/hull.rs` (11 tests); edits in `physics/{collision,pmove,mod}.rs`, `tests/{physics,no_alloc}.rs` | ✅ created / edited | `HULL-1` |
| `app/src/lib.rs` (library target the integration tests drive) | ✅ created | `M-7` |
| `app/src/platform/{mod,gl,window}.rs`, `app/src/renderer/{mod,batch,textures}.rs` | ✅ created | `M-7` |
| `app/tests/gl_smoke.rs`, `app/tests/support/counting_alloc.rs`, CI job `gl-smoke` | ✅ created (text block added by `7a-1`) | `M-7` |
| `app/src/platform/audio.rs`, `app/tests/{audio_optional,audio_dummy}.rs` | ✅ created | `M-8` |
| `app/tests/audio_positional.rs` (positioning, entity table and surfaces on the dummy driver) | ✅ created | `6b` |
| `app/src/renderer/text.rs` (TTF text, ortho quad, 32-line cache) | ✅ created | `7a-1` |
| `app/src/renderer/draw2d.rs` (2D shapes: pure geometry + one fixed vertex batch) | ✅ created | `7a-2` |
| `core/src/hud_state.rs` (HUD data model, crosshair and flash timers, stack number formatting, radar and kill feed of `7c-1`, round timer and score of `7c-2`) | ✅ created | `7b` |
| `app/src/renderer/hud.rs` (bottom bar, crosshair, damage flash, C4 indicator, radar and kill feed, round timer and score: one shape batch) | ✅ created | `7b` |
| `app/src/renderer/radar.rs` (radar panel and projection, kill feed layout and fade) | ✅ created | `7c-1` |
| `core/src/weapons/{mod,table}.rs` (the single weapon table: `WeaponId`, `WeaponData`, `WEAPONS`, lookups), `core/tests/weapons_table.rs` | ✅ created | `8a` |
| `core/src/weapons/raycast.rs` (bullet trace: map through the broadphase plus the player boxes), `core/tests/raycast.rs` | ✅ created | `8b-1` |
| `core/src/weapons/damage.rs` (damage: zone, distance fall-off, penetration and armour), `core/tests/damage.rs` | ✅ created | `8b-2` |
| `core/src/weapons/recoil.rs` (fixed recoil pattern per weapon, spread cone, xorshift32, burst recovery), `core/tests/recoil.rs` | ✅ created | `8b-3` |
| `core/src/weapons/shot.rs` (one shot from trigger to health: stance recoil, trace, zone, damage, practice dummy; TUNING range and respawn) | ✅ created | fix 0.0.69 |
| `core/src/weapons/reload.rs` (reload, draw and switch state machine in ticks), `core/tests/reload.rs` | ✅ created | `8c` |
| `core/src/game/{mod,health}.rs` (HP, armour, helmet, death, respawn, fall and explosion damage), `core/tests/health.rs` | ✅ created | `8e` |
| `core/src/game/grenades.rs` (flight, bounce, rest and the fixed 16-slot table of the six grenades), `core/tests/grenades_physics.rs` | ✅ created | `9a` |
| `core/src/game/grenade_effects.rs` (HE damage, flash blindness, smoke, fire and decoy in fixed tables), `core/tests/grenade_effects.rs` | ✅ created | `9b` |
| `core/src/game/rounds.rs` (round phase machine, timers of `06`, results, score, side swap, `RoundReset`, event queue), `core/tests/rounds.rs` | ✅ created | `10a` |
| `core/src/game/economy.rs` (money, bonuses of `06`, clamp, buy validation, categories and equipment prices), `core/tests/economy.rs` | ✅ created | `10b` |
| `core/src/game/bomb.rs` (C4 plant, timer, defuse, explosion, victory hooks and `RoundReset`), `core/tests/bomb.rs` | ✅ created | `10c` |
| `app/src/renderer/buy_menu.rs` (simple buy menu panel over the HUD, one shape batch) | ✅ created | `10b` |
| `app/src/renderer/effects.rs` (one square per active effect plus the blindness overlay, one shape batch) | ✅ created | `9b` |
| `core/src/settings.rs` (persistent settings: parser, validation, save/load, key table), `core/tests/settings.rs` | ✅ created | `11` |
| `app/src/ui/settings_screen.rs` (settings panel over the game, six tabs, one shape batch) | ✅ created | `11` |
| `fuzz/fuzz_targets/fuzz_settings.rs` + `fuzz/corpus/fuzz_settings/*` | ✅ created | `11` |
| `app/src/ui/state.rs` (global `AppState` Menu ↔ Game, `StateEvent`, transitions) | ✅ created | `12a` |
| `app/src/ui/menu_scene.rs` (`MenuScene` orbital camera, deterministic trig, no-tick update) | ✅ created | `12a` |
| `app/src/ui/menu.rs` (main-menu side panel: `MenuAction`, `MenuLayout`, `MainMenu`, fixed credits overlay) | ✅ created | `12b` |
| `app/src/ui/multiplayer_screen.rs` (multiplayer menu: Choose/Create/Join pages, `ConnectionState`, host/client session glue, loopback tests) | ✅ created | `12c` |
| `assets/maps/menu_scene.json` (light menu scene in the map format), `app/tests/gl_smoke.rs` menu block, `core/tests/map_validation.rs` embedded entry | ✅ created / edited | `12a` |
| `assets/fonts/{Rajdhani-Regular.ttf,OFL.txt,CREDITS.md}` (OFL 1.1 font, credited and hash-pinned) | ✅ created | `7a-1` |
| `app/src/main.rs` (64 Hz loop, input, logger, `--version`, `--selftest`) | ✅ | `M-9` |
| `app/src/platform/file_log.rs` (log file + panic hook) | ✅ | `M-9` |
| `app/tests/gl_asan.rs` (GL wrappers under ASan) | ✅ created | `I-1` |
| `.github/workflows/fuzz.yml`, `scripts/new_fuzz_target.sh`, `docs/QUALITY.md` | ✅ created | `I-1` |
| `docs/BUILD.md`, `scripts/bootstrap.sh`, `scripts/bootstrap.ps1`, alias `check-all` in `.cargo/config.toml` | ✅ created | `I-2` |
| `net/src/{lib,transport}.rs` (`openstrike-net`: ENet 1.3.18 via `rusty_enet 0.4.0`) | ✅ created | `13a-1` |
| `net/src/handshake.rs` + `tests/handshake_loopback.rs` (`openstrike-net` host, handshake state machines), `core/src/net/{mod,protocol}.rs` (`PKT_CONEXION` codec), `fuzz/fuzz_targets/fuzz_decode_connection.rs` + corpus | ✅ created | `13a-2` |
| `core/src/net/wire.rs` (`Reader`/`Writer`/`WireError`, little-endian codec), `core/src/net/protocol.rs` (`PacketType` and packet constants), `net/src/stats.rs` (`NetStats`, feature `net-stats`), `net/src/transport.rs` (`send_reliable`/`send_realtime`/`poll`, `NetEvent`, limits), `net/tests/packet_api.rs` + `net/tests/support/counting_alloc.rs` | ✅ created / edited | `13a-3` |
| `net/tests/loopback.rs` (headless loopback: both channels, 8,000 B reassembly, 1,201 B reject, disconnect, timeout, invalid packets), `net/tests/decoder_smoke.rs` (deterministic decoder fuzz smoke), `net/tests/interop.rs` + `ci/interop/enet_client.c` (H-16 against C ENet 1.3.18), `ci/pins.env` (`ENET_SRC_TARBALL_URL`), `.github/workflows/ci.yml` (`net-loopback`, `net-interop`) | ✅ created / edited | `13a-4` |
| `core/src/net/session.rs` (`Session`, `SessionPlayer`, `SessionEvent`, slots 0–9, balanced teams, team spawns, fixed 16-event queue), `net/src/session_glue.rs` (`SessionGlue` host handshake ↔ session), `core/tests/session.rs` | ✅ created | `13b-1` |
| `core/src/net/input_queue.rs` (`InputQueues`, `InputReject`, `InputCounters`, `AppliedInput`, 8-command queues, application and starvation), `core/src/net/protocol.rs` (`InputCmd` codec, `InputError`, `INPUT_FLAG_*`), `core/tests/input_queue.rs`, `fuzz/fuzz_targets/fuzz_decode_input.rs` | ✅ created / edited | `13b-2` |
| `core/src/net/snapshot.rs` (`SnapshotHeader`, `PlayerState`, `Snapshot`, `SnapshotHistory`, `build_snapshot`, `SnapshotScheduler`, `SnapshotError`, `SnapshotPhase`), `core/src/net/protocol.rs` (`SNAPSHOT_*` constants), `core/tests/snapshot.rs`, `fuzz/fuzz_targets/fuzz_decode_snapshot.rs` | ✅ created / edited | `13b-3` |
| `core/src/net/client_input.rs` (`InputClock`, `ClientInput`, `LocalInput`, `ClientInputError`, 128-entry prediction ring, 30 Hz send schedule), `core/src/net/protocol.rs` (`INPUT_RATE_HZ`, `INPUT_ANGLE_SCALE`, `encode_yaw_x100`, `encode_pitch_x100`), `core/tests/client_input.rs` | ✅ created / edited | `13c-1` |
| `core/src/net/predict.rs` (`Prediction`, `PredictionEntry`, `PredictionError`, `phys_input_from_cmd`, 128-entry `{ tick, pos, vel, input }` ring), `core/tests/predict.rs` | ✅ created | `13c-2` |
| `core/src/net/reconcile.rs` (`Reconciler`, `decide`, `ReconcileDecision`, `ReconcileAction`, `ReconcileOutcome`, `ReconcileCounters`, 1.0 u threshold, replay/snap), `core/tests/reconcile.rs` | ✅ created | `13c-3` |
| `core/src/net/events.rs` (`Event`, `EventPayload`, `EventError`, `EventReject`, `EventCounters`, `EventSeq`, `EventWindows`, `payload_len`, `EVENT_WINDOW` 64, `EVENT_TICK_WINDOW` 128), `core/src/net/protocol.rs` (`EVENT_*` constants), `core/tests/events.rs`, `fuzz/fuzz_targets/fuzz_decode_event.rs` + corpus | ✅ created / edited | `13d-1` |
| `core/src/net/validate.rs` (`RejectReason`, `Correction`, `ValidationOutcome`, `ReasonLog`, `HostView`, `PlayerView`, `ValidationCounters`, `Validator`, pure `check_*` functions, `fire_interval_ticks`, `defuse_time_ticks`, `buy_item_id`/`buy_item_from_id`, `radio_message_valid`, `event_type_index`, `EVENT_RATE_*`, `DEFUSE_RANGE` 80.0, `GRENADE_*`, `BUY_*`, `FIRE_MODE_MAX` 1, `RADIO_MESSAGE_COUNT` 8, `REASON_LOG_CAPACITY` 64), `core/tests/validate.rs` | ✅ created | `13d-2` |
| `core/src/net/remote.rs` (`RemotePlayer`, `RemoteSnapshot`, `REMOTE_SNAPSHOT_CAPACITY` 3, `REMOTE_UNSTABLE_MS` 500), `core/tests/remote.rs` | ✅ created | `14a` |
| `core/src/net/interpolate.rs` (`RemoteRenderClock`, `RenderTick`, `InterpolatedPose`, `interpolate_position`, `interpolate_angle_deg`, `interpolate_between`, `interpolate_at`, `REMOTE_RENDER_DELAY_MS` 100, `REMOTE_RENDER_DELAY_TICKS` 6.4), `core/tests/interpolate.rs` | ✅ created | `14b-1` |
| `core/src/md2.rs` (`Md2Model`, `Md2Frame`, `Md2Triangle`, `Md2TexCoord`, `Md2Animation`, `Md2Clip`, `Md2FramePose`, `Md2Error`, `select_animation`, `md2_to_world`, `MD2_MAX_*`/`MD2_*_FRAME_TICKS`), `core/tests/md2.rs` (10 tests), `app/src/renderer/md2.rs` (`Md2Renderer`, `Md2Instance`, `Md2Team`, `model_matrix`, `blend_frames`, `MD2_MEMORY_BUDGET_BYTES`), `assets/models/{player_ct.md2,player_t.md2,README.md}`, `fuzz/fuzz_targets/fuzz_md2.rs` + corpus, `app/tests/gl_smoke.rs` model block | ✅ created / edited | `14b-2` |
| `net/src/match_loop.rs` (`HostMatch`, `ClientMatch`, `MatchError`, `starting_loadout`, `default_client_spawn`, `input_cmd_from_local`, `cycle_target`, `TICK_US`, `SENT_EVENT_SLOTS`), `net/src/{handshake,session_glue,lib}.rs` (raw match poll/send surface, `MatchPacket`, `from_host`/`sync_match`), `net/tests/vertical_slice.rs` (loopback + zero-allocation deterministic updates), `app/src/renderer/remote.rs` + `app/src/renderer/mod.rs` (fixed placeholders), `app/src/{main,ui/multiplayer_screen}.rs` (hand-off, match loops, actions/HUD/summary log), `app/tests/gl_smoke.rs` placeholder smoke | ✅ created / edited | `13e-1` |

### M-3 — core foundations (implemented, repo `0.0.5`, 2026-12-04)

| Item | Real API / value |
|---|---|
| `types::TICK_RATE` | `u32 = 64` |
| `types::TICK_DT` | `f32 = 1.0 / 64.0` (exact in `f32`) |
| `math::sin_deg`, `cos_deg`, `atan2_deg`, `sqrt` | `libm::sinf/cosf/atan2f` plus `f32::sqrt` (IEEE-exact; `libm::sqrtf` uses `sqrtss` inline asm that Miri cannot run); the only trigonometry the crate may use |
| `Vec3` | `new`, `ZERO`, `add`, `sub`, `scale`, `dot`, `cross`, `length`, `normalize` (zero/non-finite → `ZERO`, never `NaN`) |
| `Mat4` | `m: [f32; 16]` column-major; `identity`, `mul`, `perspective`, `look_at`, `fps_view` |
| `fixed::FixedVec<T: Copy + Default, N>` | `CAPACITY`, `new`, `push -> Result<(), Full>`, `pop`, `get`, `as_slice`, `clear` |
| `fixed::Ring<T: Copy + Default, N>` | `CAPACITY`, overwriting `push`, `get(i)` from the oldest, `clear` |
| `fixed::FixedStr<N>` | UTF-8, truncates on a character boundary; `push_char -> bool`, `push_str -> usize`, `from_text`, `as_str`, `clear` |
| `fixed::Full` | overflow error (`Display` + `std::error::Error`) |
| Tests | 20 unit tests; `no_alloc` (+ negative control); `math_parity` (C trace, `1e-5` relative); `determinism` (FNV-1a hash, H-19) |
| Fixture | `crates/openstrike-core/tests/data/math_golden.json` — the fixed inputs of `golden_dump.c`; `golden/` is gitignored, so the trace is committed under `tests/data/` |

### M-4 — map, zones and waypoints (implemented, repo `0.0.6`, 2026-12-04)

| Item | Real API / value |
|---|---|
| `map::MAP_MAX_VERTICES` · `MAP_MAX_FACES` · `MAP_MAX_TEX_NAME` · `MAP_MAX_NAME` · `MAP_FORMAT_VERSION` · `MAP_MAX_SPAWNS_CT`/`_T` · `MAP_MAX_WAYPOINTS` · `MAP_MAX_CONNECTIONS` | `65_536` · `4_096` · `64` · `64` · `1` · `10`/`10` · `256` · `8` |
| `MapVertex` | `#[repr(C)]` `pos: [f32; 3]`, `uv: [f32; 2]`, `light: [f32; 3]` — 32 B enforced by a compile-time `assert` (it is the VBO layout) |
| `MapFace` | `vertex_start: u32`, `vertex_count: u32` (non-zero multiple of 3), `texture: FixedStr<64>` |
| `Map` | `name`, `version`, `vertices: Box<[MapVertex; 65_536]>`, `faces: Box<[MapFace; 4_096]>`, `spawns_ct`/`spawns_t` + counts, `bomb_site_a`/`bomb_site_b`/`buy_zone_ct`/`buy_zone_t` as `Option<ZoneAabb>`, `bounds_min`/`bounds_max`, `waypoints: Graph`. The handle is ≈ 8 KB; the tables (≈ 2.4 MB) live on the heap |
| `Map::from_json_bytes(&[u8]) -> Result<Box<Map>, MapError>` | `serde_json`, no `deny_unknown_fields`; UTF-8 BOM tolerated; a repeated key inside a face keeps its **first** value (the C prescan ignores the later one); every limit is an `Err`, never a truncation |
| `Map::load(path)` | `std::fs::read` + `from_json_bytes` (init time only) |
| `Map::validate()` | face ranges inside the vertex array + symmetric waypoint connections (load tolerates asymmetry, the test reports it) |
| `MapError` | `Io`, `Json`, `LimitExceeded { what, value, max }`, `EmptyFace`, `FaceNotTriangulated`, `FaceRangeOutOfBounds`, `NonFinite`, `ConnectionOutOfRange`, `AsymmetricConnection`, `InternalBuffer` (`Display` + `std::error::Error`) |
| Zones | `ZoneAabb::new`, `ZoneAabb::contains` (borders included); `Map::{is_bomb_site_a, is_bomb_site_b, can_buy_ct, can_buy_t}`, `Map::{spawn_ct, spawn_t}` → `Vec3::ZERO` when the index is out of range |
| `waypoints::Graph` | 256 inline nodes in file order; `count`, `is_empty`, `nodes`, `node`, `push_node`, `nearest` (O(n) on squared distance, lowest index on a tie), `find_path(&mut AStarWork, from, to, &mut [u16]) -> usize`, `first_asymmetric`, `is_symmetric` |
| `waypoints::AStarWork` | caller-owned work area (the C version used a `static`): cost/estimate/parent/open/closed/scratch, ≈ 6 KB on the stack, `new()`/`Default`, re-entrant |
| Tests | `map_golden` (name, counts, bounds, spawns, zones, adjacency and the 81 ordered A* paths at `1e-6`; unknown keys; repeated key; every limit and malformed input; `validate`), `map_validation` (every asset: load, validate, symmetry, A* from each spawn; directory cross-check), `no_alloc` (zone queries + `find_path`), unit tests in `map/*` |
| Fixtures | `tests/data/map_golden.json`, `tests/data/astar_golden.json` — distilled from `legacy-c/tests/golden_dump.c` (`dump_map`/`dump_astar`); `golden/` is gitignored, so they are committed like `math_golden.json` |
| Fuzz | `fuzz/fuzz_targets/fuzz_map_load.rs` (crate outside the workspace), seed corpus `fuzz/corpus/fuzz_map_load/` (test room, truncated, minimal, invalid, garbage), CI job `fuzz-smoke` (60 s per push) |

### M-5 — collision queries and integrated broadphase (implemented, repo `0.0.7`, 2026-12-04)

| Item | Real API / value |
|---|---|
| `physics::SV_STEPSIZE` | `f32 = 18.0` (since `M-6`) — the value of `06`; PD-1 closed by `D-47`, so the `32` that `origin/main` gave the C code is not ported |
| `physics::{PLAYER_RADIUS, WALL_NORMAL_Y_MAX, PARALLEL_EPSILON, MIN_RAY_DISTANCE, GEOMETRIC_EPSILON}` | `16.0` · `0.3` · `1e-6` · `1e-6` · `0.001` |
| `physics::{STEP_UP_AHEAD_DIST, STEP_UP_RAY_MARGIN, STEP_UP_NORMAL_Y_MIN, STEP_UP_MIN_DELTA}` | `20.0` · `2.0` · `0.95` · `0.5` |
| `physics::{CROUCH_HEIGHT_STAND, CROUCH_HEIGHT_DUCK, FLOOR_RAY_ORIGIN_FACTOR, FLOOR_MAX_DIST_MARGIN}` | `72.0` · `36.0` · `0.5` · `2.0` |
| `physics::{CEILING_NORMAL_Y_MAX, CEILING_RAY_MARGIN}` | `-0.7` · `4.0` |
| `broadphase::{MAX_CELLS_PER_AXIS, MIN_CELL_SIZE}` | `64.0` cells per axis · `32.0` units (`2 · PLAYER_RADIUS`); the cell is `max(largest extent / 64, 32)`, derived from the map |
| `broadphase::Tri` | `v0`, `v1`, `v2`, `normal`, `mins`, `maxs` (72 B); normal and AABB precomputed at load; a degenerate triangle normalises to `Vec3::ZERO` |
| `broadphase::Broadphase` | `Box<[Tri]>` plus compact cell lists (`starts`, `indices`); `build(&Map)`, `build_with_cell_size(&Map, f32)`, `build_brute_force(&Map)` (one cell), `build_from_vertices(&[[Vec3; 3]])` (soup, tests); `triangle_count`, `triangle`, `is_empty`, `cell_size`, `for_each_in_aabb`, `for_each_on_ray` (3D DDA), `for_each_on_segment` |
| `collision::{RayHit, FloorHit, ClosestHit}` | `{ t, normal }` · `{ hit, y, normal }` (default = the C zeroed result) · `{ triangle, t, normal }` |
| `collision::ray_triangle` | Möller–Trumbore, orientation-free, `t` in units of `dir`; parallel threshold `1e-6`; misses `t < 1e-6` |
| `collision::closest_hit` | Lowest `t` over the grid, lower triangle index on a tie (the C face order) |
| `collision::detect_floor` | Ray down from `pos.y + 0.5 · box`, reach `0.5 · box + SV_STEPSIZE + 2`; only `normal.y > 0` |
| `collision::block_walls` | Wall when `abs(n.y) < 0.3`; ray along `−n` at `y + 2`, `y + box/2`, `y + box − 2`; push out to 16 and slide; candidates sorted in map order (cap `1024`, finding below) |
| `collision::try_step_up` | Ray down from `pos + wish · 20 + (0, STEP + 2, 0)`; flat steps only (`n.y ≥ 0.95`); delta in `0.5..=STEP`; moves to the probed point |
| `collision::ceiling_blocked` | Ray up from `pos.y + box`, reach `72 − box + 4`; ceiling when `normal.y < −0.7` |
| Tests | `tests/collision.rs` — golden floor grid + wall + step-up, 10,000 ray and 1,000 box equivalences against `build_brute_force`, floor/walls/step-up/ceiling equivalence with two cell sizes, the 50,000-triangle bound, the empty map, floor and wall behaviour; `no_alloc` extended with all six queries |
| Fixture | `tests/data/collision_golden.json` — distilled from `dump_collision` of `legacy-c/tests/golden_dump.c`; `golden/` is gitignored, so it is committed like `math_golden.json`. Since `M-6` it is the `SV_STEPSIZE = 18` dump: only the version field and the note differ from the step-32 one |

### M-6 — `pmove`, crouch and the physics log (implemented, repo `0.0.8`, 2026-12-04)

| Item | Real API / value |
|---|---|
| `physics::SV_STEPSIZE` | `f32 = 18.0` — the value of `06`; PD-1 resolved by `D-47` (the `32` of `origin/main` is not ported, `06` is not corrected) |
| `pmove::PhysInput` | `wish_dir: Vec3`, `jump` (rising edge, owned by `M-9`), `jump_held`, `crouch`, `walk`; `Default` |
| `pmove::PhysPlayer` | `pos`, `vel`, `on_ground`, `crouched`, `walking`, `ticks_on_ground: u8` (saturating), `coyote_ticks: u8`, `jump_buffer_ticks: u8`, `crouch_height`, `crouch_target`, `crouch_transition: u8`. `Default` initialises every field (closes F-21); `PhysPlayer::at(spawn)` is the C `phys_player_init` |
| `PhysPlayer::tick(&PhysInput, &Map, &Broadphase, dt)` | The twelve steps of `sistemas/02_FISICA_Y_COLISIONES.md` §2 in order: save the ground flag, crouch, jump buffer, jump cut, jump decision, friction/acceleration or gravity + air strafe, integrate, block walls, step-up (only after a block and never on the jump tick), floor snap (`0.5` flat / `SV_STEPSIZE` on a ramp), coyote time, ticks-on-ground. `map` is kept for the `M-9` call site; the queries go through the grid |
| `PhysPlayer::view_height` | `28 + 36 · clamp((crouch_height − 36) / 36, 0, 1)` → 28 ↔ 64 |
| `pmove` constants | `SV_GRAVITY 800`, `SV_MAXVELOCITY 3500`, `SV_FRICTION 5.5`, `SV_STOPSPEED 80`, `SV_ACCELERATE 5.5`, `SV_AIRACCELERATE 12`, `AIR_WISH_SPEED 30`, `BHOP_MAX_SPEED 320`, `BHOP_GRACE_TICKS 6`, `SPEED_RUN 250`, `SPEED_WALK 130`, `SPEED_DUCK 85`, `JUMP_IMPULSE 301.993012`, `VIEW_HEIGHT_STAND 64`, `VIEW_HEIGHT_DUCK 28`, `JUMP_CUT_VEL 120`, `COYOTE_TICKS 2`, `JUMP_BUFFER_TICKS 3`, `CROUCH_TRANSITION_TICKS 8` (all from `06`, pinned by a test) |
| `physics::log` | `EventKind` (`Crouch`, `JumpBuffer`, `Jump`, `Land`, `StepUp`, `Coyote`), `LogEntry { kind, pos, vel, value, crouch_height }`, `LOG_CAPACITY 512`; `event`, `jump`, `land`, `step_up`, `snapshot(&mut [LogEntry])`, `dropped()`, `clear()`. Cargo feature `phys-log` (off by default): off is an empty inline no-op, on is a thread-local fixed ring; neither writes a file and neither allocates (F-26, `D-40`) |
| Tests | `tests/physics.rs`: golden replay of the 14 `physics_step18` cases (3,312 ticks, `1e-3` per component, flags and counters exact), constants against `06`, each clear wall at one radius, corner, ramp up/down, still on a ramp, crouch transition and view, crouched speed + 16-unit step, **low ceiling executed** on a synthetic floor + ceiling grid (F-30), jump beside a block, jump height and landing, no double jump, FNV trace hash (H-19). `tests/no_alloc.rs` runs 10,000 ticks |
| Fixtures | `tests/data/physics_step18_golden.json` — the 14 files of `golden/physics_step18` joined verbatim; `tests/data/collision_golden.json` is the step-18 dump |
| CI | `legacy-c.yml` job `golden-check` copies the step-18 traces to `golden/step18/` before the 32 build overwrites them, and uploads `golden/` as the `golden-traces` artifact (7 days): that artifact is the oracle source |

### M-6b — test-room geometry and the waypoint guard (implemented, repo `0.0.9`, 2026-12-05)

| Item | Real API / value |
|---|---|
| 32 u box | `x ∈ [−220, −188]`, `z ∈ [−16, 16]`, top at `y = 32` — translated 104 u west from `x ∈ [−116, −84]`; the 6 faces and their winding are unchanged |
| Why that place | the whole graph lives at `x ≥ −170`, so all 36 edges clear the box by 18 u (`PLAYER_RADIUS` 16 + 2); moving it along `z` cannot work: the diagonals `1↔6`, `2↔6`, `4↔6`, `3↔7`, `3↔8` cross any `z` band at that `x` |
| Constraint kept | frozen `legacy-c/tests/physics_test.c` climbs the box walking west from the origin with its own `SV_STEPSIZE = 32`, so the box stays on the `z = 0` line |
| Guard test | `crates/openstrike-core/tests/collision.rs` → `every_waypoint_edge_is_walkable_at_floor_level`: for each of the 36 edges a standing player walks from node to node with the real `pmove` tick (`GUARD_MAX_TICKS = 320`) and must come within one radius; it failed on the box in the corridor (`47507721846`) and passes after the move |
| Fixtures | `tests/data/physics_step18_golden.json` re-distilled from the `golden-traces` artifact of run `47508892215`: only `step_32u_box` changed (the player no longer starts on the box top; it stops at `x = −172`); `collision_golden`, `map_golden` and `astar_golden` re-compared against the same dump and identical |

### M-6d — positional resolution (implemented, repo `0.0.10`, 2026-12-05)

| Item | Real API / value |
|---|---|
| `collision::resolve_penetration(pos, crouch_height, &Broadphase) -> Option<Penetration>` | The "am I inside something?" query of finding `F-32`. **The tick never calls it**: the 14 `physics_step18` traces keep the frozen behaviour; `M-9` calls it on spawn and on every teleport, and the map tasks on a loaded spawn list |
| `collision::Penetration` | `push: Vec3` (total displacement), `corrections: u8`, `triangles: u32` (examined; the test bounds it) |
| Box model | `x ± PLAYER_RADIUS`, `y .. y + crouch_height`, `z ± PLAYER_RADIUS` — the same box every other query uses |
| Depth per face | wall (`\|n.y\| < 0.3`): `PLAYER_RADIUS − signed_distance`, so a box whose axis sits on the face needs exactly one radius; floor (`n.y ≥ 0.3`): the feet below the plane; ceiling (`n.y ≤ −0.3`): the top above the plane. The probes start just behind the box face, so a touching box reports 0 instead of being lost to the `t < 1e-6` rule of `ray_triangle` |
| Direction | Along the face normal, i.e. to the side the normal points to. The smallest depth wins; the lowest triangle index breaks a tie (map order, like every other query) |
| Bounds | A face only counts when the box **straddles** it (the box must have geometry on both sides of the plane), which bounds a wall correction to `2 · PLAYER_RADIUS` and a floor/ceiling one to the box height; `PENETRATION_MAX_ITERATIONS` 4 (a corner needs one push per face); query box `PLAYER_RADIUS + 1`, because every hit point then lies inside the box AABB expanded by one radius |
| Why the straddle rule | A longer probe also reaches the **far** face of a thin brush, so a spawn standing next to the box would be pushed through it: CI run of the first `M-6d` commit showed exactly that (the far face reported 64 u of penetration to a player 0 u from the near one) |
| `PhysPlayer::resolve_penetration(&mut self, &Broadphase) -> bool` | Applies the push, removes the velocity component into the face, and takes `on_ground` from a fresh floor probe (`rest_on_floor`: step 10 of the tick without the movement), clearing the jump buffer and the coyote window so a press made before a spawn cannot fire |
| Tests | `tests/penetration.rs`: both `x` faces and both `z` faces of the 32 u box, an open spawn untouched, a box whose axis is on a wall face pushed exactly one radius, the velocity filter, floors and ceilings on a synthetic grid, and the triangle bound. `tests/no_alloc.rs` runs the query inside `assert_no_alloc`; `tests/physics.rs` still proves the tick's traces are unchanged |
| Not covered | The tick still resolves nothing by itself (parity), there is no moving geometry yet, and a box that no longer straddles a face (buried deeper than one radius) is left alone instead of being pushed through the brush |
| CI | run `47521063365` on `b262841`: all twelve jobs green (fmt, clippy, both test jobs, Miri, deny, fuzz smoke, win7, Wine, Linux) |

### HULL-1 — hull pass of the collision (implemented, repo `0.0.25`, 2026-12-09, `D-50`)

| Item | Real API / value |
|---|---|
| Design | A second pass **layered on the C tick**; the 14 `physics_step18` traces and `EXPECTED_TRACE_HASH` are unchanged because the golden and hash tests set `hull_pass = false` |
| `PhysPlayer::hull_pass: bool` | Default `true` (`PhysPlayer::at` and `Default`). Gates only ledge support (`rim_floor`) and the head (`block_ceiling`): the two fixes the C trace contradicts. Corners, slope limit, fast fall and step clearance are always on |
| `physics::{WALKABLE_NORMAL_Y_MIN, STEEP_NORMAL_Y_MAX, FLOOR_SUPPORT_RADIUS, HEAD_RAY_SPREAD, STEP_CLEARANCE_TOLERANCE}` | `0.7` · `STEEP_NORMAL_Y_MAX` (read it in `mod.rs`) · `15.0` · `11.0` · `1.0` |
| `collision::block_walls` | Now also runs a **cylinder pass** (`push_out_of_corners`, `wall_contact`, `horizontal_gap`): faces with `\|n.y\| < 0.7` are clipped to `[feet + 2, feet + box − 2]` into a stack `Polygon` (≤ 5 vertices, Sutherland–Hodgman); the closest point to the axis on the XZ plane gives a push of `PLAYER_RADIUS − gap`. It acts only when the axis is in front of the face plane (`normal · (middle − v0) > 0`) and the player moves into it |
| `collision::detect_floor_swept(bp, pos, box, fall, rim_support)` | Floor ray whose origin is `max(box · 0.5, fall + 1)` above the feet, so only falls longer than 35 u change anything; `rim_support` enables `rim_floor` (flat floors `n.y ≥ 0.95` within 15 u of the axis). `detect_floor` stays as the wrapper (`fall = 0`, rim on) |
| `collision::block_ceiling(bp, &mut pos, &mut vel, old_y, box)` | Five vertical head rays from `old_y + box − 1`; clamps `pos.y` under the ceiling (never below `old_y`) and zeroes `vel.y`. Called in `tick` right after integration, only when `hull_pass` |
| `collision::try_step_up` | Now asks `has_room` before moving: `lowest_ceiling_above` must leave the crouch height free and `max_wall_overlap` must be ≤ `STEP_CLEARANCE_TOLERANCE`. It still moves 20 u ahead in one tick (as C) |
| Walkable limit | Floor rays skip faces with `normal.y < 0.7` (about 45°); faces in `[0.3, 0.7)` are walls for the cylinder pass |
| Tests | `tests/hull.rs` (11): convex corner, wall end, thin band, doorway, rim, edge through the tick, steep and walkable slope, head under a ceiling, fast fall (both `hull_pass` values), step under a low ceiling. `tests/no_alloc.rs` runs `detect_floor_swept` and `block_ceiling` inside `assert_no_alloc`. `tests/physics.rs`: `ramps_are_climbed_and_descended` walks 100 ticks (was 60) |
| Not covered | The 20 u step-up jump; the cut at `BLOCK_MAX_CANDIDATES = 1024` still drops the extra triangles, but it is counted now (`HULL-2`); player–player collision |

### HULL-2 — close the hull pass (implemented, repo `0.0.30`, 2026-12-11)

| Item | Real API / value |
|---|---|
| `collision::block_walls_checked(bp, &mut pos, &mut vel, dt, box, &mut bool) -> bool` | The body of `block_walls`; sets the flag when a triangle arrives and the candidate array is full, and stops one triangle after the cap |
| `collision::block_walls(...)` | Unchanged signature and result; a wrapper that passes a throw-away `bool` |
| `collision::BLOCK_MAX_CANDIDATES` | `1024`, now `pub` so the caller and the tests name the same bound |
| `PhysPlayer::wall_overflows: u32` | Ticks whose wall gather hit the cap, saturating; `0` in `Default` (and so in `at`) |
| Behaviour | The candidate array and the order of the first 1,024 do not change, so the 14 golden traces and `EXPECTED_TRACE_HASH` are identical |
| Tests | `tests/hull.rs`: `more_triangles_than_the_candidate_cap_are_counted_not_hidden` (1,300 floors), `fewer_triangles_than_the_candidate_cap_are_not_counted` (900), `the_32u_box_of_the_test_room_cannot_be_cut_across_its_corner` (three diagonal runs at the corner). `tests/no_alloc.rs` calls `block_walls_checked` inside `assert_no_alloc` |
| Not covered | The extra triangles are still dropped (only reported); the 20 u step-up jump; player–player collision |

### M-7 — platform glue and renderer (implemented, repo `0.0.11`, 2026-12-06)

| Item | Real API / value |
|---|---|
| `platform::window::Window` | `new(title)`, `with_size(title, w, h)`, `load_gl`, `size`, `swap`, `event_pump`, `set_relative_mouse`, `is_context_current`; constants `WINDOW_WIDTH` 1280, `WINDOW_HEIGHT` 720, `GL_CONTEXT_VERSION` (2, 1), `DEPTH_BITS` 24. Fixed order: GL attributes → window `.opengl()` → context → `gl::load_with` → `VSync` (a refused `VSync` only logs). `context` is the **first** field so `Drop` deletes it before the window. `WindowError::{Init, Video, Build, Context, Events}` |
| `platform::gl` | The only module with `unsafe` (one block per `gl::` call, each with `// SAFETY:`): `load_with`, `version_string`/`renderer_string`, `program_from_sources` (info logs to `log::error`), `create_vertex_buffer`/`upload_vertices`/`bind_array_buffer`/`delete_buffer`, `create_texture` (`GL_NEAREST`, `GL_REPEAT`, no mipmaps)/`bind_texture`/`delete_texture`, `attribute_location`/`uniform_location`, `enable_map_vertex_attribute` (stride `size_of::<MapVertex>()`, `offset_of!`)/`disable_map_vertex_attribute`, `use_program`/`delete_program`, `set_matrix`/`set_int`, `begin_frame`, `configure_3d_state` (depth test, cull back), `draw_arrays` (counts), `reset_draw_calls`/`draw_calls`, `read_rgba_pixels`, `live_objects`, `GlError`; the GL-error check runs in debug builds only |
| Object counters | `LiveObjects { buffers, textures, programs, shaders }` from four `AtomicU32`; every create/subtract goes through the wrappers, so the leak check needs no driver extension |
| `renderer::Renderer` | `new(width, height)` (reads `assets/shaders/world.{vert,frag}`, projection from `Camera::fov_deg` through `perspective_4_3`, built each frame), `load_map(&Map)` (textures → batches → VBO; reuses the buffer on reload), `draw_frame(&Camera, alpha)` (`alpha` reserved for `14b-1`), `draw_calls`, `batch_count`, `vertex_count`, `material_count`, `texture_index`, `textures`, `size`; `Drop` deletes the VBO and the program; **no allocation in `draw_frame`** |
| `renderer::Camera` | `pos: Vec3`, `yaw_deg`, `pitch_deg`, `const new`, `view()` = `Mat4::fps_view` (yaw 0 / pitch 0 → `-Z`) |
| `renderer::batch` (pure) | `build(&Map, texture_index) -> BatchSet { vertices: Vec<MapVertex>, batches: [Batch; 64], batch_count }`; one batch per material, faces in file order, vertices reordered at **load** time so each material is one contiguous `glDrawArrays` (the legacy per-run switching needed 11 calls for the test room, this needs 9); `Batch { first_vertex, vertex_count, material }`; `BatchError::{RangeOutOfBounds, TooManyVertices}` |
| `renderer::textures` | `MaterialTable` (pure: `with_fallback`, `register` → `Result<usize, TableFull>`, `index_by_name`, `name`, `len`, `is_empty`, `clear_real`), `Textures::{new, load_for_map, index_by_name, bind, material_count, material_name, size}`, `decode_png` (PNG only via the `image` crate, `flipv`, RGBA, > 512×512 → `TooLarge`), `TextureError::{Gl, Missing, Decode, TooLarge}`. Index 0 is the procedural 64×64 checkerboard, `MAX_MATERIALS` 64, a missing/undecodable/oversized PNG logs a warning and keeps the fallback |
| `main.rs` (M-7 scope only) | `--version` prints and exits **before** SDL (the `M-2` Wine gate runs it with no display); otherwise opens the window, loads the test room and draws until `Quit`/`Escape` with a static camera. `M-9` replaces the loop |
| Tests | 12 unit tests without GL (batch grouping, material table, PNG fixtures generated in the temp folder, camera, aspect); `tests/gl_smoke.rs` is a `[[test]]` with `required-features = ["gl-smoke"]` and `target_os = "linux"`, executed by the CI job `gl-smoke` under `xvfb-run` + Mesa (`LIBGL_ALWAYS_SOFTWARE=1`) |
| Measured (`gl-smoke`) | test room: **9 batches / 9 draw calls** (budget 10), 10 table entries (9 PNGs + fallback), 0 Rust allocations over frames 10–20, 10 reloads leave `LiveObjects` unchanged, a map with a missing texture draws with the fallback; screenshot artifact `gl-smoke-screenshot` |
| Finding F-29 | **Closed**: `assets/maps/sala_prueba.json` now names its nine PNGs (`floor`, `ceiling`, `wall_north/south/east/west`, `box_top`, `box_side`, `ramp`) instead of `checker` |
| CI | run `47636656230` on `6ffd637`: `gl-smoke` and the twelve existing jobs green (the first runs of the commit, `47633594049` and `47635042648`, exposed four real defects of this port: the face-order grouping, the MSVC job that had never linked SDL2, `RUSTFLAGS` overriding the `-L` paths of `.cargo/config.toml` in `win7-build`, and two tests still expecting the single `checker` material) |
| Windows link | The MSVC test job takes SDL2/SDL2_mixer/SDL2_ttf from vcpkg (`VCPKG_ROOT`, `VCPKGRS_DYNAMIC=1`, feature `sdl2-vcpkg` of the app crate); the `win7` job repeats the vendored `deps/windows/**` paths inside `RUSTFLAGS` |

### M-8 — audio with a non-fatal initialisation (implemented, repo `0.0.12`, 2026-12-06)

| Item | Real API / value |
|---|---|
| `platform::audio::Audio` | `new(&Sdl) -> Audio` **cannot fail** (finding F-25, decision `D-39`): a missing device, a busy device or an unknown driver logs one warning and returns a disabled instance. `is_enabled`, `channel_count` (0 while disabled), `sound_count`, `load_wav(&str) -> Option<SoundId>`, `play(SoundId) -> Option<i32>` (first free channel), `Drop` frees the chunks and then closes the device once |
| `platform::audio::SoundId` | `from_index(usize)`, `index() -> usize`; `Copy`; the slot is checked when playing, so an id that holds no sound is a warning, never a panic |
| Constants | `AUDIO_CHANNELS 32`, `AUDIO_FREQUENCY 44_100`, `AUDIO_OUTPUT_CHANNELS 2`, `AUDIO_CHUNK_SIZE 2048`, `MAX_SOUNDS 64` — the values of `sistemas/04_AUDIO.md` §2 and of the legacy `audio.c`, pinned by a unit test |
| Sound table | `[Option<Chunk>; MAX_SOUNDS]` filled at load time without allocating; `play` looks the slot up and plays through `Channel::all()` (`-1` = first free channel). The counting allocator of `tests/audio_dummy.rs` proves `play` makes zero allocations |
| Disabled instance | every call returns `None` and touches no SDL function; `close_device` is guarded by the `open` flag, so the device is never closed twice (the risk note of `M-8`) |
| Order in `Drop` | the `Chunk`s are released **before** `Mix_CloseAudio`: freeing them afterwards is undefined in `SDL2_mixer` |
| Not in scope | positional sound (`6b`), volume settings (`11`), music, new sound assets |
| Tests | `tests/audio_optional.rs`: an unknown `SDL_AUDIODRIVER` disables audio, every call is a no-op and dropping is safe. `tests/audio_dummy.rs`: `SDL_AUDIODRIVER=dummy` opens 32 channels, a generated 50 ms PCM WAV loads and plays, a missing file and a garbage file are `None` without taking a slot, an empty slot is a warning, `play` allocates nothing. One process each, so `SDL_AUDIODRIVER` cannot race another test |
| WAV fixture | generated in the system temp folder: the committed `assets/sounds/test.wav` has a **zeroed 44-byte header** (no `RIFF`/`WAVE`; `file` reports "data"), so `Mix_LoadWAV` rejects it — finding `F-36`, owned by the asset side (`M-8` ships no sound assets) |
| Windows packaging | `SDL2_mixer.dll` and `libxmp.dll` were already pinned in `ci/pins.env` (`M-2`) and copied next to the exe (`M-7`); `M-8` moves the import-table gate **after** packaging, so it now checks the exe and the four shipped DLLs (5 binaries, PASS) |
| CI | run `47641327602` on `b95aebc`: every job green, including clippy, Tests on Linux and Windows (both audio tests execute and pass on each), the Windows 7 build with the extended gate, Wine, GL smoke, Miri and the legacy C build |
| Not done (finding) | `--audio-selftest` is not implemented: `M-8` §6 asks for it but §7 does not allow `crates/openstrike/src/main.rs`. The device tests it was meant to drive run in CI instead; the decision belongs to `M-9` or the user |

### 6b — positional audio (implemented, repo `0.0.17`, 2026-12-08)

| Item | Real API / value |
|---|---|
| `platform::audio::Position` | `{ angle: i16, distance: u8 }`, exactly the `Mix_SetPosition` arguments; `FRONT`, `is_silent()` (`distance >= SILENT_DISTANCE`) and `from_relative(Vec3, listener_yaw_deg)`, which turns a world offset into the camera-relative angle and the attenuation |
| Pure helpers | `angle_degrees(right, forward) -> i16`, normalised to `0..360` (0 front, 90 right, 180 behind, 270 left; the negative branch of `atan2` adds the full turn and 360 wraps back to 0), and `distance_value(world) -> u8` = `world / MAX_AUDIBLE_DISTANCE · 255`, rounded, at most 254 just inside the cutoff and exactly `SILENT_DISTANCE` from it on. Both go through `core::math` (`libm`), never the platform maths library |
| Constants | `SILENT_DISTANCE 255`, `MAX_AUDIBLE_DISTANCE 1500`, `ANGLE_FULL_TURN 360`, `MAX_CHANNELS 32`, `SURFACE_MATERIALS 4` — pinned by unit tests |
| `EntityId` | `new(u16)` / `get()`; names the entity that started a sound so a moving one can be repositioned |
| Channel table | `channel_entity: [Option<EntityId>; MAX_CHANNELS]`; `play_positioned(id, entity, position)` registers the channel it got and positions it, `set_entity_position(entity, position)` moves only that entity's channels and drops the slots the mixer no longer plays, `release_channel`, `release_entity` (halts and frees), `positioned_channels`, `channel_entity(i32)` |
| `Audio::set_position` | wraps `Channel::set_position(angle, distance)`; `Mix_SetPosition`'s 0-on-error already becomes `Err` in the `sdl2` wrapper (`sistemas/04_AUDIO.md` §3). A channel outside the mixer is an `Err`, a disabled instance `Ok` |
| Interface and radio | `Audio::play` is unchanged and still takes `&self`: it starts a channel **without** registering an entity, so it is never positioned. Documented and asserted in the test |
| Surfaces | `SurfaceMaterial::{Stone, Metal, Wood, Sand}` with `ALL`, `index()` and `from_material_name(&str)` (case-insensitive, allocation-free). The map format carries no material field — only `MapFace::texture` — so the four families are recognised by name and anything else is `None`; `SurfaceSounds` holds `steps[4]`/`jumps[4]` plus one default each, filled at load time with `set_step`/`set_jump`/`set_default_*`, and `Audio::play_step`/`play_jump` play the material's sound, else the default, else silence |
| Shape of the call | `play_step(material, entity, position)` and `play_jump(...)` take the entity and the `Position` the game computes once per event; the tick never allocates and never waits for the mixer |
| Not wired yet | `main.rs` is outside §7 of the task, so the loop still plays the single test WAV. The step/jump call sites belong to the movement and HUD tasks that own the input loop, and the sound assets are the asset owner's (`F-36`) |
| Tests | In `platform/audio.rs`: the mixer angle convention (front/right/behind/left), the wrap at 0/360, non-finite inputs, all 360 directions landing in `0..360`, distance 0/half/cutoff/beyond/`NaN`, `from_relative` with a right/left/front/behind offset, a yaw of 90°, height alone not attenuating, the material names, the default fallback, the table size and a disabled instance built without SDL making every new call a no-op. `app/tests/audio_positional.rs` (own process, `SDL_AUDIODRIVER=dummy`): a default step plays and registers its entity, `set_entity_position` moves that channel and no other, 64 repositionings and 8 positional plays make **0** heap allocations, 40 sounds fill at most the 32 channels, `release_entity` frees the slot, a flat `play` leaves the table untouched and the cutoff distance is silence |
| CI | run `48046403423` on `1066412`: every job green (`fmt`, `clippy`, `Tests (Linux)`/`(Windows)`, `miri`, `deny`, `no-alloc`, `GL smoke`, `ASan`, `Fuzz smoke`, `Windows 7 Build`, `Wine Smoke Test`, `version-check`, `Legacy C Build`). The first run (`48042247764` on `f09fe2e`) exposed 12 clippy errors and one real bug — `distance_value(f32::INFINITY)` returned 0 instead of `SILENT_DISTANCE` — both fixed in `1066412` |
| Build | `v0.0.17_2026-12-08_run-48046403423` |

### 7a-1 — TTF text (implemented, repo `0.0.18`, 2026-12-08)

| Item | Real API / value |
|---|---|
| `renderer::text::Text` | `new(font_path, point_size) -> Result<Self, gl::GlError>` (a missing font is a **warning**, not an error), `available`, `begin(viewport)`, `draw(&str, x, y, color) -> bool`, `end`, `measure(&str) -> (u32, u32)`, `stats() -> TextStats`, `clear_cache`; `Drop` deletes the cached textures, the quad buffer and the program. `TextStats { hits, misses, cached, rejected }` |
| `SDL2_ttf` context | One `static TTF_CONTEXT: OnceLock<Sdl2TtfContext>`: `Font<'ttf, 'rwops>` borrows its context for its whole life, so anchoring the context in a `OnceLock` (which outlives every renderer) lets the font be an ordinary owned field — no self-referential struct and no `unsafe` outside `platform/gl.rs`. `TTF_Quit` runs at process exit; the font, its textures, the program and the buffer are freed by `Text`'s `Drop` |
| Font | `assets/fonts/Rajdhani-Regular.ttf` (OFL 1.1, full text in `assets/fonts/OFL.txt`, credit + SHA-256 in `assets/fonts/CREDITS.md`, the face of `sistemas/07` §1), `FONT_POINT_SIZE` 20. A missing or unreadable file logs one warning and disables text |
| Shaders | Inline GLSL 1.20 constants, no asset file: `a_unit` ∈ `0..1`, `u_proj` (ortho), `u_rect` (`x, y, w, h` in pixels), `u_color`, `u_text`; the fragment multiplies the `blended` glyph RGB and alpha by `u_color` |
| Projection | `ortho_2d(width, height)`, column-major with the origin at the **top left** and `y` down: `x_ndc = 2x/w − 1`, `y_ndc = −2y/h + 1`; rebuilt per batch from the drawable size |
| Geometry | One static unit-quad VBO (`[f32; 8]`, `GL_TRIANGLE_STRIP`, 4 vertices) created once in `Text::new`; a line is four uniforms, one texture bind and **one draw call** |
| Cache | `[CachedText; MAX_CACHED_TEXTS]`, `MAX_CACHED_TEXTS` 32, `MAX_CACHED_TEXT_LEN` 48 bytes, LRU by use stamp; a hit allocates nothing, a miss renders and uploads, and an evicted line deletes its texture |
| Texture limits | `MAX_TEXT_TEXTURE_SIZE` 512 and `MAX_TEXT_HEIGHT` 128 guard the 512×512 rule of `AGENTS.md` §4 before any upload; the surface is converted with `PixelFormatEnum::RGBA32` (byte-order-correct alias — `ABGR8888` on little-endian, memory order R, G, B, A) and copied row by row with the SDL pitch into a fixed `512·128·4` staging buffer allocated once |
| Filter and wrap | `GL_NEAREST` + `GL_CLAMP_TO_EDGE`, no mipmaps: the quad is drawn 1:1 with the pixels the font rasterised, so nearest sampling resamples nothing, and clamping keeps a glyph quad from repeating its edge texel. Evidence: the `gl-smoke` screenshot artifact |
| `platform::gl` additions | `create_float_buffer`, `enable_float_vertex_attribute` and `disable_vertex_attribute` (the map attribute now shares the private `enable_float_attribute`), `set_float4` (`glUniform4f`), `draw_triangle_strip` (counted like `draw_arrays`), `configure_text_state` (depth and culling off, `SRC_ALPHA`/`ONE_MINUS_SRC_ALPHA` blending on), `restore_world_state` (blending off, then `configure_3d_state`), `create_text_texture` (the private `sampled_texture` takes filter and wrap; `create_texture` keeps `NEAREST`/`REPEAT`) |
| `renderer::Renderer` additions | `draw_text(&str, x, y, color) -> bool` (call **after** `draw_frame`, which owns the clear; selects the 2D state, draws and restores the world state by hand, adds one draw call), `measure_text(&str) -> (u32, u32)`, `text_stats()`. `Renderer::new` creates the `Text` after the textures |
| Tests | Four unit tests without GL (the four ortho corners, a 0×0 viewport, the staging size, the quad); `tests/gl_smoke.rs` draws `"OpenStrike 0123"` over the test room and asserts the repaint inside the quad, `misses` 1 / `hits` 10 for eleven draws, 0 allocations over ten cached draws, exactly one texture for a new line and unchanged `LiveObjects` afterwards |
| Not covered | No HUD or menu uses it yet (`7b`, `12b`); multi-line wrapping and glyph atlases are out of scope; `main.rs` is unchanged, so the game window itself still draws no text |

### 7a-2 — 2D shapes (implemented, repo `0.0.19`, 2026-12-08)

| Item | Real API / value |
|---|---|
| `renderer::draw2d::Draw2d` | `new() -> Result<Self, gl::GlError>` (program + fixed buffer), `begin(viewport)`, `rect(x, y, w, h, color)`, `border(x, y, w, h, thickness, color)`, `line(x1, y1, x2, y2, thickness, color)`, `bar(x, y, w, h, fraction, background, fill)`, `flush()`, `end() -> u32` (draw calls of the batch), `quad_count`, `draw_calls`, `is_started`; `Drop` deletes the buffer and the program |
| Batch | One interleaved `Box<[f32]>` allocated once: `x, y, r, g, b, a` per vertex (`VERTEX_FLOATS` 6, `VERTEX_BYTES` 24, `COLOR_OFFSET` 8), `MAX_BATCH_VERTICES` 4 096, `MAX_BATCH_QUADS` 682 (96 KiB). A quad is two triangles; the batch is uploaded with `GL_DYNAMIC_DRAW` and drawn by **one** `glDrawArrays(GL_TRIANGLES)`. A full batch flushes early, so a long frame costs draw calls, never memory |
| Shaders | Inline GLSL 1.20, no asset file: `a_pos` (vec2, pixels), `a_color` (vec4), `u_proj` (ortho); the fragment writes the interpolated colour, so the `SRC_ALPHA` blending of `gl::configure_text_state` gives translucent panels |
| Projection | `ortho_2d(width, height)`, top-left origin, `y` down, **one unit = one pixel** at every drawable size: a 320×96 rectangle covers the same pixels at 1280×720 and at 1024×768. Deliberately repeated from `text.rs`, which is outside the file list of `7a-2` |
| Geometry (pure) | `Quad { corners }` with `area` (shoelace) and `is_empty` (`NaN` and zero-size quads are skipped); `rect_quad` (normalises negative width/height), `border_quads` (top/bottom + the two sides that still have an inner gap, thickness clamped to half the smaller side, at most `BORDER_QUADS` 4), `line_quad` (half-thickness along the unit normal; zero length, zero and `NaN` thickness → `None`), `bar_fill` (fraction clamped to `0..=1`, non-finite → nothing, 0 → `None`, measured from the same left edge as the background) |
| `platform::gl` additions | `create_dynamic_float_buffer` (`GL_DYNAMIC_DRAW`), `upload_floats`, `enable_interleaved_vertex_attribute` (public; the map and text wrappers now call it with their own offset); the private `create_static_buffer` delegates to `create_buffer(size, pointer, usage)` |
| `renderer::Renderer` additions | `begin_2d() -> &mut Draw2d` (selects the 2D state and binds the batch), `end_2d()` (flush, `restore_world_state`, adds the batch draw calls to `draw_calls`), `shapes()`; `Renderer::new` creates the batch after the text, `Drop` order unchanged |
| Tests | 12 unit tests without GL (the pixel projection at 1280×720 and 1024×768, a rectangle keeping its pixel span at both sizes, negative and zero-size rectangles, the four border sides and the clamped thickness, horizontal and diagonal lines, degenerate lines, fractions 0/0.5/1 and their clamps, the buffer sizes). `tests/gl_smoke.rs`: panel + border + bar + line = 8 quads → 1 draw call, no new GL object, one pixel of each primitive at its layout position, a pixel outside every shape unchanged, 0 allocations over 60 frames |
| Not covered | No HUD or menu uses it yet (`7b`, `12b`); `main.rs` is outside the scope, so the window still draws no panels. Rounded corners, gradients, icons and vector paths stay out (`7a-2` §8) |

### 7b — basic HUD (implemented, repo `0.0.20`, 2026-12-08)

| Item | Real API / value |
|---|---|
| `core::hud_state::HudState` | `hp`/`hp_max`, `armour`/`armour_max` (`u8`), `money` (`u16`), `ammo_mag`/`ammo_reserve` (`u8`), `weapon: FixedStr<24>`, `crouched`, `phase: HudPhase`, `round_ticks_left: u32`, `ct_score: u8`, `t_score: u8`, `bomb_active`, `bomb_ticks_left: u32`, `crosshair: Crosshair`, `flash: DamageFlash`, `radar: Radar`, `kill_feed: KillFeed`; `new()` (empty), `stub()` (the documented placeholder), `read_rounds(&Rounds)` (`7c-2`: copies phase, phase timer and scores from `10a` without editing the machine), `tick(speed, shooting)`, `hurt(damage)`, `health_fraction()`, `armour_fraction()`; `Copy`. The HUD only reads it — nothing here writes health, money, ammo or the phase |
| `HudState::stub()` | Placeholder of `7b`: 100/100 health and 100 armour (presentation scales that `8e` replaces), 800 money = `DINERO_INICIAL`, AK-47 30/90 = the VERIFIED row of `06`, `HudPhase::None`, no bomb and no flash. Pinned by a unit test |
| `Crosshair` | `CROSSHAIR_CLOSED` 4 px, `CROSSHAIR_MOVE` 10 px at `CROSSHAIR_SPEED_REFERENCE` 250 u/s (`SPEED_RUN` of `06`, presentation only), `CROSSHAIR_SHOT` 6 px, `CROSSHAIR_MAX` 26 px (defensive ceiling; the three targets add up to 20 px), opens 3 px/tick, closes 2 px/tick; `new()`, `gap()`, `update(speed, shooting)`; a negative or non-finite speed counts as still, and a closing tick never goes below the resting gap |
| `DamageFlash` | `HUD_FLASH_TICKS` 16 (0.25 s at 64 Hz) and `HUD_FLASH_ALPHA` 0.42 with a linear fade; `new()`, `trigger(damage)` (zero or less changes nothing, a second hit restarts the timer), `tick()` (`saturating_sub`), `is_active()`, `ticks_left()`, `alpha()` |
| `HudPhase` | The four phases of `06` (`Freeze`/`Buy`/`Live`/`Post`) plus `None` for "no round system yet" (`10a`); `label()` → `""`/`FREEZE`/`BUY`/`LIVE`/`POST`; `Default = None`. No phase value is invented |
| `hud_state::format_i32` | Decimal into a `FixedStr<12>` on the stack, no `format!`/`to_string`; `i32::unsigned_abs` covers `i32::MIN`, and ten digits plus a sign always fit |
| `hud_state::format_timer` (`7c-2`) | `ticks: u32` → `M:SS` into a `FixedStr<HUD_TIMER_MAX>` 12 on the stack; seconds rounded up (`div_ceil(TICK_RATE)`), so one tick left reads `0:01`; `0` reads `0:00`; no heap |
| `hud_state::score_line` (`7c-2`) | `state, scratch, out` → `CT n — n T` into a `FixedStr<HUD_SCORE_MAX>` 24 on the stack; reuses `format_i32`; no heap |
| `renderer::hud::Hud` | `new()`, `draw(&mut Renderer, &HudState) -> u32` (the draw calls of the HUD frame), `draw_calls()`, `quads()`; `Copy`/`Default`. Call it **after** `Renderer::draw_frame`, which owns the clear |
| `HudLayout` | `new(width, height)` → `size`, `bar`, `health`, `armour`, `bomb` (pixel `Quad`s), `health_label`/`health_value`, `armour_label`/`armour_value`, `money_text`, `crouch_text`, `weapon_y`, `ammo_y`, `right_edge`, `phase_y`, `centre`. `HUD_BAR_HEIGHT` 84 px at every drawable size, `HUD_MARGIN` 16, `HUD_BAR_WIDTH` 200, health 12 px / armour 8 px, `HUD_COLUMN_FRACTION` 0.34, `HUD_BOMB_WIDTH`/`HEIGHT` 66×26, `HUD_CROSSHAIR_ARM` 7 px and `HUD_CROSSHAIR_THICKNESS` 2 px |
| Pure helpers | `crosshair_arms(centre, gap) -> [[f32; 4]; 4]` (up, down, left and right; a negative or `NaN` gap is zero), `money_line(state, scratch, out)` (`"$800"`), `ammo_line(state, scratch, out)` (`"30 / 90"`), `bounds(quad)`, `px(f32)` (rounded pixel, never panics) |
| Draw cost | One shape-batch call (`7a-2`) for the bar and its frame line, both bar tracks and fills, the four arms, the C4 panel and the flash, plus one call per text line already cached (`7a-1`): 8 for a full frame, of the 150 of `AGENTS.md` §4. Nothing allocates on the steady state |
| Colours | `HUD_BAR_BG` 0.07/0.07/0.09 α 0.78, `HUD_FRAME` orange 0.95/0.45/0.10, `HUD_TRACK`, `HUD_HEALTH_FILL` 0.86/0.30/0.16, `HUD_ARMOUR_FILL` 0.38/0.60/0.95, `HUD_TEXT`, `HUD_TEXT_DIM`, `HUD_CROSSHAIR_COLOR`, `HUD_BOMB_BG`/`HUD_BOMB_FRAME`, `HUD_FLASH_RGB` 0.62/0.02/0.02 (the black/grey/orange palette of `sistemas/07` §1) |
| Wiring | `main.rs`: `HudState::stub()` and `Hud::new()` before the loop, `hud_state.crouched = player.crouched` and `hud_state.tick(horizontal_speed(), false)` inside the tick loop, `hud.draw(&mut renderer, &hud_state)` after `draw_frame`. `Simulation::horizontal_speed()` is the XZ length of the velocity through `core::math`; there is no weapon yet, so nothing counts as shooting (`8b-1`) |
| Tests | 10 unit tests in `hud_state.rs` (crosshair open/close/shot/range, flash appear/fade/disappear, bar fractions, the tick moving only the timers, the stub values, the phase labels, the formatter) and 7 in `hud.rs` (bar and both tracks inside it at 1280×720 and 1024×768, the fill quad, the arms and their clear centre, both text lines, the label rows, the flash alpha, pixel rounding); `no_alloc` HUD scenario (1 000 ticks, 0 allocations); `gl_smoke` HUD block |
| Not covered | Radar and kill feed (`7c-1`, now in its own table below), timer and scoreboard (`7c-2`), menus (`12*`), real weapons (`8*`), economy (`10b`), rounds (`10a`), C4 (`10c`) and the network HUD (`13*`). Rounded corners, icons and vector art stay out |

### 7c-1 — radar and kill feed (implemented, repo `0.0.31`, 2026-12-11)

| Item | Real API / value |
|---|---|
| `core::hud_state::Radar` | `bounds_min`/`bounds_max` on the XZ plane and a fixed `[RadarPoint; RADAR_MAX_POINTS]` table (`RADAR_MAX_POINTS` 10); `new()`, `set_bounds(min_x, min_z, max_x, max_z)` (corners sorted, non-finite refused), `bounds() -> Option<((f32, f32), (f32, f32))>` (`None` while the area is empty), `push_teammate(x, z) -> bool`, `push_enemy(x, z, visible) -> bool` (an enemy the host has not confirmed is refused), `points()`, `len()`, `is_empty()`, `clear_points()`; `Copy`. No trigonometry and no heap |
| `RadarPoint` / `RadarKind` | `x`, `z` (`f32`), `kind` = `Teammate` (default) or `ConfirmedEnemy`. The client never decides an enemy kind by itself (`13d` is the authority) |
| `core::hud_state::KillFeed` | Ring of `KILL_FEED_CAPACITY` 5 entries: `new()`, `add(killer, victim, weapon)`, `tick()`, `entry(index)` (from the oldest), `len()`, `is_empty()`, `clear()`; `Copy`. `HudState::tick` advances it |
| `KillEntry` | `killer()`/`victim()`/`weapon()` (`&str`, `FixedStr<KILL_NAME_MAX>` 24 each), `ticks_left()` (`u16`), `is_active()`, `alpha()` (1.0 until `KILL_FEED_FADE_TICKS` 64, then linear to 0), `line(out)` → `"killer  >  victim (weapon)"` in a `FixedStr<KILL_LINE_MAX>` 80 on the stack. `KILL_FEED_TICKS` 320 = 5 s at 64 Hz |
| `renderer::radar::RadarLayout` | `new(width, height)` → `panel` (square, `RADAR_SIZE` 150 px at the top-left `HUD_MARGIN`, shrinks when the drawable is smaller) and `inner` (inset by `RADAR_INSET` 3 px). `KillFeedLayout::new(width)` → `right`/`top` at `KILL_FEED_MARGIN`; `row_y(layout, index)` steps `KILL_FEED_ROW` 20 px down |
| `radar::project` | `(x, z, bounds_min, bounds_max, inner) -> Option<(f32, f32)>`: one scale for both axes (`width.min(height) / range`, so a wide map keeps its shape), `0.5` midpoints, result clamped inside `inner`; `None` for a non-finite input or an empty bounds/rectangle |
| `radar::draw_radar` | Appends `RADAR_BG` panel, `RADAR_FRAME`, the two `RADAR_GRID` centre lines, the outline of the map bounds and one `RADAR_BLIP_SIZE` 4 px quad per blip (`RADAR_TEAMMATE` green, `RADAR_CONFIRMED_ENEMY` red) to the current batch; draws nothing without bounds. `fade(color, alpha)` scales the alpha only |
| `Hud::draw` | The radar joins the one shape batch; the kill feed builds at most five lines on the stack, measures them before `begin_2d` and draws them right-aligned in `KILL_FEED_COLOR` with their fade, after the text layer. A full HUD frame is now about ten calls plus at most five feed lines, of the 150 |
| Tests | 5 in `hud_state.rs` (capacity and bounds, unconfirmed enemy refused, ring of five and the dropped oldest, 5 s fade, stack line and truncation) and 7 in `radar.rs` (corner layout clear of the crosshair and the panels, small drawable, centre and corners of the transform, wide map, clamped stray blip, feed rows, fade); `no_alloc` radar/feed scenario (1 000 ticks, 0 allocations); `gl_smoke` radar/feed block (panel, blip, feed line, confirmed enemy, still-clear crosshair, 60 steady frames at 0 allocations) |
| Not covered | No producer yet: `main.rs` is outside §7, so nothing fills the bounds or calls `add` in the game (`13b-1`, `8e`, `9b`, `13d` will). Timer and scoreboard (`7c-2`), spectator (`15`) and statistics (`18`) stay out. No client-side visibility tracing |

### 7c-2 — round timer and scoreboard (implemented, repo `0.0.43`, 2026-12-16)

| Item | Real API / value |
|---|---|
| `HudState` fields (`7c-2`) | `round_ticks_left: u32`, `ct_score: u8`, `t_score: u8` (copied from `10a`) and `bomb_ticks_left: u32` (filled by `10c` while `bomb_active`); `Default`/`stub()` keep them at `0` and `HudState::tick` never moves them |
| `HudState::read_rounds` | `read_rounds(&mut self, rounds: &Rounds)`: copies `hud_phase()`, `round_ticks_left()`, `ct_score()` and `t_score()`; the machine is only read, never ticked or edited (`sistemas/07` §5) |
| `hud_state::format_timer` | `M:SS` into a `FixedStr<HUD_TIMER_MAX>` 12 on the stack, seconds rounded up; 7 s freezes reads `0:07`, 20 s buy `0:20`, 1:55 round `1:55`, 40 s bomb `0:40` |
| `hud_state::score_line` | `CT n — n T` into a `FixedStr<HUD_SCORE_MAX>` 24 on the stack |
| `renderer::hud` (`7c-2`) | `HUD_TIMER_Y` 42, `HUD_SCORE_Y` 68 (both centred rows under the phase pill), `HUD_BOMB_HEIGHT` 56 with `HUD_BOMB_LABEL_Y` 4 and `HUD_BOMB_TIMER_Y` 30; `HudLayout` gains `timer_y`/`score_y`. Timer and score are drawn only while `phase != HudPhase::None`; the bomb timer only while `bomb_active`, so the `7b` placeholder keeps its draw calls and allocations |
| Tests | 4 new unit tests in `hud_state.rs` (timer formatting, score line, `read_rounds` not modifying `Rounds`, timer countdown through the freeze → buy transition and the bomb timer), 1 layout test in `hud.rs` (new rows above the centre, C4 panel fits label and timer); the whole `openstrike-core` suite (19 `hud_state` tests), `no_alloc` (7 tests) and clippy on `openstrike-core` are green |
| Wiring | `main.rs` and `gl_smoke.rs` are outside §7, so the game loop does not call `read_rounds` yet and the GL smoke block was not extended; the host confirms the state on the network (`13d`), the client copies the confirmed values |
| Not covered | Economy and buying (`10b`), the C4 machine itself (`10c`), respawn timer, per-player statistics (`18`), menus (`12*`), spectator (`15`) |

### 8a — weapon table (implemented, repo `0.0.32`, 2026-12-11)

| Item | Real API / value |
|---|---|
| `core::weapons::WeaponId` | The 33 entries of `ArmaID` of `06` in the `06` order (7 pistols, 7 SMGs, 11 rifles, 4 shotguns, 2 LMGs, knife, C4); `#[repr(u8)]`; `COUNT = Self::C4 as usize + 1` (33, derived from the last variant); `ALL: [Self; COUNT]`; `index()`; `from_index(usize) -> Option<Self>` |
| `WeaponCategory` | `Pistol`, `Smg`, `Rifle`, `Shotgun`, `Lmg`, `Knife`, `Bomb` (the C4 is objective equipment); `WEAPON_CATEGORY_COUNT` 7, `ALL`, `label()` (`"pistol"`, `"smg"`, …) |
| `WeaponData` | `name: &'static str`, `category`, `price: u16`, `rpm: u16`, `head_damage: u16`, `body_damage: u16`, `penetration: u8`, `magazine: u8`, `reserve: u8`, `speed: f32`; 40 B, with `const _: () = assert!(size_of::<WeaponData>() <= 64)`. The two damage fields are `u16` although `DatosArma` declares `u8`, because the VERIFIED AWP head damage is 459 |
| `WEAPONS` | `pub const WEAPONS: [WeaponData; WeaponId::COUNT]`, one row per variant in enum order. The five VERIFIED rows of `06` (AK-47, M4A4, AWP, Desert Eagle, Glock-18) are literal; the other 28 rows are public CS:GO figures marked `// TUNING` |
| Lookups | `weapon_data(WeaponId) -> &'static WeaponData` (total; falls back to row 0 instead of panicking), `weapon_data_at(usize) -> Option<&'static WeaponData>` (for an id from a file or the network), `weapon_name(WeaponId) -> &'static str`, `weapon_price(WeaponId) -> u16` |
| Wiring | `pub mod weapons;` in `core/src/lib.rs` and the re-exports of `weapons/mod.rs`; no consumer yet (`main.rs`, the HUD and the bots are wired by `8b-*`/`8d`) |
| Tests | `core/tests/weapons_table.rs` (7: completeness and order, the five verified rows field by field, names and categories inside `HUD_WEAPON_MAX`, 7+7+11+4+2+1+1, sane values per category, out-of-range ids, 10 000 repeated lookups) and 3 unit tests in `table.rs` (count and `from_index`, the AK-47 row, the bounds-checked lookup) |
| Not covered | Shooting and raycast (`8b-1`), damage (`8b-2`), recoil (`8b-3`), reload (`8c`), inventory and switching (`8d`), models and sounds. The `no_alloc` harness is unchanged because the module adds no per-tick code |
| CI / build | run `48902494165` on `8001b55`, all 15 jobs green; build `v0.0.32_2026-12-12_run-48902494165` |

### 8b-1 — bullet raycast (implemented, repo `0.0.33`, 2026-12-12)

| Item | Real API / value |
|---|---|
| `weapons::raycast_bullet` | `raycast_bullet(broadphase: &Broadphase, targets: &[PlayerBox], origin: Vec3, direction: Vec3, max_dist: f32, ignore_id: u32, hit: &mut RaycastHit) -> bool`. The direction is normalised once, so `distance` is in world units; a zero or non-finite direction, a non-finite origin and a `max_dist` of 0 or less are a miss |
| Map hit | `collision::closest_hit` over the grid of `M-5`: nearest triangle, its normal and its index. `entity` is `NO_ENTITY` (`u32::MAX`) |
| Player box | `PlayerBox { id: u32, feet: Vec3, crouched: bool }`, `new`, `height()` (`CROUCH_HEIGHT_STAND` 72 / `CROUCH_HEIGHT_DUCK` 36 of `06`), `mins()`, `maxs()` = feet ± `PLAYER_RADIUS` on XZ; hit with an axis-aligned slab test (`ray_box`, private) that rejects a miss, a box behind the origin and an origin inside the box. `triangle` is `NO_TRIANGLE` (`u32::MAX`) |
| `RaycastHit` | `kind` (`RaycastKind::Map` / `RaycastKind::Player`), `entity: u32`, `point: Vec3`, `normal: Vec3` (normalised, pointing to the side the shot came from), `distance: f32`, `triangle: u32`; `Copy`, `Default` = no hit. Cleared to `cleared()` before every call, so a miss never returns stale values |
| Tie rules | The nearest of the map and the players wins; a player must be **strictly** nearer, so the map wins a tie; two boxes at the same distance resolve in slice order; the box whose `id == ignore_id` is skipped |
| Constants | `NO_ENTITY` `u32::MAX`, `NO_TRIANGLE` `u32::MAX`, `MAX_RAYCAST_TARGETS` 64 (the round's fixed list), `HIT_TOLERANCE` = `GEOMETRIC_EPSILON` for the callers of `8b-2` |
| Wiring | `pub mod raycast;` and the re-exports of `weapons/mod.rs` only. `main.rs` is outside §7, so the game has no shot yet |
| Tests | `core/tests/raycast.rs` (9: wall point, distance and normal; floor `+Y`; player id and west face; crouched box vs standing; nearest of both kinds and the skipped shooter; a short shot clears the hit; an empty map and a NaN box; 2 000 random rays equal to `build_brute_force`; 1 000 traces at **0** allocations) and 3 unit tests in `raycast.rs` (`06` heights and corners, the slab entry face, unusable shots) |
| Not covered | Damage (`8b-2`), recoil and spread (`8b-3`), material penetration, lag compensation, effects and sound; the trace is not called by the tick or the network |

### 8b-2 — damage (implemented, repo `0.0.34`, 2026-12-12)

| Item | Real API / value |
|---|---|
| `weapons::damage::calculate` | `calculate(weapon: WeaponId, zone: HitZone, distance: f32, armour: u8, helmet: bool) -> DamageResult`. Pure and total: no state, no randomness, no `f64`, no allocation. A non-finite distance returns `DamageResult::none(zone)`; a negative distance counts as 0; a zero-damage row (the C4) returns the same no-damage result |
| `HitZone` | `Head`, `Body` (default), `Legs`; `is_head()`. Base damage: head = `head_damage` of the row, body = `body_damage`, legs = `LEG_DAMAGE_SCALE` 0.75 × body. The table already holds the ≈4× head value of `06`, so there is no second multiplier |
| `DamageResult` | `damage: u16` (integer HP, rounded), `armour_used: u8`, `absorbed: u16`, `zone`, `hit_armour: bool`, `armour_broken: bool`; `Copy`, `Default`, `Eq`, and `none(zone)` |
| Distance fall-off | `range_modifier(category)`: pistol 0.85, SMG 0.84, rifle 0.97, shotgun 0.70, LMG 0.97, knife and C4 1.0; `modifier ^ (distance / FALLOFF_DISTANCE)` with `FALLOFF_DISTANCE` 500 u, evaluated as the whole power of every completed step (`integer_power`, a plain multiply loop, `MAX_FALLOFF_STEPS` 64) plus a straight line inside the step, so it is deterministic on both targets and runs under Miri. 1.0 at 0 u |
| Armour | `armour_ratio(penetration)`: 0 or 1 → 0.50, 2 → 0.70, 3 or more → 0.85. Armour 0 protects nothing; a head hit needs the helmet. The armour spends `ARMOUR_COST_SCALE` 0.5 points per absorbed point; a hit it cannot pay absorbs 2 per armour point and the rest reaches the health. `ARMOUR_MAX` 100 clamps the input |
| TUNING | The three curves (fall-off, penetration, armour cost) are TUNING values chosen by `8b-2` because `06` leaves them to this task; recorded in `sistemas/05_ARMAS_GRANADAS.md` §4. No value of `06` changes |
| Wiring | `pub mod damage;` and the re-exports of `weapons/mod.rs` (that file is outside §7 of the card; one line per module, like `7b`/`7c-1`). `main.rs` is outside §7, so the game has no shot and no health yet |
| Tests | `core/tests/damage.rs` (14: head > body > legs for six weapons; the point-blank rows of `06`; the 4× head/body ratio; legs 27 of 36; the fall-off at 200/500/1 000/2 000/4 000 u and the knife that does not fall off; armour reduces and is spent (AK 36 → 25 HP, 11 absorbed, 6 armour); the helmet protects the head and the armour alone does not; armour of 1 breaks on one AWP shot (113 HP, 2 absorbed); more penetration keeps more damage; `u8::MAX` armour equals 100; NaN and infinite distances, a negative distance and the C4; the same hit twice gives the same value; 1 000 hits at **0** allocations) and 3 unit tests in `damage.rs` (the constants and the ratios, the per-category factor, the rounding helpers on NaN, infinity and negatives) |
| Not covered | Applying HP, death and respawn (`8e`); grenade damage (`9b`); wall penetration, lag compensation and effects; the knife backstab named in a comment of `table.rs` is not in the scope of this card |

### 8b-3 — recoil and spread (implemented, repo `0.0.35`, 2026-12-12)

| Item | Real API / value |
|---|---|
| `weapons::recoil::RecoilPattern` | `steps: usize`, `yaw: [f32; 30]`, `pitch: [f32; 30]`, `Copy`. The arrays hold the **increment** of each shot; `step(shot_index) -> (f32, f32)` sums the increments `0..=k` and returns the total offset in degrees, so shot 0 is `(0, 0)` and the burst climbs. A step past the pattern keeps the last one; an empty pattern is `(0, 0)` |
| `pattern(weapon)` | `&'static RecoilPattern`. Own patterns for `Ak47`, `M4A4`, `Deagle`, the sniper rifles (`Awp`, `Ssg08`, `G3sg1`, `Scar20`) and the LMGs (`Negev`, `M249`); every other weapon takes `category_pattern` (`Pistol`, `Smg`, `Rifle` → the M4A4 pattern, `Shotgun`, `Lmg`); `Knife` and `C4` are `NO_RECOIL` (0 steps) |
| Constants | `RECOIL_PATTERN_MAX` 30, `BURST_RESET_TICKS` 32, `SPEED_SPREAD_REFERENCE` 250 (u/s), `SPREAD_SPEED_SCALE` 2.5, `SPREAD_AIR` 5.0, `SPREAD_CROUCH_SCALE` 0.75, `SPREAD_PER_SHOT` 0.25, `SPREAD_BURST_MAX` 1.5, `SPREAD_MAX` 12.0, `PITCH_LIMIT_DEG` 89.0 (all in degrees) |
| `base_spread(category)` | pistol 0.20, SMG 0.35, rifle 0.10, shotgun 1.00, LMG 0.30, knife and C4 0.0 |
| `spread_degrees` | `spread_degrees(weapon: WeaponId, speed: f32, airborne: bool, crouched: bool, shots_so_far: u32) -> f32`: base + speed term (clamped to `0..=1` of the reference) + burst term (capped) + `SPREAD_AIR` and the full speed term in the air, × crouch scale, clamped to `0..=SPREAD_MAX`. A non-finite or negative speed is 0 |
| `shot_direction` | `shot_direction(weapon, aim: Vec3, shot_index: u32, walk_speed: f32, airborne: bool, crouched: bool, seed: u32) -> Vec3`: `angles_of(aim)` + pattern step + cone from `xorshift32(seed ^ shot_index * 0x9E37_79B9)`, pitch clamped to ±89°. Pure: the same arguments give the same bits |
| `angles_of` / `direction_of` | `angles_of(Vec3) -> (yaw, pitch)` in degrees (`atan2_deg`, `sqrt` of `math`; a zero/unusable direction is `(0, 0)`), `direction_of(yaw, pitch) -> Vec3` following the `math` convention (yaw 0 looks at `-Z`, positive yaw right, positive pitch up) |
| PRNG | `xorshift32(&mut u32) -> u32` (const fn; a state of 0 is replaced by `0x9E37_79B9`) and `recoil_seed(server_tick: u32, player_id: u32) -> u32` (integer finaliser over `server_tick ^ player_id * 0x9E37_79B9`) |
| `Recoil` state | `seed: u32`, `burst: u32`, `idle_ticks: u32`, `Copy`/`Eq`; `new(server_tick, player_id)`, `reseed(..)`, `seed()`, `burst()`, `tick()` (clears the burst after 32 idle ticks), `shot(weapon, aim, speed, airborne) -> Vec3` (advances the burst and calls `shot_direction`) |
| TUNING | The patterns, the base spreads and the scale factors are TUNING values owned by `8b-3` (`06` has no recoil column); recorded in `sistemas/05_ARMAS_GRANADAS.md` §5. No value of `06` changes |
| Wiring | `pub mod recoil;` plus the re-exports of `weapons/mod.rs` (outside §7 of the card; one line per module, like `7b`/`7c-1`/`8b-2`). `main.rs` is outside §7, so the game has no shot yet |
| Tests | `core/tests/recoil.rs` (11: the accurate first shot for seven weapons and the knife/C4; the burst climbs (AK +4° over ten shots) and the pattern grows; the same seed gives the same bits for every weapon and step; two players differ; movement/air/crouch/burst spread with the caps and broken speeds; the recovery after 32 ticks and a reseed; the state equals the pure function; every weapon unit-length and usable; a broken aim; the `H-19` hash of 1,000 shots; 1 000 shots at **0** allocations) and 5 unit tests in `recoil.rs` (first step zero and finite steps, a step past the pattern, the seed mix, the generator, the angle round trip) |
| Mutation check | Making the first AK yaw increment non-zero fails `the_first_shot_is_accurate`, `automatic_fire_scales_with_the_burst` and the `H-19` hash |
| Not covered | Applying HP, death and respawn (`8e`); the client-side visual recovery of the aim and the prediction of recoil on the network (`13c-*`); lag compensation; effects and sound |

### 8c — reload (implemented, repo `0.0.36`, 2026-12-12)

| Item | Real API / value |
|---|---|
| `weapons::reload::WeaponState` | `Ready` (default), `Drawing`, `Reloading`, `Switching`; `COUNT` 4, `ALL`, `label()` (`"ready"`, `"drawing"`, `"reloading"`, `"switching"`), `can_fire()` (only `Ready`), `is_busy()` |
| `weapons::reload::Reload` | `weapon`, `pending`, `magazine`, `reserve`, `state`, `ticks_left` (12 B, `Copy`/`Eq`); `new(weapon)` (full magazine and reserve of the row), `weapon()`, `state()`, `magazine()`, `reserve()`, `ticks_left()`, `magazine_capacity()`, `can_fire()` |
| Transitions | `start() -> bool` (needs `Ready`, magazine below capacity and a reserve above 0), `tick()` (one simulation tick: fills the magazine, equips the pending weapon and draws it, or returns to `Ready`), `consume_round() -> bool` (one shot leaves the magazine; false and no change in every busy phase or with an empty magazine), `cancel() -> bool` (switch or death: phase `Ready`, ammo untouched), `switch_to(weapon) -> bool` (the `8d` entry: cancels a reload, `SWITCH_TICKS` switching, then `DRAW_TICKS` drawing) |
| Module functions | `start(&mut Reload)`, `tick(&mut Reload)` and `cancel(&mut Reload)` — the names of `09_GLOSARIO.md`, thin wrappers of the methods |
| Ammo transfer | `min(capacity − magazine, reserve)` rounds move at the end of the reload; a reload never creates ammo and never passes the `cargador` of `06` |
| Constants | `RELOAD_TICKS: [u32; WeaponId::COUNT]` (2.2 s pistols 141 … AK-47 160, AWP 237, LMGs 365; knife and C4 0) with a compile-time length check, `reload_ticks(WeaponId) -> u32` (total, bounds-checked), `DRAW_TICKS` 12, `SWITCH_TICKS` 26 |
| TUNING | The reload, draw and switch times are TUNING values owned by `8c` (`06` has no reload column); recorded in `sistemas/05_ARMAS_GRANADAS.md` §6. No value of `06` changes |
| Wiring | `pub mod reload;` plus the re-exports of `weapons/mod.rs` (outside §7 of the card; one line per module, like `7b`/`7c-1`/`8b-2`/`8b-3`). `main.rs` is outside §7, so the game has no reload key yet |
| Tests | `core/tests/reload.rs` (12: no firing in the busy phases; the transfer of 27 rounds of the AK-47 (30/90 → 30/63); the reserve that runs out over three AWP magazines and a reserve smaller than the missing rounds; a full magazine and the knife/C4; the tick-exact timer of the AK-47, AWP and Negev; a death that cancels without a transfer; a switch that cancels the reload and equips the Desert Eagle row; every weapon with a magazine; the module functions; the 12 B `Copy` state; 1,000 reloads at **0** allocations) and 5 unit tests in `reload.rs` (the table and its order, the phase names and `can_fire`, the refused start, the 159/160 tick transfer, the switch and the draw) |
| Mutation check | Removing the transfer from `finish_reload` fails `a_reload_fills_the_magazine_and_spends_the_reserve`, `a_reload_takes_only_what_the_reserve_holds` and `every_weapon_with_a_magazine_reloads`; returning `true` from `consume_round` while busy fails `no_firing_during_the_busy_phases` |
| Not covered | The inventory, the slots and the switch keys (`8d`); HP, death and respawn (`8e`) — `cancel` is the hook they call; network serialization and host validation (`13b-3`, `13d-2`); reload animations and sounds |

### 8d — inventory and weapon switching (implemented, repo `0.0.37`, 2026-12-13)

| Item | Real API / value |
|---|---|
| `weapons::inventory::Slot` | `Primary`, `Secondary`, `Knife`, `Grenades`, `C4` (`#[repr(u8)]`, key order 1–5); `COUNT` = `SLOT_COUNT` 5, `ALL`, `index()`, `key()` (1–5), `label()` (`"primary"` … `"c4"`), `from_index(usize) -> Option<Self>`, `accepts(WeaponId) -> bool` (the category rule: primary = SMG/rifle/shotgun/LMG, secondary = pistol, knife = knife, C4 = C4, grenades = nothing because no `WeaponId` is a grenade, `9a`) |
| `weapons::inventory::Inventory` | `slots: [SlotState; 5]`, `active: Option<Slot>`, `switch_ticks: u32`; `Copy`/`Eq`, fixed arrays, no allocation. Every slot keeps its own `Reload` of `8c`, so the ammo and the phase of a weapon survive a switch (the placeholder of an empty slot is `Reload::new(WeaponId::Knife)`) |
| Getters | `slot(Slot) -> Option<WeaponId>`, `owns`, `active_slot`, `active_weapon`, `owned_count`, `switch_ticks`, `is_switching`, `magazine`, `reserve`, `magazine_in(Slot)` |
| Shot path | `can_fire() -> bool` (a weapon, no switch, phase `Ready`), `consume_round() -> bool`, `start_reload() -> bool`; all three refuse the weapon while `switch_ticks > 0` |
| Switching | `validate_switch(Slot) -> bool` (host check: the slot owns a weapon and is not the one in hand), `request_switch(Slot) -> bool` (cancels the reload of the weapon left behind, sets `SWITCH_DRAW_TICKS`), `cycle(forward: bool) -> bool` (wheel: next/previous owned slot, empty ones skipped, wraps) |
| Host API | `equip(Slot, WeaponId) -> bool` (refuses a weapon of the wrong category; a new slot keeps its full row), `remove(Slot) -> bool` (drops a weapon for `10b`/`8e`; the hand falls back to the next owned slot) |
| Ticks | `tick()` once per simulation tick: one tick off the switch timer and one tick of the active `Reload`; the states of the other slots stay frozen |
| HUD | `write_hud(&mut HudState)`: the weapon name (`FixedStr::from_text` of `weapon_data(id).name`) plus `ammo_mag`/`ammo_reserve`; an empty hand clears all three. The HUD never holds a second copy of the weapon state |
| Constants | `SLOT_COUNT` 5, `SWITCH_DRAW_TICKS` = `SWITCH_TICKS` 26 + `DRAW_TICKS` 12 = 38 (0.59 s, TUNING of `8c`); no timing of its own |
| Game loop | `main.rs`: `InputState::slot_requests`/`wheel` filled by keys `Num1`–`Num5` and `Event::MouseWheel`, consumed by `take_slot_request`/`take_wheel` in the tick; `starting_loadout()` (AK-47, Glock-18, knife) is a TUNING demo loadout that `10b` replaces |
| Wiring | `pub mod inventory;` plus the re-exports of `weapons/mod.rs` (outside §7 of the card; one line per module, like `7b`/`7c-1`/`8a`/`8c`) |
| Tests | `core/tests/inventory.rs` (10: the five keys and `SWITCH_DRAW_TICKS` 38, the category rule and the C4, the empty slot, no firing during the switch (38 ticks), the ammo kept per weapon, the cancelled reload, the HUD fields, the host validation, 1 000 switches at **0** allocations, the row of the weapon in hand) and 9 unit tests in `inventory.rs` (the keys, `accepts`, the empty inventory, the first weapon at once, the transition, the ammo, the wheel, the cancelled reload, `remove`) |
| Not covered | Dropping and picking up (`8f`, v1.1); buying (`10b`); grenade entities (`9a`); weapon models and animations; network serialization and the switch event of `13d-*` (only the validation API is ready); HP, death and respawn (`8e`) |

### 8e — health, death and respawn (implemented, repo `0.0.38`, 2026-12-14)

| Item | Real API / value |
|---|---|
| `game::health::Health` | `hp: u8`, `armour: u8`, `helmet: bool`, `dead: bool` — 4 B, `Copy`/`Eq`; `new()` (100 HP, no armour), `with_armour(armour, helmet)` (clamped to `ARMOUR_MAX`, a helmet without armour is refused), `full()` (100/100 + helmet), `Default` = `new()` |
| Getters | `hp()`, `armour()`, `has_helmet()`, `is_dead()`, `is_alive()` (the spectator API of `15`), `can_move()`, `can_fire()`, `can_buy()` — the last three are `false` from the death on |
| Damage | `apply_damage(&DamageResult) -> bool` (spends `armour_used`, subtracts `damage`, saturates at 0, returns `true` on the death tick only; a corpse takes nothing), `take_damage(u16) -> bool` (a raw number), `apply_damage_with_hud(&DamageResult, &mut HudState) -> bool` (the loop call: the two bars plus `HudState::hurt`) |
| Helmet | Lost with the last point of armour: `helmet && armour > 0` after every hit |
| Respawn | `respawn(&Map, Team, index) -> Option<Vec3>` (the `spawns_ct`/`spawns_t` of `M-4`, `HEALTH_MAX` HP, `SPAWN_ARMOUR` 0 and `SPAWN_HELMET` false), `respawn_with(map, team, index, armour, helmet)` (an explicit kit for `10a`). An index the map does not define returns `None` and changes nothing |
| `Team` | `Ct`, `T` (`Default` = `Ct`, 1 B); `spawn_count(&Map) -> usize` and `spawn(&Map, index) -> Option<Vec3>`, which report a missing spawn as `None` instead of the origin of `Map::spawn_ct` |
| HUD | `write_hud(&mut HudState)`: `hp`/`hp_max` and `armour`/`armour_max`; the maxima are always `HEALTH_MAX` and `ARMOUR_MAX`, so the bars keep their scale |
| Constants | `HEALTH_MAX` 100, `ARMOUR_MAX` 100, `SPAWN_ARMOUR` 0, `SPAWN_HELMET` false, `FALL_SAFE_SPEED` 580, `FALL_DAMAGE_SPAN` 400, `EXPLOSION_ARMOUR_RATIO` 0.50 |
| `fall_damage(f32) -> DamageResult` | Nothing below 580 u/s, linear to 100 HP over 400 u/s more, capped there; armour never pays for a fall; a non-finite speed is a no-damage result |
| `explosion_damage(distance, radius, max_damage, armour) -> DamageResult` | `max_damage` at the centre, linear fall-off to 0 at `radius`, then the armour rule of `8b-2`; a radius of 0 or less, a non-finite value and a distance at or beyond the radius are no-damage results; a negative distance counts as the centre |
| TUNING | `HEALTH_MAX`, the fall curve and the explosion curve: `06` has no maximum-health, fall or explosion formula; recorded in `sistemas/05_ARMAS_GRANADAS.md` §7. No value of `06` changes |
| Wiring | `pub mod game;` in `core/src/lib.rs` (outside §7 of the card; one line, like `7b`/`7c-1`/`8c`/`8d`) and `core/src/game/mod.rs` with the `health` module and its re-exports. `main.rs` is outside §7, so the demo loop still draws `HudState::stub()` |
| Tests | `core/tests/health.rs` (8: the HP drop and the death at 0, the armour absorbed and spent (AK 36 → 25 HP, 94 armour), the helmet lost with the armour, the dead player that cannot move/shoot/buy, the spawn of both teams and the untouched state on a missing index, 100/100 on the HUD and the flash, the fall curve that ignores armour, 1 000 hits at **0** allocations, plus the determinism and the saturation test) and 8 unit tests in `health.rs` (the fresh player, the single death report, the helmet, the fall curve, the explosion curve, the HUD scale, the hit and the flash, the 4 B state) |
| Not covered | Fall speed wiring in the physics (`13b-2`); the respawn timer and the round reset (`10a`); the economy of the armour (`10b`); the grenade and C4 entities (`9a`, `9b`, `10c`); the spectator camera (`15`); the death event of the network (`13d-1`); weapon drop (`8f`, v1.1) |

### 13a-3 — send/receive packet API (implemented, repo `0.0.52`, 2026-12-17)

| Item | Real API / value |
|---|---|
| `core::net::wire` | `Reader` (`new`, `remaining`, `u8`, `u16`, `u32`, `i16`, `f32`, `bytes`, `finish`) and `Writer` (`new`, `written`, `remaining`, `u8`, `u16`, `u32`, `i16`, `f32`, `bytes`) over explicit little-endian fields, `WireError` (`Truncated`, `InvalidType`, `InvalidName`, `TrailingBytes`, `UnknownStatus`); re-exported by `core::net::protocol` (the old paths still work) |
| `core::net::protocol::PacketType` | `#[repr(u8)]` enum `Snapshot` 0x01, `Input` 0x02, `RoundEvent` 0x03, `Chat` 0x04, `Connection` 0x05, `Disconnect` 0x06, `Event` 0x07; `TryFrom<u8>` (unknown → `WireError::InvalidType`), `as_u8`, `channel` (1 for snapshot/input, 0 for the rest), `is_realtime`, `minimum_len` (snapshot 15, input 18, event 8, connection 3, round event/chat/disconnect 1) |
| `core::net::protocol` constants | `PKT_SNAPSHOT` 0x01, `PKT_INPUT` 0x02, `PKT_EVENTO_RONDA` 0x03, `PKT_CHAT` 0x04, `PKT_CONEXION` 0x05, `PKT_DESCONEXION` 0x06, `PKT_EVENTO` 0x07, `CHANNEL_EVENTS` 0, `CHANNEL_REALTIME` 1, `SNAPSHOT_MIN_LEN` 15, `INPUT_PACKET_LEN` 18, `EVENT_MIN_LEN` 8 |
| Limits | `Transport::REALTIME_PAYLOAD_MAX` 1200 (channel 1, the `multiplayer/02` §6 budget), `RELIABLE_MESSAGE_MAX` 65 536 (64 KiB application limit, confirmed with the 8 000 B reassembly test) |
| `openstrike_net::Transport` sends | `send_reliable(peer: PeerId, kind: PacketType, data: &[u8]) -> Result<(), TransportError>` on channel 0 (`Packet::reliable`); `send_realtime(peer, kind, data)` on channel 1 with `Packet::unreliable` (unreliable sequenced, never `unsequenced`). `data[0]` must equal `kind.as_u8()`, the length must be between `kind.minimum_len()` and the channel limit; violations are rejected before ENet and counted |
| `openstrike_net::Transport::poll` | `poll() -> Result<Option<NetEvent<'_>>, TransportError>`; `NetEvent` = `Connected { peer }`, `Disconnected { peer }`, `Receive { peer, kind, channel, payload: &[u8] }`; the payload borrows a fixed 64 KiB receive buffer allocated at `bind` time. Unknown type, wrong channel/kind, shorter than the minimum and over the limit are discarded and counted; `service()` and `TransportEvent` stay for the handshake |
| `TransportError` additions | `WrongChannel(PacketType)`, `TooShort { kind, len, min }`, `TooLarge { len, max }`, `KindMismatch { declared, found }` |
| `net::stats` (feature `net-stats`, default on) | `NetStats` (`new`, `default`; fields `packets_sent`, `packets_received`, `bytes_sent`, `bytes_received`, `discarded_size`, `discarded_type`, `bytes_per_second_sent`, `bytes_per_second_received`; `record_sent`, `record_received`, `record_discard(DiscardReason::{Size, Type})`, `sample(now_ms)` with `STATS_WINDOW_MS` 1000); `Transport::stats()`, `Transport::sample_stats(now_ms)`; `--no-default-features` compiles the transport without counters |
| Allocations | Rejected sends and the `Wire` codec make **0** allocations (`packet_api` counting allocator); an accepted send allocates only inside `rusty_enet` (3: payload copy, ENet packet, peer queue command — documented crate exception, D-22 / `multiplayer/02` §7) |
| Deviations / findings | `pub mod wire;` in `core/src/net/mod.rs`, `pub mod stats;` and re-exports in `net/src/lib.rs`, the `[features]` block in `net/Cargo.toml` and the two `send_reliable` call sites in `handshake.rs` / `handshake_loopback.rs` (required by the new signature) are outside §7 of the card; `rusty_enet` 0.4.0 `Packet::kind()` reports `Reliable` for every packet (`flags | !ENET_PACKET_FLAG_SENT`), so the mode test reads `Debug` (`flags: 4`; unsequenced would be 6) |
| Tests | 5 unit tests in `wire.rs` (round trip and little-endian bytes, every truncated prefix, short writer, trailing bytes, NaN bit pattern), 3 in `stats.rs`, 3 new in `transport.rs` (mode flags, limits and minimums, discard counter), 8 loopback tests in `net/tests/packet_api.rs` (channels/modes and kind mismatch; 1201 B rejected and 1200 B sent; 8000 B reliable reassembled and 65537 B rejected; minimum length; `poll` discards unknown type/wrong channel/short; counters and one-second rates; codec and rejected sends at 0 allocations; accepted send allocations) |

### 13a-2 — host, peers and handshake (implemented, repo `0.0.51`, 2026-12-17)

| Item | Real API / value |
|---|---|
| `core::net::protocol` | `PROTOCOL_VERSION` 1, `PKT_CONEXION` 0x05, `TOKEN_LEN` 16, `NAME_WIRE_LEN` 32, `NAME_MAX_LEN` 31, `CONNECTION_REQUEST_SIZE` 52, `CONNECTION_REPLY_SIZE` 3; offsets `OFFSET_TYPE` 0, `OFFSET_VERSION` 1, `OFFSET_TOKEN` 3, `OFFSET_SLOT` 19, `OFFSET_NAME` 20, `OFFSET_REPLY_STATUS` 1, `OFFSET_REPLY_SLOT` 2; `Reader` (`new`, `remaining`, `u8`, `u16`, `bytes`, `finish`), `Writer` (`new`, `written`, `u8`, `u16`, `bytes`), `WireError` (`Truncated`, `InvalidType`, `InvalidName`, `TrailingBytes`, `UnknownStatus`) |
| `net::protocol::Token` | 128-bit `[u8; 16]`; `from_bytes`, `as_bytes`, `constant_time_eq` (XOR over all 16 bytes, no early exit); `PartialEq` is the constant-time comparison; `Debug` prints `Token(..)` |
| `PKT_CONEXION` request | `ConnectionRequest` (`version: u16`, `token: Token`, `requested_slot: u8`, `name: FixedStr<31>`), `WIRE_SIZE` 52; `new(version, token, requested_slot, name) -> Result<Self, WireError>` validates the name (not empty, no control characters) and truncates it to 31 bytes on a character boundary; `encode_into(&mut [u8]) -> Result<usize, WireError>`, `decode(&[u8]) -> Result<Self, WireError>` |
| `PKT_CONEXION` reply | `ConnectionReply` (`status: ConnectionStatus`, `assigned_slot: u8`), `WIRE_SIZE` 3; `ConnectionStatus` wire values `Accepted` 0, `VersionIncompatible` 1, `TokenInvalid` 2, `HostFull` 3, `InvalidName` 4, `Timeout` 5; `as_u8`, `from_u8`, `is_accepted` |
| `openstrike_net::transport` | Added `PeerId(usize)`, `TransportEvent` (`Connect { peer }`, `Disconnect { peer }`, `Receive { peer, channel, len, payload: [u8; 64] }`), `TransportError` (`Bind`, `Host`, `UnknownPeer`, `Send`, `NoPeers`, `Service`); constants `CHANNEL_RELIABLE` 0, `CHANNEL_UNRELIABLE_SEQUENCED` 1, `PEER_TIMEOUT_MS` 5000, `EVENT_PAYLOAD_MAX` 64; `Transport`: `connect(addr) -> Result<PeerId, TransportError>` (2 channels, sets the explicit 5000 ms peer timeout), `set_peer_timeout`, `send_reliable(peer, &[u8])` (extended by `13a-3` to `(peer, kind, data)`), `disconnect`, `disconnect_later`, `disconnect_now`, `service() -> Result<Option<TransportEvent>, TransportError>` (non-blocking; `Host::service` has no timeout parameter in 0.4.0), `flush`, `connected_peer_count()` |
| `openstrike_net::handshake::HostSession` | `new(token)` binds `0.0.0.0:27015` and a local client host on an ephemeral port that is never connected to the server; `on_port(token, port)`; `local_addr`, `local_client_addr`, `local_client_connected_peers`, `log`, `counters`, `player_count`, `pending_count`, `remote_player(slot)` (slots 1..=9, host slot 0); `service(now_ms)` drains events and expires pending handshakes. Constants `HANDSHAKE_TIMEOUT_MS` 5000, `CONNECT_TIMEOUT_MS` 5000, `DISCONNECT_TIMEOUT_MS` 3000, `HOST_SLOT` 0, `REMOTE_PLAYER_SLOTS` 9, `TRANSIENT_PEER_SLOTS` 1 (`PEER_LIMIT` 10 = 9 remote + 1 transient); `HandshakeCounters` (`accepted`, `rejected_version`, `rejected_token`, `rejected_full`, `rejected_name`, `timed_out`, `discarded`, `disconnected`); `ConnectionLog` fixed ring of 32 lines × 96 B (`push`, `line`, `contains`, `len`, `is_empty`, `clear`); `RemotePlayer { peer, slot, name }` |
| `openstrike_net::handshake::ClientSession` | `connect(token, name, requested_slot, server_addr, now_ms) -> Result<Self, HandshakeError>`; `state() -> ClientState` (`Idle`, `Connecting { deadline_ms }`, `Handshaking { deadline_ms }`, `Accepted { peer, slot }`, `Rejected { peer, status }`, `TimedOut`, `Disconnected`); `service(now_ms)`, `disconnect(now_ms)`, `local_addr()`, `log()`; `HandshakeError` (`Transport`, `InvalidName`) |
| Handshake rules | Host checks version → token (constant time) → free slot (requested slot if 1..=9 and free, else lowest free; else `HostFull`) → accepts; a rejection sends the 3 B reply, then `disconnect_later`; pending handshakes expire after 5000 ms with `disconnect_now`; disconnect events release the player slot; the token is never logged; `duplicate peers` keeps the ENet default (not exposed by `rusty_enet` 0.4.0) |
| Deviations / findings | `net/mod.rs` and `pub mod net;` in `core/src/lib.rs`, `pub mod handshake;` and the re-exports in `net/src/lib.rs`, the `[[bin]] fuzz_decode_connection` entry in `fuzz/Cargo.toml`, its corpus, and its 60 s step in the `fuzz-smoke` job of `ci.yml` are bookkeeping outside §7; token generation (`getrandom`, D-19) and real session slots stay with `13b-1`; logs use the fixed internal `ConnectionLog` (no `log` dependency added to `openstrike-net`) |
| Tests | 10 unit tests in `core/src/net/protocol.rs` (sizes, exact 52 B layout and round trip, short buffer, every truncated prefix, bad type/trailing bytes, empty/control/invalid UTF-8/bad padding/32-byte name, truncation on a character boundary, reply layout/round trip/malformed, token constant-time and redacted `Debug`); 3 unit tests in `transport.rs` (existing); 9 loopback tests in `crates/openstrike-net/tests/handshake_loopback.rs` (default port 27015 accepts one client and the local client stays disconnected; wrong token rejected and never logged; different version rejected; invalid name rejected; full host 9 players + `HostFull` without a crash; pending handshake uses the transient slot and times out; client connect and handshake timeouts driven by the caller clock; disconnect releases peer and slot; 500 idle service calls do not block); `fuzz/fuzz_targets/fuzz_decode_connection.rs` + 3 corpus seeds |

### 13b-2 — Input queue and application (implemented, repo `0.0.56`, 2026-12-17)

| Item | Real API / value |
|---|---|
| `core::net::protocol` input constants | `INPUT_CMD_LEN` 17, `INPUT_PACKET_LEN` 18, `INPUT_FLAG_JUMP` 0x01, `INPUT_FLAG_CROUCH` 0x02, `INPUT_FLAG_WALK` 0x04, `INPUT_FLAG_FIRE` 0x08, `INPUT_FLAG_RELOAD` 0x10, `INPUT_FLAG_USE` 0x20, `INPUT_FLAG_RESERVED_MASK` 0xC0 |
| `core::net::protocol::InputCmd` | `Copy` struct `{ tick: u32, wish_x: f32, wish_z: f32, yaw: i16, pitch: i16, flags: u8 }`; `WIRE_SIZE` 17, `PACKET_SIZE` 18, `zero(tick)`, `validate() -> Result<(), InputError>`, `encode_into`/`decode` (17 B payload), `encode_packet_into`/`decode_packet` (18 B `PKT_INPUT` through `Reader`/`Writer`) |
| `core::net::protocol::InputError` | `NonFinite` (NaN/Inf wish), `WishTooLong` (length² > 1), `ReservedBits` (bits 6–7 of `flags`) |
| `core::net::input_queue` constants | `INPUT_QUEUE_CAPACITY` 8, `INPUT_MAX_AHEAD` 128, `INPUT_REPEAT_TICKS` 4, `INPUT_RATE_MAX` 60, `INPUT_RATE_WINDOW_TICKS` 64 |
| `InputQueues` | `new()` / `default()`, `receive_packet(slot, packet, host_tick) -> Result<InputCmd, InputReject>`, `receive_cmd(slot, cmd, host_tick) -> Result<(), InputReject>`, `apply_tick(slot, host_tick) -> AppliedInput`, `last_input_tick(slot) -> u32` (0 when none applied), `pending_len(slot)`, `counters(slot) -> Option<InputCounters>`, `host_slot_rejects()`, `unknown_slot_rejects()`, `remove_player(slot)` |
| `InputReject` | `Malformed(WireError)`, `Invalid(InputError)`, `HostSlot`, `UnknownPlayer`, `Duplicate`, `Late`, `FarAhead`, `RateLimited`, `QueueFull` |
| `InputCounters` | `malformed`, `invalid`, `duplicate`, `late`, `far_ahead`, `rate_limited`, `queue_full`, `starved` (all `u32`) |
| `AppliedInput` | `{ cmd: InputCmd, repeated: bool, starved: bool }`; last command repeated for 4 ticks, then wish 0 / flags 0 with orientation kept and `starved` + counter; an empty slot never blocks and returns `InputCmd::zero(host_tick)` |
| Behaviour | Per-slot queues slots 1–9 (host slot 0 and slots ≥ 10 refused as `HostSlot`/`UnknownPlayer`); duplicate/late compared to the last accepted tick with a wrapping signed difference; `ahead > 128` refused (`FarAhead`); 60 accepted commands per 64-tick window anchored on `host_tick`; evaluation is pure and allocates nothing |
| Not covered | Snapshots (`13b-3`), client input and prediction (`13c-*`), events (`13d-*`), lag compensation, host local input (does not use the network queue) |
| Deviations / findings | `pub mod input_queue;` + re-exports in `core/src/net/mod.rs`, the `[[bin]] fuzz_decode_input` entry in `fuzz/Cargo.toml`, its 60 s step in `ci.yml` and the `input_queue` entry in the Miri matrix are bookkeeping outside §7; the `session` integration test binary of `13b-1` is still missing from that matrix (finding of `13b-1`) |
| Tests | 11 in `core/tests/input_queue.rs` (18 B packet layout/round trip and short/trailing/wrong-type rejection; NaN/Inf/wish > 1/reserved bits; ordered application on the next tick; duplicate, late, `FarAhead` and the `u32` wrap; 8-entry bound; 60/s rate limit and reset; 4-tick repeat, starvation and restart; no-wait host; malformed packets; slot reset; 1,000 cycles at 0 allocations), 3 unit tests in `input_queue.rs`; fuzz target `fuzz_decode_input` |

### 14a — Remote state (implemented, repo `0.0.63`, 2026-12-23)

| Item | Real API / value |
|---|---|
| `core::net::remote` constants | `REMOTE_SNAPSHOT_CAPACITY` 3, `REMOTE_UNSTABLE_MS` 500 ms |
| `RemoteSnapshot` | `{ server_tick: u32, pos: Vec3, vel: Vec3, yaw: i16, pitch: i16, hp: u8, flags: u8, alive: bool }`; `ZERO`, `Default`; `alive = hp > 0`; 31 B `PlayerState` fields plus tick and derived alive; no wire change |
| `RemotePlayer` | `new()`/`default()`, `record(server_tick, &PlayerState, now_ms) -> bool`, `advance_time(now_ms) -> bool`, `pose_at(tick) -> Option<RemoteSnapshot>`, `latest() -> Option<RemoteSnapshot>`, `snapshots() -> &[RemoteSnapshot]`, `len`, `is_empty`, `is_unstable`, `is_frozen`, `last_data_ms`; fixed 3-entry sorted ring (`Copy`), no allocation |
| Ordering / discard | wrap-safe signed `u32` difference (`wrapping_sub(...).cast_signed()`); duplicate tick, older than oldest stored and invalid state discarded (`false`, no buffer/time change); out-of-order tick inside the window inserted by tick; full ring drops oldest; accepted snapshot refreshes `last_data_ms` and clears unstable |
| `pose_at` / freeze | `pose_at(tick)` returns newest stored snapshot with `server_tick <= tick` (wrap-safe), oldest before the window and newest after it, no blending/extrapolation until `14b-1`; after 500 ms without accepted data `advance_time` sets unstable/frozen (last pose kept), empty player never unstable; newer accepted snapshot clears both |
| Not covered | Interpolation/extrapolation (`14b-1`), MD2 models (`14b-2`), predicting remotes, snapshot format changes, lag compensation, team identity (stays in `Session` of `13b-1`) |
| Deviations / findings | `pub mod remote;` + re-exports in `core/src/net/mod.rs` and the `remote` entry in the Miri matrix of `ci.yml` are bookkeeping outside §7; team is not a snapshot field (comes from `Session`); `alive` is derived from `hp > 0`; frozen and unstable share one flag because v1 has no extrapolation |
| Tests | 6 in `core/tests/remote.rs` (3-snapshot capacity and all fields including alive, `pose_at` and no interpolation, duplicate/old discard/ring overwrite/tick-ordered reinsertion, `u32` wrap insertion and queries, 499/500 ms freeze/unstable and recovery, invalid states, 1,000 cycles at 0 allocations; Miri cycles cut to 8); `remote` added to the Miri matrix |

### 14b-1 — Remote interpolation (implemented, repo `0.0.65`, 2026-12-24)

| Item | Real API / value |
|---|---|
| `core::net::interpolate` constants | `REMOTE_RENDER_DELAY_MS` 100 (provisional H-05), `REMOTE_RENDER_DELAY_TICKS` 6.4 (100 ms × 64 Hz) |
| `RenderTick` | `{ tick: u32, fraction: f32 }`; integer part (wrapping) plus fractional part in `[0, 1)`; `RemoteRenderClock` returns it, helpers clamp invalid/non-finite fractions |
| `RemoteRenderClock` | `new()`/`default()`, `record(server_tick, now_ms) -> bool` (only newer ticks accepted with wrap-safe signed diff), `latest_tick() -> Option<u32>`, `latest_ms() -> Option<u64>`, `render_time(now_ms) -> Option<RenderTick>` = latest tick + elapsed milliseconds − 100 ms delay, integer math in milli-ticks with `u32` wrap; never reads the local `alpha`; `Copy`, no allocation |
| `InterpolatedPose` | `{ pos: Vec3, yaw: f32, pitch: f32 }`; `yaw` wrapped to `[-180, 180)`, angles in degrees; discrete snapshot fields stay on the `RemoteSnapshot` |
| Pure helpers | `interpolate_position(from, to, fraction) -> Vec3` (linear, clamped, non-finite endpoints fall back); `interpolate_angle_deg(from_deg, to_deg, fraction) -> f32` (shortest path across ±180°, wrapped, non-finite fallback); `interpolate_between(&RemoteSnapshot, &RemoteSnapshot, fraction) -> InterpolatedPose` |
| `interpolate_at` | `interpolate_at(&RemotePlayer, RenderTick) -> Option<InterpolatedPose>`: wrap-safe search of the 3 stored snapshots; blends between the surrounding pair with fractional ticks; before the oldest keeps oldest, with no next snapshot keeps last pose, no extrapolation; `None` only when empty |
| Not covered | Extrapolation, lag compensation, MD2 models (`14b-2`), renderer/client-loop wiring (main.rs/renderer not in §7), changing the delay or the wire format |
| Deviations / findings | `pub mod interpolate;` + re-exports in `core/src/net/mod.rs` and the `interpolate` entry in the Miri matrix of `ci.yml` are bookkeeping outside §7; with the 3-snapshot ring and the discrete 64 Hz grid a 20 Hz span can be 93.75 ms < 100 ms, so the render tick can be 0.4 tick before the oldest snapshot for one frame at arrival and clamps to it (no extrapolation) |
| Tests | 10 in `core/tests/interpolate.rs` (100 ms/6.4 tick clock, newer-only clock and wrap, linear position continuity, shortest angles including seams, angle-seam property, no extrapolation, two-snapshot helper, 20 Hz snapshots rendered smoothly at 64 Hz, tick-wrap property, 1,000 cycles at 0 allocations with Miri cut to 8) |

### 14b-2 — MD2 models (implemented, repo `0.0.66`, 2026-12-24)

| Item | Real API / value |
|---|---|
| `core::md2` constants | `MD2_MAGIC` `IDP2`, `MD2_VERSION` 8, `MD2_HEADER_SIZE` 68, `MD2_FRAME_HEADER_SIZE` 40, `MD2_VERTEX_SIZE` 4, `MD2_TRIANGLE_SIZE` 12, `MD2_TEXCOORD_SIZE` 4, `MD2_SKIN_NAME_SIZE` 64, `MD2_FRAME_NAME_SIZE` 16, `MD2_NORMAL_COUNT` 162; caps `MD2_MAX_VERTICES` 512, `MD2_MAX_TRIANGLES` 1024, `MD2_MAX_FRAMES` 128, `MD2_MAX_TEXCOORDS` 1024, `MD2_MAX_SKINS` 16, `MD2_MAX_GLCMDS` 65 536 |
| Animation constants | `MD2_RUN_SPEED_THRESHOLD` 20.0 u/s, `MD2_IDLE_FRAME_TICKS` 16, `MD2_RUN_FRAME_TICKS` 6, `MD2_SHOOT_FRAME_TICKS` 5, `MD2_DIE_FRAME_TICKS` 8 |
| `Md2Model` | `parse(&[u8]) -> Result<Self, Md2Error>` (bounds-checked little-endian reads, finite/positive scale, finite translate, normal index < 162, triangle indices checked, `offset_end <= len`), `skin_size() -> (u16, u16)`, `vertex_count`, `texcoords`, `triangles`, `frames`, `clip(animation) -> Option<Md2Clip>`, `has_all_animations()`, `frame_pose(animation, tick) -> Option<Md2FramePose>`, `estimated_bytes()`; `Md2Frame { name, vertices }` with `name() -> &str`; `Md2FrameVertex { position, normal_index }`; `Md2Clip { first_frame, frame_count }`; `Md2FramePose { from, to, blend }` |
| `Md2Animation` / selection | `Idle`, `Run`, `Shoot`, `Die`; `ALL`, `name()`, `index()`, `frame_ticks()`, `looping()` (`Die` is one-shot and holds its last frame); `select_animation(speed, shooting, hp)`: `hp == 0` → die, else shooting → shoot, else finite speed > 20 → run, else idle; `md2_to_world(Vec3)` maps MD2 +X/+Y/+Z → game -Z/-X/+Y (handedness preserved) |
| `Md2Error` | `Truncated`, `BadMagic`, `UnsupportedVersion`, `InvalidHeader`, `InvalidScale`, `InvalidOffset`, `InvalidFrameSize`, `InvalidIndex`, `InvalidNormal`, `LimitExceeded` (`Display` + `Error`) |
| `app::renderer::md2` constants | `MODEL_VERTEX_FLOATS` 6, `MODEL_VERTEX_BYTES` 24, `NORMAL_OFFSET` 12, `MAX_MODEL_VERTICES` 3 072, `MAX_MODEL_FLOATS` 18 432, `MAX_MD2_INSTANCES` 10, `MD2_MEMORY_BUDGET_BYTES` 1 MiB, `MD2_COLOR_CT`, `MD2_COLOR_T`, `MD2_DEAD_COLOR`, `MD2_UNSTABLE_COLOR`, `MD2_MODEL_CT` `assets/models/player_ct.md2`, `MD2_MODEL_T` `assets/models/player_t.md2` |
| `Md2Team` / `Md2Instance` | `Md2Team::{CounterTerrorist, Terrorist}` (`ALL`, `index`, `color`, `model_path`, `label`); `Md2Instance { team, pos, yaw_deg, speed, shooting, hp, tick }` (Copy) |
| `Md2Renderer` | `new() -> Result<Self, RenderError>` (inline GLSL 1.20 program, one `GL_DYNAMIC_DRAW` float buffer, fixed scratch `Box<[f32]>`), `load_default_models()`, `load_model_bytes(team, bytes) -> Result<(), Md2Error>`, `is_placeholder(team)`, `loaded_models()`, `memory_bytes()`, `model_memory_bytes()`, `draw(&mut Renderer, &Camera, &[Md2Instance]) -> u32`, `draw_calls`, `instances_drawn`, `vertices_drawn`; `Drop` deletes buffer/program. Loaded models are expanded per frame to position+flat normal, blended on the CPU (`frame_pose`), uploaded once per model and drawn with `u_proj`/`u_view`/`u_model`/`u_color`; no VAO, no UBO, no texture; missing/corrupt models draw the `13e-1` placeholder in one 2D batch |
| Pure helpers | `model_matrix(pos, yaw_deg) -> Mat4` (local -Z forward, +Y up, +X right; non-finite yaw → 0), `blend_frames(from, to, blend, out) -> bool` (linear, clamp 0..=1, shape check) |
| Assets | `assets/models/player_ct.md2`, `assets/models/player_t.md2` (generated original GPLv3 work: 144 vertices, 72 triangles, 4 texcoords, 12 frames `idle0..1`, `run0..3`, `shoot0..1`, `die0..3`; scale 0.35, translate (-24,-56,-16), 68-byte skin name); `assets/models/README.md` records origin/licence |
| Not covered | `main.rs` client loop wiring to `Md2Instance`/`ClientMatch` (outside §7), textures/skins, first-person view models, ragdoll/skinning, bot models, shadows/advanced lighting, real GPU FPS on the 310M (`V-12`) |
| Deviations / findings | `pub mod md2;` in `core/src/lib.rs` and `app/src/renderer/mod.rs`, `core/tests/md2.rs`, the `gl_smoke.rs` model block, `fuzz/Cargo.toml` `[[bin]] fuzz_md2`, the `md2` Miri matrix entry and the `fuzz_md2` 60 s step in `ci.yml` are outside §7 and recorded in the card Result; models use flat face normals computed from geometry (normal index validated but not mapped through the standard 162-vector table); the team colour is a uniform, the two files share geometry and differ in skin name |
| Tests | 10 in `core/tests/md2.rs` (two team files parse with all four clips, axis handedness, frame pose looping/hold, animation selection, scale/translate/axis decoding, empty frame-name continuation, malformed/truncated/limits/indices/normals/scale errors, every truncation, 2 000 random buffers, 0 allocations with Miri cut to 8); 4 unit tests in `renderer/md2.rs`; `gl_smoke` model block (loads both models, memory <= 1 MiB, 1 draw call per model, pixels painted, four animations differ, ten models = 10 draw calls and 0 allocations over 30 frames, corrupt file → placeholder in 1 draw call with 0 steady allocations); `fuzz_md2` 60 s |

### 13e-1 — App network loop wiring (host and client) (implemented, repo `0.0.64`, 2026-12-24)

| Item | Real API / value |
|---|---|
| `openstrike_net::match_loop` constants/helpers | `TICK_US` 15_625 (64 Hz sub-step), `SENT_EVENT_SLOTS` 64, `starting_loadout()` (AK-47 + Glock-18 + knife placeholder of the V-01 slice, same as offline `main.rs`), `default_client_spawn(&Map)` (first T spawn when defined, else CT spawn), `input_cmd_from_local(tick, LocalInput) -> InputCmd`, `cycle_target(&Inventory, forward) -> Option<Slot>` |
| `HostMatch` | `on_port(token, port, &Map, host_name)`, `new(token, &Map, host_name)`, `from_host(HostSession, &Map, host_name)`; `local_addr()`, `host_tick()`, `player_count()`, `log()`, `host_session()`, `pop_announcement()`/`announcement_count()` (drained `SessionEvent`s), `service(now_ms, &Map)` (non-blocking handshake poll + `SessionGlue` joins/leaves + match packets + `advance_time` + `NetStats` sample), `tick(&Map, &Broadphase, now_ms, LocalInput)` (authoritative slot 0 + `InputQueues::apply_tick` remote slots at 64 Hz, 20 Hz snapshots, `RemotePlayer::record`), `local_fire`/`local_reload`/`local_switch`/`local_cycle` through `Validator` + inventory, `player(slot)`, `local_player()`, `inventory(slot)`, `local_inventory()`, `health(slot)`, `last_input_tick(slot)`, `input_counters(slot)`, `event_counters(slot)`, `validation_counters(slot)`, `reason_log()`, `remote_snapshot(slot)`, `remote_unstable(slot)`, `write_hud(slot, &mut HudState)`, `write_local_hud(&mut HudState)`, `snapshot_discards()`, `stats()` (`net-stats`) |
| `HostMatch` behaviour | Handshake + `SessionGlue` sync before handling packets; leaving slot releases input queue (`InputQueues::remove_player`), snapshot history (`SnapshotHistory::clear_slot`), validator (`Validator::remove_player`), event window (`EventWindows::remove_player`) and remote state. Channel-1 `PKT_INPUT` feeds `InputQueues::receive_packet`; channel-0 `PKT_EVENTO` feeds `EventWindows::receive_packet` then `Validator::validate_event`; accepted fire/reload/switch applies `Inventory::{consume_round,start_reload,request_switch}` and broadcasts the event reliably to every accepted peer; rejected events apply nothing, set `Correction::NextSnapshot` by forcing the next snapshot, and stay in the bounded `ReasonLog`. Snapshots carry every active slot with the unchanged 15 B header + 31 B states; history is recorded at each newly applied `InputCmd.tick` (not on repeats/starvation). Host keeps serving when a client leaves; host-loop actions use the same `Validator`/inventory rules for slot 0. |
| `ClientMatch` | `connect(token, name, requested_slot, addr, now_ms, spawn)`, `from_session(ClientSession, spawn)`; `state()`, `slot()`, `log()`, `session()`, `service(now_ms, &Map, &Broadphase)` (handshake/match poll loop, snapshot/event handling, `RemotePlayer::advance_time`), `tick(&Map, &Broadphase, dt_us, LocalInput) -> bool` (64 Hz `Reconciler::predict`, 30 Hz `ClientInput::poll` + channel-1 send, inventory tick, local tick advance), `send_event(EventPayload)`, `request_fire()`, `request_reload()`, `request_switch(Slot)`, `request_cycle(forward)`, `disconnect(now_ms)`, `local_player()`, `local_pos()`, `local_inventory()`, `local_health()`, `local_tick()`, `input_sent_commands()`, `reconcile_counters()`, `last_reconcile()`, `event_counters()`, `remote_snapshot(slot)`, `remote_unstable(slot)`, `snapshots_received()`, `snapshots_discarded()`, `events_received()`, `remote_events_received()`, `events_discarded()`, `send_errors()`, `input_errors()`, `write_local_hud(&mut HudState)`, `stats()` |
| `ClientMatch` behaviour | Snapshot: decode, ignore stale `server_tick`, reconcile the local slot via `Reconciler::reconcile` (`RECONCILE_THRESHOLD` 1.0 u), feed every other slot into `RemotePlayer::record` (latest pose, no interpolation). Events: `EventSeq` per session; `EventWindows`/fixed `SENT_EVENT_SLOTS` echo ring matches the host broadcast of an own accepted event (wire event has no origin slot); matched own events apply the V-01 inventory effect and count; other broadcasts are counted as remote. Fire sends `Fire { weapon: active index, mode: 0 }` only when the local inventory can fire and cooldown (`fire_interval_ticks`) elapsed; reload/switch check local inventory state. Leaving/disconnect calls `ClientSession::disconnect` and stops `ClientInput`. |
| `openstrike_net::handshake` additions | `MATCH_PACKET_MAX` 512, `MatchPacket { peer, kind, channel, len, data }` with `empty`, `copy`, `payload() -> &[u8]`; `HostSession::poll_match(now_ms) -> Result<Option<MatchPacket>, TransportError>`, `send_reliable(peer, kind, data)`, `send_realtime(peer, kind, data)`, `flush()`, `stats()`/`sample_stats(now_ms)` (`net-stats`); `ClientSession::poll_match(now_ms) -> Result<Option<MatchPacket>, TransportError>`, `send_reliable(kind, data)`, `send_realtime(kind, data)`, `flush()`, `stats()`/`sample_stats(now_ms)`, `discarded() -> u32`. The existing `service`/`TransportEvent` path is unchanged; `poll_match` uses `Transport::poll` full validated payloads (the old `service` path still truncates at 64 B). |
| `SessionGlue` additions | `from_host(HostSession, &Map, host_name) -> Result<Self, GlueError>` (mirrors already-accepted peers into a fresh `Session`), `sync_match(&Map) -> Result<(), GlueError>` (mirrors after the caller drained `HostSession::poll_match`). |
| App wiring | `MultiplayerScreen` adds `join_map`, `MatchHandoff::{Host { host, player_name, map }, Client { client, slot, map }}` and `take_handoff() -> Option<MatchHandoff>` (host ready at `player_count() > 0`, client at `ClientState::Accepted`; closes screen and clears token); `main.rs` adds `net_host`/`net_client`/`net_clock`, `InputState::{fire_held, reload_edge, request_reload, take_reload_edge}`, `local_input_sample`, `eye_of`, `horizontal_speed`, `elapsed_ms`, `start_network_match` (loads the same map path, `HostMatch::from_host` or `ClientMatch::from_session` with `default_client_spawn`), `log_network_summary` (F2 toggles; once per second from frame loop only, never tick; token-free; host prints stats/rates/discards/handshake drop/input drops/starved/validator accepted/rejected/reason count/unstable, client prints stats/rates/discards/snapshots/reconcile corrections+snaps+mean/max/echo/remote/event drops/unstable). Network service runs once per frame outside the 64 Hz tick; host/client tick loops apply the local slot or prediction; Backspace/disconnect drops the session and returns to `Menu` (host keeps serving if a client leaves); offline `Play` loop is unchanged. Left mouse fires and R reloads in network matches only (`InputFlags`); slot keys and wheel send events; HUD writes `Health`/`Economy`/`Inventory` fields from the authoritative or predicted state. |
| `renderer::remote` | `MAX_REMOTE_PLACEHOLDERS` 9, `PLACEHOLDER_HEIGHT` 72, `PLACEHOLDER_ASPECT` 0.45, `MIN_PLACEHOLDER_PIXELS` 3.0, `REMOTE_COLOR`, `UNSTABLE_COLOR`, `DEAD_COLOR`; `RemotePlaceholder { slot, pos, yaw, pitch, alive, unstable }`, `placeholder_rect(camera, pos, width, height) -> Option<Quad>`, `RemoteLayer::{new, draw(&mut Renderer, &Camera, &[RemotePlaceholder]) -> u32, draw_calls, quads}`. Projected with `effects::project_point`, drawn in one `Draw2d` batch (at most one draw call, no texture, no GL object, zero steady-frame allocations) at the latest `RemotePlayer` pose; `renderer/mod.rs` exports `pub mod remote;`. |
| Transport peer reset (`13e-1` follow-up) | `transport::transient_socket_error(&io::Error)` treats `ConnectionReset`/`ConnectionRefused`/`ConnectionAborted`/`TimedOut`/`Interrupted`/`WouldBlock` from `Host::service` as an empty poll in `Transport::poll`/`service`; other socket failures still return `TransportError::Service`. This keeps the host in the match when a client closes its socket without waiting for the ENet disconnect (Windows 10054 after the two-instance smoke); the gone peer is released by the 5 s ENet timeout. Unit test `transient_peer_reset_errors_do_not_abort_the_loop` in `transport.rs`. |
| Not covered | Real 2-PC LAN / Windows 7 validation and V-01/RTT/loss measurements remain task `13e` (`F-13e-2`); reconnection (`13g`), spectator (`15`), host migration; interpolation (`14b-1`), MD2 models (`14b-2`), lag compensation, remote animation/viewmodels; full gameplay beyond the V-01 slice (grenades, C4, economy, rounds, radio; accepted non-V-01 events are broadcast without a local effect); host local player's input does not go through `InputQueues` (direct authoritative physics); client wire events carry no origin slot (own accepted events matched by the fixed sent-event echo ring). |
| Findings | `HostMatch`/`ClientMatch` use fixed arrays; deterministic update steps allocate 0 (`vertical_slice` counting allocator); only documented `rusty_enet` accepted-send allocations remain (D-22). The client spawn is the first T spawn of the map (the first remote joins team T against the CT host); snapshots correct any spawn mismatch via reconciliation. Host view validation uses `RoundPhase::Active`, round 1 and fresh `Bomb` as the V-01 placeholder until `10a`/`10c` wiring; HUD phase/round fields stay at the `HudState::stub()` defaults. Network match local actions use left mouse for fire and R for reload because `settings` has no rebindable Fire/Reload action yet (outside §7); offline `Play` is unchanged. |
| Tests | 2 in `net/tests/vertical_slice.rs` (headless `127.0.0.1`: connect → match hand-off → movement/jump → 30 Hz input count → 20 Hz snapshot count → prediction within 1.0 u and no east-wall crossing → remote `RemotePlayer` host pose → accepted fire/reload/switch with coherent HUD on both peers → rejected switch (no partial effect, bounded reason log) → leave/disconnect releasing the slot; deterministic input decode/apply, prediction/reconciliation, snapshot build, remote record, validation at 0 allocations); new `multiplayer_screen.rs` hand-off test (accepted host/client sessions become `HostMatch`/`ClientMatch`, token cleared); 2 unit tests in `renderer/remote.rs`; `gl_smoke.rs` remote placeholder draw-call/allocation/no-GL-object checks; existing `net` handshake/loopback tests unchanged and green. |

### 13d-2 — Host validation (implemented, repo `0.0.62`, 2026-12-23)

| Item | Real API / value |
|---|---|
| `core::net::validate` constants | `EVENT_TYPE_COUNT` 8, `EVENT_RATE_WINDOW_TICKS` 64, `RADIO_RATE_WINDOW_TICKS` 128, `EVENT_RATE_MAX` [32, 4, 8, 8, 4, 8, 16, 1], `EVENT_RATE_WINDOW` [64 × 7, 128], `DEFUSE_RANGE` 80.0, `GRENADE_THROW_TICKS` 26, `GRENADE_PER_ROUND_LIMIT` 4, `BUY_MAX_QUANTITY` 4, `BUY_EQUIPMENT_ID_BASE` 33, `BUY_ITEM_COUNT` 42, `FIRE_MODE_MAX` 1, `RADIO_MESSAGE_COUNT` 8, `REASON_LOG_CAPACITY` 64 |
| `HostView` / `PlayerView` | `HostView { map: &Map, phase: RoundPhase, round: u16, match_over: bool, bomb: Bomb }`, `new(map, phase, round, bomb)`; `PlayerView { team, alive, pos, inventory: Inventory, economy: Economy, has_kit, has_c4, grenades: [u8; GrenadeKind::COUNT] }`, `new(team)` with starting money; both copied from the host state at the host tick |
| Pure checks | `check_fire(player, host, weapon, mode, host_tick, last_fire_tick) -> Result<(), RejectReason>`; `check_reload(player)`; `check_switch(player, slot) -> Result<Slot, RejectReason>`; `check_grenade(player, kind, host_tick, thrown_this_round, last_throw_tick) -> Result<GrenadeKind, RejectReason>`; `check_plant(player, host) -> Result<BombSite, RejectReason>`; `check_defuse(player, host, start) -> Result<u32, RejectReason>` (320/640 ticks); `check_buy(player, host, item, quantity) -> Result<BuyItem, RejectReason>`; `check_radio(message) -> Result<(), RejectReason>` |
| `Validator` | `new()`/`default()`, `validate_event(host_tick, slot, &Event, &HostView, &PlayerView) -> ValidationOutcome`, `reason_log()`, `counters(slot) -> Option<ValidationCounters>`, `remove_player(slot)`, `reset_round(round)`; fixed `MAX_PLAYERS` tracks; slots 0–9 only; no game-state mutation; rejected events never update accepted timers and do not ban |
| `ValidationOutcome` / `Correction` | `Accepted` or `Rejected { reason: RejectReason, correction: Correction::NextSnapshot { host_tick } }`; `is_accepted`, `reason`, `correction`; `RejectReason` (40 variants, stable `label()`, `Display`, `From<BuyError>`) |
| `ReasonLog` | fixed 64 entries, newest kept, `dropped` counter; `entries()`, `len()`, `is_empty()`, `dropped()`, `clear()`; `ReasonLogEntry { slot, event, reason, host_tick }` |
| Helpers | `event_type_index(u8) -> Option<usize>` (event id 1..=8 → 0..=7), `fire_interval_ticks(WeaponId) -> u32` (`ceil(3840 / rpm)`; C4 0 RPM → `u32::MAX`), `defuse_time_ticks(bool) -> u32`, `buy_item_id(BuyItem) -> Option<u8>`, `buy_item_from_id(u8) -> Option<BuyItem>`, `radio_message_valid(u8) -> bool` |
| Checks | Fire: alive, phase Buy/Active, mode ≤ 1, active weapon, matching `WeaponId` index, `Inventory::can_fire`, ammo (knife allowed, C4 refused as `NoAmmo`), fire interval; Reload: alive, active firearm, not switching, ready, magazine below capacity, reserve > 0; Switch: alive, slot 0–5, not already active, owned, no switch in progress (a reload cancels compatibly on the switch); Grenade: alive, valid kind, owned, < 4 thrown this round, 26-tick lock; Plant: phase Active, carries C4, bomb carried, T, alive, zone A/B; Defuse: flag 0/1, CT, alive, bomb planted, distance ≤ 80.0 u; Buy: valid item id and quantity, phase Buy and not `match_over`, team buy zone, free weapon slot, `Economy::validate`, total price ≤ money; Radio: message 0–7 |
| Rate limit / log / correction | fixed per-player, per-event-type windows charged before payload checks (`RateLimited`); accepted events update counters and fire/throw timers; rejected events increment counters, append a bounded log entry and return `NextSnapshot`; no ban and no partial state change |
| Not covered | Host/app wiring (`main.rs`, `ui/multiplayer_screen.rs`, `openstrike-net` glue stay with `13e`), applying accepted effects (existing action APIs), anti-cheat/encryption, lag compensation |
| Deviations / findings | `pub mod validate;` + re-exports in `core/src/net/mod.rs` and the `validate` entry in the Miri matrix of `ci.yml` are bookkeeping outside §7; TUNING constants (`EVENT_RATE_*`, `DEFUSE_RANGE` 80.0, `GRENADE_THROW_TICKS` 26, `GRENADE_PER_ROUND_LIMIT` 4, `BUY_MAX_QUANTITY` 4, `FIRE_MODE_MAX` 1) have no value in `06` and are documented in `multiplayer/03` §8.1; dead buys are allowed because the §8 row lists only phase, zone, money and slot; `Defuse` flag 0 (release) passes the same checks as flag 1 |
| Tests | 17 in `core/tests/validate.rs` (one test per §8 row; each §10 acceptance criterion; rejected events corrected/logged/no partial state; rejected shot does not block following events; correction only carries `host_tick`; host tick state independent of `client_tick`; bounded log, dropped count, counters and no ban; slot/event validation; rate limit per type/player; `remove_player`; wire/helper tables; 50 cycles at 0 allocations); `validate` added to the Miri matrix |

### 13d-1 — Event protocol (implemented, repo `0.0.61`, 2026-12-18)

| Item | Real API / value |
|---|---|
| `core::net::protocol` event constants | `EVENT_HEADER_LEN` 8, `EVENT_MIN_LEN` 8, `EVENT_MAX_LEN` 13, `EVENT_CHANNEL` 0 (`CHANNEL_EVENTS`); ids `EVENT_FIRE` 1, `EVENT_RELOAD` 2, `EVENT_SWITCH` 3, `EVENT_GRENADE` 4, `EVENT_PLANT` 5, `EVENT_DEFUSE` 6, `EVENT_BUY` 7, `EVENT_RADIO` 8; payload lengths `EVENT_FIRE_LEN` 2, `EVENT_RELOAD_LEN` 0, `EVENT_SWITCH_LEN` 1, `EVENT_GRENADE_LEN` 5, `EVENT_PLANT_LEN` 0, `EVENT_DEFUSE_LEN` 1, `EVENT_BUY_LEN` 2, `EVENT_RADIO_LEN` 1 |
| `core::net::events::EventPayload` | `Fire { weapon, mode }` (2 B), `Reload` (0 B), `Switch { slot }` (1 B), `Grenade { grenade_type, yaw, pitch }` (5 B), `Plant` (0 B), `Defuse { start }` (1 B), `Buy { item, quantity }` (2 B), `Radio { message }` (1 B); `event_id()`, `wire_len()`; intent only, no position and no client-computed damage |
| `Event` | `{ seq: u16, client_tick: u32, payload: EventPayload }`, `HEADER_SIZE` 8, `MAX_SIZE` 13, `new`, `wire_len`, `channel() -> 0`, `encode_into(&mut [u8]) -> Result<usize, EventError>` (1 B type `0x07` + 2 B seq + 4 B tick + 1 B evento + payload, little-endian), `decode(&[u8]) -> Result<Event, EventError>` |
| `EventError` | `Wire(WireError)` (truncated header, wrong type, trailing bytes), `UnknownEvent(u8)` (`evento` outside 1–8), `WrongLength { event, expected, actual }` (payload length does not match the table); `Display`, `Error`, `From<WireError>` |
| `EventSeq` | per-player, per-session sender counter from 0: `new()`, `next_seq() -> u16` (wrapping at `u16::MAX`), `peek()`, `reset()` |
| `EventWindows` | fixed windows of `MAX_PLAYERS` (10) slots, `EVENT_WINDOW` 64 (64-bit bitmap per slot, bit 0 = highest accepted seq, bit k = highest − k), `EVENT_TICK_WINDOW` 128; `new()`/`default()`, `receive_packet(slot, packet, host_tick) -> Result<Event, EventReject>` (decode + validate + dedup), `receive_event(slot, event, host_tick) -> Result<(), EventReject>`, `highest_seq(slot)`, `counters(slot) -> Option<EventCounters>`, `remove_player(slot)`, `host_slot_rejects()`, `unknown_slot_rejects()`; slots 1–9 only (host slot 0 and slots ≥ 10 refused and counted) |
| `EventReject` / `EventCounters` | `Malformed(EventError)`, `HostSlot`, `UnknownPlayer`, `TickOutOfWindow`, `Duplicate`, `Late`; counters `{ accepted, malformed, unknown_event, wrong_length, tick_out_of_window, duplicate, late }` per slot |
| Window rules | `tick_cliente` compared to `host_tick` with a wrapping signed difference: |diff| > 128 → `TickOutOfWindow`, discarded without replay (`D-24`) and without moving the seq window; first seq accepted as-is; seq > highest shifts the bitmap (a jump ≥ 64 clears it); seq == highest or a seen bit → `Duplicate`; seq older than 64 → `Late`; an unseen seq inside the window (out of order) is accepted once; `u16` wrap handled by the signed difference; channel 0 reliable (`PacketType::Event.channel() == 0`) |
| Not covered | Validation against the game state (`13d-2`), the actions themselves (`8*`/`9*`/`10*`), chat `0x04` (F-17), round `0x03` (`10a`), host/app loop wiring (`main.rs` and `ui/multiplayer_screen.rs` outside §7; `13d-2`/`13e`), encryption/anti-cheat |
| Deviations / findings | `pub mod events;` + re-exports in `core/src/net/mod.rs`, the `[[bin]] fuzz_decode_event` entry in `fuzz/Cargo.toml`, its corpus, its 60 s step in `ci.yml` and the `events` entry in the Miri matrix are bookkeeping outside §7; the 128-tick window is symmetric (|diff| ≤ 128) as the card does not fix the sign; the window table covers remote slots 1–9 like `InputQueues` |
| Tests | 13 in `core/tests/events.rs` (8 B header and round trip of all eight events; golden bytes of each payload; wrong length short/extra, unknown event 0/9/255, wrong type, every header prefix truncated, short encode buffer; channel 0 and `PacketType::Event`; seq counter per player, from 0 and wrap; duplicate inside window; old outside window with the 63/64 boundary; large jump; `u16` wrap; `tick_cliente` ±128/±129 and `u32` wrap without replay; malformed/unknown/wrong-length and host/unknown slot rejects counted; slot independence and `remove_player`; 1,000 cycles at 0 allocations), 4 unit tests in `events.rs`; fuzz target `fuzz_decode_event` + 4 corpus seeds |

### 13c-3 — Reconciliation (implemented, repo `0.0.60`, 2026-12-18)

| Item | Real API / value |
|---|---|
| `core::net::reconcile` constant | `RECONCILE_THRESHOLD` 1.0 (`06_REFERENCIA_GAME.md`: error below 1.0 u ignored, at or above corrected) |
| `ReconcileAction` | `Waiting` (`lastInputTick == 0`), `Discarded` (future `lastInputTick` or invalid header/state), `Ignored` (error < 1.0 u), `Corrected` (re-simulated from the host checkpoint), `Snapped` (no history or failed replay) |
| `ReconcileDecision` | `Waiting`, `Discarded`, `NoHistory`, `Ignore { error: f32 }`, `Resimulate { error: f32 }`; returned by the pure decision table |
| `decide` | `decide(prediction: &Prediction, header: &SnapshotHeader, local_state: &PlayerState) -> ReconcileDecision`: validates header and state, `lastInputTick == 0` waits, future relative to `server_tick` or to `prediction.last_tick()` is discarded, missing ring entry is `NoHistory`, otherwise `distance(predicted_entry.pos, local_state.pos)` picks `Ignore` (< 1.0) or `Resimulate` (>= 1.0); no map needed and no side effects |
| `ReconcileCounters` | `Copy` struct `{ corrections, snaps, ignored, discarded, errors: u32, mean_error, max_error: f32 }`: `corrections` counts re-simulations plus snaps; `snaps` is the subset that snapped; `errors` counts measured errors (a snap without history has none); `mean_error` is the running `f32` mean and `max_error` the maximum |
| `ReconcileOutcome` | `Copy` struct `{ action: ReconcileAction, tick: u32, error: Option<f32>, replayed: u32, player: PhysPlayer }` |
| `Reconciler` | `new(Prediction)` / `at(Vec3)` / `default()`, `prediction()`, `player()`, `pos()`, `vel()`, `last_tick()`, `counters()`, `predict(cmd, &Map, &Broadphase) -> Result<PredictionEntry, PredictionError>` (delegates to `Prediction`), `reconcile(&SnapshotHeader, &PlayerState, &Map, &Broadphase) -> ReconcileOutcome` |
| Replay and snap | Error >= 1.0 u replays stored inputs `lastInputTick + 1 ..= last_tick` with `phys_input_from_cmd` + `PhysPlayer::tick` at `TICK_DT` from the host position/velocity/flags (internal timers copied from the predicted template because the 31 B state does not carry them); a missing/invalid input or non-finite state snaps. Snap sets the host position and velocity without smoothing and resets the ring. A successful correction rebuilds the ring unless a held jump edge cannot be reproduced by a fresh `Prediction` (then the accurate state is kept in a fresh ring) |
| Behaviour | Reconciliation runs when a snapshot is received (20 Hz), not every frame; only the local player is corrected, no world rewind, no interpolation, no gameplay value changed; no allocation (0 over 1,000 cycles), no `unsafe` |
| Not covered | App loop/socket wiring (`main.rs`, `openstrike-net` and `ui/multiplayer_screen.rs` outside §7; belongs to `13e`), interpolation (`14b-1`), lag compensation, changing the 31 B snapshot format |
| Deviations / findings | `pub mod reconcile;` + re-exports in `core/src/net/mod.rs` and the `reconcile` entry in the Miri matrix of `ci.yml` are one-line bookkeeping outside §7; `Prediction` has no setter for the corrected player, so a correction creates a rebuilt ring (or a fresh ring when the jump edge cannot be reproduced) and a snap resets it; the 31 B snapshot does not carry `ticks_on_ground`, `coyote_ticks`, `jump_buffer_ticks` or `crouch_transition`, so replay starts from the predicted player's timers |
| Tests | 12 in `core/tests/reconcile.rs` (error < 1.0 u ignored with bits unchanged; error >= 1.0 u corrects; replay 6 ticks from the checkpoint matching the host bit for bit and next snapshot ignored; `lastInputTick == 0` waits; future/invalid state discarded; no-history and overwritten-history snap; missing-input replay snap; counter sequence; `u32` wrap across replay; simulated host/client pair with injected loss and reordering converges; 0 allocations), 3 unit tests in `reconcile.rs` |

### 13c-2 — Local prediction (implemented, repo `0.0.59`, 2026-12-18)

| Item | Real API / value |
|---|---|
| `core::net::predict` constants | `PREDICTION_HISTORY_LEN` 128 (2 s at 64 Hz, same depth as `INPUT_HISTORY_LEN`) |
| `PredictionEntry` | `Copy` struct `{ tick: u32, pos: Vec3, vel: Vec3, input: InputCmd }`, `Default` zero |
| `PredictionError` | `Invalid(InputError)` (NaN, wish > 1, reserved bits), `TickOrder` (tick equal to or older than the last one); `Display`, `Error`, `From<InputError>` |
| `phys_input_from_cmd` | `phys_input_from_cmd(cmd: InputCmd, jump_held_before: bool) -> PhysInput`: world-space `wish_x`/`wish_z` normalised like `Look::wish` (zero below 0.001); `flags` bit 0 as jump held and rising edge (`jump = held && !jump_held_before`); bits 1–2 crouch and walk; fire/reload/use ignored |
| `Prediction` | `new(player: PhysPlayer)` / `at(spawn: Vec3)` / `default()`, `player()`, `pos()`, `vel()`, `last_tick() -> Option<u32>`, `len()`, `is_empty()`, `overwritten()`, `rejected()`, `state_at(tick) -> Option<PredictionEntry>`, `input_at(tick) -> Option<InputCmd>`, `predict(cmd, &Map, &Broadphase) -> Result<PredictionEntry, PredictionError>` (64 Hz `PhysPlayer::tick` at `TICK_DT`; ring index `tick % 128`; rejects invalid/non-increasing tick without moving or storing; overwrites the oldest entry on wrap and counts it) |
| Behaviour | Local player moves immediately with no host, snapshot or wait; only movement is predicted (no damage, death, economy, rounds, weapon or grenade prediction); lookup checks the stored tick, so overwritten or never written slots are `None`; no allocation per tick, no `unsafe` |
| Not covered | Reconciliation (`13c-3`), remote interpolation (`14b-1`), app loop wiring (`main.rs` is outside §7), change of `tick` or its constants |
| Deviations / findings | `pub mod predict;` + re-exports in `core/src/net/mod.rs` and the `predict` entry in the Miri matrix of `ci.yml` are bookkeeping outside §7; the app loop cannot call the prediction yet (`main.rs` outside §7) |
| Tests | 12 in `core/tests/predict.rs` (movement without host; 128-tick ring and overwrite counter; lookup gaps; `u32` wrap and order across it; bit-identical host `tick`; invalid/out-of-order commands leave state untouched; fire/reload/use ignored; held jump is one edge; `ClientInput` commands drive the prediction and match `history_at`; 1,000 cycles at 0 allocations; `H-19` hash `0xAAC8_B3A8_9597_99F8`; stored entry bits), 4 unit tests in `predict.rs` |

### 13c-1 — Client input (implemented, repo `0.0.58`, 2026-12-18)

| Item | Real API / value |
|---|---|
| `core::net::protocol` input send helpers | `INPUT_RATE_HZ` 30, `INPUT_ANGLE_SCALE` 100.0; `encode_yaw_x100(f32) -> i16` (degrees ×100, wraps into [-180, 180), non-finite → 0), `encode_pitch_x100(f32) -> i16` (degrees ×100, clamps to `i16`, non-finite → 0) |
| `core::net::client_input` constants | `INPUT_HISTORY_LEN` 128 (2 s at 64 Hz) |
| `InputClock` | `new()`/`default()`, `reset()`, `advance_micros(dt_us: u64) -> u32` (exact rational 30 Hz accumulator: 300 sends over 10 s with no drift); phase kept internally |
| `LocalInput` | `Copy` struct `{ wish_x: f32, wish_z: f32, yaw_degrees: f32, pitch_degrees: f32, flags: u8 }` |
| `ClientInput` | `new()`/`default()`, `starting_at(tick)`, `local_tick()`, `advance_local_tick() -> u32` (wrapping), `set_connected(bool)` (clears clock/pending when leaving), `is_connected()`, `sent_commands()`, `pending_sends()`, `last_sent()`, `history_len()`, `history_at(tick) -> Option<InputCmd>`, `poll(dt_us, sample, &mut [u8; 18]) -> Result<Option<InputCmd>, ClientInputError>` (connected gate; advances 30 Hz clock; validates; encodes 18 B `PKT_INPUT` with type `0x02`; stores the exact sent command in the ring; at most one packet per call, owed sends drain on later calls with `dt_us == 0`) |
| `ClientInputError` | `Invalid(InputError)`, `Wire(WireError)`; `Display`, `Error`, `From<InputError>`, `From<WireError>` |
| Transport | `PKT_INPUT` channel 1 (`CHANNEL_REALTIME`, sequenced unreliable via `Transport::send_realtime`), 18 B = 1 + 17 B; no send without connection |
| Not covered | Socket send wiring in the app client loop (`main.rs` / `ui/multiplayer_screen.rs` / `openstrike-net` are not in §7; finding), prediction (`13c-2`), reconciliation (`13c-3`), discrete events (`13d-1`) |
| Deviations / findings | `pub mod client_input;` + re-exports in `core/src/net/mod.rs` are one-line bookkeeping outside §7; the app client loop cannot reach the private `ClientSession` of `MultiplayerScreen` (no send API), so the actual `Transport::send_realtime` call stays for a task allowed to touch those files (the server side already accepts 18 B `PKT_INPUT` on channel 1) |
| Tests | 10 in `core/tests/client_input.rs` (18 B packet, type 0x02, round trip and stored copy equals sent; 30 Hz over 10 s = 300 sends at two frame rates; no send without connection and no reconnect burst; local tick advance and `u32` wrap; 128-entry ring eviction; invalid input not sent or stored; all six flag bits; angle wrap/clamp; long-frame drain; 0 allocations over 1,000 cycles), 4 unit tests in `client_input.rs` |

### 13b-3 — Snapshots and `lastInputTick` (implemented, repo `0.0.57`, 2026-12-18)

| Item | Real API / value |
|---|---|
| `core::net::protocol` snapshot constants | `SNAPSHOT_HEADER_LEN` 15, `SNAPSHOT_MIN_LEN` 15, `SNAPSHOT_PLAYER_LEN` 31, `SNAPSHOT_MAX_PLAYERS` 10, `SNAPSHOT_MAX_LEN` 325, `SNAPSHOT_FLAG_CROUCHED` 0x01, `SNAPSHOT_FLAG_ON_GROUND` 0x02, `SNAPSHOT_FLAG_WALKING` 0x04, `SNAPSHOT_FLAG_SHOOTING` 0x08, `SNAPSHOT_FLAG_RESERVED_MASK` 0xF0, `SNAPSHOT_MAX_HP` 100 |
| `core::net::snapshot` constants | `SNAPSHOT_HISTORY_TICKS` 128, `SNAPSHOT_RATE_HZ` 20, `SNAPSHOT_TICK_UNITS` 5, `SNAPSHOT_PERIOD_UNITS` 16 |
| `SnapshotHeader` | `Copy` struct `{ num_players: u8, round: u16, server_tick: u32, phase: SnapshotPhase, score_ct: u8, score_t: u8, last_input_tick: u32 }`; `WIRE_SIZE` 15, `validate`, `encode_into`/`decode` (exactly 15 B, type 0x01) |
| `SnapshotPhase` | `#[repr(u8)]` `Freeze` 0, `Buy` 1, `Active` 2, `Post` 3; `as_u8`, `from_u8`, `from_round_phase(RoundPhase)` |
| `PlayerState` | `Copy` struct `{ id: u8, pos: Vec3, vel: Vec3, yaw: i16, pitch: i16, hp: u8, flags: u8 }`; `WIRE_SIZE` 31 (offsets: id 0, pos 1–12, vel 13–24, yaw 25–26, pitch 27–28, hp 29, flags 30), `ZERO`, `validate` (slot 0–9, finite pos/vel, hp ≤ 100, reserved bits 0), `encode_into`/`decode` (31 B) |
| `Snapshot` | `{ header: SnapshotHeader, players: [PlayerState; 10] }`; `encoded_len(n) = 15 + n * 31`, `payload_len`, `player(index)`, `validate`, `encode_into`/`decode` (complete packet; N from header; ascending slots) |
| `SnapshotError` | `Wire(WireError)`, `TooManyPlayers`, `SlotOutOfRange`, `DuplicateSlot`, `OutOfOrder`, `NonFinite`, `ReservedBits`, `InvalidHp`, `UnknownPhase`; `From<WireError>`, `Display`, `Error` |
| `SnapshotHistory` · `HistoryEntry` | `HistoryEntry { tick: u32, pos: Vec3, vel: Vec3 }` `SIZE` 28; `SnapshotHistory` `BYTES` 35,840 (10 × 128 × 28 B) plus a 10 × 128-bit validity mask (160 B) = 36,000 B struct; `new()`/`default()`, `record(slot, tick, pos, vel) -> bool`, `lookup(slot, tick) -> Option<HistoryEntry>`, `clear_slot(slot)` |
| `build_snapshot` | `build_snapshot(header, &[PlayerState], &SnapshotHistory, recipient_slot) -> Result<Snapshot, SnapshotError>`: validates, sorts up to 10 states by slot, sets `num_players`, replaces the recipient's pos/vel with the history entry at `lastInputTick` (when not 0 and not a future tick; stays current when missing) |
| `SnapshotScheduler` | `new()`/`default()`, `reset()`, `tick() -> bool`, `accumulator()`; 64 Hz tick = 5 units of 1/320 s, snapshot every 16 units = 20 Hz (20 per 64 ticks) |
| Transport | Unicast per recipient, channel 1 (`CHANNEL_REALTIME`, unreliable sequenced via `Transport::send_realtime`), max payload 325 B ≤ 1,200 B; no `PKT_ACK_INPUT` |
| Not covered | Client input and prediction (`13c-*`), reconciliation (`13c-3`), interpolation (`14b-1`), host loop wiring (`main.rs` and `openstrike-net` send loop), lag compensation |
| Deviations / findings | `pub mod snapshot;` + re-exports in `core/src/net/mod.rs`, the `[[bin]] fuzz_decode_snapshot` entry in `fuzz/Cargo.toml`, its 60 s step in `ci.yml` and the `snapshot` entry in the Miri matrix are bookkeeping outside §7; the `session` integration test binary of `13b-1` is still missing from that matrix |
| Tests | 10 in `core/tests/snapshot.rs` (15 B header fields and offsets; 31 B state offsets; 15/46/170/325 B payloads and round trips; 46 B golden bytes; recipient checkpoint at `lastInputTick` with missing/0/future fallbacks and slot sorting; per-client unicast packets; truncated prefixes, N > 10, duplicate/out-of-order/out-of-range slot, NaN/Inf, reserved bits, hp > 100, unknown phase, wrong type, trailing bytes; 128-tick ring and `u32` wrap; 20 Hz scheduler; 1,000 cycles at 0 allocations), 3 unit tests in `snapshot.rs`; fuzz target `fuzz_decode_snapshot` |

### 13b-1 — Session, slots and join/leave (implemented, repo `0.0.55`, 2026-12-17)

| Item | Real API / value |
|---|---|
| `core::net::session` constants | `MAX_PLAYERS` 10, `REMOTE_PLAYER_SLOTS` 9, `HOST_SLOT` 0, `SESSION_EVENT_CAPACITY` 16 |
| `SessionPlayer` | `Copy` value with `id() -> u32`, `name() -> FixedStr<31>`, `team() -> Team`, `peer() -> Option<u16>` (`None` for the host), `is_connected()`, `is_alive()`, `slot() -> u8`, `is_host()`, `spawn() -> Vec3`, `health() -> Health` (`8e`: 100 HP, no armour) |
| `Session` | `new(map, host_name)` (host in slot 0, team CT, CT spawn 0, id 1), `join(map, peer, requested_slot, name) -> Result<SessionPlayer, SessionError>` (requested 1–9 if free, else first free; balanced team; spawn index cycles the team list), `leave(slot)` / `leave_peer(peer) -> Option<SessionPlayer>`, queries `player(slot)`, `player_by_id(id)`, `player_by_peer(peer)`, `players()`, `player_count()`, `remote_count()`, `free_remote_slots()`, `is_full()`, `team_count(Team)`, `pop_event()`, `event_count()`, `events_dropped()`, `clear_events()` |
| `SessionError` | `HostFull`, `InvalidName` (empty or control character), `DuplicatePeer`, `NoSpawn` (the map has no spawn for the team) |
| `SessionEvent` | `kind` (`Joined`/`Left`), `slot`, `id`, `name`, `team`; fixed queue of 16, drops counted in `events_dropped()` |
| `openstrike_net::SessionGlue` | `new(token, map, host_name)` / `on_port(token, port, map, host_name)`, `local_addr()`, `host()`, `host_mut()`, `session()`, `joins_synced()`, `leaves_synced()`, `pop_event()`, `player(slot)`, `service(map, now_ms)` (non-blocking handshake service + mirror into the session); `GlueError::Transport` / `GlueError::Session` |
| Behaviour | Host in slot 0; remote players in slots 1–9; transient `ENet` slot never occupies a player slot; team of an existing player never changes (host CT, ties CT, otherwise the smaller side); announcements are `SessionEvent` values drained by the host loop (`13d-1` encodes the reliable broadcast); the token never enters a player, event or log |
| Not covered | Input queue (`13b-2`), snapshots (`13b-3`), reconnection (`13g`), side swap and round respawns (`10a`), host migration |
| Deviations / findings | `pub mod session;` + re-exports in `core/src/net/mod.rs` and `pub mod session_glue;` + re-exports in `net/src/lib.rs` are one-line bookkeeping outside §7; the join/leave broadcast is queued in the session because `HostSession` of `13a-2` exposes no raw send and the reliable event layout belongs to `13d-1`; a map without a spawn for the chosen team refuses the join (`NoSpawn`) instead of placing the player at the origin |
| Tests | 9 in `core/tests/session.rs` (host slot 0 and state; unique slots, 10-player limit and `HostFull`; requested/first-free slot; team spawns, wrap and stable teams; leave cleanup and announcements; invalid join/leave; bounded queue and drops; missing spawn; 1,000 cycles at 0 allocations), 9 unit tests in `session.rs`, 4 loopback tests in `net/src/session_glue.rs` (accepted client joins with team and spawn; pending handshake uses only the transient slot; disconnect leaves the session and frees the slot; 9 clients + host and the 11th rejected) |

### 13a-4 — Headless network test and C interop (implemented, repo `0.0.54`, 2026-12-17)

| Item | Real API / value |
|---|---|
| `net/tests/loopback.rs` | 6 headless tests on `127.0.0.1:0`: connect and exchange bytes on channel 0 (`Event`) and channel 1 (`Input`/`Snapshot`); 8,000 B reliable reassembly; 1,201 B real-time `TooLarge` at the source; clean disconnect detected on both sides; connect timeout via `ClientSession` caller clock; invalid packets (unknown type, wrong channel, truncated, oversize realtime, foreign UDP datagram) discarded and counted in `NetStats` with a valid packet still delivered |
| `net/tests/decoder_smoke.rs` | 2 tests, 4,000 deterministic xorshift iterations over `PacketType::try_from`, `ConnectionRequest::decode`, `ConnectionReply::decode`, `Reader`/`Writer` (no panic; writer never exceeds scratch bounds) |
| `net/tests/interop.rs` + `ci/interop/enet_client.c` | `H-16`: the CI-built C ENet 1.3.18 client connects to the Rust `Transport` host, sends a reliable `PKT_EVENTO` (8 B) on channel 0 and an unreliable sequenced `PKT_INPUT` (18 B) on channel 1, checks the exact `PKT_EVENTO` (8 B) and `PKT_SNAPSHOT` (15 B) replies and disconnects cleanly; returns early when `ENET_INTEROP_CLIENT` is unset (normal `cargo test` jobs) |
| `ci/pins.env` | `ENET_SRC_TARBALL_URL="https://github.com/lsalzman/enet/archive/refs/tags/v1.3.18.tar.gz 28603c895f9ed24a846478180ee72c7376b39b4bb1287b73877e5eae7d96b0dd"` |
| CI jobs | `net-loopback` (`cargo test -p openstrike-net --locked` on `ubuntu-latest` and `windows-latest`), `net-interop` (downloads and SHA-256-checks the pinned ENet 1.3.18 source, builds `ci/interop/enet_client.c` with gcc, runs `--test interop`); both in the `summary` gate |
| Tests | 6 in `loopback.rs`, 2 in `decoder_smoke.rs`, 1 in `interop.rs`, plus the 9 unit tests of `openstrike-net` and the 17 tests of `handshake_loopback.rs`/`packet_api.rs` |

### 13a-1 — ENet 1.3.18 via `rusty_enet` (implemented, repo `0.0.50`, 2026-12-17)

| Item | Real API / value |
|---|---|
| Crate | `openstrike-net` (`crates/openstrike-net`), workspace member, `#![forbid(unsafe_code)]`, depends on `openstrike-core` and `rusty_enet = "=0.4.0"` (feature default `std`, no extra features) |
| Upstream version | `rusty_enet` 0.4.0 (crates.io, MIT): Rust port of **ENet 1.3.18**; `rusty_enet::Version::current()` = `(1, 3, 18)`. Depends on `js-sys` only under `cfg(target_arch = "wasm32")`; no C library, no vendoring, no CI download |
| `openstrike_net::Transport` | One ENet host over a `std::net::UdpSocket`; `new() -> Result<Self, TransportError>` binds `0.0.0.0:27015`; `bind(addr: SocketAddr) -> Result<Self, TransportError>`; `local_addr() -> SocketAddr`; `host() -> &Host<UdpSocket>`; `host_mut() -> &mut Host<UdpSocket>`. The owned `Host` implements `Drop` (`enet_host_destroy`), which releases the socket |
| `openstrike_net::TransportError` | `Bind(std::io::Error)` (socket bind or `local_addr` failed), `Host(HostNewError<UdpSocket>)` (ENet settings/socket init failed, from `rusty_enet::error`); implements `Display` and `std::error::Error` with `source()` |
| Constants | `DEFAULT_PORT` 27015, `PEER_LIMIT` 10 (9 remote + 1 transient slot), `CHANNEL_LIMIT` 2 (channel 0 reliable, channel 1 unreliable sequenced) |
| Exact `rusty_enet` 0.4.0 API used | `Host::new(socket: S, settings: HostSettings) -> Result<Host<S>, HostNewError<S>>`; `HostSettings { peer_limit, channel_limit, incoming_bandwidth_limit, outgoing_bandwidth_limit, compressor, checksum, time, seed }` (`Default` = keep ENet defaults, no bandwidth limit, no compressor/checksum); `Host::peer_limit()`, `Host::channel_limit()` |
| Licence / deny | MIT, already in the `deny.toml` allow list; no `deny.toml` change needed. No CI-generated third-party licence file exists yet (`REL-01`) — finding |
| Not covered | Host connect/accept, peers, handshake (`13a-2`); service loop and packet API (`13a-3`); protocol types in `openstrike-core` |
| Tests | 3 unit tests in `transport.rs`: `constructs_and_drops_default_transport`, `bind_reports_error_and_drop_releases_socket`, `enet_version_is_1_3_18` |

### 12b — main menu (implemented, repo `0.0.49`, 2026-12-17)

| Item | Real API / value |
|---|---|
| `ui::menu::MenuAction` | `Play`, `Settings`, `Credits`, `Quit`; `ALL` (draw order), `label()` (`PLAY`, `SETTINGS`, `CREDITS`, `QUIT`) |
| `ui::menu::MenuLayout` | `size`, `panel`, `title`, `subtitle`, `buttons: [Quad; 4]`, `credits_panel`, `credits_title`, `credits_lines`; `new(width, height)`, `button_at(x, y) -> Option<usize>`, `button_center` (tests) |
| Constants | `MENU_PANEL_WIDTH` 340, `MENU_MARGIN` 40, `MENU_PADDING` 20, `MENU_TITLE_HEIGHT` 48, `MENU_SUBTITLE_HEIGHT` 22, `MENU_BUTTON_HEIGHT` 54, `MENU_BUTTON_GAP` 14, `MENU_BUTTONS_GAP` 20, `CREDITS_PANEL_WIDTH` 620, `CREDITS_PANEL_HEIGHT` 340; palette `MENU_BG`, `MENU_BORDER`, `MENU_TITLE_COLOR`, `MENU_TEXT`, `MENU_DIM`, `MENU_BUTTON`, `MENU_BUTTON_FOCUS`, `MENU_BUTTON_BORDER`; `CREDITS_LINES: [&str; 8]` |
| `ui::menu::MainMenu` | `Copy` state (focus index, credits flag); `new`/`Default`, `reset`, `credits_open`, `move_focus(delta)` (wraps, ignored while credits are open), `hover(width, height, x, y) -> bool`, `click(width, height, x, y) -> Option<MenuAction>`, `activate() -> Option<MenuAction>`, `close_credits() -> bool`, `draw(&self, &mut Renderer) -> u32` (shape batch plus cached text lines; returns its draw calls) |
| `main.rs` | `mod menu`, `MainMenu` in `Menu`; `handle_menu_key` (arrows/WASD move the focus, Enter/Space activate, auto-repeat ignored); mouse motion → `hover`, left click → `click`; `Play` calls `load_simulation(TEST_ROOM)` and loads the game map; `Settings` opens `SettingsScreen` over the menu (Escape closes and saves); `Credits` logs the overlay toggle; `Quit` sets `running = false`; `main_menu.reset()` on `Game -> Menu`; Escape closes the credits overlay |
| Tests | 4 unit tests in `menu.rs` (layout fits at both resolutions without overlap; focus wrap, activation and credits overlay; mouse hover/click; licences in the credits); `main.rs` test `menu_keys_move_the_focus_and_activate_without_repeat`; `gl_smoke` 12b block at 1280×720 and 1024×768 (panel and buttons painted on the layout pixels, scene outside untouched, focus highlight changes, credits overlay paints and hides the panel, draw calls within `DRAW_CALL_BUDGET`, 60 steady frames at **0** allocations, focus kept across a resolution change) |
| Deviations / findings | `crates/openstrike/tests/gl_smoke.rs` is outside §7 of the card but required by §11 (recorded in the card Result); the credits text is fixed, the version and player name are not shown in the panel; the settings screen keeps keyboard-only control (`11`) |

### 12c — multiplayer menu (implemented, repo `0.0.53`, 2026-12-17)

| Item | Real API / value |
|---|---|
| `ui::multiplayer_screen::MultiplayerScreen` | `new`, `open(player_name, port, last_ip, map)`, `is_open`, `close`, `escape() -> bool`, `focus_next`, `focus_prev`, `push_char`, `backspace`, `activate`, `service()`, `draw(&mut Renderer) -> u32`, `host_endpoint() -> (&str, u16)`; test accessors `page`, `state`, `focus`, `token_hex`, `invite_code` |
| `ui::multiplayer_screen::Page` | `Choose` (2 buttons: Create/Join), `Create` (fields Name, Port, Map + button), `Join` (fields Address, Port, Token, Name + button); `field_count`, `item_count`, `button_label`, `field_labels` |
| `ConnectionState` / `ConnectionError` | `Idle`, `Hosting { port }`, `Connecting`, `Connected { slot }` (slot 0 = host), `Error(ConnectionError)`; errors `PortInUse(u16)`, `BindFailed`, `InvalidPort`, `InvalidName`, `InvalidAddress`, `InvalidToken`, `InvalidMap`, `TokenGeneration`, `VersionIncompatible`, `WrongToken`, `HostFull`, `Timeout`, `HostClosed`, `Transport` with `message()` from `multiplayer/05` §5; `error_for_status(ConnectionStatus)` |
| Network glue | `HostSession::on_port` with a `getrandom` 128-bit `Token`, shown as 32 hex chars (`token_to_hex`, `parse_token`); invite code is 6 random hex chars from separate randomness (identifies only); `ClientSession::connect(token, name, 0, addr, 0)`; `service()` polls host/client with ENet timeout 0 and drives `ClientState` → `ConnectionState`; release of the client after rejection/timeout/disconnect |
| `ui::menu::MenuAction` | Now `Play`, `Multiplayer`, `Settings`, `Credits`, `Quit` (`ALL` has 5 buttons; `MULTIPLAYER` opens the screen) |
| `main.rs` | `mod multiplayer_screen`, `MultiplayerScreen` in `Menu`; `handle_multiplayer_key` (Tab/Down/Up focus, Enter activate, Backspace, letters/digits/`.`/`-` typing, auto-repeat ignored), `screen_text_char`; Escape backs out or closes; `multiplayer.service()` once per frame in `Menu`; `Multiplayer` opens with `player_name`/`port`/`last_ip`/`TEST_ROOM`; `Play` and `Game -> Menu` close it; `log_host_endpoint_once` logs only IP:port, never the token |
| Constants | `MP_MIN_PORT` 1024, `MP_NAME_MAX` 31, `MP_MAP_MAX` 64, `MP_ADDR_MAX` 64, `MP_PORT_MAX` 5, `MP_TOKEN_HEX_LEN` 32, `MP_INVITE_LEN` 6, `MP_LINE_MAX` 96; panel 540×500, row step 28, palette `MP_*` |
| Tests | 9 unit tests in `multiplayer_screen.rs` (navigation/validation, field filtering and backspace, token hex round trip, messages and rejection mapping, busy port, loopback host+client with 0 token in both `ConnectionLog`s, wrong token error, non-blocking `service`), updated `menu.rs` tests, `main.rs` `menu_keys_move_the_focus_and_activate_without_repeat` and `multiplayer_keys_type_into_the_focused_field` |
| Deviations / findings | `app/Cargo.toml` gains `openstrike-net` and `getrandom` (both listed in `05_REFERENCIA_LIBS.md`), `Cargo.lock` updated accordingly — outside §7 (recorded in the card Result); no mouse control on this screen (keyboard only, like `11`); no map selection validation beyond a non-empty path; the `last_ip`/`player_name` settings are read but not written back by this screen |

### 12a — 3D menu scene (implemented, repo `0.0.48`, 2026-12-16)

| Item | Real API / value |
|---|---|
| `ui::state::AppState` | `Menu` (default) / `Game`; `is_menu()`, `is_game()`, `apply(StateEvent) -> bool` (returns whether the state changed) |
| `ui::state::StateEvent` | `StartGame`, `ReturnToMenu`; `Menu + StartGame -> Game`, `Game + ReturnToMenu -> Menu`; unrelated or repeated events are ignored (`false`) |
| `ui::menu_scene::MenuScene` | `Copy` struct with `angle_deg: f32`; `new()`, `update(dt_seconds)` (clamps negative and non-finite steps to 0 and positive steps to `MENU_MAX_STEP_S`, wraps at 360°), `camera() -> Camera` (eye on the orbit looking at `MENU_ORBIT_CENTER`, yaw/pitch through `openstrike_core::math`) |
| Constants | `MENU_SCENE_PATH` `assets/maps/menu_scene.json`; `MENU_SCENE_DRAW_CALL_BUDGET` 10; `MENU_ORBIT_CENTER` (0, 40, 0); `MENU_ORBIT_RADIUS` 100; `MENU_ORBIT_HEIGHT` 96; `MENU_ORBIT_SPEED_DEG_PER_S` 6 (one turn per minute); `MENU_MAX_STEP_S` 0.25 |
| `assets/maps/menu_scene.json` | Light scene in the map format: 8 faces / 66 vertices / 8 textures (floor, four walls, box top/side, ramp), metadata valid for `map_validation`, fewer faces and vertices than the test room |
| `main.rs` | Starts in `Menu` loading only `menu_scene.json` into the renderer and no simulation; `Enter`/`Space` in `Menu` calls `load_simulation(TEST_ROOM)` (owns `Box<Map>`, `Broadphase`, `PhysPlayer`) and loads the game map; `Backspace` in `Game` drops the simulation and reloads the menu map; transitions reset input/look/clock/inventory/HUD and relative mouse; `Menu` runs no simulation ticks and advances the orbit with `clock.frame_ms() / 1_000.0`, drawing only `renderer.draw_frame(&menu.camera(), 0.0)`; `Game` keeps the 64 Hz accumulator, ticks, interpolated camera, HUD, settings and F3 telemetry/debug panel; ESC settings screen opens only in `Game` |
| Tests | 2 unit tests in `state.rs` (start in Menu and both transitions; unrelated events ignored); 2 in `menu_scene.rs` (orbit keeps looking at centre; clamps and wraps); `gl_smoke` menu block (loads and validates `menu_scene.json`, lighter than the test room, batches/draw calls inside the budget, 60 steady frames at 0 allocations, camera moves, non-clear pixels > 25 %, state machine both ways); `map_validation` includes `menu_scene.json` |
| Deviations / findings | `crates/openstrike/tests/gl_smoke.rs` and `crates/openstrike-core/tests/map_validation.rs` are outside §7 of the card but required by §11 / the embedded-map registry (recorded in the card Result); no buttons or text in the menu yet (`12b`); the debug panel and F3 telemetry stay `Game`-only |

### 11 — complete settings (implemented, repo `0.0.47`, 2026-12-16)

| Item | Real API / value |
|---|---|
| Constants | `SETTINGS_PATH` `config/settings.cfg`, `SETTINGS_VERSION` 1; `DEFAULT_WIDTH`/`DEFAULT_HEIGHT` 1280/720, `MIN_WIDTH`/`MAX_WIDTH` 640/3840, `MIN_HEIGHT`/`MAX_HEIGHT` 480/2160, `RESOLUTIONS` `[(800,600),(1024,768),(1280,720),(1366,768),(1600,900),(1920,1080)]`; `DEFAULT_MASTER_VOLUME`/`DEFAULT_EFFECTS_VOLUME` 100, `MAX_VOLUME` 100; `DEFAULT_SENSITIVITY` 0.15, `MIN_SENSITIVITY` 0.01, `MAX_SENSITIVITY` 1.0; `DEFAULT_CROSSHAIR_SIZE` 4, `MIN_CROSSHAIR_SIZE` 1, `MAX_CROSSHAIR_SIZE` 24, `DEFAULT_CROSSHAIR_COLOR` `[64,255,89]`; `DEFAULT_PORT` 27015, `MIN_PORT` 1024; `DEFAULT_FOV` 90, `MIN_FOV` 70, `MAX_FOV` 110, `DEFAULT_WEAPON_FOV` 54, `MIN_WEAPON_FOV` 54, `MAX_WEAPON_FOV` 68; `DEFAULT_PLAYER_NAME` `Player`, `PLAYER_NAME_MAX` 24, `LAST_IP_MAX` 64 |
| `settings::Key` | `Copy` wrapper of `FixedStr<12>`; `none`, `parse(&str) -> Option<Key>` (case-insensitive, stores the canonical spelling), `as_str`, `is_bound`; `KEY_NAMES: [&str; 50]` (A–Z, 0–9, Space, LCtrl, LShift, LAlt, Tab, Enter, Escape, Up, Down, Left, Right, F1–F3), the same strings on Windows and Linux |
| `settings::Action` | `Forward`, `Back`, `Left`, `Right`, `Jump`, `Crouch`, `Walk`, `SlotPrimary`, `SlotSecondary`, `SlotKnife`, `SlotGrenades`, `SlotC4`; `COUNT` 12, `ALL`, `index`, `label`, `config_key` (`key_forward` …), `default_key` (`W S A D Space LCtrl LShift 1 2 3 4 5`), `parse_config_key` |
| `settings::CrosshairStyle` | `Cross`, `Dot`, `Circle`; `ALL`, `label` (`cross`/`dot`/`circle`), `parse` |
| `settings::Settings` | `Copy` struct: `width`, `height`, `fullscreen`, `vsync`, `fov`, `weapon_fov`, `master_volume`, `effects_volume`, `sensitivity`, `invert_y`, `raw_input`, `keys: [Key; 12]`, `crosshair_size`, `crosshair_color: [u8; 3]`, `crosshair_style`, `player_name: FixedStr<24>`, `port`, `last_ip: FixedStr<64>`; `Default`, `key(Action)`, `normalize`, `validated`, `rebind(Action, Key)` (swaps a key already used by another action), `serialize(&mut String)`, `parse(&str)`, `parse_bytes(&[u8])`, `load(&Path)` (defaults on any error), `save(&Path, &Self)` (creates `config/`, writes `.tmp` and renames; returns `io::Result`) |
| File format | `key=value` lines, `#` comments and blank lines ignored, unknown keys ignored, `version=1` (any other version returns the defaults), non-UTF-8 returns the defaults; values outside their range are reset to defaults by `normalize`; no session token is stored |
| `ui::settings_screen::SettingsScreen` | `new`, `is_open`, `open`, `close`, `tab`, `set_tab`, `cycle_tab`, `move_selection`, `rebinding`, `begin_rebind`, `cancel_rebind`, `capture_key`, `adjust(&mut Settings, direction)` (resolution presets, toggles, ±1 fields of view, ±5 volume, ±0.05 sensitivity, ±1 size, colour palette, style cycle, ±1 port), `draw(&mut Renderer, &Settings) -> u32`; `SettingsTab` (`Video`, `Audio`, `Mouse`, `Keys`, `Crosshair`, `Network`), `SettingsLayout::new(width, height, rows, tab)`, `row_label`, `value_text`, `line`; constants `SETTINGS_PANEL_WIDTH` 420, `SETTINGS_ROW_HEIGHT` 22, `SETTINGS_TAB_WIDTH` 62, `SETTINGS_LINE_MAX` 64, `CROSSHAIR_COLORS` |
| `renderer::Renderer::resize` | `resize(width, height)` updates `size` used by the next frame's projection; no GL object is created or deleted |
| `main.rs` | Loads `Settings::load(SETTINGS_PATH)` at start-up, creates the window with `Window::with_size(settings.width, settings.height)`, applies the combined master × effects gain to `Channel::all()` (`apply_audio_volume`), uses `settings.sensitivity` and `invert_y` in `Look::apply_mouse`, maps SDL keys to `KEY_NAMES` (`key_name`/`bound_key`) and drives `InputState::set_key` through the bindings, toggles the screen with ESC (saves on close), handles Tab/Q/E/arrows/Enter while open, calls `renderer.resize` on `WindowEvent::SizeChanged`/`Resized`, saves at exit |
| Tests | `core/tests/settings.rs` (9: defaults, save/load round trip, missing file, corrupt file, arbitrary text, out-of-range correction, rebinding and swap, stable key names, no session token); 2 unit tests in `settings.rs`; 5 unit tests in `settings_screen.rs` (labels and values, layout at 1280×720 and 1024×768, open/close/tab cycle, adjust ranges, rebinding capture); `main.rs` tests for rebound keys and sensitivity/inversion; `fuzz_settings` target and 60 s `fuzz-smoke` step |
| Findings | `platform/window.rs` and `renderer/hud.rs` are outside §7: fullscreen, vsync, raw input, runtime window resize and the crosshair drawing are stored and shown but not applied; the player name and last IP have no text-entry widget; `SDL2_mixer` has no master bus, so master × effects is one gain on the effect channels |

### 10c — C4 bomb (implemented, repo `0.0.45`, 2026-12-16)

| Item | Real API / value |
|---|---|
| Constants of `06` | `BOMB_TIMER_S` 40, `PLANT_TIME_S` 3, `DEFUSE_TIME_S` 10, `DEFUSE_KIT_TIME_S` 5; in 64 Hz ticks `PLANT_TICKS` 192, `BOMB_TIMER_TICKS` 2 560, `DEFUSE_TICKS` 640, `DEFUSE_KIT_TICKS` 320; `DEFUSE_KEEPS_PROGRESS = false` (`D-42`, provisional under `PD-4`) |
| TUNING | `BOMB_RADIUS` 500 u and `BOMB_DAMAGE` 500 (`06` has no C4 row); recorded in `sistemas/06_RONDAS_ECONOMIA_C4.md` §11 |
| `game::bomb::Bomb` | `Copy` state machine `Carried` (T holds C4) → `Planted` → `Exploded`/`Defused`; `new()`, `reset()`, `state()`, `is_carried()`, `is_planted()`, `is_exploded()`, `is_defused()`, `ticks_left()`, `is_defusing()`, `position()`, `site()`, `plant_progress_ticks()`, `defuse_progress_ticks()`, `defuse_total_ticks()`, `progress_fraction()` (`0.0..=1.0`) |
| `BombInput` / `BombEvents` | `BombInput { team, alive, pos, holding_plant, holding_defuse, moving, has_kit }` from the host; `Bomb::tick(&Map, BombInput) -> BombEvents { planted, defused, exploded }`; `BombEvents::apply(RoundInput) -> RoundInput` feeds `10a` so the round ends with `BombExploded`/`BombDefused` |
| Validation and reset | `bomb_site_at(&Map, Vec3) -> Option<BombSite>` (`A`, `B`); `validate_plant(Team, alive, &Map, Vec3) -> Result<BombSite, BombError>` (`NotTerrorist`, `Dead`, `OutsideBombSite`); plant needs a still living T in A/B; defuse needs a still living CT (any distance supplied by the host), interrupted progress lost per `DEFUSE_KEEPS_PROGRESS`; `RoundReset for Bomb` resets to `Carried` at round start/end |
| Explosion | `Bomb::explosion_damage_to(Vec3, armour: u8) -> DamageResult` via `health::explosion_damage` (linear fall-off to `BOMB_RADIUS`, armour at `EXPLOSION_ARMOUR_RATIO`); zero before `Exploded`; the explosion wins over a defuse finishing on the same tick |
| HUD | `HudState` adds `bomb_defusing: bool` and `bomb_progress: f32`, plus `read_bomb(&mut self, &Bomb)` copying `bomb_active`, `bomb_ticks_left`, `bomb_defusing` and `bomb_progress`; `Default`/`stub()` keep them false/0.0 and `tick()` does not move them |
| Wiring | `pub mod bomb;` plus the re-exports in `core/src/game/mod.rs`, `HudState::read_bomb` in `core/src/hud_state.rs`. `main.rs` is outside §7, so the demo loop does not feed the bomb yet |
| Tests | `core/tests/bomb.rs` (11: `06` values, only T and sites A/B, 3 s plant with release/move/site interruption, explosion at 40 s, radius damage and armour, 10 s/5 s defuse with kit, released defuse resets, explosion beats defuse on the same tick, `Rounds` victory and reset, HUD fields, 0 allocations) |
| Not covered | C4 model/animation, defuse distance check, plant bonus wiring to `Economy`, network events (`13d-*`), `main.rs` wiring |

### 10b — economy and buying (implemented, repo `0.0.44`, 2026-12-16)

| Item | Real API / value |
|---|---|
| Constants of `06` | `START_MONEY` 800, `MAX_MONEY` 16 000, `WIN_BONUS` 3 250, `WEAPON_KILL_BONUS` 300, `KNIFE_KILL_BONUS` 1 500, `PLANT_BONUS` 300, `LOSS_BONUS` `[1 400, 1 900, 2 400, 2 900, 3 400]`, `MAX_LOSS_STREAK` 4; `loss_bonus(streak) -> u16` saturates at index 4 |
| `game::economy::Economy` | `Copy` state (balance, loss streak); `new()`, `money()`, `loss_streak()`, `next_loss_bonus()`, `add(i32) -> u16` (clamped to `0..=16 000`), `can_afford(price)`, `spend(price) -> bool`, `award_win()`, `award_loss()`, `award_kill(WeaponId)`, `award_plant()`, `reset()`, `write_hud(&mut HudState)` |
| `BuyCategory` | `Pistols`, `Smgs`, `Rifles`, `Shotguns`, `Lmgs`, `Equipment`; `label()`, `weapon_category() -> Option<WeaponCategory>`, `items(&mut [BuyItem; BUY_LIST_MAX]) -> usize` (`BUY_LIST_MAX` 11) |
| `BuyItem` / `Equipment` | `BuyItem::Weapon(WeaponId)` or `BuyItem::Equipment(Equipment)`; `price()` (weapons from `weapons::table::weapon_price`, never duplicated), `label()`, `category() -> Option<BuyCategory>` (knife and C4 `None`), `weapon_slot() -> Option<Slot>`; `Equipment` `Armour`, `ArmourHelmet`, `DefuseKit`, `HeGrenade`, `Flashbang`, `Smoke`, `Molotov`, `Incendiary`, `Decoy` |
| TUNING | Equipment prices of `10b` (no price in `06`): armour 650, armour + helmet 1 000, kit 400, HE 300, flashbang 200, smoke 300, molotov 400, incendiary 600, decoy 50; recorded in `sistemas/06_RONDAS_ECONOMIA_C4.md` §10 |
| `BuyConditions` / `BuyError` | `BuyConditions { buy_phase, in_buy_zone, slot_free }` filled by the host; `BuyError` `PhaseClosed`, `OutsideBuyZone`, `NoSlot`, `SlotOccupied`, `InsufficientFunds` (implements `Display` and `Error`) |
| Purchase API | `validate(&self, BuyItem, BuyConditions) -> Result<u16, BuyError>` (phase → zone → slot → money), `buy(&mut self, BuyItem, BuyConditions) -> Result<u16, BuyError>`, `buy_weapon(&mut self, &mut Inventory, WeaponId, BuyConditions) -> Result<u16, BuyError>` (spends the table price and equips through `8d`; a taken slot is refused) |
| Renderer | `app/src/renderer/buy_menu.rs`: `BuyMenu` (`new()`, `is_open()`, `open()`, `close()`, `toggle()`, `category()`, `set_category()`, `cycle_category()`, `selection()`, `move_selection()`, `draw(&mut Renderer, &Economy, BuyConditions) -> u32`, `draw_calls()`, `quads()`); `BuyMenuLayout::new(width, height, rows, category)`; pure `item_line` and `title_line` into `FixedStr` on the stack; one shape batch plus one text call per line, closed by default |
| Wiring | `pub mod economy;` plus the re-exports in `core/src/game/mod.rs`; `pub mod buy_menu;` added to `app/src/renderer/mod.rs` (one line outside §7 of the card, as in `7b`/`9b`). `main.rs` is outside §7, so the demo loop does not open the menu or feed the economy yet |
| Tests | `core/tests/economy.rs` (10: `06` values, clamp, bonuses, kills and plant, single price source, zone and phase through `Rounds::can_buy`, money and slot, the AWP purchase, the HUD balance, 1 000 turns at **0** allocations), 6 unit tests in `economy.rs` and 5 in `buy_menu.rs` |

### 10a — round phases and timer (implemented, repo `0.0.42`, 2026-12-16)

| Item | Real API / value |
|---|---|
| `game::rounds::RoundPhase` | `Freeze`, `Buy`, `Active`, `Post` (1 B, `Copy`/`Eq`, `Default` = `Freeze`); `hud_phase() -> HudPhase` (`Freeze`, `Buy`, `Live`, `Post`) |
| Timers of `06` | `FREEZE_TICKS` 448 (7 s), `BUY_TICKS` 1 280 (20 s, the first 20 s of the round), `ROUND_TIME_TICKS` 7 360 (1:55), `ACTIVE_TICKS` 6 080 (95 s), `ROUNDS_TO_WIN` 16, `SIDE_SWAP_ROUND` 16, `MAX_ROUNDS` 30 (all at 64 Hz) |
| TUNING | `POST_TICKS` 320 (5 s): `06` defines no duration for `POST`; recorded in `sistemas/06_RONDAS_ECONOMIA_C4.md` §9 |
| `RoundResult` | `CtEliminates`, `TEliminates`, `BombExploded`, `BombDefused`, `TimeExpired`; `winner() -> Team` (CT: elimination of T, defuse, time; T: elimination of CT, explosion) |
| `RoundInput` | `ct_alive: u8`, `t_alive: u8`, `bomb_exploded: bool`, `bomb_defused: bool`; `alive(ct, t)` helper; both teams empty in one tick goes to CT; an explosion wins over a defuse on the same tick |
| `RoundReset` / `NullReset` | `reset_players(&RoundStart)`, `clear_grenades()`, `clear_bomb()` (default no-ops); `RoundStart { round: u16, swapped: bool }`; `NullReset` is the documented no-op for hosts with no system yet |
| `Rounds` | `new()`, `start(&mut impl RoundReset)` (clean state for round 1 + `RoundStarted`), `tick(RoundInput, &mut impl RoundReset)`, `pop_event() -> Option<RoundEvent>`; getters `phase()`, `hud_phase()`, `phase_ticks_left()`, `round()`, `ct_score()`, `t_score()`, `swapped()`, `result()`, `is_match_over()`, `match_winner()`, `elapsed_ticks()`, `side_for(Team)`, `can_buy()`, `round_ticks_left()` |
| `RoundEvent` | `RoundEventKind` (`RoundStarted`, `PhaseChanged`, `RoundEnded`, `SideSwapped`, `MatchEnded`) plus `tick`, `round`, `phase`, `result`, `winner`, `ct_score`, `t_score`, `swapped`; fixed queue `EVENTS_MAX` 16, no allocation; the host sends it as the reliable round event of `13d-*` |
| Flow | `Freeze` 448 ticks → `Buy` 1 280 → `Active` 6 080 (timeout = `TimeExpired` → CT) → `Post` 320 → next round (side swap at round 16, `reset_players`); elimination is checked in `Buy` and `Active`; the match ends at 16 rounds or after round 30 (15-15 is a draw) |
| Wiring | `pub mod rounds;` plus the re-exports in `core/src/game/mod.rs`; no other file changes, so `main.rs` and the HUD (`7c-2`) do not draw the phase yet |
| Tests | `core/tests/rounds.rs` (10: phase durations and single transitions, the five results, score and 16-round match end, side swap on round 16, reset of HP/spawns/grenades/bomb through the host callback, event queue, full match at **0** allocations plus the helper units) and 3 unit tests in `rounds.rs` |
| Not covered | Economy and buying (`10b`, only `can_buy`), the C4 (`10c`, only `RoundInput` flags and `clear_bomb`), the timer HUD (`7c-2`), the reliable network event (`13d-*`), the round reset of weapons (`8d` is called by the host callback) |

### 9a — grenade flight (implemented, repo `0.0.40`, 2026-12-15)

| Item | Real API / value |
|---|---|
| `game::grenades::GrenadeKind` | `He`, `Flash`, `Smoke`, `Molotov`, `Incendiary`, `Decoy` (1 B, `Copy`/`Eq`); `ALL` (the order of `06`), `COUNT` 6, `name()`, `duration_seconds()` (0/3/18/7/7/15, the `duracion_s` column of `06`), `duration_ticks()` (× 64), `index()`, `from_index(usize) -> Option<Self>` |
| `GrenadeState` | `Flying`, `Resting`; `is_flying()`, `is_resting()` |
| `Grenade` | `position: Vec3`, `velocity: Vec3`, `kind`, `state`, `timer_ticks: u16` — `Copy`; `new(kind, origin, velocity)` (a non-finite origin or velocity becomes zero), getters `position()`, `velocity()`, `kind()`, `state()`, `timer_ticks()`, `effect_over()` |
| `Grenade::tick(&Broadphase)` | One tick at 64 Hz (`TICK_DT`, never a frame delta): `vel.y -= SV_GRAVITY · 0.5 · dt`, then the segment of the tick is swept with `collision::closest_hit`. On a hit the position does **not** move (the pattern of `06`), the velocity is reflected on the face normal and scaled by 0.45; a walkable hit (`normal.y >= WALKABLE_NORMAL_Y_MIN`) that leaves less than `REST_SPEED` sets `Resting` and zero velocity |
| `Grenades` | `slots: [Option<Grenade>; 16]`, `live: u8`, `thrown: u32`, `rejected: u32` — `Copy`; `new()`, `throw(kind, origin, velocity) -> Option<usize>` (**rejects** the 17th and a non-finite origin, never recycles), `throw_from_camera(kind, eye, aim)`, `tick(&Broadphase)`, `remove(usize)`, `clear()`, `get(usize) -> Option<Grenade>`, `count()`, `is_full()`, `is_free(usize)`, `thrown_count()`, `rejected_count()` |
| Helpers | `unit_aim(Vec3) -> Vec3` (a zero/`NaN` aim is straight down), `throw_velocity(aim, speed) -> Vec3` (a negative or non-finite speed is 0) |
| Constants | `GRENADE_SLOTS` 16, `GRAVITY_SCALE` 0.5 and `BOUNCE_COEFFICIENT` 0.45 (both of `06`), `REST_SPEED` 30 u/s, `THROW_SPEED` 750 u/s and `THROW_FORWARD_OFFSET` 16 u (TUNING) |
| TUNING | `REST_SPEED`, `THROW_SPEED` and `THROW_FORWARD_OFFSET`: `06` has no rest threshold and no throw speed; recorded in `sistemas/05_ARMAS_GRANADAS.md` §8. No value of `06` changes |
| Wiring | `pub mod grenades;` and the re-exports in `core/src/game/mod.rs`; no other file changes, so `main.rs` has no throw key yet |
| Tests | `core/tests/grenades_physics.rs` (10: the half-gravity parabola tick by tick, the 0.45 ratio of every bounce, the rest state that stays, a 6 000 u/s fall that does not cross the floor, a 6 000 u/s throw that does not cross a wall, a throw inside a closed box, the 16-slot cap with the recycled slot, the six kinds with one trajectory, the `H-19` hash of 512 ticks, 16 grenades × 1 000 ticks at **0** allocations) and 8 unit tests in `grenades.rs` |
| Not covered | Effects, damage, smoke, flash, fire and sound (`9b`); the C4 (`10c`); the grenade slot of the inventory (`8d`); the fuse (see the card Result: `06` has no fuse row); network prediction (`13c-*`); models and animations |

### 9b — grenade effects (implemented, repo `0.0.41`, 2026-12-15)

| Item | Real API / value |
|---|---|
| Constants of `06` | `HE_RADIUS` 350, `HE_MAX_DAMAGE` 98, `FLASH_RADIUS` 500, `FLASH_DURATION_TICKS` 192 (3 s), `SMOKE_RADIUS` 144, `SMOKE_DURATION_TICKS` 1 152 (18 s), `FIRE_RADIUS` 120, `FIRE_MAX_DAMAGE` 40, `FIRE_DURATION_TICKS` 448 (7 s), `DECOY_DURATION_TICKS` 960 (15 s); `TICKS_PER_SECOND` 64 |
| TUNING | `FIRE_DAMAGE_INTERVAL_TICKS` 64 (one pulse per second), `DECOY_RADIUS` 1 024 u, `DECOY_SOUND_INTERVAL_TICKS` 16 (4 Hz): `06` has no fire rate and gives the decoy `radio_dano` 0; recorded in `sistemas/05_ARMAS_GRANADAS.md` §8 |
| Pure helpers | `he_damage(origin, target, armour) -> DamageResult` (linear fall-off and armour through `8e::explosion_damage`), `fire_damage(origin, target, armour)`, `flash_strength(origin, viewer_pos, view_dir) -> f32` (facing cosine × `1 - d / FLASH_RADIUS`, 0 behind or past the radius, `NaN`/infinite safe), `flash_ticks(strength) -> u16` (bounded to `FLASH_DURATION_TICKS`) |
| Timed types | `Smoke` (`origin`, `ticks_left`, `radius()`, `fraction()`, `tick()`, `blocks_segment(from, to)`), `Fire` (`origin`, `ticks_left`, `pulsing()`, `fraction()`, `tick()`, `damage_to(target, armour)`), `Decoy` (`origin`, `ticks_left`, `pulsing()`, `fraction()`, `tick()`, `audible_at(listener)`) — each `Copy` with `new(origin)` |
| `Blindness` | `viewer: u8`, `ticks_left`, `peak_ticks`, `peak_alpha` — `Copy`; `new(viewer, strength) -> Option<Self>` (`None` when strength is 0), `viewer()`, `ticks_left()`, `is_active()`, `alpha()` (linear fade to 0), `tick() -> bool` |
| `GrenadeEffects` | Fixed arrays `[Option<Smoke>; 16]`, `[Option<Fire>; 16]`, `[Option<Decoy>; 16]`, `[Option<Blindness>; 16]` plus `rejected: u32` — `Copy`; `new()`, `clear()`, `add_smoke`/`add_fire`/`add_decoy(origin) -> Option<usize>`, `activate(kind, origin) -> Option<usize>` (timed kinds only; HE/flash return `None`), `flash(origin, viewer, viewer_pos, view_dir) -> f32` (keeps the stronger blindness of the same viewer), `tick()`, getters `smoke(i)`, `fire(i)`, `decoy(i)`, `blind_at(i)`, `blindness(viewer)`, `blindness_alpha(viewer)`, counts `smoke_count`/`fire_count`/`decoy_count`/`blind_count`, `blocks_vision(from, to)` (sphere test on every smoke), `decoy_distracts(listener)`, `decoy_pulse(listener) -> Option<Vec3>`, `rejected_count()` |
| Renderer | `app/src/renderer/effects.rs`: `Effects::draw(&mut Renderer, &Camera, &GrenadeEffects, blindness) -> u32` draws one translucent square per active smoke/fire/decoy (projected with `project_point(camera, world, width, height) -> Option<(x, y, depth)>` and `pixel_radius(...)`) plus the full-screen white blindness overlay, all in **one** `Draw2d` batch; colours `SMOKE_COLOR`, `FIRE_COLOR`, `DECOY_COLOR`, `BLIND_COLOR`; `DECOY_MARKER_RADIUS` 16 u and `MIN_EFFECT_RADIUS` 2 px |
| Wiring | `pub mod grenade_effects;` plus the re-exports in `core/src/game/mod.rs`; `pub mod effects;` added to `app/src/renderer/mod.rs` (one line outside §7 of the card, as in `7b`/`7c-1`, recorded in the card Result). `main.rs` is outside §7, so the loop does not feed the table or draw the layer yet |
| Tests | `core/tests/grenade_effects.rs` (7: HE fall-off and kill, flash angle/distance/recovery, smoke 18 s and vision block, fire 7 s and 7 pulses with a kill, decoy 15 s and distraction, fixed table caps and rejection counters, 1 000 ticks at **0** allocations), 3 unit tests in `grenade_effects.rs` and 3 in `renderer/effects.rs` (projection centre, behind/`NaN`, distance scaling) |
| Not covered | Wiring in `main.rs`, a fuse (see `9a`), damage application to a player list and the host loop that carries it (`13d`), line-of-sight occlusion against the map, audio playback (`17`), particle or 3D shaders, `gl_smoke` block (the test file is outside §7) |

### M-9 — the 64 Hz loop, the input and the log file (implemented, repo `0.0.13`, 2026-12-06)

| Item | Real API / value |
|---|---|
| `main.rs` constants | `TEST_ROOM` `assets/maps/sala_prueba.json`, `TICK_MS 15.625` (f64, `1000 / 64`), `MAX_FRAME_MS 250`, `SENSITIVITY 0.15`, `PITCH_MAX 89`, `MIN_WISH_LENGTH 0.001`, `SELFTEST_TICKS 640` (`10 · TICK_RATE`) |
| `banner()` | `OpenStrike <VERSION> (commit <sha>, toolchain <pin>, core <version>)`; `VERSION` is `env!("CARGO_PKG_VERSION")` (kept equal to `VERSION` by the `version-check` job), the commit and the toolchain come from `option_env!("OPENSTRIKE_GIT_COMMIT"/"OPENSTRIKE_TOOLCHAIN")` set in `ci.yml`, with `unknown` as the fallback of a local build |
| `--version` | Prints the banner and returns **before** SDL (the `M-2` Wine gate runs it without a display) |
| `--bench` | `M-9b` (`D-48`): 10,000 ticks and 3,840 frames of the accumulator on the test room with 1 px of mouse per tick and 500 untimed warm-up ticks; prints `us/tick`, `us/frame` and `ms/frame` from the real `Simulation`, `Look`, `InputState`, `Accumulator` and `Camera`; no SDL and no GL, so it is the CPU half of `H-13` |
| `--selftest` | 640 ticks of the real loop with no SDL and no GL: walks with `W`, presses SPACE at tick 64 and releases it at 320, requires **exactly one** jump, requires the player to have moved and the position to be finite, prints `ticks`, `ms`, `us/tick` and the final position, then `ok`. Run by the `wine-smoke` job; it is the H-13 instrument |
| `run()` | Init order of `main.c`: `sdl2::init` (audio handle) → `Window::new` → `load_gl` → `Renderer::new` → `Map::load` → `Broadphase::build` → `load_map` → `Audio::new` (+ the test WAV, `F-36` makes it a warning) → `Simulation::new` (spawn CT 0 + `resolve_penetration`, `F-32`) → event pump → relative mouse. Shutdown is the reverse declaration order (audio → renderer/textures → context/window) |
| `Accumulator` | `milliseconds: f64`; `advance(frame_ms) -> u32` clamps every frame to `0..=250` ms, treats a non-finite frame as 0, and subtracts whole ticks in a loop (a 60 s pause owes 16 ticks, not 3,840); `alpha()` is the leftover fraction handed to `Renderer::draw_frame` (reserved by `F-22`/`14b-1`) |
| `Clock` | `Instant`-based replacement of `SDL_GetTicks64`; `advance()` returns the ticks due and `alpha()` the fraction |
| `InputState` | Event-driven (no `SDL_GetKeyboardState`): `KeyDown`/`KeyUp` set `W/A/S/D`, `LCtrl`, `LShift`; `MouseMotion` accumulates `mouse_dx/dy`; `WindowEvent::FocusLost` releases every key. SPACE sets `jump_edge` only on the rising edge (`pressed && !jump_held`), so an X11 auto-repeat is not a press |
| Jump edge | `Simulation::tick` builds `PhysInput { wish_dir, jump: jump_edge, jump_held, crouch, walk }`, runs `PhysPlayer::tick` and then calls `InputState::clear_jump_edge`; the second tick of a frame therefore cannot jump — the bhop nerf of `3-b` |
| `Look` | `yaw`, `pitch` in degrees; `apply_mouse` adds `dx · 0.15`, subtracts `dy · 0.15`, clamps the pitch to ±89 and consumes the delta **per tick** (the C `update`); `wish` builds `{sin, 0, −cos}` / `{cos, 0, sin}` through `core::math` (`libm`) and normalises with `MIN_WISH_LENGTH` |
| `Simulation` | `map`, `broadphase`, `player`; `new` starts `on_ground = true` (as `init`) and then probes the floor through `resolve_penetration`; `eye()` is `pos.y + view_height()`; `tick` is the only place that calls `PhysPlayer::tick` |
| `platform::file_log` | `init() -> bool` opens `openstrike.log` in `executable_directory()` with `File::create` (truncation = the rotation), installs the single `Log` (level `Info`, `Mutex<Option<File>>`, a poisoned lock drops the record), sets the max level; `install_panic_hook()` writes `crash.txt` (version, thread, location, message, `RUST_BACKTRACE` note) and then calls the previous hook; `executable_directory()` falls back to `.` |
| Windows release | `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`: no console (finding A.7); the log file and `crash.txt` are the only evidence |
| `ci.yml` | Workflow env `OPENSTRIKE_GIT_COMMIT`/`OPENSTRIKE_TOOLCHAIN` and the `wine-smoke` step `wine64 openstrike.exe --selftest` |
| Tests | 9 unit tests in `main.rs` (accumulator: 15.625 ms → 1 tick, 31.25 ms → 2, 60 s → 16, negative/NaN → 0; SPACE edge only on the press; second tick of a frame does not jump; mouse delta applied and consumed; pitch clamp; yaw convention; zero wish; focus loss) and 2 in `file_log.rs` |
| CI | run `47646361853` on `3d42a21`: all jobs green (fmt, clippy, tests on Linux and Windows, Miri, deny, fuzz smoke, gl-smoke, version-check, legacy C, win7-build, wine-smoke). The first run of the port, `47645528062`, failed only `clippy`: `Box::new` of the panic hook (`clippy.toml` bans it for the loop; the hook is start-up only, scoped `#[allow]`), `trivially_copy_pass_by_ref` on the 8-byte `Look` and `while_float` on the accumulator. Wine evidence: `OpenStrike 0.0.13 (commit 3d42a21e…, toolchain nightly-2026-10-14, core 0.0.13)` and `--selftest: 640 ticks at 64 Hz in 0.658 ms (1.029 us/tick), 1 jump(s)` |
| `legacy-c/tests/bench.c` + `h13_bench` | `M-9b` (`D-48`): the C half of `H-13`. Repeats the per-tick body of `main.c` (`update`: yaw/pitch with the ±89 clamp, wish with `sinf`/`cosf`, `phys_tick`, jump-edge consumption, camera eye height) inside the 64 Hz accumulator, 10,000 ticks and 3,840 frames, printing `us/tick` and `us/frame`. Built `-O2` with `SV_STEPSIZE=18`; the frozen `legacy-c/src/**` sources are compiled, never edited. `Map` lives in static storage because it is larger than the default thread stack |
| H-13 result | `08_HIPOTESIS_PRUEBAS.md` §2, "H-13 — C vs Rust loop measurement" (2026-12-07, i3-330M): median 2.698 µs/tick Rust vs 6.549 µs/tick C and 2.641 µs/frame vs 6.487 µs/frame, **0.41×** on both, threshold 1.10×. Same final position and yaw on both binaries |
| Not in scope | `F1` physics-log toggle (the Rust log is a buffered no-op, `D-40`), HUD, menus, interpolation time (`14b-1`). The H-13 measurement lives in the separate task `M-9b` (`D-48`), not in `M-9` |

### I-1 — the quality gates (implemented, repo `0.0.14`, 2026-12-06)

| Item | Real value |
|---|---|
| CI job `asan` | `RUSTFLAGS=-Zsanitizer=address`, `-Zbuild-std`, `--target x86_64-unknown-linux-gnu`, `cargo test -p openstrike --features gl-smoke` under `xvfb-run` + Mesa; `ASAN_OPTIONS=detect_leaks=1:halt_on_error=1:detect_odr_violation=0`; `LSAN_OPTIONS` is set on the step (a job-level `env` cannot read `runner.temp`) and points at `$RUNNER_TEMP/lsan.supp`, written by the job with **system-library entries only** (`libGL`, `libgallium`, `libLLVM`, `libdrm`, `libX11`, `libxcb`, `libxshmfence`, `libSDL2`, `libasound`, `libdbus`, `libpulse`) |
| CI job `no-alloc` | `cargo test -p openstrike-core --release --test no_alloc` — the release profile, the one the game ships |
| CI job `miri` | `cargo miri test -p openstrike-core --lib --tests`: the unit tests of every module plus the integration tests; the long sweeps stay cut down under `cfg(miri)` (`tests/collision.rs`) |
| `summary` gate | `asan` and `no-alloc` are in the `needs` list and in the failure chain, like the other required jobs |
| `app/tests/gl_asan.rs` | The GL wrappers under ASan: vertex buffer (create + re-upload), 4×4 texture plus the size check that rejects a short buffer, both shader sources and their 1 KiB info logs, the `-1` guards of `set_matrix`/`set_int`, one `draw_arrays`, `read_rgba_pixels` of the whole viewport, `swap`/`event_pump`, and `LiveObjects` back to its starting value. Gated by the `gl-smoke` feature and `target_os = "linux"`, like `gl_smoke.rs` |
| `.github/workflows/fuzz.yml` | Mondays 03:00 UTC and `workflow_dispatch`; job `targets` reads `fuzz/fuzz_targets/*.rs` into the matrix, so a new target needs no workflow edit; 600 s and `rss_limit_mb=2048` per target; the crashing input is uploaded as `fuzz-crash-<target>` (30 days) |
| `scripts/new_fuzz_target.sh` | `fuzz_<name>` → GPLv3 header, `fuzz_targets/<name>.rs`, the `[[bin]]` of `fuzz/Cargo.toml`, `corpus/<name>/`; prints the three manual steps |
| `docs/QUALITY.md` | One row per gate, the local command of each, the suppression policy, the per-task fuzz rule, and why the core is not under ASan |
| Proof (throw-away branch `i1-proof`, never merged) | Hidden `Vec::push` in `PhysPlayer::tick`: `no-alloc` fails with *10 000 heap allocation(s)* (run `47653337329`). One byte written past a stack buffer in `gl_asan`: ASan reports `stack-buffer-overflow` in the same run. Panic on any JSON object in `fuzz_map_load`: `fuzz.yml` reports `libFuzzer: deadly signal` and writes `crash-102580ad…` (run `47653340715`) |
| Not covered | Windows sanitizers (out of scope), the `sdl2`/`SDL2_mixer` internals (only reached through the audio tests), and the frame path of `Renderer::draw_frame`, which the allocation check of `gl-smoke` covers instead |

---

# PART A — Legacy C code (frozen reference, commit `020517a`)

> The C code is moved to `legacy-c/` by `M-0` and is only read, never extended.
> The Rust port must reproduce its **behaviour**, not its structure. Where this
> part says "Rust note", that is the instruction for the port.

## A.1 Real structure of the repository (audited — after M-0, C code frozen in `legacy-c/`)

```text
Openstrike/                          (repo root)
├── .github/workflows/
│   ├── ci.yml                       ← Rust pipeline (M-1/M-2) — not yet created
│   └── legacy-c.yml                 ← Frozen C pipeline (moved from build.yml by M-0)
├── assets/                          ← Shared by C and Rust (maps, shaders, textures, sounds)
│   ├── maps/sala_prueba.json        ← 512×512×192 room, 19 faces (all "checker" texture)
│   ├── shaders/world.vert/.frag     ← GLSL 1.20: diffuse × vertex-baked lightmap
│   ├── textures/                    ← 9 PNGs (box_side, box_top, ceiling, floor, ramp, wall_*)
│   └── sounds/                      ← test WAV
├── cmake/                           ← (empty at root; moved to legacy-c/cmake/)
├── csrc/                            ← (empty at root; moved to legacy-c/csrc/)
├── deps/windows/                    ← Vendored SDL2/SDL2_mixer (DO NOT TOUCH)
├── docs/                            ← Guide copy recommended in docs/guide/
├── legacy-c/                        ← FROZEN C baseline (moved by M-0; read-only)
│   ├── .github/workflows/legacy-c.yml
│   ├── src/                         ← All C sources (audio, main, map, physics, renderer)
│   ├── tests/physics_test.c         ← Headless physics regression
│   ├── tests/golden_dump.c          ← Golden trace generator (added by M-0)
│   ├── csrc/stb_image.h/.c
│   ├── cmake/mingw-w64.cmake
│   ├── CMakeLists.txt               ← Targets: openstrike, physics_test, golden_dump
│   └── README.md                    ← "Frozen reference — read, never extend"
├── golden/                          ← Golden traces (generated by CI, gitignored except MANIFEST.md)
│   ├── MANIFEST.md                  ← One line per trace file (committed)
│   ├── math.json, map_sala_prueba.json, astar.json, collision.json
│   ├── physics_step18/*.json        ← SV_STEPSIZE=18 traces
│   └── physics_step32/*.json        ← SV_STEPSIZE=32 traces
├── scripts/check_version.sh         ← Version consistency check (VER-01)
├── scripts/download_build.sh        ← Versioned build download (VER-01)
├── VERSION                          ← 0.0.2 (after M-0)
├── GUIDE_VERSION                    ← 3.1.0
├── CHANGELOG.md                     ← Repo changelog
└── .gitignore                       ← Excludes golden/, build-*, etc.
```

**Note:** The C sources previously at `src/`, `tests/`, `csrc/`, `cmake/`, `CMakeLists.txt` are now in `legacy-c/`. The root-level `src/`, `tests/`, `csrc/`, `cmake/` directories no longer exist.

Compiled sources: `file(GLOB_RECURSE src/*.c)` + `csrc/stb_image.c`.
~4,270 lines in `src/` and `tests/`.

## A.2 `src/types.h` and `src/renderer/math.h`

- `types.h`: `u8..u64, i8..i64, f32, f64`. **Rust note:** use the primitive
  types directly (`u8`, `f32`, …).
- `math.h` (all `static inline`): `Vec3` (`add, sub, scale, dot, cross, norm,
  len`), column-major `Mat4` (`identity, mul, perspective` right-handed with
  −Z forward, `look_at`, `fps_view(pos, yaw_deg, pitch_deg)`).
- `vec3_norm` does not check for zero. **Rust note:** the port returns
  `Vec3::ZERO` for a zero vector (documented, tested), never NaN.
- **Angle convention (critical, same across the project):** yaw=0, pitch=0
  looks at **−Z**; yaw+ turns right; pitch+ looks up. Forward is
  `{ sin(yaw), 0, −cos(yaw) }`.

## A.3 Renderer (`gl.*`, `renderer.*`, `textures.*`)

- `gl.c`: 26 GL function pointers loaded after `SDL_GL_CreateContext`
  (GenBuffers … ActiveTexture). **Rust note:** the `gl` crate (generated
  bindings for GL 2.1 + required extensions) replaces the manual loader;
  `gl::load_with(|s| video.gl_get_proc_address(s))` is called once, after the
  context exists.
- `renderer_init()` → GL + shaders (no VBO/textures); `renderer_cargar_mapa()`
  → uploads `map->vertices` directly (the `MapVertex` layout is the VBO
  layout) + batches per material; `renderer_draw_frame(alpha)` →
  clear → fps_view → uniforms → one `glDrawArrays` per material batch.
  `alpha` is ignored today (finding F-22).
- **Projection follows the drawable size** (since `11`): `perspective_4_3(fov, w/h, 4, 4096)`
  is built every frame from the drawable size and the player's `fov` (degrees across 4:3,
  default 90; since repo `0.0.75`).
- Material batches: up to 64 materials, batches built by walking
  `MapFace.textura`. Draw calls = number of materials used (target ≤ 10 for the
  test room; hard budget 150).
- `textures.c`: fallback checkerboard 64×64 at index 0; loads
  `assets/textures/<name>.{png,tga,bmp,jpg}` with `stb_image`, RGBA, vertical
  flip, `GL_NEAREST`, wrap `REPEAT`; > 512×512 or missing → warning + fallback.
  **Rust note:** PNG only (`image` crate with only the `png` feature), same
  behaviour; the decoded pixel buffer is freed right after upload.
- Shaders (GLSL 1.20, `attribute/varying`, `texture2D`, `gl_FragColor`):
  vertex `a_position, a_texcoord, a_lightcolor`, uniforms `u_view, u_proj`,
  world space (no `u_model`); fragment `texture2D(u_diffuse, uv).rgb *
  v_lightcolor`. No normal maps / TBN in v1.
- No VAOs: enable/bind/draw/disable each frame (correct in GL 2.1).

## A.4 Audio (`audio.*`) — task 6a

- `audio_init()`: `Mix_OpenAudio(44100, MIX_DEFAULT_FORMAT, 2, 2048)` +
  `Mix_AllocateChannels(32)`. `audio_cargar_wav`, `audio_reproducir`
  (`Mix_PlayChannel(-1, …)`), `audio_liberar_chunk`, `audio_shutdown`.
- **BUG F-25:** `main.c` treats a failed `audio_init()` as fatal and exits.
  The 6a text promised graceful degradation only for a missing WAV. **Rust
  port (`M-8`):** audio initialisation failure must never abort the game; all
  audio calls become no-ops when no device is open.
- CI: `libsdl2-mixer-dev` on Linux; on Windows SDL2_mixer 2.8.0 + `libxmp.dll`
  are downloaded (unpinned, no checksum: F-27).

## A.5 Physics (`pmove.*`, `collision.*`, `broadphase.*`, `phys_log.*`)

### Constants (pmove.h / collision.h) — protected values live in `06`
```text
SV_GRAVITY 800  SV_MAXVELOCITY 3500  SV_FRICTION 5.5  SV_STOPSPEED 80
SV_ACCELERATE 5.5  SV_AIRACCELERATE 12  AIR_WISH_SPEED 30  BHOP_MAX_SPEED 320
BHOP_GRACE_TICKS 6  SV_STEPSIZE 18 (06) / 32 (origin/main, PD-1 open)
SPEED_RUN 250  SPEED_WALK 130  SPEED_DUCK 85  JUMP_IMPULSE 301.993012
VIEW_HEIGHT_STAND 64  VIEW_HEIGHT_DUCK 28
JUMP_CUT_VEL 120  COYOTE_TICKS 2  JUMP_BUFFER_TICKS 3
CROUCH_TRANSITION_TICKS 8  CROUCH_HEIGHT_STAND 72  CROUCH_HEIGHT_DUCK 36
```
**Note:** `SV_STEPSIZE` is defined in `legacy-c/src/physics/collision.h` with an
`#ifndef` guard, overridable at compile time (`-DSV_STEPSIZE=18.0f` or `32.0f`).
Golden traces were generated for both values by `M-0`.

### API
`phys_player_init(p, spawn)` · `phys_tick(p, input, map, dt)` (exactly 64 Hz) ·
`phys_view_height(p)`.
`PhysInput { wish_dir, saltar (edge), saltar_held, agacharse, caminar }` ·
`PhysPlayer { pos, vel, en_suelo, agachado, caminando, ticks_en_suelo (u8),
coyote_ticks (u8), jump_buffer_ticks (u8), crouch_height, crouch_target,
crouch_transition }`.

### Order of `phys_tick` at commit `020517a` (verified by reading the file)
1. `en_suelo_antes = p.en_suelo`; `caminando = input.caminar`.
2. **Crouch update** (5c): transition over 8 ticks between heights 72 ↔ 36,
   with a **ceiling check** before standing up (stay crouched if blocked).
3. **Jump buffer:** `saltar && !en_suelo` → `jump_buffer = 3`; else decrement.
4. **Jump cut:** `!saltar_held && vel.y > JUMP_CUT_VEL` → `vel.y = 120`.
5. `puede_saltar = en_suelo || coyote > 0`; `debe_saltar = saltar || buffer > 0`.
6. If `debe_saltar && puede_saltar`: `vel.y = JUMP_IMPULSE`, leave ground,
   clear buffer, immediate air-accel with `AIR_WISH_SPEED`, cap XZ 320.
   Else if on ground: friction **only if `ticks_en_suelo > BHOP_GRACE_TICKS`**;
   accelerate with 250/130/85 by state. Else (air): gravity (clamp −3500) +
   air strafing (`SV_AIRACCELERATE`, wish speed clamped to 30) + cap XZ 320.
7. Integrate `pos += vel * dt`.
8. **Wall block** (`collision_bloquear_pared`, with crouch height).
9. **Step-up only if a wall blocked this tick** (so it does not trigger when
   walking near an edge). `origin/main` additionally skips step-up on the jump
   tick (`b8202dc`).
10. **Floor detection** with crouch height; snap distance 0.5 u on flat floor,
    `SV_STEPSIZE` on a ramp (`normal.y < 0.95`); landing needs
    `pos.y <= floor.y + snap && vel.y <= 0`; **jump buffer on landing** jumps in
    the same tick.
11. **Coyote:** reset on ground; set to 2 when leaving ground without a jump;
    else decrement.
12. `ticks_en_suelo` ++ (cap 255) on ground, 0 in the air.

> The previous map described step-up as unconditional and without crouch; that
> description was out of date. Also: ramp handling projects `wish_dir` and
> velocity onto the ramp plane, **removes tangential gravity** on ground, and
> applies friction when standing still on a ramp (5b).

**Skilled bhop (3-b):** `saltar` is an *edge* produced by `main.c` (holding
SPACE does not auto-jump). Air strafing gains speed only if the projection of
velocity on `wish_dir` is < 30 u/s (`sv_air_max_wishspeed` style). Landing
opens a 6-tick (~94 ms) frictionless window. XZ cap 320 every air tick.

### Collision (`collision.*`) — normative design (do not re-invent)
- `FloorHit { hit, y, normal }`; floor ray `(0,−1,0)` from `(x, y+36, z)`;
  accepts only triangles with `normal.y > 0`; nearest hit with `t <= 108`
  (`SUELO_MAX_DIST 72 + RAY_ORIG_OFFSET 36`). The filter lives in the **call**,
  not in `ray_triangle`.
- `ray_triangle` is Möller–Trumbore without orientation filter, returning `t`
  and an optional normalised normal. Reused by the bullet raycast (`8b-1`).
- `bloquear_pared` (final design `0fe3a16`): for every triangle with
  `|n.y| < 0.3`, cast a ray from `(x, y+36, z)` along **−n** → `t` is the real
  perpendicular distance; if `t < 16` and `dot(vel, n) < 0`, push the position
  by `n * (16 − t)` and slide `vel −= n * dot(vel, n)`. Each wall is corrected
  separately → correct corners. **Failure history, do not repeat:** (a) a ray
  along the velocity direction with a `t < advance + radius` band leaked
  through near-parallel walls; (b) clamped trimming leaked head-on at ~0.34
  u/tick. The perpendicular design has neither problem.
- `intentar_step_up`: only if `en_suelo_antes` and a non-zero `wish_dir`; ray
  down from `pos + wish_dir*20 + (0, STEP, 0)`; if the floor delta is between
  0.5 and `SV_STEPSIZE` → `pos.y = floor`, `vel.y = 0`.
- `SV_STEPSIZE` is overridable at compile time (`#ifndef SV_STEPSIZE` guard in
  `collision.h`); golden traces generated for both 18.0f and 32.0f by `M-0`.
- `collision_*` take the crouch height (72/36) to size the player box.
- Tolerates a null/empty map. No malloc. **O(all map triangles) per query,
  with 3 rays per wall triangle.**
- **FINDING F-24:** `broadphase.c/h` (a spatial grid, 292 + 92 lines) exists
  and is compiled by the CI test, but **nothing in the game calls it**, and it
  is hard-coded to a 512×512×192 world with `u16` indices. It cannot serve
  Inferno-sized maps as it is. **Rust port (`M-5`):** make it generic over the
  map bounds (computed at load), integrate it into collision queries, and test
  equivalence against the brute-force path.

### Physics log (`phys_log.*`)
- **FINDING F-26:** it opens `physics_log.txt` in the working directory on every
  run (level EVENTS) and, with F1, writes per tick → file I/O inside the
  simulation. **Rust port:** behind the cargo feature `phys-log` (off in
  release), buffered, never in the tick of a release build (`D-40`).

### Physics test (`legacy-c/tests/physics_test.c`)
- 11 cases (10 wall cases + ramp) at the audited commit, plus the later
  step-size cases on `origin/main`. It detects limit crossing; it does **not**
  check the final distance to the wall radius. The ramp case ends back on the
  floor after walking past the ramp.
- **FINDING F-21:** `PhysInput.saltar_held` was not initialised in the test
  (assigned to `I-1`; fixed by Rust's mandatory initialisation).
- **FINDING F-30:** the low-ceiling crouch case (5c) is reported as SKIPPED;
  `5c` was marked ✅ without that criterion being executed. **Rust port
  (`M-6`) must execute it.**

### Golden trace generator (`legacy-c/tests/golden_dump.c`) — added by `M-0`
- Produces JSON traces with `%.9g` float formatting (round-trip exact `f32`),
  built with `-O0`, no `-ffast-math`.
- Outputs: `math.json`, `map_sala_prueba.json`, `astar.json`, `collision.json`,
  `physics_step18/*.json`, `physics_step32/*.json`.
- 15 physics cases × 2 step sizes (256–512 ticks each at 64 Hz).
- CI job `golden-check` regenerates traces twice and verifies byte-identity.
- `golden/MANIFEST.md` documents every file, input script, step size, build flags.

## A.6 Maps (`map.h`, `map_load.c`, `map_zones.*`, `waypoints.*`)

- Limits: `MAP_MAX_VERTICES 65536 · MAP_MAX_FACES 4096 · MAP_MAX_TEX_NAME 64 ·
  MAP_FORMAT_VERSION 1 · MAP_MAX_SPAWNS_CT/T 10`.
- `MapVertex { pos[3], uv[2], light[3] }` = **32 bytes exactly** = VBO layout.
  `MapFace { vertex_start, vertex_count (multiple of 3), textura[64] }`.
  `Map` ≈ 2.3 MB. **Rust note:** `Box<Map>` allocated once at load, never on
  the stack; the app keeps the vertex data as `#[repr(C)]` plain-old-data for
  the VBO upload.
- **Winding is CCW seen from the inside** (critical: floor collision ignores
  `normal.y <= 0`).
- JSON keys: `nombre · version · faces · spawns_ct · spawns_t · bomb_site_a ·
  bomb_site_b · buy_zone_ct · buy_zone_t · waypoints`; **unknown keys are
  skipped** (forward compatibility). `light` is guaranteed even if it comes
  later in the file (default white). The C version had a hand-written parser;
  **Rust port uses `serde_json` with `#[serde(default)]` and ignores unknown
  keys**; hard limits are checked after parsing and violating them is an
  error (never a silent truncation).
- Zones (`map_zones`): O(1) AABB tests (inclusive borders), bomb sites A/B, buy
  zones CT/T, spawn lookup (zero vector if out of range).
- Waypoints: `WP_MAX_NODES 256 · WP_MAX_CONNECTIONS 8`; `wp_mas_cercano` O(n)
  on squared distance; `wp_buscar_camino` = A* (not re-entrant in C because of
  a static work area; **Rust: no statics, the work area is a caller-owned
  struct**). The JSON must list connections **in both directions**.
  Call A* only when the target changes.
- `sala_prueba.json`: 512×512×192 room; spawns 5+5 at z=−180; bomb site A NE,
  B SW; buy zones = north and south thirds; 9 waypoints in a 3×3 grid (y=36),
  all connected; one ramp x∈[180,220], z∈[−40,40], y 0→18 (≈24°); two boxes,
  a 16 u one at x∈[84,116], z∈[−16,16] and a 32 u one at x∈[−220,−188],
  z∈[−16,16] (moved there by `M-6b`, see its block in Part B).

## A.7 `main.c` — loop and glue

- `TICK_RATE 64 · TICK_MS 15.625 · SENSITIVITY 0.15 · PITCH_MAX 89`.
- `init()`: SDL (video, events, audio) → GL 2.1 attributes, double buffer,
  depth 24 → window 1280×720 → context → vsync → viewport/clear/depth/cull
  back → renderer → map load → renderer map upload → textures → audio →
  player init → relative mouse mode.
- Events: quit/ESC; mouse motion accumulates; keyboard polling
  (W/S/A/D/LCTRL/LSHIFT); **SPACE rising edge** (`jump = now && !before`) —
  the bhop nerf lives here, not in `pmove`.
- `update(dt)`: yaw/pitch (clamp ±89) → forward/right from yaw → normalised
  wish → `phys_tick` → **consume the jump edge** (avoids a double jump if the
  accumulator runs two ticks) → camera.
- Accumulator at 64 Hz with a **250 ms frame clamp** (anti spiral of death).
- Shutdown order: audio → textures → renderer → context/window → SDL quit.
- `-mwindows` (Windows release) means **no console**: `printf`/`stderr` are
  invisible → log to a file or build a console variant for startup debugging.

## A.8 CI and build (legacy — `legacy-c.yml` after M-0)

- `legacy-c.yml`: triggers on push to `main` + `workflow_dispatch`. Jobs:
  - `version-check`: runs `scripts/check_version.sh`.
  - `linux`: apt `libsdl2-dev libsdl2-mixer-dev libgl-dev` → downloads
    `stb_image.h` to `legacy-c/csrc/` → CMake Release in `legacy-c/` → builds
    `openstrike`, `physics_test`, `golden_dump` → runs `physics_test` →
    artifact `openstrike-linux-x64`.
  - `windows`: mingw-w64 → downloads SDL2_mixer 2.8.0 + `libxmp.dll` →
    CMake with MinGW toolchain in `legacy-c/` → builds `openstrike` → copies
    DLLs and assets → artifact `openstrike-windows-x64`.
  - `golden-check`: builds `golden_dump` for `SV_STEPSIZE=18.0f` and `32.0f`,
    runs both, verifies byte-identical output across two runs (determinism).
- CMake flags: `-Wall -Wextra -O0` for `golden_dump`; `-O2` for `physics_test`;
  Debug adds `-fsanitize=address`.
- **SV_STEPSIZE** is overridable at CMake configure time (`-DSV_STEPSIZE=18.0f`).
- **ASSETS_ROOT** compile definition points to repo root `assets/` for portability.
- **FINDING F-27:** the CI downloads `stb_image.h` from `master` **overwriting
  the vendored copy**, and downloads SDL2_mixer/`libxmp.dll` without version
  pinning or checksum. Non-reproducible build. **Rust pipeline rule `D-43`:**
  pinned URL + SHA-256 for every external file, or vendored.

---

## Critical notes (accumulated — verify before touching)

1. **The map is one large block** — never on the stack (2.3 MB).
2. **`MapVertex` = VBO layout** — if a field is added, update stride, offsets,
   locations and the shader together.
3. **CCW inner winding** — an inverted floor face has a −Y normal and collision
   ignores it (the player falls through).
4. **`phys_tick` needs the map** — `phys_tick(player, input, &map, dt)`.
5. **Load GL functions after the context exists**, before any GL call.
6. **Run the binary from the repo root** — relative `assets/...` paths.
7. **No-console Windows release** hides logs (see A.7).
8. **SPACE is an edge in `main`**, and the jump flag is cleared after `phys_tick`.
9. **250 ms frame clamp** — the accumulator never explodes after a breakpoint.
10. **Extensible map parser** — unknown keys are skipped.
11. **Hard map limits** — 65,536 vertices / 4,096 faces / 256 waypoints / 8
    connections / 10+10 spawns. Enlarging means touching constants and
    measuring RAM.
12. **A\* work area is not shared** — one call per tick per caller.
13. **Collision tolerates an empty map**, but do not call it before loading.
14. **No VAOs** (GL 2.1).
15. **Projection follows the drawable size** since `11` (`Renderer::new`/`Renderer::resize`); the window starts at the resolution of `config/settings.cfg` (default 1280×720).
16. **CI is the only build verification** (see `01_FLUJO_AGENTE.md`).
17. **`SV_STEPSIZE` lives in `collision.h`** in C to avoid a circular include;
    in Rust it is one `pub const` in `physics/mod.rs`.
18. **Step-up order:** after the wall block, before floor detection; uses the
    `en_suelo_antes` saved at the start of the tick.
19. **One `stb_image` implementation unit** (C only; irrelevant for Rust).
20. **GL ≥ 1.3 functions via loaded pointers** (the `gl` crate does it in Rust).

---

## Findings log (audit 2026-11-30 + earlier)

| # | Finding | Status / owner |
|---|---|---|
| F-21 | `physics_test` left `saltar_held` uninitialised | Closed by Rust (struct init is mandatory) — checked in `M-6` |
| F-22 | `renderer_draw_frame(alpha)` ignores `alpha`; remote interpolation (14b-1) needs its own render time | Core part done by `14b-1` (`net::interpolate::RemoteRenderClock` has its own render time); wiring the client loop/renderer to it remains open (files outside the 14b-1 card) |
| F-23 | The map does not replace the code | Rule kept |
| F-24 | `broadphase` unused and hard-coded to 512×512×192 | Closed by `M-5` (bounds from the map, `u32` indices, every query goes through it) |
| F-25 | Failed `audio_init()` aborts the game | **Closed by `M-8`**: `Audio::new` cannot fail, a disabled instance makes every call a no-op |
| F-26 | `phys_log` writes files inside the tick | **Closed by `M-6`**: `physics::log` behind `phys-log`, buffered, no file I/O (`D-40`) |
| F-27 | CI overwrites vendored `stb_image.h` from `master`; unpinned SDL2_mixer/`libxmp` downloads | `M-1`/`M-2` (`D-43`) |
| F-28 | Checkout 4 commits behind `origin/main`; board said textures ✅ | `M-0` |
| F-29 | `assets/textures/*.png` exist only on `origin/main`; map uses only `checker` in the audited checkout | `M-0` (sync) + `M-7` |
| F-30 | 5c marked ✅ with its ceiling test skipped | **Closed by `M-6`**: the low-ceiling case runs on a synthetic floor + ceiling grid |
| F-31 | **No head clearance while walking.** `phys_check_ceiling` has exactly one call site (`pmove.c:131`), the “want to stand up” branch of the crouch update. A standing player can walk under an overhang lower than 72 u with the head inside it, and `try_step_up` can climb into it: the step-up probe only looks downwards. Frozen parity: `pmove::tick` reproduces it by design. | **Open** — tracked by task `M-6c`, blocked by `PD-5` (block vs auto-crouch) |
| F-32 | **No positional resolution at rest.** `collision_bloquear_pared` returns early when `|vel_xz| < 0.001` (`collision.c:140`), so a player standing still inside geometry is never pushed out; the frozen `step_32u_box` case shows it (starts at x = −100, inside the box, and walks out). Frozen parity: `block_walls` reproduces it. | **Closed by `M-6d`**: `collision::resolve_penetration` + `PhysPlayer::resolve_penetration`; `M-9` wires the call on spawn and teleport. The tick keeps the frozen behaviour (parity) |
| F-31 | `SV_STEPSIZE` 18 → 32 on `origin/main` contradicts `06` | **PD-1** (user) |
| F-32 | README stale (walls/step-up/ramps listed as pending; SDL2_mixer/libxmp steps missing) | **Closed by `M-9`**: README rewritten (run, controls, flags, logs, CI build, Windows 7 note, licence) |
| F-33 | Guide used absolute user paths and had BOM/mojibake in `01_FLUJO_AGENTE.md` | Fixed in this rewrite |
| F-34 | Board counted 12 completed while 3 more were ✅ inside the executable count | Fixed in `02_TAREAS.md` |
| F-35 | `06` says defuse progress is kept if released, task `10c` says it is lost | `D-42` (resolved: lost) |
| F-36 | `assets/sounds/test.wav` is not a WAV: its 44-byte header is zeroed (no `RIFF`/`WAVE`, `file` reports "data"), so `Mix_LoadWAV` cannot load it | **Open** — asset owner (`6b`/assets); the `audio_dummy` test uses a generated fixture instead |
| F-37 | `Cargo.lock` is **not tracked**: it is absent from `git ls-tree HEAD` and has no history at all (`git log -- Cargo.lock` is empty), yet the working tree carries it untracked, while every cargo step of `.github/workflows/ci.yml` passes `--locked` and `docs/BUILD.md` §1 plus `10_VERSIONES.md` treat the lock file as a source of truth. Dependency resolution is therefore not pinned by the repository, whatever the local checkout says | **Fixed (D-51, 2026-12-13)** — the lock file is committed and the `generate-lockfile` job now only checks it with `cargo metadata --locked`. Found on 2026-12-07 |
