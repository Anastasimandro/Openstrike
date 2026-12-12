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

//! Bullet trace (`8b-1`): the shot from the camera against the map and the
//! player boxes.
//!
//! The trace reuses the collision module of `M-5`: [`closest_hit`] walks the
//! broadphase grid with [`ray_triangle`](crate::physics::ray_triangle), so the
//! cost of a shot depends on the cells the ray crosses, not on the map size.
//! Player boxes are axis-aligned boxes of [`PLAYER_RADIUS`] half-width and the
//! standing or crouched height of `06_REFERENCIA_GAME.md` (72 / 36 units); they
//! are tested with a slab test, because a map triangle test would need boxes
//! stored as geometry.
//!
//! Rules of the result (`sistemas/05_ARMAS_GRANADAS.md` §3):
//!
//! - the nearest hit of both kinds wins; a player wins only when it is
//!   **strictly** nearer than the map hit, so the map wins a tie and two runs
//!   of the same shot give the same result;
//! - two player boxes at the same distance resolve in slice order;
//! - a ray that starts inside a box is not a hit of it (the shooter is skipped
//!   by id, and a box the camera is inside must not count);
//! - `distance` is in world units, because the direction is normalised once.
//!
//! The trace allocates nothing and uses `f32` and the deterministic `sqrt` of
//! [`crate::math`], so it can run inside the 64 Hz tick. Damage (`8b-2`),
//! spread (`8b-3`), penetration and effects are later tasks and are not here.

use crate::math::Vec3;
use crate::physics::broadphase::Broadphase;
use crate::physics::{
    closest_hit, CROUCH_HEIGHT_DUCK, CROUCH_HEIGHT_STAND, GEOMETRIC_EPSILON, PARALLEL_EPSILON,
    PLAYER_RADIUS,
};

/// `entity` of a hit on the map (`u32::MAX`, the value no player id uses).
pub const NO_ENTITY: u32 = u32::MAX;

/// `triangle` of a hit on a player box: a box has no map triangle.
pub const NO_TRIANGLE: u32 = u32::MAX;

/// Largest number of player boxes one bullet can test.
///
/// The server holds at most one box per connected player, so the fixed array of
/// the round needs no more; the caller passes a slice, so a longer list is
/// simply cut by the caller and never by this module.
pub const MAX_RAYCAST_TARGETS: usize = 64;

/// What the bullet stopped on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RaycastKind {
    /// A map triangle.
    #[default]
    Map,
    /// A player box.
    Player,
}

/// Result of [`raycast_bullet`].
///
/// The default value is "no hit": kind [`RaycastKind::Map`], distance 0, a
/// zero point and the two sentinels [`NO_ENTITY`] and [`NO_TRIANGLE`].
/// [`raycast_bullet`] clears it to exactly that before every call, so a miss
/// never leaves the values of an earlier shot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RaycastHit {
    /// What was hit.
    pub kind: RaycastKind,
    /// Player id of a [`RaycastKind::Player`] hit, [`NO_ENTITY`] on the map.
    pub entity: u32,
    /// Impact point in world space.
    pub point: Vec3,
    /// Normalised normal of the surface, pointing to the side the shot came
    /// from.
    pub normal: Vec3,
    /// Distance from the origin in world units.
    pub distance: f32,
    /// Map triangle of a [`RaycastKind::Map`] hit, [`NO_TRIANGLE`] otherwise.
    pub triangle: u32,
}

/// The box of one player, as the trace sees it.
///
/// `feet` is the position of the physics tick ([`crate::physics::PhysPlayer`]
/// `pos`), so the box stands on the floor; `crouched` selects the 36-unit box of
/// `06` instead of the 72-unit one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerBox {
    /// Player id, matched against the `ignore_id` of the shot and copied into
    /// [`RaycastHit::entity`].
    pub id: u32,
    /// Position of the feet in world space.
    pub feet: Vec3,
    /// True for the crouched box of `06` (36 units instead of 72).
    pub crouched: bool,
}

impl PlayerBox {
    /// Builds a box from a player id, the feet position and the crouch flag.
    #[inline]
    #[must_use]
    pub const fn new(id: u32, feet: Vec3, crouched: bool) -> Self {
        Self { id, feet, crouched }
    }

    /// Height of the box in units: 72 standing, 36 crouched (`06`).
    #[inline]
    #[must_use]
    pub const fn height(&self) -> f32 {
        if self.crouched {
            CROUCH_HEIGHT_DUCK
        } else {
            CROUCH_HEIGHT_STAND
        }
    }

    /// Minimum corner of the box: one [`PLAYER_RADIUS`] around the axis.
    #[inline]
    #[must_use]
    pub fn mins(&self) -> Vec3 {
        Vec3::new(
            self.feet.x - PLAYER_RADIUS,
            self.feet.y,
            self.feet.z - PLAYER_RADIUS,
        )
    }

    /// Maximum corner of the box.
    #[inline]
    #[must_use]
    pub fn maxs(&self) -> Vec3 {
        Vec3::new(
            self.feet.x + PLAYER_RADIUS,
            self.feet.y + self.height(),
            self.feet.z + PLAYER_RADIUS,
        )
    }
}

/// Distance and normal of a normalised ray against an axis-aligned box.
///
/// Returns `None` for a miss, for a box behind the origin and for an origin
/// inside the box (`entry < 0`), which is not a bullet hit.
fn ray_box(origin: Vec3, direction: Vec3, mins: Vec3, maxs: Vec3) -> Option<(f32, Vec3)> {
    let origins = [origin.x, origin.y, origin.z];
    let dirs = [direction.x, direction.y, direction.z];
    let lows = [mins.x, mins.y, mins.z];
    let highs = [maxs.x, maxs.y, maxs.z];

    let mut entry = f32::NEG_INFINITY;
    let mut entry_axis: Option<usize> = None;
    let mut exit = f32::MAX;
    for index in 0..3 {
        let dir = dirs[index];
        let low = lows[index];
        let high = highs[index];
        if dir.abs() <= PARALLEL_EPSILON {
            // The ray never leaves this slab: it must start inside it.
            if origins[index] < low || origins[index] > high {
                return None;
            }
            continue;
        }
        let inverse = 1.0 / dir;
        let first = (low - origins[index]) * inverse;
        let second = (high - origins[index]) * inverse;
        let (near, far) = if first <= second {
            (first, second)
        } else {
            (second, first)
        };
        if near > entry {
            entry = near;
            entry_axis = Some(index);
        }
        if far < exit {
            exit = far;
        }
        if entry > exit {
            return None;
        }
    }

    let axis = entry_axis?;
    if !entry.is_finite() || entry < 0.0 {
        return None;
    }
    let mut normal = Vec3::ZERO;
    let sign = if dirs[axis] > 0.0 { -1.0 } else { 1.0 };
    match axis {
        0 => normal.x = sign,
        1 => normal.y = sign,
        _ => normal.z = sign,
    }
    Some((entry, normal))
}

/// True when every component of `vector` is a finite number.
#[inline]
const fn is_usable(vector: Vec3) -> bool {
    vector.x.is_finite() && vector.y.is_finite() && vector.z.is_finite()
}

/// A cleared hit: no surface, no player and no triangle.
#[inline]
#[must_use]
const fn cleared() -> RaycastHit {
    RaycastHit {
        kind: RaycastKind::Map,
        entity: NO_ENTITY,
        point: Vec3::ZERO,
        normal: Vec3::ZERO,
        distance: 0.0,
        triangle: NO_TRIANGLE,
    }
}

/// Traces a bullet from `origin` along `direction` for at most `max_dist` units.
///
/// `targets` holds the player boxes of the round; the box whose `id` equals
/// `ignore_id` is skipped, so the shooter cannot hit itself. `hit` is cleared
/// first and written only on a hit, so its values survive a miss untouched from
/// the caller's point of view (they are the cleared ones).
///
/// Returns `true` on a hit, with the nearest of the map and the players. The
/// map wins a tie, two players at the same distance resolve in slice order, and
/// a box the ray starts inside is not a hit. Nothing is allocated and no
/// out-of-range read happens on an empty map or an empty target list.
///
/// # Examples
///
/// ```
/// use openstrike_core::math::Vec3;
/// use openstrike_core::physics::Broadphase;
/// use openstrike_core::weapons::raycast::{raycast_bullet, PlayerBox, RaycastHit};
///
/// let grid = Broadphase::build_from_vertices(&[]);
/// let mut hit = RaycastHit::default();
/// let shooter = [PlayerBox::new(1, Vec3::ZERO, false)];
/// // An empty map holds no triangle, so the only thing to hit is a player.
/// assert!(!raycast_bullet(&grid, &shooter, Vec3::new(0.0, 36.0, -100.0), Vec3::new(0.0, 0.0, 1.0), 50.0, 1, &mut hit));
/// ```
pub fn raycast_bullet(
    broadphase: &Broadphase,
    targets: &[PlayerBox],
    origin: Vec3,
    direction: Vec3,
    max_dist: f32,
    ignore_id: u32,
    hit: &mut RaycastHit,
) -> bool {
    *hit = cleared();
    if !is_usable(origin) || !is_usable(direction) || !max_dist.is_finite() || max_dist <= 0.0 {
        return false;
    }
    let length = direction.length();
    if !length.is_finite() || length <= 0.0 {
        return false;
    }
    let dir = direction.scale(1.0 / length);

    let mut found = false;
    let mut best = RaycastHit {
        distance: max_dist,
        ..cleared()
    };

    if !broadphase.is_empty() {
        if let Some(map_hit) = closest_hit(broadphase, origin, dir, max_dist) {
            found = true;
            best = RaycastHit {
                kind: RaycastKind::Map,
                entity: NO_ENTITY,
                point: origin.add(dir.scale(map_hit.t)),
                normal: map_hit.normal,
                distance: map_hit.t,
                triangle: map_hit.triangle,
            };
        }
    }

    for target in targets {
        if target.id == ignore_id || !is_usable(target.feet) {
            continue;
        }
        let Some((distance, normal)) = ray_box(origin, dir, target.mins(), target.maxs()) else {
            continue;
        };
        if distance > max_dist || distance >= best.distance {
            // The map wins a tie, and an earlier box wins a tie between two.
            continue;
        }
        found = true;
        best = RaycastHit {
            kind: RaycastKind::Player,
            entity: target.id,
            point: origin.add(dir.scale(distance)),
            normal,
            distance,
            triangle: NO_TRIANGLE,
        };
    }

    if found {
        *hit = best;
    }
    found
}

/// Distance under which the trace accepts a hit as "on the surface", in units.
///
/// Kept for the callers that compare a hit of two runs (`8b-2`); the trace
/// itself uses [`GEOMETRIC_EPSILON`] through the physics module.
pub const HIT_TOLERANCE: f32 = GEOMETRIC_EPSILON;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_box_uses_the_heights_of_06() {
        let standing = PlayerBox::new(1, Vec3::new(10.0, 5.0, -10.0), false);
        let crouched = PlayerBox::new(2, Vec3::new(10.0, 5.0, -10.0), true);
        assert!((standing.height() - 72.0).abs() <= f32::EPSILON);
        assert!((crouched.height() - 36.0).abs() <= f32::EPSILON);
        let mins = standing.mins();
        let maxs = standing.maxs();
        assert!((mins.x - -6.0).abs() <= f32::EPSILON);
        assert!((mins.y - 5.0).abs() <= f32::EPSILON);
        assert!((maxs.z - 6.0).abs() <= f32::EPSILON);
        assert!((maxs.y - 77.0).abs() <= f32::EPSILON);
    }

    #[test]
    fn the_ray_box_reports_the_entry_face() {
        let mins = Vec3::new(-1.0, -1.0, -1.0);
        let maxs = Vec3::new(1.0, 1.0, 1.0);
        let (distance, normal) = ray_box(
            Vec3::new(0.0, 0.0, -5.0),
            Vec3::new(0.0, 0.0, 1.0),
            mins,
            maxs,
        )
        .expect("the ray must enter the box");
        assert!((distance - 4.0).abs() <= 1e-5, "distance = {distance}");
        assert!((normal.z + 1.0).abs() <= 1e-5, "normal = {normal:?}");
        // A ray that starts inside is not a hit.
        assert!(ray_box(Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), mins, maxs).is_none());
        // A ray that misses the box.
        assert!(ray_box(
            Vec3::new(5.0, 0.0, -5.0),
            Vec3::new(0.0, 0.0, 1.0),
            mins,
            maxs
        )
        .is_none());
    }

    #[test]
    fn an_unusable_shot_is_a_miss() {
        let grid = Broadphase::build_from_vertices(&[]);
        let targets = [PlayerBox::new(7, Vec3::ZERO, false)];
        let mut hit = RaycastHit::default();
        let origin = Vec3::new(0.0, 36.0, -100.0);
        let forward = Vec3::new(0.0, 0.0, 1.0);
        assert!(!raycast_bullet(
            &grid,
            &targets,
            origin,
            Vec3::ZERO,
            200.0,
            1,
            &mut hit
        ));
        assert!(!raycast_bullet(
            &grid, &targets, origin, forward, 0.0, 1, &mut hit
        ));
        assert!(!raycast_bullet(
            &grid,
            &targets,
            Vec3::new(f32::NAN, 0.0, 0.0),
            forward,
            200.0,
            1,
            &mut hit
        ));
    }
}
