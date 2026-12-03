# 19-overpass-2 — Overpass zones

## 1. Identification

- ID: `19-overpass-2` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/19-overpass-2_zonas.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Define the logical zones of Overpass: CT/T spawns, sites A and B, buy zones and the radar bounds, verified against the geometry.

## 3. Context and initial state

- `19-overpass-1` leaves the geometry; `M-4` leaves the zone system. There are no zones for Overpass.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\03_MAPA_ZONAS_WAYPOINTS.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\zones.rs`
- `C:\Users\A\Proyectos\Openstrike\assets\maps\overpass.json`

## 5. Dependencies

- `19-overpass-1` ✅.
- `M-4` ✅ (Rust port of the legacy `4c`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- AABBs for the CT spawn and the T spawn, inside the floor and not overlapping.
- AABBs for bomb sites A and B, aligned with the geometry.
- CT/T buy zones.
- The map bounds for the radar.
- Validation: every spawn is on the floor; the sites are inside the map.
- Data in the map's JSON, never hard-coded.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\assets\maps\overpass.json`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\map_validation.rs`

## 8. Out of scope

- Waypoints (`19-overpass-3`).
- Changing the geometry except a minimal justified adjustment for a zone.
- Changing the engine's zone format.
- Economy or rules.

## 9. Implementation plan

1. Read the geometry and place the AABBs.
2. Extend the validation test with the zone rules (spawns on floor, sites inside the map, no wrong overlaps).

## 10. Acceptance criteria

- [ ] CT and T spawn in their zone and on the floor.
- [ ] A and B cover the playable area of the site.
- [ ] Buying works only in the zone and the phase.
- [ ] The radar fits the map.
- [ ] There are no wrongly overlapping zones.
- [ ] The map loads without errors.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` (zone validation); the 10 spawns per team are checked automatically.

## 12. Risks and findings

- A badly oriented AABB leaves the site half outside.
- Spawns should not see each other if the map avoids it.
- If the engine only supports AABBs, do not ask for complex volumes here.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/03_MAPA_ZONAS_WAYPOINTS.md`.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

