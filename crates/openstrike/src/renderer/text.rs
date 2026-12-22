// Copyright (c) 2026 OpenStrike Project
// text.rs is part of OpenStrike.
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

//! TTF text (`7a-1`): one font, one cached texture per line, one 2D quad.
//!
//! The pipeline of `sistemas/07_HUD_MENUS_AJUSTES.md` §2:
//!
//! ```text
//! ttf::init (once) → Font → render("…").blended → Surface (RGBA32)
//!                  → copy the rows into the fixed scratch buffer
//!                  → GL texture (NEAREST, CLAMP_TO_EDGE, no mipmaps)
//! begin(viewport)  → ortho(0, w, h, 0) + unit-quad VBO + program
//! draw(text, x, y) → cache hit → uniforms + one GL_TRIANGLE_STRIP of 4 vertices
//! end()            → 3D state restored by hand (no `glPushAttrib` in GL 2.1 here)
//! ```
//!
//! Nothing on the steady-state path allocates: a string that is already cached
//! only sets four floats and binds a texture, which is what `7b` needs for a
//! HUD that redraws the same labels every frame. A *new* string renders a
//! surface and uploads one texture, so strings that change (a timer) cost one
//! upload per change, not per frame. The cache is a fixed array of
//! [`MAX_CACHED_TEXTS`] entries and evicts the least recently used line, so the
//! texture count of this module never exceeds that number — the 512×512 VRAM
//! rule of `AGENTS.md` §4 is enforced by [`MAX_TEXT_TEXTURE_SIZE`] before any
//! upload.
//!
//! A missing font is not an error (`D-39` spirit): [`Text::new`] logs one
//! warning and every later call is a no-op, so the game still runs.
//!
//! The `SDL2_ttf` context is a process-wide resource: `Font` borrows it for its
//! whole life (`sdl2::ttf::Font<'ttf, 'rwops>`), so it lives in a [`OnceLock`]
//! that outlives every `Text`. That keeps the font, its textures, the program
//! and the quad buffer in ordinary owned fields — no self-referential struct and
//! no `unsafe` outside `platform/gl.rs` (`04_REFERENCIA_C99.md` §3).

// Whether an accessor is `const` is not part of the `7a-1` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::ffi::CStr;
use core::fmt;
use core::mem::size_of;
use std::sync::OnceLock;

use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::ttf::{self, Font, Sdl2TtfContext};

use crate::platform::gl;

/// Font of the interface, `sistemas/07` §1 (`Rajdhani`, OFL 1.1).
pub const FONT_PATH: &str = "assets/fonts/Rajdhani-Regular.ttf";

/// Bold face of the same family, for the large HUD figures.
pub const FONT_BOLD_PATH: &str = "assets/fonts/Rajdhani-Bold.ttf";

/// Point size the interface text is rendered at.
pub const FONT_POINT_SIZE: u16 = 20;

/// Point size of the large HUD numbers (health, armour, magazine).
///
/// A second [`Text`] instance renders at this size with the bold face
/// ([`FONT_BOLD_PATH`]): a TTF font is opened at one size, so the big numbers of
/// the HUD cannot be a scaled copy of the 20 pt ones without going blurry.
pub const FONT_LARGE_POINT_SIZE: u16 = 38;

/// Maximum number of cached lines; each one holds exactly one GL texture.
pub const FONT_TITLE_POINT_SIZE: u16 = 72;

/// Most lines kept by one face.
pub const MAX_CACHED_TEXTS: usize = 32;

/// Longest string that is cached, in bytes (a HUD label, a menu entry).
pub const MAX_CACHED_TEXT_LEN: usize = 48;

/// Largest text texture edge the 310M rule of `AGENTS.md` §4 allows.
pub const MAX_TEXT_TEXTURE_SIZE: u32 = 512;

/// Largest height of one line; a taller surface is refused, never uploaded.
pub const MAX_TEXT_HEIGHT: u32 = 128;

/// Opaque white, the colour that reproduces the glyphs as rendered.
pub const TEXT_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// The glyph quad does not repeat: a texel outside `0..1` would bleed.
const TEXTURE_WRAP_NOTE: &str = "clamped";

const ATTRIB_UNIT: &CStr = c"a_unit";
const UNIFORM_PROJECTION: &CStr = c"u_proj";
const UNIFORM_RECT: &CStr = c"u_rect";
const UNIFORM_COLOR: &CStr = c"u_color";
const UNIFORM_TEXTURE: &CStr = c"u_text";

/// GLSL 1.20 vertex shader of the text quad.
///
/// `a_unit` is `(0..1, 0..1)` with `y` pointing down the screen; `u_rect` is
/// the pixel rectangle of the line in the same orientation, so multiplying by
/// the orthographic matrix of [`ortho_2d`] lands in clip space directly.
const TEXT_VERTEX_SOURCE: &str = "\
#version 120
attribute vec2 a_unit;
uniform mat4 u_proj;
uniform vec4 u_rect;
varying vec2 v_uv;
void main() {
    vec2 pixel = u_rect.xy + a_unit * u_rect.zw;
    gl_Position = u_proj * vec4(pixel, 0.0, 1.0);
    v_uv = a_unit;
}
";

/// GLSL 1.20 fragment shader: the blended glyphs tinted by `u_color`.
///
/// `blended` renders white glyphs with per-pixel alpha, so the tint is a plain
/// multiply and the antialiased edges survive.
const TEXT_FRAGMENT_SOURCE: &str = "\
#version 120
uniform sampler2D u_text;
uniform vec4 u_color;
varying vec2 v_uv;
void main() {
    vec4 texel = texture2D(u_text, v_uv);
    gl_FragColor = vec4(texel.rgb * u_color.rgb, texel.a * u_color.a);
}
";

/// Unit quad drawn as one `GL_TRIANGLE_STRIP`: `(0,0) (1,0) (0,1) (1,1)`.
const UNIT_QUAD: [f32; 8] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0];

/// The process-wide `SDL2_ttf` context; see the module documentation.
static TTF_CONTEXT: OnceLock<Sdl2TtfContext> = OnceLock::new();

/// Initialises `SDL2_ttf` once and hands out the context for a `'static` borrow.
///
/// Returns `None` when the library cannot start (no DLL, no display): the
/// caller warns once and disables text instead of aborting the game.
fn context() -> Option<&'static Sdl2TtfContext> {
    if let Some(context) = TTF_CONTEXT.get() {
        return Some(context);
    }
    match ttf::init() {
        Ok(context) => {
            let _ = TTF_CONTEXT.set(context);
            TTF_CONTEXT.get()
        }
        Err(message) => {
            log::warn!("SDL2_ttf is not available: {message}");
            None
        }
    }
}

/// Column-major orthographic matrix of the 2D interface.
///
/// Pixels in, clip space out, with the origin at the **top left** corner and
/// `y` growing downwards (`sistemas/07` §1), which is how a HUD is laid out:
///
/// ```text
/// x_ndc =  2x/width  - 1
/// y_ndc = -2y/height + 1
/// ```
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

/// One cached line: its key, its texture and its pixel size.
#[derive(Clone, Copy)]
struct CachedText {
    /// Characters of the key, in bytes; `0` marks a free slot.
    key_len: u8,
    /// The string itself, copied so the cache owns no borrowed data.
    key: [u8; MAX_CACHED_TEXT_LEN],
    /// Width of the rendered line in pixels.
    width: u32,
    /// Height of the rendered line in pixels.
    height: u32,
    /// GL texture of the line; `0` marks a free slot.
    texture: u32,
    /// Last use stamp, for the least-recently-used eviction.
    used: u32,
}

impl CachedText {
    /// A free slot.
    const EMPTY: Self = Self {
        key_len: 0,
        key: [0; MAX_CACHED_TEXT_LEN],
        width: 0,
        height: 0,
        texture: 0,
        used: 0,
    };

    /// Whether the key of this slot is `text`.
    #[inline]
    fn matches(&self, text: &str) -> bool {
        usize::from(self.key_len) == text.len() && self.key[..text.len()] == *text.as_bytes()
    }
}

/// Counters of the cache, for the acceptance criteria and the HUD (`7b`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextStats {
    /// Draws served by a cached texture.
    pub hits: u32,
    /// Lines rendered into a new texture.
    pub misses: u32,
    /// Slots currently holding a texture.
    pub cached: usize,
    /// Draws refused before any work (too long, too large, non-finite).
    pub rejected: u32,
}

/// Program uniform and attribute locations of the text shader.
#[derive(Clone, Copy, Debug, Default)]
struct TextLocations {
    unit: i32,
    projection: i32,
    rect: i32,
    color: i32,
    texture: i32,
}

/// The TTF font, its 2D program and the fixed cache of line textures.
pub struct Text {
    /// `None` when the font or the library is missing: every call is a no-op.
    font: Option<Font<'static, 'static>>,
    program: u32,
    buffer: u32,
    locations: TextLocations,
    cache: [CachedText; MAX_CACHED_TEXTS],
    /// Reused RGBA staging buffer of [`MAX_TEXT_TEXTURE_SIZE`]×[`MAX_TEXT_HEIGHT`].
    scratch: Vec<u8>,
    stamp: u32,
    hits: u32,
    misses: u32,
    rejected: u32,
    /// Anti-spam guard: a broken font is reported once, not once per draw.
    warned_render: bool,
}

impl Text {
    /// Loads `font_path` at `point_size`, compiles the 2D program and creates
    /// the unit-quad buffer.
    ///
    /// A missing font, a missing `SDL2_ttf` or a font that cannot be read is a
    /// **warning**, not an error: the instance stays disabled and the game
    /// keeps running (`AGENTS.md` §4, audio contract of `D-39`). Only a GL
    /// failure is returned, because the rest of the renderer needs GL anyway.
    pub fn new(font_path: &str, point_size: u16) -> Result<Self, gl::GlError> {
        let font = context().and_then(|context| match context.load_font(font_path, point_size) {
            Ok(font) => Some(font),
            Err(message) => {
                log::warn!("font '{font_path}' is not available: {message}");
                None
            }
        });
        let program = gl::program_from_sources(TEXT_VERTEX_SOURCE, TEXT_FRAGMENT_SOURCE)?;
        let locations = TextLocations {
            unit: gl::attribute_location(program, ATTRIB_UNIT),
            projection: gl::uniform_location(program, UNIFORM_PROJECTION),
            rect: gl::uniform_location(program, UNIFORM_RECT),
            color: gl::uniform_location(program, UNIFORM_COLOR),
            texture: gl::uniform_location(program, UNIFORM_TEXTURE),
        };
        let buffer = gl::create_float_buffer(&UNIT_QUAD)?;
        if font.is_some() {
            log::info!(
                "text: '{font_path}' at {point_size} pt, {MAX_CACHED_TEXTS} cached lines, \
                 {MAX_TEXT_TEXTURE_SIZE}x{MAX_TEXT_HEIGHT} max texture ({TEXTURE_WRAP_NOTE})"
            );
        }
        Ok(Self {
            font,
            program,
            buffer,
            locations,
            cache: [CachedText::EMPTY; MAX_CACHED_TEXTS],
            scratch: vec![0; staging_bytes()],
            stamp: 0,
            hits: 0,
            misses: 0,
            rejected: 0,
            warned_render: false,
        })
    }

    /// Whether the font loaded; when false every method is a no-op.
    #[must_use]
    pub fn available(&self) -> bool {
        self.font.is_some() && self.program != 0
    }

    /// Selects the 2D state for one batch of lines and binds the quad.
    ///
    /// The caller toggles the GL state (`gl::configure_text_state`) so the
    /// world state of the frame is restored by hand afterwards (`7b`).
    pub fn begin(&mut self, viewport: (u32, u32)) {
        if !self.available() {
            return;
        }
        let projection = ortho_2d(viewport.0, viewport.1);
        gl::use_program(self.program);
        gl::set_matrix(self.locations.projection, &projection);
        gl::set_int(self.locations.texture, 0);
        gl::bind_array_buffer(self.buffer);
        // The quad is two f32 per vertex, tightly packed: stride 8, offset 0.
        gl::enable_float_vertex_attribute(self.locations.unit, 2, 2 * size_of::<f32>());
    }

    /// Releases the quad attribute and the program of [`Self::begin`].
    pub fn end(&self) {
        if !self.available() {
            return;
        }
        gl::disable_vertex_attribute(self.locations.unit);
        gl::bind_array_buffer(0);
        gl::use_program(0);
    }

    /// Draws one line with its top-left corner at `(x, y)`, in pixels.
    ///
    /// A cache hit is the steady-state path: no allocation, no surface and no
    /// upload, just four uniforms, one texture bind and four vertices. Returns
    /// whether a quad was issued.
    // To draw one line per call and colour is enough; a batch API only pays off
    // once `7b` lays out the whole HUD.
    #[allow(clippy::too_many_arguments)]
    // Pixel and texel coordinates are far below 2^24, so the f32 casts are exact.
    #[allow(clippy::cast_precision_loss)]
    pub fn draw(&mut self, text: &str, x: i32, y: i32, color: [f32; 4]) -> bool {
        if !self.available() || text.is_empty() {
            return false;
        }
        let Some((width, height, texture)) = self.texture_for(text) else {
            return false;
        };
        gl::set_float4(
            self.locations.rect,
            [x as f32, y as f32, width as f32, height as f32],
        );
        gl::set_float4(self.locations.color, color);
        gl::bind_texture(0, texture);
        gl::draw_triangle_strip(0, 4);
        true
    }

    /// Pixel size of one line, for HUD alignment.
    ///
    /// A cached line answers from the slot; a new one is measured by the font
    /// without rendering it, so measuring never fills the cache.
    #[must_use]
    pub fn measure(&self, text: &str) -> (u32, u32) {
        let Some(font) = self.font.as_ref() else {
            return (0, 0);
        };
        if let Some(index) = self.find(text) {
            let entry = &self.cache[index];
            return (entry.width, entry.height);
        }
        font.size_of(text).unwrap_or((0, 0))
    }

    /// Cache counters of this instance.
    #[must_use]
    pub fn stats(&self) -> TextStats {
        TextStats {
            hits: self.hits,
            misses: self.misses,
            cached: self.cache.iter().filter(|entry| entry.texture != 0).count(),
            rejected: self.rejected,
        }
    }

    /// Deletes every cached texture and empties the cache.
    ///
    /// Used by the leak check of `gl-smoke` and by a resolution or font change.
    pub fn clear_cache(&mut self) {
        for entry in &mut self.cache {
            gl::delete_texture(entry.texture);
            *entry = CachedText::EMPTY;
        }
    }

    /// Index of the slot holding `text`, if any.
    fn find(&self, text: &str) -> Option<usize> {
        self.cache
            .iter()
            .position(|entry| entry.texture != 0 && entry.matches(text))
    }

    /// Marks a slot as the most recently used one.
    fn touch(&mut self, index: usize) {
        self.stamp = self.stamp.wrapping_add(1);
        self.cache[index].used = self.stamp;
    }

    /// A free slot, or the least recently used one.
    fn slot(&self) -> usize {
        if let Some(index) = self.cache.iter().position(|entry| entry.texture == 0) {
            return index;
        }
        let mut oldest = 0;
        for (index, entry) in self.cache.iter().enumerate() {
            if entry.used < self.cache[oldest].used {
                oldest = index;
            }
        }
        oldest
    }

    /// Texture, width and height of `text`: a cache hit or a fresh upload.
    fn texture_for(&mut self, text: &str) -> Option<(u32, u32, u32)> {
        if let Some(index) = self.find(text) {
            self.hits = self.hits.saturating_add(1);
            self.touch(index);
            let entry = &self.cache[index];
            return Some((entry.width, entry.height, entry.texture));
        }
        // A line that does not fit the fixed key would be evicted by the next
        // different long line forever; it is refused instead of thrashing.
        if text.len() > MAX_CACHED_TEXT_LEN {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        }
        self.misses = self.misses.saturating_add(1);
        let (width, height, texture) = self.upload(text)?;
        let index = self.slot();
        let entry = &mut self.cache[index];
        gl::delete_texture(entry.texture);
        entry.key_len = u8::try_from(text.len()).unwrap_or(0);
        entry.key[..text.len()].copy_from_slice(text.as_bytes());
        entry.width = width;
        entry.height = height;
        entry.texture = texture;
        self.touch(index);
        Some((width, height, texture))
    }

    /// Renders `text` with the font and uploads the result as one texture.
    ///
    /// This is the only allocating path of the module, and it runs once per
    /// change of a string, never per frame.
    fn upload(&mut self, text: &str) -> Option<(u32, u32, u32)> {
        let font = self.font.as_ref()?;
        let surface = match font.render(text).blended(Color::WHITE) {
            Ok(surface) => surface,
            Err(error) => {
                self.reject_render(&error);
                return None;
            }
        };
        // `RGBA32` is the byte-order-correct alias: on little-endian it is
        // `ABGR8888`, whose memory order (R, G, B, A) is what GL_RGBA expects.
        let Ok(converted) = surface.convert_format(PixelFormatEnum::RGBA32) else {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        };
        let (width, height) = converted.size();
        let row_bytes = usize::try_from(width).ok()?.checked_mul(4)?;
        let needed = row_bytes.checked_mul(usize::try_from(height).ok()?)?;
        if width == 0 || height == 0 || needed == 0 || needed > self.scratch.len() {
            // Wider than 512 px or taller than 128 px: the 310M texture rule of
            // `AGENTS.md` §4 wins over showing the line.
            self.rejected = self.rejected.saturating_add(1);
            return None;
        }
        if width > MAX_TEXT_TEXTURE_SIZE || height > MAX_TEXT_HEIGHT {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        }
        let pitch = usize::try_from(converted.pitch()).ok()?;
        if pitch < row_bytes {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        }
        // `without_lock` returns `None` for a surface SDL wants locked; a text
        // surface is a plain RGBA buffer, so this never allocates and never
        // panics (unlike the locking helpers of the crate).
        let Some(bytes) = converted.without_lock() else {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        };
        if bytes.len() < pitch * usize::try_from(height).ok()? {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        }
        for row in 0..usize::try_from(height).ok()? {
            let source = row * pitch;
            let destination = row * row_bytes;
            self.scratch[destination..destination + row_bytes]
                .copy_from_slice(&bytes[source..source + row_bytes]);
        }
        let texture = match gl::create_text_texture(width, height, &self.scratch[..needed]) {
            Ok(texture) => texture,
            Err(error) => {
                log::warn!("text '{text}' could not be uploaded: {error}");
                self.rejected = self.rejected.saturating_add(1);
                return None;
            }
        };
        Some((width, height, texture))
    }

    /// Counts a refused render and reports the first one only.
    fn reject_render(&mut self, error: &ttf::FontError) {
        self.rejected = self.rejected.saturating_add(1);
        if !self.warned_render {
            self.warned_render = true;
            log::warn!("text rendering failed: {error}");
        }
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stats = self.stats();
        f.debug_struct("Text")
            .field("available", &self.available())
            .field("hits", &stats.hits)
            .field("misses", &stats.misses)
            .field("cached", &stats.cached)
            .field("rejected", &stats.rejected)
            .finish_non_exhaustive()
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        self.clear_cache();
        gl::delete_buffer(self.buffer);
        gl::use_program(0);
        gl::delete_program(self.program);
    }
}

/// Size of the staging buffer: one maximal text texture.
///
/// It is allocated once, with the font, and reused by every upload, so an
/// upload in the loop never grows it.
fn staging_bytes() -> usize {
    let width = usize::try_from(MAX_TEXT_TEXTURE_SIZE).unwrap_or(0);
    let height = usize::try_from(MAX_TEXT_HEIGHT).unwrap_or(0);
    width * height * 4
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the orthographic coefficients are exact

    use super::*;

    #[test]
    fn the_ortho_matrix_maps_the_pixel_corners_to_clip_space() {
        let matrix = ortho_2d(1280, 720);
        // Column-major: x' = 2/1280 * x - 1, y' = -2/720 * y + 1.
        assert_eq!(matrix[0], 2.0 / 1280.0);
        assert_eq!(matrix[5], -2.0 / 720.0);
        assert_eq!(matrix[12], -1.0);
        assert_eq!(matrix[13], 1.0);
        assert_eq!(matrix[15], 1.0);
        // The pixel at the origin lands on the top-left corner of the screen.
        let origin_x = matrix[12];
        let origin_y = matrix[13];
        assert_eq!(origin_x, -1.0);
        assert_eq!(origin_y, 1.0);
        // The bottom-right pixel lands on the opposite corner.
        let right = matrix[0] * 1280.0;
        let bottom = matrix[5] * 720.0;
        assert_eq!(right + matrix[12], 1.0);
        assert_eq!(bottom + matrix[13], -1.0);
    }

    #[test]
    fn a_zero_sized_viewport_still_yields_a_finite_matrix() {
        let matrix = ortho_2d(0, 0);
        assert!(matrix.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn the_staging_buffer_fits_one_maximal_line() {
        assert_eq!(
            staging_bytes(),
            (MAX_TEXT_TEXTURE_SIZE as usize) * (MAX_TEXT_HEIGHT as usize) * 4
        );
    }

    #[test]
    fn the_unit_quad_is_one_triangle_strip() {
        assert_eq!(UNIT_QUAD.len(), 4 * 2, "four vertices, two floats each");
        assert!(UNIT_QUAD.iter().all(|value| (0.0..=1.0).contains(value)));
    }
}
