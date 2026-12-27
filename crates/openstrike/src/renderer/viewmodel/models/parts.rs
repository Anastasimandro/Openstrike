// Copyright (c) 2026 OpenStrike Project
// parts.rs is part of OpenStrike.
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

//! Pieces the weapon models are assembled from. Outlines are `[z, y]`: ahead
//! and up.

use crate::renderer::viewmodel::mesh::{Mesh, Paint};
use crate::renderer::viewmodel::paintmap::Mark;

use super::{BLUED, LENS, STEEL};

/// A rectangular block from `z0` to `z1` and `y0` to `y1`.
pub fn slab(m: &mut Mesh, half: f32, [z0, z1]: [f32; 2], [y0, y1]: [f32; 2], paint: Paint) {
    m.profile(0.0, half, &[[z0, y0], [z1, y0], [z1, y1], [z0, y1]], paint);
}

/// Any outline, centred.
pub fn poly(m: &mut Mesh, half: f32, outline: &[[f32; 2]], paint: Paint) {
    m.profile(0.0, half, outline, paint);
}

/// The pistol grip of the long guns, where the trigger hand sits.
pub fn pistol_grip(m: &mut Mesh, paint: Paint) {
    m.marks
        .extend_from_slice(&[Mark::Stipple([-1.95, -2.6], [-1.2, -0.9])]);
    poly(
        m,
        0.37,
        &[
            [-1.7, -0.45],
            [-0.35, -0.45],
            [-0.9, -1.6],
            [-1.35, -3.1],
            [-2.55, -2.85],
            [-2.1, -1.5],
        ],
        paint,
    );
}

/// Trigger and its guard.
pub fn trigger(m: &mut Mesh) {
    m.chain(
        &[[0.0, -0.4, 1.1], [0.0, -1.35, 0.8], [0.0, -1.35, -0.5]],
        0.09,
        0.09,
        BLUED,
    );
    m.chain(&[[0.0, -0.4, 0.15], [0.0, -1.0, 0.0]], 0.09, 0.06, STEEL);
}

/// Teeth of an accessory rail along the top, from `z0` to `z1`.
pub fn rail(m: &mut Mesh, [z0, z1]: [f32; 2], y: f32, half: f32) {
    slab(m, half * 0.8, [z0, z1], [y, y + 0.12], BLUED);
    for z in steps(z0 + 0.1, z1 - 0.25, 0.55) {
        slab(m, half, [z, z + 0.25], [y + 0.1, y + 0.27], BLUED);
    }
}

/// `from`, `from + step` and so on while not past `to`.
fn steps(from: f32, to: f32, step: f32) -> impl Iterator<Item = f32> {
    (0_u16..)
        .map(move |i| from + f32::from(i) * step)
        .take_while(move |&v| v <= to)
}

/// Round bands every `step` along the barrel.
pub fn rings(m: &mut Mesh, y: f32, [z0, z1]: [f32; 2], step: f32, radius: f32, paint: Paint) {
    for z in steps(z0, z1 - 0.01, step) {
        m.tube(0.0, y, z, z + step * 0.4, radius, paint);
    }
}

/// A scope from `z0` (eye) to `z1` with its mounts down to `foot`.
pub fn scope(m: &mut Mesh, [z0, z1]: [f32; 2], y: f32, radius: f32, foot: f32) {
    let length = z1 - z0;
    for z in [z0 + length * 0.28, z0 + length * 0.66] {
        slab(m, 0.18, [z, z + 0.45], [foot, y], STEEL);
    }
    m.tube(
        0.0,
        y,
        z0 + length * 0.16,
        z0 + length * 0.78,
        radius,
        BLUED,
    );
    m.tube(0.0, y, z0, z0 + length * 0.16, radius * 1.38, BLUED);
    m.tube(0.0, y, z0 - 0.06, z0, radius * 1.1, LENS);
    m.limb(
        [0.0, y, z0 + length * 0.78],
        [0.0, y, z0 + length * 0.9],
        radius,
        radius * 1.55,
        BLUED,
    );
    m.tube(0.0, y, z0 + length * 0.9, z1, radius * 1.6, BLUED);
    let turret = z0 + length * 0.47;
    m.limb(
        [0.0, y + radius * 0.7, turret],
        [0.0, y + radius * 2.0, turret],
        radius * 0.62,
        radius * 0.62,
        STEEL,
    );
    m.limb(
        [radius * 0.7, y, turret],
        [radius * 1.9, y, turret],
        radius * 0.58,
        radius * 0.58,
        STEEL,
    );
}

/// A front sight post between two protective ears.
pub fn front_sight(m: &mut Mesh, z: f32, [y0, y1]: [f32; 2]) {
    slab(m, 0.2, [z, z + 0.55], [y0, y0 + 0.3], BLUED);
    slab(m, 0.05, [z + 0.18, z + 0.34], [y0 + 0.2, y1], BLUED);
    for x in [-0.2, 0.2] {
        m.chain(
            &[
                [x, y0 + 0.2, z + 0.25],
                [x * 1.15, y1 - 0.12, z + 0.25],
                [x * 0.7, y1 + 0.08, z + 0.25],
            ],
            0.055,
            0.05,
            BLUED,
        );
    }
}

/// A stock of two struts and a butt plate, from `z0` back to `z1`.
pub fn wire_stock(m: &mut Mesh, [z0, z1]: [f32; 2], [top, bottom]: [f32; 2], paint: Paint) {
    m.chain(&[[0.0, top, z0], [0.0, top - 0.1, z1]], 0.17, 0.17, STEEL);
    m.chain(
        &[[0.0, bottom + 0.9, z0], [0.0, bottom + 0.25, z1]],
        0.14,
        0.14,
        STEEL,
    );
    slab(
        m,
        0.24,
        [z1 - 0.2, z1 + 0.05],
        [bottom + 0.45, top + 0.1],
        paint,
    );
}

/// Screw heads and pins on the left side of a receiver of half width `half`.
pub fn pins(m: &mut Mesh, half: f32, points: &[[f32; 2]]) {
    for &[z, y] in points {
        m.marks.extend_from_slice(&[Mark::Screw([z, y], 0.17)]);
        m.limb([-half - 0.06, y, z], [-half + 0.02, y, z], 0.1, 0.11, STEEL);
    }
}
