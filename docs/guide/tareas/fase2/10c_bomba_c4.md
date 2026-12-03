# 10c — C4 bomb

## 1. Identification

- ID: `10c` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/10c_bomba_c4.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement planting, defusing, the timer, the explosion and the C4 victory conditions, with host validation and visible state in the HUD.

## 3. Context and initial state

- `10a` left phases and victory conditions; `M-4` left bomb sites A/B. There is no C4.
- Defuse progress when interrupted: `06` says "keeps progress — decide in 10c"; this task decides it (`D-42`, provisional until the user confirms it, `PD-4`).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\06_RONDAS_ECONOMIA_C4.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\rounds.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\zones.rs`

## 5. Dependencies

- `10a` ✅.
- `M-4` ✅ (Rust port of the legacy `4c`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- The T team receives the C4 at the start of the round (or according to the rule of `10a`).
- Plant for **3 s** inside bomb site A/B.
- **40 s** timer.
- Defuse **10 s** without kit and **5 s** with kit.
- Defuse progress when released is **lost**: a single constant `DEFUSE_KEEPS_PROGRESS = false` (`D-42`).
- Explosion with radius and damage; T victory.
- The host validates plant, defuse and explosion.
- HUD: state, timer and progress.
- Reset at the end of the round.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\bomb.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\hud_state.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\bomb.rs`

## 8. Out of scope

- Rounds (`10a`) and economy (`10b`).
- The C4 model or animation.
- Defuse with persistent progress (not in v1; documented).
- Networking (`13d-*`), except the event API.
- Changing the times of `06`.

## 9. Implementation plan

1. Model the bomb state machine with tick counters.
2. Implement plant/defuse with interruption rules and the kit.
3. Implement the explosion and the victory hooks; write the tests.

## 10. Acceptance criteria

- [ ] Only T plants and only in A/B.
- [ ] Planting takes 3 s and is interrupted if the player moves/releases.
- [ ] The bomb explodes at 40 s and damages in a radius.
- [ ] Defuse takes 10 s without kit and 5 s with kit.
- [ ] Releasing the defuse resets the progress.
- [ ] The round ends correctly in each case.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; no-alloc; ticks injected.

## 12. Risks and findings

- The persistence of the defuse progress is not in `06`; it is fixed here as "lost" and marked provisional.
- Never use the wall clock; use ticks.
- The client does not decide the explosion.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `07_DECISIONES.md`: confirm or change `D-42` when the user answers `PD-4`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

