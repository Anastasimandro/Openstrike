// Copyright (c) 2026 OpenStrike Project
// hull.rs is part of OpenStrike.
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

//! Hull pass tests (task `HULL-1`): the cylinder against corners and wall ends,
//! ledge support, the walkable-slope limit, the head, fast falls and the step
//! clearance.
//!
//! Each test builds a tiny map from triangles, so the geometry that the C ray
//! design could not handle is explicit in the test. The player that ticks needs
//! a `Map` only because the C signature takes one, so the test room serves.

use openstrike_core::map::Map;
use openstrike_core::math::{sqrt, Vec3};
use openstrike_core::physics::pmove::{PhysInput, PhysPlayer};
use openstrike_core::physics::{
    block_walls, detect_floor, detect_floor_swept, Broadphase, CROUCH_HEIGHT_STAND, PLAYER_RADIUS,
};
use openstrike_core::types::TICK_DT;

/// The test room, only to satisfy the signature of the tick.
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A quad as two triangles wound so that the normal points towards `facing`.
fn quad(corners: [Vec3; 4], facing: Vec3) -> [[Vec3; 3]; 2] {
    let first = [corners[0], corners[1], corners[2]];
    let second = [corners[0], corners[2], corners[3]];
    let normal = corners[1].sub(corners[0]).cross(corners[2].sub(corners[0]));
    if normal.dot(facing) >= 0.0 {
        [first, second]
    } else {
        [
            [corners[0], corners[2], corners[1]],
            [corners[0], corners[3], corners[2]],
        ]
    }
}

/// A vertical wall on the plane `z = z0`, facing −z.
fn wall_z(z0: f32, x0: f32, x1: f32, y0: f32, y1: f32) -> [[Vec3; 3]; 2] {
    quad(
        [v(x0, y0, z0), v(x1, y0, z0), v(x1, y1, z0), v(x0, y1, z0)],
        v(0.0, 0.0, -1.0),
    )
}

/// A vertical wall on the plane `x = x0`, facing −x.
fn wall_x(x0: f32, z0: f32, z1: f32, y0: f32, y1: f32) -> [[Vec3; 3]; 2] {
    quad(
        [v(x0, y0, z0), v(x0, y0, z1), v(x0, y1, z1), v(x0, y1, z0)],
        v(-1.0, 0.0, 0.0),
    )
}

/// A horizontal face at height `y`, facing up or down.
fn flat(y: f32, x0: f32, x1: f32, z0: f32, z1: f32, up: bool) -> [[Vec3; 3]; 2] {
    quad(
        [v(x0, y, z0), v(x1, y, z0), v(x1, y, z1), v(x0, y, z1)],
        v(0.0, if up { 1.0 } else { -1.0 }, 0.0),
    )
}

fn grid(quads: &[[[Vec3; 3]; 2]]) -> Broadphase {
    let triangles: Vec<[Vec3; 3]> = quads.iter().flatten().copied().collect();
    Broadphase::build_from_vertices(&triangles)
}

fn map() -> Box<Map> {
    Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load")
}

fn moving(x: f32, z: f32) -> PhysInput {
    PhysInput {
        wish_dir: v(x, 0.0, z),
        ..PhysInput::default()
    }
}

/// Distance on the XZ plane from `(x, z)` to the rectangle `[x0, x1] × [z0, z1]`.
fn distance_to_rect(x: f32, z: f32, x0: f32, x1: f32, z0: f32, z1: f32) -> f32 {
    let dx = (x0 - x).max(x - x1).max(0.0);
    let dz = (z0 - z).max(z - z1).max(0.0);
    sqrt(dx * dx + dz * dz)
}

/// Walks the axis with `block_walls` only, tick by tick.
fn walk(grid: &Broadphase, start: Vec3, vel: Vec3, ticks: u32, mut seen: impl FnMut(Vec3)) -> Vec3 {
    let mut pos = start;
    let mut vel = vel;
    for _ in 0..ticks {
        pos = pos.add(vel.scale(TICK_DT));
        block_walls(grid, &mut pos, &mut vel, TICK_DT, CROUCH_HEIGHT_STAND);
        seen(pos);
    }
    pos
}

#[test]
fn a_convex_corner_cannot_be_walked_through() {
    // A pillar `[0, 100]²` seen from the −x −z side: two faces, one corner.
    let grid = grid(&[
        wall_x(0.0, 0.0, 100.0, 0.0, 100.0),
        wall_z(0.0, 0.0, 100.0, 0.0, 100.0),
    ]);
    for (vx, vz) in [
        (160.0, 160.0),
        (160.0, 150.0),
        (150.0, 160.0),
        (200.0, 120.0),
    ] {
        let mut closest = f32::MAX;
        let end = walk(&grid, v(-40.0, 1.0, -40.0), v(vx, 0.0, vz), 45, |pos| {
            closest = closest.min(distance_to_rect(pos.x, pos.z, 0.0, 100.0, 0.0, 100.0));
        });
        assert!(
            closest >= PLAYER_RADIUS - 0.1,
            "velocity ({vx}, {vz}) sank into the corner: closest {closest}, end {end:?}"
        );
    }
}

#[test]
fn a_wall_end_blocks_a_player_that_passes_beside_it() {
    // A wall on x = 0 from z = 0 to 100. The player walks +x at z = -10: the
    // axis never projects onto the wall, but the body still hits its end.
    let grid = grid(&[wall_x(0.0, 0.0, 100.0, 0.0, 100.0)]);
    let mut closest = f32::MAX;
    walk(&grid, v(-60.0, 1.0, -10.0), v(200.0, 0.0, 0.0), 60, |pos| {
        // Distance to the wall segment x = 0, z in [0, 100].
        closest = closest.min(distance_to_rect(pos.x, pos.z, 0.0, 0.0, 0.0, 100.0));
    });
    assert!(
        closest >= PLAYER_RADIUS - 0.1,
        "the player went through the end of the wall: closest {closest}"
    );
}

#[test]
fn a_thin_wall_between_the_three_ray_heights_blocks() {
    // A band of wall from y = 20 to 30: the three rays sample 2, 36 and 70 above
    // the feet and all pass it by.
    let grid = grid(&[wall_z(0.0, -60.0, 60.0, 20.0, 30.0)]);
    let end = walk(&grid, v(0.0, 0.0, -60.0), v(0.0, 0.0, 200.0), 60, |_| {});
    assert!(
        end.z <= -PLAYER_RADIUS + 0.1,
        "the band must stop the player, end z = {}",
        end.z
    );
}

#[test]
fn a_doorway_does_not_block_a_standing_player() {
    // A lintel from y = 80 up: a standing player is 72 tall and must fit under it.
    let grid = grid(&[wall_z(0.0, -24.0, 24.0, 80.0, 200.0)]);
    let end = walk(&grid, v(0.0, 0.0, -60.0), v(0.0, 0.0, 250.0), 60, |_| {});
    assert!(
        end.z > 40.0,
        "the lintel blocked the player, end z = {}",
        end.z
    );
}

#[test]
fn the_rim_of_the_player_holds_it_on_a_ledge() {
    let floor = flat(0.0, 0.0, 100.0, -50.0, 50.0, true);
    let grid = grid(&[floor]);
    let on_the_edge = detect_floor(&grid, v(-10.0, 0.0, 0.0), 72.0);
    assert!(
        on_the_edge.hit,
        "10 units past the edge the rim still touches"
    );
    assert!(on_the_edge.y.abs() < 1e-3);
    assert!(
        detect_floor(&grid, v(-14.5, 0.0, 0.0), 72.0).hit,
        "14.5 units past the edge is inside the 15 of the support"
    );
    assert!(
        !detect_floor(&grid, v(-16.0, 0.0, 0.0), 72.0).hit,
        "16 units past the edge nothing is under the player"
    );
    // A floor above the feet is not a support: that is the job of step-up.
    assert!(!detect_floor(&grid, v(-10.0, -5.0, 0.0), 72.0).hit);
    // The C query, switched off, sees nothing off the edge.
    assert!(!detect_floor_swept(&grid, v(-10.0, 0.0, 0.0), 72.0, 0.0, false).hit);
}

#[test]
fn a_player_stands_on_the_edge_through_the_tick() {
    let world = map();
    let grid = grid(&[flat(0.0, 0.0, 100.0, -50.0, 50.0, true)]);
    let mut player = PhysPlayer::at(v(-10.0, 0.0, 0.0));
    player.on_ground = true;
    for _ in 0..64 {
        player.tick(&PhysInput::default(), &world, &grid, TICK_DT);
    }
    assert!(player.on_ground && player.pos.y.abs() < 1e-3, "{player:?}");

    // The C behaviour is still there behind the switch: the player falls.
    let mut legacy = PhysPlayer::at(v(-10.0, 0.0, 0.0));
    legacy.on_ground = true;
    legacy.hull_pass = false;
    for _ in 0..10 {
        legacy.tick(&PhysInput::default(), &world, &grid, TICK_DT);
    }
    assert!(!legacy.on_ground && legacy.pos.y < 0.0, "{legacy:?}");
}

/// A ramp rising `rise` over `run` units along +x from x = 0, with the floor
/// behind it, wide enough to walk on.
fn ramp_world(rise: f32, run: f32) -> Broadphase {
    let slope = quad(
        [
            v(0.0, 0.0, -100.0),
            v(run, rise, -100.0),
            v(run, rise, 100.0),
            v(0.0, 0.0, 100.0),
        ],
        v(-rise, run, 0.0),
    );
    grid(&[flat(0.0, -400.0, 0.0, -100.0, 100.0, true), slope])
}

#[test]
fn a_slope_steeper_than_the_walkable_limit_cannot_be_climbed() {
    let world = map();
    // 80 up in 60: normal.y = 0.6, below the 0.7 limit.
    let grid = ramp_world(80.0, 60.0);
    let mut player = PhysPlayer::at(v(-100.0, 0.0, 0.0));
    player.on_ground = true;
    let mut peak = 0.0_f32;
    for _ in 0..200 {
        player.tick(&moving(1.0, 0.0), &world, &grid, TICK_DT);
        peak = peak.max(player.pos.y);
    }
    assert!(peak < 5.0, "a 53° slope was climbed, peak {peak}");
    assert!(
        player.pos.x < 1.0,
        "the slope must stop the player, x = {}",
        player.pos.x
    );
}

#[test]
fn a_walkable_slope_is_still_climbed() {
    let world = map();
    // 35 up in 60: normal.y = 0.86.
    let grid = ramp_world(35.0, 60.0);
    let mut player = PhysPlayer::at(v(-100.0, 0.0, 0.0));
    player.on_ground = true;
    let mut peak = 0.0_f32;
    for _ in 0..200 {
        player.tick(&moving(1.0, 0.0), &world, &grid, TICK_DT);
        peak = peak.max(player.pos.y);
    }
    assert!(peak > 30.0, "a 30° slope must be walkable, peak {peak}");
}

/// A jump held for the whole run.
fn held_jump() -> PhysInput {
    PhysInput {
        jump: true,
        jump_held: true,
        ..PhysInput::default()
    }
}

#[test]
fn the_head_stops_under_a_low_ceiling() {
    let world = map();
    let grid = grid(&[
        flat(0.0, -300.0, 300.0, -300.0, 300.0, true),
        flat(90.0, -300.0, 300.0, -300.0, 300.0, false),
    ]);
    let mut player = PhysPlayer::at(v(0.0, 0.0, 0.0));
    player.on_ground = true;
    let mut highest_top = 0.0_f32;
    let mut bumped = false;
    for _ in 0..90 {
        player.tick(&held_jump(), &world, &grid, TICK_DT);
        highest_top = highest_top.max(player.pos.y + player.crouch_height);
        bumped |= player.vel.y.abs() < f32::EPSILON && !player.on_ground;
    }
    assert!(
        highest_top <= 90.0 + 1e-3,
        "the head went through the ceiling: top {highest_top}"
    );
    assert!(bumped, "the bump must cancel the upward velocity");

    // The C tick let the same jump through.
    let mut legacy = PhysPlayer::at(v(0.0, 0.0, 0.0));
    legacy.on_ground = true;
    legacy.hull_pass = false;
    let mut legacy_top = 0.0_f32;
    for _ in 0..90 {
        legacy.tick(&held_jump(), &world, &grid, TICK_DT);
        legacy_top = legacy_top.max(legacy.pos.y + legacy.crouch_height);
    }
    assert!(legacy_top > 100.0, "the switch must keep the C behaviour");
}

#[test]
fn a_fast_fall_cannot_tunnel_through_a_thin_floor() {
    let world = map();
    let grid = grid(&[flat(0.0, -300.0, 300.0, -300.0, 300.0, true)]);
    // At 3500 units per second a tick is 54.7 units: some start heights end the
    // tick more than the 36 units of the floor ray below the floor.
    // Both ways: the rim support also catches a flat floor, so the C-style floor
    // ray is checked on its own with the pass switched off.
    for hull_pass in [true, false] {
        let mut start = 540.0_f32;
        while start < 600.0 {
            let mut player = PhysPlayer::at(v(0.0, start, 0.0));
            player.hull_pass = hull_pass;
            player.vel = v(0.0, -3500.0, 0.0);
            let mut lowest = start;
            for _ in 0..30 {
                player.tick(&PhysInput::default(), &world, &grid, TICK_DT);
                lowest = lowest.min(player.pos.y);
            }
            assert!(
                lowest > -0.01 && player.on_ground,
                "start {start} (hull_pass {hull_pass}) tunnelled: lowest {lowest}, {player:?}"
            );
            start += 0.5;
        }
    }
}

/// A 16-unit box with its front face at x = 0, seen from the −x side.
fn step_box() -> Vec<[[Vec3; 3]; 2]> {
    vec![
        flat(0.0, -300.0, 300.0, -300.0, 300.0, true),
        wall_x(0.0, -30.0, 30.0, 0.0, 16.0),
        flat(16.0, 0.0, 60.0, -30.0, 30.0, true),
    ]
}

#[test]
fn a_step_under_a_low_ceiling_is_refused() {
    let world = map();
    // Returns the player after the walk and the highest the feet reached.
    let climb = |extra: Option<[[Vec3; 3]; 2]>| {
        let mut quads = step_box();
        quads.extend(extra);
        let grid = grid(&quads);
        let mut player = PhysPlayer::at(v(-30.0, 0.0, 0.0));
        player.on_ground = true;
        let mut peak = 0.0_f32;
        for _ in 0..40 {
            player.tick(&moving(1.0, 0.0), &world, &grid, TICK_DT);
            peak = peak.max(player.pos.y);
        }
        (player, peak)
    };
    // Control: the step is climbed (the walk goes on over the far edge).
    let (_, free_peak) = climb(None);
    assert!(
        free_peak > 15.9,
        "the 16-unit step must be climbed: peak {free_peak}"
    );
    // A ceiling 40 above the step: a 72-unit player does not fit.
    let (blocked, blocked_peak) = climb(Some(flat(56.0, 0.0, 60.0, -30.0, 30.0, false)));
    assert!(
        blocked_peak < 1.0 && blocked.pos.x <= -PLAYER_RADIUS + 0.1,
        "the step under the ceiling must be refused: peak {blocked_peak}, {blocked:?}"
    );
}

/// `count` tiny floor triangles packed inside the player's wall query box.
/// Each is 1 u wide, so 60 per row fit in 66 u; rows are 1 u apart.
fn dense_floor(count: usize) -> Vec<[Vec3; 3]> {
    (0..count)
        .map(|i| {
            let x = -30.0 + (i % 60) as f32;
            let z = -30.0 + (i / 60) as f32;
            [v(x, 0.0, z), v(x + 1.0, 0.0, z), v(x, 0.0, z + 1.0)]
        })
        .collect()
}

#[test]
fn more_triangles_than_the_candidate_cap_are_counted_not_hidden() {
    // 1,300 floor triangles inside the 66 x 66 u query box of the player.
    let triangles = dense_floor(1_300);
    let grid = Broadphase::build_from_vertices(&triangles);
    let map = map();
    let mut player = PhysPlayer::at(v(0.0, 1.0, 0.0));
    player.vel = v(200.0, 0.0, 0.0);
    player.tick(&moving(1.0, 0.0), &map, &grid, TICK_DT);
    assert!(player.wall_overflows >= 1, "the cut must be counted");
}

#[test]
fn fewer_triangles_than_the_candidate_cap_are_not_counted() {
    let triangles = dense_floor(900);
    let grid = Broadphase::build_from_vertices(&triangles);
    let map = map();
    let mut player = PhysPlayer::at(v(0.0, 1.0, 0.0));
    player.vel = v(200.0, 0.0, 0.0);
    for _ in 0..10 {
        player.tick(&moving(1.0, 0.0), &map, &grid, TICK_DT);
    }
    assert_eq!(player.wall_overflows, 0);
}

#[test]
fn the_32u_box_of_the_test_room_cannot_be_cut_across_its_corner() {
    // The box of `sala_prueba` (`M-6b`): x in [-220, -188], z in [-16, 16], 32 u
    // tall, above the 18 u step, so it is a wall for a walking player.
    let room = map();
    let grid = Broadphase::build(&room);
    // Diagonal run at the corner (-188, 16) from the +x +z side.
    for (vx, vz) in [(-160.0, -160.0), (-160.0, -150.0), (-150.0, -160.0)] {
        let mut closest = f32::MAX;
        walk(&grid, v(-150.0, 1.0, 54.0), v(vx, 0.0, vz), 60, |pos| {
            closest = closest.min(distance_to_rect(pos.x, pos.z, -220.0, -188.0, -16.0, 16.0));
        });
        assert!(
            closest >= PLAYER_RADIUS - 0.1,
            "velocity ({vx}, {vz}) sank into the box: closest {closest}"
        );
    }
}
