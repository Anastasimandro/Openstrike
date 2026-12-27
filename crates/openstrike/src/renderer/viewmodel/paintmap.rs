// Copyright (c) 2026 OpenStrike Project
// paintmap.rs is part of OpenStrike.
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

//! The painted side of one weapon, made at load from its own shapes.
//!
//! One byte per texel over the side view: `128` leaves the colour as it is,
//! less darkens and more lights it. Every part casts a soft contact shadow on
//! what lies behind it, gets a seam round its outline and a lit upper edge;
//! the marks a model asks for (grooves, ports, screws, serrations) go on top.

// Texel indices are small, and the lists grow only at load.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::suboptimal_flops,
    clippy::many_single_char_names,
    clippy::disallowed_methods
)]

use openstrike_core::math::Vec3;

/// Texels of the map, along the barrel and up.
pub const WIDTH: usize = 512;
/// Texels up.
pub const HEIGHT: usize = 256;
/// Model units the map covers, `(z, y)` of its lower left corner and size.
/// The shader in `viewmodel.rs` uses the same numbers.
pub const ORIGIN: [f32; 2] = [-8.0, -7.0];
/// Span of the map in model units.
pub const SPAN: [f32; 2] = [24.0, 12.0];

/// How far a part shades what is behind it.
const SHADOW: f32 = 0.34;
/// Width of the dark seam at an outline, and of the lit edge inside it.
const SEAM: f32 = 0.05;
const EDGE: f32 = 0.13;

/// The side outline of one part and how far out it reaches.
#[derive(Clone, Debug)]
pub struct Stencil {
    /// Its most negative `x`: the side the player sees.
    pub outer: f32,
    /// `(z, y)` corners.
    pub outline: Vec<[f32; 2]>,
}

/// Detail that has no geometry of its own, in `(z, y)`.
#[derive(Clone, Copy, Debug)]
pub enum Mark {
    /// A cut line with a lit lower lip.
    Groove([f32; 2], [f32; 2]),
    /// A sunken rectangle from one corner to the other.
    Recess([f32; 2], [f32; 2]),
    /// A screw or pin head of this radius.
    Screw([f32; 2], f32),
    /// `count` cuts every `step` along `z`, each from `y0` to `y1`, leaning
    /// back by `lean`.
    Cuts {
        /// First cut.
        z: f32,
        /// Distance between cuts.
        step: f32,
        /// How many.
        count: u8,
        /// Lower and upper end.
        y: [f32; 2],
        /// How much the upper end trails the lower one.
        lean: f32,
    },
    /// Grip stippling inside a rectangle.
    Stipple([f32; 2], [f32; 2]),
}

fn length(x: f32, y: f32) -> f32 {
    Vec3::new(x, y, 0.0).length()
}

/// Distance from `p` to the segment `a`-`b`.
fn to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dz, dy) = (b[0] - a[0], b[1] - a[1]);
    let square = (dz * dz + dy * dy).max(1e-6);
    let t = (((p[0] - a[0]) * dz + (p[1] - a[1]) * dy) / square).clamp(0.0, 1.0);
    length(p[0] - a[0] - dz * t, p[1] - a[1] - dy * t)
}

/// Whether `p` is inside the polygon.
fn inside(outline: &[[f32; 2]], p: [f32; 2]) -> bool {
    let mut odd = false;
    let count = outline.len();
    for i in 0..count {
        let (a, b) = (outline[i], outline[(i + 1) % count]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let z = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < z {
                odd = !odd;
            }
        }
    }
    odd
}

/// The texel indices that cover `from..to` on one axis of `size` texels.
fn texels(from: f32, to: f32, axis: usize, size: usize) -> core::ops::Range<usize> {
    let scale = size as f32 / SPAN[axis];
    // One texel of border stays neutral: the sampler clamps to it.
    let low = ((from - ORIGIN[axis]) * scale)
        .floor()
        .clamp(1.0, size as f32 - 1.0);
    let high = ((to - ORIGIN[axis]) * scale)
        .ceil()
        .clamp(1.0, size as f32 - 1.0);
    low as usize..high as usize
}

/// Calls `paint` with every texel of the box and its `(z, y)`.
fn cover(
    map: &mut [f32],
    low: [f32; 2],
    high: [f32; 2],
    mut paint: impl FnMut(&mut f32, [f32; 2]),
) {
    for row in texels(low[1], high[1], 1, HEIGHT) {
        let y = ORIGIN[1] + (row as f32 + 0.5) * SPAN[1] / HEIGHT as f32;
        for column in texels(low[0], high[0], 0, WIDTH) {
            let z = ORIGIN[0] + (column as f32 + 0.5) * SPAN[0] / WIDTH as f32;
            paint(&mut map[row * WIDTH + column], [z, y]);
        }
    }
}

fn part(map: &mut [f32], stencil: &Stencil) {
    let outline = &stencil.outline;
    let mut low = [f32::MAX; 2];
    let mut high = [f32::MIN; 2];
    for point in outline {
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    let tall = (high[1] - low[1]).max(0.1);
    let grown = [low[0] - SHADOW, low[1] - SHADOW];
    let shrunk = [high[0] + SHADOW, high[1] + SHADOW];
    cover(map, grown, shrunk, |value, p| {
        let within = inside(outline, p);
        let near_box = p[0] >= low[0] - SHADOW && p[0] <= high[0] + SHADOW;
        if !near_box {
            return;
        }
        let mut distance = f32::MAX;
        for i in 0..outline.len() {
            distance = distance.min(to_segment(p, outline[i], outline[(i + 1) % outline.len()]));
        }
        if !within {
            if distance < SHADOW {
                *value *= 0.58 + 0.42 * distance / SHADOW;
            }
        } else if distance < SEAM {
            *value = 0.62;
        } else {
            // Light falls from above: brighter up, and on the upper edge.
            *value = 0.84 + 0.3 * (p[1] - low[1]) / tall;
            if distance < EDGE {
                let lit = !inside(outline, [p[0], p[1] + EDGE]);
                *value *= if lit { 1.5 } else { 0.92 };
            }
        }
    });
}

fn line(map: &mut [f32], a: [f32; 2], b: [f32; 2], half: f32, shade: f32) {
    let low = [a[0].min(b[0]) - half, a[1].min(b[1]) - half];
    let high = [a[0].max(b[0]) + half, a[1].max(b[1]) + half];
    cover(map, low, high, |value, p| {
        if to_segment(p, a, b) <= half {
            *value *= shade;
        }
    });
}

fn mark(map: &mut [f32], mark: Mark) {
    match mark {
        Mark::Groove(a, b) => {
            line(map, a, b, 0.05, 0.45);
            let drop = 0.09;
            line(map, [a[0], a[1] - drop], [b[0], b[1] - drop], 0.035, 1.45);
        }
        Mark::Recess(a, b) => {
            cover(map, a, b, |value, _| *value *= 0.55);
            line(map, [a[0], b[1]], [b[0], b[1]], 0.05, 0.6);
            line(map, [a[0], a[1]], [b[0], a[1]], 0.05, 2.3);
            line(map, [b[0], a[1]], [b[0], b[1]], 0.04, 1.9);
        }
        Mark::Screw(c, radius) => {
            let r = [radius, radius];
            cover(
                map,
                [c[0] - r[0], c[1] - r[1]],
                [c[0] + r[0], c[1] + r[1]],
                |value, p| {
                    let d = length(p[0] - c[0], p[1] - c[1]) / radius;
                    if d <= 0.55 {
                        *value *= if p[1] > c[1] { 1.6 } else { 1.15 };
                    } else if d <= 1.0 {
                        *value *= 0.45;
                    }
                },
            );
        }
        Mark::Cuts {
            z,
            step,
            count,
            y,
            lean,
        } => {
            for i in 0..count {
                let at = z + step * f32::from(i);
                line(map, [at, y[0]], [at - lean, y[1]], 0.06, 0.4);
                let lip = at + 0.1;
                line(map, [lip, y[0]], [lip - lean, y[1]], 0.035, 1.4);
            }
        }
        Mark::Stipple(a, b) => {
            cover(map, a, b, |value, p| {
                // A fixed diamond pattern, about four dots per unit.
                let u = ((p[0] + p[1]) * 6.0).floor() as i32;
                let v = ((p[0] - p[1]) * 6.0).floor() as i32;
                *value *= if (u + v).rem_euclid(2) == 0 {
                    0.7
                } else {
                    1.18
                };
            });
        }
    }
}

/// Paints the map of one weapon.
#[must_use]
pub fn paint(stencils: &[Stencil], marks: &[Mark]) -> Vec<u8> {
    let mut map = vec![1.0_f32; WIDTH * HEIGHT];
    let mut order: Vec<&Stencil> = stencils.iter().collect();
    // The farthest first, so that what is outermost ends on top.
    order.sort_by(|a, b| b.outer.total_cmp(&a.outer));
    for stencil in order {
        part(&mut map, stencil);
    }
    for &m in marks {
        mark(&mut map, m);
    }
    map.iter()
        .map(|&v| (v * 128.0).clamp(0.0, 255.0) as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(map: &[u8], z: f32, y: f32) -> u8 {
        let column = ((z - ORIGIN[0]) / SPAN[0] * WIDTH as f32) as usize;
        let row = ((y - ORIGIN[1]) / SPAN[1] * HEIGHT as f32) as usize;
        map[row * WIDTH + column]
    }

    #[test]
    fn a_part_lights_its_top_edge_and_shades_what_is_behind() {
        let square = |z: f32, outer: f32| Stencil {
            outer,
            outline: vec![[z, -1.0], [z + 2.0, -1.0], [z + 2.0, 1.0], [z, 1.0]],
        };
        let map = paint(&[square(0.0, -0.3), square(-3.0, -0.6)], &[]);
        assert_eq!(at(&map, 7.0, 3.0), 128);
        assert!(at(&map, 1.0, 0.92) > at(&map, 1.0, 0.0));
        assert!(at(&map, -0.9, 0.0) < 128, "no contact shadow");
        // The border stays neutral, the sampler clamps to it.
        assert_eq!(map[0], 128);
    }

    #[test]
    fn marks_outside_the_map_are_ignored() {
        let map = paint(&[], &[Mark::Screw([90.0, 90.0], 0.2)]);
        assert!(map.iter().all(|&v| v == 128));
    }
}
