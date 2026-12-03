# 03_MAPA_ZONAS_WAYPOINTS — Map format, zones and navigation

> System 4. Real code: `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\map\` (Rust, port in `M-4`); legacy:
> `src/map/`. Limits and map values in `03_CODIGO_MAP.md`; gameplay values in `06`.

---

## 1. JSON format

A map is a JSON file with:

- `nombre`, `version`;
- `faces` with vertices, UV and light;
- `spawns_ct`, `spawns_t`;
- `bomb_site_a`, `bomb_site_b`;
- `buy_zone_ct`, `buy_zone_t`;
- `waypoints`.

The JSON keys keep their original (Spanish) names: they are the **file format**,
shared by all five maps and by the legacy loader, and renaming them would
invalidate existing maps. Rust fields use English names with
`#[serde(rename = "...")]`.

The Rust loader uses `serde_json` (the C loader had a hand-written parser).
**Unknown keys are ignored** (never `deny_unknown_fields`) to allow evolution.

## 2. Hard limits

| Element | Limit |
|---|---|
| Vertices | 65,536 |
| Faces | 4,096 |
| Texture name | 64 characters |
| Map name | 64 characters |
| CT spawns | 10 |
| T spawns | 10 |
| Waypoints | 256 |
| Connections per waypoint | 8 |

Exceeding a limit must produce a clear error (`Err`), never silent truncation or
memory corruption. (The C parser logged and dropped extra items; the Rust loader
rejects the map so a content mistake is visible.) The loader also rejects:
`vertex_count` not a multiple of 3, a face range outside the vertex array, NaN/Inf
coordinates, waypoint connections to a non-existent node.

## 3. Geometry

- `MapVertex`: position 3f, UV 2f, light 3f; exactly 32 B.
- CCW winding seen from the inside.
- Each face has a material (`texture`, ≤ 64 chars) and a vertex count that is a
  multiple of 3.
- The floor must have a +Y normal; an inverted face makes the player fall.
- The whole map lives in a `Box<Map>` allocated once at load, never on the stack.
- **Map bounds** (min/max over all vertices) are computed at load and used by the
  broadphase (`M-5`) and the radar (`7c-1`).

## 4. Zones

- AABBs, inclusive on the borders.
- `contains`, `is_bomb_site_a/b`, `can_buy_ct/t`, `spawn_ct/t`.
- Zones are validated at load: if missing, the map must still load with warnings
  and the functions must be safe.
- Buying only inside the zone and during the buy phase.

## 5. Waypoints

- Manual, symmetric graph: a connection must be listed in both directions (the
  loader **checks symmetry** and reports asymmetric edges as an error in the map
  validation test).
- `nearest` is O(n) on squared distance.
- `find_path` is A*; its work area is owned by the caller (no `static`), so it is
  re-entrant.
- Call A* only when the target changes, never every tick.
- If there is no path, the bot needs a fallback behaviour (it must not stay stuck
  forever).

## 6. The five maps

| Map | Theme | Particularities |
|---|---|---|
| Inferno | Mediterranean village | Narrow corridors, balconies, smoke matters |
| Mirage | Desert city | Medium corridors, windows, palace |
| Nuke | Nuclear plant | Verticality, ramps, two bomb sites |
| Overpass | Urban bridge | Water, walkways, long lines |
| Vertigo | Skyscraper | Height, edges, outdoor corridors |

Each map is built in three tasks:

1. `19-<map>-1` — geometry and materials.
2. `19-<map>-2` — spawns, bomb sites and buy zones.
3. `19-<map>-3` — waypoints and navigation validation.

Valve layouts are not invented or copied: own design references are used,
respecting style and readability, without copying protected geometry.

## 7. Validating a map

The validation is an **automated test** (`map_validation` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`) that
runs over every `assets/maps/*.json` in CI, plus the manual checks:

- Loads without errors and without missing mandatory keys.
- 10 spawns per team inside the geometry and on floor.
- Bomb sites A/B reachable and the buy zones usable.
- Waypoints connected and symmetric; A* finds paths between spawns and sites.
- The player does not pass through walls or fall out of the map.
- The map shows with coherent textures and light.
- Performance within the budget on the 310M.

## 8. Tools

There is no map editor in v1. Maps are written as JSON and validated with the
loader and the physics tests. A visual editor is a future improvement.

## 9. Related documents

- `03_CODIGO_MAP.md` — map, zones and waypoints sections.
- `../tareas/fase0/M-4_mapa_zonas_waypoints.md` — Rust port.
- the `19-<map>-1/2/3` task files of `tareas/fase4/` — one task per map and phase.
- `../tareas/fase4/16a_bots_navegacion.md` — graph consumption.
