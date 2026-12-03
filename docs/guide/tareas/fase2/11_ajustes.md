# 11 — Complete settings

## 1. Identification

- ID: `11` · Phase 2 · Status: ⬜ pending
- File: `tareas/fase2/11_ajustes.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Implement persistent video, audio, mouse, keyboard, crosshair and network settings, with a validated `config/settings.cfg` file and safe default values.

## 3. Context and initial state

- `M-8` left audio; `7a-1` left text. There is no configuration system or settings menu; the game uses fixed values in code.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\07_HUD_MENUS_AJUSTES.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`

## 5. Dependencies

- `M-8` ✅ (Rust port of the legacy `6a`).
- `7a-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Video: resolution, fullscreen, vsync.
- Audio: master and effects volume.
- Mouse: sensitivity, inversion, raw input if feasible.
- Keyboard: rebinding of the main actions.
- Crosshair: size, colour, style.
- Network: name, port, last IP.
- `config/settings.cfg` as `key=value` with an own parser in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` (no extra crates).
- Validation on load; defaults if the file is missing or corrupt.
- Reachable from the menu and with ESC in game.
- Atomic saving (temporary file + rename) where the system allows it.
- The fixed 1280×720 projection becomes a function of the chosen resolution.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\settings.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\ui\settings_screen.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\settings.rs`, `C:\Users\A\Proyectos\Openstrike\fuzz\fuzz_targets\fuzz_settings.rs`

## 8. Out of scope

- The main menu (`12a`/`12b`).
- Multiple profiles or cloud sync.
- Advanced rebinding of every device.
- GL 3+ graphics options.
- Telemetry or sending the configuration anywhere.

## 9. Implementation plan

1. Define the settings struct with defaults and valid ranges.
2. Write the parser/serializer; add the fuzz target.
3. Build the settings screen with `7a-1`/`7a-2` and apply the values.
4. Handle the resolution change (recreating GL resources as needed).

## 10. Acceptance criteria

- [ ] Settings persist after a restart.
- [ ] A corrupt file does not prevent starting.
- [ ] Out-of-range values are corrected to defaults.
- [ ] Rebinding works for the main actions.
- [ ] The menu opens with ESC in game.
- [ ] No leaks or crashes when changing resolution.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core`; the fuzz target never panics; a round-trip test of save/load; Windows and Linux key names are the same strings.

## 12. Risks and findings

- Changing the resolution may recreate the GL context; handle textures/VBOs.
- Do not store the session token in `settings.cfg`.
- Key names must be stable between Windows and Linux.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/07_HUD_MENUS_AJUSTES.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

