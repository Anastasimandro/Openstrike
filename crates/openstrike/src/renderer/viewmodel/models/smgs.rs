// Copyright (c) 2026 OpenStrike Project
// smgs.rs is part of OpenStrike.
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

//! The seven submachine guns.

use openstrike_core::weapons::WeaponId;

use crate::renderer::viewmodel::paintmap::Mark;

use super::parts::{front_sight, pins, pistol_grip, poly, rail, rings, slab, trigger, wire_stock};
use super::{Layout, Parts, AMBER, BLUED, CHROME, LENS, OLIVE, POLYMER, STEEL};

fn mac10(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.6, [-2.4, 3.4], [-0.45, 1.05], STEEL);
    slab(&mut p.gun, 0.5, [-2.4, 3.4], [1.0, 1.2], BLUED);
    pistol_grip(&mut p.gun, BLUED);
    trigger(&mut p.gun);
    p.gun.tube(0.0, 0.3, 3.4, 4.9, 0.3, BLUED);
    rings(&mut p.gun, 0.3, [3.9, 4.8], 0.2, 0.34, STEEL);
    slab(&mut p.gun, 0.08, [2.8, 3.2], [1.15, 1.55], BLUED);
    slab(&mut p.gun, 0.25, [-2.2, -1.7], [1.15, 1.5], BLUED);
    // Front strap for the free hand.
    poly(
        &mut p.gun,
        0.18,
        &[[2.7, -0.4], [3.4, -0.4], [3.3, -1.3], [2.9, -1.2]],
        POLYMER,
    );
    p.bolt
        .limb([0.0, 1.15, 0.8], [0.0, 1.55, 0.8], 0.18, 0.22, STEEL);
    wire_stock(&mut p.gun, [-2.4, -3.5], [0.7, -1.3], BLUED);
    pins(&mut p.gun, 0.6, &[[-1.7, 0.1], [0.6, -0.1], [2.6, 0.4]]);
    slab(&mut p.mag, 0.3, [-2.2, -1.2], [-5.2, -0.6], BLUED);
    Layout {
        muzzle: [0.0, 0.3, 4.9],
        support: [0.0, 2.6],
        well: [0.0, -4.2, -1.7],
        handle: [-0.2, 1.4, 0.8],
    }
}

fn mp5(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.5, [-2.8, 3.6], [-0.4, 0.75], STEEL);
    p.gun.tube(0.0, 0.72, -2.8, 3.6, 0.44, STEEL);
    // Cocking tube over the fat integral suppressor.
    p.gun.tube(0.0, 1.12, 3.6, 6.4, 0.24, STEEL);
    p.gun.tube(0.0, 0.3, 3.6, 9.6, 0.62, BLUED);
    rings(&mut p.gun, 0.3, [8.6, 9.5], 0.35, 0.65, STEEL);
    poly(
        &mut p.gun,
        0.66,
        &[[3.6, -0.7], [6.6, -0.6], [6.6, 0.45], [3.6, 0.45]],
        POLYMER,
    );
    front_sight(&mut p.gun, 6.0, [1.2, 2.0]);
    p.gun.marks.extend_from_slice(&[
        Mark::Groove([-2.7, 0.42], [3.4, 0.42]),
        Mark::Groove([-2.7, -0.12], [0.2, -0.12]),
        Mark::Recess([0.9, 0.55], [2.2, 0.85]),
        Mark::Groove([3.9, -0.15], [6.3, -0.1]),
        Mark::Groove([3.9, -0.42], [6.3, -0.36]),
        Mark::Cuts {
            z: 4.2,
            step: 0.45,
            count: 5,
            y: [0.05, 0.35],
            lean: 0.0,
        },
    ]);
    p.mag.marks.extend_from_slice(&[
        Mark::Groove([1.6, -0.8], [2.5, -3.9]),
        Mark::Screw([2.45, -3.7], 0.12),
    ]);
    p.gun
        .limb([0.0, 1.3, -2.1], [0.0, 1.3, -1.7], 0.22, 0.22, BLUED);
    pistol_grip(&mut p.gun, POLYMER);
    trigger(&mut p.gun);
    poly(
        &mut p.gun,
        0.42,
        &[
            [-2.8, 0.7],
            [-2.8, -0.3],
            [-3.8, -0.6],
            [-5.8, -1.5],
            [-6.0, 0.3],
            [-4.0, 0.7],
        ],
        POLYMER,
    );
    pins(&mut p.gun, 0.5, &[[-2.3, 0.0], [0.3, -0.1], [3.1, 0.2]]);
    poly(
        &mut p.mag,
        0.28,
        &[
            [0.9, -0.3],
            [2.3, -0.3],
            [2.6, -2.0],
            [3.3, -3.9],
            [2.1, -4.3],
            [1.3, -2.4],
        ],
        BLUED,
    );
    p.bolt
        .limb([-0.1, 1.12, 5.6], [-0.75, 1.3, 5.6], 0.12, 0.2, BLUED);
    Layout {
        muzzle: [0.0, 0.3, 9.6],
        support: [-0.1, 5.0],
        well: [0.0, -2.4, 1.9],
        handle: [-0.6, 1.2, 5.4],
    }
}

fn mp7(p: &mut Parts) -> Layout {
    poly(
        &mut p.gun,
        0.55,
        &[
            [-2.4, -0.5],
            [4.6, -0.5],
            [5.0, 0.2],
            [5.0, 1.0],
            [-2.4, 1.0],
        ],
        POLYMER,
    );
    rail(&mut p.gun, [-2.2, 4.8], 1.0, 0.36);
    slab(&mut p.gun, 0.14, [4.2, 4.5], [1.25, 1.9], BLUED);
    slab(&mut p.gun, 0.14, [-2.0, -1.7], [1.25, 1.85], BLUED);
    // Folding foregrip.
    slab(&mut p.gun, 0.3, [3.4, 4.3], [-1.9, -0.5], BLUED);
    pistol_grip(&mut p.gun, POLYMER);
    trigger(&mut p.gun);
    p.gun.tube(0.0, 0.35, 5.0, 6.4, 0.2, STEEL);
    p.gun.tube(0.0, 0.35, 6.0, 6.6, 0.28, BLUED);
    wire_stock(&mut p.gun, [-2.4, -3.4], [0.7, -1.0], POLYMER);
    pins(&mut p.gun, 0.55, &[[-1.6, 0.3], [0.4, 0.0], [3.0, 0.3]]);
    slab(&mut p.mag, 0.29, [-2.35, -1.25], [-4.7, -0.6], BLUED);
    p.bolt
        .limb([0.0, 0.85, -2.4], [0.0, 0.85, -3.0], 0.26, 0.3, BLUED);
    Layout {
        muzzle: [0.0, 0.35, 6.6],
        support: [-0.1, 3.9],
        well: [0.0, -3.9, -1.8],
        handle: [-0.3, 0.9, -2.6],
    }
}

fn mp9(p: &mut Parts) -> Layout {
    poly(
        &mut p.gun,
        0.56,
        &[
            [-2.6, -0.45],
            [3.6, -0.45],
            [4.6, 0.0],
            [4.6, 0.6],
            [3.6, 1.05],
            [-2.6, 1.05],
        ],
        POLYMER,
    );
    p.gun.tube(0.0, 0.72, -2.5, 3.4, 0.45, BLUED);
    // Angled foregrip.
    poly(
        &mut p.gun,
        0.34,
        &[[2.6, -0.4], [3.9, -0.4], [4.4, -1.9], [3.5, -2.0]],
        POLYMER,
    );
    pistol_grip(&mut p.gun, POLYMER);
    trigger(&mut p.gun);
    p.gun.tube(0.0, 0.45, 4.6, 6.0, 0.24, STEEL);
    rings(&mut p.gun, 0.45, [5.2, 5.9], 0.2, 0.28, BLUED);
    front_sight(&mut p.gun, 3.2, [1.05, 1.75]);
    slab(&mut p.gun, 0.28, [-2.2, -1.6], [1.05, 1.55], BLUED);
    wire_stock(&mut p.gun, [-2.6, -3.7], [0.55, -1.2], BLUED);
    pins(&mut p.gun, 0.56, &[[-1.9, 0.2], [1.0, 0.1], [2.4, 0.5]]);
    slab(&mut p.mag, 0.27, [-2.3, -1.3], [-4.9, -0.6], STEEL);
    slab(&mut p.mag, 0.33, [-2.45, -1.2], [-5.2, -4.8], BLUED);
    p.bolt
        .limb([-0.5, 0.75, -0.6], [-0.95, 0.75, -0.6], 0.13, 0.18, STEEL);
    Layout {
        muzzle: [0.0, 0.45, 6.0],
        support: [-0.1, 3.7],
        well: [0.0, -4.0, -1.8],
        handle: [-0.9, 0.8, -0.6],
    }
}

fn bizon(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.5, [-3.0, 3.4], [-0.4, 0.75], STEEL);
    p.gun.tube(0.0, 0.7, -2.6, 3.2, 0.48, STEEL);
    p.gun.tube(0.0, 0.4, 3.4, 9.4, 0.23, BLUED);
    front_sight(&mut p.gun, 8.2, [0.45, 1.7]);
    slab(&mut p.gun, 0.28, [2.6, 3.8], [0.75, 1.4], BLUED);
    pistol_grip(&mut p.gun, POLYMER);
    trigger(&mut p.gun);
    wire_stock(&mut p.gun, [-3.0, -4.3], [0.5, -1.4], POLYMER);
    pins(&mut p.gun, 0.5, &[[-2.3, 0.1], [0.2, -0.1], [2.8, 0.2]]);
    // The helical drum under the barrel.
    p.mag.tube(0.0, -0.62, 1.5, 7.6, 0.62, BLUED);
    rings(&mut p.mag, -0.62, [2.0, 7.4], 0.9, 0.66, STEEL);
    p.mag.tube(0.0, -0.62, 7.6, 8.0, 0.4, STEEL);
    p.bolt
        .limb([0.5, 0.55, 1.2], [1.05, 0.55, 1.2], 0.14, 0.17, CHROME);
    Layout {
        muzzle: [0.0, 0.4, 9.4],
        support: [-0.5, 5.4],
        well: [0.0, -0.6, 4.0],
        handle: [0.5, 0.55, 1.2],
    }
}

fn p90(p: &mut Parts) -> Layout {
    poly(
        &mut p.gun,
        0.56,
        &[
            [-4.2, 0.5],
            [4.4, 0.6],
            [5.6, 0.0],
            [4.0, -1.3],
            [3.1, -0.7],
            [1.4, -0.75],
            [0.8, -2.2],
            [-1.6, -2.4],
            [-2.2, -0.8],
            [-4.4, -1.4],
        ],
        BLUED,
    );
    pistol_grip(&mut p.gun, POLYMER);
    // The flat magazine on top, dark enough to read as smoked plastic.
    slab(&mut p.mag, 0.42, [-3.6, 2.2], [0.62, 1.02], POLYMER);
    rings(&mut p.mag, 1.0, [-3.2, 1.8], 0.55, 0.1, AMBER);
    // The tall sight bridge: two legs and the optic on top of them.
    for side in [-0.34, 0.34] {
        p.gun
            .limb([side, 0.6, 2.5], [side * 0.7, 1.75, 3.0], 0.13, 0.13, BLUED);
        p.gun
            .limb([side, 0.6, 4.3], [side * 0.7, 1.75, 3.8], 0.13, 0.13, BLUED);
    }
    slab(&mut p.gun, 0.34, [2.6, 4.2], [1.65, 2.15], BLUED);
    p.gun.tube(0.0, 2.3, 2.8, 4.0, 0.24, LENS);
    p.gun.tube(0.0, 1.5, 3.3, 4.5, 0.26, STEEL);
    p.gun.tube(0.0, 0.0, 5.4, 6.6, 0.22, STEEL);
    trigger(&mut p.gun);
    pins(&mut p.gun, 0.56, &[[-3.4, -0.3], [-0.2, 0.0], [2.4, 0.0]]);
    p.bolt
        .limb([-0.5, 0.2, 2.2], [-0.95, 0.2, 2.2], 0.13, 0.18, STEEL);
    Layout {
        muzzle: [0.0, 0.0, 6.6],
        support: [-0.2, 3.4],
        well: [0.0, 1.0, 0.0],
        handle: [-0.8, 0.2, 2.2],
    }
}

fn ump(p: &mut Parts) -> Layout {
    slab(&mut p.gun, 0.56, [-2.8, 4.4], [-0.35, 1.0], POLYMER);
    rail(&mut p.gun, [-2.4, 4.0], 1.0, 0.3);
    poly(
        &mut p.gun,
        0.62,
        &[[3.0, -0.8], [6.2, -0.55], [6.2, 0.5], [3.0, 0.5]],
        OLIVE,
    );
    p.gun.tube(0.0, 0.4, 6.2, 7.8, 0.3, BLUED);
    front_sight(&mut p.gun, 5.4, [0.5, 1.75]);
    slab(&mut p.gun, 0.3, [-2.4, -1.7], [1.25, 1.75], BLUED);
    pistol_grip(&mut p.gun, POLYMER);
    trigger(&mut p.gun);
    // Skeleton side-folding stock.
    wire_stock(&mut p.gun, [-2.8, -4.4], [0.8, -1.5], POLYMER);
    pins(&mut p.gun, 0.56, &[[-2.0, 0.2], [0.4, 0.0], [2.6, 0.3]]);
    slab(&mut p.mag, 0.33, [1.1, 2.4], [-4.3, -0.2], BLUED);
    for y in [-3.4, -2.6, -1.8] {
        slab(&mut p.mag, 0.36, [1.2, 2.3], [y, y + 0.15], STEEL);
    }
    p.bolt
        .limb([-0.5, 0.65, 3.0], [-1.0, 0.75, 3.0], 0.14, 0.2, BLUED);
    Layout {
        muzzle: [0.0, 0.4, 7.8],
        support: [-0.15, 4.6],
        well: [0.0, -2.4, 1.8],
        handle: [-0.8, 0.7, 3.0],
    }
}

/// Builds one of the submachine guns.
pub fn build(p: &mut Parts, weapon: WeaponId) -> Layout {
    match weapon {
        WeaponId::Mac10 => mac10(p),
        WeaponId::Mp5 => mp5(p),
        WeaponId::Mp7 => mp7(p),
        WeaponId::PpBizon => bizon(p),
        WeaponId::P90 => p90(p),
        WeaponId::Ump45 => ump(p),
        _ => mp9(p),
    }
}
