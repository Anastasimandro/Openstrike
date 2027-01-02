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

use super::parts::{front_sight, pins, pistol_grip, poly, rings, scope, slab, trigger, wire_stock};
use super::{Layout, Mesh, Paint, Parts, AMBER, BLUED, CHROME, GUNMETAL, POLYMER, STEEL, WOOD};

/// The curved magazine of the AK family with its pressed ribs.
fn banana(p: &mut Parts) {
    poly(
        &mut p.mag,
        0.33,
        &[
            [1.21, -0.3],
            [3.04, -0.3],
            [3.15, -0.8],
            [3.4, -1.6],
            [3.8, -2.35],
            [4.35, -3.2],
            [5.3, -4.1],
            [4.37, -5.6],
            [2.8, -4.3],
            [2.1, -3.15],
            [1.6, -2.05],
            [1.3, -0.95],
        ],
        BLUED,
    );
    for shift in [0.45, 1.05] {
        p.mag.chain(
            &[
                [-0.35, -0.7, 1.3 + shift],
                [-0.35, -2.1, 1.85 + shift],
                [-0.35, -3.6, 2.7 + shift],
                [-0.35, -4.9, 3.75 + shift],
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
        &[[-0.1, 0.24], [2.0, 0.24], [2.5, 0.84], [-0.1, 0.84]],
        CHROME,
    );
}

const AK_LAYOUT: Layout = Layout {
    muzzle: [0.0, 0.0, 14.35],
    support: [-0.1, 6.6],
    well: [0.0, -2.6, 2.7],
    handle: [-0.5, 0.55, 1.4],
};

fn ak47(p: &mut Parts) -> Layout {
    // Stamped receiver and the shallow dust cover that falls to its rear.
    slab(&mut p.gun, 0.5, [-2.65, 4.4], [-0.45, 0.8], STEEL);
    poly(
        &mut p.gun,
        0.43,
        &[[-2.65, 0.75], [4.0, 0.75], [4.0, 1.2], [-2.1, 1.42]],
        STEEL,
    );
    slab(&mut p.gun, 0.45, [-2.0, 3.6], [0.88, 0.96], BLUED);
    // Rear sight block and its leaf.
    poly(
        &mut p.gun,
        0.42,
        &[
            [3.9, 0.75],
            [5.65, 0.75],
            [5.65, 1.35],
            [5.2, 1.68],
            [3.9, 1.56],
        ],
        BLUED,
    );
    slab(&mut p.gun, 0.14, [3.5, 4.5], [1.56, 1.76], STEEL);
    // Selector lever on the side the player sees, and the receiver pins.
    p.gun.profile(
        -0.53,
        0.045,
        &[
            [-2.4, 0.62],
            [-0.3, 0.28],
            [-0.05, 0.22],
            [0.0, -0.03],
            [-0.35, -0.08],
            [-0.5, 0.04],
            [-2.35, 0.38],
        ],
        BLUED,
    );
    pins(
        &mut p.gun,
        0.5,
        &[[-2.1, 0.1], [0.2, -0.15], [1.0, -0.15], [3.9, 0.1]],
    );
    // Wooden furniture: the deep lower handguard and the rounded upper one.
    poly(
        &mut p.gun,
        0.55,
        &[
            [4.4, -0.5],
            [5.2, -0.68],
            [6.3, -0.46],
            [8.85, -0.42],
            [8.85, 0.56],
            [4.4, 0.6],
        ],
        WOOD,
    );
    p.gun.tube(0.0, 0.9, 5.65, 8.7, 0.38, WOOD);
    p.gun.tube(0.0, 0.05, 8.75, 9.1, 0.56, STEEL);
    // Gas tube, the sloped gas block and the barrel with its cleaning rod.
    p.gun.tube(0.0, 0.82, 8.7, 10.7, 0.23, STEEL);
    poly(
        &mut p.gun,
        0.25,
        &[
            [10.45, -0.2],
            [11.65, -0.2],
            [11.4, 0.3],
            [10.9, 1.08],
            [10.45, 1.08],
        ],
        BLUED,
    );
    p.gun.tube(0.0, 0.0, 8.85, 14.0, 0.18, BLUED);
    p.gun.tube(0.0, -0.4, 8.85, 13.6, 0.07, STEEL);
    // The front sight tower and the plain muzzle nut.
    poly(
        &mut p.gun,
        0.2,
        &[
            [13.1, -0.35],
            [14.0, -0.35],
            [14.0, 0.3],
            [13.8, 0.95],
            [13.45, 0.95],
            [13.1, 0.3],
        ],
        BLUED,
    );
    front_sight(&mut p.gun, 13.35, [0.65, 1.42]);
    p.gun.tube(0.0, 0.0, 13.98, 14.35, 0.25, STEEL);
    banana(p);
    // Grip with the flared heel of the pattern.
    pistol_grip(&mut p.gun, WOOD);
    poly(
        &mut p.gun,
        0.38,
        &[
            [-1.35, -3.05],
            [-1.75, -3.42],
            [-2.2, -3.35],
            [-2.95, -2.92],
            [-2.55, -2.78],
        ],
        WOOD,
    );
    p.gun.marks.extend_from_slice(&[
        // Stamped receiver: the dimple over the magazine and its seams.
        Mark::Recess([1.0, 0.2], [2.6, 0.46]),
        Mark::Groove([-2.6, 0.66], [4.3, 0.66]),
        Mark::Groove([-2.6, -0.24], [-0.6, -0.24]),
        // Vent slot and grain line of the handguard.
        Mark::Recess([5.6, 0.0], [8.0, 0.22]),
        Mark::Groove([4.8, -0.28], [8.6, -0.18]),
        Mark::Screw([8.4, 0.15], 0.12),
        Mark::Screw([-3.4, -0.1], 0.12),
        Mark::Recess([-1.9, -0.18], [-0.8, 0.1]),
        Mark::Cuts {
            z: 3.0,
            step: 0.2,
            count: 5,
            y: [0.34, 0.5],
            lean: 0.02,
        },
        Mark::Stipple([4.8, -0.5], [8.4, -0.08]),
    ]);
    p.mag.marks.extend_from_slice(&[
        Mark::Groove([1.75, -0.8], [2.7, -2.9]),
        Mark::Groove([2.4, -0.8], [3.55, -3.0]),
        Mark::Groove([2.9, -3.2], [4.4, -4.8]),
    ]);
    // The long wooden stock, dropping to a deep butt.
    poly(
        &mut p.gun,
        0.34,
        &[
            [-2.6, -0.45],
            [-8.75, -2.4],
            [-8.9, 0.18],
            [-5.35, 0.56],
            [-4.75, 0.4],
            [-2.6, 0.78],
        ],
        WOOD,
    );
    poly(
        &mut p.gun,
        0.36,
        &[[-8.76, -2.4], [-8.92, -2.42], [-9.07, 0.16], [-8.9, 0.18]],
        STEEL,
    );
    slab(&mut p.gun, 0.44, [-2.85, -2.55], [-0.6, 0.85], BLUED);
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

/// Barrel height of the M4 above the trigger.
const M4_BORE: f32 = 1.69;

/// The magazine, grip, stock and barrel both M4 share. The measured sections
/// shape these; `m4_action` adds the rest afterwards.
fn m4_body(p: &mut Parts) {
    p.gun.tube(0.0, M4_BORE, 7.9, 12.3, 0.2, BLUED);
    p.mag.marks.extend_from_slice(&[
        Mark::Groove([1.6, -0.5], [2.05, -2.8]),
        Mark::Groove([2.2, -0.5], [2.65, -2.7]),
    ]);
    poly(
        &mut p.mag,
        0.3,
        &[
            [1.11, -0.25],
            [2.79, -0.1],
            [2.76, -0.68],
            [2.89, -1.51],
            [3.29, -2.73],
            [1.64, -3.22],
            [1.24, -1.67],
        ],
        STEEL,
    );
    pistol_grip(&mut p.gun, POLYMER);
    // Buffer tube and the collapsible stock with its deep butt.
    p.gun.tube(0.0, 1.74, -4.4, -2.06, 0.43, STEEL);
    poly(
        &mut p.gun,
        0.39,
        &[
            [-3.31, 2.19],
            [-6.61, 2.19],
            [-6.61, -1.28],
            [-5.56, 0.04],
            [-4.63, 0.24],
            [-3.31, 0.47],
        ],
        POLYMER,
    );
    p.bolt.tube(0.0, 2.3, -2.5, -2.05, 0.2, STEEL);
    slab(&mut p.bolt, 0.42, [-2.55, -2.3], [2.2, 2.42], BLUED);
}

/// Height of the handguard's axis and how far right of the middle it lies.
const GUARD: [f32; 2] = [0.21, 1.72];

/// The lower receiver and magazine well.
fn m4_lower(m: &mut Mesh) {
    m.profile(
        0.27,
        0.33,
        &[
            [-1.45, 0.75],
            [-1.45, 1.4],
            [3.35, 1.4],
            [3.4, 0.9],
            [3.3, 0.0],
            [1.55, -0.3],
            [1.3, 0.45],
            [-0.85, 0.42],
            [-1.1, 0.66],
        ],
        BLUED,
    );
    // The root of the pistol grip and the guard in front of it.
    m.profile(
        0.24,
        0.32,
        &[[-1.45, 0.75], [0.05, 0.45], [-0.25, -0.35], [-1.7, -0.2]],
        POLYMER,
    );
    m.chain(
        &[[0.2, 0.42, 1.45], [0.2, -0.38, 1.4], [0.2, -0.4, -0.05]],
        0.08,
        0.08,
        BLUED,
    );
    m.chain(&[[0.2, 0.42, 0.55], [0.2, -0.1, 0.42]], 0.09, 0.06, STEEL);
    // Screws, the magazine release and the bolt catch.
    for (z, y, r) in [(-0.65, 1.1, 0.1), (-0.12, 0.82, 0.13), (1.6, 0.8, 0.11)] {
        m.limb([-0.12, y, z], [-0.02, y, z], r * 0.85, r, STEEL);
        m.marks.extend_from_slice(&[Mark::Screw([z, y], r * 1.4)]);
    }
    slab_at(m, [-0.13, 0.05], [1.9, 2.05], [0.3, 1.15], STEEL);
    m.marks.extend_from_slice(&[
        Mark::Groove([1.3, 0.55], [1.3, 1.3]),
        Mark::Groove([1.3, 0.55], [1.85, 0.55]),
        Mark::Groove([2.5, -0.05], [2.55, 1.0]),
    ]);
}

/// The upper receiver with its rail, forward assist, brass deflector and the
/// door over the ejection port.
fn m4_upper(m: &mut Mesh) {
    m.profile(
        0.12,
        0.34,
        &[[-0.95, 1.38], [3.65, 1.38], [3.65, 2.2], [-0.95, 2.2]],
        BLUED,
    );
    slab_at(m, [0.15, 0.49], [-0.85, 3.65], [2.18, 2.35], BLUED);
    m.profile(
        0.25,
        0.3,
        &[[-1.45, 1.35], [-0.93, 1.35], [-0.93, 2.22], [-1.45, 2.08]],
        BLUED,
    );
    // The forward assist in its housing, and its button.
    m.limb([-0.14, 1.73, 0.85], [-0.24, 1.73, -1.05], 0.25, 0.22, BLUED);
    m.limb([-0.24, 1.73, -1.03], [-0.26, 1.73, -1.2], 0.17, 0.2, STEEL);
    // The wedge that throws the cases clear.
    m.profile(
        -0.1,
        0.27,
        &[[0.75, 2.34], [1.4, 2.34], [1.4, 1.62], [1.12, 1.66]],
        BLUED,
    );
    // The port door, on its hinge rod, with the rail beneath.
    slab_at(m, [-0.25, 0.05], [1.45, 3.3], [1.48, 2.08], BLUED);
    m.limb([-0.3, 1.4, 1.3], [-0.3, 1.4, 3.38], 0.065, 0.065, STEEL);
    m.limb([-0.22, 1.18, 1.3], [-0.22, 1.18, 3.35], 0.05, 0.05, STEEL);
    m.marks.extend_from_slice(&[
        Mark::Recess([1.6, 1.62], [3.15, 1.96]),
        Mark::Groove([2.3, 1.5], [2.3, 2.05]),
        Mark::Groove([-0.9, 2.12], [0.7, 2.12]),
    ]);
}

/// The carry handle: two feet, the bar between them and the rear sight with
/// its drum and thumb wheel.
fn m4_handle(m: &mut Mesh) {
    m.profile(
        0.3,
        0.24,
        &[[3.0, 2.34], [3.66, 2.34], [3.66, 2.62], [3.0, 2.62]],
        BLUED,
    );
    // The bar, thinning towards the front where it turns down into its leg.
    m.profile(
        0.34,
        0.15,
        &[
            [0.45, 3.42],
            [3.45, 3.12],
            [3.64, 2.96],
            [3.64, 2.55],
            [3.34, 2.55],
            [3.34, 2.96],
            [3.22, 3.04],
            [0.5, 3.05],
        ],
        BLUED,
    );
    m.profile(
        0.31,
        0.22,
        &[
            [-0.86, 2.34],
            [0.72, 2.34],
            [0.72, 2.55],
            [0.45, 2.68],
            [0.45, 2.98],
            [-0.58, 2.98],
            [-0.86, 2.58],
        ],
        BLUED,
    );
    // The ears of the rear sight.
    m.profile(
        0.35,
        0.28,
        &[
            [-0.56, 2.94],
            [-0.48, 3.42],
            [-0.3, 3.52],
            [0.55, 3.43],
            [0.68, 3.08],
            [0.4, 2.94],
        ],
        BLUED,
    );
    // The drum, its hub and the knurled wheel under it.
    m.limb([-0.03, 3.18, -0.14], [0.1, 3.18, -0.14], 0.24, 0.29, BLUED);
    m.limb([-0.1, 3.18, -0.14], [-0.02, 3.18, -0.14], 0.1, 0.11, STEEL);
    m.tube(0.06, 2.79, -0.5, 0.16, 0.14, STEEL);
    m.marks.extend_from_slice(&[Mark::Cuts {
        z: -0.44,
        step: 0.1,
        count: 6,
        y: [2.66, 2.92],
        lean: 0.0,
    }]);
    for z in [0.35, 3.3] {
        m.limb([0.0, 2.48, z], [0.12, 2.48, z], 0.085, 0.1, STEEL);
        m.marks.extend_from_slice(&[Mark::Screw([z, 2.48], 0.13)]);
    }
}

/// The flared delta ring, the ribbed handguard and the front sight.
fn m4_front(m: &mut Mesh) {
    let [x, y] = GUARD;
    m.limb([x, y, 3.65], [x, y, 4.32], 0.68, 0.82, BLUED);
    m.tube(x, y, 4.32, 8.12, 0.74, BLUED);
    for rib in 0..8_u8 {
        let z = 4.38 + f32::from(rib) * 0.47;
        m.tube(x, y, z, z + 0.27, 0.84, BLUED);
    }
    m.profile(
        0.26,
        0.13,
        &[
            [8.12, 1.45],
            [9.15, 1.45],
            [9.1, 2.45],
            [9.04, 3.28],
            [8.84, 3.28],
            [8.72, 3.0],
            [8.12, 2.35],
        ],
        BLUED,
    );
}

/// The parts of the M4 drawn where the reference has them, so the measured
/// sections must not move them again.
pub(super) fn m4_action(m: &mut Mesh) {
    m4_lower(m);
    m4_upper(m);
    m4_handle(m);
    m4_front(m);
}

/// A box about `x`, given as its middle and half width.
fn slab_at(m: &mut Mesh, [x, half]: [f32; 2], z: [f32; 2], y: [f32; 2], paint: Paint) {
    m.profile(
        x,
        half,
        &[[z[0], y[0]], [z[1], y[0]], [z[1], y[1]], [z[0], y[1]]],
        paint,
    );
}

const M4_HANDLE: [f32; 3] = [-0.2, 2.3, -2.35];
const M4_SUPPORT: [f32; 2] = [1.55, 5.7];
const M4_WELL: [f32; 3] = [0.0, -1.8, 2.2];

fn m4a4(p: &mut Parts) -> Layout {
    m4_body(p);
    p.gun.tube(0.0, M4_BORE, 12.3, 13.6, 0.2, BLUED);
    p.gun.tube(0.0, M4_BORE, 13.6, 14.5, 0.3, STEEL);
    Layout {
        muzzle: [0.0, M4_BORE, 14.5],
        support: M4_SUPPORT,
        well: M4_WELL,
        handle: M4_HANDLE,
    }
}

fn m4a1s(p: &mut Parts) -> Layout {
    m4_body(p);
    // The suppressor on its collar.
    p.gun.tube(0.0, M4_BORE, 11.54, 12.36, 0.33, STEEL);
    p.gun.tube(0.0, M4_BORE, 12.36, 16.5, 0.44, BLUED);
    p.gun.tube(0.0, M4_BORE, 16.48, 16.54, 0.2, STEEL);
    Layout {
        muzzle: [0.0, M4_BORE, 16.5],
        support: M4_SUPPORT,
        well: M4_WELL,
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
