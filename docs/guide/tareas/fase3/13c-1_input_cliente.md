# 13c-1 — Client input

## 1. Identification

- ID: `13c-1` · Phase 3 · Status: ⬜ pending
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

