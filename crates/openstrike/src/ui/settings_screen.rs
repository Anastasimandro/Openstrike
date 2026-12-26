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
// Like `menu.rs`, no `f32::mul_add`; `x y w h` and `r g b` are the usual names.
#![allow(clippy::suboptimal_flops, clippy::many_single_char_names)]

use openstrike_core::fixed::FixedStr;
use openstrike_core::settings::{
    Action, CrosshairStyle, Key, Settings, MAX_CROSSHAIR_SIZE, MAX_FOV, MAX_SENSITIVITY,
    MAX_VOLUME, MAX_WEAPON_FOV, MIN_CROSSHAIR_SIZE, MIN_FOV, MIN_PORT, MIN_SENSITIVITY,
    MIN_WEAPON_FOV, RESOLUTIONS,
};

use openstrike::renderer::draw2d::{rect_quad, Draw2d, Quad};
use openstrike::renderer::Renderer;

use super::theme::{self, bounds, contains, px};

/// Height of the tab row, in pixels.
pub const SETTINGS_TABS_HEIGHT: f32 = 36.0;

/// Height of one row, in pixels.
pub const SETTINGS_ROW_HEIGHT: f32 = 29.0;

/// Left edge of the value column, measured from the window's left edge.
pub const SETTINGS_VALUE_X: f32 = 420.0;

/// Width of the value column; its halves decrease and increase on click.
pub const SETTINGS_VALUE_WIDTH: f32 = 316.0;

/// Left edge of a slider bar inside the value column, in pixels.
pub const SETTINGS_SLIDER_X: f32 = 36.0;

/// Width of a slider bar, in pixels.
pub const SETTINGS_SLIDER_WIDTH: f32 = 150.0;

/// What a left click asks the caller to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsClick {
    /// Nothing left to do.
    Handled,
    /// Close the screen and save.
    Close,
    /// Leave the match for the main menu.
    MainMenu,
}

/// Capacity of a formatted value.
pub const SETTINGS_VALUE_MAX: usize = 32;

/// Colours the crosshair setting cycles through.
pub const CROSSHAIR_COLORS: [[u8; 3]; 4] = [
    [64, 255, 89],
    [255, 255, 255],
    [255, 220, 64],
    [255, 80, 64],
];

/// Tabs of the settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    /// Resolution, fullscreen, vsync and the two fields of view.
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
            Self::Video => "VIDEO",
            Self::Audio => "AUDIO",
            Self::Mouse => "MOUSE",
            Self::Keys => "CONTROLS",
            Self::Crosshair => "CROSSHAIR",
            Self::Network => "NETWORK",
        }
    }

    /// Number of rows of the tab.
    #[must_use]
    pub const fn rows(self) -> usize {
        match self {
            Self::Audio => 2,
            Self::Keys => Action::COUNT,
            Self::Video => 5,
            Self::Mouse | Self::Crosshair | Self::Network => 3,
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
        SettingsTab::Video => ["Resolution", "Fullscreen", "VSync", "FOV", "Weapon FOV"]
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
        (SettingsTab::Video, 3) => push_u32(out, u32::from(settings.fov)),
        (SettingsTab::Video, 4) => push_u32(out, u32::from(settings.weapon_fov)),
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

/// Geometry of the settings window for a drawable size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsLayout {
    /// Window rectangle.
    pub panel: Quad,
    /// One rectangle per tab, in [`SettingsTab::ALL`] order.
    pub tabs: [Quad; SettingsTab::ALL.len()],
    /// Rectangle of the first row.
    pub first_row: Quad,
}

impl SettingsLayout {
    /// Builds the layout of a drawable of `width`×`height` pixels.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let panel = theme::window_rect(width, height);
        let (x, y, w, _) = bounds(panel);
        let inner = w - theme::PADDING * 2.0;
        let tab_width = (inner / SettingsTab::ALL.len() as f32).floor();
        let tabs_y = y + theme::HEADER_HEIGHT + 10.0;
        let mut tabs = [rect_quad(0.0, 0.0, 0.0, 0.0); SettingsTab::ALL.len()];
        for (index, tab) in tabs.iter_mut().enumerate() {
            *tab = rect_quad(
                x + theme::PADDING + index as f32 * tab_width,
                tabs_y,
                tab_width,
                SETTINGS_TABS_HEIGHT,
            );
        }
        let first_row = rect_quad(
            x + theme::PADDING,
            tabs_y + SETTINGS_TABS_HEIGHT + 12.0,
            inner,
            SETTINGS_ROW_HEIGHT,
        );
        Self {
            panel,
            tabs,
            first_row,
        }
    }

    /// Rectangle of row `index`.
    #[must_use]
    pub fn row(&self, index: usize) -> Quad {
        let (x, y, w, h) = bounds(self.first_row);
        rect_quad(x, y + index as f32 * SETTINGS_ROW_HEIGHT, w, h)
    }
}

/// The settings screen: open flag, active tab, cursor and the pending rebind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsScreen {
    open: bool,
    tab: SettingsTab,
    selection: usize,
    rebinding: Option<Action>,
    in_game: bool,
    dragging: Option<usize>,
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
            in_game: false,
            dragging: None,
        }
    }

    /// Whether the screen is drawn.
    #[inline]
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the screen sits over a match, which adds the MAIN MENU button.
    pub fn set_in_game(&mut self, in_game: bool) {
        self.in_game = in_game;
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
        self.in_game = false;
        self.dragging = None;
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

    /// Selects the row under the pointer, if any. A pending rebind freezes it.
    pub fn hover(&mut self, width: u32, height: u32, x: i32, y: i32) {
        if !self.open || self.rebinding.is_some() {
            return;
        }
        let layout = SettingsLayout::new(width, height);
        if let Some(row) = (0..self.tab.rows()).find(|row| contains(layout.row(*row), x, y)) {
            self.selection = row;
        }
    }

    /// Handles a left click. Closing is left to the caller, which saves
    /// exactly as with Escape.
    pub fn click(
        &mut self,
        width: u32,
        height: u32,
        x: i32,
        y: i32,
        settings: &mut Settings,
    ) -> SettingsClick {
        if !self.open {
            return SettingsClick::Handled;
        }
        if self.rebinding.is_some() {
            self.rebinding = None;
            return SettingsClick::Handled;
        }
        if contains(theme::back_rect(width, height), x, y) {
            return SettingsClick::Close;
        }
        if self.in_game && contains(main_menu_rect(width, height), x, y) {
            return SettingsClick::MainMenu;
        }
        let layout = SettingsLayout::new(width, height);
        if let Some(index) = layout.tabs.iter().position(|tab| contains(*tab, x, y)) {
            self.set_tab(SettingsTab::ALL[index]);
            return SettingsClick::Handled;
        }
        let Some(row) = (0..self.tab.rows()).find(|row| contains(layout.row(*row), x, y)) else {
            return SettingsClick::Handled;
        };
        self.selection = row;
        let (panel_x, _, _, _) = bounds(layout.panel);
        let value_x = panel_x + SETTINGS_VALUE_X;
        let bar_x = value_x + SETTINGS_SLIDER_X;
        let on_bar = (x as f32) >= bar_x - 8.0 && (x as f32) <= bar_x + SETTINGS_SLIDER_WIDTH + 8.0;
        if self.tab == SettingsTab::Keys {
            self.begin_rebind();
        } else if on_bar && slider(settings, self.tab, row).is_some() {
            self.dragging = Some(row);
            self.drag(width, height, x, settings);
        } else if (x as f32) >= value_x {
            let forward = (x as f32) >= value_x + SETTINGS_VALUE_WIDTH * 0.5;
            self.adjust(settings, if forward { 1 } else { -1 });
        }
        SettingsClick::Handled
    }

    /// Ends a slider drag when the left button is released.
    pub fn release(&mut self) {
        self.dragging = None;
    }

    /// Moves the slider being dragged to the pointer; returns whether one is.
    pub fn drag(&self, width: u32, height: u32, x: i32, settings: &mut Settings) -> bool {
        let Some(row) = self.dragging else {
            return false;
        };
        let (panel_x, _, _, _) = bounds(SettingsLayout::new(width, height).panel);
        let bar_x = panel_x + SETTINGS_VALUE_X + SETTINGS_SLIDER_X;
        let fraction = ((x as f32 - bar_x) / SETTINGS_SLIDER_WIDTH).clamp(0.0, 1.0);
        set_slider(settings, self.tab, row, fraction);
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
            (SettingsTab::Video, 3) => {
                settings.fov = step_degrees(settings.fov, forward, MIN_FOV, MAX_FOV);
            }
            (SettingsTab::Video, 4) => {
                settings.weapon_fov =
                    step_degrees(settings.weapon_fov, forward, MIN_WEAPON_FOV, MAX_WEAPON_FOV);
            }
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
    #[allow(clippy::too_many_lines)] // one linear pass: shapes, then text
    pub fn draw(&mut self, renderer: &mut Renderer, settings: &Settings) -> u32 {
        if !self.open {
            return 0;
        }
        let (width, height) = renderer.size();
        let calls_before = renderer.draw_calls();

        let rows = self.tab.rows();
        self.selection = self.selection.min(rows.saturating_sub(1));
        let layout = SettingsLayout::new(width, height);
        let (panel_x, _, _, _) = bounds(layout.panel);
        let value_x = panel_x + SETTINGS_VALUE_X;

        {
            let shapes = renderer.begin_2d();
            theme::window_shapes(shapes, width, height);
            for (index, tab) in layout.tabs.iter().enumerate() {
                let (x, y, w, h) = bounds(*tab);
                let active = index == self.tab.index();
                if active {
                    shapes.rect(x, y, w, h, theme::SURFACE_FOCUS);
                }
                let color = if active { theme::ACCENT } else { theme::LINE };
                shapes.rect(x, y + h - 2.0, w, 2.0, color);
            }
            for index in 0..rows {
                let (x, y, w, h) = bounds(layout.row(index));
                let selected = index == self.selection;
                let fill = if selected {
                    theme::SURFACE_FOCUS
                } else {
                    theme::SURFACE
                };
                shapes.rect(x, y + 1.0, w, h - 2.0, fill);
                if selected {
                    shapes.rect(x, y + 1.0, 3.0, h - 2.0, theme::ACCENT);
                }
                if let Some(fraction) = slider(settings, self.tab, index) {
                    let bar_x = value_x + SETTINGS_SLIDER_X;
                    shapes.bar(
                        bar_x,
                        y + h * 0.5 - 3.0,
                        SETTINGS_SLIDER_WIDTH,
                        6.0,
                        fraction,
                        theme::BG_BAR,
                        theme::ACCENT,
                    );
                }
            }
            if self.in_game {
                let (x, y, w, h) = bounds(main_menu_rect(width, height));
                shapes.rect(x, y, w, h, theme::SURFACE);
                shapes.border(x, y, w, h, 1.0, theme::ACCENT);
            }
            if self.tab == SettingsTab::Crosshair {
                crosshair_preview(shapes, settings, &layout);
            }
        }
        renderer.end_2d();

        let hint = if self.rebinding.is_some() {
            "Press the new key  -  Esc cancels"
        } else {
            "Arrows change  -  Q/E tabs  -  Esc saves"
        };
        theme::window_text(renderer, "SETTINGS", hint);
        if self.in_game {
            let button = main_menu_rect(width, height);
            theme::centered(renderer, button, "MAIN MENU", theme::TEXT);
        }
        for (index, entry) in SettingsTab::ALL.iter().enumerate() {
            let color = if *entry == self.tab {
                theme::TEXT
            } else {
                theme::DIM
            };
            theme::centered(renderer, layout.tabs[index], entry.label(), color);
        }
        let mut value = FixedStr::<SETTINGS_VALUE_MAX>::new();
        for index in 0..rows {
            let (x, y, _, h) = bounds(layout.row(index));
            let selected = index == self.selection;
            let color = if selected { theme::TEXT } else { theme::DIM };
            let label = row_label(self.tab, index);
            let (_, text_h) = renderer.measure_text(label);
            let text_y = px(y + (h - text_h as f32) * 0.5);
            let _ = renderer.draw_text(label, px(x + 14.0), text_y, color);

            let waiting =
                self.tab == SettingsTab::Keys && self.rebinding == Action::ALL.get(index).copied();
            let text = if waiting {
                "PRESS A KEY"
            } else {
                value_text(settings, self.tab, index, &mut value)
            };
            let has_slider = slider(settings, self.tab, index).is_some();
            let (text_w, _) = renderer.measure_text(text);
            let center = if has_slider {
                value_x + 236.0
            } else {
                value_x + SETTINGS_VALUE_WIDTH * 0.5
            };
            let value_color = if waiting { theme::ACCENT } else { color };
            let _ = renderer.draw_text(text, px(center - text_w as f32 * 0.5), text_y, value_color);
            // Name and last IP are read-only, so they offer no arrows.
            let fixed =
                self.tab == SettingsTab::Keys || (self.tab == SettingsTab::Network && index != 1);
            if selected && !fixed {
                let _ = renderer.draw_text("<", px(value_x + 8.0), text_y, theme::ACCENT);
                let right = value_x + SETTINGS_VALUE_WIDTH - 20.0;
                let _ = renderer.draw_text(">", px(right), text_y, theme::ACCENT);
            }
        }

        renderer.draw_calls().saturating_sub(calls_before)
    }
}

/// MAIN MENU button of the in-game screen, left of BACK.
fn main_menu_rect(width: u32, height: u32) -> Quad {
    let (x, y, w, h) = bounds(theme::back_rect(width, height));
    rect_quad(x - w - 34.0, y, w + 20.0, h)
}

/// Sets a slider row from a fraction of its bar, in the same steps of 5 as
/// the keyboard.
#[allow(clippy::cast_sign_loss)] // the fraction is clamped to 0..=1
fn set_slider(settings: &mut Settings, tab: SettingsTab, index: usize, fraction: f32) {
    let volume = ((fraction * f32::from(MAX_VOLUME) / 5.0).round() * 5.0) as u8;
    match (tab, index) {
        (SettingsTab::Video, 3) => settings.fov = degrees_at(fraction, MIN_FOV, MAX_FOV),
        (SettingsTab::Video, 4) => {
            settings.weapon_fov = degrees_at(fraction, MIN_WEAPON_FOV, MAX_WEAPON_FOV);
        }
        (SettingsTab::Audio, 0) => settings.master_volume = volume,
        (SettingsTab::Audio, 1) => settings.effects_volume = volume,
        (SettingsTab::Mouse, 0) => {
            let value = MIN_SENSITIVITY + fraction * (MAX_SENSITIVITY - MIN_SENSITIVITY);
            settings.sensitivity =
                ((value * 20.0).round() / 20.0).clamp(MIN_SENSITIVITY, MAX_SENSITIVITY);
        }
        _ => {}
    }
}

/// Filled fraction of the rows that are shown as a slider.
fn slider(settings: &Settings, tab: SettingsTab, index: usize) -> Option<f32> {
    match (tab, index) {
        (SettingsTab::Video, 3) => Some(filled(settings.fov, MIN_FOV, MAX_FOV)),
        (SettingsTab::Video, 4) => {
            Some(filled(settings.weapon_fov, MIN_WEAPON_FOV, MAX_WEAPON_FOV))
        }
        (SettingsTab::Audio, 0) => Some(f32::from(settings.master_volume) / f32::from(MAX_VOLUME)),
        (SettingsTab::Audio, 1) => Some(f32::from(settings.effects_volume) / f32::from(MAX_VOLUME)),
        (SettingsTab::Mouse, 0) => {
            Some((settings.sensitivity - MIN_SENSITIVITY) / (MAX_SENSITIVITY - MIN_SENSITIVITY))
        }
        _ => None,
    }
}

/// One degree more or less, inside `low..=high`.
fn step_degrees(value: u8, forward: bool, low: u8, high: u8) -> u8 {
    let next = if forward {
        value.saturating_add(1)
    } else {
        value.saturating_sub(1)
    };
    next.clamp(low, high)
}

/// The angle at `fraction` of the slider of `low..=high`.
#[allow(clippy::cast_sign_loss)] // the fraction is clamped to 0..=1
fn degrees_at(fraction: f32, low: u8, high: u8) -> u8 {
    low + (fraction.clamp(0.0, 1.0) * f32::from(high - low)).round() as u8
}

/// How much of the slider of `low..=high` an angle fills.
fn filled(value: u8, low: u8, high: u8) -> f32 {
    f32::from(value.clamp(low, high) - low) / f32::from(high - low)
}

/// Live preview of the crosshair below the rows of its tab.
fn crosshair_preview(shapes: &mut Draw2d, settings: &Settings, layout: &SettingsLayout) {
    let (x, y, w, _) = bounds(layout.row(SettingsTab::Crosshair.rows()));
    let (top, height) = (y + 16.0, 200.0);
    shapes.rect(x, top, w, height, [0.30, 0.27, 0.21, 1.0]);
    shapes.border(x, top, w, height, 1.0, theme::LINE);
    let (cx, cy) = ((x + w * 0.5).round(), (top + height * 0.5).round());
    let [r, g, b] = settings.crosshair_color;
    let color = [
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        1.0,
    ];
    let size = f32::from(settings.crosshair_size);
    match settings.crosshair_style {
        CrosshairStyle::Dot => shapes.rect(cx - size * 0.5, cy - size * 0.5, size, size, color),
        CrosshairStyle::Cross => {
            shapes.rect(cx - 3.0 - size, cy - 1.0, size, 2.0, color);
            shapes.rect(cx + 3.0, cy - 1.0, size, 2.0, color);
            shapes.rect(cx - 1.0, cy - 3.0 - size, 2.0, size, color);
            shapes.rect(cx - 1.0, cy + 3.0, 2.0, size, color);
        }
        CrosshairStyle::Circle => {
            let radius = size + 3.0;
            let points: [(f32, f32); 8] = [
                (1.0, 0.0),
                (0.707, 0.707),
                (0.0, 1.0),
                (-0.707, 0.707),
                (-1.0, 0.0),
                (-0.707, -0.707),
                (0.0, -1.0),
                (0.707, -0.707),
            ];
            for index in 0..points.len() {
                let (ax, ay) = points[index];
                let (bx, by) = points[(index + 1) % points.len()];
                shapes.line(
                    cx + ax * radius,
                    cy + ay * radius,
                    cx + bx * radius,
                    cy + by * radius,
                    2.0,
                    color,
                );
            }
        }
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
    }

    #[test]
    fn the_window_fits_every_resolution_with_the_tallest_tab() {
        for (width, height) in RESOLUTIONS {
            let layout = SettingsLayout::new(width, height);
            let (x, y, w, h) = bounds(layout.panel);
            assert!(x >= 0.0 && x + w <= width as f32);
            assert!(y >= 0.0 && y + h <= height as f32);
            let (_, row_y, _, row_h) = bounds(layout.row(Action::COUNT - 1));
            assert!(row_y + row_h <= y + h - theme::FOOTER_HEIGHT);
            for tab in layout.tabs {
                let (tab_x, _, tab_w, _) = bounds(tab);
                assert!(tab_x >= x && tab_x + tab_w <= x + w);
            }
        }
    }

    #[test]
    fn the_mouse_picks_tabs_values_and_back() {
        let mut settings = Settings::default();
        let mut screen = SettingsScreen::new();
        screen.open();
        let layout = SettingsLayout::new(1280, 720);
        let centre = |quad: Quad| {
            let (x, y, w, h) = bounds(quad);
            (px(x + w * 0.5), px(y + h * 0.5))
        };
        let (x, y) = centre(layout.tabs[1]);
        assert_eq!(
            screen.click(1280, 720, x, y, &mut settings),
            SettingsClick::Handled
        );
        assert_eq!(screen.tab(), SettingsTab::Audio);
        let (panel_x, _, _, _) = bounds(layout.panel);
        let (_, row_y) = centre(layout.row(0));
        let left = px(panel_x + SETTINGS_VALUE_X + 10.0);
        screen.click(1280, 720, left, row_y, &mut settings);
        assert_eq!(settings.master_volume, 95);
        let (x, y) = centre(theme::back_rect(1280, 720));
        assert_eq!(
            screen.click(1280, 720, x, y, &mut settings),
            SettingsClick::Close
        );

        // The bar sets the value directly and follows the drag.
        let bar = panel_x + SETTINGS_VALUE_X + SETTINGS_SLIDER_X;
        screen.click(1280, 720, px(bar + 75.0), row_y, &mut settings);
        assert_eq!(settings.master_volume, 50);
        assert!(screen.drag(1280, 720, px(bar + 400.0), &mut settings));
        assert_eq!(settings.master_volume, MAX_VOLUME);
        screen.release();
        assert!(!screen.drag(1280, 720, px(bar), &mut settings));

        // MAIN MENU exists only over a match.
        let (x, y) = centre(main_menu_rect(1280, 720));
        assert_eq!(
            screen.click(1280, 720, x, y, &mut settings),
            SettingsClick::Handled
        );
        screen.set_in_game(true);
        assert_eq!(
            screen.click(1280, 720, x, y, &mut settings),
            SettingsClick::MainMenu
        );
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
