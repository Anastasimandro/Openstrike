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

- [ ] `docs/BUILD.md` lets a clean machine build and run the tests.
- [ ] The scripts fail with a clear message when something is missing and never install without asking.
- [ ] The single-command check runs the same checks as CI.
- [ ] CI stays green.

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

