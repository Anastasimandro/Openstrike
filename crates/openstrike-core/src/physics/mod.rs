// Copyright (c) 2026 OpenStrike Project
// mod.rs is part of OpenStrike.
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

//! Collision queries and the spatial grid they go through (task `M-5`), and the
//! player movement tick that uses them (task `M-6`).
//!
//! This module is the Rust port of `legacy-c/src/physics/collision.c` and
//! `legacy-c/src/physics/broadphase.c`. The C queries walked every triangle of
//! the map; here every query goes through the [`broadphase::Broadphase`] grid,
//! which is built once from the map bounds (`sistemas/02_FISICA_Y_COLISIONES.md`
//! §3). The brute-force order is still available as a grid with one cell, so
//! the equivalence tests compare two real paths instead of a re-implementation.
//!
//! Every constant below is a copy of the frozen C value; `06_REFERENCIA_GAME.md`
//! owns them and this file does not change them.
//!
//! - Collision queries are pure: they never allocate and never write files, so
//!   they can run inside the 64 Hz tick (`04_REFERENCIA_C99.md` §4).
//! - Trigonometry goes through [`crate::math`] (`libm`), and square roots use
//!   [`crate::math::sqrt`], so the results are identical on Windows and Linux.
//! - `pmove` (`M-6`) is the only caller that mutates the player state; these
//!   functions mutate the position and the velocity they are given and nothing
//!   else.

// Accessors of these types may become `const` once they are frozen; that is not
// part of the `M-5` contract.
#![allow(clippy::missing_const_for_fn)]

pub mod broadphase;
pub mod collision;
pub mod log;
pub mod pmove;

pub use broadphase::{Broadphase, Tri};
pub use collision::{
    block_ceiling, block_walls, block_walls_checked, ceiling_blocked, closest_hit, detect_floor,
    detect_floor_swept, ray_triangle, resolve_penetration, try_step_up, ClosestHit, FloorHit,
    Penetration, RayHit,
};
pub use pmove::{PhysInput, PhysPlayer};

/// Maximum step height in units (`SV_STEPSIZE`).
///
/// One `pub const`, as `03_CODIGO_MAP.md` note 17 requires: in C it lives in
/// `collision.h` to avoid a circular include. The value is the one of
/// `06_REFERENCIA_GAME.md`; `PD-1` was resolved in its favour by the user
/// (decision `D-47`), so the `32` that `origin/main` introduced in the C code is
/// not ported and the step-up golden trace is `physics_step18`.
pub const SV_STEPSIZE: f32 = 18.0;

/// Player radius in units (`RADIO_JUGADOR`): the wall push-out distance.
pub const PLAYER_RADIUS: f32 = 16.0;

/// A face is a wall when `|normal.y|` is below this (`PARED_NORMAL_Y_MAX`).
pub const WALL_NORMAL_Y_MAX: f32 = 0.3;

/// Step-up ray origin, ahead of the player in units (`STEP_UP_AHEAD_DIST`).
pub const STEP_UP_AHEAD_DIST: f32 = 20.0;

/// Extra height of the step-up ray above `SV_STEPSIZE` (`STEP_UP_RAY_MARGIN`).
pub const STEP_UP_RAY_MARGIN: f32 = 2.0;

/// Step-up climbs only floors whose `normal.y` reaches this value.
pub const STEP_UP_NORMAL_Y_MIN: f32 = 0.95;

/// Step-up climbs a step only when it is above this delta in units.
pub const STEP_UP_MIN_DELTA: f32 = 0.5;

/// A face is a ceiling when `normal.y` is below this (`CEILING_NORMAL_Y_MAX`).
pub const CEILING_NORMAL_Y_MAX: f32 = -0.7;

/// Ceiling ray margin above the standing height (`CEILING_RAY_MARGIN`).
pub const CEILING_RAY_MARGIN: f32 = 4.0;

/// Standing box height in units (`CROUCH_HEIGHT_STAND`).
pub const CROUCH_HEIGHT_STAND: f32 = 72.0;

/// Crouched box height in units (`CROUCH_HEIGHT_DUCK`).
pub const CROUCH_HEIGHT_DUCK: f32 = 36.0;

/// The floor ray starts at this fraction of the box height.
pub const FLOOR_RAY_ORIGIN_FACTOR: f32 = 0.5;

/// Extra reach of the floor ray beyond `SV_STEPSIZE` in units.
pub const FLOOR_MAX_DIST_MARGIN: f32 = 2.0;

/// Relative threshold under which a ray and a triangle are parallel.
///
/// The C code tested `a > -1e-6f && a < 1e-6f`.
pub const PARALLEL_EPSILON: f32 = 1e-6;

/// Hits closer than this are behind the ray origin (`t < 1e-6f`).
pub const MIN_RAY_DISTANCE: f32 = 1e-6;

/// Smallest `normal.y` of a **walkable** floor (`HULL-1`, the `0.7` of CS:GO).
///
/// Not a C constant: the C code accepted any face with `normal.y > 0` as floor,
/// so a 70° slope could be walked up. A face between [`WALL_NORMAL_Y_MAX`] and
/// this value is a steep slope: it is no floor, and the cylinder pass of
/// [`block_walls`] treats it as a wall.
pub const WALKABLE_NORMAL_Y_MIN: f32 = 0.7;

/// Faces with `|normal.y|` below this are solid for the cylinder pass of
/// [`block_walls`]: walls, steep slopes and overhangs (`HULL-1`).
pub const STEEP_NORMAL_Y_MAX: f32 = 0.7;

/// Radius of the floor support of the player, in units (`HULL-1`).
///
/// A flat floor counts under the player when it lies within this distance of the
/// axis, not only exactly under it, so the player can stand on the edge of a
/// ledge as in CS:GO. It is one unit below [`PLAYER_RADIUS`] on purpose: a wall
/// pushes the axis out to exactly one radius, and a surface that is only
/// touched by the hull must not hold the player up.
pub const FLOOR_SUPPORT_RADIUS: f32 = 15.0;

/// Sideways offset of the four extra head rays, in units (`HULL-1`).
pub const HEAD_RAY_SPREAD: f32 = 11.0;

/// Wall overlap a step-up destination may have before it is refused, in units.
pub const STEP_CLEARANCE_TOLERANCE: f32 = 1.0;

/// Extra thickness of the query boxes, so a triangle is never lost to a
/// boundary that f32 rounds differently on the two targets.
pub const GEOMETRIC_EPSILON: f32 = 0.001;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;

    const EPSILON: f32 = 1e-6;

    #[test]
    // Pinning the constants to the C baseline is the purpose of this test.
    #[allow(clippy::assertions_on_constants)]
    fn constants_match_the_frozen_c_values() {
        assert_eq!(SV_STEPSIZE, 18.0);
        assert_eq!(PLAYER_RADIUS, 16.0);
        assert_eq!(WALL_NORMAL_Y_MAX, 0.3);
        assert_eq!(STEP_UP_AHEAD_DIST, 20.0);
        assert_eq!(STEP_UP_RAY_MARGIN, 2.0);
        assert_eq!(STEP_UP_NORMAL_Y_MIN, 0.95);
        assert_eq!(CEILING_NORMAL_Y_MAX, -0.7);
        assert_eq!(CROUCH_HEIGHT_STAND, 72.0);
        assert_eq!(CROUCH_HEIGHT_DUCK, 36.0);
        assert_eq!(FLOOR_RAY_ORIGIN_FACTOR, 0.5);
        assert_eq!(FLOOR_MAX_DIST_MARGIN, 2.0);
    }

    #[test]
    fn ray_triangle_hits_the_middle_of_a_triangle() {
        let vertex0 = Vec3::new(0.0, 0.0, 0.0);
        let vertex1 = Vec3::new(1.0, 0.0, 0.0);
        let vertex2 = Vec3::new(0.0, 1.0, 0.0);
        let hit = ray_triangle(
            Vec3::new(0.25, 0.25, 5.0),
            Vec3::new(0.0, 0.0, -1.0),
            vertex0,
            vertex1,
            vertex2,
        )
        .expect("the ray must hit the triangle");
        assert!((hit.t - 5.0).abs() <= EPSILON, "t = {}", hit.t);
        assert!(
            (hit.normal.z - 1.0).abs() <= EPSILON,
            "normal = {:?}",
            hit.normal
        );
    }

    #[test]
    fn ray_triangle_misses_outside_and_behind() {
        let vertex0 = Vec3::new(0.0, 0.0, 0.0);
        let vertex1 = Vec3::new(1.0, 0.0, 0.0);
        let vertex2 = Vec3::new(0.0, 1.0, 0.0);
        // Outside the triangle.
        assert!(ray_triangle(
            Vec3::new(0.75, 0.75, 5.0),
            Vec3::new(0.0, 0.0, -1.0),
            vertex0,
            vertex1,
            vertex2,
        )
        .is_none());
        // The triangle is behind the origin.
        assert!(ray_triangle(
            Vec3::new(0.25, 0.25, 5.0),
            Vec3::new(0.0, 0.0, 1.0),
            vertex0,
            vertex1,
            vertex2,
        )
        .is_none());
        // Parallel ray.
        assert!(ray_triangle(
            Vec3::new(0.25, 0.25, 5.0),
            Vec3::new(1.0, 0.0, 0.0),
            vertex0,
            vertex1,
            vertex2,
        )
        .is_none());
    }
}
