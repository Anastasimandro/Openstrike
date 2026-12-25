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

//! The game HUD (`7b`): CS:GO-style panels, crosshair, damage flash and bomb
//! indicator.
//!
//! The layer of `sistemas/07_HUD_MENUS_AJUSTES.md` §3 on top of the primitives
//! of `7a-2` ([`crate::renderer::draw2d`]) and the text of `7a-1`
//! ([`crate::renderer::text`]):
//!
//! ```text
//! HudState (core) → HudLayout (pixels) → one shape batch + a few cached lines
//! ```
//!
//! Look (professional pass after `7b`): flat, dark translucent panels with a
//! one-pixel highlight on top, in the two bottom corners. Health and armour sit
//! on the left, each with an icon and a **large** number; the ammunition sits on
//! the right with a bullet icon, the magazine in large figures and the reserve
//! small beside it. Instead of a fat bar every panel carries a thin progress
//! line along its bottom edge. The money and the weapon name float in a row of
//! small text above the panels, the round phase sits in a pill at the top
//! centre and the crosshair is green with a dark outline. Health and the
//! magazine turn red when they run low.
//!
//! The big figures come from a second font instance, the bold face of Rajdhani
//! at [`crate::renderer::text::FONT_LARGE_POINT_SIZE`].
//!
//! `7c-1` adds the team radar in the top-left corner
//! ([`crate::renderer::radar`]) and the kill feed in the top-right one. The
//! radar joins the same shape batch; the feed costs one extra text line per
//! entry still on screen, at most five.
//!
//! One frame of the HUD costs **one** draw call for every panel, icon, line, arm
//! and overlay, plus one per line of text that is already in the text cache
//! so a full HUD stays around ten calls of the 150 of
//! `AGENTS.md` §4, plus at most five lines of kill feed. Nothing on the
//! steady-state path allocates: the numbers and the kill lines are built into
//! [`FixedStr`] buffers on the stack and the labels are stable strings the cache
//! answers.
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
use openstrike_core::hud_state::{
    format_i32, format_timer, score_line, HudPhase, HudState, HUD_NUMBER_MAX, HUD_SCORE_MAX,
    HUD_TIMER_MAX, KILL_FEED_CAPACITY, KILL_LINE_MAX,
};

use crate::renderer::draw2d::{rect_quad, Draw2d, Quad};
use crate::renderer::radar::{self, KillFeedLayout, RadarLayout, KILL_FEED_COLOR};
use crate::renderer::Renderer;

/// Distance of the panels from the screen edges, in pixels.
pub const HUD_MARGIN: f32 = 20.0;

/// Height of every bottom panel, in pixels.
pub const HUD_PANEL_HEIGHT: f32 = 60.0;

/// Width of the health and armour panels, in pixels.
pub const HUD_PANEL_WIDTH: f32 = 140.0;

/// Width of the ammunition panel, in pixels.
pub const HUD_AMMO_PANEL_WIDTH: f32 = 190.0;

/// Gap between two panels of the left cluster, in pixels.
pub const HUD_PANEL_GAP: f32 = 6.0;

/// Height of the progress line along the bottom of a panel, in pixels.
pub const HUD_LINE_HEIGHT: f32 = 3.0;

/// Height of the one-pixel highlight on the top edge of a panel.
pub const HUD_EDGE_HEIGHT: f32 = 1.0;

/// Inner padding of a panel, in pixels.
pub const HUD_PADDING: f32 = 14.0;

/// Gap between an icon and the number beside it, in pixels.
pub const HUD_ICON_GAP: f32 = 10.0;

/// Side of the square icon box (cross, shield and bullet), in pixels.
pub const HUD_ICON_SIZE: f32 = 16.0;

/// Gap between the row of small text and the panels below it, in pixels.
pub const HUD_ROW_GAP: f32 = 6.0;

/// Health at or below which the health readout turns red.
pub const HUD_LOW_HEALTH: u8 = 25;

/// Magazine at or below which the magazine number turns red.
pub const HUD_LOW_AMMO: u8 = 5;

/// Width of the C4 indicator panel, in pixels.
pub const HUD_BOMB_WIDTH: f32 = 66.0;

/// Height of the C4 indicator panel, in pixels (label and bomb timer).
pub const HUD_BOMB_HEIGHT: f32 = 56.0;

/// Top row of the C4 label inside its panel, in pixels.
pub const HUD_BOMB_LABEL_Y: f32 = 4.0;

/// Top row of the bomb timer inside its panel, in pixels.
pub const HUD_BOMB_TIMER_Y: f32 = 30.0;

/// Top row of the round timer, under the phase pill, in pixels.
pub const HUD_TIMER_Y: f32 = 42.0;

/// Top row of the CT/T score line, under the round timer, in pixels.
pub const HUD_SCORE_Y: f32 = 68.0;

/// Text of the C4 indicator.
pub const HUD_BOMB_LABEL: &str = "C4";

/// Length of one crosshair arm, in pixels.
pub const HUD_CROSSHAIR_ARM: f32 = 7.0;

/// Thickness of a crosshair arm, in pixels.
pub const HUD_CROSSHAIR_THICKNESS: f32 = 2.0;

/// Extra thickness of the dark outline behind a crosshair arm, in pixels.
pub const HUD_CROSSHAIR_OUTLINE: f32 = 2.0;

/// Text of the crouch indicator.
pub const HUD_CROUCH_LABEL: &str = "CROUCH";

/// Prefix of the reserve ammo line.
pub const HUD_RESERVE_PREFIX: &str = "/ ";

/// Horizontal padding of the round phase pill, in pixels.
pub const HUD_PILL_PADDING: f32 = 16.0;

/// Vertical padding of the round phase pill, in pixels.
pub const HUD_PILL_PADDING_Y: f32 = 3.0;

/// Longest money line the HUD builds: the `$` plus [`HUD_NUMBER_MAX`].
pub const HUD_MONEY_MAX: usize = HUD_NUMBER_MAX + 1;

/// Longest reserve line: the prefix plus one number.
pub const HUD_RESERVE_MAX: usize = HUD_NUMBER_MAX + 2;

/// Background of the panels: dark and translucent, the world shows through.
pub const HUD_PANEL_BG: [f32; 4] = [0.04, 0.05, 0.07, 0.58];

/// One-pixel highlight along the top edge of a panel.
pub const HUD_PANEL_EDGE: [f32; 4] = [1.0, 1.0, 1.0, 0.10];

/// Icon and progress line of the health panel in the normal state.
pub const HUD_ACCENT: [f32; 4] = [0.96, 0.96, 0.92, 1.0];

/// Icon, number and line when health or the magazine run low.
pub const HUD_LOW: [f32; 4] = [0.93, 0.22, 0.16, 1.0];

/// Empty track behind a progress line.
pub const HUD_TRACK: [f32; 4] = [1.0, 1.0, 1.0, 0.12];

/// Progress line of the armour panel and colour of the shield icon.
pub const HUD_ARMOUR_FILL: [f32; 4] = [0.55, 0.75, 1.0, 1.0];

/// Money, in the green-yellow of CS:GO.
pub const HUD_MONEY: [f32; 4] = [0.66, 0.92, 0.30, 1.0];

/// Numbers of the HUD.
pub const HUD_TEXT: [f32; 4] = [0.96, 0.96, 0.93, 1.0];

/// Reserve ammo, weapon name, phase and crouch indicator.
pub const HUD_TEXT_DIM: [f32; 4] = [0.66, 0.67, 0.70, 1.0];

/// Colour of the crosshair arms.
pub const HUD_CROSSHAIR_COLOR: [f32; 4] = [0.25, 1.0, 0.35, 1.0];

/// Dark outline that keeps the crosshair readable on any wall.
pub const HUD_CROSSHAIR_SHADOW: [f32; 4] = [0.0, 0.0, 0.0, 0.65];

/// Background of the C4 indicator panel.
pub const HUD_BOMB_BG: [f32; 4] = [0.28, 0.03, 0.03, 0.92];

/// Frame and text of the C4 indicator.
pub const HUD_BOMB_FRAME: [f32; 4] = [0.90, 0.16, 0.16, 1.0];

/// Base colour of the damage flash; its alpha comes from the state timer.
pub const HUD_FLASH_RGB: [f32; 3] = [0.62, 0.02, 0.02];

/// Pixel layout of one HUD frame, computed from the drawable size.
///
/// Every coordinate is anchored to the bottom-left, bottom-right or top-centre
/// of the viewport and the panels keep a fixed pixel size, so the same layout
/// lands on the same pixels at 1280×720 and at 1024×768 (`sistemas/07` §1). The
/// rectangles are the **backgrounds**: the filled part of a progress line is
/// [`crate::renderer::draw2d::bar_fill`] of the same rectangle. The text
/// anchors are the top-left corners the text module draws from, except where a
/// field says the caller aligns the line: the height of a line depends on the
/// font, so the caller centres the numbers vertically with [`centred_top`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudLayout {
    /// Drawable size the layout was built for, in pixels.
    pub size: (u32, u32),
    /// Health panel, bottom left.
    pub health_panel: Quad,
    /// Armour panel, right of the health panel.
    pub armour_panel: Quad,
    /// Ammunition panel, bottom right.
    pub ammo_panel: Quad,
    /// Track of the health progress line, along the bottom of its panel.
    pub health: Quad,
    /// Track of the armour progress line.
    pub armour: Quad,
    /// Panel of the C4 indicator, bottom centre.
    pub bomb: Quad,
    /// Top-left corner of the health icon box.
    pub health_icon: (f32, f32),
    /// Top-left corner of the armour icon box.
    pub armour_icon: (f32, f32),
    /// Top-left corner of the bullet icon box.
    pub ammo_icon: (f32, f32),
    /// Left edge of the health number; the caller centres it vertically.
    pub health_value_x: f32,
    /// Left edge of the armour number; the caller centres it vertically.
    pub armour_value_x: f32,
    /// Top-left corner of the money line, above the left cluster.
    pub money_text: (f32, f32),
    /// Top-left corner of the crouch indicator.
    pub crouch_text: (f32, f32),
    /// Right edge and top row of the weapon name, above the ammunition panel.
    pub weapon_anchor: (f32, f32),
    /// Right edge the ammo numbers stop at.
    pub ammo_right: f32,
    /// Top row of the round phase pill.
    pub phase_y: f32,
    /// Top row of the round timer, under the phase pill.
    pub timer_y: f32,
    /// Top row of the CT/T score line, under the timer.
    pub score_y: f32,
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
        // A drawable shorter than the panels keeps them at the top instead of
        // above the viewport, so a tiny window still draws something valid.
        let top = (height - HUD_MARGIN - HUD_PANEL_HEIGHT).max(0.0);
        let health_x = HUD_MARGIN;
        let armour_x = HUD_MARGIN + HUD_PANEL_WIDTH + HUD_PANEL_GAP;
        let ammo_x = (width - HUD_MARGIN - HUD_AMMO_PANEL_WIDTH).max(0.0);
        let line_y = top + HUD_PANEL_HEIGHT - HUD_LINE_HEIGHT;
        let icon_y = top + (HUD_PANEL_HEIGHT - HUD_LINE_HEIGHT - HUD_ICON_SIZE) / 2.0;
        let value_dx = HUD_PADDING + HUD_ICON_SIZE + HUD_ICON_GAP;
        let row = (top - HUD_ROW_GAP - 24.0).max(0.0);
        Self {
            size,
            health_panel: rect_quad(health_x, top, HUD_PANEL_WIDTH, HUD_PANEL_HEIGHT),
            armour_panel: rect_quad(armour_x, top, HUD_PANEL_WIDTH, HUD_PANEL_HEIGHT),
            ammo_panel: rect_quad(ammo_x, top, HUD_AMMO_PANEL_WIDTH, HUD_PANEL_HEIGHT),
            health: rect_quad(health_x, line_y, HUD_PANEL_WIDTH, HUD_LINE_HEIGHT),
            armour: rect_quad(armour_x, line_y, HUD_PANEL_WIDTH, HUD_LINE_HEIGHT),
            bomb: rect_quad(
                (width - HUD_BOMB_WIDTH) / 2.0,
                (top - HUD_BOMB_HEIGHT - 10.0).max(0.0),
                HUD_BOMB_WIDTH,
                HUD_BOMB_HEIGHT,
            ),
            health_icon: (health_x + HUD_PADDING, icon_y),
            armour_icon: (armour_x + HUD_PADDING, icon_y),
            ammo_icon: (ammo_x + HUD_PADDING, icon_y),
            health_value_x: health_x + value_dx,
            armour_value_x: armour_x + value_dx,
            money_text: (health_x + 2.0, row),
            crouch_text: (armour_x + 2.0, row),
            weapon_anchor: (ammo_x + HUD_AMMO_PANEL_WIDTH - 2.0, row),
            ammo_right: ammo_x + HUD_AMMO_PANEL_WIDTH - HUD_PADDING,
            phase_y: 10.0,
            timer_y: HUD_TIMER_Y,
            score_y: HUD_SCORE_Y,
            centre: (width * 0.5, height * 0.5),
        }
    }
}

/// Top row that centres a line of `text_height` pixels in the body of `panel`,
/// the part above the progress line.
#[must_use]
pub fn centred_top(panel: Quad, text_height: u32) -> f32 {
    let (_, top, _, height) = bounds(panel);
    top + (height - HUD_LINE_HEIGHT - text_height as f32) / 2.0
}

/// Top row of a small line that shares the baseline of a large one.
///
/// A font keeps roughly the same share of its line height below the baseline at
/// any size, so lining the lines up proportionally puts the digits of the small
/// reserve on the baseline of the big magazine.
#[must_use]
pub fn shared_baseline_top(big_top: f32, big_height: u32, small_height: u32) -> f32 {
    0.8_f32.mul_add(big_height as f32 - small_height as f32, big_top)
}

/// Colour of the marker of a hit.
const HUD_HIT_COLOR: [f32; 3] = [1.0, 1.0, 1.0];
/// Colour of the marker of a kill.
const HUD_KILL_COLOR: [f32; 3] = [1.0, 0.2, 0.15];
/// Distance from the centre to the inner end of the hit marker, in pixels.
const HUD_HIT_MARKER_INNER: f32 = 6.0;
/// Length of each stroke of the hit marker, in pixels.
const HUD_HIT_MARKER_LENGTH: f32 = 7.0;
/// Length of each stroke of the kill marker, in pixels.
const HUD_KILL_MARKER_LENGTH: f32 = 11.0;
/// How far the marker starts outwards before it settles, in pixels.
const HUD_HIT_MARKER_POP: f32 = 4.0;

/// The four diagonal strokes of the hit marker, as `[x0, y0, x1, y1]`.
fn hit_marker_arms(centre: (f32, f32), inner: f32, length: f32) -> [[f32; 4]; 4] {
    let (cx, cy) = centre;
    let outer = inner + length;
    [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(dx, dy): (f32, f32)| {
        [
            dx.mul_add(inner, cx),
            dy.mul_add(inner, cy),
            dx.mul_add(outer, cx),
            dy.mul_add(outer, cy),
        ]
    })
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

/// Builds the reserve line of `state` (`"/ 90"`) into `out`.
pub fn reserve_line<'out>(
    state: &HudState,
    scratch: &mut FixedStr<HUD_NUMBER_MAX>,
    out: &'out mut FixedStr<HUD_RESERVE_MAX>,
) -> &'out str {
    out.clear();
    let _ = out.push_str(HUD_RESERVE_PREFIX);
    let _ = out.push_str(format_i32(i32::from(state.ammo_reserve), scratch));
    out.as_str()
}

/// Whether the health readout is in the red zone.
#[inline]
#[must_use]
pub fn health_is_low(state: &HudState) -> bool {
    state.hp <= HUD_LOW_HEALTH
}

/// Whether the magazine number is in the red zone.
#[inline]
#[must_use]
pub fn ammo_is_low(state: &HudState) -> bool {
    !state.weapon.is_empty() && state.ammo_mag <= HUD_LOW_AMMO
}

/// A panel: translucent background plus the one-pixel highlight on its top edge.
fn panel(shapes: &mut Draw2d, quad: Quad) {
    let (x, y, w, h) = bounds(quad);
    shapes.rect(x, y, w, h, HUD_PANEL_BG);
    shapes.rect(x, y, w, HUD_EDGE_HEIGHT, HUD_PANEL_EDGE);
}

/// The health cross: two bars, in the box whose corner is `(x, y)`.
fn draw_cross(shapes: &mut Draw2d, (x, y): (f32, f32), color: [f32; 4]) {
    shapes.rect(x, y + 6.0, HUD_ICON_SIZE, 4.0, color);
    shapes.rect(x + 6.0, y, 4.0, HUD_ICON_SIZE, color);
}

/// The armour shield: a wide top that narrows to a point, in the box at `(x, y)`.
fn draw_shield(shapes: &mut Draw2d, (x, y): (f32, f32), color: [f32; 4]) {
    shapes.rect(x, y, HUD_ICON_SIZE, 8.0, color);
    shapes.rect(x + 2.0, y + 8.0, HUD_ICON_SIZE - 4.0, 4.0, color);
    shapes.rect(x + 5.0, y + 12.0, HUD_ICON_SIZE - 10.0, 4.0, color);
}

/// The ammunition icon: an upright bullet with a tip, a body and a rim.
fn draw_bullet(shapes: &mut Draw2d, (x, y): (f32, f32), color: [f32; 4]) {
    shapes.rect(x + 5.0, y, 6.0, 3.0, color);
    shapes.rect(x + 4.0, y + 3.0, 8.0, 2.0, color);
    shapes.rect(x + 4.0, y + 5.0, 8.0, 8.0, color);
    shapes.rect(x + 3.0, y + 14.0, 10.0, 2.0, color);
}

/// A progress line: the track plus the filled part for `fraction`.
fn progress(shapes: &mut Draw2d, track: Quad, fraction: f32, color: [f32; 4]) {
    let (x, y, w, h) = bounds(track);
    shapes.bar(x, y, w, h, fraction, HUD_TRACK, color);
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
    /// shape of the frame — panels, icons, lines, the crosshair, the pill, the
    /// C4 panel and the damage flash — shares one draw call; each text line is
    /// one more. Returns the draw calls of this HUD
    /// frame.
    #[allow(clippy::too_many_lines)] // the draw order is the layout contract
    pub fn draw(&mut self, renderer: &mut Renderer, state: &HudState) -> u32 {
        let (width, height) = renderer.size();
        let layout = HudLayout::new(width, height);
        let calls_before = renderer.draw_calls();

        // The lines are built and measured before the batch: `begin_2d` borrows
        // the renderer mutably, and a right-aligned or centred line needs its
        // size first.
        let mut scratch = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut hp_text = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut armour_text = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut mag_text = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut money_text = FixedStr::<HUD_MONEY_MAX>::new();
        let mut reserve_text = FixedStr::<HUD_RESERVE_MAX>::new();
        let _ = format_i32(i32::from(state.hp), &mut hp_text);
        let _ = format_i32(i32::from(state.armour), &mut armour_text);
        let _ = format_i32(i32::from(state.ammo_mag), &mut mag_text);
        let money_text = money_line(state, &mut scratch, &mut money_text);
        let reserve_text = reserve_line(state, &mut scratch, &mut reserve_text);
        let phase_text = state.phase.label();
        // Round timer and score (`7c-2`): only while a round system reports a
        // phase, so the placeholder HUD of `7b` keeps its old cost.
        let show_round = state.phase != HudPhase::None;
        let mut timer_buffer = FixedStr::<HUD_TIMER_MAX>::new();
        let mut score_buffer = FixedStr::<HUD_SCORE_MAX>::new();
        let mut bomb_timer_buffer = FixedStr::<HUD_TIMER_MAX>::new();
        let timer_text = if show_round {
            format_timer(state.round_ticks_left, &mut timer_buffer)
        } else {
            ""
        };
        let score_text = if show_round {
            score_line(state, &mut scratch, &mut score_buffer)
        } else {
            ""
        };
        let bomb_timer_text = if state.bomb_active {
            format_timer(state.bomb_ticks_left, &mut bomb_timer_buffer)
        } else {
            ""
        };
        // Kill feed: at most five lines, built and measured on the stack. Only
        // the entries still on screen are built, so the font is never measured
        // for a line that would not be drawn.
        let mut feed_lines = [FixedStr::<KILL_LINE_MAX>::new(); KILL_FEED_CAPACITY];
        let mut feed_widths = [0_u32; KILL_FEED_CAPACITY];
        let mut feed_alphas = [0.0_f32; KILL_FEED_CAPACITY];
        let mut feed_count = 0_usize;
        for index in 0..state.kill_feed.len() {
            if feed_count >= KILL_FEED_CAPACITY {
                break;
            }
            let Some(entry) = state.kill_feed.entry(index) else {
                continue;
            };
            if !entry.is_active() {
                continue;
            }
            let text = entry.line(&mut feed_lines[feed_count]);
            feed_widths[feed_count] = renderer.measure_text(text).0;
            feed_alphas[feed_count] = entry.alpha();
            feed_count += 1;
        }
        let radar_layout = RadarLayout::new(width, height);
        let feed_layout = KillFeedLayout::new(width);
        let has_weapon = !state.weapon.is_empty();
        let has_armour = state.armour_max > 0;
        // Only the lines that reach the screen are measured: `measure_text`
        // asks the font for a line it has not cached yet, which costs one
        // allocation, and an absent weapon, phase or bomb would pay it on every
        // frame without drawing anything.
        let (_, big_height) = measure_large(renderer, hp_text.as_str());
        let (_, small_height) = measure(renderer, money_text);
        let (mag_width, mag_height) = if has_weapon {
            measure_large(renderer, mag_text.as_str())
        } else {
            (0, 0)
        };
        let (reserve_width, _) = if has_weapon {
            measure(renderer, reserve_text)
        } else {
            (0, 0)
        };
        let (weapon_width, _) = if has_weapon {
            measure(renderer, state.weapon.as_str())
        } else {
            (0, 0)
        };
        let (phase_width, _) = measure(renderer, phase_text);
        let (timer_width, _) = measure(renderer, timer_text);
        let (score_width, _) = measure(renderer, score_text);
        let bomb_label = if state.bomb_active {
            HUD_BOMB_LABEL
        } else {
            ""
        };
        let (bomb_width, _) = measure(renderer, bomb_label);
        let (bomb_timer_width, _) = measure(renderer, bomb_timer_text);

        let low_health = health_is_low(state);
        let health_color = if low_health { HUD_LOW } else { HUD_ACCENT };
        let health_text_color = if low_health { HUD_LOW } else { HUD_TEXT };
        let low_ammo = ammo_is_low(state);
        let ammo_color = if low_ammo { HUD_LOW } else { HUD_TEXT };
        let ammo_icon_color = if low_ammo { HUD_LOW } else { HUD_ACCENT };

        self.quads = {
            let shapes = renderer.begin_2d();

            // Health: panel, cross, thin progress line.
            panel(shapes, layout.health_panel);
            draw_cross(shapes, layout.health_icon, health_color);
            progress(shapes, layout.health, state.health_fraction(), health_color);

            // `armour_max == 0` means the player has no armour system yet
            // (`8e`): the whole panel stays out instead of showing an empty
            // line that would read as "armour broken".
            if has_armour {
                panel(shapes, layout.armour_panel);
                draw_shield(shapes, layout.armour_icon, HUD_ARMOUR_FILL);
                progress(
                    shapes,
                    layout.armour,
                    state.armour_fraction(),
                    HUD_ARMOUR_FILL,
                );
            }

            // Ammunition: only while a weapon is in hand.
            if has_weapon {
                panel(shapes, layout.ammo_panel);
                draw_bullet(shapes, layout.ammo_icon, ammo_icon_color);
            }

            // Team radar: panel, grid, map outline and the blips of the state.
            radar::draw_radar(shapes, &radar_layout, &state.radar);

            // Round phase pill at the top centre.
            if phase_width > 0 {
                let pill_width = HUD_PILL_PADDING.mul_add(2.0, phase_width as f32);
                let pill_height = HUD_PILL_PADDING_Y.mul_add(2.0, small_height as f32);
                let pill_x = (layout.size.0 as f32 - pill_width) / 2.0;
                shapes.rect(
                    pill_x,
                    layout.phase_y,
                    pill_width,
                    pill_height,
                    HUD_PANEL_BG,
                );
                shapes.rect(
                    pill_x,
                    layout.phase_y,
                    pill_width,
                    HUD_EDGE_HEIGHT,
                    HUD_PANEL_EDGE,
                );
            }

            // Crosshair: a dark outline first, the coloured arms on top.
            let arms = crosshair_arms(layout.centre, state.crosshair.gap());
            for arm in arms {
                shapes.line(
                    arm[0],
                    arm[1],
                    arm[2],
                    arm[3],
                    HUD_CROSSHAIR_THICKNESS + HUD_CROSSHAIR_OUTLINE,
                    HUD_CROSSHAIR_SHADOW,
                );
            }
            for arm in arms {
                shapes.line(
                    arm[0],
                    arm[1],
                    arm[2],
                    arm[3],
                    HUD_CROSSHAIR_THICKNESS,
                    HUD_CROSSHAIR_COLOR,
                );
            }

            if state.hit_marker.visible() {
                let marker = state.hit_marker;
                let life = marker.life();
                let (rgb, length) = if marker.is_kill() {
                    (HUD_KILL_COLOR, HUD_KILL_MARKER_LENGTH)
                } else {
                    (HUD_HIT_COLOR, HUD_HIT_MARKER_LENGTH)
                };
                // Starts wide, snaps in, then fades during the second half.
                let pop = ((life - 0.7) / 0.3).max(0.0) * HUD_HIT_MARKER_POP;
                let alpha = (life * 2.0).min(1.0);
                let arms = hit_marker_arms(layout.centre, HUD_HIT_MARKER_INNER + pop, length);
                let mut shadow = HUD_CROSSHAIR_SHADOW;
                shadow[3] *= alpha;
                for arm in arms {
                    shapes.line(
                        arm[0],
                        arm[1],
                        arm[2],
                        arm[3],
                        HUD_CROSSHAIR_THICKNESS + HUD_CROSSHAIR_OUTLINE,
                        shadow,
                    );
                }
                for arm in arms {
                    shapes.line(
                        arm[0],
                        arm[1],
                        arm[2],
                        arm[3],
                        HUD_CROSSHAIR_THICKNESS,
                        [rgb[0], rgb[1], rgb[2], alpha],
                    );
                }
            }

            if state.bomb_active {
                let (bomb_x, bomb_y, bomb_w, bomb_h) = bounds(layout.bomb);
                shapes.rect(bomb_x, bomb_y, bomb_w, bomb_h, HUD_BOMB_BG);
                shapes.border(bomb_x, bomb_y, bomb_w, bomb_h, 2.0, HUD_BOMB_FRAME);
            }

            // The flash is the top layer of the batch, so it covers the panels
            // as well; the text is drawn after it and stays readable.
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

        // Large figures: health, armour and the magazine.
        let health_y = centred_top(layout.health_panel, big_height);
        figure(
            renderer,
            hp_text.as_str(),
            (layout.health_value_x, health_y),
            health_text_color,
        );
        if has_armour {
            figure(
                renderer,
                armour_text.as_str(),
                (layout.armour_value_x, health_y),
                HUD_TEXT,
            );
        }
        if has_weapon {
            let mag_y = centred_top(layout.ammo_panel, mag_height);
            let reserve_x = layout.ammo_right - reserve_width as f32;
            let mag_x = reserve_x - 8.0 - mag_width as f32;
            figure(renderer, mag_text.as_str(), (mag_x, mag_y), ammo_color);
            let reserve_y = shared_baseline_top(mag_y, mag_height, small_height);
            line(renderer, reserve_text, (reserve_x, reserve_y), HUD_TEXT_DIM);
        }

        // Small text: the row above the panels, the phase and the C4 label.
        line(renderer, money_text, layout.money_text, HUD_MONEY);
        if state.crouched {
            line(renderer, HUD_CROUCH_LABEL, layout.crouch_text, HUD_TEXT_DIM);
        }
        if has_weapon {
            let x = layout.weapon_anchor.0 - weapon_width as f32;
            line(
                renderer,
                state.weapon.as_str(),
                (x, layout.weapon_anchor.1),
                HUD_TEXT_DIM,
            );
        }
        if phase_width > 0 {
            let x = (width as f32 - phase_width as f32) / 2.0;
            line(
                renderer,
                phase_text,
                (x, layout.phase_y + HUD_PILL_PADDING_Y),
                HUD_TEXT_DIM,
            );
        }
        if timer_width > 0 {
            let x = (width as f32 - timer_width as f32) / 2.0;
            line(renderer, timer_text, (x, layout.timer_y), HUD_TEXT);
        }
        if score_width > 0 {
            let x = (width as f32 - score_width as f32) / 2.0;
            line(renderer, score_text, (x, layout.score_y), HUD_TEXT);
        }
        if state.bomb_active {
            let (bomb_x, bomb_y, bomb_w, _) = bounds(layout.bomb);
            let x = bomb_x + (bomb_w - bomb_width as f32) / 2.0;
            line(
                renderer,
                HUD_BOMB_LABEL,
                (x, bomb_y + HUD_BOMB_LABEL_Y),
                HUD_BOMB_FRAME,
            );
            if bomb_timer_width > 0 {
                let timer_x = bomb_x + (bomb_w - bomb_timer_width as f32) / 2.0;
                line(
                    renderer,
                    bomb_timer_text,
                    (timer_x, bomb_y + HUD_BOMB_TIMER_Y),
                    HUD_BOMB_FRAME,
                );
            }
        }

        // Kill feed: right-aligned from the newest entry down, each line faded
        // by its own timer.
        for index in 0..feed_count {
            let x = feed_layout.right - feed_widths[index] as f32;
            let y = radar::row_y(&feed_layout, index);
            line(
                renderer,
                feed_lines[index].as_str(),
                (x, y),
                radar::fade(KILL_FEED_COLOR, feed_alphas[index]),
            );
        }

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

/// [`measure`] for the large font.
fn measure_large(renderer: &Renderer, text: &str) -> (u32, u32) {
    if text.is_empty() {
        (0, 0)
    } else {
        renderer.measure_text_large(text)
    }
}

/// Draws one line of text at a pixel anchor; an empty line costs nothing.
fn line(renderer: &mut Renderer, text: &str, anchor: (f32, f32), color: [f32; 4]) -> bool {
    if text.is_empty() {
        return false;
    }
    renderer.draw_text(text, px(anchor.0), px(anchor.1), color)
}

/// Draws one large figure with the bold face; an empty line costs nothing.
fn figure(renderer: &mut Renderer, text: &str, anchor: (f32, f32), color: [f32; 4]) -> bool {
    if text.is_empty() {
        return false;
    }
    renderer.draw_text_large(text, px(anchor.0), px(anchor.1), color)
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
    fn the_panels_sit_on_the_bottom_corners_at_both_sizes() {
        for (width, height) in [(1280_u32, 720_u32), (1024, 768)] {
            let layout = HudLayout::new(width, height);
            let (w, h) = (width as f32, height as f32);
            let (hx, hy, hw, hh) = bounds(layout.health_panel);
            assert_eq!(hx, HUD_MARGIN);
            assert_eq!(hy + hh, h - HUD_MARGIN, "the panel keeps its bottom margin");
            assert_eq!((hw, hh), (HUD_PANEL_WIDTH, HUD_PANEL_HEIGHT));
            let (ax, ay, aw, ah) = bounds(layout.armour_panel);
            assert_eq!(ax, hx + hw + HUD_PANEL_GAP, "armour sits right of health");
            assert_eq!(ay, hy);
            assert_eq!((aw, ah), (HUD_PANEL_WIDTH, HUD_PANEL_HEIGHT));
            let (px_, py, pw, ph) = bounds(layout.ammo_panel);
            assert_eq!(px_ + pw, w - HUD_MARGIN, "ammo hugs the right margin");
            assert_eq!(py + ph, h - HUD_MARGIN);
            assert_eq!(layout.centre, (w * 0.5, h * 0.5));
            // The two clusters never meet, and neither reaches the crosshair.
            assert!(ax + aw < px_);
            assert!(hy > layout.centre.1);
            // Each progress line is the bottom edge of its own panel.
            for (track, panel_quad) in [
                (layout.health, layout.health_panel),
                (layout.armour, layout.armour_panel),
            ] {
                let (x, y, tw, th) = bounds(track);
                let (qx, qy, qw, qh) = bounds(panel_quad);
                assert_eq!((x, tw), (qx, qw));
                assert_eq!(th, HUD_LINE_HEIGHT);
                assert_eq!(y + th, qy + qh);
            }
            // The C4 panel floats above the panels, centred, below the crosshair.
            let (bx, by, bw, bh) = bounds(layout.bomb);
            assert_eq!(bx + bw / 2.0, w / 2.0);
            assert!(by + bh <= hy);
            assert!(by > layout.centre.1);
            // The row of small text is above the panels: money on the left,
            // the weapon name on the right.
            assert!(layout.money_text.1 < hy);
            assert_eq!(layout.money_text.0, hx + 2.0);
            assert_eq!(layout.weapon_anchor.1, layout.money_text.1);
            assert!(layout.weapon_anchor.0 <= px_ + pw);
            assert!(layout.phase_y < layout.centre.1);
        }
    }

    #[test]
    fn the_progress_line_follows_the_fraction() {
        let layout = layout();
        let (x, y, w, h) = bounds(layout.health);
        let half = bar_fill(x, y, w, h, 0.5).expect("half a line");
        assert_eq!(bounds(half).0, x);
        assert!((bounds(half).2 - w / 2.0).abs() < 1e-3);
        assert!((bounds(half).3 - h).abs() < 1e-3);
        // An empty line draws no fill at all, a full one covers the track.
        assert!(bar_fill(x, y, w, h, 0.0).is_none());
        let full = bar_fill(x, y, w, h, 1.0).expect("a full line");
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
        // The gap keeps the middle of the screen free for aiming, even with the
        // dark outline: half the outlined thickness is 2 px, the gap is 4 px.
        let half_outlined = f32::midpoint(HUD_CROSSHAIR_THICKNESS, HUD_CROSSHAIR_OUTLINE);
        assert!(half_outlined < 4.0);
        for arm in closed {
            for thickness in [
                HUD_CROSSHAIR_THICKNESS,
                HUD_CROSSHAIR_THICKNESS + HUD_CROSSHAIR_OUTLINE,
            ] {
                assert!(
                    line_quad(arm[0], arm[1], arm[2], arm[3], thickness).is_some(),
                    "every arm must stay a drawable segment"
                );
            }
        }
        assert!(closed[0][3] <= cy - 4.0, "the upper arm must stop above");
        assert!(closed[1][1] >= cy + 4.0, "the lower arm must stop below");
        assert!(closed[2][2] <= cx - 4.0, "the left arm must stop aside");
        assert!(closed[3][0] >= cx + 4.0, "the right arm must stop aside");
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
    fn the_money_and_reserve_lines_are_built_on_the_stack() {
        let state = HudState::stub();
        let mut scratch = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut money = FixedStr::<HUD_MONEY_MAX>::new();
        let mut reserve = FixedStr::<HUD_RESERVE_MAX>::new();
        assert_eq!(money_line(&state, &mut scratch, &mut money), "$800");
        assert_eq!(reserve_line(&state, &mut scratch, &mut reserve), "/ 90");
        // The buffers are reused: the next frame replaces the text.
        let mut empty = HudState::new();
        empty.money = 16_000;
        assert_eq!(money_line(&empty, &mut scratch, &mut money), "$16000");
        assert_eq!(reserve_line(&empty, &mut scratch, &mut reserve), "/ 0");
        // The widest lines still fit the fixed buffers.
        assert!(money.len() <= HUD_MONEY_MAX);
        assert!(reserve.len() <= HUD_RESERVE_MAX);
    }

    #[test]
    fn the_anchors_keep_icons_and_numbers_inside_their_panels() {
        let layout = layout();
        let (hx, hy, hw, hh) = bounds(layout.health_panel);
        // The icon sits left of the number, both inside the panel, and the icon
        // is centred in the body above the progress line.
        assert!(layout.health_icon.0 + HUD_ICON_SIZE < layout.health_value_x);
        assert!(layout.health_value_x < hx + hw);
        assert!(layout.health_icon.1 >= hy);
        assert!(layout.health_icon.1 + HUD_ICON_SIZE <= hy + hh - HUD_LINE_HEIGHT);
        let (ax, _, aw, _) = bounds(layout.armour_panel);
        assert!(layout.armour_icon.0 > ax && layout.armour_value_x < ax + aw);
        assert_eq!(layout.armour_icon.1, layout.health_icon.1);
        // The bullet and the ammo numbers share the ammunition panel.
        let (px_, _, pw, _) = bounds(layout.ammo_panel);
        assert!(layout.ammo_icon.0 >= px_);
        assert!(layout.ammo_icon.0 + HUD_ICON_SIZE < layout.ammo_right);
        assert!(layout.ammo_right <= px_ + pw);
    }

    #[test]
    fn large_figures_are_centred_above_the_progress_line() {
        let layout = layout();
        let (_, top, _, height) = bounds(layout.health_panel);
        // A 50 px line leaves the same margin above and below, line excluded.
        let y = centred_top(layout.health_panel, 50);
        let above = y - top;
        let below = (top + height - HUD_LINE_HEIGHT) - (y + 50.0);
        assert!((above - below).abs() < 1e-3);
        assert!(above >= 0.0, "a line that fits never leaves the panel");
        // The small reserve shares the baseline of the big magazine: its top
        // is below the big top, and its bottom does not pass the big bottom.
        let reserve = shared_baseline_top(y, 50, 25);
        assert!(reserve > y);
        assert!(reserve + 25.0 <= y + 50.0 + 1e-3);
        // Same height, same top.
        assert_eq!(shared_baseline_top(y, 30, 30), y);
    }

    #[test]
    fn health_and_ammo_turn_red_when_they_run_low() {
        let mut state = HudState::stub();
        assert!(!health_is_low(&state));
        assert!(!ammo_is_low(&state));
        state.hp = HUD_LOW_HEALTH;
        assert!(health_is_low(&state));
        state.hp = HUD_LOW_HEALTH + 1;
        assert!(!health_is_low(&state));
        state.ammo_mag = HUD_LOW_AMMO;
        assert!(ammo_is_low(&state));
        state.ammo_mag = HUD_LOW_AMMO + 1;
        assert!(!ammo_is_low(&state));
        // No weapon, no low-ammo warning.
        let empty = HudState::new();
        assert!(!ammo_is_low(&empty));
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
    fn the_round_rows_sit_between_the_phase_pill_and_the_centre() {
        let layout = layout();
        assert!(layout.phase_y < layout.timer_y);
        assert!(layout.timer_y < layout.score_y);
        assert!(layout.score_y < layout.centre.1);
        // The C4 panel fits its label and its timer above the bottom panels.
        let (_, by, _, bh) = bounds(layout.bomb);
        assert!(by + HUD_BOMB_LABEL_Y + 20.0 <= by + HUD_BOMB_TIMER_Y);
        assert!(HUD_BOMB_TIMER_Y + 20.0 <= bh);
        assert!(by + bh <= bounds(layout.health_panel).1);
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
