# 16c — Bot round behaviour

## 1. Identification

- ID: `16c` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/16c_bots_ronda.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Integrate the bots into the round logic: buy, choose a target by phase, plant/defuse, and respect freeze, economy and victory conditions.

## 3. Context and initial state

- `16b-2` and `16b-3` leave combat and cover; `10a`, `10b` and `10c` leave rounds, economy and the C4. There is no round behaviour.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\08_BOTS_ESPECTADOR_RADIO_STATS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\06_RONDAS_ECONOMIA_C4.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\rounds.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\bomb.rs`

## 5. Dependencies

- `16b-2` ✅.
- `16b-3` ✅.
- `10a` ✅.
- `10b` ✅.
- `10c` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- In freeze: do not move or shoot; orient.
- In buy: buy according to budget and a simple role.
- In active: go to the objective (site, defuse, hunt) according to the team.
- T with the C4: go to the site, plant if alone/safe.
- CT: defuse if the bomb is planted and it is safe.
- Respect victory and stop acting after the round ends.
- No advanced team coordination.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\round.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\bots_round.rs`

## 8. Out of scope

- Per-map strategies or advanced roles.
- Communication between bots.
- A bot economy different from the player's.
- Changing the rules of `06`.

## 9. Implementation plan

1. Implement the behaviour as a state machine driven by the round phase.
2. Reuse the player's purchase and plant validations.
3. Run a full round with bots on the test room.

## 10. Acceptance criteria

- [ ] In freeze the bots neither move nor shoot.
- [ ] They buy within budget.
- [ ] A T with the C4 plants at the site when appropriate.
- [ ] A CT defuses if it is safe.
- [ ] When the round ends they stop acting.
- [ ] A full round with bots finishes correctly.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc; a headless full-round simulation with a fixed seed.

## 12. Risks and findings

- Bots that stand still or loop make the round unplayable.
- Planting needs the same zone validation as the player.
- Without coordination they may ignore the bomb; accept and document it.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

