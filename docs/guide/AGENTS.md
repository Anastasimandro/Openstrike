# AGENTS.md — OpenStrike · Entry point

> **READ THIS FILE COMPLETELY AT THE START OF EVERY SESSION.**
> It defines how an agent (OpenCode, Claude Code, etc.) works on OpenStrike.
>
> The three folders of the project (full table in §9):
> **guide** `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC` ·
> **code** `C:\Users\A\Proyectos\Openstrike` ·
> **builds** `C:\Users\A\Proyectos\openstrike-juego`.
> Each has a `VERSION` file (`10_VERSIONES.md`). Paths contain a space
> (`openstrikeguia v2`): always quote them.
>
> GitHub: `https://github.com/Anastasimandro/Openstrike`

---

## 1. Main rule

**One AI session = one task.** The agent receives a task ID, reads its file,
executes only that scope, verifies, documents and stops.

The agent must not:

- pick another task on its own initiative;
- start work belonging to later tasks;
- refactor modules outside the task scope;
- change architecture, tick rate, network or gameplay decisions;
- touch code outside the allowed files;
- disable, skip or weaken tests to make them pass;
- add a dependency (crate, DLL, tool) that is not already listed in
  `05_REFERENCIA_LIBS.md` without an explicit decision.

If an instruction contradicts `06_REFERENCIA_GAME.md`, the invariants of
`00_CONTEXTO.md`, or an explicit user decision: **stop and ask**.

---

## 2. Guide index

| File | Content | When to read it |
|---|---|---|
| `AGENTS.md` | This file: protocol and hard rules | Always |
| `00_INDICE.md` | General index and reading routes | At the start |
| `00_CONTEXTO.md` | Identity, invariants, scope, non-goals | At the start |
| `01_FLUJO_AGENTE.md` | Session cycle, permissions, CI, reports | Always |
| `02_TAREAS.md` | Task board and backlog index | To pick/confirm a task |
| `03_CODIGO_MAP.md` | Real map of the repository (Rust + frozen C) | Before touching code |
| `04_REFERENCIA_C99.md` | **Rust coding rules**: memory, unsafe, determinism, serialization (file name kept for stable links) | When writing Rust |
| `05_REFERENCIA_LIBS.md` | SDL2, OpenGL 2.1, crates, toolchain, CI | If the task touches a lib or the build |
| `06_REFERENCIA_GAME.md` | Protected gameplay values and base wire formats | If the task touches gameplay/network |
| `07_DECISIONES.md` | Decisions, hypotheses, future work, open decisions | To avoid reopening debates |
| `08_HIPOTESIS_PRUEBAS.md` | What is still to be measured and how | Before claiming performance |
| `09_GLOSARIO.md` | Shared vocabulary and legacy-name map | If a term is unclear |
| `10_VERSIONES.md` | Versioning of the three folders, bump rules, build download | Every session (versions) |
| `11_GUIA_EJECUTOR.md` | One-page playbook: reading plan, work loop, stop table, evidence, report | Every session, right after this file |
| `12_TRAMPAS_CONOCIDAS.md` | Mistakes already made and their rules | §0 every session; your area before coding |
| `VERSION`, `CHANGELOG.md` | Guide version and history | Every session |
| `sistemas/` | Behaviour per system | According to the task |
| `multiplayer/` | Single network specification | Tasks 13/14/15 |
| `tareas/` | One executable task per file | The assigned task |

> File names are kept from the previous (Spanish) guide on purpose, so that
> every cross-reference stays valid. Contents are in English.

---

## 3. Session protocol (mandatory)

1. Read `AGENTS.md`, `01_FLUJO_AGENTE.md` and `11_GUIA_EJECUTOR.md`; read §0 of
   `12_TRAMPAS_CONOCIDAS.md`.
1b. Read the three `VERSION` files; stop if the MAJOR of the repo's `GUIDE_VERSION`
    differs from the guide's (`10_VERSIONES.md` §4).
2. Open `02_TAREAS.md` and locate the assigned ID.
3. Open **only** the file of that task.
4. Read the references in section 4 of the task and the real code it touches.
5. Check dependencies and the real state of the repo (`git status`, branch,
   `git fetch` — the local checkout may be behind `origin/main`).
6. Implement inside the scope of section 7 (allowed files).
7. Run the tests of section 11.
8. Verify the criteria of section 10 one by one.
9. Update status, code map, versions (`10_VERSIONES.md` §4) and report.
10. Stop. Do not start the next task.

---

## 4. Immovable rules — the Golden Rule

> Target hardware: **GeForce 310M (2010), 16 shaders, 512 MB VRAM, CPU
> i3-330M, 4 GB RAM.** Every line of code must think about that hardware.
> Target operating systems: **Windows 7 SP1 x64 (and newer) and Linux x64.**

- **NEVER allocate on the heap inside the game loop** (no `Vec::push` that can
  grow, no `String`/`format!`, no `Box::new`, no `clone()` of heap types, no
  `HashMap` inserts). Use fixed-capacity arrays with compile-time maxima.
  Allocation at load/init time is allowed. This is enforced by the
  `no_alloc` test (task `M-3`, then `I-1`).
- **NEVER exceed 150 draw calls per frame.** Today: 1.
- **NEVER use textures larger than 512×512.**
- **ALWAYS fixed arrays** with maxima known at compile time.
- **ALWAYS `f32`**, never `f64`, in the game loop.
- **ALWAYS `#[inline]`** on small math functions.
- **Physics EXACTLY at 64 Hz** with the accumulator of `main.rs`.
- **Determinism:** simulation code in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` must give bit-identical results
  on Windows and Linux. Trigonometry in the simulation goes through the
  `libm` crate (see `04_REFERENCIA_C99.md` §6), never through `f32::sin`.
- **Network:** snapshots 20 Hz, input 30 Hz, simulation 64 Hz; ENet 1.3.18
  protocol (`rusty_enet`).
- **Audio:** at most 32 channels; positional only for active sounds.
  **Audio is optional: a missing device or file must never abort the game.**
- **Bots:** `waypoints::find_path` only when the target changes, never per tick.
- **Render:** static VBOs; upload data only when something changes.
- **`unsafe`:** forbidden in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core` (`#![forbid(unsafe_code)]`); allowed in
  `C:\Users\A\Proyectos\Openstrike\crates\openstrike` only in the modules listed in `04_REFERENCIA_C99.md` §3, each block
  with a `// SAFETY:` comment.
- **Logging in the tick is off by default** (see `D-40`); never write files
  from inside the simulation tick unless a debug feature is enabled.
- **DO NOT touch `deps/windows/**`** (vendored Windows libraries) except in an
  authorised vendoring task.
- **DO NOT touch `legacy-c/**`** (frozen reference) except in task `M-0`/`M-9`.
- **DO NOT delete or rename existing files** without a user decision.
- **DO NOT download unpinned binaries** in CI: every external file needs a
  fixed URL and a SHA-256 (`D-43`).

---

## 5. Code style

- New `.rs` files: GPLv3 header identical to the existing ones.
- Types `PascalCase`; functions/variables `snake_case`; constants
  `SCREAMING_SNAKE_CASE`; modules `snake_case`.
- Identifiers and comments are **in English**. Legacy Spanish names are mapped
  in `09_GLOSARIO.md` (§ "Legacy name map").
- `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings`
  must pass. No `#[allow(...)]` without a comment that explains why.
- No `unwrap()`/`expect()` in non-test code of the game loop; return `Result`
  or an explicit fallback.
- Rust edition 2021. No other language (no C++, no new C) in game code.
- OpenGL 2.1 / GLSL 1.20 only: no VAOs, no UBOs, no GL 3+.

---

## 6. User environment

| Tool | State | Use |
|---|---|---|
| `git` | ✅ | status, commits, push |
| `gh` CLI | ✅ | CI runs, logs, artifacts, `workflow_dispatch` |
| Rust / cargo | ❌ (not required) | Do NOT depend on a local toolchain |
| MinGW / CMake | ❌ | Not used any more (CMake only inside `legacy-c/`) |

**Consequence:** the cycle is *edit → push → green CI → automatic download*.
GitHub Actions is the **only build authority**: formatting, lint, unit tests,
Miri, fuzz smoke, Windows 7 build, Linux build, packaging. After every green CI
run the agent downloads the Windows artifact with `gh` into
`C:\Users\A\Proyectos\openstrike-juego\v<game-version>_<YYYY-MM-DD>_run-<id>\` (flat layout: exe, dll, assets/ at the root
of the dated folder) so the user can test immediately.

> CI note: the `ci.yml` workflow works, but on this account a `push` does not
> always trigger it. If no run appears, start it with
> `gh workflow run ci.yml -R Anastasimandro/Openstrike --ref <the branch you pushed>`.

The user's own machine is **Windows 10**; **Windows 7 must keep working** for
players. CI cannot run a real Windows 7, so Windows 7 is verified by (a) the
import-table gate and Wine smoke test in CI (`M-2`) and (b) the manual VM
checklist of task `W7-1`.

---

## 7. Documents that are not touched

- `06_REFERENCIA_GAME.md` is a protected copy of the original. **Do not edit,
  move, rename or reinterpret it.** Only authorised correction: the snapshot
  size (26 → 31), recorded in D-15. The Rust port changes **no value** in it.
- Any extension (new packet types, new header fields, etc.) is documented in
  `multiplayer/` or in the relevant system document, never inside `06`.

---

## 8. When to stop

- Task finished and verified.
- Task blocked by a dependency or a pending decision (see `07_DECISIONES.md`
  §5 "Open decisions").
- Conflict with an invariant, `06` or a user decision.
- CI broken by infrastructure unrelated to the task.

In every case: report, leave the state documented and do not continue.

---

## 9. Real paths and versions (single table — change only here, then bump the guide)

```text
GUIDE   C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\        version file: VERSION
REPO    C:\Users\A\Proyectos\Openstrike\                               version file: VERSION (+ GUIDE_VERSION)
BUILDS  C:\Users\A\Proyectos\openstrike-juego\                         version file: VERSION (layout)

core crate      C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\
app crate       C:\Users\A\Proyectos\Openstrike\crates\openstrike\
net crate       C:\Users\A\Proyectos\Openstrike\crates\openstrike-net\   (created by task 13a-1)
tasks           C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\tareas\
GitHub          https://github.com/Anastasimandro/Openstrike
```

- Paths are written in full in every guide file (no placeholders), with Windows
  separators. In a Git Bash command use forward slashes
  (`C:/Users/A/Proyectos/Openstrike`) and double quotes.
- Current versions: **read the three `VERSION` files** (guide, repo, builds): they are the
  only source, this document no longer quotes a number.
- The guide folder is still called `openstrikeguia v2` although it holds guide 3.x: the
  folder name is **not** a version (`10_VERSIONES.md` §1).
- Prefer to keep a copy of the guide in `C:\Users\A\Proyectos\Openstrike\docs\guide\`
  so agents working inside the repo always find it (the CI checks that copy's
  `VERSION` against `GUIDE_VERSION`).
