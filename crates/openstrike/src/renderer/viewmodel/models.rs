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

const fn paint(rgb: [f32; 3], kind: f32) -> Paint {
    Paint { rgb, kind }
}

const STEEL: Paint = paint([0.17, 0.175, 0.18], 0.0);
const BLUED: Paint = paint([0.085, 0.09, 0.098], 0.0);
const CHROME: Paint = paint([0.62, 0.61, 0.58], 0.0);
const WOOD: Paint = paint([0.36, 0.19, 0.085], 1.0);
const POLYMER: Paint = paint([0.11, 0.11, 0.11], 3.0);
const OLIVE: Paint = paint([0.27, 0.32, 0.17], 3.0);
const TAN: Paint = paint([0.46, 0.38, 0.25], 3.0);
const SHELL: Paint = paint([0.62, 0.08, 0.05], 3.0);
const BRASS: Paint = paint([0.55, 0.40, 0.15], 0.0);
const LENS: Paint = paint([0.15, 0.40, 0.55], 0.0);
const LED: Paint = paint([1.0, 0.18, 0.08], 4.0);
const ORANGE: Paint = paint([1.0, 0.55, 0.10], 4.0);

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
    // Clip-point blade, fuller, guard and wrapped handle.
    m.profile(
        0.0,
        0.11,
        &[
            [0.7, -0.45],
            [5.6, -0.55],
            [7.0, 0.0],
            [8.0, 0.95],
            [5.9, 0.62],
            [5.2, 0.75],
            [0.7, 0.75],
        ],
        CHROME,
    );
    m.profile(
        0.0,
        0.14,
        &[[1.2, 0.28], [5.0, 0.28], [4.8, 0.48], [1.2, 0.48]],
        STEEL,
    );
    m.profile(
        0.0,
        0.3,
        &[[0.25, -0.85], [0.75, -0.85], [0.75, 1.0], [0.25, 1.0]],
        BLUED,
    );
    m.tube(0.0, 0.1, -2.6, 0.25, 0.42, POLYMER);
    m.tube(0.0, 0.1, -3.0, -2.6, 0.5, BLUED);
}

fn bomb(m: &mut Mesh) {
    m.profile(
        0.0,
        2.2,
        &[[-0.6, -0.8], [3.0, -0.8], [3.0, 0.5], [-0.6, 0.5]],
        TAN,
    );
    for x in [-1.2, 0.0, 1.2] {
        m.tube(x, 0.7, -0.4, 2.8, 0.45, OLIVE);
    }
    m.profile(
        -0.7,
        0.8,
        &[[0.0, 1.0], [2.0, 1.0], [2.0, 1.3], [0.0, 1.3]],
        POLYMER,
    );
    m.profile(
        -0.7,
        0.55,
        &[[1.3, 1.3], [1.8, 1.3], [1.8, 1.36], [1.3, 1.36]],
        LENS,
    );
    m.tube(1.0, 1.25, 1.3, 1.6, 0.18, LED);
    m.chain(
        &[[0.0, 1.1, 2.2], [0.8, 1.6, 1.4], [1.2, 1.1, 0.4]],
        0.07,
        0.07,
        LED,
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
        WeaponCategory::Pistol => (pistols::build(&mut p, weapon), [2.5, -2.3, 8.8]),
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
            (none, [3.2, -2.8, 9.4])
        }
        WeaponCategory::Bomb => {
            bomb(&mut p.gun);
            (none, [0.6, -3.4, 10.0])
        }
    };
    let (trigger, free) = match category {
        WeaponCategory::Pistol => (Hand::Grip, Some(Hand::Cup)),
        WeaponCategory::Knife => (Hand::Knife, None),
        WeaponCategory::Bomb => (Hand::Bomb, None),
        _ => (Hand::Grip, Some(Hand::Support)),
    };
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
