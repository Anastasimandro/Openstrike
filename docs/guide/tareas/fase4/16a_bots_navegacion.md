# 16a — Bot navigation

## 1. Identification

- ID: `16a` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/16a_bots_navegacion.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Give the bots navigation over the waypoint graph with A*, `pmove`-style movement, simple teammate avoidance and target following, without recomputing the route every tick.

## 3. Context and initial state

- `M-4` leaves waypoints, `nearest` and `find_path`. There are no bots. `8e` leaves health/death; `13b-1` leaves the session.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\08_BOTS_ESPECTADOR_RADIO_STATS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\03_MAPA_ZONAS_WAYPOINTS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\waypoints.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\physics\pmove.rs`

## 5. Dependencies

- `M-4` ✅ (Rust port of the legacy `4d`).
- `13b-1` ✅.
- `8e` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `Bot` with id, team, state, target and route (fixed-size route buffer).
- A route by A* only when the target changes; the bot owns its `AStarWork`.
- Waypoint following with `wish_dir` and `physics::pmove::tick`.
- Recompute if blocked for more than N ticks.
- Simple avoidance between bots (lateral offset, bounded).
- Bots use the same physics as the player.
- No shooting or vision yet.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\mod.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\nav.rs` (new), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\bots_nav.rs`

## 8. Out of scope

- Vision (`16b-1`), shooting (`16b-2`), cover (`16b-3`).
- Round behaviour (`16c`).
- Learning or dynamic pathfinding.
- Own models (they use the placeholder of `14b-2`).

## 9. Implementation plan

1. Define the bot state and the route buffer.
2. Implement target-change detection, route request and waypoint following.
3. Implement unstuck and avoidance; test on the test room graph.

## 10. Acceptance criteria

- [ ] A bot follows a 3-waypoint route without getting stuck.
- [ ] A* is not recomputed every tick (call counter).
- [ ] The bot gets unstuck after N blocked ticks.
- [ ] Two bots do not overlap permanently.
- [ ] It uses `tick`, not a parallel physics.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test` Linux and Windows; Miri; no-alloc over 10,000 ticks with 10 bots.

## 12. Risks and findings

- A waypoint inside geometry causes stuck bots.
- Recomputing A* every tick is expensive; cache.
- Avoidance can push outside the map; limit the offset.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

