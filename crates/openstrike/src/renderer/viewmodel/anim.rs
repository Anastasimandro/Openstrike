// Copyright (c) 2026 OpenStrike Project
// anim.rs is part of OpenStrike.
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

//! Finger bones and the poses that move them.
//!
//! A hand is one static mesh whose vertices follow up to two bones. The GPU
//! bends it, so animating the fingers costs sixteen matrices per hand and no
//! vertex work on the CPU.

// Matrix code reads best with one letter.
#![allow(clippy::many_single_char_names, clippy::suboptimal_flops)]

use openstrike_core::math::{cos_deg, sin_deg};

use super::mesh::{cross, unit, V3};

/// Digits of one hand, and joints that bend in each.
pub const DIGITS: usize = 5;
/// The root plus three bones per digit.
pub const BONES: usize = 1 + DIGITS * 3;
/// How much of a digit's curl each joint takes, from the knuckle out.
const SHARE: [f32; 3] = [0.42, 0.4, 0.18];

/// Extra curl of each digit in degrees; negative opens it.
pub type Pose = [f32; DIGITS];
/// One matrix per bone, column major.
pub type Bones = [[f32; 16]; BONES];

/// The matrix that leaves everything where it is.
pub const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// Where the joints of each digit sit, `(knuckle, first, second, tip)`, in the
/// mesh's own GL space.
#[derive(Clone, Copy, Debug, Default)]
pub struct Skeleton {
    /// Joints per digit; unused digits stay at zero.
    pub joints: [[V3; 4]; DIGITS],
}

/// `a * b`, both column major.
fn product(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    core::array::from_fn(|i| {
        let (column, row) = (i / 4, i % 4);
        (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum()
    })
}

/// A turn of `degrees` about the unit `axis` through `pivot`.
fn turn(pivot: V3, axis: V3, degrees: f32) -> [f32; 16] {
    let (s, c) = (sin_deg(degrees), cos_deg(degrees));
    let [x, y, z] = axis;
    let t = 1.0 - c;
    let mut m = [
        t * x * x + c,
        t * x * y + s * z,
        t * x * z - s * y,
        0.0,
        t * x * y - s * z,
        t * y * y + c,
        t * y * z + s * x,
        0.0,
        t * x * z + s * y,
        t * y * z - s * x,
        t * z * z + c,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    for row in 0..3 {
        m[12 + row] =
            pivot[row] - (m[row] * pivot[0] + m[4 + row] * pivot[1] + m[8 + row] * pivot[2]);
    }
    m
}

impl Skeleton {
    /// The bone matrices of `pose`.
    #[must_use]
    pub fn bones(&self, pose: &Pose) -> Bones {
        let mut out = [IDENTITY; BONES];
        for (digit, (joints, &curl)) in self.joints.iter().zip(pose).enumerate() {
            let [knuckle, first, second, _] = *joints;
            let v = |a: V3, b: V3| -> V3 { core::array::from_fn(|i| b[i] - a[i]) };
            // The plane the digit already curls in.
            let axis = unit(cross(v(knuckle, first), v(first, second)));
            let mut chain = IDENTITY;
            for (segment, pivot) in [knuckle, first, second].into_iter().enumerate() {
                chain = product(&chain, &turn(pivot, axis, curl * SHARE[segment]));
                out[1 + digit * 3 + segment] = chain;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(m: &[f32; 16], p: V3) -> V3 {
        core::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
    }

    #[test]
    fn curling_brings_the_tip_round_and_keeps_the_knuckle() {
        let mut skeleton = Skeleton::default();
        skeleton.joints[0] = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.8, 0.4, 0.0],
            [2.2, 1.0, 0.0],
        ];
        let still = skeleton.bones(&[0.0; DIGITS]);
        assert!(still
            .iter()
            .all(|m| m.iter().zip(IDENTITY).all(|(a, b)| (a - b).abs() < 1e-4)));
        let curled = skeleton.bones(&[60.0, 0.0, 0.0, 0.0, 0.0]);
        let tip = apply(&curled[3], skeleton.joints[0][3]);
        assert!(tip[0] < 1.8 && tip[1] > 1.0, "{tip:?}");
        let knuckle = apply(&curled[1], [0.0; 3]);
        assert!(knuckle.iter().all(|v| v.abs() < 1e-4));
    }
}
