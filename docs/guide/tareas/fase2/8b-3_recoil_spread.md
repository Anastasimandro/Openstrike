# 8b-3 — Recoil and spread

## 1. Identification

- ID: `8b-3` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/8b-3_recoil_spread.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement recoil and spread patterns per weapon, reproducible and learnable, with an accurate first shot and scaling by movement, crouching and fire rate, with no non-deterministic randomness in the authoritative simulation.

## 3. Context and initial state

- `8a` has the table, `8b-1` the raycast and `8b-2` the damage. There is no recoil or spread. The client may display the pattern, but the host validates.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\table.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\raycast.rs`

## 5. Dependencies

- `8b-2` ✅.
- `8a` ✅.
- `8b-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Per-weapon recoil pattern: a fixed array of `yaw`/`pitch` increments.
- The first shot of a burst is accurate.
- Base spread, by movement, by air, by crouching and by previous shots.
- Pattern recovery when firing stops.
- Deterministic PRNG (xorshift32) seeded with `server_tick ^ player_id`; never a general-purpose RNG crate.
- `shot_direction(...)` returns the final direction.
- Reproducibility tests: the same seed gives the same direction.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\recoil.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\recoil.rs`

## 8. Out of scope

- Damage (`8b-2`) or raycast (`8b-1`).
- Lag compensation; network recoil prediction (`13c-*`).
- Changing a weapon's pattern without data and a decision.

## 9. Implementation plan

1. Define the pattern arrays and the spread model with named constants.
2. Implement the PRNG and `shot_direction`.
3. Write the tests.

## 10. Acceptance criteria

- [ ] The first shot is accurate; automatic fire scales.
- [ ] The pattern is reproducible with the same seed.
- [ ] Moving or being airborne raises the spread; crouching lowers it.
- [ ] The pattern recovers after firing stops.
- [ ] No `rand` crate and no `f64`; no allocations.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; cross-platform hash of a 1,000-shot sequence (H-19).

## 12. Risks and findings

- The patterns are not in `06`; mark them `// TUNING` until validated at runtime.
- Client randomness cannot decide the impact; only the host.
- A badly seeded PRNG produces repeated patterns between players; include the id.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

