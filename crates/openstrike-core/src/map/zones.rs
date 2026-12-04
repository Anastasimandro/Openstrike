// Copyright (c) 2026 OpenStrike Project
// zones.rs is part of OpenStrike.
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

//! Zone queries (port of `legacy-c/src/map/map_zones.c`).
//!
//! Every query is O(1), panics on nothing and allocates nothing, so it is safe
//! to call from the game loop. A map that defines no zone answers `false`
//! instead of failing.

// Accessors stay plain functions: whether they are `const` is not part of the
// `M-4` contract and the answer differs between nightlies.
#![allow(clippy::missing_const_for_fn)]

use crate::math::Vec3;
use crate::map::{Map, ZoneAabb};

impl ZoneAabb {
    /// Builds a zone from its lower and upper corners.
    #[must_use]
    pub const fn new(mins: Vec3, maxs: Vec3) -> Self {
        Self { mins, maxs }
    }

    /// `true` when `pos` is inside the box, borders included (`zone_contiene`).
    #[inline]
    #[must_use]
    pub fn contains(&self, pos: Vec3) -> bool {
        pos.x >= self.mins.x
            && pos.x <= self.maxs.x
            && pos.y >= self.mins.y
            && pos.y <= self.maxs.y
            && pos.z >= self.mins.z
            && pos.z <= self.maxs.z
    }
}

impl Map {
    /// `true` when `pos` is inside bomb site A and the map defines it.
    #[inline]
    #[must_use]
    pub fn is_bomb_site_a(&self, pos: Vec3) -> bool {
        self.bomb_site_a.is_some_and(|zone| zone.contains(pos))
    }

    /// `true` when `pos` is inside bomb site B and the map defines it.
    #[inline]
    #[must_use]
    pub fn is_bomb_site_b(&self, pos: Vec3) -> bool {
        self.bomb_site_b.is_some_and(|zone| zone.contains(pos))
    }

    /// `true` when `pos` is inside the CT buy zone and the map defines it.
    #[inline]
    #[must_use]
    pub fn can_buy_ct(&self, pos: Vec3) -> bool {
        self.buy_zone_ct.is_some_and(|zone| zone.contains(pos))
    }

    /// `true` when `pos` is inside the T buy zone and the map defines it.
    #[inline]
    #[must_use]
    pub fn can_buy_t(&self, pos: Vec3) -> bool {
        self.buy_zone_t.is_some_and(|zone| zone.contains(pos))
    }

    /// CT spawn number `index`, or [`Vec3::ZERO`] when it does not exist
    /// (`zone_spawn_ct`).
    #[inline]
    #[must_use]
    pub fn spawn_ct(&self, index: usize) -> Vec3 {
        if index >= usize::from(self.spawn_ct_count) {
            return Vec3::ZERO;
        }
        self.spawns_ct
            .get(index)
            .map_or(Vec3::ZERO, |spawn| spawn.pos)
    }

    /// T spawn number `index`, or [`Vec3::ZERO`] when it does not exist
    /// (`zone_spawn_t`).
    #[inline]
    #[must_use]
    pub fn spawn_t(&self, index: usize) -> Vec3 {
        if index >= usize::from(self.spawn_t_count) {
            return Vec3::ZERO;
        }
        self.spawns_t
            .get(index)
            .map_or(Vec3::ZERO, |spawn| spawn.pos)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the zone data is exact

    use super::*;

    fn zone() -> ZoneAabb {
        ZoneAabb::new(Vec3::new(-10.0, 0.0, -10.0), Vec3::new(10.0, 20.0, 10.0))
    }

    #[test]
    fn contains_includes_the_borders() {
        let zone = zone();
        assert!(zone.contains(Vec3::ZERO));
        assert!(zone.contains(Vec3::new(-10.0, 0.0, -10.0)));
        assert!(zone.contains(Vec3::new(10.0, 20.0, 10.0)));
        assert!(!zone.contains(Vec3::new(10.5, 0.0, 0.0)));
        assert!(!zone.contains(Vec3::new(0.0, -0.5, 0.0)));
        assert!(!zone.contains(Vec3::new(0.0, 20.5, 0.0)));
        assert!(!zone.contains(Vec3::new(0.0, 0.0, -10.5)));
    }
}
