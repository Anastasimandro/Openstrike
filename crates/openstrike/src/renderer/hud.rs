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
//! Look (restyled after `7b`): no full-width bar. Two floating translucent
//! panels sit in the bottom corners — health and armour on the left, each with
//! an icon, a number and a thin bar, the weapon and ammo on the right — with the
//! money in green-yellow above the left cluster, a green crosshair with a dark
//! outline, and the round phase at the top centre. Health and the magazine turn
//! red when they run low.
//!
//! One frame of the HUD costs **one** draw call for every panel, icon, bar, arm
//! and overlay, plus one per line of text that is already in the text cache, so
//! a full HUD stays around ten calls of the 150 of `AGENTS.md` §4. Nothing on
//! the steady-state path allocates: the numbers are formatted into [`FixedStr`]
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

use crate::renderer::draw2d::{rect_quad, Draw2d, Quad};
use crate::renderer::Renderer;

/// Distance of the panels from the screen edges, in pixels.
pub const HUD_MARGIN: f32 = 16.0;

/// Height of every bottom panel, in pixels.
pub const HUD_PANEL_HEIGHT: f32 = 48.0;

/// Width of the health and armour panels, in pixels.
pub const HUD_PANEL_WIDTH: f32 = 160.0;

/// Width of the weapon and ammo panel, in pixels.
pub const HUD_AMMO_PANEL_WIDTH: f32 = 210.0;

/// Gap between two panels of the left cluster, in pixels.
pub const HUD_PANEL_GAP: f32 = 8.0;

/// Width of the accent strip on the left edge of a panel, in pixels.
pub const HUD_ACCENT_WIDTH: f32 = 3.0;

/// Inner padding of a panel, in pixels.
pub const HUD_PADDING: f32 = 12.0;

/// Height of the thin health and armour bars, in pixels.
pub const HUD_BAR_HEIGHT: f32 = 6.0;

/// Side of the square icon box (cross and shield), in pixels.
pub const HUD_ICON_SIZE: f32 = 16.0;

/// Health at or below which the health readout turns red.
pub const HUD_LOW_HEALTH: u8 = 25;

/// Magazine at or below which the magazine number turns red.
pub const HUD_LOW_AMMO: u8 = 5;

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

/// Extra thickness of the dark outline behind a crosshair arm, in pixels.
pub const HUD_CROSSHAIR_OUTLINE: f32 = 2.0;

/// Text of the crouch indicator.
pub const HUD_CROUCH_LABEL: &str = "CROUCH";

/// Prefix of the reserve ammo line.
pub const HUD_RESERVE_PREFIX: &str = "/ ";

/// Longest money line the HUD builds: the `$` plus [`HUD_NUMBER_MAX`].
pub const HUD_MONEY_MAX: usize = HUD_NUMBER_MAX + 1;

/// Longest ammo line the HUD builds: two numbers and the `" / "` between them.
pub const HUD_AMMO_MAX: usize = HUD_NUMBER_MAX * 2 + 3;

/// Longest reserve line: the prefix plus one number.
pub const HUD_RESERVE_MAX: usize = HUD_NUMBER_MAX + 2;

/// Background of the panels: dark and translucent, the world shows through.
pub const HUD_PANEL_BG: [f32; 4] = [0.05, 0.06, 0.08, 0.62];

/// Accent strip of a panel and the normal fill of the health bar.
pub const HUD_ACCENT: [f32; 4] = [0.96, 0.96, 0.92, 1.0];

/// Accent, number and fill when health or the magazine run low.
pub const HUD_LOW: [f32; 4] = [0.93, 0.22, 0.16, 1.0];

/// Empty track behind a bar.
pub const HUD_TRACK: [f32; 4] = [1.0, 1.0, 1.0, 0.14];

/// Fill of the armour bar and colour of the shield icon.
pub const HUD_ARMOUR_FILL: [f32; 4] = [0.55, 0.75, 1.0, 1.0];

/// Money, in the green-yellow of CS:GO.
pub const HUD_MONEY: [f32; 4] = [0.66, 0.92, 0.30, 1.0];

/// Numbers and weapon name of the HUD.
pub const HUD_TEXT: [f32; 4] = [0.96, 0.96, 0.93, 1.0];

/// Reserve ammo, phase and crouch indicator.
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
/// rectangles are the **backgrounds**: the filled part of a bar is
/// [`crate::renderer::draw2d::bar_fill`] of the same rectangle, and the text
/// anchors are the top-left corners the text module draws from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudLayout {
    /// Drawable size the layout was built for, in pixels.
    pub size: (u32, u32),
    /// Health panel, bottom left.
    pub health_panel: Quad,
    /// Armour panel, right of the health panel.
    pub armour_panel: Quad,
    /// Weapon and ammo panel, bottom right.
    pub ammo_panel: Quad,
    /// Track of the health bar.
    pub health: Quad,
    /// Track of the armour bar.
    pub armour: Quad,
    /// Panel of the C4 indicator, bottom centre.
    pub bomb: Quad,
    /// Top-left corner of the health icon box.
    pub health_icon: (f32, f32),
    /// Top-left corner of the armour icon box.
    pub armour_icon: (f32, f32),
    /// Top-left corner of the health number.
    pub health_value: (f32, f32),
    /// Top-left corner of the armour number.
    pub armour_value: (f32, f32),
    /// Top-left corner of the money line, above the left cluster.
    pub money_text: (f32, f32),
    /// Top-left corner of the crouch indicator.
    pub crouch_text: (f32, f32),
    /// Top-left corner of the weapon name inside the ammo panel.
    pub weapon_text: (f32, f32),
    /// Top row of the ammo numbers inside the ammo panel.
    pub ammo_y: f32,
    /// Right edge the ammo numbers stop at.
    pub ammo_right: f32,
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
        // A drawable shorter than the panels keeps them at the top instead of
        // above the viewport, so a tiny window still draws something valid.
        let top = (height - HUD_MARGIN - HUD_PANEL_HEIGHT).max(0.0);
        let health_x = HUD_MARGIN;
        let armour_x = HUD_MARGIN + HUD_PANEL_WIDTH + HUD_PANEL_GAP;
        let ammo_x = (width - HUD_MARGIN - HUD_AMMO_PANEL_WIDTH).max(0.0);
        let bar_width = HUD_PANEL_WIDTH - HUD_PADDING * 2.0;
        let bar_y = top + 36.0;
        let value_dx = HUD_PADDING + HUD_ICON_SIZE + 10.0;
        let row = (top - 28.0).max(0.0);
        Self {
            size,
            health_panel: rect_quad(health_x, top, HUD_PANEL_WIDTH, HUD_PANEL_HEIGHT),
            armour_panel: rect_quad(armour_x, top, HUD_PANEL_WIDTH, HUD_PANEL_HEIGHT),
            ammo_panel: rect_quad(ammo_x, top, HUD_AMMO_PANEL_WIDTH, HUD_PANEL_HEIGHT),
            health: rect_quad(health_x + HUD_PADDING, bar_y, bar_width, HUD_BAR_HEIGHT),
            armour: rect_quad(armour_x + HUD_PADDING, bar_y, bar_width, HUD_BAR_HEIGHT),
            bomb: rect_quad(
                (width - HUD_BOMB_WIDTH) / 2.0,
                (top - HUD_BOMB_HEIGHT - 10.0).max(0.0),
                HUD_BOMB_WIDTH,
                HUD_BOMB_HEIGHT,
            ),
            health_icon: (health_x + HUD_PADDING, top + 9.0),
            armour_icon: (armour_x + HUD_PADDING, top + 9.0),
            health_value: (health_x + value_dx, top + 4.0),
            armour_value: (armour_x + value_dx, top + 4.0),
            money_text: (health_x + 2.0, row),
            crouch_text: (armour_x + 2.0, row),
            weapon_text: (ammo_x + HUD_PADDING, top + 12.0),
            ammo_y: top + 12.0,
            ammo_right: ammo_x + HUD_AMMO_PANEL_WIDTH - HUD_PADDING,
            phase_y: 10.0,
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

/// A panel: translucent background plus the accent strip on its left edge.
fn panel(shapes: &mut Draw2d, quad: Quad, accent: [f32; 4]) {
    let (x, y, w, h) = bounds(quad);
    shapes.rect(x, y, w, h, HUD_PANEL_BG);
    shapes.rect(x, y, HUD_ACCENT_WIDTH, h, accent);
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
    /// shape of the frame — panels, icons, bars, the crosshair, the C4 panel
    /// and the damage flash — shares one draw call; each text line is one more.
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
        let mut mag_text = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut money_text = FixedStr::<HUD_MONEY_MAX>::new();
        let mut reserve_text = FixedStr::<HUD_RESERVE_MAX>::new();
        let _ = format_i32(i32::from(state.hp), &mut hp_text);
        let _ = format_i32(i32::from(state.armour), &mut armour_text);
        let _ = format_i32(i32::from(state.ammo_mag), &mut mag_text);
        let money_text = money_line(state, &mut scratch, &mut money_text);
        let reserve_text = reserve_line(state, &mut scratch, &mut reserve_text);
        let phase_text = state.phase.label();
        // Only the lines that reach the screen are measured: `measure_text`
        // asks the font for a line it has not cached yet, which costs one
        // allocation, and the empty phase or the absent bomb would pay it on
        // every frame without drawing anything.
        let (mag_width, _) = measure(renderer, mag_text.as_str());
        let (reserve_width, _) = measure(renderer, reserve_text);
        let (phase_width, _) = measure(renderer, phase_text);
        let bomb_label = if state.bomb_active {
            HUD_BOMB_LABEL
        } else {
            ""
        };
        let (bomb_width, _) = measure(renderer, bomb_label);

        let low_health = health_is_low(state);
        let health_color = if low_health { HUD_LOW } else { HUD_ACCENT };
        let health_text_color = if low_health { HUD_LOW } else { HUD_TEXT };
        let mag_color = if ammo_is_low(state) {
            HUD_LOW
        } else {
            HUD_TEXT
        };
        let has_armour = state.armour_max > 0;

        self.quads = {
            let shapes = renderer.begin_2d();

            // Health: panel, cross, thin bar.
            panel(shapes, layout.health_panel, health_color);
            draw_cross(shapes, layout.health_icon, health_color);
            let (health_x, health_y, health_w, health_h) = bounds(layout.health);
            shapes.bar(
                health_x,
                health_y,
                health_w,
                health_h,
                state.health_fraction(),
                HUD_TRACK,
                health_color,
            );

            // `armour_max == 0` means the player has no armour system yet
            // (`8e`): the whole panel stays out instead of showing an empty
            // bar that would read as "armour broken".
            if has_armour {
                panel(shapes, layout.armour_panel, HUD_ARMOUR_FILL);
                draw_shield(shapes, layout.armour_icon, HUD_ARMOUR_FILL);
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

            // Weapon and ammo.
            let ammo_accent = if ammo_is_low(state) {
                HUD_LOW
            } else {
                HUD_ACCENT
            };
            panel(shapes, layout.ammo_panel, ammo_accent);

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

        line(
            renderer,
            hp_text.as_str(),
            layout.health_value,
            health_text_color,
        );
        if has_armour {
            line(
                renderer,
                armour_text.as_str(),
                layout.armour_value,
                HUD_TEXT,
            );
        }
        line(renderer, money_text, layout.money_text, HUD_MONEY);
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
            line(
                renderer,
                state.weapon.as_str(),
                layout.weapon_text,
                HUD_TEXT_DIM,
            );
        }
        let reserve_x = layout.ammo_right - reserve_width as f32;
        let mag_x = reserve_x - 8.0 - mag_width as f32;
        line(
            renderer,
            reserve_text,
            (reserve_x, layout.ammo_y),
            HUD_TEXT_DIM,
        );
        line(
            renderer,
            mag_text.as_str(),
            (mag_x, layout.ammo_y),
            mag_color,
        );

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
            // Both bars live inside their own panel.
            for (track, panel_quad) in [
                (layout.health, layout.health_panel),
                (layout.armour, layout.armour_panel),
            ] {
                let (x, y, tw, th) = bounds(track);
                let (qx, qy, qw, qh) = bounds(panel_quad);
                assert!(x >= qx + HUD_ACCENT_WIDTH && x + tw <= qx + qw);
                assert!(y >= qy && y + th <= qy + qh);
            }
            // The C4 panel floats above the panels, centred, below the crosshair.
            let (bx, by, bw, bh) = bounds(layout.bomb);
            assert_eq!(bx + bw / 2.0, w / 2.0);
            assert!(by + bh <= hy);
            assert!(by > layout.centre.1);
            // The money row is above the health panel, left aligned with it.
            assert!(layout.money_text.1 < hy);
            assert_eq!(layout.money_text.0, hx + 2.0);
            assert!(layout.phase_y < layout.centre.1);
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
        // The gap keeps the middle of the screen free for aiming, even with the
        // dark outline: half the outlined thickness is 2 px, the gap is 4 px.
        let half_outlined = (HUD_CROSSHAIR_THICKNESS + HUD_CROSSHAIR_OUTLINE) / 2.0;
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
    fn the_money_and_ammo_lines_are_built_on_the_stack() {
        let state = HudState::stub();
        let mut scratch = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut money = FixedStr::<HUD_MONEY_MAX>::new();
        let mut ammo = FixedStr::<HUD_AMMO_MAX>::new();
        let mut reserve = FixedStr::<HUD_RESERVE_MAX>::new();
        assert_eq!(money_line(&state, &mut scratch, &mut money), "$800");
        assert_eq!(ammo_line(&state, &mut scratch, &mut ammo), "30 / 90");
        assert_eq!(reserve_line(&state, &mut scratch, &mut reserve), "/ 90");
        // The buffers are reused: the next frame replaces the text.
        let mut empty = HudState::new();
        empty.money = 16_000;
        assert_eq!(money_line(&empty, &mut scratch, &mut money), "$16000");
        assert_eq!(ammo_line(&empty, &mut scratch, &mut ammo), "0 / 0");
        assert_eq!(reserve_line(&empty, &mut scratch, &mut reserve), "/ 0");
        // The widest lines still fit the fixed buffers.
        assert!(money.len() <= HUD_MONEY_MAX);
        assert!(ammo.len() <= HUD_AMMO_MAX);
        assert!(reserve.len() <= HUD_RESERVE_MAX);
    }

    #[test]
    fn the_text_anchors_stay_inside_their_panels() {
        let layout = layout();
        let (hx, hy, hw, hh) = bounds(layout.health_panel);
        // The number sits right of the icon and above the bar.
        assert!(layout.health_icon.0 + HUD_ICON_SIZE < layout.health_value.0);
        assert!(layout.health_value.0 < hx + hw);
        assert!(layout.health_value.1 >= hy && layout.health_value.1 < bounds(layout.health).1);
        let (ax, _, aw, _) = bounds(layout.armour_panel);
        assert!(layout.armour_value.0 > ax && layout.armour_value.0 < ax + aw);
        // The ammo numbers share one row and stop at the panel padding.
        let (px_, py, pw, ph) = bounds(layout.ammo_panel);
        assert!(layout.weapon_text.0 >= px_ && layout.ammo_right <= px_ + pw);
        assert!(layout.ammo_y >= py && layout.ammo_y < py + ph);
        assert_eq!(layout.weapon_text.1, layout.ammo_y);
        assert!(hy + hh > layout.ammo_y);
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
    fn pixels_are_rounded_and_never_panic() {
        assert_eq!(px(0.0), 0);
        assert_eq!(px(10.4), 10);
        assert_eq!(px(10.6), 11);
        assert_eq!(px(-3.2), -3);
        assert_eq!(px(f32::NAN), 0);
        assert_eq!(px(f32::INFINITY), 0);
    }
}
