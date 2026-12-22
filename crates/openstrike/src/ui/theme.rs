// Copyright (c) 2026 OpenStrike Project
// theme.rs is part of OpenStrike.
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

//! Shared look of every menu screen: one palette, one window frame and the
//! small geometry helpers, so the screens cannot drift apart.

// Pixel coordinates are far below 2^24 and the panels draw in whole pixels.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
// As in the screens: no FMA (`04_REFERENCIA_C99.md` §6), and `const` on
// helpers is not part of any contract.
#![allow(clippy::suboptimal_flops, clippy::missing_const_for_fn)]

use openstrike::renderer::draw2d::{rect_quad, Draw2d, Quad};
use openstrike::renderer::Renderer;

/// Window body.
pub const BG: [f32; 4] = [0.055, 0.063, 0.058, 0.95];
/// Window header and footer strips.
pub const BG_BAR: [f32; 4] = [0.025, 0.030, 0.027, 0.97];
/// Unselected rows, fields and cards.
pub const SURFACE: [f32; 4] = [0.11, 0.125, 0.11, 0.92];
/// Selected row, field or card.
pub const SURFACE_FOCUS: [f32; 4] = [0.80, 0.62, 0.22, 0.24];
/// Muted brass accent.
pub const ACCENT: [f32; 4] = [0.85, 0.68, 0.28, 1.0];
/// Thin separators and frames.
pub const LINE: [f32; 4] = [0.55, 0.60, 0.48, 0.30];
/// Main text.
pub const TEXT: [f32; 4] = [0.93, 0.94, 0.90, 1.0];
/// Secondary text.
pub const DIM: [f32; 4] = [0.58, 0.61, 0.54, 1.0];
/// Error text.
pub const ERROR: [f32; 4] = [0.96, 0.38, 0.28, 1.0];
/// Success text.
pub const OK: [f32; 4] = [0.55, 0.85, 0.40, 1.0];

/// Width of the centred window of the settings and multiplayer screens.
pub const WINDOW_WIDTH: f32 = 760.0;
/// Height of that window; it fits the smallest resolution (800×600).
pub const WINDOW_HEIGHT: f32 = 540.0;
/// Height of the window header.
pub const HEADER_HEIGHT: f32 = 68.0;
/// Height of the window footer.
pub const FOOTER_HEIGHT: f32 = 48.0;
/// Inner horizontal padding of the window.
pub const PADDING: f32 = 24.0;

/// Frame of the centred window.
#[must_use]
pub fn window_rect(width: u32, height: u32) -> Quad {
    let x = ((width as f32 - WINDOW_WIDTH) * 0.5).max(0.0).round();
    let y = ((height as f32 - WINDOW_HEIGHT) * 0.5).max(0.0).round();
    rect_quad(x, y, WINDOW_WIDTH, WINDOW_HEIGHT)
}

/// The BACK button in the footer of the window.
#[must_use]
pub fn back_rect(width: u32, height: u32) -> Quad {
    let (x, y, w, h) = bounds(window_rect(width, height));
    rect_quad(x + w - PADDING - 130.0, y + h - 40.0, 130.0, 32.0)
}

/// Dims the whole screen and paints the window with its BACK button.
pub fn window_shapes(shapes: &mut Draw2d, width: u32, height: u32) {
    let (x, y, w, h) = bounds(window_rect(width, height));
    shapes.rect(0.0, 0.0, width as f32, height as f32, [0.0, 0.0, 0.0, 0.55]);
    shapes.rect(x, y, w, h, BG);
    shapes.rect(x, y, w, HEADER_HEIGHT, BG_BAR);
    shapes.rect(x, y + h - FOOTER_HEIGHT, w, FOOTER_HEIGHT, BG_BAR);
    shapes.rect(x, y, w, 3.0, ACCENT);
    shapes.border(x, y, w, h, 1.0, LINE);
    let (bx, by, bw, bh) = bounds(back_rect(width, height));
    shapes.rect(bx, by, bw, bh, SURFACE);
    shapes.border(bx, by, bw, bh, 1.0, LINE);
}

/// Title, footer hint and BACK label of the window.
pub fn window_text(renderer: &mut Renderer, title: &str, hint: &str) {
    let (width, height) = renderer.size();
    let (x, y, _, h) = bounds(window_rect(width, height));
    let _ = renderer.draw_text_large(title, px(x + PADDING), px(y + 12.0), TEXT);
    let _ = renderer.draw_text(hint, px(x + PADDING), px(y + h - 36.0), DIM);
    centered(renderer, back_rect(width, height), "BACK", TEXT);
}

/// Draws one line of text centred in a quad.
pub fn centered(renderer: &mut Renderer, quad: Quad, text: &str, color: [f32; 4]) {
    let (x, y, w, h) = bounds(quad);
    let (text_w, text_h) = renderer.measure_text(text);
    let _ = renderer.draw_text(
        text,
        px(x + (w - text_w as f32) * 0.5),
        px(y + (h - text_h as f32) * 0.5),
        color,
    );
}

/// Position and size of an axis-aligned rectangle quad.
#[must_use]
pub fn bounds(quad: Quad) -> (f32, f32, f32, f32) {
    let left = quad.corners[0][0];
    let top = quad.corners[0][1];
    (
        left,
        top,
        quad.corners[2][0] - left,
        quad.corners[2][1] - top,
    )
}

/// Whether an axis-aligned quad contains the pointer, borders included.
#[must_use]
pub fn contains(quad: Quad, x: i32, y: i32) -> bool {
    let (left, top, width, height) = bounds(quad);
    let (x, y) = (x as f32, y as f32);
    x >= left && x <= left + width && y >= top && y <= top + height
}

/// Pixel index of a coordinate, rounded to the nearest pixel.
#[must_use]
pub fn px(value: f32) -> i32 {
    if value.is_finite() {
        value.round() as i32
    } else {
        0
    }
}
