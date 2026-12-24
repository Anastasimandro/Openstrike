# 08_HIPOTESIS_PRUEBAS — What remains to be measured and how

> **Nothing in this document is a measurement.** They are hypotheses,
> provisional thresholds and procedures. They are updated only with real
> evidence from V-01…V-13 and from the target hardware.
>
> A task is not blocked by an unmeasured hypothesis. It is implemented, tested
> and tuned with data.

---

## 1. Rules

1. Every performance or network figure is marked **provisional** until it has
   an associated measurement.
2. A measurement must state: date, hardware, operating system, map, number of
   players, duration, method and instrument.
3. LAN, Radmin and Internet measurements are not mixed.
4. A mathematical derivation is not presented as a measurement.
5. If a hypothesis fails, it is documented and an adjustment task is opened;
   the design is not changed silently.
6. A Rust-vs-C comparison (H-13) is only valid on the **same machine, same map,
   same build profile** (release, `lto = "thin"`), with at least 3 runs.

---

## 2. Network and performance hypotheses

| ID | Hypothesis | Metric | Method | Provisional threshold | Milestone | State |
|---|---|---|---|---|---|---|
| H-01 | 10 players at 20 Hz fit in < 2 Mbit/s per client | kbit/s up and down | Byte counters of `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net` (feature `net-stats`) + Wireshark | < 2,000 kbit/s symmetric | V-07 | Not measured |
| H-02 | The i3-330M sustains 64 Hz + snapshots + render at 60 FPS | % CPU, FPS | Task Manager/`perf` + overlay | CPU < 80 %, FPS ≥ 60 | V-12 | Not measured |
| H-03 | Typical RTT per scenario | ms | `ping` + ENet logs | LAN < 5, Radmin < 30, Internet < 100 | V-01/V-08/V-09 | Not measured |
| H-04 | Typical loss per scenario | % packets | Wireshark/`netstat` | LAN ~0, Radmin < 1, Internet < 5 | V-10 | Not measured |
| H-05 | 100 ms of interpolation hides reasonable jitter | tolerable jitter ms | Visual test + logs | No visible stutter with jitter ≤ 50 ms | V-10 | Not measured |
| H-06 | A reconciliation threshold of 1.0 u avoids visible corrections | error u, corrections/s | Reconciliation log | < 1 visible correction every 10 s | V-03 | Not measured |
| H-07 | 30 Hz input + repeating the last input is enough | movement errors, lost inputs | Host/client log | No stalls; correction < 1 u | V-03 | Not measured |
| H-08 | ENet memory with 10 peers < 10 MB | MB RSS | Task Manager/`ps` | < 10 MB for the network layer | V-12 | Not measured |
| H-09 | A 10-player snapshot fits in one datagram | bytes | Field-by-field composition + Wireshark | ≤ 1200 B real-time payload | V-01 | Not measured |
| H-10 | Reconnection < 30 s with a transient slot | s | Manual test | ≤ 30 s | V-11 | Not measured |
| H-11 | 2 Mbit/s symmetric is enough on the Internet | kbit/s | Real measurement | < 2,000 kbit/s | V-09 | Not measured |
| H-12 | Without lag compensation the game is acceptable on LAN/Radmin | feel, hits | Manual test | Acceptable to the user | V-09/V-10 | Not measured |

### Rust-migration hypotheses (new)

| ID | Hypothesis | Metric | Method | Provisional threshold | Milestone | State |
|---|---|---|---|---|---|---|
| H-13 | The Rust build is not slower than the C build | tick time (µs), frame time (µs/frame) | Same map, 10,000 ticks and 3,840 frames, 7 runs each, C (`h13_bench`, `-O2`, `SV_STEPSIZE=18`) vs Rust (`--bench`, release) | Rust ≤ 1.10 × C on both | `M-9` | **Measured, green (2026-12-07, `M-9b`)**: median **2.698 µs/tick** Rust vs **6.549 µs/tick** C (**0.41×**) and **2.641 µs/frame** vs **6.487 µs/frame** (**0.41×**) on the target hardware (i3-330M, 2.13 GHz, 4 GB RAM, Windows 10 19044). Table and method below. An interleaved second pass (3 rounds) gave the same verdict. Renderer excluded on both sides (`D-48`); GPU frame pacing stays with `V-12` |
| H-14 | The Windows build starts and runs on a real Windows 7 SP1 x64 | boots, loads the map, 60 s of play, clean exit | Checklist `W7-1` on a real machine or VM | All checklist items pass | V-13 / `W7-1` | Not measured |
| H-15 | The pinned nightly keeps producing a working Windows 7 binary when bumped | pipeline + `W7-1` result after each bump | Re-run the whole pipeline on every bump | No regression | each bump task | Not measured |
| H-16 | `rusty_enet` interoperates with C ENet 1.3.18 and meets H-08 | handshake OK, both channels, RSS | `13a-4` interop test | No interop failures | `13a-4` | **Interoperability green (2026-12-17, `13a-4`)**: the C ENet 1.3.18 client (built in CI from the pinned source, SHA-256 in `ci/pins.env`) connects to the Rust host, exchanges channel 0 (reliable `PKT_EVENTO`) and channel 1 (unreliable sequenced `PKT_INPUT`/`PKT_SNAPSHOT`) in both directions and disconnects cleanly; local run on the GNU target with a C build of ENet 1.3.18 also passed. **H-08 (RSS with 10 peers) stays with `V-12`** |
| H-17 | Peak RSS of the game at the main menu is < 150 MB | MB RSS | Task Manager | < 150 MB | V-12 | Not measured |
| H-18 | Zero heap allocations per simulation tick and per frame | allocation count | `CountingAlloc` test | 0 | `M-3`, `I-1` | **Required in CI since `I-1`**: job `no-alloc` runs the harness in release (10,000 ticks plus the math, the fixed containers, zones, A*, the six collision queries and the penetration push, `M-6`), and `gl-smoke` proves `draw_frame` allocates 0 over frames 10–20 (`M-7`). The gate is proven to fail on a hidden `Vec::push` in the tick (run `47653337329`, 10,000 allocations). Not yet measured: the whole straight-line loop on the target hardware, which stays with `V-12` |
| H-19 | Windows and Linux simulations are bit-identical | max component difference over a trace | Run the golden traces on both OSes, compare hashes | 0 (exact) | `M-6` | Green in CI on both OSes (`determinism` FNV hash of `M-3`/`M-6`, golden traces replayed on the Windows runner); the same-hash comparison on the target machines is `W7-1`/`V-12` |

### H-13 — C vs Rust loop measurement (2026-12-07, task `M-9b`, decision `D-48`)

**Machine — the target hardware of `AGENTS.md` §4, not a CI runner:** Intel Core
i3-330M @ 2.13 GHz (2 cores / 4 threads), 3.9 GB RAM, Windows 10 IoT Enterprise
LTSC build 19044 x64, GeForce 310M present but **not used**: the renderer is out
of this measurement on both sides.

**Method.** Both binaries run from the repository root, so they load the same
`assets/maps/sala_prueba.json`. Each run is 10,000 ticks and then 3,840 frames
(60 s at 64 Hz) of the accumulator loop, one tick per frame, with 1 px of mouse
motion per tick so the yaw trigonometry is never constant-folded; 500 ticks of
warm-up stay outside the clock. Both print the final state and the two are
identical — `pos (-240, 0, -240)`, `yaw 2151.16796875` — which is the proof that
the workload is the same on both sides.

- **C:** `legacy-c/tests/bench.c` through the `h13_bench` CMake target, MinGW
  gcc 16.2.0 `-O2 -DSV_STEPSIZE=18`; the frozen `legacy-c/src/**` sources are
  compiled unmodified. Clock: `QueryPerformanceCounter`.
- **Rust:** `openstrike --bench`, `nightly-2026-10-14`,
  `x86_64-pc-windows-gnu`, release profile (`opt-level = 3`, `lto = "thin"`,
  `codegen-units = 1`). Clock: `std::time::Instant`.

| Run | C tick (µs) | Rust tick (µs) | C frame (µs) | Rust frame (µs) |
|---|---|---|---|---|
| 1 | 6.549 | 2.746 | 6.487 | 2.641 |
| 2 | 6.398 | 2.353 | 7.423 | 2.027 |
| 3 | 6.765 | 3.262 | 7.349 | 3.096 |
| 4 | 6.098 | 2.855 | 5.460 | 2.596 |
| 5 | 6.667 | 2.698 | 5.259 | 2.746 |
| 6 | 5.691 | 2.426 | 5.297 | 1.842 |
| 7 | 7.486 | 2.471 | 6.694 | 2.880 |
| **Median** | **6.549** | **2.698** | **6.487** | **2.641** |
| **Ratio Rust / C** | — | **0.41×** | — | **0.41×** |

**Interleaved cross-check** (one Rust run then one C run, 3 rounds), to rule out
a warm-up or thermal bias of the two blocks: Rust 2.489 / 2.428 / 2.291 µs/tick
and 1.770 / 1.951 / 1.779 µs/frame; C 6.399 / 5.736 / 7.511 µs/tick and 5.465 /
6.278 / 5.341 µs/frame. Same verdict.

**Verdict: H-13 holds with a wide margin.** The threshold was 1.10×; the measured
ratio is 0.41× on tick time and 0.41× on frame time, so the Rust loop takes about
41 % of the time the C reference takes on the same machine. Spread on the C side
(5.7–7.5 µs/tick) is the machine being shared; the median is the figure and the
worst C run would not change the verdict.

**Limits of the measurement, stated so nobody over-reads it:** this is the CPU
loop (yaw/pitch, wish, `phys_tick`, jump edge, camera). Neither binary rendered,
so the GPU frame time on the 2010 hardware stays with `V-12` (H-02, H-17). The
result says nothing about 10 players, network or the HUD.

---

## 3. Validation milestones

| Milestone | Scenario | What is validated | Evidence |
|---|---|---|---|
| V-01 | 2 players LAN | Connection, movement, snapshot, prediction | Logs + video + build path |
| V-02 | Connect/disconnect | Join/leave, slots, cleanup | Logs + host state |
| V-03 | Movement and shots | Prediction, reconciliation, hits | Correction logs + manual test |
| V-04 | Weapons, reloads, switching | Reliable events, weapon states | Logs + manual test |
| V-05 | Grenades, economy, rounds | Round-state coherence | Logs + scoreboard |
| V-06 | 5 players | Initial scaling | CPU/RAM/traffic |
| V-07 | 10 players | Design limit | CPU/RAM/traffic + FPS |
| V-08 | Radmin | VPN RTT/loss | Measurement + logs |
| V-09 | Direct Internet | Port forwarding, high RTT | Measurement + logs |
| V-10 | Loss/latency | Late-packet rules, interpolation | Logs + manual test |
| V-11 | Disconnect/reconnect | Recovery | Time + logs |
| V-12 | Target hardware | Real performance | CPU/RAM/VRAM/traffic/FPS |
| V-13 | Windows 7 SP1 real machine/VM | The Windows build works end to end | `W7-1` checklist + screenshots |

The order is mandatory as a maturation guide, not as a rigid block: you can move
to V-06 if V-01…V-05 are reasonably stable. V-13 can run as soon as `M-9` is
✅ and must be repeated before `REL-01`.

---

## 4. Minimum instrumentation

### In the game (all behind cheap counters, disable-able)

- Bytes sent/received per second and per peer.
- Current tick, last confirmed tick, received snapshot, corrections applied.
- Number of events dropped as late, duplicate or invalid.
- FPS, frame time, draw calls.
- Number of players, ENet peers and whether the reconnection slot is used.
- **Allocation counter in debug/test builds** (`CountingAlloc`), never in release.

### On the host

- Process CPU and RAM.
- Mean/maximum simulation time per tick.
- Snapshot build-and-send time.
- Event queue and drops.

### External

- Wireshark for traffic and loss.
- `ping`/`tracert` for RTT.
- Task Manager (Windows) or `top`/`perf` (Linux) for CPU/RAM.
- GPU-Z or similar for VRAM on the 310M.

No heavy permanent instrumentation is added to the game: counters must be light
and switchable. Logging to files is feature-gated (`D-40`).

---

## 5. Measurement template

```text
ID: H-xx / V-xx
Date:
Hardware: CPU / GPU / RAM / OS
Build: commit, toolchain date, profile
Map:
Players:
Duration:
Scenario: LAN / Radmin / Internet
Method:
Instrument:
Result:
Threshold:
Meets it?:
Notes:
```

It is stored in the validation task file or in a note linked from
`02_TAREAS.md`. Results are never invented.

---

## 6. What to do if a hypothesis fails

1. Document the real result and the scenario.
2. Identify the cause (code, network, hardware, configuration).
3. Open an adjustment task with a concrete scope.
4. Do not change the global design for an isolated case.
5. If the failure affects an invariant or `06`, stop and consult the user.

---

## 7. Current state

- One measurement is recorded: `H-13` (task `M-9b`, `D-48`, section above): on the target
  i3-330M the Rust tick takes about 0.41× the time of the C tick. Nothing else is measured.
- All network figures in the guide are derivations or code readings.
- Real performance will be measured in V-12 on the target hardware.
- 2 Mbit/s is a reference, not an admission barrier.
- Real Windows 7 behaviour (`H-14`, task `W7-1`) has not been measured yet.
- `V-01` (2-player LAN) is **not measured**: task `13e` is blocked (2026-12-23, guide 3.10.34)
  because the app has no in-game network wiring yet (handshake-only multiplayer screen, see
  finding F-13e-1) and no real 2-PC LAN/Windows 7 client environment is available. No H-xx
  network figure or correction/RTT/loss data has been recorded; all network rows stay
  "Not measured".
