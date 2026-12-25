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

//! The own first-person models (`D-26`): every weapon and the hands.
//!
//! The origin is at the trigger; outlines are `(z ahead, y up)`.

// One model is one list of shapes: splitting it would not make it clearer.
#![allow(clippy::too_many_lines)]

use openstrike_core::weapons::{weapon_data, WeaponCategory, WeaponId};

use super::mesh::{Mesh, Paint};

/// The pieces of a model that move on their own.
#[derive(Debug, Default)]
pub struct Parts {
    /// The weapon and the trigger hand.
    pub gun: Mesh,
    /// Magazine, or the shell of a shotgun.
    pub mag: Mesh,
    /// The free hand and its arm.
    pub hand: Mesh,
    /// Slide, charging handle, bolt or pump.
    pub bolt: Mesh,
}

const fn paint(rgb: [f32; 3], kind: f32) -> Paint {
    Paint { rgb, kind }
}

const STEEL: Paint = paint([0.23, 0.23, 0.24], 0.0);
const BLUED: Paint = paint([0.12, 0.12, 0.13], 0.0);
const CHROME: Paint = paint([0.62, 0.61, 0.58], 0.0);
const WOOD: Paint = paint([0.48, 0.23, 0.08], 1.0);
const POLYMER: Paint = paint([0.11, 0.11, 0.11], 3.0);
const OLIVE: Paint = paint([0.27, 0.32, 0.17], 3.0);
const TAN: Paint = paint([0.46, 0.38, 0.25], 3.0);
const GLOVE: Paint = paint([0.13, 0.11, 0.10], 2.0);
const SKIN: Paint = paint([0.66, 0.45, 0.33], 2.0);
const SLEEVE: Paint = paint([0.30, 0.29, 0.19], 2.0);
const SHELL: Paint = paint([0.62, 0.08, 0.05], 3.0);
const BRASS: Paint = paint([0.80, 0.60, 0.22], 0.0);
const LENS: Paint = paint([0.15, 0.40, 0.55], 0.0);
const LED: Paint = paint([1.0, 0.18, 0.08], 4.0);
const ORANGE: Paint = paint([1.0, 0.55, 0.10], 4.0);

/// A built model.
#[derive(Debug)]
pub struct Model {
    /// The triangles, by piece.
    pub parts: Parts,
    /// Where the origin sits, `(x right, y up, z ahead)` from the eye.
    pub anchor: [f32; 3],
    /// Tip of the barrel, relative to the origin; `z <= 0` for no barrel.
    pub muzzle: [f32; 3],
    /// Where the free hand rests and where it goes for the magazine and the
    /// bolt, relative to the origin.
    pub grip: [f32; 3],
    /// Middle of the magazine.
    pub well: [f32; 3],
    /// The charging handle.
    pub handle: [f32; 3],
}

/// The hand on the pistol grip and its arm, shared by every gun.
fn trigger_hand(m: &mut Mesh) {
    // Palm behind and right of the grip.
    m.chain(&[[0.55, -0.9, -1.7], [0.6, -2.2, -2.2]], 0.55, 0.6, GLOVE);
    // Three fingers round the front strap.
    for y in [-1.25, -1.8, -2.35] {
        m.chain(
            &[
                [0.7, y, -1.6],
                [0.45, y - 0.1, -0.55],
                [-0.4, y - 0.15, -0.6],
            ],
            0.29,
            0.24,
            GLOVE,
        );
        m.chain(
            &[[-0.4, y - 0.15, -0.6], [-0.7, y - 0.15, -0.95]],
            0.22,
            0.19,
            SKIN,
        );
    }
    // Trigger finger and thumb.
    m.chain(
        &[[0.7, -0.75, -1.6], [0.6, -0.65, -0.2], [0.15, -0.75, 0.35]],
        0.28,
        0.2,
        SKIN,
    );
    m.chain(
        &[[0.1, -0.7, -2.2], [-0.6, -0.55, -1.4], [-0.65, -0.35, -0.3]],
        0.36,
        0.25,
        GLOVE,
    );
    m.chain(&[[0.65, -1.8, -2.4], [1.1, -2.6, -3.3]], 0.62, 0.68, SKIN);
    m.chain(
        &[[1.0, -2.45, -3.1], [3.6, -5.2, -5.6], [7.0, -10.0, -7.5]],
        0.82,
        1.5,
        SLEEVE,
    );
}

/// The supporting hand under a handguard centred at `(y, z)`.
fn support_hand(m: &mut Mesh, y: f32, z: f32) {
    m.chain(
        &[[-0.55, y - 0.75, z - 1.1], [-0.15, y - 0.75, z + 0.6]],
        0.55,
        0.5,
        GLOVE,
    );
    for step in [-0.7, -0.1, 0.5, 1.1] {
        m.chain(
            &[
                [-0.4, y - 0.85, z + step],
                [0.65, y - 0.45, z + step],
                [0.75, y + 0.4, z + step],
            ],
            0.28,
            0.22,
            GLOVE,
        );
        m.chain(
            &[[0.75, y + 0.4, z + step], [0.45, y + 0.75, z + step]],
            0.2,
            0.18,
            SKIN,
        );
    }
    m.chain(
        &[
            [-0.7, y - 0.6, z - 1.0],
            [-0.85, y + 0.1, z - 0.1],
            [-0.7, y + 0.35, z + 0.8],
        ],
        0.32,
        0.22,
        SKIN,
    );
    m.chain(
        &[[-0.6, y - 0.9, z - 1.2], [-1.3, y - 1.4, z - 2.0]],
        0.6,
        0.66,
        SKIN,
    );
    m.chain(
        &[
            [-1.2, y - 1.35, z - 1.85],
            [-3.8, y - 3.6, z - 4.6],
            [-7.0, y - 8.0, z - 7.0],
        ],
        0.8,
        1.45,
        SLEEVE,
    );
}

fn trigger_guard(m: &mut Mesh) {
    m.chain(
        &[[0.0, -0.4, 1.1], [0.0, -1.35, 0.8], [0.0, -1.35, -0.5]],
        0.09,
        0.09,
        BLUED,
    );
    m.chain(&[[0.0, -0.4, 0.15], [0.0, -1.0, 0.0]], 0.09, 0.06, STEEL);
}

fn ak(p: &mut Parts, galil: bool) {
    let furniture = if galil { POLYMER } else { WOOD };
    // Receiver, dust cover and its ribs.
    p.gun.profile(
        0.0,
        0.52,
        &[[-3.0, -0.45], [4.6, -0.45], [4.6, 0.75], [-3.0, 0.75]],
        STEEL,
    );
    p.gun.profile(
        0.0,
        0.42,
        &[
            [-2.7, 0.75],
            [3.0, 0.75],
            [2.8, 1.2],
            [1.8, 1.32],
            [-2.0, 1.32],
            [-2.6, 1.1],
        ],
        BLUED,
    );
    for z in [-1.4, -0.6, 0.2] {
        p.gun.profile(
            0.0,
            0.45,
            &[[z, 0.8], [z + 0.25, 0.8], [z + 0.25, 1.36], [z, 1.36]],
            STEEL,
        );
    }
    // Rear sight and charging handle.
    p.gun.profile(
        0.0,
        0.3,
        &[
            [2.9, 0.75],
            [4.5, 0.75],
            [4.5, 1.1],
            [3.4, 1.55],
            [3.0, 1.45],
        ],
        STEEL,
    );
    p.bolt
        .limb([0.5, 0.55, 1.4], [1.05, 0.55, 1.4], 0.14, 0.17, CHROME);
    // Handguards, gas tube, barrel.
    p.gun.profile(
        0.0,
        0.58,
        &[
            [4.7, -0.55],
            [6.0, -0.65],
            [8.6, -0.3],
            [8.6, 0.5],
            [4.7, 0.55],
        ],
        furniture,
    );
    p.gun.tube(0.0, 0.92, 4.7, 8.3, 0.4, furniture);
    p.gun.tube(0.0, 0.92, 8.3, 10.8, 0.24, STEEL);
    p.gun.tube(0.0, 0.3, 8.6, 14.4, 0.21, BLUED);
    p.gun.tube(0.0, 0.3, 4.5, 4.75, 0.66, BLUED);
    p.gun.tube(0.0, 0.3, 8.6, 8.9, 0.5, BLUED);
    p.gun.profile(
        0.0,
        0.2,
        &[[10.4, 0.2], [11.0, 0.2], [10.9, 1.1], [10.5, 1.1]],
        BLUED,
    );
    p.gun.profile(
        0.0,
        0.11,
        &[[12.9, 0.3], [14.0, 0.3], [13.7, 1.55], [13.35, 1.55]],
        BLUED,
    );
    p.gun.tube(0.0, 0.3, 14.4, 15.5, 0.31, STEEL);
    // Curved magazine, grip and stock.
    p.mag.profile(
        0.0,
        0.34,
        &[
            [1.2, -0.4],
            [3.1, -0.4],
            [3.45, -1.7],
            [4.2, -3.0],
            [5.3, -4.1],
            [4.0, -5.1],
            [2.8, -3.9],
            [1.9, -2.5],
            [1.35, -1.3],
        ],
        BLUED,
    );
    p.gun.profile(
        0.0,
        0.38,
        &[
            [-1.7, -0.45],
            [-0.35, -0.45],
            [-0.9, -1.6],
            [-1.35, -3.1],
            [-2.55, -2.85],
            [-2.1, -1.5],
        ],
        furniture,
    );
    p.gun.profile(
        0.0,
        0.4,
        &[
            [-3.0, 0.7],
            [-3.0, -0.4],
            [-3.8, -0.7],
            [-5.6, -1.5],
            [-5.8, -0.1],
            [-4.4, 0.45],
        ],
        furniture,
    );
    for (z, y) in [(-2.3, 0.1), (0.2, -0.1), (1.0, 0.2), (3.9, 0.1)] {
        p.gun.limb([-0.6, y, z], [-0.5, y, z], 0.12, 0.12, CHROME);
    }
    trigger_guard(&mut p.gun);
}

fn m4(p: &mut Parts, body: Paint) {
    p.gun.profile(
        0.0,
        0.48,
        &[
            [-2.8, -0.35],
            [-1.6, -0.55],
            [1.0, -0.55],
            [1.2, -0.9],
            [3.3, -0.9],
            [4.2, -0.3],
            [4.2, 0.9],
            [-2.8, 0.9],
        ],
        body,
    );
    // Carry handle with the rear sight.
    p.gun.profile(
        0.0,
        0.22,
        &[
            [-2.4, 0.9],
            [2.6, 0.9],
            [2.2, 1.75],
            [1.4, 1.75],
            [1.4, 1.3],
            [-1.4, 1.3],
            [-1.5, 2.0],
            [-2.3, 2.0],
        ],
        BLUED,
    );
    p.bolt
        .limb([0.45, 0.4, -0.4], [0.62, 0.4, -0.4], 0.25, 0.2, STEEL);
    // Ribbed round handguard, barrel and front sight.
    p.gun.tube(0.0, 0.25, 4.2, 9.2, 0.56, POLYMER);
    for z in [4.7, 5.6, 6.5, 7.4, 8.3] {
        p.gun.tube(0.0, 0.25, z, z + 0.3, 0.65, body);
    }
    p.gun.tube(0.0, 0.25, 9.2, 9.6, 0.7, BLUED);
    p.gun.tube(0.0, 0.25, 9.6, 13.6, 0.2, BLUED);
    p.gun.profile(
        0.0,
        0.12,
        &[[10.2, 0.3], [11.6, 0.3], [11.0, 1.95], [10.7, 1.95]],
        BLUED,
    );
    p.gun.tube(0.0, 0.25, 13.6, 14.5, 0.3, STEEL);
    p.mag.profile(
        0.0,
        0.33,
        &[
            [1.3, -0.8],
            [3.1, -0.8],
            [3.35, -2.6],
            [3.9, -4.3],
            [2.3, -4.7],
            [1.7, -2.9],
        ],
        STEEL,
    );
    p.gun.profile(
        0.0,
        0.37,
        &[[-1.7, -0.5], [-0.45, -0.55], [-1.5, -3.1], [-2.6, -2.8]],
        POLYMER,
    );
    p.gun.tube(0.0, 0.2, -5.4, -2.8, 0.34, BLUED);
    p.gun.profile(
        0.0,
        0.38,
        &[
            [-4.4, 0.55],
            [-4.4, -0.2],
            [-4.8, -0.4],
            [-5.4, -1.2],
            [-6.0, -1.1],
            [-6.0, 0.65],
            [-4.6, 0.7],
        ],
        body,
    );
    for (z, y) in [(-2.1, 0.0), (-0.3, -0.2), (3.6, 0.3)] {
        p.gun.limb([-0.57, y, z], [-0.46, y, z], 0.13, 0.13, STEEL);
    }
    for z in [-0.9, -0.2, 0.5, 1.2] {
        p.gun.profile(
            0.0,
            0.26,
            &[[z, 1.3], [z + 0.35, 1.3], [z + 0.35, 1.42], [z, 1.42]],
            STEEL,
        );
    }
    trigger_guard(&mut p.gun);
}

fn sniper(p: &mut Parts, body: Paint) {
    // Thumbhole stock and forend in one outline.
    p.gun.profile(
        0.0,
        0.6,
        &[
            [-2.2, -0.45],
            [2.0, -0.55],
            [8.6, -0.45],
            [9.0, 0.35],
            [-2.2, 0.45],
        ],
        body,
    );
    p.gun.profile(
        0.0,
        0.46,
        &[
            [-2.2, 0.45],
            [-2.2, -0.45],
            [-3.0, -0.9],
            [-4.0, -1.0],
            [-6.2, -1.9],
            [-6.4, 0.2],
            [-4.6, 0.55],
        ],
        body,
    );
    p.gun.profile(
        0.0,
        0.4,
        &[[-1.6, -0.45], [-0.45, -0.45], [-1.3, -3.0], [-2.5, -2.7]],
        body,
    );
    // Action and bolt.
    p.gun.tube(0.0, 0.65, -2.0, 4.6, 0.4, STEEL);
    p.bolt
        .limb([0.35, 0.65, -1.2], [1.25, 0.25, -1.5], 0.13, 0.13, CHROME);
    p.bolt
        .limb([1.2, 0.28, -1.5], [1.55, 0.12, -1.6], 0.26, 0.24, BLUED);
    // Barrel and brake.
    p.gun.tube(0.0, 0.55, 4.6, 16.4, 0.27, BLUED);
    p.gun.tube(0.0, 0.55, 16.4, 18.0, 0.44, STEEL);
    for z in [16.7, 17.25] {
        p.gun.tube(0.0, 0.55, z, z + 0.22, 0.47, BLUED);
    }
    // Scope: mounts, body, bells, lens and turret.
    for z in [-0.4, 3.0] {
        p.gun.profile(
            0.0,
            0.2,
            &[[z, 0.9], [z + 0.6, 0.9], [z + 0.6, 1.6], [z, 1.6]],
            STEEL,
        );
    }
    p.gun.tube(0.0, 1.9, -1.4, 4.4, 0.4, BLUED);
    p.gun.tube(0.0, 1.9, -2.6, -1.4, 0.56, BLUED);
    p.gun.tube(0.0, 1.9, -2.66, -2.6, 0.45, LENS);
    p.gun
        .limb([0.0, 1.9, 4.4], [0.0, 1.9, 5.3], 0.4, 0.66, BLUED);
    p.gun.tube(0.0, 1.9, 5.3, 6.0, 0.68, BLUED);
    p.gun
        .limb([0.0, 2.2, 1.2], [0.0, 2.75, 1.2], 0.26, 0.26, STEEL);
    p.gun
        .limb([0.3, 1.9, 1.2], [0.85, 1.9, 1.2], 0.24, 0.24, STEEL);
    p.mag.profile(
        0.0,
        0.36,
        &[[1.4, -0.5], [3.2, -0.5], [3.1, -1.9], [1.6, -1.9]],
        BLUED,
    );
    trigger_guard(&mut p.gun);
}

fn pistol(p: &mut Parts, weapon: WeaponId) {
    let deagle = weapon == WeaponId::Deagle;
    let slide = if deagle { CHROME } else { STEEL };
    let (top, front) = if deagle { (1.45, 5.6) } else { (1.2, 4.6) };
    if deagle {
        p.bolt.profile(
            0.0,
            0.5,
            &[[-1.6, 0.15], [front, 0.15], [front, 0.8], [-1.6, 0.8]],
            slide,
        );
        p.bolt.profile(
            0.0,
            0.34,
            &[[-1.3, 0.8], [front, 0.8], [front - 0.4, top], [-1.0, top]],
            slide,
        );
    } else {
        p.bolt.profile(
            0.0,
            0.46,
            &[
                [-1.5, 0.15],
                [front, 0.15],
                [front, 0.95],
                [front - 0.35, top],
                [-1.5, top],
            ],
            slide,
        );
    }
    // Serrations, ejection port and sights.
    for z in [-1.2, -0.85, -0.5] {
        p.bolt.profile(
            0.0,
            0.53,
            &[[z, 0.3], [z + 0.15, 0.3], [z + 0.3, 1.0], [z + 0.15, 1.0]],
            BLUED,
        );
    }
    p.bolt.profile(
        0.2,
        0.31,
        &[
            [1.1, 0.75],
            [2.5, 0.75],
            [2.5, top + 0.03],
            [1.1, top + 0.03],
        ],
        BLUED,
    );
    p.bolt.profile(
        0.0,
        0.08,
        &[
            [front - 0.7, top],
            [front - 0.3, top],
            [front - 0.4, top + 0.3],
            [front - 0.65, top + 0.3],
        ],
        BLUED,
    );
    for x in [-0.27, 0.27] {
        p.bolt.profile(
            x,
            0.11,
            &[
                [-1.3, top],
                [-0.8, top],
                [-0.9, top + 0.3],
                [-1.3, top + 0.3],
            ],
            BLUED,
        );
    }
    p.bolt.tube(0.0, 0.62, front, front + 0.25, 0.24, BLUED);
    // Frame, grip and magazine plate.
    let frame = if weapon == WeaponId::Glock {
        POLYMER
    } else {
        BLUED
    };
    p.gun.profile(
        0.0,
        0.42,
        &[
            [-1.6, -0.45],
            [3.6, -0.45],
            [4.2, -0.15],
            [4.2, 0.15],
            [-1.6, 0.15],
        ],
        frame,
    );
    p.gun.profile(
        0.0,
        0.42,
        &[
            [-1.7, -0.4],
            [-0.2, -0.4],
            [-0.75, -1.7],
            [-1.1, -3.1],
            [-2.55, -2.9],
            [-1.9, -1.2],
        ],
        POLYMER,
    );
    p.mag.profile(
        0.0,
        0.46,
        &[[-1.05, -3.05], [-2.65, -2.8], [-2.7, -3.2], [-1.1, -3.45]],
        BLUED,
    );
    // The magazine body, hidden inside the grip until a reload.
    p.mag.profile(
        0.0,
        0.3,
        &[[-1.05, -3.1], [-2.4, -2.9], [-1.65, -0.7], [-0.55, -0.7]],
        STEEL,
    );
    trigger_guard(&mut p.gun);
}

fn smg(p: &mut Parts, weapon: WeaponId) {
    let body = if weapon == WeaponId::P90 {
        OLIVE
    } else {
        POLYMER
    };
    if weapon == WeaponId::P90 {
        p.gun.profile(
            0.0,
            0.6,
            &[
                [-6.0, 0.7],
                [5.0, 0.8],
                [6.6, 0.1],
                [4.6, -1.6],
                [3.4, -0.8],
                [1.4, -0.8],
                [0.8, -2.3],
                [-1.6, -2.5],
                [-2.2, -0.9],
                [-6.0, -1.8],
            ],
            body,
        );
        p.mag.profile(
            0.0,
            0.45,
            &[[-4.0, 0.75], [4.0, 0.8], [3.8, 1.25], [-4.0, 1.2]],
            TAN,
        );
    } else {
        p.gun.profile(
            0.0,
            0.52,
            &[[-2.8, -0.5], [4.0, -0.5], [4.0, 0.95], [-2.8, 0.95]],
            STEEL,
        );
        p.gun.tube(0.0, 0.55, 4.0, 5.0, 0.5, BLUED);
        p.gun.profile(
            0.0,
            0.58,
            &[[3.0, -0.75], [6.4, -0.55], [6.4, 0.3], [3.0, 0.3]],
            body,
        );
        p.mag.profile(
            0.0,
            0.3,
            &[
                [0.6, -0.4],
                [2.2, -0.4],
                [2.7, -2.4],
                [3.4, -4.1],
                [2.0, -4.5],
                [1.2, -2.7],
            ],
            BLUED,
        );
        p.gun.profile(
            0.0,
            0.37,
            &[[-1.7, -0.5], [-0.4, -0.5], [-1.4, -3.0], [-2.5, -2.75]],
            POLYMER,
        );
        for x in [-0.34, 0.34] {
            p.gun.tube(x, 0.35, -6.2, -2.8, 0.1, STEEL);
        }
        p.gun.profile(
            0.0,
            0.4,
            &[[-6.2, 0.6], [-6.2, -1.6], [-6.8, -1.6], [-6.8, 0.6]],
            POLYMER,
        );
    }
    p.gun.tube(0.0, 0.45, 5.0, 8.4, 0.22, BLUED);
    p.gun.profile(
        0.0,
        0.14,
        &[[4.4, 0.9], [5.0, 0.9], [4.85, 1.6], [4.55, 1.6]],
        BLUED,
    );
    p.gun.profile(
        0.0,
        0.25,
        &[[-2.4, 0.95], [-1.6, 0.95], [-1.7, 1.45], [-2.3, 1.45]],
        BLUED,
    );
    p.bolt
        .limb([0.4, 0.55, 1.6], [1.0, 0.55, 1.6], 0.13, 0.17, CHROME);
    trigger_guard(&mut p.gun);
}

fn shotgun(p: &mut Parts, weapon: WeaponId) {
    let furniture = if weapon == WeaponId::Xm1014 {
        POLYMER
    } else {
        WOOD
    };
    p.gun.profile(
        0.0,
        0.52,
        &[
            [-3.0, -0.6],
            [3.2, -0.6],
            [3.2, 0.9],
            [1.8, 1.05],
            [-2.4, 1.05],
            [-3.0, 0.7],
        ],
        STEEL,
    );
    p.gun.tube(0.0, 0.6, 3.2, 13.6, 0.36, BLUED);
    p.gun.tube(0.0, -0.12, 3.2, 11.4, 0.3, STEEL);
    p.gun.tube(0.0, 0.2, 11.0, 11.4, 0.68, BLUED);
    // Ribbed pump.
    p.bolt.tube(0.0, -0.12, 4.8, 8.4, 0.55, furniture);
    for z in [5.3, 6.1, 6.9, 7.7] {
        p.bolt.tube(0.0, -0.12, z, z + 0.25, 0.61, furniture);
    }
    p.gun.profile(
        0.0,
        0.07,
        &[[12.9, 0.9], [13.3, 0.9], [13.2, 1.2], [13.0, 1.2]],
        ORANGE,
    );
    p.gun.profile(
        0.0,
        0.38,
        &[[-1.7, -0.55], [-0.4, -0.55], [-1.4, -3.0], [-2.6, -2.7]],
        furniture,
    );
    if weapon != WeaponId::SawedOff {
        p.gun.profile(
            0.0,
            0.42,
            &[
                [-3.0, 0.65],
                [-3.0, -0.55],
                [-5.6, -1.6],
                [-5.8, -0.2],
                [-4.4, 0.45],
            ],
            furniture,
        );
    }
    // The shell the free hand loads; only drawn while reloading.
    p.mag.tube(0.0, -1.0, 0.6, 2.2, 0.27, SHELL);
    p.mag.tube(0.0, -1.0, 0.25, 0.6, 0.29, BRASS);
    trigger_guard(&mut p.gun);
}

fn lmg(p: &mut Parts) {
    p.gun.profile(
        0.0,
        0.7,
        &[
            [-3.2, -0.6],
            [4.0, -0.6],
            [4.0, 1.0],
            [2.8, 1.25],
            [-3.2, 1.25],
        ],
        STEEL,
    );
    p.gun.profile(
        0.0,
        0.5,
        &[[-2.0, 1.25], [2.4, 1.25], [2.2, 1.6], [-1.8, 1.6]],
        BLUED,
    );
    p.gun.profile(
        0.0,
        0.62,
        &[[4.0, -0.75], [8.2, -0.5], [8.2, 0.45], [4.0, 0.45]],
        OLIVE,
    );
    p.gun.tube(0.0, 0.55, 4.0, 14.6, 0.28, BLUED);
    p.gun.tube(0.0, 0.55, 14.6, 15.4, 0.4, STEEL);
    p.gun.chain(
        &[
            [0.0, 1.0, 6.0],
            [0.0, 1.9, 6.4],
            [0.0, 1.9, 8.2],
            [0.0, 0.8, 8.8],
        ],
        0.14,
        0.14,
        BLUED,
    );
    for x in [-0.3, 0.3] {
        p.gun
            .limb([x, 0.2, 11.0], [x * 1.6, -0.4, 7.8], 0.1, 0.1, STEEL);
    }
    // Ammunition box and belt.
    p.mag.profile(
        -0.15,
        0.95,
        &[[0.2, -0.7], [3.2, -0.7], [3.3, -3.6], [0.1, -3.6]],
        OLIVE,
    );
    for y in [-0.55, -0.2, 0.15] {
        p.mag.limb([-0.9, y, 1.4], [-0.6, y, 3.0], 0.16, 0.16, TAN);
    }
    p.gun.profile(
        0.0,
        0.38,
        &[[-1.7, -0.55], [-0.4, -0.55], [-1.4, -3.0], [-2.6, -2.7]],
        POLYMER,
    );
    p.gun.profile(
        0.0,
        0.45,
        &[[-3.2, 0.7], [-3.2, -0.5], [-5.6, -1.4], [-5.8, 0.5]],
        POLYMER,
    );
    p.bolt
        .limb([0.6, 0.3, 1.0], [1.3, 0.3, 1.0], 0.15, 0.2, CHROME);
    trigger_guard(&mut p.gun);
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
    // Fist round the handle and its arm.
    for z in [-2.0, -1.35, -0.7, -0.1] {
        m.chain(
            &[
                [0.55, 0.25, z],
                [0.25, -0.6, z],
                [-0.45, -0.35, z],
                [-0.5, 0.35, z],
            ],
            0.31,
            0.25,
            GLOVE,
        );
    }
    m.chain(&[[0.6, 0.2, -2.1], [0.6, 0.35, -0.3]], 0.5, 0.45, GLOVE);
    m.chain(&[[0.1, 0.55, -1.7], [-0.25, 0.65, -0.3]], 0.3, 0.2, GLOVE);
    m.chain(&[[0.6, -0.1, -2.2], [1.1, -0.8, -3.4]], 0.6, 0.66, SKIN);
    m.chain(
        &[[1.0, -0.7, -3.2], [3.4, -3.6, -5.0], [7.0, -9.0, -6.0]],
        0.82,
        1.5,
        SLEEVE,
    );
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
    for side in [-1.0, 1.0] {
        m.chain(
            &[[side * 2.6, -0.2, 1.8], [side * 2.5, -0.9, 0.2]],
            0.55,
            0.6,
            GLOVE,
        );
        m.chain(
            &[
                [side * 2.6, -0.8, 0.3],
                [side * 4.0, -3.0, -2.0],
                [side * 6.0, -8.0, -4.0],
            ],
            0.75,
            1.4,
            SLEEVE,
        );
    }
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
    let (mut muzzle, anchor) = match weapon_data(weapon).category {
        WeaponCategory::Pistol => {
            pistol(&mut p, weapon);
            trigger_hand(&mut p.gun);
            // The second hand cups the first.
            for y in [-1.7, -2.3] {
                p.hand.chain(
                    &[[-0.7, y - 0.2, -1.8], [-0.55, y, -0.4], [0.35, y, -0.2]],
                    0.3,
                    0.24,
                    GLOVE,
                );
            }
            p.hand
                .chain(&[[-0.7, -2.0, -1.8], [-1.6, -3.0, -3.0]], 0.6, 0.66, SKIN);
            p.hand.chain(
                &[[-1.5, -2.9, -2.9], [-4.0, -5.4, -5.0], [-7.0, -10.0, -7.0]],
                0.8,
                1.45,
                SLEEVE,
            );
            let tip = if weapon == WeaponId::Deagle { 5.8 } else { 4.9 };
            ([0.0, 0.62, tip], [2.5, -2.3, 8.8])
        }
        WeaponCategory::Smg => {
            smg(&mut p, weapon);
            trigger_hand(&mut p.gun);
            support_hand(&mut p.hand, -0.2, 4.4);
            ([0.0, 0.45, 8.4], [3.3, -2.9, 10.0])
        }
        WeaponCategory::Rifle => match weapon {
            WeaponId::Awp | WeaponId::Ssg08 | WeaponId::G3sg1 | WeaponId::Scar20 => {
                sniper(
                    &mut p,
                    if weapon == WeaponId::Scar20 {
                        TAN
                    } else {
                        OLIVE
                    },
                );
                trigger_hand(&mut p.gun);
                support_hand(&mut p.hand, -0.1, 5.6);
                ([0.0, 0.55, 18.0], [3.6, -3.5, 11.2])
            }
            WeaponId::Ak47 | WeaponId::Galil => {
                ak(&mut p, weapon == WeaponId::Galil);
                trigger_hand(&mut p.gun);
                support_hand(&mut p.hand, -0.1, 6.6);
                ([0.0, 0.3, 15.5], [3.5, -3.15, 10.8])
            }
            _ => {
                let body = match weapon {
                    WeaponId::Aug => OLIVE,
                    WeaponId::Famas | WeaponId::Sg553 => TAN,
                    _ => POLYMER,
                };
                m4(&mut p, body);
                trigger_hand(&mut p.gun);
                support_hand(&mut p.hand, 0.1, 6.4);
                ([0.0, 0.25, 14.5], [3.5, -3.15, 10.8])
            }
        },
        WeaponCategory::Shotgun => {
            shotgun(&mut p, weapon);
            trigger_hand(&mut p.gun);
            support_hand(&mut p.hand, -0.1, 6.4);
            ([0.0, 0.6, 13.6], [3.5, -3.15, 10.8])
        }
        WeaponCategory::Lmg => {
            lmg(&mut p);
            trigger_hand(&mut p.gun);
            support_hand(&mut p.hand, -0.15, 6.0);
            ([0.0, 0.55, 15.4], [3.8, -3.5, 11.2])
        }
        WeaponCategory::Knife => {
            knife(&mut p.gun);
            ([0.0, 0.0, 0.0], [3.2, -2.8, 9.4])
        }
        WeaponCategory::Bomb => {
            bomb(&mut p.gun);
            ([0.0, 0.0, 0.0], [0.6, -3.4, 10.0])
        }
    };
    if matches!(weapon, WeaponId::UspS | WeaponId::M4A1S | WeaponId::Mp5) {
        p.gun.tube(
            muzzle[0],
            muzzle[1],
            muzzle[2] - 0.2,
            muzzle[2] + 3.2,
            0.42,
            BLUED,
        );
        muzzle[2] += 3.2;
    }
    let (grip, well, handle) = match weapon_data(weapon).category {
        WeaponCategory::Pistol => ([-0.7, -2.2, -1.0], [0.0, -2.0, -1.4], [-1.1, 0.7, 1.4]),
        WeaponCategory::Smg if weapon == WeaponId::P90 => {
            ([-0.3, -0.9, 4.4], [0.0, 1.0, 0.0], [-0.4, 0.8, 2.0])
        }
        WeaponCategory::Smg => ([-0.3, -0.9, 4.4], [0.0, -2.4, 1.9], [0.5, 0.55, 1.6]),
        WeaponCategory::Shotgun => ([-0.3, -0.8, 6.4], [-0.2, -1.4, 1.2], [-0.3, -0.8, 6.4]),
        WeaponCategory::Lmg => ([-0.3, -0.9, 6.0], [-0.4, -2.2, 1.7], [0.6, 0.3, 1.0]),
        _ => ([-0.3, -0.8, 6.4], [0.0, -2.4, 2.6], [0.5, 0.55, 1.0]),
    };
    Model {
        parts: p,
        anchor,
        muzzle,
        grip,
        well,
        handle,
    }
}
