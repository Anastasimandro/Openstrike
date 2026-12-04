// Copyright (c) 2026 OpenStrike Project
// math.rs is part of OpenStrike.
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

//! Vector and matrix maths with the exact conventions of the legacy renderer.
//!
//! Angles cross the API in **degrees**; internally they are converted with the
//! same `π / 180` factor the C code used. Yaw 0 / pitch 0 looks at `-Z`,
//! positive yaw turns right and positive pitch looks up, so the forward vector
//! is `{ sin(yaw), 0, -cos(yaw) }`.
//!
//! Every trigonometric and square-root call goes through the `libm` crate: the
//! `std` versions call the platform maths library and are not bit-identical
//! between Windows and Linux (`04_REFERENCIA_C99.md` §6).

use core::f32::consts::PI;

/// Degrees to radians; the same factor as the C `3.14159265f / 180.0f`.
const DEG_TO_RAD: f32 = PI / 180.0;

/// Radians to degrees.
const RAD_TO_DEG: f32 = 180.0 / PI;

/// Deterministic sine of an angle in degrees.
#[inline]
#[must_use]
pub fn sin_deg(deg: f32) -> f32 {
    libm::sinf(deg * DEG_TO_RAD)
}

/// Deterministic cosine of an angle in degrees.
#[inline]
#[must_use]
pub fn cos_deg(deg: f32) -> f32 {
    libm::cosf(deg * DEG_TO_RAD)
}

/// Deterministic four-quadrant arctangent; the result is in degrees.
#[inline]
#[must_use]
pub fn atan2_deg(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x) * RAD_TO_DEG
}

/// Deterministic square root.
///
/// Square root is IEEE-exact (correctly rounded) on every target, so the
/// `std` method is deterministic here (`04_REFERENCIA_C99.md` §6). It is used
/// instead of `libm::sqrtf` because that one is implemented with `sqrtss`
/// inline assembly on x86, which Miri cannot execute.
#[allow(clippy::disallowed_methods)] // see above: IEEE-exact, no platform libm
#[inline]
#[must_use]
pub fn sqrt(v: f32) -> f32 {
    v.sqrt()
}

/// A three-component vector (`Vec3` in the C code).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// X component.
    pub x: f32,
    /// Y component (up).
    pub y: f32,
    /// Z component.
    pub z: f32,
}

impl Vec3 {
    /// The zero vector.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    /// Builds a vector from its three components.
    #[inline]
    #[must_use]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Component-wise addition (`vec3_add`).
    // The method names mirror the C reference; the std operator traits are not
    // part of the `M-3` scope.
    #[allow(clippy::should_implement_trait)]
    #[inline]
    #[must_use]
    pub fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    /// Component-wise subtraction (`vec3_sub`).
    #[allow(clippy::should_implement_trait)] // see `add`
    #[inline]
    #[must_use]
    pub fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    /// Multiplication by a scalar (`vec3_scale`).
    #[inline]
    #[must_use]
    pub fn scale(self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }

    /// Dot product (`vec3_dot`).
    // FMA (`mul_add`) rounds differently from the C baseline and could break
    // the Windows/Linux bit parity the simulation requires (`04` §6).
    #[allow(clippy::suboptimal_flops)]
    #[inline]
    #[must_use]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Cross product (`vec3_cross`).
    // FMA would round differently from the C baseline (`04` §6).
    #[allow(clippy::suboptimal_flops)]
    #[inline]
    #[must_use]
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Euclidean length (`vec3_len`).
    #[inline]
    #[must_use]
    pub fn length(self) -> f32 {
        sqrt(self.dot(self))
    }

    /// Unit vector in the same direction (`vec3_norm`).
    ///
    /// The C version divided by zero and produced `NaN`; this port returns
    /// [`Vec3::ZERO`] when the vector cannot be normalised (zero, infinite or
    /// `NaN` components).
    #[inline]
    #[must_use]
    pub fn normalize(self) -> Self {
        let len_sq = self.dot(self);
        // `NaN` compares false both ways, so the finiteness check catches it.
        if len_sq <= 0.0 || !len_sq.is_finite() {
            return Self::ZERO;
        }
        self.scale(1.0 / sqrt(len_sq))
    }
}

/// A 4×4 matrix in column-major order, the layout OpenGL expects (`Mat4`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mat4 {
    /// Column-major elements, indexed as `m[column * 4 + row]`.
    pub m: [f32; 16],
}

impl Mat4 {
    /// The identity matrix (`mat4_identity`).
    #[must_use]
    pub const fn identity() -> Self {
        Self {
            m: [
                1.0, 0.0, 0.0, 0.0, //
                0.0, 1.0, 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0, //
                0.0, 0.0, 0.0, 1.0, //
            ],
        }
    }

    /// Matrix product `self * rhs` (`mat4_mul`).
    // FMA would round differently from the C baseline (`04` §6); the name
    // mirrors the C reference instead of the std `Mul` trait.
    #[allow(clippy::suboptimal_flops, clippy::should_implement_trait)]
    #[must_use]
    pub fn mul(self, rhs: Self) -> Self {
        let mut out = Self::default();
        for col in 0..4 {
            for row in 0..4 {
                let mut sum = 0.0;
                for (k, value) in rhs.m[col * 4..col * 4 + 4].iter().enumerate() {
                    sum += self.m[k * 4 + row] * value;
                }
                out.m[col * 4 + row] = sum;
            }
        }
        out
    }

    /// Right-handed perspective projection with `-Z` forward (`mat4_perspective`).
    #[must_use]
    pub fn perspective(fov_deg: f32, aspect: f32, near_z: f32, far_z: f32) -> Self {
        let f = 1.0 / libm::tanf(fov_deg * DEG_TO_RAD * 0.5);
        let mut m = [0.0; 16];
        m[0] = f / aspect;
        m[5] = f;
        m[10] = (far_z + near_z) / (near_z - far_z);
        m[11] = -1.0;
        m[14] = (2.0 * far_z * near_z) / (near_z - far_z);
        Self { m }
    }

    /// View matrix that looks from `eye` towards `center` (`mat4_look_at`).
    #[must_use]
    pub fn look_at(eye: Vec3, center: Vec3, up: Vec3) -> Self {
        let f = center.sub(eye).normalize();
        let s = f.cross(up).normalize();
        let u = s.cross(f);
        let mut m = [0.0; 16];
        m[0] = s.x;
        m[4] = s.y;
        m[8] = s.z;
        m[12] = -s.dot(eye);
        m[1] = u.x;
        m[5] = u.y;
        m[9] = u.z;
        m[13] = -u.dot(eye);
        m[2] = -f.x;
        m[6] = -f.y;
        m[10] = -f.z;
        m[14] = f.dot(eye);
        m[3] = 0.0;
        m[7] = 0.0;
        m[11] = 0.0;
        m[15] = 1.0;
        Self { m }
    }

    /// First-person view matrix from a position, a yaw and a pitch
    /// (`mat4_fps_view`).
    ///
    /// Yaw 0 / pitch 0 looks at `-Z`; positive yaw turns right; positive pitch
    /// looks up.
    #[must_use]
    pub fn fps_view(pos: Vec3, yaw_deg: f32, pitch_deg: f32) -> Self {
        let cp = cos_deg(pitch_deg);
        let forward = Vec3::new(
            sin_deg(yaw_deg) * cp,
            sin_deg(pitch_deg),
            -cos_deg(yaw_deg) * cp,
        );
        Self::look_at(pos, pos.add(forward), Vec3::new(0.0, 1.0, 0.0))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // exact equality is intended where the maths is exact

    use super::*;

    const EPSILON: f32 = 1e-6;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() <= EPSILON,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_vec_close(actual: Vec3, expected: Vec3) {
        assert_close(actual.x, expected.x);
        assert_close(actual.y, expected.y);
        assert_close(actual.z, expected.z);
    }

    #[test]
    fn vec3_arithmetic_matches_c() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, 5.0, 6.0);
        assert_eq!(a.add(b), Vec3::new(5.0, 7.0, 9.0));
        assert_eq!(b.sub(a), Vec3::new(3.0, 3.0, 3.0));
        assert_eq!(a.scale(2.0), Vec3::new(2.0, 4.0, 6.0));
        assert_eq!(a.dot(b), 32.0);
    }

    #[test]
    fn vec3_cross_follows_the_right_hand_rule() {
        let unit_x = Vec3::new(1.0, 0.0, 0.0);
        let unit_y = Vec3::new(0.0, 1.0, 0.0);
        let unit_z = Vec3::new(0.0, 0.0, 1.0);
        assert_eq!(unit_x.cross(unit_y), unit_z);
        assert_eq!(unit_y.cross(unit_z), unit_x);
        let first = Vec3::new(1.0, 2.0, 3.0);
        let second = Vec3::new(-4.0, 5.0, 0.5);
        assert_eq!(first.cross(second), second.cross(first).scale(-1.0));
    }

    #[test]
    fn vec3_length_and_normalize() {
        assert_eq!(Vec3::new(3.0, 4.0, 0.0).length(), 5.0);
        assert_vec_close(
            Vec3::new(3.0, 4.0, 0.0).normalize(),
            Vec3::new(0.6, 0.8, 0.0),
        );
        assert_close(Vec3::new(1.0, 2.0, 2.0).normalize().length(), 1.0);
    }

    #[test]
    fn normalize_zero_is_zero_not_nan() {
        let n = Vec3::ZERO.normalize();
        assert_eq!(n, Vec3::ZERO);
        assert!(n.x.is_finite() && n.y.is_finite() && n.z.is_finite());
    }

    #[test]
    fn normalize_non_finite_is_zero() {
        let nan = Vec3::new(f32::NAN, 1.0, 0.0);
        assert_eq!(nan.normalize(), Vec3::ZERO);
        let inf = Vec3::new(f32::INFINITY, 0.0, 0.0);
        assert_eq!(inf.normalize(), Vec3::ZERO);
    }

    #[test]
    fn trig_helpers_use_degrees() {
        assert_close(sin_deg(0.0), 0.0);
        assert_close(sin_deg(90.0), 1.0);
        assert_close(cos_deg(0.0), 1.0);
        assert_close(cos_deg(180.0), -1.0);
        assert_close(atan2_deg(0.0, 1.0), 0.0);
        assert_close(atan2_deg(1.0, 0.0), 90.0);
        assert_close(atan2_deg(0.0, -1.0), 180.0);
        assert_close(sqrt(9.0), 3.0);
    }

    #[test]
    fn identity_is_neutral() {
        let matrix = Mat4::perspective(90.0, 16.0 / 9.0, 4.0, 4096.0);
        assert_eq!(Mat4::identity().mul(matrix), matrix);
        assert_eq!(matrix.mul(Mat4::identity()), matrix);
    }

    #[test]
    fn mul_combines_column_major_translations() {
        let mut first = Mat4::identity();
        first.m[12] = 1.0;
        first.m[13] = 2.0;
        first.m[14] = 3.0;
        let mut second = Mat4::identity();
        second.m[12] = 10.0;
        let product = first.mul(second);
        assert_eq!(product.m[12], 11.0);
        assert_eq!(product.m[13], 2.0);
        assert_eq!(product.m[14], 3.0);
        assert_eq!(product.m[15], 1.0);
    }

    #[test]
    fn perspective_follows_open_gl_conventions() {
        let aspect = 16.0 / 9.0;
        let near = 0.1;
        let far = 1000.0;
        let p = Mat4::perspective(90.0, aspect, near, far);
        // A 90° vertical FOV has f = 1 / tan(45°) = 1.
        assert_close(p.m[0], 1.0 / aspect);
        assert_close(p.m[5], 1.0);
        assert_close(p.m[10], (far + near) / (near - far));
        assert_eq!(p.m[11], -1.0);
        assert_close(p.m[14], (2.0 * far * near) / (near - far));
        // Everything else is zero (column-major: index 15 stays 0).
        assert_eq!(p.m[15], 0.0);
    }

    #[test]
    fn look_at_places_the_eye() {
        let view = Mat4::look_at(
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
            Vec3::new(0.0, 1.0, 0.0),
        );
        // Looking down -Z from +5: identity rotation, translated by -5 on Z.
        assert_close(view.m[0], 1.0);
        assert_close(view.m[5], 1.0);
        assert_close(view.m[10], 1.0);
        assert_close(view.m[14], -5.0);
        assert_close(view.m[15], 1.0);
    }

    #[test]
    fn fps_view_turns_right_with_positive_yaw() {
        // yaw = 90° looks at +X: row 2 (the -forward row) becomes -X and the
        // right vector becomes +Z.
        let view = Mat4::fps_view(Vec3::ZERO, 90.0, 0.0);
        assert_close(view.m[2], -1.0);
        assert_close(view.m[8], 1.0);
        assert_close(view.m[14], 0.0);
    }

    #[test]
    fn fps_view_equals_manual_look_at() {
        let pos = Vec3::new(10.0, 36.0, -20.0);
        let yaw = 37.5;
        let pitch = -12.0;
        let cp = cos_deg(pitch);
        let forward = Vec3::new(sin_deg(yaw) * cp, sin_deg(pitch), -cos_deg(yaw) * cp);
        let manual = Mat4::look_at(pos, pos.add(forward), Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(Mat4::fps_view(pos, yaw, pitch), manual);
    }
}
