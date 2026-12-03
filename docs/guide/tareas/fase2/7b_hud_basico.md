# 7b — Basic HUD

## 1. Identification

- ID: `7b` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/7b_hud_basico.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Draw the game HUD with health, armour, money, ammo, active weapon, dynamic crosshair, damage flash and bomb indicator, reading confirmed state and without coupling to the physics.

## 3. Context and initial state

- `7a-1` and `7a-2` provide text and 2D shapes; `M-6` provides the crouch state. Weapons, economy and rounds may not exist yet: the HUD uses clear stubs and invents no values.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\07_HUD_MENUS_AJUSTES.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\draw2d.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\text.rs`

## 5. Dependencies

- `7a-2` ✅.
- `M-6` ✅ (Rust port of the legacy `5c`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `HudState` (data model in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`): hp, armour, money, ammo_mag, ammo_reserve, weapon, crouched, phase, bomb_active, crosshair.
- Bottom bar with panels and text.
- Dynamic crosshair depending on movement/shooting.
- Red damage flash with a timer.
- Bomb indicator when `bomb_active`.
- `Hud::draw(&HudState)` without allocations; the HUD never modifies player state.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\hud_state.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\hud.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs` (calling it)

## 8. Out of scope

- Radar and kill feed (`7c-1`), timer and scoreboard (`7c-2`), menus (`12*`).
- Real weapons (`8*`), economy (`10b`) or C4 (`10c`).
- Network HUD (`13*`).

## 9. Implementation plan

1. Define `HudState` with a documented stub source.
2. Draw the bar and numbers with cached strings (numbers via a stack buffer).
3. Add the crosshair, the flash and the bomb indicator.

## 10. Acceptance criteria

- [ ] HP, armour, money, ammo and weapon are visible.
- [ ] The crosshair opens when moving/shooting and returns.
- [ ] The damage flash appears and disappears.
- [ ] The bomb indicator responds to the state.
- [ ] No allocations per frame; the HUD does not change player state.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Unit tests of the crosshair/flash timers (pure, in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`); `gl-smoke` pixel checks; no-alloc test.

## 12. Risks and findings

- Do not duplicate weapon state: the HUD only reads.
- If `8e` does not exist, document the stub and do not hard-code gameplay numbers.
- Avoid regenerating text every frame; cache stable strings.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/07_HUD_MENUS_AJUSTES.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

