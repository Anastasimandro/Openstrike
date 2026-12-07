# CHANGELOG — OpenStrike master guide

Format: `## [version] — date` and one bullet per change. The top entry must equal
the content of `VERSION` (`10_VERSIONES.md` §7).

## [3.6.1] — 2026-12-07
- `I-2` implemented (repo `0.0.15`): the optional local toolchain is documented and checked, never installed. `docs/BUILD.md` carries the pinned versions, one command per target (Linux, Windows 10/11 through vcpkg, the Windows 7 cross build) and the local command of every CI job; `scripts/bootstrap.sh` / `scripts/bootstrap.ps1` print `ok`/`MISS`/`todo`/`warn` per item with the command to run yourself, and `--checks`/`-Checks` runs fmt, clippy, the workspace tests, the release `no_alloc` test, `cargo deny` and the version check. `cargo check-all` joined `cargo win7` in `.cargo/config.toml`.
- Proved as §11 asks by removing a dependency: with `cargo` off `PATH`, `--checks` reports four `FAILED` steps and exits 1 while `scripts/check_version.sh` still runs; the plain report exits 0 on this machine and names the three Windows-7-only tools and the three optional ones that are missing. The scripts call no package manager and never ask `rustup` to install anything.
- `02_TAREAS.md` (I-2 ✅), `03_CODIGO_MAP.md` (status row) and the task file's Result updated. `GUIDE_VERSION` and `docs/guide/VERSION` follow this PATCH (no task, decision or system was added to the guide); the `version-check` job stays green.

## [3.6.0] — 2026-12-06
- `I-1` implemented (repo `0.0.14`, commit `edab0a6`): the gates the compiler cannot give are required in CI. Job `asan` rebuilds `std` with `-Zsanitizer=address` and runs the whole `openstrike` crate under Xvfb + Mesa (`halt_on_error`, leak detection on, `LSAN_OPTIONS` naming system libraries only); `app/tests/gl_asan.rs` drives every buffer of the GL wrappers (vertex buffer, texture, both shader sources with their 1 KiB info logs, draw, framebuffer readback). Job `no-alloc` runs the allocation harness in **release**, and `miri` now covers `--lib --tests`, i.e. every module of the core. Both are `needs` of `summary`, so they are required.
- New `.github/workflows/fuzz.yml` (Mondays 03:00 UTC and `workflow_dispatch`, 600 s and `rss_limit_mb=2048` per target, the matrix read from `fuzz/fuzz_targets/*.rs`, crashing input uploaded as `fuzz-crash-<target>`), `scripts/new_fuzz_target.sh`, `docs/QUALITY.md`, and the fuzz rule of `04_REFERENCIA_C99.md` §12: a decoder without a fuzz target is an incomplete task.
- Every gate was proven to fail on the throw-away branch `i1-proof` (never merged): a `Vec::push` in `PhysPlayer::tick` makes `no-alloc` fail with *10 000 heap allocation(s)* and a byte past a stack buffer makes ASan report `stack-buffer-overflow` in `gl_asan` (run `47653337329`); a panic in `fuzz_map_load` makes `fuzz.yml` report `libFuzzer: deadly signal` and write `crash-102580ad…` (run `47653340715`).
- `02_TAREAS.md` (I-1 ✅), `03_CODIGO_MAP.md` (I-1 block, status rows and the `gl_asan`/workflow/script files), `08_HIPOTESIS_PRUEBAS.md` (H-18 now required) and the task file's Result updated. Repo `GUIDE_VERSION` and `docs/guide/` follow this MINOR (3.6.0).

## [3.5.2] — 2026-12-06
- `M-9` implemented (repo `0.0.13`, commits `e7a5623`…`3d42a21`, CI run `47646361853`): `main.rs` ports the loop of `main.c` (init/shutdown order, 250 ms clamp, event-driven input, SPACE edge consumed after the tick, camera from `view_height`, penetration push on spawn), `platform/file_log.rs` adds `openstrike.log` + `crash.txt`, and `--version`/`--selftest` are wired into `ci.yml` (commit and toolchain through `option_env!`, the self-test into `wine-smoke`).
- The task stays 🟡 on purpose: parity gate item 5 (H-13, Rust vs C on one machine, three runs) is the only open item, because the session could only build on GitHub; `openstrike --selftest` prints `us/tick` and is the instrument. Items 1–4, 6 and 7 are done, including the README rewrite (the stale-README `F-32` label is closed).
- `02_TAREAS.md`, the task file, `03_CODIGO_MAP.md` (Part B `M-9` block and status rows) and `08_HIPOTESIS_PRUEBAS.md` (H-13 blocked with its instrument, H-18/H-19 CI evidence) updated.
- Repo `GUIDE_VERSION` and `docs/guide/VERSION` follow this PATCH (3.5.2); the `version-check` job is green with the new `0.0.13`.

## [3.5.1] — 2026-12-05
- `M-6d` closed: `collision::resolve_penetration` pushes a box that overlaps the map out through the nearest face (`F-32`), `PhysPlayer::resolve_penetration` applies the push, filters the velocity and re-probes the floor, and the tick keeps the frozen behaviour so the 14 `physics_step18` traces are untouched. Only a face the box straddles counts, so a correction is bounded (a wall by `2 · PLAYER_RADIUS`) and cannot tunnel a player standing next to a thin brush through it; the first CI run of the task proved that rule necessary.
- `03_CODIGO_MAP.md` Part B gains the `M-6d` block (API, box model, depth per face, bounds, tests) and the status table row for `tests/penetration.rs`; the findings log closes `F-32`.
- Task `M-6d` §6 still names `(-100, 0, 0)` as the spawn inside the 32 u box: `M-6b` moved that box to `x ∈ [−220, −188]`, so the point is open floor and the tests use the real geometry. Recorded in the task's Result.
- Findings: `03_CODIGO_MAP.md` uses the labels `F-31` and `F-32` twice each for unrelated items (only the `F-32` closed here was updated); the `fmt` job still reformats before checking.
- CI: `Rust CI` run `47521063365` on `b262841` is green in all twelve jobs; build downloaded as `v0.0.10_2026-12-05_run-47521063365`.

## [3.5.0] — 2026-12-05
- `M-6b` closed: the 32 u box of the test room moved 104 u west, to `x ∈ [−220, −188]` with `z ∈ [−16, 16]` (along `x`, not along the `z` band the task proposed: the complete waypoint graph crosses every `z` band at that `x`, and the frozen `legacy-c/tests/physics_test.c` climbs the box walking west from the origin, so it must stay on the `z = 0` line).
- New guard `every_waypoint_edge_is_walkable_at_floor_level`: every one of the 36 waypoint edges is walked at floor level with the real tick; it fails on the old asset (CI run `47507721846`) and passes on the new one.
- `physics_step18_golden.json` re-distilled from the `golden-traces` artifact of run `47508892215` (only `step_32u_box` changed); `collision`, `map` and `astar` traces verified identical.
- Findings: the `map_sala_prueba` dump of `golden-check` is not valid JSON (stray comma in `legacy-c/tests/golden_dump.c`), and the `fmt` job runs `cargo fmt --all` before `--check`, so it reformats instead of verifying.

## [3.4.0] — 2026-12-05
- New tasks `M-6c` (head clearance, `F-31`, blocked by `PD-5`) and `M-6d` (positional resolution, `F-32`), both after `M-6b`.
- Open decision `PD-5`: block the movement or auto-crouch when the box does not fit; recommendation is to block.

## [3.3.0] — 2026-12-05
- New task `M-6b` (phase 0): move the 32 u box of the test room off the corridor so the waypoint edge `3 ↔ 4` is walkable again after `D-47`, regenerate the fixtures from CI, and add the guard test that every waypoint edge is walkable.
- Findings `F-31` (no head clearance while walking) and `F-32` (no positional resolution at rest) recorded: both are C defects reproduced on purpose by the parity port, both open and unowned.

## [3.2.0] — 2026-12-04
- `D-47`: the user resolved `PD-1` — `SV_STEPSIZE` stays at the **18** u of `06`; the `32` of `origin/main` is not ported. The PD-1 row is removed from `07_DECISIONES.md` §2 and the block table of `02_TAREAS.md` records the resolution.

## [3.1.0] — 2026-12-02
- Added the versioning system (`10_VERSIONES.md`, `VERSION`, this file) and decision `D-45`.
- Added task `VER-01` (phase 0) that creates the repository and builds-folder side of the system; `M-0` now depends on it. Executable tasks: 79; total units: 95.
- Replaced every path placeholder (`<GUIDE>`, `<REPO>`, `<BUILDS>`, `<CORE>`, `<APP>`, `<NET>`) with the real Windows paths of the three folders.
- The automatic build download now goes through `scripts/download_build.sh` and a versioned folder `v<game-version>_<date>_run-<id>` with a `BUILD.json` manifest.
- Session protocol: read the three versions at the start, report them at the end, bump versions at task close.
- Pinned-nightly decision renumbered from `D-45` to `D-46` (taken by `M-2`).

## [3.0.0] — 2026-11-30
- Complete rewrite in English, migration from C to Rust, Windows 7 target, GitHub-Actions-only builds.
- 20 corrections of the previous guide (see `MIGRACION.md` §3).
- New tasks `M-0` … `M-10` and `W7-1`; `I-1` and `I-2` rewritten for Rust.

## [2.0.0] — earlier (retroactive)
- Spanish guide for the C99 code base (`openstrikeguia v2`), 82 task units.
