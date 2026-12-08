// Copyright (c) 2026 OpenStrike Project
// hud.rs is part of OpenStrike.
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

//! The game HUD (`7b`): bottom bar, crosshair, damage flash and bomb indicator.
//!
//! The layer of `sistemas/07_HUD_MENUS_AJUSTES.md` §3 on top of the primitives
//! of `7a-2` ([`crate::renderer::draw2d`]) and the text of `7a-1`
//! ([`crate::renderer::text`]):
//!
//! ```text
//! HudState (core) → HudLayout (pixels) → one shape batch + a few cached lines
//! ```
//!
//! One frame of the HUD costs **one** draw call for every panel, bar, arm and
//! overlay, plus one per line of text that is already in the text cache, so a
//! full HUD stays around ten calls of the 150 of `AGENTS.md` §4. Nothing on the
//! steady-state path allocates: the numbers are formatted into [`FixedStr`]
//! buffers on the stack and the labels are stable strings the cache answers.
//!
//! The HUD **reads** the state and never writes it: health, money, ammo and the
//! round phase belong to `8e`, `10b`, `8a`/`8c` and `10a`. Until those exist the
//! game passes the documented placeholder of [`HudState::stub`], and the phase,
//! the bomb and the flash stay empty.

// The layout works in pixel coordinates far below 2^24, so both f32 conversions
// are exact, and the HUD draws in whole pixels by design.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
// Whether an accessor is `const` is not part of the `7b` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

use openstrike_core::fixed::FixedStr;
use openstrike_core::hud_state::{format_i32, HudState, HUD_NUMBER_MAX};

use crate::renderer::draw2d::{rect_quad, Quad};
use crate::renderer::Renderer;

/// Height of the bottom bar, in pixels, at every drawable size.
pub const HUD_BAR_HEIGHT: f32 = 84.0;

/// Distance of the bar content from the left and right edges, in pixels.
pub const HUD_MARGIN: f32 = 16.0;

/// Width of the health and armour bars, in pixels.
pub const HUD_BAR_WIDTH: f32 = 200.0;

/// Height of the health bar, in pixels.
pub const HUD_HEALTH_HEIGHT: f32 = 12.0;

/// Height of the armour bar, in pixels; thinner than the health one.
pub const HUD_ARMOUR_HEIGHT: f32 = 8.0;

/// Thickness of the frame line on top of the bar, in pixels.
pub const HUD_TOP_LINE: f32 = 2.0;

/// Horizontal position of the money and crouch column, as a fraction of the
/// drawable width: it scales with the window and never reaches the centre.
pub const HUD_COLUMN_FRACTION: f32 = 0.34;

/// Width of the C4 indicator panel, in pixels.
pub const HUD_BOMB_WIDTH: f32 = 66.0;

/// Height of the C4 indicator panel, in pixels.
pub const HUD_BOMB_HEIGHT: f32 = 26.0;

/// Text of the C4 indicator.
pub const HUD_BOMB_LABEL: &str = "C4";

/// Length of one crosshair arm, in pixels.
pub const HUD_CROSSHAIR_ARM: f32 = 7.0;

/// Thickness of a crosshair arm, in pixels.
pub const HUD_CROSSHAIR_THICKNESS: f32 = 2.0;

/// Text of the health row label.
pub const HUD_HEALTH_LABEL: &str = "HEALTH";

/// Text of the armour row label.
pub const HUD_ARMOUR_LABEL: &str = "ARMOUR";

/// Text of the crouch indicator.
pub const HUD_CROUCH_LABEL: &str = "CROUCH";

/// Longest money line the HUD builds: the `$` plus [`HUD_NUMBER_MAX`].
pub const HUD_MONEY_MAX: usize = HUD_NUMBER_MAX + 1;

/// Longest ammo line the HUD builds: two numbers and the `" / "` between them.
pub const HUD_AMMO_MAX: usize = HUD_NUMBER_MAX * 2 + 3;

/// Background of the bottom bar (`sistemas/07` §1: black and grey).
pub const HUD_BAR_BG: [f32; 4] = [0.07, 0.07, 0.09, 0.78];

/// Frame colour of the interface (`sistemas/07` §1: orange).
pub const HUD_FRAME: [f32; 4] = [0.95, 0.45, 0.10, 1.0];

/// Empty track behind a bar.
pub const HUD_TRACK: [f32; 4] = [0.03, 0.03, 0.04, 1.0];

/// Fill of the health bar.
pub const HUD_HEALTH_FILL: [f32; 4] = [0.86, 0.30, 0.16, 1.0];

/// Fill of the armour bar.
pub const HUD_ARMOUR_FILL: [f32; 4] = [0.38, 0.60, 0.95, 1.0];

/// Numbers and weapon name of the HUD.
pub const HUD_TEXT: [f32; 4] = [0.93, 0.92, 0.90, 1.0];

/// Row labels, phase and crouch indicator.
pub const HUD_TEXT_DIM: [f32; 4] = [0.62, 0.62, 0.66, 1.0];

/// Colour of the crosshair arms.
pub const HUD_CROSSHAIR_COLOR: [f32; 4] = [0.95, 0.95, 0.92, 1.0];

/// Background of the C4 indicator panel.
pub const HUD_BOMB_BG: [f32; 4] = [0.28, 0.03, 0.03, 0.92];

/// Frame and text of the C4 indicator.
pub const HUD_BOMB_FRAME: [f32; 4] = [0.90, 0.16, 0.16, 1.0];

/// Base colour of the damage flash; its alpha comes from the state timer.
pub const HUD_FLASH_RGB: [f32; 3] = [0.62, 0.02, 0.02];

/// Pixel layout of one HUD frame, computed from the drawable size.
///
/// Every coordinate is anchored to the bottom-left or bottom-right corner of the
/// viewport and the bar keeps a fixed pixel height, so the same layout lands on
/// the same pixels at 1280×720 and at 1024×768 (`sistemas/07` §1). The
/// rectangles are the **backgrounds**: the filled part of a bar is
/// [`crate::renderer::draw2d::bar_fill`] of the same rectangle, and the text
/// anchors are the top-left corners the text module draws from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudLayout {
    /// Drawable size the layout was built for, in pixels.
    pub size: (u32, u32),
    /// Background of the bottom bar.
    pub bar: Quad,
    /// Track of the health bar.
    pub health: Quad,
    /// Track of the armour bar.
    pub armour: Quad,
    /// Panel of the C4 indicator, above the bar.
    pub bomb: Quad,
    /// Top-left corner of the health row label.
    pub health_label: (f32, f32),
    /// Top-left corner of the health number.
    pub health_value: (f32, f32),
    /// Top-left corner of the armour row label.
    pub armour_label: (f32, f32),
    /// Top-left corner of the armour number.
    pub armour_value: (f32, f32),
    /// Top-left corner of the money line.
    pub money_text: (f32, f32),
    /// Top-left corner of the crouch indicator.
    pub crouch_text: (f32, f32),
    /// Top row of the right-aligned weapon name.
    pub weapon_y: f32,
    /// Top row of the right-aligned ammo line.
    pub ammo_y: f32,
    /// Right edge the right-aligned lines stop at.
    pub right_edge: f32,
    /// Top row of the round phase label, which the caller centres.
    pub phase_y: f32,
    /// Centre of the screen, where the crosshair sits.
    pub centre: (f32, f32),
}

impl HudLayout {
    /// Builds the layout of a drawable of `width`×`height` pixels.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let size = (width.max(1), height.max(1));
        let width = size.0 as f32;
        let height = size.1 as f32;
        // A drawable shorter than the bar keeps it at the top instead of above
        // the viewport, so a tiny window still draws something valid.
        let top = (height - HUD_BAR_HEIGHT).max(0.0);
        let left = HUD_MARGIN;
        let value_x = left + HUD_BAR_WIDTH + 8.0;
        let column = width * HUD_COLUMN_FRACTION;
        Self {
            size,
            bar: rect_quad(0.0, top, width, HUD_BAR_HEIGHT),
            health: rect_quad(left, top + 28.0, HUD_BAR_WIDTH, HUD_HEALTH_HEIGHT),
            armour: rect_quad(left, top + 70.0, HUD_BAR_WIDTH, HUD_ARMOUR_HEIGHT),
            bomb: rect_quad(
                (width - HUD_BOMB_WIDTH) / 2.0,
                top - HUD_BOMB_HEIGHT - 10.0,
                HUD_BOMB_WIDTH,
                HUD_BOMB_HEIGHT,
            ),
            health_label: (left, top + 2.0),
            health_value: (value_x, top + 2.0),
            armour_label: (left, top + 44.0),
            armour_value: (value_x, top + 44.0),
            money_text: (column, top + 4.0),
            crouch_text: (column, top + 34.0),
            weapon_y: top + 4.0,
            ammo_y: top + 34.0,
            right_edge: width - HUD_MARGIN,
            phase_y: top + 34.0,
            centre: (width * 0.5, height * 0.5),
        }
    }
}

/// The four arms of the crosshair as segments: up, down, left and right.
///
/// `gap` is the distance from the centre to the inner end of an arm, in pixels;
/// an arm is [`HUD_CROSSHAIR_ARM`] long and [`HUD_CROSSHAIR_THICKNESS`] wide, and
/// the caller strokes each segment with
/// [`crate::renderer::draw2d::Draw2d::line`]. A negative or non-finite gap is
/// treated as zero, so the crosshair can never be drawn inside out.
#[must_use]
pub fn crosshair_arms(centre: (f32, f32), gap: f32) -> [[f32; 4]; 4] {
    let gap = if gap.is_finite() { gap.max(0.0) } else { 0.0 };
    let (cx, cy) = centre;
    let inner = gap;
    let outer = gap + HUD_CROSSHAIR_ARM;
    [
        [cx, cy - inner, cx, cy - outer],
        [cx, cy + inner, cx, cy + outer],
        [cx - inner, cy, cx - outer, cy],
        [cx + inner, cy, cx + outer, cy],
    ]
}

/// Builds the money line of `state` (`"$800"`) into `out`.
///
/// `scratch` is the caller's number buffer: the formatter of the core crate
/// writes there and `out` only receives the finished line, so the steady-state
/// path allocates nothing (`04_REFERENCIA_C99.md` §7).
pub fn money_line<'out>(
    state: &HudState,
    scratch: &mut FixedStr<HUD_NUMBER_MAX>,
    out: &'out mut FixedStr<HUD_MONEY_MAX>,
) -> &'out str {
    out.clear();
    let _ = out.push_char('$');
    let _ = out.push_str(format_i32(i32::from(state.money), scratch));
    out.as_str()
}

/// Builds the ammo line of `state` (`"30 / 90"`) into `out`.
pub fn ammo_line<'out>(
    state: &HudState,
    scratch: &mut FixedStr<HUD_NUMBER_MAX>,
    out: &'out mut FixedStr<HUD_AMMO_MAX>,
) -> &'out str {
    out.clear();
    let _ = format_i32(i32::from(state.ammo_mag), scratch);
    let _ = out.push_str(scratch.as_str());
    let _ = out.push_str(" / ");
    let _ = format_i32(i32::from(state.ammo_reserve), scratch);
    let _ = out.push_str(scratch.as_str());
    out.as_str()
}

/// The HUD of one frame: draws the state and keeps no game state of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hud {
    /// Draw calls the last [`Hud::draw`] issued (one batch plus the text lines).
    draw_calls: u32,
    /// Quads the last [`Hud::draw`] appended to the shape batch.
    quads: u32,
}

impl Hud {
    /// A HUD that has not drawn yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            draw_calls: 0,
            quads: 0,
        }
    }

    /// Draws one frame of the HUD over the world frame of `renderer`.
    ///
    /// Call it **after** [`Renderer::draw_frame`], which owns the clear of the
    /// frame; the batch selects the 2D state and `end_2d` restores the world
    /// state, exactly as the shape and text layers of `7a-1`/`7a-2` do. Every
    /// shape of the frame — bar, both tracks, the crosshair, the C4 panel and
    /// the damage flash — shares one draw call; each text line is one more.
    /// Returns the draw calls of this HUD frame.
    #[allow(clippy::too_many_lines)] // the draw order is the layout contract
    pub fn draw(&mut self, renderer: &mut Renderer, state: &HudState) -> u32 {
        let (width, height) = renderer.size();
        let layout = HudLayout::new(width, height);
        let calls_before = renderer.draw_calls();

        // The lines are built and measured before the batch: `begin_2d` borrows
        // the renderer mutably, and a right-aligned or centred line needs its
        // width first.
        let mut scratch = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut hp_text = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut armour_text = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut money_text = FixedStr::<HUD_MONEY_MAX>::new();
        let mut ammo_text = FixedStr::<HUD_AMMO_MAX>::new();
        let _ = format_i32(i32::from(state.hp), &mut hp_text);
        let _ = format_i32(i32::from(state.armour), &mut armour_text);
        let money_text = money_line(state, &mut scratch, &mut money_text);
        let ammo_text = ammo_line(state, &mut scratch, &mut ammo_text);
        let phase_text = state.phase.label();
        // Only the lines that reach the screen are measured: `measure_text`
        // asks the font for a line it has not cached yet, which costs one
        // allocation, and the empty phase or the absent bomb would pay it on
        // every frame without drawing anything.
        let (weapon_width, _) = measure(renderer, state.weapon.as_str());
        let (ammo_width, _) = measure(renderer, ammo_text);
        let (phase_width, _) = measure(renderer, phase_text);
        let bomb_label = if state.bomb_active {
            HUD_BOMB_LABEL
        } else {
            ""
        };
        let (bomb_width, _) = measure(renderer, bomb_label);

        self.quads = {
            let shapes = renderer.begin_2d();
            let (bar_x, bar_y, bar_w, bar_h) = bounds(layout.bar);
            shapes.rect(bar_x, bar_y, bar_w, bar_h, HUD_BAR_BG);
            shapes.rect(bar_x, bar_y, bar_w, HUD_TOP_LINE, HUD_FRAME);

            let (health_x, health_y, health_w, health_h) = bounds(layout.health);
            shapes.bar(
                health_x,
                health_y,
                health_w,
                health_h,
                state.health_fraction(),
                HUD_TRACK,
                HUD_HEALTH_FILL,
            );
            // `armour_max == 0` means the player has no armour system yet
            // (`8e`): the row and its track stay out instead of showing an
            // empty bar that would read as "armour broken".
            if state.armour_max > 0 {
                let (armour_x, armour_y, armour_w, armour_h) = bounds(layout.armour);
                shapes.bar(
                    armour_x,
                    armour_y,
                    armour_w,
                    armour_h,
                    state.armour_fraction(),
                    HUD_TRACK,
                    HUD_ARMOUR_FILL,
                );
            }

            for arm in crosshair_arms(layout.centre, state.crosshair.gap()) {
                shapes.line(
                    arm[0],
                    arm[1],
                    arm[2],
                    arm[3],
                    HUD_CROSSHAIR_THICKNESS,
                    HUD_CROSSHAIR_COLOR,
                );
            }

            if state.bomb_active {
                let (bomb_x, bomb_y, bomb_w, bomb_h) = bounds(layout.bomb);
                shapes.rect(bomb_x, bomb_y, bomb_w, bomb_h, HUD_BOMB_BG);
                shapes.border(bomb_x, bomb_y, bomb_w, bomb_h, 2.0, HUD_BOMB_FRAME);
            }

            // The flash is the top layer of the batch, so it covers the bar as
            // well; the text is drawn after it and stays readable.
            let alpha = state.flash.alpha();
            if alpha > 0.0 {
                let (width, height) = (layout.size.0 as f32, layout.size.1 as f32);
                shapes.rect(
                    0.0,
                    0.0,
                    width,
                    height,
                    [HUD_FLASH_RGB[0], HUD_FLASH_RGB[1], HUD_FLASH_RGB[2], alpha],
                );
            }
            shapes.quad_count()
        };
        renderer.end_2d();

        line(
            renderer,
            HUD_HEALTH_LABEL,
            layout.health_label,
            HUD_TEXT_DIM,
        );
        line(renderer, hp_text.as_str(), layout.health_value, HUD_TEXT);
        line(
            renderer,
            HUD_ARMOUR_LABEL,
            layout.armour_label,
            HUD_TEXT_DIM,
        );
        line(
            renderer,
            armour_text.as_str(),
            layout.armour_value,
            HUD_TEXT,
        );
        line(renderer, money_text, layout.money_text, HUD_TEXT);
        if state.crouched {
            line(renderer, HUD_CROUCH_LABEL, layout.crouch_text, HUD_TEXT_DIM);
        }
        if !phase_text.is_empty() {
            let x = (width as f32 - phase_width as f32) / 2.0;
            line(renderer, phase_text, (x, layout.phase_y), HUD_TEXT_DIM);
        }
        if state.bomb_active {
            let (bomb_x, bomb_y, bomb_w, _) = bounds(layout.bomb);
            let x = bomb_x + (bomb_w - bomb_width as f32) / 2.0;
            line(renderer, HUD_BOMB_LABEL, (x, bomb_y + 4.0), HUD_BOMB_FRAME);
        }
        if !state.weapon.is_empty() {
            let x = layout.right_edge - weapon_width as f32;
            line(
                renderer,
                state.weapon.as_str(),
                (x, layout.weapon_y),
                HUD_TEXT,
            );
        }
        let x = layout.right_edge - ammo_width as f32;
        line(renderer, ammo_text, (x, layout.ammo_y), HUD_TEXT);

        self.draw_calls = renderer.draw_calls().saturating_sub(calls_before);
        self.draw_calls
    }

    /// Draw calls the last [`Hud::draw`] issued.
    #[must_use]
    pub fn draw_calls(&self) -> u32 {
        self.draw_calls
    }

    /// Quads the last [`Hud::draw`] appended to the shape batch.
    #[must_use]
    pub fn quads(&self) -> u32 {
        self.quads
    }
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

/// Size of a line the HUD is about to draw, or `(0, 0)` when there is none.
///
/// [`Renderer::measure_text`] asks the font for a line it has not cached yet,
/// and the font allocates per query, so the lines the HUD skips (an empty phase
/// or a bomb that is not planted) are not measured at all.
fn measure(renderer: &Renderer, text: &str) -> (u32, u32) {
    if text.is_empty() {
        (0, 0)
    } else {
        renderer.measure_text(text)
    }
}

/// Draws one line of text at a pixel anchor; an empty line costs nothing.
fn line(renderer: &mut Renderer, text: &str, anchor: (f32, f32), color: [f32; 4]) -> bool {
    if text.is_empty() {
        return false;
    }
    renderer.draw_text(text, px(anchor.0), px(anchor.1), color)
}

/// Pixel index of a coordinate, rounded to the nearest pixel.
#[inline]
fn px(value: f32) -> i32 {
    if value.is_finite() {
        value.round() as i32
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the layout coordinates are exact

    use super::*;
    use crate::renderer::draw2d::{bar_fill, line_quad};
    use openstrike_core::hud_state::{Crosshair, HUD_FLASH_TICKS};

    fn layout() -> HudLayout {
        HudLayout::new(1280, 720)
    }

    #[test]
    fn the_bar_sits_on_the_bottom_edge_at_both_sizes() {
        for (width, height) in [(1280_u32, 720_u32), (1024, 768)] {
            let layout = HudLayout::new(width, height);
            let (x, y, w, h) = bounds(layout.bar);
            assert_eq!(x, 0.0);
            assert_eq!(w, width as f32);
            assert_eq!(h, HUD_BAR_HEIGHT);
            assert_eq!(y + h, height as f32, "the bar must touch the bottom");
            assert_eq!(layout.centre, (width as f32 * 0.5, height as f32 * 0.5));
            assert_eq!(layout.right_edge, width as f32 - HUD_MARGIN);
            // Both bar tracks live inside the bar, above its bottom edge.
            for track in [layout.health, layout.armour] {
                let (x, y, _, h) = bounds(track);
                assert!(x >= HUD_MARGIN);
                assert!(x + HUD_BAR_WIDTH <= width as f32 - HUD_MARGIN);
                assert!(y >= layout.bar.corners[0][1]);
                assert!(y + h <= height as f32);
            }
            // The two rows do not overlap on screen.
            let health_bottom = bounds(layout.health).1 + HUD_HEALTH_HEIGHT;
            assert!(bounds(layout.armour).1 > health_bottom);
            // The C4 panel floats above the bar, never over the crosshair.
            let (_, bomb_y, _, bomb_h) = bounds(layout.bomb);
            assert!(bomb_y + bomb_h <= layout.bar.corners[0][1]);
            assert!(bomb_y > layout.centre.1);
            // The money column stays left of the centre and inside the bar.
            assert!(layout.money_text.0 > HUD_MARGIN);
            assert!(layout.money_text.0 < width as f32 * 0.5);
        }
    }

    #[test]
    fn the_health_fill_follows_the_fraction() {
        let layout = layout();
        let (x, y, w, h) = bounds(layout.health);
        let half = bar_fill(x, y, w, h, 0.5).expect("half a bar");
        assert_eq!(bounds(half).0, x);
        assert!((bounds(half).2 - w / 2.0).abs() < 1e-3);
        assert!((bounds(half).3 - h).abs() < 1e-3);
        // An empty bar draws no fill at all, a full one covers the track.
        assert!(bar_fill(x, y, w, h, 0.0).is_none());
        let full = bar_fill(x, y, w, h, 1.0).expect("a full bar");
        assert!((bounds(full).2 - w).abs() < 1e-3);
    }

    #[test]
    fn the_crosshair_opens_around_the_centre_without_covering_it() {
        let layout = layout();
        let (cx, cy) = layout.centre;
        let closed = crosshair_arms(layout.centre, 4.0);
        // Up: from four pixels above the centre to eleven above it.
        assert_eq!(closed[0], [cx, cy - 4.0, cx, cy - 11.0]);
        assert_eq!(closed[1], [cx, cy + 4.0, cx, cy + 11.0]);
        assert_eq!(closed[2], [cx - 4.0, cy, cx - 11.0, cy]);
        assert_eq!(closed[3], [cx + 4.0, cy, cx + 11.0, cy]);
        // Each arm is a real quad, and the centre stays clear.
        for arm in closed {
            let quad = line_quad(arm[0], arm[1], arm[2], arm[3], HUD_CROSSHAIR_THICKNESS);
            assert!(quad.is_some(), "an arm must be a drawable segment");
        }
        // The gap keeps the middle of the screen free for aiming: no arm comes
        // closer to the centre than the gap, in either axis.
        assert!(closed[0][3] <= cy - 4.0, "the upper arm must stop above");
        assert!(closed[1][1] >= cy + 4.0, "the lower arm must stop below");
        assert!(
            closed[2][2] <= cx - 4.0,
            "the left arm must stop on its side"
        );
        assert!(
            closed[3][0] >= cx + 4.0,
            "the right arm must stop on its side"
        );
        for arm in closed {
            assert!(
                line_quad(arm[0], arm[1], arm[2], arm[3], HUD_CROSSHAIR_THICKNESS).is_some(),
                "every arm must stay a drawable segment"
            );
        }
        // An open crosshair moves outwards by exactly the extra gap.
        let open = crosshair_arms(layout.centre, 20.0);
        assert_eq!(open[0], [cx, cy - 20.0, cx, cy - 27.0]);
        // A broken gap never inverts the arms.
        let broken = crosshair_arms(layout.centre, f32::NAN);
        assert_eq!(broken[0][1], cy);
        let negative = crosshair_arms(layout.centre, -5.0);
        assert_eq!(negative[0][1], cy);
    }

    #[test]
    fn the_money_and_ammo_lines_are_built_on_the_stack() {
        let state = HudState::stub();
        let mut scratch = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut money = FixedStr::<HUD_MONEY_MAX>::new();
        let mut ammo = FixedStr::<HUD_AMMO_MAX>::new();
        assert_eq!(money_line(&state, &mut scratch, &mut money), "$800");
        assert_eq!(ammo_line(&state, &mut scratch, &mut ammo), "30 / 90");
        // The buffers are reused: the next frame replaces the text.
        let mut empty = HudState::new();
        empty.money = 16_000;
        assert_eq!(money_line(&empty, &mut scratch, &mut money), "$16000");
        assert_eq!(ammo_line(&empty, &mut scratch, &mut ammo), "0 / 0");
        // The widest line still fits the fixed buffers.
        assert!(money.len() <= HUD_MONEY_MAX);
        assert!(ammo.len() <= HUD_AMMO_MAX);
    }

    #[test]
    fn the_layout_keeps_the_labels_on_their_rows() {
        let layout = layout();
        let health_top = bounds(layout.health).1;
        let armour_top = bounds(layout.armour).1;
        assert_eq!(layout.health_label.0, HUD_MARGIN);
        assert!(layout.health_label.1 < health_top);
        assert!(layout.armour_label.1 < armour_top);
        assert!(layout.armour_label.1 > health_top);
        // The numbers sit beside their row, inside the bar.
        assert_eq!(layout.health_value.0, HUD_MARGIN + HUD_BAR_WIDTH + 8.0);
        assert!(layout.health_value.0 < layout.money_text.0);
        // The right-aligned lines share the right edge and differ in row.
        assert!(layout.weapon_y < layout.ammo_y);
        assert!(layout.right_edge > layout.money_text.0);
    }

    #[test]
    fn the_flash_alpha_comes_from_the_timer() {
        let mut state = HudState::stub();
        assert_eq!(state.flash.alpha(), 0.0);
        state.hurt(40);
        assert!(state.flash.alpha() > 0.0);
        for _ in 0..HUD_FLASH_TICKS {
            state.tick(0.0, false);
        }
        assert_eq!(
            state.flash.alpha(),
            0.0,
            "the flash must be gone after its {HUD_FLASH_TICKS} ticks"
        );
        // The crosshair of the same tick count is back at its resting gap.
        assert_eq!(state.crosshair.gap(), Crosshair::new().gap());
    }

    #[test]
    fn pixels_are_rounded_and_never_panic() {
        assert_eq!(px(0.0), 0);
        assert_eq!(px(10.4), 10);
        assert_eq!(px(10.6), 11);
        assert_eq!(px(-3.2), -3);
        assert_eq!(px(f32::NAN), 0);
        assert_eq!(px(f32::INFINITY), 0);
    }
}
