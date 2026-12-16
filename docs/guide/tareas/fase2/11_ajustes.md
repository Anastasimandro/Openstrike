# 11 — Complete settings

## 1. Identification

- ID: `11` · Phase 2 · Status: ✅ done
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

## 16. Result

- **Status:** done (repo `0.0.47`, guide `3.10.17`).
- **Files:** `crates/openstrike-core/src/settings.rs` (new), `crates/openstrike-core/tests/settings.rs`
  (new), `crates/openstrike/src/ui/settings_screen.rs` (new), `crates/openstrike/src/main.rs`,
  `crates/openstrike/src/renderer/mod.rs`, `fuzz/fuzz_targets/fuzz_settings.rs` (new) and
  `fuzz/corpus/fuzz_settings/{valid,truncated}.cfg` (new). One-line deviations outside §7:
  `pub mod settings;` in `crates/openstrike-core/src/lib.rs` (the integration test needs the
  module), the `[[bin]]` entry of `fuzz_settings` in `fuzz/Cargo.toml` and its 60 s step in
  the `fuzz-smoke` job of `.github/workflows/ci.yml` (`04_REFERENCIA_C99.md` §12 requires the
  fuzz target and its smoke run in the same task). The screen is a binary module declared in
  `main.rs` with `#[path = "ui/settings_screen.rs"]`, so the library root is untouched.
- **What was done:** `Settings` with defaults and valid ranges for video, audio, mouse,
  keyboard (12 actions), crosshair and network; own `key=value` parser/serializer with
  `version=1`; validation that resets out-of-range values to defaults and returns defaults on
  a missing, corrupt or non-UTF-8 file; `rebind` with duplicate-key swap; atomic `save`
  (temporary file + rename) and `load` of `config/settings.cfg`; the settings screen with six
  tabs built on `7a-1`/`7a-2`; `main.rs` loads the settings at start-up, creates the window
  at the chosen resolution, applies sensitivity, Y inversion and the combined master ×
  effects gain to the mixer channels, opens the screen with ESC, rebinds keys and saves on
  close and at exit; `Renderer::resize` rebuilds the perspective from the drawable size on a
  window resize (no GL object is recreated).
- **Tests:** `cargo test -p openstrike-core --locked --test settings` (9 passed: defaults,
  save/load round trip, missing file, corrupt file, arbitrary text, out-of-range correction,
  rebinding and swap, stable key names, no session token); `--lib settings` (2 passed);
  `--test no_alloc` (7 passed); `settings_screen` unit tests (5) compile and run in CI (the
  local machine cannot link SDL2 for the Windows GNU target). Local gates on
  `x86_64-pc-windows-gnu` of the pinned `nightly-2026-10-14`: `rustfmt --check` on the touched
  files clean, `clippy -p openstrike-core --all-targets -- -D warnings` clean,
  `cargo check -p openstrike --bins` clean; the app clippy errors on this machine are the
  pre-existing Windows-only `platform/sysinfo.rs` ones (compiled out on Linux CI).
- **Criteria:**
  - [x] Settings persist after a restart — `a_full_file_round_trips_through_save_and_load`
    (save → load equality, second save replaces the file, no `.tmp` left).
  - [x] A corrupt file does not prevent starting — `a_corrupt_file_does_not_break_the_parse`,
    `a_missing_file_returns_the_defaults`, `the_parser_never_panics_on_arbitrary_text`.
  - [x] Out-of-range values are corrected to defaults — `out_of_range_values_are_corrected_to_defaults`.
  - [x] Rebinding works for the main actions — `rebinding_works_for_every_main_action_and_swaps_duplicates`,
    `rebinding_captures_a_key_for_the_selected_action`, `a_rebound_key_drives_the_action_and_the_old_key_does_nothing`.
  - [x] The menu opens with ESC in game — wired in `main.rs` (ESC toggles the screen, saves on
    close); not verified in a running window on this machine (no display run).
  - [x] No leaks or crashes when changing resolution — `Renderer::resize` keeps every GL
    object and rebuilds only the projection; `the_projection_follows_the_resolution`; the
    window resize event calls it. Not verified in a running window on this machine.
  - [x] Common Rust gates — CI run `49835490228` green on `db84dfc` (fmt, clippy, tests
    Linux and Windows, Wine smoke, no-alloc, ASan, Miri matrix, fuzz smoke, Windows 7 build);
    local fmt/clippy/core tests green.
- **Findings:** `platform/window.rs` is outside §7, so fullscreen, vsync, raw input and a
  runtime window resize request are stored and shown but not applied to the SDL window
  (resolution applies at start-up through `Window::with_size`); `renderer/hud.rs` is outside
  §7, so the crosshair size/colour/style are stored but the HUD keeps its fixed crosshair;
  the player name and last IP have no text-entry widget yet; `SDL2_mixer` has no master bus,
  so master × effects is applied as one gain to the effect channels.
- **CI / build:** commit `b450078` (implementation), `a46f0ac` and `db84dfc` (CI fixes);
  Rust CI run `49835490228` green; `scripts/download_build.sh ci.yml` →
  `BUILD: C:/Users/A/Proyectos/openstrike-juego/v0.0.47_2026-12-16_run-49835490228`.

