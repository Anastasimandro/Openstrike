# 8c — Reload

## 1. Identification

- ID: `8c` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/8c_recarga.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement the per-weapon reload state machine, with timings, reserve, valid cancellation and host validation.

## 3. Context and initial state

- `8a` has the magazine and reserve data. There is no weapon state or reload. The HUD of `7b` shows ammo with stubs.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\table.rs`

## 5. Dependencies

- `8a` ✅.
- `8b-2` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Per-weapon states: `Ready`, `Drawing`, `Reloading`, `Switching`.
- `reload::start`, `reload::tick`, `reload::cancel`.
- Reload time per weapon (a table; `// TUNING` if it is not in `06`).
- Transfer from reserve to magazine with limits (it never creates ammo).
- No firing during `Drawing`/`Reloading`/`Switching`.
- Cancellation only by weapon switch or death, following the documented rule.
- State queryable by the HUD and the network.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\reload.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\weapons\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\reload.rs`

## 8. Out of scope

- Inventory and weapon switching (`8d`).
- Network reload (`13d-*`).
- Reload animations or sounds.
- Changing magazines/reserves of `06`.

## 9. Implementation plan

1. Define the state enum and the per-weapon timing table.
2. Implement start/tick/cancel with tick counters.
3. Write the tests for every transition.

## 10. Acceptance criteria

- [ ] Reloading fills the magazine and deducts from the reserve.
- [ ] With no reserve there is no reload.
- [ ] No firing during the reload.
- [ ] The state is coherent after a switch/death (once they exist).
- [ ] Timers use ticks, not the wall clock.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; no-alloc.

## 12. Risks and findings

- Not all reload times are in `06`; mark them `// TUNING`.
- Never use the wall clock for the simulation; use ticks.
- The host must validate the reload on the network; never trust the client.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/05_ARMAS_GRANADAS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

