# 13b-3 — Snapshots and `lastInputTick`

## 1. Identification

- ID: `13b-3` · Phase 3 · Status: ⬜ pending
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

