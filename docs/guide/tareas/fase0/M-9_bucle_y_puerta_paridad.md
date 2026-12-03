# M-9 — Main loop at 64 Hz, input and the parity gate

## 1. Identification

- ID: `M-9` · Phase 0 — Foundations and Rust migration · Status: ⬜ pending
- File: `tareas/fase0/M-9_bucle_y_puerta_paridad.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Port `main`: the 64 Hz accumulator loop, input handling and glue, then run the **parity gate** — the checklist that must be fully green before any game-feature task (phases 2–4) can start.

## 3. Context and initial state

- Legacy `main.c`: `TICK_RATE 64`, `SENSITIVITY 0.15`, `PITCH_MAX 89`; init order SDL → GL attributes → window → context → vsync → renderer → map → textures → audio → player → relative mouse; events (quit/ESC, mouse motion accumulated, keyboard polling W/S/A/D/LCTRL/LSHIFT, **SPACE rising edge** = jump); `update(dt)`: yaw/pitch (clamp ±89) → forward/right → normalised wish → `tick` → **consume the jump edge** → camera; 250 ms frame clamp; shutdown order audio → textures → renderer → context/window → SDL quit.
- The Windows release must not show a console (`-mwindows`): logs must go to a file or they are invisible.
- The README is stale (finding F-32).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\08_HIPOTESIS_PRUEBAS.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\main.c`

## 5. Dependencies

- `M-6` ✅.
- `M-7` ✅.
- `M-8` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`: the init/shutdown order above; accumulator with the 250 ms clamp; edge detection and **consumption of the jump edge after the tick**; yaw/pitch handling; camera from `view_height`; `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`.
- File logger (`openstrike.log` next to the exe, small, rotated by truncation at start) and a panic hook that writes `crash.txt`.
- Audio failure never aborts (`D-39`); a missing texture/WAV never aborts.
- `--version` and `--selftest` command-line flags (the latter runs the loop headless for N ticks, for CI/Wine). `--version` prints the game version (from `VERSION`), the short commit hash and the pinned toolchain date; the first line of `openstrike.log` repeats it.
- Rewrite `README.md` (what it is, how to run, controls, build with CI, Windows 7 note, licence).
- **Parity gate checklist** recorded in the task report and in `02_TAREAS.md`:
  1. Golden parity tests green (`M-4`, `M-5`, `M-6`).
  2. `gl-smoke` green (`M-7`).
  3. `no_alloc` green including a frame-loop test.
  4. `win7-build` + import gate + `wine-smoke` green (`M-2`).
  5. **H-13 measured:** tick time and frame time of C vs Rust on the same map, same machine, 3 runs each, recorded in `08_HIPOTESIS_PRUEBAS.md` (threshold Rust ≤ 1.10 × C).
  6. The Windows artifact is downloaded to `C:\Users\A\Proyectos\openstrike-juego` and the test room is playable by the user (path in the report).
  7. Every finding F-21…F-35 assigned to the migration is closed or explicitly handed to a named task.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\platform\**` (logging only), `C:\Users\A\Proyectos\Openstrike\crates\openstrike\tests\**`
- `C:\Users\A\Proyectos\Openstrike\README.md`, `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml`

## 8. Out of scope

- Any gameplay or HUD feature.
- Removing the C code (`M-10`).
- Changing physics constants.

## 9. Implementation plan

1. Read `main.c`; port the init/shutdown sequence; add the logger and the panic hook.
2. Port the loop and the input logic; keep the jump-edge consumption exactly where the C code has it.
3. Add `--selftest`; wire it into `wine-smoke`.
4. Rewrite the README.
5. Run the gate checklist; measure H-13; download and test the build.

## 10. Acceptance criteria

- [ ] The game starts, shows the test room, lets the player walk, jump, crouch and look; holding SPACE does not auto-jump; a long pause does not explode the accumulator.
- [ ] With audio unavailable the game still starts and runs.
- [ ] All seven gate items are checked off with evidence (CI run links, measurement table, build path).
- [ ] H-13 result is recorded with hardware, method and the three runs; if Rust > 1.10 × C, the task stays 🟡 and a performance task is opened.
- [ ] A panic produces `crash.txt`; the Windows release has no console but writes `openstrike.log`.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- CI: all jobs; `wine-smoke --selftest`; manual play of the downloaded build.

## 12. Risks and findings

- Frame-time measurements on a CI runner are noisy; measure on the user's machine or on the target hardware, and say which.
- The jump-edge consumption is easy to get wrong when two ticks run in one frame; keep a unit test for it.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `02_TAREAS.md`: mark the whole migration chain; `03_CODIGO_MAP.md`: Part B rows; `08_HIPOTESIS_PRUEBAS.md`: H-13, H-18, H-19 results.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start any game-feature task; the user authorises phases 2–4 (PD-3).

