# 13d-1 — Event protocol

## 1. Identification

- ID: `13d-1` · Phase 3 · Status: ✅ done (repo `0.0.61`, 2026-12-18)
- File: `tareas/fase3/13d-1_eventos_protocolo.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement `PKT_EVENTO` (0x07) on channel 0 with an 8 B header, a per-event payload, window deduplication and discard of late events.

## 3. Context and initial state

- `13a-3` left the reliable API; `13b-1` left session and slots; `10a` left the round phases; `8*` left the weapon actions. There are no action events.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\03_INPUT_Y_EVENTOS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\02_TRANSPORTE_ENET.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\wire.rs`

## 5. Dependencies

- `13a-3` ✅.
- `13b-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- 8 B header: `tipo`, `seq` (`u16`), `tick_cliente` (`u32`), `evento` (`u8`).
- A payload per event according to the table of `multiplayer/03_INPUT_Y_EVENTOS.md` (1–8).
- Sending on channel 0, reliable.
- `seq` per player and session, from 0.
- A 64-event window with a bitmap; duplicates and old ones are discarded.
- `tick_cliente` outside 128 ticks → discarded, without replay.
- Length validation per event; unknown event → `Err`.
- No position or client-computed damage is accepted.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\events.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\protocol.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\events.rs`, `C:\Users\A\Proyectos\Openstrike\fuzz\fuzz_targets\fuzz_decode_event.rs`

## 8. Out of scope

- Validation against the game state (`13d-2`).
- Implementing the actions themselves (`8*`, `9*`, `10*`).
- Chat (`0x04`): a type reserved by `06`, no implementation in v1 (F-17).
- Round (`0x03`): it already exists and is emitted by `10a`.
- Encryption or anti-cheat.

## 9. Implementation plan

1. Implement the codec for the 8 events with round-trip and golden-bytes tests.
2. Implement the 64-bit bitmap window and the tick window.
3. Add the fuzz target.

## 10. Acceptance criteria

- [ ] The header is exactly 8 B.
- [ ] Each event respects its payload and length.
- [ ] A duplicate inside the window → discarded.
- [ ] An old one outside the window → discarded.
- [ ] An event with the wrong length → discarded.
- [ ] Everything travels on reliable channel 0.
- [ ] The fuzz target runs 60 s without a panic.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; `fuzz-smoke`; no-alloc.

## 12. Risks and findings

- Deduplication is defensive: ENet already delivers once and in order.
- Do not confuse the event `seq` with the input `tick`.
- A `seq` that jumps a lot may indicate an application loss, not a network one.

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
RESULT  13d-1 — done
COMMITS  5befba6
CI       50318176482 green (all 45 jobs, including fmt, clippy, Tests Linux/Windows,
         no_alloc, Miri with events, fuzz-smoke with the 60 s fuzz_decode_event run,
         Windows 7 Build and Wine smoke)
FILES    crates/openstrike-core/src/net/events.rs (new)
         crates/openstrike-core/tests/events.rs (new)
         crates/openstrike-core/src/net/protocol.rs (EVENT_* constants)
         crates/openstrike-core/src/net/mod.rs (module + re-exports, bookkeeping outside §7)
         fuzz/fuzz_targets/fuzz_decode_event.rs + fuzz/corpus/fuzz_decode_event/* (new)
         fuzz/Cargo.toml, .github/workflows/ci.yml (fuzz bin, smoke step and Miri
         entry, bookkeeping outside §7)
         VERSION, Cargo.toml, Cargo.lock, CHANGELOG.md, GUIDE_VERSION,
         docs/guide/* (copies), VERSION (guide), CHANGELOG.md (guide),
         02_TAREAS.md, 03_CODIGO_MAP.md, tareas/fase3/13d-1_eventos_protocolo.md
TESTS    cargo clippy -p openstrike-core --all-targets --locked -- -D warnings (local:
         green on x86_64-pc-windows-gnu nightly-2026-10-14)
         rustfmt --check on net/events.rs, tests/events.rs, net/mod.rs and
         net/protocol.rs (green)
         cargo test -p openstrike-core --locked --test events --test no_alloc --lib
         (local: 13 events tests, 155 lib tests including the 4 events unit tests,
         7 no_alloc tests, all green)
CRITERIA
[x] 1. The header is exactly 8 B
    evidence: test header_is_eight_bytes_and_every_event_round_trips (EVENT_HEADER_LEN
    and Event::HEADER_SIZE 8; byte 0 type 0x07, 1–2 seq LE, 3–6 tick LE, 7 evento)
[x] 2. Each event respects its payload and length
    evidence: test header_is_eight_bytes_and_every_event_round_trips and
    test payload_bytes_are_exact (1 Fire 2 B, 2 Reload 0 B, 3 Switch 1 B, 4 Grenade
    5 B, 5 Plant 0 B, 6 Defuse 1 B, 7 Buy 2 B, 8 Radio 1 B; 13 B maximum)
[x] 3. A duplicate inside the window → discarded
    evidence: test duplicate_inside_the_window_is_discarded,
    test sequence_window_handles_the_u16_wrap and unit test
    window_shifts_and_marks_out_of_order_sequences (Duplicate counted, accepted not
    raised); unseen out-of-order seqs inside the window are accepted once
[x] 4. An old one outside the window → discarded
    evidence: test old_sequence_outside_the_window_is_discarded (63 behind duplicate,
    64 behind Late), test a_large_jump_clears_the_bitmap,
    test sequence_window_handles_the_u16_wrap; tick_cliente outside 128 ticks →
    TickOutOfWindow without moving the seq window
    (test tick_outside_the_window_is_discarded_without_replay)
[x] 5. An event with the wrong length → discarded
    evidence: test malformed_packets_are_refused (short payload, extra byte, reload
    with a byte) and test malformed_packets_and_bad_slots_are_counted (wrong_length
    counted); unknown evento → UnknownEvent
[x] 6. Everything travels on reliable channel 0
    evidence: test events_use_reliable_channel_zero (EVENT_CHANNEL 0,
    PacketType::Event.channel() 0, is_realtime false, Event::channel() 0); the send
    path is openstrike-net `send_reliable` on channel 0 (`PacketType::Event`)
[x] 7. The fuzz target runs 60 s without a panic
    evidence: CI run 50318176482, fuzz-smoke job, step "Fuzz the event codec and
    window for 60 s" (cargo fuzz run fuzz_decode_event -- -max_total_time=60) green;
    4 corpus seeds (valid_fire, valid_reload, truncated_header, unknown_event)
[x] 8. Common Rust gates
    evidence: local clippy/rustfmt green; CI run 50318176482 green in all 45 jobs
    (Tests Linux/Windows, Windows 7 Build and Wine smoke, Miri with events); no
    unsafe in core (forbid); no_alloc test green (7 passed); events_allocate_nothing
    (1,000 cycles, 0 allocations)
FINDINGS 1. `pub mod events;` + re-exports in core/src/net/mod.rs, the [[bin]]
         fuzz_decode_event entry in fuzz/Cargo.toml, its corpus, its 60 s step in
         ci.yml and the `events` entry in the Miri matrix are bookkeeping outside §7
         (same pattern as 13b-2/13b-3/13c-3).
         2. The 128-tick window is symmetric with a wrapping signed difference
         (|tick_cliente - host_tick| <= 128), like the window of 13b-2; the card does
         not fix the sign, so a tick up to 128 behind or ahead is accepted and
         anything further is TickOutOfWindow without replay.
         3. The deduplication window is per remote slot 1–9: host slot 0 and slots
         >= 10 are refused and counted (same rule as InputQueues of 13b-2).
         4. The window receiver (EventWindows) is the core API; wiring it into the
         host loop and the app loop (main.rs, ui/multiplayer_screen.rs) is outside
         §7 and stays with 13d-2/13e.
NOT VERIFIED The 2-player manual test (belongs to 13e); local Miri was not run (CI
          Miri jobs cover the events binary and the lib).
VERSIONS: guide 3.10.31 · repo 0.0.61+5befba6 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.61_2026-12-18_run-50318176482
NEXT     13d-2 (host validation, needs 13d-1 ✅, 13b-2 ✅, 8c ✅, 8d ✅ and 10c ✅) —
         do not start it
```

