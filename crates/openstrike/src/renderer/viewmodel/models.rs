// Copyright (c) 2026 OpenStrike Project
// models.rs is part of OpenStrike.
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

//! The own first-person models (`D-26`), one per weapon.
//!
//! The origin is at the trigger; outlines are `(z ahead, y up)`.

// One model is one list of shapes: splitting it would not make it clearer.
#![allow(clippy::too_many_lines)]

mod heavy;
mod parts;
mod pistols;
mod rifles;
mod smgs;

use openstrike_core::math::{cos_deg, sin_deg};
use openstrike_core::weapons::{weapon_data, WeaponCategory, WeaponId};

use super::hands::Hand;
use super::mesh::{Mesh, Paint, VERTEX_FLOATS};
use super::paintmap::Mark;
use super::weapondims::{self, Section};

const fn paint(rgb: [f32; 3], kind: f32) -> Paint {
    Paint { rgb, kind }
}

/// `tan(56/2) / tan(41.83/2)`.
const DEPTH: f32 = 1.391;

const STEEL: Paint = paint([0.14, 0.143, 0.147], 0.0);
const BLUED: Paint = paint([0.068, 0.072, 0.08], 0.0);
const CHROME: Paint = paint([0.40, 0.40, 0.41], 0.0);
/// The laminate wood of the furniture, matched to the reference games'
/// rendered value (their wood reads `R118 G70 B38` on screen, ours read
/// `R153 G86 B51` at this base, so it comes down by about a fifth).
const WOOD: Paint = paint([0.30, 0.205, 0.125], 1.0);
const POLYMER: Paint = paint([0.13, 0.128, 0.122], 3.0);
const OLIVE: Paint = paint([0.165, 0.185, 0.125], 3.0);
const TAN: Paint = paint([0.38, 0.32, 0.22], 3.0);
/// The dark grey-blue of most furniture in the reference games.
const GUNMETAL: Paint = paint([0.155, 0.165, 0.18], 3.0);
const SHELL: Paint = paint([0.62, 0.08, 0.05], 3.0);
const BRASS: Paint = paint([0.55, 0.40, 0.15], 0.0);
const LENS: Paint = paint([0.035, 0.08, 0.12], 0.0);
const LED: Paint = paint([1.0, 0.18, 0.08], 4.0);
const ORANGE: Paint = paint([1.0, 0.55, 0.10], 4.0);

const BLADE: Paint = paint([0.075, 0.09, 0.12], 0.0);
const KEY: Paint = paint([0.55, 0.52, 0.43], 3.0);
const BOARD: Paint = paint([0.05, 0.22, 0.09], 3.0);
const AMBER: Paint = paint([0.24, 0.15, 0.06], 3.0);

/// Where the points of one weapon are, as its builder reports them.
#[derive(Clone, Copy, Debug)]
struct Layout {
    /// Tip of the barrel.
    muzzle: [f32; 3],
    /// `[y, z]` of the handguard the free hand holds.
    support: [f32; 2],
    /// Middle of the magazine.
    well: [f32; 3],
    /// The charging handle.
    handle: [f32; 3],
}

/// The pieces of one model; the ones that move are apart.
#[derive(Debug, Default)]
pub struct Parts {
    /// The weapon.
    pub gun: Mesh,
    /// Magazine, or the shell of a shotgun.
    pub mag: Mesh,
    /// Slide, charging handle, bolt or pump.
    pub bolt: Mesh,
}

/// A built model.
#[derive(Debug)]
pub struct Model {
    /// The triangles, by piece.
    pub parts: Parts,
    /// Where the origin sits, `(x right, y up, z ahead)` from the eye.
    pub anchor: [f32; 3],
    /// Tip of the barrel, relative to the origin; `z <= 0` for no barrel.
    pub muzzle: [f32; 3],
    /// The hand that holds the weapon, and the free one.
    pub trigger: Hand,
    /// The free hand, if the weapon leaves one.
    pub free: Option<Hand>,
    /// Where the free hand's mesh sits, relative to the origin.
    pub support: [f32; 3],
    /// Where the free hand rests and where it goes for the magazine and the
    /// bolt, relative to the origin.
    pub grip: [f32; 3],
    /// Middle of the magazine.
    pub well: [f32; 3],
    /// The charging handle.
    pub handle: [f32; 3],
}

fn knife(m: &mut Mesh) {
    // Own field knife: a curved clip blade with a bright ground belly, a finger
    // choil, a slanted guard and a flat handle with a lanyard ring.
    m.profile(
        0.0,
        0.11,
        &[
            [0.5, -0.14],
            [5.6, -0.18],
            [7.9, 0.03],
            [7.33, 0.27],
            [6.68, 0.43],
            [5.62, 0.58],
            [4.56, 0.67],
            [2.4, 0.7],
            [0.6, 0.68],
        ],
        BLADE,
    );
    m.profile(
        0.0,
        0.07,
        &[
            [0.5, -0.42],
            [0.75, -0.31],
            [1.06, -0.31],
            [1.34, -0.52],
            [1.4, -0.82],
            [2.44, -0.55],
            [3.58, -0.53],
            [4.56, -0.59],
            [5.62, -0.64],
            [6.68, -0.52],
            [7.17, -0.38],
            [7.57, -0.21],
            [7.9, 0.03],
            [5.6, -0.18],
            [0.5, -0.14],
        ],
        CHROME,
    );
    for z in [1.45, 1.68, 1.91, 2.14, 2.37] {
        m.profile(
            0.0,
            0.09,
            &[[z, 0.69], [z + 0.2, 0.69], [z + 0.03, 0.8]],
            BLADE,
        );
    }
    m.marks.extend_from_slice(&[
        Mark::Groove([1.3, 0.34], [5.4, 0.34]),
        Mark::Screw([1.0, 0.15], 0.14),
    ]);
    m.profile(
        0.0,
        0.3,
        &[[0.36, -0.83], [0.6, -0.76], [0.95, 1.02], [0.72, 1.12]],
        STEEL,
    );
    m.profile(
        0.0,
        0.36,
        &[
            [0.58, -0.12],
            [0.78, 0.62],
            [-2.9, 0.57],
            [-3.0, -0.42],
            [-2.4, -0.38],
            [-0.3, -0.18],
        ],
        POLYMER,
    );
    // Raised grip scale and the steel butt with its ring.
    m.profile(
        0.0,
        0.4,
        &[[0.05, -0.02], [0.05, 0.46], [-2.45, 0.42], [-2.45, -0.22]],
        OLIVE,
    );
    m.profile(
        0.0,
        0.38,
        &[
            [-2.85, 0.57],
            [-3.2, 0.3],
            [-3.5, -0.05],
            [-3.36, -0.5],
            [-2.95, -0.43],
        ],
        STEEL,
    );
    m.chain(
        &[
            [0.0, -0.4, -3.05],
            [0.0, -0.62, -3.25],
            [0.0, -0.45, -3.45],
            [0.0, -0.2, -3.35],
        ],
        0.07,
        0.07,
        STEEL,
    );
}

/// A block of the bomb: `x` centre, half width, `z` and `y` spans.
fn block(m: &mut Mesh, x: f32, half: f32, [z0, z1]: [f32; 2], [y0, y1]: [f32; 2], paint: Paint) {
    m.profile(x, half, &[[z0, y0], [z1, y0], [z1, y1], [z0, y1]], paint);
}

fn bomb(m: &mut Mesh) {
    // Canvas satchel with the charges at its far end.
    block(m, 0.0, 2.2, [-0.6, 3.0], [-0.8, 0.5], TAN);
    for x in [0.55, 1.45] {
        m.tube(x, 0.75, -0.2, 2.8, 0.4, OLIVE);
    }
    // Keypad unit with its screen.
    block(m, -0.85, 1.05, [-0.5, 2.6], [0.5, 0.85], GUNMETAL);
    block(m, -0.85, 0.8, [1.45, 2.4], [0.85, 0.92], BLUED);
    block(m, -0.85, 0.65, [1.6, 2.25], [0.92, 0.94], LENS);
    for x in [-1.45, -0.85, -0.25] {
        for z in [-0.3, 0.1, 0.5, 0.9] {
            block(m, x, 0.21, [z, z + 0.27], [0.85, 1.0], KEY);
        }
    }
    // Circuit board, ribbon, light and wires.
    block(m, 1.05, 0.75, [-0.45, 0.9], [0.5, 0.62], BOARD);
    block(m, 0.7, 0.2, [-0.2, 0.3], [0.62, 0.8], BLUED);
    block(m, 0.2, 0.35, [0.15, 0.7], [0.6, 0.68], STEEL);
    m.tube(1.55, 0.75, 0.3, 0.55, 0.13, LED);
    m.chain(
        &[[1.0, 0.7, -0.3], [0.9, 1.35, 0.6], [1.2, 1.2, 1.6]],
        0.06,
        0.06,
        LED,
    );
    m.chain(
        &[[0.1, 0.6, 0.8], [0.3, 1.05, 1.7], [0.5, 0.9, 2.5]],
        0.05,
        0.05,
        ORANGE,
    );
}

/// The brass case every gun throws out, centred on the origin.
#[must_use]
pub fn casing() -> Mesh {
    let mut m = Mesh::default();
    m.tube(0.0, 0.0, -0.35, 0.3, 0.17, BRASS);
    m.tube(0.0, 0.0, 0.3, 0.42, 0.14, BRASS);
    m
}

/// Where the reference's trigger hand sits on a pistol, and its other hand,
/// as measured from ours: right, up and ahead.
const PISTOL_GRIP: [f32; 3] = [0.48, 0.32, 0.47];
const PISTOL_CUP: [f32; 3] = [1.12, -1.12, 0.5];
/// How far the weapon is turned from the line of sight, in degrees.
const REST_YAW: f32 = 6.5;

/// Seats a pistol in the hands as the reference does. The weapon moves within
/// them and the anchor moves back, so that it shows in the same place.
fn seat_pistol(p: &mut Parts, layout: &mut Layout, anchor: &mut [f32; 3]) {
    let [x, y, z] = PISTOL_GRIP;
    for part in [&mut p.gun, &mut p.mag, &mut p.bolt] {
        for v in part.data.as_chunks_mut::<VERTEX_FLOATS>().0 {
            v[0] -= x;
            v[1] -= y;
            // The mesh keeps `z` negated.
            v[2] += z;
        }
    }
    for point in [&mut layout.muzzle, &mut layout.well, &mut layout.handle] {
        for (at, by) in point.iter_mut().zip(PISTOL_GRIP) {
            *at -= by;
        }
    }
    let (sin, cos) = (sin_deg(REST_YAW), cos_deg(REST_YAW));
    anchor[0] += cos * x - sin * z;
    anchor[1] += y;
    anchor[2] += sin * x + cos * z;
}

/// What moves each weapon, and the hand under its barrel, to where the
/// reference shows its own: found by laying one outline over the other.
fn framing(weapon: WeaponId) -> ([f32; 3], [f32; 2]) {
    match weapon {
        WeaponId::M4A4 | WeaponId::M4A1S => ([-0.79, -0.46, -3.79], [-0.34, -0.07]),
        WeaponId::Ak47 => ([-0.48, 0.32, -2.75], [0.18, 0.05]),
        WeaponId::Awp => ([-0.55, 0.54, -3.57], [-0.24, -0.29]),
        WeaponId::UspS => ([0.12, -0.8, -0.6], [0.0, 0.0]),
        WeaponId::Deagle => ([0.5, -0.75, -0.97], [0.0, 0.0]),
        WeaponId::Knife | WeaponId::C4 => ([0.0; 3], [0.0; 2]),
        _ if weapon_data(weapon).category == WeaponCategory::Pistol => {
            ([0.3, -0.8, -0.8], [0.0, 0.0])
        }
        _ => ([-0.2, 0.1, -1.65], [0.15, -0.18]),
    }
}

/// The measured sections of a weapon, if it has them.
fn sections(weapon: WeaponId) -> &'static [Section] {
    match weapon {
        WeaponId::Ak47 => weapondims::AK47,
        WeaponId::M4A4 | WeaponId::M4A1S => weapondims::M4A1S,
        WeaponId::Awp => weapondims::AWP,
        WeaponId::UspS => weapondims::USPS,
        WeaponId::Deagle => weapondims::DEAGLE,
        _ => &[],
    }
}

/// Where a point of the model goes to give its section the measured width and
/// height, and by how much it stretched across and up.
fn resized(point: [f32; 3], sections: &[Section]) -> ([f32; 3], [f32; 2]) {
    let (Some(first), Some(last)) = (sections.first(), sections.last()) else {
        return (point, [1.0; 2]);
    };
    let z = point[2].clamp(first[0], last[0]);
    let row: Section = sections
        .windows(2)
        .find(|w| z <= w[1][0])
        .map_or(*last, |w| {
            let t = (z - w[0][0]) / (w[1][0] - w[0][0]);
            core::array::from_fn(|i| w[0][i] + (w[1][i] - w[0][i]) * t)
        });
    let [_, ox, oy, x, y, wide, tall] = row;
    let moved = [
        x + (point[0] - ox) * wide,
        y + (point[1] - oy) * tall,
        point[2],
    ];
    (moved, [wide, tall])
}

/// Gives a piece its measured width and height, normals and all. The mesh
/// keeps `z` negated.
fn resize(mesh: &mut Mesh, sections: &[Section]) {
    if sections.is_empty() {
        return;
    }
    // The painted shadows and cuts go with the surfaces they lie on.
    let place = |[z, y]: [f32; 2]| resized([0.0, y, z], sections).0[1];
    let put = |point: &mut [f32; 2]| point[1] = place(*point);
    for stencil in &mut mesh.stencils {
        stencil.outline.iter_mut().for_each(put);
    }
    for mark in &mut mesh.marks {
        match mark {
            Mark::Groove(a, b) | Mark::Recess(a, b) | Mark::Stipple(a, b) => {
                put(a);
                put(b);
            }
            Mark::Screw(at, _) => put(at),
            Mark::Cuts { z, y, .. } => *y = y.map(|y| place([*z, y])),
        }
    }
    for v in mesh.data.as_chunks_mut::<VERTEX_FLOATS>().0 {
        let (at, [wide, tall]) = resized([v[0], v[1], -v[2]], sections);
        v[0] = at[0];
        v[1] = at[1];
        let normal = [v[3] / wide, v[4] / tall, v[5]];
        let length = openstrike_core::math::sqrt(normal.iter().map(|n| n * n).sum());
        for (to, n) in v[3..6].iter_mut().zip(normal) {
            *to = n / length.max(1e-6);
        }
    }
}

/// Builds the model of one weapon.
#[must_use]
pub fn build(weapon: WeaponId) -> Model {
    let mut p = Parts::default();
    let none = Layout {
        muzzle: [0.0; 3],
        support: [0.0; 2],
        well: [0.0; 3],
        handle: [0.0; 3],
    };
    let category = weapon_data(weapon).category;
    let (layout, mut anchor) = match category {
        WeaponCategory::Pistol => (pistols::build(&mut p, weapon), [2.5, -2.9, 8.4]),
        WeaponCategory::Smg => (smgs::build(&mut p, weapon), [4.1, -4.0, 8.0]),
        WeaponCategory::Rifle => match weapon {
            WeaponId::Awp | WeaponId::Ssg08 | WeaponId::G3sg1 | WeaponId::Scar20 => {
                (heavy::sniper(&mut p, weapon), [4.5, -4.6, 9.2])
            }
            _ => (rifles::build(&mut p, weapon), [4.43, -4.36, 8.55]),
        },
        WeaponCategory::Shotgun => (heavy::shotgun(&mut p, weapon), [4.43, -4.36, 8.55]),
        WeaponCategory::Lmg => (heavy::lmg(&mut p, weapon), [4.7, -4.6, 9.2]),
        WeaponCategory::Knife => {
            knife(&mut p.gun);
            (none, [3.3, -2.8, 9.4])
        }
        WeaponCategory::Bomb => {
            bomb(&mut p.gun);
            (none, [-0.6, -2.5, 10.0])
        }
    };
    let (trigger, free) = match category {
        WeaponCategory::Pistol => (Hand::Grip, Some(Hand::Cup)),
        WeaponCategory::Knife => (Hand::Knife, None),
        WeaponCategory::Bomb => (Hand::Bomb, None),
        _ => (Hand::Grip, Some(Hand::Support)),
    };
    let mut layout = layout;
    let sections = sections(weapon);
    for part in [&mut p.gun, &mut p.mag, &mut p.bolt] {
        resize(part, sections);
    }
    if matches!(weapon, WeaponId::M4A4 | WeaponId::M4A1S) {
        rifles::m4_action(&mut p.gun);
    }
    for point in [&mut layout.muzzle, &mut layout.well, &mut layout.handle] {
        *point = resized(*point, sections).0;
    }
    // The distances above were set for a 56 degree lens; the narrower one of
    // the reference needs the weapon further away to show it the same size.
    anchor[2] *= DEPTH;
    // Guns sit high enough to show the hands.
    if free.is_some() {
        anchor[1] += 0.45;
    }
    let (shift, grip_shift) = framing(weapon);
    for (at, by) in anchor.iter_mut().zip(shift) {
        *at += by;
    }
    let [y, z] = layout.support;
    let [y, z] = [y + grip_shift[0], z + grip_shift[1]];
    let (support, grip) = if category == WeaponCategory::Pistol {
        seat_pistol(&mut p, &mut layout, &mut anchor);
        let support: [f32; 3] = core::array::from_fn(|i| PISTOL_CUP[i] - PISTOL_GRIP[i]);
        let held = [-0.7, -2.2, -1.0];
        (support, core::array::from_fn(|i| held[i] + support[i]))
    } else {
        ([0.0, y, z], [-0.3, y - 0.7, z])
    };
    Model {
        parts: p,
        anchor,
        muzzle: layout.muzzle,
        trigger,
        free,
        support,
        grip,
        well: layout.well,
        handle: layout.handle,
    }
}
