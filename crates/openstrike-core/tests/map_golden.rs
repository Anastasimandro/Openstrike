// Copyright (c) 2026 OpenStrike Project
// map_golden.rs is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Golden parity of the map system with the C baseline (task `M-4`).
//!
//! The C trace is `golden/map_sala_prueba.json` and `golden/astar.json`,
//! produced by `legacy-c/tests/golden_dump.c`. The repository `.gitignore`
//! excludes every `golden/` directory, so the distilled traces are committed
//! as `tests/data/map_golden.json` and `tests/data/astar_golden.json` and
//! embedded with `include_str!` (no file I/O, so these tests also run under
//! Miri).
//!
//! Coordinates are compared with the `1e-6` tolerance of the task; counts,
//! indices and path nodes are compared exactly. The map is embedded, so the
//! tests do not depend on the working directory.

use openstrike_core::map::waypoints::{AStarWork, WP_MAX_NODES};
use openstrike_core::map::{Map, MapError, MapFace, MapVertex, MAP_MAX_FACES, MAP_MAX_VERTICES};
use openstrike_core::math::Vec3;
use serde_json::Value;

/// The test room, embedded at compile time.
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

/// Loader trace of the C baseline.
const MAP_GOLDEN: &str = include_str!("data/map_golden.json");

/// A* trace of the C baseline (81 ordered pairs).
const ASTAR_GOLDEN: &str = include_str!("data/astar_golden.json");

/// Tolerance on coordinates required by the task.
const TOLERANCE: f32 = 1e-6;

fn load() -> Box<Map> {
    Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load")
}

fn golden(text: &str) -> Value {
    serde_json::from_str(text).expect("the golden trace must be valid JSON")
}

fn as_f32(value: &Value) -> f32 {
    value.as_f64().expect("golden value must be a number") as f32
}

fn assert_vector(actual: Vec3, expected: &Value, context: &str) {
    let values = expected.as_array().expect("golden vector must be an array");
    assert_eq!(values.len(), 3, "{context}: a vector has 3 components");
    let components = [actual.x, actual.y, actual.z];
    for (index, component) in components.iter().enumerate() {
        let want = as_f32(&values[index]);
        assert!(
            (component - want).abs() <= TOLERANCE,
            "{context}[{index}]: expected {want}, got {component}"
        );
    }
}

#[test]
fn map_counts_bounds_and_faces_match_the_c_trace() {
    let map = load();
    let expected = golden(MAP_GOLDEN);

    assert_eq!(
        map.name.as_str(),
        expected["nombre"].as_str().expect("name")
    );
    assert_eq!(
        map.version,
        i32::try_from(expected["version"].as_i64().expect("version")).expect("version fits")
    );
    assert_eq!(
        usize::try_from(map.vertex_count).expect("count fits"),
        usize::try_from(expected["vertex_count"].as_u64().expect("vertex_count"))
            .expect("count fits")
    );
    assert_eq!(
        usize::try_from(map.face_count).expect("count fits"),
        usize::try_from(expected["face_count"].as_u64().expect("face_count")).expect("count fits")
    );
    assert_eq!(
        map.vertices().len(),
        usize::try_from(map.vertex_count).expect("count fits")
    );
    assert_eq!(
        map.faces().len(),
        usize::try_from(map.face_count).expect("count fits")
    );

    assert_vector(map.bounds_min, &expected["bounds_min"], "bounds_min");
    assert_vector(map.bounds_max, &expected["bounds_max"], "bounds_max");

    // The room names the nine PNGs of `assets/textures/` (closed by `M-7`,
    // finding F-29; the C baseline used one "checker" material for every face)
    // and every face stays triangulated. The geometry is untouched, so the
    // rest of the C trace still holds.
    let expected_textures = [
        "floor",
        "ceiling",
        "wall_north",
        "wall_south",
        "wall_east",
        "wall_west",
        "box_top",
        "box_side",
        "box_side",
        "box_side",
        "box_side",
        "box_side",
        "box_top",
        "box_side",
        "box_side",
        "box_side",
        "box_side",
        "box_side",
        "ramp",
    ];
    assert_eq!(map.face_count, 19);
    for (face, expected) in map.faces().iter().zip(expected_textures) {
        assert_eq!(face.texture.as_str(), expected);
        assert_eq!(face.vertex_count % 3, 0);
    }
}

#[test]
fn spawns_and_zones_match_the_c_trace() {
    let map = load();
    let expected = golden(MAP_GOLDEN);

    let ct = expected["spawns_ct"].as_array().expect("spawns_ct");
    let t = expected["spawns_t"].as_array().expect("spawns_t");
    assert_eq!(usize::from(map.spawn_ct_count), ct.len());
    assert_eq!(usize::from(map.spawn_t_count), t.len());
    for (index, spawn) in ct.iter().enumerate() {
        assert_vector(map.spawn_ct(index), spawn, "spawn_ct");
    }
    for (index, spawn) in t.iter().enumerate() {
        assert_vector(map.spawn_t(index), spawn, "spawn_t");
    }
    // Out of range gives the zero vector, like `zone_spawn_ct/t`.
    assert_eq!(map.spawn_ct(ct.len()), Vec3::ZERO);
    assert_eq!(map.spawn_t(t.len() + 5), Vec3::ZERO);

    for (zone, key) in [
        (map.bomb_site_a, "bomb_site_a"),
        (map.bomb_site_b, "bomb_site_b"),
        (map.buy_zone_ct, "buy_zone_ct"),
        (map.buy_zone_t, "buy_zone_t"),
    ] {
        let zone = zone.unwrap_or_else(|| panic!("{key} must be defined in the test room"));
        assert_vector(zone.mins, &expected[key]["mins"], key);
        assert_vector(zone.maxs, &expected[key]["maxs"], key);
    }

    // Inclusive borders and the zone queries of the C trace.
    assert!(map.is_bomb_site_a(Vec3::new(100.0, 0.0, -200.0)));
    assert!(map.is_bomb_site_a(Vec3::new(64.0, 0.0, -256.0)));
    assert!(!map.is_bomb_site_a(Vec3::new(63.5, 0.0, -200.0)));
    assert!(map.is_bomb_site_b(Vec3::new(-200.0, 0.0, 200.0)));
    assert!(!map.is_bomb_site_b(Vec3::new(0.0, 0.0, 0.0)));
    assert!(map.can_buy_ct(Vec3::new(0.0, 0.0, -180.0)));
    assert!(!map.can_buy_ct(Vec3::new(0.0, 0.0, 0.0)));
    assert!(map.can_buy_t(Vec3::new(0.0, 0.0, 180.0)));
    assert!(!map.can_buy_t(Vec3::new(0.0, 0.0, 0.0)));
}

#[test]
fn waypoint_graph_matches_the_c_trace() {
    let map = load();
    let expected = golden(MAP_GOLDEN);
    let nodes = expected["waypoints"].as_array().expect("waypoints");

    assert_eq!(usize::from(map.waypoints.count()), nodes.len());
    for (index, node) in nodes.iter().enumerate() {
        let actual = map
            .waypoints
            .node(u16::try_from(index).expect("index fits"))
            .expect("the node must exist");
        assert_vector(actual.pos, &node["pos"], "waypoint pos");
        let connections: Vec<u16> = node["conn"]
            .as_array()
            .expect("conn")
            .iter()
            .map(|value| u16::try_from(value.as_u64().expect("index")).expect("index fits"))
            .collect();
        assert_eq!(
            actual.connections(),
            connections.as_slice(),
            "waypoint {index}"
        );
    }

    // Nearest node: O(n) on squared distance, lowest index on a tie.
    assert_eq!(
        map.waypoints.nearest(Vec3::new(-170.0, 36.0, -170.0)),
        Some(0)
    );
    assert_eq!(map.waypoints.nearest(Vec3::new(0.0, 36.0, 0.0)), Some(4));
    assert_eq!(
        map.waypoints.nearest(Vec3::new(170.0, 36.0, 170.0)),
        Some(8)
    );
}

#[test]
fn all_waypoint_pairs_return_the_golden_paths() {
    let map = load();
    let expected = golden(ASTAR_GOLDEN);
    let paths = expected["paths"].as_array().expect("paths");

    assert_eq!(paths.len(), 81, "9 waypoints give 81 ordered pairs");
    let mut work = AStarWork::new();
    let mut path = [0_u16; WP_MAX_NODES];

    for entry in paths {
        let from = u16::try_from(entry["from"].as_u64().expect("from")).expect("index fits");
        let to = u16::try_from(entry["to"].as_u64().expect("to")).expect("index fits");
        let want: Vec<u16> = entry["path"]
            .as_array()
            .expect("path")
            .iter()
            .map(|value| u16::try_from(value.as_u64().expect("node")).expect("index fits"))
            .collect();

        let length = map.waypoints.find_path(&mut work, from, to, &mut path);
        assert_eq!(length, want.len(), "path length {from} -> {to}");
        assert_eq!(&path[..length], want.as_slice(), "path {from} -> {to}");
        assert_eq!(
            length,
            usize::try_from(entry["length"].as_u64().expect("length")).expect("length fits"),
            "golden length {from} -> {to}"
        );
    }
}

#[test]
fn map_is_heap_allocated_and_keeps_the_vbo_layout() {
    assert_eq!(core::mem::size_of::<MapVertex>(), 32);
    assert_eq!(
        core::mem::size_of::<MapVertex>() * MAP_MAX_VERTICES,
        2 * 1024 * 1024
    );

    // The value that travels on the stack is only the handle plus the waypoint
    // graph; the 2 MiB vertex table and the face table live in `Box<[...]>`.
    assert!(
        core::mem::size_of::<Map>() < 16 * 1024,
        "the Map handle must stay small: {} bytes",
        core::mem::size_of::<Map>()
    );
    let map = load();
    let heap_bytes = MAP_MAX_VERTICES * core::mem::size_of::<MapVertex>()
        + MAP_MAX_FACES * core::mem::size_of::<MapFace>();
    assert!(
        heap_bytes > 2_400_000,
        "the map tables are ~2.3 MB on the heap, got {heap_bytes}"
    );
    // The tables really are the fixed-capacity arrays, not a short tail.
    assert_eq!(map.vertices.len(), MAP_MAX_VERTICES);
    assert_eq!(map.faces.len(), MAP_MAX_FACES);
}

#[test]
fn unknown_keys_are_ignored() {
    let json = r#"{
        "nombre": "prueba",
        "version": 1,
        "comentario": {"anidado": [1, 2, 3]},
        "faces": [{
            "textura": "checker",
            "light": [1.0, 0.5, 0.25],
            "extra": true,
            "vertices": [
                {"pos": [0.0, 0.0, 0.0], "uv": [0.0, 0.0], "normal": [0.0, 1.0, 0.0]},
                {"pos": [1.0, 0.0, 0.0], "uv": [1.0, 0.0]},
                {"pos": [0.0, 0.0, 1.0], "uv": [0.0, 1.0]}
            ]
        }],
        "spawns_ct": [{"pos": [0.0, 0.0, 0.0], "angle": 90}],
        "waypoints": [{"pos": [0.0, 36.0, 0.0], "conn": [], "tag": "a"}]
    }"#;
    let map = Map::from_json_bytes(json.as_bytes()).expect("unknown keys must be ignored");
    assert_eq!(map.vertex_count, 3);
    assert_eq!(map.face_count, 1);
    assert_eq!(usize::from(map.spawn_ct_count), 1);
    assert_eq!(usize::from(map.waypoints.count()), 1);
    // The face light is copied into every vertex of the face.
    assert_eq!(map.vertices()[1].light, [1.0, 0.5, 0.25]);
    // A vertex without `light` uses the face light; without it, white.
    let plain = r#"{"faces":[{"textura":"c","vertices":[
        {"pos":[0,0,0]},{"pos":[1,0,0]},{"pos":[0,0,1]}]}]}"#;
    let plain = Map::from_json_bytes(plain.as_bytes()).expect("light defaults to white");
    assert_eq!(plain.vertices()[0].light, [1.0, 1.0, 1.0]);

    // A repeated key inside a face keeps its first value, as the C prescan did;
    // `assets/maps/sala_prueba.json` repeats `light` in one face.
    let repeated = r#"{"faces":[{"textura":"c","light":[0.5,0.5,0.5],"vertices":[
        {"pos":[0,0,0]},{"pos":[1,0,0]},{"pos":[0,0,1]}],"light":[1,1,1]}]}"#;
    let repeated = Map::from_json_bytes(repeated.as_bytes()).expect("repeated keys are tolerated");
    assert_eq!(repeated.vertices()[0].light, [0.5, 0.5, 0.5]);
}

#[test]
fn malformed_input_is_rejected() {
    // A BOM is tolerated, as in C.
    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend_from_slice(MAP_JSON.as_bytes());
    assert!(Map::from_json_bytes(&with_bom).is_ok());

    // Not JSON at all.
    assert!(matches!(
        Map::from_json_bytes(b"not a map"),
        Err(MapError::Json(_))
    ));
    // Empty input.
    assert!(Map::from_json_bytes(b"").is_err());

    // A face with no vertex.
    let empty_face = r#"{"faces":[{"textura":"c","vertices":[]}]}"#;
    assert!(matches!(
        Map::from_json_bytes(empty_face.as_bytes()),
        Err(MapError::EmptyFace { face: 0 })
    ));

    // A face whose vertex count is not a multiple of three (the C loader
    // truncated it; the Rust loader rejects it).
    let untriangulated = r#"{"faces":[{"textura":"c","vertices":[
        {"pos":[0,0,0]},{"pos":[1,0,0]}]}]}"#;
    assert!(matches!(
        Map::from_json_bytes(untriangulated.as_bytes()),
        Err(MapError::FaceNotTriangulated { face: 0, .. })
    ));
}

#[test]
fn format_limits_are_enforced() {
    // Too many faces.
    assert!(matches!(
        Map::from_json_bytes(map_with_faces(MAP_MAX_FACES + 1).as_bytes()),
        Err(MapError::LimitExceeded { what: "faces", .. })
    ));
    // Too many spawns.
    let spawns = format!(
        "{{\"spawns_ct\":[{}]}}",
        ["{\"pos\":[0,0,0]}"; 11].join(",")
    );
    assert!(matches!(
        Map::from_json_bytes(spawns.as_bytes()),
        Err(MapError::LimitExceeded {
            what: "spawns_ct",
            ..
        })
    ));
    // Too many waypoints.
    assert!(matches!(
        Map::from_json_bytes(map_with_waypoints(257).as_bytes()),
        Err(MapError::LimitExceeded {
            what: "waypoints",
            ..
        })
    ));
    // Too many connections on one waypoint.
    assert!(matches!(
        Map::from_json_bytes(br#"{"waypoints":[{"pos":[0,0,0],"conn":[0,0,0,0,0,0,0,0,0]}]}"#),
        Err(MapError::LimitExceeded {
            what: "waypoint connections",
            ..
        })
    ));
}

/// A vertex table larger than `MAP_MAX_VERTICES` is rejected.
// The 65k-vertex fixture takes Miri tens of minutes (every parsed object is
// interpreted), so Miri skips this case; the Linux and Windows test jobs run
// it, and `M-4` §11 asks Miri for the pure functions only.
#[cfg(not(miri))]
#[test]
fn the_vertex_limit_is_enforced() {
    assert!(matches!(
        Map::from_json_bytes(map_with_vertices(MAP_MAX_VERTICES + 2).as_bytes()),
        Err(MapError::LimitExceeded {
            what: "vertices",
            ..
        })
    ));
}

#[test]
fn connection_targets_and_finite_numbers_are_checked() {
    // A connection to a node that does not exist.
    assert!(matches!(
        Map::from_json_bytes(br#"{"waypoints":[{"pos":[0,0,0],"conn":[3]}]}"#),
        Err(MapError::ConnectionOutOfRange {
            waypoint: 0,
            target: 3,
            nodes: 1
        })
    ));
    // A negative connection is out of range too.
    assert!(matches!(
        Map::from_json_bytes(br#"{"waypoints":[{"pos":[0,0,0],"conn":[-1]}]}"#),
        Err(MapError::ConnectionOutOfRange { target: -1, .. })
    ));
    // A coordinate that overflows `f32` is not finite.
    assert!(matches!(
        Map::from_json_bytes(
            br#"{"faces":[{"textura":"c","vertices":[
                {"pos":[1e39,0,0]},{"pos":[1,0,0]},{"pos":[0,0,1]}]}]}"#
        ),
        Err(MapError::NonFinite { .. })
    ));
    // A texture name longer than the limit.
    let long_texture = format!(
        "{{\"faces\":[{{\"textura\":\"{}\",\"vertices\":[\
         {{\"pos\":[0,0,0]}},{{\"pos\":[1,0,0]}},{{\"pos\":[0,0,1]}}]}}]}}",
        "t".repeat(65)
    );
    assert!(matches!(
        Map::from_json_bytes(long_texture.as_bytes()),
        Err(MapError::LimitExceeded {
            what: "texture name bytes",
            ..
        })
    ));
}

#[test]
fn validation_reports_broken_invariants() {
    // The loaded room is valid and symmetric.
    let map = load();
    assert!(map.validate().is_ok());
    assert!(map.waypoints.is_symmetric());

    // Asymmetric connections load (the loader only checks the range) and are
    // reported by `validate`, as `sistemas/03` §5 requires.
    let asymmetric = br#"{"waypoints":[
        {"pos":[0,36,0],"conn":[1]},
        {"pos":[100,36,0],"conn":[]}]}"#;
    let asymmetric = Map::from_json_bytes(asymmetric).expect("range is valid");
    assert!(matches!(
        asymmetric.validate(),
        Err(MapError::AsymmetricConnection { from: 0, to: 1 })
    ));

    // A face range outside the vertex array is caught by `validate` too.
    let mut broken = load();
    broken.faces[0].vertex_start = 1_000;
    assert!(matches!(
        broken.validate(),
        Err(MapError::FaceRangeOutOfBounds { face: 0 })
    ));
}

fn map_with_faces(face_count: usize) -> String {
    let face =
        "{\"textura\":\"c\",\"vertices\":[{\"pos\":[0,0,0]},{\"pos\":[1,0,0]},{\"pos\":[0,0,1]}]}";
    let faces = vec![face; face_count].join(",");
    format!("{{\"nombre\":\"limite\",\"version\":1,\"faces\":[{faces}]}}")
}

#[cfg(not(miri))] // only used by `the_vertex_limit_is_enforced`
fn map_with_vertices(vertex_count: usize) -> String {
    let vertex = "{\"pos\":[0,0,0]}";
    let vertices = vec![vertex; vertex_count].join(",");
    format!("{{\"faces\":[{{\"textura\":\"c\",\"vertices\":[{vertices}]}}]}}")
}

fn map_with_waypoints(waypoint_count: usize) -> String {
    let waypoint = "{\"pos\":[0,36,0],\"conn\":[]}";
    let waypoints = vec![waypoint; waypoint_count].join(",");
    format!("{{\"waypoints\":[{waypoints}]}}")
}
