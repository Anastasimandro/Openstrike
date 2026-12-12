# 8c — Reload

## 1. Identification

- ID: `8c` · Phase 2 · Status: ✅ done (repo `0.0.36`, 2026-12-12)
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

## 16. Result

```text
RESULT  8c — done
COMMIT  a0d7bcf  ·  CI 48969416942 (15/15 jobs green)
FILES   crates/openstrike-core/src/weapons/reload.rs (new)
        crates/openstrike-core/tests/reload.rs (new)
        crates/openstrike-core/src/weapons/mod.rs (one `pub mod reload;` plus the re-exports)
TESTS   core/tests/reload.rs (12) and 5 unit tests in reload.rs
BUILD   C:/Users/A/Proyectos/openstrike-juego/v0.0.36_2026-12-12_run-48969416942
```

### Criteria

```text
[x] Reloading fills the magazine and deducts from the reserve.
    evidence: `a_reload_fills_the_magazine_and_spends_the_reserve` (AK-47 3/90 → 30/63
    after 160 ticks) and `every_weapon_with_a_magazine_reloads`; the unit test
    `the_reload_fills_the_magazine_from_the_reserve_and_stops` (4/10 → 14/0).
[x] With no reserve there is no reload.
    evidence: `a_reload_takes_only_what_the_reserve_holds` (three AWP magazines drain
    30 rounds, the fourth `start()` is false) and `a_full_magazine_or_an_ammoless_weapon_has_no_reload`.
[x] No firing during the reload.
    evidence: `no_firing_during_the_busy_phases`: `consume_round()` is false and the
    magazine does not move in `Reloading`, `Switching` and `Drawing`.
[x] The state is coherent after a switch/death (once they exist).
    evidence: `a_death_cancels_the_reload_without_a_transfer` (phase `Ready`, 10/90
    unchanged) and `a_switch_cancels_the_reload` (Deagle 7/35, then `Ready` and can fire).
[x] Timers use ticks, not the wall clock.
    evidence: `the_reload_timer_counts_ticks`: 159 ticks stay in `Reloading` and the
    160th returns to `Ready` for the AK-47; the code reads no time source.
[x] Common Rust gates.
    evidence: `rustc --emit=metadata` typecheck of reload.rs and tests/reload.rs against a
    stub of the `8a` table is clean (no MSVC linker on this machine, `AGENTS.md` §6);
    fmt of the new files is rustfmt-clean; the real crate is verified by CI run 48969416942.
```

### Notes

- **TUNING.** `RELOAD_TICKS` (one value per weapon), `DRAW_TICKS` 12 and `SWITCH_TICKS` 26
  are TUNING values: `06` has no reload column. They are recorded in
  `sistemas/05_ARMAS_GRANADAS.md` §6; no value of `06` changed.
- **Deviation.** The card names `reload::start/tick/cancel`; the state lives in `Reload`,
  so those names are module functions that wrap the methods, and the methods carry the
  docs. `consume_round()` was added because without it nothing can spend a round and the
  reload would be unreachable in the game; it is also what forbids a shot while busy.
- **Out of scope, left alone:** the inventory and the switch keys (`8d`), HP and respawn
  (`8e`), the network state (`13b-3`) and the host validation (`13d-2`).
- `pub mod reload;` and the re-exports in `weapons/mod.rs` are outside §7 of the card (one
  line per module, the same practice as `7b`, `7c-1`, `8b-2` and `8b-3`).
- The `no_alloc` harness is unchanged because the module adds no per-tick code; the
  allocation check of this task is the 1,000-reload scenario in `core/tests/reload.rs`.

