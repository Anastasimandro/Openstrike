# 19-overpass-3 — Overpass waypoints

## 1. Identification

- ID: `19-overpass-3` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/19-overpass-3_waypoints.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Place the waypoint graph of Overpass, connect it correctly and validate that bots can walk from spawn to A, from spawn to B and rotate between sites.

## 3. Context and initial state

- `19-overpass-2` leaves the zones; `M-4` leaves waypoints and A*; `16a` leaves bot navigation. There are no waypoints for Overpass.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\03_MAPA_ZONAS_WAYPOINTS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\waypoints.rs`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\bots\nav.rs`
- `C:\Users\A\Proyectos\Openstrike\assets\maps\overpass.json`

## 5. Dependencies

- `19-overpass-2` ✅.
- `16a` ✅.
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Nodes on every playable route, with enough separation (at most 256 nodes and 8 connections each).
- Edges only if the stretch is walkable (no impossible jumps); **every connection listed in both directions**.
- Connection of the CT/T spawns, A, B, mid and the rotations.
- Cover nodes near the sites.
- Validation: no node inside geometry.
- Bots walk spawn→A and spawn→B without getting stuck.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\assets\maps\overpass.json`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\map_validation.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\bots_map_walk.rs`

## 8. Out of scope

- Changing the geometry or the zones.
- Modifying A* or the navigation.
- Advanced tactical waypoints per role.
- Final optimisation.

## 9. Implementation plan

1. Place the nodes along the routes; add ramp nodes at base and top.
2. Add edges and check symmetry with the validator.
3. Run the headless bot walk-through for every route.

## 10. Acceptance criteria

- [ ] All the main routes are connected.
- [ ] No node is inside a wall or under the floor (automatic test).
- [ ] A bot goes from the CT spawn to A and to B without getting stuck (headless test).
- [ ] A bot rotates from A to B.
- [ ] A* finds a route between any pair of zones.
- [ ] The map loads without errors.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` (graph validation); the headless bot walk-through on this map.

## 12. Risks and findings

- Edges that cross geometry produce stuck bots.
- Too many nodes make A* expensive; keep a reasonable number.
- Ramps need nodes at the base and at the top.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/03_MAPA_ZONAS_WAYPOINTS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

