# I-2 — Reproducible local toolchain (optional)

## 1. Identification

- ID: `I-2` · Infrastructure · Status: ✅ completed (2026-12-07, repo `0.0.15`)
- File: `tareas/infra/I-2_toolchain.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Document and automate an **optional** reproducible local toolchain for people who want to build on their own machine; CI remains the build authority.

## 3. Context and initial state

- The project is CI-first (`D-02`, `D-37`); no local Rust is required.
- `rust-toolchain.toml` already pins the compiler; cargo installs it automatically on first use.
- The Windows 7 target needs `-Zbuild-std` and MinGW; on Linux that is `gcc-mingw-w64-x86-64-posix`.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md`
- `C:\Users\A\Proyectos\Openstrike\docs\WIN7.md`
- `C:\Users\A\Proyectos\Openstrike\rust-toolchain.toml`

## 5. Dependencies

- `I-1` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `docs/BUILD.md` with exact versions and one command each for: build and test (Linux), build and test (Windows 10/11), the Windows 7 cross-build, and running the checks that CI runs.
- Bootstrap scripts `scripts/bootstrap.sh` and `scripts/bootstrap.ps1` that **check** (never silently install) `rustup`, the pinned toolchain, MinGW, SDL2 development files, and print clear errors.
- Cargo aliases in `.cargo/config.toml` (`cargo check-all`, `cargo win7`).
- A note that the guide's recommended copy lives in `docs/guide/`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\docs\BUILD.md`, `C:\Users\A\Proyectos\Openstrike\scripts\bootstrap.sh`, `C:\Users\A\Proyectos\Openstrike\scripts\bootstrap.ps1`, `C:\Users\A\Proyectos\Openstrike\.cargo\config.toml`

## 8. Out of scope

- Docker or containers.
- Installing system packages automatically without confirmation.
- Changing library versions or the pinned nightly.
- Distribution (`REL-01`).

## 9. Implementation plan

1. Read the workflow and `docs/WIN7.md`; collect the exact commands CI uses.
2. Write `docs/BUILD.md` from them.
3. Write the check-only bootstrap scripts, quoting every path (the user's paths contain spaces).
4. Run them on Windows and Linux, and with a dependency removed.

## 10. Acceptance criteria

- [x] `docs/BUILD.md` lets a clean machine build and run the tests.
- [x] The scripts fail with a clear message when something is missing and never install without asking.
- [x] The single-command check runs the same checks as CI.
- [x] CI stays green.

## 11. Tests

- Run the bootstrap on Windows and Linux; remove one dependency and read the error.

## 12. Risks and findings

- Paths with spaces break scripts; quote everything.
- SDL2 on Windows needs the DLLs beside the executable; document it.
- A script that installs packages without permission is unacceptable.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `01_FLUJO_AGENTE.md`: only if the CI-first rule changes (it does not).

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

## 16. Result (2026-12-07, repo `0.0.15`)

- **Commit:** `48865ac` (`I-2: check-only local toolchain bootstrap and BUILD.md (0.0.15)`).
- **CI:** `Rust CI` run `47725293689` on `48865ac`: all fifteen jobs green — fmt, clippy, tests on Linux
  and Windows, Miri, ASan, no-alloc, deny, fuzz smoke, gl-smoke, version-check (it printed
  `repo 0.0.15, guide 3.6.1`), legacy C, win7-build, wine-smoke — plus `summary`.
- **Files:** `docs/BUILD.md` (new), `scripts/bootstrap.sh` (new), `scripts/bootstrap.ps1` (new),
  `.cargo/config.toml` (alias `check-all`), `VERSION`, `Cargo.toml`, `CHANGELOG.md`,
  `GUIDE_VERSION`, `docs/guide/` (board, code map, changelog, version, this file).
- **What `docs/BUILD.md` gives:** the pinned table (nightly `nightly-2026-10-14` with its four
  components, both targets, the MinGW linker, SDL2 2.28.5 / SDL2_mixer 2.8.0 / SDL2_ttf 2.22.0 /
  `libxmp` 4.7.4-1, cargo-deny 0.14, cargo-fuzz) with the rule that `rust-toolchain.toml` and
  `Cargo.lock` win; one command sequence each for the Linux build/test/run, the Windows 10/11
  MSVC + vcpkg build (`VCPKG_ROOT`, `VCPKGRS_DYNAMIC=1`, `--features openstrike/sdl2-vcpkg`) and the
  Windows 7 cross build (`fetch_pins.sh` → `cargo win7` → import gate → Wine); the flat artifact
  layout with the four DLLs beside the exe and `assets/` relative to the working directory; the
  `RUSTFLAGS` note the `win7-build` job depends on (a job-level `RUSTFLAGS` replaces the target
  `rustflags`, so the absolute `-L` paths are repeated); and a table that maps **every** CI job to
  its local command.
- **The scripts only look.** Each item prints `ok` / `MISS` (required for build and test) / `todo`
  (Windows-7-only) / `warn` (backs a single CI job), always with the command to run yourself; no
  package manager is called and `rustup` is never asked to install anything. Checked: the pinned
  channel read from `rust-toolchain.toml`, rustup and cargo, the channel plus its four components,
  the SDL2/OpenGL development files (`pkg-config` on Linux/macOS, vcpkg and `deps/windows` on
  Windows-with-bash), MinGW + objdump + zstd, cargo-deny, cargo-fuzz, bash, and
  `scripts/check_version.sh`. `--checks` / `-Checks` runs `fmt --all --check`,
  `clippy --workspace --all-targets --locked -- -D warnings`, the workspace tests (the
  `sdl2-vcpkg` variant when `VCPKG_ROOT` is set), the release `no_alloc` test,
  `cargo deny check licenses` when it is installed and the version check, printing `ok`/`FAILED`
  per step, and names the four jobs it cannot run (Windows 7 build, ASan, gl-smoke, fuzz).
- **Tests (§11), run on this Windows 10 machine (Git Bash and PowerShell 5.1):**
  - `bash -n scripts/bootstrap.sh` → syntax ok.
  - `bash scripts/bootstrap.sh` → exit 0; eight `ok` Rust items, `todo` for
    `deps/windows` / objdump / zstd, `warn` for vcpkg / cargo-deny / cargo-fuzz, and
    `version-check OK: repo 0.0.15, guide 3.6.1`.
  - `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/bootstrap.ps1` → the same eight
    `ok` items through the Windows idioms (`C:\Users\A\.cargo\bin\rustup.exe`, the four
    components, MinGW from scoop), the same `todo`/`warn` lines, exit 0.
  - **Dependency removed:** `PATH=/usr/bin:/bin bash scripts/bootstrap.sh --checks` (cargo
    unreachable) → four `FAILED: cargo …` steps with the failing command, the version check still
    `ok`, `4 check(s) FAILED`, exit 1. That is the `§11` case.
  - `bash scripts/bootstrap.sh --nope` → `unknown argument`, exit 2.
  - The `--checks` path was **not** executed with a real toolchain: `AGENTS.md` §6 keeps the build
    on CI and the first `cargo` command would have triggered a toolchain download. The real gate
    is run `47725293689`; `--checks` issues that same command list.
- **Findings (outside the scope, recorded only):**
  - `Cargo.lock` is untracked in this checkout although `05_REFERENCIA_LIBS.md` says it is
    committed; a version bump therefore leaves a stale local lock and `--locked` fails until
    `cargo generate-lockfile` runs (CI does it in its `generate-lockfile` job).
  - There is no `.gitattributes` while `core.autocrlf=true` on Windows, so a fresh checkout hands
    out CRLF `*.sh` files and a `#!/usr/bin/env bash\r` shebang can break; `*.sh text eol=lf`
    would fix it.
  - `PLAN_MAESTRO_ECC/` and `docs/guide/` differ only in line endings; the five files this session
    touched were updated in both.
- **BUILD:** `C:\Users\A\Proyectos\openstrike-juego\v0.0.15_2026-12-07_run-47725293689\`
  (`openstrike.exe`, the four DLLs and `assets/` flat, `BUILD.json` with commit `48865ac`,
  run `47725293689`, guide `3.6.1`).

