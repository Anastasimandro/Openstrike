# W7-1 — Manual Windows 7 verification on a real machine or VM

## 1. Identification

- ID: `W7-1` · Infrastructure · Status: ⛔ blocked (2026-12-07: no Windows 7 environment in the session; see §14a)
- File: `tareas/infra/W7-1_verificacion_win7.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Verify on a **real Windows 7 SP1 x64** (a physical machine, or a virtual machine with working OpenGL 2.1) that the Windows build downloaded from CI runs end to end, and record the evidence. This is the only task that can prove the Windows 7 requirement.

## 3. Context and initial state

- CI can only check the import table and run under Wine (`M-2`); neither proves Windows 7 compatibility.
- The pinned nightly, `-Zbuild-std` and every crate are possible sources of a Windows 8/10-only dependency (D-33).
- A VM may expose only OpenGL 1.1; the game needs 2.1. If the VM has no usable GL, use a machine with a real GPU driver, or a software OpenGL (Mesa for Windows) placed beside the exe, and say so in the report.
- The user's machine runs Windows 10, so someone must provide a Windows 7 environment.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\08_HIPOTESIS_PRUEBAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\09_DISTRIBUCION_RENDIMIENTO.md`
- `C:\Users\A\Proyectos\Openstrike\docs\WIN7.md`

## 5. Dependencies

- `M-9` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Prepare a clean Windows 7 SP1 x64 with only the stock updates that the machine already has; **no** Visual C++ redistributable, **no** developer tools. Record which updates are installed.
- Take the latest green `openstrike-windows-x64` artifact (path from the automatic download) and run the checklist below; capture a screenshot at each numbered step.
- Checklist: (1) unzip to a path with spaces and without admin rights, run `openstrike.exe`; (2) no missing-DLL / missing-entry-point dialog; (3) the window opens and `openstrike.log` records the GL version (≥ 2.1) and renderer; (4) the test room loads with its textures; (5) walk, jump, crouch, look around for 60 s; (6) audio plays, or the log says audio is disabled and the game continues; (7) close with ESC, no `crash.txt`; (8) repeat step 1–7 after copying the folder elsewhere; (9) once `13e` exists: a 2-player LAN session with a Windows 10 host; (10) optionally run on the target 310M hardware for V-12.
- Fill the result table in this file; every failure becomes a bug task with its log attached.
- If the log shows `api-ms-win-crt-*` imports, record which Windows 7 update (Universal CRT) was needed.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\docs\WIN7.md` (results appendix)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\tareas\infra\W7-1_verificacion_win7.md` (this file's Result section)

## 8. Out of scope

- Fixing the failures found (new tasks).
- Changing the pinned nightly.
- Declaring Windows 7 "supported" without the table filled in.

## 9. Implementation plan

1. Obtain the Windows 7 environment and record its configuration.
2. Run the checklist step by step with screenshots and the log files.
3. Fill the result table; open a bug task per failure.
4. Update `08_HIPOTESIS_PRUEBAS.md` (H-14, V-13).

## 10. Acceptance criteria

- [ ] The checklist table has an outcome (pass/fail) and evidence for steps 1–8.
- [ ] The environment (Windows build number, installed updates, GPU/driver or software GL) is recorded.
- [ ] Any failure has an open task; a clean pass is stated explicitly.
- [ ] H-14 and V-13 are updated with the date, build and path.

## 11. Tests

- Manual, on the real environment; the artifact hash is recorded so the run is reproducible.

## 12. Risks and findings

- A VM without GL 2.1 gives a false failure; distinguish "the build is wrong" from "the environment has no GL".
- Windows 7 without recent updates may lack TLS/cert support for downloading tools; copy the files in instead of downloading.
- This task needs a human with a Windows 7 environment; the agent prepares the checklist and fills the report from the evidence the user provides.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `08_HIPOTESIS_PRUEBAS.md`: H-14, V-13.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

---

## 14a. Result — 2026-12-07 (blocked, nothing verified)

This session was the first one allowed to pick `W7-1`: `M-9` is ✅ (parity gate closed by the
`M-9b` measurement), `M-6c` is ⛔ (`PD-5`), phases 2–4 were authorised on 2026-12-08 (`D-49`), `M-10` needs this task
and `REL-01` needs `20`. So `W7-1` is the only unit whose dependencies are complete.

**Blocked on the environment.** Every step of §6 needs a **real Windows 7 SP1 x64 machine or
VM with working OpenGL 2.1**, and the evidence (screenshots, `openstrike.log`, `crash.txt`,
`build number`, installed updates) can only come from a human running it. The session machine
is Windows 10, no Windows 7 VM is present, and §8 forbids declaring Windows 7 supported
without the table filled in. No checklist item was executed, so **no criterion of §10 is
checkable** and the task stays open (board: ⛔).

**Build to test** (already downloaded, from the green Rust CI run `47777151661`):

```text
BUILD:   C:\Users\A\Proyectos\openstrike-juego\v0.0.16_2026-12-07_run-47777151661\
game     0.0.16   commit 7a1e638   guide 3.8.0   toolchain nightly-2026-10-14
exe      sha256 0542f2566fd3e9337e2e8f7c73f8467d32caaf07711ef38040de7509087bcae3
```

**What the user must provide** (either channel is enough):

1. A Windows 7 SP1 x64 machine or VM with GL 2.1 (native driver, or Mesa for Windows placed
   beside the `exe` — say so in the report), or
2. the filled table below plus the captured `openstrike.log` (`crash.txt` if one appears),
   after running the checklist of §6 on that environment.

**Environment record** (fill before step 1):

| Field | Value |
|---|---|
| Windows 7 build number / SP | |
| Installed updates (KB list, in particular KB2999226 / Universal CRT) | |
| GPU + driver version, or software GL (name/version) | |
| Machine or VM host, RAM, path the build was unzipped to (with spaces?) | |

**Checklist result** (§6 steps; outcome = pass/fail + evidence file):

| # | Step | Outcome | Evidence |
|---|---|---|---|
| 1 | Unzip to a path with spaces, no admin rights, run `openstrike.exe` | | |
| 2 | No missing-DLL / missing-entry-point dialog | | |
| 3 | Window opens; `openstrike.log` records GL version ≥ 2.1 and renderer | | |
| 4 | Test room loads with its textures | | |
| 5 | Walk, jump, crouch, look around for 60 s | | |
| 6 | Audio plays, or the log says it is disabled and the game continues | | |
| 7 | Close with ESC, no `crash.txt` | | |
| 8 | Steps 1–7 repeated after copying the folder elsewhere | | |
| 9 | Once `13e` exists: 2-player LAN with a Windows 10 host | n/a (`13e` not built) | — |
| 10 | Optional: target 310M hardware for `V-12` | | |

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

