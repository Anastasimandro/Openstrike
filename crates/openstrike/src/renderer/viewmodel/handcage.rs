// Copyright (c) 2026 OpenStrike Project
// handcage.rs is part of OpenStrike.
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

//! The control cage of a gloved hand and its forearm, and its smoothing.
//!
//! One closed mesh of quads placed by hand: rings along the arm and the palm,
//! four fingers grown out of the knuckle end and the thumb out of the side of
//! the palm, with loops round every joint. One step of Catmull-Clark
//! subdivision rounds it, and the game draws the cage laid onto that round
//! shape ([`light`]). Every pose has the same faces in the same order, so one
//! painted atlas serves them all.

// Load time only; short names read best in the geometry.
#![allow(
    clippy::disallowed_methods,
    clippy::cast_precision_loss,
    clippy::suboptimal_flops,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::too_many_lines
)]

use std::cmp::Ordering;
use std::collections::HashMap;

use openstrike_core::math::sqrt;

use super::mesh::{add, cross, dot, scale, sub, unit, V3};

/// Floats per vertex: position, the painting coordinates and the bone weights.
pub const FLOATS: usize = PAINT + PAINTS + WEIGHTS;
/// Where the painting coordinates start.
pub const PAINT: usize = 3;
/// Distance to the nearest joint in finger radii.
pub const JOINT: usize = 0;
/// `1` on the back of a finger, `-1` on its pad.
pub const SIDE: usize = 1;
/// Unsigned place across the nail, `1` at the side of the finger.
pub const NAIL_X: usize = 2;
/// Place along the nail, `0` at its root and `1` at the free edge.
pub const NAIL_Y: usize = 3;
/// Distance from the opening of the glove stall, in finger radii.
pub const HEM: usize = 4;
/// Which of the twelve columns across the knuckles.
pub const COLUMN: usize = 5;
/// How far along the palm, from `0` at the wrist to `1` at the knuckles; `9`
/// on the fingers and `-9` on the arm and the thumb.
pub const ALONG: usize = 6;
const PAINTS: usize = 7;
/// Where the bone weights start: the root and three bones per digit.
pub const WEIGHTS_AT: usize = PAINT + PAINTS;
const WEIGHTS: usize = 16;

/// One vertex and everything that is smoothed with it.
pub type Vert = [f32; FLOATS];

/// What a face is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    /// Bare skin.
    Skin,
    /// The leather of the glove.
    Glove,
    /// The strap round the wrist.
    Strap,
}

/// Side of the atlas in texels.
pub const ATLAS: usize = 2048;
/// Texels of the square each face of a digit is painted into, and of the rest.
const BIG: usize = 64;
const SMALL: usize = 64;
/// Margin kept round a face inside its square.
const INSET: usize = 8;
/// Rows of big squares; the small ones fill the rest.
const BIG_ROWS: usize = 21;

/// A face with its place in the atlas.
#[derive(Clone, Debug)]
pub struct Face {
    /// Its corners, in order.
    pub verts: Vec<usize>,
    /// Atlas texels of each corner.
    pub uv: Vec<[f32; 2]>,
    /// What it is made of.
    pub tag: Tag,
    /// The square of the atlas it owns, `(x, y, side)`.
    pub cell: [usize; 3],
}

/// A digit: its joints from the knuckle out, how thick it is, which way the
/// back of it faces and, if not that way, where its nail looks.
#[derive(Clone, Copy, Debug)]
pub struct Digit {
    /// Knuckle, two joints and the tip.
    pub joints: [V3; 4],
    /// Half its thickness at the knuckle.
    pub radius: f32,
    /// Which way its back faces.
    pub back: V3,
    /// Where the nail looks, if elsewhere.
    pub nail: Option<V3>,
    /// Measured cross sections, if any, in order along the digit.
    pub dims: &'static [Station],
}

/// A measured cut through the wrist or palm: its middle from its own point,
/// half its width and half its depth.
pub type Cut = [f32; 5];

/// One measured cross section of a digit: joints from the knuckle, half width,
/// half height and how far its middle lies from the bone.
pub type Station = [f32; 6];

/// The cross section `u` joints along, from the first station on.
fn station(dims: &[Station], u: f32) -> Option<Station> {
    let first = dims.first()?;
    if u < first[0] {
        return None;
    }
    let last = dims[dims.len() - 1];
    Some(dims.windows(2).find(|w| u <= w[1][0]).map_or(last, |w| {
        let t = (u - w[0][0]) / (w[1][0] - w[0][0]);
        core::array::from_fn(|i| w[0][i] + (w[1][i] - w[0][i]) * t)
    }))
}

/// Everything one hand is made of.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// The edges of the wrist, thumb side first.
    pub wrist: [V3; 2],
    /// A point the middle of the palm passes through.
    pub heel: V3,
    /// Index, middle, ring and little finger.
    pub fingers: [Digit; 4],
    /// The bone chain of each of those four.
    pub chains: [usize; 4],
    /// The thumb.
    pub thumb: Digit,
    /// Wrist, elbow and shoulder.
    pub arm: [V3; 3],
    /// Whether the digits get bones.
    pub moving: bool,
    /// Measured cuts through the wrist and palm, from up the forearm to the
    /// knuckles. Without them the palm is the drawn one.
    pub palm: &'static [Cut],
    /// How far each point of the wrist, palm and root of the thumb stands
    /// out from where the cuts alone leave it, measured.
    pub sculpt: &'static [f32],
}

/// How thick the arm is where it ends.
pub const END_RADIUS: f32 = 1.5;

/// Past the shoulder, so that no lens reaches the cut end of an arm.
#[must_use]
pub fn beyond(elbow: V3, shoulder: V3) -> V3 {
    core::array::from_fn(|i| shoulder[i] + (shoulder[i] - elbow[i]) * 2.4)
}

fn lerp(a: V3, b: V3, t: f32) -> V3 {
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn norm(a: V3) -> f32 {
    sqrt(dot(a, a))
}

/// The part of `v` across the unit `axis`, as a unit vector.
fn across(v: V3, axis: V3) -> V3 {
    unit(sub(v, scale(axis, dot(v, axis))))
}

/// `v` carried along by the turn that takes the direction `from` to `to`.
fn carry(v: V3, from: V3, to: V3) -> V3 {
    let axis = cross(from, to);
    let c = dot(from, to);
    if c < -0.95 {
        return v;
    }
    add(
        add(scale(v, c), cross(axis, v)),
        scale(axis, dot(axis, v) / (1.0 + c)),
    )
}

/// Cross section of a digit in units of half width and height, from the top
/// of the thumb side over the back, down the far side and along the pad.
const ROUND: [[f32; 2]; 8] = [
    [-0.66, 0.80],
    [0.0, 1.04],
    [0.66, 0.80],
    [1.05, -0.02],
    [0.70, -0.86],
    [0.0, -1.06],
    [-0.70, -0.86],
    [-1.05, -0.02],
];
/// The same at the end of the thumb: a flat back over a broad pad.
const FLAT: [[f32; 2]; 8] = [
    [-0.80, 0.74],
    [0.0, 0.90],
    [0.80, 0.74],
    [1.07, 0.02],
    [0.66, -0.82],
    [0.0, -1.08],
    [-0.66, -0.82],
    [-1.07, 0.02],
];
const SIDES: [f32; 8] = [0.6, 1.0, 0.6, 0.0, -0.6, -1.0, -0.6, 0.0];
const NAIL_ACROSS: [f32; 8] = [0.66, 0.0, 0.66, 1.3, 2.2, 3.0, 2.2, 1.3];

/// The frames along a digit.
struct Chain {
    points: [V3; 4],
    ahead: [V3; 3],
    back: [V3; 3],
    /// Distance to each joint from the knuckle.
    at: [f32; 4],
}

impl Chain {
    fn new(digit: &Digit) -> Self {
        let points = digit.joints;
        let ahead: [V3; 3] = core::array::from_fn(|i| unit(sub(points[i + 1], points[i])));
        let mut back = [across(digit.back, ahead[0]); 3];
        for i in 1..3 {
            back[i] = across(carry(back[i - 1], ahead[i - 1], ahead[i]), ahead[i]);
        }
        let mut at = [0.0; 4];
        for i in 0..3 {
            at[i + 1] = at[i] + norm(sub(points[i + 1], points[i])).max(0.05);
        }
        Self {
            points,
            ahead,
            back,
            at,
        }
    }

    /// Centre, direction and back of the digit `s` from the knuckle.
    fn frame(&self, s: f32) -> (V3, V3, V3) {
        for j in 1..3 {
            if (s - self.at[j]).abs() < 1e-4 {
                let ahead = unit(add(self.ahead[j - 1], self.ahead[j]));
                let back = across(add(self.back[j - 1], self.back[j]), ahead);
                return (self.points[j], ahead, back);
            }
        }
        let j = usize::from(s > self.at[1]) + usize::from(s > self.at[2]);
        (
            add(self.points[j], scale(self.ahead[j], s - self.at[j])),
            self.ahead[j],
            self.back[j],
        )
    }

    /// `s` in joints: `0` at the knuckle, `1` and `2` at the next two.
    fn joints(&self, s: f32) -> f32 {
        let j = usize::from(s > self.at[1]) + usize::from(s > self.at[2]);
        j as f32 + (s - self.at[j]) / (self.at[j + 1] - self.at[j])
    }
}

/// The weights of a vertex of digit `number` at `s` joints along it.
fn weights(number: usize, s: f32, blend: f32) -> [f32; WEIGHTS] {
    let mut out = [0.0; WEIGHTS];
    let bone = |joint: usize| 1 + number * 3 + joint;
    for (joint, pivot) in [0.0, 1.0, 2.0].into_iter().enumerate() {
        let reach = if joint == 0 { blend } else { 0.18 };
        if (s - pivot).abs() < reach {
            let before = if joint == 0 { 0 } else { bone(joint - 1) };
            let share = 0.5 + (s - pivot) / (2.0 * reach);
            out[bone(joint)] += share;
            out[before] += 1.0 - share;
            return out;
        }
    }
    let at = if s < 0.0 {
        0
    } else if s < 1.0 {
        bone(0)
    } else if s < 2.0 {
        bone(1)
    } else {
        bone(2)
    };
    out[at] = 1.0;
    out
}

fn root() -> [f32; WEIGHTS] {
    let mut out = [0.0; WEIGHTS];
    out[0] = 1.0;
    out
}

/// Painting coordinates of a vertex that is neither digit nor knuckle.
const PLAIN: [f32; PAINTS] = [9.0, 0.0, 3.0, -4.0, -9.0, -9.0, -9.0];

/// The cage being built.
#[derive(Default)]
struct Cage {
    verts: Vec<Vert>,
    faces: Vec<Face>,
    big: usize,
    small: usize,
}

impl Cage {
    fn add(&mut self, p: V3, paint: [f32; PAINTS], weights: [f32; WEIGHTS]) -> usize {
        let mut v = [0.0; FLOATS];
        v[..PAINT].copy_from_slice(&p);
        v[PAINT..WEIGHTS_AT].copy_from_slice(&paint);
        v[WEIGHTS_AT..].copy_from_slice(&weights);
        self.verts.push(v);
        self.verts.len() - 1
    }

    fn at(&self, i: usize) -> V3 {
        [self.verts[i][0], self.verts[i][1], self.verts[i][2]]
    }

    fn face(&mut self, verts: &[usize], tag: Tag, digit: bool) {
        let cell = if digit {
            let n = self.big;
            self.big += 1;
            let per = ATLAS / BIG;
            [n % per * BIG, n / per * BIG, BIG]
        } else {
            let n = self.small;
            self.small += 1;
            let per = ATLAS / SMALL;
            [n % per * SMALL, BIG_ROWS * BIG + n / per * SMALL, SMALL]
        };
        let [x, y, side] = cell;
        let (low, high) = (INSET as f32, (side - INSET) as f32);
        let corners = [[low, low], [high, low], [high, high], [low, high]];
        let uv = (0..verts.len())
            .map(|i| {
                let [u, v] = if verts.len() == 4 {
                    corners[i]
                } else {
                    [side as f32 / 2.0; 2]
                };
                [x as f32 + u, y as f32 + v]
            })
            .collect();
        self.faces.push(Face {
            verts: verts.to_vec(),
            uv,
            tag,
            cell,
        });
    }

    /// The band between two rings of a digit.
    fn tube(&mut self, a: &[usize; 8], b: &[usize; 8], tag: Tag) {
        for k in 0..8 {
            let j = (k + 1) % 8;
            self.face(&[a[k], a[j], b[j], b[k]], tag, true);
        }
    }

    /// Closes the end of a digit with four quads round a point.
    fn tip(&mut self, ring: &[usize; 8], ahead: V3, reach: f32) {
        let mut centre = [0.0; 3];
        for &v in ring {
            centre = add(centre, scale(self.at(v), 0.125));
        }
        let mut paint = PLAIN;
        paint[NAIL_X] = 0.0;
        paint[NAIL_Y] = 1.6;
        paint[ALONG] = self.verts[ring[0]][PAINT + ALONG];
        let weight: [f32; WEIGHTS] = core::array::from_fn(|i| self.verts[ring[0]][WEIGHTS_AT + i]);
        let c = self.add(add(centre, scale(ahead, reach)), paint, weight);
        let [a, b, d, e, f, g, h, i] = *ring;
        self.face(&[a, b, c, i], Tag::Skin, true);
        self.face(&[b, d, e, c], Tag::Skin, true);
        self.face(&[c, e, f, g], Tag::Skin, true);
        self.face(&[i, c, g, h], Tag::Skin, true);
    }
}

/// One ring of a digit to be placed.
struct Loop {
    s: f32,
    wide: f32,
    top: f32,
    pad: f32,
    /// How far towards the flat end of a thumb.
    flat: f32,
    /// How far this ring stands out of the measured skin.
    lip: f32,
    /// The material of the band that ends on this ring.
    tag: Tag,
}

impl Loop {
    const fn new(s: f32, wide: f32, top: f32, pad: f32, tag: Tag) -> Self {
        Self {
            s,
            wide,
            top,
            pad,
            flat: 0.0,
            lip: 1.0,
            tag,
        }
    }

    const fn lip(mut self, lip: f32) -> Self {
        self.lip = lip;
        self
    }

    const fn flat(mut self, flat: f32) -> Self {
        self.flat = flat;
        self
    }
}

/// What the rings of one digit share.
struct Wear {
    chain: Chain,
    /// Towards which side of the cross section its second half points.
    sideways: V3,
    /// Its bone chain, or none.
    number: Option<usize>,
    blend: f32,
    /// The back of its last segment, turned to where the nail looks.
    nail: Option<V3>,
    hem: f32,
    radius: f32,
    dims: &'static [Station],
    /// Root and free edge of the nail.
    plate: [f32; 2],
    /// The columns its cross section falls in.
    column: [f32; 8],
    /// What it says of its place along the palm.
    along: f32,
    /// Half the room to the neighbouring fingers at each joint.
    room: [f32; 4],
}

impl Wear {
    /// Where the eight points of `ring` would fall.
    fn ring_points(&self, ring: &Loop) -> [V3; 8] {
        let mut scratch = Cage::default();
        let placed = self.ring(&mut scratch, ring);
        placed.map(|v| scratch.at(v))
    }

    fn ring(&self, cage: &mut Cage, ring: &Loop) -> [usize; 8] {
        let (mut centre, ahead, mut back) = self.chain.frame(ring.s);
        if let Some(nail) = self.nail {
            let part = ((ring.s - self.chain.at[1]) / (self.chain.at[2] - self.chain.at[1]))
                .clamp(0.0, 1.0);
            back = across(lerp(back, across(nail, ahead), part), ahead);
        }
        let mut side = unit(cross(ahead, back));
        if dot(side, self.sideways) < 0.0 {
            side = scale(side, -1.0);
        }
        // Neighbours touch but never cross.
        let j = usize::from(ring.s > self.chain.at[1]) + usize::from(ring.s > self.chain.at[2]);
        let part = ((ring.s - self.chain.at[j]) / (self.chain.at[j + 1] - self.chain.at[j]))
            .clamp(0.0, 1.0);
        let room = self.room[j] + (self.room[j + 1] - self.room[j]) * part;
        let (mut wide, mut top, mut pad) = (ring.wide, ring.top, ring.pad);
        if let Some([_, w, h, x, y, z]) = station(self.dims, self.chain.joints(ring.s)) {
            wide = w * ring.lip;
            top = h * ring.lip;
            pad = h * ring.lip;
            centre = add(centre, [x, y, z]);
        }
        let wide = wide.min(room);
        let weight = self
            .number
            .map_or_else(root, |n| weights(n, self.chain.joints(ring.s), self.blend));
        let joint = [1, 2]
            .map(|j| (ring.s - self.chain.at[j]) / self.radius)
            .into_iter()
            .fold(
                9.0_f32,
                |best, d| if d.abs() < best.abs() { d } else { best },
            );
        core::array::from_fn(|k| {
            let [x, y] = ROUND[k];
            let [fx, fy] = FLAT[k];
            let (x, y) = (x + (fx - x) * ring.flat, y + (fy - y) * ring.flat);
            let height = y * if y > 0.0 { top } else { pad };
            let mut p = add(add(centre, scale(side, x * wide)), scale(back, height));
            // The pads of a bent joint must not pass through each other.
            if y < 0.3 {
                for j in 1..3 {
                    let ds = ring.s - self.chain.at[j];
                    if ds.abs() < 1e-4 || ds.abs() > 2.0 * self.radius {
                        continue;
                    }
                    // Neither side of the crease may cross the plane that
                    // halves the joint.
                    let half = unit(add(self.chain.ahead[j - 1], self.chain.ahead[j]));
                    let way = ds.signum();
                    let along = self.chain.ahead[if ds < 0.0 { j - 1 } else { j }];
                    let clear = dot(sub(p, self.chain.points[j]), half) * way;
                    let gap = (ds.abs() * 0.5).min(0.14 * self.radius);
                    if clear < gap {
                        let slide = (gap - clear) / dot(along, half).max(0.4);
                        p = add(p, scale(along, slide * way));
                    }
                }
            }
            let [from, to] = self.plate;
            let paint = [
                joint.clamp(-2.0, 2.0),
                SIDES[k],
                NAIL_ACROSS[k],
                (ring.s - from) / (to - from),
                (ring.s - self.hem) / self.radius,
                self.column[k],
                self.along,
            ];
            cage.add(p, paint, weight)
        })
    }

    /// Grows the digit from the ring `from` and closes it. The first rings
    /// are drawn `into` the part of the way from `from` to the ring after
    /// them, each swelled by a share of its width, so that a thick root leaves
    /// the palm in one full slope.
    fn grow(
        &self,
        cage: &mut Cage,
        from: [usize; 8],
        loops: &[Loop],
        into: &[[f32; 2]],
    ) -> Vec<[usize; 8]> {
        let mut grown = Vec::with_capacity(loops.len());
        let to = loops.get(into.len()).map(|l| self.ring_points(l));
        let mut previous = from;
        for (i, ring) in loops.iter().enumerate() {
            let next = self.ring(cage, ring);
            if let (Some(to), Some(&[part, swell])) = (to.as_ref(), into.get(i)) {
                let heart = lerp(middle(&from.map(|v| cage.at(v))), middle(to), part);
                for k in 0..8 {
                    let straight = lerp(cage.at(from[k]), to[k], part);
                    let p = lerp(heart, straight, 1.0 + swell);
                    cage.verts[next[k]][..3].copy_from_slice(&p);
                }
            }
            cage.tube(&previous, &next, ring.tag);
            previous = next;
            grown.push(next);
        }
        let end = loops.last().map_or(0.0, |l| l.s);
        cage.tip(&previous, self.chain.frame(end).1, self.radius * 0.16);
        grown
    }
}

/// Rings of the thumb that take a measured shape with the palm.
const ROOT_LOOPS: usize = 6;

/// Where the first rings of the thumb lie between the palm and its knuckle,
/// and how full each one is.
const THENAR: [[f32; 2]; 4] = [[0.22, 0.10], [0.45, 0.20], [0.66, 0.18], [0.84, 0.08]];

/// The half width of a finger where its root leaves the palm.
fn girth(digit: &Digit) -> f32 {
    digit.radius * 1.08
}

/// Loops from the root of a finger to its tip.
fn finger_loops(wear: &Wear, a: f32) -> Vec<Loop> {
    let [_, one, two, end] = wear.chain.at;
    let (p, q, d) = (one, two - one, end - two);
    let near = |k: f32, length: f32, part: f32| (k * a).min(length * part);
    let (w1, w2, w3) = (a * 0.94, a * 0.82, a * 0.72);
    let l = |s: f32, wide: f32, top: f32, pad: f32| {
        Loop::new(s, wide, wide * top, wide * pad, Tag::Skin)
    };
    let hem = wear.hem;
    vec![
        Loop::new(hem, a * 1.14, a * 1.19, a * 1.23, Tag::Glove).lip(1.14),
        Loop::new(hem + 0.04 * a, a * 0.97, a * 0.88, a * 0.95, Tag::Glove),
        l(hem + near(0.5, p, 0.14), a * 0.98, 0.90, 1.02),
        l(one - near(0.68, p, 0.22), w1 * 1.00, 0.92, 1.00),
        l(one - near(0.27, p, 0.10), w1 * 1.00, 0.96, 0.84),
        l(one, w1 * 1.02, 1.04, 0.84),
        l(one + near(0.27, q, 0.14), w1 * 0.99, 0.95, 0.84),
        l(one + near(0.72, q, 0.34), w1 * 0.95, 0.90, 1.05),
        l(two - near(0.53, q, 0.28), w2 * 1.01, 0.91, 0.97),
        l(two - near(0.20, q, 0.10), w2 * 1.02, 0.95, 0.84),
        l(two, w2 * 1.04, 1.00, 0.86),
        l(two + d * 0.12, w2 * 1.01, 0.90, 0.86),
        l(two + d * 0.30, w2 * 1.00, 0.78, 1.00),
        l(two + d * 0.55, (w2 + w3) * 0.51, 0.70, 1.06),
        l(two + d * 0.94, w3 * 0.78, 0.66, 0.78),
        l(two + d * 1.05, w3 * 0.45, 0.55, 0.50),
    ]
}

/// The thumb, `k` model units to the centimetre of the hand it was drawn on.
fn thumb_loops(wear: &Wear, k: f32) -> Vec<Loop> {
    let [_, a, b, e] = wear.chain.at;
    let (first, last) = (b - a, e - b);
    let near = |c: f32, length: f32, part: f32| (c * k).min(length * part);
    let l = |s: f32, wide: f32, top: f32, pad: f32, tag: Tag| {
        Loop::new(s, wide * k, wide * top * k, wide * pad * k, tag)
    };
    let hem = wear.hem;
    vec![
        l(a * 0.34, 1.62, 0.98, 1.14, Tag::Glove),
        l(a * 0.64, 1.52, 0.98, 1.16, Tag::Glove),
        l(a - near(0.80, a, 0.20), 1.38, 1.00, 1.26, Tag::Glove),
        l(a, 1.30, 1.07, 1.12, Tag::Glove),
        l(a + near(0.80, first, 0.28), 1.14, 0.98, 1.10, Tag::Glove),
        l(hem, 1.20, 1.06, 1.16, Tag::Glove).lip(1.14),
        l(hem + 0.04 * k, 1.04, 0.90, 1.02, Tag::Glove),
        l(b - near(0.95, first, 0.30), 1.00, 0.82, 0.94, Tag::Skin).flat(0.1),
        l(b - near(0.36, first, 0.14), 1.06, 0.94, 0.90, Tag::Skin).flat(0.2),
        l(b, 1.11, 1.03, 0.90, Tag::Skin).flat(0.3),
        l(b + near(0.32, last, 0.14), 1.05, 0.88, 0.84, Tag::Skin).flat(0.45),
        l(b + last * 0.32, 1.03, 0.74, 1.00, Tag::Skin).flat(0.8),
        l(b + last * 0.58, 1.08, 0.66, 1.22, Tag::Skin).flat(1.0),
        l(b + last * 0.80, 0.93, 0.62, 1.06, Tag::Skin).flat(1.0),
        l(b + last * 0.96, 0.68, 0.54, 0.78, Tag::Skin).flat(0.8),
        l(b + last * 1.09, 0.34, 0.36, 0.40, Tag::Skin).flat(0.4),
    ]
}

/// Piecewise linear through `points` of `(x, y)`.
fn curve(points: &[[f32; 2]], x: f32) -> f32 {
    let i = points
        .iter()
        .rposition(|p| p[0] <= x)
        .unwrap_or(0)
        .min(points.len() - 2);
    let [a, b] = [points[i], points[i + 1]];
    a[1] + (b[1] - a[1]) * ((x - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0)
}

/// Height of the back and of the palm across a ring, in centimetres.
type Profile = (&'static [[f32; 2]], &'static [[f32; 2]]);

/// Rings of the palm from the wrist: how far along to the knuckles, and shape.
const PALM: [(f32, Profile); 5] = [
    (
        0.0,
        (
            &[[0.0, 1.2], [0.25, 1.9], [0.75, 1.85], [1.0, 1.1]],
            &[
                [0.0, -1.4],
                [0.2, -1.85],
                [0.55, -1.8],
                [0.85, -2.05],
                [1.0, -1.3],
            ],
        ),
    ),
    (
        0.13,
        (
            &[[0.0, 1.1], [0.25, 1.75], [0.75, 1.7], [1.0, 1.0]],
            &[
                [0.0, -1.4],
                [0.2, -2.05],
                [0.55, -1.7],
                [0.85, -2.0],
                [1.0, -1.3],
            ],
        ),
    ),
    (
        0.32,
        (
            &[[0.0, 0.9], [0.25, 1.55], [0.75, 1.5], [1.0, 0.8]],
            &[
                [0.0, -1.7],
                [0.18, -2.45],
                [0.5, -1.45],
                [0.85, -2.1],
                [1.0, -1.4],
            ],
        ),
    ),
    (
        0.55,
        (
            &[[0.0, 0.75], [0.25, 1.45], [0.75, 1.35], [1.0, 0.6]],
            &[
                [0.0, -1.6],
                [0.18, -2.3],
                [0.5, -1.15],
                [0.82, -1.8],
                [1.0, -1.2],
            ],
        ),
    ),
    (
        0.78,
        (
            &[[0.0, 0.8], [0.3, 1.3], [0.7, 1.25], [1.0, 0.55]],
            &[
                [0.0, -1.1],
                [0.2, -1.5],
                [0.5, -1.1],
                [0.8, -1.45],
                [1.0, -0.95],
            ],
        ),
    ),
];

/// A ring of the arm or the palm: twelve across the back, twelve across the
/// palm and one at each side.
#[derive(Clone, Copy)]
struct Band {
    top: [usize; 12],
    bottom: [usize; 12],
    thumb_side: usize,
    far_side: usize,
}

impl Band {
    /// Round the ring: the back, the far side, the palm and the thumb side.
    fn round(&self) -> [usize; 26] {
        core::array::from_fn(|i| match i {
            0..=11 => self.top[i],
            12 => self.far_side,
            13..=24 => self.bottom[24 - i],
            _ => self.thumb_side,
        })
    }
}

/// Paint coordinates of a place on the palm.
fn palm_paint(column: f32, side: f32, along: f32) -> [f32; PAINTS] {
    let mut paint = PLAIN;
    paint[ALONG] = along;
    paint[SIDE] = side;
    paint[COLUMN] = column;
    paint
}

/// An elliptic ring of the arm.
fn oval(cage: &mut Cage, centre: V3, side: V3, back: V3, wide: f32, high: f32) -> Band {
    let mut place = |angle: f32| {
        let (s, c) = (
            openstrike_core::math::sin_deg(angle),
            openstrike_core::math::cos_deg(angle),
        );
        let p = add(add(centre, scale(side, c * wide)), scale(back, s * high));
        cage.add(p, palm_paint(-9.0, s, -9.0), root())
    };
    let angle = |i: usize| 180.0 - (i + 1) as f32 * 180.0 / 13.0;
    Band {
        top: core::array::from_fn(|i| place(angle(i))),
        bottom: core::array::from_fn(|i| place(-angle(i))),
        thumb_side: place(180.0),
        far_side: place(0.0),
    }
}

/// A ring of the wrist or palm from a measured cut: a full oval, boxier than a
/// round one, `along` of the way to the knuckles or `-9` up the arm.
fn cut_ring(
    cage: &mut Cage,
    centre: V3,
    [side, back]: [V3; 2],
    [wide, high]: [f32; 2],
    along: f32,
) -> Band {
    let mut place = |angle: f32, column: f32| {
        let (s, c) = (
            openstrike_core::math::sin_deg(angle),
            openstrike_core::math::cos_deg(angle),
        );
        // A little squared off, as a glove is.
        let full = |v: f32| v * (1.25 - 0.25 * v.abs());
        let p = add(
            add(centre, scale(side, full(c) * wide)),
            scale(back, full(s) * high),
        );
        let face = if s.abs() < 0.01 { 0.0 } else { s.signum() };
        cage.add(p, palm_paint(column, face, along), root())
    };
    let angle = |i: usize| 180.0 - (i + 1) as f32 * 180.0 / 13.0;
    Band {
        top: core::array::from_fn(|i| place(angle(i), i as f32)),
        bottom: core::array::from_fn(|i| place(-angle(i), i as f32)),
        thumb_side: place(180.0, 0.0),
        far_side: place(0.0, 11.0),
    }
}

/// Slides forward the points of a ring that fall behind the ring before it, so
/// that the inside of a bent wrist does not crumple into a flap.
fn unfold(cage: &mut Cage, rings: &[Band]) {
    for pair in rings.windows(2) {
        let [before, after] = [pair[0].round(), pair[1].round()];
        let step = sub(
            middle(&after.map(|v| cage.at(v))),
            middle(&before.map(|v| cage.at(v))),
        );
        let (ahead, gap) = (unit(step), norm(step) * 0.5);
        for (&from, &to) in before.iter().zip(&after) {
            let short = gap - dot(sub(cage.at(to), cage.at(from)), ahead);
            if short > 0.0 {
                let p = add(cage.at(to), scale(ahead, short));
                cage.verts[to][..3].copy_from_slice(&p);
            }
        }
    }
}

/// The cage of `spec`.
fn cage(spec: &Spec) -> (Vec<Vert>, Vec<Face>, Vec<usize>) {
    let mut cage = Cage::default();
    let chains: [Chain; 4] = core::array::from_fn(|i| Chain::new(&spec.fingers[i]));
    // Centimetres of the drawn hand in model units.
    let k = spec.fingers.iter().map(|f| f.radius).sum::<f32>() / 4.0 / 1.04;

    // Towards the little finger, at each knuckle.
    let knuckles: [V3; 4] = core::array::from_fn(|i| spec.fingers[i].joints[0]);
    let line = unit(sub(knuckles[3], knuckles[0]));
    let ulnar: [V3; 4] = core::array::from_fn(|i| {
        let mut side = unit(cross(chains[i].ahead[0], chains[i].back[0]));
        if dot(side, line) < 0.0 {
            side = scale(side, -1.0);
        }
        side
    });

    // The wrist.
    let [radial, outer] = spec.wrist;
    let wrist = lerp(radial, outer, 0.5);
    let half = scale(sub(outer, radial), 0.5);
    let knuckle = knuckles
        .iter()
        .fold([0.0; 3], |sum, &p| add(sum, scale(p, 0.25)));
    let ahead = unit(sub(knuckle, wrist));
    let side = across(half, ahead);
    // A right hand or a left one, told by its fingers: with the knuckles bent
    // the palm cannot tell which of its faces is the back.
    let hand: f32 = (0..4)
        .map(|i| dot(cross(ulnar[i], chains[i].back[0]), chains[i].ahead[0]))
        .sum::<f32>()
        .signum();
    let mut back = unit(cross(side, ahead));
    if dot(cross(side, back), ahead) * hand < 0.0 {
        back = scale(back, -1.0);
    }
    let bulge = sub(spec.heel, lerp(wrist, knuckle, 0.5));

    // Half the distance to the nearer neighbour, joint by joint.
    let rooms: [[f32; 4]; 4] = core::array::from_fn(|i| {
        core::array::from_fn(|j| {
            [i.checked_sub(1), (i < 3).then_some(i + 1)]
                .into_iter()
                .flatten()
                .map(|n| norm(sub(spec.fingers[n].joints[j], spec.fingers[i].joints[j])))
                .fold(9.0, f32::min)
                * 0.49
                / (1.0 + 0.04 * j as f32)
        })
    });

    // Knuckle points of the twelve columns.
    let column = |c: usize| {
        let finger = c / 3;
        let x = [-0.66, 0.0, 0.66][c % 3] * girth(&spec.fingers[finger]).min(rooms[finger][0]);
        (
            add(knuckles[finger], scale(ulnar[finger], x)),
            chains[finger].back[0],
        )
    };

    // The arm, from past the shoulder to the wrist.
    let [_, elbow, shoulder] = spec.arm;
    let along = |t: f32| lerp(wrist, elbow, t);
    let path = [
        (beyond(elbow, shoulder), END_RADIUS, END_RADIUS),
        (shoulder, 1.45, 1.45),
        (elbow, 1.22, 1.18),
        (along(0.76), 1.30, 1.18),
        (along(0.48), 1.12, 0.98),
        (along(0.24), 0.84, 0.70),
        (along(0.09), norm(half) * 0.92, 1.30 * k),
    ];
    let mut rings: Vec<Band> = Vec::new();
    for (i, &(centre, wide, high)) in path.iter().enumerate() {
        let next = path.get(i + 1).map_or(wrist, |p| p.0);
        let before = if i == 0 { centre } else { path[i - 1].0 };
        let axis = unit(sub(next, before));
        let s = across(side, axis);
        let mut n = unit(cross(s, axis));
        if dot(cross(s, n), axis) * hand < 0.0 {
            n = scale(n, -1.0);
        }
        rings.push(oval(&mut cage, centre, s, n, wide, high));
    }
    let arm_rings = rings.len();
    // The side and back of a cut square to `axis`, `t` of the way to the fingers.
    let frame = |axis: V3, t: f32| {
        let width = lerp(unit(half), unit(sub(knuckles[3], knuckles[0])), t);
        let s = across(width, axis);
        let mut n = unit(cross(s, axis));
        if dot(cross(s, n), axis) * hand < 0.0 {
            n = scale(n, -1.0);
        }
        [s, n]
    };
    // The two rings nearest the wrist take the measured forearm.
    if !spec.palm.is_empty() {
        for (i, share) in [(0_usize, 0.225), (1, 0.09)] {
            let [x, y, z, wide, high]: Cut = spec.palm[i];
            let axes = frame(unit(sub(wrist, elbow)), 0.0);
            let centre = add(along(share), [x, y, z]);
            rings[arm_rings - 2 + i] = cut_ring(&mut cage, centre, axes, [wide, high], -9.0);
        }
    }

    // The palm.
    for (number, &(t, (tops, bottoms))) in PALM.iter().enumerate() {
        if let Some(&[x, y, z, wide, high]) = spec.palm.get(number + 2) {
            let centre = add(lerp(wrist, knuckle, t), [x, y, z]);
            let axes = frame(ahead, t);
            // The strap stands proud of the leather.
            let proud = if number < 2 { 0.07 } else { 0.0 };
            // The cuts take in the root of the thumb, which the thumb draws
            // itself: hold the palm back on that side so it has room to.
            let held = [0.10, 0.20, 0.35, 0.30, 0.10][number];
            let centre = add(centre, scale(axes[0], held * 0.5));
            let size = [wide + proud - held * 0.5, high + proud];
            rings.push(cut_ring(&mut cage, centre, axes, size, t));
            continue;
        }
        let arch = scale(bulge, 4.0 * t * (1.0 - t));
        // The strap stands proud of the leather.
        let proud = if number < 2 { 0.22 * k } else { 0.0 };
        let mut place = |from: V3, to: V3, lean: V3, height: f32, paint: [f32; PAINTS]| {
            let n = unit(lerp(back, lean, t));
            let p = add(add(lerp(from, to, t), arch), scale(n, height));
            cage.add(p, paint, root())
        };
        let span = |c: usize| add(wrist, scale(half, -0.9 + 1.8 * c as f32 / 11.0));
        let top = core::array::from_fn(|c| {
            let (to, lean) = column(c);
            let h = curve(tops, c as f32 / 11.0) * k + proud;
            place(span(c), to, lean, h, palm_paint(c as f32, 1.0, t))
        });
        let bottom = core::array::from_fn(|c| {
            let (to, lean) = column(c);
            let h = curve(bottoms, c as f32 / 11.0) * k - proud;
            place(span(c), to, lean, h, palm_paint(c as f32, -1.0, t))
        });
        let ends = [(0_usize, radial, 0_usize, -1.0), (11, outer, 3, 1.0)].map(
            |(c, edge, finger, way)| {
                let lean = chains[finger].back[0];
                let to = add(
                    knuckles[finger],
                    scale(ulnar[finger], way * 1.3 * girth(&spec.fingers[finger])),
                );
                let x = if c == 0 { 0.0 } else { 1.0 };
                let h = f32::midpoint(curve(tops, x), curve(bottoms, x)) * k;
                let from = add(edge, scale(unit(half), way * proud));
                place(from, to, lean, h, palm_paint(c as f32, 0.0, t))
            },
        );
        rings.push(Band {
            top,
            bottom,
            thumb_side: ends[0],
            far_side: ends[1],
        });
    }
    if !spec.palm.is_empty() {
        unfold(&mut cage, &rings[arm_rings - 2..]);
    }

    // The knuckles: a peak over each finger.
    {
        let mut top = [0; 12];
        let mut bottom = [0; 12];
        for c in 0..12 {
            let finger = c / 3;
            let a = girth(&spec.fingers[finger]);
            let (at, n) = column(c);
            let weight = if spec.moving {
                weights(spec.chains[finger], 0.0, 0.3)
            } else {
                root()
            };
            let full = if spec.palm.is_empty() { 1.0 } else { 1.35 };
            let height = if c % 3 == 1 { 1.10 } else { 0.96 } * full;
            let lift = scale(n, height * a);
            top[c] = cage.add(add(at, lift), palm_paint(c as f32, 1.0, 1.0), weight);
            let drop = add(
                scale(n, -1.12 * a),
                scale(chains[finger].ahead[0], -0.35 * a),
            );
            bottom[c] = cage.add(add(at, drop), palm_paint(c as f32, -1.0, 1.0), weight);
        }
        let [thumb_side, far_side] = [(0_usize, -1.0, 0.0), (3, 1.0, 11.0)].map(|(f, way, c)| {
            let a = girth(&spec.fingers[f]);
            let p = add(knuckles[f], scale(ulnar[f], way * 1.3 * a));
            cage.add(p, palm_paint(c, 0.0, 1.0), root())
        });
        rings.push(Band {
            top,
            bottom,
            thumb_side,
            far_side,
        });
    }

    // The roots of the fingers.
    let wears: Vec<Wear> = (0..4)
        .map(|i| {
            let digit = &spec.fingers[i];
            let chain = Chain::new(digit);
            let a = girth(digit);
            let [_, one, two, end] = chain.at;
            let d = end - two;
            let first = (i * 3) as f32;
            Wear {
                sideways: ulnar[i],
                number: spec.moving.then_some(spec.chains[i]),
                blend: 0.18,
                nail: digit.nail,
                hem: one * 0.52,
                radius: a,
                dims: digit.dims,
                plate: [end - (1.30 * a).min(d * 0.85), end - 0.04 * a],
                column: [0.0, 1.0, 2.0, 2.0, 2.0, 1.0, 0.0, 0.0].map(|c| c + first),
                along: 9.0,
                // Never so tight that a finger turns into a blade.
                room: rooms[i].map(|r| r.max(a * 0.72)),
                chain,
            }
        })
        .collect();
    let roots: Vec<[usize; 8]> = wears
        .iter()
        .map(|wear| {
            let a = wear.radius;
            let s = wear.chain.at[1] * 0.33;
            let ring = wear.ring(
                &mut cage,
                &Loop::new(s, a * 1.10, a * 1.14, a * 1.25, Tag::Glove),
            );
            // The webbing gives way, so that an opening finger does not tear
            // the palm into strips.
            if let Some(number) = wear.number {
                for &v in &ring {
                    cage.verts[v][WEIGHTS_AT..].copy_from_slice(&weights(number, 0.05, 0.18));
                }
            }
            ring
        })
        .collect();
    let web_top: [usize; 12] = core::array::from_fn(|c| roots[c / 3][c % 3]);
    let web_bottom: [usize; 12] = core::array::from_fn(|c| roots[c / 3][[6, 5, 4][c % 3]]);
    let web_side = |c: usize| roots[c / 3][if c.is_multiple_of(3) { 7 } else { 3 }];

    // Skin the arm, strap the wrist and leather the palm. The thumb grows out
    // of the four faces left open on its side.
    let socket_at = arm_rings + 1;
    for r in 0..rings.len() - 1 {
        let (a, b) = (rings[r], rings[r + 1]);
        let tag = match r.cmp(&arm_rings) {
            // The wrist strap runs a little way up the forearm.
            Ordering::Less if r + 1 == arm_rings => Tag::Strap,
            Ordering::Less => Tag::Skin,
            Ordering::Equal => Tag::Strap,
            Ordering::Greater => Tag::Glove,
        };
        for i in 0..11 {
            cage.face(
                &[a.top[i], a.top[i + 1], b.top[i + 1], b.top[i]],
                tag,
                false,
            );
            cage.face(
                &[a.bottom[i + 1], a.bottom[i], b.bottom[i], b.bottom[i + 1]],
                tag,
                false,
            );
        }
        if r != socket_at && r != socket_at + 1 {
            cage.face(
                &[a.thumb_side, a.top[0], b.top[0], b.thumb_side],
                tag,
                false,
            );
            cage.face(
                &[a.bottom[0], a.thumb_side, b.thumb_side, b.bottom[0]],
                tag,
                false,
            );
        }
        cage.face(&[a.top[11], a.far_side, b.far_side, b.top[11]], tag, false);
        cage.face(
            &[a.far_side, a.bottom[11], b.bottom[11], b.far_side],
            tag,
            false,
        );
    }
    let last = rings[rings.len() - 1];
    for i in 0..11 {
        cage.face(
            &[last.top[i], last.top[i + 1], web_top[i + 1], web_top[i]],
            Tag::Glove,
            false,
        );
        cage.face(
            &[
                last.bottom[i + 1],
                last.bottom[i],
                web_bottom[i],
                web_bottom[i + 1],
            ],
            Tag::Glove,
            false,
        );
    }
    cage.face(
        &[last.thumb_side, last.top[0], web_top[0], web_side(0)],
        Tag::Glove,
        false,
    );
    cage.face(
        &[last.bottom[0], last.thumb_side, web_side(0), web_bottom[0]],
        Tag::Glove,
        false,
    );
    cage.face(
        &[last.top[11], last.far_side, web_side(11), web_top[11]],
        Tag::Glove,
        false,
    );
    cage.face(
        &[last.far_side, last.bottom[11], web_bottom[11], web_side(11)],
        Tag::Glove,
        false,
    );
    for i in [2, 5, 8] {
        let (a, b) = (web_side(i), web_side(i + 1));
        cage.face(&[web_top[i], web_top[i + 1], b, a], Tag::Glove, false);
        cage.face(&[a, b, web_bottom[i + 1], web_bottom[i]], Tag::Glove, false);
    }
    cage.face(&rings[0].round(), Tag::Skin, false);

    for (wear, &from) in wears.iter().zip(&roots) {
        let loops = finger_loops(wear, wear.radius);
        wear.grow(&mut cage, from, &loops, &[]);
    }

    // The thumb.
    let [r0, r1, r2] = [rings[socket_at], rings[socket_at + 1], rings[socket_at + 2]];
    let socket = [
        r0.top[0],
        r1.top[0],
        r2.top[0],
        r2.thumb_side,
        r2.bottom[0],
        r1.bottom[0],
        r0.bottom[0],
        r0.thumb_side,
    ];
    let mut digit = spec.thumb;
    digit.joints[0] = socket
        .iter()
        .fold([0.0; 3], |sum, &v| add(sum, scale(cage.at(v), 0.125)));
    let chain = Chain::new(&digit);
    let t = spec.thumb.radius / 1.42;
    let [_, a, b, e] = chain.at;
    let wear = Wear {
        // Wound like the socket it grows from.
        sideways: scale(cross(chain.ahead[0], chain.back[0]), -hand),
        number: spec.moving.then_some(4),
        blend: 0.45,
        nail: spec.thumb.nail,
        hem: a + (1.55 * t).min((b - a) * 0.52),
        radius: t,
        dims: spec.thumb.dims,
        plate: [e - (1.66 * t).min((e - b) * 0.85), e - 0.06 * t],
        column: [-9.0; 8],
        along: -9.0,
        room: [9.0; 4],
        chain,
    };
    let mut loops = thumb_loops(&wear, t);
    // A traced thumb runs straight into the ball of the hand, with no neck.
    if !spec.thumb.dims.is_empty() {
        let parts = if spec.palm.is_empty() {
            [0.80, 0.88, 1.02, 1.14, 1.10]
        } else {
            [0.86, 1.00, 1.12, 1.12, 1.08]
        };
        for (ring, part) in loops.iter_mut().zip(parts) {
            ring.wide *= part;
            ring.top *= part;
            ring.pad *= part;
        }
    }
    // The thumb may lie turned any way against the palm: join the socket to
    // its first ring with the least twist.
    let socket = loops.first().map_or(socket, |first| {
        untwisted(&cage, socket, &wear.ring_points(first))
    });
    let slope: &[[f32; 2]] = if spec.palm.is_empty() { &[] } else { &THENAR };
    let root = wear.grow(&mut cage, socket, &loops, slope);
    let shaped = rings[arm_rings - 2..arm_rings + PALM.len()]
        .iter()
        .flat_map(Band::round)
        .chain(root.into_iter().take(ROOT_LOOPS).flatten())
        .collect();
    (cage.verts, cage.faces, shaped)
}

/// The middle of some points.
fn middle(points: &[V3]) -> V3 {
    let share = 1.0 / points.len() as f32;
    points
        .iter()
        .fold([0.0; 3], |sum, &p| add(sum, scale(p, share)))
}

/// `socket` turned to lie along `ring`.
fn untwisted(cage: &Cage, socket: [usize; 8], ring: &[V3; 8]) -> [usize; 8] {
    let from = socket.map(|v| cage.at(v));
    let (a, b) = (middle(&from), middle(ring));
    let out: [V3; 8] = core::array::from_fn(|i| unit(sub(from[i], a)));
    let to: [V3; 8] = core::array::from_fn(|i| unit(sub(ring[i], b)));
    let mut best = (f32::MIN, 0);
    for shift in 0..8 {
        let fit: f32 = (0..8).map(|k| dot(out[(shift + k) % 8], to[k])).sum();
        if fit > best.0 {
            best = (fit, shift);
        }
    }
    core::array::from_fn(|k| socket[(best.1 + k) % 8])
}

/// Makes every face wind the same way, outwards.
fn orient(verts: &[Vert], faces: &mut [Face]) {
    let mut edges: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (i, face) in faces.iter().enumerate() {
        let n = face.verts.len();
        for k in 0..n {
            let (a, b) = (face.verts[k], face.verts[(k + 1) % n]);
            edges.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    let goes = |face: &Face, a: usize, b: usize| {
        let n = face.verts.len();
        (0..n).any(|k| face.verts[k] == a && face.verts[(k + 1) % n] == b)
    };
    let flip = |face: &mut Face| {
        face.verts.reverse();
        face.uv.reverse();
    };
    let mut seen = vec![false; faces.len()];
    let mut queue = vec![0];
    if let Some(first) = seen.first_mut() {
        *first = true;
    }
    while let Some(i) = queue.pop() {
        let mine = faces[i].verts.clone();
        for k in 0..mine.len() {
            let (a, b) = (mine[k], mine[(k + 1) % mine.len()]);
            for &j in &edges[&(a.min(b), a.max(b))] {
                if !seen[j] {
                    if goes(&faces[j], a, b) {
                        flip(&mut faces[j]);
                    }
                    seen[j] = true;
                    queue.push(j);
                }
            }
        }
    }
    let at = |i: usize| [verts[i][0], verts[i][1], verts[i][2]];
    let volume: f32 = faces
        .iter()
        .map(|face| {
            (1..face.verts.len() - 1)
                .map(|k| {
                    dot(
                        at(face.verts[0]),
                        cross(at(face.verts[k]), at(face.verts[k + 1])),
                    )
                })
                .sum::<f32>()
        })
        .sum();
    if volume < 0.0 {
        faces.iter_mut().for_each(flip);
    }
}

/// One step of Catmull-Clark. Atlas places are split straight, so that every
/// face stays inside its own square.
fn subdivide(verts: &[Vert], faces: &[Face]) -> (Vec<Vert>, Vec<Face>) {
    let sum = |a: &Vert, b: &Vert| -> Vert { core::array::from_fn(|i| a[i] + b[i]) };
    let times = |a: &Vert, k: f32| -> Vert { core::array::from_fn(|i| a[i] * k) };
    let centres: Vec<Vert> = faces
        .iter()
        .map(|f| {
            let total = f
                .verts
                .iter()
                .fold([0.0; FLOATS], |t, &v| sum(&t, &verts[v]));
            times(&total, 1.0 / f.verts.len() as f32)
        })
        .collect();
    let mut names: HashMap<(usize, usize), usize> = HashMap::new();
    let mut edges: Vec<((usize, usize), Vert, f32)> = Vec::new();
    let mut face_sum = vec![[0.0; FLOATS]; verts.len()];
    let mut edge_sum = vec![[0.0; FLOATS]; verts.len()];
    let mut valence = vec![[0.0_f32; 2]; verts.len()];
    for (i, face) in faces.iter().enumerate() {
        let n = face.verts.len();
        for k in 0..n {
            let (a, b) = (face.verts[k], face.verts[(k + 1) % n]);
            let key = (a.min(b), a.max(b));
            let e = *names.entry(key).or_insert_with(|| {
                edges.push((key, sum(&verts[a], &verts[b]), 2.0));
                edges.len() - 1
            });
            edges[e].1 = sum(&edges[e].1, &centres[i]);
            edges[e].2 += 1.0;
            face_sum[a] = sum(&face_sum[a], &centres[i]);
            valence[a][0] += 1.0;
        }
    }
    for &((a, b), _, _) in &edges {
        let middle = times(&sum(&verts[a], &verts[b]), 0.5);
        for v in [a, b] {
            edge_sum[v] = sum(&edge_sum[v], &middle);
            valence[v][1] += 1.0;
        }
    }
    let mut out: Vec<Vert> = (0..verts.len())
        .map(|v| {
            let [f, e] = valence[v];
            let n = f.max(3.0);
            let total = sum(
                &sum(
                    &times(&face_sum[v], 1.0 / f.max(1.0)),
                    &times(&edge_sum[v], 2.0 / e.max(1.0)),
                ),
                &times(&verts[v], n - 3.0),
            );
            times(&total, 1.0 / n)
        })
        .collect();
    let first_centre = out.len();
    out.extend_from_slice(&centres);
    let first_edge = out.len();
    out.extend(edges.iter().map(|(_, total, n)| times(total, 1.0 / n)));

    let mut split = Vec::with_capacity(faces.len() * 4);
    for (i, face) in faces.iter().enumerate() {
        let n = face.verts.len();
        let edge = |a: usize, b: usize| first_edge + names[&(a.min(b), a.max(b))];
        let middle = face.uv.iter().fold([0.0; 2], |m, uv| {
            [m[0] + uv[0] / n as f32, m[1] + uv[1] / n as f32]
        });
        let half =
            |a: [f32; 2], b: [f32; 2]| [f32::midpoint(a[0], b[0]), f32::midpoint(a[1], b[1])];
        for k in 0..n {
            let (before, here, after) = ((k + n - 1) % n, k, (k + 1) % n);
            let [p, v, q] = [face.verts[before], face.verts[here], face.verts[after]];
            split.push(Face {
                verts: vec![v, edge(v, q), first_centre + i, edge(p, v)],
                uv: vec![
                    face.uv[here],
                    half(face.uv[here], face.uv[after]),
                    middle,
                    half(face.uv[before], face.uv[here]),
                ],
                tag: face.tag,
                cell: face.cell,
            });
        }
    }
    (out, split)
}

/// A smoothed hand with a normal per vertex.
#[derive(Debug)]
pub struct Surface {
    /// Positions and everything smoothed with them.
    pub verts: Vec<Vert>,
    /// One per vertex.
    pub normals: Vec<V3>,
    /// The quads.
    pub faces: Vec<Face>,
}

/// Irons the creases out of the leather without shrinking it (Taubin's
/// smoothing). Vertices that touch skin or the arm stay where they are.
fn relax(verts: &mut [Vert], faces: &[Face]) {
    let mut near = vec![Vec::new(); verts.len()];
    let mut held = vec![false; verts.len()];
    for face in faces {
        let n = face.verts.len();
        for k in 0..n {
            let (a, b) = (face.verts[k], face.verts[(k + 1) % n]);
            near[a].push(b);
            near[b].push(a);
            held[a] |= face.tag != Tag::Glove;
        }
    }
    for pass in 0..80 {
        let step = if pass % 2 == 0 { 0.62 } else { -0.65 };
        let from: Vec<V3> = verts.iter().map(|v| [v[0], v[1], v[2]]).collect();
        for (i, vert) in verts.iter_mut().enumerate() {
            if held[i] || near[i].is_empty() {
                continue;
            }
            let share = 1.0 / near[i].len() as f32;
            let mean = near[i]
                .iter()
                .fold([0.0; 3], |sum, &j| add(sum, scale(from[j], share)));
            for (axis, value) in vert.iter_mut().take(3).enumerate() {
                *value += (mean[axis] - from[i][axis]) * step;
            }
        }
    }
}

/// The way out of the surface at every vertex.
fn normals(verts: &[Vert], faces: &[Face]) -> Vec<V3> {
    let at = |i: usize| [verts[i][0], verts[i][1], verts[i][2]];
    let mut normals = vec![[0.0; 3]; verts.len()];
    for face in faces {
        let n = face.verts.len();
        let normal = (0..n).fold([0.0; 3], |sum, k| {
            add(sum, cross(at(face.verts[k]), at(face.verts[(k + 1) % n])))
        });
        for &v in &face.verts {
            normals[v] = add(normals[v], normal);
        }
    }
    normals.into_iter().map(unit).collect()
}

/// Moves each of the `shaped` points of the cage out by its measured amount.
fn sculpt(verts: &mut [Vert], faces: &[Face], shaped: &[usize], by: &[f32]) {
    let out = normals(verts, faces);
    for (&v, &up) in shaped.iter().zip(by) {
        for (axis, value) in verts[v].iter_mut().take(3).enumerate() {
            *value += out[v][axis] * up;
        }
    }
}

/// Builds the cage of `spec` and smooths it `levels` times.
#[must_use]
pub fn surface(spec: &Spec, levels: u8) -> Surface {
    let (mut verts, mut faces, shaped) = cage(spec);
    orient(&verts, &mut faces);
    sculpt(&mut verts, &faces, &shaped, spec.sculpt);
    for _ in 0..levels {
        (verts, faces) = subdivide(&verts, &faces);
    }
    if !spec.thumb.dims.is_empty() {
        relax(&mut verts, &faces);
    }
    let normals = normals(&verts, &faces);
    Surface {
        verts,
        normals,
        faces,
    }
}

/// The hand the game draws: the faces of the cage itself, their corners moved
/// onto the smoothed hand. A quarter of the triangles of the smoothed one, with
/// the same places in the atlas.
#[must_use]
pub fn light(spec: &Spec) -> Surface {
    let (verts, mut faces, _) = cage(spec);
    orient(&verts, &mut faces);
    let smooth = surface(spec, 1);
    let place = |v: usize| {
        let p = &smooth.verts[v];
        [p[0], p[1], p[2]]
    };
    // A flat face cuts inside the round one: part of the difference is given
    // back to its corners, so that no finger turns out thinner.
    let mut lift = vec![[0.0_f32; 2]; verts.len()];
    let mut first = 0;
    for face in &faces {
        let n = face.verts.len();
        for k in 0..n {
            let (a, b) = (face.verts[k], face.verts[(k + 1) % n]);
            let middle = scale(add(place(a), place(b)), 0.5);
            let bow = sub(place(smooth.faces[first + k].verts[1]), middle);
            for v in [a, b] {
                lift[v][0] += dot(bow, smooth.normals[v]);
                lift[v][1] += 1.0;
            }
        }
        first += n;
    }
    let mut out = smooth.verts[..verts.len()].to_vec();
    for (v, vert) in out.iter_mut().enumerate() {
        let [sum, count] = lift[v];
        let up = (sum / count.max(1.0)).max(0.0) * 0.5;
        for (axis, value) in vert.iter_mut().take(3).enumerate() {
            *value += smooth.normals[v][axis] * up;
        }
    }
    let normals = smooth.normals[..verts.len()].to_vec();
    Surface {
        verts: out,
        normals,
        faces,
    }
}
