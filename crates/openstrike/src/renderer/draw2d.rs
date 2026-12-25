// Copyright (c) 2026 OpenStrike Project
// draw2d.rs is part of OpenStrike.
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

//! 2D shapes (`7a-2`): solid rectangle, border, line and bar in one batch.
//!
//! The primitives the HUD and the menus need (`sistemas/07` §2), on top of the
//! orthographic pixel projection of `7a-1`:
//!
//! ```text
//! begin(viewport) → ortho(0, w, h, 0) + program + fixed vertex buffer
//! rect/border/line/bar → triangles appended to the buffer (no GL call)
//! flush()         → one glBufferData + one glDrawArrays(GL_TRIANGLES)
//! end()           → flush + attributes, buffer and program released
//! ```
//!
//! Every shape is a quad made of two triangles with a per-vertex colour, so
//! panels, frames, bars and separators of one interface layer share **one**
//! draw call and one buffer upload per frame: the 150-call budget of
//! `AGENTS.md` §4 is nowhere near.
//!
//! The batch is a fixed `Box<[f32]>` allocated once by [`Draw2d::new`]; the
//! steady-state path ([`Draw2d::rect`] and friends) only writes floats into it
//! and never allocates, which `tests/gl_smoke.rs` proves with the counting
//! allocator. A batch that fills up is flushed early, so a very long frame
//! costs more draw calls but never memory.
//!
//! The geometry functions ([`rect_quad`], [`border_quads`], [`line_quad`],
//! [`bar_fill`]) are pure and unit-tested without a GL context; only
//! [`Draw2d`] touches the driver.
//!
//! One unit is one pixel at every drawable size, so an element lands on the
//! same pixels at 1280×720 and at 1024×768 (`7a-2` acceptance criterion 3);
//! the projection itself is independent of the internal 3D resolution.

// Whether an accessor is `const` is not part of the `7a-2` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]
// There is deliberately no `f32::mul_add` here: `04_REFERENCIA_C99.md` §6 rules
// FMA out unless the C reference used it, and one arithmetic path keeps the
// pixel mapping identical on every CPU. The lint stays allowed for the whole
// module (guards included) instead of on each expression.
#![allow(clippy::suboptimal_flops)]

use core::ffi::CStr;
use core::fmt;
use core::mem::size_of;

use crate::platform::gl;

/// Floats per vertex: `x`, `y` and the RGBA colour.
pub const VERTEX_FLOATS: usize = 6;

/// Size of one vertex in bytes, the stride of the interleaved array.
pub const VERTEX_BYTES: usize = VERTEX_FLOATS * size_of::<f32>();

/// Byte offset of the colour inside one vertex.
pub const COLOR_OFFSET: usize = 2 * size_of::<f32>();

/// Vertices of one quad (two triangles).
pub const QUAD_VERTICES: usize = 6;

/// Maximum vertices per batch: room for 682 quads, one 96 KiB buffer.
pub const MAX_BATCH_VERTICES: usize = 4_096;

/// Floats of the whole batch buffer.
pub const MAX_BATCH_FLOATS: usize = MAX_BATCH_VERTICES * VERTEX_FLOATS;

/// Quads that fit in one batch.
pub const MAX_BATCH_QUADS: usize = MAX_BATCH_VERTICES / QUAD_VERTICES;

/// Quads of a border: top, bottom, left and right.
pub const BORDER_QUADS: usize = 4;

/// The six corners of one quad as two triangles: `0-1-2` and `0-2-3`.
const QUAD_TRIANGLES: [usize; QUAD_VERTICES] = [0, 1, 2, 0, 2, 3];

// A batch always holds more than one border: checked at compile time.
const _: () = assert!(MAX_BATCH_QUADS > BORDER_QUADS);

/// Opaque white, for callers that need a plain colour.
pub const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

const ATTRIB_POSITION: &CStr = c"a_pos";
const ATTRIB_COLOR: &CStr = c"a_color";
const UNIFORM_PROJECTION: &CStr = c"u_proj";

/// GLSL 1.20 vertex shader of the shapes: pixel position in, clip space out.
///
/// `a_pos` is already in pixels; `u_proj` is the orthographic matrix of
/// [`ortho_2d`], so the shader itself holds no layout knowledge.
const SHAPE_VERTEX_SOURCE: &str = "\
#version 120
attribute vec2 a_pos;
attribute vec4 a_color;
uniform mat4 u_proj;
varying vec4 v_color;
void main() {
    gl_Position = u_proj * vec4(a_pos, 0.0, 1.0);
    v_color = a_color;
}
";

/// GLSL 1.20 fragment shader of the shapes: the interpolated vertex colour.
///
/// Alpha arrives untouched, so `SRC_ALPHA`/`ONE_MINUS_SRC_ALPHA` blending of
/// `gl::configure_text_state` gives translucent panels for free.
const SHAPE_FRAGMENT_SOURCE: &str = "\
#version 120
varying vec4 v_color;
void main() {
    gl_FragColor = v_color;
}
";

/// Column-major orthographic matrix in pixels, origin at the top left.
///
/// ```text
/// x_ndc =  2x/width  - 1
/// y_ndc = -2y/height + 1
/// ```
///
/// This repeats `renderer::text`'s matrix on purpose: the interface must not
/// depend on the text module, and `text.rs` is outside the file list of `7a-2`.
/// Because a unit is a pixel at every size, a rectangle of 320×96 px covers the
/// same pixels at 1280×720 and at 1024×768.
#[inline]
// A window edge is far below 2^24, so the conversion to f32 is exact.
#[allow(clippy::cast_precision_loss)]
fn ortho_2d(width: u32, height: u32) -> [f32; 16] {
    let width = width.max(1) as f32;
    let height = height.max(1) as f32;
    [
        2.0 / width,
        0.0,
        0.0,
        0.0,
        0.0,
        -2.0 / height,
        0.0,
        0.0,
        0.0,
        0.0,
        -1.0,
        0.0,
        -1.0,
        1.0,
        0.0,
        1.0,
    ]
}

/// Whether `value` is strictly positive; a `NaN` is not, by IEEE comparison.
///
/// Written as a helper so the guards below read as "is this a real size?"
/// instead of negated comparisons, which also keeps the `NaN` cases explicit.
#[inline]
fn is_positive(value: f32) -> bool {
    value > 0.0
}

/// One quad in pixels, counter-clockwise from the top-left corner:
/// `[top-left, top-right, bottom-right, bottom-left]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// The four corners, in the order the two triangles are emitted.
    pub corners: [[f32; 2]; 4],
}

impl Quad {
    /// A degenerate quad, used to fill a fixed array.
    pub const EMPTY: Self = Self {
        corners: [[0.0, 0.0]; 4],
    };

    /// Builds a quad from four corners.
    #[inline]
    #[must_use]
    pub const fn new(corners: [[f32; 2]; 4]) -> Self {
        Self { corners }
    }

    /// Area in square pixels, absolute; `0` for a line-like or empty shape.
    ///
    /// A degenerate quad is skipped instead of being drawn, which keeps the
    /// batch free of the zero-size rectangles a layout produces (a hidden
    /// panel, a bar at fraction 0).
    #[inline]
    #[must_use]
    pub fn area(&self) -> f32 {
        let mut twice = 0.0;
        for index in 0..4 {
            let current = self.corners[index];
            let next = self.corners[(index + 1) % 4];
            twice += current[0] * next[1] - next[0] * current[1];
        }
        (twice * 0.5).abs()
    }

    /// Whether this quad covers no pixel; a `NaN` corner counts as empty.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !is_positive(self.area())
    }
}

/// Rectangle quad; a negative width or height extends left or up.
#[inline]
#[must_use]
pub fn rect_quad(x: f32, y: f32, w: f32, h: f32) -> Quad {
    let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
    let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
    Quad::new([[x, y], [x + w, y], [x + w, y + h], [x, y + h]])
}

/// Up to four rectangle quads forming the border of a rectangle.
///
/// Returns the quads and how many of them are used. The thickness is clamped
/// to half of the smaller side, so a thick border of a thin bar becomes a
/// filled rectangle instead of an inside-out one; a side that would have no
/// height (or width) left is skipped.
#[must_use]
pub fn border_quads(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    thickness: f32,
) -> ([Quad; BORDER_QUADS], usize) {
    let mut quads = [Quad::EMPTY; BORDER_QUADS];
    let frame = rect_quad(x, y, w, h);
    let left = frame.corners[0][0];
    let top = frame.corners[0][1];
    let width = frame.corners[1][0] - left;
    let height = frame.corners[3][1] - top;
    if !is_positive(width) || !is_positive(height) || !is_positive(thickness) {
        return (quads, 0);
    }
    let thickness = thickness.min(width * 0.5).min(height * 0.5);
    let inner_height = height - 2.0 * thickness;
    let mut count = 0;
    quads[count] = rect_quad(left, top, width, thickness);
    count += 1;
    quads[count] = rect_quad(left, top + height - thickness, width, thickness);
    count += 1;
    if inner_height > 0.0 {
        quads[count] = rect_quad(left, top + thickness, thickness, inner_height);
        count += 1;
        quads[count] = rect_quad(
            left + width - thickness,
            top + thickness,
            thickness,
            inner_height,
        );
        count += 1;
    }
    (quads, count)
}

/// Quad of a segment from `(x1, y1)` to `(x2, y2)`, `thickness` pixels wide.
///
/// The segment is grown by half the thickness on both sides of its direction,
/// so a horizontal line is an axis-aligned rectangle and a diagonal one is the
/// rotated quad that matches it. A degenerate segment (zero length, zero or
/// `NaN` thickness) returns `None`.
#[inline]
#[must_use]
pub fn line_quad(x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32) -> Option<Quad> {
    if !is_positive(thickness) {
        return None;
    }
    let dx = x2 - x1;
    let dy = y2 - y1;
    let length = openstrike_core::math::sqrt(dx * dx + dy * dy);
    if !is_positive(length) {
        return None;
    }
    let half = thickness * 0.5;
    // Unit normal of the segment, scaled to half the thickness.
    let nx = -dy / length * half;
    let ny = dx / length * half;
    let quad = Quad::new([
        [x1 + nx, y1 + ny],
        [x2 + nx, y2 + ny],
        [x2 - nx, y2 - ny],
        [x1 - nx, y1 - ny],
    ]);
    if quad.is_empty() {
        return None;
    }
    Some(quad)
}

/// Quad of the filled part of a bar, from 0 to `fraction` of its width.
///
/// `fraction` is clamped to `0..=1`; a non-finite value fills nothing, and a
/// fraction of zero returns `None` so the background stays clean. The bar and
/// its background always start at the same `x`, so 0, 0.5 and 1 are the three
/// cases of the acceptance test.
#[inline]
#[must_use]
pub fn bar_fill(x: f32, y: f32, w: f32, h: f32, fraction: f32) -> Option<Quad> {
    let frame = rect_quad(x, y, w, h);
    let left = frame.corners[0][0];
    let top = frame.corners[0][1];
    let width = frame.corners[1][0] - left;
    let height = frame.corners[3][1] - top;
    if !is_positive(width) || !is_positive(height) {
        return None;
    }
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = width * fraction;
    if !is_positive(filled) {
        return None;
    }
    Some(rect_quad(left, top, filled, height))
}

/// Program, buffer and batch state of the 2D shapes.
pub struct Draw2d {
    program: u32,
    buffer: u32,
    position: i32,
    color: i32,
    projection: i32,
    /// The fixed batch buffer, allocated once in [`Draw2d::new`].
    vertices: Box<[f32]>,
    /// Floats in use by the current batch.
    count: usize,
    /// Quads appended to the current batch.
    quads: u32,
    /// Draw calls issued since [`Draw2d::begin`].
    flushes: u32,
    /// Whether [`Draw2d::begin`] ran and [`Draw2d::end`] did not.
    started: bool,
}

impl Draw2d {
    /// Compiles the shape program and allocates the fixed batch buffer.
    ///
    /// The buffer is created with `GL_DYNAMIC_DRAW` because its contents change
    /// every frame, unlike the static map and quad buffers of the renderer.
    pub fn new() -> Result<Self, gl::GlError> {
        let program = gl::program_from_sources(SHAPE_VERTEX_SOURCE, SHAPE_FRAGMENT_SOURCE)?;
        let position = gl::attribute_location(program, ATTRIB_POSITION);
        let color = gl::attribute_location(program, ATTRIB_COLOR);
        let projection = gl::uniform_location(program, UNIFORM_PROJECTION);
        let vertices = vec![0.0_f32; MAX_BATCH_FLOATS].into_boxed_slice();
        let buffer = match gl::create_dynamic_float_buffer(&vertices) {
            Ok(buffer) => buffer,
            Err(error) => {
                gl::delete_program(program);
                return Err(error);
            }
        };
        log::info!(
            "2d shapes: {MAX_BATCH_QUADS} quads per batch, {MAX_BATCH_VERTICES} vertices, one draw call"
        );
        Ok(Self {
            program,
            buffer,
            position,
            color,
            projection,
            vertices,
            count: 0,
            quads: 0,
            flushes: 0,
            started: false,
        })
    }

    /// Selects the projection and the program and empties the batch.
    ///
    /// The caller selects the GL state (`gl::configure_text_state`), exactly as
    /// with the text of `7a-1`, and restores it after [`Draw2d::end`].
    pub fn begin(&mut self, viewport: (u32, u32)) {
        let projection = ortho_2d(viewport.0, viewport.1);
        gl::use_program(self.program);
        gl::set_matrix(self.projection, &projection);
        gl::bind_array_buffer(self.buffer);
        gl::enable_interleaved_vertex_attribute(self.position, 2, VERTEX_BYTES, 0);
        gl::enable_interleaved_vertex_attribute(self.color, 4, VERTEX_BYTES, COLOR_OFFSET);
        self.count = 0;
        self.quads = 0;
        self.flushes = 0;
        self.started = true;
    }

    /// Flushes the last batch, releases the attributes and the program and
    /// returns the draw calls of this batch (0 when nothing was drawn).
    pub fn end(&mut self) -> u32 {
        self.flush();
        gl::disable_vertex_attribute(self.position);
        gl::disable_vertex_attribute(self.color);
        gl::bind_array_buffer(0);
        gl::use_program(0);
        self.started = false;
        self.flushes
    }

    /// Appends one free-form quad (the faces of the first-person weapon).
    pub fn quad(&mut self, quad: Quad, color: [f32; 4]) {
        self.push_quad(quad, color);
    }

    /// A solid rectangle; a negative width or height extends left or up.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.push_quad(rect_quad(x, y, w, h), color);
    }

    /// The four sides of a rectangle, `thickness` pixels wide.
    pub fn border(&mut self, x: f32, y: f32, w: f32, h: f32, thickness: f32, color: [f32; 4]) {
        let (quads, count) = border_quads(x, y, w, h, thickness);
        for quad in &quads[..count] {
            self.push_quad(*quad, color);
        }
    }

    /// A segment between two points, `thickness` pixels wide.
    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, color: [f32; 4]) {
        if let Some(quad) = line_quad(x1, y1, x2, y2, thickness) {
            self.push_quad(quad, color);
        }
    }

    /// A bar: its background and the filled part of `fraction` of its width.
    ///
    /// `fraction` is clamped to `0..=1`; at 0 only the background is drawn, at
    /// 1 the fill covers it exactly.
    // The five geometry numbers plus the two colours are the whole definition
    // of a bar; a builder type would only add surface for the HUD of `7b`.
    #[allow(clippy::too_many_arguments)]
    pub fn bar(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fraction: f32,
        background: [f32; 4],
        fill: [f32; 4],
    ) {
        self.rect(x, y, w, h, background);
        if let Some(quad) = bar_fill(x, y, w, h, fraction) {
            self.push_quad(quad, fill);
        }
    }

    /// Quads appended since [`Draw2d::begin`].
    #[must_use]
    pub fn quad_count(&self) -> u32 {
        self.quads
    }

    /// Draw calls issued since [`Draw2d::begin`].
    #[must_use]
    pub fn draw_calls(&self) -> u32 {
        self.flushes
    }

    /// Whether a batch is open ([`Draw2d::begin`] without [`Draw2d::end`]).
    #[must_use]
    pub fn is_started(&self) -> bool {
        self.started
    }

    /// Uploads and draws the batch; the next shape starts a new one.
    ///
    /// This is the only path that talks to the driver, and it uploads the
    /// buffer that [`Draw2d::new`] allocated: no allocation, no GL object and
    /// no driver-side growth happen here.
    pub fn flush(&mut self) {
        if self.count == 0 {
            return;
        }
        let used = self.count;
        self.count = 0;
        if let Err(error) = gl::upload_floats(self.buffer, &self.vertices[..used]) {
            log::warn!("2d batch upload failed: {error}");
            return;
        }
        let vertices = i32::try_from(used / VERTEX_FLOATS).unwrap_or(0);
        if vertices <= 0 {
            return;
        }
        gl::draw_arrays(0, vertices);
        self.flushes = self.flushes.saturating_add(1);
    }

    /// Appends one quad as two triangles, flushing first when it would not fit.
    fn push_quad(&mut self, quad: Quad, color: [f32; 4]) {
        if quad.is_empty() {
            return;
        }
        if self.count + QUAD_VERTICES * VERTEX_FLOATS > MAX_BATCH_FLOATS {
            self.flush();
        }
        // Two triangles: 0-1-2 and 0-2-3. The 2D state has culling off, so the
        // winding is free and the corners stay in reading order.
        let mut offset = self.count;
        for corner in QUAD_TRIANGLES {
            let point = quad.corners[corner];
            self.vertices[offset] = point[0];
            self.vertices[offset + 1] = point[1];
            self.vertices[offset + 2] = color[0];
            self.vertices[offset + 3] = color[1];
            self.vertices[offset + 4] = color[2];
            self.vertices[offset + 5] = color[3];
            offset += VERTEX_FLOATS;
        }
        self.count = offset;
        self.quads = self.quads.saturating_add(1);
    }
}

impl fmt::Debug for Draw2d {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Draw2d")
            .field("quads", &self.quads)
            .field("draw_calls", &self.flushes)
            .field("floats_in_use", &self.count)
            .field("capacity_quads", &MAX_BATCH_QUADS)
            .finish_non_exhaustive()
    }
}

impl Drop for Draw2d {
    fn drop(&mut self) {
        gl::delete_buffer(self.buffer);
        gl::use_program(0);
        gl::delete_program(self.program);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the coordinates below are exact
    #![allow(clippy::cast_precision_loss)] // window sizes are far below 2^24

    use super::*;

    /// Projects a pixel through an orthographic matrix into clip space.
    fn project(matrix: &[f32; 16], x: f32, y: f32) -> (f32, f32) {
        (
            matrix[0] * x + matrix[4] * y + matrix[12],
            matrix[1] * x + matrix[5] * y + matrix[13],
        )
    }

    /// Clip space back to pixels from the top left, for the round-trip test.
    fn pixels(matrix: &[f32; 16], width: u32, height: u32, x: f32, y: f32) -> (f32, f32) {
        let (ndc_x, ndc_y) = project(matrix, x, y);
        (
            (ndc_x + 1.0) * width as f32 * 0.5,
            (1.0 - ndc_y) * height as f32 * 0.5,
        )
    }

    #[test]
    fn the_pixel_projection_is_the_same_at_both_resolutions() {
        let points = [
            (0.0_f32, 0.0_f32),
            (32.0, 32.0),
            (320.0, 96.0),
            (1000.0, 700.0),
        ];
        for (width, height) in [(1280_u32, 720_u32), (1024, 768)] {
            let matrix = ortho_2d(width, height);
            for (x, y) in points {
                let (back_x, back_y) = pixels(&matrix, width, height, x, y);
                assert!(
                    (back_x - x).abs() < 1e-3 && (back_y - y).abs() < 1e-3,
                    "{width}x{height}: ({x}, {y}) came back as ({back_x}, {back_y})"
                );
            }
        }
    }

    #[test]
    fn a_rectangle_covers_the_same_pixels_at_both_resolutions() {
        let quad = rect_quad(32.0, 32.0, 320.0, 96.0);
        let mut spans = [[0.0_f32; 4]; 2];
        for (index, (width, height)) in [(1280_u32, 720_u32), (1024, 768)].into_iter().enumerate() {
            let matrix = ortho_2d(width, height);
            let (left, top) = pixels(
                &matrix,
                width,
                height,
                quad.corners[0][0],
                quad.corners[0][1],
            );
            let (right, bottom) = pixels(
                &matrix,
                width,
                height,
                quad.corners[2][0],
                quad.corners[2][1],
            );
            spans[index] = [left, top, right, bottom];
        }
        for channel in 0..4 {
            assert!(
                (spans[0][channel] - spans[1][channel]).abs() < 1e-3,
                "the rectangle moved between 1280x720 and 1024x768: {spans:?}"
            );
        }
        assert!((spans[0][2] - spans[0][0] - 320.0).abs() < 1e-3);
        assert!((spans[0][3] - spans[0][1] - 96.0).abs() < 1e-3);
    }

    #[test]
    fn a_negative_rectangle_extends_left_and_up() {
        let quad = rect_quad(100.0, 100.0, -40.0, -20.0);
        assert_eq!(quad.corners[0], [60.0, 80.0]);
        assert_eq!(quad.corners[2], [100.0, 100.0]);
        assert!((quad.area() - 800.0).abs() < 1e-3);
    }

    #[test]
    fn a_zero_sized_rectangle_is_empty() {
        assert!(rect_quad(0.0, 0.0, 0.0, 10.0).is_empty());
        assert!(rect_quad(0.0, 0.0, 10.0, 0.0).is_empty());
        assert!(rect_quad(f32::NAN, 0.0, 10.0, 10.0).is_empty());
        assert!(!rect_quad(0.0, 0.0, 1.0, 1.0).is_empty());
    }

    #[test]
    fn a_border_is_four_sides_inside_the_frame() {
        let (quads, count) = border_quads(10.0, 20.0, 200.0, 100.0, 4.0);
        assert_eq!(count, BORDER_QUADS);
        // Top and bottom are full width, left and right fill the gap.
        assert_eq!(quads[0].corners[0], [10.0, 20.0]);
        assert_eq!(quads[0].corners[2], [210.0, 24.0]);
        assert_eq!(quads[1].corners[0], [10.0, 116.0]);
        assert_eq!(quads[1].corners[2], [210.0, 120.0]);
        assert_eq!(quads[2].corners[0], [10.0, 24.0]);
        assert_eq!(quads[2].corners[2], [14.0, 116.0]);
        assert_eq!(quads[3].corners[0], [206.0, 24.0]);
        assert_eq!(quads[3].corners[2], [210.0, 116.0]);
    }

    #[test]
    fn a_thick_border_becomes_a_filled_rectangle() {
        // Half of the smaller side: 20 px of a 40 px tall bar.
        let (quads, count) = border_quads(0.0, 0.0, 100.0, 40.0, 50.0);
        assert_eq!(count, 2, "no inner gap is left for the side quads");
        assert_eq!(quads[0].corners[2], [100.0, 20.0]);
        assert_eq!(quads[1].corners[0], [0.0, 20.0]);
        // A zero or negative thickness draws nothing.
        assert_eq!(border_quads(0.0, 0.0, 10.0, 10.0, 0.0).1, 0);
        assert_eq!(border_quads(0.0, 0.0, 10.0, 10.0, -2.0).1, 0);
        assert_eq!(border_quads(0.0, 0.0, 0.0, 10.0, 2.0).1, 0);
    }

    #[test]
    fn a_horizontal_line_is_a_rectangle_around_it() {
        let quad = line_quad(10.0, 50.0, 110.0, 50.0, 4.0).expect("a line");
        assert!((quad.area() - 400.0).abs() < 1e-3);
        let top = quad
            .corners
            .iter()
            .map(|corner| corner[1])
            .fold(f32::INFINITY, f32::min);
        let bottom = quad
            .corners
            .iter()
            .map(|corner| corner[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((top - 48.0).abs() < 1e-4);
        assert!((bottom - 52.0).abs() < 1e-4);
        let left = quad
            .corners
            .iter()
            .map(|corner| corner[0])
            .fold(f32::INFINITY, f32::min);
        let right = quad
            .corners
            .iter()
            .map(|corner| corner[0])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((left - 10.0).abs() < 1e-4);
        assert!((right - 110.0).abs() < 1e-4);
    }

    #[test]
    fn a_diagonal_line_keeps_its_thickness() {
        let quad = line_quad(0.0, 0.0, 30.0, 40.0, 2.0).expect("a line");
        // 50 px long, 2 px wide.
        assert!((quad.area() - 100.0).abs() < 1e-3);
        // Both ends are one pixel away from the axis, on opposite sides.
        let corners = quad.corners;
        let normal = [(corners[0][0] - 0.0).abs(), (corners[0][1] - 0.0).abs()];
        assert!((normal[0] * normal[0] + normal[1] * normal[1] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_degenerate_line_draws_nothing() {
        assert!(line_quad(10.0, 10.0, 10.0, 10.0, 2.0).is_none());
        assert!(line_quad(0.0, 0.0, 10.0, 0.0, 0.0).is_none());
        assert!(line_quad(0.0, 0.0, 10.0, 0.0, -1.0).is_none());
        assert!(line_quad(0.0, 0.0, 10.0, 0.0, f32::NAN).is_none());
    }

    #[test]
    fn the_bar_respects_the_fractions_zero_half_and_one() {
        assert!(
            bar_fill(10.0, 10.0, 200.0, 20.0, 0.0).is_none(),
            "fraction 0 leaves the background alone"
        );
        let half = bar_fill(10.0, 10.0, 200.0, 20.0, 0.5).expect("half full");
        assert_eq!(half.corners[0], [10.0, 10.0]);
        assert_eq!(half.corners[2], [110.0, 30.0]);
        assert!((half.area() - 2_000.0).abs() < 1e-3);
        let full = bar_fill(10.0, 10.0, 200.0, 20.0, 1.0).expect("full");
        assert_eq!(full.corners[2], [210.0, 30.0]);
        assert!((full.area() - 4_000.0).abs() < 1e-3);
    }

    #[test]
    fn the_bar_clamps_out_of_range_and_non_finite_fractions() {
        let over = bar_fill(0.0, 0.0, 100.0, 10.0, 4.0).expect("clamped to 1");
        assert_eq!(over.corners[2], [100.0, 10.0]);
        let negative = bar_fill(0.0, 0.0, 100.0, 10.0, -3.0);
        assert!(negative.is_none(), "a negative fraction fills nothing");
        assert!(bar_fill(0.0, 0.0, 100.0, 10.0, f32::NAN).is_none());
        assert!(bar_fill(0.0, 0.0, 100.0, 10.0, f32::INFINITY).is_none());
        assert!(bar_fill(0.0, 0.0, 0.0, 10.0, 0.5).is_none());
    }

    #[test]
    fn the_batch_holds_a_whole_border_without_flushing() {
        assert_eq!(MAX_BATCH_FLOATS, MAX_BATCH_VERTICES * VERTEX_FLOATS);
        assert_eq!(MAX_BATCH_QUADS, MAX_BATCH_VERTICES / QUAD_VERTICES);
        assert_eq!(VERTEX_BYTES, 24, "two positions and four colours");
        assert_eq!(COLOR_OFFSET, 8, "the colour follows the two positions");
        assert_eq!(MAX_BATCH_QUADS, 682, "the batch holds 682 quads");
    }
}
