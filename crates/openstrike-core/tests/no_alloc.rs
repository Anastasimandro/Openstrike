// Copyright (c) 2026 OpenStrike Project
// no_alloc.rs is part of OpenStrike.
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

//! Proves that the core maths and the fixed containers never touch the heap.
//!
//! The `no_alloc` rule (`D-38`) is enforced by counting the allocations of the
//! test thread instead of trusting a code review.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, measure_allocations, CountingAlloc};
use openstrike_core::fixed::{FixedStr, FixedVec, Ring};
use openstrike_core::map::waypoints::{AStarWork, WP_MAX_NODES};
use openstrike_core::map::Map;
use openstrike_core::math::{atan2_deg, cos_deg, sin_deg, sqrt, Mat4, Vec3};

/// The test room, embedded so the test needs no working directory.
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

#[test]
fn core_maths_and_fixed_containers_do_not_allocate() {
    assert_no_alloc(|| {
        // math: every public function runs at least once
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(-4.0, 5.0, 0.5);
        let sum = a.add(b).sub(b).scale(1.0);
        assert!(sum.length() > 0.0);
        assert!(a.dot(b).is_finite());
        let _ = a.cross(b).normalize();
        let _ = Vec3::ZERO.normalize();
        let view = Mat4::identity().mul(Mat4::look_at(a, b, Vec3::new(0.0, 1.0, 0.0)));
        let _ = Mat4::perspective(90.0, 16.0 / 9.0, 4.0, 4096.0).mul(view);
        let _ = Mat4::fps_view(a, sin_deg(45.0), cos_deg(180.0));
        let _ = atan2_deg(a.x, a.z);
        let _ = sqrt(a.length());

        // FixedVec: fill, overflow, read, pop, clear
        let mut list = FixedVec::<u32, 8>::new();
        for value in 0_u32..8 {
            assert!(list.push(value).is_ok());
        }
        assert!(list.is_full());
        assert!(list.push(99).is_err());
        assert_eq!(list.as_slice().len(), 8);
        assert_eq!(list.get(7), Some(&7));
        assert_eq!(list.get(8), None);
        assert_eq!(list.pop(), Some(7));
        list.clear();
        assert!(list.is_empty());

        // Ring: wrap-around order
        let mut ring = Ring::<u32, 4>::new();
        for value in 0_u32..6 {
            ring.push(value);
        }
        assert_eq!(ring.len(), 4);
        assert_eq!(ring.get(0), Some(&2));
        assert_eq!(ring.get(3), Some(&5));
        assert_eq!(ring.get(4), None);
        assert!(ring.is_full());

        // FixedStr: multibyte text, truncation on a character boundary
        let mut text = FixedStr::<8>::new();
        assert_eq!(text.push_str("ab"), 2);
        assert!(text.push_char('ñ'));
        assert_eq!(text.as_str(), "abñ");
        let short = FixedStr::<3>::from_text("añb");
        assert_eq!(short.as_str(), "añ");
        let mut tiny = FixedStr::<1>::new();
        assert_eq!(tiny.push_str("ñ"), 0);
        assert!(tiny.is_empty());
        assert_eq!(tiny.as_str(), "");
        text.clear();
        assert!(text.is_empty());
    });
}

#[test]
fn map_zone_queries_and_pathfinding_do_not_allocate() {
    // Loading allocates by design (init time only); the queries must not.
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load");
    let mut work = AStarWork::new();
    let mut path = [0_u16; WP_MAX_NODES];

    assert_no_alloc(|| {
        // Zones: inclusive AABB tests and the spawn lookups, in and out of range.
        let inside_a = map.is_bomb_site_a(Vec3::new(100.0, 0.0, -200.0));
        let inside_b = map.is_bomb_site_b(Vec3::new(-200.0, 0.0, 200.0));
        let buy_ct = map.can_buy_ct(Vec3::new(0.0, 0.0, -180.0));
        let buy_t = map.can_buy_t(Vec3::new(0.0, 0.0, 180.0));
        let missing = map.spawn_ct(99) == Vec3::ZERO && map.spawn_t(99) == Vec3::ZERO;
        let first_spawn = map.spawn_ct(0);
        assert!(inside_a && inside_b && buy_ct && buy_t && missing);
        assert!(first_spawn.x.is_finite());

        // Waypoints: nearest + A* for every ordered pair, reusing one work area.
        let nearest = map.waypoints.nearest(Vec3::new(-170.0, 36.0, -170.0));
        assert_eq!(nearest, Some(0));
        let mut nodes_reached = 0_usize;
        for from in 0..map.waypoints.count() {
            for to in 0..map.waypoints.count() {
                nodes_reached += map.waypoints.find_path(&mut work, from, to, &mut path);
            }
        }
        assert!(nodes_reached >= 81);
    });
}

#[test]
// The negative control must allocate on purpose for the harness to see it.
#[allow(clippy::disallowed_methods)]
fn counting_allocator_detects_allocations() {
    // Negative control: a body that does allocate must be seen by the harness,
    // otherwise `assert_no_alloc` would always pass and prove nothing.
    let allocations = measure_allocations(|| {
        let mut grows: Vec<u32> = Vec::new();
        for value in 0_u32..64 {
            grows.push(value);
        }
        std::hint::black_box(&grows);
    });
    assert!(
        allocations > 0,
        "the counting allocator must see heap allocations (saw {allocations})"
    );
}
