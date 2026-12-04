// Copyright (c) 2026 OpenStrike Project
// broadphase.rs is part of OpenStrike.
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

//! Uniform grid over the map triangles (task `M-5`).
//!
//! The legacy `broadphase.c` built a grid that nothing called, and it was
//! hard-coded to a 512×512×192 world with `u16` indices (finding F-24). This
//! port is integrated instead (`sistemas/02_FISICA_Y_COLISIONES.md` §3):
//!
//! - the grid bounds and the cell size come from the loaded map, never from a
//!   constant;
//! - triangle indices are `u32`, and every triangle is copied once with its
//!   normal and its AABB precomputed at load time;
//! - the grid is built once at load, where heap allocation is allowed
//!   (`04_REFERENCIA_C99.md` §4);
//! - queries go through a visitor, so **a query never allocates**;
//! - the per-cell lists are compact (`starts` plus `indices`), so no cell can
//!   overflow a per-cell array and lose a triangle.
//!
//! `tests/collision.rs` proves that the grid finds the same triangles as the
//! brute-force path, which is the same grid with a single cell
//! ([`Broadphase::build_brute_force`]).

#![allow(clippy::missing_const_for_fn)]
// The cell maths mirrors the frozen C operation by operation so that the golden
// traces stay bit-identical: FMA (`mul_add`) rounds differently (see `math`).
#![allow(clippy::suboptimal_flops)]

use core::fmt;

use super::{GEOMETRIC_EPSILON, PARALLEL_EPSILON, PLAYER_RADIUS};
use crate::map::Map;
use crate::math::Vec3;

/// Upper bound of grid cells per axis.
///
/// The cell grows until the grid fits, so it never needs more than 64 cells per
/// axis: 262,144 cells, about 1 MiB of `starts`.
pub const MAX_CELLS_PER_AXIS: f32 = 64.0;

/// Smallest cell edge, in units: twice the player radius.
///
/// A narrower cell would hold each triangle several times without gaining
/// precision. The test room (512 units wide) then needs 16 cells per axis.
const MIN_CELL_SIZE: f32 = 2.0 * PLAYER_RADIUS;

/// One triangle of the map, copied into the grid when it is built.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tri {
    /// First vertex, in world space.
    pub v0: Vec3,
    /// Second vertex, in world space.
    pub v1: Vec3,
    /// Third vertex, in world space.
    pub v2: Vec3,
    /// Normalised normal, precomputed at load.
    pub normal: Vec3,
    /// Minimum corner of the triangle AABB.
    pub mins: Vec3,
    /// Maximum corner of the triangle AABB.
    pub maxs: Vec3,
}

impl Tri {
    /// Builds a triangle from its three vertices.
    ///
    /// The normal and the AABB are precomputed here, once, so a query never
    /// repeats the work. A degenerate triangle normalises to
    /// [`Vec3::ZERO`] (`math.rs` documents why), which the floor and wall
    /// filters treat as "neither floor nor wall".
    #[inline]
    #[must_use]
    pub fn from_vertices(v0: Vec3, v1: Vec3, v2: Vec3) -> Self {
        let normal = v1.sub(v0).cross(v2.sub(v0)).normalize();
        Self {
            v0,
            v1,
            v2,
            normal,
            mins: Vec3::new(
                v0.x.min(v1.x).min(v2.x),
                v0.y.min(v1.y).min(v2.y),
                v0.z.min(v1.z).min(v2.z),
            ),
            maxs: Vec3::new(
                v0.x.max(v1.x).max(v2.x),
                v0.y.max(v1.y).max(v2.y),
                v0.z.max(v1.z).max(v2.z),
            ),
        }
    }
}

/// A uniform grid of triangles, built from the map bounds.
///
/// The value owns the triangles, so a collision query needs no `Map`
/// reference and the map can stay immutable in `Box<Map>`.
pub struct Broadphase {
    /// Minimum corner of the grid box.
    grid_min: Vec3,
    /// Edge of one cell per axis; the default grid uses one value on all
    /// three axes.
    cell_size: Vec3,
    /// Number of cells per axis.
    dims: [u32; 3],
    /// `starts[cell]..starts[cell + 1]` indexes [`Broadphase::indices`].
    starts: Box<[u32]>,
    /// Triangle indices, grouped by cell.
    indices: Box<[u32]>,
    /// The triangles, in map order: face by face, three vertices each.
    triangles: Box<[Tri]>,
}

impl Broadphase {
    /// Builds the grid from a loaded map, with the default cell size.
    ///
    /// The cell size is derived from the map extents and the player radius
    /// (see [`MIN_CELL_SIZE`] and [`MAX_CELLS_PER_AXIS`]), so no map size is
    /// hard-coded (`03_CODIGO_MAP.md` A.5).
    #[must_use]
    pub fn build(map: &Map) -> Self {
        Self::build_with_cell_size(map, default_cell_size_of(map.bounds_min, map.bounds_max))
    }

    /// Builds the grid with an explicit cell edge in units.
    ///
    /// The tests build two sizes (`M-5` §12); the game uses [`Self::build`].
    #[must_use]
    pub fn build_with_cell_size(map: &Map, cell_size: f32) -> Self {
        let cell_size = if cell_size.is_finite() && cell_size > GEOMETRIC_EPSILON {
            cell_size
        } else {
            GEOMETRIC_EPSILON
        };
        let cell = Vec3::new(cell_size, cell_size, cell_size);
        Self::from_triangles(collect_triangles(map), cell, map.bounds_min, map.bounds_max)
    }

    /// Builds the brute-force reference: one cell holding every triangle.
    ///
    /// `tests/collision.rs` compares this grid with the real one over 10,000
    /// random queries; the game never builds it.
    #[doc(hidden)]
    #[must_use]
    pub fn build_brute_force(map: &Map) -> Self {
        let extent = map.bounds_max.sub(map.bounds_min);
        let cell = Vec3::new(
            extent.x.max(GEOMETRIC_EPSILON),
            extent.y.max(GEOMETRIC_EPSILON),
            extent.z.max(GEOMETRIC_EPSILON),
        );
        Self::from_triangles(collect_triangles(map), cell, map.bounds_min, map.bounds_max)
    }

    /// Builds the grid from a triangle soup (tests and tools only).
    ///
    /// The `M-5` acceptance criteria include a synthetic 50,000-triangle map,
    /// which is far larger than `MAP_MAX_VERTICES` allows for a map file, so
    /// the test needs a way in that does not go through [`Map`].
    #[doc(hidden)]
    #[must_use]
    pub fn build_from_vertices(vertices: &[[Vec3; 3]]) -> Self {
        let mut mins = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut maxs = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for triangle in vertices {
            for vertex in triangle {
                mins = Vec3::new(
                    mins.x.min(vertex.x),
                    mins.y.min(vertex.y),
                    mins.z.min(vertex.z),
                );
                maxs = Vec3::new(
                    maxs.x.max(vertex.x),
                    maxs.y.max(vertex.y),
                    maxs.z.max(vertex.z),
                );
            }
        }
        let mut triangles: Box<[Tri]> = vec![Tri::default(); vertices.len()].into_boxed_slice();
        for (slot, triangle) in triangles.iter_mut().zip(vertices) {
            *slot = Tri::from_vertices(triangle[0], triangle[1], triangle[2]);
        }
        let cell_size = default_cell_size_of(mins, maxs);
        Self::from_triangles(
            triangles,
            Vec3::new(cell_size, cell_size, cell_size),
            mins,
            maxs,
        )
    }

    /// Allocates the compact cell tables and fills them.
    ///
    /// Allocation happens here only, once, at load time: `04` §4 allows it and
    /// the queries below never allocate (`tests/no_alloc.rs` counts).
    #[allow(clippy::disallowed_methods)] // init-time allocation only, never a query
    fn from_triangles(
        triangles: Box<[Tri]>,
        cell_size: Vec3,
        grid_min: Vec3,
        grid_max: Vec3,
    ) -> Self {
        let cell_size = Vec3::new(
            cell_size.x.max(GEOMETRIC_EPSILON),
            cell_size.y.max(GEOMETRIC_EPSILON),
            cell_size.z.max(GEOMETRIC_EPSILON),
        );
        let extent = grid_max.sub(grid_min);
        let dims = [
            cell_count(extent.x, cell_size.x),
            cell_count(extent.y, cell_size.y),
            cell_count(extent.z, cell_size.z),
        ];
        let cells = dims[0] * dims[1] * dims[2];
        let cell_count_usize = usize::try_from(cells).unwrap_or(usize::MAX);

        // First pass: how many triangles overlap each cell.
        let mut counts: Box<[u32]> = vec![0_u32; cell_count_usize].into_boxed_slice();
        for triangle in &triangles {
            for_each_cell_of(
                triangle.mins,
                triangle.maxs,
                grid_min,
                cell_size,
                dims,
                |cell| {
                    let index = usize::try_from(cell).unwrap_or(usize::MAX);
                    if let Some(count) = counts.get_mut(index) {
                        *count = count.saturating_add(1);
                    }
                },
            );
        }

        // Prefix sum: the start of every cell list.
        let mut starts: Box<[u32]> =
            vec![0_u32; cell_count_usize.saturating_add(1)].into_boxed_slice();
        let mut total = 0_u32;
        for cell in 0..cell_count_usize {
            if let Some(slot) = starts.get_mut(cell) {
                *slot = total;
            }
            total = total.saturating_add(counts.get(cell).copied().unwrap_or(0));
        }
        if let Some(slot) = starts.get_mut(cell_count_usize) {
            *slot = total;
        }

        // Second pass: write every triangle index into its cells.
        let mut indices: Box<[u32]> =
            vec![0_u32; usize::try_from(total).unwrap_or(usize::MAX)].into_boxed_slice();
        let mut cursors = starts.get(..cell_count_usize).unwrap_or(&[]).to_vec();
        for (triangle_index, triangle) in triangles.iter().enumerate() {
            let Ok(index) = u32::try_from(triangle_index) else {
                continue;
            };
            for_each_cell_of(
                triangle.mins,
                triangle.maxs,
                grid_min,
                cell_size,
                dims,
                |cell| {
                    let cursor_index = usize::try_from(cell).unwrap_or(usize::MAX);
                    let Some(cursor) = cursors.get_mut(cursor_index) else {
                        return;
                    };
                    let slot = usize::try_from(*cursor).unwrap_or(usize::MAX);
                    if let Some(entry) = indices.get_mut(slot) {
                        *entry = index;
                    }
                    *cursor = cursor.saturating_add(1);
                },
            );
        }

        Self {
            grid_min,
            cell_size,
            dims,
            starts,
            indices,
            triangles,
        }
    }

    /// Number of triangles in the grid.
    #[inline]
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// The triangle at `index`, in map order.
    #[inline]
    #[must_use]
    pub fn triangle(&self, index: u32) -> Option<&Tri> {
        self.triangles.get(usize::try_from(index).ok()?)
    }

    /// True when the grid holds no triangle (an empty map).
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// The cell edge in units, as the grid was built.
    #[inline]
    #[must_use]
    pub fn cell_size(&self) -> f32 {
        self.cell_size.x
    }

    /// Calls `visit` for every triangle whose AABB overlaps `[mins, maxs]`.
    ///
    /// The visitor returns `false` to stop. A triangle that lies in several
    /// cells of the query is visited once per cell: the callers of `M-5` are
    /// idempotent, which keeps the query free of a duplicate table.
    pub fn for_each_in_aabb(
        &self,
        mins: Vec3,
        maxs: Vec3,
        mut visit: impl FnMut(u32, &Tri) -> bool,
    ) {
        let min = [
            cell_coord(mins.x, self.grid_min.x, self.cell_size.x, self.dims[0]),
            cell_coord(mins.y, self.grid_min.y, self.cell_size.y, self.dims[1]),
            cell_coord(mins.z, self.grid_min.z, self.cell_size.z, self.dims[2]),
        ];
        let max = [
            cell_coord(maxs.x, self.grid_min.x, self.cell_size.x, self.dims[0]),
            cell_coord(maxs.y, self.grid_min.y, self.cell_size.y, self.dims[1]),
            cell_coord(maxs.z, self.grid_min.z, self.cell_size.z, self.dims[2]),
        ];
        let (x0, x1) = ordered(min[0], max[0]);
        let (y0, y1) = ordered(min[1], max[1]);
        let (z0, z1) = ordered(min[2], max[2]);
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                for cz in z0..=z1 {
                    if !self.visit_cell([cx, cy, cz], &mut visit) {
                        return;
                    }
                }
            }
        }
    }

    /// Calls `visit` for every triangle of every cell a ray crosses.
    ///
    /// `dir` may be any non-zero length: it is normalised here, and `max_t` is
    /// measured in world units. The traversal is the 3D DDA of the legacy code
    /// (`broadphase.c`, Amanatides–Woo), with a correct entry point for a ray
    /// that starts outside the grid.
    pub fn for_each_on_ray(
        &self,
        orig: Vec3,
        dir: Vec3,
        max_t: f32,
        mut visit: impl FnMut(u32, &Tri) -> bool,
    ) {
        let length = dir.length();
        if length <= 0.0 || !length.is_finite() || max_t <= 0.0 || !max_t.is_finite() {
            return;
        }
        let direction = dir.scale(1.0 / length);
        let grid_min = self.grid_min;
        // Maximum corner of the grid box.
        let grid_max = Vec3::new(
            grid_min.x + self.cell_size.x * cells_as_f32(self.dims[0]),
            grid_min.y + self.cell_size.y * cells_as_f32(self.dims[1]),
            grid_min.z + self.cell_size.z * cells_as_f32(self.dims[2]),
        );

        // Slab test against the grid box: entry and exit distances.
        let mut enter = 0.0_f32;
        let mut exit = max_t;
        for axis in 0..3 {
            let origin = component(orig, axis);
            let along = component(direction, axis);
            let lo = component(grid_min, axis);
            let hi = component(grid_max, axis);
            if along.abs() <= PARALLEL_EPSILON {
                if origin < lo || origin > hi {
                    return;
                }
                continue;
            }
            let inverse = 1.0 / along;
            let mut near = (lo - origin) * inverse;
            let mut far = (hi - origin) * inverse;
            if near > far {
                core::mem::swap(&mut near, &mut far);
            }
            enter = enter.max(near);
            exit = exit.min(far);
        }
        if enter > exit || !enter.is_finite() || !exit.is_finite() {
            return;
        }

        // Cell of the entry point and the distance to the next boundary.
        let entry = orig.add(direction.scale(enter.max(0.0)));
        let mut cells = [
            cell_coord(entry.x, grid_min.x, self.cell_size.x, self.dims[0]),
            cell_coord(entry.y, grid_min.y, self.cell_size.y, self.dims[1]),
            cell_coord(entry.z, grid_min.z, self.cell_size.z, self.dims[2]),
        ];
        let mut t_max = [f32::INFINITY; 3];
        let mut t_delta = [f32::INFINITY; 3];
        let mut step = [0_i64; 3];
        for axis in 0..3 {
            let along = component(direction, axis);
            let edge = component(self.cell_size, axis);
            let boundary = component(grid_min, axis) + cells_as_f32(cells[axis]) * edge;
            if along > PARALLEL_EPSILON {
                step[axis] = 1;
                t_max[axis] = (boundary + edge - component(orig, axis)) / along;
                t_delta[axis] = edge / along;
            } else if along < -PARALLEL_EPSILON {
                step[axis] = -1;
                t_max[axis] = (boundary - component(orig, axis)) / along;
                t_delta[axis] = edge / -along;
            }
        }

        // A ray crosses at most one cell per axis per step.
        let steps = self.dims[0]
            .saturating_add(self.dims[1])
            .saturating_add(self.dims[2]);
        for _ in 0..steps.saturating_add(2) {
            if !self.visit_cell(cells, &mut visit) {
                return;
            }
            let axis = if t_max[0] <= t_max[1] && t_max[0] <= t_max[2] {
                0
            } else if t_max[1] <= t_max[2] {
                1
            } else {
                2
            };
            let next = t_max[axis];
            if next > exit || next.is_nan() {
                return;
            }
            let moved = i64::from(cells[axis]) + step[axis];
            if moved < 0 || moved >= i64::from(self.dims[axis]) {
                return;
            }
            cells[axis] = u32::try_from(moved).unwrap_or(0);
            t_max[axis] += t_delta[axis];
        }
    }

    /// Calls `visit` for every triangle of every cell a segment crosses.
    ///
    /// A segment of zero length queries the single cell of its point.
    pub fn for_each_on_segment(&self, a: Vec3, b: Vec3, visit: impl FnMut(u32, &Tri) -> bool) {
        let delta = b.sub(a);
        let length = delta.length();
        if length <= 0.0 || !length.is_finite() {
            self.for_each_in_aabb(
                Vec3::new(
                    a.x - GEOMETRIC_EPSILON,
                    a.y - GEOMETRIC_EPSILON,
                    a.z - GEOMETRIC_EPSILON,
                ),
                Vec3::new(
                    a.x + GEOMETRIC_EPSILON,
                    a.y + GEOMETRIC_EPSILON,
                    a.z + GEOMETRIC_EPSILON,
                ),
                visit,
            );
            return;
        }
        self.for_each_on_ray(a, delta, length, visit);
    }

    /// Visits every triangle of one cell; returns `false` when the visitor
    /// stops.
    fn visit_cell(&self, cells: [u32; 3], visit: &mut impl FnMut(u32, &Tri) -> bool) -> bool {
        let index = cell_index(cells, self.dims);
        let Some(cell) = usize::try_from(index).ok() else {
            return true;
        };
        let (Some(&start), Some(&end)) = (self.starts.get(cell), self.starts.get(cell + 1)) else {
            return true;
        };
        for slot in start..end {
            let Ok(slot) = usize::try_from(slot) else {
                continue;
            };
            let Some(&triangle_index) = self.indices.get(slot) else {
                continue;
            };
            let Ok(triangle_index_usize) = usize::try_from(triangle_index) else {
                continue;
            };
            let Some(triangle) = self.triangles.get(triangle_index_usize) else {
                continue;
            };
            if !visit(triangle_index, triangle) {
                return false;
            }
        }
        true
    }
}

// A `Broadphase` owns up to 50,000 triangles: the derived `Debug` would print
// all of them.
impl fmt::Debug for Broadphase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Broadphase")
            .field("grid_min", &self.grid_min)
            .field("cell_size", &self.cell_size)
            .field("dims", &self.dims)
            .field("triangles", &self.triangles.len())
            .finish_non_exhaustive()
    }
}

/// Copies every triangle of the map, in the C order: face by face.
fn collect_triangles(map: &Map) -> Box<[Tri]> {
    let count = map
        .faces()
        .iter()
        .map(|face| usize::try_from(face.vertex_count / 3).unwrap_or(0))
        .sum::<usize>();
    let vertices = map.vertices();
    let mut triangles: Box<[Tri]> = vec![Tri::default(); count].into_boxed_slice();
    let mut cursor = 0_usize;
    for face in map.faces() {
        let base = usize::try_from(face.vertex_start).unwrap_or(usize::MAX);
        let vertices_in_face = usize::try_from(face.vertex_count).unwrap_or(0);
        let mut offset = 0_usize;
        while offset + 2 < vertices_in_face {
            let first = vertices.get(base + offset).map(|vertex| vertex.pos);
            let second = vertices.get(base + offset + 1).map(|vertex| vertex.pos);
            let third = vertices.get(base + offset + 2).map(|vertex| vertex.pos);
            let (Some(first), Some(second), Some(third)) = (first, second, third) else {
                break;
            };
            let Some(slot) = triangles.get_mut(cursor) else {
                break;
            };
            *slot = Tri::from_vertices(
                Vec3::new(first[0], first[1], first[2]),
                Vec3::new(second[0], second[1], second[2]),
                Vec3::new(third[0], third[1], third[2]),
            );
            cursor += 1;
            offset += 3;
        }
    }
    triangles
}

/// The default cell edge for a box: the extents divided by the cell bound,
/// but never below [`MIN_CELL_SIZE`].
fn default_cell_size_of(mins: Vec3, maxs: Vec3) -> f32 {
    let extent = maxs.sub(mins);
    let largest = extent.x.max(extent.y).max(extent.z);
    if !largest.is_finite() || largest <= 0.0 {
        return MIN_CELL_SIZE;
    }
    (largest / MAX_CELLS_PER_AXIS).max(MIN_CELL_SIZE)
}

/// Number of cells on one axis for an extent, clamped to `1..=MAX_CELLS_PER_AXIS`.
// The conversion is total: the value is clamped first and Rust's `f32` to `u32`
// cast saturates instead of wrapping.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn cell_count(extent: f32, cell_size: f32) -> u32 {
    let ratio = extent / cell_size;
    if !ratio.is_finite() {
        return 1;
    }
    (ratio.ceil().clamp(1.0, MAX_CELLS_PER_AXIS) as u32).max(1)
}

/// Cell coordinate of one axis, clamped to `0..cells`.
// Rust's `f32` to `u32` cast saturates (negative to 0, huge to `u32::MAX`), and
// the result is clamped to the last cell, so the conversion is total.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn cell_coord(value: f32, min: f32, cell_size: f32, cells: u32) -> u32 {
    let relative = (value - min) / cell_size;
    if !relative.is_finite() {
        return 0;
    }
    (relative.floor() as u32).min(cells.saturating_sub(1))
}

/// `u32` to `f32` for the grid extent: the cell count is at most 64, so the
/// conversion is exact, but clippy cannot see the range.
#[allow(clippy::cast_precision_loss)]
fn cells_as_f32(cells: u32) -> f32 {
    cells as f32
}

/// Linear index of a cell, as in the C code: x-major, then y, then z.
fn cell_index(cells: [u32; 3], dims: [u32; 3]) -> u32 {
    (cells[0] * dims[1] + cells[1]) * dims[2] + cells[2]
}

/// Calls `action` for every cell a triangle AABB overlaps.
fn for_each_cell_of(
    mins: Vec3,
    maxs: Vec3,
    grid_min: Vec3,
    cell_size: Vec3,
    dims: [u32; 3],
    mut action: impl FnMut(u32),
) {
    let min = [
        cell_coord(mins.x, grid_min.x, cell_size.x, dims[0]),
        cell_coord(mins.y, grid_min.y, cell_size.y, dims[1]),
        cell_coord(mins.z, grid_min.z, cell_size.z, dims[2]),
    ];
    let max = [
        cell_coord(maxs.x, grid_min.x, cell_size.x, dims[0]),
        cell_coord(maxs.y, grid_min.y, cell_size.y, dims[1]),
        cell_coord(maxs.z, grid_min.z, cell_size.z, dims[2]),
    ];
    let (x0, x1) = ordered(min[0], max[0]);
    let (y0, y1) = ordered(min[1], max[1]);
    let (z0, z1) = ordered(min[2], max[2]);
    for cx in x0..=x1 {
        for cy in y0..=y1 {
            for cz in z0..=z1 {
                action(cell_index([cx, cy, cz], dims));
            }
        }
    }
}

/// The smaller and the larger of two cell coordinates.
fn ordered(a: u32, b: u32) -> (u32, u32) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// One component of a vector, by axis: 0 = x, 1 = y, 2 = z.
fn component(vector: Vec3, axis: usize) -> f32 {
    match axis {
        0 => vector.x,
        1 => vector.y,
        _ => vector.z,
    }
}
