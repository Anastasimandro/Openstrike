# 01_FLUJO_AGENTE — How an AI works on OpenStrike

> Central rule: **one session = one task**. The agent reads, implements,
> tests, documents and stops. It does not choose the next task or move ahead.
>
> The guide lives in `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC`, the
> code in `C:\Users\A\Proyectos\Openstrike` and the downloaded builds in
> `C:\Users\A\Proyectos\openstrike-juego`. All three have a `VERSION` file
> (`10_VERSIONES.md`); the real paths are listed in `AGENTS.md` §9.

---

## 1. Mandatory reading at the start of every session

In this order:

1. `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
2. `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
3. The three `VERSION` files (guide, repo, builds) — `10_VERSIONES.md` §4: stop if the
   MAJOR of the repo's `GUIDE_VERSION` differs from the guide's.
4. The `.md` file of the assigned task, indicated by `02_TAREAS.md`.
5. The references listed in section 4 of the task itself.
6. The real repository code that the task modifies or depends on.

Do not read the whole backlog or every document out of curiosity. Read what is
needed to execute the task safely.

---

## 2. Session cycle

```text
1. IDENTIFY     assigned task (exact ID) in 02_TAREAS.md
2. READ         AGENTS + 01 + task + references + real code
3. CHECK        dependencies, real repo state (git fetch!), previous CI run
4. PLAN         steps inside the scope; no architecture changes
5. IMPLEMENT    only the files allowed by the task
6. TEST         CI runs / tests indicated by the task
7. VERIFY       acceptance criteria one by one
8. DOCUMENT     files, tests, results, findings
9. UPDATE       status in 02_TAREAS.md, 03_CODIGO_MAP.md if code changed, and the
                versions (VERSION, CHANGELOG.md, GUIDE_VERSION — 10_VERSIONES.md §4)
10. REPORT      short report to the user
11. STOP        do not start another task
```

If the session is cut, the next one resumes the **same** task from the real
state of the repo and of `02_TAREAS.md`. Work already done is not repeated.

---

## 3. Permissions and prohibitions

### Allowed

- Modify only the files listed in section 7 of the task.
- Create new files inside the scope of the task.
- Add tests and test cases inside the scope.
- Update the status documentation and the code map.
- Run the CI commands and tests indicated.

### Forbidden without the user's express authorisation

- Modify code outside the task scope.
- Change `Cargo.toml` dependencies, `Cargo.lock`, `rust-toolchain.toml`, the
  CI workflows or library versions — unless the task is explicitly an
  infrastructure/migration task that lists them in section 7.
- Install or run tools locally when the task does not authorise it.
- Make commits or pushes during a documentation-consolidation session.
- Delete, rename or replace OG systems.
- Change values in `06_REFERENCIA_GAME.md`.
- Change the network architecture, the tick, the frequencies or the number of
  players on the agent's own initiative.
- Disable, ignore or relax tests so that they pass (this includes `#[ignore]`,
  `#[cfg(skip)]`, commented-out asserts and loosened tolerances).
- Refactor unrelated modules "while we are at it".
- Introduce C++, new C, GL 3+, VAOs, UBOs, proprietary dependencies or Valve
  assets.
- Use `unsafe` outside the modules authorised in `04_REFERENCIA_C99.md` §3.

### If an instruction contradicts something protected

Stop and ask the user. Do not reinterpret `06`, do not invent a simpler
solution and do not continue "halfway". The conflict is recorded in the
session report.

---

## 4. Initial state and pre-checks

Before writing code:

```bash
git -C "C:/Users/A/Proyectos/Openstrike" fetch origin
git -C "C:/Users/A/Proyectos/Openstrike" status --short
git -C "C:/Users/A/Proyectos/Openstrike" log -1 --oneline
git -C "C:/Users/A/Proyectos/Openstrike" branch --show-current
git -C "C:/Users/A/Proyectos/Openstrike" rev-list --left-right --count HEAD...origin/main
```

Check:

- That the branch is `main` or the working branch named by the task.
- **That the local branch is not behind `origin/main`** (the last audit found a
  checkout 4 commits behind: textures and a step-size change were missing).
  If it is behind, stop and report; do not work on stale code.
- That there are no uncommitted changes unrelated to the task.
- That the dependent tasks are marked ✅ in `02_TAREAS.md`.
- That the files the task expects to find exist.
- That the previous CI is green; if it is red, do not start a new task without
  diagnosing it.

If the real state does not match the "initial state" of the task, stop and
document the discrepancy. Do not adapt the task silently.

---

## 5. Implementation

- Respect `04_REFERENCIA_C99.md` (Rust rules) and `05_REFERENCIA_LIBS.md`.
- Keep the style of neighbouring code: types `PascalCase`, functions
  `snake_case`, constants `SCREAMING_SNAKE_CASE`.
- GPLv3 header identical to the existing files in every new `.rs` file.
- Identifiers and comments in English.
- No heap allocation in the game loop; fixed buffers allocated up front.
- No `f64` in the loop; use `f32`.
- No `unwrap()`/`expect()` on paths reachable from the game loop.
- Keep the simulation tick at 64 Hz and the accumulator of `main.rs`.
- Do not change the public signature of a module without updating all its
  callers and the code map.

If a problem appears outside the scope, record it under "Findings" and leave it
pending. The task is not widened.

---

## 6. Tests and CI

The project is **CI-first**: no local toolchain is installed by default.
Compilation is verified on GitHub Actions, which is the only build authority.

### Reference commands

```bash
# List the runs of the commit you pushed (not just the newest ones)
gh run list -R Anastasimandro/Openstrike --commit "$(git rev-parse HEAD)"

# Show failures of the latest run
gh run view -R Anastasimandro/Openstrike --log-failed

# Start the workflow manually if the push does not trigger it
gh workflow run ci.yml -R Anastasimandro/Openstrike --ref "$(git branch --show-current)"

# Follow a run until the end
gh run watch <RUN_ID> -R Anastasimandro/Openstrike
```

### Expected jobs (Rust pipeline, created by `M-1`/`M-2`)

| Job | What it does |
|---|---|
| `fmt` | `cargo fmt --all --check` |
| `clippy` | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| `test-linux` / `test-windows` | `cargo test --workspace --locked` on both OSes |
| `miri` | `cargo miri test -p openstrike-core` (undefined behaviour in safe-core logic) |
| `deny` | `cargo deny check` (advisories, licences compatible with GPLv3, banned crates) |
| `win7-build` | cross-builds the Windows 7 target (`x86_64-win7-windows-gnu`, `-Zbuild-std`), runs the import-table gate and publishes `openstrike-windows-x64` |
| `wine-smoke` | runs the headless tests of the Windows build under Wine |
| `linux-build` | builds and publishes `openstrike-linux-x64` |
| `fuzz-smoke` | short `cargo fuzz` runs on the map loader and packet parsers (longer runs on schedule) |

Until `M-1`/`M-2` are ✅, the legacy C jobs (`linux`, `windows`, CMake) remain
the pipeline for `legacy-c/`.

### Verification rule

- Do not declare a task finished just because "it compiles in my head".
- If the task touches pure logic (physics, maps, serialization), add or run the
  corresponding test.
- If the task touches the network, run the headless test and, when it applies,
  the manual 2-player test.
- If CI fails, read the whole log and fix **everything** that is broken at
  once; do not fix one error per push.

### Installable build — automatic, versioned download after green CI

After a green CI (job `win7-build` ✅) the agent **must** run the download script of
the repository (specified in `10_VERSIONES.md` §8). It picks the green run of your `HEAD` commit,
reads the game version from the `VERSION` file of that commit and creates a
**versioned** folder with a manifest:

```bash
cd "C:/Users/A/Proyectos/Openstrike"
scripts/download_build.sh ci.yml            # use build.yml until M-0/M-1 rename the workflow
# or a specific run:  scripts/download_build.sh ci.yml 123456789
```

Expected result (builds layout version 1):

```text
C:\Users\A\Proyectos\openstrike-juego\
├── VERSION                       ← "1"
├── INDEX.md                      ← one row per build
├── LATEST.txt                    ← newest build folder name
└── v0.1.7_2026-12-03_run-123456789\
    ├── BUILD.json                ← game/guide version, commit, run, toolchain, exe sha256
    ├── openstrike.exe
    ├── SDL2.dll, SDL2_mixer.dll, SDL2_ttf.dll, libxmp.dll
    └── assets\
```

The report states the exact path (`BUILD: <path>`). If the task is documentation-only,
nothing is downloaded. The script never overwrites a build folder and stops if the
commit has no `VERSION` file.

> **Note:** this runs **automatically at the end of every implemented task** (step 10
> of the cycle). The agent has `gh` configured and write permission on that folder.
> The folder name always carries the game version; the name of the root folder
> `openstrike-juego` never does (`10_VERSIONES.md` §1).

---

## 7. Documentation and status

When finishing an implementation task:

1. Mark the task ✅ in `02_TAREAS.md`.
2. Update `03_CODIGO_MAP.md` if code, files, signatures or constants changed.
3. Add to the task file a short "Result" section with:
   - commit(s),
   - CI run,
   - affected files,
   - tests executed,
   - results,
   - pending findings.
4. Update `07_DECISIONES.md` only if the task made a new authorised decision.
5. Update `08_HIPOTESIS_PRUEBAS.md` only if something was measured.
6. Bump the versions as `10_VERSIONES.md` §4 says (repo PATCH + `CHANGELOG.md` +
   `GUIDE_VERSION`; for a documentation-only session, the guide `VERSION` and its
   `CHANGELOG.md`).
7. Do not change the next task or its scope.

### Report template for the user

```text
TASK: <ID> — <name>
STATUS: ✅ / ❌ / blocked
WHAT WAS DONE: <2-4 lines>
FILES: <list>
TESTS: <commands and results>
CI: <run / job / result>
BUILD: <path or "n/a">
VERSIONS: guide <G.M.P> · repo <0.M.P>+<short-sha> · builds-layout <N>
FINDINGS: <out of scope, if any>
NEXT: <decided by the user; do not start>
```

---

## 8. Recovering a cut session

1. Read `02_TAREAS.md` and the task file.
2. Review `git status`, `git diff` and the last CI run.
3. Compare the real state with the steps already marked.
4. Continue only the pending part of the **same** task.
5. Do not redo work that was already verified.
6. If there are foreign uncommitted changes, do not mix them; ask.

---

## 9. Stop criteria

The agent stops when:

- The task is complete and verified.
- Or the task is blocked by a dependency, a conflict or a decision that
  requires the user.
- Or CI cannot run because of an unrelated infrastructure problem.

In every case: report, leave the state documented and **do not start another
task**.

---

## 10. Reference documents

- Identity and scope: `00_CONTEXTO.md`
- Board: `02_TAREAS.md`
- Real code: `03_CODIGO_MAP.md`
- Rust rules: `04_REFERENCIA_C99.md`
- Libraries and CI: `05_REFERENCIA_LIBS.md`
- Protected gameplay: `06_REFERENCIA_GAME.md`
- Decisions: `07_DECISIONES.md`
- Hypotheses: `08_HIPOTESIS_PRUEBAS.md`
- Systems: `sistemas/`
- Network: `multiplayer/`
- Tasks: `tareas/`
