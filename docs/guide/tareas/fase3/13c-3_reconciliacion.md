# 13c-3 — Reconciliation

## 1. Identification

- ID: `13c-3` · Phase 3 · Status: ✅ done (repo `0.0.60`, 2026-12-18)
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

## 16. Result

```text
RESULT  13c-3 — done
COMMITS  683b754
CI       50261962969 green (all 44 jobs, including fmt, clippy, Tests Linux/Windows,
         no_alloc, Miri with reconcile, Windows 7 Build and Wine smoke)
FILES    crates/openstrike-core/src/net/reconcile.rs (new)
         crates/openstrike-core/tests/reconcile.rs (new)
         crates/openstrike-core/src/net/mod.rs (module + re-exports, bookkeeping outside §7)
         .github/workflows/ci.yml (reconcile in the Miri matrix, bookkeeping outside §7)
         VERSION, Cargo.toml, Cargo.lock, CHANGELOG.md, GUIDE_VERSION,
         docs/guide/* (copies), VERSION (guide), CHANGELOG.md (guide),
         02_TAREAS.md, 03_CODIGO_MAP.md, multiplayer/04_SNAPSHOTS_PREDICCION.md,
         tareas/fase3/13c-3_reconciliacion.md
TESTS    cargo clippy -p openstrike-core --all-targets -- -D warnings (local: green on
         x86_64-pc-windows-gnu nightly-2026-10-14)
         rustfmt --check on net/reconcile.rs, tests/reconcile.rs and net/mod.rs (green)
         cargo test -p openstrike-core (local: all green, 12 reconcile tests, 3 reconcile
         unit tests, 7 no_alloc tests; golden traces and EXPECTED_TRACE_HASH unchanged)
CRITERIA
[x] 1. An error < 1.0 u produces no visible correction
    evidence: test error_below_one_unit_is_ignored_and_moves_nothing (0.5 u and 0.999 u
    ignored, pos/vel bits unchanged, counters ignored 2 / corrections 0)
[x] 2. An error >= 1.0 u re-simulates and converges
    evidence: test error_at_or_above_the_threshold_corrects (1.001 u corrects);
    test error_above_threshold_resimulates_and_converges (6-tick replay matches the host
    bit for bit and the next snapshot is ignored); test reconciliation_replays_across_the_u32_tick_wrap
[x] 3. Without history -> snap, no crash
    evidence: test without_history_it_snaps_to_the_host_state and
    test overwritten_history_snaps_to_the_host_state (pos/vel placed, errors 0, no panic)
[x] 4. lastInputTick = 0 does not reconcile
    evidence: test last_input_tick_zero_does_not_reconcile (Waiting, counters untouched)
[x] 5. A future lastInputTick is discarded
    evidence: test future_last_input_tick_and_invalid_state_are_discarded (future vs
    server_tick and vs last predicted tick, NaN state, num_players 11 all Discarded)
[x] 6. The counters match the test cases
    evidence: test counters_match_the_exercised_branches (ignored 2, corrections 2,
    snaps 1, discarded 1, errors 3, mean 1.0, max 2.0) and the other tests
[x] 7. Common Rust gates
    evidence: local clippy/rustfmt green; CI run 50261962969 green in all 44 jobs, Windows 7
    Build and Wine smoke included; no unsafe in core (forbid); no_alloc test green
    (7 passed); simulated loss/reordering test
    host_client_pair_with_loss_and_reordering_converges; reconciliation_allocates_nothing
    (1,000 cycles, 0 allocations)
FINDINGS 1. pub mod reconcile + re-exports in core/src/net/mod.rs and the reconcile entry in
         the Miri matrix of ci.yml are one-line bookkeeping outside §7 (same pattern as
         13c-2/13c-1/13b-3).
         2. The 31 B snapshot (D-15) does not carry the internal timers of PhysPlayer
         (ticks_on_ground, coyote_ticks, jump_buffer_ticks, crouch_transition). Replay
         starts from the predicted player's timers with the host position, velocity and
         flags; the wire format is not changed (out of scope).
         3. Prediction (13c-2, not in §7) has no setter for the corrected player: a
         correction builds a fresh Prediction via the public API and rebuilds the ring;
         when the jump flag was already held at lastInputTick and is still held on the
         first replayed tick, a fresh Prediction would see a false rising edge, so the
         accurate re-simulated state is kept in a fresh ring (history rebuilt from later
         predictions). A snap resets the ring; old snapshots are discarded by ENet channel 1.
         4. Future lastInputTick is checked against both server_tick and the last predicted
         tick; a snapshot whose lastInputTick is newer than the prediction is discarded
         rather than snapped.
         5. The app loop (main.rs) is outside §7, so the core API is ready for 13e but the
         offline demo does not reconcile yet.
NOT VERIFIED End-to-end reconciliation inside the app loop (main.rs outside §7), the
         2-player manual test (belongs to 13e), and local Miri (runs in CI).
VERSIONS: guide 3.10.30 · repo 0.0.60+683b754 · builds-layout 1
BUILD    C:/Users/A/Proyectos/openstrike-juego/v0.0.60_2026-12-18_run-50261962969
NEXT     13d-1 (event protocol, needs 13a-3 ✅ and 13b-1 ✅) — do not start it
```

