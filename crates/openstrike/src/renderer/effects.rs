// Copyright (c) 2026 OpenStrike Project
// effects.rs is part of OpenStrike.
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

//! Simple grenade visuals (`9b`): smoke, fire, decoy and flash blindness.
//!
//! The layer is deliberately cheap for the 310M: no particles, no
//! post-processing, no new shader. Every active effect of
//! [`crate::openstrike_core::game::grenade_effects`] is one translucent
//! square of the `7a-2` shape batch, projected from the world position of the
//! effect with the camera of the frame, plus one full-screen white overlay for
//! the blindness of the local viewer. All of it shares **one** draw call of
//! [`Draw2d`], so the 150-call budget of `AGENTS.md` §4 is untouched.
//!
//! The projection helpers ([`project_point`] and [`pixel_radius`]) are pure
//! and unit-tested without a GL context; only [`Effects::draw`] touches the
//! renderer. `main.rs` is outside the scope of the card, so the loop does not
//! call this yet: the host of `13b-3` feeds the table and the alpha.

// Pixel coordinates and world distances are far below 2^24, so the f32
// conversions are exact, and the effects draw in whole pixels by design.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
// Whether an accessor is `const` is not part of the `9b` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]
// The projection mirrors `Mat4::mul` and `Mat4::fps_view` arithmetic without
// FMA, as the core maths does (`04_REFERENCIA_C99.md` §6).
#![allow(clippy::suboptimal_flops)]

use openstrike_core::game::grenade_effects::{
    GrenadeEffects, DECOY_SLOTS, FIRE_RADIUS, FIRE_SLOTS, SMOKE_RADIUS, SMOKE_SLOTS,
};
use openstrike_core::math::Vec3;

use crate::renderer::draw2d::Draw2d;
use crate::renderer::{perspective_4_3, Camera, Renderer, FAR_Z, NEAR_Z};

/// Base colour of a smoke volume (translucent grey).
pub const SMOKE_COLOR: [f32; 4] = [0.68, 0.70, 0.72, 0.55];

/// Base colour of a fire area (translucent orange).
pub const FIRE_COLOR: [f32; 4] = [1.0, 0.45, 0.10, 0.55];

/// Base colour of the decoy marker (yellow).
pub const DECOY_COLOR: [f32; 4] = [0.95, 0.85, 0.25, 0.75];

/// Colour of the blindness overlay; its alpha comes from the state timer.
pub const BLIND_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// World radius of the small decoy marker, in units.
///
/// TUNING: `06` gives the decoy no radius; 16 u makes it a visible point at
/// room distance.
pub const DECOY_MARKER_RADIUS: f32 = 16.0;

/// Smallest projected radius that is still drawn, in pixels.
pub const MIN_EFFECT_RADIUS: f32 = 2.0;

/// True when a projection point is behind the camera or outside its frustum.
///
/// Returns `(screen_x, screen_y, depth)` in pixels from the top-left corner and
/// world units along the view axis, or `None` when the point cannot be drawn.
#[must_use]
pub fn project_point(
    camera: &Camera,
    world: Vec3,
    width: u32,
    height: u32,
) -> Option<(f32, f32, f32)> {
    if !world.x.is_finite() || !world.y.is_finite() || !world.z.is_finite() {
        return None;
    }
    let width_f = width.max(1) as f32;
    let height_f = height.max(1) as f32;
    let aspect = width_f / height_f;
    let view_projection = perspective_4_3(camera.fov_deg, aspect, NEAR_Z, FAR_Z).mul(camera.view());
    let m = &view_projection.m;
    let clip_x = m[0] * world.x + m[4] * world.y + m[8] * world.z + m[12];
    let clip_y = m[1] * world.x + m[5] * world.y + m[9] * world.z + m[13];
    let clip_z = m[2] * world.x + m[6] * world.y + m[10] * world.z + m[14];
    let clip_w = m[3] * world.x + m[7] * world.y + m[11] * world.z + m[15];
    if clip_w <= 0.0
        || !clip_w.is_finite()
        || !clip_x.is_finite()
        || !clip_y.is_finite()
        || !clip_z.is_finite()
    {
        return None;
    }
    let depth = clip_z / clip_w;
    if !(-1.0..=1.0).contains(&depth) {
        return None;
    }
    let ndc_x = clip_x / clip_w;
    let ndc_y = clip_y / clip_w;
    let half_width = width_f * 0.5;
    let half_height = height_f * 0.5;
    let screen_x = half_width + ndc_x * half_width;
    let screen_y = half_height - ndc_y * half_height;
    Some((screen_x, screen_y, clip_w))
}

/// Projected pixel radius of a `world_radius` sphere around `center`.
///
/// The vertical offset of `center` by `world_radius` is projected with the
/// same matrix as the centre, so the size follows the real perspective without
/// trigonometry.
#[must_use]
pub fn pixel_radius(
    camera: &Camera,
    center: Vec3,
    world_radius: f32,
    width: u32,
    height: u32,
) -> Option<f32> {
    if !world_radius.is_finite() || world_radius <= 0.0 {
        return None;
    }
    let (_, center_y, _) = project_point(camera, center, width, height)?;
    let top = Vec3::new(center.x, center.y + world_radius, center.z);
    let (_, top_y, _) = project_point(camera, top, width, height)?;
    let radius = (center_y - top_y).abs();
    if radius.is_finite() {
        Some(radius)
    } else {
        None
    }
}

/// Draws one translucent square volume around `center`.
fn draw_volume(
    shapes: &mut Draw2d,
    camera: &Camera,
    center: Vec3,
    world_radius: f32,
    fraction: f32,
    color: [f32; 4],
    size: (u32, u32),
) -> bool {
    let (width, height) = size;
    let Some((x, y, _)) = project_point(camera, center, width, height) else {
        return false;
    };
    let Some(radius) = pixel_radius(camera, center, world_radius, width, height) else {
        return false;
    };
    if radius < MIN_EFFECT_RADIUS {
        return false;
    }
    let max_side = width.max(height) as f32;
    let half = radius.min(max_side);
    let alpha = color[3] * fraction.clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return false;
    }
    shapes.rect(
        x - half,
        y - half,
        half * 2.0,
        half * 2.0,
        [color[0], color[1], color[2], alpha],
    );
    true
}

/// The visuals of one frame: the effects of the core table and the blindness
/// alpha of the local viewer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    /// Draw calls the last [`Effects::draw`] issued (one batch or none).
    draw_calls: u32,
    /// Quads the last [`Effects::draw`] appended to the shape batch.
    quads: u32,
}

impl Effects {
    /// Visuals that have not drawn yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            draw_calls: 0,
            quads: 0,
        }
    }

    /// Draws the active effects over the world frame of `renderer`.
    ///
    /// Call it **after** [`Renderer::draw_frame`], which owns the clear of the
    /// frame. Every square and the blindness overlay share one shape batch and
    /// therefore one draw call; `end_2d` restores the world state. `blindness`
    /// is the white-overlay alpha of the local viewer in `0..=1`
    /// ([`GrenadeEffects::blindness_alpha`]). Returns the draw calls of this
    /// layer.
    #[allow(clippy::too_many_lines)] // the draw order is the layer contract
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        camera: &Camera,
        effects: &GrenadeEffects,
        blindness: f32,
    ) -> u32 {
        let size = renderer.size();
        let (width, height) = size;
        let calls_before = renderer.draw_calls();
        self.quads = {
            let shapes = renderer.begin_2d();

            for index in 0..SMOKE_SLOTS {
                let Some(smoke) = effects.smoke(index) else {
                    continue;
                };
                let _ = draw_volume(
                    shapes,
                    camera,
                    smoke.origin(),
                    SMOKE_RADIUS,
                    smoke.fraction(),
                    SMOKE_COLOR,
                    size,
                );
            }
            for index in 0..FIRE_SLOTS {
                let Some(fire) = effects.fire(index) else {
                    continue;
                };
                let _ = draw_volume(
                    shapes,
                    camera,
                    fire.origin(),
                    FIRE_RADIUS,
                    fire.fraction(),
                    FIRE_COLOR,
                    size,
                );
            }
            for index in 0..DECOY_SLOTS {
                let Some(decoy) = effects.decoy(index) else {
                    continue;
                };
                let strength = if decoy.pulsing() { 1.0 } else { 0.65 };
                let _ = draw_volume(
                    shapes,
                    camera,
                    decoy.origin(),
                    DECOY_MARKER_RADIUS,
                    decoy.fraction() * strength,
                    DECOY_COLOR,
                    size,
                );
            }

            let alpha = if blindness.is_finite() {
                blindness.clamp(0.0, 1.0)
            } else {
                0.0
            };
            if alpha > 0.0 {
                shapes.rect(
                    0.0,
                    0.0,
                    width as f32,
                    height as f32,
                    [BLIND_COLOR[0], BLIND_COLOR[1], BLIND_COLOR[2], alpha],
                );
            }
            shapes.quad_count()
        };
        renderer.end_2d();
        self.draw_calls = renderer.draw_calls().saturating_sub(calls_before);
        self.draw_calls
    }

    /// Draw calls the last [`Effects::draw`] issued.
    #[must_use]
    pub fn draw_calls(&self) -> u32 {
        self.draw_calls
    }

    /// Quads the last [`Effects::draw`] appended to the shape batch.
    #[must_use]
    pub fn quads(&self) -> u32 {
        self.quads
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the projection maths is exact here

    use super::*;

    fn camera() -> Camera {
        Camera::new(Vec3::ZERO, 0.0, 0.0)
    }

    #[test]
    fn the_point_ahead_projects_to_the_centre() {
        let (x, y, depth) = project_point(&camera(), Vec3::new(0.0, 0.0, -100.0), 1280, 720)
            .expect("a point ahead of the camera is visible");
        assert!((x - 640.0).abs() < 1e-3);
        assert!((y - 360.0).abs() < 1e-3);
        assert!((depth - 100.0).abs() < 1e-3);
    }

    #[test]
    fn a_point_behind_the_camera_or_broken_is_not_projected() {
        assert!(project_point(&camera(), Vec3::new(0.0, 0.0, 100.0), 1280, 720).is_none());
        assert!(project_point(&camera(), Vec3::new(0.0, 0.0, -5000.0), 1280, 720).is_none());
        assert!(project_point(&camera(), Vec3::new(f32::NAN, 0.0, -100.0), 1280, 720).is_none());
    }

    #[test]
    fn a_closer_volume_covers_more_pixels() {
        let near = pixel_radius(&camera(), Vec3::new(0.0, 0.0, -100.0), 144.0, 1280, 720)
            .expect("a point ahead is visible");
        let far = pixel_radius(&camera(), Vec3::new(0.0, 0.0, -200.0), 144.0, 1280, 720)
            .expect("a point ahead is visible");
        assert!(near > far);
        // 90 degrees across 4:3 is a focal length of 4/3 half heights.
        assert!((near - 691.2).abs() < 0.01, "96% of a 720 px view at 100 u");
        assert!(pixel_radius(&camera(), Vec3::ZERO, 0.0, 1280, 720).is_none());
    }
}
