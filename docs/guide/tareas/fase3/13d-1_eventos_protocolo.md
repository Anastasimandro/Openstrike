# 13d-1 — Event protocol

## 1. Identification

- ID: `13d-1` · Phase 3 · Status: ⬜ pending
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

