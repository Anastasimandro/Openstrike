# 13c-1 — Client input

## 1. Identification

- ID: `13c-1` · Phase 3 · Status: ✅ implemented (2026-12-18, repo `0.0.58`)
- File: `tareas/fase3/13c-1_input_cliente.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Capture the local input, pack it as a 17 B `InputCmd` and send it to the host at 30 Hz on channel 1, keeping a copy for prediction, without sending positions or results.

## 3. Context and initial state

- `13a-3` left the packet API; `13b-2` left the host queue (the format reference). There is no input sending from the client.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\03_INPUT_Y_EVENTOS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\02_TRANSPORTE_ENET.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\protocol.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\src\transport.rs`

## 5. Dependencies

- `13a-3` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- An own 30 Hz accumulator independent of the render and of the 64 Hz tick.
- Build the `InputCmd`: local `tick`, `wish_x`, `wish_z`, `yaw`, `pitch`, `flags`.
- Pack it into 17 B; the wire packet is 18 B with `type = 0x02`.
- Send on channel 1, sequenced unreliable (never unsequenced).
- Store the `InputCmd` in the prediction ring buffer.
- A monotonic local `tick` with `u32` wrap.
- No sending without an active connection.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\client_input.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\protocol.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs` (wiring), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\client_input.rs`

## 8. Out of scope

- Prediction (`13c-2`) and reconciliation (`13c-3`).
- Discrete actions (`13d-1`).
- Lag compensation; changing the `flags` bits defined in `multiplayer/03_INPUT_Y_EVENTOS.md`.

## 9. Implementation plan

1. Implement the 30 Hz accumulator as a pure struct driven by injected time.
2. Build and encode the `InputCmd`; add the ring-buffer copy.
3. Wire it into the client loop.

## 10. Acceptance criteria

- [ ] About 30 commands per second are sent, not one per frame.
- [ ] The packet measures 18 B (1 + 17).
- [ ] Channel 1, sequenced unreliable.
- [ ] The local `tick` advances and supports the wrap.
- [ ] No input is sent without a connection.
- [ ] The stored copy equals what was sent.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Pure tests with injected time (30 Hz over 10 s = 300 ±1 commands); codec round trip; no-alloc.

## 12. Risks and findings

- Sending per frame would raise the traffic to 60–144 Hz: unacceptable.
- The host limits to 60 commands/s; do not approach double without measurement.
- `yaw`/`pitch` ×100 must match the convention of `06`.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/03_INPUT_Y_EVENTOS.md`: only if behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

```text
RESULT  13c-1 — done in core; app send wiring blocked (finding)
COMMITS  d48f205, bc77e3d
CI       50197167004 green (all jobs, including Windows 7 Build, Wine smoke, fmt, clippy,
         Tests Linux/Windows, no_alloc, Miri and net jobs); red run 50196934174 recorded below
FILES    crates/openstrike-core/src/net/client_input.rs (new)
         crates/openstrike-core/src/net/protocol.rs (INPUT_RATE_HZ, INPUT_ANGLE_SCALE,
         encode_yaw_x100, encode_pitch_x100)
         crates/openstrike-core/src/net/mod.rs (module + re-exports, bookkeeping outside §7)
         crates/openstrike-core/tests/client_input.rs (new)
         VERSION, Cargo.toml, CHANGELOG.md, GUIDE_VERSION, VERSION (guide), CHANGELOG.md (guide)
         02_TAREAS.md, 03_CODIGO_MAP.md, tareas/fase3/13c-1_input_cliente.md and docs/guide copies
TESTS    cargo clippy -p openstrike-core --all-targets --locked -- -D warnings (local:
         green on x86_64-pc-windows-gnu nightly-2026-10-14)
         cargo test -p openstrike-core --locked --test client_input (10 passed)
         cargo test -p openstrike-core --locked --test input_queue --test no_alloc (11 + 7 passed)
         cargo test -p openstrike-core --locked --lib (144 passed, 4 new client_input unit tests)
CRITERIA
[x] 1. About 30 commands per second are sent, not one per frame
    evidence: tests thirty_hertz_over_ten_seconds_is_three_hundred_commands
    (300 sends over 10 s in 1 ms steps and at 16 ms frames) and 4 InputClock unit tests
[x] 2. The packet measures 18 B (1 + 17)
    evidence: test packet_is_eighteen_bytes_round_trips_and_matches_the_stored_copy
[x] 3. Channel 1, sequenced unreliable
    evidence: PacketType::Input.channel() == CHANNEL_REALTIME == 1 in the same test;
    the transport API send_realtime already sends channel 1 sequenced unreliable
[x] 4. The local tick advances and supports the wrap
    evidence: test local_tick_advances_and_wraps_with_u32 (u32::MAX -> 0 with history on both sides)
[x] 5. No input is sent without a connection
    evidence: test no_input_is_sent_without_a_connection and unit test disconnected_sender_ignores_poll
[x] 6. The stored copy equals what was sent
    evidence: test packet_is_eighteen_bytes_round_trips_and_matches_the_stored_copy
    (history_at == last_sent == decode_packet, byte-for-byte re-encode)
[x] 7. Common Rust gates
    evidence: local clippy/rustfmt green; CI run 50197167004 green in all jobs; no unsafe
    in core (forbid); no_alloc test green
FINDINGS 1. Wiring the send into the app client loop is blocked: main.rs has no access to
         the private ClientSession owned by ui/multiplayer_screen.rs, and neither that file
         nor openstrike-net (ClientSession has no send API) is in §7. The core module
         enforces the connected gate and produces the 18 B packet; the Transport::send_realtime
         call must be wired by a task allowed to touch those files.
         2. pub mod client_input + re-exports in core/src/net/mod.rs is one-line bookkeeping
         outside §7 (same pattern as 7b/13b-2/13b-3).
         3. Red CI run 50196934174 failed only the Generate lockfile job: Cargo.lock still
         listed the three workspace packages at 0.0.57 after the 0.0.58 bump. Cargo.lock was
         updated to 0.0.58 (no dependency change) and the run repeated.
NOT VERIFIED The end-to-end UDP send of PKT_INPUT from the app client loop (blocked above)
         and the manual 2-player test (belongs to 13e).
VERSIONS: guide 3.10.28 · repo 0.0.58+bc77e3d · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.58_2026-12-18_run-50197167004
NEXT     13c-2 (local prediction, needs 13c-1, 13b-2 and M-6, all ✅) — do not start it
```

