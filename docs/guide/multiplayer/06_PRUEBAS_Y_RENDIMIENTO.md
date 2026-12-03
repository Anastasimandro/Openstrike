# 06_PRUEBAS_Y_RENDIMIENTO — Milestones V-01…V-13 and criteria

> The thresholds in this document are **provisional** until a measurement is
> recorded in `08_HIPOTESIS_PRUEBAS.md`. Development is not blocked waiting for a
> perfect network. Decisions: D-23, D-25.

---

## 1. Test levels

| Level | What it tests | Requires |
|---|---|---|
| L0 — Headless | Serialization, loopback, timeouts, dedup, **fuzzing** | Only code and the transport crate; runs in CI on Linux **and** Windows (and Wine) |
| L1 — Two instances | Two processes on the same PC (`127.0.0.1`) | CI build |
| L2 — LAN | Two PCs on the same network | Local network |
| L3 — Radmin | Two PCs over VPN | Radmin installed |
| L4 — Internet | Host with a forwarded port | Configurable router |
| L5 — Hardware | i3-330M / GeForce 310M / 4 GB | Target hardware |
| L6 — Windows 7 | The Windows build on a real Windows 7 SP1 x64 | Real machine or VM (`W7-1`) |

L0 and L1 run in every network task that allows it. L2–L6 run at milestones.

## 2. Milestones

### V-01 — 2 players on LAN
- **Goal:** connection, movement, input, snapshot and basic prediction.
- **Procedure:** host on one PC, client on another; manual IP; token; play 2 minutes.
- **Evidence:** connection logs, video capture, build path.
- **Provisional criterion:** connects in < 5 s; movement looks smooth; no
  disconnections; the client does not go through walls.
- **Tasks:** `13a-*`, `13b-*`, `13c-1`, `13c-2`, `13e`.

### V-02 — Connection and disconnection
- **Goal:** join/leave, slots, cleanup and messages.
- **Procedure:** join and leave 5 times; close a client abruptly.
- **Evidence:** host logs, slot state, on-screen messages.
- **Provisional criterion:** the slot is released; the rest keep playing; no crash
  and no peer leak.
- **Tasks:** `13a-2`, `13b-1`, `13g`.

### V-03 — Movement and shots
- **Goal:** prediction, reconciliation and impacts.
- **Procedure:** run, jump, hit walls, shoot targets; generate loss with
  `clumsy`/`tc` if available.
- **Evidence:** correction log (tick, error, snap), manual test.
- **Provisional criterion:** error < 1.0 u does not correct; visible corrections
  < 1 every 10 s; impacts match the crosshair.
- **Tasks:** `13c-2`, `13c-3`, `8b-1`, `8b-2`.

### V-04 — Weapons, reloads and switching
- **Goal:** reliable events and coherent weapon states.
- **Procedure:** shoot, reload, switch weapon and buy in game.
- **Evidence:** event logs, HUD, manual test.
- **Provisional criterion:** the host accepts/rejects according to state; no
  infinite ammo or duplicated weapons; the HUD matches.
- **Tasks:** `8a`, `8c`, `8d`, `13d-1`, `13d-2`.

### V-05 — Grenades, economy and rounds
- **Goal:** round and economy coherence between clients.
- **Procedure:** play a full round with plant, defuse and buy.
- **Evidence:** scoreboard, timer, round logs.
- **Provisional criterion:** everyone sees the same phase, score and timer; the
  economy adds up; the bomb explodes/defuses only once.
- **Tasks:** `9a`, `9b`, `10a`, `10b`, `10c`, `13d-1`.

### V-06 — 5 players
- **Goal:** initial scaling.
- **Procedure:** 5 players on LAN for 10 minutes.
- **Evidence:** CPU, RAM, FPS, bytes/s.
- **Provisional criterion:** 60 FPS on modern machines; no disconnections; traffic
  grows linearly and in a controlled way.
- **Tasks:** `13b-3`, `14a`, `14b-1`.

### V-07 — 10 players
- **Goal:** design limit (host + 9 remote).
- **Procedure:** 10 players for 10 minutes; occupy the transient slot with a
  reconnection attempt.
- **Evidence:** CPU, RAM, FPS, traffic per client, peer state.
- **Provisional criterion:** 10 real players; the extra attempt is rejected
  temporarily; the host keeps 64 Hz; FPS ≥ 60 on modern hardware.
- **Tasks:** all network tasks, `20`.

### V-08 — Radmin
- **Goal:** RTT and loss over VPN.
- **Procedure:** 2 and 5 players over Radmin; measure `ping` and logs.
- **Evidence:** mean/maximum RTT, loss, corrections.
- **Provisional criterion:** RTT < 30 ms; loss < 1 %; playable without constant
  stutter.
- **Tasks:** `13e`, `14b-1`.

### V-09 — Direct Internet
- **Goal:** port forwarding and high RTT.
- **Procedure:** host with UDP 27015 forwarded; 2 players; measure.
- **Evidence:** RTT, loss, corrections, video.
- **Provisional criterion:** RTT < 100 ms; loss < 5 %; the game remains playable;
  limitations without lag compensation are documented.
- **Tasks:** `13g`, `13d-2`.

### V-10 — Loss and latency
- **Goal:** late-event rules, dedup and interpolation.
- **Procedure:** inject loss (1 %, 5 %, 10 %) and latency (50, 100, 200 ms) with an
  external tool.
- **Evidence:** discard logs, corrections, visual test.
- **Provisional criterion:** no crashes; late events are discarded; interpolation
  keeps the last pose; the game does not block.
- **Tasks:** `multiplayer/03_INPUT_Y_EVENTOS.md`, `multiplayer/04_SNAPSHOTS_PREDICCION.md`.

### V-11 — Disconnection and reconnection
- **Goal:** basic recovery.
- **Procedure:** disconnect a client; reconnect within 30 s and after 30 s.
- **Evidence:** reconnection time, slot state, logs.
- **Provisional criterion:** within 30 s it recovers the slot; outside, it enters as
  new or as a spectator; the rest do not block.
- **Tasks:** `13g`.

### V-12 — Target hardware
- **Goal:** real performance on i3-330M / 310M / 4 GB.
- **Procedure:** offline match and 10 players on LAN; measure CPU, RAM, VRAM, FPS
  and traffic.
- **Evidence:** Task Manager/GPU-Z captures, logs, video.
- **Provisional criterion:** stable 60 FPS; CPU < 80 %; RAM and VRAM within
  budget; traffic < 2 Mbit/s per client.
- **Tasks:** `20`, `REL-01`.

### V-13 — Windows 7 SP1 x64 (new)
- **Goal:** the Windows build runs on a real Windows 7.
- **Procedure:** the checklist of `W7-1`: start, load map, 60 s of play, audio,
  clean exit; then a 2-player LAN session with a Windows 10 host.
- **Evidence:** screenshots, `crash.txt` absent, logs, build path.
- **Provisional criterion:** every checklist item passes; no missing-DLL or
  missing-entry-point dialogs.
- **Tasks:** `M-9`, `W7-1`, `13e`, `REL-01`.

## 3. Per-tick budget

| Operation | Provisional budget |
|---|---|
| Full simulation tick | < 5 ms (of 15.625 ms available) |
| Building a snapshot | < 2 ms |
| Input serialization | < 0.1 ms |
| ENet service per frame | < 1 ms |
| Render | ≤ 16.6 ms for 60 FPS |

They are targets, not measurements. If a tick exceeds the budget, it is measured
before optimising and a task of `20` is opened.

## 4. Minimum matrix per feature

| Feature | L0 | L1 | L2 | V-xx |
|---|---|---|---|---|
| Input/snapshot serialization (+ fuzz) | ✅ | — | — | V-01 |
| Handshake and token | ✅ | ✅ | ✅ | V-01/V-02 |
| Movement/prediction | — | ✅ | ✅ | V-03 |
| Shot/damage | — | ✅ | ✅ | V-03/V-04 |
| Reload/switch | — | ✅ | ✅ | V-04 |
| Grenades/rounds | — | ✅ | ✅ | V-05 |
| 10 players | — | — | ✅ | V-07 |
| Loss/latency | — | ✅ | ✅ | V-10 |
| Reconnection | — | ✅ | ✅ | V-11 |
| Target hardware | — | — | — | V-12 |
| Windows 7 | — | — | — | V-13 |

## 5. Instrumentation

Light, disable-able counters:

- current tick, mean/maximum tick time;
- snapshots built/sent, bytes per peer;
- last `lastInputTick`, corrections and snaps;
- inputs and events discarded by reason;
- active peers, transient slot occupied;
- FPS, draw calls, RAM and VRAM.

Heavy instrumentation is not left active in release. The counters are enabled with
a compile-time or configuration option that is documented (cargo feature
`net-stats`, off in release).

## 6. Results record

Every measurement uses the template of `08_HIPOTESIS_PRUEBAS.md` and includes
hardware, OS, map, players, duration and method. A result without those conditions
is not considered a measurement.

## 7. If a milestone fails

1. Record the failure with evidence.
2. Identify the cause (code, network, hardware, configuration).
3. Open a correction task with a concrete scope.
4. Do not change the global design or `06` for an isolated case.
5. If the failure affects an invariant, stop and consult the user.

## 8. Related documents

- `multiplayer/01_ARQUITECTURA.md` — cycles and authority.
- `multiplayer/02_TRANSPORTE_ENET.md` — limits and peers.
- `multiplayer/03_INPUT_Y_EVENTOS.md` — discards and validation.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md` — corrections and interpolation.
- `08_HIPOTESIS_PRUEBAS.md` — hypotheses and measurement template.
