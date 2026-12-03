# 15 — Spectator

## 1. Identification

- ID: `15` · Phase 3 · Status: ⬜ pending
- File: `tareas/fase3/15_espectador.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Allow watching the match when dead or when joining without a slot: free camera or first-person camera of a teammate, target switching and return to play in the next round.

## 3. Context and initial state

- `13e` validates 2 players; `8e` leaves the death state; `10a` leaves phases and rounds. There is no spectator.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\08_BOTS_ESPECTADOR_RADIO_STATS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\04_SNAPSHOTS_PREDICCION.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\remote.rs`

## 5. Dependencies

- `13e` ✅.
- `10a` ✅.
- `8e` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Spectator mode on death and when entering without a slot.
- A first-person camera of a living teammate, or a free camera.
- Target switching with keys (next/previous).
- The target's name and HP in the HUD.
- Return to playing at the start of the next round.
- The spectator sends no movement input or actions.
- It does not reveal information the player must not see (by default only their team while the round continues).

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\game\spectator.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\spectator_view.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\spectator.rs`

## 8. Out of scope

- A recorded demo/replay.
- A free camera with full flight (if implemented, limited and documented).
- Spectator anti-cheat.
- Spectator voice or radio (`17`).

## 9. Implementation plan

1. Implement the spectator state machine and the target selection as pure code.
2. Use the interpolated pose of the target (`14b-1`) for the camera.

## 10. Acceptance criteria

- [ ] On death the spectator mode is entered without a crash.
- [ ] The target can be switched between valid players.
- [ ] The camera follows the target stably.
- [ ] The spectator neither moves nor shoots.
- [ ] At the start of the next round the player goes back to playing.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; manual 2-player test.

## 12. Risks and findings

- Watching enemies live can give an advantage by voice; document the rule.
- A first-person camera of another player needs its interpolated pose.
- Do not couple the spectator to the local prediction.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

