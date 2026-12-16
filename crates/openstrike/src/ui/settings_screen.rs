// Copyright (c) 2026 OpenStrike Project
// settings_screen.rs is part of OpenStrike.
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

//! The settings screen of task `11`: a panel over the game with six tabs
//! (video, audio, mouse, keys, crosshair and network) built on the 2D shapes
//! of `7a-2` and the text of `7a-1`, in the style of the buy menu of `10b`.
//!
//! The screen **edits** a [`Settings`] value; the caller owns saving and the
//! application of the values (window size, volumes, bindings). The panel is
//! one shape batch plus one cached text line per title, tab and row, and the
//! lines are built into [`FixedStr`] buffers on the stack, so an open screen
//! allocates nothing per frame.

// The layout works in pixel coordinates far below 2^24, so both f32
// conversions are exact, and the screen draws in whole pixels by design.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
// Whether an accessor is `const` is not part of the `11` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

use openstrike_core::fixed::FixedStr;
use openstrike_core::settings::{
    Action, CrosshairStyle, Key, Settings, MAX_CROSSHAIR_SIZE, MAX_SENSITIVITY, MAX_VOLUME,
    MIN_CROSSHAIR_SIZE, MIN_PORT, MIN_SENSITIVITY, RESOLUTIONS,
};

use openstrike::renderer::draw2d::{rect_quad, Quad};
use openstrike::renderer::Renderer;

/// Width of the settings panel, in pixels.
pub const SETTINGS_PANEL_WIDTH: f32 = 420.0;

/// Outer padding of the panel, in pixels.
pub const SETTINGS_PADDING: f32 = 12.0;

/// Height of the title line, in pixels.
pub const SETTINGS_TITLE_HEIGHT: f32 = 34.0;

/// Height of the tab row, in pixels.
pub const SETTINGS_TABS_HEIGHT: f32 = 26.0;

/// Height of one row, in pixels.
pub const SETTINGS_ROW_HEIGHT: f32 = 22.0;

/// Horizontal padding of a text line inside the panel, in pixels.
pub const SETTINGS_TEXT_PADDING: f32 = 10.0;

/// Left margin of the panel, in pixels.
pub const SETTINGS_MARGIN: f32 = 24.0;

/// Top margin when the panel does not fit, in pixels.
pub const SETTINGS_TOP_MARGIN: f32 = 16.0;

/// Width of one tab, in pixels.
pub const SETTINGS_TAB_WIDTH: f32 = 62.0;

/// Capacity of one row line (`"label  value"`).
pub const SETTINGS_LINE_MAX: usize = 64;

/// Capacity of a formatted value.
pub const SETTINGS_VALUE_MAX: usize = 32;

/// Capacity of the screen title.
pub const SETTINGS_TITLE_MAX: usize = 16;

/// Colours the crosshair setting cycles through.
pub const CROSSHAIR_COLORS: [[u8; 3]; 4] = [
    [64, 255, 89],
    [255, 255, 255],
    [255, 220, 64],
    [255, 80, 64],
];

/// Background of the panel.
pub const SETTINGS_BG: [f32; 4] = [0.04, 0.05, 0.07, 0.90];

/// One-pixel frame of the panel.
pub const SETTINGS_BORDER: [f32; 4] = [1.0, 1.0, 1.0, 0.22];

/// Highlight of the active tab and of the selected row.
pub const SETTINGS_HIGHLIGHT: [f32; 4] = [1.0, 1.0, 1.0, 0.12];

/// Title, tabs and text of the rows.
pub const SETTINGS_TEXT: [f32; 4] = [0.96, 0.96, 0.93, 1.0];

/// Tab that is not active.
pub const SETTINGS_DIM: [f32; 4] = [0.60, 0.62, 0.66, 1.0];

/// Tabs of the settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    /// Resolution, fullscreen and vsync.
    Video,
    /// Master and effects volume.
    Audio,
    /// Sensitivity, inversion and raw input.
    Mouse,
    /// Key bindings of the main actions.
    Keys,
    /// Size, colour and style of the crosshair.
    Crosshair,
    /// Player name, port and last IP.
    Network,
}

impl SettingsTab {
    /// Every tab, in draw order.
    pub const ALL: [Self; 6] = [
        Self::Video,
        Self::Audio,
        Self::Mouse,
        Self::Keys,
        Self::Crosshair,
        Self::Network,
    ];

    /// Label shown on the tab.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Mouse => "Mouse",
            Self::Keys => "Keys",
            Self::Crosshair => "Cross",
            Self::Network => "Net",
        }
    }

    /// Number of rows of the tab.
    #[must_use]
    pub const fn rows(self) -> usize {
        match self {
            Self::Audio => 2,
            Self::Keys => Action::COUNT,
            Self::Video | Self::Mouse | Self::Crosshair | Self::Network => 3,
        }
    }

    /// Index of the tab in [`SettingsTab::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Video => 0,
            Self::Audio => 1,
            Self::Mouse => 2,
            Self::Keys => 3,
            Self::Crosshair => 4,
            Self::Network => 5,
        }
    }
}

/// Label of row `index` of `tab`, or `""` when the row does not exist.
#[must_use]
pub fn row_label(tab: SettingsTab, index: usize) -> &'static str {
    match tab {
        SettingsTab::Video => ["Resolution", "Fullscreen", "VSync"]
            .get(index)
            .copied()
            .unwrap_or(""),
        SettingsTab::Audio => ["Master volume", "Effects volume"]
            .get(index)
            .copied()
            .unwrap_or(""),
        SettingsTab::Mouse => ["Sensitivity", "Invert Y", "Raw input"]
            .get(index)
            .copied()
            .unwrap_or(""),
        SettingsTab::Keys => Action::ALL.get(index).map_or("", |action| action.label()),
        SettingsTab::Crosshair => ["Size", "Colour", "Style"]
            .get(index)
            .copied()
            .unwrap_or(""),
        SettingsTab::Network => ["Name", "Port", "Last IP"]
            .get(index)
            .copied()
            .unwrap_or(""),
    }
}

/// Writes a small unsigned number into `out`.
fn push_u32<const N: usize>(out: &mut FixedStr<N>, mut value: u32) {
    let mut digits = [0_u8; 10];
    let mut count = 0;
    if value == 0 {
        let _ = out.push_char('0');
        return;
    }
    while value > 0 {
        digits[count] = b'0' + (value % 10) as u8;
        count += 1;
        value /= 10;
    }
    for index in (0..count).rev() {
        let _ = out.push_char(char::from(digits[index]));
    }
}

/// Formatted value of row `index` of `tab` into `out`.
#[must_use]
pub fn value_text<'out>(
    settings: &Settings,
    tab: SettingsTab,
    index: usize,
    out: &'out mut FixedStr<SETTINGS_VALUE_MAX>,
) -> &'out str {
    out.clear();
    match (tab, index) {
        (SettingsTab::Video, 0) => {
            push_u32(out, settings.width);
            let _ = out.push_char('x');
            push_u32(out, settings.height);
        }
        (SettingsTab::Video, 1) => {
            let _ = out.push_str(on_off(settings.fullscreen));
        }
        (SettingsTab::Video, 2) => {
            let _ = out.push_str(on_off(settings.vsync));
        }
        (SettingsTab::Audio, 0) => {
            push_u32(out, u32::from(settings.master_volume));
            let _ = out.push_char('%');
        }
        (SettingsTab::Audio, 1) => {
            push_u32(out, u32::from(settings.effects_volume));
            let _ = out.push_char('%');
        }
        (SettingsTab::Mouse, 0) => {
            format_sensitivity(settings.sensitivity, out);
        }
        (SettingsTab::Mouse, 1) => {
            let _ = out.push_str(on_off(settings.invert_y));
        }
        (SettingsTab::Mouse, 2) => {
            let _ = out.push_str(on_off(settings.raw_input));
        }
        (SettingsTab::Keys, _) => {
            if let Some(action) = Action::ALL.get(index) {
                let _ = out.push_str(settings.key(*action).as_str());
            }
        }
        (SettingsTab::Crosshair, 0) => {
            push_u32(out, u32::from(settings.crosshair_size));
            let _ = out.push_str(" px");
        }
        (SettingsTab::Crosshair, 1) => {
            let color = settings.crosshair_color;
            for (part, value) in color.iter().enumerate() {
                if part > 0 {
                    let _ = out.push_char(',');
                }
                push_u32(out, u32::from(*value));
            }
        }
        (SettingsTab::Crosshair, 2) => {
            let _ = out.push_str(settings.crosshair_style.label());
        }
        (SettingsTab::Network, 0) => {
            let _ = out.push_str(settings.player_name.as_str());
        }
        (SettingsTab::Network, 1) => {
            push_u32(out, u32::from(settings.port));
        }
        (SettingsTab::Network, 2) => {
            if settings.last_ip.as_str().is_empty() {
                let _ = out.push_str("(none)");
            } else {
                let _ = out.push_str(settings.last_ip.as_str());
            }
        }
        _ => {}
    }
    out.as_str()
}

/// Builds `"label  value"` into `out` on the stack.
pub fn line<'out>(
    label: &str,
    value: &str,
    out: &'out mut FixedStr<SETTINGS_LINE_MAX>,
) -> &'out str {
    out.clear();
    let _ = out.push_str(label);
    let _ = out.push_str("  ");
    let _ = out.push_str(value);
    out.as_str()
}

/// `"on"` or `"off"`.
#[inline]
fn on_off(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

/// Sensitivity with two decimals (`0.15`), built without `format!`.
// The value is finite and clamped to 0..=1 by `normalize`, so the rounded
// hundredths are a small non-negative integer that fits `u32` exactly.
#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
fn format_sensitivity(sensitivity: f32, out: &mut FixedStr<SETTINGS_VALUE_MAX>) {
    let value = if sensitivity.is_finite() {
        sensitivity.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hundredths = value.mul_add(100.0, 0.5) as u32;
    push_u32(out, hundredths / 100);
    let _ = out.push_char('.');
    let fraction = hundredths % 100;
    if fraction < 10 {
        let _ = out.push_char('0');
    }
    push_u32(out, fraction);
}

/// Geometry of the settings panel for a drawable size, row count and tab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsLayout {
    /// Drawable size the layout was built for, in pixels.
    pub size: (u32, u32),
    /// Panel rectangle.
    pub panel: Quad,
    /// Highlight of the active tab.
    pub active_tab: Quad,
    /// Highlight of the selected row.
    pub selected_row: Quad,
    /// Top-left corner of the title text.
    pub title_text: (f32, f32),
    /// Top-left corner of the first tab.
    pub tabs_origin: (f32, f32),
    /// Top-left corner of the first row.
    pub rows_origin: (f32, f32),
    /// Rows the panel has room for this frame.
    pub rows: usize,
}

impl SettingsLayout {
    /// Builds the layout of a drawable of `width`×`height` pixels with `rows`
    /// rows and the active tab `tab`.
    #[must_use]
    pub fn new(width: u32, height: u32, rows: usize, tab: SettingsTab) -> Self {
        let size = (width.max(1), height.max(1));
        let width_f = size.0 as f32;
        let height_f = size.1 as f32;
        let left = SETTINGS_MARGIN.min((width_f - SETTINGS_PANEL_WIDTH).max(0.0));
        let rows = rows.min(Action::COUNT);
        let header = SETTINGS_PADDING.mul_add(2.0, SETTINGS_TITLE_HEIGHT) + SETTINGS_TABS_HEIGHT;
        let panel_height = (rows as f32).mul_add(SETTINGS_ROW_HEIGHT, header);
        let top = ((height_f - panel_height) / 2.0).max(SETTINGS_TOP_MARGIN);
        let tabs_x = left + SETTINGS_PADDING;
        let tabs_y = top + SETTINGS_PADDING + SETTINGS_TITLE_HEIGHT;
        let rows_y = tabs_y + SETTINGS_TABS_HEIGHT;
        Self {
            size,
            panel: rect_quad(left, top, SETTINGS_PANEL_WIDTH, panel_height),
            active_tab: rect_quad(
                (tab.index() as f32).mul_add(SETTINGS_TAB_WIDTH, tabs_x),
                tabs_y,
                SETTINGS_TAB_WIDTH,
                20.0,
            ),
            selected_row: rect_quad(
                left + SETTINGS_PADDING,
                rows_y,
                SETTINGS_PANEL_WIDTH - (SETTINGS_PADDING + SETTINGS_PADDING),
                SETTINGS_ROW_HEIGHT,
            ),
            title_text: (left + SETTINGS_PADDING, top + SETTINGS_PADDING),
            tabs_origin: (tabs_x, tabs_y),
            rows_origin: (
                left + SETTINGS_PADDING + SETTINGS_TEXT_PADDING,
                rows_y + 3.0,
            ),
            rows,
        }
    }
}

/// The settings screen: open flag, active tab, cursor and the pending rebind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsScreen {
    open: bool,
    tab: SettingsTab,
    selection: usize,
    rebinding: Option<Action>,
}

impl SettingsScreen {
    /// A closed screen on its first tab.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            open: false,
            tab: SettingsTab::Video,
            selection: 0,
            rebinding: None,
        }
    }

    /// Whether the screen is drawn.
    #[inline]
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the screen on its current tab.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Closes the screen, cancels a pending rebind and returns to the first
    /// tab and row, so a new session opens on Video.
    pub fn close(&mut self) {
        self.open = false;
        self.tab = SettingsTab::Video;
        self.selection = 0;
        self.rebinding = None;
    }

    /// Active tab.
    #[inline]
    #[must_use]
    pub const fn tab(&self) -> SettingsTab {
        self.tab
    }

    /// Selects a tab and puts the cursor back on its first row.
    pub fn set_tab(&mut self, tab: SettingsTab) {
        self.tab = tab;
        self.selection = 0;
        self.rebinding = None;
    }

    /// Moves to the next (`forward`) or previous tab, wrapping around.
    pub fn cycle_tab(&mut self, forward: bool) {
        let count = SettingsTab::ALL.len();
        let index = self.tab.index();
        let next = if forward {
            (index + 1) % count
        } else {
            (index + count - 1) % count
        };
        self.set_tab(SettingsTab::ALL[next]);
    }

    /// Moves the row cursor by `delta`, clamped to the rows of the active tab.
    pub fn move_selection(&mut self, delta: i32) {
        let rows = self.tab.rows();
        if rows == 0 {
            self.selection = 0;
            return;
        }
        let max = rows - 1;
        let current = i64::try_from(self.selection).unwrap_or(0) + i64::from(delta);
        let clamped = current.clamp(0, i64::try_from(max).unwrap_or(0));
        self.selection = usize::try_from(clamped).unwrap_or(0);
    }

    /// The action waiting for a new key, if the screen captured a rebind.
    #[inline]
    #[must_use]
    pub const fn rebinding(&self) -> Option<Action> {
        self.rebinding
    }

    /// Starts capturing a key for the selected action of the Keys tab.
    pub fn begin_rebind(&mut self) {
        if self.tab == SettingsTab::Keys {
            if let Some(action) = Action::ALL.get(self.selection) {
                self.rebinding = Some(*action);
            }
        }
    }

    /// Cancels a pending rebind.
    pub fn cancel_rebind(&mut self) {
        self.rebinding = None;
    }

    /// Applies a captured key to the action that waits for it.
    pub fn capture_key(&mut self, key: Key, settings: &mut Settings) -> bool {
        let Some(action) = self.rebinding.take() else {
            return false;
        };
        settings.rebind(action, key);
        true
    }

    /// Changes the selected value of the active tab by `direction` (-1 / +1).
    ///
    /// The result always stays inside the valid ranges of `settings`, so the
    /// screen can never produce a file that validation would reset.
    pub fn adjust(&self, settings: &mut Settings, direction: i32) {
        let forward = direction >= 0;
        match (self.tab, self.selection) {
            (SettingsTab::Video, 0) => {
                let count = RESOLUTIONS.len();
                let current = RESOLUTIONS
                    .iter()
                    .position(|(w, h)| *w == settings.width && *h == settings.height)
                    .unwrap_or(2);
                let next = cycle(current, count, forward);
                let (width, height) = RESOLUTIONS[next];
                settings.width = width;
                settings.height = height;
            }
            (SettingsTab::Video, 1) => settings.fullscreen = !settings.fullscreen,
            (SettingsTab::Video, 2) => settings.vsync = !settings.vsync,
            (SettingsTab::Audio, 0) => {
                settings.master_volume = step_volume(settings.master_volume, forward);
            }
            (SettingsTab::Audio, 1) => {
                settings.effects_volume = step_volume(settings.effects_volume, forward);
            }
            (SettingsTab::Mouse, 0) => {
                let step = if forward { 5.0_f32 } else { -5.0_f32 };
                let hundredths =
                    (settings.sensitivity.clamp(MIN_SENSITIVITY, MAX_SENSITIVITY) * 100.0).round();
                let next = (hundredths + step)
                    .clamp(MIN_SENSITIVITY * 100.0, MAX_SENSITIVITY * 100.0)
                    / 100.0;
                settings.sensitivity = next;
            }
            (SettingsTab::Mouse, 1) => settings.invert_y = !settings.invert_y,
            (SettingsTab::Mouse, 2) => settings.raw_input = !settings.raw_input,
            (SettingsTab::Crosshair, 0) => {
                let step: i32 = if forward { 1 } else { -1 };
                let next = i32::from(settings.crosshair_size)
                    + step.clamp(
                        i32::from(MIN_CROSSHAIR_SIZE) - i32::from(settings.crosshair_size),
                        i32::from(MAX_CROSSHAIR_SIZE) - i32::from(settings.crosshair_size),
                    );
                let clamped =
                    next.clamp(i32::from(MIN_CROSSHAIR_SIZE), i32::from(MAX_CROSSHAIR_SIZE));
                settings.crosshair_size = u8::try_from(clamped).unwrap_or(MIN_CROSSHAIR_SIZE);
            }
            (SettingsTab::Crosshair, 1) => {
                let current = CROSSHAIR_COLORS
                    .iter()
                    .position(|color| *color == settings.crosshair_color)
                    .unwrap_or(0);
                settings.crosshair_color =
                    CROSSHAIR_COLORS[cycle(current, CROSSHAIR_COLORS.len(), forward)];
            }
            (SettingsTab::Crosshair, 2) => {
                let count = CrosshairStyle::ALL.len();
                let current = CrosshairStyle::ALL
                    .iter()
                    .position(|style| *style == settings.crosshair_style)
                    .unwrap_or(0);
                settings.crosshair_style = CrosshairStyle::ALL[cycle(current, count, forward)];
            }
            (SettingsTab::Network, 1) => {
                let step: i32 = if forward { 1 } else { -1 };
                let next = i32::from(settings.port) + step;
                settings.port = u16::try_from(next.clamp(i32::from(MIN_PORT), i32::from(u16::MAX)))
                    .unwrap_or(MIN_PORT);
            }
            _ => {}
        }
    }

    /// Draws one frame of the screen over the game; returns the draw calls.
    ///
    /// A closed screen draws nothing and costs nothing.
    #[allow(clippy::too_many_lines)] // the draw order is the layout contract
    pub fn draw(&mut self, renderer: &mut Renderer, settings: &Settings) -> u32 {
        if !self.open {
            return 0;
        }
        let (width, height) = renderer.size();
        let calls_before = renderer.draw_calls();

        let rows = self.tab.rows();
        self.selection = self.selection.min(rows.saturating_sub(1));
        let layout = SettingsLayout::new(width, height, rows, self.tab);

        let mut title = FixedStr::<SETTINGS_TITLE_MAX>::new();
        let _ = title.push_str("SETTINGS");
        let mut value = FixedStr::<SETTINGS_VALUE_MAX>::new();
        let mut lines = [FixedStr::<SETTINGS_LINE_MAX>::new(); Action::COUNT];
        for (index, line_buf) in lines.iter_mut().enumerate().take(rows) {
            let label = row_label(self.tab, index);
            let rebinding_here =
                self.tab == SettingsTab::Keys && self.rebinding == Action::ALL.get(index).copied();
            if rebinding_here {
                let _ = line(label, "press a key", line_buf);
            } else {
                let text = value_text(settings, self.tab, index, &mut value);
                let _ = line(label, text, line_buf);
            }
        }

        let (panel_x, panel_y, panel_w, panel_h) = bounds(layout.panel);
        let (tab_x, tab_y, tab_w, tab_h) = bounds(layout.active_tab);
        let (sel_x, sel_y, sel_w, sel_h) = bounds(layout.selected_row);
        {
            let shapes = renderer.begin_2d();
            shapes.rect(panel_x, panel_y, panel_w, panel_h, SETTINGS_BG);
            shapes.border(panel_x, panel_y, panel_w, panel_h, 1.0, SETTINGS_BORDER);
            shapes.rect(tab_x, tab_y, tab_w, tab_h, SETTINGS_HIGHLIGHT);
            if rows > 0 {
                shapes.rect(
                    sel_x,
                    (self.selection as f32).mul_add(SETTINGS_ROW_HEIGHT, sel_y),
                    sel_w,
                    sel_h,
                    SETTINGS_HIGHLIGHT,
                );
            }
        }
        renderer.end_2d();

        let _ = renderer.draw_text(
            title.as_str(),
            px(layout.title_text.0),
            px(layout.title_text.1),
            SETTINGS_TEXT,
        );
        for (index, entry) in SettingsTab::ALL.iter().enumerate() {
            let color = if *entry == self.tab {
                SETTINGS_TEXT
            } else {
                SETTINGS_DIM
            };
            let x = (index as f32).mul_add(SETTINGS_TAB_WIDTH, layout.tabs_origin.0 + 4.0);
            let _ = renderer.draw_text(entry.label(), px(x), px(layout.tabs_origin.1), color);
        }
        for (index, line_buf) in lines.iter().enumerate().take(rows) {
            let y = (index as f32).mul_add(SETTINGS_ROW_HEIGHT, layout.rows_origin.1);
            let color = if index == self.selection {
                SETTINGS_TEXT
            } else {
                SETTINGS_DIM
            };
            let _ = renderer.draw_text(line_buf.as_str(), px(layout.rows_origin.0), px(y), color);
        }

        renderer.draw_calls().saturating_sub(calls_before)
    }
}

impl Default for SettingsScreen {
    fn default() -> Self {
        Self::new()
    }
}

/// Next (`forward`) or previous index of a cycling list.
#[inline]
fn cycle(current: usize, count: usize, forward: bool) -> usize {
    if count == 0 {
        return 0;
    }
    if forward {
        (current + 1) % count
    } else {
        (current + count - 1) % count
    }
}

/// Volume changed by 5 points, clamped to `0..=MAX_VOLUME`.
fn step_volume(volume: u8, forward: bool) -> u8 {
    let current = i32::from(volume);
    let step = if forward { 5 } else { -5 };
    let next = (current + step).clamp(0, i32::from(MAX_VOLUME));
    u8::try_from(next).unwrap_or(0)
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

    #[test]
    fn every_tab_has_labels_and_formatted_values() {
        let settings = Settings::default();
        let mut value = FixedStr::<SETTINGS_VALUE_MAX>::new();
        for tab in SettingsTab::ALL {
            for index in 0..tab.rows() {
                assert_ne!(row_label(tab, index), "");
                let text = value_text(&settings, tab, index, &mut value);
                assert_ne!(text, "", "{tab:?} row {index} has no value");
            }
            assert_eq!(row_label(tab, tab.rows()), "");
            assert_eq!(value_text(&settings, tab, 99, &mut value), "");
        }
        assert_eq!(
            value_text(&settings, SettingsTab::Video, 0, &mut value),
            "1280x720"
        );
        assert_eq!(
            value_text(&settings, SettingsTab::Video, 1, &mut value),
            "off"
        );
        assert_eq!(
            value_text(&settings, SettingsTab::Video, 2, &mut value),
            "on"
        );
        assert_eq!(
            value_text(&settings, SettingsTab::Audio, 0, &mut value),
            "100%"
        );
        assert_eq!(
            value_text(&settings, SettingsTab::Mouse, 0, &mut value),
            "0.15"
        );
        assert_eq!(value_text(&settings, SettingsTab::Keys, 0, &mut value), "W");
        assert_eq!(
            value_text(&settings, SettingsTab::Keys, 4, &mut value),
            "Space"
        );
        assert_eq!(
            value_text(&settings, SettingsTab::Crosshair, 0, &mut value),
            "4 px"
        );
        assert_eq!(
            value_text(&settings, SettingsTab::Crosshair, 1, &mut value),
            "64,255,89"
        );
        assert_eq!(
            value_text(&settings, SettingsTab::Crosshair, 2, &mut value),
            "cross"
        );
        assert_eq!(
            value_text(&settings, SettingsTab::Network, 0, &mut value),
            "Player"
        );
        assert_eq!(
            value_text(&settings, SettingsTab::Network, 1, &mut value),
            "27015"
        );
        // A row line is "label  value" and fits the fixed buffer.
        let mut line_buf = FixedStr::<SETTINGS_LINE_MAX>::new();
        assert_eq!(line("Port", "27015", &mut line_buf), "Port  27015");
    }

    #[test]
    fn the_panel_fits_at_both_resolutions() {
        for (width, height) in [(1280_u32, 720_u32), (1024, 768)] {
            let layout = SettingsLayout::new(width, height, Action::COUNT, SettingsTab::Keys);
            let (x, y, w, h) = bounds(layout.panel);
            // 12 rows: the tallest tab must fit the screen.
            assert_eq!(layout.rows, Action::COUNT);
            assert_eq!(w, SETTINGS_PANEL_WIDTH);
            assert!(x >= 0.0 && x + w <= width as f32);
            assert!(
                y >= 0.0 && y + h <= height as f32,
                "panel out of screen at {width}x{height}"
            );
            let (_, _, tab_w, _) = bounds(layout.active_tab);
            assert_eq!(tab_w, SETTINGS_TAB_WIDTH);
            assert_eq!(
                layout.rows_origin.1 - layout.tabs_origin.1,
                SETTINGS_TABS_HEIGHT + 3.0
            );
            // All six tabs fit inside the panel width.
            let tabs_right =
                (SettingsTab::ALL.len() as f32).mul_add(SETTINGS_TAB_WIDTH, layout.tabs_origin.0);
            assert!(tabs_right <= x + w);
        }
    }

    #[test]
    fn the_screen_opens_closes_and_cycles_tabs() {
        let mut screen = SettingsScreen::new();
        assert!(!screen.is_open());
        screen.open();
        assert!(screen.is_open());
        let start = screen.tab();
        screen.cycle_tab(false);
        assert_ne!(screen.tab(), start);
        screen.cycle_tab(true);
        assert_eq!(screen.tab(), start);
        // A full cycle returns to the same tab.
        for _ in 0..SettingsTab::ALL.len() {
            screen.cycle_tab(true);
        }
        assert_eq!(screen.tab(), start);
        screen.set_tab(SettingsTab::Keys);
        assert_eq!(screen.tab(), SettingsTab::Keys);
        // The cursor clamps at both ends of the Keys tab.
        screen.move_selection(99);
        screen.begin_rebind();
        assert_eq!(screen.rebinding(), Some(Action::SlotC4));
        screen.cancel_rebind();
        screen.move_selection(-99);
        screen.begin_rebind();
        assert_eq!(screen.rebinding(), Some(Action::Forward));
        screen.cancel_rebind();
        screen.close();
        assert!(!screen.is_open());
        assert_eq!(screen, SettingsScreen::default());
    }

    #[test]
    fn adjust_edits_the_selected_value_within_its_range() {
        let mut settings = Settings::default();
        let mut screen = SettingsScreen::new();

        // Video: resolution cycles through the presets and wraps.
        screen.set_tab(SettingsTab::Video);
        screen.adjust(&mut settings, 1);
        assert_eq!((settings.width, settings.height), (1366, 768));
        screen.adjust(&mut settings, -1);
        assert_eq!((settings.width, settings.height), (1280, 720));
        screen.move_selection(1);
        screen.adjust(&mut settings, 1);
        assert!(settings.fullscreen);
        screen.adjust(&mut settings, 1);
        assert!(!settings.fullscreen);
        screen.move_selection(1);
        screen.adjust(&mut settings, 1);
        assert!(!settings.vsync);

        // Audio: 5-point steps clamped to 0..=100.
        screen.set_tab(SettingsTab::Audio);
        screen.adjust(&mut settings, -1);
        assert_eq!(settings.master_volume, 95);
        for _ in 0..40 {
            screen.adjust(&mut settings, 1);
        }
        assert_eq!(settings.master_volume, MAX_VOLUME);
        for _ in 0..40 {
            screen.adjust(&mut settings, -1);
        }
        assert_eq!(settings.master_volume, 0);
        screen.move_selection(1);
        screen.adjust(&mut settings, -1);
        assert_eq!(settings.effects_volume, 95);

        // Mouse: sensitivity in 0.05 steps clamped to its range.
        screen.set_tab(SettingsTab::Mouse);
        screen.adjust(&mut settings, 1);
        assert!((settings.sensitivity - 0.2).abs() < 1e-6);
        for _ in 0..40 {
            screen.adjust(&mut settings, 1);
        }
        assert_eq!(settings.sensitivity, MAX_SENSITIVITY);
        for _ in 0..100 {
            screen.adjust(&mut settings, -1);
        }
        assert_eq!(settings.sensitivity, MIN_SENSITIVITY);
        screen.move_selection(1);
        screen.adjust(&mut settings, 1);
        assert!(settings.invert_y);
        screen.move_selection(1);
        screen.adjust(&mut settings, -1);
        assert!(!settings.raw_input);

        // Crosshair: size, colour and style cycle.
        let fresh = Settings::default();
        settings = fresh;
        screen.set_tab(SettingsTab::Crosshair);
        screen.adjust(&mut settings, 1);
        assert_eq!(settings.crosshair_size, 5);
        for _ in 0..100 {
            screen.adjust(&mut settings, -1);
        }
        assert_eq!(settings.crosshair_size, MIN_CROSSHAIR_SIZE);
        screen.move_selection(1);
        screen.adjust(&mut settings, 1);
        assert_eq!(settings.crosshair_color, CROSSHAIR_COLORS[1]);
        screen.move_selection(1);
        screen.adjust(&mut settings, 1);
        assert_eq!(settings.crosshair_style, CrosshairStyle::Dot);

        // Network: port steps by one, clamped at the minimum.
        screen.set_tab(SettingsTab::Network);
        screen.move_selection(1);
        screen.adjust(&mut settings, 1);
        assert_eq!(settings.port, 27_016);
        for _ in 0..30_000 {
            screen.adjust(&mut settings, -1);
        }
        assert_eq!(settings.port, MIN_PORT);

        // The screen never leaves an invalid value behind.
        assert_eq!(settings.validated(), settings);
        assert!(settings.crosshair_size <= MAX_CROSSHAIR_SIZE);
    }

    #[test]
    fn rebinding_captures_a_key_for_the_selected_action() {
        let mut settings = Settings::default();
        let mut screen = SettingsScreen::new();
        screen.open();
        // The rebind key does nothing outside the Keys tab.
        screen.set_tab(SettingsTab::Video);
        screen.begin_rebind();
        assert_eq!(screen.rebinding(), None);
        screen.set_tab(SettingsTab::Keys);
        screen.move_selection(4); // Jump
        screen.begin_rebind();
        assert_eq!(screen.rebinding(), Some(Action::Jump));
        let up = Key::parse("Up").expect("Up is a key name");
        assert!(screen.capture_key(up, &mut settings));
        assert_eq!(settings.key(Action::Jump), up);
        assert_eq!(screen.rebinding(), None);
        // A second capture without a pending rebind changes nothing.
        assert!(!screen.capture_key(Key::parse("F1").expect("F1 is a key name"), &mut settings));
        // Cancelling leaves the bindings untouched.
        screen.begin_rebind();
        screen.cancel_rebind();
        assert_eq!(screen.rebinding(), None);
        // Turning to another tab cancels a pending rebind.
        screen.begin_rebind();
        screen.cycle_tab(true);
        assert_eq!(screen.rebinding(), None);
    }
}
