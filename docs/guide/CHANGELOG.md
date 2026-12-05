# CHANGELOG — OpenStrike master guide

Format: `## [version] — date` and one bullet per change. The top entry must equal
the content of `VERSION` (`10_VERSIONES.md` §7).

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
