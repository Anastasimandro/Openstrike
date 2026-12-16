// Copyright (c) 2026 OpenStrike Project
// buy_menu.rs is part of OpenStrike.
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

//! The simple buy menu of task `10b`: a panel over the HUD with the six buy
//! categories of `sistemas/06` §4 and the items of the selected one.
//!
//! The menu reads the confirmed economy of the host ([`Economy`]) and the
//! conditions of the round ([`BuyConditions`]); it never writes money or
//! weapons itself. Every price comes from the item (`BuyItem::price`), which
//! reads the weapon table of `8a` or the equipment table of `10b`, so no price
//! is duplicated here.
//!
//! Look and cost: one translucent panel, its border, the tab highlight and the
//! selected row share **one** draw call of the `7a-2` shape batch, and each
//! line of text is one call of `7a-1` (at most eleven rows plus title, money
//! and six tabs, well inside the 150-call budget of `AGENTS.md` §4). The
//! lines are built into [`FixedStr`] buffers on the stack, so an open menu
//! allocates nothing in the frame ([`crate::renderer::text`] caches the
//! lines it has drawn before).

// The layout works in pixel coordinates far below 2^24, so both f32
// conversions are exact, and the menu draws in whole pixels by design.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
// Whether an accessor is `const` is not part of the `10b` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

use openstrike_core::fixed::FixedStr;
use openstrike_core::game::economy::{BuyCategory, BuyConditions, BuyItem, Economy, BUY_LIST_MAX};
use openstrike_core::hud_state::{format_i32, HUD_NUMBER_MAX};
use openstrike_core::weapons::table::WeaponId;

use crate::renderer::draw2d::{rect_quad, Quad};
use crate::renderer::Renderer;

/// Width of the menu panel, in pixels.
pub const BUY_MENU_WIDTH: f32 = 380.0;

/// Outer padding of the panel, in pixels.
pub const BUY_MENU_PADDING: f32 = 12.0;

/// Height of the title line, in pixels.
pub const BUY_MENU_TITLE_HEIGHT: f32 = 34.0;

/// Height of the tab row, in pixels.
pub const BUY_MENU_TABS_HEIGHT: f32 = 26.0;

/// Height of one item row, in pixels.
pub const BUY_MENU_ROW_HEIGHT: f32 = 22.0;

/// Horizontal padding of a text line inside the panel, in pixels.
pub const BUY_MENU_TEXT_PADDING: f32 = 10.0;

/// Left edge of the panel, in pixels.
pub const BUY_MENU_LEFT: f32 = 24.0;

/// Top margin when the panel does not fit, in pixels.
pub const BUY_MENU_MARGIN: f32 = 16.0;

/// Width of one category tab, in pixels.
pub const BUY_MENU_TAB_WIDTH: f32 = 58.0;

/// Longest item line: a name of up to 24 characters, `"  $"` and a number.
pub const BUY_LINE_MAX: usize = 40;

/// Longest title line: `"BUY  $16000"`.
pub const BUY_TITLE_MAX: usize = 24;

/// Background of the panel: dark and translucent, the world shows through.
pub const BUY_MENU_BG: [f32; 4] = [0.04, 0.05, 0.07, 0.86];

/// One-pixel frame of the panel.
pub const BUY_MENU_BORDER: [f32; 4] = [1.0, 1.0, 1.0, 0.22];

/// Highlight of the active tab and of the selected row.
pub const BUY_MENU_HIGHLIGHT: [f32; 4] = [1.0, 1.0, 1.0, 0.12];

/// Title, tabs and affordable prices.
pub const BUY_MENU_TEXT: [f32; 4] = [0.96, 0.96, 0.93, 1.0];

/// Money balance in the title, the green-yellow of the HUD.
pub const BUY_MENU_MONEY: [f32; 4] = [0.66, 0.92, 0.30, 1.0];

/// Tab that is not active.
pub const BUY_MENU_TAB_DIM: [f32; 4] = [0.60, 0.62, 0.66, 1.0];

/// Price the player cannot pay yet.
pub const BUY_MENU_PRICE_RED: [f32; 4] = [0.93, 0.30, 0.24, 1.0];

/// Geometry of the menu panel for a drawable size and a row count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuyMenuLayout {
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
    /// Top-left corner of the first item row.
    pub rows_origin: (f32, f32),
    /// Rows the panel has room for this frame.
    pub rows: usize,
}

impl BuyMenuLayout {
    /// Builds the layout of a drawable of `width`×`height` pixels with
    /// `rows` item rows and tab `category`.
    ///
    /// The panel sits on the left of the viewport, vertically centred, so it
    /// never covers the crosshair or the bottom HUD at 1280×720 or 1024×768.
    #[must_use]
    pub fn new(width: u32, height: u32, rows: usize, category: BuyCategory) -> Self {
        let size = (width.max(1), height.max(1));
        let width_f = size.0 as f32;
        let height_f = size.1 as f32;
        let left = BUY_MENU_LEFT.min((width_f - BUY_MENU_WIDTH).max(0.0));
        let rows = rows.min(BUY_LIST_MAX);
        let header = BUY_MENU_PADDING.mul_add(2.0, BUY_MENU_TITLE_HEIGHT) + BUY_MENU_TABS_HEIGHT;
        let panel_height = (rows as f32).mul_add(BUY_MENU_ROW_HEIGHT, header);
        let top = ((height_f - panel_height) / 2.0).max(BUY_MENU_MARGIN);
        let tabs_x = left + BUY_MENU_PADDING;
        let tabs_y = top + BUY_MENU_PADDING + BUY_MENU_TITLE_HEIGHT;
        let tab_index = BuyCategory::ALL
            .iter()
            .position(|entry| *entry == category)
            .unwrap_or(0) as f32;
        let rows_y = tabs_y + BUY_MENU_TABS_HEIGHT;
        Self {
            size,
            panel: rect_quad(left, top, BUY_MENU_WIDTH, panel_height),
            active_tab: rect_quad(
                tab_index.mul_add(BUY_MENU_TAB_WIDTH, tabs_x),
                tabs_y,
                BUY_MENU_TAB_WIDTH,
                20.0,
            ),
            selected_row: rect_quad(
                left + BUY_MENU_PADDING,
                rows_y,
                BUY_MENU_WIDTH - (BUY_MENU_PADDING + BUY_MENU_PADDING),
                BUY_MENU_ROW_HEIGHT,
            ),
            title_text: (left + BUY_MENU_PADDING, top + BUY_MENU_PADDING),
            tabs_origin: (tabs_x, tabs_y),
            rows_origin: (
                left + BUY_MENU_PADDING + BUY_MENU_TEXT_PADDING,
                rows_y + 3.0,
            ),
            rows,
        }
    }
}

/// Builds the line of `item` (`"AK-47  $2700"`) into `out` on the stack.
///
/// `scratch` is the caller's number buffer, as in the HUD formatters, so the
/// frame path never allocates.
pub fn item_line<'out>(
    item: BuyItem,
    scratch: &mut FixedStr<HUD_NUMBER_MAX>,
    out: &'out mut FixedStr<BUY_LINE_MAX>,
) -> &'out str {
    out.clear();
    let _ = out.push_str(item.label());
    let _ = out.push_str("  $");
    let _ = out.push_str(format_i32(i32::from(item.price()), scratch));
    out.as_str()
}

/// Builds the title line of `economy` (`"BUY  $800"`) into `out`.
pub fn title_line<'out>(
    economy: &Economy,
    scratch: &mut FixedStr<HUD_NUMBER_MAX>,
    out: &'out mut FixedStr<BUY_TITLE_MAX>,
) -> &'out str {
    out.clear();
    let _ = out.push_str("BUY  $");
    let _ = out.push_str(format_i32(i32::from(economy.money()), scratch));
    out.as_str()
}

/// The simple buy menu of `10b`: open flag, active tab, selected row and the
/// counters of the last frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuyMenu {
    open: bool,
    category: BuyCategory,
    selection: usize,
    draw_calls: u32,
    quads: u32,
}

impl BuyMenu {
    /// A closed menu on its first tab.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            open: false,
            category: BuyCategory::Rifles,
            selection: 0,
            draw_calls: 0,
            quads: 0,
        }
    }

    /// Whether the menu is drawn.
    #[inline]
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the menu on its current tab.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Closes the menu.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Opens a closed menu and closes an open one.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Active buy category.
    #[inline]
    #[must_use]
    pub const fn category(&self) -> BuyCategory {
        self.category
    }

    /// Selects a category and puts the cursor back on its first row.
    pub fn set_category(&mut self, category: BuyCategory) {
        self.category = category;
        self.selection = 0;
    }

    /// Moves to the next (`forward`) or previous tab, wrapping around.
    pub fn cycle_category(&mut self, forward: bool) {
        let count = BuyCategory::ALL.len();
        let index = BuyCategory::ALL
            .iter()
            .position(|entry| *entry == self.category)
            .unwrap_or(0);
        let next = if forward {
            (index + 1) % count
        } else {
            (index + count - 1) % count
        };
        self.set_category(BuyCategory::ALL[next]);
    }

    /// Index of the selected row of the active category.
    #[inline]
    #[must_use]
    pub const fn selection(&self) -> usize {
        self.selection
    }

    /// Moves the row cursor by `delta`, clamped to the rows of the active tab.
    pub fn move_selection(&mut self, delta: i32, rows: usize) {
        if rows == 0 {
            self.selection = 0;
            return;
        }
        let max = rows - 1;
        let current = i64::try_from(self.selection).unwrap_or(0) + i64::from(delta);
        let clamped = current.clamp(0, i64::try_from(max).unwrap_or(0));
        self.selection = usize::try_from(clamped).unwrap_or(0);
    }

    /// Draws one frame of the menu over the HUD; returns the draw calls.
    ///
    /// A closed menu draws nothing and costs nothing. An open menu draws one
    /// shape batch (panel, border, tab highlight, selected row) plus one text
    /// line per title, tab and visible item. The conditions of the host choose
    /// the price colour: a price the player cannot afford is red, and the
    /// title is dimmed while buying is not allowed.
    #[allow(clippy::too_many_lines)] // the draw order is the layout contract
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        economy: &Economy,
        conditions: BuyConditions,
    ) -> u32 {
        if !self.open {
            self.draw_calls = 0;
            self.quads = 0;
            return 0;
        }
        let (width, height) = renderer.size();
        let calls_before = renderer.draw_calls();

        let mut list = [BuyItem::Weapon(WeaponId::Glock); BUY_LIST_MAX];
        let rows = self.category.items(&mut list);
        if rows == 0 {
            self.selection = 0;
        } else {
            self.selection = self.selection.min(rows - 1);
        }
        let layout = BuyMenuLayout::new(width, height, rows, self.category);

        let mut scratch = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut title_text = FixedStr::<BUY_TITLE_MAX>::new();
        let title = title_line(economy, &mut scratch, &mut title_text);
        let mut lines = [FixedStr::<BUY_LINE_MAX>::new(); BUY_LIST_MAX];
        let mut affordable = [false; BUY_LIST_MAX];
        for index in 0..rows {
            let _ = item_line(list[index], &mut scratch, &mut lines[index]);
            affordable[index] = economy.can_afford(list[index].price());
        }
        let allowed = conditions.buy_phase && conditions.in_buy_zone;

        let (panel_x, panel_y, panel_w, panel_h) = bounds(layout.panel);
        let (tab_x, tab_y, tab_w, tab_h) = bounds(layout.active_tab);
        let (sel_x, sel_y, sel_w, sel_h) = bounds(layout.selected_row);
        self.quads = {
            let shapes = renderer.begin_2d();
            shapes.rect(panel_x, panel_y, panel_w, panel_h, BUY_MENU_BG);
            shapes.border(panel_x, panel_y, panel_w, panel_h, 1.0, BUY_MENU_BORDER);
            shapes.rect(tab_x, tab_y, tab_w, tab_h, BUY_MENU_HIGHLIGHT);
            if rows > 0 {
                shapes.rect(
                    sel_x,
                    (self.selection as f32).mul_add(BUY_MENU_ROW_HEIGHT, sel_y),
                    sel_w,
                    sel_h,
                    BUY_MENU_HIGHLIGHT,
                );
            }
            shapes.quad_count()
        };
        renderer.end_2d();

        let title_color = if allowed {
            BUY_MENU_MONEY
        } else {
            BUY_MENU_TAB_DIM
        };
        let _ = renderer.draw_text(
            title,
            px(layout.title_text.0),
            px(layout.title_text.1),
            title_color,
        );
        for (index, category) in BuyCategory::ALL.iter().enumerate() {
            let color = if *category == self.category {
                BUY_MENU_TEXT
            } else {
                BUY_MENU_TAB_DIM
            };
            let x = (index as f32).mul_add(BUY_MENU_TAB_WIDTH, layout.tabs_origin.0 + 4.0);
            let _ = renderer.draw_text(category.label(), px(x), px(layout.tabs_origin.1), color);
        }
        for index in 0..rows {
            let color = if !allowed || !affordable[index] {
                BUY_MENU_PRICE_RED
            } else {
                BUY_MENU_TEXT
            };
            let y = (index as f32).mul_add(BUY_MENU_ROW_HEIGHT, layout.rows_origin.1);
            let _ = renderer.draw_text(
                lines[index].as_str(),
                px(layout.rows_origin.0),
                px(y),
                color,
            );
        }

        self.draw_calls = renderer.draw_calls().saturating_sub(calls_before);
        self.draw_calls
    }

    /// Draw calls the last [`BuyMenu::draw`] issued.
    #[must_use]
    pub fn draw_calls(&self) -> u32 {
        self.draw_calls
    }

    /// Quads the last [`BuyMenu::draw`] appended to the shape batch.
    #[must_use]
    pub fn quads(&self) -> u32 {
        self.quads
    }
}

impl Default for BuyMenu {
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
    use openstrike_core::game::economy::Equipment;
    use openstrike_core::weapons::table::weapon_price;

    #[test]
    fn the_menu_shows_the_table_prices() {
        let mut scratch = FixedStr::<HUD_NUMBER_MAX>::new();
        for weapon in [
            WeaponId::Ak47,
            WeaponId::M4A4,
            WeaponId::Awp,
            WeaponId::Deagle,
            WeaponId::Glock,
        ] {
            let mut line = FixedStr::<BUY_LINE_MAX>::new();
            let text = item_line(BuyItem::Weapon(weapon), &mut scratch, &mut line);
            let price = format!("{}", weapon_price(weapon));
            assert!(
                text.ends_with(&price),
                "{text} must end with the table price {price}"
            );
            assert!(text.contains(weapon_data_name(weapon)));
        }
        let mut line = FixedStr::<BUY_LINE_MAX>::new();
        let text = item_line(
            BuyItem::Equipment(Equipment::DefuseKit),
            &mut scratch,
            &mut line,
        );
        assert_eq!(text, "Defuse Kit  $400");
    }

    fn weapon_data_name(weapon: WeaponId) -> &'static str {
        openstrike_core::weapons::table::weapon_name(weapon)
    }

    #[test]
    fn the_title_carries_the_balance() {
        let mut economy = Economy::new();
        let mut scratch = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut title = FixedStr::<BUY_TITLE_MAX>::new();
        assert_eq!(title_line(&economy, &mut scratch, &mut title), "BUY  $800");
        let _ = economy.add(16_000);
        assert_eq!(
            title_line(&economy, &mut scratch, &mut title),
            "BUY  $16000"
        );
    }

    #[test]
    fn every_category_fits_the_panel_with_the_rifles_full() {
        for category in BuyCategory::ALL {
            let mut list = [BuyItem::Weapon(WeaponId::Glock); BUY_LIST_MAX];
            let rows = category.items(&mut list);
            let layout = BuyMenuLayout::new(1280, 720, rows, category);
            assert_eq!(layout.rows, rows);
            let (x, y, w, h) = bounds(layout.panel);
            assert_eq!(w, BUY_MENU_WIDTH);
            assert!(
                x + w < 1280.0 * 0.5,
                "the panel stays left of the crosshair"
            );
            assert!(y >= 0.0 && y + h <= 720.0);
            let (_, _, tab_w, _) = bounds(layout.active_tab);
            assert_eq!(tab_w, BUY_MENU_TAB_WIDTH);
            assert_eq!(
                layout.rows_origin.1 - layout.tabs_origin.1,
                BUY_MENU_TABS_HEIGHT + 3.0
            );
            assert!(BUY_MENU_PADDING > 0.0);
        }
        let mut list = [BuyItem::Weapon(WeaponId::Glock); BUY_LIST_MAX];
        assert_eq!(BuyCategory::Rifles.items(&mut list), 11);
    }

    #[test]
    fn the_cursor_and_tabs_wrap_and_clamp() {
        let mut menu = BuyMenu::new();
        assert!(!menu.is_open());
        assert_eq!(menu.draw_calls(), 0);
        menu.toggle();
        assert!(menu.is_open());
        let start = menu.category();
        menu.cycle_category(true);
        assert_ne!(menu.category(), start);
        menu.cycle_category(false);
        assert_eq!(menu.category(), start);
        menu.move_selection(99, 5);
        assert_eq!(menu.selection(), 4);
        menu.move_selection(1, 5);
        assert_eq!(menu.selection(), 4, "the cursor clamps at the last row");
        menu.move_selection(-99, 5);
        assert_eq!(menu.selection(), 0);
        menu.set_category(BuyCategory::Pistols);
        assert_eq!(menu.category(), BuyCategory::Pistols);
        assert_eq!(menu.selection(), 0);
        menu.close();
        assert!(!menu.is_open());
    }

    #[test]
    fn a_closed_menu_starts_with_no_cost() {
        let menu = BuyMenu::new();
        assert!(!menu.is_open());
        assert_eq!(menu.draw_calls(), 0);
        assert_eq!(menu.quads(), 0);
        assert_eq!(menu, BuyMenu::default());
        // The conditions type of the host defaults to "cannot buy", so a
        // missing fact never opens a purchase.
        let conditions = BuyConditions::default();
        assert!(!conditions.buy_phase);
        assert!(!conditions.in_buy_zone);
        assert!(!conditions.slot_free);
    }
}
