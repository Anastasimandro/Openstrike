# 00_PLANTILLA — Mandatory task template

> Every file under `tareas/**` uses these **15 sections**, in this order and with
> these titles. One executable task = one file = one AI session.
>
> If a task is split, each subtask creates its own file and repeats the complete
> template. Independent tasks are not grouped in a single document.

---

## 1. Identification

- Exact ID, name, phase and status.
- Path of this file and path of the board (`02_TAREAS.md`).
- Single session: this task and no other.

## 2. Objective

What must exist when finished, in 2–4 verifiable sentences. No ambiguity.

## 3. Context and initial state

What exists today, what is missing and what is expected to be found in the repo.
State the reference commit if it applies and warnings about the real state.

## 4. Mandatory references

Paths of the documents the agent must read. Paths are written **in full** (real Windows paths of the three folders, table in
`AGENTS.md` §9); the agent does not rely on automatic discovery.

Always include:

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- The system/multiplayer documents involved.
- The paths of the real code that will be read or modified.

## 5. Dependencies

- Tasks that must be ✅ before starting.
- If a dependency is not complete: stop and document.
- A dependency is not replaced by a provisional implementation without
  authorisation.
- Global gate: nothing in phases 2–4/release starts before `M-9` is ✅.

## 6. Scope

Closed list of what this task implements. Everything else is out.

## 7. Allowed files

Exact paths that can be created or modified. Any other file requires express
authorisation. Include `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` or CI
only if the task needs it and justifies it.

## 8. Out of scope

What is **not** done in this task, even if it seems related. If a problem
appears, it is noted in "Risks and findings" and left for its own task.

## 9. Implementation plan

Ordered, small steps. Read before writing. Keep the style of neighbouring code and
the rules of `04_REFERENCIA_C99.md` (Rust rules).

## 10. Acceptance criteria

List of verifiable conditions. All must be met to mark ✅. "It compiles" is not
accepted as the only criterion. **Every code task also meets the common Rust
gates**: `cargo fmt --check` and `cargo clippy -D warnings` clean, tests green on
Linux and Windows CI, the Windows 7 build job green (import gate included), no
`unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`, and no new heap allocation in the tick (`no_alloc` test).

## 11. Tests

Commands, CI tests, manual tests and expected evidence. Without a local toolchain,
state the GitHub Actions run.

## 12. Risks and findings

Known risks, limits and things that may be discovered. A finding out of scope is
not fixed here.

## 13. Documentation to update

- `02_TAREAS.md` (status and result).
- `03_CODIGO_MAP.md` if code, signatures or files changed (Part B table).
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository (bookkeeping of
  `10_VERSIONES.md` §4); a documentation-only session bumps the guide `VERSION` and
  its `CHANGELOG.md` instead.
- `07_DECISIONES.md` only if a new decision was authorised.
- `08_HIPOTESIS_PRUEBAS.md` only if something was measured.

## 14. Session report

Use the template of `01_FLUJO_AGENTE.md` (section 7): task, status, what was
done, files, tests, CI, build, **versions**, findings and next. The report is added at the end
of this file as a "Result" section.

## 15. Definition of done

The task is finished when:

1. The scope is implemented.
2. The acceptance criteria were verified one by one.
3. The tests were run and their result is recorded.
4. The status documentation is updated.
5. The report is written.
6. The agent **stops** and does not start the next task.

---

## Writing rules

- One task per file; one session per task.
- No approximate figures: every size carries its composition.
- No "etc." in the scope: closed lists.
- No orders that contradict `06_REFERENCIA_GAME.md`.
- No broken relative links: check that the target exists.
- Paths are written in full with the real folders of `AGENTS.md` §9, never ambiguous.
- If a task cannot be executed because of a pending decision, it is marked ⛔ and
  exactly what is missing is explained.
