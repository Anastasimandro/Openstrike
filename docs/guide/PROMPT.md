# PROMPT — How to start a session

> Copy the block that applies into a new agent session.
> Pattern: `AGENTS.md` → `01_FLUJO_AGENTE.md` → `02_TAREAS.md` → task → real code →
> work → tests/CI → update the guide → stop.
> The prompts already contain the real paths of the three folders (table in
> `AGENTS.md` §9); they only need editing if a folder is renamed.

---

## 1. General prompt (first pending task)

```text
Read C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md and C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md, then the three VERSION files
(guide, repo, builds; see 10_VERSIONES.md) and stop if the MAJOR of the repo's
GUIDE_VERSION differs from the guide's.

Then open C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\02_TAREAS.md and locate the first task with status PENDING whose
dependencies are complete (remember the global gate: nothing in phases 2-4 starts
before M-9 is done).

Read only that task's file, the references it names and the real code of the repo
that it modifies. Run `git fetch` and make sure the checkout is not behind
origin/main. Execute only that task: implement -> tests -> verify criteria ->
update status and report. One task per session. When finished, bump the versions (10_VERSIONES.md §4), download the versioned build with
scripts/download_build.sh when CI is green, stop and report (include the VERSIONS line).
```

---

## 2. Force a specific task

```text
Read C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md and C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md.

Execute only task [ID] of C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\02_TAREAS.md. Open its file, read its references
and the real code, implement only its scope, run its tests and verify its acceptance
criteria. Do not start any other task. When finished, stop and report.
```

Examples: `Execute only task M-0.`, `... task 6b.`, `... task 13a-2.`,
`... task 19-inferno-1.`

---

## 3. Query only (touches nothing)

```text
Read C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md and C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\02_TAREAS.md.

Tell me the state of the project: which tasks are complete, which are blocked, which
open decisions (PD-xx in 07_DECISIONES.md) are waiting for me, and which is the next
task. Do not implement, do not edit and do not commit.
```

---

## 4. Recovering a cut session

```text
Read C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md and C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md.

The previous session may have been cut in the middle of task [ID]. Review git status,
git diff and the last CI run in Anastasimandro/Openstrike. Continue only the pending
part of that same task. Do not repeat verified work and do not start another task.
```

---

## 5. Reviewing a finished task

```text
Read C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md, C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md and the file of task [ID].

Review whether the code and the documentation meet the acceptance criteria of that
task. Do not implement anything new: only diagnose and propose concrete corrections
within the scope of that task.
```

---

## 6. Documentation only

```text
Read C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md and C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md.

Work exclusively on documentation inside C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\. Do not modify code, Cargo files,
toolchain files, CI or dependencies. Do not compile, do not install, do not commit or
push. When finished, report the files created/modified.
```

---

## 7. Rust-migration task (M-0 … M-10)

```text
Read C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md, C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md, C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md
(Rust rules) and C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md.

Execute only task [M-n]. The C code in C:\Users\A\Proyectos\Openstrike\legacy-c\ is a frozen REFERENCE: read it
to reproduce its behaviour, never extend it. The golden traces are the oracle. The
Rust code must satisfy: #![forbid(unsafe_code)] in the core crate, no heap allocation
in the tick, deterministic maths through libm, cargo fmt/clippy -D warnings clean, and
the CI pipeline green on Linux, Windows and the Windows 7 build. Update the Rust file
status table in 03_CODIGO_MAP.md. Stop when the task is finished.
```

---

## 8. Rules the prompt cannot skip

- One task per session.
- Read before writing.
- Do not change `06_REFERENCIA_GAME.md`.
- Do not invent requirements or values; open decisions (PD-xx) are the user's.
- Do not simplify OG systems.
- Do not disable or weaken tests to make them pass.
- Do not declare finished without tests and verified criteria.
- Stop when finished and report.
