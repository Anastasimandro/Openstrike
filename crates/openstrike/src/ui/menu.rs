// Copyright (c) 2026 OpenStrike Project
// menu.rs is part of OpenStrike.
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

//! Main-menu side panel of task `12b`.
//!
//! The panel is pure layout plus fixed text on top of the 2D shapes of `7a-2`
//! and the cached text of `7a-1`: Play, Settings, Credits and Quit, with
//! keyboard focus and mouse hover/click. The caller owns the actions and the
//! application state; this module never touches SDL, the renderer world or the
//! simulation. The layout is rebuilt from the drawable size on every draw, so a
//! resolution change keeps the same focus and lands on the same pixels at
//! 1280×720 and 1024×768. A frame builds only stack values and static strings,
//! so the panel allocates nothing per frame.

// The layout works in pixel coordinates far below 2^24, so both f32
// conversions are exact, and the panel draws in whole pixels by design.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
// Whether an accessor is `const` is not part of the `12b` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]
// Like `draw2d.rs`, no `f32::mul_add`: `04_REFERENCIA_C99.md` §6 rules FMA out
// and one arithmetic path keeps the same pixels on every CPU. The lint stays
// allowed for the whole module (tests included) instead of on each expression.
#![allow(clippy::suboptimal_flops)]

use openstrike::renderer::draw2d::{rect_quad, Quad};
use openstrike::renderer::Renderer;

/// Width of the side panel, in pixels.
pub const MENU_PANEL_WIDTH: f32 = 340.0;

/// Outer margin between the panel and the drawable edge, in pixels.
pub const MENU_MARGIN: f32 = 40.0;

/// Inner padding of the panel, in pixels.
pub const MENU_PADDING: f32 = 20.0;

/// Height reserved for the title, in pixels.
pub const MENU_TITLE_HEIGHT: f32 = 48.0;

/// Height reserved for the subtitle, in pixels.
pub const MENU_SUBTITLE_HEIGHT: f32 = 22.0;

/// Height of one button, in pixels.
pub const MENU_BUTTON_HEIGHT: f32 = 54.0;

/// Vertical gap between two buttons, in pixels.
pub const MENU_BUTTON_GAP: f32 = 14.0;

/// Distance between the subtitle and the first button, in pixels.
pub const MENU_BUTTONS_GAP: f32 = 20.0;

/// Width of the credits panel, in pixels.
pub const CREDITS_PANEL_WIDTH: f32 = 620.0;

/// Height of the credits panel, in pixels.
pub const CREDITS_PANEL_HEIGHT: f32 = 340.0;

/// Background of the side panel and the credits panel.
pub const MENU_BG: [f32; 4] = [0.03, 0.04, 0.06, 0.88];

/// Warm frame of the panel.
pub const MENU_BORDER: [f32; 4] = [0.95, 0.55, 0.18, 0.95];

/// Title colour.
pub const MENU_TITLE_COLOR: [f32; 4] = [1.0, 0.72, 0.32, 1.0];

/// Main text colour.
pub const MENU_TEXT: [f32; 4] = [0.96, 0.96, 0.93, 1.0];

/// Secondary text and unselected button labels.
pub const MENU_DIM: [f32; 4] = [0.62, 0.64, 0.68, 1.0];

/// Unselected button background.
pub const MENU_BUTTON: [f32; 4] = [0.08, 0.09, 0.12, 0.94];

/// Focused button background.
pub const MENU_BUTTON_FOCUS: [f32; 4] = [0.95, 0.45, 0.10, 0.96];

/// Border of an unselected button.
pub const MENU_BUTTON_BORDER: [f32; 4] = [0.45, 0.46, 0.50, 0.90];

/// Text of the fixed credits screen. Every line is static, so the text cache
/// answers after the first frame.
pub const CREDITS_LINES: [&str; 8] = [
    "OpenStrike Project - authors and maintainers",
    "A tactical FPS written in Rust",
    "License: GNU GPL v3 or later",
    "SDL2: zlib license",
    "OpenGL 2.1: Khronos Group",
    "Rajdhani font: SIL Open Font License 1.1",
    "Thanks to the OpenStrike community",
    "Press Enter or Escape to return",
];

/// Action requested by a menu button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// Start the offline match.
    Play,
    /// Open the multiplayer screen of `12c`.
    Multiplayer,
    /// Open the settings screen of `11`.
    Settings,
    /// Show the fixed credits panel.
    Credits,
    /// Close the application.
    Quit,
}

impl MenuAction {
    /// Every button, in draw order.
    pub const ALL: [Self; 5] = [
        Self::Play,
        Self::Multiplayer,
        Self::Settings,
        Self::Credits,
        Self::Quit,
    ];

    /// Label drawn inside the button.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Play => "PLAY",
            Self::Multiplayer => "MULTIPLAYER",
            Self::Settings => "SETTINGS",
            Self::Credits => "CREDITS",
            Self::Quit => "QUIT",
        }
    }
}

/// Position and size of the main-menu widgets for one drawable size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuLayout {
    /// Drawable size the layout was built for.
    pub size: (u32, u32),
    /// Background panel of the main menu.
    pub panel: Quad,
    /// Top-left corner of the title text.
    pub title: (f32, f32),
    /// Top-left corner of the subtitle text.
    pub subtitle: (f32, f32),
    /// One quad per button, in [`MenuAction::ALL`] order.
    pub buttons: [Quad; MenuAction::ALL.len()],
    /// Background panel of the credits overlay.
    pub credits_panel: Quad,
    /// Top-left corner of the credits title.
    pub credits_title: (f32, f32),
    /// Top-left corner of the first credits line.
    pub credits_lines: (f32, f32),
}

impl MenuLayout {
    /// Builds the layout for a drawable of `width`×`height` pixels.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let size = (width.max(1), height.max(1));
        let width_f = size.0 as f32;
        let height_f = size.1 as f32;

        let panel_height = MENU_PADDING * 2.0
            + MENU_TITLE_HEIGHT
            + MENU_SUBTITLE_HEIGHT
            + MENU_BUTTONS_GAP
            + MENU_BUTTON_HEIGHT * MenuAction::ALL.len() as f32
            + MENU_BUTTON_GAP * (MenuAction::ALL.len() - 1) as f32;
        let left = (width_f - MENU_PANEL_WIDTH - MENU_MARGIN).max(MENU_MARGIN);
        let top = ((height_f - panel_height) * 0.5).max(MENU_MARGIN);
        let panel = rect_quad(left, top, MENU_PANEL_WIDTH, panel_height);

        let buttons_x = left + MENU_PADDING;
        let buttons_y =
            top + MENU_PADDING + MENU_TITLE_HEIGHT + MENU_SUBTITLE_HEIGHT + MENU_BUTTONS_GAP;
        let buttons_width = MENU_PANEL_WIDTH - MENU_PADDING * 2.0;
        let mut buttons = [rect_quad(0.0, 0.0, 0.0, 0.0); MenuAction::ALL.len()];
        for (index, button) in buttons.iter_mut().enumerate() {
            let y = index as f32 * (MENU_BUTTON_HEIGHT + MENU_BUTTON_GAP) + buttons_y;
            *button = rect_quad(buttons_x, y, buttons_width, MENU_BUTTON_HEIGHT);
        }

        let credits_left = ((width_f - CREDITS_PANEL_WIDTH) * 0.5).max(0.0);
        let credits_top = ((height_f - CREDITS_PANEL_HEIGHT) * 0.5).max(0.0);
        let credits_panel = rect_quad(
            credits_left,
            credits_top,
            CREDITS_PANEL_WIDTH,
            CREDITS_PANEL_HEIGHT,
        );

        Self {
            size,
            panel,
            title: (left + MENU_PADDING, top + MENU_PADDING),
            subtitle: (
                left + MENU_PADDING + 2.0,
                top + MENU_PADDING + MENU_TITLE_HEIGHT,
            ),
            buttons,
            credits_panel,
            credits_title: (credits_left + 24.0, credits_top + 20.0),
            credits_lines: (credits_left + 24.0, credits_top + 78.0),
        }
    }

    /// Index of the button under `(x, y)`, or `None` outside every button.
    #[must_use]
    pub fn button_at(&self, x: f32, y: f32) -> Option<usize> {
        self.buttons
            .iter()
            .position(|button| quad_contains(*button, x, y))
    }

    /// Centre of button `index`, for hit tests and the smoke test.
    #[cfg(test)]
    #[must_use]
    pub fn button_center(&self, index: usize) -> Option<(f32, f32)> {
        self.buttons.get(index).map(|button| {
            let (x, y, w, h) = bounds(*button);
            (x + w * 0.5, y + h * 0.5)
        })
    }
}

/// Main-menu state: focus index and whether the credits overlay is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MainMenu {
    focus: usize,
    credits: bool,
}

impl MainMenu {
    /// Menu focused on Play with the credits overlay closed.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            focus: 0,
            credits: false,
        }
    }

    /// Returns the focus to Play and closes the credits overlay.
    pub fn reset(&mut self) {
        self.focus = 0;
        self.credits = false;
    }

    /// Index of the focused button (unit tests and smoke test).
    #[cfg(test)]
    #[must_use]
    pub const fn focus(&self) -> usize {
        self.focus
    }

    /// Whether the credits overlay is open.
    #[must_use]
    pub const fn credits_open(&self) -> bool {
        self.credits
    }

    /// Moves the focus one button forward (`delta > 0`) or backwards
    /// (`delta < 0`), wrapping around. The credits overlay ignores navigation.
    pub fn move_focus(&mut self, delta: i32) {
        if self.credits || delta == 0 {
            return;
        }
        let count = MenuAction::ALL.len();
        if delta < 0 {
            self.focus = (self.focus + count - 1) % count;
        } else {
            self.focus = (self.focus + 1) % count;
        }
    }

    /// Selects a valid button directly, for tests and external focus changes.
    #[cfg(test)]
    pub fn set_focus(&mut self, index: usize) {
        if index < MenuAction::ALL.len() {
            self.focus = index;
        }
    }

    /// Updates the focus from a mouse position; returns whether a button is
    /// under the pointer. The credits overlay has no hover target.
    pub fn hover(&mut self, width: u32, height: u32, x: i32, y: i32) -> bool {
        if self.credits {
            return false;
        }
        let layout = MenuLayout::new(width, height);
        let Some(index) = layout.button_at(x as f32, y as f32) else {
            return false;
        };
        self.focus = index;
        true
    }

    /// Handles a left click: closes the credits overlay or activates the
    /// button under the pointer. Returns the requested action, if any.
    pub fn click(&mut self, width: u32, height: u32, x: i32, y: i32) -> Option<MenuAction> {
        if self.credits {
            self.credits = false;
            return None;
        }
        let layout = MenuLayout::new(width, height);
        let index = layout.button_at(x as f32, y as f32)?;
        self.focus = index;
        self.activate()
    }

    /// Activates the focused button. Credits opens its overlay and returns
    /// `Some(Credits)`; a second activation closes it and returns `None`.
    pub fn activate(&mut self) -> Option<MenuAction> {
        if self.credits {
            self.credits = false;
            return None;
        }
        let action = *MenuAction::ALL.get(self.focus)?;
        if action == MenuAction::Credits {
            self.credits = true;
        }
        Some(action)
    }

    /// Closes the credits overlay; returns whether it was open.
    pub fn close_credits(&mut self) -> bool {
        let was_open = self.credits;
        self.credits = false;
        was_open
    }

    /// Draws the panel or the credits overlay after the menu scene.
    ///
    /// Returns the draw calls added by the panel, including its text quads.
    pub fn draw(&self, renderer: &mut Renderer) -> u32 {
        let (width, height) = renderer.size();
        let layout = MenuLayout::new(width, height);
        let before = renderer.draw_calls();
        if self.credits {
            Self::draw_credits(renderer, &layout);
        } else {
            self.draw_panel(renderer, &layout);
        }
        renderer.draw_calls().saturating_sub(before)
    }

    fn draw_panel(&self, renderer: &mut Renderer, layout: &MenuLayout) {
        let (panel_x, panel_y, panel_w, panel_h) = bounds(layout.panel);
        {
            let shapes = renderer.begin_2d();
            shapes.rect(panel_x, panel_y, panel_w, panel_h, MENU_BG);
            shapes.border(panel_x, panel_y, panel_w, panel_h, 2.0, MENU_BORDER);
            for (index, button) in layout.buttons.iter().enumerate() {
                let (x, y, w, h) = bounds(*button);
                let selected = index == self.focus;
                shapes.rect(
                    x,
                    y,
                    w,
                    h,
                    if selected {
                        MENU_BUTTON_FOCUS
                    } else {
                        MENU_BUTTON
                    },
                );
                shapes.border(
                    x,
                    y,
                    w,
                    h,
                    1.0,
                    if selected {
                        MENU_BORDER
                    } else {
                        MENU_BUTTON_BORDER
                    },
                );
            }
        }
        renderer.end_2d();

        let _ = renderer.draw_text_large(
            "OPENSTRIKE",
            px(layout.title.0),
            px(layout.title.1),
            MENU_TITLE_COLOR,
        );
        let _ = renderer.draw_text(
            "MAIN MENU",
            px(layout.subtitle.0),
            px(layout.subtitle.1),
            MENU_DIM,
        );
        for (index, action) in MenuAction::ALL.iter().enumerate() {
            let Some(button) = layout.buttons.get(index) else {
                continue;
            };
            let (x, y, w, h) = bounds(*button);
            let label = action.label();
            let (text_w, text_h) = renderer.measure_text(label);
            let text_x = x + (w - text_w as f32) * 0.5;
            let text_y = y + (h - text_h as f32) * 0.5;
            let color = if index == self.focus {
                MENU_TEXT
            } else {
                MENU_DIM
            };
            let _ = renderer.draw_text(label, px(text_x), px(text_y), color);
        }
    }

    fn draw_credits(renderer: &mut Renderer, layout: &MenuLayout) {
        let (panel_x, panel_y, panel_w, panel_h) = bounds(layout.credits_panel);
        {
            let shapes = renderer.begin_2d();
            shapes.rect(panel_x, panel_y, panel_w, panel_h, MENU_BG);
            shapes.border(panel_x, panel_y, panel_w, panel_h, 2.0, MENU_BORDER);
        }
        renderer.end_2d();

        let _ = renderer.draw_text_large(
            "CREDITS",
            px(layout.credits_title.0),
            px(layout.credits_title.1),
            MENU_TITLE_COLOR,
        );
        for (index, line) in CREDITS_LINES.iter().enumerate() {
            let y = layout.credits_lines.1 + index as f32 * 30.0;
            let color = if index == CREDITS_LINES.len() - 1 {
                MENU_DIM
            } else {
                MENU_TEXT
            };
            let _ = renderer.draw_text(line, px(layout.credits_lines.0), px(y), color);
        }
    }
}

impl Default for MainMenu {
    fn default() -> Self {
        Self::new()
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

/// Whether an axis-aligned quad contains `(x, y)`, borders included.
#[inline]
fn quad_contains(quad: Quad, x: f32, y: f32) -> bool {
    let (left, top, width, height) = bounds(quad);
    x >= left && x <= left + width && y >= top && y <= top + height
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
    fn the_panel_and_buttons_fit_at_both_resolutions() {
        for (width, height) in [(1280_u32, 720_u32), (1024, 768)] {
            let layout = MenuLayout::new(width, height);
            let (x, y, w, h) = bounds(layout.panel);
            assert_eq!(layout.size, (width, height));
            assert_eq!(w, MENU_PANEL_WIDTH);
            assert!(x >= 0.0 && x + w <= width as f32);
            assert!(y >= 0.0 && y + h <= height as f32);
            for (index, button) in layout.buttons.iter().enumerate() {
                let (bx, by, bw, bh) = bounds(*button);
                assert!(bx >= x && bx + bw <= x + w, "button {index} out of panel");
                assert!(by >= y && by + bh <= y + h, "button {index} out of panel");
                assert_eq!(bw, MENU_PANEL_WIDTH - MENU_PADDING * 2.0);
                assert!(layout.button_center(index).is_some());
            }
            // Consecutive buttons do not overlap.
            for pair in layout.buttons.windows(2) {
                let (_, first_y, _, first_h) = bounds(pair[0]);
                let (_, second_y, _, _) = bounds(pair[1]);
                assert!(first_y + first_h <= second_y);
            }
        }
    }

    #[test]
    fn focus_wraps_and_activation_maps_every_button() {
        let mut menu = MainMenu::new();
        assert_eq!(menu.focus(), 0);
        assert_eq!(menu.activate(), Some(MenuAction::Play));

        menu.move_focus(-1);
        assert_eq!(menu.focus(), 4);
        assert_eq!(menu.activate(), Some(MenuAction::Quit));

        menu.reset();
        for expected in [
            MenuAction::Play,
            MenuAction::Multiplayer,
            MenuAction::Settings,
            MenuAction::Credits,
            MenuAction::Quit,
        ] {
            assert_eq!(menu.activate(), Some(expected));
            // Credits leaves its overlay open, which pauses navigation until
            // it is closed; close it so the next button is reachable.
            if expected == MenuAction::Credits {
                assert!(menu.credits_open());
                assert!(menu.close_credits());
            }
            menu.move_focus(1);
        }
        assert_eq!(menu.focus(), 0);

        menu.set_focus(3);
        assert_eq!(menu.activate(), Some(MenuAction::Credits));
        assert!(menu.credits_open());
        assert_eq!(menu.activate(), None);
        assert!(!menu.credits_open());
        menu.set_focus(99);
        assert_eq!(menu.focus(), 3);
    }

    #[test]
    fn mouse_hover_and_click_select_the_button_under_the_pointer() {
        let layout = MenuLayout::new(1280, 720);
        let mut menu = MainMenu::new();
        let centre = layout.button_center(3).expect("the credits button exists");
        assert!(menu.hover(1280, 720, centre.0 as i32, centre.1 as i32));
        assert_eq!(menu.focus(), 3);
        assert_eq!(
            menu.click(1280, 720, centre.0 as i32, centre.1 as i32),
            Some(MenuAction::Credits)
        );
        assert!(menu.credits_open());

        // A click closes the credits overlay; a click outside every button
        // changes nothing.
        assert_eq!(menu.click(1280, 720, 1, 1), None);
        assert!(!menu.credits_open());
        assert!(!menu.hover(1280, 720, 1, 1));
        assert_eq!(menu.click(1280, 720, 1, 1), None);
    }

    #[test]
    fn credits_contain_the_licences_and_the_authors() {
        assert!(CREDITS_LINES.iter().any(|line| line.contains("OpenStrike")));
        assert!(CREDITS_LINES.iter().any(|line| line.contains("GPL")));
        assert!(CREDITS_LINES.iter().any(|line| line.contains("Rajdhani")));
        assert!(CREDITS_LINES.iter().any(|line| line.contains("SDL2")));
    }
}
