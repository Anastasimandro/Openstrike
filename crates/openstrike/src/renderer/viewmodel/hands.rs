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

//! The gloved hands and sleeves. Built once and shared by every weapon.

// The lists grow only while the hands are built at load.
#![allow(clippy::disallowed_methods)]

use super::anim::Skeleton;
use super::mesh::{Mesh, Paint, V3};
use super::sdf::{Bone, Shape};

const GLOVE: Paint = Paint {
    rgb: [0.25, 0.175, 0.095],
    kind: 2.0,
};
const HEM: Paint = Paint {
    rgb: [0.33, 0.24, 0.135],
    kind: 2.0,
};
const STRAP: Paint = Paint {
    rgb: [0.16, 0.11, 0.065],
    kind: 3.0,
};
const PAD: Paint = Paint {
    rgb: [0.15, 0.105, 0.06],
    kind: 3.0,
};
const SKIN: Paint = Paint {
    rgb: [0.62, 0.43, 0.31],
    kind: 2.5,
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

/// A fingerless-gloved digit through its four joints: knuckle, two bends and
/// the tip. `r` is the thickness at the knuckle and `cover` how far the glove
/// reaches between the two bends.
fn digit(joints: [V3; 4], r: f32, cover: f32) -> Vec<Bone> {
    let [knuckle, first, second, tip] = joints;
    let mix = |a: V3, b: V3, t: f32| -> V3 { core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    let hem = mix(first, second, cover);
    Vec::from([
        joint_bone(0, [knuckle, first], r, r * 0.9, GLOVE),
        joint_bone(1, [first, hem], r * 0.92, r * 0.86, GLOVE),
        // The stitched hem stands a little proud of the finger.
        joint_bone(
            1,
            [mix(first, second, cover - 0.1), hem],
            r * 0.96,
            r * 0.94,
            HEM,
        ),
        joint_bone(1, [hem, second], r * 0.82, r * 0.83, SKIN),
        joint_bone(2, [second, tip], r * 0.83, r * 0.66, SKIN),
    ])
}

/// The glove cuff with its strap and the bare forearm that leaves the screen.
fn arm(mesh: &mut Mesh, wrist: V3, elbow: V3, shoulder: V3) {
    let along = |t: f32| -> V3 { core::array::from_fn(|i| wrist[i] + (elbow[i] - wrist[i]) * t) };
    mesh.sweep(&[(along(-0.04), 0.62), (along(0.17), 0.66)], GLOVE, 0.015);
    mesh.sweep(&[(along(0.035), 0.69), (along(0.105), 0.7)], STRAP, 0.0);
    mesh.sweep(&[(along(0.165), 0.68), (along(0.19), 0.68)], HEM, 0.0);
    let far = core::array::from_fn(|i| f32::midpoint(elbow[i], shoulder[i]));
    mesh.sweep(
        &[
            (along(0.1), 0.58),
            (along(0.4), 0.7),
            (along(0.75), 0.96),
            (elbow, 1.08),
            (far, 1.2),
            (shoulder, 1.28),
        ],
        SKIN,
        0.0,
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
            bone([1.0, -1.15, -1.55], [1.05, -2.2, -2.05], 0.1, 0.1, PAD),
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
    arm(
        mesh,
        [1.0, -2.5, -3.05],
        [3.4, -5.0, -5.4],
        [7.0, -10.0, -7.5],
    );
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
            bone([-0.95, -0.8, -0.8], [-0.75, -1.05, 0.5], 0.12, 0.1, PAD),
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
    arm(
        mesh,
        [-1.15, -1.32, -1.8],
        [-3.6, -3.5, -4.4],
        [-7.0, -8.0, -7.0],
    );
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
    arm(
        mesh,
        [-1.25, -2.55, -2.65],
        [-3.8, -5.0, -4.8],
        [-7.0, -10.0, -7.0],
    );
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
    arm(
        mesh,
        [0.95, -0.6, -2.9],
        [3.3, -3.5, -5.0],
        [7.0, -9.0, -6.0],
    );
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
        arm(
            mesh,
            [x(2.95), -1.05, -0.65],
            [x(4.3), -3.4, -2.4],
            [x(6.0), -8.0, -4.0],
        );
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
