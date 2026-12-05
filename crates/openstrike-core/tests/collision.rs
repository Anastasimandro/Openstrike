// Copyright (c) 2026 OpenStrike Project
// collision.rs is part of OpenStrike.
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

//! Collision queries of task `M-5`: golden parity with the C baseline, grid
//! equivalence with the brute-force path, and the grid bound on a large map.
//!
//! The C trace is `golden/collision.json`, produced by
//! `legacy-c/tests/golden_dump.c`. The repository `.gitignore` excludes every
//! `golden/` directory, so the distilled trace is committed as
//! `tests/data/collision_golden.json` and embedded with `include_str!`, as
//! `M-3` and `M-4` did for their traces (no file I/O, so these tests also
//! run under Miri).
//!
//! Equivalence is proved against [`Broadphase::build_brute_force`]: the same
//! query code over a single cell, which is the C loop in another shape. The
//! map is embedded, so the tests do not depend on the working directory.

use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::physics::broadphase::Broadphase;
use openstrike_core::physics::{
    block_walls, ceiling_blocked, closest_hit, detect_floor, try_step_up, PhysInput, PhysPlayer,
    PLAYER_RADIUS, SV_STEPSIZE,
};
use serde_json::Value;

/// The test room, embedded at compile time.
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

/// The distilled collision trace of the C baseline.
const COLLISION_GOLDEN: &str = include_str!("data/collision_golden.json");

/// Tolerance on coordinates required by the task.
const TOLERANCE: f32 = 1e-4;

/// The box height of a standing player.
const STAND_HEIGHT: f32 = 72.0;

/// The box height of a crouched player.
const DUCK_HEIGHT: f32 = 36.0;

/// `tick_dt` of the C dump; the wall query ignores it.
const TICK_DT: f32 = 1.0 / 64.0;

/// Ticks the waypoint guard allows for one edge.
///
/// The longest edge of the graph is 480 units long and the run speed of `06` is
/// 250 u/s, so a clear edge needs 123 ticks; the budget leaves room for the
/// acceleration ramp and for a nudge against geometry.
const GUARD_MAX_TICKS: u32 = 320;

/// Waypoint edges the guard walks, if the target needs a cap.
///
/// Miri interprets every instruction and the room has 36 edges, so it walks the
/// first few; the Linux and the Windows job walk all of them.
#[cfg(not(miri))]
const GUARD_MAX_EDGES: Option<usize> = None;
#[cfg(miri)]
const GUARD_MAX_EDGES: Option<usize> = Some(4);

// Miri interprets every instruction, so the randomised sweeps that the Linux
// and Windows jobs run in milliseconds are cut down to a handful of cases
// there; the grid equivalence itself is still checked (`M-4` §11 does the
// same for its limits fixture).

/// Random queries of the equivalence tests.
#[cfg(not(miri))]
const RANDOM_QUERIES: usize = 10_000;
/// Random queries of the equivalence tests, cut down for Miri.
#[cfg(miri)]
const RANDOM_QUERIES: usize = 8;

/// Random box queries of the equivalence test.
#[cfg(not(miri))]
const RANDOM_BOXES: usize = 1_000;
/// Random box queries of the equivalence test, cut down for Miri.
#[cfg(miri)]
const RANDOM_BOXES: usize = 4;

/// Random positions of the floor/walls/step-up equivalence test.
#[cfg(not(miri))]
const EQUIVALENCE_CASES: usize = 1_000;
/// Random positions of the floor/walls/step-up equivalence test, for Miri.
#[cfg(miri)]
const EQUIVALENCE_CASES: usize = 4;

/// Random pushes into a corner of the equivalence test.
#[cfg(not(miri))]
const CORNER_CASES: usize = 2_000;
/// Random pushes into a corner of the equivalence test, for Miri.
#[cfg(miri)]
const CORNER_CASES: usize = 4;

fn load() -> Box<Map> {
    Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load")
}

fn golden() -> Value {
    serde_json::from_str(COLLISION_GOLDEN).expect("the collision trace must be valid JSON")
}

fn vector(value: &Value) -> Vec3 {
    let values = value.as_array().expect("a golden vector must be an array");
    assert_eq!(values.len(), 3, "a vector has 3 components");
    Vec3::new(
        values[0].as_f64().expect("x") as f32,
        values[1].as_f64().expect("y") as f32,
        values[2].as_f64().expect("z") as f32,
    )
}

fn number(value: &Value) -> f32 {
    value.as_f64().expect("a golden number") as f32
}

fn assert_close(actual: f32, expected: f32, context: &str) {
    assert!(
        (actual - expected).abs() <= TOLERANCE,
        "{context}: expected {expected}, got {actual}"
    );
}

fn assert_vector_close(actual: Vec3, expected: Vec3, context: &str) {
    assert_close(actual.x, expected.x, context);
    assert_close(actual.y, expected.y, context);
    assert_close(actual.z, expected.z, context);
}

/// Deterministic pseudo-random numbers (`xorshift32`), never `rand`.
struct Rng {
    state: u32,
}

impl Rng {
    const fn new(seed: u32) -> Self {
        Self { state: seed | 1 }
    }

    fn next(&mut self) -> u32 {
        let mut state = self.state;
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        self.state = state;
        state
    }

    fn unit(&mut self) -> f32 {
        self.next() as f64 as f32 / u32::MAX as f64 as f32
    }

    fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.unit()
    }
}

/// True when a triangle AABB overlaps `[mins, maxs]`.
fn overlaps(mins: Vec3, maxs: Vec3, triangle_mins: Vec3, triangle_maxs: Vec3) -> bool {
    triangle_mins.x <= maxs.x
        && triangle_maxs.x >= mins.x
        && triangle_mins.y <= maxs.y
        && triangle_maxs.y >= mins.y
        && triangle_mins.z <= maxs.z
        && triangle_maxs.z >= mins.z
}

#[test]
fn floor_grid_matches_the_c_trace() {
    let map = load();
    let broadphase = Broadphase::build(&map);
    let trace = golden();
    assert_close(number(&trace["SV_STEPSIZE"]), SV_STEPSIZE, "SV_STEPSIZE");

    let grid = trace["floor_grid"].as_array().expect("floor_grid");
    assert_eq!(grid.len(), 81, "11 × 11 grid points");
    for entry in grid {
        let pos = vector(&entry["pos"]);
        let actual = detect_floor(&broadphase, pos, STAND_HEIGHT);
        let expected = entry["hit"].as_bool().expect("hit");
        assert_eq!(actual.hit, expected, "floor hit at {pos:?}");
        if expected {
            assert_close(actual.y, number(&entry["y"]), "floor y");
            assert_vector_close(actual.normal, vector(&entry["normal"]), "floor normal");
        }
    }
}

#[test]
fn wall_block_matches_the_c_trace() {
    let map = load();
    let broadphase = Broadphase::build(&map);
    let cases = golden();
    let cases = cases["wall_block"].as_array().expect("wall_block");
    assert_eq!(cases.len(), 6, "the C dump records 6 wall cases");

    for case in cases {
        let mut pos = vector(&case["pos_in"]);
        let mut vel = vector(&case["vel_in"]);
        let crouch_height = number(&case["crouch_h"]);
        let blocked = block_walls(&broadphase, &mut pos, &mut vel, TICK_DT, crouch_height);
        assert_eq!(
            blocked,
            case["blocked"].as_bool().expect("blocked"),
            "wall block at {:?}",
            vector(&case["pos_in"])
        );
        assert_vector_close(pos, vector(&case["pos_out"]), "pos_out");
        assert_vector_close(vel, vector(&case["vel_out"]), "vel_out");
    }
}

#[test]
fn step_up_matches_the_c_trace() {
    let map = load();
    let broadphase = Broadphase::build(&map);
    let cases = golden();
    let cases = cases["step_up"].as_array().expect("step_up");
    assert_eq!(cases.len(), 4, "the C dump records 4 step-up cases");

    for case in cases {
        let mut pos = vector(&case["pos_in"]);
        let wish = vector(&case["wish"]);
        let stepped = try_step_up(
            &broadphase,
            &mut pos,
            wish,
            case["en_suelo"].as_bool().expect("en_suelo"),
            number(&case["crouch_h"]),
        );
        assert_eq!(
            stepped,
            case["stepped"].as_bool().expect("stepped"),
            "step-up at {:?}",
            vector(&case["pos_in"])
        );
        assert_vector_close(pos, vector(&case["pos_out"]), "pos_out");
    }
}

#[test]
fn the_grid_finds_the_same_ray_hits_as_the_brute_force_path() {
    let map = load();
    let broadphase = Broadphase::build(&map);
    let brute_force = Broadphase::build_brute_force(&map);
    assert_eq!(brute_force.triangle_count(), broadphase.triangle_count());

    let mut rng = Rng::new(0x5EED_0001);
    let mut hits = 0_usize;
    for _ in 0..RANDOM_QUERIES {
        let orig = Vec3::new(
            rng.range(-220.0, 220.0),
            rng.range(1.0, 80.0),
            rng.range(-220.0, 220.0),
        );
        let target = Vec3::new(
            rng.range(-260.0, 260.0),
            rng.range(0.0, 90.0),
            rng.range(-260.0, 260.0),
        );
        let dir = target.sub(orig);
        let max_t = 1_200.0;

        let found = closest_hit(&broadphase, orig, dir, max_t);
        let expected = closest_hit(&brute_force, orig, dir, max_t);
        match (found, expected) {
            (None, None) => {}
            (Some(found), Some(expected)) => {
                hits += 1;
                assert_eq!(
                    found.triangle, expected.triangle,
                    "hit triangle from {orig:?} towards {target:?}"
                );
                assert_close(found.t, expected.t, "hit distance");
                assert_vector_close(found.normal, expected.normal, "hit normal");
            }
            _ => panic!(
                "the grid and the brute-force path disagree from {orig:?} towards {target:?}: \
                 {found:?} vs {expected:?}"
            ),
        }
    }
    // The test room is closed, so almost every ray from inside must hit it.
    // Stated as a share of the sweep, so the Miri count keeps the same bar.
    assert!(
        hits.saturating_mul(10) > RANDOM_QUERIES.saturating_mul(9),
        "the random rays must hit the room: {hits} of {RANDOM_QUERIES}"
    );
}

#[test]
// A test body may grow a vector: the `no_alloc` rule is about the tick.
#[allow(clippy::disallowed_methods)]
fn the_grid_returns_a_superset_of_the_brute_force_candidates() {
    let map = load();
    let broadphase = Broadphase::build(&map);
    let brute_force = Broadphase::build_brute_force(&map);
    let reach = broadphase.cell_size();
    let mut rng = Rng::new(0x5EED_0002);

    for _ in 0..RANDOM_BOXES {
        let centre = Vec3::new(
            rng.range(-260.0, 260.0),
            rng.range(0.0, 190.0),
            rng.range(-260.0, 260.0),
        );
        let half = Vec3::new(
            rng.range(0.0, 60.0),
            rng.range(0.0, 60.0),
            rng.range(0.0, 60.0),
        );
        let mins = centre.sub(half);
        let maxs = centre.add(half);

        let mut found: Vec<u32> = Vec::new();
        broadphase.for_each_in_aabb(mins, maxs, |index, _triangle| {
            found.push(index);
            true
        });
        found.sort_unstable();
        found.dedup();

        let mut expected: Vec<u32> = Vec::new();
        for index in 0..brute_force.triangle_count() {
            let Ok(index) = u32::try_from(index) else {
                continue;
            };
            let Some(triangle) = brute_force.triangle(index) else {
                continue;
            };
            if overlaps(mins, maxs, triangle.mins, triangle.maxs) {
                expected.push(index);
            }
        }

        // No false negative: every overlapping triangle is a candidate.
        for index in &expected {
            assert!(
                found.contains(index),
                "the grid missed triangle {index} of the box {mins:?} .. {maxs:?}"
            );
        }
        // And a candidate is within one cell of the box, so the grid does not
        // return the whole map for a small box.
        for index in &found {
            let Some(triangle) = broadphase.triangle(*index) else {
                continue;
            };
            let spread = Vec3::new(reach, reach, reach);
            assert!(
                overlaps(
                    mins.sub(spread),
                    maxs.add(spread),
                    triangle.mins,
                    triangle.maxs
                ),
                "candidate {index} is farther than one cell from {mins:?} .. {maxs:?}"
            );
        }
    }
}

#[test]
fn floor_walls_and_step_up_agree_with_the_brute_force_path() {
    let map = load();
    let broadphase = Broadphase::build(&map);
    // Two sizes, as `M-5` §12 asks: the default (32 units on the test room)
    // and a finer one.
    let fine = Broadphase::build_with_cell_size(&map, 16.0);
    let brute_force = Broadphase::build_brute_force(&map);
    assert_eq!(broadphase.cell_size(), 32.0);
    assert_eq!(fine.cell_size(), 16.0);

    let mut rng = Rng::new(0x5EED_0003);
    for _ in 0..EQUIVALENCE_CASES {
        let pos = Vec3::new(
            rng.range(-240.0, 240.0),
            rng.range(0.0, 150.0),
            rng.range(-240.0, 240.0),
        );

        for candidate in [&broadphase, &fine] {
            let floor = detect_floor(candidate, pos, STAND_HEIGHT);
            let expected = detect_floor(&brute_force, pos, STAND_HEIGHT);
            assert_eq!(floor.hit, expected.hit, "floor hit at {pos:?}");
            if expected.hit {
                assert_close(floor.y, expected.y, "floor y");
                assert_vector_close(floor.normal, expected.normal, "floor normal");
            }

            let ceiling = ceiling_blocked(candidate, pos, DUCK_HEIGHT);
            assert_eq!(
                ceiling,
                ceiling_blocked(&brute_force, pos, DUCK_HEIGHT),
                "ceiling at {pos:?}"
            );

            let wish = Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0));
            let mut left = pos;
            let mut right = pos;
            assert_eq!(
                try_step_up(candidate, &mut left, wish, true, STAND_HEIGHT),
                try_step_up(&brute_force, &mut right, wish, true, STAND_HEIGHT),
                "step-up at {pos:?}"
            );
            assert_vector_close(left, right, "step-up position");
        }
    }
}

#[test]
fn a_corner_push_agrees_with_the_brute_force_path() {
    let map = load();
    let broadphase = Broadphase::build(&map);
    let brute_force = Broadphase::build_brute_force(&map);

    // Near a corner the player is pushed by two walls; the sorted candidates
    // must reproduce the map order of the C loop.
    let mut rng = Rng::new(0x5EED_0004);
    for _ in 0..CORNER_CASES {
        let pos = Vec3::new(
            rng.range(-255.0, 255.0),
            rng.range(0.0, 100.0),
            rng.range(-255.0, 255.0),
        );
        let vel = Vec3::new(
            rng.range(-350.0, 350.0),
            rng.range(-50.0, 50.0),
            rng.range(-350.0, 350.0),
        );

        let mut found_pos = pos;
        let mut found_vel = vel;
        let mut expected_pos = pos;
        let mut expected_vel = vel;
        let blocked = block_walls(
            &broadphase,
            &mut found_pos,
            &mut found_vel,
            TICK_DT,
            STAND_HEIGHT,
        );
        let expected = block_walls(
            &brute_force,
            &mut expected_pos,
            &mut expected_vel,
            TICK_DT,
            STAND_HEIGHT,
        );
        assert_eq!(blocked, expected, "blocked at {pos:?} with {vel:?}");
        assert_vector_close(found_pos, expected_pos, "pos_out");
        assert_vector_close(found_vel, expected_vel, "vel_out");
    }
}

// 50,000 interpreted triangles take Miri far too long, so only the Linux and
// Windows jobs run this one; the equivalence tests already cover the grid on
// the real room under Miri.
#[cfg(not(miri))]
#[test]
// The soup is built once, outside the tick, so it may grow a vector.
#[allow(clippy::disallowed_methods)]
fn a_large_map_query_examines_at_most_five_percent() {
    // 25,000 quads over a 512 × 512-unit floor: 50,000 triangles, far more
    // than `MAP_MAX_VERTICES` allows in a file, so it is built from a soup.
    let columns = 200_usize;
    let rows = 125_usize;
    let mut triangles: Vec<[Vec3; 3]> = Vec::with_capacity(columns * rows * 2);
    for column in 0..columns {
        for row in 0..rows {
            let x0 = -256.0 + 512.0 * column as f32 / columns as f32;
            let x1 = -256.0 + 512.0 * (column + 1) as f32 / columns as f32;
            let z0 = -256.0 + 512.0 * row as f32 / rows as f32;
            let z1 = -256.0 + 512.0 * (row + 1) as f32 / rows as f32;
            let a = Vec3::new(x0, 0.0, z0);
            let b = Vec3::new(x1, 0.0, z0);
            let c = Vec3::new(x1, 0.0, z1);
            let d = Vec3::new(x0, 0.0, z1);
            triangles.push([a, b, c]);
            triangles.push([a, c, d]);
        }
    }
    assert_eq!(triangles.len(), 50_000);

    let broadphase = Broadphase::build_from_vertices(&triangles);
    assert_eq!(broadphase.triangle_count(), 50_000);
    assert_eq!(broadphase.cell_size(), 32.0);

    // A player-sized box in the middle of the floor.
    let mins = Vec3::new(-16.0, 0.0, -16.0);
    let maxs = Vec3::new(16.0, 72.0, 16.0);
    let mut examined = 0_usize;
    broadphase.for_each_in_aabb(mins, maxs, |_index, _triangle| {
        examined += 1;
        true
    });
    assert!(examined > 0, "the query must examine some triangles");
    assert!(
        examined * 20 <= 50_000,
        "a query examined {examined} of 50,000 triangles, more than 5 %"
    );
}

#[test]
fn the_floor_probe_finds_the_room_floor_and_the_box_top() {
    let map = load();
    let broadphase = Broadphase::build(&map);

    let floor = detect_floor(&broadphase, Vec3::ZERO, STAND_HEIGHT);
    assert!(floor.hit, "the room floor must be found");
    assert_close(floor.y, 0.0, "room floor height");
    assert_vector_close(floor.normal, Vec3::new(0.0, 1.0, 0.0), "floor normal");

    // Standing on the 16-unit box at x 84..116.
    let box_top = detect_floor(&broadphase, Vec3::new(100.0, 16.0, 0.0), STAND_HEIGHT);
    assert!(box_top.hit, "the box top must be a floor");
    assert_close(box_top.y, 16.0, "box top height");
    assert_vector_close(box_top.normal, Vec3::new(0.0, 1.0, 0.0), "box top normal");

    // The ceiling is not a floor, and 100 units above the floor the ray does
    // not reach it.
    let high = detect_floor(&broadphase, Vec3::new(0.0, 100.0, 0.0), STAND_HEIGHT);
    assert!(!high.hit, "the reach of the ray is shorter than 100 units");
}

#[test]
fn a_wall_inside_the_radius_blocks_and_slides() {
    let map = load();
    let broadphase = Broadphase::build(&map);

    // 15 units from the east wall (x = 256): inside the radius of 16.
    let mut pos = Vec3::new(241.0, 0.0, 0.0);
    let mut vel = Vec3::new(250.0, 0.0, 0.0);
    assert!(block_walls(
        &broadphase,
        &mut pos,
        &mut vel,
        TICK_DT,
        STAND_HEIGHT
    ));
    assert_close(pos.x, 240.0, "pushed out to the radius");
    assert_close(vel.x, 0.0, "the velocity into the wall is removed");

    // Exactly 16 units away: the C boundary does not correct.
    let mut outside = Vec3::new(240.0, 0.0, 0.0);
    let mut outside_vel = Vec3::new(250.0, 0.0, 0.0);
    assert!(!block_walls(
        &broadphase,
        &mut outside,
        &mut outside_vel,
        TICK_DT,
        STAND_HEIGHT
    ));
    assert_close(outside.x, 240.0, "the boundary is not a block");

    // Sliding along the wall keeps the tangential velocity.
    let mut sliding = Vec3::new(241.0, 0.0, 0.0);
    let mut sliding_vel = Vec3::new(250.0, 0.0, 120.0);
    assert!(block_walls(
        &broadphase,
        &mut sliding,
        &mut sliding_vel,
        TICK_DT,
        STAND_HEIGHT
    ));
    assert_close(sliding_vel.x, 0.0, "the velocity into the wall");
    assert_close(sliding_vel.z, 120.0, "the velocity along the wall");
}

/// Every waypoint edge must be walkable at floor level (`M-6b`).
///
/// A consumer of the graph walks an edge with the real tick, so the guard lets
/// one do it: a standing player starts on the floor at a waypoint node and is
/// steered at the next node for up to [`GUARD_MAX_TICKS`] ticks of `pmove`
/// (`block_walls`, `try_step_up` and the floor snap in the order of
/// `sistemas/02`). An edge fails when the player cannot come within one radius
/// of its target, which is what geometry taller than `SV_STEPSIZE` on the edge
/// does; the 16-unit box is not, because step-up climbs it.
///
/// Sampling the segment point by point would be simpler but wrong in both
/// directions: a sample cannot let the walker climb the 16-unit box, and a
/// sample beside a corner is not a blocked edge.
///
/// This is the test that would have caught the contradiction `M-6b` fixes: the
/// room kept the 32-unit box on the `3 ↔ 5` corridor, and `SV_STEPSIZE` was
/// pushed to 32 in `fb05b03` to make that work (`D-47`).
#[test]
fn every_waypoint_edge_is_walkable_at_floor_level() {
    let map = load();
    let broadphase = Broadphase::build(&map);
    let mut edges = 0_usize;

    'edges: for (from, node) in map.waypoints.nodes().iter().enumerate() {
        for &to in node.connections() {
            // One direction is enough: the graph is symmetric (`M-4`).
            if usize::from(to) <= from {
                continue;
            }
            let Some(target) = map.waypoints.node(to) else {
                continue;
            };
            edges += 1;
            if GUARD_MAX_EDGES.is_some_and(|limit| edges > limit) {
                break 'edges;
            }

            let mut player = PhysPlayer::at(Vec3::new(node.pos.x, 0.0, node.pos.z));
            player.on_ground = true;
            let mut closest = f32::INFINITY;
            let mut reached = false;
            for _ in 0..GUARD_MAX_TICKS {
                let offset = Vec3::new(
                    target.pos.x - player.pos.x,
                    0.0,
                    target.pos.z - player.pos.z,
                );
                let distance = offset.length();
                closest = closest.min(distance);
                if distance <= PLAYER_RADIUS {
                    reached = true;
                    break;
                }
                let input = PhysInput {
                    wish_dir: offset.scale(1.0 / distance),
                    ..PhysInput::default()
                };
                player.tick(&input, &map, &broadphase, TICK_DT);
            }
            assert!(
                reached,
                "edge {from} -> {to} is not walkable at floor level: the player stopped \
                 {closest} units short at {:?}",
                player.pos
            );
        }
    }

    assert!(edges > 0, "the test room must connect its waypoints");
}

#[test]
fn an_empty_map_reports_no_hit() {
    let map = Map::from_json_bytes(br#"{"nombre": "vacio"}"#).expect("an empty map must load");
    let broadphase = Broadphase::build(&map);
    assert!(broadphase.is_empty());
    assert_eq!(broadphase.triangle_count(), 0);
    assert_eq!(broadphase.triangle(0), None);

    let floor = detect_floor(&broadphase, Vec3::ZERO, STAND_HEIGHT);
    assert!(!floor.hit, "an empty map has no floor");
    let mut pos = Vec3::ZERO;
    let mut vel = Vec3::new(250.0, 0.0, 250.0);
    assert!(!block_walls(
        &broadphase,
        &mut pos,
        &mut vel,
        TICK_DT,
        STAND_HEIGHT
    ));
    assert!(!try_step_up(
        &broadphase,
        &mut pos,
        Vec3::new(1.0, 0.0, 0.0),
        true,
        STAND_HEIGHT
    ));
    assert!(!ceiling_blocked(&broadphase, pos, DUCK_HEIGHT));
    assert_eq!(
        closest_hit(&broadphase, Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), 100.0),
        None
    );
}
