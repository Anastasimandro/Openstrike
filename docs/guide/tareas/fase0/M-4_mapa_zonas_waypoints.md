# M-4 — Map loader, zones and waypoints/A* in Rust

## 1. Identification

- ID: `M-4` · Phase 0 — Foundations and Rust migration · Status: ✅ completed (2026-12-04, repo `0.0.6`)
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

- [x] The test room loads and matches the golden file exactly (counts, bounds, zones, spawns).
- [x] All 81 ordered waypoint pairs return the golden paths (same length and same nodes; ties resolved as in the C version).
- [x] Every limit and malformed input is an `Err`, never a panic or a truncation (unit tests for each, plus the fuzz target running 60 s without a crash).
- [x] `find_path` and the zone queries allocate nothing (`no_alloc` test).
- [x] `Map` is heap-allocated by construction and its size is asserted in a test.
- [x] Unknown keys in the JSON are ignored (test).
- [x] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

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

## 16. Result

- **Status:** ✅ completed — 2026-12-04, repo `VERSION 0.0.6`, guide `3.1.0`.
- **Commits:** `ce329dd` (module, tests, fixtures, fuzz, CI job), `3642883` (repeat-key tolerance + loader split), `063248f` (clippy/Miri scope), `b958741` (last lint).
- **CI:** run `47316961497` — every job green: Version check, Generate lockfile, Format (fmt), Lint (clippy), Tests (Linux), Tests (Windows), Miri (UB check), Deny (licenses), Fuzz smoke (map loader), Windows 7 Build, Wine Smoke Test, Legacy C Build, Summary.
- **Build:** `BUILD: C:/Users/A/Proyectos/openstrike-juego/v0.0.6_2026-12-04_run-47316961497` (`openstrike.exe`, sha256 `361987df13bf1da303d663a2f370a228cc5ccf108e17be751b753e01379b6fc3`).
- **Files:** `crates/openstrike-core/src/map/{mod,load,zones,waypoints}.rs` (new), `src/lib.rs` (`pub mod map`), `crates/openstrike-core/Cargo.toml` (`serde`, `serde_json`), `Cargo.lock`, `crates/openstrike-core/tests/{map_golden,map_validation}.rs` (new), `tests/no_alloc.rs` (extended), `tests/data/{map_golden,astar_golden}.json` (new), `fuzz/{Cargo.toml,.gitignore,fuzz_targets/fuzz_map_load.rs,corpus/fuzz_map_load/*}` (new crate, outside the workspace), `.github/workflows/ci.yml` (`fuzz-smoke` job), `VERSION`, `CHANGELOG.md`.
- **Tests:** 50 test cases, all green on Linux and Windows — 29 unit tests (`map/*` zones, waypoints, graph limits and loader tests included), `map_golden` 11, `map_validation` 3, `no_alloc` 4, `math_parity` 2, `determinism` 1. Miri green over the whole suite except one fixture (see findings). `fuzz-smoke` ran 60 s over 5 seed inputs without a crash.
- **Criteria:** test room loads and matches the golden values (114 vertices, 19 faces, bounds `[-256,0,-256]..[256,192,256]`, 5+5 spawns at `z = ∓180`, all four zones); 81/81 ordered A* pairs match; every limit and malformed input is `Err` (oversized vertices/faces/spawns/waypoints/connections, empty face, non-triangulated face, face range out of bounds, NaN/∞ coordinates, out-of-range connection, asymmetric connection reported by `validate()`); `find_path` and the zone queries allocate nothing; `Map` is heap-allocated and its size is asserted; unknown keys are ignored; `fmt`/`clippy -D warnings` clean; no `unsafe`.

### Findings and decisions

1. **The test room repeats a JSON key.** `assets/maps/sala_prueba.json` declares `light` twice inside one face (line 220); serde's derived `Deserialize` refused it (`duplicate field`). A hand-written `Deserialize for RawFace` now keeps the **first** value and ignores the rest, which is what the C prescan did. Duplicate keys outside faces remain a serde error. The alternative — editing the asset — was rejected because the map format is shared and out of scope.
2. **The golden traces had to be derived, not copied.** `golden/` is gitignored and the `golden-check` CI job uploads no artifact, so `M-4` derived `tests/data/{map_golden,astar_golden}.json` with a float32-faithful reimplementation (`Math.fround`) of `legacy-c/tests/golden_dump.c` (`dump_map`, `dump_astar`) and `waypoints.c`. **Recommendation:** make `golden-check` upload the traces so `M-5`/`M-6` compare against the C output itself instead of a reimplementation.
3. **The test room exercises no A* intermediate nodes.** All 81 ordered pairs are direct (`[a,b]`) or self (`[a]`), so no cost tie is broken by the golden data. A map with chained nodes is needed to pin the tie-breaking rule (`M-5`/`16a`).
4. **Stack safety.** The tables live in `Box<[MapVertex; 65_536]>` / `Box<[MapFace; 4_096]>` built with `vec![…].into_boxed_slice()` + `Box<[T; N]>::try_from`, so no 2.3 MB temporary ever sits on the stack; the `Map` handle is a few KB and carries the 8 KB inline waypoint graph.
5. **Miri scope.** The 65k-vertex limit fixture is `#[cfg(not(miri))]`: it takes tens of minutes under the interpreter and was making the job time out in practice. Linux and Windows run it; the rest of the suite (including `no_alloc` and both golden tests) runs under Miri (≈ 5 min).
6. **Stricter than C on purpose.** The C loader skipped extra items silently; the Rust loader returns `Err` for every limit violation. None of the shipped assets trips it, but a map that relied on silent skipping would now fail.

