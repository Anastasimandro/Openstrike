# CHANGELOG — OpenStrike master guide

Format: `## [version] — date` and one bullet per change. The top entry must equal
the content of `VERSION` (`10_VERSIONES.md` §7).
## [3.10.50] — 2026-12-28
- `sistemas/01`: bare first-person hands with a jacket sleeve and the landing dip (repo `0.0.78`).

## [3.10.49] — 2026-12-28
- Lag compensation (repo `0.0.77`): `shot::PositionTrail` and `rewind_ticks`; replaces D-25 (F-04 done).

## [3.10.48] — 2026-12-27
- `sistemas/01`: painted side maps, rounded bevels and metal reflection of the first-person models (repo `0.0.76`).

## [3.10.47] — 2026-12-26
- `sistemas/01`, `sistemas/07`, `03_CODIGO_MAP`: field-of-view settings and packed, indexed first-person models (repo `0.0.75`).

## [3.10.46] — 2026-12-26
- `sistemas/01`: finger skinning, detail texture and one model per weapon (repo `0.0.74`).

## [3.10.45] — 2026-12-26
- `sistemas/01`: smooth first-person hands and their budget (repo `0.0.73`).

## [3.10.44] — 2026-12-25
- `sistemas/01`: first-person weapons (repo `0.0.72`).

## [3.10.43] — 2026-12-25
- Semi-automatic fire: `WeaponId::is_automatic` and `shot::Trigger` (repo `0.0.71`).
  The host does not enforce it on remote clients; it only limits the rate.

## [3.10.42] — 2026-12-25
- `multiplayer/03`: fire interval tolerance (`FIRE_JITTER_TICKS`); hit marker (repo `0.0.70`).
  The LAN client has no hit marker yet (needs a wire format change).

## [3.10.41] — 2026-12-25
- Shooting wired into the matches (`weapons/shot.rs`, repo `0.0.69`); `03_CODIGO_MAP.md` row added.
  Not done: lag compensation, weapon model, muzzle flash, tracers, hit marker.

## [3.10.40] — 2026-12-24
- Event tick window measured on the sender's clock (`multiplayer/03` §7), fix in `match_loop.rs`
  with a late-joiner test; new entry in `12_TRAMPAS_CONOCIDAS.md` (repo `0.0.68`).

## [3.10.39] — 2026-12-24
- Error-prone steps fixed: `Cargo.lock` must follow a version bump; CI runs are selected by commit and
  branch; a download failure in CI is re-run once; warning before `git checkout -- <file>`; a guide edit
  in the repo copy also sets `GUIDE_VERSION`; build folder name in `AGENTS.md` matches `10_VERSIONES.md`;
  `download_build.sh` takes the run of `HEAD` and removes a half-downloaded folder (repo `0.0.67`).

## [3.10.38] — 2026-12-24
- `14b-2` done (repo `0.0.66`): MD2 player models. New `core/src/md2.rs`
  (safe bounds-checked MD2 v8 parser with `MD2_MAX_*` caps, finite/positive frame
  scale, MD2→game axis mapping, four clips `idle`/`run`/`shoot`/`die`,
  `select_animation` by speed/shooting/hp and `frame_pose` at 64 Hz), new
  `app/src/renderer/md2.rs` (GLSL 1.20, no VAO/UBO, one dynamic vertex buffer,
  CPU frame interpolation, one draw call per model with its own matrix and team
  colour, placeholder fallback for missing/corrupt files), generated assets
  `assets/models/player_{ct,t}.md2` + README, `core/tests/md2.rs` (10 tests),
  fuzz target `fuzz_md2` + 60 s CI step, `md2` in the Miri matrix and a
  `gl_smoke` model block (four animations, ten models = 10 draw calls, 0
  allocations, corrupt fallback, memory under 1 MiB). `pub mod md2` lines,
  tests, `gl_smoke.rs`, `fuzz/Cargo.toml` and `ci.yml` are bookkeeping/tests
  outside §7. No value of `06`, invariant, tick rate or frequency moved.

## [3.10.37] — 2026-12-24
- `14b-1` done (repo `0.0.65`): remote interpolation in
  `core/src/net/interpolate.rs` (`REMOTE_RENDER_DELAY_MS` 100 ms = 6.4 ticks,
  `RemoteRenderClock` with elapsed time and wrap-safe `u32` ticks, `RenderTick`,
  `InterpolatedPose`, linear `interpolate_position`, shortest-path
  `interpolate_angle_deg` across `±180°`, `interpolate_between` and
  `interpolate_at` over `RemotePlayer` with no extrapolation), new
  `core/tests/interpolate.rs` (10 tests including the wrap/angle-seam properties,
  20 Hz snapshots at 64 Hz and 0 allocations) and notes in `03_CODIGO_MAP.md`
  and `multiplayer/04_SNAPSHOTS_PREDICCION.md`. No value of `06`, invariant, tick
  rate, frequency or wire format moved; `pub mod interpolate` + re-exports in
  `net/mod.rs` and the `interpolate` entry in the Miri matrix are bookkeeping
  outside §7.

## [3.10.36] — 2026-12-24
- `13e-1` recorded as done (repo `0.0.64`): board row ✅ with its note and the §10
  block table update (the in-game wiring blocker is resolved; `13e` remains ⛔ only on
  `F-13e-2`, the real 2-PC LAN / Windows 7 environment). New `net/src/match_loop.rs`
  host/client runtimes over the existing core net and physics APIs, minimal
  `HostSession`/`ClientSession` raw poll/send/flush surface and `SessionGlue::from_host`
  hand-off, app `MultiplayerScreen` hand-off + `main.rs` match loops/actions/HUD/
  disconnect/summary log, new `renderer/remote.rs` fixed placeholders, new
  `net/tests/vertical_slice.rs` loopback and zero-allocation tests, app hand-off test,
  `gl_smoke.rs` placeholder checks, and implementation notes in `multiplayer/02–04` and
  `03_CODIGO_MAP.md`. No value of `06`, invariant, tick rate, frequency or wire format
  moved; no dependency added; `08_HIPOTESIS_PRUEBAS.md` unchanged (loopback smoke is
  functional evidence only, never a real measurement). Follow-up from the two-instance
  smoke: `Transport::poll`/`service` ignore transient peer-reset socket errors so the
  host keeps serving when a client closes its socket (unit test in `transport.rs`);
  the smoke re-run on build run 51611958732 confirmed host stays in Game and
  players drops 2→1 after the client leaves.

## [3.10.35] — 2026-12-23
- New task `13e-1` (app network loop wiring, host and client) created from finding
  `F-13e-1` of blocked `13e`: card `tareas/fase3/13e-1_app_network_loop.md` with the 15
  sections; board row ⬜ (all deps ✅) and `13e` now also depends on it; inventory
  arithmetic updated to 86 executable / 102 total (phase 3: 19); `00_ORDEN_IMPLEMENTACION.md`
  wave 8 / count / critical path updated; `§10` blocks table splits the wiring block
  (tracked as `13e-1`) from the 2-PC LAN/Windows 7 environment block (`F-13e-2`, still
  OPEN on `13e`). No code, tests, repo version or value of `06`, invariant, tick rate or
  frequency changed.

## [3.10.34] — 2026-12-23
- `13e` recorded as blocked (env + wiring): board row ⛔ with its note; the real 2-PC LAN
  / Windows 7 client environment is absent and code inspection shows the app has
  handshake-only multiplayer with no in-game network loop (`main.rs` Game state ticks
  locally; `MultiplayerScreen` sessions are private; no input/snapshot/prediction/
  validation/remote-player or `net-stats` wiring; app/net files outside §7). V-01 not
  measured (no invented data); `08_HIPOTESIS_PRUEBAS.md` §7 updated; §10 blocks table
  gained the wiring + LAN row; Result and findings F-13e-1/2/3 in the card. No code,
  tests, repo version or value of `06`, invariant, tick rate or frequency changed.

## [3.10.33] — 2026-12-23
- `14a` recorded as done (repo `0.0.63`): board row ✅ with its note (remote state:
  fixed 3-snapshot ring, tick-ordered insertion with wrap-safe `u32` comparison,
  duplicate/old discard, `pose_at(tick)` without interpolation, 500 ms injected-time
  freeze/unstable mark, zero allocations; 6 tests in `core/tests/remote.rs`; the
  `14a` table in `03_CODIGO_MAP.md`, the implementation note in `multiplayer/04`
  §7 and the Result of the card). No value of `06`, invariant, tick rate or frequency
  moved.

## [3.10.32] — 2026-12-23
- `13d-2` recorded as done (repo `0.0.62`): board row ✅ with its note (host validation:
  pure per-event checks over `HostView`/`PlayerView`, `Validator` with fixed per-player,
  per-event-type rate windows, fire interval from weapon `rpm`, 26-tick grenade lock and
  4-per-round limit, bounded 64-entry reason log, counters and no ban; rejection returns
  `Correction::NextSnapshot { host_tick }` and applies nothing; the `13d-2` table in
  `03_CODIGO_MAP.md`, the `multiplayer/03` §8.1 wire/TUNING constants and the Result of
  the card). No value of `06`, invariant, tick rate or frequency moved.

## [3.10.31] — 2026-12-18
- `13d-1` recorded as done (repo `0.0.61`): board row ✅ with its note (event protocol:
  8 B `PKT_EVENTO` header, the eight payloads of `multiplayer/03` §6, `EventSeq`
  sender counter, 64-event bitmap window, 128-tick discard without replay, reliable
  channel 0, `fuzz_decode_event`; the `13d-1` table in `03_CODIGO_MAP.md` and the
  Result of the card). No value of `06`, invariant, tick rate or frequency moved.

## [3.10.30] — 2026-12-18
- `13c-3` recorded as done (repo `0.0.60`): board row ✅ with its note
  (reconciliation: pure `decide` table, `Reconciler` with the 128-tick prediction ring
  and counters, 1.0 u threshold, replay from the host checkpoint, snap without history
  or failed replay, future/invalid discarded, simulated loss and reordering converges;
  the `13c-3` table in `03_CODIGO_MAP.md`, the implementation note in `multiplayer/04`
  and the Result of the card). No value of `06`, invariant, tick rate or frequency
  moved.

## [3.10.29] — 2026-12-18
- `13c-2` recorded as done (repo `0.0.59`): board row ✅ with its note (local prediction:
  `Prediction` runs the 64 Hz `pmove::tick` with the `InputCmd` of `13c-1`, fixed 128-entry
  ring of `{ tick, pos, vel, input }`, `state_at`/`input_at`, wrapping tick order,
  overflow and reject counters, `phys_input_from_cmd`, H-19 hash of 128 ticks; the
  `13c-2` table in `03_CODIGO_MAP.md` and the Result of the card). No value of `06`,
  invariant, tick rate or frequency moved.

## [3.10.28] — 2026-12-18
- `13c-1` recorded as done (repo `0.0.58`): board row ✅ with its note (client input:
  `InputClock` 30 Hz accumulator, `ClientInput` with connected gate, `LocalInput` and
  18 B `PKT_INPUT` encoding, 128-entry prediction ring, `u32` wrapping tick, angle
  ×100 helpers; the `13c-1` table in `03_CODIGO_MAP.md` and the Result of the card).
  No value of `06`, invariant, tick rate or frequency moved.

## [3.10.27] — 2026-12-18
- `13b-3` recorded as done (repo `0.0.57`): board row ✅ with its note (snapshots and
  `lastInputTick`: 15 B feedback header, 31 B player state, `15 + N * 31` payload, 128-tick
  history, unicast per recipient with its `lastInputTick`, 20 Hz scheduler), the `13b-3`
  table in `03_CODIGO_MAP.md`, the confirmed history sizes in `multiplayer/04` and the
  Result of the card. No value of `06`, invariant, tick rate or frequency moved.

## [3.10.26] — 2026-12-17
- `13b-2` recorded as done (repo `0.0.56`): board row ✅ with its note (input queue and
  application: `InputCmd` codec in `core/src/net/protocol.rs`, fixed per-player queues in
  `core/src/net/input_queue.rs`, validation and discard counters, 4-tick repeat and starvation,
  `last_input_tick`, `fuzz_decode_input`), the `13b-2` table in `03_CODIGO_MAP.md` and the
  Result of the card. No value of `06`, invariant, tick rate or frequency moved.

## [3.10.25] — 2026-12-17
- `13b-1` recorded as done (repo `0.0.55`): board row ✅ with its note (pure host session in
  `core/src/net/session.rs`: slots 0–9, balanced teams, team spawns, join/leave announcements,
  fixed 16-event queue, 0-alloc queries; `net/src/session_glue.rs` mirrors the handshake
  slots into the session; 9 integration tests, 9 session unit tests and 4 loopback glue
  tests), the `13b-1` table in `03_CODIGO_MAP.md` and the Result of the card. No value of
  `06`, invariant, tick rate or frequency moved.

## [3.10.24] — 2026-12-17
- `13a-4` recorded as done (repo `0.0.54`): board row ✅ with its note (headless loopback test,
  decoder smoke, C ENet 1.3.18 interoperability `H-16`, `net-loopback` and `net-interop` CI
  jobs, `ENET_SRC_TARBALL_URL` pin), the `13a-4` table in `03_CODIGO_MAP.md` and the `H-16`
  evidence in `08_HIPOTESIS_PRUEBAS.md`. No value of `06`, invariant, tick rate or frequency
  moved.

## [3.10.23] — 2026-12-17
- `12c` recorded as done (repo `0.0.53`): board row ✅ with its note (multiplayer menu,
  `ConnectionState`, token and invite code, loopback tests), `03_CODIGO_MAP.md` `12c` table
  and `sistemas/07_HUD_MENUS_AJUSTES.md` §7. Dependency additions in `app/Cargo.toml` are
  recorded as findings. No value of `06`, invariant, tick rate or frequency moved.


## [3.10.22] — 2026-12-17
- `13a-3` recorded as done (repo `0.0.52`): board row ✅ with its note (packet API, wire codec,
  limits, `NetStats`, the `rusty_enet` `Packet::kind()` finding), the `13a-3` table in
  `03_CODIGO_MAP.md` and the final 64 KiB reliable limit and API in
  `multiplayer/02_TRANSPORTE_ENET.md` §6/§7/§10. No value of `06`, invariant, tick rate or
  frequency moved.

## [3.10.21] — 2026-12-17
- `13a-2` recorded as done (repo `0.0.51`): board row ✅ with its note, the `13a-2` table in
  `03_CODIGO_MAP.md` (`PKT_CONEXION` codec and `Token`, `Transport` additions, `HostSession`,
  `ClientSession`, timeouts, logs and tests), the final request/reply layout in
  `multiplayer/05_CONEXION_NAT_RECONEXION.md` and the Result of the card. No value of `06`,
  invariant, tick rate or frequency moved.

## [3.10.20] — 2026-12-17
- `13a-1` recorded as done (repo `0.0.50`): board row ✅ with its note, the `13a-1` table in
  `03_CODIGO_MAP.md` (crate `openstrike-net`, `Transport`, `TransportError`, constants,
  exact `rusty_enet` 0.4.0 API, licence), §8 of `05_REFERENCIA_LIBS.md` (pinned version
  and exact signatures) and the Result of the card. No value of `06`, invariant, tick rate
  or frequency moved.

## [3.10.19] — 2026-12-17
- `12b` recorded as done (repo `0.0.49`): board row ✅ with its note, the `12b` table in
  `03_CODIGO_MAP.md` (`MenuAction`, `MenuLayout`, `MainMenu`, the panel constants, the
  fixed credits lines, the `main.rs` wiring and the tests), §6 of
  `sistemas/07_HUD_MENUS_AJUSTES.md` and the Result section of the card. No value of
  `06`, invariant, tick rate or frequency moved.

## [3.10.18] — 2026-12-16
- `12a` recorded as done (repo `0.0.48`): board row ✅ with its note, the `12a` table in
  `03_CODIGO_MAP.md` (`AppState`/`StateEvent`, `MenuScene` orbital camera, constants,
  `menu_scene.json`, lazy `Simulation` and tests), §6 of
  `sistemas/07_HUD_MENUS_AJUSTES.md` and the Result section of the card. No value of
  `06`, invariant, tick rate or frequency moved.

## [3.10.17] — 2026-12-16
- `11` recorded as done (repo `0.0.47`): board row ✅ with its note, the `11` table in
  `03_CODIGO_MAP.md` (settings struct, parser/serializer, validation, key table, atomic
  save, settings screen, `Renderer::resize` and the tests), §8 of
  `sistemas/07_HUD_MENUS_AJUSTES.md` and the Result section of the card. No value of
  `06`, invariant, tick rate or frequency moved.

## [3.10.16] — 2026-12-16
- `10c` recorded as done (repo `0.0.45`): board row ✅ with its note, the `10c` table in
  `03_CODIGO_MAP.md` (bomb state machine, values of `06`, TUNING radius/damage,
  `BombInput`/`BombEvents`, `RoundReset` and HUD fields), §11 of
  `sistemas/06_RONDAS_ECONOMIA_C4.md` and the Result section of the card. No value of
  `06`, invariant, tick rate or frequency moved.

## [3.10.15] — 2026-12-16
- `10b` recorded as done (repo `0.0.44`): board row ✅ with its note, the `10b` table in
  `03_CODIGO_MAP.md` (economy constants and API, buy categories and items, TUNING
  equipment prices, `BuyConditions`/`BuyError`, `buy_weapon`, the buy menu renderer and
  its tests), §10 of `sistemas/06_RONDAS_ECONOMIA_C4.md` and the Result section of the
  card. No value of `06`, invariant, tick rate or frequency moved.

## [3.10.14] — 2026-12-16
- `7c-2` recorded as done (repo `0.0.43`): board row ✅ with its note, the `7c-2` table in
  `03_CODIGO_MAP.md` (round timer, score and bomb timer fields, `read_rounds`, `format_timer`,
  `score_line`, layout rows and the tests), §5 of `sistemas/07_HUD_MENUS_AJUSTES.md` and the
  Result section of the card. No value of `06`, invariant, tick rate or frequency moved.

## [3.10.13] — 2026-12-16
- `10a` recorded as done (repo `0.0.42`): board row ✅ with its note, the `10a` table in
  `03_CODIGO_MAP.md` (phases, timers of `06`, results, score, side swap, `RoundReset`,
  events, `POST_TICKS` TUNING and the tests), §9 of `sistemas/06_RONDAS_ECONOMIA_C4.md` and
  the Result section of the card. No value of `06`, invariant, tick rate or frequency moved.

## [3.10.12] — 2026-12-15
- `9b` recorded as done (repo `0.0.41`): board row ✅ with its note, the `9b` table in
  `03_CODIGO_MAP.md` (`grenade_effects` constants and pure helpers, `Smoke`/`Fire`/`Decoy`/
  `Blindness`, the fixed `GrenadeEffects` table, `renderer/effects.rs` visuals and the TUNING
  values), §8 of `sistemas/05_ARMAS_GRANADAS.md` and the Result section of the card. CI run
  recorded in the card. No value of `06`, invariant, tick rate or frequency moved.

## [3.10.11] — 2026-12-15
- `9a` recorded as done (repo `0.0.40`): board row ✅ with its note, the `9a` table in
  `03_CODIGO_MAP.md` (`GrenadeKind`, `Grenade`, `GrenadeState`, the 16-slot `Grenades` table, the
  step of `06` with half gravity and the 0.45 bounce, the TUNING values and the 18 tests), §8 of
  `sistemas/05_ARMAS_GRANADAS.md` (the flight, the rest threshold, the rejection rule) and the
  Result section of the card. The card records the finding that `06` has no fuse row, so `9a`
  implements no fuse and the effect start stays with `9b`, and the choice to reject the 17th
  throw instead of recycling a live grenade. Local gates green on `x86_64-pc-windows-gnu` (91
  unit tests, clippy `-D warnings`, rustfmt on the two files); CI run recorded in the card. No
  value of `06`, invariant, tick rate or frequency moved.

## [3.10.10] — 2026-12-14
- `8e` recorded as done (repo `0.0.38`): board row ✅ with its note, the `8e` table in
  `03_CODIGO_MAP.md` (the four-byte `Health`, the damage and respawn API, `Team`, the fall and
  explosion functions, the TUNING values and the 16 tests) and §7 of
  `sistemas/05_ARMAS_GRANADAS.md`, which was a five-line stub before. The card records the
  TUNING values (`HEALTH_MAX` 100, the fall and the explosion curves) and the two findings
  (`main.rs` is outside its §7, so the demo loop keeps the stub HUD; the fall speed reaches the
  physics in `13b-2` and the respawn timer belongs to `10a`). CI run `49186376122` on `b834a83`
  is green in all 15 jobs; build `v0.0.38_2026-12-14_run-49186376122`. No value of `06`,
  invariant, tick rate or frequency moved.

## [3.10.9] — 2026-12-13
- `8d` recorded as done (repo `0.0.37`): board row ✅ with its note, the `8d` table in
  `03_CODIGO_MAP.md` (`Slot`, `Inventory`, the switch transition, the host API, `write_hud` and
  the 19 tests), the rules of the slots and the switch in `sistemas/05_ARMAS_GRANADAS.md` §6 and
  the Result section of the card. The card records that `reload.rs` stays untouched: the
  inventory keeps one `Reload` per slot because `Reload::switch_to` re-equips the full row of
  `06`. No value of `06`, invariant, tick rate or frequency moved.

## [3.10.8] — 2026-12-13
- `D-51`: `Cargo.lock` is committed (closes `F-37`). Rules that said "never commit it" were
  corrected in `11_GUIA_EJECUTOR.md` (3 places), `12_TRAMPAS_CONOCIDAS.md` #4 and `HULL-2`; the
  `generate-lockfile` job only verifies the lock now. Historical notes of `M-3`, `M-6d` and
  `I-2` are kept as they were.

## [3.10.7] — 2026-12-12
- `8c` recorded as done (repo `0.0.36`): board row ✅ with its note, the `8c` table in
  `03_CODIGO_MAP.md` (`WeaponState`, `Reload`, its transitions, `consume_round`, the
  `RELOAD_TICKS`/`DRAW_TICKS`/`SWITCH_TICKS` TUNING values and the 17 tests) and the rules of
  reload, draw and switch in `sistemas/05_ARMAS_GRANADAS.md` §6. The note in the
  `8b-3` entry of the board and the task card carry the CI run and the build. No value of
  `06`, invariant, tick rate or frequency moved.

## [3.10.6] — 2026-12-12
- `8b-3` recorded as done (repo `0.0.35`): board row ✅ with its note, the `8b-3` table in
  `03_CODIGO_MAP.md` (`RecoilPattern`, `pattern`, `spread_degrees`, `shot_direction`,
  `angles_of`/`direction_of`, `xorshift32`/`recoil_seed`, the `Recoil` state, the constants and
  the 16 tests) and the rules with their TUNING values in `sistemas/05_ARMAS_GRANADAS.md` §5.
  CI run `48961226467` on `2507276` is green in all 15 jobs; build
  `v0.0.35_2026-12-12_run-48961226467`. Deviation: the card described the array as the
  tick-0-accurate **offset** of each shot; the module stores the **increment** of each shot and
  `step(k)` sums them, because a pattern of offsets alone does not climb.

## [3.10.5] — 2026-12-12
- `8b-2` recorded as done (repo `0.0.34`): board row ✅ with its note, the `8b-2` table in
  `03_CODIGO_MAP.md` (`calculate`, `HitZone`, `DamageResult`, the fall-off, penetration and
  armour curves and the 17 tests) and the rules with their TUNING values in
  `sistemas/05_ARMAS_GRANADAS.md` §4. The first run (`48956101883`) failed only `Miri` on
  `libm::powf` (inline assembly); the fall-off now uses whole powers and a straight line inside
  each step. CI run `48957318545` on `8cbbf2d` green in all 15 jobs; build
  `v0.0.34_2026-12-12_run-48957318545`.

## [3.10.4] — 2026-12-12
- `8b-1` recorded as done (repo `0.0.33`): board row ✅ with its note, the `8b-1` table in
  `03_CODIGO_MAP.md` (`raycast_bullet`, `PlayerBox`, `RaycastHit`, `RaycastKind`, `NO_ENTITY`,
  `NO_TRIANGLE`, the tie rules and the nine tests) and the card's Result. CI run `48950495634` on
  `d7b74e6` green in all 15 jobs; build `v0.0.33_2026-12-12_run-48950495634`.

## [3.10.3] — 2026-12-11
- `8a` recorded as done (repo `0.0.32`): board row ✅ with its note, the `8a` table in
  `03_CODIGO_MAP.md` (the `WeaponId`/`WeaponData`/`WEAPONS` API and the `u16` damage deviation
  from `DatosArma`), and the card's Result with its verified criteria, its CI run
  (`48902494165`, 15 of 15 jobs green) and its downloaded build.

## [3.10.2] — 2026-12-11
- `7c-1` recorded as done (repo `0.0.31`): board row ✅ with its note, the `7c-1` table in
  `03_CODIGO_MAP.md` (`Radar`, `KillFeed`, `RadarLayout`, `KillFeedLayout`, `project`), the
  `7b` "Not covered" row narrowed, `sistemas/07_HUD_MENUS_AJUSTES.md` §4 filled, and the
  card's Result.

## [3.10.1] — 2026-12-11
- `HULL-2` recorded as done (repo `0.0.30`): board row ✅ with the deviation note (the card expected
  `0.0.26`, `main` was at `0.0.29`), the `HULL-2` table in `03_CODIGO_MAP.md`
  (`block_walls_checked`, `PhysPlayer::wall_overflows`, the three new tests), the `HULL-1` "Not
  covered" row fixed, and the card's §16 filled.

## [3.10.0] — 2026-12-10
- **For executors that are smaller models.** New `11_GUIA_EJECUTOR.md` (one-page playbook: ten
  rules, reading plan, how to read a card, work loop with the `gh` commands, safe editing, stop
  table, red-CI procedure, evidence rule, report template, final self-check) and
  `12_TRAMPAS_CONOCIDAS.md` (the real mistakes of finished tasks and the rule each one left).
  `AGENTS.md` §2/§3 and `00_INDICE.md` list them; `PROMPT.md` gains §8 (strict executor prompt),
  §9 (independent reviewer prompt) and §10 (red CI prompt); `09_GLOSARIO.md` gains the terms of the
  hull pass, golden trace, parity gate, executor and mutation check.
- `HULL-1` recorded (repo `0.0.25`, commit `6020013`): decision `D-50` (hull pass of the collision
  behind `PhysPlayer::hull_pass`, the 14 golden traces untouched), the retrospective card
  `tareas/fase0/HULL-1_pasada_cilindro.md` (with the six mistakes made) and the `HULL-1` table of
  `03_CODIGO_MAP.md`. New task `HULL-2` (⬜): CI check of `6020013`, an observable 1,024-candidate
  cut and a corner test on the real room, written step by step and dry-run before it was published.
- Board recounted: 85 executable tasks, 101 units (it said 79 and 95 while `M-6b`, `M-6c`, `M-6d`
  and `M-9b` were already listed); `00_ORDEN_IMPLEMENTACION.md` lists the six inserted tasks.
- Stale text fixed: status lines of `M-0`, `M-1`, `M-2`, `M-5`, `M-6`, `M-9b`, `VER-01`; `PD-2`
  shown as open although `D-46` resolved it; `08_HIPOTESIS_PRUEBAS.md` §7 ("no measurements",
  `H-13` is measured); the component table of `00_CONTEXTO.md` §6; a path glued into a sentence of
  `00_CONTEXTO.md` §5; `AGENTS.md` §9 and `00_INDICE.md` quoting guide `3.1.0`.

## [3.9.4] — 2026-12-08
- `7b` implemented (repo `0.0.20`), fourth unit of `D-49`: the basic HUD.
  `core/src/hud_state.rs` (new) holds the read-only state one interface frame
  draws — `hp`/`hp_max`, `armour`/`armour_max`, `money` (`u16`, the range of
  `06`), `ammo_mag`/`ammo_reserve` (`u8`, `DatosArma`), the weapon name
  (`FixedStr<24>`), the crouch flag of the physics, the `HudPhase` of `10a`
  (`None` until it exists) and the C4 flag of `10c` — plus the two pure timers:
  `Crosshair` (opens with speed and shots at 3 px/tick, closes at 2 px/tick,
  resting gap 4 px, widest 20 px of a 26 px ceiling) and `DamageFlash`
  (16 ticks = 0.25 s, linear fade from 0.42). `format_i32` writes the numbers
  into a `FixedStr` on the stack, so no `format!` runs in the loop, and
  `HudState::tick` moves only the two timers: the HUD never writes the state.
- `renderer/hud.rs` (new) draws it on top of `7a-1`/`7a-2`: `HudLayout` (pixel
  rectangles anchored to the bottom edge, identical at 1280×720 and 1024×768),
  `crosshair_arms` (four segments around a centre that stays free to aim),
  `money_line`/`ammo_line` and `Hud::draw`, whose whole shape layer — bar and
  frame line, health and armour tracks and fills, crosshair, C4 panel and the
  full-screen damage flash — is **one** draw call of the `7a-2` batch, plus one
  per text line already in the `7a-1` cache. A full HUD frame is 8 draw calls of
  the 150 budget.
- `main.rs` (the third file of §7) feeds the state from the confirmed state —
  the crouch flag of `M-6` and the horizontal speed of the tick — and draws the
  HUD after the world frame. No weapon (`8b-1`), health rule (`8e`), round
  (`10a`) or bomb (`10c`) exists yet, so the phase, the flash and the C4 stay
  empty in the game and the rest comes from the documented stub
  (`HudState::stub`, whose money and AK-47 30/90 come from `06` and whose two
  100-point full-bar scales are presentation for `8e`).
- `02_TAREAS.md` §5 marks `7b` ✅ with its session note, `03_CODIGO_MAP.md`
  gains the `7b` block and two file-status rows, `sistemas/07_HUD_MENUS_AJUSTES.md`
  §3 records what the implementation did, and the task file carries the verified
  criteria and its Result (including the wiring deviation: `pub mod hud_state;`
  in `core/src/lib.rs` and `pub mod hud;` in `renderer/mod.rs` are one line each
  and are outside §7).
- No value of `06`, no invariant, no tick rate and no frequency moved. Next unit
  in board order is `7c-1` (radar and kill feed, `7b` ✅ and `M-4` ✅).

## [3.9.3] — 2026-12-08
- `7a-2` implemented (repo `0.0.19`), third unit of `D-49`: 2D shapes in
  `app/src/renderer/draw2d.rs`. One GLSL 1.20 solid-colour program over a fixed
  interleaved `Box<[f32]>` (position + RGBA, 4 096 vertices = 682 quads =
  96 KiB) allocated once; `rect`, `border`, `line` and `bar` only append
  triangles, and `flush` uploads the batch once and draws it with one
  `glDrawArrays`, so a whole panel layer costs one draw call. `bar` draws its
  background and clamps the fraction to `0..=1` (0 leaves the background alone).
  The projection is the pixel one of `7a-1` with the origin at the top left, so
  one unit is one pixel at every drawable size and an element covers the same
  pixels at 1280×720 and 1024×768; it is repeated in `draw2d.rs` because
  `text.rs` is outside the allowed files of `7a-2`.
- Geometry stays pure and unit-tested (`rect_quad`, `border_quads`,
  `line_quad`, `bar_fill`, `Quad::area`); `platform/gl.rs` gains
  `create_dynamic_float_buffer`, `upload_floats` and the public
  `enable_interleaved_vertex_attribute` (the map and text wrappers now call it
  with their own offset), and `Renderer` gains `begin_2d`, `end_2d`
  (flush + `restore_world_state` + draw-call accounting) and `shapes()`.
  `tests/gl_smoke.rs` draws a panel, its border, a half-full bar and a
  separator: 8 quads in 1 draw call, no new GL object, one pixel of each
  primitive at its layout position, a pixel outside them unchanged and 0
  allocations over 60 frames. `main.rs` is outside the scope, so the window
  still draws no panels; `7b` is the first consumer.

## [3.9.2] — 2026-12-08
- `7a-1` implemented (repo `0.0.18`), second unit of `D-49`: TTF text in
  `app/src/renderer/text.rs`. The `SDL2_ttf` context lives in a `OnceLock` because
  `Font<'ttf, 'rwops>` borrows it for its whole life, so the font is an ordinary
  owned `Font<'static, 'static>` field — no self-referential struct and no `unsafe`
  outside `platform/gl.rs`. `Rajdhani-Regular.ttf` (OFL 1.1, credited and
  hash-pinned in `assets/fonts/`) at 20 pt; `render(...).blended` →
  `PixelFormatEnum::RGBA32` → rows copied with the SDL pitch into a fixed 512×128
  staging buffer → one `GL_NEAREST` + `GL_CLAMP_TO_EDGE` texture per line, drawn as
  one `GL_TRIANGLE_STRIP` over a single static unit-quad VBO under an orthographic
  projection with the origin at the top left. A fixed LRU cache of 32 lines
  (`MAX_CACHED_TEXT_LEN` 48) answers a repeat with four uniforms and one draw call
  and zero allocations; a line over 512 px wide or 128 px tall is refused instead
  of breaking the 512×512 rule. A missing font only warns (`available()` false,
  every call a no-op) and the 2D state is restored by hand, since GL 2.1 has no
  `glPushAttrib` in this path. New `platform/gl.rs` wrappers: `create_float_buffer`,
  `enable_float_vertex_attribute`, `disable_vertex_attribute`, `set_float4`,
  `draw_triangle_strip`, `configure_text_state`, `restore_world_state`,
  `create_text_texture`; `renderer::Renderer` gains `draw_text`, `measure_text` and
  `text_stats`. `tests/gl_smoke.rs` draws a line over the test room (cache hits,
  zero allocations, unchanged GL object counters, repaint bounded by its own quad).
  `02_TAREAS.md` row `7a-1` ✅, `03_CODIGO_MAP.md` §`7a-1`. `main.rs` is outside the
  scope, so the HUD wiring stays with `7b`.

## [3.9.1] — 2026-12-08
- `6b` implemented (repo `0.0.17`), the first unit of `D-49`: positional audio in
  `app/src/platform/audio.rs` — `Position` (the `Mix_SetPosition` pair, angle 0–360 and
  distance 0–255 on an `f32` world distance of at most 1500 u), the pure
  `angle_degrees`/`distance_value` helpers on `core::math` (`libm`, wrap at 0/360, only the
  horizontal offset attenuates), the fixed `channel_entity[32]` table behind
  `play_positioned`/`set_entity_position`/`release_entity`, and the per-material step/jump
  table with a default fallback. `Audio::play` is untouched, so interface and radio sounds
  are never positioned, and a disabled instance (`D-39`) makes every new call a no-op.
- New `app/tests/audio_positional.rs` (dummy driver): the channel follows its entity, 64
  repositionings and 8 positional plays make **0** heap allocations, the table never passes
  the 32 channels, releasing an entity frees its slot, and a flat `play` leaves the table
  untouched.
- `02_TAREAS.md` §5 marks `6b` ✅ with its session note, `03_CODIGO_MAP.md` gains the `6b`
  block and the file status row, and the task file carries its Result (including the
  deviation: the helpers live in the app crate because §7 allows no new core file).
- No value of `06`, no invariant and no network/gameplay decision moved; `M-10`, `W7-1`,
  `M-6c` and every other unit keep their state. Next unit in board order is `7a-1`.
- CI: `Rust CI` run `48046403423` on `1066412` is green in all sixteen jobs; the first
  run (`48042247764` on `f09fe2e`) was red with 12 clippy errors of the new surface and
  one real bug — `distance_value(f32::INFINITY)` returned 0 (full volume) instead of
  `SILENT_DISTANCE` — both fixed in `1066412`. Build downloaded as
  `v0.0.17_2026-12-08_run-48046403423`.

## [3.9.0] — 2026-12-08
- `PD-3` resolved by the user: **phases 2–4 are authorised**, recorded as **`D-49`**. The game
  waves of `tareas/00_ORDEN_IMPLEMENTACION.md` §2 are open from this session; the row is removed
  from `07_DECISIONES.md` §2, `02_TAREAS.md` §10 marks the block resolved and §5 carries the new
  state, and the global-gate line of the wave document names the authorisation.
- Nothing else moves: one session = one task, every task keeps its dependencies and its §7 scope,
  no dependency is added and no test is relaxed. `W7-1` stays ⛔ on the missing Windows 7
  environment and is still required before `M-10` and `REL-01`; `M-6c` (`PD-5`) and `10c`
  (`PD-4`) stay blocked.
- First startable unit is now **`6b`** (positional audio; `M-8` ✅). This session started no
  implementation task.
- Documentation-only session: guide MINOR only. The repo stays at `0.0.16`; the next
  implementation session resyncs `docs/guide/VERSION` (`3.8.0`) with `GUIDE_VERSION`.

## [3.8.1] — 2026-12-07
- Session report: the first **startable** unit after the closed parity gate is `W7-1`, and it is
  **⛔ blocked on its environment**. Walked in board order: `M-6c` ⛔ (`PD-5`), `M-10` needs
  `W7-1` ✅ plus the user's authorisation, phases 2–4 behind `PD-3`, `REL-01` needs `20` and
  `W7-1`; only `W7-1` has every dependency ✅.
- `W7-1` needs a real Windows 7 SP1 x64 machine or VM with OpenGL 2.1 and human evidence
  (screenshots, `openstrike.log`, `crash.txt`, build number and updates). The session machine is
  Windows 10 and no such VM exists, so **no checklist item ran and nothing is claimed as
  verified**; `02_TAREAS.md` §8 marks the row ⛔ and §10 records the missing environment as an
  open block. The build to test (`v0.0.16_2026-12-07_run-47777151661`, commit `7a1e638`, `exe`
  sha256 `0542f256…7bcae3`) and the fill-in environment/checklist tables are in the task file
  (§14a) so the user can run it and paste the evidence back.
- No repository file, code, test or workflow changed: this is a documentation-only session, so
  the guide PATCH moves and the repo stays at `0.0.16`. `docs/guide/` is still `3.8.0` and the
  next implementation session resyncs it with `GUIDE_VERSION`.

## [3.8.0] — 2026-12-07
- `PD-6` resolved by the user as **option A**, recorded as **`D-48`**. New task `M-9b`
  (`tareas/fase0/M-9b_medicion_h13.md`) authorises the measurement: it may **add**
  `legacy-c/tests/bench.c` and one CMake target (the frozen sources are compiled, never
  edited) and a `--bench` flag in `crates/openstrike/src/main.rs`. Tick and frame time
  compare the CPU loop on both sides; the renderer is excluded and GPU frame pacing stays
  with `V-12`.
- `M-9b` implemented and measured (repo `0.0.16`): `H-13` on the **target hardware**
  (i3-330M @ 2.13 GHz, 4 GB RAM, Windows 10 19044), 7 runs per side — median **2.698 µs/tick**
  Rust vs **6.549 µs/tick** C (**0.41×**) and **2.641 µs/frame** vs **6.487 µs/frame**
  (**0.41×**), against the 1.10× threshold. Both binaries print the same final state
  (`pos (-240, 0, -240)`, `yaw 2151.16796875`), which is what makes the comparison valid.
  Table and method in `08_HIPOTESIS_PRUEBAS.md` §2.
- **Parity gate closed: `M-9` is ✅** (items 1–5 and 7 checked; item 6's "playable by the
  user" remains a manual check). The global gate of `D-36` now leaves `PD-3` (authorisation
  of phases 2–4), `W7-1` and `M-10` as the next steps, and this session started none of them.
- `PD-6` is removed from `07_DECISIONES.md` §2; `02_TAREAS.md`, `03_CODIGO_MAP.md` and the
  `M-9` file carry the new state.

## [3.7.0] — 2026-12-07
- Session report: **no executable task is startable.** `M-6c` is ⛔ (`PD-5`), `M-10` and
  `W7-1` need `M-9` ✅, and phases 2–4 plus `REL-01` sit behind the global gate of
  `02_TAREAS.md` §2; the only open unit in the project is parity gate item 5 of `M-9`.
- `M-9` stays 🟡 because `H-13` has no **C-side** instrument: `openstrike --selftest` prints
  `us/tick` for the Rust build headless, but `legacy-c/src/main.c` keeps `SDL_GetTicks64`
  only for its accumulator and prints no tick or frame time, and `legacy-c/tests` are
  regression harnesses with no timing. A frame time is missing on both sides (`gl-smoke`
  counts frames, it does not time them). A bench would be a new file under `legacy-c/**`,
  which is frozen and outside §7 of the task.
- New open decision `PD-6` (three exits: a measurement task `M-9b` with a read-only C bench
  and a Rust frame loop, a tick-only out-of-tree comparison with frame time deferred to
  `V-12`, or numbers from the user's own run). The block is recorded in `02_TAREAS.md` and in
  the `M-9` task file.
- Finding `F-37`: `Cargo.lock` is not tracked (absent from `git ls-tree HEAD` and from the
  whole history) while every cargo step of `ci.yml` passes `--locked` and `docs/BUILD.md`
  calls the lock file a source of truth. Recorded in `03_CODIGO_MAP.md`, not fixed here.
- Verified this session: guide `VERSION` 3.6.1 and repo `GUIDE_VERSION` 3.6.1 (same MAJOR);
  branch `main` at `3bbaad4`, equal to `origin/main`, so the checkout is not behind; CI run
  `47729188974` green on that commit; the working tree clean except the untracked lock file.
  The repository is untouched: `docs/guide/` keeps `GUIDE_VERSION` 3.6.1 until a repo task
  adopts this version, so `version-check` stays green.

## [3.6.1] — 2026-12-07
- `I-2` implemented (repo `0.0.15`): the optional local toolchain is documented and checked, never installed. `docs/BUILD.md` carries the pinned versions, one command per target (Linux, Windows 10/11 through vcpkg, the Windows 7 cross build) and the local command of every CI job; `scripts/bootstrap.sh` / `scripts/bootstrap.ps1` print `ok`/`MISS`/`todo`/`warn` per item with the command to run yourself, and `--checks`/`-Checks` runs fmt, clippy, the workspace tests, the release `no_alloc` test, `cargo deny` and the version check. `cargo check-all` joined `cargo win7` in `.cargo/config.toml`.
- Proved as §11 asks by removing a dependency: with `cargo` off `PATH`, `--checks` reports four `FAILED` steps and exits 1 while `scripts/check_version.sh` still runs; the plain report exits 0 on this machine and names the three Windows-7-only tools and the three optional ones that are missing. The scripts call no package manager and never ask `rustup` to install anything.
- `02_TAREAS.md` (I-2 ✅), `03_CODIGO_MAP.md` (status row) and the task file's Result updated. `GUIDE_VERSION` and `docs/guide/VERSION` follow this PATCH (no task, decision or system was added to the guide); the `version-check` job stays green.

## [3.6.0] — 2026-12-06
- `I-1` implemented (repo `0.0.14`, commit `edab0a6`): the gates the compiler cannot give are required in CI. Job `asan` rebuilds `std` with `-Zsanitizer=address` and runs the whole `openstrike` crate under Xvfb + Mesa (`halt_on_error`, leak detection on, `LSAN_OPTIONS` naming system libraries only); `app/tests/gl_asan.rs` drives every buffer of the GL wrappers (vertex buffer, texture, both shader sources with their 1 KiB info logs, draw, framebuffer readback). Job `no-alloc` runs the allocation harness in **release**, and `miri` now covers `--lib --tests`, i.e. every module of the core. Both are `needs` of `summary`, so they are required.
- New `.github/workflows/fuzz.yml` (Mondays 03:00 UTC and `workflow_dispatch`, 600 s and `rss_limit_mb=2048` per target, the matrix read from `fuzz/fuzz_targets/*.rs`, crashing input uploaded as `fuzz-crash-<target>`), `scripts/new_fuzz_target.sh`, `docs/QUALITY.md`, and the fuzz rule of `04_REFERENCIA_C99.md` §12: a decoder without a fuzz target is an incomplete task.
- Every gate was proven to fail on the throw-away branch `i1-proof` (never merged): a `Vec::push` in `PhysPlayer::tick` makes `no-alloc` fail with *10 000 heap allocation(s)* and a byte past a stack buffer makes ASan report `stack-buffer-overflow` in `gl_asan` (run `47653337329`); a panic in `fuzz_map_load` makes `fuzz.yml` report `libFuzzer: deadly signal` and write `crash-102580ad…` (run `47653340715`).
- `02_TAREAS.md` (I-1 ✅), `03_CODIGO_MAP.md` (I-1 block, status rows and the `gl_asan`/workflow/script files), `08_HIPOTESIS_PRUEBAS.md` (H-18 now required) and the task file's Result updated. Repo `GUIDE_VERSION` and `docs/guide/` follow this MINOR (3.6.0).

## [3.5.2] — 2026-12-06
- `M-9` implemented (repo `0.0.13`, commits `e7a5623`…`3d42a21`, CI run `47646361853`): `main.rs` ports the loop of `main.c` (init/shutdown order, 250 ms clamp, event-driven input, SPACE edge consumed after the tick, camera from `view_height`, penetration push on spawn), `platform/file_log.rs` adds `openstrike.log` + `crash.txt`, and `--version`/`--selftest` are wired into `ci.yml` (commit and toolchain through `option_env!`, the self-test into `wine-smoke`).
- The task stays 🟡 on purpose: parity gate item 5 (H-13, Rust vs C on one machine, three runs) is the only open item, because the session could only build on GitHub; `openstrike --selftest` prints `us/tick` and is the instrument. Items 1–4, 6 and 7 are done, including the README rewrite (the stale-README `F-32` label is closed).
- `02_TAREAS.md`, the task file, `03_CODIGO_MAP.md` (Part B `M-9` block and status rows) and `08_HIPOTESIS_PRUEBAS.md` (H-13 blocked with its instrument, H-18/H-19 CI evidence) updated.
- Repo `GUIDE_VERSION` and `docs/guide/VERSION` follow this PATCH (3.5.2); the `version-check` job is green with the new `0.0.13`.

## [3.5.1] — 2026-12-05
- `M-6d` closed: `collision::resolve_penetration` pushes a box that overlaps the map out through the nearest face (`F-32`), `PhysPlayer::resolve_penetration` applies the push, filters the velocity and re-probes the floor, and the tick keeps the frozen behaviour so the 14 `physics_step18` traces are untouched. Only a face the box straddles counts, so a correction is bounded (a wall by `2 · PLAYER_RADIUS`) and cannot tunnel a player standing next to a thin brush through it; the first CI run of the task proved that rule necessary.
- `03_CODIGO_MAP.md` Part B gains the `M-6d` block (API, box model, depth per face, bounds, tests) and the status table row for `tests/penetration.rs`; the findings log closes `F-32`.
- Task `M-6d` §6 still names `(-100, 0, 0)` as the spawn inside the 32 u box: `M-6b` moved that box to `x ∈ [−220, −188]`, so the point is open floor and the tests use the real geometry. Recorded in the task's Result.
- Findings: `03_CODIGO_MAP.md` uses the labels `F-31` and `F-32` twice each for unrelated items (only the `F-32` closed here was updated); the `fmt` job still reformats before checking.
- CI: `Rust CI` run `47521063365` on `b262841` is green in all twelve jobs; build downloaded as `v0.0.10_2026-12-05_run-47521063365`.

## [3.5.0] — 2026-12-05
- `M-6b` closed: the 32 u box of the test room moved 104 u west, to `x ∈ [−220, −188]` with `z ∈ [−16, 16]` (along `x`, not along the `z` band the task proposed: the complete waypoint graph crosses every `z` band at that `x`, and the frozen `legacy-c/tests/physics_test.c` climbs the box walking west from the origin, so it must stay on the `z = 0` line).
- New guard `every_waypoint_edge_is_walkable_at_floor_level`: every one of the 36 waypoint edges is walked at floor level with the real tick; it fails on the old asset (CI run `47507721846`) and passes on the new one.
- `physics_step18_golden.json` re-distilled from the `golden-traces` artifact of run `47508892215` (only `step_32u_box` changed); `collision`, `map` and `astar` traces verified identical.
- Findings: the `map_sala_prueba` dump of `golden-check` is not valid JSON (stray comma in `legacy-c/tests/golden_dump.c`), and the `fmt` job runs `cargo fmt --all` before `--check`, so it reformats instead of verifying.

## [3.4.0] — 2026-12-05
- New tasks `M-6c` (head clearance, `F-31`, blocked by `PD-5`) and `M-6d` (positional resolution, `F-32`), both after `M-6b`.
- Open decision `PD-5`: block the movement or auto-crouch when the box does not fit; recommendation is to block.

## [3.3.0] — 2026-12-05
- New task `M-6b` (phase 0): move the 32 u box of the test room off the corridor so the waypoint edge `3 ↔ 4` is walkable again after `D-47`, regenerate the fixtures from CI, and add the guard test that every waypoint edge is walkable.
- Findings `F-31` (no head clearance while walking) and `F-32` (no positional resolution at rest) recorded: both are C defects reproduced on purpose by the parity port, both open and unowned.

## [3.2.0] — 2026-12-04
- `D-47`: the user resolved `PD-1` — `SV_STEPSIZE` stays at the **18** u of `06`; the `32` of `origin/main` is not ported. The PD-1 row is removed from `07_DECISIONES.md` §2 and the block table of `02_TAREAS.md` records the resolution.

## [3.1.0] — 2026-12-02
- Added the versioning system (`10_VERSIONES.md`, `VERSION`, this file) and decision `D-45`.
- Added task `VER-01` (phase 0) that creates the repository and builds-folder side of the system; `M-0` now depends on it. Executable tasks: 79; total units: 95.
- Replaced every path placeholder (`<GUIDE>`, `<REPO>`, `<BUILDS>`, `<CORE>`, `<APP>`, `<NET>`) with the real Windows paths of the three folders.
- The automatic build download now goes through `scripts/download_build.sh` and a versioned folder `v<game-version>_<date>_run-<id>` with a `BUILD.json` manifest.
- Session protocol: read the three versions at the start, report them at the end, bump versions at task close.
- Pinned-nightly decision renumbered from `D-45` to `D-46` (taken by `M-2`).

## [3.0.0] — 2026-11-30
- Complete rewrite in English, migration from C to Rust, Windows 7 target, GitHub-Actions-only builds.
- 20 corrections of the previous guide (see `MIGRACION.md` §3).
- New tasks `M-0` … `M-10` and `W7-1`; `I-1` and `I-2` rewritten for Rust.

## [2.0.0] — earlier (retroactive)
- Spanish guide for the C99 code base (`openstrikeguia v2`), 82 task units.
