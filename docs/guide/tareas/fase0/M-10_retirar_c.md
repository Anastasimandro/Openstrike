# M-10 — Retire the frozen C code (requires user authorisation)

## 1. Identification

- ID: `M-10` · Phase 0 — Foundations and Rust migration · Status: ⛔ requires the user's explicit authorisation, recorded below before any file is deleted
- File: `tareas/fase0/M-10_retirar_c.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Retire the frozen C code once the Rust build is proven on Windows 7 and the user has explicitly authorised it.

## 3. Context and initial state

- `legacy-c/` is the reference that the golden traces were generated from; the traces stay in `golden/`.
- Its pipeline `legacy-c.yml` and the CMake files are no longer needed.
- Dependencies: `M-9` ✅ (parity gate) and `W7-1` ✅ (real Windows 7 run).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md`

## 5. Dependencies

- `M-9` ✅.
- `W7-1` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Record the user's authorisation text and date at the top of the "Result" section; without it, stop.
- Move the useful part of `03_CODIGO_MAP.md` Part A into `docs/legacy-c-notes.md`, then delete `legacy-c/`, `legacy-c.yml`, `csrc/`, `cmake/` and the C `CMakeLists.txt`.
- Remove the `golden-check` job (the golden files remain as test data).
- Keep a git tag `legacy-c-final` on the last commit that contains the C code.
- Update `README.md` and `03_CODIGO_MAP.md`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\legacy-c\**` (deletion), `C:\Users\A\Proyectos\Openstrike\.github\workflows\legacy-c.yml` (deletion)
- `C:\Users\A\Proyectos\Openstrike\docs\legacy-c-notes.md`, `C:\Users\A\Proyectos\Openstrike\README.md`

## 8. Out of scope

- Deleting `golden/**`, `assets/**` or `deps/**`.
- Any Rust change.

## 9. Implementation plan

1. Create the tag; export the notes; delete the C files; update the docs.
2. Run the whole pipeline; verify the golden tests still pass without the C code.

## 10. Acceptance criteria

- [ ] The authorisation is recorded.
- [ ] The tag `legacy-c-final` exists and points to the last C commit.
- [ ] The pipeline is green without `legacy-c.yml`; the golden tests still pass.
- [ ] No reference to a deleted path remains in the guide or the repo (link check).

## 11. Tests

- CI run after the deletion; `git ls-files legacy-c` is empty.

## 12. Risks and findings

- Deleting early loses the only oracle for new physics questions; keep the tag and the notes.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: remove Part A or reduce it to a pointer to `docs/legacy-c-notes.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start any other task.

