# 19-overpass-1 — Overpass geometry

## 1. Identification

- ID: `19-overpass-1` · Phase 4 · Status: ⬜ pending
- File: `tareas/fase4/19-overpass-1_geometria.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Build the playable geometry of Overpass in the game's JSON format: a canal, a bridge, a park and bomb sites A/B, with full collision and a European urban look, without exceeding the GeForce 310M budget.

## 3. Context and initial state

- `M-7` leaves real textures; `M-4` leaves the JSON loader and its validation. Only the test room exists. The format supports faces, materials and zones.
- Every step must be climbable under **either** value of `SV_STEPSIZE` (PD-1): design steps of at most 18 u (the value of `06`) so the map works whichever the user chooses.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\03_MAPA_ZONAS_WAYPOINTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\01_RENDER_Y_RECURSOS.md`
- `C:\Users\A\Proyectos\Openstrike\assets\maps\sala_prueba.json`

## 5. Dependencies

- `M-7` ✅ (Rust port of the legacy `2b`).
- `M-4` ✅ (Rust port of the legacy `4a`).
- Global gate: `M-9` ✅ (Rust parity gate) before starting.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- A layout with two sites (A and B), CT/T spawns and the main routes.
- Closed geometry: no holes through which to fall out of the map.
- Collision consistent with `pmove` (walls, ramps, step-up ≤ 18 u).
- Materials of Overpass (concrete, brick, grass and metal), all within the 64-material limit and the 512×512 texture limit.
- Lighting compatible with the current shader.
- A documented vertex/face budget (limits: 65,536 vertices, 4,096 faces).
- No logical zones yet (they go in `19-overpass-2`).

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\assets\maps\overpass.json`, `C:\Users\A\Proyectos\Openstrike\assets\textures\**` (new textures, own or CC0/CC-BY, credited), `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\map_validation.rs` (adds the map to the validation list)

## 8. Out of scope

- Zones and waypoints (`19-overpass-2`/`-3`).
- Decorative details that do not affect gameplay; 3D models or props.
- Extending the JSON format here: if a shape is not supported, note it.
- Final optimisation (`20`).

## 9. Implementation plan

1. Sketch the layout with the two sites and the main routes; fix the face budget.
2. Write the geometry with CCW winding seen from the inside; add the materials.
3. Run the map validation test and the physics walk-through test (a scripted player walks the routes).

## 10. Acceptance criteria

- [ ] The map loads without JSON errors and passes `map_validation`.
- [ ] A and B exist and are reachable from both spawns.
- [ ] There are no holes in the floor or passable walls (a scripted-player test walks the routes and probes the walls).
- [ ] Steps of up to 18 u work where planned.
- [ ] The face budget is documented.
- [ ] Reasonable FPS on modern hardware (`gl-smoke` renders it).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` (validation); `gl-smoke` renders the map; manual walk-through.

## 12. Risks and findings

- Without swimming, the water must be solid floor or a boundary: decide and document. Canal edges can trap the player. Watch the face count of the bridge.
- If the JSON does not support a shape, do not extend the format here: note it.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `sistemas/03_MAPA_ZONAS_WAYPOINTS.md`: record the face budget of the map.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start another task.

