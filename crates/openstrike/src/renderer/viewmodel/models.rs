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

use openstrike_core::weapons::{weapon_data, WeaponCategory, WeaponId};

use super::hands::Hand;
use super::mesh::{Mesh, Paint};
use super::paintmap::Mark;

const fn paint(rgb: [f32; 3], kind: f32) -> Paint {
    Paint { rgb, kind }
}

/// `tan(56/2) / tan(41.83/2)`.
const DEPTH: f32 = 1.391;

const STEEL: Paint = paint([0.19, 0.195, 0.2], 0.0);
const BLUED: Paint = paint([0.095, 0.1, 0.112], 0.0);
const CHROME: Paint = paint([0.40, 0.40, 0.41], 0.0);
/// The laminate wood of the furniture, matched to the reference games'
/// rendered value (their wood reads `R118 G70 B38` on screen, ours read
/// `R153 G86 B51` at this base, so it comes down by about a fifth).
const WOOD: Paint = paint([0.28, 0.145, 0.052], 1.0);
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
    // Own field knife: drop point, a bright ground edge under a dark flat, a
    // saw back, a lanyard ring and a ribbed handle.
    m.profile(
        0.0,
        0.11,
        &[
            [0.7, -0.12],
            [6.0, -0.2],
            [7.9, 0.35],
            [6.9, 0.7],
            [5.6, 0.75],
            [0.7, 0.75],
        ],
        BLADE,
    );
    m.profile(
        0.0,
        0.07,
        &[
            [0.7, -0.55],
            [5.5, -0.62],
            [7.0, -0.25],
            [7.9, 0.35],
            [6.0, -0.2],
            [0.7, -0.12],
        ],
        CHROME,
    );
    for z in [1.4, 1.9, 2.4, 2.9, 3.4] {
        m.profile(
            0.0,
            0.09,
            &[[z, 0.74], [z + 0.45, 0.74], [z + 0.08, 0.99]],
            BLADE,
        );
    }
    m.marks.extend_from_slice(&[
        Mark::Groove([1.1, 0.42], [5.4, 0.42]),
        Mark::Screw([1.3, 0.15], 0.16),
    ]);
    m.profile(
        0.0,
        0.3,
        &[[0.25, -0.85], [0.75, -0.85], [0.75, 1.0], [0.25, 1.0]],
        STEEL,
    );
    m.tube(0.0, 0.1, -2.6, 0.25, 0.4, POLYMER);
    for z in [-2.2, -1.65, -1.1, -0.55] {
        m.tube(0.0, 0.1, z, z + 0.22, 0.46, OLIVE);
    }
    m.tube(0.0, 0.1, -3.0, -2.6, 0.5, STEEL);
    m.chain(
        &[
            [0.0, -0.2, -3.0],
            [0.0, -0.45, -3.45],
            [0.0, 0.35, -3.45],
            [0.0, 0.3, -3.0],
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
        WeaponCategory::Pistol => (pistols::build(&mut p, weapon), [2.5, -3.2, 8.8]),
        WeaponCategory::Smg => (smgs::build(&mut p, weapon), [3.3, -2.9, 10.0]),
        WeaponCategory::Rifle => match weapon {
            WeaponId::Awp | WeaponId::Ssg08 | WeaponId::G3sg1 | WeaponId::Scar20 => {
                (heavy::sniper(&mut p, weapon), [3.6, -3.5, 11.2])
            }
            _ => (rifles::build(&mut p, weapon), [3.5, -3.15, 10.8]),
        },
        WeaponCategory::Shotgun => (heavy::shotgun(&mut p, weapon), [3.5, -3.15, 10.8]),
        WeaponCategory::Lmg => (heavy::lmg(&mut p, weapon), [3.8, -3.5, 11.2]),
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
    // The distances above were set for a 56 degree lens; the narrower one of
    // the reference needs the weapon further away to show it the same size.
    anchor[2] *= DEPTH;
    // Guns sit high enough to show the hands.
    if free.is_some() {
        anchor[1] += 0.45;
    }
    let [y, z] = layout.support;
    let (support, grip) = if category == WeaponCategory::Pistol {
        ([0.0; 3], [-0.7, -2.2, -1.0])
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
