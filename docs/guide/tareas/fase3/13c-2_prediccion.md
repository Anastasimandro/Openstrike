# 13c-2 — Local prediction

## 1. Identification

- ID: `13c-2` · Phase 3 · Status: ⬜ pending
- File: `tareas/fase3/13c-2_prediccion.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Predict the local player's movement by running `tick` with its input and keeping a 128-tick history `{tick, pos, vel, input}` ready for reconciliation.

## 3. Context and initial state

- `13c-1` sends `InputCmd` and keeps a copy; `13b-2` applies input on the host; `M-6` left `tick` at 64 Hz. There is no client prediction or history.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\04_SNAPSHOTS_PREDICCION.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`

## 5. Dependencies

- `13c-1` ✅.
- `13b-2` ✅.
- `M-6` ✅ (Rust port of the legacy `5b`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A ring buffer of 128 entries per client.
- Each entry: `tick`, `pos`, `vel`, `InputCmd`.
- Run `physics::pmove::tick` with the local input at the 64 Hz tick.
- The local render uses the current state without waiting for the host.
- Do not predict damage, death, economy or rounds.
- Overflow detection of the ring without corruption.
- API `Prediction::state_at(tick)` for `13c-3`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\predict.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\predict.rs`

## 8. Out of scope

- Correcting with the host (`13c-3`).
- Interpolating remotes (`14b-1`).
- Changing `tick` or its constants.
- Weapon or grenade prediction.

## 9. Implementation plan

1. Implement the ring with `u32`-wrap-safe lookup.
2. Wire it to `tick` and the input copy of `13c-1`.
3. Test overflow, lookup and determinism against a host-side run.

## 10. Acceptance criteria

- [ ] The local player moves without waiting for the host.
- [ ] The ring keeps 128 ticks and overwrites the oldest.
- [ ] Lookup by tick returns the right entry or "does not exist".
- [ ] No allocation per tick.
- [ ] The `u32` wrap does not break the lookup.
- [ ] A host-side `tick` run over the same inputs gives a bit-identical state (the determinism that reconciliation depends on).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; cross-platform hash of a 128-tick prediction (H-19); no-alloc.

## 12. Risks and findings

- `Renderer::draw_frame(alpha)` ignores alpha; do not depend on it.
- Storing the input is essential for re-simulating.
- If the ring is too short, everything ends in a snap.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/04_SNAPSHOTS_PREDICCION.md`: only if behaviour differs.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

