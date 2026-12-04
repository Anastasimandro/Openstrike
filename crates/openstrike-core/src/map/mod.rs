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

//! Map data model: vertices, faces, spawns, zones and the waypoint graph.
//!
//! This is the Rust port of `legacy-c/src/map/map.h` (task `M-4`). A [`Map`]
//! holds 65,536 vertices of 32 B plus 4,096 faces, about 2.3 MB in total, so
//! the big tables live in `Box<[...]>` from the moment the map is created: the
//! value that travels on the stack is only the handle plus the waypoint graph
//! (8 KB). The layout of [`MapVertex`] is `#[repr(C)]` and is asserted to be
//! 32 B, because the renderer uploads the vertex array to a VBO unchanged
//! (`M-7`).
//!
//! The JSON keys keep their original Spanish names (they are the file format
//! shared by every map); the Rust fields use English names.

// Accessors stay plain functions: whether they are `const` is not part of the
// `M-4` contract and the answer differs between nightlies.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;

use crate::fixed::FixedStr;
use crate::math::Vec3;

pub mod load;
pub mod waypoints;
pub mod zones;

pub use load::MapError;

/// Maximum number of vertices in a map (`MAP_MAX_VERTICES`).
///
/// `65_536 * 32 B = 2 MiB`, the size of the C static table.
pub const MAP_MAX_VERTICES: usize = 65_536;

/// Maximum number of faces in a map (`MAP_MAX_FACES`).
pub const MAP_MAX_FACES: usize = 4_096;

/// Maximum length of a texture name in bytes (`MAP_MAX_TEX_NAME`).
pub const MAP_MAX_TEX_NAME: usize = 64;

/// Maximum length of the map name in bytes (`MAP_NOMBRE_MAX`).
pub const MAP_MAX_NAME: usize = 64;

/// Format version written in the JSON (`MAP_FORMAT_VERSION`).
pub const MAP_FORMAT_VERSION: i32 = 1;

/// Maximum number of CT spawns in a map (`MAP_MAX_SPAWNS_CT`).
pub const MAP_MAX_SPAWNS_CT: usize = 10;

/// Maximum number of T spawns in a map (`MAP_MAX_SPAWNS_T`).
pub const MAP_MAX_SPAWNS_T: usize = 10;

/// Maximum number of waypoints in a map (`WP_MAX_NODES`).
pub const MAP_MAX_WAYPOINTS: usize = waypoints::WP_MAX_NODES;

/// Maximum number of connections of one waypoint (`WP_MAX_CONNECTIONS`).
pub const MAP_MAX_CONNECTIONS: usize = waypoints::WP_MAX_CONNECTIONS;

/// One map vertex (`MapVertex`): the exact VBO layout, 32 bytes.
///
/// The C struct is plain data uploaded to OpenGL as is, so the Rust type keeps
/// the same `#[repr(C)]` field order and the same size. The compile-time
/// assertion below is the contract with the renderer.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MapVertex {
    /// Position in world space (Hammer units).
    pub pos: [f32; 3],
    /// Texture coordinates.
    pub uv: [f32; 2],
    /// Per-vertex light colour, already multiplied by the face light.
    pub light: [f32; 3],
}

// The VBO stride, the shader attribute offsets and the upload all depend on
// this: a mismatch would corrupt the map on screen (`03_CODIGO_MAP.md`).
const _: () = assert!(core::mem::size_of::<MapVertex>() == 32);

/// One map face (`MapFace`): a range of the vertex array and its material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapFace {
    /// Index of the first vertex of this face in [`Map::vertices`].
    pub vertex_start: u32,
    /// Number of vertices, always a non-zero multiple of three.
    pub vertex_count: u32,
    /// Material name without path or extension.
    pub texture: FixedStr<MAP_MAX_TEX_NAME>,
}

/// A player spawn point (`SpawnPoint`); `pos.y` is the floor height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpawnPoint {
    /// World-space position (Hammer units); the player starts on this floor.
    pub pos: Vec3,
}

/// An axis-aligned zone (`ZoneAABB`); the tests are inclusive on the borders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoneAabb {
    /// Lower corner.
    pub mins: Vec3,
    /// Upper corner.
    pub maxs: Vec3,
}

/// A complete map: geometry, spawns, zones and the waypoint graph.
///
/// Create it with [`Map::load`] or [`Map::from_json_bytes`] and keep it in a
/// `Box`; never build one on the stack (2.3 MB, `03_CODIGO_MAP.md` note 1).
#[allow(clippy::struct_field_names)] // the names mirror the C struct and the JSON format
pub struct Map {
    /// Map name (`nombre` in the JSON).
    pub name: FixedStr<MAP_MAX_NAME>,
    /// Format version declared by the file.
    pub version: i32,
    /// Vertex table; only the first [`Map::vertex_count`] entries are used.
    pub vertices: Box<[MapVertex; MAP_MAX_VERTICES]>,
    /// Number of valid entries in [`Map::vertices`].
    pub vertex_count: u32,
    /// Face table; only the first [`Map::face_count`] entries are used.
    pub faces: Box<[MapFace; MAP_MAX_FACES]>,
    /// Number of valid entries in [`Map::faces`].
    pub face_count: u32,
    /// CT spawn points.
    pub spawns_ct: [SpawnPoint; MAP_MAX_SPAWNS_CT],
    /// Number of valid CT spawns.
    pub spawn_ct_count: u8,
    /// T spawn points.
    pub spawns_t: [SpawnPoint; MAP_MAX_SPAWNS_T],
    /// Number of valid T spawns.
    pub spawn_t_count: u8,
    /// Bomb site A, when the map defines it.
    pub bomb_site_a: Option<ZoneAabb>,
    /// Bomb site B, when the map defines it.
    pub bomb_site_b: Option<ZoneAabb>,
    /// CT buy zone, when the map defines it.
    pub buy_zone_ct: Option<ZoneAabb>,
    /// T buy zone, when the map defines it.
    pub buy_zone_t: Option<ZoneAabb>,
    /// Minimum corner of the map bounds, computed at load.
    pub bounds_min: Vec3,
    /// Maximum corner of the map bounds, computed at load.
    pub bounds_max: Vec3,
    /// Navigation graph.
    pub waypoints: waypoints::Graph,
}

impl Map {
    /// All valid vertices, in file order.
    #[inline]
    #[must_use]
    pub fn vertices(&self) -> &[MapVertex] {
        let end = usize::try_from(self.vertex_count)
            .unwrap_or(MAP_MAX_VERTICES)
            .min(MAP_MAX_VERTICES);
        self.vertices.get(..end).unwrap_or(&[])
    }

    /// All valid faces, in file order.
    #[inline]
    #[must_use]
    pub fn faces(&self) -> &[MapFace] {
        let end = usize::try_from(self.face_count)
            .unwrap_or(MAP_MAX_FACES)
            .min(MAP_MAX_FACES);
        self.faces.get(..end).unwrap_or(&[])
    }

    /// Re-checks the invariants the loader establishes, without parsing again.
    ///
    /// This is what the `map_validation` test calls on every map asset: face
    /// ranges must stay inside the vertex array and every waypoint connection
    /// must be listed in both directions (`sistemas/03` §5).
    ///
    /// # Errors
    ///
    /// Returns [`MapError::FaceNotTriangulated`],
    /// [`MapError::FaceRangeOutOfBounds`] or
    /// [`MapError::AsymmetricConnection`] when an invariant is broken.
    pub fn validate(&self) -> Result<(), MapError> {
        for (index, face) in self.faces().iter().enumerate() {
            if face.vertex_count == 0 || face.vertex_count % 3 != 0 {
                return Err(MapError::FaceNotTriangulated {
                    face: index,
                    vertex_count: usize::try_from(face.vertex_count).unwrap_or(usize::MAX),
                });
            }
            let end = face.vertex_start.checked_add(face.vertex_count);
            let inside = end.is_some_and(|end| end <= self.vertex_count);
            if !inside {
                return Err(MapError::FaceRangeOutOfBounds { face: index });
            }
        }
        if let Some((from, to)) = self.waypoints.first_asymmetric() {
            return Err(MapError::AsymmetricConnection { from, to });
        }
        Ok(())
    }
}

// A `Map` is 2.3 MB of tables: the derived `Debug` would print all of them.
impl fmt::Debug for Map {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Map")
            .field("name", &self.name)
            .field("version", &self.version)
            .field("vertex_count", &self.vertex_count)
            .field("face_count", &self.face_count)
            .field("spawn_ct_count", &self.spawn_ct_count)
            .field("spawn_t_count", &self.spawn_t_count)
            .field("waypoints", &self.waypoints.count())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // exact equality where the data is exact

    use super::*;

    #[test]
    // Pinning the limits is the purpose of this test.
    #[allow(clippy::assertions_on_constants)]
    fn format_limits_match_the_c_header() {
        assert_eq!(MAP_MAX_VERTICES, 65_536);
        assert_eq!(MAP_MAX_FACES, 4_096);
        assert_eq!(MAP_MAX_TEX_NAME, 64);
        assert_eq!(MAP_MAX_NAME, 64);
        assert_eq!(MAP_FORMAT_VERSION, 1);
        assert_eq!(MAP_MAX_SPAWNS_CT, 10);
        assert_eq!(MAP_MAX_SPAWNS_T, 10);
        assert_eq!(MAP_MAX_WAYPOINTS, 256);
        assert_eq!(MAP_MAX_CONNECTIONS, 8);
        // The vertex table is exactly 2 MiB, the size of the C static array.
        assert_eq!(MAP_MAX_VERTICES * core::mem::size_of::<MapVertex>(), 2 * 1024 * 1024);
    }

    #[test]
    // Pinning the layout is the purpose of this test.
    #[allow(clippy::assertions_on_constants)]
    fn map_vertex_layout_is_the_vbo_layout() {
        assert_eq!(core::mem::size_of::<MapVertex>(), 32);
        assert_eq!(core::mem::align_of::<MapVertex>(), 4);
    }
}
