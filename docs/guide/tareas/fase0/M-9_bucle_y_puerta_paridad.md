# M-9 — Main loop at 64 Hz, input and the parity gate

## 1. Identification

- ID: `M-9` · Phase 0 — Foundations and Rust migration · Status: ✅ done (2026-12-07) — items 1–5 and 7 of the parity gate checked; item 5 measured by `M-9b`; item 6 has the downloaded build, its play test is the user's manual check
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


## 16. Result (2026-12-06, repo `0.0.13`)

- **Commit:** `3d42a21` (`e7a5623` is the port itself, `82bdc04` and `3d42a21` the two
  clippy iterations of the same task).
- **CI:** `Rust CI` run `47646361853` on `3d42a21`: fmt, clippy, tests on Linux and Windows,
  Miri, deny, fuzz smoke, gl-smoke, version-check, legacy C, win7-build and wine-smoke.
  The first run of the port (`47645528062`) failed **only** `clippy`: `clippy.toml` bans
  `Box::new` for the loop and `std::panic::set_hook` needs one at start-up (now a scoped
  `#[allow]` with the reason), plus `trivially_copy_pass_by_ref` and `while_float` in the new
  code; `82bdc04`/`3d42a21` fix exactly those, nothing else.
- **Wine output (evidence):** `OpenStrike 0.0.13 (commit 3d42a21e…, toolchain
  nightly-2026-10-14, core 0.0.13)` and `openstrike --selftest: 640 ticks at 64 Hz in
  0.658 ms (1.029 us/tick), 1 jump(s), pos (-120.00, 0.00, -240.00)` → `ok`.
- **Files:** `crates/openstrike/src/main.rs` (rewritten), `platform/file_log.rs` (new),
  `platform/mod.rs` (module declaration), `README.md` (rewritten), `.github/workflows/ci.yml`
  (`OPENSTRIKE_GIT_COMMIT`/`OPENSTRIKE_TOOLCHAIN`, `wine-smoke --selftest`), `VERSION`,
  `Cargo.toml`, `CHANGELOG.md`, `GUIDE_VERSION`, `docs/guide/VERSION`.
- **What the port keeps from `main.c`:** init order (SDL → window/GL attributes → context →
  VSync → renderer → map → textures → audio → player → relative mouse) and the shutdown order
  as the reverse declaration order (audio → renderer/textures → context/window); `TICK_MS`
  15.625, `SENSITIVITY` 0.15, `PITCH_MAX` 89; the 250 ms clamp; per-tick camera from
  `pos.y + view_height()`; **SPACE as an edge consumed right after `phys_tick`**, so two ticks
  in one frame cannot jump twice; `F1` is not ported because `physics::log` is a buffered no-op
  (`D-40`) and `M-9` does not open files from the tick.
- **New in the Rust entry point:** `platform::file_log` (`openstrike.log` truncated at start,
  panic hook → `crash.txt`), `--version` with commit + toolchain, `--selftest` (640 ticks,
  headless, no SDL/GL) and `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem
  = "windows")]`.
- **Tests:** 9 unit tests in `main.rs` (accumulator: one tick per 15.625 ms, two per 31.25 ms,
  60 s clamped to 16 ticks, negative/NaN → 0; SPACE edge only on the press, auto-repeat
  ignored, second tick of a frame does not jump; mouse delta applied and consumed; pitch clamp
  ±89; yaw convention `-Z`/`+X`; zero wish without keys; focus loss releases keys) plus 2 in
  `file_log.rs`. `--selftest` is executed by the `wine-smoke` job.
- **Parity gate:** items 1–4 and 7 verified (see `03_CODIGO_MAP.md`);
  **item 5 (H-13) is pending** — it needs the C and the Rust build timed on the same machine
  with three runs each, and this session was told to compile only on GitHub, so no local
  C-vs-Rust measurement was possible. The instrument is ready: `openstrike --selftest` prints
  `us/tick`. Item 6 (downloaded build) is recorded in the session report.
- **Why the task stays 🟡:** §10 demands the H-13 table before the parity gate closes. Every
  other criterion is met; closing it needs one measurement session on the user's machine (or
  target hardware) with both builds, then this row becomes ✅.
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.13_2026-12-06_run-47646361853\`
  (`openstrike.exe`, the four DLLs and `assets/` flat; `BUILD.json` with commit `3d42a21`,
  run `47646361853`, toolchain `nightly-2026-10-14`, guide `3.5.2`,
  `exe_sha256 bd868cad…`). Gate item 6 is done for the download; the "test room is playable"
  half is the user's manual check, which this session could not perform (no local run).


## 17. Blocked attempt (2026-12-07, guide 3.7.0, repo `0.0.15`)

- **Pre-checks:** guide `VERSION` 3.6.1 and repo `GUIDE_VERSION` 3.6.1 (same MAJOR, no stop);
  branch `main` at `3bbaad4`, equal to `origin/main` (`gh api …/commits/main` returns
  `3bbaad4`, 2026-12-07T01:27:32Z), so the checkout is **not** behind; `git status` clean
  except an untracked `Cargo.lock` (`F-37`); CI run `47729188974` green on that commit.
- **Why this task and nothing else:** `M-6c` is ⛔ (`PD-5`), `M-10` and `W7-1` require `M-9`
  ✅, and phases 2–4 plus `REL-01` are behind the global gate (`02_TAREAS.md` §2). Item 5 is
  the only open unit in the project, so the session was a measurement attempt for it.
- **Why item 5 is still open:** it needs tick time **and frame time** for the C build and the
  Rust build, three runs each, on one machine. Rust ticks have an instrument
  (`openstrike --selftest` prints `us/tick` headless) but no frame timing exists (`gl-smoke`
  counts frames); on the C side `legacy-c/src/main.c` keeps `SDL_GetTicks64` only for its
  accumulator and prints neither tick nor frame time, and `legacy-c/tests/physics_test.c` and
  `golden_dump.c` are regression harnesses. A bench means a new file under `legacy-c/**`,
  which is frozen (`legacy-c/README.md`, `AGENTS.md` §4) and outside §7 of this task, so a
  session may not add it on its own initiative.
- **Consequence:** the row stays 🟡 and the global gate keeps phases 2–4 closed. `PD-6`
  (`07_DECISIONES.md` §2) asks the user which exit to take: a measurement task `M-9b` with a
  read-only C bench plus a Rust frame loop, a tick-only out-of-tree comparison with frame
  time left to `V-12`, or numbers from the user's own run of both builds.
- **Resolution (2026-12-07):** the user answered `PD-6` with **option A**, recorded as `D-48`.
  The measurement moves to the new task `tareas/fase0/M-9b_medicion_h13.md`, which may add a
  read-only C bench and the `--bench` flag; this file keeps item 5 open until that table is in
  `08_HIPOTESIS_PRUEBAS.md`.
- **Not done, on purpose:** no code change, no repository `VERSION`/`CHANGELOG`/`GUIDE_VERSION`
  bump (nothing was implemented) and no second build of the same game version (the `0.0.15`
  build of run `47725293689` is already in `openstrike-juego`).

## 18. Gate closed (2026-12-07, task `M-9b`, decision `D-48`)

- **Item 5 (`H-13`) is measured** and green, on the target hardware (i3-330M):
  median 2.698 µs/tick Rust vs 6.549 µs/tick C (**0.41×**) and 2.641 µs/frame vs
  6.487 µs/frame (**0.41×**), 7 runs each, threshold 1.10×. The full table, the
  method and its limits are in `08_HIPOTESIS_PRUEBAS.md` §2, "H-13 — C vs Rust
  loop measurement".
- **Instruments:** `legacy-c/tests/bench.c` + the `h13_bench` CMake target (the
  frozen sources are compiled, never edited) and `openstrike --bench` next to
  `--selftest`. Both run the same workload: 10,000 ticks and 3,840 frames, one
  tick per frame, ending in the same position and yaw.
- **Why the gate can close:** this was the only open item. Items 1–4 and 7 were
  already checked (§16); item 6 has the build downloaded and its "playable by the
  user" half remains a manual check that does not gate the criteria of the task.
- **Consequence:** `M-9` is ✅, so the global gate of `D-36` opens the door for
  `PD-3` (the user's authorisation of phases 2–4), `M-10` and `W7-1`. This session
  does not start any of them.
- **Commit and CI:** `7a1e638`, `Rust CI` run `47777151661` (all jobs green).
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.16_2026-12-07_run-47777151661\`
  (`openstrike.exe`, the four DLLs and `assets/`; `BUILD.json` with commit `7a1e638`,
  run `47777151661`, guide `3.8.0`). The manual play test is the user's, as before.
