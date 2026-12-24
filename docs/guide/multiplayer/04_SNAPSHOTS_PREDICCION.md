# 04_SNAPSHOTS_PREDICCION — Snapshots, prediction and reconciliation

> The host is authoritative; the client predicts its movement and corrects with
> the host state. Base: `06_REFERENCIA_GAME.md` (20 Hz, 128-tick history, 1.0 u
> threshold). Decisions: D-06, D-08, D-09, D-15, D-16.
> Code: `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\{snapshot,predict,reconcile}.rs` (safe, deterministic).

---

## 1. Snapshot: frequency and sending

- **20 Hz** (every 50 ms), according to `06`.
- **Unicast to each client**, not broadcast. This is necessary because the header
  carries a different `lastInputTick` for every recipient (D-16).
- The world state is the same for everyone; only the local-player checkpoint of
  each client changes.
- Channel 1, unreliable sequenced, no flags.
- An old or out-of-order snapshot is discarded by ENet; the client does not
  process it.
- No `PKT_ACK_INPUT` is created in v1: the feedback travels in this header.

## 2. Feedback header — 15 B

| Field | Type | Bytes | Use |
|---|---|---|---|
| `tipo` | `u8` | 1 | `0x01` (`PKT_SNAPSHOT`) |
| `num_jugadores` | `u8` | 1 | Included players, 0–10 |
| `ronda` | `u16` | 2 | Round number |
| `tick_servidor` | `u32` | 4 | Tick at which the snapshot was built |
| `fase` | `u8` | 1 | Freeze, buy, active, post |
| `score_ct` | `u8` | 1 | Rounds won by CT |
| `score_t` | `u8` | 1 | Rounds won by T |
| `lastInputTick` | `u32` | 4 | Last `InputCmd.tick` applied for the recipient |
| **Total** | | **15** | |

`lastInputTick` is the **client** tick whose input the host has already
processed, not the server tick. If it is 0, the host has not yet applied any
input from that client.

## 3. Player state — 31 B (D-15)

Decision **D-15 (2026-11-18)**: the player state is **31 B serialized** per
player. `06` corrects its figure (26 → 31) in the single authorised line; the
fields do not change. The external original stays intact.

| Offset | Field | Type | Bytes | Serialization |
|---:|---|---|---:|---|
| 0 | `id` | `u8` | 1 | Slot 0–9 |
| 1 | `pos_x` | `f32` | 4 | IEEE-754, little-endian |
| 5 | `pos_y` | `f32` | 4 | IEEE-754, little-endian |
| 9 | `pos_z` | `f32` | 4 | IEEE-754, little-endian |
| 13 | `vel_x` | `f32` | 4 | IEEE-754, little-endian |
| 17 | `vel_y` | `f32` | 4 | IEEE-754, little-endian |
| 21 | `vel_z` | `f32` | 4 | IEEE-754, little-endian |
| 25 | `yaw` | `i16` | 2 | Degrees ×100, little-endian |
| 27 | `pitch` | `i16` | 2 | Degrees ×100, little-endian |
| 29 | `hp` | `u8` | 1 | 0–100 |
| 30 | `flags` | `u8` | 1 | Bits 0–3; 4–7 at 0 |
| | **Total** | | **31** | |

```text
offset  0        1..12      13..24     25..26   27..28   29     30
        id       pos[3]     vel[3]     yaw      pitch    hp     flags
```

- **31 B is the serialized size**, not the `size_of` of an aligned struct: with
  natural alignment the same struct takes 36 B (3 B of padding after `id` and 2 B
  of tail). The network layout is the one in the table, not the one the compiler
  chooses. In Rust there is no `memcpy` of the struct at all: `Writer`/`Reader`
  write the fields at these offsets, and `const WIRE_SIZE: usize = 31` is asserted
  by a test. `13b-3` confirms the 15 B header and the 31 B state with
  `WIRE_SIZE` constants and a 46 B golden-bytes test.
- Serialized **field by field** at the indicated offsets.
- `f32` is IEEE-754 binary32; `i16` and integers are explicit little-endian.
- `yaw`/`pitch` in degrees ×100; `flags`: bit0 crouched, bit1 on_ground, bit2
  walking, bit3 shooting; bits 4–7 at 0 (a decoder with bits 4–7 set returns
  `Err`).
- Decoded `f32` values must be `is_finite()`; otherwise the snapshot is discarded.

### Packet size

```text
snapshot_payload = 15 + N * 31
N = included players (0–10)
```

| `N` | Application payload |
|---:|---:|
| 0 | 15 B |
| 1 | 46 B |
| 5 | 170 B |
| 10 | 325 B |

These totals are **application payload**: the 15 B header plus `N` states of
31 B. They do not include transport headers (UDP/IP, ENet); the bytes actually
transmitted are larger and are counted separately in section 9. Approximate
totals are not used (D-30).

## 4. Content and order

```text
[header 15 B]
[player state 0][player state 1]...[player state N-1]
```

- Ascending order by slot (`0…9`).
- States serialized field by field with the offsets of section 3; little-endian,
  no pointers and no padding.
- `flags`: bit0 crouched, bit1 on_ground, bit2 walking, bit3 shooting
  (according to `06`). Bits 4–7 reserved at 0.
- `yaw`/`pitch` go ×100 as `i16`, the same as in `InputCmd`.

### Local-player checkpoint

Every player entry carries the state at `tick_servidor`, **except the
recipient's**, which carries the authoritative state at `lastInputTick`. This way
the comparison is against the same tick the client predicted, and the field has
an unambiguous meaning.

For that the host keeps a 128-tick authoritative history per player:

```text
10 players * 128 ticks * (pos 12 B + vel 12 B + tick 4 B) = 35,840 B
```

It is a fixed array allocated once at session creation (no per-frame
reservations). The history is implemented in `13b-3`: `HistoryEntry` is 28 B in
memory and `SnapshotHistory` keeps the 35,840 B entry table plus a 10 × 128-bit
validity mask (160 B), 36,000 B in total (asserted by the tests).

## 5. Local prediction

- The client runs `physics::pmove::tick` at 64 Hz with its local input.
- It stores in a ring buffer of **128 entries** `{ tick, pos, vel }`, according to
  `06`.
- It also stores the `InputCmd` used at each tick so it can re-simulate.
- The local render may interpolate between the previous and the current tick with
  the accumulator's alpha; this is prediction, not authority.
- The client does not apply damage, economy or round changes on its own.
- **Determinism requirement:** the host and the client use the same `tick`
  function, and its trigonometry goes through `libm`, so Windows and Linux agree
  bit for bit (H-19).

## 6. Reconciliation

When a snapshot is received:

```text
1. If lastInputTick == 0 → do not reconcile yet.
2. Look up the entry of lastInputTick in the history.
3. If it does not exist (more than 128 ticks) → snap to the host state.
4. err = distance(historic_state.pos, host_state.pos)
5. If err < 1.0 u → ignore (micro-error, according to 06).
6. If err >= 1.0 u:
     a. start from the host state at lastInputTick;
     b. re-simulate the stored inputs from lastInputTick+1 up to the current tick;
     c. if any input is missing or the replay fails → snap.
7. Record the correction: tick, error, whether it was a snap.
```

- The **1.0 u** threshold comes from `06`; it is not changed without measurement.
- A `snap` places the host position and velocity and clears the error; it may
  produce a visual jump. It is not smoothed in v1.
- Reconciliation happens when a snapshot is received, not every frame.
- The world is not rewound: only the local player.

Implementation (`13c-3`, `core/src/net/reconcile.rs`): the pure `decide`
function is this table; `Reconciler` wraps the 128-tick `Prediction` ring and
the counters (`corrections` = re-simulations plus snaps, `snaps`, `ignored`,
`discarded`, `errors`, `mean_error`, `max_error`; a snap without history has no
error sample). A future `lastInputTick` (relative to `server_tick` or to the
last predicted tick) and an invalid header/local state are discarded. The 31 B
state carries position, velocity and flags only, so replay starts from the
predicted player's internal timers with the host position, velocity and flags.
A correction rebuilds the ring; a snap resets it without smoothing.

## 7. Remote interpolation

- The client keeps **2–3 snapshots** per remote player in a fixed array.
- Initial render delay: **~100 ms** (provisional, H-05). It is equivalent to ~6.4
  ticks of 64 Hz.
- Remote render time = `latest_server_tick − delay`, expressed in ticks; it
  interpolates between the two snapshots surrounding that tick.
- Position: linear interpolation. Angles: interpolation along the shortest path
  between `yaw`/`pitch`.
- If the next snapshot is missing, the last pose is kept. **No extrapolation** in
  v1.
- After ~500 ms without data, the player is shown frozen and the connection is
  marked unstable; the match is not blocked.
- `Renderer::draw_frame(alpha)` ignores `alpha` today. `14b-1` computes its own
  render time from the snapshot ticks; it does not reuse the local alpha.

Implementation (`14a`, `core/src/net/remote.rs`): `RemotePlayer` keeps a fixed
ring of `REMOTE_SNAPSHOT_CAPACITY` (3) `RemoteSnapshot` entries
`{ server_tick, pos, vel, yaw, pitch, hp, flags, alive }` (`alive = hp > 0`;
team and slot identity stay with `Session` of `13b-1`; the 31 B wire format is
unchanged). Insertion is ordered by tick with the wrap-safe signed difference
of `u32` (§8): duplicates, snapshots older than the stored window and invalid
`PlayerState`s are discarded, an out-of-order snapshot inside the window is
inserted in tick order and the oldest entry is overwritten when full.
`pose_at(tick)` returns the stored snapshot at or before `tick` (oldest before
the window, newest after it; no interpolation or extrapolation until `14b-1`)
and `latest()` returns the newest. Milliseconds are injected through
`record(..., now_ms)` and `advance_time(now_ms)`: 500 ms (`REMOTE_UNSTABLE_MS`)
without an accepted snapshot freezes the last pose and sets the unstable mark
(`is_unstable`, `is_frozen`), which a newer accepted snapshot clears. The loop
allocates nothing.

Implementation (`14b-1`, `core/src/net/interpolate.rs`): `REMOTE_RENDER_DELAY_MS`
is 100 ms (provisional H-05) = `REMOTE_RENDER_DELAY_TICKS` 6.4 ticks at 64 Hz.
`RemoteRenderClock` records only newer snapshot ticks (wrap-safe signed
difference) with their injected reception time and returns
`RenderTick { tick, fraction }` = latest tick + elapsed milliseconds − delay,
using integer milli-ticks and wrapping `u32` for the integer part; it never
reads the local renderer's `alpha`. `interpolate_position` is linear clamped;
`interpolate_angle_deg` takes the shortest path across `±180°` and returns the
result in `[-180, 180)`; `interpolate_between` converts the snapshot angles
from degrees ×100 to degrees; `interpolate_at(&RemotePlayer, RenderTick)`
blends between the two stored snapshots surrounding the render tick. Before
the oldest snapshot it keeps the oldest pose and when there is no next
snapshot it keeps the last pose: nothing is extrapolated. All values are `Copy`
and allocate nothing. With the 3-snapshot ring and the discrete 64 Hz snapshot
grid some 20 Hz spans are 93.75 ms (< 100 ms), so for one frame at arrival the
render tick can be 0.4 tick before the oldest snapshot and clamps to it.
Renderer/client-loop wiring is outside `14b-1` and remains open.

## 8. Clock and wrap

- `u32` ticks at 64 Hz.
- Differences are computed as `i32` (`a.wrapping_sub(b) as i32`) to handle the
  wrap.
- The client estimates the server tick on reception: the `tick_servidor` of the
  latest snapshot, adjusted by the elapsed time.
- No global wall clock is synchronised; ticks and reception timestamps are enough.

## 9. Derived budget (not measured)

Application payload only, without UDP/IP/ENet headers:

| Item | Calculation | Result |
|---|---|---|
| Snapshot `S=31` | `325 B × 20 Hz` | 6,500 B/s per client |
| Host upload, 9 clients | `6,500 × 9` | 58,500 B/s ≈ 468 kbit/s |
| Input per client | `18 B × 30 Hz` | 540 B/s ≈ 4.3 kbit/s |
| Input of 9 clients | `540 × 9` | 4,860 B/s ≈ 38.9 kbit/s |

The 325 B are **application payload**. With an assumed overhead of 40 B per
datagram (UDP/IP + ENet), a snapshot travels in ~365 B and 20 Hz means 7,300 B/s
(~58.4 kbit/s) per client; 9 clients, ~65,700 B/s (~525.6 kbit/s). The overhead is
an estimate: IPv4 + UDP are 28 B and the ENet header is variable. They are
**derivations**, not measurements; the real measurement is V-07/V-12 and the
2 Mbit/s threshold is a reference, not a barrier (D-23).

## 10. Errors and edge cases

| Case | Response |
|---|---|
| Truncated snapshot | Discard and count; never read outside the buffer (`Reader` returns `Err`) |
| `num_jugadores > 10` | Discard the snapshot |
| Duplicate or out-of-range `id` | Discard the snapshot |
| Future `lastInputTick` | Treat as invalid; do not reconcile |
| Very old snapshot | Discard; ENet already does it on channel 1 |
| Insufficient history | Snap |
| NaN/Inf in pos or vel | Discard the snapshot and request state |

## 11. Tests

- Serialization: 15 B header + `N` states; exact round trip; `WIRE_SIZE == 31`.
- `N=0`, `N=1`, `N=5`, `N=10`; payloads of 15, 46, 170 and 325 B.
- Truncated snapshot, with `N=11`, with a repeated id and with NaN.
- Prediction: 128 ticks of history, no leaks or overflows.
- Reconciliation: error <1.0 u does not correct; ≥1.0 u re-simulates; without
  history it snaps.
- Interpolation (`14b-1`): 100 ms delay = 6.4 ticks, clock wrap, linear position,
  shortest-path angles and angle seam property, tick wrap property, no
  extrapolation, 20 Hz snapshots rendered smoothly at 64 Hz, 0 allocations
  (`core/tests/interpolate.rs`, 10 tests).
- Remote state (`14a`): 3-snapshot ring, duplicate/old discard, `pose_at`,
  `u32` wrap, 500 ms freeze/unstable and zero allocations (`core/tests/remote.rs`).
- Fuzz target `fuzz_decode_snapshot` never panics.
- V-01/V-03: 2 players, movement and visible correction or not.

## 11.1 Match loop note (`13e-1`)

`HostMatch` builds one snapshot per accepted remote recipient on each due 20 Hz tick with `build_snapshot` over the authoritative `PlayerState`s (15 B header + 31 B states unchanged) and sends it on channel 1 (sequenced realtime); the recipient's `last_input_tick` comes from `InputQueues::last_input_tick`. `SnapshotHistory` has an entry at each newly applied input command tick for the recipient's checkpoint. `ClientMatch` decodes snapshots, discards stale `server_tick`, reconciles its local slot through `Reconciler::reconcile` against the loaded map/broadphase, and records every other slot into `RemotePlayer` (latest pose only; `advance_time` marks unstable/frozen after 500 ms; the `14b-1` interpolation module is ready in core but not wired into `ClientMatch`/renderer yet). The client renders remotes with `renderer::remote::RemoteLayer`: one projected rectangle plus facing marker per active remote in a single `Draw2d` batch (≤1 draw call, no texture/GL object, zero steady-frame allocations, inside the 150-call budget and 512×512 texture limit). App HUD weapon/ammo/health are written from the host authoritative slot or client predicted/reconciled inventory; a F2-toggled once-per-second summary line (frame loop only, off by default, token-free) reports `NetStats` rates/discards, reconciliation corrections/snaps/mean/max, server validator accepts/rejects and unstable remotes.

## 12. Related documents

- `multiplayer/02_TRANSPORTE_ENET.md` — channel, limits and sending.
- `multiplayer/03_INPUT_Y_EVENTOS.md` — `InputCmd` and `lastInputTick`.
- `multiplayer/05_CONEXION_NAT_RECONEXION.md` — reconnection and initial state.
- `tareas/fase3/13b-3_snapshots.md` — implementation of the 31 B snapshot (D-15).
- `tareas/fase3/13c-2_prediccion.md`, `tareas/fase3/13c-3_reconciliacion.md`.
