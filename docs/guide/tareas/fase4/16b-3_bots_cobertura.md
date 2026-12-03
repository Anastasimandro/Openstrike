# 16b-3 — Bot cover

## 1. Identification

- ID: `16b-3` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/16b-3_bots_cobertura.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Add cover search and use: choose a waypoint that breaks the enemy's line of sight, move there and peek to shoot without staying exposed.

## 3. Context and initial state

- `16b-1` leaves vision; `16b-2` leaves shooting; `16a` leaves navigation. There is no cover evaluation.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\08_BOTS_ESPECTADOR_RADIO_STATS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\vision.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\combat.rs`

## 5. Dependencies

- `16b-1` ✅.
- `16a` ✅.
- `16b-2` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Evaluate nearby waypoints by "breaks line of sight".
- Choose cover with a low cost (distance + exposure).
- Move to the cover with the existing navigation.
- Peek to shoot and return to cover.
- A limit on evaluations per tick.
- No complex team coordination.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\cover.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\bots_cover.rs`

## 8. Out of scope

- Team coordination or roles.
- Destructible cover; smoke as cover.
- Position learning.

## 9. Implementation plan

1. Implement the cover score with sampling and hysteresis.
2. Implement the peek/return state machine.

## 10. Acceptance criteria

- [ ] The bot chooses a cover that breaks the line of sight.
- [ ] It reaches the cover without getting stuck.
- [ ] It peeks, shoots and returns.
- [ ] The cost per tick is bounded.
- [ ] It does not oscillate between two covers.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc; a counter proves the per-tick evaluation bound.

## 12. Risks and findings

- Evaluating every waypoint every tick is expensive: sample.
- Without hysteresis the bot vibrates between covers.
- Cover must not be a wallhack: it uses only real vision.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

