# 13b-3 — Snapshots and `lastInputTick`

## 1. Identification

- ID: `13b-3` · Phase 3 · Status: ✅ completed (repo `0.0.57`, 2026-12-18)
- File: `tareas/fase3/13b-3_snapshots.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Build and send `PKT_SNAPSHOT` by **unicast** to every client with the 15 B feedback header (including `lastInputTick`), the authoritative state of the players and the recipient's checkpoint, at 20 Hz on channel 1.

## 3. Context and initial state

- `13b-2` left the input queue and `last_input_tick` per player; `13b-1` left session and slots. There are no snapshots.
- **Resolved decision (D-15):** the player state is **31 B serialized**. `06` corrects its figure (26 → 31) in a single authorised line; the fields do not change. Layout and offsets: `multiplayer/04_SNAPSHOTS_PREDICCION.md` §3.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\04_SNAPSHOTS_PREDICCION.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\02_TRANSPORTE_ENET.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\input_queue.rs`

## 5. Dependencies

- `13b-2` ✅.
- Decision `D-15` (31 B player state) — resolved.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A feedback header of exactly 15 B as in `multiplayer/04`.
- Player state of **31 B** with the offsets of `multiplayer/04`: `id` 0, `pos` 1–12, `vel` 13–24, `yaw` 25–26, `pitch` 27–28, `hp` 29, `flags` 30.
- Field-by-field little-endian serialization with `Writer`, no padding and no struct casts; `const WIRE_SIZE = 31` asserted by a test.
- Payload `15 + N*31`: 15 / 46 / 170 / 325 B for `N = 0/1/5/10`.
- The totals are application payload; transmitted bytes add UDP/IP and ENet headers.
- `num_jugadores` 0–10; states ordered by slot.
- The recipient's state at `lastInputTick`; the rest at `tick_servidor`.
- A 128-tick authoritative history per player (fixed array allocated at session creation).
- Unicast: a different packet per client; channel 1, sequenced unreliable, ≤ 1,200 B.
- No `PKT_ACK_INPUT`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\snapshot.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\protocol.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\snapshot.rs`, `C:\Users\A\Proyectos\Openstrike\fuzz\fuzz_targets\fuzz_decode_snapshot.rs`

## 8. Out of scope

- Client prediction and reconciliation (`13c-2`, `13c-3`).
- Interpolation (`14b-1`).
- Changing the 31 B layout or the size `S` without a new decision.
- Lag compensation; changing 20 Hz.

## 9. Implementation plan

1. Implement the header and state codecs; assert sizes and offsets in tests.
2. Implement the history ring and the per-recipient checkpoint logic.
3. Implement the 20 Hz send loop over the accumulators.

## 10. Acceptance criteria

- [ ] The header is exactly 15 B with the 8 fields.
- [ ] The player state is exactly 31 B with the documented offsets.
- [ ] Packet = `15 + N*31`; `N=0/1/5/10` → 15/46/170/325 B.
- [ ] The recipient receives its state at `lastInputTick`.
- [ ] Each client receives a packet with its own `lastInputTick`.
- [ ] Truncated, `N>10`, duplicated id and NaN → discarded (never a panic; fuzz target 60 s).
- [ ] No allocation per snapshot (`no_alloc`).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; `fuzz-smoke`; golden-bytes test of one encoded snapshot.

## 12. Risks and findings

- **Documentary block resolved by D-15.** The remaining risk is the stride: sender and receiver must use the same 31 B and offsets.
- The history of 10×128×(12+12+4) = 35,840 B is a derivation; confirm it with the final struct.
- Unicast multiplies the sending per client: measure in V-07.
- A 325 B snapshot × 9 clients at 20 Hz is a derivation, not a measurement.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md`: confirm sizes with the final code.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

**Commit / CI / build**
- Commit: `a1fd98e` `13b-3: snapshots and lastInputTick (0.0.57)` on `main`; CI run `50192498130` is green in all jobs (fmt, clippy, Tests Linux/Windows, Miri matrix with `snapshot`, ASan, no-alloc, deny, fuzz-smoke with the 60 s `fuzz_decode_snapshot`, gl-smoke, version-check, win7-build with import gate, wine-smoke, net-loopback Linux/Windows, net-interop, legacy C).
- Build: `C:/Users/A/Proyectos/openstrike-juego/v0.0.57_2026-12-18_run-50192498130`.
- Files: `crates/openstrike-core/src/net/snapshot.rs` (new), `crates/openstrike-core/src/net/protocol.rs` (edited: `SNAPSHOT_*` constants), `crates/openstrike-core/tests/snapshot.rs` (new), `fuzz/fuzz_targets/fuzz_decode_snapshot.rs` (new); bookkeeping: `crates/openstrike-core/src/net/mod.rs` (`pub mod snapshot;` + re-exports), `fuzz/Cargo.toml` (`[[bin]] fuzz_decode_snapshot`), `.github/workflows/ci.yml` (60 s fuzz step, `snapshot` in the Miri matrix); repo bookkeeping: `VERSION` `0.0.57`, `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `GUIDE_VERSION` `3.10.27`; guide bookkeeping: `VERSION` `3.10.27`, `CHANGELOG.md`, `02_TAREAS.md`, `03_CODIGO_MAP.md`, `multiplayer/04_SNAPSHOTS_PREDICCION.md`, `docs/guide/*`, this card.

**Implementation**
- `SnapshotHeader` is exactly 15 B (`PKT_SNAPSHOT` type, `num_players`, `round`, `server_tick`, `phase`, `score_ct`, `score_t`, `last_input_tick`) and `PlayerState` is exactly 31 B at the offsets of `multiplayer/04` §3 (id 0, pos 1–12, vel 13–24, yaw 25–26, pitch 27–28, hp 29, flags 30); both use `Writer`/`Reader` field by field, no padding and no struct casts.
- `Snapshot` payload is `15 + N * 31` B (N = 0/1/5/10 → 15/46/170/325 B), slots strictly ascending 0–9; the decoder discards truncated input, N > 10, duplicate/out-of-order/out-of-range slots, NaN/Inf pos/vel, reserved flag bits 4–7, hp > 100, unknown phases, wrong type and trailing bytes through `SnapshotError` without panicking.
- `SnapshotHistory` is a fixed 128-tick ring per slot (10 × 128 × 28 B = 35,840 B entries plus a 160 B validity mask, 36,000 B total) created once at session creation; `build_snapshot` sorts the up-to-10 states by slot and builds one unicast packet per recipient: the recipient entry carries the history at `lastInputTick`, the rest carry their state at `server_tick`, and the current state is kept when `lastInputTick` is 0, missing or in the future.
- `SnapshotScheduler` turns the 64 Hz tick into 20 Hz with exact integer units (5 units per tick, 16 units per snapshot, 20 snapshots per 64 ticks, no drift). Channel 1 (`CHANNEL_REALTIME`) and the 1,200 B real-time budget are unchanged; the socket send stays with `openstrike-net` (`send_realtime`) and the host loop. No `PKT_ACK_INPUT`.
- `SnapshotPhase` maps `RoundPhase::{Freeze, Buy, Active, Post}` to wire values 0–3.

**Tests (local, pinned `nightly-2026-10-14` GNU host)**
- `cargo test -p openstrike-core --locked --test snapshot`: 10 passed.
- `cargo test -p openstrike-core --locked --lib net::snapshot`: 3 passed.
- `cargo test -p openstrike-core --locked --release --test no_alloc`: 7 passed.
- `cargo clippy -p openstrike-core --all-targets --locked -- -D warnings`: clean (manifest warnings only); `rustfmt --check` on the touched files: clean.
- Miri (including the `snapshot` matrix job), Linux/Windows CI and `fuzz-smoke` (`fuzz_decode_snapshot` 60 s): green in CI run `50192498130`.

**Acceptance criteria**
- [x] Header exactly 15 B with the 8 fields — `header_is_exactly_15_bytes_with_eight_fields`.
- [x] Player state exactly 31 B with the documented offsets — `player_state_is_31_bytes_with_the_documented_offsets` and the 46 B golden test.
- [x] Packet = `15 + N*31`; 15/46/170/325 B — `payload_sizes_follow_15_plus_n_times_31`.
- [x] Recipient receives its state at `lastInputTick` — `recipient_gets_its_state_at_last_input_tick`.
- [x] Each client receives a packet with its own `lastInputTick` — `each_client_receives_packet_with_its_own_last_input_tick`.
- [x] Truncated, N > 10, duplicated id and NaN discarded without panic — `malformed_snapshots_are_discarded`; fuzz target `fuzz_decode_snapshot` (CI `fuzz-smoke`).
- [x] No allocation per snapshot — `snapshot_path_allocates_nothing` (counting allocator) and `no_alloc`.
- [x] Common Rust gates — clippy/rustfmt clean locally; Linux/Windows, win7-build (import gate included) and Miri green in CI run `50192498130` (jobs `Lint (clippy)`, `Format (fmt)`, `Tests (Linux)`, `Tests (Windows)`, `Windows 7 Build`, `Miri (UB check) (snapshot)`).

**Findings**
- `core/src/net/mod.rs`, `fuzz/Cargo.toml` and `.github/workflows/ci.yml` are outside §7 (one-line module/re-export, bin entry, fuzz step and Miri matrix entry, same practice as earlier tasks).
- The `miri` matrix still does not list the `session` integration binary of `13b-1`; this session added only `snapshot`.
- `SnapshotHistory::new()` uses a documented `#[allow(clippy::large_stack_arrays)]` for the fixed 36,000 B table (the heap alternative is forbidden by the no-allocation rule).
- The socket send loop belongs to `openstrike-net` / the host loop outside §7; `SnapshotScheduler` and `build_snapshot` provide the 20 Hz accumulator and the per-recipient packets for it.
- No value of `06`, no invariant, tick rate or frequency moved.

**Next**
- `13c-1` (client input, needs `13a-3` ✅). Do not start it in this session.

