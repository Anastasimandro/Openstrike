# 13a-3 — Send/receive packet API

## 1. Identification

- ID: `13a-3` · Phase 3 · Status: ✅ done (2026-12-17)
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

## 16. Result

```text
RESULT  13a-3 — done
COMMITS  984eda9 (13a-3: send/receive packet API with limits, wire codec and stats, 0.0.52)
CI       50093828362 — green in all jobs (Linux, Windows, fmt, clippy, deny, no-alloc, Miri
         including the lib target with wire.rs, ASan, gl-smoke, fuzz-smoke, win7-build import
         gate, wine-smoke, version-check, legacy-c)
FILES    crates/openstrike-core/src/net/wire.rs (new)
         crates/openstrike-core/src/net/protocol.rs (PacketType, packet constants, re-exports)
         crates/openstrike-core/src/net/mod.rs (one line: pub mod wire; — outside §7)
         crates/openstrike-net/src/transport.rs (send_reliable(peer, kind, data),
           send_realtime, poll, NetEvent, limits, validation, stats hooks)
         crates/openstrike-net/src/stats.rs (new, feature net-stats)
         crates/openstrike-net/src/lib.rs (pub mod stats; re-exports — outside §7)
         crates/openstrike-net/Cargo.toml (local feature net-stats, default on — outside §7)
         crates/openstrike-net/src/handshake.rs + tests/handshake_loopback.rs
           (PacketType::Connection on the two send_reliable calls — required by the new
           signature, outside §7)
         crates/openstrike-net/tests/packet_api.rs + tests/support/counting_alloc.rs (new)
         repo: VERSION 0.0.52, GUIDE_VERSION 3.10.22, Cargo.toml, Cargo.lock, CHANGELOG.md,
           docs/guide copy
         guide: VERSION 3.10.22, CHANGELOG.md, 02_TAREAS.md, 03_CODIGO_MAP.md,
           multiplayer/02_TRANSPORTE_ENET.md, this card
TESTS    core: 5 new wire.rs unit tests + 10 existing protocol.rs units (15 passed);
           no_alloc (core) 7 passed in release
         net: 9 unit tests (3 existing + 3 new transport + 3 stats);
           handshake_loopback 9 passed; packet_api 8 passed (loopback);
           --no-default-features: 6 unit tests passed
         local: cargo +nightly-2026-10-14-x86_64-pc-windows-gnu (gnu target; no local MSVC linker)
           clippy -p openstrike-core -p openstrike-net --all-targets --locked -- -D warnings: clean
CRITERIA [x] Input/snapshot use channel 1, unreliable sequenced (never unsequenced)
             evidence: transport.rs test realtime_packet_is_unreliable_sequenced_never_unsequenced
             (flags: 4, not 6) + packet_api input_and_snapshot_use_channel_1_... (channel == 1)
         [x] Events use channel 0, reliable — packet_api channel == 0 and Packet::reliable
         [x] 1,201 B real-time packet rejected at source — realtime_payload_of_1201_bytes_...
             (TooLarge { len: 1201, max: 1200 }, discarded_size += 1, nothing received)
         [x] 8,000 B reliable message sent and reassembled — reliable_message_of_8000_bytes_...
         [x] Reliable > 64 KiB rejected — same test (65537 -> TooLarge, discarded_size += 1)
         [x] Send path allocates nothing in steady state — packet_api
             codec_and_rejected_sends_allocate_nothing (0 allocations, assert_no_alloc) and
             accepted_send_allocates_only_inside_rusty_enet (measured: 3 allocations per
             accepted send, all inside rusty_enet: payload copy + ENet packet + peer queue
             command; the documented crate exception of D-22 / 02 §7; wrapper adds none)
         [x] Common gates — local fmt (files formatted), clippy clean, tests green; Linux,
             Windows, win7-build, Miri and no_alloc verdict from CI run (see above);
             no unsafe in core (#![forbid(unsafe_code)])
FINDINGS 1. rusty_enet 0.4.0 Packet::kind() reports Reliable for every packet (the mask is
            `flags | !ENET_PACKET_FLAG_SENT`), so the mode test reads the Debug flags
            value instead. The crate is pinned and untouched.
         2. Bookkeeping outside §7: `pub mod wire;`, `pub mod stats;` + re-exports, the
            `[features]` block of net/Cargo.toml and the two send_reliable call sites of
            handshake.rs / its loopback test (required by the new signature).
         3. MIN lengths of PKT_EVENTO_RONDA, PKT_CHAT and PKT_DESCONEXION are 1 B (type byte
            only) because the guide defines no layout yet; Snapshot 15, Input 18, Event 8,
            Connection 3 come from 02 §5 and 03 §6.
         4. No local Miri run (MSVC linker missing); the CI `miri` job covers wire.rs.
NOT VERIFIED Miri locally; Linux-only jobs (CI is the verdict); full workspace app build locally.
VERSIONS guide 3.10.22 · repo 0.0.52+984eda9 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.52_2026-12-17_run-50093828362
NEXT     13a-4 (headless network test); do NOT start it.
```

