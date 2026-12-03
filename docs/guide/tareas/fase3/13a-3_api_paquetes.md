# 13a-3 — Send/receive packet API

## 1. Identification

- ID: `13a-3` · Phase 3 · Status: ⬜ pending
- File: `tareas/fase3/13a-3_api_paquetes.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Expose a single send/receive API with channel, reliability, length validation, real-time limits and reassembly, and diagnostic counters.

## 3. Context and initial state

- `13a-2` left host, peers and handshake. There is no packet API or size validation.
- `multiplayer/02_TRANSPORTE_ENET.md` fixes 1,200 B for real time and 64 KiB for reliable messages.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\02_TRANSPORTE_ENET.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\protocol.rs`

## 5. Dependencies

- `13a-2` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `Transport::send_reliable(peer, kind, data)` → channel 0.
- `Transport::send_realtime(peer, kind, data)` → channel 1, unreliable sequenced.
- `Transport::poll()` returning events with kind and payload.
- The `Writer`/`Reader` pair of `04_REFERENCIA_C99.md` §10 in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\wire.rs` (bounds-checked, little-endian), with `WireError`.
- Minimum-length validation per packet type.
- Rejection of real-time payloads over 1,200 B at the source.
- Rejection of reliable messages over 64 KiB (provisional application limit; confirmed with evidence).
- Counters: bytes/s, packets, discards by size/type.
- No allocation in the per-frame send path (fixed buffers).

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\stats.rs` (new, feature `net-stats`), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\wire.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\protocol.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\tests\**`

## 8. Out of scope

- The content of input/snapshots (`13b-*`).
- The handshake (`13a-2`).
- Encryption, own compression or delta.
- Own ACKs/windows.
- Touching `06`.

## 9. Implementation plan

1. Implement `Writer`/`Reader` with unit and property tests (round trip, truncation).
2. Implement the send/poll API with the limits and the counters.
3. Verify the channel and mode of each send.

## 10. Acceptance criteria

- [ ] Input/snapshot use channel 1 with the sequenced unreliable mode (never the unsequenced one).
- [ ] Events use channel 0 with the reliable mode.
- [ ] A 1,201 B real-time packet is rejected at the source.
- [ ] An 8,000 B reliable message is sent and reassembled.
- [ ] A reliable message over 64 KiB is rejected at the source.
- [ ] The send path allocates nothing in steady state (`no_alloc`, with the documented crate exception if measured).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` for `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` and `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net`, Linux and Windows; Miri on `wire.rs`; the headless test of `13a-4` completes this one.

## 12. Risks and findings

- The 64 KiB limit is provisional; adjust with real fragmentation evidence.
- Do not confuse the 1,200 B payload with the MTU.
- The counters must stay light and switchable.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/02_TRANSPORTE_ENET.md`: fix the final reliable limit.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

