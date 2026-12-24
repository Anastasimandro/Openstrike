# 00_ORDEN_IMPLEMENTACION — Waves, dependencies and critical path

> 85 executable tasks, grouped in waves. A wave only starts when its dependencies
> are ✅. Inside a wave, tasks can run in parallel across different sessions.
> **Each session runs a single task.**
>
> The 15 tasks completed in the legacy C (systems 1–5, bhop, and `2b`, `5c`, `6a`)
> are in `tareas/HISTORICO_1-5.md` and in their own files; they are not
> re-executed — they are **ported** by the migration tasks, and every dependency
> on them is satisfied by their Rust port (`02_TAREAS.md` §3).

---

## 1. Migration waves (Rust) — mandatory first

| Wave | Tasks | Depends on |
|---|---|---|
| **A** | `VER-01` Versioning system (guide, repo, builds) | — (`10_VERSIONES.md`) |
| **B** | `M-0` Sync, freeze C, golden traces | `VER-01` (records PD-1) |
| **C** | `M-1` Workspace, pinned toolchain, quality-gate CI | `M-0` |
| **D** | `M-2` Windows 7 pipeline · `M-3` Core foundations · `I-1` Rust quality gates | `M-1` |
| **E** | `M-4` Map, zones, waypoints · `I-2` Local toolchain (optional) | `M-3` · `I-1` |
| **F** | `M-5` Collision + broadphase · `M-7` Platform and renderer | `M-4` · `M-4`, `M-2` |
| **G** | `M-6` `pmove` with golden parity · `M-8` Audio port | `M-5` · `M-7` |
| **H** | `M-9` Main loop and **parity gate** | `M-6`, `M-7`, `M-8` |
| **I** | `W7-1` Manual Windows 7 verification | `M-9` |
| **J** | `M-10` Retire the C code (user authorisation) | `M-9`, `W7-1` |
| **inserted** | `M-6b` test-room geometry · `M-6c` head clearance (⛔ `PD-5`) · `M-6d` positional resolution · `M-9b` `H-13` measurement · `HULL-1` hull pass · `HULL-2` close the hull pass | `M-6` · `M-6b` · `M-6b` · `M-9` · `M-6d` · `HULL-1` |

Count: 21 tasks (`VER-01`, 11 `M-*`, the 4 later `M-*` insertions, 2 `HULL-*`, 2 infrastructure, 1 verification).
`W7-1` may run in parallel with the first waves of the game phases; it must be ✅
before `M-10` and before `REL-01`.

**Global gate:** no task of waves 0–11 below starts before `M-9` is ✅ — met on
2026-12-07. The user authorised **phases 2–4** on 2026-12-08 (`D-49`), so the game
waves below are open; `W7-1` (⛔, no Windows 7 environment) and `M-10` keep their
own gates and `W7-1` is still required before `REL-01`.

---

## 2. Game waves

### Wave 0 — Independent base (3)

| Task | Depends on |
|---|---|
| `7a-1` TTF text | `M-7` |
| `8a` Weapon table | — |
| `13a-1` ENet through `rusty_enet` | — |

### Wave 1 (5)

| Task | Depends on |
|---|---|
| `6b` Positional audio | `M-8` |
| `7a-2` 2D shapes | 7a-1 |
| `8b-1` Bullet raycast | 8a, `M-6`, `M-5` |
| `13a-2` Host, peers and handshake | 13a-1 |
| `12a` 3D menu scene | `M-7`, 7a-1 |

### Wave 2 (4)

| Task | Depends on |
|---|---|
| `7b` Basic HUD | 7a-2, `M-6` |
| `8b-2` Damage | 8b-1, 8a |
| `13a-3` Send/receive API | 13a-2 |
| `11` Settings | `M-8`, 7a-1 |

### Wave 3 (7)

| Task | Depends on |
|---|---|
| `7c-1` Radar and kill feed | 7b, `M-4` |
| `8b-3` Recoil and spread | 8b-2, 8a, 8b-1 |
| `8c` Reload | 8a, 8b-2 |
| `8e` Health, death and respawn | 8b-2, `M-4` |
| `9a` Grenade physics | `M-6` |
| `13a-4` Headless test | 13a-3 |
| `12b` Menu UI | 12a, 11, 7a-1, 7a-2 |

### Wave 4 (5)

| Task | Depends on |
|---|---|
| `8d` Inventory and weapon switching | 8a, 8c |
| `9b` Grenade effects | 9a, 8b-2, 8e |
| `10a` Round phases and timer | 8e, `M-4` |
| `13b-1` Session, slots and join/leave | 13a-2, `M-4` |
| `12c` Multiplayer menu | 12b, 13a-3 |

### Wave 5 (12)

| Task | Depends on |
|---|---|
| `7c-2` Timer and scoreboard | 7b, 10a |
| `10b` Economy and buying | 10a, 8d |
| `10c` C4 bomb | 10a, `M-4` |
| `13b-2` Input queue and application | 13a-3, 13b-1 |
| `13c-1` Client input | 13a-3 |
| `13d-1` Event protocol | 13a-3, 13b-1 |
| `16a` Bot navigation | `M-4`, 13b-1, 8e |
| `19-inferno-1` Geometry | `M-7`, `M-4` |
| `19-mirage-1` Geometry | `M-7`, `M-4` |
| `19-nuke-1` Geometry | `M-7`, `M-4` |
| `19-overpass-1` Geometry | `M-7`, `M-4` |
| `19-vertigo-1` Geometry | `M-7`, `M-4` |

### Wave 6 (11)

| Task | Depends on |
|---|---|
| `13b-3` Snapshots and `lastInputTick` | 13b-2 |
| `13c-2` Prediction | 13c-1, 13b-2, `M-6` |
| `13d-2` Host validation | 13d-1, 13b-2, 8c, 8d, 10c |
| `16b-1` Bot vision | 16a, 8b-1 |
| `17` Radio | 7b, 13d-1, `M-8` |
| `18` Local stats | 10a, 8e |
| `19-<map>-2` Zones (×5) | `19-<map>-1`, `M-4` |

### Wave 7 (8)

| Task | Depends on |
|---|---|
| `13c-3` Reconciliation | 13c-2, 13b-3 |
| `14a` Remote state | 13b-3, 8e |
| `16b-2` Bot shooting | 16b-1, 8b-2, 8d |
| `19-<map>-3` Waypoints (×5) | `19-<map>-2`, 16a |

### Wave 8 (4)

| Task | Depends on |
|---|---|
| `14b-1` Remote interpolation | 14a |
| `16b-3` Bot cover | 16b-1, 16a, 16b-2 |
| `13e-1` App network loop wiring (host and client) | 12c, 13b-1, 13b-2, 13b-3, 13c-1, 13c-2, 13c-3, 13d-1, 13d-2, 14a, 8c, 8d |
| `13e` LAN vertical slice, 2 players | 13c-3, 13d-2, 14a, 13e-1 |

### Wave 9 (4)

| Task | Depends on |
|---|---|
| `14b-2` MD2 models | 14b-1 |
| `15` Spectator | 13e, 10a, 8e |
| `13g` Basic reconnection | 13e, 13b-1 |
| `16c` Bot round behaviour | 16b-2, 16b-3, 10a, 10b, 10c |

### Wave 10 (1)

| Task | Depends on |
|---|---|
| `20` Final optimisation | All functional tasks and V-12 |

### Wave 11 (1)

| Task | Depends on |
|---|---|
| `REL-01` Portable packaging | 20, the 5 maps, 12c, `W7-1` |

---

## 3. Count

```text
Migration waves A–J (incl. VER-01, I-1, I-2, W7-1 and the 6 inserted tasks) ... 21
Wave 0:    3
Wave 1:    5
Wave 2:    4
Wave 3:    7
Wave 4:    5
Wave 5:   12
Wave 6:   11
Wave 7:    8
Wave 8:    4
Wave 9:    4
Wave 10:   1
Wave 11:   1
-------------------------------------------
Total:    86 executable tasks
```

Plus `8f` deferred to v1.1 (not in the waves) and 15 completed in the legacy C.
Total units: 102.

## 4. Critical path

The migration is a strict chain; then the network is the longest path and has three
branches that converge. Every arrow is a real dependency; tasks that only share a
phase are not chained.

```text
Migration:     VER-01 → M-0 → M-1 → M-2 → M-7 → M-8 → M-9
                              └→ M-3 → M-4 → M-5 → M-6 ┘     (then W7-1, M-10)

Network core:  13a-1 → 13a-2 → 13a-3 → 13b-1 → 13b-2

Reconciliation:
  13b-2 → 13b-3 → 13c-3
  13a-3 → 13c-1 → 13c-2 → 13c-3

Remotes:       13b-3 → 14a → 14b-1 → 14b-2

Closing:       13c-3 + 13d-2 + 14a → 13e-1 → 13e → 13g/15 → 20 → REL-01
```

`16c` also converges in wave 9, after `16b-3` (wave 8) and the economy
(`10a`–`10c`). Content tasks (weapons, HUD, maps, bots) can advance in parallel
without blocking the network, as long as they respect their dependencies.

## 5. Execution rules

1. Do not start a task if a dependency is not ✅.
2. Do not execute two tasks in the same session.
3. Do not reorder for convenience without updating this document and `02_TAREAS.md`.
4. If a task is blocked, it is marked 🟡/⛔ and another one **from the same or an
   earlier wave** with complete dependencies is chosen.
5. The map tasks (`19-*`) are five parallel branches; maps are not mixed in a
   single session.
6. `20` and `REL-01` do not start until the rest is stable and measured.
7. The migration waves are sequential unless the table says otherwise; the Rust
   port never "catches up" a feature of the C code that is not in the golden
   traces without a recorded reason.

## 6. First recommended task

`VER-01` — create the versioning system (`10_VERSIONES.md`): without it, builds and
reports cannot say which guide, code and build they refer to. Then `M-0` — sync with
`origin/main`, freeze the C baseline and record the golden traces; it fixes the
stale-checkout problem (finding F-28) and everything else depends on it. **Before `M-6`, the user must resolve PD-1**
(`SV_STEPSIZE` 18 vs 32); `M-0` records the question and does not decide it.

## 7. Closing a task, a phase and the project

### Closing a task

A task only becomes ✅ when the six points of section 15 of `00_PLANTILLA.md` are
met:

1. The scope of section 6 is implemented.
2. The criteria of section 10 were verified one by one.
3. The tests of section 11 were run and their result was recorded.
4. `02_TAREAS.md` and `03_CODIGO_MAP.md` are updated.
5. The report of section 14 is written.
6. The session stopped without starting another task.

### Closing a phase

Phases are thematic groupings; the real execution order is that of the waves. If
a task of a phase depends on another phase, the wave prevails.

A phase is closed when:

1. **All** its tasks are ✅ in `02_TAREAS.md`; none is left 🟡 or ⛔.
2. Each task has its "Result" with commit, CI run and tests.
3. The last CI run of the phase is green on Linux, Windows **and the Windows 7
   build job**.
4. `03_CODIGO_MAP.md`, `07_DECISIONES.md` and `08_HIPOTESIS_PRUEBAS.md` reflect the
   real state; there are no orphan findings without an assigned task.
5. The phase evidence that applies is met:
   - **Phase 0 (migration):** the parity gate `M-9` is ✅ (golden traces match,
     the Rust game runs the test room, H-13 measured), `W7-1` is ✅, and the C code
     is retired only if the user authorised `M-10`.
   - **Phase 2:** playable offline match with HUD, weapons, grenades, rounds,
     economy, C4, menus and settings; `12c` leaves the multiplayer menu ready for
     the Phase 3 validation.
   - **Phase 3:** `13e` validates 2 players on LAN, including the `12c` flow, and
     the applicable milestones V-01…V-13 are recorded in `08_HIPOTESIS_PRUEBAS.md`.
   - **Phase 4:** the five maps have geometry, zones and waypoints; bots and `20`
     meet V-12; the offline game can be completed on the five maps.
   - **Infrastructure:** the quality-gate jobs (`I-1`) are green and `I-2` leaves
     the local toolchain documented; `W7-1` records a real Windows 7 run.
   - **Release:** `REL-01` generates the portable ZIP and it is verified on
     Windows 10, **Windows 7** and Linux without an installer or administrator
     rights.

### Closing the v1 project

OpenStrike v1 is declared finished only when the nine criteria of `00_CONTEXTO.md`
§5 are met, `REL-01` is ✅ and there is no decision block or open dependency
(`PD-xx`). The closing is authorised by the user; an agent does not declare it on
its own initiative.
