// Copyright (c) 2026 OpenStrike Project
// mesh.rs is part of OpenStrike.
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

//! Builds the triangles of the first-person models at load time.
//!
//! Three shapes are enough: a bevelled side profile (receivers, magazines,
//! stocks), a round tube along the barrel (barrels, scopes) and a tapered limb
//! between two points (fingers, arms). Points are `(x right, y up, z ahead)`;
//! the buffer holds them in GL view space, where ahead is `-z`.

// Vectors and polygon corners are clearer with one letter. The lists grow only
// while the models are built at load, never inside a frame.
#![allow(clippy::many_single_char_names, clippy::disallowed_methods)]

use openstrike_core::math::Vec3;

/// Floats per vertex: position, normal, colour and material.
pub const VERTEX_FLOATS: usize = 10;
/// Sides of a tube or a limb.
const SIDES: u16 = 14;
/// Width of the bevel of a profile.
const BEVEL: f32 = 0.09;

/// Colour and surface of a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// Base colour.
    pub rgb: [f32; 3],
    /// `0` metal, `1` wood, `2` cloth or leather, `3` polymer, `4` glowing.
    pub kind: f32,
}

type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: V3) -> V3 {
    let length = Vec3::new(a[0], a[1], a[2]).length();
    if length > 1e-6 {
        scale(a, 1.0 / length)
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// A growing triangle list.
#[derive(Debug, Default)]
pub struct Mesh {
    /// Interleaved vertices, [`VERTEX_FLOATS`] each.
    pub data: Vec<f32>,
}

impl Mesh {
    /// Number of vertices.
    #[must_use]
    pub fn vertices(&self) -> usize {
        self.data.len() / VERTEX_FLOATS
    }

    /// Adds a triangle, wound so that it faces the side of its normals.
    fn triangle(&mut self, mut p: [V3; 3], mut n: [V3; 3], paint: Paint) {
        let face = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        if dot(face, add(add(n[0], n[1]), n[2])) < 0.0 {
            p.swap(1, 2);
            n.swap(1, 2);
        }
        // Mirroring `z` flips the winding, so the last two swap once more.
        for i in [0, 2, 1] {
            self.data.extend_from_slice(&[
                p[i][0],
                p[i][1],
                -p[i][2],
                n[i][0],
                n[i][1],
                -n[i][2],
                paint.rgb[0],
                paint.rgb[1],
                paint.rgb[2],
                paint.kind,
            ]);
        }
    }

    fn quad(&mut self, p: [V3; 4], n: [V3; 4], paint: Paint) {
        self.triangle([p[0], p[1], p[2]], [n[0], n[1], n[2]], paint);
        self.triangle([p[0], p[2], p[3]], [n[0], n[2], n[3]], paint);
    }

    /// Extrudes the side outline `points` of `(z, y)` to `half` each side of
    /// `x`, with bevelled edges.
    pub fn profile(&mut self, x: f32, half: f32, points: &[[f32; 2]], paint: Paint) {
        let count = points.len();
        let area: f32 = (0..count)
            .map(|i| {
                let (a, b) = (points[i], points[(i + 1) % count]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        let turn = if area >= 0.0 { 1.0 } else { -1.0 };
        // Outward normal of the edge that starts at `i`, in the (z, y) plane.
        let edge = |i: usize| {
            let (a, b) = (points[i], points[(i + 1) % count]);
            let (dz, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = Vec3::new(dz, dy, 0.0).length().max(1e-6);
            [turn * dy / length, -turn * dz / length]
        };
        let bevel = BEVEL.min(half * 0.6);
        let inset: Vec<[f32; 2]> = (0..count)
            .map(|i| {
                let (a, b) = (edge((i + count - 1) % count), edge(i));
                let miter = (1.0 + a[0] * b[0] + a[1] * b[1]).max(0.5);
                [
                    points[i][0] - (a[0] + b[0]) / miter * bevel,
                    points[i][1] - (a[1] + b[1]) / miter * bevel,
                ]
            })
            .collect();
        for side in [-1.0_f32, 1.0] {
            let cap = x + side * half;
            let shoulder = x + side * (half - bevel);
            let out = [side, 0.0, 0.0];
            for [a, b, c] in triangulate(&inset) {
                let at = |i: usize| [cap, inset[i][1], inset[i][0]];
                self.triangle([at(a), at(b), at(c)], [out; 3], paint);
            }
            for i in 0..count {
                let j = (i + 1) % count;
                let e = edge(i);
                let n = unit([side, e[1], e[0]]);
                self.quad(
                    [
                        [cap, inset[i][1], inset[i][0]],
                        [cap, inset[j][1], inset[j][0]],
                        [shoulder, points[j][1], points[j][0]],
                        [shoulder, points[i][1], points[i][0]],
                    ],
                    [n; 4],
                    paint,
                );
            }
        }
        for i in 0..count {
            let j = (i + 1) % count;
            let e = edge(i);
            let n = [0.0, e[1], e[0]];
            let (l, r) = (x - half + bevel, x + half - bevel);
            self.quad(
                [
                    [l, points[i][1], points[i][0]],
                    [l, points[j][1], points[j][0]],
                    [r, points[j][1], points[j][0]],
                    [r, points[i][1], points[i][0]],
                ],
                [n; 4],
                paint,
            );
        }
    }

    /// A smooth tapered cylinder from `a` (radius `ra`) to `b` (radius `rb`)
    /// with flat ends.
    pub fn limb(&mut self, a: V3, b: V3, ra: f32, rb: f32, paint: Paint) {
        let axis = unit(sub(b, a));
        let helper = if axis[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let u = unit(cross(axis, helper));
        let v = cross(axis, u);
        let spoke = |i: u16| {
            let turn = f32::from(i % SIDES) * 360.0 / f32::from(SIDES);
            add(
                scale(u, openstrike_core::math::cos_deg(turn)),
                scale(v, openstrike_core::math::sin_deg(turn)),
            )
        };
        for i in 0..SIDES {
            let (m, n) = (spoke(i), spoke(i + 1));
            let (a0, a1) = (add(a, scale(m, ra)), add(a, scale(n, ra)));
            let (b0, b1) = (add(b, scale(m, rb)), add(b, scale(n, rb)));
            self.quad([a0, a1, b1, b0], [m, n, n, m], paint);
            self.triangle([a, a0, a1], [scale(axis, -1.0); 3], paint);
            self.triangle([b, b0, b1], [axis; 3], paint);
        }
    }

    /// A round part along the barrel, from `z0` to `z1`.
    pub fn tube(&mut self, x: f32, y: f32, z0: f32, z1: f32, radius: f32, paint: Paint) {
        self.limb([x, y, z0], [x, y, z1], radius, radius, paint);
    }

    /// A chain of limbs with rounded joints: a finger or an arm.
    pub fn chain(&mut self, points: &[V3], ra: f32, rb: f32, paint: Paint) {
        let last = points.len().saturating_sub(1).max(1);
        let radius = |i: usize| {
            ra + (rb - ra) * f32::from(u8::try_from(i).unwrap_or(0))
                / f32::from(u8::try_from(last).unwrap_or(1))
        };
        for (i, pair) in points.windows(2).enumerate() {
            self.limb(pair[0], pair[1], radius(i), radius(i + 1), paint);
            // A short nub rounds the end of the segment off.
            let tip = add(
                pair[1],
                scale(unit(sub(pair[1], pair[0])), radius(i + 1) * 0.6),
            );
            self.limb(pair[1], tip, radius(i + 1), radius(i + 1) * 0.45, paint);
        }
    }
}

/// Ear clipping of a simple polygon.
fn triangulate(points: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let turn = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let count = points.len();
    let area: f32 = (0..count)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % count]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut left: Vec<usize> = (0..count).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
            turn(points[a], points[b], points[c]) * sign > 0.0
                && !left.iter().any(|&p| {
                    p != a
                        && p != b
                        && p != c
                        && turn(points[a], points[b], points[p]) * sign >= 0.0
                        && turn(points[b], points[c], points[p]) * sign >= 0.0
                        && turn(points[c], points[a], points[p]) * sign >= 0.0
                })
        });
        let i = ear.unwrap_or(0);
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    if let [a, b, c] = left[..] {
        out.push([a, b, c]);
    }
    out
}
