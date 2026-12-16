# 7c-2 — Round timer and scoreboard

## 1. Identification

- ID: `7c-2` · Phase 2 · Status: ✅ done
- File: `tareas/fase2/7c-2_timer_marcador.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Show the round and bomb timers, the CT/T score and the current phase, reading the rounds state without duplicating it and without desynchronising in multiplayer.

## 3. Context and initial state

- `7b` left the basic HUD; `10a` left the phase state machine and the round timer. The score is not drawn yet.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\07_HUD_MENUS_AJUSTES.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\06_RONDAS_ECONOMIA_C4.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\rounds.rs`

## 5. Dependencies

- `7b` ✅.
- `10a` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Round timer in `M:SS` format; bomb timer when planted.
- Score `CT n — n T`.
- Phase text (`FREEZE`, `BUY`, `ACTIVE`, `POST`).
- The HUD reads the `rounds` state; it does not recompute it.
- On the network it shows the state confirmed by the host.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\hud_state.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\hud.rs`

## 8. Out of scope

- Implementing rounds or economy (`10a`/`10b`).
- Pause menu (`12b`); per-player statistics (`18`).
- Respawn timer.

## 9. Implementation plan

1. Read the rounds state API; add the fields to `HudState`.
2. Format times with a stack buffer; draw.

## 10. Acceptance criteria

- [ ] The timer counts down coherently and does not restart by itself.
- [ ] The score shows CT and T correctly.
- [ ] The phase shows the expected text.
- [ ] With the bomb planted its timer appears.
- [ ] The HUD does not modify the round state.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Unit tests of the time formatting and of the HUD fields for each phase (ticks are injected; no real clock).

## 12. Risks and findings

- Never use the client's wall clock for the authoritative timer.
- If `10a` is not done, the task does not start (hard dependency).

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/07_HUD_MENUS_AJUSTES.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result

- Commit: `1b0794c` (repo `0.0.43`).
- CI run: `49759520671` (green in all 15 jobs; `fmt`, `clippy`, tests on Linux and Windows, Miri, fuzz smoke, Windows 7 build, Wine smoke, GL smoke, ASan).
- Files: `crates/openstrike-core/src/hud_state.rs`, `crates/openstrike/src/renderer/hud.rs`.
- Tests: `cargo test -p openstrike-core --lib hud_state` (19 tests, including the timer, score, `read_rounds` and countdown tests), the whole `openstrike-core` suite, `no_alloc` (7 tests), `cargo clippy -p openstrike-core --all-targets -D warnings` clean and `rustfmt --check` on both changed files. `openstrike` tests link against SDL2 on CI; locally only `clippy` for the app crate was run (no `hud.rs` warnings).
- Findings: `main.rs` and `gl_smoke.rs` are outside §7, so the game loop does not call `read_rounds` yet and no GL smoke case was added; the C4 timer fields stay with `10c`.
- Criteria:
  - [x] The timer counts down coherently and does not restart by itself — `the_hud_timer_follows_the_round_countdown_without_restarting`, `the_timer_is_formatted_as_minutes_and_seconds`.
  - [x] The score shows CT and T correctly — `the_score_line_shows_ct_and_t`.
  - [x] The phase shows the expected text — `the_timer_follows_the_round_countdown_without_restarting`, `the_phase_labels_are_the_four_phases_of_the_reference`.
  - [x] With the bomb planted its timer appears — `bomb_active` draws the timer line in the C4 panel; `format_timer(2_560)` is `0:40`.
  - [x] The HUD does not modify the round state — `the_hud_reads_the_rounds_without_modifying_them`.
  - [x] Common Rust gates — local fmt and clippy on the changed files are clean; CI run `49759520671` is green on Linux and Windows and the Windows 7 build job passed (`no_alloc` green).
- BUILD: `C:\Users\A\Proyectos\openstrike-juego\v0.0.43_2026-12-16_run-49759520671`

