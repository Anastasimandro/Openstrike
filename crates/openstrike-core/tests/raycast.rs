// Copyright (c) 2026 OpenStrike Project
// raycast.rs is part of OpenStrike.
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

//! Bullet trace of task `8b-1`: a wall, the floor, player boxes, the nearest
//! rule, the empty map, the property test against the brute-force grid and the
//! allocation count.
//!
//! The synthetic geometry is built with [`Broadphase::build_from_vertices`], so
//! every expected number is a hand figure; the property test uses the real test
//! room and compares the grid with the one-cell brute-force path, which is the
//! same query code over every triangle.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::physics::broadphase::Broadphase;
use openstrike_core::weapons::raycast::{
    raycast_bullet, PlayerBox, RaycastHit, RaycastKind, NO_ENTITY, NO_TRIANGLE,
};

/// The test room, embedded so the test needs no working directory.
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

/// Tolerance on distances and coordinates; they are plane distances, so exact
/// up to the f32 rounding of the direction normalisation.
const TOLERANCE: f32 = 1e-3;

/// Random rays of the property test.
#[cfg(not(miri))]
const RANDOM_RAYS: usize = 2_000;
/// Random rays of the property test, cut down for Miri.
#[cfg(miri)]
const RANDOM_RAYS: usize = 8;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

fn close(actual: f32, expected: f32, context: &str) {
    assert!(
        (actual - expected).abs() <= TOLERANCE,
        "{context}: expected {expected}, got {actual}"
    );
}

/// Two triangles of the plane `x = 100` with the normal `-X`.
fn wall() -> [[Vec3; 3]; 2] {
    [
        [
            Vec3::new(100.0, 0.0, -100.0),
            Vec3::new(100.0, 0.0, 100.0),
            Vec3::new(100.0, 200.0, 100.0),
        ],
        [
            Vec3::new(100.0, 0.0, -100.0),
            Vec3::new(100.0, 200.0, 100.0),
            Vec3::new(100.0, 200.0, -100.0),
        ],
    ]
}

/// Two triangles of the floor `y = 0` with the normal `+Y`.
fn floor() -> [[Vec3; 3]; 2] {
    [
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 200.0),
            Vec3::new(200.0, 0.0, 200.0),
        ],
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(200.0, 0.0, 200.0),
            Vec3::new(200.0, 0.0, 0.0),
        ],
    ]
}

/// A grid of the wall and the floor together.
fn room() -> Broadphase {
    let mut triangles = wall().to_vec();
    triangles.extend_from_slice(&floor());
    Broadphase::build_from_vertices(&triangles)
}

/// A wall hit returns the impact point and the normal of the face.
#[test]
fn a_ray_against_a_wall_returns_the_point_and_the_normal() {
    let grid = Broadphase::build_from_vertices(&wall());
    let mut hit = RaycastHit::default();
    let hit_found = raycast_bullet(
        &grid,
        &[],
        Vec3::new(0.0, 50.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        400.0,
        u32::MAX,
        &mut hit,
    );
    assert!(hit_found, "the ray must hit the wall");
    assert_eq!(hit.kind, RaycastKind::Map);
    assert_eq!(hit.entity, NO_ENTITY);
    close(hit.distance, 100.0, "distance to the wall");
    close(hit.point.x, 100.0, "impact x");
    close(hit.point.y, 50.0, "impact y");
    close(hit.normal.x, -1.0, "normal x");
    close(hit.normal.y, 0.0, "normal y");
    assert_ne!(hit.triangle, NO_TRIANGLE, "a map hit names its triangle");
}

/// The floor normal is `+Y` and the distance is the height of the origin.
#[test]
fn a_ray_against_the_floor_returns_a_plus_y_normal() {
    let grid = Broadphase::build_from_vertices(&floor());
    let mut hit = RaycastHit::default();
    let hit_found = raycast_bullet(
        &grid,
        &[],
        Vec3::new(50.0, 100.0, 50.0),
        Vec3::new(0.0, -1.0, 0.0),
        400.0,
        0,
        &mut hit,
    );
    assert!(hit_found, "the ray must hit the floor");
    close(hit.distance, 100.0, "distance to the floor");
    close(hit.point.y, 0.0, "impact y");
    close(hit.normal.x, 0.0, "normal x");
    close(hit.normal.y, 1.0, "normal y");
    close(hit.normal.z, 0.0, "normal z");
}

/// A player box stops the bullet and the hit carries its id.
#[test]
fn a_ray_against_a_player_box_returns_its_id() {
    let grid = Broadphase::build_from_vertices(&[]);
    let targets = [
        PlayerBox::new(3, Vec3::new(500.0, 0.0, 500.0), false),
        PlayerBox::new(7, Vec3::ZERO, false),
    ];
    let mut hit = RaycastHit::default();
    let hit_found = raycast_bullet(
        &grid,
        &targets,
        Vec3::new(-100.0, 36.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        400.0,
        1,
        &mut hit,
    );
    assert!(hit_found, "the ray must hit the box of player 7");
    assert_eq!(hit.kind, RaycastKind::Player);
    assert_eq!(hit.entity, 7);
    assert_eq!(hit.triangle, NO_TRIANGLE);
    close(hit.distance, 84.0, "distance to the west face of the box");
    close(hit.point.x, -16.0, "impact x");
    close(hit.normal.x, -1.0, "normal x");
}

/// The crouched box is lower: a shot above it passes and hits the wall behind.
#[test]
fn the_crouched_box_is_lower_than_the_standing_one() {
    let grid = Broadphase::build_from_vertices(&wall());
    let standing = [PlayerBox::new(7, Vec3::ZERO, false)];
    let crouched = [PlayerBox::new(7, Vec3::ZERO, true)];
    let origin = Vec3::new(-100.0, 50.0, 0.0);
    let forward = Vec3::new(1.0, 0.0, 0.0);

    let mut hit = RaycastHit::default();
    assert!(raycast_bullet(
        &grid, &standing, origin, forward, 400.0, 1, &mut hit
    ));
    assert_eq!(hit.kind, RaycastKind::Player);

    // 50 units above the feet is above a 36-unit box.
    assert!(raycast_bullet(
        &grid, &crouched, origin, forward, 400.0, 1, &mut hit
    ));
    assert_eq!(hit.kind, RaycastKind::Map);
    close(hit.distance, 200.0, "distance to the wall");
}

/// The nearest hit wins, of both kinds.
#[test]
fn the_nearest_hit_is_always_chosen() {
    let grid = room();
    let forward = Vec3::new(1.0, 0.0, 0.0);
    let origin = Vec3::new(-100.0, 36.0, 0.0);
    let mut hit = RaycastHit::default();

    // The player stands in front of the wall: its box comes first.
    let in_front = [PlayerBox::new(7, Vec3::ZERO, false)];
    assert!(raycast_bullet(
        &grid, &in_front, origin, forward, 400.0, 1, &mut hit
    ));
    assert_eq!(hit.kind, RaycastKind::Player);
    assert_eq!(hit.entity, 7);
    close(hit.distance, 84.0, "the box in front of the wall");

    // The player stands behind the wall: the wall comes first.
    let behind = [PlayerBox::new(7, Vec3::new(200.0, 0.0, 0.0), false)];
    assert!(raycast_bullet(
        &grid, &behind, origin, forward, 400.0, 1, &mut hit
    ));
    assert_eq!(hit.kind, RaycastKind::Map);
    close(hit.distance, 200.0, "the wall in front of the box");

    // The shooter is never its own target.
    let shooter = [PlayerBox::new(1, Vec3::new(-100.0, 0.0, 0.0), false)];
    assert!(raycast_bullet(
        &grid, &shooter, origin, forward, 400.0, 1, &mut hit
    ));
    assert_eq!(hit.kind, RaycastKind::Map);
}

/// A shot that reaches nothing is a miss, and the hit is cleared.
#[test]
fn a_short_shot_is_a_miss() {
    let grid = room();
    let mut hit = RaycastHit {
        distance: 99.0,
        ..RaycastHit::default()
    };
    assert!(!raycast_bullet(
        &grid,
        &[],
        Vec3::new(0.0, 50.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        50.0,
        0,
        &mut hit
    ));
    close(hit.distance, 0.0, "a miss clears the hit");
    assert_eq!(hit.kind, RaycastKind::Map);
    assert_eq!(hit.entity, NO_ENTITY);
    close(hit.point.length(), 0.0, "a miss leaves no point");
}

/// An empty map and an empty target list are safe and find nothing.
#[test]
fn an_empty_map_is_a_miss_without_out_of_range_reads() {
    let grid = Broadphase::build_from_vertices(&[]);
    assert!(grid.is_empty());
    let mut hit = RaycastHit::default();
    assert!(!raycast_bullet(
        &grid,
        &[],
        Vec3::new(0.0, 36.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        400.0,
        0,
        &mut hit
    ));
    // A shot into a NaN box is skipped, not read.
    let broken = [PlayerBox::new(9, Vec3::new(f32::NAN, 0.0, 0.0), false)];
    assert!(!raycast_bullet(
        &grid,
        &broken,
        Vec3::new(0.0, 36.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        400.0,
        0,
        &mut hit
    ));
}

/// The grid answers exactly like the iteration over every triangle.
#[test]
fn random_rays_match_the_brute_force_grid() {
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load");
    let grid = Broadphase::build(&map);
    let brute = Broadphase::build_brute_force(&map);
    assert!(grid.triangle_count() > 0, "the test room has triangles");

    let mut state = 0x1234_5678_u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / 16_777_216.0
    };
    let mut hits = 0_usize;
    for _ in 0..RANDOM_RAYS {
        let origin = Vec3::new(
            -300.0 + 600.0 * next(),
            10.0 + 200.0 * next(),
            -300.0 + 600.0 * next(),
        );
        let direction = Vec3::new(
            -1.0 + 2.0 * next(),
            -1.0 + 2.0 * next(),
            -1.0 + 2.0 * next(),
        );
        if direction.length() <= 1e-4 {
            continue;
        }
        let mut fast = RaycastHit::default();
        let mut slow = RaycastHit::default();
        let fast_hit = raycast_bullet(&grid, &[], origin, direction, 2_048.0, 0, &mut fast);
        let slow_hit = raycast_bullet(&brute, &[], origin, direction, 2_048.0, 0, &mut slow);
        assert_eq!(
            fast_hit, slow_hit,
            "the grid and the brute-force path must agree on {origin:?} {direction:?}"
        );
        if fast_hit {
            hits += 1;
            assert_eq!(fast.triangle, slow.triangle, "same triangle");
            close(fast.distance, slow.distance, "same distance");
        }
    }
    assert!(hits > 0, "the random rays must hit the room");
}

/// 1,000 traces of a full frame allocate nothing.
#[test]
fn bullet_traces_do_not_allocate() {
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load");
    let grid = Broadphase::build(&map);
    let targets = [
        PlayerBox::new(2, Vec3::new(-170.0, 0.0, -170.0), false),
        PlayerBox::new(3, Vec3::new(-170.0, 0.0, 170.0), true),
    ];
    let mut hit = RaycastHit::default();
    assert_no_alloc(|| {
        for index in 0..1_000_u32 {
            let angle = index as f32 * 0.01;
            let direction = Vec3::new(cos_approx(angle), 0.0, sin_approx(angle));
            let origin = Vec3::new(-170.0, 40.0, -170.0);
            let hit_found =
                raycast_bullet(&grid, &targets, origin, direction, 2_048.0, 1, &mut hit);
            if hit_found {
                assert!(hit.distance >= 0.0);
                assert!(hit.point.x.is_finite());
            }
        }
    });
}

/// Cheap sine of a test angle, so the block needs no extra import.
fn sin_approx(angle: f32) -> f32 {
    openstrike_core::math::sin_deg(angle.to_degrees())
}

/// Cheap cosine of a test angle.
fn cos_approx(angle: f32) -> f32 {
    openstrike_core::math::cos_deg(angle.to_degrees())
}
