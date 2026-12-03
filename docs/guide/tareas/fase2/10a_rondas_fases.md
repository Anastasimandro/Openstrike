# 10a — Round phases and timer

## 1. Identification

- ID: `10a` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/10a_rondas_fases.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement the round state machine (freeze, buy, active, post), timers, victory conditions, side swap and reset between rounds.

## 3. Context and initial state

- `8e` left health/death/respawn; `M-4` left zones and spawns. There are no rounds.
- `06` defines times, the best-of-30 format, the side swap and the conditions.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\06_REFERENCIA_GAME.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\06_RONDAS_ECONOMIA_C4.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\health.rs`

## 5. Dependencies

- `8e` ✅.
- `M-4` ✅ (Rust port of the legacy `4c`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Phases: `Freeze`, `Buy`, `Active`, `Post`.
- Timers according to `06`: round 1:55, freeze 7 s, buy 20 s.
- Victory by elimination, bomb, defuse or time.
- Best of 30: 16 rounds to win; side swap on round 16.
- Round reset: HP, positions, weapons, grenades, C4, timers.
- The host decides the result and communicates it with a reliable event.
- A query API for the HUD and the network.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\rounds.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\rounds.rs`

## 8. Out of scope

- Economy and buying (`10b`); the C4 (`10c`).
- The timer HUD (`7c-2`).
- Round networking (`13d-*`), except the event API.
- Changing the times of `06`.

## 9. Implementation plan

1. Model the phase machine with tick counters.
2. Implement the four victory conditions and the score.
3. Implement the reset through a trait/callback set with documented null implementations for systems that do not exist yet.

## 10. Acceptance criteria

- [ ] The phases last what is indicated and transition only once.
- [ ] The four victory conditions work.
- [ ] The score and the round advance correctly.
- [ ] The side swap happens on round 16.
- [ ] The reset leaves a clean state.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` Linux and Windows; Miri; no-alloc; ticks injected (no real clock).

## 12. Risks and findings

- Never use the wall clock; use 64 Hz ticks.
- The reset must not depend on modules that do not exist yet; use callbacks or documented null functions.
- The bomb is integrated in `10c`; only the extension point is left here.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/06_RONDAS_ECONOMIA_C4.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

