# M-9b — `H-13`: C vs Rust tick and frame time

## 1. Identification

- ID: `M-9b` · Phase 0 — Foundations and Rust migration · Status: ✅ done (`H-13` measured; see the Result section and `D-48`)
- File: `tareas/fase0/M-9b_medicion_h13.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Produce the measurement that gate item 5 of `M-9` requires (`H-13`): **tick time**
and **frame time** of the C reference and of the Rust build, on the **same
machine**, same map, at least 3 runs each, and record the table in
`08_HIPOTESIS_PRUEBAS.md`. It was opened when the user resolved `PD-6` with option
A (`D-48`).

## 3. Context and initial state

- `M-9` is 🟡 with items 1–4 and 7 of the parity gate checked; item 5 is the only
  one open (`tareas/fase0/M-9_bucle_y_puerta_paridad.md` §16/§17).
- The Rust instrument existed (`--selftest` prints `us/tick`) but there was **no
  C instrument at all**: `legacy-c/src/main.c` uses `SDL_GetTicks64` only for its
  accumulator and prints no timing, and `legacy-c/tests/{physics_test,golden_dump}.c`
  are regression harnesses.
- `legacy-c/**` is frozen (`D-36`, `AGENTS.md` §4) and `M-9` §7 does not allow it,
  so the bench could not be added inside `M-9`. `D-48` authorises it here: the
  bench **compiles** the frozen sources and never edits one.
- The local toolchain that the guide assumes absent is present on the user's
  machine (cargo + the pinned nightly for `x86_64-pc-windows-gnu`, MinGW gcc,
  CMake). `01_FLUJO_AGENTE.md` still makes CI the build authority; the measurement
  is exactly the kind of work that must run on real hardware, and it is the only
  thing this task does locally.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md` (`D-36`, `D-47`, `D-48`)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\08_HIPOTESIS_PRUEBAS.md` (§1 rules, H-13)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` §4 (no allocation in the loop)
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\main.c`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`

## 5. Dependencies

- `M-9` 🟡 — this task is its item 5. Everything else in `M-9` is done and stays
  as it is.
- `D-48` (user's authorisation). If it did not exist, stop: `legacy-c/**` is frozen.

## 6. Scope

1. **C side.** Add `C:\Users\A\Proyectos\Openstrike\legacy-c\tests\bench.c` and one
   target `h13_bench` in `legacy-c/CMakeLists.txt`. It repeats the per-tick body of
   `main.c` (`update`): mouse delta → yaw/pitch with the `±89` clamp → wish
   direction with `sinf`/`cosf` → `phys_tick` → jump-edge consumption → camera eye
   height, and it wraps it in the accumulator loop of `main.c` (15.625 ms per
   tick, 250 ms clamp). **No line of `legacy-c/src/**` is edited.**
2. **Rust side.** Add `--bench` to `crates/openstrike/src/main.rs`, next to
   `--selftest`: the same 10,000 ticks and 3,840 frames over the real
   `Simulation`, `Look`, `InputState`, `Accumulator` and `Camera` of the loop.
3. **Same workload, both sides:** test room `assets/maps/sala_prueba.json`,
   10,000 ticks, 3,840 frames (60 s at 64 Hz), 1 px of mouse motion per tick so the
   yaw trigonometry is not constant-folded, 500 ticks of warm-up excluded from the
   clock.
4. **What is compared:** the CPU loop. The renderer, `SDL_GL_SwapWindow` and the
   window are excluded on both sides, because the frozen C reference cannot render
   headless either. GPU frame pacing and the target hardware stay with `V-12`.
5. **Measure** at least 3 runs of each binary on one machine and record the table
   (hardware, OS, build flags, per-run numbers, median) in
   `08_HIPOTESIS_PRUEBAS.md` H-13.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\legacy-c\tests\bench.c` (new)
- `C:\Users\A\Proyectos\Openstrike\legacy-c\CMakeLists.txt` (the `h13_bench` target only)
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\main.rs`
- `C:\Users\A\Proyectos\openstrike-juego\**` (the build download of the session)
- Guide: `08_HIPOTESIS_PRUEBAS.md`, `07_DECISIONES.md`, `02_TAREAS.md`,
  `03_CODIGO_MAP.md`, `tareas/fase0/M-9*.md`, `VERSION`, `CHANGELOG.md`
- Repository bookkeeping: `VERSION`, `Cargo.toml`, `CHANGELOG.md`,
  `GUIDE_VERSION`, `docs/guide/VERSION`

## 8. Out of scope

- Changing physics, constants or the map.
- Adding a CI job or a new dependency (`05_REFERENCIA_LIBS.md` is untouched).
- Measuring the GPU (H-02, H-17 are `V-12`) or the target hardware.
- `W7-1`, `M-10` and anything of phases 2–4.
- Fixing a defect found in the frozen C: it is reported as a finding.

## 9. Implementation plan

1. Write the C bench and its CMake target; build with `-DSV_STEPSIZE=18` (the
   `D-47` value) at `-O2` and check it prints tick and frame time.
2. Add `--bench` to `main.rs`; build the release profile of `Cargo.toml` for
   `x86_64-pc-windows-gnu` (the Windows target the pipeline ships).
3. Run each binary 7 times, discard nothing, and take the median of the runs as
   the figure (the machine is noisy; the minimum is kept as the best case).
4. Record the table and the verdict in `08_HIPOTESIS_PRUEBAS.md`; close gate item 5
   of `M-9` only if `Rust ≤ 1.10 × C` on both tick and frame.
5. Update board, code map, versions and report.

## 10. Acceptance criteria

- [ ] `h13_bench` builds from the frozen sources with `-DSV_STEPSIZE=18 -O2` and
      prints `us/tick` and `us/frame`.
- [ ] `openstrike --bench` prints the same two figures from the real loop.
- [ ] Both run the same workload (10,000 ticks, 3,840 frames, one tick per frame).
- [ ] At least 3 runs per side on one machine, table with hardware, OS and build
      flags in `08_HIPOTESIS_PRUEBAS.md` H-13.
- [ ] Verdict recorded against the 1.10 threshold on tick **and** frame time.
- [ ] `cargo fmt --check`, `clippy -D warnings` and the workspace tests stay green
      (the change is an extra flag; nothing of the loop changes).
- [ ] `M-9` gate item 5 is checked (or a performance task is opened) with the link
      to the table.

## 11. Tests

- Local: 7 runs per side of the two binaries; the final positions printed by both
  must match (same map, same input) as a sanity check that the workload is the
  same.
- CI: the usual jobs on the commit (`fmt`, `clippy`, tests on Linux and Windows,
  Miri, deny, fuzz smoke, gl-smoke, version-check, legacy C, win7-build,
  wine-smoke).

## 12. Risks and findings

- The machine is noisy: single runs of the C bench ranged 7.2–11.4 µs/tick, so a
  single pair of runs could flip the verdict. Mitigation: 7 runs per side and the
  median, with the range written down.
- `legacy-c/tests/bench.c` duplicates `update()`; if `main.c` changed, the bench
  would drift. `main.c` is frozen, which is what makes the copy safe.
- `Map` is larger than the default thread stack: the C bench keeps it in static
  storage (a stack `Map` crashed with `SIGSEGV` in `___chkstk_ms`).

## 13. Documentation to update

- `08_HIPOTESIS_PRUEBAS.md`: H-13 result (table and verdict).
- `02_TAREAS.md`: `M-9b` row, `M-9` row if it closes.
- `03_CODIGO_MAP.md`: the `--bench` flag, `legacy-c/tests/bench.c` and the
  `h13_bench` target.
- `07_DECISIONES.md`: `D-48` was already recorded; add the verdict if it changes
  what the gate means.
- `VERSION` + `CHANGELOG.md` (guide); `VERSION`, `Cargo.toml`, `CHANGELOG.md`,
  `GUIDE_VERSION`, `docs/guide/VERSION` (repository).

## 14. Session report

A "Result" section at the end of this file: commit, CI run, files, the numbers,
the verdict and `BUILD: <path>` when applicable (`01_FLUJO_AGENTE.md` §7).

## 15. Definition of done

Both instruments exist, the table is in `08_HIPOTESIS_PRUEBAS.md` with hardware and
runs, gate item 5 of `M-9` has a verdict, the documentation and the versions are
updated, CI is green and this file has its Result section. Then stop.

## 16. Result (2026-12-07, repo `0.0.16`)

- **Commit:** `7a1e638` — `M-9b: measure H-13 with a C bench and --bench (0.0.16)`.
- **CI:** `Rust CI` run `47777151661` on `7a1e638`, **all jobs green**: `Format (fmt)`,
  `Lint (clippy)`, `Tests (Linux)`, `Tests (Windows)`, `Miri`, `Deny`, `Fuzz smoke`,
  `No allocation`, `GL smoke`, `ASan`, `Version check`, `Legacy C Build` (it builds the
  default target, so the new `h13_bench` compiles in the Linux and Windows cross builds),
  `Windows 7 Build` and `Wine Smoke Test`.
- **Files:** `legacy-c/tests/bench.c` (new, GPLv3 header), `legacy-c/CMakeLists.txt` (one
  `h13_bench` target, `-O2`, `SV_STEPSIZE` from the configure step), `crates/openstrike/src/main.rs`
  (`--bench` and its help-less flag branch), and the bookkeeping `VERSION` `0.0.16`,
  `Cargo.toml`, `CHANGELOG.md`, `GUIDE_VERSION` `3.8.0`, `docs/guide/VERSION` `3.8.0`.
- **Local gates before pushing:** `cargo clippy --workspace --all-targets -- -D warnings`
  green (it caught two `similar_names` bindings in the new code, renamed to
  `ticks_elapsed_ms`/`us_per_tick` and `frames_elapsed_ms`/`us_per_frame`), the 11 unit
  tests of `main.rs` green, `scripts/check_version.sh` green (`repo 0.0.16, guide 3.8.0`).
  `cargo fmt --check` is not usable as a local signal on this host (its rustfmt rewrites
  files this task did not touch); the `fmt` CI job is the authority and it is green.
- **Local build note:** Rust side built with `nightly-2026-10-14`, target
  `x86_64-pc-windows-gnu`, release profile, and the SDL2/mixer/ttf import libraries that
  `scripts/fetch_pins.sh` writes (the checkout vendors SDL2 only). The msvc toolchain of
  this machine cannot link — a Git/MSYS `link.exe` shadows the MSVC linker and cargo fails
  with `link: extra operand` — which is why the gnu target is the local one; CI is
  unaffected.
- **Measurement:** table and method in `08_HIPOTESIS_PRUEBAS.md` §2, "H-13 — C vs Rust loop
  measurement". Median **2.698 µs/tick** Rust vs **6.549 µs/tick** C (**0.41×**) and
  **2.641 µs/frame** vs **6.487 µs/frame** (**0.41×**), 7 runs each, on the target hardware
  (i3-330M @ 2.13 GHz, 4 GB, Windows 10 19044); threshold 1.10× → **H-13 holds**, gate item
  5 of `M-9` is checked and `M-9` is ✅.
- **Two bugs found and fixed inside the new bench, not in the frozen code:** a `Map` on the
  stack crashed with `SIGSEGV` in `___chkstk_ms` (it is larger than the default thread
  stack; it now lives in static storage), and `SV_STEPSIZE` expands to an integer literal
  when it is passed as `-DSV_STEPSIZE=18`, which needed a cast for `printf`.
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.16_2026-12-07_run-47777151661\`
  (`openstrike.exe`, the four DLLs and `assets/`; `BUILD.json` with commit `7a1e638`, run
  `47777151661`, guide `3.8.0`). Playability is the user's manual check, as in `M-9`.
- **Stopped here:** phases 2–4 remain behind `PD-3` (the user's authorisation); `W7-1` and
  `M-10` are the next tasks and this session did not start them.
