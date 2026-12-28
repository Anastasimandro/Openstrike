# CHANGELOG

## [0.0.78] — 2026-12-28
- First-person hands: bare skin from the fingertips to a turned cuff with a jacket sleeve over the forearm and shaded knuckles (our own shapes); guide 3.10.50.
- Landing dip: touching down from a jump drops the viewmodel, noses it down and springs it back.

## [0.0.77] — 2026-12-28
- LAN lag compensation: the host judges a client shot against where that client saw the others (up to 250 ms back); guide 3.10.49.

## [0.0.76] — 2026-12-27
- First-person weapons with more relief: rounded edges, reflecting metal and painted detail (shadows between parts, lit edges, grooves, ports, screws), made at load from our own shapes.
- New knife: two-tone blade with saw back, ribbed handle and lanyard ring.
- About 4 MB more video memory and a slightly costlier frame and load; guide 3.10.48.

## [0.0.75] — 2026-12-26
- Field of view is a setting (Video menu): game 70–110 (default 90, measured across 4:3 as in CS, narrower than before: about 106 gives the old view) and weapon 54–68 (default 54).
- First-person framing, gloves, materials and several weapons (knife, C4, AK, M4, USP, Glock, P90, AWP) brought closer to CS:S with our own models; arms never show their cut end at any field of view.
- Weapon drawing is indexed with packed vertices: about 2.5 MB instead of 15 MB and roughly 2.5 times faster in software rendering; guide 3.10.47.

## [0.0.74] — 2026-12-26
- Fingers are animated (skinned on the GPU): grab, slap and charging-handle poses on reload, shell loading, trigger pull and closing on the grip when drawn.
- Every weapon has its own model; bare forearms and brown fingerless gloves, a small procedural texture (worn metal, wood, suede, skin) and worn metal edges; guide 3.10.46.

## [0.0.73] — 2026-12-26
- First-person hands remade: one smooth surface with separate jointed fingers, palm and thumb, baked ambient occlusion, stitched fingerless gloves, wrist straps and creased sleeves; guns sit a little higher so the hands show; guide 3.10.45.

## [0.0.72] — 2026-12-25
- First-person weapons and hands (own models, CS:S-like), muzzle flash, tracer, cases, recoil, sway, draw and magazine reload animations, auto-reload when empty; guide 3.10.44.
- Fixed: offline fire rate was not limited without a practice target.

## [0.0.71] — 2026-12-25
- Pistols, bolt-action snipers and pump shotguns fire one shot per click; guide 3.10.43.

## [0.0.70] — 2026-12-25
- Hit marker: an X around the crosshair that pops and fades when your shot hurts, white for a hit and larger and red for a kill (offline and LAN host).
- Network: shots that arrive slightly early (jitter) are no longer dropped; guide 3.10.42.

## [0.0.69] — 2026-12-25
- Shooting: bullets hit and damage players, in the offline match (against a practice dummy) and in LAN (the host decides); dead players come back after 3 s; recoil and crouch accuracy apply; offline fire spends ammo and R reloads.

## [0.0.68] — 2026-12-24
- Network: events (fire, reload, switch) of a client that joined a running match were dropped as out of the tick window; guide 3.10.40.

## [0.0.67] — 2026-12-24
- `download_build.sh`: downloads the run of `HEAD` only and cleans up after a failed download; guide 3.10.39.

## [0.0.66] — 2026-12-24
- `14b-2`: MD2 player models. New `core/src/md2.rs`: safe bounds-checked MD2 v8
  parser (header, skins, texture coordinates, triangles, frames) with
  `MD2_MAX_*` caps, finite/positive frame scale and translation, MD2→game axis
  mapping, four clips (`idle`, `run`, `shoot`, `die`),
  `select_animation(speed, shooting, hp)` (dead → die, shooting → shoot, speed
  > 20 u/s → run, else idle) and `frame_pose(animation, tick)` at 64 Hz (idle 16,
  run 6, shoot 5, die 8 ticks/frame; looping clips wrap, die holds its last
  frame), `Md2Error` on every malformed input. New `app/src/renderer/md2.rs`:
  inline GLSL 1.20 shader, one dynamic float buffer (18,432 floats = 72 KiB),
  flat face normals, CPU frame blending, one draw call per model with its own
  matrix and CT/T team colour, no VAO/UBO/texture, placeholder fallback for a
  missing or corrupt model. New generated original-GPLv3 assets
  `assets/models/player_{ct,t}.md2` (144 vertices, 72 triangles, 12 frames) and
  `assets/models/README.md`. New `core/tests/md2.rs` (10 tests including
  truncation/random-byte safety and 0 allocations), fuzz target `fuzz_md2` with
  corpus and 60 s CI step, `md2` in the Miri matrix and a `gl_smoke` model block
  (both models load, 1 draw call per model, four animations painted and
  different, ten models = 10 draw calls and 0 allocations over 30 frames,
  corrupt file → placeholder, memory below 1 MiB). `pub mod md2` lines, tests,
  `gl_smoke.rs`, `fuzz/Cargo.toml` and `ci.yml` are bookkeeping/tests outside
  §7. `main.rs` wiring stays open; no value of `06`, invariant, tick rate or
  frequency moved.

## [0.0.65] — 2026-12-24
- `14b-1`: remote interpolation. New `core/src/net/interpolate.rs`:
  `REMOTE_RENDER_DELAY_MS` 100 ms (provisional H-05) = `REMOTE_RENDER_DELAY_TICKS`
  6.4 at 64 Hz; `RemoteRenderClock` records only newer snapshot ticks with
  wrap-safe `u32` comparisons and turns snapshot ticks plus injected
  milliseconds minus the delay into `RenderTick { tick, fraction }` (never the
  local renderer's `alpha`); `InterpolatedPose { pos, yaw, pitch }` in degrees;
  linear `interpolate_position`, shortest-path `interpolate_angle_deg` across
  `±180°`, `interpolate_between` and `interpolate_at` over `RemotePlayer`
  (before the oldest snapshot keeps the oldest pose, with no next snapshot
  keeps the last pose, no extrapolation). Fixed `Copy` values, no `unsafe`, no
  allocations. New `core/tests/interpolate.rs`: 10 tests (clock delay and wrap,
  linear continuity, shortest angles and seam, no extrapolation, 20 Hz
  snapshots smooth at 64 Hz, property tests for the angle seam and tick wrap,
  1,000 cycles at 0 allocations with Miri cut to 8). `pub mod interpolate` +
  re-exports in `core/src/net/mod.rs` and the `interpolate` Miri matrix entry
  are bookkeeping outside §7. Renderer/client wiring stays open; no value of
  `06`, invariant, tick rate, frequency or wire format moved.

## [0.0.64] — 2026-12-24
- `13e-1`: app network loop wiring (host and client). New
  `net/src/match_loop.rs`: fixed-array `HostMatch` (handshake poll, `SessionGlue`
  joins/leaves and announcements, `InputQueues` + per-slot `PhysPlayer` physics,
  20 Hz `SnapshotScheduler`/`build_snapshot`/`SnapshotHistory`, `Validator` +
  `EventWindows` over channel-0 `PKT_EVENTO`, accepted event broadcast,
  `Correction::NextSnapshot` by immediate snapshot, `ReasonLog`/counters exposed)
  and `ClientMatch` (`ClientInput` 30 Hz, `Prediction`/`Reconciler` at 64 Hz,
  `RemotePlayer` per remote slot, `EventSeq`/`EventWindows` and fixed sent-event
  echo matching for accepted local events, counters and `NetStats`).
  `HostSession`/`ClientSession` gained the minimal match poll/send/flush/stats
  surface (`MatchPacket`, `poll_match`) with the existing `service` path intact
  and `SessionGlue::from_host`/`sync_match` for hand-off. App: `MultiplayerScreen`
  hands off accepted host/client sessions (`MatchHandoff`) and clears the token;
  `main.rs` enters `Game` on the same map, runs the host/client frame service
  outside the 64 Hz tick, preserves offline `Play`, wires fire/reload/switch
  through the existing core APIs/event path, writes the HUD from the
  predicted/reconciled or authoritative state, handles Backspace/disconnect
  cleanly, and adds an off-by-default once-per-second token-free summary log
  (F2). New `renderer/remote.rs` draws fixed world-space placeholders (one shape
  batch, no texture/new GL object, zero allocations) at the latest remote pose.
  Tests: new `net/tests/vertical_slice.rs` headless loopback over `127.0.0.1`
  proving connect, match, movement/jump, 30 Hz input, 20 Hz snapshots,
  prediction/reconciliation within 1.0 u, no wall crossing, remote state,
  accepted/rejected events, HUD coherence, leave/disconnect and zero-allocation
  deterministic steps; new `multiplayer_screen.rs` hand-off test; `gl_smoke.rs`
  extended with remote placeholder draw-call/allocation/no-GL-object checks and
  two unit tests in `renderer/remote.rs`. No value of `06`, invariant, tick
  rate, frequency or wire format moved; no dependency added. Follow-up fix from
  the two-instance smoke: `Transport::poll`/`service` ignore transient UDP
  peer-reset socket errors (`ConnectionReset`, `ConnectionRefused`,
  `ConnectionAborted`, `TimedOut`, `Interrupted`, `WouldBlock`), so a client
  closing its socket without waiting for the ENet disconnect (Windows
  `WSAECONNRESET` 10054) never kicks the host out of the match; ENet releases
  the gone peer by timeout and the host keeps serving.

## [0.0.63] — 2026-12-23
- `14a`: remote state. New `core/src/net/remote.rs`: `RemotePlayer` keeps a
  fixed ring of 3 `RemoteSnapshot` entries (`server_tick`, `pos`, `vel`, `yaw`,
  `pitch`, `hp`, `flags`, `alive = hp > 0`; team/slot identity stays with the
  `Session` of `13b-1`, snapshot wire format unchanged). Insertion is ordered
  by tick with wrap-safe signed `u32` differences: duplicate ticks, snapshots
  older than the stored window and invalid `PlayerState`s are discarded, an
  out-of-order snapshot inside the window is inserted in tick order and the
  oldest entry is overwritten when the ring is full. `pose_at(tick)` returns
  the stored snapshot at or before `tick` (oldest before the window, newest
  after it; no interpolation or extrapolation until `14b-1`) and `latest()`
  returns the newest. Injected milliseconds (`record(..., now_ms)`,
  `advance_time(now_ms)`) freeze the last pose and mark the player unstable
  after `REMOTE_UNSTABLE_MS` 500 ms without an accepted snapshot
  (`is_unstable`/`is_frozen`), cleared by a newer accepted snapshot. Tests: 6
  in `core/tests/remote.rs` (3-entry bound, field mapping and `pose_at`,
  duplicate/old discard and tick-ordered reinsertion, `u32` wrap, 499/500 ms
  freeze/unstable and recovery, invalid states and 1,000 cycles at 0
  allocations); `remote` in the Miri matrix. One-line bookkeeping outside §7:
  `pub mod remote;` + re-exports in `core/src/net/mod.rs` and the `remote`
  entry in the `ci.yml` Miri matrix. No value of `06`, invariant, tick rate or
  frequency moved.

## [0.0.62] — 2026-12-23
- `13d-2`: host validation. New `core/src/net/validate.rs`: pure checks over
  `HostView`/`PlayerView` for all eight `PKT_EVENTO` actions (`check_fire`,
  `check_reload`, `check_switch`, `check_grenade`, `check_plant`, `check_defuse`,
  `check_buy`, `check_radio`), `Validator` with fixed per-player, per-event-type
  rate windows (`EVENT_RATE_MAX` [32, 4, 8, 8, 4, 8, 16, 1], 64-tick windows,
  Radio 128 ticks), fire interval `ceil(3840 / rpm)` from the weapon table, 26-tick
  grenade lock and 4-per-round limit, bounded 64-entry `ReasonLog` (newest kept,
  dropped counted), `ValidationCounters` and no automatic ban. A rejection applies
  nothing, leaves accepted-action timers unmoved and returns
  `Correction::NextSnapshot { host_tick }`, which carries no hidden state. Wire
  mapping and TUNING constants documented in `multiplayer/03` §8.1: Buy item `0–32`
  `WeaponId` index and `33–41` `Equipment::ALL` index (knife/C4 `NoSlot`), quantity 1
  for weapons and `1..=4` for equipment with total price checked, Radio messages
  `0..8`, Fire mode `0..=1`, Defuse flag `0/1` with range 80.0 u and 320/640 ticks
  with/without kit; knife swings without ammo, C4 refused; reload without reserve
  rejected; switching cancels a reload as in `8c`/`8d`. Tests: 17 in
  `core/tests/validate.rs` (one per §8 row, §10 acceptance criteria, rate limits,
  bounded log and counters, no ban, host-tick state, no hidden info, wire/helper
  tables and 50 cycles at 0 allocations). One-line bookkeeping outside §7:
  `pub mod validate;` + re-exports in `core/src/net/mod.rs` and the `validate` entry
  in the `ci.yml` Miri matrix. No value of `06`, invariant, tick rate or frequency
  moved.

## [0.0.61] — 2026-12-18
- `13d-1`: event protocol. New `core/src/net/events.rs`: `Event` with the 8 B
  `PKT_EVENTO` header (`tipo`, `seq`, `tick_cliente`, `evento`) and the eight payloads
  of `multiplayer/03` §6 (`Fire` 2 B, `Reload` 0 B, `Switch` 1 B, `Grenade` 5 B,
  `Plant` 0 B, `Defuse` 1 B, `Buy` 2 B, `Radio` 1 B; 13 B maximum), little-endian
  `encode_into`/`decode`, `EventError` (`Wire`, `UnknownEvent`, `WrongLength`),
  `EventSeq` (per-player, per-session counter from 0, wrapping `u16`) and
  `EventWindows` (fixed 64-event bitmap window per remote slot: duplicates inside the
  window discarded, old seqs outside it late, unseen out-of-order seqs inside the
  window accepted once, `tick_cliente` outside the 128-tick window discarded without
  replay, wrong length/unknown event/malformed bytes discarded and counted). All
  events travel on reliable channel 0 (`EVENT_CHANNEL`, `PacketType::Event.channel()`);
  the payload table carries no position and no client-computed damage.
  `core/src/net/protocol.rs` adds `EVENT_HEADER_LEN` 8, `EVENT_MAX_LEN` 13,
  `EVENT_CHANNEL`, the `EVENT_*` ids and payload lengths. Tests: 13 in
  `core/tests/events.rs` (golden bytes of all eight events, round trip, wrong lengths,
  unknown event, channel 0, sequence counter and wrap, duplicate/late/out-of-order
  window, large jump, `u16` wrap, tick window with `u32` wrap, malformed and slot
  rejects, `remove_player`, 1,000 cycles at 0 allocations) and 4 unit tests in
  `events.rs`. New fuzz target `fuzz_decode_event` with 4 corpus seeds and its 60 s
  `ci.yml` step; `events` added to the Miri matrix. One-line bookkeeping outside §7:
  `pub mod events;` + re-exports in `core/src/net/mod.rs`, the `fuzz_decode_event` bin
  in `fuzz/Cargo.toml` and the `ci.yml` Miri/fuzz entries. No value of `06`,
  invariant, tick rate or frequency moved.

## [0.0.60] — 2026-12-18
- `13c-3`: reconciliation. New `core/src/net/reconcile.rs`: pure `decide(prediction,
  header, local_state) -> ReconcileDecision` implements the decision table of
  `multiplayer/04` §6 (`Waiting` for `lastInputTick == 0`, `Discarded` for a future
  `lastInputTick` or invalid header/local state, `NoHistory`, `Ignore { error }` below
  `RECONCILE_THRESHOLD` 1.0 u and `Resimulate { error }` at or above it). `Reconciler`
  wraps the 128-tick `Prediction` ring of `13c-2` and `ReconcileCounters`
  (`corrections` = re-simulations plus snaps, `snaps`, `ignored`, `discarded`,
  `errors`, `mean_error`, `max_error`). An error ≥ 1.0 u starts from the host position,
  velocity and flags at `lastInputTick` (internal timers from the predicted player,
  since the 31 B snapshot does not carry them) and re-simulates the stored inputs to
  the current tick (`phys_input_from_cmd` + `PhysPlayer::tick` at `TICK_DT`, wrapping
  ticks supported); a missing input or failed replay snaps to the host state without
  smoothing. A successful correction rebuilds the ring (except when a held jump edge
  cannot be reproduced by a fresh `Prediction`). Tests: 12 in `core/tests/reconcile.rs`
  (micro-error ignored, threshold, replay convergence, `lastInputTick == 0`,
  future/invalid discards, no-history and overwritten-history snap, missing-input snap,
  counter sequence, `u32` wrap across replay, simulated host/client pair with injected
  loss and reordering converging, 1,000 cycles at 0 allocations) and 3 unit tests in
  `reconcile.rs`. One-line bookkeeping outside §7: `pub mod reconcile;` + re-exports
  in `core/src/net/mod.rs` and the `reconcile` entry in the Miri matrix of `ci.yml`.
  No value of `06`, invariant, tick rate or frequency moved.

## [0.0.59] — 2026-12-18
- `13c-2`: local prediction. New `core/src/net/predict.rs`: `Prediction` keeps the local
  `PhysPlayer` and a fixed 128-entry ring of `PredictionEntry { tick, pos, vel, input }`
  (`PREDICTION_HISTORY_LEN` 128). `predict(cmd, &Map, &Broadphase)` validates the 17 B
  `InputCmd` of `13c-1`, rejects a tick that is equal to or older than the last one with a
  wrapping signed difference, runs the same 64 Hz `PhysPlayer::tick` as the host at
  `TICK_DT` and stores the result, overwriting the oldest slot on wrap and counting it in
  `overwritten`; invalid or out-of-order commands are counted in `rejected` and leave the
  player and the ring untouched. `state_at(tick)` and `input_at(tick)` return the entry
  only when the stored tick matches. `phys_input_from_cmd(cmd, jump_held_before)` maps the
  command to `PhysInput`: world-space wish normalised like `Look::wish`, bit 0 as the jump
  edge (held state), bits 1–2 crouch and walk, fire/reload/use ignored. The local render
  reads `player()`/`pos()`/`vel()` at once with no host, snapshot or wait; damage, death,
  economy and rounds are not predicted. Tests: 12 in `core/tests/predict.rs` (movement
  without host, 128-tick ring and overwrite counter, lookup gaps, `u32` wrap with order
  check, bit-identical host `tick`, invalid/out-of-order commands, fire/reload/use flags
  ignored, held jump as one edge, `ClientInput` commands driving the prediction, 0
  allocations, `H-19` hash `0xAAC8_B3A8_9597_99F8`, stored entry bits) and 4 unit tests in
  `predict.rs`. One-line bookkeeping outside §7: `pub mod predict;` + re-exports in
  `core/src/net/mod.rs` and the `predict` entry in the Miri matrix of `ci.yml`. No value of
  `06`, invariant, tick rate or frequency moved.

## [0.0.58] — 2026-12-18
- `13c-1`: client input. `core/src/net/protocol.rs` adds `INPUT_RATE_HZ` 30,
  `INPUT_ANGLE_SCALE` 100 and the ×100 helpers `encode_yaw_x100` (wraps into [-180, 180))
  and `encode_pitch_x100` (clamps to `i16`). New `core/src/net/client_input.rs`: `InputClock`
  (exact 30 Hz accumulator driven by injected microseconds: 300 sends over 10 s, no drift,
  no `f64`), `LocalInput`, `ClientInput` (connected gate, monotonic `u32` local tick with
  wrap, 128-entry prediction ring, `poll` builds `InputCmd` / encodes 18 B `PKT_INPUT` with
  type `0x02` / stores the copy / counts the send, `history_at`, `last_sent`,
  `sent_commands`, `pending_sends`) and `ClientInputError`. Channel 1 stays sequenced
  unreliable through `Transport::send_realtime`. Finding: the app client loop cannot reach
  the private `ClientSession` of `ui/multiplayer_screen.rs` (not in §7), so the socket send
  stays for a task allowed to touch that file. One-line bookkeeping outside §7:
  `pub mod client_input;` + re-exports in `core/src/net/mod.rs`. Tests: 10 in
  `core/tests/client_input.rs` (including 300 sends over 10 s, 18 B round trip, stored copy
  equals sent, tick wrap, ring eviction, invalid input, angles, 0 allocations) and 4 unit
  tests in `client_input.rs`. No value of `06`, invariant, tick rate or frequency moved.

## [0.0.57] — 2026-12-18
- `13b-3`: snapshots and `lastInputTick`. `core/src/net/protocol.rs` adds the snapshot
  constants (`SNAPSHOT_HEADER_LEN` 15, `SNAPSHOT_PLAYER_LEN` 31, `SNAPSHOT_MAX_PLAYERS` 10,
  `SNAPSHOT_MAX_LEN` 325, `SNAPSHOT_FLAG_*` with reserved mask `0xF0`, `SNAPSHOT_MAX_HP`
  100). New `core/src/net/snapshot.rs`: `SnapshotHeader` (15 B: `num_players`, `round`,
  `server_tick`, `phase`, `score_ct`, `score_t`, `last_input_tick`), `PlayerState` (31 B at
  the offsets of `multiplayer/04`: id 0, pos 1–12, vel 13–24, yaw 25–26, pitch 27–28, hp 29,
  flags 30), `Snapshot` with payload `15 + N * 31` B (N = 0/1/5/10 → 15/46/170/325 B,
  ascending slot order, 325 ≤ 1,200 B, channel 1), `SnapshotHistory` (10 × 128 entries of
  28 B = 35,840 B plus a 160 B validity mask, 36,000 B total), `build_snapshot` (unicast per
  recipient: its state at `lastInputTick`, the rest at `server_tick`, current state without
  history or with a future tick), `SnapshotScheduler` (20 Hz over the 64 Hz accumulator:
  5 of 16 units per tick, 20 snapshots per 64 ticks, no drift) and `SnapshotError` (`Wire`,
  `TooManyPlayers`, `SlotOutOfRange`, `DuplicateSlot`, `OutOfOrder`, `NonFinite`,
  `ReservedBits`, `InvalidHp`, `UnknownPhase`). No `PKT_ACK_INPUT`. Tests: 10 in
  `core/tests/snapshot.rs` (header and state offsets, payloads 15/46/170/325 B, 46 B golden
  bytes, recipient checkpoint, per-client packets, malformed cases, 128-tick history, 20 Hz
  schedule, 0 allocations) and 3 unit tests in `snapshot.rs`; fuzz target
  `fuzz_decode_snapshot` with its 60 s `ci.yml` step and `snapshot` in the Miri matrix.
  One-line bookkeeping outside §7: `pub mod snapshot;` + re-exports in
  `core/src/net/mod.rs`, the `fuzz/Cargo.toml` bin entry and the `ci.yml` steps. No value of
  `06`, invariant, tick rate or frequency moved.

## [0.0.56] — 2026-12-17
- `13b-2`: input queue and application. `core/src/net/protocol.rs` adds `InputCmd` (17 B:
  `tick`, `wish_x`, `wish_z`, `yaw`, `pitch`, `flags`), the 18 B `PKT_INPUT` packet codec with
  `Reader`/`Writer` (`encode_into`/`decode`, `encode_packet_into`/`decode_packet`), the
  `INPUT_FLAG_*` constants, the reserved mask `0xC0`, `INPUT_CMD_LEN` 17 and `InputError`
  (`NonFinite`, `WishTooLong`, `ReservedBits`). New `core/src/net/input_queue.rs`: `InputQueues`
  with a fixed 8-command queue per remote player slot (1–9, host slot 0 refused), full validation
  (18 B packet, finite wish ≤ 1, reserved bits, duplicate/late tick, `INPUT_MAX_AHEAD` 128 via
  wrapping signed difference, rate limit 60 commands per 64-tick window, queue full), per-slot
  discard counters (`InputCounters`), `apply_tick` with the 4-tick repeat then zero movement and
  starvation counter, `last_input_tick` per slot for the snapshot, `remove_player`, never
  blocking and allocating nothing. Tests: 11 in `core/tests/input_queue.rs` (packet layout and
  round trip, validation, ordered application, discards and `u32` wrap, 8-entry bound, rate
  limit, 4-tick repeat and starvation, no-wait host, malformed packets, slot reset, 1,000 cycles
  at 0 allocations) and 3 unit tests in `input_queue.rs`. New fuzz target `fuzz_decode_input`
  (60 s step in `ci.yml`) and `input_queue` added to the Miri matrix. One-line bookkeeping
  outside §7: `pub mod input_queue;` + re-exports in `core/src/net/mod.rs`, the `fuzz/Cargo.toml`
  bin entry and the `ci.yml` steps. No value of `06`, invariant, tick rate or frequency moved.

## [0.0.55] — 2026-12-17
- `13b-1`: session, slots and join/leave. New `core/src/net/session.rs`: `Session` keeps the 10
  player slots (slot 0 host, slots 1–9 remote, `ENet` transient slot never counted) with
  `SessionPlayer` (id, name, team, peer, connected, alive, slot, spawn and the `Health` of `8e`),
  balanced team assignment that never changes an existing team, team spawn cycling of the map of
  `M-4`, requested-then-first-free slot on join, slot release and entity cleanup on leave, a
  fixed 16-entry `SessionEvent` queue (`Joined`/`Left`, drop counter) and read-only queries for
  slots, ids, peers, teams and free slots. A map without a spawn for the team refuses the join
  (`NoSpawn`) instead of placing the player at the origin. New `net/src/session_glue.rs`:
  `SessionGlue` mirrors the accepted and departed players of `HostSession` into `Session` on
  every non-blocking `service`; a pending handshake uses only the transient slot. Tests: 9 in
  `core/tests/session.rs` (including 1,000 cycles at 0 allocations), 9 unit tests in `session.rs`
  and 4 loopback tests in `session_glue.rs`. Module declarations and re-exports in
  `core/src/net/mod.rs` and `net/src/lib.rs` are bookkeeping outside §7. No value of `06`,
  invariant, tick rate or frequency moved.

## [0.0.54] — 2026-12-17
- `13a-4`: headless network test and C ENet 1.3.18 interop (H-16). New
  `crates/openstrike-net/tests/loopback.rs` (loopback connect, both channels, 8,000 B reliable
  reassembly, 1,201 B real-time reject at the source, clean disconnect, connect timeout,
  invalid packets discarded and counted without a panic), `tests/decoder_smoke.rs`
  (deterministic 4,000-iteration decoder fuzz smoke), `tests/interop.rs` and the CI-only
  C client `ci/interop/enet_client.c`. `ci/pins.env` pins the official ENet 1.3.18 source
  (URL + SHA-256); `.github/workflows/ci.yml` gains `net-loopback` (Linux and Windows) and
  `net-interop`, both in the summary gate. No value of `06`, invariant, tick rate or
  frequency moved.

## [0.0.53] — 2026-12-17
- `12c`: multiplayer menu. New `app/src/ui/multiplayer_screen.rs`: Choose/Create/Join pages,
  keyboard text fields (name, port, map, address, 32-hex token), `ConnectionState` and
  `ConnectionError` mapped from the `13a-2` rejections to the messages of `multiplayer/05`
  §5; Create binds `HostSession` with a `getrandom` token (shown to share, never logged) and
  an independent invite code; Join drives `ClientSession`; non-blocking `service()` polled
  once per frame. `menu.rs` adds `MenuAction::Multiplayer`; `main.rs` wires keys, Escape,
  draw and logs only IP:port. Tests: 9 unit tests in `multiplayer_screen.rs` (including
  loopback host+client with the token absent from both logs and busy-port/wrong-token
  errors), updated `menu.rs` and `main.rs` tests. App dependencies `openstrike-net` and
  `getrandom` added; no value of `06`, invariant, tick rate or frequency moved.

## [0.0.52] — 2026-12-17
- `13a-3`: send/receive packet API. New `core/src/net/wire.rs`: bounds-checked little-endian
  `Reader`/`Writer` (`u8`, `u16`, `u32`, `i16`, `f32`, `bytes`, `finish`, `written`, `remaining`)
  and `WireError` (re-exported by `protocol.rs`); `protocol.rs` adds `PacketType` (`TryFrom<u8>`,
  `as_u8`, `channel`, `is_realtime`, `minimum_len`) with the `PKT_*` constants, channels and
  minimum lengths (snapshot 15, input 18, event 8, connection 3). `openstrike-net`:
  `Transport::send_reliable(peer, kind, data)` on channel 0 and `send_realtime(peer, kind, data)`
  on channel 1 with `Packet::unreliable` (unreliable sequenced, never unsequenced), both checking
  the type byte, the minimum length and the channel; `Transport::poll()` returns `NetEvent`
  (`Connected`, `Disconnected`, `Receive { peer, kind, channel, payload }`) borrowing a fixed
  64 KiB receive buffer and discards unknown types, wrong channels and short packets; limits
  `REALTIME_PAYLOAD_MAX` 1200 and `RELIABLE_MESSAGE_MAX` 65 536 rejected at the source;
  `TransportError` gains `WrongChannel`, `TooShort`, `TooLarge`, `KindMismatch`; new
  `net/src/stats.rs` behind the default-on `net-stats` feature (`NetStats`: packets, bytes,
  discards by size/type, one-second bytes/s window). The handshake uses `PacketType::Connection`.
  Tests: 5 `wire.rs` units, 3 `stats.rs` units, 3 new `transport.rs` units, 8 loopback tests in
  `net/tests/packet_api.rs` (channels/modes, 1201 B rejected / 1200 B sent, 8000 B reassembled,
  64 KiB + 1 rejected, minimum lengths, `poll` discards, counters and bytes/s, 0 allocations for
  the codec and rejected sends, accepted send allocates only inside `rusty_enet`); core `no_alloc`
  unchanged and green. Finding: `rusty_enet` 0.4.0 `Packet::kind()` reports `Reliable` for every
  packet (`flags | !ENET_PACKET_FLAG_SENT`), so the mode test reads the `Debug` flags value.
  No value of `06`, invariant, tick rate or frequency moved.

## [0.0.51] — 2026-12-17
- `13a-2`: host, peers and handshake. New `core/src/net/{mod,protocol}.rs`: the `PKT_CONEXION`
  codec (`PROTOCOL_VERSION` 1, 52 B request with explicit little-endian fields, bounds-checked
  `Reader`/`Writer`, 3 B reply with status and assigned slot, `WireError`), the 128-bit `Token`
  with constant-time comparison and redacted `Debug` (`Token(..)`), and name validation
  (non-empty, no control characters, valid UTF-8, 31 bytes + NUL, truncation on a character
  boundary). `openstrike-net`: `Transport` now exposes `PeerId`, `TransportEvent`, non-blocking
  `service`, `connect`, `send_reliable`, `disconnect`/`disconnect_later`/`disconnect_now` and the
  explicit 5,000 ms peer timeout; new `handshake.rs` adds `HostSession` (UDP 27015 default,
  configurable port, 9 remote player slots + 1 transient slot, local client host that never
  connects to its own host, version → token → slot validation, rejections, 5 s connect/handshake
  timeouts, 3 s disconnect timeout, resource release, fixed `ConnectionLog` without the token,
  counters) and `ClientSession` (state machine driven by caller milliseconds). Each request with
  a wrong token, version or a full host gets a clear reply and an orderly disconnect. Tests: 10
  unit tests in `protocol.rs`, 3 existing `transport.rs` tests, 9 loopback tests in
  `crates/openstrike-net/tests/handshake_loopback.rs`; new `fuzz_decode_connection` target with 3
  seeds and its 60 s `fuzz-smoke` step. No value of `06`, invariant, tick rate or frequency moved.

## [0.0.50] — 2026-12-17
- `13a-1`: ENet 1.3.18 integration. New crate `openstrike-net` (`#![forbid(unsafe_code)]`,
  workspace member) with `rusty_enet = "=0.4.0"` pinned exactly and committed in `Cargo.lock`.
  `Transport::new()` binds `0.0.0.0:27015` (peer limit 10, channel limit 2),
  `Transport::bind(addr)` binds an explicit address, errors are returned as `TransportError`
  (`Bind`/`Host`) and dropping the owned ENet host releases the socket. Tests: 3 unit tests
  (default construction and drop, bind error and release after drop, ENet version 1.3.18).
  No value of `06`, invariant, tick rate or frequency moved.

## [0.0.49] — 2026-12-17
- `12b`: menu UI. New `app/src/ui/menu.rs`: `MainMenu` side panel with the four
  `MenuAction` buttons (Play, Settings, Credits, Quit), keyboard focus (arrows/WASD,
  Enter/Space, auto-repeat ignored) and mouse hover/click, a pure `MenuLayout` rebuilt
  from the drawable size so the focus survives a resolution change and the panel
  aligns at 1280×720 and 1024×768, a visible focus state, and a fixed credits overlay
  with the licences and authors. `main.rs` wires the four actions: Play loads the
  offline match, Settings opens the screen of `11` over the menu scene and returns on
  Escape, Credits opens/closes the overlay, Quit ends the loop cleanly. One shape
  batch plus cached text lines, zero allocations in steady frames. Tests: 4 unit tests
  in `menu.rs`, a key-handling test in `main.rs`, and `gl-smoke` pixel, budget and
  zero-allocation checks at both resolutions. No value of `06`, invariant, tick rate
  or frequency moved.

## [0.0.48] — 2026-12-16
- `12a`: 3D menu scene. New `app/src/ui/state.rs` (`AppState` Menu ↔ Game with
  `StateEvent::StartGame`/`ReturnToMenu`, ignoring unrelated or repeated events)
  and `app/src/ui/menu_scene.rs` (`MenuScene` allocation-free orbital camera with
  deterministic `openstrike-core` trigonometry, `MENU_SCENE_PATH` and draw-call
  budget). New light map `assets/maps/menu_scene.json` in the usual map format.
  `main.rs` starts in `Menu` with only the light scene loaded, lazy-loads the game
  map and simulation on `Enter`/`Space`, returns on `Backspace`, and keeps the
  64 Hz loop and settings untouched in `Game`. Tests: state and orbit unit tests,
  menu scene render, motion and zero-allocation frames in `gl-smoke`, and
  `menu_scene.json` in `map_validation`. No value of `06`, invariant, tick rate
  or frequency moved.

## [0.0.47] — 2026-12-16
- `11`: complete settings. New `core/src/settings.rs`: the `Settings` struct (video
  resolution/fullscreen/vsync, master and effects volume, mouse sensitivity/invert/raw,
  the 12 rebindable actions with the stable `KEY_NAMES` table, crosshair size/colour/style,
  player name/port/last IP), the own `key=value` parser and serializer, validation that
  resets out-of-range values to defaults, `rebind` with duplicate-key swap, and the atomic
  `load`/`save` of `config/settings.cfg` (temporary file + rename). New
  `app/src/ui/settings_screen.rs`: the settings panel over the game with six tabs, one
  shape batch and stack-formatted lines. `main.rs` loads the settings at start-up, opens
  the screen with ESC, applies the resolution, sensitivity, inversion and volumes, and
  saves on close and at exit; `Renderer::resize` rebuilds the perspective for the drawable
  size. New `core/tests/settings.rs` (9 tests) and the `fuzz_settings` target. No value of
  `06`, invariant, tick rate or frequency moved.

## [0.0.46] — 2026-12-16
- CI: the `miri` job is now a matrix with one job per test binary (`--lib` and
  each `--test <name>` of `openstrike-core`), so the same Miri checks run in
  parallel instead of one ~50-minute job. `docs/QUALITY.md` §3 updated.

## [0.0.45] — 2026-12-16
- `10c`: C4 bomb. New `core/src/game/bomb.rs`: `Bomb` with the states `Carried ->
  Planted -> Exploded/Defused`, the values of `06` in 64 Hz ticks (plant 3 s =
  192 ticks in bomb site A/B, timer 40 s = 2 560 ticks, defuse 10 s = 640 ticks
  or 5 s = 320 with kit), `DEFUSE_KEEPS_PROGRESS = false` (`D-42`), `validate_plant`
  (`NotTerrorist`, `Dead`, `OutsideBombSite`), `BombInput`, `BombEvents::apply`
  into `RoundInput` so `10a` ends with `BombExploded`/`BombDefused`,
  `RoundReset` reset to the T team at round start, and the explosion over
  `health::explosion_damage` (radius 500, damage 500 TUNING). `HudState` gains
  `bomb_defusing`, `bomb_progress` and `read_bomb(&Bomb)`. No value of `06`,
  invariant, tick rate or frequency moved. Tests: 11 in `core/tests/bomb.rs`
  (including 0 allocations and the `Rounds` victory integration).

## [0.0.44] — 2026-12-16
- `10b`: economy and buying. New `core/src/game/economy.rs`: the constants of `06`
  (start 800, max 16 000, win 3 250, kill 300/knife 1 500, plant 300, loss table
  1 400…3 400), `Economy` with clamped money and the loss streak, `award_win`/
  `award_loss`/`award_kill`/`award_plant`, the six `BuyCategory` tabs, `BuyItem` and
  `Equipment` (prices from the weapon table, equipment prices TUNING), `BuyConditions`,
  `BuyError`, `validate`, `buy` and `buy_weapon` over the `8d` inventory. New
  `app/src/renderer/buy_menu.rs`: the simple buy menu panel over the HUD. No value of
  `06`, invariant, tick rate or frequency moved. Tests: 10 in `core/tests/economy.rs`,
  6 unit tests in `economy.rs`, 5 in `buy_menu.rs`.

## [0.0.43] — 2026-12-16
- `7c-2`: round timer and scoreboard. `HudState` gains `round_ticks_left`, `ct_score`,
  `t_score`, `bomb_ticks_left` and `read_rounds(&Rounds)` (reads the `10a` state without
  modifying it); `format_timer` (`M:SS`, seconds rounded up) and `score_line`
  (`CT n — n T`) format on the stack with no heap. `renderer/hud.rs` draws the round timer,
  the score and the bomb timer inside the C4 panel (now 66×56), only while a phase is set.
  No value of `06`, invariant, tick rate or frequency moved.

## [0.0.42] — 2026-12-16
- `10a`: round phases and timer. New `core/src/game/rounds.rs`: the phase machine
  `Freeze -> Buy -> Active -> Post` with the times of `06` (7 s freeze, 20 s buy as the
  first 20 s of the 1:55 round, 95 s active), the five results of `06` with their winner,
  the 16-round best-of-30 score, the side swap on round 16, the `RoundReset` callback
  with `NullReset`, the fixed `RoundEvent` queue and the `HudPhase` mapping. No value of
  `06` moved; `POST_TICKS` 5 s is TUNING (no `POST` time in `06`). Tests: 10 in
  `core/tests/rounds.rs` including a full match at **0** allocations and 3 unit tests.

## [0.0.41] — 2026-12-15
- `9b`: grenade effects. New `core/src/game/grenade_effects.rs`: the six rows of `06` as
  constants (HE 350 u / 98, flash 500 u / 3 s, smoke 144 u / 18 s, fire 120 u / 40 / 7 s,
  decoy 15 s), the pure `he_damage` (linear fall-off through `8e::explosion_damage`),
  `fire_damage`, `flash_strength` (angle × distance, 0 behind the viewer or past the radius)
  and `flash_ticks` (bounded to 3 s), plus the fixed `GrenadeEffects` table of 16 smoke,
  16 fire, 16 decoy and 16 blindness slots with `activate`, `flash`, `tick`, `blocks_vision`
  (sphere test, cheap), `decoy_distracts`, `decoy_pulse` and rejection counters. `Fire` and
  `Decoy` pulse in ticks, `Blindness` fades to zero, and all state is `Copy` with no
  allocation. TUNING values: fire pulse interval 64 ticks, decoy radius 1 024 u and sound
  interval 16 ticks. New `app/src/renderer/effects.rs`: one translucent square per active
  smoke/fire/decoy projected with the frame camera plus the full-screen blindness overlay,
  all in one shape batch (one draw call) with pure `project_point`/`pixel_radius` helpers.
  Tests: `core/tests/grenade_effects.rs` (7, including 1 000 ticks at 0 allocations), 3 unit
  tests in `grenade_effects.rs` and 3 in `renderer/effects.rs`. No value of `06`, invariant,
  tick rate or frequency moved.

## [0.0.40] — 2026-12-15
- `9a`: grenade flight. New `core/src/game/grenades.rs`: `GrenadeKind` holds the six rows of
  `06` with their `duracion_s` (0/3/18/7/7/15), `Grenade` is the `Copy` state of one grenade
  (`position`, `velocity`, `kind`, `state`, `timer_ticks`) and `Grenades` is the fixed table of
  `GRENADE_SLOTS` 16 with `throw`, `throw_from_camera`, `tick`, `remove` and `clear`. The step is
  the pattern of `06`: half gravity (`SV_GRAVITY · 0.5`) on `TICK_DT`, the segment of the tick
  swept with `collision::closest_hit` so a fast grenade cannot cross a thin wall or the floor,
  then a reflection on the face normal scaled by `BOUNCE_COEFFICIENT` 0.45 with the position
  unchanged. A walkable bounce below `REST_SPEED` 30 u/s puts the grenade to rest, so it cannot
  vibrate on the floor; a full table rejects the 17th throw and counts it instead of recycling a
  live grenade. `REST_SPEED`, `THROW_SPEED` 750 u/s and `THROW_FORWARD_OFFSET` 16 u are TUNING
  values because `06` has no rest threshold and no throw speed, and `9a` has no fuse because
  `06` has no fuse row. Tests: 10 in `core/tests/grenades_physics.rs` (the parabola, the 0.45
  ratio, the rest state, no crossing of the floor or the wall at 6 000 u/s, the 16-slot cap, the
  six kinds, the `H-19` hash of 512 ticks and 16 grenades × 1 000 ticks at 0 allocations) and 8
  unit tests. No value of `06`, invariant, tick rate or frequency moved.

## [0.0.39] — 2026-12-15
- CI fix: the scheduled `Fuzz (scheduled)` run failed on `Install cargo-fuzz` with
  `error: binary cargo-fuzz already exists in destination` (run `49362711038`). The cache of
  `fuzz.yml` (and of the `fuzz-smoke` job of `ci.yml`) includes `~/.cargo/bin`, so a cache hit
  already carries the binary and `cargo install` refuses to overwrite it. Both steps now install
  `cargo-fuzz` only when it is missing. No game code, no dependency, no test and no gate
  changed.

## [0.0.38] — 2026-12-14
- `8e`: health, death and respawn. New `core/src/game/health.rs`: `Health` holds the four bytes
  of a player (`hp`, `armour`, `helmet`, `dead`); `apply_damage(&DamageResult)` spends the
  `armour_used` of `8b-2`, subtracts the damage, saturates both values and reports the death once,
  and the helmet leaves with the last point of armour. `take_damage` is the raw form and
  `apply_damage_with_hud` writes the HP and armour bars plus the flash of `7b`. `is_dead`/`is_alive`
  are the spectator API of `15`, `can_move`/`can_fire`/`can_buy` block a corpse, and
  `respawn`/`respawn_with` place the player on the `spawns_ct`/`spawns_t` of `M-4` with the rule
  values (100 HP, no armour: armour is bought by `10b`) or an explicit kit. `Team` wraps the two
  spawn lists and reports a missing spawn as `None`. `fall_damage` (580 u/s safe, linear to 100
  over 400 u/s more, armour never pays) and `explosion_damage` (max at the centre, linear fall-off,
  armour at 0.50) are the functions `9b`/`10c` call; both curves are TUNING because `06` has no
  such row. Tests: 8 in `core/tests/health.rs` (including 1 000 hits at 0 allocations) and 8 unit
  tests. No value of `06`, invariant, tick rate or frequency moved.

## [0.0.37] — 2026-12-13
- `8d`: inventory and weapon switching. New `core/src/weapons/inventory.rs`: `Slot` (primary,
  secondary, knife, grenades, C4, in the key order 1–5), `Inventory` with the five slots, the
  slot in hand and the switch timer, and `SWITCH_DRAW_TICKS` 38 (the `SWITCH_TICKS` plus the
  `DRAW_TICKS` of `8c`). `Slot::accepts` reads the category of the row of `06`, so a slot owns
  only the weapon of its group; the grenade slot accepts nothing (no `WeaponId` is a grenade,
  `9a`). Every owned weapon keeps its own `Reload` state of `8c`, so the magazine, the reserve
  and the phase survive a switch; a switch cancels the reload of the weapon left behind and
  creates no ammo. `can_fire`/`consume_round` refuse the trigger during the transition;
  `request_switch` and `validate_switch` are the host API of the network and `equip` refuses a
  weapon of the wrong category. `write_hud` fills the weapon and the ammo of `HudState`, and
  `main.rs` maps keys 1–5 and the mouse wheel to the switches (TUNING demo loadout: AK-47,
  Glock-18 and knife; `10b` replaces it). Tests: 10 in `core/tests/inventory.rs` (including the
  kept ammo, the cancelled reload and 1,000 switches at 0 allocations) and 9 unit tests. No value
  of `06`, invariant, tick rate or frequency moved.

## [0.0.36] — 2026-12-12
- `8c`: reload. New `core/src/weapons/reload.rs`: `WeaponState` (`Ready`, `Drawing`,
  `Reloading`, `Switching`) and `Reload`, a 12 B `Copy` state of the weapon, its ammo and
  the phase timer. Every phase counts simulation ticks at 64 Hz: `start()` begins a reload,
  `tick()` fills the magazine at the end of `RELOAD_TICKS[weapon]`, `cancel()` drops the
  phase after a weapon switch or a death, and `switch_to(weapon)` spends `SWITCH_TICKS`
  switching plus `DRAW_TICKS` drawing before the weapon can fire. `consume_round()` spends
  one round and returns false in every busy phase, so the state itself forbids a shot
  during the draw, the reload and the switch. The transfer moves `min(missing, reserve)`
  rounds, so a reload never creates ammo and never passes the `cargador` of `06`; a full
  magazine, an empty reserve, the knife and the C4 start no reload. `RELOAD_TICKS` holds
  one value per weapon (2.2 s pistols … AWP 237 ticks, LMGs 365; knife and C4 at 0),
  `DRAW_TICKS` 12 and `SWITCH_TICKS` 26. The timings are TUNING values that `06` leaves to
  this task (recorded in `sistemas/05_ARMAS_GRANADAS.md` §6 of the guide). Tests: 12 in
  `core/tests/reload.rs` (including the reserve that runs out and 1,000 reloads at 0
  allocations) and 5 unit tests in `reload.rs`. No `06` value, invariant or tick rate moved.

## [0.0.35] — 2026-12-12
- `8b-3`: recoil and spread. New `core/src/weapons/recoil.rs`: `RecoilPattern` holds a fixed
  array of 30 yaw/pitch increments per weapon (`RECOIL_PATTERN_MAX`); `step(k)` returns the
  accumulated offset of shot `k` of a burst, so the first shot is accurate (step 0 is zero) and
  automatic fire climbs. The AK-47, the M4A4, the Desert Eagle, the sniper rifles and the LMGs
  have their own learnable pattern; the other weapons use the one of their category, and the
  knife and the C4 have none. `spread_degrees(weapon, speed, airborne, crouched, shots)` is the
  cone: the base spread of the category plus a term of the horizontal speed (`SPEED_SPREAD_REFERENCE`
  250 u/s, `SPREAD_SPEED_SCALE` 2.5°) plus a term of the earlier shots (`SPREAD_PER_SHOT` 0.25°,
  `SPREAD_BURST_MAX` 1.5°), `SPREAD_AIR` 5° and the full speed term in the air, times
  `SPREAD_CROUCH_SCALE` 0.75 while crouched, capped at `SPREAD_MAX` 12°. `shot_direction(...)`
  applies the pattern step and a cone drawn from `xorshift32` seeded with
  `recoil_seed(server_tick, player_id)`; `Recoil` keeps the burst count and clears it after
  `BURST_RESET_TICKS` 32 idle ticks, so the pattern recovers. No `rand` crate, no `f64`, no
  allocation, no `unsafe`; the trigonometry stays on `core::math` (`libm`). The pattern and spread
  numbers are TUNING values that `06` leaves to this task (recorded in
  `sistemas/05_ARMAS_GRANADAS.md` §5 of the guide). Tests: 11 in `core/tests/recoil.rs` (first
  shot accurate, the burst climbs, same seed same direction bit for bit, different players
  different cones, movement/air/crouch spread, the recovery of the pattern, the state vs the pure
  function, every weapon usable, a broken aim, the H-19 hash of 1,000 shots and 1,000 shots at
  0 allocations) and 5 unit tests in `recoil.rs`. `no_alloc` is unchanged because the module adds
  no per-tick code. No `06` value, invariant or tick rate moved.

## [0.0.34] — 2026-12-12
- `8b-2`: damage. New `core/src/weapons/damage.rs`: `calculate(weapon, zone, distance, armour,
  helmet) -> DamageResult` is pure and total (no state, no randomness, no `f64`, no allocation).
  `HitZone` (head, body, legs): the head is the `head_damage` row of `06`, the body is
  `body_damage` and the legs are 0.75 of it, because the table already holds the "≈ 4× body"
  value, so no second multiplier is applied. Distance fall-off is one application per 500 u of a
  per-category range modifier (pistol 0.85, SMG 0.84, rifle 0.97, shotgun 0.70, LMG 0.97; knife
  and C4 none), evaluated as the whole power of every completed 500 u step plus a straight line
  inside the step, so no platform maths library is involved (Miri cannot run `libm::powf`). Armour: the `penetracion` column sets the fraction that
  reaches the health (1 → 0.50, 2 → 0.70, 3 → 0.85), the armour spends 0.5 points per absorbed
  point, a head hit is protected only with the helmet, and an armour too small for the hit
  absorbs 2 points per armour point, breaks and lets the rest through. `DamageResult` carries
  `damage`, `armour_used`, `absorbed`, `zone`, `hit_armour` and `armour_broken`; HP, death and
  respawn stay with `8e`. A non-finite distance is a no-damage result and a negative one counts as
  0. The fall-off, penetration and armour curves are TUNING values that `06` leaves to this task
  (recorded in `sistemas/05_ARMAS_GRANADAS.md` §4 of the guide). Tests: 14 in `core/tests/damage.rs`
  and 3 unit tests in `damage.rs`; `no_alloc` is unchanged because the module adds no per-tick
  code. No `06` value, invariant or tick rate moved.

## [0.0.33] — 2026-12-12
- `8b-1`: the bullet trace. New `core/src/weapons/raycast.rs`: `raycast_bullet(broadphase, targets,
  origin, direction, max_dist, ignore_id, &mut hit) -> bool` reuses `collision::closest_hit` for the
  map (broadphase grid, nearest triangle, normal and distance), adds a slab test for the player boxes
  (`PlayerBox`: id, feet, crouch flag; `PLAYER_RADIUS` half-width and the 72/36 u heights of `06`),
  and returns the nearest of both in `RaycastHit` (`kind`, `entity`, `point`, `normal`, `distance`,
  `triangle`). The map wins a tie, two boxes resolve in slice order, the shooter is skipped by
  `ignore_id`, a box the ray starts inside is not a hit, and a miss clears the hit to `NO_ENTITY` /
  `NO_TRIANGLE`. No damage, no spread, no penetration, no effects. Tests: `core/tests/raycast.rs`
  (9: wall point and normal, floor `+Y`, player id, crouch box, nearest of both kinds, short shot,
  empty map and a NaN box, 2 000 random rays equal to the brute-force grid, 1 000 traces with 0
  allocations), 3 unit tests in `raycast.rs` and a doc example. No `06` value, invariant or tick rate
  moved.

## [0.0.32] — 2026-12-11
- `8a`: the weapon table. New `core/src/weapons/{mod,table}.rs` holds the 33 entries of `06`
  (`WeaponId`: the 31 firearms, the knife and the C4), `WeaponCategory` (the seven groups),
  `WeaponData` (name, category, price, RPM, head/body damage, penetration, magazine, reserve and
  move speed; 40 B with a compile-time 64 B bound) and `const WEAPONS: [WeaponData; 33]`. The
  five VERIFIED rows of `06` are literal and a test compares all nine fields; the other 28 rows
  are public CS:GO figures marked `// TUNING`. `weapon_data`, `weapon_name`, `weapon_price` and
  the bounds-checked `weapon_data_at`/`WeaponId::from_index` never read outside the table.
  `head_damage`/`body_damage` are `u16` because the VERIFIED AWP head damage is 459, which does
  not fit the `u8` that `DatosArma` declares; no value of `06` changed. Tests: 7 in
  `core/tests/weapons_table.rs` and 3 in `table.rs`; no `no_alloc` change (no per-tick code).

## [0.0.31] — 2026-12-11
- `7c-1`: team radar and kill feed. `hud_state` gains `Radar` (the map bounds of `M-4`
  on the XZ plane plus a fixed table of teammate blips; `push_enemy(.., visible)`
  refuses an enemy the host has not confirmed) and `KillFeed` (ring of 5 entries,
  320 ticks = 5 s with a 64-tick linear fade, `add(killer, victim, weapon)`), and
  `HudState::tick` advances the feed timer. New `renderer/radar.rs`: `RadarLayout`,
  `KillFeedLayout`, the pure `project` transform (one scale for both axes, clamped
  inside the panel), `fade` and `draw_radar`. `Hud::draw` adds the radar to its one
  shape batch and at most five right-aligned faded feed lines built on the stack.
  Tests: 5 new `hud_state` tests, 7 in `radar.rs`, the `no_alloc` radar/feed
  scenario, the `gl_smoke` radar/feed pixels and 60 steady frames with 0
  allocations. No `06` value, invariant or tick rate moved.

## [0.0.30] — 2026-12-11
- `HULL-2`: the 1,024-candidate wall cut is observable. New `collision::block_walls_checked`
  (sets `overflowed`; `block_walls` stays as its wrapper, same signature and result),
  `PhysPlayer::wall_overflows` counts the ticks that hit the cap, `BLOCK_MAX_CANDIDATES` is exported.
  New tests: 1,300 triangles overflow, 900 do not, and the 32 u box of `sala_prueba` cannot be cut
  across its corner. `no_alloc` covers the checked query. No golden trace, `06` value or tick
  rate moved.

## [0.0.29] — 2026-12-10
- Second `clippy::manual_midpoint` of the pinned nightly, in the HUD test (`hud.rs`): the first
  error had hidden it (clippy stops at the first failing crate). Now `f32::midpoint`.

## [0.0.28] — 2026-12-10
- Fix the red `Lint (clippy)` job that `HULL-1` (`0.0.25`) left on `main`: the pinned nightly's
  `clippy::manual_midpoint` flagged `0.5 * (low + high)` in `wall_contact`; it is `f32::midpoint`
  now. The 14 golden traces and the hash are unchanged. (`HULL-1` had never been seen on CI.)

## [0.0.27] — 2026-12-10
- Unstable frame rate: measure it, and stop depending on a vsync that may not be there.
  A headless probe showed the renderer's CPU side is cheap and steady (median 0.23 ms,
  99th percentile 0.55 ms per frame), so the instability comes from how frames are presented.
- New `frame_stats` module (no heap): `FrameStats` (rolling 256 frames: fps, average, 99th
  percentile, worst), `FramePacer` (deadline-based limiter, no catch-up bursts) and `StackText`.
- The window title now shows `fps | avg | 99% | max | mode` once per second, and the log gets one
  `frame summary` line at exit (frames, average, worst, frames over 20 ms and 33 ms).
- The swap interval asks for late-swap tearing first (a slightly slow GPU shows 55 fps instead of
  a vsync that snaps 60 to 30) and falls back to plain vsync. If the driver reports no vsync, or
  the frames are much shorter than a refresh (a driver that ignores the request), the loop holds
  the display's refresh rate itself, sleeping through the SDL timer and spinning the last 2 ms.
- Eight unit tests (percentiles, ring window, bad samples, pacer deadline, stall re-basing,
  heap-free title text). Checked under Xvfb: no vsync there, so the limiter engaged and held
  16.67 ms per frame; the summary and the clean shutdown were logged.

## [0.0.26] — 2026-12-10
- Frame pacing: the picture no longer moves in 64 Hz steps. The camera is drawn between the
  eye of the previous tick and the one of the current tick, by the fraction of a tick the
  accumulator has left (`interpolate` in `main.rs`; the renderer already received that `alpha`
  and ignored it). On a 60 Hz display the per-frame camera step alternated between 3.9 and
  7.8 units at 250 u/s (simulated); now it is a constant 4.17.
- The mouse turns the view once per frame, before the ticks, instead of inside each tick: a
  frame that runs no tick (one in sixteen at 60 Hz) used to leave the view still and then jump.
  The ticks read the same yaw as before, so the physics, the 14 golden traces and `--bench`
  are unchanged.
- Three unit tests: the interpolation, a bad `alpha`, and a frame without ticks that still turns.

## [0.0.25] — 2026-12-09
- `HULL-1`, the collision hull pass. The player is a 32×72 box but the C tick tested it with rays from the axis, which left holes. They are closed in layers that only act where the C tick was wrong, so the fourteen golden traces and their hash are unchanged:
  - **Corners, wall ends and thin walls** (`block_walls`, second pass): the box is now a real cylinder against the faces. Each wall-like face is cut to the height range of the box, and the closest point to the axis on the XZ plane decides the push, so a convex corner, the end of a wall or a band of wall between the three ray heights can no longer be walked through (a diagonal run into a pillar used to end on the other side of it). Only the free side of a face is resolved, so a player that jumped onto a box is not pushed into it.
  - **Walkable slope limit**: a floor must have `normal.y >= WALKABLE_NORMAL_Y_MIN` (0.7, about 45°). Faces between 0.3 and 0.7 used to count as floor and could be climbed up to 72°; they are walls now.
  - **Fast falls** (`detect_floor_swept`): the floor ray starts at the feet of the previous tick when the fall was longer than the ray, so terminal velocity (55 units per tick) no longer skips a thin floor.
  - **Step clearance** (`try_step_up`): the destination 20 units ahead is checked before the player is moved there, and a step under a ceiling lower than the box, or against a wall right behind the ledge, is refused.
  - **Ledge support and head** behind the new `PhysPlayer::hull_pass` flag (on by default; the C tick has no equivalent): a flat floor within `FLOOR_SUPPORT_RADIUS` (15) of the axis holds the player up, so it stands on an edge until the axis is clearly past it, and `block_ceiling` stops the head under a ceiling instead of letting a jump go through it. The golden tests and the trace hash set `hull_pass = false`, because the C trace records both behaviours (a fall at the edge, a jump through the 192-unit ceiling).
- New constants `WALKABLE_NORMAL_Y_MIN`, `STEEP_NORMAL_Y_MAX`, `FLOOR_SUPPORT_RADIUS`, `HEAD_RAY_SPREAD`, `STEP_CLEARANCE_TOLERANCE`; new public functions `detect_floor_swept` and `block_ceiling`. Nothing allocates: the face is clipped into a five-vertex array on the stack, and `no_alloc` covers the new functions.
- New `tests/hull.rs` (11 tests: corners, wall end, thin band, doorway under a lintel, ledge, steep and walkable slope, head, fast fall with and without the pass, step clearance). Four of them fail if the cylinder pass is removed and one if the floor ray is not extended. The `ramps_are_climbed_and_descended` test walks 100 ticks instead of 60, because the player now stays on the far edge of the box a few ticks longer.
- Known and left alone: the step-up still moves the player 20 units forward in one tick (as in C); more than 1024 candidate faces in one query are still dropped silently; the player does not collide with other players.

## [0.0.24] — 2026-12-09
- 7b: the HUD figures were too big with the bold face. `FONT_LARGE_POINT_SIZE` goes from 48 to 38 pt and `HUD_PANEL_HEIGHT` from 72 to 60 px; nothing else changes.

## [0.0.23] — 2026-12-09
- 7b: the large HUD figures use the real bold face. `assets/fonts/Rajdhani-Bold.ttf` (OFL 1.1, hash-pinned in `assets/fonts/CREDITS.md`) is loaded by the large `Text` instance through the new `text::FONT_BOLD_PATH`, and the two-pass fake bold of 0.0.22 (`HUD_BOLD_OFFSET`) is gone, so each figure is one draw call again. A missing bold file is not fatal: the figures become a no-op and the rest of the HUD still draws.

## [0.0.22] — 2026-12-09
- 7b professional pass: the HUD gets the big CS:GO figures. `renderer::Renderer` owns a second `Text` instance of the same Rajdhani font at `FONT_LARGE_POINT_SIZE` (48 pt) with its own 32-line cache, exposed as `draw_text_large` and `measure_text_large`; `draw_text` and `measure_text` are unchanged. `renderer/hud.rs` now draws health, armour and the magazine in those large figures (each drawn twice, one pixel apart, to give the regular weight a bold body), with the reserve small on the same baseline (`shared_baseline_top`) and every number centred in its panel (`centred_top`).
- The panels are flatter and taller (72 px, 20 px margin): a translucent body with a one-pixel highlight on the top edge, no accent strip. The fat bar becomes a 3 px progress line along the bottom edge of the health and armour panels (`HUD_LINE_HEIGHT`). The ammunition panel gets a bullet icon and only appears while a weapon is in hand; the weapon name moves to the row of small text above the right corner, level with the money and the crouch label on the left. The round phase sits in a translucent pill at the top centre. The crosshair, the C4 panel, the damage flash, the red low-health / low-magazine state and the armour rule (`armour_max == 0` hides the panel) are unchanged.
- Still **one** draw call for every shape of the frame; text is one call per small line and two per large figure, about ten in total against the 150 of `AGENTS.md` §4, and 60 steady-state frames still allocate nothing. `ammo_line` and `HUD_AMMO_MAX` are removed (the magazine and the reserve are drawn separately); `HudLayout` swaps `bar`-era fields for `ammo_icon`, `health_value_x`, `armour_value_x` and `weapon_anchor`, and the unit tests and the `gl_smoke` health-line probe follow it.

## [0.0.21] — 2026-12-09
- 7b restyle: the HUD now looks like CS:GO instead of a full-width bar. `renderer/hud.rs` draws three floating translucent panels in the corners — health (cross icon, number, thin bar) and armour (shield icon, number, thin bar) bottom left, weapon name plus magazine and reserve bottom right — each with a 3 px accent strip; the money is green-yellow above the left cluster, the crouch label sits beside it, the round phase moves to the top centre and the C4 panel to the bottom centre. The orange frame is gone. Health at or below 25 and a magazine at or below 5 turn red (number, accent and bar). The crosshair is green with a dark outline (`HUD_CROSSHAIR_OUTLINE`), the arms and the 4 px resting gap are unchanged and the centre still stays clear. The armour panel stays out while `armour_max` is 0, as the armour row did.
- Still **one** draw call for every shape of the frame plus one per cached text line; `reserve_line`, `health_is_low` and `ammo_is_low` are new pure helpers, `ammo_line` is kept. `HudLayout` changes shape (panels, icons and text anchors replace the bar fields), so its unit tests are rewritten around the panels, and `tests/gl_smoke.rs` probes the health panel, the ammo panel and the health bar instead of the old bar. No game state, `hud_state.rs` or the text/shape primitives were touched.

## [0.0.20] — 2026-12-08
- 7b: basic HUD. `core/src/hud_state.rs` (new) is the read-only state one interface frame draws: `hp`/`hp_max`, `armour`/`armour_max`, `money` (`u16`, the `DINERO_INICIAL`/`DINERO_MAXIMO` range of `06`), `ammo_mag`/`ammo_reserve` (`u8`, the `cargador`/`reserva` of `DatosArma`), the weapon name (`FixedStr<24>`), the crouch flag the physics produces, the `HudPhase` of `10a` (`None` until it exists), the C4 flag of `10c`, and the two pure timers: `Crosshair` (opens with speed and shots at 3 px/tick, closes at 2 px/tick, resting gap 4 px, widest 20 px, ceiling 26 px) and `DamageFlash` (16 ticks = 0.25 s, linear fade from 0.42). `format_i32` writes every number into a `FixedStr` on the stack, so `format!` never runs in the loop, and `HudState::tick` moves only the two timers. `HudState::stub()` is the documented placeholder: the 800 money and the VERIFIED AK-47 magazine/reserve (30/90) are read from `06`; the two 100-point full-bar scales are presentation and belong to `8e`.
- `renderer/hud.rs` (new) draws it on top of `7a-1`/`7a-2`: `HudLayout` (pixel rectangles anchored to the bottom edge and identical at 1280×720 and 1024×768), `crosshair_arms` (four segments around a centre that stays free to aim), `money_line`/`ammo_line`, and `Hud::draw(&mut Renderer, &HudState)`, whose whole shape layer — bar and its frame line, health and armour tracks and fills, the crosshair, the C4 panel and the full-screen damage flash — is **one** draw call of the `7a-2` batch, plus one per text line already in the `7a-1` cache.
- `main.rs` feeds the state from the confirmed state (the crouch flag of `M-6` and the horizontal speed of the tick) and draws the HUD after the world frame. There is no weapon (`8b-1`), no health rule (`8e`), no round (`10a`) and no bomb (`10c`) yet, so the phase, the flash and the C4 indicator stay empty in the game and the rest comes from the documented stub.
- `core/tests/no_alloc.rs` gains the HUD scenario (1 000 ticks of state, timers and number formatting with 0 allocations) and `tests/gl_smoke.rs` draws the HUD over the test room: the bar, the health bar, a crosshair arm and the C4 panel change the pixels they own, the middle of the crosshair stays clear, the damage flash paints the screen and disappears after its 16 ticks, the frame stays inside 10 draw calls and 60 steady-state frames allocate nothing.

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