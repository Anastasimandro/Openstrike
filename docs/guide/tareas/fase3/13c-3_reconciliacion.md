# 13c-3 — Reconciliation

## 1. Identification

- ID: `13c-3` · Phase 3 · Status: ⬜ pending
- File: `tareas/fase3/13c-3_reconciliacion.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Compare the predicted state with the authoritative one using `lastInputTick`, ignore errors below 1.0 u, re-simulate from the checkpoint when the error is larger, and snap if there is not enough history.

## 3. Context and initial state

- `13c-2` left prediction and the 128-tick history; `13b-3` left snapshots with `lastInputTick` and the 31 B state (D-15). There is no reconciliation.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\04_SNAPSHOTS_PREDICCION.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\predict.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\snapshot.rs`

## 5. Dependencies

- `13c-2` ✅.
- `13b-3` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Read `lastInputTick` and the authoritative state of the local player.
- `lastInputTick == 0` → do not reconcile.
- Error < 1.0 u → ignore.
- Error ≥ 1.0 u → start from the host state and re-simulate the stored inputs up to the current tick.
- No history or a failed replay → snap.
- Counters: corrections, snaps, mean/maximum error.
- Do not smooth the snap in v1.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\reconcile.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\reconcile.rs`

## 8. Out of scope

- Changing the 1.0 u threshold without measurement.
- Rewinding the world or other players.
- Interpolation (`14b-1`); lag compensation; changing the snapshot format.

## 9. Implementation plan

1. Implement the decision table of `multiplayer/04` §6 as a pure function.
2. Implement the re-simulation from the checkpoint with the stored inputs.
3. Add the counters; test each branch.

## 10. Acceptance criteria

- [ ] An error < 1.0 u produces no visible correction.
- [ ] An error ≥ 1.0 u re-simulates and converges.
- [ ] Without history → snap, no crash.
- [ ] `lastInputTick = 0` does not reconcile.
- [ ] A future `lastInputTick` is discarded.
- [ ] The counters match the test cases.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc; a simulated host/client pair with injected loss and reordering converges.

## 12. Risks and findings

- Frequent snaps indicate diverging prediction or a misaligned clock.
- The recipient's checkpoint must be unambiguous: it depends on `13b-3`.
- Do not correct other players' positions here.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

