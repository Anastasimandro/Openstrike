# 18 — Local stats

## 1. Identification

- ID: `18` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/18_stats.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Record and show local match statistics (kills, deaths, damage, assists, rounds) with simple disk persistence and no server.

## 3. Context and initial state

- `10a` leaves rounds; `8e` leaves death. There are no statistics. There are no accounts or external services.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\08_BOTS_ESPECTADOR_RADIO_STATS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\settings.rs`

## 5. Dependencies

- `10a` ✅.
- `8e` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `PlayerStats`: kills, deaths, damage dealt/taken, assists, rounds won/lost, accuracy (shots/hits).
- Updated on the authoritative host.
- A result screen at the end of the match and a query in pause.
- Local persistence in `config/stats.cfg` (the same own `key=value` parser as the settings, versioned; **the earlier guide named both `stats.json` and `stats.dat`: this file name is the one decision**).
- No upload to a server and no accounts.
- Statistics never alter gameplay.
- Writes happen at the end of a round, never inside the tick.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\stats.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\stats_screen.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\stats.rs`, `C:\Users\A\Proyectos\Openstrike\fuzz\fuzz_targets\fuzz_stats.rs`

## 8. Out of scope

- Global ranking or matchmaking.
- Statistical anti-cheat; telemetry; achievements.
- Network persistence.

## 9. Implementation plan

1. Define the struct and the save/load with versioning.
2. Hook the host events (kill, damage, round end).
3. Build the result screen.

## 10. Acceptance criteria

- [ ] Kills and deaths match the match events.
- [ ] Damage dealt/taken accumulates correctly.
- [ ] The statistics are saved and loaded.
- [ ] A corrupt file does not prevent starting.
- [ ] There is no external upload.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; the fuzz target runs 60 s without a panic; a save/load round trip.

## 12. Risks and findings

- Assists need a damage window; simplify and document it.
- Do not store personal data.
- If statistics are stored per player, define a stable key without an account.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md` (file name `stats.cfg`).

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

