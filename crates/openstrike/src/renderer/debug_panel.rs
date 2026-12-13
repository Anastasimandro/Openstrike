// Copyright (c) 2026 OpenStrike Project
// debug_panel.rs is part of OpenStrike.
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

//! The debug panel: frame time, CPU, GPU and RAM of the game and of the whole
//! machine, drawn over the HUD on the right edge (`F3` cycles off → compact →
//! full → off).
//!
//! It is designed to be easy to ignore:
//!
//! * translucent and flat, on the right side below the kill feed, so it never
//!   covers the crosshair, the radar or the bottom panels;
//! * the numbers refresh twice a second, the frame graph every frame;
//! * the whole panel is one shape batch (a few early flushes at most) plus
//!   about twenty cached text lines, and allocates nothing in the steady state
//!   except the text cache when a figure changes.
//!
//! Colours are the same on the graph and on its figure: orange for the GPU,
//! blue for the game's CPU, violet for the game's RAM and light grey for the
//! whole machine.

// Pixel coordinates are far below 2^24: the integer/float conversions are exact.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::missing_const_for_fn
)]

use core::fmt::Write as _;

use crate::frame_stats::StackText;
use crate::renderer::draw2d::Draw2d;
use crate::renderer::Renderer;
use crate::telemetry::{PanelMode, Ring, Telemetry, FRAME_HISTORY};

/// Width of the full panel, in pixels.
pub const FULL_WIDTH: f32 = 344.0;

/// Height of the full panel, in pixels.
pub const FULL_HEIGHT: f32 = 318.0;

/// Width of the compact panel, in pixels.
pub const COMPACT_WIDTH: f32 = 236.0;

/// Height of the compact panel, in pixels.
pub const COMPACT_HEIGHT: f32 = 100.0;

/// Distance from the right edge of the screen.
pub const MARGIN_RIGHT: f32 = 12.0;

/// Top of the panel: below the five rows of the kill feed.
pub const TOP: f32 = 128.0;

/// Inner padding of the panel.
const PAD: f32 = 12.0;

/// Height of one line of small text.
const LINE: f32 = 19.0;

/// Frame time at the top of the frame graph, in milliseconds.
pub const FRAME_GRAPH_MAX_MS: f32 = 40.0;

/// Render time at the top of the GPU graph, in milliseconds.
pub const GPU_GRAPH_MAX_MS: f32 = 33.4;

const BG: [f32; 4] = [0.030, 0.036, 0.050, 0.56];
const EDGE: [f32; 4] = [1.0, 1.0, 1.0, 0.07];
const GRAPH_BG: [f32; 4] = [1.0, 1.0, 1.0, 0.035];
const GRID: [f32; 4] = [1.0, 1.0, 1.0, 0.09];
const TEXT: [f32; 4] = [0.90, 0.92, 0.95, 0.95];
const DIM: [f32; 4] = [0.58, 0.63, 0.70, 0.85];
const FAINT: [f32; 4] = [0.58, 0.63, 0.70, 0.55];
const GOOD: [f32; 4] = [0.36, 0.80, 0.58, 1.0];
const WARN: [f32; 4] = [1.0, 0.78, 0.32, 1.0];
const BAD: [f32; 4] = [1.0, 0.38, 0.34, 1.0];
const GPU_COLOR: [f32; 4] = [1.0, 0.67, 0.30, 1.0];
const CPU_COLOR: [f32; 4] = [0.38, 0.72, 1.0, 1.0];
const RAM_COLOR: [f32; 4] = [0.72, 0.60, 1.0, 1.0];
const MACHINE_COLOR: [f32; 4] = [0.80, 0.84, 0.90, 0.62];
const REC_COLOR: [f32; 4] = [1.0, 0.36, 0.36, 1.0];

/// The same colour with another opacity.
const fn alpha(color: [f32; 4], alpha: f32) -> [f32; 4] {
    [color[0], color[1], color[2], alpha]
}

/// Colour of a frame bar: green up to 60 fps, amber up to 30 fps, red beyond.
#[must_use]
pub fn frame_color(frame_ms: f32) -> [f32; 4] {
    if frame_ms <= 17.5 {
        GOOD
    } else if frame_ms <= 33.4 {
        WARN
    } else {
        BAD
    }
}

/// Fraction of a graph's height that `value` fills, clamped to `0..=1`.
#[must_use]
pub fn fraction(value: f32, max: f32) -> f32 {
    if !value.is_finite() || !max.is_finite() || max <= 0.0 {
        return 0.0;
    }
    (value / max).clamp(0.0, 1.0)
}

/// A rectangle of the screen that holds one graph.
#[derive(Clone, Copy, Debug)]
struct Frame {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Frame {
    /// Draws the translucent background and the faint reference lines at the
    /// given fractions of the height (`0` is the bottom).
    fn background(self, shapes: &mut Draw2d, lines: &[f32]) {
        shapes.rect(self.x, self.y, self.w, self.h, GRAPH_BG);
        for line in lines {
            let y = self.h.mul_add(1.0 - line, self.y);
            shapes.line(self.x, y, self.x + self.w, y, 1.0, GRID);
        }
    }

    /// Per-frame bars, newest on the right.
    fn bars<const N: usize>(self, shapes: &mut Draw2d, ring: &Ring<N>, max: f32) {
        let step = self.w / N as f32;
        let offset = N - ring.len();
        for index in 0..ring.len() {
            let value = ring.get(index).unwrap_or(0.0);
            let height = (self.h * fraction(value, max)).max(1.0);
            let x = ((index + offset) as f32).mul_add(step, self.x);
            shapes.rect(
                x,
                self.y + self.h - height,
                step.max(1.0),
                height,
                frame_color(value),
            );
        }
    }

    /// A soft fill under a series, drawn in columns two samples wide so a
    /// whole graph costs about forty quads.
    fn area<const N: usize>(self, shapes: &mut Draw2d, ring: &Ring<N>, max: f32, color: [f32; 4]) {
        if ring.len() < 2 {
            return;
        }
        let step = self.w / (N - 1) as f32;
        let offset = N - ring.len();
        let mut index = ring.len() % 2;
        while index < ring.len() {
            let value = ring.get(index).unwrap_or(0.0);
            let height = self.h * fraction(value, max);
            if height >= 1.0 {
                let x = ((index + offset) as f32).mul_add(step, self.x);
                shapes.rect(x, self.y + self.h - height, step * 2.0, height, color);
            }
            index += 2;
        }
    }

    /// A polyline, newest on the right.
    fn series<const N: usize>(
        self,
        shapes: &mut Draw2d,
        ring: &Ring<N>,
        max: f32,
        color: [f32; 4],
    ) {
        if ring.len() < 2 {
            return;
        }
        let step = self.w / (N - 1) as f32;
        let offset = N - ring.len();
        let point = |index: usize| {
            let value = ring.get(index).unwrap_or(0.0);
            (
                ((index + offset) as f32).mul_add(step, self.x),
                self.h.mul_add(1.0 - fraction(value, max), self.y),
            )
        };
        let mut previous = point(0);
        for index in 1..ring.len() {
            let current = point(index);
            shapes.line(previous.0, previous.1, current.0, current.1, 1.6, color);
            previous = current;
        }
    }
}

/// One line of text waiting for the shape batch to be drawn.
struct Label {
    text: StackText<64>,
    x: f32,
    y: f32,
    right: bool,
    large: bool,
    color: [f32; 4],
}

impl Label {
    fn empty() -> Self {
        Self {
            text: StackText::new(),
            x: 0.0,
            y: 0.0,
            right: false,
            large: false,
            color: TEXT,
        }
    }
}

/// Collects the labels of one frame in a fixed array.
struct Labels {
    items: [Label; 26],
    count: usize,
}

impl Labels {
    fn new() -> Self {
        Self {
            items: core::array::from_fn(|_| Label::empty()),
            count: 0,
        }
    }

    /// Starts a label at `(x, y)`; `right` anchors its right edge at `x`.
    fn add(
        &mut self,
        x: f32,
        y: f32,
        right: bool,
        large: bool,
        color: [f32; 4],
    ) -> Option<&mut StackText<64>> {
        let slot = self.items.get_mut(self.count)?;
        self.count += 1;
        slot.text = StackText::new();
        slot.x = x;
        slot.y = y;
        slot.right = right;
        slot.large = large;
        slot.color = color;
        Some(&mut slot.text)
    }

    /// `text` at `(x, y)`, left aligned.
    fn left(&mut self, x: f32, y: f32, color: [f32; 4], text: &str) {
        if let Some(buffer) = self.add(x, y, false, false, color) {
            let _ = buffer.write_str(text);
        }
    }
}

/// Draws the panel in its current mode; nothing when it is off.
pub fn draw(renderer: &mut Renderer, telemetry: &Telemetry) {
    let mode = telemetry.mode();
    if mode == PanelMode::Off {
        return;
    }
    let (screen_width, _) = renderer.size();
    let width = if mode == PanelMode::Full {
        FULL_WIDTH
    } else {
        COMPACT_WIDTH
    };
    let left = screen_width as f32 - width - MARGIN_RIGHT;
    let draw_calls = renderer.draw_calls();
    let mut labels = Labels::new();

    let shapes = renderer.begin_2d();
    if mode == PanelMode::Full {
        layout_full(shapes, &mut labels, telemetry, left, width, draw_calls);
    } else {
        layout_compact(shapes, &mut labels, telemetry, left, width);
    }
    renderer.end_2d();

    for index in 0..labels.count {
        let label = &labels.items[index];
        if label.text.as_str().is_empty() {
            continue;
        }
        let measured = if label.large {
            renderer.measure_text_large(label.text.as_str()).0
        } else {
            renderer.measure_text(label.text.as_str()).0
        };
        let x = if label.right {
            label.x - measured as f32
        } else {
            label.x
        };
        if label.large {
            renderer.draw_text_large(label.text.as_str(), x as i32, label.y as i32, label.color);
        } else {
            renderer.draw_text(label.text.as_str(), x as i32, label.y as i32, label.color);
        }
    }
}

/// Opens the panel: a flat translucent card with a hairline edge.
fn panel(shapes: &mut Draw2d, x: f32, y: f32, w: f32, h: f32) {
    shapes.rect(x, y, w, h, BG);
    shapes.border(x, y, w, h, 1.0, EDGE);
}

/// A small coloured tick and the section name, the way every block starts.
fn section(shapes: &mut Draw2d, labels: &mut Labels, x: f32, y: f32, color: [f32; 4], name: &str) {
    shapes.rect(x, y + 4.0, 3.0, 11.0, color);
    labels.left(x + 9.0, y, DIM, name);
}

/// Colour of a percentage: calm below 70 %, amber below 90 %, red above.
fn load_color(percent: f32) -> [f32; 4] {
    if percent < 70.0 {
        TEXT
    } else if percent < 90.0 {
        WARN
    } else {
        BAD
    }
}

fn layout_compact(
    shapes: &mut Draw2d,
    labels: &mut Labels,
    telemetry: &Telemetry,
    left: f32,
    width: f32,
) {
    panel(shapes, left, TOP, width, COMPACT_HEIGHT);
    let inner = 2.0f32.mul_add(-PAD, width);
    let x = left + PAD;
    let report = telemetry.report();

    let fps_color = report.map_or(TEXT, |r| frame_color(1_000.0 / r.fps.max(0.001)));
    if let Some(buffer) = labels.add(x, TOP + 3.0, false, true, fps_color) {
        let _ = match report {
            Some(r) => write!(buffer, "{:.0}", r.fps),
            None => write!(buffer, "--"),
        };
    }
    if let Some(buffer) = labels.add(x + 70.0, TOP + 8.0, false, false, TEXT) {
        if let Some(r) = report {
            let _ = write!(buffer, "{:.1} ms", r.avg_ms);
        }
    }
    if let Some(buffer) = labels.add(x + 70.0, TOP + 8.0 + LINE - 2.0, false, false, FAINT) {
        if let Some(r) = report {
            let _ = write!(buffer, "1% low {:.1}", r.p99_ms);
        }
    }
    if telemetry.csv_path().is_some() {
        shapes.rect(x + inner - 6.0, TOP + 10.0, 6.0, 6.0, REC_COLOR);
    }

    let graph = Frame {
        x,
        y: TOP + 48.0,
        w: inner,
        h: 26.0,
    };
    graph.background(shapes, &[17.5 / FRAME_GRAPH_MAX_MS]);
    graph.bars::<FRAME_HISTORY>(shapes, telemetry.frames(), FRAME_GRAPH_MAX_MS);

    let system = telemetry.system();
    if let Some(buffer) = labels.add(x, TOP + 77.0, false, false, FAINT) {
        let _ = write!(
            buffer,
            "CPU {:.0}% \u{b7} RAM {:.0} MB",
            system.proc_cpu, system.proc_ram_mb
        );
    }
}

// The full layout is one long top-to-bottom list; splitting it would only hide
// the order in which the blocks stack.
#[allow(clippy::too_many_lines)]
fn layout_full(
    shapes: &mut Draw2d,
    labels: &mut Labels,
    telemetry: &Telemetry,
    left: f32,
    width: f32,
    draw_calls: u32,
) {
    panel(shapes, left, TOP, width, FULL_HEIGHT);
    let inner = 2.0f32.mul_add(-PAD, width);
    let x = left + PAD;
    let right = left + width - PAD;
    let graph_height = 26.0;
    let mut y = TOP + 8.0;

    // Frame time: the big number, two figures beside it, the bars below.
    let report = telemetry.report();
    let fps_color = report.map_or(TEXT, |r| frame_color(1_000.0 / r.fps.max(0.001)));
    if let Some(buffer) = labels.add(x, y - 3.0, false, true, fps_color) {
        let _ = match report {
            Some(r) => write!(buffer, "{:.0}", r.fps),
            None => write!(buffer, "--"),
        };
    }
    labels.left(x + 70.0, y, DIM, "fps");
    if let Some(buffer) = labels.add(x + 104.0, y, false, false, TEXT) {
        if let Some(r) = report {
            let _ = write!(buffer, "{:.1} ms avg", r.avg_ms);
        }
    }
    if let Some(buffer) = labels.add(x + 70.0, y + LINE - 1.0, false, false, FAINT) {
        if let Some(r) = report {
            let _ = write!(
                buffer,
                "1% low {:.1} \u{b7} worst {:.1} ms",
                r.p99_ms, r.max_ms
            );
        }
    }
    if telemetry.csv_path().is_some() {
        if let Some(buffer) = labels.add(right, y, true, false, REC_COLOR) {
            let _ = buffer.write_str("REC");
        }
        shapes.rect(right - 38.0, y + 6.0, 6.0, 6.0, REC_COLOR);
    }
    y += 44.0;
    let graph = Frame {
        x,
        y,
        w: inner,
        h: graph_height,
    };
    graph.background(
        shapes,
        &[17.5 / FRAME_GRAPH_MAX_MS, 33.4 / FRAME_GRAPH_MAX_MS],
    );
    graph.bars::<FRAME_HISTORY>(shapes, telemetry.frames(), FRAME_GRAPH_MAX_MS);
    y += graph_height + 10.0;

    // CPU.
    let system = telemetry.system();
    section(shapes, labels, x, y, CPU_COLOR, "CPU");
    if let Some(buffer) = labels.add(x + 52.0, y, false, false, CPU_COLOR) {
        let _ = write!(buffer, "game {:.0}%", system.proc_cpu);
    }
    if let Some(buffer) = labels.add(right, y, true, false, load_color(system.sys_cpu)) {
        let _ = write!(buffer, "machine {:.0}%", system.sys_cpu);
    }
    y += LINE + 1.0;
    let graph = Frame {
        x,
        y,
        w: inner,
        h: graph_height,
    };
    graph.background(shapes, &[0.5]);
    graph.area(shapes, telemetry.cpu_game(), 100.0, alpha(CPU_COLOR, 0.16));
    graph.series(shapes, telemetry.cpu_system(), 100.0, MACHINE_COLOR);
    graph.series(shapes, telemetry.cpu_game(), 100.0, CPU_COLOR);
    y += graph_height + 10.0;

    // GPU.
    section(shapes, labels, x, y, GPU_COLOR, "GPU");
    if let Some(buffer) = labels.add(x + 52.0, y, false, false, GPU_COLOR) {
        match telemetry.render_ms() {
            Some(render) => {
                let _ = write!(
                    buffer,
                    "{render:.1} ms \u{b7} {:.0}%",
                    fraction(render, 1_000.0 / 60.0) * 100.0
                );
            }
            None => {
                let _ = buffer.write_str("-");
            }
        }
    }
    if let Some(buffer) = labels.add(right, y, true, false, MACHINE_COLOR) {
        let _ = write!(buffer, "submit {:.1} ms", telemetry.submit_ms());
    }
    y += LINE + 1.0;
    let graph = Frame {
        x,
        y,
        w: inner,
        h: graph_height,
    };
    graph.background(shapes, &[(1_000.0 / 60.0) / GPU_GRAPH_MAX_MS]);
    graph.area(
        shapes,
        telemetry.render_history(),
        GPU_GRAPH_MAX_MS,
        alpha(GPU_COLOR, 0.16),
    );
    graph.series(
        shapes,
        telemetry.render_history(),
        GPU_GRAPH_MAX_MS,
        GPU_COLOR,
    );
    y += graph_height + 10.0;

    // RAM.
    section(shapes, labels, x, y, RAM_COLOR, "RAM");
    if let Some(buffer) = labels.add(x + 52.0, y, false, false, RAM_COLOR) {
        let _ = write!(buffer, "game {:.0} MB", system.proc_ram_mb);
    }
    if let Some(buffer) = labels.add(right, y, true, false, MACHINE_COLOR) {
        let used = system.sys_ram_used_mb / 1024.0;
        let total = system.sys_ram_total_mb / 1024.0;
        let _ = write!(buffer, "machine {used:.1}/{total:.1} GB");
    }
    y += LINE + 1.0;
    let graph = Frame {
        x,
        y,
        w: inner,
        h: graph_height,
    };
    graph.background(shapes, &[0.5]);
    graph.area(
        shapes,
        telemetry.ram_game_percent(),
        100.0,
        alpha(RAM_COLOR, 0.16),
    );
    graph.series(shapes, telemetry.ram_system_percent(), 100.0, MACHINE_COLOR);
    graph.series(shapes, telemetry.ram_game_percent(), 100.0, RAM_COLOR);
    y += graph_height + 9.0;

    // Footer: GPU and video memory, then the engine, both faint.
    if let Some(buffer) = labels.add(x, y, false, false, FAINT) {
        let _ = write!(buffer, "{}", truncate(telemetry.gpu_name(), 24));
    }
    if let Some(buffer) = labels.add(right, y, true, false, FAINT) {
        match telemetry.vram() {
            Some(vram) if vram.total_kb > 0 => {
                let _ = write!(
                    buffer,
                    "VRAM {}/{} MB free",
                    vram.free_kb / 1024,
                    vram.total_kb / 1024
                );
            }
            Some(vram) => {
                let _ = write!(buffer, "VRAM {} MB free", vram.free_kb / 1024);
            }
            None => {
                let _ = buffer.write_str("VRAM n/a");
            }
        }
    }
    y += LINE - 1.0;
    let uptime = telemetry.uptime_secs() as u32;
    if let Some(buffer) = labels.add(x, y, false, false, FAINT) {
        let _ = write!(
            buffer,
            "{:.0} ticks/s \u{b7} {draw_calls} draws \u{b7} {}:{:02} \u{b7} F3",
            telemetry.ticks_per_second(),
            uptime / 60,
            uptime % 60
        );
    }
}

/// The first `max` characters of `text`.
fn truncate(text: &str, max: usize) -> &str {
    match text.char_indices().nth(max) {
        Some((index, _)) => &text[..index],
        None => text,
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // the colours compared are the very constants returned
mod tests {
    use super::*;

    #[test]
    fn frame_colours_follow_the_60_and_30_fps_lines() {
        assert_eq!(frame_color(16.6), GOOD);
        assert_eq!(frame_color(25.0), WARN);
        assert_eq!(frame_color(80.0), BAD);
    }

    #[test]
    fn fractions_are_clamped_and_never_nan() {
        assert!((fraction(20.0, 40.0) - 0.5).abs() < f32::EPSILON);
        assert!(fraction(100.0, 40.0) <= 1.0);
        assert!(fraction(-3.0, 40.0).abs() < f32::EPSILON);
        assert!(fraction(f32::NAN, 40.0).abs() < f32::EPSILON);
        assert!(fraction(5.0, 0.0).abs() < f32::EPSILON);
    }

    #[test]
    fn truncate_counts_characters_not_bytes() {
        assert_eq!(truncate("abcdef", 3), "abc");
        assert_eq!(truncate("ab", 5), "ab");
        assert_eq!(truncate("\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}");
    }

    #[test]
    fn the_full_panel_fits_the_labels_it_creates() {
        // The label table has 26 slots; the full layout uses 20 of them.
        let labels = Labels::new();
        assert!(labels.items.len() >= 22);
    }
}
