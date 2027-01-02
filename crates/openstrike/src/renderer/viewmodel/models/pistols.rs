// Copyright (c) 2026 OpenStrike Project
// pistols.rs is part of OpenStrike.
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

//! The seven pistols. The slide is the moving piece; the magazine hides in the
//! grip until a reload.

use openstrike_core::weapons::WeaponId;

use crate::renderer::viewmodel::paintmap::Mark;

use crate::renderer::viewmodel::mesh::Paint;

use super::parts::{pins, poly, rings, slab};
use super::{Layout, Parts, BLUED, BRASS, CHROME, GUNMETAL, ORANGE, POLYMER, STEEL};

/// Grip frame shared by all of them: the hand is built around it.
/// The brushed finish of the Desert Eagle.
const SILVER: Paint = Paint {
    rgb: [0.27, 0.275, 0.285],
    kind: 0.0,
};

fn frame(p: &mut Parts, front: f32, paint: Paint) {
    // Dust cover, squared off under the muzzle end.
    poly(
        &mut p.gun,
        0.42,
        &[
            [-1.6, -0.45],
            [front - 0.3, -0.45],
            [front - 0.15, -0.25],
            [front - 0.15, 0.15],
            [-1.6, 0.15],
        ],
        paint,
    );
    // Grip with the beavertail over the hand and the curved back strap.
    poly(
        &mut p.gun,
        0.41,
        &[
            [-0.05, -0.4],
            [-0.2, -1.15],
            [-0.42, -1.45],
            [-0.8, -2.7],
            [-0.98, -3.15],
            [-2.6, -2.95],
            [-2.32, -2.1],
            [-1.95, -1.25],
            [-1.75, -0.75],
            [-1.9, -0.5],
            [-2.32, -0.36],
            [-2.35, -0.2],
            [-1.6, 0.15],
            [-1.5, -0.4],
        ],
        paint,
    );
    // Grip panel.
    poly(
        &mut p.gun,
        0.45,
        &[[-1.5, -0.85], [-0.62, -0.95], [-1.25, -2.8], [-2.25, -2.65]],
        POLYMER,
    );
    pins(&mut p.gun, 0.42, &[[-0.6, -0.2], [1.4, -0.2]]);
    // The rounded trigger guard and the curved blade.
    poly(
        &mut p.gun,
        0.14,
        &[
            [1.72, -0.4],
            [1.56, -0.65],
            [1.42, -1.18],
            [1.22, -1.31],
            [0.45, -1.33],
            [-0.2, -1.24],
            [-0.45, -1.02],
            [-0.05, -1.03],
            [0.12, -1.15],
            [1.18, -1.16],
            [1.29, -1.02],
            [1.4, -0.62],
            [1.38, -0.4],
        ],
        paint,
    );
    poly(
        &mut p.gun,
        0.09,
        &[
            [0.36, -0.4],
            [0.24, -0.7],
            [0.3, -0.92],
            [0.48, -1.04],
            [0.16, -0.98],
            [-0.02, -0.72],
            [0.05, -0.4],
        ],
        STEEL,
    );
}

/// Magazine in the grip with its floor plate.
fn grip_magazine(p: &mut Parts, extra: f32) {
    poly(
        &mut p.mag,
        0.46,
        &[
            [-1.05, -3.05 - extra],
            [-2.65, -2.8 - extra],
            [-2.7, -3.2 - extra],
            [-1.1, -3.45 - extra],
        ],
        BLUED,
    );
    poly(
        &mut p.mag,
        0.3,
        &[
            [-1.05, -3.1 - extra],
            [-2.4, -2.9 - extra],
            [-1.65, -0.7],
            [-0.55, -0.7],
        ],
        STEEL,
    );
}

/// Serrations and the two rear sights on a slide ending at `top`.
fn slide_details(p: &mut Parts, half: f32, top: f32, front: f32) {
    // Forward serrations, the port, the seam over the frame and its pins.
    p.bolt.marks.extend_from_slice(&[
        Mark::Cuts {
            z: front - 1.2,
            step: 0.24,
            count: 4,
            y: [0.3, top - 0.15],
            lean: 0.12,
        },
        Mark::Recess([1.0, top - 0.42], [2.5, top - 0.02]),
        Mark::Groove([-1.5, 0.22], [front, 0.22]),
        Mark::Screw([0.2, -0.05], 0.13),
        Mark::Screw([1.55, -0.1], 0.1),
        Mark::Groove([0.45, -0.08], [1.05, -0.2]),
        Mark::Stipple([-1.55, -2.5], [-0.75, -0.7]),
    ]);
    for z in [-1.25, -0.95, -0.65, -0.35] {
        poly(
            &mut p.bolt,
            half + 0.05,
            &[
                [z, 0.3],
                [z + 0.12, 0.3],
                [z + 0.28, top - 0.15],
                [z + 0.16, top - 0.15],
            ],
            BLUED,
        );
    }
    // Ejection port.
    p.bolt.profile(
        half * 0.45,
        half * 0.58,
        &[
            [1.1, 0.7],
            [2.4, 0.7],
            [2.4, top + 0.025],
            [1.1, top + 0.025],
        ],
        STEEL,
    );
    // One low rear sight block with its notch.
    slab(&mut p.bolt, 0.34, [-1.36, -0.82], [top, top + 0.12], BLUED);
    for x in [-0.21, 0.21] {
        p.bolt.profile(
            x,
            0.13,
            &[
                [-1.34, top + 0.1],
                [-0.86, top + 0.1],
                [-0.98, top + 0.27],
                [-1.34, top + 0.27],
            ],
            BLUED,
        );
    }
    slab(
        &mut p.bolt,
        0.07,
        [front - 0.65, front - 0.3],
        [top, top + 0.26],
        BLUED,
    );
}

fn barrel(p: &mut Parts, y: f32, [z0, z1]: [f32; 2], radius: f32) {
    p.gun.tube(0.0, y, z0, z1, radius, STEEL);
    p.gun
        .tube(0.0, y, z1 - 0.02, z1 + 0.02, radius * 0.55, BLUED);
}

fn layout(muzzle_z: f32, muzzle_y: f32) -> Layout {
    Layout {
        muzzle: [0.0, muzzle_y, muzzle_z],
        support: [0.0, 0.0],
        well: [0.0, -2.0, -1.4],
        handle: [-1.1, 0.7, 1.4],
    }
}

fn glock(p: &mut Parts) -> Layout {
    frame(p, 4.4, POLYMER);
    slab(&mut p.bolt, 0.47, [-1.55, 4.35], [0.15, 1.12], BLUED);
    slide_details(p, 0.47, 1.12, 4.35);
    // The bare steel of the chamber, on the side the player sees.
    p.bolt.profile(
        -0.48,
        0.02,
        &[[0.7, 0.72], [2.0, 0.72], [2.0, 1.1], [0.7, 1.1]],
        CHROME,
    );
    // The accessory groove under the dust cover.
    slab(&mut p.gun, 0.46, [2.0, 3.6], [-0.3, -0.12], BLUED);
    barrel(p, 0.62, [4.2, 4.55], 0.23);
    grip_magazine(p, 0.0);
    layout(4.55, 0.62)
}

fn usp(p: &mut Parts) -> Layout {
    frame(p, 3.65, POLYMER);
    poly(
        &mut p.bolt,
        0.42,
        &[
            [-1.75, 0.15],
            [3.6, 0.15],
            [3.6, 0.8],
            [3.3, 1.18],
            [-1.6, 1.18],
        ],
        SILVER,
    );
    slide_details(p, 0.42, 1.18, 3.6);
    // Exposed hammer and the long, smooth suppressor.
    p.gun
        .chain(&[[0.0, 0.25, -1.7], [0.0, 0.85, -2.05]], 0.13, 0.09, STEEL);
    p.gun.tube(0.0, 0.62, 3.5, 4.1, 0.22, STEEL);
    p.gun.tube(0.0, 0.62, 4.05, 9.0, 0.48, BLUED);
    p.gun.tube(0.0, 0.62, 8.98, 9.04, 0.2, STEEL);
    grip_magazine(p, 0.0);
    layout(9.0, 0.62)
}

fn p2000(p: &mut Parts) -> Layout {
    frame(p, 4.0, POLYMER);
    slab(&mut p.bolt, 0.45, [-1.45, 3.9], [0.15, 0.82], STEEL);
    p.bolt.tube(0.0, 0.72, -1.4, 3.85, 0.42, STEEL);
    slide_details(p, 0.45, 1.12, 3.9);
    p.gun
        .chain(&[[0.0, 0.25, -1.45], [0.0, 0.68, -1.65]], 0.12, 0.09, BLUED);
    barrel(p, 0.62, [3.8, 4.1], 0.22);
    grip_magazine(p, 0.0);
    layout(4.1, 0.62)
}

fn p250(p: &mut Parts) -> Layout {
    frame(p, 3.9, BLUED);
    poly(
        &mut p.bolt,
        0.47,
        &[
            [-1.5, 0.15],
            [3.2, 0.15],
            [3.8, 0.55],
            [3.8, 0.9],
            [3.4, 1.2],
            [-1.5, 1.2],
        ],
        STEEL,
    );
    slide_details(p, 0.47, 1.2, 3.8);
    // The milled rib on top.
    slab(&mut p.bolt, 0.18, [-0.6, 3.1], [1.18, 1.27], BLUED);
    barrel(p, 0.65, [3.6, 4.0], 0.24);
    grip_magazine(p, 0.0);
    layout(4.0, 0.65)
}

fn five_seven(p: &mut Parts) -> Layout {
    frame(p, 4.8, GUNMETAL);
    poly(
        &mut p.bolt,
        0.4,
        &[
            [-1.55, 0.15],
            [4.9, 0.15],
            [4.9, 0.7],
            [3.6, 1.1],
            [-1.2, 1.28],
            [-1.55, 1.1],
        ],
        BLUED,
    );
    slide_details(p, 0.4, 1.12, 4.3);
    slab(&mut p.gun, 0.44, [2.0, 4.0], [-0.34, -0.14], BLUED);
    barrel(p, 0.45, [4.7, 5.05], 0.17);
    grip_magazine(p, 0.25);
    layout(5.05, 0.45)
}

fn tec9(p: &mut Parts) -> Layout {
    frame(p, 3.6, POLYMER);
    // Tubular receiver, vented barrel jacket and the magazine ahead of the guard.
    p.bolt.tube(0.0, 0.7, -1.5, 3.2, 0.5, BLUED);
    p.bolt
        .limb([-0.45, 0.8, -0.2], [-0.85, 0.8, -0.2], 0.12, 0.15, STEEL);
    slab(&mut p.gun, 0.4, [-1.5, 3.2], [0.0, 0.55], BLUED);
    p.gun.tube(0.0, 0.7, 3.2, 6.0, 0.4, STEEL);
    rings(&mut p.gun, 0.7, [3.45, 5.8], 0.55, 0.44, BLUED);
    barrel(p, 0.7, [6.0, 6.7], 0.2);
    slab(&mut p.gun, 0.36, [1.2, 2.5], [-1.1, 0.15], BLUED);
    slab(&mut p.mag, 0.28, [1.35, 2.35], [-4.4, -0.2], STEEL);
    slab(&mut p.mag, 0.33, [1.3, 2.4], [-4.7, -4.3], BLUED);
    slab(&mut p.bolt, 0.07, [2.6, 2.9], [1.1, 1.45], BLUED);
    slab(&mut p.bolt, 0.2, [-1.3, -0.9], [1.1, 1.4], BLUED);
    Layout {
        muzzle: [0.0, 0.7, 6.7],
        support: [0.0, 0.0],
        well: [0.0, -2.6, 1.8],
        handle: [-1.0, 0.8, -0.2],
    }
}

fn deagle(p: &mut Parts) -> Layout {
    frame(p, 5.4, BLUED);
    slab(&mut p.bolt, 0.52, [-1.65, 3.0], [0.15, 0.85], SILVER);
    poly(
        &mut p.bolt,
        0.34,
        &[[-1.3, 0.85], [3.0, 0.85], [2.6, 1.42], [-1.0, 1.42]],
        SILVER,
    );
    // The fixed triangular barrel with its rail.
    slab(&mut p.gun, 0.5, [3.0, 5.6], [0.15, 0.8], SILVER);
    poly(
        &mut p.gun,
        0.28,
        &[[3.0, 0.8], [5.6, 0.8], [5.3, 1.42], [3.0, 1.42]],
        SILVER,
    );
    slide_details(p, 0.52, 1.42, 3.0);
    slab(&mut p.gun, 0.07, [5.0, 5.4], [1.4, 1.75], BLUED);
    p.gun
        .chain(&[[0.0, 0.3, -1.65], [0.0, 0.75, -1.85]], 0.13, 0.1, SILVER);
    p.gun.tube(0.0, 0.62, 5.58, 5.63, 0.27, BLUED);
    slab(&mut p.gun, 0.02, [-1.0, -0.8], [1.4, 1.5], ORANGE);
    slab(&mut p.gun, 0.03, [1.7, 1.9], [0.7, 0.8], BRASS);
    grip_magazine(p, 0.1);
    layout(5.6, 0.62)
}

/// Builds one of the pistols.
pub fn build(p: &mut Parts, weapon: WeaponId) -> Layout {
    match weapon {
        WeaponId::UspS => usp(p),
        WeaponId::P2000 => p2000(p),
        WeaponId::P250 => p250(p),
        WeaponId::FiveSeven => five_seven(p),
        WeaponId::Tec9 => tec9(p),
        WeaponId::Deagle => deagle(p),
        _ => glock(p),
    }
}
