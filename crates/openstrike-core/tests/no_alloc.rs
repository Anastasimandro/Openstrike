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
use openstrike_core::hud_state::{
    format_i32, HudState, KillFeed, Radar, HUD_NUMBER_MAX, KILL_LINE_MAX,
};
use openstrike_core::map::waypoints::{AStarWork, WP_MAX_NODES};
use openstrike_core::map::Map;
use openstrike_core::math::{atan2_deg, cos_deg, sin_deg, sqrt, Mat4, Vec3};
use openstrike_core::physics::broadphase::Broadphase;
use openstrike_core::physics::{
    block_ceiling, block_walls, block_walls_checked, ceiling_blocked, closest_hit, detect_floor,
    detect_floor_swept, resolve_penetration, try_step_up, PhysInput, PhysPlayer,
};
use openstrike_core::types::TICK_DT;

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
fn collision_queries_do_not_allocate() {
    // The grid is built at load time, which allocates by design; the queries
    // below must not (`M-5`, `04_REFERENCIA_C99.md` §4).
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load");
    let broadphase = Broadphase::build(&map);
    let mut candidates = [0_u32; 64];

    assert_no_alloc(|| {
        let floor = detect_floor(&broadphase, Vec3::new(0.0, 0.0, 0.0), 72.0);
        assert!(floor.hit);

        let mut pos = Vec3::new(0.0, 0.0, 0.0);
        let mut vel = Vec3::new(250.0, 0.0, 250.0);
        let blocked = block_walls(&broadphase, &mut pos, &mut vel, 1.0 / 64.0, 72.0);
        // The same gather with the overflow flag of `HULL-2` set from the stack.
        let mut overflowed = false;
        let checked = block_walls_checked(
            &broadphase,
            &mut pos,
            &mut vel,
            1.0 / 64.0,
            72.0,
            &mut overflowed,
        );
        std::hint::black_box((checked, overflowed));
        let stepped = try_step_up(&broadphase, &mut pos, Vec3::new(1.0, 0.0, 0.0), true, 72.0);
        let ceiling = ceiling_blocked(&broadphase, pos, 36.0);

        // The hull pass (`HULL-1`): the floor of a fast fall with the rim
        // support, the head against a ceiling and the step clearance above.
        let swept = detect_floor_swept(&broadphase, Vec3::new(0.0, 60.0, 0.0), 72.0, 60.0, true);
        let mut head_pos = Vec3::new(0.0, 100.0, 0.0);
        let mut head_vel = Vec3::new(0.0, 300.0, 0.0);
        let bumped = block_ceiling(&broadphase, &mut head_pos, &mut head_vel, 90.0, 72.0);
        std::hint::black_box((swept.hit, bumped));
        let hit = closest_hit(
            &broadphase,
            Vec3::new(0.0, 36.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            300.0,
        );

        // Positional resolution (`M-6d`): a spawn inside the 32-unit box and an
        // open one, which must report `None`.
        let inside = resolve_penetration(Vec3::new(-210.0, 0.0, 0.0), 72.0, &broadphase);
        let open = resolve_penetration(Vec3::new(0.0, 0.0, 0.0), 72.0, &broadphase);

        let mut in_aabb = 0_usize;
        broadphase.for_each_in_aabb(
            Vec3::new(-16.0, 0.0, -16.0),
            Vec3::new(16.0, 72.0, 16.0),
            |index, _triangle| {
                if let Some(slot) = candidates.get_mut(in_aabb) {
                    *slot = index;
                }
                in_aabb += 1;
                true
            },
        );
        let mut on_ray = 0_usize;
        broadphase.for_each_on_ray(
            Vec3::new(0.0, 36.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            300.0,
            |_index, _triangle| {
                on_ray += 1;
                true
            },
        );
        let mut on_segment = 0_usize;
        // Along the floor, so the segment crosses the cells of the step box: a
        // segment in mid-air would cross empty cells and prove nothing.
        broadphase.for_each_on_segment(
            Vec3::new(0.0, 4.0, 0.0),
            Vec3::new(100.0, 4.0, 0.0),
            |_index, _triangle| {
                on_segment += 1;
                true
            },
        );

        // The results stay observable, so nothing above is optimised away.
        assert!(in_aabb > 0, "the AABB query must reach the floor cells");
        assert!(on_ray > 0, "the ray query must reach the far wall");
        assert!(on_segment > 0, "the segment query must cross the step box");
        assert!(hit.is_some(), "the ray must hit the far wall");
        assert!(inside.is_some(), "the box must resolve the buried spawn");
        assert!(open.is_none(), "an open spawn must need no correction");
        // Nothing blocks at the centre, so the position is unchanged and the
        // step-up finds no step above the floor.
        assert!(!blocked && !stepped && !ceiling);
    });
}

/// The HUD state, its timers and its number formatter allocate nothing (`7b`).
#[test]
fn the_hud_state_and_number_formatting_do_not_allocate() {
    let mut state = HudState::stub();
    let mut buffer = FixedStr::<HUD_NUMBER_MAX>::new();

    assert_no_alloc(|| {
        for tick in 0..1_000_u32 {
            // A full mix: moving, shooting, crouching and being hit.
            state.crouched = tick % 2 == 0;
            state.hurt(if tick % 100 == 0 { 25 } else { 0 });
            state.tick(if tick % 3 == 0 { 250.0 } else { 0.0 }, tick % 7 == 0);
            let money = format_i32(i32::from(state.money), &mut buffer);
            assert!(!money.is_empty());
            let ammo = format_i32(i32::from(state.ammo_mag), &mut buffer);
            assert!(!ammo.is_empty());
            let health = state.health_fraction();
            let armour = state.armour_fraction();
            let gap = state.crosshair.gap();
            let flash = state.flash.alpha();
            assert!((0.0..=1.0).contains(&health));
            assert!((0.0..=1.0).contains(&armour));
            assert!(gap > 0.0);
            assert!((0.0..=1.0).contains(&flash));
        }
    });

    // The result stays observable, so the loop is not optimised away.
    assert!(!state.weapon.is_empty());
    assert!(state.flash.ticks_left() <= 1);
}

/// The radar and the kill feed of `7c-1` allocate nothing over 1 000 ticks.
#[test]
fn the_radar_and_kill_feed_do_not_allocate() {
    let mut radar = Radar::new();
    radar.set_bounds(0.0, 0.0, 1024.0, 1024.0);
    let mut feed = KillFeed::new();
    let mut line = FixedStr::<KILL_LINE_MAX>::new();
    let teammates = [1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
    let mut active = 0_usize;

    assert_no_alloc(|| {
        for tick in 0..1_000_u32 {
            // A full radar is refilled every tick, as the host reports it.
            radar.clear_points();
            for x in teammates {
                radar.push_teammate(x, 1.0);
            }
            if tick % 50 == 0 {
                feed.add("killer", "victim", "AK-47");
            }
            feed.tick();
            for index in 0..feed.len() {
                if let Some(entry) = feed.entry(index) {
                    if entry.is_active() {
                        let text = entry.line(&mut line);
                        assert!(text.len() <= KILL_LINE_MAX);
                    }
                }
            }
        }
    });

    // The result stays observable, so nothing above is optimised away.
    for index in 0..feed.len() {
        if feed.entry(index).is_some_and(|entry| entry.is_active()) {
            active += 1;
        }
    }
    assert_eq!(radar.len(), teammates.len());
    assert_eq!(feed.len(), 5);
    assert!(active > 0, "the feed must still hold an entry");
}

/// The movement tick allocates nothing over 10,000 ticks (`M-6`, `D-38`).
#[test]
fn the_physics_tick_does_not_allocate() {
    // Loading and the grid belong to init time, which allocates by design.
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load");
    let broadphase = Broadphase::build(&map);
    let mut player = PhysPlayer::at(Vec3::ZERO);
    player.on_ground = true;

    let mut jump_tick = 0_u32;
    assert_no_alloc(|| {
        for tick in 0..10_000_u32 {
            // A full mix of states: running, walking, crouching and jumping.
            let input = PhysInput {
                wish_dir: if tick % 300 < 150 {
                    Vec3::new(1.0, 0.0, 0.0)
                } else {
                    Vec3::new(0.0, 0.0, -1.0)
                },
                jump: tick % 137 == 0,
                jump_held: tick % 137 < 20,
                crouch: tick % 900 > 600,
                walk: tick % 500 < 100,
            };
            player.tick(&input, &map, &broadphase, TICK_DT);
            if player.vel.y > 0.0 {
                jump_tick += 1;
            }
        }
    });

    // The result stays observable, so the loop above is not optimised away.
    assert!(jump_tick > 0, "the scenario must include jumps");
    assert!(player.pos.x.is_finite() && player.pos.y.is_finite());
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
