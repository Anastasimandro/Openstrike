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

//! Collision queries of the map: floor, walls, step-up and ceiling.
//!
//! This is the port of `legacy-c/src/physics/collision.c` (task `M-5`), with
//! one deliberate change: every query asks the
//! [`Broadphase`](super::Broadphase) grid for the triangles near the player
//! instead of walking the whole map. The C design itself is kept, including the
//! failure history documented in `03_CODIGO_MAP.md` A.5:
//!
//! - the floor is a single downward ray, and only faces with `normal.y > 0`
//!   count;
//! - walls are measured with a ray along **−normal**: that distance is the real
//!   perpendicular distance to the plane, whatever the velocity angle, so
//!   neither the "ray along the velocity" nor the "clamped trim" design of the
//!   legacy failures is repeated;
//! - a wall pushes the player out perpendicular to itself at 16 units and then
//!   slides the velocity along the wall; in a corner each wall is corrected
//!   separately;
//! - step-up only climbs **flat** steps (`normal.y >= 0.95`): a ramp is
//!   resolved by the floor snap of `M-6`, not by step-up;
//! - [`resolve_penetration`] is the "am I inside something?" query of `M-6d`
//!   (finding F-32): it pushes a box that overlaps the map out through the
//!   nearest face. The tick never calls it, because the frozen traces depend on
//!   the C behaviour; the caller decides when a spawn or a teleport needs it.
//!
//! The queries allocate nothing, so they can run inside the 64 Hz tick
//! (`04_REFERENCIA_C99.md` §4). Square roots go through
//! [`crate::math::sqrt`], so Windows and Linux give bit-identical results.

#![allow(clippy::missing_const_for_fn)]
// The ray maths mirrors the frozen C operation by operation so that the golden
// traces stay bit-identical: FMA (`mul_add`) rounds differently (see `math`).
#![allow(clippy::suboptimal_flops)]

use super::broadphase::{Broadphase, Tri};
use super::{
    CEILING_NORMAL_Y_MAX, CEILING_RAY_MARGIN, CROUCH_HEIGHT_STAND, FLOOR_MAX_DIST_MARGIN,
    FLOOR_RAY_ORIGIN_FACTOR, GEOMETRIC_EPSILON, MIN_RAY_DISTANCE, PARALLEL_EPSILON, PLAYER_RADIUS,
    STEP_UP_AHEAD_DIST, STEP_UP_MIN_DELTA, STEP_UP_NORMAL_Y_MIN, STEP_UP_RAY_MARGIN, SV_STEPSIZE,
    WALL_NORMAL_Y_MAX,
};
use crate::math::Vec3;

/// Height of the upper wall ray above the feet, and the drop of the lower one.
const WALL_RAY_EDGE_OFFSET: f32 = 2.0;

/// Share of the box height where the middle wall ray samples the box.
const WALL_RAY_MIDDLE_SHARE: f32 = 0.5;

/// Smallest horizontal speed that can hit a wall, in units per second.
const MIN_WALL_SPEED: f32 = 0.001;

/// Smallest horizontal direction length that step-up accepts.
const MIN_STEP_DIRECTION: f32 = 0.001;

/// Half-width of the wall query box: two pushes plus a margin.
///
/// The C code scanned the whole map. A correction moves the player at most
/// [`PLAYER_RADIUS`] per wall, so two pushes cover a corner; the extra unit is
/// the safety margin of [`GEOMETRIC_EPSILON`]-style rounding.
const WALL_QUERY_REACH: f32 = 2.0 * PLAYER_RADIUS + 1.0;

/// Vertical reach of the wall query box: one radius plus the largest vertical
/// share of a push (`|normal.y| < 0.3` over [`PLAYER_RADIUS`]).
const WALL_QUERY_VERTICAL: f32 = PLAYER_RADIUS + 2.0 * WALL_NORMAL_Y_MAX * PLAYER_RADIUS + 1.0;

/// Maximum wall candidates one query sorts.
///
/// A 33 × 110 × 33-unit box on a map within the `MAP_MAX_*` limits holds a
/// handful of triangles; the bound is documented in `M-5` §12 and reported as
/// a finding instead of dropping triangles silently. The wall candidates are
/// sorted so they reach the corrections in map order, as the C loop did.
const BLOCK_MAX_CANDIDATES: usize = 1024;

/// Corrections one [`resolve_penetration`] call applies: a corner needs one per
/// face, and a floor under a ceiling needs one each.
const PENETRATION_MAX_ITERATIONS: u8 = 4;

/// Half-width of the penetration query box.
///
/// Only a face the box **straddles** can be resolved, so every hit point of a
/// correction lies inside the box AABB expanded by one radius; the extra unit is
/// the rounding margin of the other queries.
const PENETRATION_QUERY_REACH: f32 = PLAYER_RADIUS + 1.0;

/// A ray–triangle intersection: distance and normalised normal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RayHit {
    /// Distance along the direction, in units of its length.
    pub t: f32,
    /// Normalised normal of the triangle.
    pub normal: Vec3,
}

/// Result of a floor query (`FloorHit` in the C code).
///
/// The default value is the C zeroed result: no hit at height 0 with a zero
/// normal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FloorHit {
    /// True when a floor was found under the player.
    pub hit: bool,
    /// Height of the floor, where the feet rest.
    pub y: f32,
    /// Normal of the surface, pointing up.
    pub normal: Vec3,
}

/// The nearest triangle a ray hits, with its index in map order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClosestHit {
    /// Index of the triangle, in map order.
    pub triangle: u32,
    /// Distance along the normalised direction, in units.
    pub t: f32,
    /// Normalised normal of the triangle.
    pub normal: Vec3,
}

/// A positional correction found by [`resolve_penetration`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Penetration {
    /// Total displacement applied to the feet, along the face normals.
    pub push: Vec3,
    /// Corrections applied; more than one when the box was in a corner.
    pub corrections: u8,
    /// Triangles the query examined, which the test bounds (`M-6d` §6).
    pub triangles: u32,
}

/// Möller–Trumbore: intersection of a ray and a triangle.
///
/// The C `collision_ray_triangulo` is generalised on purpose: it accepts a
/// triangle of any orientation and returns `t` plus the normalised normal, so
/// the caller filters by orientation (floor `normal.y > 0`, wall
/// `|normal.y| < 0.3`, ceiling `normal.y < -0.7`). `dir` is not normalised,
/// so `t` is measured in units of its length, exactly as in C.
///
/// Returns `None` for a parallel ray, a miss outside the triangle and an
/// intersection behind the origin (`t < 1e-6`).
#[must_use]
pub fn ray_triangle(
    orig: Vec3,
    dir: Vec3,
    vertex0: Vec3,
    vertex1: Vec3,
    vertex2: Vec3,
) -> Option<RayHit> {
    let first_edge = vertex1.sub(vertex0);
    let second_edge = vertex2.sub(vertex0);

    // Parallel test.
    let dir_cross_second = dir.cross(second_edge);
    let determinant = first_edge.dot(dir_cross_second);
    if determinant > -PARALLEL_EPSILON && determinant < PARALLEL_EPSILON {
        return None;
    }

    let scale = 1.0 / determinant;
    let origin_delta = orig.sub(vertex0);
    let u = scale * origin_delta.dot(dir_cross_second);
    if u < 0.0 || u > 1.0 {
        return None;
    }

    let first_cross_delta = origin_delta.cross(first_edge);
    let v = scale * dir.dot(first_cross_delta);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }

    let t = scale * second_edge.dot(first_cross_delta);
    if t < MIN_RAY_DISTANCE {
        return None;
    }

    Some(RayHit {
        t,
        normal: first_edge.cross(second_edge).normalize(),
    })
}

/// The nearest triangle a ray hits, through the grid.
///
/// `dir` may have any non-zero length and `max_t` is measured in world units;
/// the direction is normalised here, so `t` is a world distance. On two hits
/// at exactly the same distance the lower triangle index wins, which is the
/// triangle the brute-force loop reaches first (`8b-1` relies on the same
/// order).
#[must_use]
pub fn closest_hit(
    broadphase: &Broadphase,
    orig: Vec3,
    dir: Vec3,
    max_t: f32,
) -> Option<ClosestHit> {
    let length = dir.length();
    if length <= 0.0 || !length.is_finite() || max_t <= 0.0 || !max_t.is_finite() {
        return None;
    }
    let direction = dir.scale(1.0 / length);
    let mut best: Option<ClosestHit> = None;
    broadphase.for_each_on_ray(orig, direction, max_t, |index, triangle| {
        let Some(hit) = ray_triangle(orig, direction, triangle.v0, triangle.v1, triangle.v2) else {
            return true;
        };
        if hit.t > max_t {
            return true;
        }
        let better = best.is_none_or(|current| {
            hit.t < current.t || (hit.t <= current.t && index < current.triangle)
        });
        if better {
            best = Some(ClosestHit {
                triangle: index,
                t: hit.t,
                normal: hit.normal,
            });
        }
        true
    });
    best
}

/// Finds the floor under the player with one downward ray.
///
/// The ray starts at half the box height above the feet (inside the box, so it
/// cannot catch a surface above the player) and reaches
/// `SV_STEPSIZE` below the feet, plus a margin. Only faces with
/// `normal.y > 0` are floors: ceilings and walls are ignored.
#[must_use]
pub fn detect_floor(broadphase: &Broadphase, pos: Vec3, crouch_height: f32) -> FloorHit {
    let mut result = FloorHit::default();
    if broadphase.is_empty() {
        return result;
    }

    let origin_offset = crouch_height * FLOOR_RAY_ORIGIN_FACTOR;
    let max_dist = origin_offset + SV_STEPSIZE + FLOOR_MAX_DIST_MARGIN;
    let orig = Vec3::new(pos.x, pos.y + origin_offset, pos.z);
    let dir = Vec3::new(0.0, -1.0, 0.0);

    // Only triangles that overlap the ray slab can be hit, and the hit point is
    // inside the triangle AABB.
    let mins = Vec3::new(
        pos.x - GEOMETRIC_EPSILON,
        orig.y - max_dist - GEOMETRIC_EPSILON,
        pos.z - GEOMETRIC_EPSILON,
    );
    let maxs = Vec3::new(
        pos.x + GEOMETRIC_EPSILON,
        orig.y + GEOMETRIC_EPSILON,
        pos.z + GEOMETRIC_EPSILON,
    );

    let mut best_t = max_dist;
    let mut best_index = u32::MAX;
    broadphase.for_each_in_aabb(mins, maxs, |index, triangle| {
        let Some(hit) = ray_triangle(orig, dir, triangle.v0, triangle.v1, triangle.v2) else {
            return true;
        };
        if hit.normal.y <= 0.0 {
            return true;
        }
        // The C loop kept the first hit in face order on a tie; here the
        // lower triangle index is that first hit.
        let tie = result.hit && hit.t <= best_t && index < best_index;
        if hit.t < best_t || tie {
            best_t = hit.t;
            best_index = index;
            result.hit = true;
            result.y = orig.y - hit.t;
            result.normal = hit.normal;
        }
        true
    });
    result
}

/// Pushes the player out of the walls it is moving into, and slides.
///
/// For every candidate triangle with `|normal.y| < 0.3` and a velocity
/// pointing into it, a ray is cast along **−normal** from three heights of the
/// box. A hit closer than [`PLAYER_RADIUS`] pushes the player out
/// perpendicular to the wall and removes the velocity component into it, so the
/// player slides along the wall; in a corner each wall is corrected
/// separately. Returns `true` when it corrected something.
pub fn block_walls(
    broadphase: &Broadphase,
    pos: &mut Vec3,
    vel: &mut Vec3,
    _dt: f32,
    crouch_height: f32,
) -> bool {
    if broadphase.is_empty() {
        return false;
    }
    let horizontal_speed = Vec3::new(vel.x, 0.0, vel.z).length();
    if horizontal_speed < MIN_WALL_SPEED {
        return false;
    }

    // The candidate box covers the two pushes of a corner plus a margin.
    let mins = Vec3::new(
        pos.x - WALL_QUERY_REACH,
        pos.y - WALL_QUERY_VERTICAL,
        pos.z - WALL_QUERY_REACH,
    );
    let maxs = Vec3::new(
        pos.x + WALL_QUERY_REACH,
        pos.y + crouch_height + WALL_QUERY_VERTICAL,
        pos.z + WALL_QUERY_REACH,
    );
    let mut candidates = [0_u32; BLOCK_MAX_CANDIDATES];
    let mut gathered = 0_usize;
    broadphase.for_each_in_aabb(mins, maxs, |index, _triangle| {
        if let Some(slot) = candidates.get_mut(gathered) {
            *slot = index;
            gathered += 1;
        }
        gathered < BLOCK_MAX_CANDIDATES
    });

    // The C loop reached the walls in map order, so sort the candidates: two
    // pushes of a corner do not commute in general.
    if let Some(gathered_slice) = candidates.get_mut(..gathered) {
        gathered_slice.sort_unstable();
    }
    let sorted: &[u32] = candidates.get(..gathered).unwrap_or(&[]);

    let mut corrected = false;
    for &index in sorted {
        let Some(triangle) = broadphase.triangle(index) else {
            continue;
        };
        // Floors, ceilings and ramps are not walls.
        if triangle.normal.y.abs() >= WALL_NORMAL_Y_MAX {
            continue;
        }
        // Moving away from this wall: nothing to block.
        let into = vel.dot(triangle.normal);
        if into >= 0.0 {
            continue;
        }

        // Ray from the player towards the wall, opposite to its normal: the
        // distance is the real perpendicular one. Three heights keep a tall
        // box from passing over a low one.
        let heights = [
            pos.y + WALL_RAY_EDGE_OFFSET,
            pos.y + crouch_height * WALL_RAY_MIDDLE_SHARE,
            pos.y + crouch_height - WALL_RAY_EDGE_OFFSET,
        ];
        let ray_direction = Vec3::new(-triangle.normal.x, -triangle.normal.y, -triangle.normal.z);
        for height in heights {
            let orig = Vec3::new(pos.x, height, pos.z);
            let Some(hit) =
                ray_triangle(orig, ray_direction, triangle.v0, triangle.v1, triangle.v2)
            else {
                continue;
            };
            // `t >= RADIO_JUGADOR` is the C boundary: already outside.
            if hit.t >= PLAYER_RADIUS {
                continue;
            }
            let deficit = PLAYER_RADIUS - hit.t;
            *pos = pos.add(triangle.normal.scale(deficit));
            *vel = vel.sub(triangle.normal.scale(into));
            corrected = true;
            break;
        }
    }
    corrected
}

/// Pushes a box that overlaps the map out through the nearest face.
///
/// Finding F-32: [`block_walls`] returns before doing anything when the player
/// is not moving, so a spawn inside geometry is never corrected. This is the
/// missing "am I inside something?" step. It is **not** part of the tick: the
/// fourteen golden traces depend on the frozen C behaviour, so the caller
/// decides when to run it (`M-9`, on spawn and on every teleport).
///
/// The box is `x ± PLAYER_RADIUS`, `y .. y + crouch_height`, `z ± PLAYER_RADIUS`.
/// Only a face the box **straddles** counts: the box must have geometry on both
/// sides of the face plane. That is what keeps the correction bounded and safe —
/// a long probe would also reach the far face of a thin brush and push a player
/// standing next to it straight through. With the straddle rule the depth is
/// measured with the convention of [`block_walls`]:
///
/// - a wall (`|normal.y| < 0.3`) must keep its axis one radius away from the
///   face, so the depth is `PLAYER_RADIUS - distance`, between 0 and `2 ·
///   PLAYER_RADIUS`; a box whose axis sits on the face needs exactly one radius;
/// - a floor (`normal.y >= 0.3`) is crossed when the feet are below its plane and
///   the top of the box above it, and a ceiling (`normal.y <= -0.3`) the other way
///   round; there the box has no extent behind the face, so the depth is the
///   distance from the feet (or from the top) to the plane.
///
/// The push goes along the face normal, i.e. towards the free side, which is the
/// side the normal points to; on a thin face it may leave through either side,
/// and that is why the caller uses this only on a spawn or a teleport. The
/// smallest depth wins and the lowest triangle index breaks a tie, as in every
/// other query. In a corner one push is not enough, so the query repeats up to
/// [`PENETRATION_MAX_ITERATIONS`] times and returns the total.
///
/// A box buried deeper than one radius inside a face is a map error: it no longer
/// straddles the face, so it is left alone rather than tunnelled through. A box
/// in the open returns `None`, and nothing is allocated (`D-38`).
#[must_use]
pub fn resolve_penetration(
    pos: Vec3,
    crouch_height: f32,
    broadphase: &Broadphase,
) -> Option<Penetration> {
    let usable = pos.x.is_finite()
        && pos.y.is_finite()
        && pos.z.is_finite()
        && crouch_height.is_finite()
        && crouch_height > 0.0;
    if broadphase.is_empty() || !usable {
        return None;
    }

    let mut current = pos;
    let mut result = Penetration::default();
    for _ in 0..PENETRATION_MAX_ITERATIONS {
        let Some((depth, normal)) =
            smallest_face_depth(current, crouch_height, broadphase, &mut result.triangles)
        else {
            break;
        };
        let step = normal.scale(depth);
        current = current.add(step);
        result.push = result.push.add(step);
        result.corrections = result.corrections.saturating_add(1);
    }

    if result.corrections == 0 {
        None
    } else {
        Some(result)
    }
}

/// The face the box crosses the least, with its normal.
fn smallest_face_depth(
    pos: Vec3,
    crouch_height: f32,
    broadphase: &Broadphase,
    examined: &mut u32,
) -> Option<(f32, Vec3)> {
    let reach = PENETRATION_QUERY_REACH;
    let mins = Vec3::new(pos.x - reach, pos.y - reach, pos.z - reach);
    let maxs = Vec3::new(pos.x + reach, pos.y + crouch_height + reach, pos.z + reach);

    let mut best: Option<(f32, Vec3, u32)> = None;
    broadphase.for_each_in_aabb(mins, maxs, |index, triangle| {
        *examined = examined.saturating_add(1);
        let depth = face_penetration(pos, crouch_height, triangle);
        // A face that is touched but not crossed is not a correction.
        if depth <= GEOMETRIC_EPSILON {
            return true;
        }
        let better = match best {
            None => true,
            Some((current, _, current_index)) => {
                depth < current || (depth <= current && index < current_index)
            }
        };
        if better {
            best = Some((depth, triangle.normal, index));
        }
        true
    });
    best.map(|(depth, normal, _)| (depth, normal))
}

/// How deep the box crosses one face, measured along its normal.
///
/// The probes start just behind the box face, so a box that is only touching the
/// face still reports zero instead of being missed by the `t < 1e-6` rule of
/// [`ray_triangle`]: the ray therefore returns the distance of the *box* to the
/// face, not of its axis alone. A face the box does not straddle returns zero.
fn face_penetration(pos: Vec3, crouch_height: f32, triangle: &Tri) -> f32 {
    let normal = triangle.normal;
    if normal.y.abs() < WALL_NORMAL_Y_MAX {
        // A wall keeps the axis one radius away from its plane; only a box that
        // straddles the face can be resolved, so the box spans the plane.
        let backstep = PLAYER_RADIUS + GEOMETRIC_EPSILON;
        let heights = [
            pos.y + WALL_RAY_EDGE_OFFSET,
            pos.y + crouch_height * WALL_RAY_MIDDLE_SHARE,
            pos.y + crouch_height - WALL_RAY_EDGE_OFFSET,
        ];
        let mut deepest = 0.0_f32;
        for height in heights {
            let orig = Vec3::new(pos.x, height, pos.z).sub(normal.scale(backstep));
            let Some(hit) = ray_triangle(orig, normal, triangle.v0, triangle.v1, triangle.v2)
            else {
                continue;
            };
            // Signed distance of the axis to the face: negative is inside.
            let distance = backstep - hit.t;
            if distance <= -PLAYER_RADIUS || distance >= PLAYER_RADIUS {
                continue;
            }
            let depth = PLAYER_RADIUS - distance;
            if depth > deepest {
                deepest = depth;
            }
        }
        return deepest;
    }

    if normal.y > 0.0 {
        // A floor is crossed when the feet are below its plane and the top of the
        // box is above it.
        let orig = pos.sub(normal.scale(GEOMETRIC_EPSILON));
        let Some(hit) = ray_triangle(orig, normal, triangle.v0, triangle.v1, triangle.v2) else {
            return 0.0;
        };
        let depth = hit.t - GEOMETRIC_EPSILON;
        return if depth >= crouch_height { 0.0 } else { depth };
    }

    // A ceiling is crossed when the top of the box is above its plane and its feet
    // are below it.
    let top = Vec3::new(pos.x, pos.y + crouch_height, pos.z);
    let orig = top.sub(normal.scale(GEOMETRIC_EPSILON));
    let Some(hit) = ray_triangle(orig, normal, triangle.v0, triangle.v1, triangle.v2) else {
        return 0.0;
    };
    let depth = hit.t - GEOMETRIC_EPSILON;
    if depth >= crouch_height {
        0.0
    } else {
        depth
    }
}

/// Climbs a flat step of up to [`SV_STEPSIZE`] units.
///
/// Called only after [`block_walls`] corrected something, and only when the
/// player was on the ground at the start of the tick (`M-6` keeps that order).
/// A ray is cast down from ahead of the player and above the maximum step; the
/// player moves to the probed point, which is on the step surface.
///
/// `crouch_height` is kept for the API of the C function, which also did not
/// use it here.
pub fn try_step_up(
    broadphase: &Broadphase,
    pos: &mut Vec3,
    wish_dir: Vec3,
    on_ground_before: bool,
    _crouch_height: f32,
) -> bool {
    if broadphase.is_empty() || !on_ground_before {
        return false;
    }

    let horizontal = Vec3::new(wish_dir.x, 0.0, wish_dir.z);
    let length = horizontal.length();
    if length < MIN_STEP_DIRECTION {
        return false;
    }
    let direction = horizontal.scale(1.0 / length);

    let orig = Vec3::new(
        pos.x + direction.x * STEP_UP_AHEAD_DIST,
        pos.y + SV_STEPSIZE + STEP_UP_RAY_MARGIN,
        pos.z + direction.z * STEP_UP_AHEAD_DIST,
    );
    let down = Vec3::new(0.0, -1.0, 0.0);
    let max_t = SV_STEPSIZE + 2.0 * STEP_UP_RAY_MARGIN;

    let mut best: Option<(f32, Vec3, u32)> = None;
    broadphase.for_each_on_ray(orig, down, max_t, |index, triangle| {
        let Some(hit) = ray_triangle(orig, down, triangle.v0, triangle.v1, triangle.v2) else {
            return true;
        };
        if hit.normal.y <= 0.0 {
            return true;
        }
        let better = best.is_none_or(|(current, _, current_index)| {
            hit.t < current || (hit.t <= current && index < current_index)
        });
        if better {
            best = Some((hit.t, hit.normal, index));
        }
        true
    });

    let Some((distance, normal, _index)) = best else {
        return false;
    };
    // A ramp is not a step: it is resolved by the floor snap of `M-6`.
    if normal.y < STEP_UP_NORMAL_Y_MIN {
        return false;
    }

    let ground_y = orig.y - distance;
    let delta_y = ground_y - pos.y;
    if delta_y > STEP_UP_MIN_DELTA && delta_y <= SV_STEPSIZE {
        pos.x = orig.x;
        pos.y = ground_y;
        pos.z = orig.z;
        return true;
    }
    false
}

/// True when there is a ceiling close above the player.
///
/// A ray goes up from the top of the current box; a face with
/// `normal.y < -0.7` closer than the distance to the standing height (plus a
/// margin) blocks standing up. `M-6` uses it before starting the crouch
/// transition to standing.
#[must_use]
pub fn ceiling_blocked(broadphase: &Broadphase, pos: Vec3, crouch_height: f32) -> bool {
    if broadphase.is_empty() {
        return false;
    }
    let max_dist = (CROUCH_HEIGHT_STAND - crouch_height) + CEILING_RAY_MARGIN;
    if max_dist <= 0.0 {
        return false;
    }
    let orig = Vec3::new(pos.x, pos.y + crouch_height, pos.z);
    let up = Vec3::new(0.0, 1.0, 0.0);

    let mut blocked = false;
    broadphase.for_each_on_ray(orig, up, max_dist, |_index, triangle| {
        let Some(hit) = ray_triangle(orig, up, triangle.v0, triangle.v1, triangle.v2) else {
            return true;
        };
        if hit.normal.y < CEILING_NORMAL_Y_MAX && hit.t < max_dist {
            blocked = true;
            return false;
        }
        true
    });
    blocked
}
