// Copyright (c) 2026 OpenStrike Project
// batch.rs is part of OpenStrike.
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

//! Material batches: groups the map faces by texture so `draw_frame` issues
//! one `glDrawArrays` per material (`M-7`, `sistemas/01` §3).
//!
//! The legacy renderer walked the faces in file order and switched texture on
//! every change, which cost one draw call per run of equal textures (11 for
//! the test room). Grouping here — at load time, where allocation is allowed —
//! makes every material exactly one contiguous range of the VBO, so the test
//! room needs the 9 calls of the legacy `origin/main` build instead of 11 and
//! the ≤ 10 budget holds.
//!
//! This module is pure: it never touches GL, so it is unit-tested without a
//! context.

use core::fmt;

use openstrike_core::map::{Map, MapFace, MapVertex};

use super::textures::MAX_MATERIALS;

/// One `glDrawArrays` range of the static VBO.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Batch {
    /// Index of the first vertex of the range in the uploaded buffer.
    pub first_vertex: i32,
    /// Number of vertices of the range (a multiple of three).
    pub vertex_count: i32,
    /// Material index inside the texture table.
    pub material: usize,
}

/// Reordered vertices plus one batch per material.
pub struct BatchSet {
    /// Vertices grouped by material, ready to be uploaded as they are.
    pub vertices: Vec<MapVertex>,
    /// One batch per material that appears in the map.
    pub batches: [Batch; MAX_MATERIALS],
    /// Number of valid entries in [`Self::batches`].
    pub batch_count: usize,
}

impl fmt::Debug for BatchSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BatchSet")
            .field("vertex_count", &self.vertices.len())
            .field("batch_count", &self.batch_count)
            .finish_non_exhaustive()
    }
}

/// A face range does not fit the vertex array or the index ranges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchError {
    /// `vertex_start + vertex_count` is outside `Map::vertices()`.
    RangeOutOfBounds {
        /// Face that carries the bad range, as an index into `Map::faces()`.
        face: usize,
    },
    /// The reordered vertex array does not fit a `GLint` index range.
    TooManyVertices,
}

impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RangeOutOfBounds { face } => {
                write!(f, "face {face} has a vertex range outside the map")
            }
            Self::TooManyVertices => f.write_str("the map has more vertices than GL can index"),
        }
    }
}

impl std::error::Error for BatchError {}

/// Groups the faces of `map` by material and builds the reordered vertex array.
///
/// `texture_index` maps a face texture name to its material index (the table
/// of [`super::textures::Textures`]); a name that is not registered resolves to
/// the fallback material, exactly like the legacy `texturas_indice_por_nombre`.
///
/// The order is deterministic: materials in ascending index (the order in
/// which they were registered, i.e. first appearance in the file) and faces in
/// file order inside each material.
pub fn build(map: &Map, texture_index: impl Fn(&str) -> usize) -> Result<BatchSet, BatchError> {
    let faces = map.faces();
    let vertices = map.vertices();

    // Pass 1: validate every face range and count the vertices per material.
    let mut totals = [0_usize; MAX_MATERIALS];
    let mut total_vertices = 0_usize;
    for (face_index, face) in faces.iter().enumerate() {
        let material = texture_index(face.texture.as_str()).min(MAX_MATERIALS - 1);
        let range = face_range(face, vertices, face_index)?;
        totals[material] = totals[material]
            .checked_add(range.len())
            .ok_or(BatchError::TooManyVertices)?;
        total_vertices = total_vertices
            .checked_add(range.len())
            .ok_or(BatchError::TooManyVertices)?;
    }

    // Pass 2: one batch per material, in ascending material index, with the
    // offset that material takes in the reordered array.
    let mut batches = [Batch::default(); MAX_MATERIALS];
    let mut cursors = [0_usize; MAX_MATERIALS];
    let mut batch_count = 0;
    let mut offset = 0_usize;
    for (material, total) in totals.iter().enumerate() {
        if *total == 0 {
            continue;
        }
        batches[batch_count] = Batch {
            first_vertex: i32::try_from(offset).map_err(|_| BatchError::TooManyVertices)?,
            vertex_count: i32::try_from(*total).map_err(|_| BatchError::TooManyVertices)?,
            material,
        };
        cursors[material] = offset;
        offset += *total;
        batch_count += 1;
    }

    // Pass 3: copy every face range next to the faces of its own material, so
    // `first_vertex..first_vertex + vertex_count` covers exactly one material.
    let mut ordered = vec![MapVertex::default(); total_vertices];
    for (face_index, face) in faces.iter().enumerate() {
        let material = texture_index(face.texture.as_str()).min(MAX_MATERIALS - 1);
        let range = face_range(face, vertices, face_index)?;
        let start = cursors[material];
        let end = start + range.len();
        ordered[start..end].copy_from_slice(range);
        cursors[material] = end;
    }

    Ok(BatchSet {
        vertices: ordered,
        batches,
        batch_count,
    })
}

/// Bounds-checked vertex range of one face.
fn face_range<'a>(
    face: &MapFace,
    vertices: &'a [MapVertex],
    face_index: usize,
) -> Result<&'a [MapVertex], BatchError> {
    let start = usize::try_from(face.vertex_start)
        .map_err(|_| BatchError::RangeOutOfBounds { face: face_index })?;
    let count = usize::try_from(face.vertex_count)
        .map_err(|_| BatchError::RangeOutOfBounds { face: face_index })?;
    let end = start
        .checked_add(count)
        .ok_or(BatchError::RangeOutOfBounds { face: face_index })?;
    vertices
        .get(start..end)
        .ok_or(BatchError::RangeOutOfBounds { face: face_index })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat map with three faces: `a`, `b`, `a` (three vertices each).
    fn three_face_map() -> Box<Map> {
        let json = br#"{
            "nombre": "batches",
            "version": 1,
            "faces": [
                {
                    "textura": "a",
                    "light": [1.0, 1.0, 1.0],
                    "vertices": [
                        { "pos": [0.0, 0.0, 0.0], "uv": [0.0, 0.0] },
                        { "pos": [1.0, 0.0, 0.0], "uv": [1.0, 0.0] },
                        { "pos": [0.0, 0.0, 1.0], "uv": [0.0, 1.0] }
                    ]
                },
                {
                    "textura": "b",
                    "light": [1.0, 1.0, 1.0],
                    "vertices": [
                        { "pos": [2.0, 0.0, 0.0], "uv": [0.0, 0.0] },
                        { "pos": [3.0, 0.0, 0.0], "uv": [1.0, 0.0] },
                        { "pos": [2.0, 0.0, 1.0], "uv": [0.0, 1.0] }
                    ]
                },
                {
                    "textura": "a",
                    "light": [1.0, 1.0, 1.0],
                    "vertices": [
                        { "pos": [4.0, 0.0, 0.0], "uv": [0.0, 0.0] },
                        { "pos": [5.0, 0.0, 0.0], "uv": [1.0, 0.0] },
                        { "pos": [4.0, 0.0, 1.0], "uv": [0.0, 1.0] }
                    ]
                }
            ]
        }"#;
        Map::from_json_bytes(json).expect("the inline map must load")
    }

    #[test]
    fn equal_textures_share_one_batch() {
        let map = three_face_map();
        let set = build(&map, |name| match name {
            "a" => 1,
            _ => 2,
        })
        .expect("batches");

        assert_eq!(set.batch_count, 2, "a and b are the only materials");
        assert_eq!(set.batches[0].material, 1);
        assert_eq!(set.batches[0].vertex_count, 6, "both a faces in one batch");
        assert_eq!(set.batches[1].material, 2);
        assert_eq!(set.batches[1].vertex_count, 3);
        assert_eq!(
            set.vertices.len(),
            usize::try_from(map.vertex_count).unwrap()
        );
        assert_eq!(set.batches[0].first_vertex, 0);
        assert_eq!(set.batches[1].first_vertex, 6);
    }

    #[test]
    fn unknown_textures_fall_back_to_index_zero() {
        let map = three_face_map();
        // A table where nothing is registered: every name → fallback 0.
        let set = build(&map, |_| 0).expect("batches");
        assert_eq!(set.batch_count, 1);
        assert_eq!(set.batches[0].material, 0);
        assert_eq!(set.batches[0].vertex_count, 9);
    }

    #[test]
    fn the_batches_cover_every_vertex_exactly_once() {
        let map = three_face_map();
        let set = build(&map, |_| 1).expect("batches");
        let covered: i32 = set.batches[..set.batch_count]
            .iter()
            .map(|batch| batch.vertex_count)
            .sum();
        assert_eq!(
            covered,
            i32::try_from(set.vertices.len()).unwrap(),
            "every vertex belongs to exactly one batch"
        );
        let mut expected = 0;
        for batch in &set.batches[..set.batch_count] {
            assert_eq!(batch.first_vertex, expected);
            expected += batch.vertex_count;
        }
    }
}
