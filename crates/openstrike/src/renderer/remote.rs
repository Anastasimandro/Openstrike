// Copyright (c) 2026 OpenStrike Project
// remote.rs is part of OpenStrike.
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

//! Fixed remote-player placeholders of `13e-1`.
//!
//! Until the MD2 models of `14b-2` arrive, every active remote slot is a
//! world-space rectangle projected from its latest [`RemotePlayer`] pose with
//! the camera of the frame. All placeholders share one [`crate::renderer::draw2d`]
//! batch and therefore at most one draw call, use no texture and allocate
//! nothing in [`RemoteLayer::draw`].
//!
//! [`RemotePlayer`]: openstrike_core::net::remote::RemotePlayer

// Pixel coordinates and world distances are far below 2^24, so the f32
// conversions are exact, and the placeholders draw in whole pixels by design.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
// Whether an accessor is `const` is not part of the `13e-1` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]
// No `f32::mul_add`: `04_REFERENCIA_C99.md` §6 rules FMA out, as in `effects.rs`.
#![allow(clippy::suboptimal_flops)]

use openstrike_core::math::{sin_deg, Vec3};

use crate::renderer::draw2d::Quad;
use crate::renderer::effects::project_point;
use crate::renderer::{Camera, Renderer};

/// Maximum remote placeholders drawn in one frame (the 9 remote slots).
pub const MAX_REMOTE_PLACEHOLDERS: usize = 9;

/// Height of one placeholder from feet to head, in Hammer units.
pub const PLACEHOLDER_HEIGHT: f32 = 72.0;

/// Width of the body as a fraction of its projected height.
pub const PLACEHOLDER_ASPECT: f32 = 0.45;

/// Smallest projected height drawn, in pixels.
pub const MIN_PLACEHOLDER_PIXELS: f32 = 3.0;

/// Colour of a stable remote placeholder.
pub const REMOTE_COLOR: [f32; 4] = [0.85, 0.30, 0.25, 0.85];

/// Colour of a frozen/unstable remote placeholder (`14a`).
pub const UNSTABLE_COLOR: [f32; 4] = [0.65, 0.65, 0.65, 0.55];

/// Colour of a dead remote placeholder.
pub const DEAD_COLOR: [f32; 4] = [0.25, 0.25, 0.28, 0.55];

/// One remote pose copied out of [`openstrike_core::net::remote::RemotePlayer`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RemotePlaceholder {
    /// Player slot (0..9, never the local slot on the client).
    pub slot: u8,
    /// Feet position in world units.
    pub pos: Vec3,
    /// Yaw in degrees x100 from the latest snapshot.
    pub yaw: i16,
    /// Pitch in degrees x100 from the latest snapshot.
    pub pitch: i16,
    /// True while the player is alive.
    pub alive: bool,
    /// True when the remote player is frozen/unstable (`14a`).
    pub unstable: bool,
}

/// Pixel rectangle of one world-space placeholder, or `None` when off-screen.
#[must_use]
pub fn placeholder_rect(camera: &Camera, pos: Vec3, width: u32, height: u32) -> Option<Quad> {
    if !pos.x.is_finite() || !pos.y.is_finite() || !pos.z.is_finite() {
        return None;
    }
    let feet = Vec3::new(pos.x, pos.y, pos.z);
    let head = Vec3::new(pos.x, pos.y + PLACEHOLDER_HEIGHT, pos.z);
    let (feet_x, feet_y, _) = project_point(camera, feet, width, height)?;
    let (head_x, head_y, _) = project_point(camera, head, width, height)?;
    let top = feet_y.min(head_y);
    let bottom = feet_y.max(head_y);
    let body_height = bottom - top;
    if !body_height.is_finite() || body_height < MIN_PLACEHOLDER_PIXELS {
        return None;
    }
    let body_width = (body_height * PLACEHOLDER_ASPECT).max(2.0);
    let center_x = f32::midpoint(feet_x, head_x);
    let left = center_x - body_width * 0.5;
    Some(Quad::new([
        [left, top],
        [left + body_width, top],
        [left + body_width, bottom],
        [left, bottom],
    ]))
}

/// Draws the fixed placeholders of one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoteLayer {
    draw_calls: u32,
    quads: u32,
}

impl RemoteLayer {
    /// An empty layer that has not drawn yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            draw_calls: 0,
            quads: 0,
        }
    }

    /// Draws every active placeholder of `placeholders`.
    ///
    /// Call it **after** [`Renderer::draw_frame`], which owns the frame clear.
    /// Returns the draw calls issued (zero or one).
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        camera: &Camera,
        placeholders: &[RemotePlaceholder],
    ) -> u32 {
        let (width, height) = renderer.size();
        let calls_before = renderer.draw_calls();
        self.quads = 0;
        if placeholders.is_empty() {
            self.draw_calls = 0;
            return 0;
        }
        let quads = {
            let shapes = renderer.begin_2d();
            let mut count = 0_u32;
            for placeholder in placeholders.iter().take(MAX_REMOTE_PLACEHOLDERS) {
                let Some(quad) = placeholder_rect(camera, placeholder.pos, width, height) else {
                    continue;
                };
                let color = if !placeholder.alive {
                    DEAD_COLOR
                } else if placeholder.unstable {
                    UNSTABLE_COLOR
                } else {
                    REMOTE_COLOR
                };
                let left = quad.corners[0][0];
                let top = quad.corners[0][1];
                let body_width = (quad.corners[1][0] - left).max(2.0);
                let body_height = (quad.corners[2][1] - top).max(1.0);
                shapes.rect(left, top, body_width, body_height, color);
                // Small facing marker at the side the yaw looks towards.
                let facing = sin_deg(f32::from(placeholder.yaw) / 100.0);
                let marker_width = body_width * 0.25;
                let marker_x = if facing >= 0.0 {
                    quad.corners[1][0] - marker_width
                } else {
                    left
                };
                shapes.rect(
                    marker_x,
                    top + body_height * 0.18,
                    marker_width,
                    body_height * 0.22,
                    [color[0] * 0.65, color[1] * 1.4, color[2] * 0.65, color[3]],
                );
                count = count.saturating_add(2);
            }
            count
        };
        renderer.end_2d();
        self.quads = quads;
        self.draw_calls = renderer.draw_calls().saturating_sub(calls_before);
        self.draw_calls
    }

    /// Draw calls issued by the last [`Self::draw`].
    #[must_use]
    pub const fn draw_calls(&self) -> u32 {
        self.draw_calls
    }

    /// Quads appended by the last [`Self::draw`].
    #[must_use]
    pub const fn quads(&self) -> u32 {
        self.quads
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;

    fn camera() -> Camera {
        Camera::new(Vec3::ZERO, 0.0, 0.0)
    }

    #[test]
    fn visible_placeholder_projects_to_a_centred_body() {
        let quad = placeholder_rect(&camera(), Vec3::new(0.0, -36.0, -100.0), 1280, 720)
            .expect("a point ahead is visible");
        let left = quad.corners[0][0];
        let right = quad.corners[1][0];
        assert!((f32::midpoint(left, right) - 640.0).abs() < 1e-3_f32);
        assert!(quad.corners[2][1] > quad.corners[0][1]);
        assert!(quad.area() > 0.0);
    }

    #[test]
    fn behind_or_broken_placeholder_is_not_drawn() {
        assert!(placeholder_rect(&camera(), Vec3::new(0.0, 0.0, 100.0), 1280, 720).is_none());
        assert!(placeholder_rect(&camera(), Vec3::new(f32::NAN, 0.0, -100.0), 1280, 720).is_none());
    }
}
