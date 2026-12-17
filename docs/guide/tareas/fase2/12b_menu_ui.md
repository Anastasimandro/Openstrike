# 12b — Menu UI

## 1. Identification

- ID: `12b` · Phase 2 · Status: ✅ done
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

## 16. Result

- **Status:** done (repo `0.0.49`, guide `3.10.19`).
- **Files:** `crates/openstrike/src/ui/menu.rs` (new), `crates/openstrike/src/main.rs`,
  `VERSION`, `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`. Required deviation outside §7:
  `crates/openstrike/tests/gl_smoke.rs` (declares the new `menu` module with `#[path]` and
  adds the pixel, budget, focus and zero-allocation checks at 1280×720 and 1024×768
  required by §11).
- **What was done:** `MainMenu` side panel with the four `MenuAction` buttons (Play,
  Settings, Credits, Quit), a visible focus/hover highlight, keyboard navigation
  (arrows/WASD move, Enter/Space activate, auto-repeat ignored), mouse hover and left
  click, a fixed credits overlay (`CREDITS_LINES`: GPLv3, SDL2, OpenGL, Rajdhani font,
  authors) and the pure `MenuLayout` rebuilt from the drawable size. `main.rs` wires Play
  (loads the game map and `Simulation` of `12a`), Settings (opens `SettingsScreen` of `11`
  over the menu scene, Escape closes and saves, returns to the panel), Credits (opens and
  closes the overlay, Escape or a click closes it), Quit (`running = false`, the existing
  clean shutdown), Escape closes the credits overlay, and `Game -> Menu` resets the focus
  to Play. One shape batch plus cached text lines, no per-frame allocations.
- **Tests:** 4 unit tests in `menu.rs` (layout fits at both resolutions, no overlap;
  focus wrap, activation and credits overlay; mouse hover/click; licences in the credits);
  `main.rs` unit test `menu_keys_move_the_focus_and_activate_without_repeat`; `gl_smoke`
  12b block (panel and buttons paint on the layout pixels, scene outside untouched, focus
  highlight changes, credits overlay paints and hides the panel, Escape closes it,
  draw-call budget, 60 steady frames at **0 allocations**, focus kept across the
  resolution change).
- **Criteria:**
  - [x] The four buttons are visible and respond — `the_panel_and_buttons_fit_at_both_resolutions`, `focus_wraps_and_activation_maps_every_button`, `mouse_hover_and_click_select_the_button_under_the_pointer`, `menu_keys_move_the_focus_and_activate_without_repeat` and the `gl_smoke` 12b pixel/budget block (`49945785186`).
  - [x] Keyboard and mouse navigation works — `menu_keys_move_the_focus_and_activate_without_repeat`, `mouse_hover_and_click_select_the_button_under_the_pointer`, `hover`/`click` wired in `main.rs` and exercised by the `gl_smoke` focus checks.
  - [x] "Settings" opens and returns correctly — `main.rs` opens `SettingsScreen` on `MenuAction::Settings`; Escape closes it and saves (`apply_audio_volume`), the menu panel is drawn again because `settings_screen.is_open()` is false.
  - [x] "Play" starts the offline match — `main.rs` loads `TEST_ROOM` and the `Simulation` on `MenuAction::Play` (the code moved from the `12a` Enter/Space handler).
  - [x] "Quit" closes without a crash — `MenuAction::Quit` sets `running = false`, the existing clean shutdown path.
  - [x] The UI aligns at 1280×720 and 1024×768 — `the_panel_and_buttons_fit_at_both_resolutions` and the `gl_smoke` 12b blocks at both drawable sizes (`assert_menu_panel`, focus highlight, credits overlay).
  - [x] Common Rust gates — CI run `49945785186` green (fmt, clippy, tests Linux and Windows, GL smoke, ASan, no-alloc, Miri matrix, fuzz smoke, Wine smoke, Windows 7 build with import gate); no `unsafe` in `openstrike-core`; `no_alloc` passes.
- **Findings:** `gl_smoke.rs` is outside §7 but required by §11; the credits text is fixed
  and the panel does not show the version or the player name; the settings screen keeps
  keyboard-only control (`11`); the four window actions (Play, Settings, Quit) were not
  exercised in an interactive window on this machine (the play/settings paths are the
  existing `12a`/`11` code wired to the new action match). The first CI run
  (`49944051956`, `a10fc16`) was red in
  `Tests (Linux)`, `Tests (Windows)`, `ASan` (the new `focus_wraps_and_activation_maps_every_button`
  test activated Credits and then tried to move the focus while the overlay was open) and
  `GL smoke` (`close_credits` counted as dead code in the integration test crate); both
  fixed in `961e9c7`.
- **CI / build:** implementation `a10fc16`, fixes `961e9c7`; Rust CI run `49945785186` green;
  `scripts/download_build.sh ci.yml 49945785186` → `BUILD: C:/Users/A/Proyectos/openstrike-juego/v0.0.49_2026-12-17_run-49945785186`.

