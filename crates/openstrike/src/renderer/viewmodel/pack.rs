// Copyright (c) 2026 OpenStrike Project
// pack.rs is part of OpenStrike.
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

//! The video-memory form of the meshes: 20 bytes a vertex, each vertex stored
//! once and named by 16-bit indices. Built at load.

// Load time, not a frame.
#![allow(clippy::disallowed_methods)]
#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::HashMap;

use super::mesh::{Mesh, VERTEX_FLOATS};

/// Bytes of one packed vertex: position (`i16` x3 and padding), normal
/// (`i8` x3), paint (`u8` x4), skin (`u8` x2) and atlas place (`u8` x2).
pub const STRIDE: usize = 20;
/// Steps of the packed position in one model unit, so it reaches `±32`.
pub const POSITION_STEPS: f32 = 1024.0;

/// Where one mesh sits in the shared buffers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Range {
    /// Its first index.
    pub first: usize,
    /// How many indices.
    pub count: i32,
    /// The vertex its indices count from.
    pub base: usize,
}

/// The shared vertex and index data of every mesh.
#[derive(Debug, Default)]
pub struct Packed {
    /// [`STRIDE`] bytes per vertex.
    pub vertices: Vec<u8>,
    /// Three per triangle.
    pub indices: Vec<u16>,
}

fn encode(v: &[f32]) -> [u8; STRIDE] {
    let mut out = [0; STRIDE];
    for axis in 0..3 {
        let p = (v[axis] * POSITION_STEPS).round() as i16;
        out[2 * axis..2 * axis + 2].copy_from_slice(&p.to_ne_bytes());
        out[8 + axis] = ((v[3 + axis] * 127.0).round() as i8).to_ne_bytes()[0];
        out[12 + axis] = (v[6 + axis] * 255.0).round() as u8;
    }
    // The surface kind, `0..=4`, in the alpha byte.
    out[15] = (v[9] * 255.0 / 4.0).round() as u8;
    out[16] = v[10].round() as u8;
    out[17] = (v[11] * 255.0).round() as u8;
    // Steps of a 256th, so that the corners of the atlas squares are exact.
    out[18] = (v[12] * 256.0).round().min(255.0) as u8;
    out[19] = (v[13] * 256.0).round().min(255.0) as u8;
    out
}

impl Packed {
    /// Appends `mesh`, merging the vertices that pack to the same bytes.
    ///
    /// `None` if it has more distinct vertices than an index can name.
    pub fn add(&mut self, mesh: &Mesh) -> Option<Range> {
        let range = Range {
            first: self.indices.len(),
            count: 0,
            base: self.vertices.len() / STRIDE,
        };
        let mut seen: HashMap<[u8; STRIDE], u16> = HashMap::new();
        let (mut unique, mut local) = (Vec::new(), Vec::new());
        for triangle in mesh.data.chunks(3 * VERTEX_FLOATS) {
            let corners: [[u8; STRIDE]; 3] =
                core::array::from_fn(|k| encode(&triangle[k * VERTEX_FLOATS..]));
            // A sliver that packs to a line covers no pixel.
            if corners[0] == corners[1] || corners[1] == corners[2] || corners[0] == corners[2] {
                continue;
            }
            for bytes in corners {
                let next = u16::try_from(unique.len()).ok()?;
                let index = *seen.entry(bytes).or_insert_with(|| {
                    unique.push(bytes);
                    next
                });
                local.push(index);
            }
        }
        // Triangles in an order that reuses transformed vertices, and the
        // vertices in the order they are first read.
        let mut moved = vec![u16::MAX; unique.len()];
        let mut next = 0;
        for index in cache_order(&local, unique.len()) {
            let slot = &mut moved[usize::from(index)];
            if *slot == u16::MAX {
                *slot = next;
                next += 1;
                self.vertices.extend_from_slice(&unique[usize::from(index)]);
            }
            self.indices.push(*slot);
        }
        Some(Range {
            count: i32::try_from(self.indices.len() - range.first).ok()?,
            ..range
        })
    }
}

/// Entries of the post-transform cache the order is made for; old cards have
/// at least this many.
const CACHE: usize = 16;

/// The triangles of `indices` reordered for the vertex cache ("Tipsify",
/// Sander, Nehab and Barczak, 2007): fan round one vertex, then move to the
/// neighbour that will still be cached.
fn cache_order(indices: &[u16], vertices: usize) -> Vec<u16> {
    let mut around = vec![Vec::new(); vertices];
    for (triangle, corners) in indices.chunks(3).enumerate() {
        for &v in corners {
            around[usize::from(v)].push(triangle);
        }
    }
    let mut live: Vec<usize> = around.iter().map(Vec::len).collect();
    let mut entered = vec![0; vertices];
    let mut emitted = vec![false; indices.len() / 3];
    let mut out = Vec::with_capacity(indices.len());
    let mut recent: Vec<usize> = Vec::new();
    let (mut clock, mut cursor) = (CACHE + 1, 0);
    let mut fan = (vertices > 0).then_some(0);
    while let Some(centre) = fan {
        let start = out.len();
        for &triangle in &around[centre] {
            if core::mem::replace(&mut emitted[triangle], true) {
                continue;
            }
            for &index in &indices[3 * triangle..3 * triangle + 3] {
                let v = usize::from(index);
                out.push(index);
                recent.push(v);
                live[v] -= 1;
                if clock - entered[v] > CACHE {
                    entered[v] = clock;
                    clock += 1;
                }
            }
        }
        // The oldest neighbour that survives its own fan in the cache.
        fan = out[start..]
            .iter()
            .map(|&i| usize::from(i))
            .filter(|&v| live[v] > 0)
            .max_by_key(|&v| {
                let age = clock - entered[v];
                if age + 2 * live[v] <= CACHE {
                    age
                } else {
                    0
                }
            });
        // Dead end: back along the trail, then the next untouched vertex.
        while fan.is_none() {
            let Some(v) = recent.pop() else { break };
            fan = (live[v] > 0).then_some(v);
        }
        while fan.is_none() && cursor < vertices {
            fan = (live[cursor] > 0).then_some(cursor);
            cursor += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::viewmodel::{hands::Hand, models};
    use openstrike_core::weapons::WeaponId;

    #[test]
    fn packing_keeps_every_mesh_and_fits_its_formats() {
        let mut meshes: Vec<Mesh> = Hand::ALL.map(|h| super::super::hands::build(h).0).into();
        meshes.push(models::casing());
        for weapon in WeaponId::ALL {
            let parts = models::build(weapon).parts;
            meshes.extend([parts.gun, parts.mag, parts.bolt]);
        }
        let mut packed = Packed::default();
        let (mut floats, mut corners) = (0, 0);
        for mesh in &meshes {
            let range = packed.add(mesh).expect("a mesh fits 16-bit indices");
            floats += mesh.data.len() * size_of::<f32>();
            corners += mesh.vertices();
            let limit = 32.0 - 1.0 / POSITION_STEPS;
            assert!(mesh
                .data
                .chunks(VERTEX_FLOATS)
                .all(|v| v[..3].iter().all(|c| c.abs() < limit)
                    && v[6..9].iter().all(|c| (0.0..=1.0).contains(c))));
            // Only slivers may be dropped.
            assert!(range.count as usize * 100 >= mesh.vertices() * 97);
        }
        let bytes = packed.vertices.len() + packed.indices.len() * size_of::<u16>();
        assert!(bytes * 4 < floats, "{bytes} of {floats}, {corners} corners");
    }
}
