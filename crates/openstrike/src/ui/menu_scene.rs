// Copyright (c) 2026 OpenStrike Project
// menu_scene.rs is part of OpenStrike.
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

//! Light 3D background of the main menu (`12a`).
//!
//! The scene itself is a small map in the usual JSON format
//! ([`MENU_SCENE_PATH`]), drawn by the same [`Renderer`] as the game through
//! the [`Camera`] of an orbiting eye. This module owns only that camera: it
//! advances with the frame time (no 64 Hz tick and no physics) and turns the
//! orbit angle into position, yaw and pitch with the deterministic trigonometry
//! of `openstrike-core`. The update allocates nothing.

// The orbit math is deterministic libm arithmetic; an FMA would round
// differently, as in `openstrike-core/src/math.rs`.
#![allow(clippy::suboptimal_flops)]
// Whether an accessor is `const` is not part of the `12a` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

use openstrike::renderer::Camera;
use openstrike_core::math::{atan2_deg, cos_deg, sin_deg, Vec3};

/// Path of the light menu scene in the map format.
pub const MENU_SCENE_PATH: &str = "assets/maps/menu_scene.json";

/// Draw-call budget of the menu scene; the global limit is 150.
pub const MENU_SCENE_DRAW_CALL_BUDGET: u32 = 10;

/// Centre of the orbit in world units, matching `assets/maps/menu_scene.json`.
pub const MENU_ORBIT_CENTER: Vec3 = Vec3::new(0.0, 40.0, 0.0);

/// Horizontal radius of the orbit in world units.
pub const MENU_ORBIT_RADIUS: f32 = 100.0;

/// Eye height of the orbit in world units.
pub const MENU_ORBIT_HEIGHT: f32 = 96.0;

/// Angular speed of the orbit in degrees per second (one turn per minute).
pub const MENU_ORBIT_SPEED_DEG_PER_S: f32 = 6.0;

/// Longest frame step the orbit accepts, in seconds.
///
/// A breakpoint or a desktop switch must not make the menu camera jump: the
/// same clamp spirit as the frame accumulator of the game loop.
pub const MENU_MAX_STEP_S: f32 = 0.25;

/// Orbital camera of the menu background scene.
#[derive(Clone, Copy, Debug, Default)]
pub struct MenuScene {
    angle_deg: f32,
}

impl MenuScene {
    /// Creates the scene at the start of its orbit.
    #[must_use]
    pub const fn new() -> Self {
        Self { angle_deg: 0.0 }
    }

    /// Advances the orbit by `dt_seconds` of frame time.
    ///
    /// Negative, non-finite or oversized steps are clamped, so the camera stays
    /// smooth and keeps its angle inside one turn.
    pub fn update(&mut self, dt_seconds: f32) {
        let dt = if dt_seconds.is_finite() {
            dt_seconds.clamp(0.0, MENU_MAX_STEP_S)
        } else {
            0.0
        };
        self.angle_deg += dt * MENU_ORBIT_SPEED_DEG_PER_S;
        if self.angle_deg >= 360.0 {
            self.angle_deg -= 360.0;
        }
    }

    /// Camera of the current orbit position, looking at the scene centre.
    #[must_use]
    pub fn camera(&self) -> Camera {
        let angle = self.angle_deg;
        let pos = Vec3::new(
            MENU_ORBIT_CENTER.x + MENU_ORBIT_RADIUS * sin_deg(angle),
            MENU_ORBIT_HEIGHT,
            MENU_ORBIT_CENTER.z - MENU_ORBIT_RADIUS * cos_deg(angle),
        );
        // The first-person camera looks along
        // `(sin(yaw) * cos(pitch), sin(pitch), -cos(yaw) * cos(pitch))`; the
        // yaw of the way back to the centre follows from the horizontal offset.
        let dx = MENU_ORBIT_CENTER.x - pos.x;
        let dz = MENU_ORBIT_CENTER.z - pos.z;
        let dy = MENU_ORBIT_CENTER.y - pos.y;
        let yaw = atan2_deg(dx, -dz);
        let pitch = atan2_deg(dy, MENU_ORBIT_RADIUS);
        Camera::new(pos, yaw, pitch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f32 = 1e-4;

    fn assert_close(actual: f32, expected: f32, tolerance: f32) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn camera_orbits_and_keeps_looking_at_the_centre() {
        let mut scene = MenuScene::new();
        let first = scene.camera();

        scene.update(0.25);
        let second = scene.camera();

        assert_close(scene.angle_deg, 1.5, EPSILON);
        let moved = (first.pos.x - second.pos.x).abs() + (first.pos.z - second.pos.z).abs();
        assert!(moved > 1.0, "the eye must move along the orbit");
        assert_close(second.pos.y, MENU_ORBIT_HEIGHT, EPSILON);

        let offset = Vec3::new(second.pos.x, 0.0, second.pos.z);
        let centre = Vec3::new(MENU_ORBIT_CENTER.x, 0.0, MENU_ORBIT_CENTER.z);
        assert_close(
            offset.sub(centre).length(),
            MENU_ORBIT_RADIUS,
            EPSILON * 10.0,
        );

        // The forward vector of the camera points at the centre of the scene.
        let cp = cos_deg(second.pitch_deg);
        let forward = Vec3::new(
            sin_deg(second.yaw_deg) * cp,
            sin_deg(second.pitch_deg),
            -cos_deg(second.yaw_deg) * cp,
        );
        let to_centre = MENU_ORBIT_CENTER.sub(second.pos).normalize();
        assert!(
            forward.dot(to_centre) > 0.9999,
            "the camera does not look at the scene centre: {}",
            forward.dot(to_centre)
        );
    }

    #[test]
    fn update_clamps_bad_steps_and_wraps_after_one_turn() {
        let mut scene = MenuScene::new();
        scene.update(f32::NAN);
        scene.update(-1.0);
        assert_close(scene.angle_deg, 0.0, 0.0);

        scene.update(1.0);
        assert_close(
            scene.angle_deg,
            MENU_MAX_STEP_S * MENU_ORBIT_SPEED_DEG_PER_S,
            EPSILON,
        );

        let mut full_turn = MenuScene::new();
        for _ in 0..240 {
            full_turn.update(MENU_MAX_STEP_S);
        }
        assert_close(full_turn.angle_deg, 0.0, EPSILON * 100.0);
    }
}
