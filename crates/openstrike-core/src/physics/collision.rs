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
//! - the **hull pass** (`HULL-1`) fixes what the ray design cannot see, and is
//!   layered on top of the C behaviour so the fourteen golden traces stay
//!   identical: a wall pass against the real cylinder
//!   ([`block_walls`] second pass: convex corners, wall ends and walls between
//!   the three ray heights), a floor that also counts under the rim of the
//!   player ([`detect_floor_swept`]: ledges), a walkable-slope limit
//!   ([`WALKABLE_NORMAL_Y_MIN`]), a head test ([`block_ceiling`]), a floor ray
//!   long enough for a fast fall and a step-up that refuses a destination
//!   without room ([`try_step_up`]);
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
    FLOOR_RAY_ORIGIN_FACTOR, FLOOR_SUPPORT_RADIUS, GEOMETRIC_EPSILON, HEAD_RAY_SPREAD,
    MIN_RAY_DISTANCE, PARALLEL_EPSILON, PLAYER_RADIUS, STEEP_NORMAL_Y_MAX,
    STEP_CLEARANCE_TOLERANCE, STEP_UP_AHEAD_DIST, STEP_UP_MIN_DELTA, STEP_UP_NORMAL_Y_MIN,
    STEP_UP_RAY_MARGIN, SV_STEPSIZE, WALKABLE_NORMAL_Y_MIN, WALL_NORMAL_Y_MAX,
};
use crate::math::{sqrt, Vec3};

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
/// handful of triangles; the bound is documented in `M-5` §12. A gather that
/// reaches the bound is reported through [`block_walls_checked`] and
/// [`super::PhysPlayer::wall_overflows`] (`HULL-2`), never dropped silently. The
/// wall candidates are sorted so they reach the corrections in map order, as the
/// C loop did.
pub const BLOCK_MAX_CANDIDATES: usize = 1024;

/// Corrections one [`resolve_penetration`] call applies: a corner needs one per
/// face, and a floor under a ceiling needs one each.
const PENETRATION_MAX_ITERATIONS: u8 = 4;

/// Half-width of the penetration query box.
///
/// Only a face the box **straddles** can be resolved, so every hit point of a
/// correction lies inside the box AABB expanded by one radius; the extra unit is
/// the rounding margin of the other queries.
const PENETRATION_QUERY_REACH: f32 = PLAYER_RADIUS + 1.0;

/// Vertices a triangle keeps after it is clipped by the two planes of a slab.
const POLYGON_MAX: usize = 5;

/// Smallest doubled area, in square units, for a projected polygon to count as
/// a surface the axis can be inside of; a vertical wall projects to a line.
const MIN_INSIDE_AREA: f32 = 1.0;

/// Distance under which the axis is "on" a polygon, so the push direction
/// falls back to the face normal.
const ON_SURFACE_DISTANCE: f32 = 1e-4;

/// Ceiling faces for the head rays: anything that faces down by this much.
const HEAD_NORMAL_Y_MAX: f32 = -0.3;

/// Gap left between the head and the ceiling after a bump, in units.
const HEAD_GAP: f32 = 0.01;

/// How far below the old top of the box the head rays start, in units.
const HEAD_RAY_INSET: f32 = 1.0;

/// Margin added to the origin of a floor ray that follows a fast fall, in units.
const FALL_RAY_MARGIN: f32 = 1.0;

/// A convex polygon of at most [`POLYGON_MAX`] vertices, kept on the stack.
#[derive(Clone, Copy)]
struct Polygon {
    points: [Vec3; POLYGON_MAX],
    len: usize,
}

impl Polygon {
    const EMPTY: Self = Self {
        points: [Vec3::ZERO; POLYGON_MAX],
        len: 0,
    };

    fn from_triangle(triangle: &Tri) -> Self {
        let mut polygon = Self::EMPTY;
        polygon.push(triangle.v0);
        polygon.push(triangle.v1);
        polygon.push(triangle.v2);
        polygon
    }

    fn push(&mut self, point: Vec3) {
        if let Some(slot) = self.points.get_mut(self.len) {
            *slot = point;
            self.len += 1;
        }
    }

    fn point(&self, index: usize) -> Vec3 {
        self.points.get(index).copied().unwrap_or(Vec3::ZERO)
    }

    /// Sutherland–Hodgman against `y >= bound` (or `y <= bound`).
    fn clip_height(&self, bound: f32, keep_above: bool) -> Self {
        let mut clipped = Self::EMPTY;
        for index in 0..self.len {
            let from = self.point(index);
            let to = self.point((index + 1) % self.len);
            let side_from = if keep_above {
                from.y - bound
            } else {
                bound - from.y
            };
            let side_to = if keep_above {
                to.y - bound
            } else {
                bound - to.y
            };
            let from_in = side_from >= 0.0;
            let to_in = side_to >= 0.0;
            if from_in {
                clipped.push(from);
            }
            if from_in != to_in {
                let share = side_from / (side_from - side_to);
                clipped.push(from.add(to.sub(from).scale(share)));
            }
        }
        clipped
    }
}

/// The closest point of a polygon to the axis, seen from above.
#[derive(Clone, Copy)]
struct HorizontalGap {
    /// Closest point on the polygon in `x`, `z`; the axis itself when inside.
    closest: (f32, f32),
    /// Distance from the axis to it, 0 when the axis is inside.
    distance: f32,
    /// True when the axis lies inside the projected polygon.
    inside: bool,
}

/// Closest point of the segment `from`–`to` to `(x, z)`, on the XZ plane.
fn closest_on_segment(from: Vec3, to: Vec3, x: f32, z: f32) -> (f32, f32) {
    let edge_x = to.x - from.x;
    let edge_z = to.z - from.z;
    let length_sq = edge_x * edge_x + edge_z * edge_z;
    if length_sq <= 0.0 {
        return (from.x, from.z);
    }
    let share = (((x - from.x) * edge_x + (z - from.z) * edge_z) / length_sq).clamp(0.0, 1.0);
    (from.x + edge_x * share, from.z + edge_z * share)
}

/// Distance and closest point from `(x, z)` to a polygon seen from above.
fn horizontal_gap(polygon: &Polygon, x: f32, z: f32) -> Option<HorizontalGap> {
    if polygon.len == 0 {
        return None;
    }
    let mut best_sq = f32::MAX;
    let mut best = (x, z);
    let mut has_positive = false;
    let mut has_negative = false;
    let mut doubled_area = 0.0_f32;
    for index in 0..polygon.len {
        let from = polygon.point(index);
        let to = polygon.point((index + 1) % polygon.len);
        let (cx, cz) = closest_on_segment(from, to, x, z);
        let distance_sq = (x - cx) * (x - cx) + (z - cz) * (z - cz);
        if distance_sq < best_sq {
            best_sq = distance_sq;
            best = (cx, cz);
        }
        let side = (to.x - from.x) * (z - from.z) - (to.z - from.z) * (x - from.x);
        if side > GEOMETRIC_EPSILON {
            has_positive = true;
        } else if side < -GEOMETRIC_EPSILON {
            has_negative = true;
        }
        doubled_area += from.x * to.z - from.z * to.x;
    }
    let inside =
        polygon.len >= 3 && doubled_area.abs() > MIN_INSIDE_AREA && !(has_positive && has_negative);
    if inside {
        return Some(HorizontalGap {
            closest: (x, z),
            distance: 0.0,
            inside: true,
        });
    }
    Some(HorizontalGap {
        closest: best,
        distance: sqrt(best_sq),
        inside: false,
    })
}

/// A horizontal push the cylinder pass found against one face.
#[derive(Clone, Copy)]
struct WallContact {
    /// Unit direction of the push on the XZ plane.
    dir_x: f32,
    dir_z: f32,
    /// How far the axis has to move along it, in units.
    depth: f32,
}

/// Where the cylinder of the player overlaps one wall-like face.
///
/// The box is a vertical cylinder of radius [`PLAYER_RADIUS`]. The face is cut to
/// the height range the three wall rays sample (two units above the feet to two
/// below the head) and the closest point of what is left to the axis is found on
/// the XZ plane, so a convex corner, the end of a wall or a thin ledge between
/// the three ray heights all count, which the rays of [`block_walls`] cannot see.
/// Only faces with `|normal.y| < STEEP_NORMAL_Y_MAX` are solid sideways: floors
/// and ceilings are not, and a steep slope is a wall.
fn wall_contact(triangle: &Tri, pos: Vec3, crouch_height: f32) -> Option<WallContact> {
    let normal = triangle.normal;
    if normal.y.abs() >= STEEP_NORMAL_Y_MAX || normal.dot(normal) < 0.5 {
        return None;
    }
    let low = pos.y + WALL_RAY_EDGE_OFFSET;
    let high = pos.y + crouch_height - WALL_RAY_EDGE_OFFSET;
    if high <= low || triangle.maxs.y < low || triangle.mins.y > high {
        return None;
    }
    // Cheap reject on the triangle AABB before cutting anything.
    let near_x = (triangle.mins.x - pos.x)
        .max(pos.x - triangle.maxs.x)
        .max(0.0);
    let near_z = (triangle.mins.z - pos.z)
        .max(pos.z - triangle.maxs.z)
        .max(0.0);
    if near_x * near_x + near_z * near_z >= PLAYER_RADIUS * PLAYER_RADIUS {
        return None;
    }
    // Only the free side of a face can be resolved: an axis behind its plane is
    // inside the solid (a player over a box it jumped onto, a spawn in a wall),
    // and pushing it "out" would drive it deeper. That is `resolve_penetration`.
    let middle = Vec3::new(pos.x, f32::midpoint(low, high), pos.z);
    if normal.dot(middle.sub(triangle.v0)) <= 0.0 {
        return None;
    }
    let polygon = Polygon::from_triangle(triangle)
        .clip_height(low, true)
        .clip_height(high, false);
    let gap = horizontal_gap(&polygon, pos.x, pos.z)?;

    let (dir_x, dir_z, distance) = if gap.inside || gap.distance <= ON_SURFACE_DISTANCE {
        // The axis is on the face: push along its horizontal normal.
        let length = sqrt(normal.x * normal.x + normal.z * normal.z);
        if length <= ON_SURFACE_DISTANCE {
            return None;
        }
        (normal.x / length, normal.z / length, 0.0)
    } else {
        (
            (pos.x - gap.closest.0) / gap.distance,
            (pos.z - gap.closest.1) / gap.distance,
            gap.distance,
        )
    };
    let depth = PLAYER_RADIUS - distance;
    if depth <= GEOMETRIC_EPSILON {
        return None;
    }
    Some(WallContact {
        dir_x,
        dir_z,
        depth,
    })
}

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
/// `SV_STEPSIZE` below the feet, plus a margin. Only **walkable** faces are
/// floors (`normal.y >= WALKABLE_NORMAL_Y_MIN`): ceilings, walls and steep
/// slopes are ignored. A floor under the rim of the player counts too, see
/// [`detect_floor_swept`].
#[must_use]
pub fn detect_floor(broadphase: &Broadphase, pos: Vec3, crouch_height: f32) -> FloorHit {
    detect_floor_swept(broadphase, pos, crouch_height, 0.0, true)
}

/// [`detect_floor`] for a tick in which the player fell `fall` units.
///
/// The plain ray reaches half the box height above the feet, so a player that
/// fell further than that in one tick (terminal velocity is 55 units per tick)
/// would end below a thin floor it crossed and never see it. The origin of the
/// ray is raised to where the feet were, which only changes anything for a fall
/// longer than the ray already reached: every normal tick is the C query.
///
/// Besides the ray under the axis, the floors under the rim of the player count
/// (`HULL-1`): the highest walkable floor within [`FLOOR_SUPPORT_RADIUS`] of the
/// axis that is not above the feet wins, so the player stands on the edge of a
/// ledge until the axis is more than that far beyond it. It replaces the ray
/// only when it is higher, which is when the ray found nothing or the lower
/// floor of a drop. `rim_support = false` turns that part off and leaves the
/// exact C query, which the golden traces pin.
#[must_use]
pub fn detect_floor_swept(
    broadphase: &Broadphase,
    pos: Vec3,
    crouch_height: f32,
    fall: f32,
    rim_support: bool,
) -> FloorHit {
    let mut result = FloorHit::default();
    if broadphase.is_empty() {
        return result;
    }
    let fall = if fall.is_finite() { fall.max(0.0) } else { 0.0 };

    let origin_offset = (crouch_height * FLOOR_RAY_ORIGIN_FACTOR).max(fall + FALL_RAY_MARGIN);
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
        if hit.normal.y < WALKABLE_NORMAL_Y_MIN {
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

    if !rim_support {
        return result;
    }
    if let Some((rim_y, rim_normal)) = rim_floor(broadphase, pos, orig.y - max_dist, fall) {
        if !result.hit || rim_y > result.y + GEOMETRIC_EPSILON {
            result.hit = true;
            result.y = rim_y;
            result.normal = rim_normal;
        }
    }
    result
}

/// The highest **flat** floor within [`FLOOR_SUPPORT_RADIUS`] of the axis that
/// the feet are not below, and its normal.
///
/// The closest point of each floor triangle to the axis is found on the XZ plane
/// and the height of the face is read at that point. Floors above the feet are
/// left to step-up: only a surface at the level of the feet (half a unit of
/// tolerance, plus what the player fell this tick, so a fast fall does not skip
/// it) or below holds the player up. Slopes are left to the ramp snap of the
/// tick: a ramp is supported where the axis is on it, and its uphill part must
/// not lift a player that lands on it, which is also what the C trace records.
fn rim_floor(broadphase: &Broadphase, pos: Vec3, lowest: f32, fall: f32) -> Option<(f32, Vec3)> {
    let top = pos.y + STEP_UP_MIN_DELTA + fall;
    let mins = Vec3::new(
        pos.x - FLOOR_SUPPORT_RADIUS,
        lowest - GEOMETRIC_EPSILON,
        pos.z - FLOOR_SUPPORT_RADIUS,
    );
    let maxs = Vec3::new(
        pos.x + FLOOR_SUPPORT_RADIUS,
        top + GEOMETRIC_EPSILON,
        pos.z + FLOOR_SUPPORT_RADIUS,
    );
    let mut best: Option<(f32, Vec3, u32)> = None;
    broadphase.for_each_in_aabb(mins, maxs, |index, triangle| {
        let normal = triangle.normal;
        if normal.y < STEP_UP_NORMAL_Y_MIN {
            return true;
        }
        let polygon = Polygon::from_triangle(triangle);
        let Some(gap) = horizontal_gap(&polygon, pos.x, pos.z) else {
            return true;
        };
        if gap.distance > FLOOR_SUPPORT_RADIUS {
            return true;
        }
        // Height of the face plane at the closest point.
        let (cx, cz) = gap.closest;
        let height = triangle.v0.y
            - (normal.x * (cx - triangle.v0.x) + normal.z * (cz - triangle.v0.z)) / normal.y;
        if height > top || height < lowest {
            return true;
        }
        let better = match best {
            None => true,
            Some((current, _, current_index)) => {
                height > current || (height >= current && index < current_index)
            }
        };
        if better {
            best = Some((height, normal, index));
        }
        true
    });
    best.map(|(height, normal, _)| (height, normal))
}

/// The lowest downward-facing face above `(x, z)`, as a height, looking up from
/// `from_y` for at most `max_t` units.
///
/// Five vertical rays — the axis and four at [`HEAD_RAY_SPREAD`] — so the edge of
/// a ceiling that only covers one side of the head is still seen.
fn lowest_ceiling_above(
    broadphase: &Broadphase,
    x: f32,
    z: f32,
    from_y: f32,
    max_t: f32,
) -> Option<f32> {
    let spread = HEAD_RAY_SPREAD;
    let offsets = [
        (0.0, 0.0),
        (spread, 0.0),
        (-spread, 0.0),
        (0.0, spread),
        (0.0, -spread),
    ];
    let up = Vec3::new(0.0, 1.0, 0.0);
    let mut lowest: Option<f32> = None;
    for (offset_x, offset_z) in offsets {
        let orig = Vec3::new(x + offset_x, from_y, z + offset_z);
        broadphase.for_each_on_ray(orig, up, max_t, |_index, triangle| {
            if triangle.normal.y >= HEAD_NORMAL_Y_MAX {
                return true;
            }
            let Some(hit) = ray_triangle(orig, up, triangle.v0, triangle.v1, triangle.v2) else {
                return true;
            };
            if hit.t > max_t {
                return true;
            }
            let height = from_y + hit.t;
            if lowest.is_none_or(|current| height < current) {
                lowest = Some(height);
            }
            true
        });
    }
    lowest
}

/// Stops the head against a ceiling while the player rises.
///
/// The C tick has no head collision: a jump under a low ceiling went through it,
/// and only the crouch checked what is above. `old_y` is the height of the feet
/// before this tick moved them. When the top of the box crossed a ceiling on the
/// way up, the feet are put one hundredth of a unit under it and the upward
/// velocity is cancelled, so the player falls back from there. Returns `true`
/// when it did.
pub fn block_ceiling(
    broadphase: &Broadphase,
    pos: &mut Vec3,
    vel: &mut Vec3,
    old_y: f32,
    crouch_height: f32,
) -> bool {
    if broadphase.is_empty() || vel.y <= 0.0 {
        return false;
    }
    let rise = pos.y - old_y;
    if rise <= 0.0 || !rise.is_finite() {
        return false;
    }
    let from_y = old_y + crouch_height - HEAD_RAY_INSET;
    let reach = rise + HEAD_RAY_INSET;
    let Some(ceiling_y) = lowest_ceiling_above(broadphase, pos.x, pos.z, from_y, reach) else {
        return false;
    };
    // Never push the player down: a head that already touches the ceiling stays.
    pos.y = (ceiling_y - crouch_height - HEAD_GAP).max(old_y);
    vel.y = 0.0;
    true
}

/// Pushes the player out of the walls it is moving into, and slides.
///
/// For every candidate triangle with `|normal.y| < 0.3` and a velocity
/// pointing into it, a ray is cast along **−normal** from three heights of the
/// box. A hit closer than [`PLAYER_RADIUS`] pushes the player out
/// perpendicular to the wall and removes the velocity component into it, so the
/// player slides along the wall; in a corner each wall is corrected
/// separately. Returns `true` when it corrected something.
///
/// Sets `*overflowed` when more candidates arrived than
/// [`BLOCK_MAX_CANDIDATES`]: the triangles past the cap are still dropped, but
/// the caller can count the tick instead of losing them unseen (`HULL-2`).
pub fn block_walls_checked(
    broadphase: &Broadphase,
    pos: &mut Vec3,
    vel: &mut Vec3,
    _dt: f32,
    crouch_height: f32,
    overflowed: &mut bool,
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
            return true;
        }
        *overflowed = true;
        false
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

    // Second pass: the real cylinder. It only acts where the rays above could
    // not see the wall, because after the first pass every face the axis
    // projects onto is already one radius away.
    corrected |= push_out_of_corners(sorted, broadphase, pos, vel, crouch_height);
    corrected
}

/// [`block_walls_checked`] without the overflow flag.
pub fn block_walls(
    broadphase: &Broadphase,
    pos: &mut Vec3,
    vel: &mut Vec3,
    dt: f32,
    crouch_height: f32,
) -> bool {
    let mut overflowed = false;
    block_walls_checked(broadphase, pos, vel, dt, crouch_height, &mut overflowed)
}

/// The cylinder pass of [`block_walls`]: pushes the axis out of the corner, the
/// wall end or the thin face that the three rays missed, and slides the
/// velocity along it. Each face is judged with [`wall_contact`] and is only
/// resolved while the player moves into it, as in the first pass.
fn push_out_of_corners(
    sorted: &[u32],
    broadphase: &Broadphase,
    pos: &mut Vec3,
    vel: &mut Vec3,
    crouch_height: f32,
) -> bool {
    let mut corrected = false;
    for &index in sorted {
        let Some(triangle) = broadphase.triangle(index) else {
            continue;
        };
        let Some(contact) = wall_contact(triangle, *pos, crouch_height) else {
            continue;
        };
        let into = vel.x * contact.dir_x + vel.z * contact.dir_z;
        if into >= 0.0 {
            continue;
        }
        pos.x += contact.dir_x * contact.depth;
        pos.z += contact.dir_z * contact.depth;
        vel.x -= contact.dir_x * into;
        vel.z -= contact.dir_z * into;
        corrected = true;
    }
    corrected
}

/// The deepest overlap, in units, between the cylinder at `pos` and the walls.
fn max_wall_overlap(broadphase: &Broadphase, pos: Vec3, crouch_height: f32) -> f32 {
    let mins = Vec3::new(pos.x - PLAYER_RADIUS, pos.y, pos.z - PLAYER_RADIUS);
    let maxs = Vec3::new(
        pos.x + PLAYER_RADIUS,
        pos.y + crouch_height,
        pos.z + PLAYER_RADIUS,
    );
    let mut deepest = 0.0_f32;
    broadphase.for_each_in_aabb(mins, maxs, |_index, triangle| {
        if let Some(contact) = wall_contact(triangle, pos, crouch_height) {
            deepest = deepest.max(contact.depth);
        }
        true
    });
    deepest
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
/// The destination is checked before the player moves there (`HULL-1`): the C
/// code only looked at the surface, so a step under a low ceiling or against a
/// wall right behind the ledge left the player inside the geometry. A step is
/// refused when a ceiling comes within `crouch_height` of it or a wall overlaps
/// the cylinder there by more than [`STEP_CLEARANCE_TOLERANCE`].
pub fn try_step_up(
    broadphase: &Broadphase,
    pos: &mut Vec3,
    wish_dir: Vec3,
    on_ground_before: bool,
    crouch_height: f32,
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
        let destination = Vec3::new(orig.x, ground_y, orig.z);
        if !has_room(broadphase, destination, crouch_height) {
            return false;
        }
        *pos = destination;
        return true;
    }
    false
}

/// True when a box of `crouch_height` fits at `feet`: no ceiling within that
/// height above it and no wall overlapping the cylinder there.
fn has_room(broadphase: &Broadphase, feet: Vec3, crouch_height: f32) -> bool {
    let from_y = feet.y + HEAD_RAY_INSET;
    let reach = crouch_height - HEAD_RAY_INSET;
    if reach > 0.0 && lowest_ceiling_above(broadphase, feet.x, feet.z, from_y, reach).is_some() {
        return false;
    }
    max_wall_overlap(broadphase, feet, crouch_height) <= STEP_CLEARANCE_TOLERANCE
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
