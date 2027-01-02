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
//! Each hand is one smoothed cage ([`handcage`](super::handcage)) laid over the joints its
//! pose gives the digits; its look is painted by [`super::handpaint`].

// The lists grow only while the hands are built at load.
#![allow(clippy::disallowed_methods, clippy::suboptimal_flops)]

use super::anim::{Skeleton, DIGITS};
use super::handcage::{self, Digit, Spec, Station, Tag, ATLAS, WEIGHTS_AT};
use super::handdims;
use super::mesh::{Mesh, Paint, V3};

/// Material of the leather and of bare skin, for the light on it.
const LEATHER: f32 = 2.0;
const FLESH: f32 = 2.5;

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

/// A finger or a thumb.
const fn digit(joints: [V3; 4], radius: f32, back: V3) -> Digit {
    Digit {
        joints,
        radius,
        back,
        nail: None,
        dims: &[],
    }
}

/// Wrist, elbow and shoulder of each arm.
const GRIP_ARM: [V3; 3] = [
    [1.000, -2.500, -3.050],
    [3.715, -4.834, -6.020],
    [7.000, -10.000, -7.500],
];
const SUPPORT_ARM: [V3; 3] = [
    [-1.150, -1.320, -1.800],
    [-3.148, -4.423, -4.640],
    [-7.000, -9.800, -6.800],
];
const CUP_ARM: [V3; 3] = [
    [-1.25, -2.55, -2.65],
    [-3.8, -5.0, -4.8],
    [-7.0, -10.0, -7.0],
];
const KNIFE_ARM: [V3; 3] = [[0.95, -0.6, -2.9], [3.3, -3.5, -5.0], [7.0, -7.0, -10.0]];
/// The right arm of the two that hold the bomb; the left one mirrors it.
const BOMB_ARM: [V3; 3] = [[2.95, -1.05, -0.65], [4.3, -3.4, -2.4], [6.0, -8.0, -4.0]];

/// Where the arm meshes of `hand` end, and how thick they are there.
#[must_use]
pub fn arm_ends(hand: Hand) -> ([V3; 2], f32) {
    let end = |[_, elbow, shoulder]: [V3; 3]| handcage::beyond(elbow, shoulder);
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
    (ends, handcage::END_RADIUS)
}

/// The left hand under a handguard: the fingers side by side up its right
/// side and the thumb forward along the left one.
/// `spec` with each digit given its measured cross sections.
fn sized(mut spec: Spec, dims: &[&'static [Station]; 5]) -> Spec {
    for (finger, &own) in spec.fingers.iter_mut().zip(dims) {
        finger.dims = own;
    }
    spec.thumb.dims = dims[4];
    spec
}

/// The finger bones of the traced hands, knuckle to tip.
const FINGER_BONES: [[f32; 3]; 4] = [
    [1.12, 0.65, 0.58],
    [1.17, 0.71, 0.61],
    [1.20, 0.68, 0.60],
    [0.82, 0.56, 0.46],
];
/// Half thickness at the knuckle of the traced fingers, then the thumb.
const GIRTHS: [f32; 5] = [0.30, 0.295, 0.33, 0.27, 0.50];

/// A pose fitted to its own weapon, given the measured hand: the same sections
/// and finger bones. The knuckles, the bends and the thumb's joints stay.
fn shaped(mut spec: Spec, dims: &[&'static [Station]; 5]) -> Spec {
    spec = sized(spec, dims);
    for (i, finger) in spec.fingers.iter_mut().enumerate() {
        let old = finger.joints;
        for bone in 0..3 {
            let along: V3 = core::array::from_fn(|a| old[bone + 1][a] - old[bone][a]);
            let length = openstrike_core::math::sqrt(along.iter().map(|v| v * v).sum());
            let scale = FINGER_BONES[i][bone] / length.max(0.05);
            finger.joints[bone + 1] =
                core::array::from_fn(|a| finger.joints[bone][a] + along[a] * scale);
        }
        finger.radius = GIRTHS[i];
    }
    spec.thumb.radius = GIRTHS[4];
    spec
}

fn support() -> Spec {
    sized(
        Spec {
            wrist: [[-1.482, -0.539, -0.546], [-1.386, -2.167, -2.124]],
            heel: [-0.681, -1.254, -1.528],
            fingers: [
                digit(
                    [
                        [0.027, -0.947, 0.428],
                        [0.679, -0.005, 0.331],
                        [0.711, 0.524, -0.020],
                        [0.635, 0.860, -0.483],
                    ],
                    0.310,
                    [0.208, -0.978, 0.000],
                ),
                digit(
                    [
                        [0.520, -1.479, 0.231],
                        [0.899, -0.323, -0.179],
                        [0.873, 0.305, -0.572],
                        [0.700, 0.635, -1.048],
                    ],
                    0.301,
                    [0.242, -0.970, 0.000],
                ),
                digit(
                    [
                        [0.705, -1.663, -0.337],
                        [1.202, -0.626, -0.588],
                        [0.987, -0.061, -1.069],
                        [0.773, 0.230, -1.497],
                    ],
                    0.317,
                    [0.276, -0.961, 0.000],
                ),
                digit(
                    [
                        [0.942, -1.817, -1.096],
                        [1.279, -1.001, -0.998],
                        [1.039, -0.566, -1.346],
                        [0.790, -0.463, -1.637],
                    ],
                    0.255,
                    [0.309, -0.951, 0.000],
                ),
            ],
            chains: [0, 1, 2, 3],
            thumb: digit(
                [
                    [-1.328, -1.887, -0.589],
                    [-1.265, -0.075, -0.113],
                    [-0.660, 0.674, 1.313],
                    [-0.580, 0.897, 1.727],
                ],
                0.484,
                [-0.946, -0.051, 0.321],
            ),
            arm: SUPPORT_ARM,
            moving: true,
            palm: handdims::SUPPORT_PALM,
            sculpt: handdims::SUPPORT_SCULPT,
        },
        &handdims::SUPPORT,
    )
}

/// The right hand on the pistol grip, the index finger on the trigger.
fn grip() -> Spec {
    sized(
        Spec {
            wrist: [[-0.569, -1.539, -3.644], [0.339, -3.713, -4.098]],
            heel: [0.187, -2.356, -1.929],
            fingers: [
                digit(
                    [
                        [0.464, -1.421, -0.867],
                        [0.525, -1.224, 0.211],
                        [0.180, -1.167, 0.770],
                        [-0.282, -1.155, 1.127],
                    ],
                    0.289,
                    [1.000, 0.000, 0.000],
                ),
                digit(
                    [
                        [0.448, -2.116, -0.856],
                        [-0.146, -1.967, -0.047],
                        [-0.764, -1.895, -0.337],
                        [-0.650, -1.870, -0.950],
                    ],
                    0.289,
                    [1.000, 0.000, 0.300],
                ),
                digit(
                    [
                        [0.703, -2.457, -1.052],
                        [-0.206, -2.579, -0.200],
                        [-0.688, -2.532, -0.507],
                        [-0.650, -2.448, -1.160],
                    ],
                    0.348,
                    [1.000, 0.000, 0.300],
                ),
                digit(
                    [
                        [0.150, -3.020, -1.069],
                        [-0.171, -3.017, -0.489],
                        [-0.615, -2.919, -0.500],
                        [-0.904, -2.818, -0.934],
                    ],
                    0.280,
                    [1.000, 0.000, 0.300],
                ),
            ],
            chains: [3, 0, 1, 2],
            thumb: digit(
                [
                    [0.194, -1.122, -2.278],
                    [-0.661, -1.109, -1.957],
                    [-0.782, -1.115, -0.285],
                    [-0.833, -1.285, 0.288],
                ],
                0.511,
                [0.102, 0.967, 0.232],
            ),
            arm: GRIP_ARM,
            moving: true,
            palm: handdims::GRIP_PALM,
            sculpt: handdims::GRIP_SCULPT,
        },
        &handdims::GRIP,
    )
}

/// The left hand wrapped round the fingers of the pistol hand.
fn cup() -> Spec {
    let front = |y: f32| -0.35 + (y + 0.45) * 0.38;
    let fingers = [(-1.17, 0.34), (-1.72, 0.35), (-2.27, 0.34), (-2.78, 0.29)].map(|(y, r)| {
        let z = front(y);
        digit(
            [
                [-0.85, y, z - 0.45],
                [-0.52, y - 0.06, z + 0.6],
                [0.42, y - 0.06, z + 0.68],
                [0.85, y - 0.08, z + 0.15],
            ],
            r,
            [-1.0, 0.0, 0.3],
        )
    });
    shaped(
        Spec {
            wrist: [[-1.30, -1.70, -2.55], [-1.30, -3.10, -2.90]],
            heel: [-1.04, -2.15, -1.9],
            fingers,
            chains: [0, 1, 2, 3],
            thumb: digit(
                [
                    [-0.95, -1.3, -2.0],
                    [-0.90, -1.02, -1.35],
                    [-0.82, -0.95, -0.6],
                    [-0.70, -0.92, 0.05],
                ],
                0.56,
                [-1.0, 0.2, 0.0],
            ),
            arm: CUP_ARM,
            moving: true,
            palm: handdims::CUP_PALM,
            sculpt: &[],
        },
        &handdims::LEFT_SHAPE,
    )
}

/// The fist round a knife handle that runs along the barrel axis.
fn fist() -> Spec {
    // Each comes down from the knuckle, crosses under the handle and climbs
    // back towards the eye, so that its length shows. No two are the same
    // length or thickness, and the tips draw together.
    let [little, ring, middle, index] = [
        (-1.90, 0.29, [-0.74, -0.40], [-0.64, 0.10, -0.30]),
        (-1.42, 0.34, [-0.86, -0.42], [-0.77, 0.21, -0.45]),
        (-0.87, 0.365, [-0.96, -0.36], [-0.80, 0.33, -0.52]),
        (-0.30, 0.335, [-0.85, -0.28], [-0.66, 0.31, -0.40]),
    ]
    .map(|(z, r, [bend_x, bend_y], [tip_x, tip_y, lean])| {
        let joints = [
            [0.75, 0.30, z + 0.15],
            [0.35, -0.58, z + 0.22],
            [bend_x, bend_y, z + 0.05],
            [tip_x, tip_y, z + lean],
        ];
        Digit {
            nail: Some([-0.75, 0.15, -0.65]),
            ..digit(joints, r, [1.0, -0.3, 0.0])
        }
    });
    shaped(
        Spec {
            // The handle crosses the palm aslant, so the wrist slopes with it.
            wrist: [[0.95, 0.10, -1.85], [1.15, -0.95, -2.85]],
            heel: [1.08, -0.25, -1.45],
            fingers: [index, middle, ring, little],
            chains: [3, 2, 1, 0],
            // Over the top of the handle, under the guard, to press on it.
            thumb: Digit {
                nail: Some([-0.2, 1.0, -0.5]),
                ..digit(
                    [
                        [0.72, 0.38, -1.75],
                        [0.52, 0.84, -1.00],
                        [-0.08, 0.92, -0.52],
                        [-0.66, 0.64, -0.44],
                    ],
                    0.56,
                    [0.0, 1.0, 0.0],
                )
            },
            arm: KNIFE_ARM,
            moving: true,
            palm: handdims::GRIP_PALM,
            sculpt: &[],
        },
        &handdims::RIGHT_SHAPE,
    )
}

/// One of the two hands on the sides of the bomb.
fn bomb(side: f32) -> Spec {
    let at = |[x, y, z]: V3| [side * x, y, z];
    let fingers = [(0.15, 0.34), (0.7, 0.34), (1.23, 0.32), (1.72, 0.27)].map(|(z, r)| {
        digit(
            [
                at([2.75, -0.45, z]),
                at([2.5, -1.05, z + 0.05]),
                at([1.8, -1.15, z + 0.1]),
                at([1.1, -1.1, z + 0.12]),
            ],
            r,
            at([0.9, -0.4, 0.0]),
        )
    });
    let dims = if side > 0.0 {
        &handdims::RIGHT_SHAPE
    } else {
        &handdims::LEFT_SHAPE
    };
    shaped(
        Spec {
            wrist: [at([2.80, -0.45, -0.55]), at([3.20, -1.45, -0.95])],
            heel: at([2.85, -0.55, 0.4]),
            fingers,
            chains: [0, 1, 2, 3],
            thumb: digit(
                [
                    [2.7, 0.0, 0.0],
                    [2.45, 0.6, 0.35],
                    [1.85, 0.75, 0.75],
                    [1.3, 0.72, 1.05],
                ]
                .map(at),
                0.55,
                [0.0, 1.0, 0.0],
            ),
            arm: BOMB_ARM.map(at),
            moving: false,
            palm: if side < 0.0 {
                handdims::SUPPORT_PALM
            } else {
                handdims::GRIP_PALM
            },
            sculpt: &[],
        },
        dims,
    )
}

/// The two bones a vertex follows, the way the shader reads them.
fn bones(weights: &[f32]) -> [f32; 2] {
    let (mut first, mut second) = ((0, 0.0), (0, 0.0));
    for (bone, &w) in weights.iter().enumerate() {
        if w > first.1 {
            second = first;
            first = (bone, w);
        } else if w > second.1 {
            second = (bone, w);
        }
    }
    let code = |bone: usize| f32::from(u8::try_from(bone).unwrap_or(0));
    [
        code(first.0) + 16.0 * code(second.0),
        first.1 / (first.1 + second.1).max(1e-6),
    ]
}

/// Appends the smoothed hand of `spec` to `mesh`.
fn skin(mesh: &mut Mesh, spec: &Spec) {
    let surface = handcage::light(spec);
    for face in &surface.faces {
        let kind = if face.tag == Tag::Skin {
            FLESH
        } else {
            LEATHER
        };
        let paint = Paint {
            rgb: [1.0; 3],
            kind,
        };
        for corners in (2..face.verts.len()).map(|k| [0, k - 1, k]) {
            let vert = corners.map(|c| &surface.verts[face.verts[c]]);
            mesh.textured(
                vert.map(|v| [v[0], v[1], v[2]]),
                corners.map(|c| surface.normals[face.verts[c]]),
                [paint; 3],
                vert.map(|v| bones(&v[WEIGHTS_AT..])),
                corners.map(|c| face.uv[c].map(|t| t / ATLAS as f32)),
            );
        }
    }
}

/// Where the joints of each digit sit, for the poses to turn them.
fn skeleton(spec: &Spec) -> Skeleton {
    let mut skeleton = Skeleton::default();
    let chains = spec.chains.iter().copied().chain([DIGITS - 1]);
    let digits = spec.fingers.iter().chain([&spec.thumb]);
    for (chain, digit) in chains.zip(digits) {
        // The mesh looks down `-z`.
        skeleton.joints[chain] = digit.joints.map(|[x, y, z]| [x, y, -z]);
    }
    skeleton
}

/// Builds one hand with its arm, and the joints of its digits.
#[must_use]
pub fn build(hand: Hand) -> (Mesh, Skeleton) {
    let mut mesh = Mesh::default();
    let specs = match hand {
        Hand::Grip => vec![grip()],
        Hand::Support => vec![support()],
        Hand::Cup => vec![cup()],
        Hand::Knife => vec![fist()],
        Hand::Bomb => vec![bomb(-1.0), bomb(1.0)],
    };
    for spec in &specs {
        skin(&mut mesh, spec);
    }
    let bones = match specs.first() {
        Some(spec) if spec.moving => skeleton(spec),
        _ => Skeleton::default(),
    };
    (mesh, bones)
}
