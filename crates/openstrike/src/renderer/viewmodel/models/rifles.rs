// Copyright (c) 2026 OpenStrike Project
// rifles.rs is part of OpenStrike.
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

//! The seven assault rifles.

use openstrike_core::weapons::WeaponId;

use crate::renderer::viewmodel::paintmap::Mark;

use super::parts::{
    front_sight, pins, pistol_grip, poly, rail, rings, scope, slab, trigger, wire_stock,
};
use super::{Layout, Parts, AMBER, BLUED, CHROME, GUNMETAL, LENS, POLYMER, STEEL, WOOD};

/// The curved magazine of the AK family with its pressed ribs.
fn banana(p: &mut Parts) {
    poly(
        &mut p.mag,
        0.33,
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
    for shift in [0.45, 1.05] {
        p.mag.chain(
            &[
                [-0.35, -0.7, 1.3 + shift],
                [-0.35, -2.0, 1.75 + shift],
                [-0.35, -3.3, 2.5 + shift],
                [-0.35, -4.45, 3.5 + shift],
            ],
            0.09,
            0.09,
            BLUED,
        );
    }
}

/// The charging handle and bright carrier of the AK action, mirrored to the
/// side the player sees, as the reference games do.
fn ak_handle(p: &mut Parts) {
    p.bolt
        .limb([-0.5, 0.55, 1.4], [-1.05, 0.55, 1.4], 0.13, 0.17, CHROME);
    p.bolt.profile(
        -0.51,
        0.04,
        &[[0.1, 0.3], [2.0, 0.3], [2.4, 0.66], [0.1, 0.66]],
        CHROME,
    );
}

const AK_LAYOUT: Layout = Layout {
    muzzle: [0.0, 0.3, 15.5],
    support: [-0.1, 6.6],
    well: [0.0, -2.4, 2.6],
    handle: [-0.5, 0.55, 1.4],
};

fn ak47(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.5, [-3.0, 4.6], [-0.45, 0.72], STEEL);
    // Rounded dust cover with its stamped ribs and the rear latch. Its crown
    // sits low: the reference's cover is a shallow shell over the receiver,
    // not a pipe laid on it.
    p.gun.tube(0.0, 0.58, -2.6, 3.0, 0.49, STEEL);
    for z in [-1.9, 1.9] {
        p.gun.tube(0.0, 0.58, z, z + 0.14, 0.52, STEEL);
    }
    slab(&mut p.gun, 0.24, [-2.9, -2.5], [0.75, 1.18], BLUED);
    for y in [0.86, 0.98, 1.1] {
        slab(&mut p.gun, 0.25, [-2.93, -2.72], [y, y + 0.045], STEEL);
    }
    // Rear sight leaf.
    poly(
        &mut p.gun,
        0.3,
        &[
            [3.0, 0.72],
            [4.7, 0.72],
            [4.7, 1.12],
            [3.5, 1.52],
            [3.1, 1.45],
        ],
        STEEL,
    );
    slab(&mut p.gun, 0.12, [3.1, 3.35], [1.45, 1.68], BLUED);
    // Magazine well lines, the selector lever on the side the player sees,
    // and the pins of the receiver.
    slab(&mut p.gun, 0.52, [-0.4, 3.6], [0.1, 0.17], BLUED);
    p.gun.profile(
        -0.53,
        0.045,
        &[
            [-2.6, 0.62],
            [-0.4, 0.26],
            [-0.15, 0.2],
            [-0.1, -0.05],
            [-0.45, -0.1],
            [-0.6, 0.02],
            [-2.55, 0.38],
        ],
        BLUED,
    );
    p.gun
        .limb([-0.63, 0.5, -2.5], [-0.56, 0.5, -2.5], 0.09, 0.1, STEEL);
    pins(
        &mut p.gun,
        0.5,
        &[[-2.3, 0.1], [0.2, -0.15], [1.0, -0.15], [4.0, 0.1]],
    );
    // Wooden handguards, gas tube and barrel.
    poly(
        &mut p.gun,
        0.56,
        &[
            [4.5, -0.55],
            [6.0, -0.68],
            [7.2, -0.45],
            [8.6, -0.35],
            [8.6, 0.45],
            [4.5, 0.5],
        ],
        WOOD,
    );
    p.gun.tube(0.0, 0.9, 4.8, 8.3, 0.39, WOOD);
    p.gun.tube(0.0, 0.3, 4.55, 4.8, 0.63, BLUED);
    p.gun.tube(0.0, 0.3, 8.5, 8.85, 0.52, STEEL);
    p.gun.tube(0.0, 0.92, 8.3, 10.6, 0.23, STEEL);
    p.gun.tube(0.0, 0.3, 8.6, 14.4, 0.2, BLUED);
    poly(
        &mut p.gun,
        0.22,
        &[[10.4, 0.15], [11.1, 0.15], [10.9, 1.1], [10.5, 1.1]],
        BLUED,
    );
    front_sight(&mut p.gun, 13.2, [0.3, 1.7]);
    // Slanted muzzle brake and the cleaning rod under the barrel.
    poly(
        &mut p.gun,
        0.27,
        &[[14.4, 0.02], [15.3, 0.02], [15.65, 0.58], [14.4, 0.58]],
        STEEL,
    );
    p.gun.tube(0.0, -0.05, 8.6, 14.0, 0.07, STEEL);
    banana(p);
    pistol_grip(&mut p.gun, WOOD);
    p.gun.marks.extend_from_slice(&[
        // Stamped receiver: the dimple over the magazine and its seams.
        Mark::Recess([0.9, 0.2], [2.5, 0.46]),
        Mark::Groove([-2.9, 0.62], [4.5, 0.62]),
        Mark::Groove([-2.9, -0.22], [-0.6, -0.22]),
        // Vent slot and grain line of the handguard.
        Mark::Recess([5.6, 0.0], [7.8, 0.22]),
        Mark::Groove([4.9, -0.28], [8.4, -0.16]),
        Mark::Screw([8.1, 0.15], 0.12),
        Mark::Screw([-3.4, -0.1], 0.12),
    ]);
    p.mag.marks.extend_from_slice(&[
        Mark::Groove([1.75, -0.8], [2.6, -2.7]),
        Mark::Groove([2.35, -0.8], [3.3, -2.8]),
        Mark::Groove([2.75, -2.9], [4.1, -4.4]),
    ]);
    poly(
        &mut p.gun,
        0.3,
        &[
            [-3.0, 0.6],
            [-3.0, -0.5],
            [-4.4, -1.0],
            [-7.0, -1.8],
            [-7.8, -1.7],
            [-7.8, -0.35],
            [-6.9, 0.0],
            [-4.6, 0.45],
        ],
        WOOD,
    );
    // Steel butt plate over the end of the stock.
    slab(&mut p.gun, 0.33, [-7.9, -7.78], [-1.65, -0.4], STEEL);
    // Dark band where the stock meets the receiver; in steel it read as a
    // bright plate bolted to the side of the gun.
    slab(&mut p.gun, 0.44, [-3.25, -2.95], [-0.7, 0.9], BLUED);
    trigger(&mut p.gun);
    ak_handle(p);
    AK_LAYOUT
}

fn galil(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.52, [-3.0, 4.6], [-0.45, 0.75], BLUED);
    p.gun.tube(0.0, 0.72, -2.8, 3.0, 0.46, BLUED);
    poly(
        &mut p.gun,
        0.64,
        &[
            [4.6, -0.7],
            [8.8, -0.5],
            [9.2, 0.0],
            [9.2, 0.55],
            [4.6, 0.6],
        ],
        AMBER,
    );
    rings(&mut p.gun, 0.1, [5.4, 8.6], 0.8, 0.66, BLUED);
    p.gun.tube(0.0, 0.95, 4.6, 10.4, 0.22, STEEL);
    p.gun.tube(0.0, 0.3, 9.2, 14.6, 0.2, BLUED);
    p.gun.tube(0.0, 0.3, 14.6, 15.5, 0.31, STEEL);
    front_sight(&mut p.gun, 10.2, [0.3, 1.95]);
    // Carrying handle folded over the receiver.
    p.gun.chain(
        &[
            [0.0, 0.9, 3.2],
            [-0.5, 1.45, 3.4],
            [-0.5, 1.45, 5.0],
            [0.0, 0.9, 5.2],
        ],
        0.11,
        0.11,
        STEEL,
    );
    slab(&mut p.gun, 0.26, [-2.5, -2.0], [1.05, 1.6], BLUED);
    banana(p);
    pistol_grip(&mut p.gun, POLYMER);
    wire_stock(&mut p.gun, [-3.0, -4.9], [0.5, -1.5], POLYMER);
    pins(&mut p.gun, 0.52, &[[-2.3, 0.1], [0.4, -0.1], [3.8, 0.1]]);
    trigger(&mut p.gun);
    ak_handle(p);
    AK_LAYOUT
}

/// The receiver, magazine, grip and buffer tube both M4 share.
fn m4_body(p: &mut Parts) {
    poly(
        &mut p.gun,
        0.47,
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
        BLUED,
    );
    p.gun.marks.extend_from_slice(&[
        // Upper and lower receiver, dust cover and the magazine well.
        Mark::Groove([-2.7, 0.12], [4.1, 0.12]),
        Mark::Recess([-0.2, 0.3], [1.9, 0.68]),
        Mark::Groove([1.35, -0.75], [3.2, -0.75]),
        Mark::Groove([1.3, -0.1], [1.3, -0.8]),
        Mark::Screw([0.95, -0.22], 0.16),
        Mark::Cuts {
            z: -5.9,
            step: 0.28,
            count: 4,
            y: [-0.9, 0.3],
            lean: 0.1,
        },
    ]);
    p.mag.marks.extend_from_slice(&[
        Mark::Groove([1.85, -1.1], [2.45, -4.3]),
        Mark::Groove([2.5, -1.1], [3.1, -4.2]),
    ]);
    // Forward assist, case deflector and takedown pins.
    p.gun
        .limb([0.45, 0.5, -1.5], [0.9, 0.55, -1.9], 0.16, 0.19, STEEL);
    pins(
        &mut p.gun,
        0.47,
        &[[-2.1, 0.0], [-0.3, -0.2], [0.5, -0.2], [3.6, 0.3]],
    );
    poly(
        &mut p.mag,
        0.32,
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
    slab(&mut p.mag, 0.36, [2.4, 3.85], [-4.75, -4.35], BLUED);
    pistol_grip(&mut p.gun, POLYMER);
    p.gun.tube(0.0, 0.2, -5.4, -2.8, 0.33, STEEL);
    poly(
        &mut p.gun,
        0.39,
        &[
            [-3.8, 0.55],
            [-3.8, -0.1],
            [-4.6, -0.4],
            [-5.4, -1.3],
            [-6.1, -1.2],
            [-6.1, 0.65],
        ],
        POLYMER,
    );
    trigger(&mut p.gun);
    p.bolt.tube(0.0, 0.95, -2.95, -2.5, 0.2, STEEL);
    slab(&mut p.bolt, 0.42, [-3.0, -2.75], [0.85, 1.08], BLUED);
}

const M4_HANDLE: [f32; 3] = [-0.2, 0.95, -2.8];

fn m4a4(p: &mut Parts) -> Layout {
    m4_body(p);
    // Carrying handle with the rear sight.
    poly(
        &mut p.gun,
        0.2,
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
    p.gun.tube(0.0, 0.25, 4.2, 9.2, 0.62, POLYMER);
    rings(&mut p.gun, 0.25, [4.6, 8.8], 0.7, 0.72, POLYMER);
    p.gun.tube(0.0, 0.25, 9.2, 9.6, 0.78, BLUED);
    p.gun.tube(0.0, 0.25, 9.6, 13.6, 0.19, BLUED);
    poly(
        &mut p.gun,
        0.12,
        &[[10.2, 0.3], [11.6, 0.3], [11.0, 1.95], [10.7, 1.95]],
        BLUED,
    );
    p.gun.tube(0.0, 0.25, 13.6, 14.5, 0.3, STEEL);
    Layout {
        muzzle: [0.0, 0.25, 14.5],
        support: [0.0, 6.4],
        well: [0.0, -2.4, 2.4],
        handle: M4_HANDLE,
    }
}

fn m4a1s(p: &mut Parts) -> Layout {
    m4_body(p);
    // Flat top with a holographic sight.
    rail(&mut p.gun, [-2.6, 4.0], 0.9, 0.3);
    slab(&mut p.gun, 0.34, [-0.8, 1.2], [1.15, 1.45], BLUED);
    for x in [-0.3, 0.3] {
        p.gun.profile(
            x,
            0.06,
            &[[0.2, 1.45], [1.1, 1.45], [0.9, 2.25], [0.3, 2.25]],
            BLUED,
        );
    }
    slab(&mut p.gun, 0.36, [0.3, 0.9], [2.18, 2.32], BLUED);
    slab(&mut p.gun, 0.24, [0.75, 0.8], [1.5, 2.15], LENS);
    // Square quad-rail handguard and the long suppressor.
    slab(&mut p.gun, 0.52, [4.2, 8.8], [-0.3, 0.8], BLUED);
    rail(&mut p.gun, [4.4, 8.6], 0.8, 0.24);
    rings(&mut p.gun, 0.25, [4.6, 8.4], 0.6, 0.58, STEEL);
    front_sight(&mut p.gun, 8.0, [0.9, 1.9]);
    p.gun.tube(0.0, 0.25, 8.8, 10.4, 0.22, STEEL);
    p.gun.tube(0.0, 0.25, 10.4, 17.2, 0.56, BLUED);
    rings(&mut p.gun, 0.25, [10.5, 11.3], 0.3, 0.6, STEEL);
    p.gun.tube(0.0, 0.25, 17.18, 17.24, 0.2, STEEL);
    Layout {
        muzzle: [0.0, 0.25, 17.2],
        support: [0.0, 6.4],
        well: [0.0, -2.4, 2.4],
        handle: M4_HANDLE,
    }
}

fn famas(p: &mut Parts) -> Layout {
    // Bullpup: the action and magazine sit behind the grip.
    poly(
        &mut p.gun,
        0.48,
        &[
            [-4.9, -1.5],
            [-5.0, 0.8],
            [5.0, 0.8],
            [6.4, 0.3],
            [6.4, -0.3],
            [3.4, -0.6],
            [-0.3, -0.6],
            [-1.8, -1.0],
            [-3.6, -1.0],
        ],
        GUNMETAL,
    );
    slab(&mut p.gun, 0.5, [-3.4, 5.2], [0.75, 1.0], BLUED);
    // The tall arched carrying handle.
    p.gun.chain(
        &[
            [0.0, 1.0, -3.6],
            [0.0, 2.25, -2.4],
            [0.0, 2.3, 3.2],
            [0.0, 1.0, 4.8],
        ],
        0.24,
        0.2,
        BLUED,
    );
    slab(&mut p.gun, 0.1, [-2.2, -1.9], [2.4, 2.75], BLUED);
    slab(&mut p.gun, 0.1, [2.8, 3.0], [2.4, 2.75], BLUED);
    for x in [-0.34, 0.34] {
        p.gun
            .chain(&[[x, 0.0, 5.6], [x, -0.6, 2.8]], 0.09, 0.09, STEEL);
    }
    p.gun.tube(0.0, 0.25, 6.4, 10.2, 0.2, BLUED);
    p.gun.tube(0.0, 0.25, 10.2, 11.2, 0.32, STEEL);
    pistol_grip(&mut p.gun, GUNMETAL);
    trigger(&mut p.gun);
    pins(&mut p.gun, 0.48, &[[-4.4, 0.0], [-1.0, 0.1], [2.2, 0.1]]);
    slab(&mut p.mag, 0.31, [-3.8, -2.4], [-4.0, -0.8], BLUED);
    p.bolt
        .limb([0.0, 1.5, 0.2], [-0.5, 1.6, 0.2], 0.15, 0.2, STEEL);
    Layout {
        muzzle: [0.0, 0.25, 11.2],
        support: [0.0, 3.8],
        well: [0.0, -2.6, -3.3],
        handle: [-0.5, 1.5, 0.2],
    }
}

fn aug(p: &mut Parts) -> Layout {
    poly(
        &mut p.gun,
        0.49,
        &[
            [-4.9, -1.8],
            [-5.0, 0.7],
            [1.0, 0.8],
            [3.6, 0.6],
            [3.6, -0.5],
            [0.6, -0.55],
            [-1.8, -0.9],
            [-3.6, -1.1],
        ],
        GUNMETAL,
    );
    slab(&mut p.gun, 0.42, [-1.0, 4.2], [0.2, 0.9], STEEL);
    // The guard that runs the whole hand.
    p.gun.chain(
        &[[0.0, -0.4, 1.4], [0.0, -3.0, 0.2], [0.0, -3.1, -1.6]],
        0.14,
        0.14,
        GUNMETAL,
    );
    scope(&mut p.gun, [-1.4, 4.4], 1.95, 0.4, 0.8);
    p.gun.tube(0.0, 0.3, 4.2, 12.0, 0.21, BLUED);
    p.gun.tube(0.0, 0.3, 4.2, 5.4, 0.42, STEEL);
    p.gun.tube(0.0, 0.3, 12.0, 13.0, 0.33, STEEL);
    // Folding forward grip.
    p.gun
        .chain(&[[0.0, 0.0, 4.8], [0.0, -1.7, 4.3]], 0.3, 0.34, GUNMETAL);
    pistol_grip(&mut p.gun, GUNMETAL);
    trigger(&mut p.gun);
    pins(&mut p.gun, 0.49, &[[-4.4, -0.2], [-0.6, 0.0]]);
    poly(
        &mut p.mag,
        0.3,
        &[[-4.1, -0.9], [-2.7, -0.9], [-2.2, -4.0], [-3.7, -4.2]],
        AMBER,
    );
    p.bolt
        .limb([-0.5, 0.75, 2.8], [-1.0, 0.85, 2.8], 0.13, 0.19, STEEL);
    Layout {
        muzzle: [0.0, 0.3, 13.0],
        support: [-0.3, 4.2],
        well: [0.0, -2.5, -3.2],
        handle: [-0.8, 0.8, 2.8],
    }
}

fn sg553(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.5, [-2.8, 4.4], [-0.45, 0.85], GUNMETAL);
    slab(&mut p.gun, 0.4, [-2.4, 4.0], [0.85, 1.05], BLUED);
    poly(
        &mut p.gun,
        0.6,
        &[[4.4, -0.65], [9.0, -0.45], [9.0, 0.55], [4.4, 0.65]],
        GUNMETAL,
    );
    rings(&mut p.gun, 0.05, [5.2, 8.6], 0.85, 0.63, BLUED);
    p.gun.tube(0.0, 0.95, 4.4, 10.0, 0.24, STEEL);
    p.gun.tube(0.0, 0.25, 9.0, 13.4, 0.2, BLUED);
    p.gun.tube(0.0, 0.25, 13.4, 14.4, 0.3, STEEL);
    front_sight(&mut p.gun, 10.0, [0.25, 1.8]);
    scope(&mut p.gun, [-1.2, 3.6], 1.85, 0.36, 0.95);
    poly(
        &mut p.mag,
        0.33,
        &[
            [1.2, -0.4],
            [3.0, -0.4],
            [3.5, -2.4],
            [4.3, -4.0],
            [2.8, -4.6],
            [1.8, -2.6],
        ],
        AMBER,
    );
    pistol_grip(&mut p.gun, GUNMETAL);
    wire_stock(&mut p.gun, [-2.8, -4.9], [0.6, -1.4], GUNMETAL);
    pins(&mut p.gun, 0.5, &[[-2.0, 0.2], [0.4, -0.1], [3.6, 0.2]]);
    trigger(&mut p.gun);
    ak_handle(p);
    Layout {
        muzzle: [0.0, 0.25, 14.4],
        ..AK_LAYOUT
    }
}

/// Builds one of the rifles.
pub fn build(p: &mut Parts, weapon: WeaponId) -> Layout {
    match weapon {
        WeaponId::Galil => galil(p),
        WeaponId::M4A4 => m4a4(p),
        WeaponId::M4A1S => m4a1s(p),
        WeaponId::Famas => famas(p),
        WeaponId::Aug => aug(p),
        WeaponId::Sg553 => sg553(p),
        _ => ak47(p),
    }
}
