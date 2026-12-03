# M-4 — Map loader, zones and waypoints/A* in Rust

## 1. Identification

- ID: `M-4` · Phase 0 — Foundations and Rust migration · Status: ⬜ pending
- File: `tareas/fase0/M-4_mapa_zonas_waypoints.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Port the map system to the core crate: a safe loader based on `serde_json` with hard limits and validation, the zone queries, and the waypoint graph with an allocation-free A* whose work area is owned by the caller. Behaviour must equal the golden data recorded from the C code.

## 3. Context and initial state

- Legacy: `src/map/map.h`, `map_load.c` (hand-written parser), `map_zones.*`, `waypoints.*`.
- Limits: 65,536 vertices, 4,096 faces, 64-char names, 10+10 spawns, 256 waypoints, 8 connections. `MapVertex` is 32 bytes. **Winding is CCW seen from the inside.** Unknown JSON keys must be ignored. The JSON keys keep their Spanish names (`nombre`, `faces`, `spawns_ct`, …): they are the file format shared by all five maps.
- The C A* used a `static` work area (not re-entrant). The Rust version must not.
- A `Map` is ~2.3 MB: it must live in a `Box`, never on the stack.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\03_MAPA_ZONAS_WAYPOINTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\03_CODIGO_MAP.md`
- `C:\Users\A\Proyectos\Openstrike\legacy-c\src\map\`
- `C:\Users\A\Proyectos\Openstrike\assets\maps\sala_prueba.json`
- `C:\Users\A\Proyectos\Openstrike\golden\map_sala_prueba.json`
- `C:\Users\A\Proyectos\Openstrike\golden\astar.json`

## 5. Dependencies

- `M-3` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\mod.rs`: `Map`, `MapVertex` (`#[repr(C)]`, 32 bytes, compile-time `size_of` assert; plain data — the app uploads it to the VBO), `MapFace`, spawn/zone types, constants for every limit.
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\load.rs`: `Map::from_json_bytes(&[u8]) -> Result<Box<Map>, MapError>` and `Map::load(path)`; `serde` with `#[serde(rename = "…")]`, `#[serde(default)]`, no `deny_unknown_fields`; UTF-8 BOM tolerated; default light white when a vertex has no `light`.
- Validation after parsing: every limit (exceeding is `Err`, never truncation); `vertex_count` multiple of 3; face ranges inside the vertex array; finite coordinates; waypoint connections to existing nodes; **symmetric** connections (asymmetric edges are reported by `Map::validate()` and by the validation test).
- Map bounds (min/max) computed at load and stored in the `Map`.
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\zones.rs`: inclusive AABB tests, `contains`, `is_bomb_site_a/b`, `can_buy_ct/t`, `spawn_ct/t` (zero vector when out of range).
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\waypoints.rs`: `Graph`, `nearest` (O(n) on squared distance), `find_path(&self, work: &mut AStarWork, from, to, out: &mut [u16]) -> usize`; `AStarWork` is a fixed-size struct created by the caller.
- Golden parity tests (counts, bounds, spawns, zones, the 9×9 A* paths); `map_validation` test over every `assets/maps/*.json`.
- Fuzz target `fuzz/fuzz_targets/fuzz_map_load.rs` + a seed corpus (the test room and truncated/garbled variants).
- `no_alloc` test extended with `zones` queries and `find_path`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\**`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\lib.rs`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\tests\**`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\Cargo.toml` (adds `serde`, `serde_json`), `C:\Users\A\Proyectos\Openstrike\Cargo.lock`
- `C:\Users\A\Proyectos\Openstrike\fuzz\**` (new, outside the workspace)
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml` (adds `fuzz-smoke`)

## 8. Out of scope

- Rendering the map (`M-7`) and collision (`M-5`).
- Changing the JSON format or any map asset.
- New zone or waypoint features.

## 9. Implementation plan

1. Read `map.h`, `map_load.c` and `sala_prueba.json` to extract the exact schema.
2. Define the types and the serde mapping; load the test room; compare to `golden/map_sala_prueba.json`.
3. Port zones and waypoints; compare to `golden/astar.json`.
4. Add the validation, the limits tests (oversized map, bad winding count, NaN, asymmetric edge) and the fuzz target.
5. Add `fuzz-smoke` (60 s per target on PRs; longer on schedule in `fuzz.yml`).

## 10. Acceptance criteria

- [ ] The test room loads and matches the golden file exactly (counts, bounds, zones, spawns).
- [ ] All 81 ordered waypoint pairs return the golden paths (same length and same nodes; ties resolved as in the C version).
- [ ] Every limit and malformed input is an `Err`, never a panic or a truncation (unit tests for each, plus the fuzz target running 60 s without a crash).
- [ ] `find_path` and the zone queries allocate nothing (`no_alloc` test).
- [ ] `Map` is heap-allocated by construction and its size is asserted in a test.
- [ ] Unknown keys in the JSON are ignored (test).
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- `cargo test -p openstrike-core` on Linux and Windows CI; Miri on the pure functions; `fuzz-smoke` job.

## 12. Risks and findings

- Serde's float parsing can differ from the C parser in the last digits; compare with a tolerance of `1e-6` on coordinates and exactly on counts.
- The C loader skipped extra items silently; the Rust loader rejects them — a map that "worked" in C may now fail; report such a map, do not relax the limit.
- A* tie-breaking must be reproduced exactly or the golden paths differ.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `03_CODIGO_MAP.md`: Part B rows for `map/*` and the new fuzz directory.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start `M-5` or `M-7`.

