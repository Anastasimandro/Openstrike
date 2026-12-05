// Copyright (c) 2026 OpenStrike Project
// penetration.rs is part of OpenStrike.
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

//! Finding F-32: a box inside geometry is pushed out (`M-6d`).
//!
//! `block_walls` returns early when the player is not moving, so a spawn inside
//! a brush is never corrected. `resolve_penetration` is that missing step; the
//! tick does not call it (the fourteen golden traces depend on the frozen
//! behaviour), which `physics.rs` keeps proving separately.

use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::physics::broadphase::Broadphase;
use openstrike_core::physics::{
    resolve_penetration, PhysPlayer, CROUCH_HEIGHT_STAND, PLAYER_RADIUS,
};

/// The test room, embedded at compile time.
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

/// The box `M-6b` left in the room: `x -220..-188`, `z -16..16`, top at `y = 32`.
const BOX_MIN_X: f32 = -220.0;
const BOX_MAX_X: f32 = -188.0;

/// Tolerance of the corrections: they are plane distances, so they are exact.
const TOLERANCE: f32 = 1e-3;

/// Bound of the triangles one correction may examine on the test room (`M-6d`
/// §6 asks for it). The query box of a standing player covers 242 x 468 x 242
/// units, which on a 32-unit grid is 504 cells and a few hundred triangles.
const MAX_EXAMINED_TRIANGLES: u32 = 4_096;

fn load() -> (Box<Map>, Broadphase) {
    let map = Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load");
    let grid = Broadphase::build(&map);
    (map, grid)
}

fn close(actual: f32, expected: f32, context: &str) {
    assert!(
        (actual - expected).abs() <= TOLERANCE,
        "{context}: expected {expected}, got {actual}"
    );
}

/// A spawn inside the 32-unit box leaves through the nearest face, whichever it
/// is: the test walks both `x` faces, so the side of the resolution is fixed.
#[test]
fn a_spawn_inside_the_box_leaves_through_the_nearest_x_face() {
    let (_map, grid) = load();

    // 10 units from the west face, 22 from the east one: the west face wins.
    let mut west = PhysPlayer::at(Vec3::new(BOX_MIN_X + 10.0, 0.0, 0.0));
    assert!(
        west.resolve_penetration(&grid),
        "a spawn inside the box must be corrected"
    );
    close(west.pos.x, BOX_MIN_X - PLAYER_RADIUS, "the west push");
    close(west.pos.z, 0.0, "the push must stay on the x axis");
    close(west.pos.y, 0.0, "the feet stay on the floor");
    assert!(
        west.on_ground,
        "the corrected spawn must stand on the floor"
    );

    // 10 units from the east face: the mirror case.
    let mut east = PhysPlayer::at(Vec3::new(BOX_MAX_X - 10.0, 0.0, 0.0));
    assert!(east.resolve_penetration(&grid));
    close(east.pos.x, BOX_MAX_X + PLAYER_RADIUS, "the east push");
    assert!(
        east.on_ground,
        "the corrected spawn must stand on the floor"
    );

    // The box is out of the brush in both cases: no face is crossed any more.
    assert!(resolve_penetration(west.pos, CROUCH_HEIGHT_STAND, &grid).is_none());
    assert!(resolve_penetration(east.pos, CROUCH_HEIGHT_STAND, &grid).is_none());
}

/// The `z` faces resolve too, and the box ends clear of the brush.
#[test]
fn a_spawn_inside_the_box_leaves_through_a_z_face() {
    let (_map, grid) = load();

    let mut north = PhysPlayer::at(Vec3::new(-204.0, 0.0, 10.0));
    assert!(north.resolve_penetration(&grid));
    close(north.pos.z, 16.0 + PLAYER_RADIUS, "the north push");
    assert!(
        resolve_penetration(north.pos, CROUCH_HEIGHT_STAND, &grid).is_none(),
        "the box must be clear of the brush"
    );

    let mut south = PhysPlayer::at(Vec3::new(-204.0, 0.0, -10.0));
    assert!(south.resolve_penetration(&grid));
    close(south.pos.z, -16.0 - PLAYER_RADIUS, "the south push");
}

/// A spawn in the open is not moved at all.
#[test]
fn a_spawn_in_the_open_is_untouched() {
    let (_map, grid) = load();
    let spawn = Vec3::new(0.0, 0.0, 0.0);

    let mut player = PhysPlayer::at(spawn);
    assert!(
        !player.resolve_penetration(&grid),
        "an open spawn must not need a correction"
    );
    assert_eq!(player.pos, spawn, "the position must not change");

    // The middle of the room, and the spawn line of the test room.
    for open in [Vec3::new(-120.0, 0.0, -180.0), Vec3::new(120.0, 0.0, 180.0)] {
        assert!(
            resolve_penetration(open, CROUCH_HEIGHT_STAND, &grid).is_none(),
            "an open spawn must not be corrected: {open:?}"
        );
    }
}

/// A box whose axis sits on a wall face needs exactly one radius.
#[test]
fn a_box_half_inside_a_wall_is_pushed_one_radius() {
    let (_map, grid) = load();

    // The room wall is at x = -256 with its normal pointing into the room.
    let mut player = PhysPlayer::at(Vec3::new(-256.0, 0.0, 0.0));
    assert!(
        player.resolve_penetration(&grid),
        "half a box inside a wall must be corrected"
    );
    close(player.pos.x, -256.0 + PLAYER_RADIUS, "the wall push");
    close(player.pos.z, 0.0, "the push must stay on the x axis");
    assert!(
        player.on_ground,
        "the corrected spawn must stand on the floor"
    );
}

/// The velocity into the face is removed, and only that component.
#[test]
fn the_correction_removes_the_velocity_into_the_face() {
    let (_map, grid) = load();

    let mut player = PhysPlayer::at(Vec3::new(BOX_MIN_X + 10.0, 0.0, 0.0));
    player.vel = Vec3::new(200.0, 0.0, 50.0);
    assert!(player.resolve_penetration(&grid));
    // The push went along -x, so the +x speed is gone and the z speed stays.
    close(player.vel.x, 0.0, "the velocity into the face");
    close(player.vel.z, 50.0, "the velocity along the face");
}

/// Floors and ceilings resolve along their own normal.
#[test]
fn floors_and_ceilings_resolve_along_y() {
    let floor_a = [
        Vec3::new(-256.0, 0.0, -256.0),
        Vec3::new(256.0, 0.0, 256.0),
        Vec3::new(256.0, 0.0, -256.0),
    ];
    let floor_b = [
        Vec3::new(-256.0, 0.0, -256.0),
        Vec3::new(-256.0, 0.0, 256.0),
        Vec3::new(256.0, 0.0, 256.0),
    ];
    let floor_grid = Broadphase::build_from_vertices(&[floor_a, floor_b]);

    // Feet 5 units under the floor: pushed up onto it, and standing.
    let mut sunken = PhysPlayer::at(Vec3::new(0.0, -5.0, 0.0));
    assert!(sunken.resolve_penetration(&floor_grid));
    close(sunken.pos.y, 0.0, "the floor push");
    assert!(sunken.on_ground, "the floor must hold the corrected spawn");

    // A ceiling only: the top of the box goes back under it.
    let ceiling_a = [
        Vec3::new(-256.0, 60.0, -256.0),
        Vec3::new(256.0, 60.0, -256.0),
        Vec3::new(256.0, 60.0, 256.0),
    ];
    let ceiling_b = [
        Vec3::new(-256.0, 60.0, -256.0),
        Vec3::new(256.0, 60.0, 256.0),
        Vec3::new(-256.0, 60.0, 256.0),
    ];
    let ceiling_grid = Broadphase::build_from_vertices(&[ceiling_a, ceiling_b]);

    let mut tall = PhysPlayer::at(Vec3::new(0.0, 10.0, 0.0));
    assert!(tall.resolve_penetration(&ceiling_grid));
    let top = tall.pos.y + CROUCH_HEIGHT_STAND;
    close(top, 60.0, "the top of the box must end under the ceiling");
    assert!(!tall.on_ground, "there is no floor in that grid");
}

/// The query is bounded: it examines a documented number of triangles.
#[test]
fn the_query_is_bounded() {
    let (_map, grid) = load();
    let penetration = resolve_penetration(Vec3::new(-210.0, 0.0, 0.0), CROUCH_HEIGHT_STAND, &grid)
        .expect("the box must be left");
    assert!(
        penetration.triangles <= MAX_EXAMINED_TRIANGLES,
        "the query examined {} triangles",
        penetration.triangles
    );
    assert!(penetration.triangles > 0, "the query must look at the map");
    assert_eq!(penetration.corrections, 1, "one face is enough here");
}
