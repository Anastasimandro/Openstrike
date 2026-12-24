# 11_GUIA_EJECUTOR — One-page playbook for the agent that executes a task

> Written for an executor that follows instructions literally (a smaller or cheaper model).
> A strong model may skim it. **It never overrides `AGENTS.md`**: it only turns each rule
> into a concrete action. If two documents disagree, the order is: the user's message →
> the task card → `AGENTS.md` → this file → everything else. If you cannot tell which one
> wins, **stop and ask**.
>
> Read this file after `AGENTS.md` and `01_FLUJO_AGENTE.md`, and read the "always" list of
> `12_TRAMPAS_CONOCIDAS.md` (§0) before you write code.

---

## 1. The ten rules (the whole guide in ten lines)

1. **One session = one task.** Never start another one, even if it looks tiny or "obviously next".
2. **Read before you write:** card → its references → the real code you will touch.
3. **The real code beats the guide text.** If they differ, trust the code and write the
   difference in your report (`03_CODIGO_MAP.md` already had stale lines more than once).
4. **Stay inside §7 of the card** (allowed files). A file you need that is not listed = stop and report.
5. **Never use a name you did not find.** Before you call a function, type, constant or flag,
   `grep` for it in this checkout and read its signature. Do not write from memory.
6. **Tests first. Never weaken a test**: no looser tolerance, no `#[ignore]`, no deleted
   assertion, no edited golden file, no changed `EXPECTED_TRACE_HASH`.
7. **Never invent** a value of `06_REFERENCIA_GAME.md`, a decision (`PD-xx`) or a dependency.
8. **Small steps.** One change, then run the check, then the next change.
9. **"Done" needs evidence for each criterion** (test name, command + result line, or CI run id).
10. **When blocked: stop, document, report.** Do not work around a block.

---

## 2. Reading plan (and what not to read)

| # | Read | How much |
|---|---|---|
| 1 | `AGENTS.md`, `01_FLUJO_AGENTE.md`, this file | all |
| 2 | the three `VERSION` files | all (stop if the MAJORs differ, `10_VERSIONES.md` §4) |
| 3 | `02_TAREAS.md` | only your row, the rows of your dependencies and the notes that name your ID (`grep -n "<ID>"`) |
| 4 | your task card | **all of it**, twice if it is long |
| 5 | the references of card §4 | only those files |
| 6 | `03_CODIGO_MAP.md` | `grep -n "<module or file>"`; the file is ~80 KB, do not read it whole |
| 7 | the real code of card §7 | all of each file you will edit; the signatures of the ones you only call |
| 8 | `12_TRAMPAS_CONOCIDAS.md` | §0 always, then the section of your area |

Do **not** read other tasks' cards, `multiplayer/` or `sistemas/` unless your card names them:
a long context makes you lose the rules that matter.

---

## 3. How to read a task card

| § | Name | What you do with it |
|---|---|---|
| 1 | Identification | ID, status. If the status is not ⬜ (or 🟡 for a continuation), stop and ask. |
| 2 | Objective | The sentence you must be able to repeat at the end. |
| 3 | Context | What is true *now*. If the code says otherwise, the code wins (rule 3). |
| 4 | References | Read them. Nothing else is required reading. |
| 5 | Dependencies | Every one must be ✅ on the board. If not: stop, do not stub it. |
| 6 | Scope | The closed list of what you build. **Nothing outside it.** |
| 7 | Allowed files | A whitelist. Touching anything else is a violation. |
| 8 | Out of scope | Things you must *not* do even if they look useful. |
| 9 | Plan | Follow the order. Step 1 is usually "write the failing test". |
| 10 | Acceptance criteria | Your checklist. Each one needs evidence (§8 below). |
| 11 | Tests | The exact commands/names to run. |
| 12 | Risks and findings | Mistakes already seen. Read them before step 1. |
| 13 | Documentation | Files you must update before you stop. |
| 14–16 | Report / Done / Result | Fill §16 at the end, then **stop**. |

---

## 4. The work loop

The user's machine has **no local Rust toolchain** (`AGENTS.md` §6): the build authority is
GitHub Actions. If your session does have `cargo`, use it for a fast check; CI is still the
verdict.

```bash
# start (Git Bash; paths contain a space, always quote them)
cd "C:/Users/A/Proyectos/Openstrike"
git fetch && git status -sb && git log --oneline -3     # is the checkout behind origin/main?
grep -rn "name_you_need" crates/                        # find before you use (rule 5)

# fast local gates, only if cargo exists (Cargo.lock is committed since D-51: use --locked)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# CI cycle (the real verdict)
git push
SHA=$(git rev-parse HEAD)
gh run list -R Anastasimandro/Openstrike --workflow ci.yml --commit "$SHA"   # only runs of YOUR commit
# only if that list is empty (--ref is the branch you pushed; `main` would test other code):
gh workflow run ci.yml -R Anastasimandro/Openstrike --ref "$(git branch --show-current)"
gh run watch <id> -R Anastasimandro/Openstrike
gh run view <id> -R Anastasimandro/Openstrike --log-failed       # read ONLY the red jobs
```

Loop, per piece of the plan: **(1)** write a failing test → **(2)** write the smallest code that
passes → **(3)** run it → **(4)** run the neighbouring tests (golden, `no_alloc`) → **(5)** next piece.
Only then push. The newest run in the list is not necessarily yours: take the `<id>` from the
list filtered by your commit, or you will report the previous commit's green run. Fix a red CI job with the smallest change to the file the log names.

---

## 5. Editing safely

- **Never overwrite a file with a command that also reads it.** (`open(p,'w').write(open(p).read())`
  empties the file first. This destroyed `physics/mod.rs` once.) Use the editor's replace tool.
- Replace a whole file only after you have read the whole file.
- After editing run `git diff --stat`. A 400-line file that becomes 0 or 4,000 lines is wrong: revert it
  with `git checkout -- <file>` and redo the edit.
- **Do not commit formatter noise.** `cargo fmt --all` with the pinned nightly rewrites files outside
  your task; keep only the hunks of your files (`git checkout -- <other file>`).
- **`git checkout -- <file>` throws away every uncommitted change in that file**, including your own
  good hunks and changes that were there before you. Run `git diff -- <file>` first and read it.
- **Never commit** `target/`, `golden/` (gitignored traces). `Cargo.lock` **is** committed (D-51): it changes
  only when (a) the task changes a dependency or (b) you bump the version (`10_VERSIONES.md` §4):
  the lock records the version of the workspace crates, so without (b) `--locked` fails in CI.
  For (b) run `cargo update --workspace` (without `cargo`: edit by hand the `version` line of the
  `openstrike`, `openstrike-core` and `openstrike-net` entries). `git diff Cargo.lock` must show
  only those three lines.
- `.sh` files must keep LF line endings; a CRLF shebang breaks them.
- New `.rs` files start with the GPLv3 header copied from a neighbour; identifiers and comments in English.

---

## 6. When to stop (do not improvise)

| Situation | Do |
|---|---|
| A golden test / `EXPECTED_TRACE_HASH` fails after your change | **Your change is wrong.** `git checkout -- <file>` and rethink. Never touch the golden data. |
| The scope needs a file that is not in §7 | Stop. Report: "needs `<file>`, not allowed". (`M-8` did exactly this with `--audio-selftest`.) |
| The card says X but the code/asset says Y | Trust the code, finish if the goal is still reachable, write the difference under "Findings". |
| A dependency is not ✅ | Stop. Do not write a provisional version of it. |
| You need a new crate, DLL or tool | Stop: only `05_REFERENCIA_LIBS.md` may add one, and only by a decision. |
| A value is not in `06` and not in the card | Stop: it is a `PD-xx` or a user decision. Never choose it. |
| You found a bug in frozen code (`legacy-c/**`) or a bad asset | Do not fix it. Write it as a finding (`F-xx`) for the user. |
| A criterion cannot be met as written | Say which and why; do not redefine it so it passes. |
| CI is red for infrastructure reasons unrelated to you | Report the run id and the job; stop. |
| You are unsure whether something is allowed | It is not. Ask. |

---

## 7. When CI is red

1. `gh run view <id> --log-failed` — read **only** the failing jobs, from the first `error`.
2. If the first error is a download failure (HTTP 429/5xx, e.g. vcpkg fetching a source archive)
   and no code of the repo is involved: `gh run rerun <id> --failed`, once. Red again → stop and report.
3. Find the cause in `12_TRAMPAS_CONOCIDAS.md` (the clippy and Miri entries cover most reds).
4. Fix only that error, with the smallest edit. Do not "tidy" anything else.
5. Push, watch the new run. Repeat. Record every red run (id and cause) in §16: it is a finding.
6. A job that only fails on Linux (`gl-smoke`, ASan) is compiled out on Windows: your local/Windows
   build will not show it. Read the Linux log.

---

## 8. Evidence rule and the report

A criterion is **checked** only if you can write one line of evidence next to it
(the names and numbers below are an illustration of the format, not a real record):

```text
[x] 3. Two ticks in one frame cannot jump twice
    evidence: test `<test name>` — green, CI run <id> (job test-linux)
[ ] 5. Windows 7 import gate
    not verified: no CI run yet (pushed, run not started)
```

"It should work" is not evidence. If you could not verify something, say so; an honest `[ ]` is
better than a false `[x]`.

Report (card §16, also say it in your last message):

```text
RESULT  <ID> — <done | partial | blocked>
COMMITS <short sha(s)>  ·  CI <run id(s)>: green | red (jobs) | not observed
FILES   <each file touched, one line each>
TESTS   <names of the tests you added or ran>
CRITERIA <the checklist above, with evidence>
FINDINGS <everything that differs from the card, was out of scope, or looks wrong>
NOT VERIFIED <what you could not check, and why>
VERSIONS: guide <G.M.P> · repo <0.M.P>+<short-sha> · builds-layout <N>
BUILD   <folder of the downloaded build, if CI is green>
NEXT    <the next unit on the board; do NOT start it>
```

---

## 9. Final self-check (answer yes/no before you say "done")

1. Did I change only files listed in §7 of the card (plus the docs of §13)?
2. Are the golden traces, `EXPECTED_TRACE_HASH`, `06` and `legacy-c/**` untouched?
3. Does every acceptance criterion have evidence, or an honest "not verified"?
4. Did I add a test that fails without my change? (Disable the fix for a moment and run it.)
5. Does the tick still allocate nothing (`no_alloc` green) and contain no `unsafe`?
6. Did I use only names I found with `grep`?
7. Are versions bumped (`10_VERSIONES.md` §4) and `scripts/check_version.sh` green?
8. Did I update the board row, `03_CODIGO_MAP.md` and the card's §16?
9. Did `Cargo.lock` change only for a dependency of the task or the version bump (D-51, §5), and is `git diff --stat` what I expect?
10. Am I about to stop instead of starting the next task?

Any "no" → fix it or write it in the report. Then **stop**.
