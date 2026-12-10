# 00_INDICE — OpenStrike master guide

> Navigation point of the consolidated documentation (version 3: English, Rust
> migration, audit corrections). The canonical guide lives in `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC`
> (`PLAN_MAESTRO_ECC/`); the previous Spanish/C guide is kept as legacy next to it.
> The three folders (guide, code, builds) are written with their real Windows paths
> in every file; the table is in `AGENTS.md` §9 and the versioning rules in
> `10_VERSIONES.md`.

---

## 1. Reading by role

### Agent that is going to implement a task

1. `AGENTS.md`
2. `01_FLUJO_AGENTE.md`
3. `02_TAREAS.md` (locate the assigned ID)
4. `tareas/<phase>/<ID>.md` (only that task)
5. The references of section 4 of the task
6. The real code of the repo that the task modifies

### Agent that reviews or audits

1. `00_CONTEXTO.md`
2. `07_DECISIONES.md`
3. `03_CODIGO_MAP.md`
4. `sistemas/` and `multiplayer/` of the reviewed area
5. The task file and its "Result" section

### User who wants to know the status

1. `02_TAREAS.md`
2. `tareas/00_ORDEN_IMPLEMENTACION.md`
3. `07_DECISIONES.md` §2 (open decisions PD-xx)
4. `08_HIPOTESIS_PRUEBAS.md`

---

## 2. General documentation

| File | Function |
|---|---|
| `AGENTS.md` | Entry point, hard rules and protocol |
| `00_INDICE.md` | This index |
| `00_CONTEXTO.md` | Identity, invariants, scope and non-goals |
| `01_FLUJO_AGENTE.md` | Session cycle, permissions, CI and reports |
| `02_TAREAS.md` | Board and backlog index |
| `03_CODIGO_MAP.md` | Verified map of the repository (legacy C + Rust target) |
| `04_REFERENCIA_C99.md` | **Rust rules**: memory, `unsafe`, determinism, serialization (name kept) |
| `05_REFERENCIA_LIBS.md` | Toolchain, crates, SDL2, OpenGL 2.1, SDL2_mixer, ENet, CI pins |
| `06_REFERENCIA_GAME.md` | Protected gameplay values and base format |
| `07_DECISIONES.md` | Decisions, open decisions, hypotheses, future work |
| `08_HIPOTESIS_PRUEBAS.md` | Hypotheses, metrics and measurement protocol |
| `09_GLOSARIO.md` | Shared vocabulary and legacy-name map |
| `10_VERSIONES.md` | Versioning of guide, repo and builds; bump rules; versioned build download |
| `11_GUIA_EJECUTOR.md` | One-page playbook for the agent that runs a task: reading plan, work loop, stop table, evidence rule, report |
| `12_TRAMPAS_CONOCIDAS.md` | Real mistakes of finished tasks and the rule each one left (read §0 every session) |
| `VERSION`, `CHANGELOG.md` | Guide version and history |
| `PROMPT.md` | Start, query and recovery prompts |
| `MIGRACION.md` | What was kept, changed and removed, and why (v2 → v3) |
| `RECONCILIACION.md` | Inventory and correspondence of sheets/tasks |

---

## 3. Game systems

| File | Systems |
|---|---|
| `sistemas/00_INDICE_SISTEMAS.md` | Index and dependency map |
| `sistemas/01_RENDER_Y_RECURSOS.md` | Render, shaders, textures, VBO, assets |
| `sistemas/02_FISICA_Y_COLISIONES.md` | pmove, collisions, ramps, step-up, crouching |
| `sistemas/03_MAPA_ZONAS_WAYPOINTS.md` | Map format, zones, waypoints |
| `sistemas/04_AUDIO.md` | SDL2_mixer, channels, positional sound |
| `sistemas/05_ARMAS_GRANADAS.md` | Arsenal (31 firearms + knife), damage, recoil, reload, grenades |
| `sistemas/06_RONDAS_ECONOMIA_C4.md` | Phases, economy, buying, C4, victory |
| `sistemas/07_HUD_MENUS_AJUSTES.md` | HUD, radar, kill feed, menus, settings |
| `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md` | Bots, spectator, radio, statistics |
| `sistemas/09_DISTRIBUCION_RENDIMIENTO.md` | Portable ZIP, CI, performance and measurement |

---

## 4. Multiplayer

| File | Function |
|---|---|
| `multiplayer/00_INDICE_MULTIPLAYER.md` | Index and reading order |
| `multiplayer/01_ARQUITECTURA.md` | Roles, authoritative host, loop, states |
| `multiplayer/02_TRANSPORTE_ENET.md` | ENet 1.3.18 (`rusty_enet`), peers, channels, packets |
| `multiplayer/03_INPUT_Y_EVENTOS.md` | Continuous input, actions, dedup, late events |
| `multiplayer/04_SNAPSHOTS_PREDICCION.md` | Snapshots, header, prediction, reconciliation |
| `multiplayer/05_CONEXION_NAT_RECONEXION.md` | LAN, Radmin, Internet, authentication, reconnection |
| `multiplayer/06_PRUEBAS_Y_RENDIMIENTO.md` | Milestones V-01…V-13, metrics and limits |

---

## 5. Tasks

| File | Function |
|---|---|
| `tareas/00_PLANTILLA.md` | Mandatory 15-section template |
| `tareas/00_ORDEN_IMPLEMENTACION.md` | Order, dependencies and waves |
| `tareas/HISTORICO_1-5.md` | History of systems 1–5 and bhop (legacy C) |
| `tareas/fase0/` | **Rust migration** (`M-0` … `M-10`) |
| `tareas/fase2/` | Base, audio, HUD, weapons, grenades, rounds, settings, menu |
| `tareas/fase3/` | Multiplayer, remote players, spectator |
| `tareas/fase4/` | Bots, radio, stats, maps, optimisation |
| `tareas/infra/` | Rust quality gates, local toolchain, Windows 7 verification |
| `tareas/release/` | Portable packaging and licences |

Every executable task has **its own file**. `02_TAREAS.md` only indexes and shows
the status.

---

## 6. Single normative sources

| Topic | Source | Rule |
|---|---|---|
| Identity and invariants | `00_CONTEXTO.md` | Not reinterpreted |
| Session protocol | `AGENTS.md` + `01_FLUJO_AGENTE.md` | One task per session |
| Backlog status | `02_TAREAS.md` | Single board |
| Real code | `03_CODIGO_MAP.md` | The code always wins |
| Rust and memory | `04_REFERENCIA_C99.md` | Mandatory conventions |
| Libraries and toolchain | `05_REFERENCIA_LIBS.md` | Versions and API (`Cargo.lock` wins) |
| Gameplay and base format | `06_REFERENCIA_GAME.md` | Protected; do not edit |
| Decisions | `07_DECISIONES.md` | D-xx with status; PD-xx open |
| Hypotheses | `08_HIPOTESIS_PRUEBAS.md` | H-xx; they are not measurements |
| System behaviour | the files of `sistemas/` | Functional reference |
| Network behaviour | the files of `multiplayer/` | A single specification |
| Executable instructions | the files of `tareas/` | One task per file |

If a document summarises a figure, it must link to its source. If there is a
discrepancy, the normative source wins; the summarised figure is corrected.

---

## 7. Board states

| State | Meaning |
|---|---|
| ✅ | Completed and verified |
| 🔜 | Next recommended task |
| ⬜ | Pending, dependencies not complete yet |
| 🟡 | In progress or partially blocked |
| ⛔ | Blocked by a user decision |
| 🚫 | Cancelled or absorbed by another task |
| ⏸ | Deferred to v1.1 (not executable in v1) |

Completed tasks are kept in `tareas/HISTORICO_1-5.md` and in the status table. IDs
are never deleted.

---

## 8. Guide integrity

- `06_REFERENCIA_GAME.md` is the English translation of the original with its one
  authorised correction (26 → 31, D-15) and **no value changed**; hashes in
  `MIGRACION.md`.
- No duplicate IDs: every executable task has one file and one row.
- Every executable task contains the 15 sections of the template.
- All relative links point to existing files (checked by a script, results in
  `MIGRACION.md`).
- Network figures have a single source and an explicit composition.
- Paths are written in full (no placeholders); each of the three folders has a `VERSION` file (`10_VERSIONES.md`).
- Files are UTF-8 without BOM, LF line endings (checked; the previous version had a
  BOM and corrupted characters in `01_FLUJO_AGENTE.md`).

---

## 9. Recommended first reading

For a new person:

1. `00_CONTEXTO.md`
2. `02_TAREAS.md`
3. `03_CODIGO_MAP.md`
4. `07_DECISIONES.md` (§1 D-32…D-44 and §2)
5. `multiplayer/01_ARQUITECTURA.md`
6. `tareas/00_ORDEN_IMPLEMENTACION.md`

For an agent that starts implementing:

1. `AGENTS.md`
2. `01_FLUJO_AGENTE.md`
3. `02_TAREAS.md`
4. The assigned task.
