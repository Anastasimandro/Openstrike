// Copyright (c) 2026 OpenStrike Project
// heavy.rs is part of OpenStrike.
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

//! Sniper rifles, shotguns and machine guns.

use openstrike_core::weapons::WeaponId;

use crate::renderer::viewmodel::paintmap::Mark;

use super::parts::{
    front_sight, pins, pistol_grip, poly, rail, rings, scope, slab, trigger, wire_stock,
};
use super::{
    Layout, Parts, BLUED, BRASS, CHROME, GUNMETAL, LENS, OLIVE, ORANGE, POLYMER, SHELL, STEEL, TAN,
    WOOD,
};

/// The bolt handle of the manual snipers, on the right.
fn bolt_handle(p: &mut Parts) {
    p.bolt
        .limb([0.35, 0.65, -1.2], [1.25, 0.25, -1.5], 0.13, 0.13, CHROME);
    p.bolt
        .limb([1.2, 0.28, -1.5], [1.55, 0.12, -1.6], 0.26, 0.24, BLUED);
}

fn sniper_layout(muzzle_z: f32) -> Layout {
    Layout {
        muzzle: [0.0, 0.55, muzzle_z],
        support: [-0.1, 5.6],
        well: [0.0, -2.0, 2.3],
        handle: [0.5, 0.55, -1.0],
    }
}

fn awp(p: &mut Parts) -> Layout {
    // Forend and the body under the action.
    poly(
        &mut p.gun,
        0.56,
        &[
            [0.84, -0.57],
            [0.84, -1.43],
            [1.25, -1.05],
            [3.4, -0.92],
            [5.35, -0.4],
            [11.15, -0.37],
            [11.15, 0.41],
            [-0.7, 0.41],
        ],
        OLIVE,
    );
    // The thumbhole stock: the two halves around the round hole, then the
    // web running back to the deep butt.
    poly(
        &mut p.gun,
        0.48,
        &[[0.9, -0.57], [-0.7, 0.41], [-1.3, 0.41], [-1.3, -0.57]],
        OLIVE,
    );
    poly(
        &mut p.gun,
        0.47,
        &[
            [-1.3, -1.12],
            [-2.0, -1.12],
            [-2.22, -0.62],
            [-2.75, -0.4],
            [-3.28, -0.62],
            [-3.5, -1.12],
            [-4.3, -1.12],
            [-4.3, 0.41],
            [-1.3, 0.41],
        ],
        OLIVE,
    );
    poly(
        &mut p.gun,
        0.47,
        &[
            [-1.3, -1.12],
            [-1.3, -1.6],
            [-1.6, -2.85],
            [-2.55, -3.0],
            [-4.3, -2.25],
            [-4.3, -1.12],
            [-3.5, -1.12],
            [-3.28, -1.62],
            [-2.75, -1.85],
            [-2.22, -1.62],
            [-2.0, -1.12],
        ],
        OLIVE,
    );
    poly(
        &mut p.gun,
        0.48,
        &[
            [-4.3, 0.41],
            [-5.0, 0.74],
            [-6.6, 0.76],
            [-6.6, -1.75],
            [-5.2, -1.75],
            [-4.3, -2.25],
        ],
        OLIVE,
    );
    poly(
        &mut p.gun,
        0.5,
        &[
            [-6.6, 0.76],
            [-9.15, 0.76],
            [-9.25, -2.75],
            [-7.6, -2.6],
            [-6.6, -2.6],
        ],
        OLIVE,
    );
    poly(
        &mut p.gun,
        0.53,
        &[[-9.15, 0.76], [-9.32, 0.74], [-9.42, -2.77], [-9.25, -2.75]],
        POLYMER,
    );
    pistol_grip(&mut p.gun, OLIVE);
    // Trigger guard cut into the stock.
    slab(&mut p.gun, 0.3, [-0.75, 0.86], [-1.43, -1.18], OLIVE);
    // Action, top rail, the long barrel and its brake.
    p.gun.tube(0.0, 0.66, -0.75, 5.35, 0.4, BLUED);
    slab(&mut p.gun, 0.3, [0.7, 5.3], [0.92, 1.18], STEEL);
    p.gun.tube(0.0, 0.64, 5.3, 16.4, 0.23, BLUED);
    p.gun.tube(0.0, 0.64, 16.36, 18.0, 0.34, STEEL);
    rings(&mut p.gun, 0.64, [16.6, 17.8], 0.5, 0.37, BLUED);
    // The big scope: wide objective, thick tube, long eyepiece and turrets.
    for z in [1.1, 3.9] {
        slab(&mut p.gun, 0.24, [z, z + 0.5], [1.05, 1.97], STEEL);
    }
    p.gun.tube(0.0, 1.97, 0.76, 4.9, 0.54, BLUED);
    p.gun
        .limb([0.0, 1.97, 4.9], [0.0, 1.97, 5.85], 0.54, 0.96, BLUED);
    p.gun.tube(0.0, 1.97, 5.85, 7.47, 0.98, BLUED);
    p.gun.tube(0.0, 1.97, 7.47, 7.52, 0.78, LENS);
    p.gun
        .limb([0.0, 1.97, 0.76], [0.0, 1.97, 0.2], 0.54, 0.8, BLUED);
    p.gun.tube(0.0, 1.97, -1.82, 0.2, 0.8, BLUED);
    p.gun.tube(0.0, 1.97, -1.88, -1.82, 0.62, LENS);
    p.gun
        .limb([0.0, 2.4, 3.05], [0.0, 3.12, 3.05], 0.38, 0.38, BLUED);
    p.gun
        .limb([-0.4, 1.97, 3.05], [-1.02, 1.97, 3.05], 0.36, 0.36, BLUED);
    // The folded bipod under the forend.
    slab(&mut p.gun, 0.32, [11.15, 11.95], [-0.92, 0.14], BLUED);
    for x in [-0.22, 0.22] {
        p.gun.chain(
            &[[x, -0.75, 11.4], [x, -1.22, 10.9], [x, -1.22, 6.0]],
            0.08,
            0.08,
            STEEL,
        );
    }
    slab(&mut p.gun, 0.32, [5.75, 6.2], [-1.43, -0.85], BLUED);
    pins(&mut p.gun, 0.56, &[[-0.2, 0.0], [3.4, 0.0], [8.6, 0.0]]);
    slab(&mut p.mag, 0.36, [1.23, 3.25], [-1.82, -0.5], BLUED);
    trigger(&mut p.gun);
    bolt_handle(p);
    sniper_layout(18.0)
}

fn ssg08(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.46, [-2.2, 3.2], [-0.45, 0.45], BLUED);
    poly(
        &mut p.gun,
        0.5,
        &[[3.2, -0.55], [8.0, -0.3], [8.0, 0.35], [3.2, 0.45]],
        GUNMETAL,
    );
    rail(&mut p.gun, [-1.8, 4.0], 0.95, 0.22);
    pistol_grip(&mut p.gun, GUNMETAL);
    wire_stock(&mut p.gun, [-2.2, -5.2], [0.35, -1.6], GUNMETAL);
    slab(&mut p.gun, 0.26, [-4.6, -3.0], [0.2, 0.6], GUNMETAL);
    p.gun.tube(0.0, 0.65, -2.0, 4.2, 0.33, STEEL);
    p.gun.tube(0.0, 0.55, 4.2, 15.4, 0.2, BLUED);
    p.gun.tube(0.0, 0.55, 15.4, 16.0, 0.27, STEEL);
    scope(&mut p.gun, [-1.6, 4.6], 1.75, 0.3, 0.95);
    pins(&mut p.gun, 0.46, &[[-1.4, 0.0], [2.4, 0.0]]);
    slab(&mut p.mag, 0.34, [1.3, 3.0], [-1.6, -0.4], POLYMER);
    trigger(&mut p.gun);
    bolt_handle(p);
    sniper_layout(16.0)
}

fn g3sg1(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.52, [-3.0, 4.6], [-0.45, 0.75], BLUED);
    p.gun.tube(0.0, 0.7, -3.0, 4.4, 0.46, BLUED);
    p.gun.tube(0.0, 1.0, 4.4, 8.8, 0.22, STEEL);
    poly(
        &mut p.gun,
        0.66,
        &[[4.6, -0.75], [9.4, -0.45], [9.4, 0.65], [4.6, 0.65]],
        GUNMETAL,
    );
    rings(&mut p.gun, 0.0, [5.4, 9.0], 0.9, 0.68, POLYMER);
    // Folded bipod.
    for x in [-0.34, 0.34] {
        p.gun
            .chain(&[[x, -0.55, 9.2], [x, -0.95, 5.4]], 0.11, 0.11, STEEL);
    }
    p.gun.tube(0.0, 0.35, 9.4, 15.6, 0.22, BLUED);
    p.gun.tube(0.0, 0.35, 15.6, 16.8, 0.32, STEEL);
    front_sight(&mut p.gun, 11.6, [0.35, 1.8]);
    scope(&mut p.gun, [-1.8, 4.4], 2.0, 0.36, 1.05);
    pistol_grip(&mut p.gun, GUNMETAL);
    poly(
        &mut p.gun,
        0.45,
        &[
            [-3.0, 0.75],
            [-3.0, -0.45],
            [-4.2, -0.8],
            [-6.0, -1.8],
            [-6.4, 0.6],
            [-4.4, 0.85],
        ],
        GUNMETAL,
    );
    slab(&mut p.gun, 0.34, [-5.2, -3.4], [0.75, 1.1], POLYMER);
    pins(&mut p.gun, 0.52, &[[-2.2, 0.0], [0.3, -0.1], [3.8, 0.2]]);
    slab(&mut p.mag, 0.34, [1.2, 3.1], [-3.2, -0.4], STEEL);
    trigger(&mut p.gun);
    p.bolt
        .limb([-0.3, 1.0, 6.4], [-0.85, 1.2, 6.4], 0.13, 0.19, STEEL);
    Layout {
        handle: [-0.7, 1.1, 6.2],
        ..sniper_layout(16.8)
    }
}

fn scar20(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.53, [-2.8, 8.4], [0.1, 1.05], TAN);
    slab(&mut p.gun, 0.49, [-2.8, 4.0], [-0.55, 0.15], TAN);
    rail(&mut p.gun, [-2.4, 8.2], 1.05, 0.3);
    poly(
        &mut p.gun,
        0.55,
        &[[4.0, -0.5], [8.4, -0.2], [8.4, 0.15], [4.0, 0.15]],
        BLUED,
    );
    rings(&mut p.gun, 0.55, [5.2, 7.8], 0.9, 0.56, BLUED);
    scope(&mut p.gun, [-2.0, 4.8], 2.15, 0.4, 1.2);
    p.gun.tube(0.0, 0.45, 8.4, 15.0, 0.24, BLUED);
    p.gun.tube(0.0, 0.45, 15.0, 17.0, 0.4, STEEL);
    rings(&mut p.gun, 0.45, [15.3, 16.7], 0.55, 0.43, BLUED);
    pistol_grip(&mut p.gun, BLUED);
    poly(
        &mut p.gun,
        0.45,
        &[
            [-2.8, 0.9],
            [-2.8, -0.2],
            [-4.0, -0.4],
            [-4.6, -1.7],
            [-6.3, -1.7],
            [-6.3, 0.9],
        ],
        TAN,
    );
    slab(&mut p.gun, 0.48, [-6.6, -6.2], [-1.75, 0.95], POLYMER);
    pins(&mut p.gun, 0.53, &[[-2.0, 0.4], [1.0, 0.4], [3.4, 0.4]]);
    slab(&mut p.mag, 0.35, [1.1, 3.3], [-2.7, -0.5], BLUED);
    trigger(&mut p.gun);
    p.bolt
        .limb([-0.5, 0.6, 3.6], [-1.05, 0.65, 3.6], 0.13, 0.2, BLUED);
    Layout {
        handle: [-0.8, 0.6, 3.6],
        ..sniper_layout(17.0)
    }
}

/// Builds one of the sniper rifles.
pub fn sniper(p: &mut Parts, weapon: WeaponId) -> Layout {
    p.gun.marks.extend_from_slice(&[
        Mark::Groove([-2.6, 0.3], [4.0, 0.3]),
        Mark::Recess([0.6, 0.42], [2.4, 0.72]),
        Mark::Groove([4.4, -0.2], [7.6, -0.1]),
        Mark::Screw([-4.6, -0.3], 0.16),
        Mark::Screw([3.4, -0.1], 0.16),
    ]);
    match weapon {
        WeaponId::Ssg08 => ssg08(p),
        WeaponId::G3sg1 => g3sg1(p),
        WeaponId::Scar20 => scar20(p),
        _ => awp(p),
    }
}

/// The shell the free hand loads; only drawn while reloading.
fn shell(p: &mut Parts) {
    p.mag.tube(0.0, -1.0, 0.6, 2.2, 0.27, SHELL);
    p.mag.tube(0.0, -1.0, 0.25, 0.6, 0.29, BRASS);
}

fn shotgun_receiver(p: &mut Parts, paint: crate::renderer::viewmodel::mesh::Paint) {
    poly(
        &mut p.gun,
        0.5,
        &[
            [-3.0, -0.6],
            [3.2, -0.6],
            [3.2, 0.9],
            [1.8, 1.05],
            [-2.4, 1.05],
            [-3.0, 0.7],
        ],
        paint,
    );
    pins(&mut p.gun, 0.5, &[[-2.2, -0.1], [0.4, -0.2], [2.4, -0.1]]);
    trigger(&mut p.gun);
}

/// The sliding forend of a pump gun.
fn pump(p: &mut Parts, [z0, z1]: [f32; 2], paint: crate::renderer::viewmodel::mesh::Paint) {
    p.bolt.tube(0.0, -0.12, z0, z1, 0.55, paint);
    rings(&mut p.bolt, -0.12, [z0 + 0.4, z1 - 0.3], 0.75, 0.62, paint);
}

fn shotgun_layout(muzzle_z: f32) -> Layout {
    Layout {
        muzzle: [0.0, 0.6, muzzle_z],
        support: [-0.1, 6.4],
        well: [-0.2, -1.4, 1.2],
        handle: [-0.3, -0.8, 6.4],
    }
}

fn nova(p: &mut Parts) -> Layout {
    shotgun_receiver(p, BLUED);
    p.gun.tube(0.0, 0.6, 3.2, 13.6, 0.36, BLUED);
    p.gun.tube(0.0, -0.12, 3.2, 11.4, 0.3, STEEL);
    p.gun.tube(0.0, 0.2, 11.0, 11.4, 0.68, BLUED);
    pump(p, [4.8, 8.4], POLYMER);
    slab(&mut p.gun, 0.07, [12.9, 13.3], [0.9, 1.2], ORANGE);
    pistol_grip(&mut p.gun, POLYMER);
    poly(
        &mut p.gun,
        0.42,
        &[
            [-3.0, 0.65],
            [-3.0, -0.55],
            [-5.6, -1.6],
            [-5.9, -0.2],
            [-4.4, 0.45],
        ],
        POLYMER,
    );
    shell(p);
    shotgun_layout(13.6)
}

fn xm1014(p: &mut Parts) -> Layout {
    shotgun_receiver(p, BLUED);
    rail(&mut p.gun, [-2.2, 2.6], 1.05, 0.26);
    p.gun.tube(0.0, 0.6, 3.2, 13.0, 0.33, BLUED);
    p.gun.tube(0.0, -0.1, 3.2, 12.4, 0.31, BLUED);
    p.gun.tube(0.0, -0.1, 12.4, 12.8, 0.4, STEEL);
    poly(
        &mut p.gun,
        0.6,
        &[[3.2, -0.65], [8.6, -0.55], [8.6, 0.35], [3.2, 0.45]],
        POLYMER,
    );
    rings(&mut p.gun, -0.1, [3.8, 8.2], 0.6, 0.62, POLYMER);
    front_sight(&mut p.gun, 11.8, [0.75, 1.55]);
    pistol_grip(&mut p.gun, POLYMER);
    wire_stock(&mut p.gun, [-3.0, -4.8], [0.5, -1.6], POLYMER);
    p.bolt
        .limb([-0.45, 0.45, 1.2], [-1.05, 0.45, 1.2], 0.14, 0.2, STEEL);
    shell(p);
    shotgun_layout(13.0)
}

fn mag7(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.6, [-2.8, 4.0], [-0.5, 1.15], BLUED);
    slab(&mut p.gun, 0.44, [-2.4, 3.4], [1.1, 1.4], STEEL);
    p.gun.tube(0.0, 0.55, 4.0, 9.0, 0.4, BLUED);
    p.gun.tube(0.0, -0.12, 4.0, 8.0, 0.28, STEEL);
    front_sight(&mut p.gun, 8.2, [0.9, 1.65]);
    pump(p, [4.6, 7.6], POLYMER);
    pistol_grip(&mut p.gun, POLYMER);
    pins(&mut p.gun, 0.6, &[[-2.0, 0.3], [0.6, 0.0], [3.0, 0.4]]);
    trigger(&mut p.gun);
    // Box magazine through the grip.
    slab(&mut p.mag, 0.42, [-2.45, -1.2], [-4.6, -0.6], STEEL);
    slab(&mut p.mag, 0.47, [-2.55, -1.15], [-4.9, -4.5], BLUED);
    Layout {
        muzzle: [0.0, 0.55, 9.0],
        support: [-0.1, 6.0],
        well: [0.0, -3.9, -1.8],
        handle: [-0.3, -0.8, 6.0],
    }
}

fn sawed_off(p: &mut Parts) -> Layout {
    shotgun_receiver(p, STEEL);
    p.gun.tube(0.0, 0.6, 3.2, 9.2, 0.42, STEEL);
    p.gun.tube(0.0, 0.6, 9.18, 9.24, 0.3, BLUED);
    p.gun.tube(0.0, -0.12, 3.2, 8.4, 0.32, BLUED);
    pump(p, [4.4, 7.4], WOOD);
    pistol_grip(&mut p.gun, WOOD);
    // What is left of the stock.
    poly(
        &mut p.gun,
        0.4,
        &[[-3.0, 0.65], [-3.0, -0.55], [-3.7, -1.2], [-4.0, 0.1]],
        WOOD,
    );
    shell(p);
    Layout {
        support: [-0.1, 5.9],
        handle: [-0.3, -0.8, 5.9],
        ..shotgun_layout(9.2)
    }
}

/// Builds one of the shotguns.
pub fn shotgun(p: &mut Parts, weapon: WeaponId) -> Layout {
    p.gun.marks.extend_from_slice(&[
        Mark::Recess([0.4, 0.1], [2.6, 0.55]),
        Mark::Groove([-2.4, -0.15], [3.4, -0.15]),
        Mark::Screw([-1.6, 0.25], 0.15),
        Mark::Screw([3.0, 0.2], 0.15),
    ]);
    match weapon {
        WeaponId::Xm1014 => xm1014(p),
        WeaponId::Mag7 => mag7(p),
        WeaponId::SawedOff => sawed_off(p),
        _ => nova(p),
    }
}

/// A linked belt of rounds feeding the action from the left.
fn belt(p: &mut Parts) {
    for (step, y) in [-0.75_f32, -0.4, -0.05, 0.3].into_iter().enumerate() {
        let x = if step % 2 == 0 { -0.02 } else { 0.0 };
        p.mag
            .limb([-0.82 + x, y, 1.7], [-0.7 + x, y, 2.7], 0.1, 0.06, BRASS);
    }
}

fn lmg_layout(muzzle_z: f32) -> Layout {
    Layout {
        muzzle: [0.0, 0.55, muzzle_z],
        support: [-0.15, 6.0],
        well: [-0.4, -2.2, 1.7],
        handle: [0.6, 0.3, 1.0],
    }
}

fn lmg_handle(p: &mut Parts) {
    p.bolt
        .limb([0.6, 0.3, 1.0], [1.3, 0.3, 1.0], 0.15, 0.2, CHROME);
}

fn m249(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.68, [-3.2, 4.0], [-0.6, 1.0], STEEL);
    poly(
        &mut p.gun,
        0.5,
        &[[-2.0, 1.0], [2.4, 1.0], [2.2, 1.55], [-1.8, 1.55]],
        BLUED,
    );
    poly(
        &mut p.gun,
        0.62,
        &[[4.0, -0.75], [8.2, -0.5], [8.2, 0.45], [4.0, 0.45]],
        OLIVE,
    );
    p.gun.tube(0.0, 0.55, 4.0, 14.6, 0.28, BLUED);
    p.gun.tube(0.0, 0.55, 14.6, 15.4, 0.4, STEEL);
    rings(&mut p.gun, 0.95, [4.4, 8.0], 0.6, 0.3, STEEL);
    front_sight(&mut p.gun, 13.0, [0.75, 1.9]);
    p.gun.chain(
        &[
            [0.0, 1.0, 5.4],
            [-0.5, 1.9, 5.8],
            [-0.5, 1.9, 7.6],
            [0.0, 0.9, 8.2],
        ],
        0.14,
        0.14,
        BLUED,
    );
    for x in [-0.3, 0.3] {
        p.gun
            .limb([x, 0.2, 11.0], [x * 1.6, -0.4, 7.8], 0.1, 0.1, STEEL);
    }
    slab(&mut p.mag, 0.95, [0.2, 3.3], [-3.6, -0.7], OLIVE);
    belt(p);
    pistol_grip(&mut p.gun, POLYMER);
    wire_stock(&mut p.gun, [-3.2, -4.8], [0.8, -1.4], POLYMER);
    pins(&mut p.gun, 0.68, &[[-2.4, 0.2], [0.0, 0.0], [3.4, 0.4]]);
    trigger(&mut p.gun);
    lmg_handle(p);
    lmg_layout(15.4)
}

fn negev(p: &mut Parts) -> Layout {
    poly(
        &mut p.gun,
        0.64,
        &[
            [-3.0, -0.6],
            [4.2, -0.6],
            [4.6, 0.2],
            [3.8, 1.15],
            [-3.0, 1.15],
        ],
        BLUED,
    );
    rail(&mut p.gun, [-2.4, 3.2], 1.15, 0.3);
    // Perforated jacket round a heavy barrel.
    p.gun.tube(0.0, 0.5, 4.2, 10.0, 0.5, STEEL);
    rings(&mut p.gun, 0.5, [4.6, 9.8], 0.75, 0.55, BLUED);
    p.gun.tube(0.0, 0.5, 10.0, 15.0, 0.27, BLUED);
    p.gun.tube(0.0, 0.5, 15.0, 16.0, 0.42, BLUED);
    front_sight(&mut p.gun, 10.2, [0.9, 2.1]);
    slab(&mut p.gun, 0.3, [3.8, 7.4], [-0.7, -0.2], POLYMER);
    // Round soft pouch.
    p.mag.tube(-0.15, -2.2, 0.3, 3.1, 1.5, POLYMER);
    rings(&mut p.mag, -2.2, [0.6, 2.9], 1.4, 1.54, OLIVE);
    belt(p);
    pistol_grip(&mut p.gun, POLYMER);
    poly(
        &mut p.gun,
        0.45,
        &[[-3.0, 0.9], [-3.0, -0.5], [-5.8, -1.5], [-6.0, 0.7]],
        BLUED,
    );
    pins(&mut p.gun, 0.64, &[[-2.2, 0.2], [0.2, 0.0], [3.2, 0.3]]);
    trigger(&mut p.gun);
    lmg_handle(p);
    lmg_layout(16.0)
}

/// Builds one of the machine guns.
pub fn lmg(p: &mut Parts, weapon: WeaponId) -> Layout {
    p.gun.marks.extend_from_slice(&[
        Mark::Groove([-2.6, 0.55], [4.4, 0.55]),
        Mark::Recess([0.2, -0.05], [2.8, 0.35]),
        Mark::Screw([-1.9, 0.1], 0.17),
        Mark::Screw([3.6, 0.1], 0.17),
        Mark::Cuts {
            z: 5.2,
            step: 0.55,
            count: 6,
            y: [-0.1, 0.4],
            lean: 0.15,
        },
    ]);
    if weapon == WeaponId::Negev {
        negev(p)
    } else {
        m249(p)
    }
}
