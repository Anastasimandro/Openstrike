# 12b — Menu UI

## 1. Identification

- ID: `12b` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/12b_menu_ui.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Build the main-menu side panel with Play, Settings, Credits and Quit buttons, navigable with keyboard and mouse, consistent with the 3D scene.

## 3. Context and initial state

- `12a` left the 3D scene and the state machine; `11` left persistent settings. There are no buttons or menu navigation.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\07_HUD_MENUS_AJUSTES.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\state.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\draw2d.rs`

## 5. Dependencies

- `12a` ✅.
- `11` ✅.
- `7a-1` ✅.
- `7a-2` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A side panel with the buttons Play, Settings, Credits and Quit.
- Navigation with arrows/WASD, Enter and the mouse.
- Visible hover/focus state.
- "Play" starts the offline match.
- "Settings" opens the menu of `11`.
- "Credits" shows licences and authors (fixed text in v1).
- "Quit" closes cleanly.
- No per-frame allocations.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\menu.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\state.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`

## 8. Out of scope

- The multiplayer menu (`12c`).
- Internal settings (`11`).
- Dynamic credits from a file (v1 may use fixed text).
- Complex animations or 3D transitions.

## 9. Implementation plan

1. Read the state machine and the 2D primitives.
2. Build the button widget and the focus logic as pure code.
3. Wire the four actions.

## 10. Acceptance criteria

- [ ] The four buttons are visible and respond.
- [ ] Keyboard and mouse navigation works.
- [ ] "Settings" opens and returns correctly.
- [ ] "Play" starts the offline match.
- [ ] "Quit" closes without a crash.
- [ ] The UI aligns at 1280×720 and 1024×768.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Pure unit tests of the focus/navigation logic; `gl-smoke` pixel checks at both resolutions.

## 12. Risks and findings

- Focus must not be lost when changing resolution.
- Do not load the game map before pressing Play.
- Avoid regenerating text every frame.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/07_HUD_MENUS_AJUSTES.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

