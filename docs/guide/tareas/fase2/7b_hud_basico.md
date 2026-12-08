# 7b — Basic HUD

## 1. Identification

- ID: `7b` · Phase 2 · Status: ✅ done (2026-12-08)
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

- [x] HP, armour, money, ammo and weapon are visible.
- [x] The crosshair opens when moving/shooting and returns.
- [x] The damage flash appears and disappears.
- [x] The bomb indicator responds to the state.
- [x] No allocations per frame; the HUD does not change player state.
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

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

## 16. Result

### Files

- `crates/openstrike-core/src/hud_state.rs` (new): `HudState`, `HudPhase`,
  `Crosshair`, `DamageFlash` and the stack `format_i32`.
- `crates/openstrike/src/renderer/hud.rs` (new): `HudLayout`, `crosshair_arms`,
  `money_line`, `ammo_line` and `Hud::draw`.
- `crates/openstrike/src/main.rs`: the state, its feed from the confirmed state
  and the draw after the world frame; `Simulation::horizontal_speed()`.
- `crates/openstrike-core/src/lib.rs` and `crates/openstrike/src/renderer/mod.rs`:
  **one line each** (`pub mod hud_state;`, `pub mod hud;`) so the two new files
  are reachable — see deviation 1.
- `crates/openstrike/tests/gl_smoke.rs`: the HUD block (draw-call delta, four
  pixel probes, the free crosshair centre, the flash and its fade, the C4 panel,
  0 allocations over 60 frames).
- `crates/openstrike-core/tests/no_alloc.rs`: the HUD scenario.
- Bookkeeping: `VERSION` `0.0.20`, `GUIDE_VERSION` `3.9.4`, `Cargo.toml`,
  `CHANGELOG.md`, `02_TAREAS.md`, `03_CODIGO_MAP.md`,
  `sistemas/07_HUD_MENUS_AJUSTES.md` and the `docs/guide/` copy.

### Deviations

1. **Two module declarations outside §7** (`core/src/lib.rs`,
   `renderer/mod.rs`): without them the new public modules are unreachable and
   nothing of `7b` compiles. One line each, no other change in those files.
2. **The stub's two 100-point bar scales are presentation, not gameplay.** `06`
   fixes no maximum health or armour (that arrives with `8e`), so
   `HudState::stub()` documents `hp_max = 100` and `armour_max = 100` as the scale
   of the full bar and `the_stub_uses_the_values_of_the_reference` pins them. The
   money (800 = `DINERO_INICIAL`) and the AK-47 30/90 are read from `06`; no
   value of the reference is invented.
3. **Nothing fakes the systems that do not exist.** There is no weapon (`8b-1`),
   no round (`10a`) and no bomb (`10c`), so `main.rs` passes `shooting = false`
   and the stub keeps `phase = None`, `flash` inactive and `bomb_active = false`:
   the HUD draws exactly the confirmed state.

### Acceptance criteria

| # | Criterion | Evidence |
|---|---|---|
| 1 | HP, armour, money, ammo and weapon are visible | `the_money_and_ammo_lines_are_built_on_the_stack` (`"$800"`, `"30 / 90"`), `the_layout_keeps_the_labels_on_their_rows` (both rows, both numbers and the money/weapon anchors inside the bar and clear of each other), and `gl-smoke` reads back the painted health bar at (40, 670) and the bottom bar at (1274, 714) |
| 2 | The crosshair opens when moving/shooting and returns | `the_crosshair_opens_while_moving_and_closes_again`, `a_shot_opens_the_crosshair_for_one_tick`, `the_crosshair_never_leaves_its_range` (a `NaN` speed counts as still, the total stays under `CROSSHAIR_MAX`) and `the_crosshair_opens_around_the_centre_without_covering_it`; `gl-smoke` sees the upper arm painted at (640, 353) and the centre pixel unchanged |
| 3 | The damage flash appears and disappears | `the_damage_flash_appears_and_disappears` and `a_hit_of_zero_points_does_not_flash`; `gl-smoke` finds the corner changed by the flash and identical again after `HUD_FLASH_TICKS` ticks |
| 4 | The bomb indicator responds to the state | `gl-smoke` draws `bomb_active = true`, reads the panel at (640, 604) and proves the crosshair centre is untouched; the panel, its frame and its label are skipped while the flag is false |
| 5 | No allocations per frame; the HUD does not change player state | `the_hud_state_and_number_formatting_do_not_allocate` (1 000 ticks with 0 allocations), `the_hud_tick_only_moves_the_timers`, `Hud::draw` taking `&HudState`, and `gl-smoke` (60 steady frames, 0 allocations) |
| 6 | Common Rust gates | `cargo fmt` clean on both new files; `cargo clippy --workspace --all-targets -- -D warnings` exit 0 locally; CI run `48091783749` on `8f6ffd9`, **all 15 jobs green** |

### Tests executed

- Local (pinned `nightly-2026-10-14`, GNU host):
  `cargo clippy --workspace --all-targets -- -D warnings` **exit 0** (`suboptimal_flops`
  allowed with its reason on `Crosshair::update`: `04` §6 forbids `mul_add`), and
  `cargo test --workspace` **exit 0** — 52 app lib tests (7 of them in `hud.rs`),
  42 core lib tests (10 in `hud_state.rs`), 6 `no_alloc`, the audio suite and the
  integration tests. `rustfmt --check` clean on `hud_state.rs` and `hud.rs`.
- `gl-smoke` is `cfg(target_os = "linux")` and only CI compiles and runs it. The
  first run of this task (`48087439118`) failed it — and `ASan`, which runs the
  same tests — before any pixel ran: `unused_mut` on `let mut state =
  HudState::stub()`, a warning the Windows `clippy` pass never sees because the
  file is compiled out there. Fixed in `9f1bbf0`.
- The second run (`48089597990` on `9f1bbf0`) failed `GL smoke` on the
  steady-state allocation check: 60 allocations over 60 frames, exactly one per
  frame. The cause was the empty phase line being measured — `Renderer::measure_text`
  asks the font for a line it has not cached and the font allocates per query —
  so the four measurements now go through a `measure` helper that skips an empty
  line (and the C4 label while the bomb is not planted). Fixed in `8f6ffd9`.
- CI: run **`48091783749` on `8f6ffd9`, all 15 jobs green** (`fmt`, `clippy`,
  `Tests (Linux)`, `Tests (Windows)`, `miri`, `asan`, `no-alloc`, `deny`,
  `fuzz-smoke`, `gl-smoke`, `version-check`, `win7-build`, `wine-smoke`,
  `Legacy C Build` and the lockfile job); `gl-smoke` ran the whole smoke test,
  HUD block included, in 2.81 s and reported 0 allocations.

