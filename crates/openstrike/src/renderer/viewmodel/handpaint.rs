// Copyright (c) 2026 OpenStrike Project
// handpaint.rs is part of OpenStrike.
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

//! The painted skin of the hands: stitched leather, bare skin, creases and
//! nails, all made at load. One RGBA atlas, colour in RGB and gloss in alpha.
//!
//! Every face of the hand cage owns a square of the atlas. It is filled by
//! painting the surface of a resting hand where that face lies, with noise
//! taken in space, so no seam shows between squares.

// Texel indices are small and non negative.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::suboptimal_flops,
    clippy::disallowed_methods
)]

use openstrike_core::math::sqrt;

use super::handcage::{
    self, Digit, Spec, Tag, Vert, ALONG, ATLAS, COLUMN, HEM, JOINT, NAIL_X, NAIL_Y, PAINT, SIDE,
};
use super::mesh::V3;

/// Texels per side of the atlas.
pub const SIZE: u32 = ATLAS as u32;

/// A colour and how much it shines.
type Ink = [f32; 4];

const SKIN: V3 = [0.508, 0.356, 0.300];
const FLUSH: V3 = [0.501, 0.308, 0.270];
const PALM: V3 = [0.535, 0.384, 0.335];
const CREASE: V3 = [0.370, 0.228, 0.187];
const NAIL: V3 = [0.531, 0.368, 0.374];
const MOON: V3 = [0.504, 0.444, 0.457];
const EDGE: V3 = [0.512, 0.476, 0.457];
const LEATHER: V3 = [0.064, 0.059, 0.055];
const STRAP: V3 = [0.056, 0.052, 0.048];
const THREAD: V3 = [0.165, 0.150, 0.132];
const WELT: V3 = [0.120, 0.112, 0.103];
const WORN: V3 = [0.100, 0.093, 0.085];

fn mix(a: V3, b: V3, t: f32) -> V3 {
    let t = t.clamp(0.0, 1.0);
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn shade(c: V3, k: f32) -> V3 {
    c.map(|v| v * k)
}

/// A soft bell, `1` at `d = 0` and gone by two widths.
fn bell(d: f32, width: f32) -> f32 {
    let t = (1.0 - (d / width) * (d / width) * 0.25).max(0.0);
    t * t * t * t
}

/// A value in `-1..1` for a lattice point.
fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ (z as u32).wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 32767.5 - 1.0
}

/// Smooth noise in space, `-1..1`.
fn noise(p: V3) -> f32 {
    let cell = p.map(|v| v.floor() as i32);
    let f: V3 = core::array::from_fn(|i| {
        let t = p[i] - p[i].floor();
        t * t * (3.0 - 2.0 * t)
    });
    let mut out = 0.0;
    for corner in 0..8_i32 {
        let d = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
        let weight: f32 = (0..3)
            .map(|i| if d[i] == 1 { f[i] } else { 1.0 - f[i] })
            .product();
        out += weight * hash(cell[0] + d[0], cell[1] + d[1], cell[2] + d[2]);
    }
    out
}

fn scaled(p: V3, k: f32, shift: f32) -> V3 {
    p.map(|v| v * k + shift)
}

/// Bare skin at `p`, in centimetres, and its nail.
fn flesh(p: V3, paint: &[f32]) -> Ink {
    let (joint, side) = (paint[JOINT], paint[SIDE]);
    let (nx, ny) = (paint[NAIL_X].abs(), paint[NAIL_Y]);
    let back = side.clamp(0.0, 1.0);
    let digit = if joint.abs() < 2.5 { 1.0 } else { 0.0 };

    let mut colour = mix(SKIN, PALM, -side);
    colour = mix(colour, FLUSH, bell(joint, 0.42) * back * digit * 0.9);
    colour = mix(colour, FLUSH, ((ny - 0.2) * 0.8).min(0.75) * digit);
    colour = mix(
        colour,
        CREASE,
        bell(joint, 0.085) * side.abs() * digit * 0.35,
    );
    // Broken wrinkles across the joints.
    let wobble = noise(scaled(p, 2.3, 0.0)) * 0.16;
    let lines: f32 = [(-0.20, 0.7), (0.02, 1.0), (0.24, 0.6)]
        .iter()
        .map(|&(at, strength)| bell(joint + wobble - at, 0.042) * strength)
        .sum();
    let broken = (noise(scaled(p, 3.1, 7.0)) * 1.6 + 0.8).clamp(0.0, 1.0);
    let wrinkle =
        (lines * broken).clamp(0.0, 1.0) * (side.abs() * 1.4 - 0.2).clamp(0.0, 1.0) * digit * 0.20;
    colour = [
        colour[0] * (1.0 - wrinkle * 0.55),
        colour[1] * (1.0 - wrinkle * 0.80),
        colour[2] * (1.0 - wrinkle * 0.85),
    ];
    let mottle = noise(scaled(p, 1.3, 3.0)) * 0.6 + noise(scaled(p, 4.0, 0.0)) * 0.4;
    let pores = noise(scaled(p, 14.0, 0.0)) * 0.026;
    colour = [
        colour[0] * (1.0 + mottle * 0.05) + pores,
        colour[1] * (1.0 + mottle * 0.085) + pores,
        colour[2] * (1.0 + mottle * 0.09) + pores,
    ];
    let mut shine = 0.10;

    // An oval nail with its half moon, free edge and fold of skin.
    let x = nx / 0.62;
    let y = (ny - 0.5).abs() / 0.5;
    let round = sqrt(x * x + y * y);
    let square = sqrt(sqrt(x * x * x * x + y * y * y * y));
    let reach = f32::midpoint(round, square);
    let plate = ((1.02 - reach) * 12.0).clamp(0.0, 1.0);
    let fold = bell(reach - 1.11, 0.10) * (1.15 - ny).clamp(0.0, 1.0);
    if nx < 1.1 {
        colour = [
            colour[0] * (1.0 - fold * 0.14),
            colour[1] * (1.0 - fold * 0.25),
            colour[2] * (1.0 - fold * 0.25),
        ];
    }
    if plate > 0.0 {
        let mut nail = shade(NAIL, 1.0 + ((ny - 0.5) * 0.6).clamp(-0.07, 0.14));
        let moon = bell(
            sqrt((nx / 0.42) * (nx / 0.42) + ((ny - 0.04) / 0.2) * ((ny - 0.04) / 0.2)),
            0.9,
        );
        nail = mix(nail, MOON, moon * 0.8);
        let free = (ny - 0.86 + 0.10 * (nx / 0.62) * (nx / 0.62)) * 20.0;
        nail = mix(nail, EDGE, free.clamp(0.0, 1.0) * 0.85);
        nail = shade(nail, 1.0 + noise([nx * 24.0, ny * 2.0, 0.5]) * 0.03);
        colour = mix(colour, nail, plate * 0.92);
        shine += (0.75 - shine) * plate;
    }
    [colour[0], colour[1], colour[2], shine]
}

/// A row of stitches: `across` the row, `along` it.
fn stitch(colour: V3, across: f32, along: f32, width: f32) -> V3 {
    let dash = along - along.floor();
    let thread = bell(across, width) * if dash < 0.62 { 1.0 } else { 0.0 };
    mix(colour, THREAD, thread * 0.85)
}

/// A zigzag row of stitches `amp` either side of its line.
fn zigzag(colour: V3, across: f32, along: f32, amp: f32) -> V3 {
    let wave = ((along - along.floor()) * 2.0 - 1.0).abs() * 2.0 - 1.0;
    let thread = bell(across - wave * amp, 0.05);
    mix(colour, THREAD, thread * 0.8)
}

/// How far outside a rounded rectangle a point is; negative inside.
fn outside(x: f32, y: f32, middle: [f32; 2], half: [f32; 2], round: f32) -> f32 {
    let dx = (x - middle[0]).abs() - half[0] + round;
    let dy = (y - middle[1]).abs() - half[1] + round;
    let (ox, oy) = (dx.max(0.0), dy.max(0.0));
    sqrt(ox * ox + oy * oy) + dx.max(dy).min(0.0) - round
}

/// A piece sewn on, `d` outside its edge: its shadow, the turned edge that
/// catches the light, and the row of stitches inside it.
fn panel(colour: V3, d: f32, along: f32) -> V3 {
    let mut out = shade(colour, 1.0 - bell(d - 0.13, 0.11) * 0.65);
    out = mix(out, WELT, bell(d + 0.06, 0.08) * 0.8);
    // Padding swells towards the middle of the piece.
    out = shade(out, 1.0 + (-d - 0.2).clamp(0.0, 0.8) * 0.22);
    stitch(out, d + 0.30, along, 0.05)
}

/// The leather of the glove at `p`.
fn leather(p: V3, paint: &[f32], tag: Tag) -> Ink {
    let grain = noise(scaled(p, 7.0, 11.0));
    let fine = noise(scaled(p, 17.0, 0.0));
    let worn = noise(scaled(p, 1.1, 5.0));
    let creased = noise([p[0] * 5.0, p[1] * 1.6, p[2] * 5.0]);
    let base = if tag == Tag::Strap { STRAP } else { LEATHER };
    let mut colour = shade(base, 1.0 + grain * 0.22 + fine * 0.14 + creased * 0.16);
    // Worn places turn grey.
    colour = mix(colour, WORN, (worn * 1.1 - 0.1).clamp(0.0, 0.4));
    let along = (p[0] * 0.6 + p[1] + p[2] * 0.8) * 3.4;
    // Round the openings of the stalls.
    colour = stitch(colour, paint[HEM] + 0.20, along, 0.045);
    // Centimetres across and along the palm, by the rings of the cage, so
    // that the seams run with the shape in every pose.
    let side = paint[SIDE];
    let column = paint[COLUMN];
    let [x, y] = [(column - 5.5) * 0.56, paint[ALONG] * 9.0];
    let around = (x - y) * 2.6;
    let mut gloss = 0.0;
    if tag == Tag::Glove && column > -0.5 && y > 0.5 && y < 9.2 {
        if side > 0.3 {
            // The pad over the back of the hand and the band over the knuckles.
            let d = outside(x, y, [0.0, 4.2], [2.3, 2.0], 0.9);
            colour = panel(colour, d, around);
            let band = outside(x, y, [0.0, 8.0], [3.6, 0.70], 0.3);
            colour = panel(colour, band, x * 3.6);
        } else if side < -0.3 {
            // Two gathered seams slant across the palm, each closed in zigzag.
            for [at, slant] in [[3.3, 0.22], [6.4, 0.30]] {
                let d = y - x * slant - at;
                colour = shade(colour, 1.0 - bell(d, 0.16) * 0.55);
                colour = mix(colour, WELT, bell(d - 0.30, 0.10) * 0.55);
                colour = zigzag(colour, d + 0.02, x * 2.6, 0.24);
                let gathers = noise([x * 5.0, y * 1.1, 0.3]);
                colour = shade(colour, 1.0 + gathers * bell(d + 0.6, 0.45) * 0.5);
            }
        }
    }
    if tag == Tag::Strap {
        // A padded band, its edges turned, sewn down in zigzag.
        for edge in [-2.3, 1.4] {
            colour = shade(colour, 1.0 - bell(p[1] - edge - 0.22, 0.10) * 0.60);
            colour = mix(colour, WELT, bell(p[1] - edge, 0.14) * 0.90);
        }
        colour = zigzag(colour, p[1] - 0.85, (p[0] + p[2]) * 2.4, 0.22);
        for row in [-1.75, -0.35] {
            colour = stitch(colour, p[1] - row, (p[0] + p[2]) * 3.0, 0.06);
        }
        gloss = 0.05;
    }
    // Leather gathered into short pleats where it is sewn to the strap.
    let pleat = noise([p[0] * 4.5, p[1] * 0.7, p[2] * 4.5]);
    colour = shade(colour, 1.0 + pleat * bell(p[1] - 2.0, 0.9) * 0.55);
    let shine = 0.22 + grain * 0.12 + gloss;
    [colour[0], colour[1], colour[2], shine]
}

/// The flat, relaxed hand the atlas is painted from, in centimetres.
fn resting() -> Spec {
    let finger = |mcp: V3, lean: f32, lengths: [f32; 3], radius: f32| {
        let mut joints = [mcp; 4];
        for i in 0..3 {
            joints[i + 1] = [
                joints[i][0] + lean * lengths[i],
                joints[i][1] + lengths[i],
                joints[i][2],
            ];
        }
        Digit {
            joints,
            radius,
            back: [0.0, 0.0, 1.0],
            nail: None,
            dims: &[],
        }
    };
    Spec {
        wrist: [[-3.0, 0.2, 0.0], [2.95, 0.2, 0.0]],
        heel: [0.0, 4.7, 0.0],
        fingers: [
            finger([-2.85, 9.1, 0.0], -0.07, [4.1, 2.5, 2.2], 0.99),
            finger([-0.92, 9.5, 0.2], -0.01, [4.5, 2.8, 2.3], 1.00),
            finger([0.98, 9.1, 0.1], 0.06, [4.2, 2.7, 2.3], 0.96),
            finger([2.70, 8.2, -0.15], 0.15, [3.3, 2.1, 2.1], 0.86),
        ],
        chains: [0, 1, 2, 3],
        thumb: Digit {
            joints: [
                [-2.2, 1.6, -0.6],
                [-5.0, 5.2, -1.5],
                [-6.0, 8.0, -2.0],
                [-6.4, 10.5, -2.4],
            ],
            radius: 1.27,
            back: [-0.7, 0.0, 0.7],
            nail: None,
            dims: &[],
        },
        arm: [[0.0, 0.2, 0.0], [0.0, -22.0, 0.0], [0.0, -40.0, 0.0]],
        moving: false,
        palm: &[],
        sculpt: &[],
    }
}

/// Where a texel lies: how far outside its triangle, and on which.
#[derive(Clone, Copy)]
struct Texel {
    outside: f32,
    triangle: [usize; 3],
    weight: [f32; 3],
}

/// The atlas, `SIZE` by `SIZE` RGBA.
#[must_use]
pub fn atlas() -> Vec<u8> {
    let surface = handcage::surface(&resting(), 2);
    let none = Texel {
        outside: f32::MAX,
        triangle: [0; 3],
        weight: [0.0; 3],
    };
    let mut texels = vec![none; ATLAS * ATLAS];
    let mut tags = vec![Tag::Skin; ATLAS * ATLAS];
    for face in &surface.faces {
        let [x0, y0, side] = face.cell;
        for corners in [[0, 1, 2], [0, 2, 3]] {
            let triangle = corners.map(|c| face.verts[c]);
            let [a, b, c] = corners.map(|c| face.uv[c]);
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if area.abs() < 1e-3 {
                continue;
            }
            // The texels near the triangle, the margin of its square too.
            let span = |axis: usize, low: usize| {
                let min = a[axis].min(b[axis]).min(c[axis]) - 4.0;
                let max = a[axis].max(b[axis]).max(c[axis]) + 4.0;
                (min.max(low as f32) as usize)..(max.min((low + side) as f32) as usize)
            };
            for row in span(1, y0) {
                for column in span(0, x0) {
                    let p = [column as f32 + 0.5, row as f32 + 0.5];
                    let edge = |u: [f32; 2], v: [f32; 2]| {
                        ((u[0] - p[0]) * (v[1] - p[1]) - (v[0] - p[0]) * (u[1] - p[1])) / area
                    };
                    let w = [edge(b, c), edge(c, a), edge(a, b)];
                    let outside = -w[0].min(w[1]).min(w[2]).min(0.0);
                    let at = row * ATLAS + column;
                    if outside < texels[at].outside {
                        let inside = w.map(|v| v.max(0.0));
                        let total: f32 = inside.iter().sum();
                        texels[at] = Texel {
                            outside,
                            triangle,
                            weight: inside.map(|v| v / total),
                        };
                        tags[at] = face.tag;
                    }
                }
            }
        }
    }
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    let mut out = Vec::with_capacity(ATLAS * ATLAS * 4);
    for (texel, &tag) in texels.iter().zip(&tags) {
        let ink = if texel.outside < f32::MAX {
            let [a, b, c] = texel.triangle.map(|v| &surface.verts[v]);
            let v: Vert = core::array::from_fn(|i| {
                a[i] * texel.weight[0] + b[i] * texel.weight[1] + c[i] * texel.weight[2]
            });
            let p = [v[0], v[1], v[2]];
            if tag == Tag::Skin {
                flesh(p, &v[PAINT..])
            } else {
                leather(p, &v[PAINT..], tag)
            }
        } else {
            [SKIN[0], SKIN[1], SKIN[2], 0.15]
        };
        out.extend(ink.map(byte));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_owns_its_own_square_inside_the_atlas() {
        let cage = handcage::surface(&resting(), 0);
        let mut taken = vec![false; ATLAS * ATLAS / 256];
        for face in &cage.faces {
            let [x, y, side] = face.cell;
            assert!(x + side <= ATLAS && y + side <= ATLAS, "{:?}", face.cell);
            for row in (y..y + side).step_by(16) {
                for column in (x..x + side).step_by(16) {
                    let square = row / 16 * (ATLAS / 16) + column / 16;
                    assert!(!core::mem::replace(&mut taken[square], true));
                }
            }
        }
    }
}
