# 13d-2 — Host validation

## 1. Identification

- ID: `13d-2` · Phase 3 · Status: ⬜ pending
- File: `tareas/fase3/13d-2_validacion_host.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Validate on the host every `PKT_EVENTO` against the real state of the player and the world before applying it, with a reliable correction to the client and a logged reason.

## 3. Context and initial state

- `13d-1` left the event protocol; `13b-2` left the input applied; `8*`, `9*`, `10*` left the real actions. There is no authoritative validation of actions.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\multiplayer\03_INPUT_Y_EVENTOS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\06_RONDAS_ECONOMIA_C4.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\events.rs`

## 5. Dependencies

- `13d-1` ✅.
- `13b-2` ✅.
- `8c` ✅.
- `8d` ✅.
- `10c` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A table of checks per event (fire, reload, switch, grenade, plant, defuse, buy, radio).
- Alive state, phase, ammo, fire rate, ownership and economy.
- Rejection without applying and a reliable correction (an event or the next snapshot).
- Logging of the reason per player and event.
- A rate limit per event type.
- No automatic ban.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\net\validate.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\validate.rs`

## 8. Out of scope

- Implementing the actions.
- Anti-cheat, encryption or cheat detection.
- Lag compensation; changing rules of `06`.

## 9. Implementation plan

1. Implement each check as a pure function over the game state.
2. Build the correction path and the reason log (bounded, no allocation).
3. Test every accepted and rejected case.

## 10. Acceptance criteria

- [ ] Reloading without reserve → rejected and corrected.
- [ ] Buying without money or outside the zone → rejected.
- [ ] Firing without a weapon/ammo or in freeze → rejected.
- [ ] Planting outside the zone or without the C4 → rejected.
- [ ] Defusing as non-CT or far away → rejected.
- [ ] No rejection applies partial effects.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc; one test per row of the checks table.

## 12. Risks and findings

- Rejecting a shot must not block the following events.
- The correction cannot reveal hidden information (for example unseen enemy positions).
- The validation uses the tick's state, not the client's.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `multiplayer/03_INPUT_Y_EVENTOS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

