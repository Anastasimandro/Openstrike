// Copyright (c) 2026 OpenStrike Project
// hands.rs is part of OpenStrike.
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

//! The gloved hands and the bare forearms under them. Built once and shared
//! by every weapon.
//!
//! The reference games show their viewmodels with fingerless gloves: leather
//! from the knuckles over the wrist and up the forearm to a turned cuff, bare
//! skin above it, and bare fingers on the grip.

// The lists grow only while the hands are built at load.
#![allow(clippy::disallowed_methods)]

use super::anim::Skeleton;
use super::mesh::{Mesh, Paint, V3};
use super::sdf::{Bone, Shape};

/// Bare skin: the reference games hold their viewmodels with bare hands and
/// bare forearms, and the shader gives this kind a warm shadow (`kind` `2.5`).
/// Matched to their rendered arm, `R251 G208 B156`, which is lighter and
/// far less saturated than a naive skin tone.
const SKIN: Paint = Paint {
    rgb: [0.72, 0.63, 0.46],
    kind: 2.5,
};
/// The shade across the knuckles and the creases between the phalanges.
const KNUCKLE: Paint = Paint {
    rgb: [0.63, 0.54, 0.39],
    kind: 2.5,
};
/// The black leather of the fingerless glove, from the knuckles down over
/// the wrist and the lower forearm. The reference games' hands are gloved
/// and their forearms bare, which reads far better than a bare hand. Light
/// enough that the creases and the form survive the near-black.
const GLOVE: Paint = Paint {
    rgb: [0.078, 0.078, 0.085],
    kind: 1.0,
};
/// The knuckles, seams and straps of that glove, standing proud of it.
const GLOVE_SEAM: Paint = Paint {
    rgb: [0.135, 0.135, 0.148],
    kind: 1.0,
};
/// The turned edge where the glove ends on the forearm.
const CUFF: Paint = Paint {
    rgb: [0.145, 0.145, 0.158],
    kind: 1.0,
};

/// Which hand mesh a model wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    /// Right hand on a pistol grip.
    Grip,
    /// Left hand under a handguard centred on the origin.
    Support,
    /// Left hand cupping the pistol hand.
    Cup,
    /// Fist round the knife handle.
    Knife,
    /// Both hands on the bomb.
    Bomb,
}

impl Hand {
    /// Every hand, in the order of [`Hand::index`].
    pub const ALL: [Self; 5] = [
        Self::Grip,
        Self::Support,
        Self::Cup,
        Self::Knife,
        Self::Bomb,
    ];

    /// Position in [`Hand::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Wrist, elbow and shoulder of each arm.
const GRIP_ARM: [V3; 3] = [[1.0, -2.5, -3.05], [3.4, -5.0, -5.4], [7.0, -10.0, -7.5]];
const SUPPORT_ARM: [V3; 3] = [
    [-1.15, -1.32, -1.8],
    [-2.7, -4.2, -4.3],
    [-4.8, -10.0, -6.8],
];
const CUP_ARM: [V3; 3] = [
    [-1.25, -2.55, -2.65],
    [-3.8, -5.0, -4.8],
    [-7.0, -10.0, -7.0],
];
const KNIFE_ARM: [V3; 3] = [[0.95, -0.6, -2.9], [3.3, -3.5, -5.0], [7.0, -7.0, -10.0]];
/// The right arm of the two that hold the bomb; the left one mirrors it.
const BOMB_ARM: [V3; 3] = [[2.95, -1.05, -0.65], [4.3, -3.4, -2.4], [6.0, -8.0, -4.0]];

/// Past the shoulder, so that no lens reaches the cut end of an arm.
fn beyond(elbow: V3, shoulder: V3) -> V3 {
    core::array::from_fn(|i| shoulder[i] + (shoulder[i] - elbow[i]) * 1.4)
}

/// Where the arm meshes of `hand` end, and how thick they are there.
#[must_use]
pub fn arm_ends(hand: Hand) -> ([V3; 2], f32) {
    let end = |[_, elbow, shoulder]: [V3; 3]| beyond(elbow, shoulder);
    let both = |arm| [end(arm); 2];
    let ends = match hand {
        Hand::Grip => both(GRIP_ARM),
        Hand::Support => both(SUPPORT_ARM),
        Hand::Cup => both(CUP_ARM),
        Hand::Knife => both(KNIFE_ARM),
        Hand::Bomb => {
            let [x, y, z] = end(BOMB_ARM);
            [[x, y, z], [-x, y, z]]
        }
    };
    (ends, END_RADIUS)
}

const END_RADIUS: f32 = 1.3;

fn bone(a: V3, b: V3, ra: f32, rb: f32, paint: Paint) -> Bone {
    joint_bone(0, [a, b], ra, rb, paint)
}

fn joint_bone(joint: usize, [a, b]: [V3; 2], ra: f32, rb: f32, paint: Paint) -> Bone {
    Bone {
        a,
        b,
        ra,
        rb,
        paint,
        joint,
    }
}

/// A bare digit through its four joints: knuckle, two bends and the tip.
/// `r` is the thickness at the knuckle and `swell` how far the thicker
/// proximal phalanx reaches before the finger narrows.
///
/// Every joint's first bone starts exactly on its pivot, because that is the
/// point [`Shape::skeleton`] reads back to hinge the finger.
fn digit(joints: [V3; 4], r: f32, swell: f32) -> Vec<Bone> {
    let [knuckle, first, second, tip] = joints;
    let mix = |a: V3, b: V3, t: f32| -> V3 { core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    // Both landmarks stay between `first` and `second`, in that order.
    let swell = swell.clamp(0.35, 0.85);
    let pip = mix(first, second, swell * 0.5);
    let narrows = mix(first, second, swell);
    let middle = mix(knuckle, first, 0.62);
    Vec::from([
        // The proximal phalanx, swelled at the knuckle it hinges on.
        joint_bone(0, [knuckle, middle], r, r * 1.1, SKIN),
        joint_bone(0, [middle, first], r * 1.1, r * 0.92, SKIN),
        // The proximal interphalangeal joint stands proud and creased.
        joint_bone(1, [first, pip], r * 1.04, r * 0.98, KNUCKLE),
        joint_bone(1, [pip, narrows], r * 0.98, r * 0.88, SKIN),
        joint_bone(1, [narrows, second], r * 0.88, r * 0.86, SKIN),
        // The distal phalanx tapers to the pad of the fingertip.
        joint_bone(2, [second, tip], r * 0.86, r * 0.68, SKIN),
    ])
}

/// The glove over the wrist, its turned cuff, and the bare forearm above.
///
/// The profile follows the arm rather than tapering as a cone: pinched where
/// the hand ends, swelling to a cuff across the forearm, then the bare arm
/// with its belly under the cuff and a pinch at the elbow.
fn arm(mesh: &mut Mesh, wrist: V3, elbow: V3, shoulder: V3) {
    let along = |t: f32| -> V3 { core::array::from_fn(|i| wrist[i] + (elbow[i] - wrist[i]) * t) };
    // The gauntlet: narrow over the wrist, widening to its cuff, creased
    // like leather rather than swept as a pipe.
    mesh.sweep(
        &[
            (along(-0.16), 0.56),
            (along(0.06), 0.70),
            (along(0.28), 0.86),
            (along(0.44), 0.93),
        ],
        GLOVE,
        0.085,
    );
    // A strap across the wrist, standing proud of the leather under it, so
    // the glove reads as something made rather than painted on.
    mesh.sweep(
        &[(along(0.10), 0.745), (along(0.17), 0.795)],
        GLOVE_SEAM,
        0.02,
    );
    // Its turned cuff, standing proud of the bare skin it ends.
    mesh.sweep(&[(along(0.41), 0.97), (along(0.52), 0.98)], CUFF, 0.02);
    let far = core::array::from_fn(|i| f32::midpoint(elbow[i], shoulder[i]));
    // Bare forearm: the swell under the cuff, a pinch at the elbow, then the
    // upper arm and off the edge of the screen.
    mesh.sweep(
        &[
            (along(0.49), 0.92),
            (along(0.72), 1.06),
            (elbow, 1.02),
            (far, 1.16),
            (shoulder, 1.28),
            (beyond(elbow, shoulder), END_RADIUS),
        ],
        SKIN,
        0.014,
    );
}

/// The right hand on the pistol grip.
fn grip(mesh: &mut Mesh) -> Skeleton {
    // The front strap slants back as it goes down.
    let front = |y: f32| -0.35 + (y + 0.45) * 0.38;
    let mut shape = Shape {
        palm: Vec::from([
            bone(
                [0.62, -1.05, -1.55],
                [0.62, -2.35, -2.15],
                0.42,
                0.45,
                GLOVE,
            ),
            bone([0.3, -0.95, -2.05], [0.45, -2.3, -2.65], 0.46, 0.5, GLOVE),
            bone([0.6, -1.3, -2.1], [1.0, -2.45, -3.0], 0.55, 0.62, GLOVE),
            // The knuckles under the leather on the back of the hand.
            bone(
                [1.0, -1.15, -1.55],
                [1.05, -2.2, -2.05],
                0.14,
                0.14,
                GLOVE_SEAM,
            ),
        ]),
        ..Shape::default()
    };
    for (y, r) in [(-1.35, 0.29), (-1.92, 0.28), (-2.47, 0.25)] {
        let z = front(y);
        shape.digits.push(digit(
            [
                [0.72, y, z - 0.55],
                [0.45, y - 0.08, z + 0.27],
                [-0.36, y - 0.14, z + 0.2],
                [-0.46, y - 0.2, z - 0.2],
            ],
            r,
            1.0,
        ));
    }
    // Trigger finger and thumb.
    shape.digits.push(digit(
        [
            [0.68, -0.82, -1.2],
            [0.66, -0.68, -0.25],
            [0.42, -0.78, 0.3],
            [0.02, -0.88, 0.25],
        ],
        0.29,
        0.45,
    ));
    shape.digits.push(digit(
        [
            [0.15, -0.95, -2.3],
            [-0.45, -0.62, -1.75],
            [-0.66, -0.58, -0.95],
            [-0.62, -0.5, -0.2],
        ],
        0.37,
        0.45,
    ));
    shape.mesh_into(mesh);
    let skeleton = shape.skeleton();
    let [wrist, elbow, shoulder] = GRIP_ARM;
    arm(mesh, wrist, elbow, shoulder);
    skeleton
}

/// The left hand under a handguard centred on the origin.
fn support(mesh: &mut Mesh) -> Skeleton {
    let mut shape = Shape {
        palm: Vec::from([
            bone([-0.55, -0.9, -0.55], [-0.35, -1.0, 0.95], 0.34, 0.3, GLOVE),
            bone(
                [-0.75, -0.75, -0.95],
                [-0.45, -0.98, 0.1],
                0.46,
                0.38,
                GLOVE,
            ),
            bone([-0.75, -0.95, -1.0], [-1.2, -1.35, -1.9], 0.56, 0.6, GLOVE),
            // The knuckles under the leather on the back of the hand.
            bone(
                [-0.95, -0.8, -0.8],
                [-0.75, -1.05, 0.5],
                0.15,
                0.13,
                GLOVE_SEAM,
            ),
        ]),
        ..Shape::default()
    };
    for (z, r) in [(-0.55, 0.3), (0.02, 0.3), (0.58, 0.28), (1.1, 0.24)] {
        shape.digits.push(digit(
            [
                [-0.3, -0.95, z],
                [0.55, -0.72, z + 0.04],
                [0.8, 0.05, z + 0.08],
                [0.58, 0.6, z + 0.1],
            ],
            r,
            0.45,
        ));
    }
    shape.digits.push(digit(
        [
            [-0.8, -0.75, -0.9],
            [-0.88, -0.2, -0.3],
            [-0.78, 0.14, 0.45],
            [-0.64, 0.3, 1.05],
        ],
        0.36,
        0.45,
    ));
    shape.mesh_into(mesh);
    let skeleton = shape.skeleton();
    let [wrist, elbow, shoulder] = SUPPORT_ARM;
    arm(mesh, wrist, elbow, shoulder);
    skeleton
}

/// The left hand wrapped round the fingers of the pistol hand.
fn cup(mesh: &mut Mesh) -> Skeleton {
    let front = |y: f32| -0.35 + (y + 0.45) * 0.38;
    let mut shape = Shape {
        palm: Vec::from([
            bone([-0.82, -1.55, -1.5], [-0.75, -2.65, -2.0], 0.4, 0.42, GLOVE),
            bone([-0.8, -1.4, -1.9], [-1.25, -2.5, -2.6], 0.5, 0.58, GLOVE),
        ]),
        ..Shape::default()
    };
    for (y, r) in [(-1.72, 0.29), (-2.27, 0.28), (-2.78, 0.24)] {
        let z = front(y);
        shape.digits.push(digit(
            [
                [-0.85, y, z - 0.45],
                [-0.5, y - 0.06, z + 0.6],
                [0.42, y - 0.06, z + 0.68],
                [0.85, y - 0.08, z + 0.15],
            ],
            r,
            0.45,
        ));
    }
    shape.digits.push(digit(
        [
            [-0.85, -1.3, -2.0],
            [-0.86, -1.02, -1.35],
            [-0.8, -0.95, -0.6],
            [-0.68, -0.92, 0.05],
        ],
        0.32,
        0.45,
    ));
    shape.mesh_into(mesh);
    let skeleton = shape.skeleton();
    let [wrist, elbow, shoulder] = CUP_ARM;
    arm(mesh, wrist, elbow, shoulder);
    skeleton
}

/// The fist round a knife handle that runs along the barrel axis.
fn fist(mesh: &mut Mesh) -> Skeleton {
    let mut shape = Shape {
        palm: Vec::from([
            bone([0.72, 0.2, -1.95], [0.72, 0.2, -0.45], 0.4, 0.38, GLOVE),
            bone([0.6, 0.1, -2.05], [0.95, -0.55, -2.85], 0.5, 0.58, GLOVE),
        ]),
        ..Shape::default()
    };
    for (z, r) in [(-2.0, 0.27), (-1.47, 0.29), (-0.92, 0.29), (-0.37, 0.28)] {
        shape.digits.push(digit(
            [
                [0.75, 0.3, z],
                [0.4, -0.55, z],
                [-0.45, -0.42, z],
                [-0.58, 0.32, z],
            ],
            r,
            0.45,
        ));
    }
    shape.digits.push(digit(
        [
            [0.55, 0.5, -1.9],
            [0.25, 0.74, -1.35],
            [-0.1, 0.72, -0.8],
            [-0.28, 0.6, -0.15],
        ],
        0.33,
        0.45,
    ));
    shape.mesh_into(mesh);
    let skeleton = shape.skeleton();
    let [wrist, elbow, shoulder] = KNIFE_ARM;
    arm(mesh, wrist, elbow, shoulder);
    skeleton
}

/// Both hands on the sides of the bomb.
fn bomb(mesh: &mut Mesh) {
    for side in [-1.0_f32, 1.0] {
        let x = |v: f32| side * v;
        let mut shape = Shape {
            palm: Vec::from([
                bone(
                    [x(2.65), -0.35, 0.1],
                    [x(2.65), -0.45, 1.5],
                    0.44,
                    0.38,
                    GLOVE,
                ),
                bone(
                    [x(2.65), -0.45, 0.1],
                    [x(2.9), -1.0, -0.6],
                    0.5,
                    0.58,
                    GLOVE,
                ),
            ]),
            ..Shape::default()
        };
        for (z, r) in [(0.15, 0.29), (0.7, 0.29), (1.23, 0.27), (1.72, 0.23)] {
            shape.digits.push(digit(
                [
                    [x(2.75), -0.45, z],
                    [x(2.5), -1.05, z + 0.05],
                    [x(1.8), -1.15, z + 0.1],
                    [x(1.1), -1.1, z + 0.12],
                ],
                r,
                0.45,
            ));
        }
        shape.digits.push(digit(
            [
                [x(2.7), 0.0, 0.0],
                [x(2.45), 0.6, 0.35],
                [x(1.85), 0.75, 0.75],
                [x(1.3), 0.72, 1.05],
            ],
            0.34,
            0.45,
        ));
        shape.mesh_into(mesh);
        let [wrist, elbow, shoulder] = BOMB_ARM.map(|[a, y, z]| [x(a), y, z]);
        arm(mesh, wrist, elbow, shoulder);
    }
}

/// Builds one hand with its arm, and the joints of its digits.
#[must_use]
pub fn build(hand: Hand) -> (Mesh, Skeleton) {
    let mut mesh = Mesh::default();
    let skeleton = match hand {
        Hand::Grip => grip(&mut mesh),
        Hand::Support => support(&mut mesh),
        Hand::Cup => cup(&mut mesh),
        Hand::Knife => fist(&mut mesh),
        Hand::Bomb => {
            bomb(&mut mesh);
            Skeleton::default()
        }
    };
    (mesh, skeleton)
}
