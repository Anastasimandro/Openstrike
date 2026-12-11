// Copyright (c) 2026 OpenStrike Project
// radar.rs is part of OpenStrike.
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

//! The team radar and the kill feed of `7c-1`.
//!
//! The layer of `sistemas/07_HUD_MENUS_AJUSTES.md` §4 on top of the shapes of
//! `7a-2` ([`crate::renderer::draw2d`]) and the text of `7a-1`:
//!
//! ```text
//! Radar (core: bounds + blips) → RadarLayout (pixels) → project → one quad per blip
//! ```
//!
//! The radar is a square panel in the top-left corner. Its transform is the map
//! bounds of `M-4` reduced to the XZ plane, drawn with the same scale on both
//! axes so a wide map keeps its shape, and every blip is clamped inside the
//! panel: a player outside the bounds never paints over the rest of the screen.
//!
//! Only the blips the state reports are drawn. Teammates always are; an enemy
//! arrives only when the host confirmed it as visible (`13d`), and
//! `Radar::push_enemy(.., false)` is refused by the core, so a client cannot
//! turn the radar into a wallhack.
//!
//! The kill feed is a block of right-aligned lines in the top-right corner, at
//! most five (`KILL_FEED_CAPACITY`), each faded by its own timer. The lines are
//! built on the stack by [`openstrike_core::hud_state::KillEntry::line`] and the
//! text module caches them, so a steady frame allocates nothing.
//!
//! Every shape here joins the one batch of [`crate::renderer::hud::Hud::draw`]:
//! the radar costs one draw call for the whole panel and the feed one per line.

// Both f32 conversions are exact: a viewport coordinate is far below 2^24 and
// the layout draws in whole pixels by design.
#![allow(clippy::cast_precision_loss)]
// Whether an accessor is `const` is not part of the `7c-1` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

use openstrike_core::hud_state::{Radar, RadarKind};

use crate::renderer::draw2d::{rect_quad, Draw2d, Quad};
use crate::renderer::hud::HUD_MARGIN;

/// Side of the radar panel, in pixels.
pub const RADAR_SIZE: f32 = 150.0;

/// Thickness of the radar frame and of the grid lines, in pixels.
pub const RADAR_FRAME_THICKNESS: f32 = 1.0;

/// Inset of the drawing area from the panel edge, in pixels.
pub const RADAR_INSET: f32 = 3.0;

/// Side of one blip, in pixels.
pub const RADAR_BLIP_SIZE: f32 = 4.0;

/// Background of the radar panel: darker than the HUD panels, still translucent.
pub const RADAR_BG: [f32; 4] = [0.03, 0.04, 0.06, 0.60];

/// Frame of the radar panel.
pub const RADAR_FRAME: [f32; 4] = [1.0, 1.0, 1.0, 0.20];

/// Grid lines and the outline of the map bounds.
pub const RADAR_GRID: [f32; 4] = [1.0, 1.0, 1.0, 0.10];

/// Blip of a teammate.
pub const RADAR_TEAMMATE: [f32; 4] = [0.25, 0.85, 0.35, 1.0];

/// Blip of an enemy the host confirmed as visible.
pub const RADAR_CONFIRMED_ENEMY: [f32; 4] = [0.95, 0.25, 0.20, 1.0];

/// Distance of the kill feed from the right edge and from the top, in pixels.
pub const KILL_FEED_MARGIN: f32 = HUD_MARGIN;

/// Height of one kill feed row, in pixels.
pub const KILL_FEED_ROW: f32 = 20.0;

/// Text colour of a kill feed entry; the fade scales its alpha.
pub const KILL_FEED_COLOR: [f32; 4] = [0.96, 0.96, 0.93, 1.0];

/// Pixel layout of the radar: the panel and the drawing area inside it.
///
/// The panel is square and anchored to the top-left margin at every drawable
/// size, so it never reaches the crosshair or the bottom panels; it shrinks
/// instead when the window is smaller than the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadarLayout {
    /// The panel background and frame.
    pub panel: Quad,
    /// The inner rectangle the map and the blips are projected into.
    pub inner: Quad,
}

impl RadarLayout {
    /// Builds the radar layout of a drawable of `width`×`height` pixels.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let shortest = (width as f32).min(height as f32);
        let side = RADAR_SIZE.min(HUD_MARGIN.mul_add(-2.0, shortest).max(0.0));
        let panel = rect_quad(HUD_MARGIN, HUD_MARGIN, side, side);
        let inner_side = RADAR_INSET.mul_add(-2.0, side).max(0.0);
        let inner = rect_quad(
            HUD_MARGIN + RADAR_INSET,
            HUD_MARGIN + RADAR_INSET,
            inner_side,
            inner_side,
        );
        Self { panel, inner }
    }
}

/// Pixel layout of the kill feed: the right edge and the top row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KillFeedLayout {
    /// Right edge every line ends at, in pixels.
    pub right: f32,
    /// Top row of the first line, in pixels.
    pub top: f32,
}

impl KillFeedLayout {
    /// Builds the kill feed layout of a drawable of `width` pixels.
    #[must_use]
    pub fn new(width: u32) -> Self {
        Self {
            right: (width as f32 - KILL_FEED_MARGIN).max(0.0),
            top: KILL_FEED_MARGIN,
        }
    }
}

/// Top row of the kill feed line at `index`, counted from the newest.
#[must_use]
pub fn row_y(layout: &KillFeedLayout, index: usize) -> f32 {
    (index as f32).mul_add(KILL_FEED_ROW, layout.top)
}

/// Applies a fade of `alpha` to `color`, keeping its RGB.
///
/// A non-finite alpha fades the line out completely instead of painting it at
/// full opacity.
#[must_use]
pub fn fade(color: [f32; 4], alpha: f32) -> [f32; 4] {
    let alpha = if alpha.is_finite() {
        alpha.clamp(0.0, 1.0)
    } else {
        0.0
    };
    [color[0], color[1], color[2], color[3] * alpha]
}

/// Projects a point of the map plane into a radar rectangle.
///
/// `bounds_min` and `bounds_max` are the XZ bounds of the map, `x`/`z` the
/// point in world units. The map keeps its shape because both axes use the same
/// pixels per unit (the longer axis fills `inner`), the result is clamped inside
/// `inner` so a stray blip can never draw outside the panel, and a degenerate
/// bounds, a broken rectangle or a non-finite input returns `None`.
#[must_use]
pub fn project(
    x: f32,
    z: f32,
    bounds_min: (f32, f32),
    bounds_max: (f32, f32),
    inner: Quad,
) -> Option<(f32, f32)> {
    if !x.is_finite() || !z.is_finite() {
        return None;
    }
    let (min_x, min_z) = bounds_min;
    let (max_x, max_z) = bounds_max;
    if ![min_x, min_z, max_x, max_z]
        .iter()
        .all(|value| value.is_finite())
    {
        return None;
    }
    let range = (max_x - min_x).max(max_z - min_z);
    let (left, top, width, height) = bounds(inner);
    if !positive(range) || !positive(width) || !positive(height) {
        return None;
    }
    let scale = width.min(height) / range;
    let centre_x = width.mul_add(0.5, left);
    let centre_y = height.mul_add(0.5, top);
    let world_x = f32::midpoint(min_x, max_x);
    let world_z = f32::midpoint(min_z, max_z);
    let px = (x - world_x).mul_add(scale, centre_x);
    let py = (z - world_z).mul_add(scale, centre_y);
    if !px.is_finite() || !py.is_finite() {
        return None;
    }
    Some((px.clamp(left, left + width), py.clamp(top, top + height)))
}

/// Appends the radar panel, its grid, the map outline and the blips to `shapes`.
///
/// It draws nothing while the state has no bounds, so a frame without a radar
/// pays no quad at all.
pub fn draw_radar(shapes: &mut Draw2d, layout: &RadarLayout, radar: &Radar) {
    let (x, y, width, height) = bounds(layout.panel);
    if !positive(width) || !positive(height) {
        return;
    }
    shapes.rect(x, y, width, height, RADAR_BG);
    shapes.border(x, y, width, height, RADAR_FRAME_THICKNESS, RADAR_FRAME);
    let Some((bounds_min, bounds_max)) = radar.bounds() else {
        return;
    };
    let (inner_x, inner_y, inner_width, inner_height) = bounds(layout.inner);
    if !positive(inner_width) || !positive(inner_height) {
        return;
    }
    // A cross in the middle of the panel, so the eye reads the two axes.
    let middle_x = inner_width.mul_add(0.5, inner_x);
    let middle_y = inner_height.mul_add(0.5, inner_y);
    shapes.line(
        middle_x,
        inner_y,
        middle_x,
        inner_y + inner_height,
        RADAR_FRAME_THICKNESS,
        RADAR_GRID,
    );
    shapes.line(
        inner_x,
        middle_y,
        inner_x + inner_width,
        middle_y,
        RADAR_FRAME_THICKNESS,
        RADAR_GRID,
    );
    // The outline of the whole map, the reference the blips sit on.
    if let (Some(top_left), Some(bottom_right)) = (
        project(
            bounds_min.0,
            bounds_min.1,
            bounds_min,
            bounds_max,
            layout.inner,
        ),
        project(
            bounds_max.0,
            bounds_max.1,
            bounds_min,
            bounds_max,
            layout.inner,
        ),
    ) {
        let outline_width = bottom_right.0 - top_left.0;
        let outline_height = bottom_right.1 - top_left.1;
        if outline_width > 0.0 && outline_height > 0.0 {
            shapes.border(
                top_left.0,
                top_left.1,
                outline_width,
                outline_height,
                RADAR_FRAME_THICKNESS,
                RADAR_GRID,
            );
        }
    }
    for point in radar.points() {
        let Some((blip_x, blip_y)) =
            project(point.x, point.z, bounds_min, bounds_max, layout.inner)
        else {
            continue;
        };
        let color = match point.kind {
            RadarKind::Teammate => RADAR_TEAMMATE,
            RadarKind::ConfirmedEnemy => RADAR_CONFIRMED_ENEMY,
        };
        let half = RADAR_BLIP_SIZE * 0.5;
        shapes.rect(
            blip_x - half,
            blip_y - half,
            RADAR_BLIP_SIZE,
            RADAR_BLIP_SIZE,
            color,
        );
    }
}

/// Whether `value` is strictly positive; a `NaN` is not, by IEEE comparison.
///
/// Written as a helper so the guards read as "is this a real size?" instead of
/// negated comparisons, which also keeps the `NaN` cases explicit (the same
/// helper of `draw2d`).
#[inline]
fn positive(value: f32) -> bool {
    value > 0.0
}

/// Position and size of an axis-aligned rectangle quad.
#[inline]
fn bounds(quad: Quad) -> (f32, f32, f32, f32) {
    let left = quad.corners[0][0];
    let top = quad.corners[0][1];
    (
        left,
        top,
        quad.corners[2][0] - left,
        quad.corners[2][1] - top,
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the layout coordinates are exact

    use super::*;
    use crate::renderer::hud::HudLayout;
    use openstrike_core::hud_state::{KillFeed, KILL_FEED_CAPACITY};

    #[test]
    fn the_radar_sits_in_the_top_left_corner_without_covering_the_hud() {
        for (width, height) in [(1280_u32, 720_u32), (1024, 768)] {
            let radar = RadarLayout::new(width, height);
            let hud = HudLayout::new(width, height);
            let (x, y, w, h) = bounds(radar.panel);
            assert_eq!((x, y), (HUD_MARGIN, HUD_MARGIN));
            assert_eq!((w, h), (RADAR_SIZE, RADAR_SIZE));
            assert_eq!(radar.panel.area(), RADAR_SIZE * RADAR_SIZE);
            // The inner rectangle is inside the panel and keeps a margin.
            let (ix, iy, iw, ih) = bounds(radar.inner);
            assert!(ix > x && iy > y);
            assert!((ix + iw) < x + w && (iy + ih) < y + h);
            assert!((iw - ih).abs() < 1e-3, "the drawing area is square");
            // It never covers the crosshair or the bottom panels.
            assert!(
                x + w < hud.centre.0,
                "the radar must stay left of the centre"
            );
            assert!(y + h < hud.centre.1, "the radar must stay above the centre");
            let (_, panel_top, _, _) = bounds(hud.health_panel);
            assert!(
                y + h < panel_top,
                "the radar must stay above the HUD panels"
            );
        }
    }

    #[test]
    fn a_small_drawable_shrinks_the_radar_instead_of_overflowing_it() {
        let tiny = RadarLayout::new(160, 160);
        let (x, y, w, h) = bounds(tiny.panel);
        assert!(w < RADAR_SIZE && h < RADAR_SIZE);
        assert_eq!((w, h), (w.min(h), w.min(h)));
        assert!(x + w <= 160.0 && y + h <= 160.0);
        let nothing = RadarLayout::new(0, 0);
        assert!(bounds(nothing.panel).2 <= 0.0);
    }

    #[test]
    fn the_map_centre_lands_in_the_centre_of_the_radar() {
        let layout = RadarLayout::new(1280, 720);
        let (ix, iy, iw, ih) = bounds(layout.inner);
        let centre = project(50.0, 50.0, (0.0, 0.0), (100.0, 100.0), layout.inner)
            .expect("the centre projects");
        assert!((centre.0 - iw.mul_add(0.5, ix)).abs() < 1e-3);
        assert!((centre.1 - ih.mul_add(0.5, iy)).abs() < 1e-3);
        // The four corners of a square map land on the four corners of the area.
        let top_left =
            project(0.0, 0.0, (0.0, 0.0), (100.0, 100.0), layout.inner).expect("top left");
        assert!((top_left.0 - ix).abs() < 1e-3);
        assert!((top_left.1 - iy).abs() < 1e-3);
        let bottom_right =
            project(100.0, 100.0, (0.0, 0.0), (100.0, 100.0), layout.inner).expect("bottom right");
        assert!((bottom_right.0 - (ix + iw)).abs() < 1e-3);
        assert!((bottom_right.1 - (iy + ih)).abs() < 1e-3);
        // +X is right and +Z is down: the map keeps the orientation of the world.
        let right = project(100.0, 50.0, (0.0, 0.0), (100.0, 100.0), layout.inner).expect("right");
        assert!(right.0 > centre.0 && (right.1 - centre.1).abs() < 1e-3);
    }

    #[test]
    fn a_wide_map_keeps_its_shape_in_the_radar() {
        let layout = RadarLayout::new(1280, 720);
        let (ix, _, iw, _) = bounds(layout.inner);
        // 200 × 100 units: the X axis fills the width, so the scale is
        // width / 200 and the Z axis covers only half of the height.
        let top = project(0.0, 0.0, (0.0, 0.0), (200.0, 100.0), layout.inner).expect("top left");
        let right =
            project(200.0, 0.0, (0.0, 0.0), (200.0, 100.0), layout.inner).expect("top right");
        let bottom =
            project(0.0, 100.0, (0.0, 0.0), (200.0, 100.0), layout.inner).expect("bottom left");
        assert!((top.0 - ix).abs() < 1e-3);
        assert!((right.0 - (ix + iw)).abs() < 1e-3);
        let world_width = right.0 - top.0;
        let world_depth = bottom.1 - top.1;
        assert!(world_width.mul_add(-0.5, world_depth).abs() < 1e-3);
    }

    #[test]
    fn a_stray_blip_is_clamped_inside_the_radar() {
        let layout = RadarLayout::new(1280, 720);
        let (ix, iy, iw, ih) = bounds(layout.inner);
        for (x, z) in [(-10_000.0_f32, -10_000.0_f32), (10_000.0, 10_000.0)] {
            let point = project(x, z, (0.0, 0.0), (100.0, 100.0), layout.inner)
                .expect("an outside point still projects");
            assert!((ix..=ix + iw).contains(&point.0));
            assert!((iy..=iy + ih).contains(&point.1));
        }
        // Broken inputs never produce a blip.
        assert!(project(f32::NAN, 0.0, (0.0, 0.0), (100.0, 100.0), layout.inner).is_none());
        assert!(project(0.0, f32::NAN, (0.0, 0.0), (100.0, 100.0), layout.inner).is_none());
        assert!(project(0.0, 0.0, (0.0, 0.0), (0.0, 0.0), layout.inner).is_none());
        assert!(project(0.0, 0.0, (0.0, 0.0), (100.0, 100.0), Quad::EMPTY).is_none());
    }

    #[test]
    fn the_kill_feed_stacks_down_from_the_top_right_corner() {
        let layout = KillFeedLayout::new(1280);
        assert_eq!(layout.right, 1280.0 - KILL_FEED_MARGIN);
        assert_eq!(layout.top, KILL_FEED_MARGIN);
        assert_eq!(row_y(&layout, 0), layout.top);
        assert_eq!(row_y(&layout, 1), layout.top + KILL_FEED_ROW);
        // Five rows stay in the top band of the screen, clear of the HUD row.
        let hud = HudLayout::new(1280, 720);
        assert!(row_y(&layout, KILL_FEED_CAPACITY - 1) + KILL_FEED_ROW < hud.centre.1);
        // A zero-width drawable cannot put the feed outside the viewport.
        assert_eq!(KillFeedLayout::new(0).right, 0.0);
    }

    #[test]
    fn a_kill_entry_fades_and_zero_alpha_hides_it() {
        let mut feed = KillFeed::new();
        feed.add("killer", "victim", "AK-47");
        let entry = feed.entry(0).expect("one entry");
        assert_eq!(entry.alpha(), 1.0);
        assert_eq!(fade(KILL_FEED_COLOR, entry.alpha()), KILL_FEED_COLOR);
        assert_eq!(
            fade(KILL_FEED_COLOR, 0.0),
            [
                KILL_FEED_COLOR[0],
                KILL_FEED_COLOR[1],
                KILL_FEED_COLOR[2],
                0.0
            ]
        );
        // A broken alpha hides the line instead of painting it at full opacity.
        assert_eq!(fade(KILL_FEED_COLOR, f32::NAN)[3], 0.0);
        assert_eq!(fade(KILL_FEED_COLOR, 2.0), KILL_FEED_COLOR);
    }
}
