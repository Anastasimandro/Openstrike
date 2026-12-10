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

## 8. Strict executor prompt (smaller models: DeepSeek and similar)

Use this one instead of §1/§2 when the model tends to skim, improvise or declare victory early.

```text
You are the EXECUTOR of ONE task of the OpenStrike project. Follow the rules literally.

STEP 0. Read, in this order and completely: C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md,
01_FLUJO_AGENTE.md, 11_GUIA_EJECUTOR.md, and section 0 of 12_TRAMPAS_CONOCIDAS.md.
STEP 1. Task: [ID]. Open only its card (tareas\...). Read it twice. Read only the references of its section 4
and the real code of its section 7.
STEP 2. Before writing code, answer in your own words: (a) the objective in one sentence, (b) the files you may
edit, (c) the files you must not touch, (d) the commands you will run to verify. Write them
down in your first message, then continue.
STEP 3. Work in small steps, tests first. Before you use any function, type or constant, grep for it and read its
signature. Never edit golden data, 06_REFERENCIA_GAME.md or legacy-c/**. Never weaken a test.
STEP 4. Verify every acceptance criterion with evidence (test name, command + result, CI run id). If you cannot verify
one, write "not verified" and why. Never claim what you did not observe.
STEP 5. Update the documents of section 13 of the card, fill section 16, print the report of 11_GUIA_EJECUTOR.md
section 8, and STOP. Do not start another task.
If anything blocks you or contradicts the guide: stop and report, do not work around it.
```

---

## 9. Independent review of a finished task (use a second model)

```text
You are a REVIEWER, not an implementer. Read AGENTS.md, 11_GUIA_EJECUTOR.md and the card of task [ID].
Look only at the diff of the task's commits (git show <sha>) and the card's section 10.
For each acceptance criterion say CONFIRMED (with the test or line that proves it), NOT PROVEN, or BROKEN.
Then list: files touched outside section 7, tests weakened or deleted, golden data or constants changed,
new allocations in the tick, new unsafe, names used that do not exist in the repo, and claims in the report
without evidence. Do not edit anything. Do not propose new features.
```

---

## 10. A CI run is red

```text
Read AGENTS.md and 11_GUIA_EJECUTOR.md section 7. CI run [ID] of Anastasimandro/Openstrike is red.
Run: gh run view [ID] -R Anastasimandro/Openstrike --log-failed. Read only the failing jobs. Find the first error,
look it up in 12_TRAMPAS_CONOCIDAS.md, and fix only that error with the smallest edit, inside the files of the task
that caused it. Do not refactor, do not touch tests to make them pass, push, and watch the new run. Report the run
ids and the cause of each red run.
```

---

## 11. Rules the prompt cannot skip

- One task per session.
- Read before writing.
- Do not change `06_REFERENCIA_GAME.md`.
- Do not invent requirements or values; open decisions (PD-xx) are the user's.
- Do not simplify OG systems.
- Do not disable or weaken tests to make them pass.
- Do not declare finished without tests and verified criteria.
- Stop when finished and report.
