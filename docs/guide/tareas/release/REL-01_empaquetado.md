# REL-01 — Portable packaging

## 1. Identification

- ID: `REL-01` · Release · Status: ⬜ pending
- File: `tareas/release/REL-01_empaquetado.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Produce a portable package for Windows (7 and newer) and Linux that includes the executable, the libraries, shaders, textures, maps, sounds and fonts, with instructions and a check that it starts without installing anything.

## 3. Context and initial state

- `20` left the performance stable; the 5 maps and `12c` are complete; `W7-1` verified Windows 7.
- The game is portable by design (no installer, no registry).
- The CI already produces the artifacts `openstrike-windows-x64` (Windows 7 target) and `openstrike-linux-x64`.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\09_DISTRIBUCION_RENDIMIENTO.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\00_CONTEXTO.md`
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml`
- `C:\Users\A\Proyectos\Openstrike\docs\WIN7.md`

## 5. Dependencies

- `20` ✅.
- The 5 maps (`19-*-3`) ✅.
- `12c` ✅.
- `W7-1` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Release workflow `release.yml` (manual `workflow_dispatch` and tags) that builds Release for Windows (7 target) and Linux from a green commit.
- Include the DLLs (SDL2, SDL2_mixer, SDL2_ttf, `libxmp`) on Windows from the pinned downloads.
- Include `assets/` complete, `LICENSES/` (GPLv3 text, third-party texts generated from `Cargo.lock`, credits) and a `README.txt` with requirements and how to run.
- Reproducible packaging script (`scripts/package.sh`, one ZIP per platform with name and version).
- The Windows 7 import gate runs on the final package.
- No installer, no registry, no external services; no `settings.cfg` with local data and no session tokens.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\scripts\package.sh`, `C:\Users\A\Proyectos\Openstrike\scripts\package.ps1` (only if needed)
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\release.yml`
- `C:\Users\A\Proyectos\Openstrike\README.md`, `C:\Users\A\Proyectos\Openstrike\LICENSES\**`

## 8. Out of scope

- Installers, MSI, Steam or stores; code signing; auto-update.
- Changing game code.
- Publishing the token or local configuration.

## 9. Implementation plan

1. Read the CI artifacts and `docs/WIN7.md`.
2. Write the packaging script and `release.yml`.
3. Generate the third-party licence file from `Cargo.lock` and the pinned DLL licences.
4. Unzip on a clean machine of each kind and run.
5. Write the README.

## 10. Acceptance criteria

- [ ] The Windows ZIP starts on a machine without a toolchain (Windows 10 and the Windows 7 environment of `W7-1`).
- [ ] The Linux package starts with the libraries included or documented system packages.
- [ ] All 5 maps and all assets are present; `LICENSES/` and credits are included.
- [ ] No `settings.cfg` with local data or tokens; the script is reproducible and documented.
- [ ] The import gate passes on the final package; the release workflow produces the artifacts.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- Unzip into a clean path and run on Windows 10, Windows 7 (`W7-1` checklist) and a common Linux distribution; check that it opens, loads a map and allows an offline match; check the package size.

## 12. Risks and findings

- A forgotten DLL breaks start-up on another machine.
- Relative asset paths depend on the working directory; start the game from the package folder and from another folder.
- Third-party asset licences must be reviewed and attributed.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `00_CONTEXTO.md`: success criterion 7 evidence.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

