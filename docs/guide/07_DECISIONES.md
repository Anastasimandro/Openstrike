# 07_DECISIONES — Decisions, hypotheses and future work

> This document prevents reopening closed debates. Every entry has a stable ID.
> If a task needs to change a decision, it must stop and ask for authorisation;
> it is not changed on the agent's own initiative.
>
> Gameplay figures and the base network format live in `06_REFERENCIA_GAME.md`.
> Here the **state** of a decision and the extensions are recorded; protected
> values are not rewritten.

---

## 1. Design decisions (D-xx)

### D-01 — One session, one task
Every AI session runs exactly one executable task. Independent tasks are not
mixed, work is not brought forward and nothing is refactored out of scope.
Source: `AGENTS.md`, `01_FLUJO_AGENTE.md`.

### D-02 — CI-first
Compilation and test verification happens on GitHub Actions. No local toolchain
is installed by default. Source: `01_FLUJO_AGENTE.md`. (Extended by D-37.)

### D-03 — Closed stack (updated by D-32/D-35)
**Rust**, SDL2, OpenGL 2.1/GLSL 1.20, ENet 1.3.18 (via `rusty_enet`),
SDL2_mixer, own `pmove` and GPLv3. They are not replaced by more comfortable
alternatives. The original stack named C99 and `stb_image`; those two items are
superseded by D-32 and D-35. Source: `00_CONTEXTO.md`, `05_REFERENCIA_LIBS.md`.

### D-04 — 64 Hz simulation
The simulation tick is 64 Hz and is implemented with the accumulator of
`main.rs`. Source: `06_REFERENCIA_GAME.md`.

### D-05 — 30 Hz input
The client sends input at 30 Hz as an initial target. It is not increased without
measuring CPU, traffic and stability. Source: `06_REFERENCIA_GAME.md`.

### D-06 — 20 Hz snapshots
The host emits snapshots at 20 Hz as an initial target. Not increased without
measuring. Source: `06_REFERENCIA_GAME.md`.

### D-07 — Authoritative host
The host simulates the world and validates actions. The client predicts its
movement and reconciles. No mandatory dedicated server in v1. Source:
`multiplayer/01_ARQUITECTURA.md`.

### D-08 — Prediction and reconciliation
The local player is predicted with the same `tick`; the history stores 128 ticks
(2 s). Reconciliation uses the 1.0 u threshold of `06` and re-simulates from the
last confirmed tick. If that is not possible, snap. Source:
`multiplayer/04_SNAPSHOTS_PREDICCION.md`.

### D-09 — Remote interpolation
Remote players are interpolated with 2–3 snapshots and an initial render delay of
~100 ms. If a snapshot is missing, the last pose is kept; the match is never
blocked. The delay is an initial hypothesis, not a measurement. Source:
`multiplayer/04_SNAPSHOTS_PREDICCION.md`.

### D-10 — ENet 1.3.18, no parallel transport
ENet solves reliability, sequencing, ACK, retransmission and fragmentation. A
second ENet with its own ACKs, windows or rings is not built. Source:
`multiplayer/02_TRANSPORTE_ENET.md`.

### D-11 — Two channels
Channel 0: reliable events and control. Channel 1: unreliable sequenced input and
snapshots. Channels are not added without justification. Source:
`06_REFERENCIA_GAME.md`, `multiplayer/02_TRANSPORTE_ENET.md`.

### D-12 — Unreliable sequenced, not unsequenced
Input and snapshots use ENet's normal sequenced unreliable send (no unsequenced
flavour). ENet discards old/out-of-order packets in that mode. Unsequenced is
reserved for messages without order. Source: `multiplayer/02_TRANSPORTE_ENET.md`.

### D-13 — Ten real players
Ten real players: one host and nine remote. ENet peer limit 10: nine remote peers
and one transient reconnection slot. If there is no slot, the attempt is rejected
temporarily and may be retried. The player limit stays 10; the extra slot is not
a player. Source: `multiplayer/02_TRANSPORTE_ENET.md`.

### D-14 — Independent duplicate-peers setting
The duplicate-peers limit is a parameter of its own, independent of the peer
limit. Its default value is not changed without justification and measurement.
Source: `multiplayer/02_TRANSPORTE_ENET.md`.

### D-15 — Base formats of `06` (resolved)
`InputCmd` (17 B) and the player state of `06` are respected, fixed at **31 B
serialized**. Resolved on 2026-11-18: the literal composition of the fields adds
up to 31 B (`id` 1 + `pos` 12 + `vel` 12 + `yaw`/`pitch` 4 + `hp` 1 + `flags` 1);
the historical 26 B figure had no composition to support it. A single correction
is authorised in `06` (26 → 31) and no field is altered.

Packed, little-endian, field-by-field serialization with offsets in
`multiplayer/04_SNAPSHOTS_PREDICCION.md`. Snapshot payload: `15 + N*31` =
**46 / 170 / 325 B** for `N = 1/5/10`. These totals do not include transport
headers. Source: `RECONCILIACION.md`, `multiplayer/04_SNAPSHOTS_PREDICCION.md`.

### D-16 — `lastInputTick` in the feedback header
The client needs to know up to which tick the host processed in order to
reconcile. A `u32 lastInputTick` is included in the snapshot feedback header. In
v1 the snapshot is sent unicast to each client so the field is unambiguous; no
separate `PKT_ACK_INPUT` is created unless a measurement shows it is necessary.
Source: `multiplayer/04_SNAPSHOTS_PREDICCION.md`.

### D-17 — Protocol extensions
`06` keeps types 0x01–0x06. Extensions are defined in
`multiplayer/03_INPUT_Y_EVENTOS.md` with later values (for example
`PKT_EVENTO=0x07`). The values of `06` are not reused or renumbered.

### D-18 — Three different limits
They are not confused:

1. **MTU/datagram:** safe size of the UDP packet on the network.
2. **Real-time payload:** small input/snapshot, meant for one datagram.
3. **Reassembled reliable message:** may exceed the MTU because ENet fragments it;
   it has its own application limit.

The 1200 B value applies to the real-time payload, not to the reliable message.
Source: `multiplayer/02_TRANSPORTE_ENET.md`.

### D-19 — Simple session authentication
128-bit random session token generated with the system CSPRNG. The invite code
identifies the session, it does not authenticate. The token is not included in
broadcast discovery messages. No encryption in v1: limitations against
interception and impersonation are documented; no non-existent protection is
claimed. Source: `multiplayer/05_CONEXION_NAT_RECONEXION.md`.

### D-20 — LAN and Radmin first
Connectivity order is LAN → Radmin → direct Internet with port forwarding.
UPnP/NAT-PMP/PCP/STUN/signalling/discovery server remain future work.
Source: `multiplayer/05_CONEXION_NAT_RECONEXION.md`.

### D-21 — No dedicated server or host migration in v1
The host is a player. If the host leaves, the session ends with a clear message.
The host/client architecture allows adding a dedicated server later. Source:
`multiplayer/01_ARQUITECTURA.md`.

### D-22 — Standard ENet allocator
The normal allocator is used. No own pool is implemented until V-12 measurements
show it is needed. Source: `multiplayer/02_TRANSPORTE_ENET.md`,
`08_HIPOTESIS_PRUEBAS.md`.

### D-23 — 2 Mbit/s as a reference, not as admission
2 Mbit/s symmetric is a provisional reference for a recommended connection. A host
is not automatically rejected for not reaching it; real traffic is measured first
in V-07/V-09/V-12. Source: `08_HIPOTESIS_PRUEBAS.md`.

### D-24 — Late events without retroactive replay
An event outside the deduplication window is discarded; the simulation is not
rewound. Discrete actions are validated when they arrive and applied to the
current state. Source: `multiplayer/03_INPUT_Y_EVENTOS.md`.

### D-25 — Lag compensation on the host (replaces "No lag compensation in v1")
For a remote shooter the host places the other players where that client saw
them: its round trip plus the 100 ms interpolation delay, capped at 250 ms.
Damage still uses the current health; the host player is not compensated.
Events stay validated against the current state. Code: `weapons/shot.rs`.

### D-26 — Own assets
Models, textures, sounds and maps are own or CC0/CC-BY compatible with GPLv3. No
Valve assets. Source: `00_CONTEXTO.md`, `sistemas/09_DISTRIBUCION_RENDIMIENTO.md`.

### D-27 — 8f out of v1
Dropping and picking up weapons is left for v1.1. It is not removed from the
conceptual scope; it is registered as a deferred task. Source: `RECONCILIACION.md`.

### D-28 — `REL-01` distribution
Portable packaging, licences and credits use the `REL-` prefix, not `D-`, so as
not to be confused with `D-xx` decisions. Source:
`tareas/release/REL-01_empaquetado.md`.

### D-29 — Canonical documentation
The canonical guide is `PLAN_MAESTRO_ECC/`. The old guide is kept as legacy. `06`
is a copy of the original and is not edited, with one authorised exception: the
snapshot figure correction (26 → 31) of 2026-11-18, recorded in D-15. The
external original stays intact. The English/Rust rewrite (v3) translated `06`
without changing any value. Source: `00_INDICE.md`, `MIGRACION.md`.

### D-30 — No figures without composition
Every packet or structure size must show its field-by-field composition.
Approximate totals or "more or less" are not accepted. Source:
`multiplayer/04_SNAPSHOTS_PREDICCION.md`.

### D-31 — "30 weapons" versus the enum of `06`
The original scope speaks of 30 weapons. `06_REFERENCIA_GAME.md` enumerates **31
firearms** (7 pistols + 7 SMG + 11 rifles + 4 shotguns + 2 LMG) **plus the knife**,
that is 32 weapons. The **C4 is objective equipment, not a weapon**.

The 31 firearms and the knife are kept. **None is removed** to match the
historical figure. `8a` implements the complete table of the enum. This entry
remains as a record of the discrepancy; the "30 weapons" figure is not used as the
specification of the arsenal. Source: `tareas/fase2/8a_tabla_armas.md`,
`sistemas/05_ARMAS_GRANADAS.md`.

---

### New decisions of the Rust migration (v3 of the guide, 2026-11-30)

### D-32 — Language: Rust
All game code is **Rust** (pinned nightly, edition 2021). C99 is retired as the
implementation language. Reason: **only AI agents write the code and no human
reviews it line by line**, so the compiler must catch memory errors; the audited
C code already had a class of such risks (unused-but-unsafe `broadphase`, `static`
scratch buffers, hand-written parsers, packed network structs). Rust does **not**
fix logic bugs; the tests, golden traces and CI remain mandatory. The C code is
frozen in `legacy-c/` (D-36). Source: `00_CONTEXTO.md`.

### D-33 — Platform floor: Windows 7 SP1 x64 and Linux x64
Players on Windows 7 must be able to play. The Windows release target is
`x86_64-win7-windows-gnu` (Rust **Tier 3**, built with `-Zbuild-std`), cross-built
from Linux CI. Consequences accepted: a **pinned nightly** (PD-2), a deliberate
upgrade task for each bump, an import-table gate and a Wine smoke test in CI, and
a manual real-machine checklist (`W7-1`). The user's own machine runs Windows 10.
Dropping Windows 7 later is a future improvement (F-18). Source: `05_REFERENCIA_LIBS.md`.

### D-34 — Safe core, thin unsafe shell
Workspace of two crates: `openstrike-core` (`#![forbid(unsafe_code)]`, no SDL/GL,
fully testable headless) and `openstrike` (binary; `unsafe` only in
`platform/gl.rs` and FFI wrappers with `// SAFETY:` comments). Source:
`04_REFERENCIA_C99.md` §3.

### D-35 — Dependency substitutions
`stb_image` → `image` crate (PNG only, pure Rust); hand-written JSON parser →
`serde_json`; vendored C ENet → `rusty_enet` (ENet 1.3.18 protocol); manual GL
loader → `gl` crate; SDL2/SDL2_mixer/SDL2_ttf stay (through the `sdl2` crate);
trigonometry in the simulation → `libm`; CSPRNG → `getrandom` 0.2. No other crate
without a decision. Source: `05_REFERENCIA_LIBS.md`.

### D-36 — Legacy C frozen; parity gate before anything else
The C code moves to `legacy-c/` (task `M-0`) and is not extended. Golden traces
recorded from the C build are the oracle for the Rust port (`M-6`). No phase 2–4
task starts before the parity gate `M-9` is ✅. Deleting `legacy-c/` (`M-10`)
requires the user's explicit authorisation and a ✅ `W7-1`. Source:
`tareas/fase0/`.

### D-37 — GitHub Actions is the only build authority
CI builds, lints and tests everything: `fmt`, `clippy -D warnings`, tests on Linux
and Windows, `miri`, `cargo-deny`, the Windows 7 build with its import gate, Wine
smoke, the Linux build, and fuzz smoke runs; artifacts are packaged there. The
user does not need Rust installed. Source: `01_FLUJO_AGENTE.md` §6.

### D-38 — No heap allocation in the loop, proven by a test
The rule of `AGENTS.md` is enforced with a counting global allocator in tests:
zero allocations per simulation tick and per frame (H-18). Allocation at
load/init is allowed. The only accepted exceptions are listed here when measured
(none yet). Source: `04_REFERENCIA_C99.md` §4.

### D-39 — Audio is optional
A missing device, a busy device or a failed mixer init never aborts the game; the
audio layer becomes a no-op. Fixes finding F-25. Source: `sistemas/04_AUDIO.md`.

### D-40 — No file I/O in the release tick
Physics logging (`phys_log`) is behind the cargo feature `phys-log`, off in
release, buffered and never inside the tick of a release build. Fixes finding
F-26. Network counters use the feature `net-stats`. Source:
`sistemas/02_FISICA_Y_COLISIONES.md`.

### D-41 — Cross-platform determinism
Simulation maths uses `libm` for trig; no `target-cpu=native`; baseline x86-64
(SSE2). The Linux and Windows simulations must be bit-identical (H-19), which is
what makes prediction and reconciliation agree between host and client. Source:
`04_REFERENCIA_C99.md` §6.

### D-42 — Defuse progress is lost when interrupted (provisional)
`06` carries the remark "keeps progress if released (CS:GO) — decide in 10c" while
task `10c` stated the opposite; the old guide never resolved it. Decision: progress
**resets** when the defuse is interrupted, as a single constant
`DEFUSE_KEEPS_PROGRESS = false` that can be flipped. This is a gameplay decision
and stays **provisional until the user confirms it**. Source: `tareas/fase2/10c_bomba_c4.md`.

### D-43 — No unpinned downloads in CI
Every external binary in the pipeline is vendored or downloaded from a fixed URL
and verified with a SHA-256 stored in `ci/pins.env`. Nothing is fetched from
`master`/`latest`, and nothing overwrites a vendored file. Fixes finding F-27.
Source: `05_REFERENCIA_LIBS.md` §7.

### D-44 — Guide conventions after the rewrite
File and folder names of the previous (Spanish) guide are kept so that every
cross-reference stays valid; content is in English; code identifiers in Rust are
English with a legacy-name map in `09_GLOSARIO.md`; the guide writes the real Windows paths of the three folders in full (table in
`AGENTS.md` §9; amended by guide 3.1.0, `D-45`);
files are UTF-8 without BOM, LF line endings. A copy of the guide in
`C:\Users\A\Proyectos\Openstrike\docs\guide\` is recommended. Source: `MIGRACION.md`.

### D-45 — Versioning system of the three folders (guide 3.1.0)
Guide, repository and builds folder each have a `VERSION` file; folder **names** never
carry a version (the three root paths are fixed), build folders **do**
(`v<game-version>_<date>_run-<id>`). Guide: SemVer by change type. Repository:
`0.M.P`, PATCH per completed task, MINOR per closed phase, `1.0.0` only when the user
authorises v1. Builds: integer layout version plus a `BUILD.json` manifest per build.
Compatibility rule: a MAJOR mismatch between the repo's `GUIDE_VERSION` and the guide's
`VERSION` stops the session. Created by task `VER-01`. Source: `10_VERSIONES.md`.

> `D-46` (the pinned nightly date) is created by task `M-2` when `PD-2` is resolved.

### D-46 — Pinned nightly for Windows 7 target
**Date:** `nightly-2026-10-14` (chosen by `M-2` spike as the newest date where the Windows 7 pipeline and Wine smoke test pass). Recorded in `rust-toolchain.toml` and `05_REFERENCIA_LIBS.md` §1. Bumping this date requires a deliberate task with full pipeline verification and `W7-1` re-run.

### D-47 — `SV_STEPSIZE` stays at 18 (PD-1 resolved)
**Resolution (2026-12-04, by the user):** the step height keeps the **18 u** of
`06_REFERENCIA_GAME.md`. The `32` that commit `fb05b03` introduced on `origin/main`
is not ported, and `06` is **not** corrected: the protected value wins.

Consequences, applied by `M-6`:

- `crates/openstrike-core/src/physics/mod.rs` has `SV_STEPSIZE = 18.0`, and the
  step-up golden trace is `golden/physics_step18` (`physics_step32` is still
  generated by CI but no test consults it).
- The 32 u box of `sala_prueba` is **not** an automatic step any more: a player
  walking into it is stopped by its face and must jump. `M-6` did not edit the
  test room; making it jumpable or lowering it is map content work.
- **Amended by `M-6b`:** the box moved 104 u west, to `x ∈ [−220, −188]` with
  `z ∈ [−16, 16]` and the same 32 u height, because the complete waypoint graph
  crossed its old footprint. The height and the role stay (a wall above the step
  height, the only ledge above it), the graph clears it by 18 u, and the frozen
  `legacy-c/tests/physics_test.c` still climbs it with its own `SV_STEPSIZE = 32`
  — which is why the box stays on the `z = 0` line instead of moving along `z`
  as the task first proposed.
- Every future map (`19-*`) keeps steps of at most 18 u, as those tasks already
  require.
- Choosing `32` later is a **new** decision plus an authorised correction of
  `06`; it is never a test-tolerance change.

Source: `tareas/fase0/M-6_pmove_paridad.md`, `02_TAREAS.md` §10.

### D-48 — H-13 is measured by the new task `M-9b` (PD-6 resolved, 2026-12-07)
**Resolution (2026-12-07, by the user): option A of `PD-6`.** Gate item 5 of
`M-9` (`H-13`) needs C-vs-Rust timing and the C reference has no instrument. The
user authorises one measurement task with these limits, which is what keeps it
compatible with the freeze of `D-36`:

- **`legacy-c/**` stays frozen for behaviour.** `M-9b` may **add**
  `legacy-c/tests/bench.c` and one target in `legacy-c/CMakeLists.txt`; it
  **compiles** the frozen `.c`/`.h` of `legacy-c/src/` and never edits one. A
  defect found in the C code while measuring is reported as a finding, not fixed
  there.
- **Rust instrument:** a `--bench` flag in `crates/openstrike/src/main.rs`, next
to `--selftest`. No dependency is added (`05_REFERENCIA_LIBS.md` is untouched).
- **Same workload on both sides:** the test room, 10,000 ticks and 3,840 frames
  (60 s at 64 Hz) of the accumulator of `main.c`/`main.rs`, warm-up excluded, at
  least 3 runs each on one machine, which the table in
  `08_HIPOTESIS_PRUEBAS.md` names.
- **What is compared:** the CPU loop (yaw/pitch, wish direction, `phys_tick`,
  jump edge, camera). The renderer, `SDL_GL_SwapWindow` and the window are
  **excluded on both sides**, because the C reference cannot render without a
  display either. GPU frame pacing and the target hardware stay with `V-12`
  (H-02, H-17).
- **Builds:** C at `-O2` with `SV_STEPSIZE=18` (the value of `D-47`, so both
  simulations do the same step-up work); Rust with the release profile of
  `Cargo.toml` (`lto = "thin"`, `codegen-units = 1`, `opt-level = 3`). The table
  states both.
- **Threshold unchanged:** Rust ≤ 1.10 × C on tick time **and** on frame time. If
  it is not met, `M-9` stays 🟡 and a performance task is opened; the numbers are
  recorded as they come out, never adjusted.

Source: `tareas/fase0/M-9b_medicion_h13.md`, `08_HIPOTESIS_PRUEBAS.md` H-13.

### D-49 — Phases 2–4 authorised (PD-3 resolved, 2026-12-08)
**Resolution (2026-12-08, by the user):** with the parity gate `M-9` ✅ (D-48), the
user authorises starting **phases 2–4** (the old "Phase H"). The game waves of
`tareas/00_ORDEN_IMPLEMENTACION.md` §2 are open from this session; the board is
walked in order, so the first startable unit is `6b` (positional audio, `M-8` ✅).

- **What does not change:** one session = one task (D-01); every task keeps its
dependencies and its §7 scope; the invariants of `00_CONTEXTO.md`,
`06_REFERENCIA_GAME.md` and the freeze of `D-36` stay as they are; no dependency
is added and no test is relaxed.
- **Still blocked, and not resolved by this authorisation:** `W7-1` (⛔, no Windows 7
  environment) and through it `M-10` and `REL-01`; `M-6c` behind `PD-5`; `10c`
  behind `PD-4`.
- **Phase closing** keeps its criteria (`tareas/00_ORDEN_IMPLEMENTACION.md` §7):
  phase 0 closes with `W7-1` ✅, phase 2 with the playable offline match, phase 3
  with `13e`, phase 4 with the five maps and `20`.

Source: `02_TAREAS.md` §5–§7, `tareas/00_ORDEN_IMPLEMENTACION.md` §1–§2.

### D-50 — Hull pass of the collision, layered over the frozen tick (`HULL-1`)
**Resolution (2026-12-09, by the user):** after a review of the ray-based collision
the user asked to fix it ("Arreglarlo hazlo lo mejor posible"). The player box now
collides as a box, through a **second pass layered on the C tick**, not through a
rewrite of it.

Consequences, applied by `HULL-1` (repo `0.0.25`, commit `6020013`):

- The 14 `physics_step18` traces and `EXPECTED_TRACE_HASH` do **not** change. The
  pass is added around the ported C steps and only acts where the C tick was wrong
  (inside a corner, on a slope steeper than about 45°, past a thin floor, a step
  into a low space).
- Two fixes contradict what the C trace records: standing on a ledge edge (the C
  tick falls the moment the axis leaves it) and the head stopping under a ceiling
  (the C tick lets a jump go through it). They sit behind
  `PhysPlayer::hull_pass`, `true` by default, which the golden and hash tests set to
  `false`. With it off, the tick is the C tick bit for bit.
- New constants in `physics/mod.rs`: `WALKABLE_NORMAL_Y_MIN = 0.7`,
  `STEEP_NORMAL_Y_MAX`, `FLOOR_SUPPORT_RADIUS = 15`, `HEAD_RAY_SPREAD = 11`,
  `STEP_CLEARANCE_TOLERANCE = 1.0`. No constant of `06` moves (`SV_STEPSIZE` stays
  18, `PLAYER_RADIUS` 16).
- A swept-box collision (Quake `pm_move`) is **not** adopted. It would change every
  trace and needs a new decision plus re-distilled traces.
- Walkable slope limit: faces with `normal.y < 0.7` are not floor. Changing 0.7 is a
  gameplay decision of the user, never a test tolerance.
- Still open, on purpose: the 20 u step-up jump, the silent cut at 1,024 wall
  candidates (`HULL-2` makes it observable), player–player collision.

Source: `tareas/fase0/HULL-1_pasada_cilindro.md`, `tareas/fase0/HULL-2_cierre_colision.md`.

---

## 2. Open decisions (PD-xx) — the agent must not decide these

| ID | Question | Recommendation | Blocks |
|---|---|---|---|
| **PD-5** | A standing player walking into a space shorter than the box (`F-31`): **block** the movement so the crouch key is the only way in, or **auto-crouch** and let the player in | **Block** (option A of `M-6c`): no new rule, the box height stays the one the crouch key produces, and switching to auto-crouch later is additive. Auto-crouch needs the 8-tick transition to still apply or it teleports the head | `M-6c` |
| **PD-4** | Confirm D-42 (defuse progress lost) | Confirm | `10c` |

How to resolve one: the user answers; the agent records it as a new `D-xx`, edits
the dependent documents and removes the row here.

---

## 3. Hypotheses to validate (H-xx)

The detail, method and threshold are in `08_HIPOTESIS_PRUEBAS.md`. Summary:

| ID | Hypothesis |
|---|---|
| H-01 | 10 players at 20 Hz fit in less than 2 Mbit/s per client |
| H-02 | The i3-330M host sustains 64 Hz + snapshots + render at 60 FPS |
| H-03 | LAN RTT < 5 ms, Radmin < 30 ms, Internet < 100 ms (provisional) |
| H-04 | LAN loss ~0 %, Radmin < 1 %, Internet < 5 % (provisional) |
| H-05 | 100 ms of interpolation hides reasonable jitter |
| H-06 | A 1.0 u reconciliation threshold avoids visible corrections |
| H-07 | 30 Hz input + repeating the last input is enough for movement |
| H-08 | ENet memory with 10 peers < 10 MB (provisional) |
| H-09 | A 10-player snapshot fits in one datagram |
| H-10 | Reconnection in < 30 s works with a transient slot |
| H-11 | 2 Mbit/s symmetric is enough on the Internet |
| H-12 | Without lag compensation the game is acceptable on LAN/Radmin |
| H-13 | The Rust build is not slower than the C build (≤ 1.10×) |
| H-14 | The Windows build runs on a real Windows 7 SP1 x64 |
| H-15 | A bumped pinned nightly keeps producing a working Windows 7 binary |
| H-16 | `rusty_enet` interoperates with C ENet 1.3.18 and meets H-08 |
| H-17 | Peak RSS at the main menu < 150 MB |
| H-18 | Zero heap allocations per tick and per frame |
| H-19 | Windows and Linux simulations are bit-identical |

None is a measurement. They are not used to block tasks.

---

## 4. Future improvements (F-xx)

| ID | Improvement | Reason to postpone |
|---|---|---|
| F-01 | Own ENet allocator/pool | No measurements justify it |
| F-02 | Snapshot delta compression | 10 players fit without it |
| F-03 | Interest management | Small map and players in v1 |
| F-04 | Lag compensation | Done in repo `0.0.72` (D-25) |
| F-05 | Remote extrapolation | Hold-last is enough in v1 |
| F-06 | NAT punch / UPnP / NAT-PMP / PCP / STUN | LAN/Radmin/port forwarding first |
| F-07 | Discovery server and server list | Not mandatory in v1 |
| F-08 | Dedicated server | The host/client separation allows it later |
| F-09 | Host migration | Requires consensus and replicated state |
| F-10 | Encryption and strong authentication | LAN/Radmin trust model in v1 |
| F-11 | Anti-cheat | Out of v1 scope |
| F-12 | Integrated voice | Out of v1 scope |
| F-13 | Replays/demos | Out of v1 scope |
| F-14 | More than 10 players | Hardware and network budget |
| F-15 | IPv6 | v1 is direct IPv4 |
| F-16 | Advanced models and animations | Basic MD2 first |
| F-17 | Text chat | `PKT_CHAT` (0x04) is reserved in `06`, but v1 defines no UI or relay; `17` excludes free chat |
| F-18 | Drop Windows 7 support | Would allow the stable Rust toolchain and remove `-Zbuild-std`; only when no player needs Windows 7 |

> Note: "F-xx" here are future improvements. The audit findings of
> `03_CODIGO_MAP.md` are also numbered F-21…F-35; they are a separate list kept in
> that document (context disambiguates; the glossary notes it).

---

## 5. Retired from the v5–v6.5 audits (R-xx)

Kept as historical reference, **not** as normative text:

| ID | Retired element | Reason |
|---|---|---|
| R-01 | Own ACK and retransmission windows | ENet already provides them |
| R-02 | Abandoned-commands ring (`abandonedRing`) | Replaced by ENet sequencing |
| R-03 | Abandonment at 96 ticks | Design not adopted |
| R-04 | Pool of 11 ENet slots | `peerCount=10` with one transient slot is used |
| R-05 | 8 B application header | The 15 B feedback header is used (see 04) |
| R-06 | `P_c = 12.27` and calculations 17,512/18,434 B | Obsolete forecasts; not measurements |
| R-07 | "Ghost" accounting as normative | Audit reference only |
| R-08 | Two incompatible network designs | A single specification is adopted |

The retired formulas are not copied into the operational specs. If someone needs
the history, they are referred to `MIGRACION.md`.

---

## 6. How to change a decision

1. The agent detects that the task cannot be met with the standing decision.
2. It stops and documents the conflict.
3. The user decides.
4. `07_DECISIONES.md` is updated with the new entry or the status change.
5. Dependent documents and affected tasks are updated.
6. A decision is not changed "on the way" inside an implementation.

### D-51 — `Cargo.lock` is committed (closes F-37)
**Resolution (2026-12-13, by the user):** the lock file is part of the repository.
The game is a binary, `--locked` is used by every cargo step of the CI, and the
multiplayer task `13a-1` already requires an exactly pinned `rusty_enet` with a
committed lock. Until now the guide contradicted itself: `00_CONTEXTO`, `03_CODIGO_MAP`,
`05_REFERENCIA_LIBS`, `M-1` and `13a-1` said "committed", while `11_GUIA_EJECUTOR`,
`12_TRAMPAS_CONOCIDAS` and `HULL-2` said "never commit it, CI generates it".

Consequences:

- `Cargo.lock` is tracked. A task that adds or changes a dependency commits the lock
  with it; any other task must leave it untouched (`git checkout -- Cargo.lock`), except
  for the three workspace crate versions that the version bump changes (`10_VERSIONES.md` §4).
- The job `generate-lockfile` keeps its name (every job depends on it) but no longer
  generates anything: it fails when the lock is missing or stale (`cargo metadata
  --locked`) and publishes it as the artifact `cargo-lockfile` and as the cache key.
- Never run `cargo update` or `cargo generate-lockfile` outside a task that changes a
  dependency.
- Supersedes the "CI generates it" sentences of `M-3`, `M-6d` and `I-2`, which stay as
  history of those sessions.
