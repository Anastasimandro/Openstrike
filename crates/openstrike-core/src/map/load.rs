// Copyright (c) 2026 OpenStrike Project
// load.rs is part of OpenStrike.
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

//! JSON map loader (`legacy-c/src/map/map_load.c` ported to `serde_json`).
//!
//! The C version had a hand-written parser that skipped unknown keys, dropped
//! extra items beyond the limits and truncated faces whose vertex count was not
//! a multiple of three. The Rust port keeps the format (Spanish keys, unknown
//! keys ignored, white default light) but rejects every limit violation: a
//! content mistake must be visible instead of silently shrinking the map
//! (`sistemas/03` §2).
//!
//! Parsing allocates, so it happens at load time only; the resulting [`Map`]
//! owns its fixed tables and the game loop never touches the heap again.

// Helpers stay plain functions: whether they are `const` is not part of the
// `M-4` contract and the answer differs between nightlies.
#![allow(clippy::missing_const_for_fn)]

use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::fixed::FixedStr;
use crate::map::waypoints::{Graph, WaypointNode, WP_MAX_NODES};
use crate::map::{
    Map, MapFace, MapVertex, SpawnPoint, ZoneAabb, MAP_MAX_CONNECTIONS, MAP_MAX_FACES,
    MAP_MAX_NAME, MAP_MAX_SPAWNS_CT, MAP_MAX_SPAWNS_T, MAP_MAX_TEX_NAME, MAP_MAX_VERTICES,
    MAP_MAX_WAYPOINTS,
};
use crate::math::Vec3;

/// Default vertex light when a face does not declare one (`light`).
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

/// Everything that can make a map unloadable.
#[derive(Debug)]
pub enum MapError {
    /// The file could not be read.
    Io(std::io::Error),
    /// The bytes are not valid UTF-8 JSON for this format.
    Json(serde_json::Error),
    /// A format limit from `sistemas/03` §2 was exceeded.
    LimitExceeded {
        /// What was limited (`"vertices"`, `"faces"`, `"waypoints"`, …).
        what: &'static str,
        /// Value found in the file.
        value: usize,
        /// Maximum allowed.
        max: usize,
    },
    /// A face declares no vertex at all.
    EmptyFace {
        /// Index of the face in the file.
        face: usize,
    },
    /// A face vertex count is not a non-zero multiple of three.
    FaceNotTriangulated {
        /// Index of the face in the file.
        face: usize,
        /// Declared vertex count.
        vertex_count: usize,
    },
    /// A face points outside the vertex array.
    FaceRangeOutOfBounds {
        /// Index of the face in the file.
        face: usize,
    },
    /// A coordinate, texture coordinate or light value is `NaN` or infinite.
    NonFinite {
        /// What holds the value (`"vertex position"`, `"face light"`, …).
        what: &'static str,
        /// Index of the element inside its array.
        index: usize,
    },
    /// A waypoint connects to a node that does not exist.
    ConnectionOutOfRange {
        /// Index of the waypoint that declares the connection.
        waypoint: usize,
        /// Declared target index.
        target: i32,
        /// Number of nodes in the graph.
        nodes: u16,
    },
    /// A waypoint connection is not listed in both directions.
    AsymmetricConnection {
        /// Source node.
        from: u16,
        /// Target that is not mirrored.
        to: u16,
    },
    /// A fixed-size backing table could not be created.
    ///
    /// The length is checked before, so this cannot happen; the variant exists
    /// so the loader never needs `unwrap()` (`04_REFERENCIA_C99.md` §5).
    InternalBuffer {
        /// Which table failed.
        what: &'static str,
    },
}

impl core::fmt::Display for MapError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "map: cannot read the file: {err}"),
            Self::Json(err) => write!(f, "map: invalid JSON: {err}"),
            Self::LimitExceeded { what, value, max } => {
                write!(f, "map: {what} limit exceeded: {value} > {max}")
            }
            Self::EmptyFace { face } => write!(f, "map: face {face} has no vertices"),
            Self::FaceNotTriangulated { face, vertex_count } => write!(
                f,
                "map: face {face} has {vertex_count} vertices, not a multiple of 3"
            ),
            Self::FaceRangeOutOfBounds { face } => {
                write!(f, "map: face {face} points outside the vertex array")
            }
            Self::NonFinite { what, index } => {
                write!(f, "map: {what} {index} is not a finite number")
            }
            Self::ConnectionOutOfRange {
                waypoint,
                target,
                nodes,
            } => write!(
                f,
                "map: waypoint {waypoint} connects to {target}, out of range ({nodes} nodes)"
            ),
            Self::AsymmetricConnection { from, to } => write!(
                f,
                "map: waypoint {from} -> {to} is not listed in both directions"
            ),
            Self::InternalBuffer { what } => {
                write!(f, "map: internal {what} table could not be created")
            }
        }
    }
}

impl std::error::Error for MapError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Json(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for MapError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<serde_json::Error> for MapError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err)
    }
}

// ─── Wire format of the JSON file (keys keep their Spanish names) ────────────
//
// No `deny_unknown_fields` anywhere: an unknown key must be ignored so that a
// newer map still loads on an older build (`sistemas/03` §1).

/// Root object of a map file.
#[derive(Debug, Default, Deserialize)]
struct RawMap {
    /// `nombre`.
    #[serde(default, rename = "nombre")]
    name: String,
    /// `version`.
    #[serde(default)]
    version: i32,
    /// `faces`.
    #[serde(default)]
    faces: Vec<RawFace>,
    /// `spawns_ct`.
    #[serde(default, rename = "spawns_ct")]
    spawns_ct: Vec<RawSpawn>,
    /// `spawns_t`.
    #[serde(default, rename = "spawns_t")]
    spawns_t: Vec<RawSpawn>,
    /// `bomb_site_a`.
    #[serde(default, rename = "bomb_site_a")]
    bomb_site_a: Option<RawZone>,
    /// `bomb_site_b`.
    #[serde(default, rename = "bomb_site_b")]
    bomb_site_b: Option<RawZone>,
    /// `buy_zone_ct`.
    #[serde(default, rename = "buy_zone_ct")]
    buy_zone_ct: Option<RawZone>,
    /// `buy_zone_t`.
    #[serde(default, rename = "buy_zone_t")]
    buy_zone_t: Option<RawZone>,
    /// `waypoints`.
    #[serde(default)]
    waypoints: Vec<RawWaypoint>,
}

/// One face of the file.
///
/// Deserialised by hand instead of with the derive: `assets/maps/sala_prueba.json`
/// repeats the `light` key in one face, which the C parser tolerated (its
/// prescan stops at the first `light`) and the derived `Deserialize` rejects as
/// a duplicate field. Changing an asset is out of scope for `M-4`, so the loader
/// keeps the C behaviour: the first `light` wins and a repeated key is ignored.
#[derive(Debug)]
struct RawFace {
    /// `textura`.
    texture: String,
    /// `light`, white when absent.
    light: [f32; 3],
    /// `vertices`.
    vertices: Vec<RawVertex>,
}

impl<'de> Deserialize<'de> for RawFace {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct FaceVisitor;

        impl<'de> Visitor<'de> for FaceVisitor {
            type Value = RawFace;

            fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                formatter.write_str("a map face object")
            }

            fn visit_map<A>(self, mut map: A) -> Result<RawFace, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut face = RawFace {
                    texture: String::new(),
                    light: WHITE,
                    vertices: Vec::new(),
                };
                let mut light_seen = false;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "textura" => face.texture = map.next_value()?,
                        "light" => {
                            let value: [f32; 3] = map.next_value()?;
                            if !light_seen {
                                face.light = value;
                                light_seen = true;
                            }
                        }
                        "vertices" => face.vertices = map.next_value()?,
                        _ => {
                            let _ignored: IgnoredAny = map.next_value()?;
                        }
                    }
                }
                Ok(face)
            }
        }

        deserializer.deserialize_map(FaceVisitor)
    }
}

/// One vertex of the file.
#[derive(Debug, Default, Deserialize)]
struct RawVertex {
    /// `pos`.
    #[serde(default)]
    pos: [f32; 3],
    /// `uv`, zero when absent.
    #[serde(default)]
    uv: [f32; 2],
}

/// One spawn point of the file.
#[derive(Debug, Default, Deserialize)]
struct RawSpawn {
    /// `pos`.
    #[serde(default)]
    pos: [f32; 3],
}

/// One axis-aligned zone of the file.
#[derive(Debug, Default, Deserialize)]
struct RawZone {
    /// `mins`.
    #[serde(default)]
    mins: [f32; 3],
    /// `maxs`.
    #[serde(default)]
    maxs: [f32; 3],
}

/// One waypoint of the file.
#[derive(Debug, Default, Deserialize)]
struct RawWaypoint {
    /// `pos`.
    #[serde(default)]
    pos: [f32; 3],
    /// `conn`, neighbour indices.
    #[serde(default)]
    conn: Vec<i32>,
}

/// Narrows a validated length to `u32`.
fn narrow_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Narrows a validated length to `u16`.
fn narrow_u16(value: usize) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

/// Narrows a validated length to `u8`.
fn narrow_u8(value: usize) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

/// Builds `[x, y, z]` as a [`Vec3`].
fn vec3(values: [f32; 3]) -> Vec3 {
    Vec3::new(values[0], values[1], values[2])
}

/// Allocates a fixed-size table on the heap.
///
/// `vec![…]` writes the elements straight into the heap allocation, so the
/// 2 MiB vertex table never exists as a stack temporary.
fn fixed_array<T: Copy + Default, const N: usize>(
    value: T,
    what: &'static str,
) -> Result<Box<[T; N]>, MapError> {
    let boxed: Box<[T]> = vec![value; N].into_boxed_slice();
    Box::<[T; N]>::try_from(boxed).map_err(|_| MapError::InternalBuffer { what })
}

/// Drops a leading UTF-8 BOM, which the C loader also tolerated.
fn without_utf8_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

/// Converts a raw zone into a [`ZoneAabb`].
fn zone_from_raw(zone: &RawZone) -> ZoneAabb {
    ZoneAabb::new(vec3(zone.mins), vec3(zone.maxs))
}

/// Checks the name, the faces and their vertices.
fn validate_faces(raw: &RawMap) -> Result<(), MapError> {
    if raw.name.len() > MAP_MAX_NAME {
        return Err(MapError::LimitExceeded {
            what: "map name bytes",
            value: raw.name.len(),
            max: MAP_MAX_NAME,
        });
    }
    if raw.faces.len() > MAP_MAX_FACES {
        return Err(MapError::LimitExceeded {
            what: "faces",
            value: raw.faces.len(),
            max: MAP_MAX_FACES,
        });
    }

    let mut vertex_count = 0_usize;
    for (face_index, face) in raw.faces.iter().enumerate() {
        let count = face.vertices.len();
        if count == 0 {
            return Err(MapError::EmptyFace { face: face_index });
        }
        if count % 3 != 0 {
            return Err(MapError::FaceNotTriangulated {
                face: face_index,
                vertex_count: count,
            });
        }
        if face.texture.len() > MAP_MAX_TEX_NAME {
            return Err(MapError::LimitExceeded {
                what: "texture name bytes",
                value: face.texture.len(),
                max: MAP_MAX_TEX_NAME,
            });
        }
        if !face.light.iter().all(|channel| channel.is_finite()) {
            return Err(MapError::NonFinite {
                what: "face light",
                index: face_index,
            });
        }
        for vertex in &face.vertices {
            if !vertex.pos.iter().all(|channel| channel.is_finite()) {
                return Err(MapError::NonFinite {
                    what: "vertex position",
                    index: vertex_count,
                });
            }
            if !vertex.uv.iter().all(|channel| channel.is_finite()) {
                return Err(MapError::NonFinite {
                    what: "vertex uv",
                    index: vertex_count,
                });
            }
            vertex_count += 1;
        }
        if vertex_count > MAP_MAX_VERTICES {
            return Err(MapError::LimitExceeded {
                what: "vertices",
                value: vertex_count,
                max: MAP_MAX_VERTICES,
            });
        }
    }
    Ok(())
}

/// Checks the spawn points and the zones.
fn validate_spawns_and_zones(raw: &RawMap) -> Result<(), MapError> {
    if raw.spawns_ct.len() > MAP_MAX_SPAWNS_CT {
        return Err(MapError::LimitExceeded {
            what: "spawns_ct",
            value: raw.spawns_ct.len(),
            max: MAP_MAX_SPAWNS_CT,
        });
    }
    if raw.spawns_t.len() > MAP_MAX_SPAWNS_T {
        return Err(MapError::LimitExceeded {
            what: "spawns_t",
            value: raw.spawns_t.len(),
            max: MAP_MAX_SPAWNS_T,
        });
    }
    for (index, spawn) in raw.spawns_ct.iter().chain(raw.spawns_t.iter()).enumerate() {
        if !spawn.pos.iter().all(|channel| channel.is_finite()) {
            return Err(MapError::NonFinite {
                what: "spawn position",
                index,
            });
        }
    }

    for zone in [
        raw.bomb_site_a.as_ref(),
        raw.bomb_site_b.as_ref(),
        raw.buy_zone_ct.as_ref(),
        raw.buy_zone_t.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        let finite = zone
            .mins
            .iter()
            .chain(zone.maxs.iter())
            .all(|corner| corner.is_finite());
        if !finite {
            return Err(MapError::NonFinite {
                what: "zone bounds",
                index: 0,
            });
        }
    }
    Ok(())
}

/// Checks the waypoint graph: limits, finite positions and connection targets.
fn validate_waypoints(raw: &RawMap) -> Result<(), MapError> {
    if raw.waypoints.len() > MAP_MAX_WAYPOINTS {
        return Err(MapError::LimitExceeded {
            what: "waypoints",
            value: raw.waypoints.len(),
            max: MAP_MAX_WAYPOINTS,
        });
    }
    for (index, waypoint) in raw.waypoints.iter().enumerate() {
        if !waypoint.pos.iter().all(|channel| channel.is_finite()) {
            return Err(MapError::NonFinite {
                what: "waypoint position",
                index,
            });
        }
        if waypoint.conn.len() > MAP_MAX_CONNECTIONS {
            return Err(MapError::LimitExceeded {
                what: "waypoint connections",
                value: waypoint.conn.len(),
                max: MAP_MAX_CONNECTIONS,
            });
        }
        for &target in &waypoint.conn {
            let target_index = usize::try_from(target).unwrap_or(usize::MAX);
            if target_index >= raw.waypoints.len() {
                return Err(MapError::ConnectionOutOfRange {
                    waypoint: index,
                    target,
                    nodes: narrow_u16(raw.waypoints.len()),
                });
            }
        }
    }
    Ok(())
}

/// Allocates the tables of a validated [`RawMap`] and fills them.
// All the allocation here happens once, at load time, which `04` §4 allows;
// the map is then immutable inside the loop.
#[allow(clippy::disallowed_methods)]
fn build_map(raw: &RawMap) -> Result<Box<Map>, MapError> {
    let mut map = Box::new(Map {
        name: FixedStr::from_text(&raw.name),
        version: raw.version,
        vertices: fixed_array(MapVertex::default(), "vertex")?,
        vertex_count: 0,
        faces: fixed_array(MapFace::default(), "face")?,
        face_count: 0,
        spawns_ct: [SpawnPoint::default(); MAP_MAX_SPAWNS_CT],
        spawn_ct_count: narrow_u8(raw.spawns_ct.len()),
        spawns_t: [SpawnPoint::default(); MAP_MAX_SPAWNS_T],
        spawn_t_count: narrow_u8(raw.spawns_t.len()),
        bomb_site_a: raw.bomb_site_a.as_ref().map(zone_from_raw),
        bomb_site_b: raw.bomb_site_b.as_ref().map(zone_from_raw),
        buy_zone_ct: raw.buy_zone_ct.as_ref().map(zone_from_raw),
        buy_zone_t: raw.buy_zone_t.as_ref().map(zone_from_raw),
        bounds_min: Vec3::ZERO,
        bounds_max: Vec3::ZERO,
        waypoints: Graph::new(),
    });

    let mut cursor = 0_usize;
    for (face_index, face) in raw.faces.iter().enumerate() {
        let start = cursor;
        for vertex in &face.vertices {
            let Some(slot) = map.vertices.get_mut(cursor) else {
                return Err(MapError::InternalBuffer { what: "vertex" });
            };
            *slot = MapVertex {
                pos: vertex.pos,
                uv: vertex.uv,
                light: face.light,
            };
            cursor += 1;
        }
        let Some(slot) = map.faces.get_mut(face_index) else {
            return Err(MapError::InternalBuffer { what: "face" });
        };
        *slot = MapFace {
            vertex_start: narrow_u32(start),
            vertex_count: narrow_u32(face.vertices.len()),
            texture: FixedStr::from_text(&face.texture),
        };
    }
    map.vertex_count = narrow_u32(cursor);
    map.face_count = narrow_u32(raw.faces.len());

    for (index, spawn) in raw.spawns_ct.iter().enumerate() {
        let Some(slot) = map.spawns_ct.get_mut(index) else {
            return Err(MapError::InternalBuffer { what: "spawns_ct" });
        };
        slot.pos = vec3(spawn.pos);
    }
    for (index, spawn) in raw.spawns_t.iter().enumerate() {
        let Some(slot) = map.spawns_t.get_mut(index) else {
            return Err(MapError::InternalBuffer { what: "spawns_t" });
        };
        slot.pos = vec3(spawn.pos);
    }

    for waypoint in &raw.waypoints {
        let mut node = WaypointNode {
            pos: vec3(waypoint.pos),
            ..WaypointNode::default()
        };
        for (slot_index, &target) in waypoint.conn.iter().enumerate() {
            let Some(slot) = node.conn.get_mut(slot_index) else {
                return Err(MapError::InternalBuffer {
                    what: "waypoint connection",
                });
            };
            *slot = narrow_u16(usize::try_from(target).unwrap_or(0));
            node.conn_count = narrow_u8(slot_index + 1);
        }
        map.waypoints.push_node(node).map_err(|_| MapError::LimitExceeded {
            what: "waypoints",
            value: raw.waypoints.len(),
            max: WP_MAX_NODES,
        })?;
    }

    // Bounds over every vertex, as `dump_map` computes them: the first three
    // slots hold the minimum per axis, the last three the maximum.
    if map.vertex_count > 0 {
        let mut bounds = [
            f32::MAX,
            f32::MAX,
            f32::MAX,
            f32::MIN,
            f32::MIN,
            f32::MIN,
        ];
        for vertex in map.vertices() {
            bounds[0] = bounds[0].min(vertex.pos[0]);
            bounds[1] = bounds[1].min(vertex.pos[1]);
            bounds[2] = bounds[2].min(vertex.pos[2]);
            bounds[3] = bounds[3].max(vertex.pos[0]);
            bounds[4] = bounds[4].max(vertex.pos[1]);
            bounds[5] = bounds[5].max(vertex.pos[2]);
        }
        map.bounds_min = Vec3::new(bounds[0], bounds[1], bounds[2]);
        map.bounds_max = Vec3::new(bounds[3], bounds[4], bounds[5]);
    }

    Ok(map)
}

impl Map {
    /// Parses a map from JSON bytes.
    ///
    /// The whole file is validated before anything is accepted: limits
    /// (`sistemas/03` §2), face triangulation, finite coordinates and waypoint
    /// connection targets. Unknown keys are ignored, a UTF-8 BOM is tolerated
    /// and a repeated key inside a face object keeps its first value (the C
    /// parser behaved the same way).
    ///
    /// # Errors
    ///
    /// Returns [`MapError`] for unreadable bytes, a limit violation or a broken
    /// invariant; never truncates and never panics.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Box<Self>, MapError> {
        let raw: RawMap = serde_json::from_slice(without_utf8_bom(bytes))?;
        validate_faces(&raw)?;
        validate_spawns_and_zones(&raw)?;
        validate_waypoints(&raw)?;
        build_map(&raw)
    }

    /// Reads a map file from disk.
    ///
    /// File I/O happens at load time only (`04_REFERENCIA_C99.md` §8); the
    /// binary runs from the folder that contains `assets/`.
    ///
    /// # Errors
    ///
    /// Returns [`MapError::Io`] when the file cannot be read and every
    /// [`Map::from_json_bytes`] error otherwise.
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Box<Self>, MapError> {
        let bytes = std::fs::read(path)?;
        Self::from_json_bytes(&bytes)
    }
}
