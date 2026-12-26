// Copyright (c) 2026 OpenStrike Project
// sdf.rs is part of OpenStrike.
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

//! Smooth organic surfaces from tapered "bones", meshed once at load.
//!
//! Bones of one digit melt into each other and into the palm, but two digits
//! never melt together, so the fingers stay apart. The surface is meshed with
//! surface nets, and ambient occlusion is baked into the vertex colours.

// Grid indices are small and non negative; the lists grow only at load.
#![allow(
    clippy::many_single_char_names,
    clippy::disallowed_methods,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::suboptimal_flops
)]

use openstrike_core::math::Vec3;

use super::anim::{Skeleton, DIGITS};
use super::mesh::{add, scale, sub, unit, Mesh, Paint, V3};

/// Side of a grid cell, in model units.
const CELL: f32 = 0.126;
/// Blend between the bones of one digit, and between a digit and the palm.
const JOINT: f32 = 0.07;
const WEB: f32 = 0.2;

/// A rounded cone from `a` (radius `ra`) to `b` (radius `rb`).
#[derive(Clone, Copy, Debug)]
pub struct Bone {
    /// Start.
    pub a: V3,
    /// End.
    pub b: V3,
    /// Radius at the start.
    pub ra: f32,
    /// Radius at the end.
    pub rb: f32,
    /// Colour and material.
    pub paint: Paint,
    /// Joint of its digit that moves it, `0..3`; unused in the palm.
    pub joint: usize,
}

/// A palm and the digits that grow from it.
#[derive(Debug, Default)]
pub struct Shape {
    /// The bones every digit melts into.
    pub palm: Vec<Bone>,
    /// Fingers and thumb.
    pub digits: Vec<Vec<Bone>>,
}

fn length(a: V3) -> f32 {
    Vec3::new(a[0], a[1], a[2]).length()
}

fn distance(bone: &Bone, p: V3) -> f32 {
    let ab = sub(bone.b, bone.a);
    let ap = sub(p, bone.a);
    let squared = (ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2]).max(1e-6);
    let t = ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / squared).clamp(0.0, 1.0);
    length(sub(ap, scale(ab, t))) - (bone.ra + (bone.rb - bone.ra) * t)
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

impl Shape {
    fn bones(&self) -> impl Iterator<Item = &Bone> {
        self.palm.iter().chain(self.digits.iter().flatten())
    }

    /// Signed distance to the surface.
    fn field(&self, p: V3) -> f32 {
        let blend = |bones: &[Bone]| {
            bones.iter().map(|b| distance(b, p)).fold(f32::MAX, |d, e| {
                if d < f32::MAX {
                    smooth_min(d, e, JOINT)
                } else {
                    e
                }
            })
        };
        let palm = blend(&self.palm);
        self.digits
            .iter()
            .map(|digit| smooth_min(palm, blend(digit), WEB))
            .fold(palm, f32::min)
    }

    /// The two bones a surface point follows, packed, and the weight of the
    /// first. A digit only ever blends with itself and the palm.
    fn skin(&self, p: V3) -> [f32; 2] {
        /// Half width of the blend across a joint.
        const SOFT: f32 = 0.16;
        let nearest = |bones: &[Bone], joint: Option<usize>| {
            bones
                .iter()
                .filter(|b| joint.is_none_or(|j| b.joint == j))
                .map(|b| distance(b, p))
                .fold(f32::MAX, f32::min)
        };
        let id = |digit: usize, joint: usize| 1 + digit * 3 + joint;
        let mut first = (nearest(&self.palm, None), 0);
        let mut owner = None;
        for (d, digit) in self.digits.iter().enumerate().take(DIGITS) {
            for j in 0..3 {
                let found = nearest(digit, Some(j));
                if found < first.0 {
                    first = (found, id(d, j));
                    owner = Some((d, j));
                }
            }
        }
        let mut second = (f32::MAX, first.1);
        let mut consider = |distance: f32, bone: usize| {
            if distance < second.0 {
                second = (distance, bone);
            }
        };
        match owner {
            Some((d, j)) => {
                if j == 0 {
                    consider(nearest(&self.palm, None), 0);
                } else {
                    consider(nearest(&self.digits[d], Some(j - 1)), id(d, j - 1));
                }
                if j < 2 {
                    consider(nearest(&self.digits[d], Some(j + 1)), id(d, j + 1));
                }
            }
            None => {
                for (d, digit) in self.digits.iter().enumerate().take(DIGITS) {
                    consider(nearest(digit, Some(0)), id(d, 0));
                }
            }
        }
        let weight = (0.5 + (second.0 - first.0) / (2.0 * SOFT)).clamp(0.5, 1.0);
        [(first.1 + 16 * second.1) as f32, weight]
    }

    /// The joints of every digit, in the mesh's mirrored space.
    #[must_use]
    pub fn skeleton(&self) -> Skeleton {
        let mut skeleton = Skeleton::default();
        for (joints, digit) in skeleton.joints.iter_mut().zip(&self.digits) {
            let at = |joint: usize, end: bool| {
                let mut found = digit.iter().filter(|b| b.joint == joint);
                let bone = if end { found.next_back() } else { found.next() };
                bone.map_or([0.0; 3], |b| {
                    let p = if end { b.b } else { b.a };
                    [p[0], p[1], -p[2]]
                })
            };
            *joints = [at(0, false), at(1, false), at(2, false), at(2, true)];
        }
        skeleton
    }

    fn normal(&self, p: V3) -> V3 {
        const E: f32 = 0.02;
        unit(core::array::from_fn(|axis| {
            let mut step = [0.0; 3];
            step[axis] = E;
            self.field(add(p, step)) - self.field(sub(p, step))
        }))
    }

    /// Colour of the nearest bone, darkened where other surfaces crowd in.
    fn paint(&self, p: V3, n: V3) -> Paint {
        let mut paint = self
            .bones()
            .min_by(|a, b| distance(a, p).total_cmp(&distance(b, p)))
            .map_or(
                Paint {
                    rgb: [0.0; 3],
                    kind: 0.0,
                },
                |bone| bone.paint,
            );
        let hidden: f32 = [0.12, 0.26, 0.45]
            .iter()
            .map(|&reach| (1.0 - self.field(add(p, scale(n, reach))) / reach).clamp(0.0, 1.0))
            .sum();
        let light = (1.0 - hidden * 0.27).max(0.35);
        paint.rgb = paint.rgb.map(|c| c * light);
        paint
    }

    /// Adds the surface to `mesh`.
    pub fn mesh_into(&self, mesh: &mut Mesh) {
        let mut low = [f32::MAX; 3];
        let mut high = [f32::MIN; 3];
        for bone in self.bones() {
            let r = bone.ra.max(bone.rb) + CELL * 3.0;
            for axis in 0..3 {
                low[axis] = low[axis].min(bone.a[axis].min(bone.b[axis]) - r);
                high[axis] = high[axis].max(bone.a[axis].max(bone.b[axis]) + r);
            }
        }
        if low[0] > high[0] {
            return;
        }
        let size: [usize; 3] =
            core::array::from_fn(|i| ((high[i] - low[i]) / CELL).ceil() as usize + 1);
        let at = |c: [usize; 3]| c[0] + size[0] * (c[1] + size[1] * c[2]);
        let point = |c: [usize; 3]| core::array::from_fn(|i| low[i] + c[i] as f32 * CELL);
        let cells = size[0] * size[1] * size[2];
        let cell_of = |i: usize| [i % size[0], i / size[0] % size[1], i / size[0] / size[1]];
        let values: Vec<f32> = (0..cells).map(|i| self.field(point(cell_of(i)))).collect();

        // One vertex in every cell the surface crosses.
        let mut vertices: Vec<(V3, V3, Paint, [f32; 2])> = Vec::new();
        let mut index = vec![usize::MAX; cells];
        for (i, slot) in index.iter_mut().enumerate() {
            let c = cell_of(i);
            if (0..3).any(|k| c[k] + 1 >= size[k]) {
                continue;
            }
            let mut sum = [0.0; 3];
            let mut crossings = 0.0;
            for axis in 0..3 {
                for corner in 0..4 {
                    let mut from = c;
                    from[(axis + 1) % 3] += corner & 1;
                    from[(axis + 2) % 3] += corner >> 1;
                    let mut to = from;
                    to[axis] += 1;
                    let (a, b) = (values[at(from)], values[at(to)]);
                    if (a < 0.0) != (b < 0.0) {
                        let p: V3 = point(from);
                        let mut q = p;
                        q[axis] += CELL * a / (a - b);
                        sum = add(sum, q);
                        crossings += 1.0;
                    }
                }
            }
            if crossings > 0.0 {
                let p = scale(sum, 1.0 / crossings);
                let n = self.normal(p);
                *slot = vertices.len();
                vertices.push((p, n, self.paint(p, n), self.skin(p)));
            }
        }

        // One quad across every grid edge the surface crosses.
        for i in 0..cells {
            let c = cell_of(i);
            for axis in 0..3 {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                if c[axis] + 1 >= size[axis] || c[u] == 0 || c[v] == 0 {
                    continue;
                }
                let mut next = c;
                next[axis] += 1;
                if (values[i] < 0.0) == (values[at(next)] < 0.0) {
                    continue;
                }
                let around = [(1, 1), (0, 1), (0, 0), (1, 0)].map(|(du, dv)| {
                    let mut cell = c;
                    cell[u] -= du;
                    cell[v] -= dv;
                    index[at(cell)]
                });
                if around.contains(&usize::MAX) {
                    continue;
                }
                let q = around.map(|k| vertices[k]);
                for t in [[0, 1, 2], [0, 2, 3]] {
                    mesh.skinned(
                        t.map(|k| q[k].0),
                        t.map(|k| q[k].1),
                        t.map(|k| q[k].2),
                        t.map(|k| q[k].3),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Paint = Paint {
        rgb: [0.5; 3],
        kind: 0.0,
    };

    fn finger(x: f32) -> Vec<Bone> {
        Vec::from([Bone {
            a: [x, 0.0, 0.0],
            b: [x, 0.0, 2.0],
            ra: 0.25,
            rb: 0.25,
            paint: PLAIN,
            joint: 0,
        }])
    }

    #[test]
    fn two_digits_side_by_side_do_not_melt_together() {
        let shape = Shape {
            palm: Vec::new(),
            digits: Vec::from([finger(-0.3), finger(0.3)]),
        };
        assert!(shape.field([0.0, 0.0, 1.0]) > 0.0);
    }

    #[test]
    fn the_mesh_hugs_the_surface() {
        let shape = Shape {
            palm: finger(0.0),
            digits: Vec::new(),
        };
        let mut mesh = Mesh::default();
        shape.mesh_into(&mut mesh);
        assert!(mesh.vertices() > 300);
        for vertex in mesh.data.chunks(super::super::mesh::VERTEX_FLOATS) {
            let p = [vertex[0], vertex[1], -vertex[2]];
            assert!(shape.field(p).abs() < CELL * 0.5, "{p:?}");
        }
    }
}
