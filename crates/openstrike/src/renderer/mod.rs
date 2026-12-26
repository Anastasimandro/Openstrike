// Copyright (c) 2026 OpenStrike Project
// mod.rs is part of OpenStrike.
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

//! The map renderer (`M-7`): GLSL 1.20 program, static VBO, material batches.
//!
//! This is the Rust port of `legacy-c/src/renderer/renderer.c`. The pipeline
//! is the one of `sistemas/01` §3:
//!
//! ```text
//! map::load → Renderer::load_map  → Textures::load_for_map (PNG upload)
//!                                 → batch::build (VBO order, one batch per material)
//!                                 → one static VBO upload
//! draw_frame → clear → uniforms → attributes → one glDrawArrays per batch
//! ```
//!
//! Nothing here allocates inside [`Renderer::draw_frame`]: the batches live in
//! a fixed array and the per-frame path only calls the `gl` wrappers.
//!
//! The interface layer sits on top of the world frame: `7a-1` draws text and
//! `7a-2` draws the panels, frames, bars and separators behind it through
//! [`Renderer::begin_2d`] and [`Renderer::end_2d`]. Both restore the 3D state by
//! hand, so the next `draw_frame` is unaffected.

// Whether an accessor is `const` is not part of the `M-7` contract and the
// answer differs between nightlies, as in `openstrike-core/src/map/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

pub mod batch;
pub mod buy_menu;
pub mod debug_panel;
pub mod draw2d;
pub mod effects;
pub mod hud;
pub mod md2;
pub mod radar;
pub mod remote;
pub mod text;
pub mod textures;
pub mod viewmodel;

use core::ffi::CStr;
use core::fmt;
use std::mem::offset_of;

use openstrike_core::map::{Map, MapVertex};
use openstrike_core::math::{cos_deg, sin_deg, Mat4, Vec3};
use openstrike_core::settings::DEFAULT_FOV as DEFAULT_WORLD_FOV;

use crate::platform::gl;
use batch::{Batch, BatchSet};
use draw2d::Draw2d;
use text::Text;
use textures::Textures;

/// Maximum number of simultaneous materials, re-exported for the renderer.
pub const MAX_MATERIALS: usize = textures::MAX_MATERIALS;

/// Field of view of the world until the player picks another: degrees across a
/// 4:3 screen. Wider screens keep the height and see more to the sides.
pub const DEFAULT_FOV: f32 = DEFAULT_WORLD_FOV as f32;

/// Near plane of the fixed projection.
pub const NEAR_Z: f32 = 4.0;

/// Far plane of the fixed projection.
pub const FAR_Z: f32 = 4096.0;

/// Background colour of the frame.
pub const CLEAR_COLOR: [f32; 4] = [0.10, 0.10, 0.14, 1.0];

/// Folder of the GLSL 1.20 shader sources.
pub const SHADER_DIR: &str = "assets/shaders/";

/// Draw-call budget of the game (project rule): never more than 150 per frame.
pub const DRAW_CALL_BUDGET: u32 = 150;

/// Draw calls the test room must stay under (`M-7` acceptance criterion).
pub const TEST_ROOM_DRAW_CALL_BUDGET: u32 = 10;

const ATTRIB_POSITION: &CStr = c"a_position";
const ATTRIB_TEXCOORD: &CStr = c"a_texcoord";
const ATTRIB_LIGHTCOLOR: &CStr = c"a_lightcolor";
const UNIFORM_VIEW: &CStr = c"u_view";
const UNIFORM_PROJECTION: &CStr = c"u_proj";
const UNIFORM_DIFFUSE: &CStr = c"u_diffuse";

/// A first-person camera: eye position plus yaw and pitch in degrees.
///
/// The conventions are the ones of `openstrike_core::math::Mat4::fps_view`
/// (yaw 0 / pitch 0 looks at `-Z`, positive yaw turns right, positive pitch
/// looks up). `M-9` feeds it from the player state and the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera {
    /// Eye position in world units.
    pub pos: Vec3,
    /// Yaw in degrees.
    pub yaw_deg: f32,
    /// Pitch in degrees.
    pub pitch_deg: f32,
    /// Field of view, in degrees across a 4:3 screen.
    pub fov_deg: f32,
}

impl Camera {
    /// The same camera with another field of view.
    #[inline]
    #[must_use]
    pub const fn with_fov(mut self, fov_deg: f32) -> Self {
        self.fov_deg = fov_deg;
        self
    }

    /// Builds a camera from a position and two angles in degrees.
    #[inline]
    #[must_use]
    pub const fn new(pos: Vec3, yaw_deg: f32, pitch_deg: f32) -> Self {
        Self {
            pos,
            yaw_deg,
            pitch_deg,
            fov_deg: DEFAULT_FOV,
        }
    }

    /// View matrix of this camera.
    #[inline]
    #[must_use]
    pub fn view(&self) -> Mat4 {
        Mat4::fps_view(self.pos, self.yaw_deg, self.pitch_deg)
    }
}

/// The renderer could not be created or a map could not be uploaded.
#[derive(Debug)]
pub enum RenderError {
    /// A shader source could not be read.
    Io {
        /// Path that failed.
        path: String,
    },
    /// A GL object could not be created.
    Gl(gl::GlError),
    /// A texture could not be created.
    Texture(textures::TextureError),
    /// The map faces could not be batched.
    Batch(batch::BatchError),
    /// The vertex array does not fit a `GLint` index range.
    TooManyVertices,
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path } => write!(f, "cannot read '{path}'"),
            Self::Gl(error) => write!(f, "GL error: {error}"),
            Self::Texture(error) => write!(f, "texture error: {error}"),
            Self::Batch(error) => write!(f, "batch error: {error}"),
            Self::TooManyVertices => f.write_str("too many vertices for a GLint index"),
        }
    }
}

impl std::error::Error for RenderError {}

impl From<gl::GlError> for RenderError {
    fn from(error: gl::GlError) -> Self {
        Self::Gl(error)
    }
}

impl From<textures::TextureError> for RenderError {
    fn from(error: textures::TextureError) -> Self {
        Self::Texture(error)
    }
}

impl From<batch::BatchError> for RenderError {
    fn from(error: batch::BatchError) -> Self {
        Self::Batch(error)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Locations {
    position: i32,
    texcoord: i32,
    lightcolor: i32,
    view: i32,
    projection: i32,
    diffuse: i32,
}

/// The renderer of the map: shader, static VBO, batches and their textures.
pub struct Renderer {
    program: u32,
    buffer: u32,
    batches: [Batch; MAX_MATERIALS],
    batch_count: usize,
    vertex_count: i32,
    /// Drawable size in pixels, used by the viewport of every frame.
    size: (u32, u32),
    locations: Locations,
    textures: Textures,
    /// TTF interface text (`7a-1`); disabled, never fatal, when the font is gone.
    text: Text,
    /// Bold face at [`text::FONT_LARGE_POINT_SIZE`], for the big HUD numbers.
    text_large: Text,
    /// Bold face at [`text::FONT_TITLE_POINT_SIZE`], for the menu title.
    text_title: Text,
    /// Panels, frames, bars and separators of the interface (`7a-2`).
    shapes: Draw2d,
    draw_calls: u32,
}

impl Renderer {
    /// Compiles the world shader, creates the texture manager and sets the
    /// fixed 3D state.
    ///
    /// `width`/`height` are the drawable size used for the aspect ratio.
    pub fn new(width: u32, height: u32) -> Result<Self, RenderError> {
        let vertex_path = format!("{SHADER_DIR}world.vert");
        let fragment_path = format!("{SHADER_DIR}world.frag");
        let vertex_source = std::fs::read_to_string(&vertex_path).map_err(|_| RenderError::Io {
            path: vertex_path.clone(),
        })?;
        let fragment_source =
            std::fs::read_to_string(&fragment_path).map_err(|_| RenderError::Io {
                path: fragment_path,
            })?;
        let program = gl::program_from_sources(&vertex_source, &fragment_source)?;
        let locations = Locations {
            position: gl::attribute_location(program, ATTRIB_POSITION),
            texcoord: gl::attribute_location(program, ATTRIB_TEXCOORD),
            lightcolor: gl::attribute_location(program, ATTRIB_LIGHTCOLOR),
            view: gl::uniform_location(program, UNIFORM_VIEW),
            projection: gl::uniform_location(program, UNIFORM_PROJECTION),
            diffuse: gl::uniform_location(program, UNIFORM_DIFFUSE),
        };
        let textures = Textures::new()?;
        let text = Text::new(text::FONT_PATH, text::FONT_POINT_SIZE)?;
        let text_large = Text::new(text::FONT_BOLD_PATH, text::FONT_LARGE_POINT_SIZE)?;
        let text_title = Text::new(text::FONT_BOLD_PATH, text::FONT_TITLE_POINT_SIZE)?;
        let shapes = Draw2d::new()?;
        gl::configure_3d_state();
        Ok(Self {
            program,
            buffer: 0,
            batches: [Batch::default(); MAX_MATERIALS],
            batch_count: 0,
            vertex_count: 0,
            size: (width.max(1), height.max(1)),
            locations,
            textures,
            text,
            text_large,
            text_title,
            shapes,
            draw_calls: 0,
        })
    }

    /// Loads the textures of `map`, groups its faces by material and uploads
    /// the static VBO.
    ///
    /// Safe to call again on the same renderer: the old textures are deleted
    /// and the vertex buffer is reused, so a reload does not leak GL objects.
    pub fn load_map(&mut self, map: &Map) -> Result<(), RenderError> {
        self.textures.load_for_map(map)?;
        let built: BatchSet = batch::build(map, |name| self.textures.index_by_name(name))?;
        self.vertex_count =
            i32::try_from(built.vertices.len()).map_err(|_| RenderError::TooManyVertices)?;
        self.batches = built.batches;
        self.batch_count = built.batch_count;
        if self.buffer == 0 {
            self.buffer = gl::create_vertex_buffer(&built.vertices)?;
        } else {
            gl::upload_vertices(self.buffer, &built.vertices)?;
        }
        log::info!(
            "map '{}': {} vertices, {} batches, {} materials",
            map.name.as_str(),
            self.vertex_count,
            self.batch_count,
            self.textures.material_count()
        );
        Ok(())
    }

    /// Draws the map for the frame of `camera`.
    ///
    /// `alpha` is accepted for the interpolation of `14b-1`, exactly as the
    /// legacy `renderer_draw_frame` reserved it; it is not used yet.
    pub fn draw_frame(&mut self, camera: &Camera, alpha: f32) {
        let _ = alpha;
        gl::begin_frame(self.size.0, self.size.1, CLEAR_COLOR);
        self.draw_calls = 0;
        if self.vertex_count == 0 || self.buffer == 0 {
            return;
        }
        gl::reset_draw_calls();
        gl::use_program(self.program);
        gl::set_matrix(self.locations.view, &camera.view().m);
        // The player may change the field of view at any time.
        let lens = projection(self.size.0, self.size.1, camera.fov_deg);
        gl::set_matrix(self.locations.projection, &lens.m);
        gl::set_int(self.locations.diffuse, 0);

        gl::bind_array_buffer(self.buffer);
        gl::enable_map_vertex_attribute(self.locations.position, 3, offset_of!(MapVertex, pos));
        gl::enable_map_vertex_attribute(self.locations.texcoord, 2, offset_of!(MapVertex, uv));
        gl::enable_map_vertex_attribute(self.locations.lightcolor, 3, offset_of!(MapVertex, light));

        for batch in &self.batches[..self.batch_count] {
            self.textures.bind(batch.material);
            gl::draw_arrays(batch.first_vertex, batch.vertex_count);
        }

        gl::disable_map_vertex_attribute(self.locations.position);
        gl::disable_map_vertex_attribute(self.locations.texcoord);
        gl::disable_map_vertex_attribute(self.locations.lightcolor);
        gl::bind_array_buffer(0);
        gl::use_program(0);
        self.draw_calls = gl::draw_calls();
    }

    /// Draws one line of interface text with its top-left corner at `(x, y)`, in
    /// pixels from the top-left corner of the drawable (`7a-1`).
    ///
    /// Call it **after** [`Self::draw_frame`], which is what owns the clear of
    /// the frame: the 2D state (depth and culling off, alpha blending on) is
    /// selected here and the world state is restored before returning, because
    /// GL 2.1 has no `glPushAttrib` in this project's path. Returns whether a
    /// quad was issued; one line costs one draw call, and a line that does not
    /// change costs no upload at all (the texture cache answers).
    pub fn draw_text(&mut self, text: &str, x: i32, y: i32, color: [f32; 4]) -> bool {
        self.draw_text_sized(false, text, x, y, color)
    }

    /// Like [`Self::draw_text`] but at [`text::FONT_LARGE_POINT_SIZE`], for the
    /// big numbers of the HUD. It has its own line cache, so a number that keeps
    /// its value costs one draw call and no upload.
    pub fn draw_text_large(&mut self, text: &str, x: i32, y: i32, color: [f32; 4]) -> bool {
        self.draw_text_sized(true, text, x, y, color)
    }

    /// Like [`Self::draw_text`] but with the title face of the menus.
    pub fn draw_text_title(&mut self, text: &str, x: i32, y: i32, color: [f32; 4]) -> bool {
        let size = self.size;
        if !self.text_title.available() {
            return false;
        }
        gl::configure_text_state();
        self.text_title.begin(size);
        let drawn = self.text_title.draw(text, x, y, color);
        self.text_title.end();
        gl::restore_world_state();
        if drawn {
            self.draw_calls = self.draw_calls.saturating_add(1);
        }
        drawn
    }

    fn draw_text_sized(
        &mut self,
        large: bool,
        text: &str,
        x: i32,
        y: i32,
        color: [f32; 4],
    ) -> bool {
        let size = self.size;
        let font = if large {
            &mut self.text_large
        } else {
            &mut self.text
        };
        if !font.available() {
            return false;
        }
        gl::configure_text_state();
        font.begin(size);
        let drawn = font.draw(text, x, y, color);
        font.end();
        gl::restore_world_state();
        if drawn {
            self.draw_calls = self.draw_calls.saturating_add(1);
        }
        drawn
    }

    /// Pixel size of one line of interface text, for HUD alignment.
    #[must_use]
    pub fn measure_text(&self, text: &str) -> (u32, u32) {
        self.text.measure(text)
    }

    /// Pixel size of one line of large interface text.
    #[must_use]
    pub fn measure_text_large(&self, text: &str) -> (u32, u32) {
        self.text_large.measure(text)
    }

    /// Cache counters of the text module ([`text::TextStats`]).
    #[must_use]
    pub fn text_stats(&self) -> text::TextStats {
        self.text.stats()
    }

    /// Starts a batch of 2D shapes for the interface (`7a-2`).
    ///
    /// The 2D state (depth and culling off, alpha blending on) is selected here
    /// and the world state is restored by [`Self::end_2d`]: GL 2.1 has no
    /// `glPushAttrib` in this project's path. Every shape pushed between the
    /// two calls lands in one fixed vertex buffer and is drawn with **one**
    /// draw call, so a whole HUD panel costs one call, not one per rectangle.
    ///
    /// Call it **after** [`Self::draw_frame`], which owns the clear of the
    /// frame, and draw text after [`Self::end_2d`], so panels sit under labels.
    pub fn begin_2d(&mut self) -> &mut Draw2d {
        gl::configure_text_state();
        self.shapes.begin(self.size);
        &mut self.shapes
    }

    /// Draws the batch of [`Self::begin_2d`], restores the world state and adds
    /// its draw calls to the frame counter.
    pub fn end_2d(&mut self) {
        let calls = self.shapes.end();
        gl::restore_world_state();
        self.draw_calls = self.draw_calls.saturating_add(calls);
    }

    /// Read-only view of the shape batch (counters for tests and the report).
    #[must_use]
    pub fn shapes(&self) -> &Draw2d {
        &self.shapes
    }

    /// Draw calls issued by [`Self::draw_frame`] plus every text quad of the
    /// frame.
    #[must_use]
    pub fn draw_calls(&self) -> u32 {
        self.draw_calls
    }

    /// Number of material batches uploaded with the current map.
    #[must_use]
    pub fn batch_count(&self) -> usize {
        self.batch_count
    }

    /// Number of vertices uploaded with the current map.
    #[must_use]
    pub fn vertex_count(&self) -> i32 {
        self.vertex_count
    }

    /// Number of texture table entries, fallback included.
    #[must_use]
    pub fn material_count(&self) -> usize {
        self.textures.material_count()
    }

    /// Material index of a texture name, or the fallback index.
    #[must_use]
    pub fn texture_index(&self, name: &str) -> usize {
        self.textures.index_by_name(name)
    }

    /// Immutable access to the texture manager (tests and the report).
    #[must_use]
    pub fn textures(&self) -> &Textures {
        &self.textures
    }

    /// Drawable size in pixels the viewport uses.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Updates the drawable size and the perspective of the world frame (`11`).
    ///
    /// The 3D projection is a function of the drawable size: a resolution
    /// change rebuilds the perspective with the new aspect ratio and the next
    /// frame takes the new viewport from [`Self::size`]. The shader, the VBO,
    /// the textures, the text cache and the shape batch are kept, so a
    /// resolution change creates and leaks no GL resource.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = (width.max(1), height.max(1));
    }
}

impl fmt::Debug for Renderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renderer")
            .field("vertex_count", &self.vertex_count)
            .field("batch_count", &self.batch_count)
            .field("materials", &self.textures.material_count())
            .field("draw_calls", &self.draw_calls)
            .field("shapes", &self.shapes)
            .finish_non_exhaustive()
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        gl::delete_buffer(self.buffer);
        // The program's name is owned here; `Textures` deletes its textures.
        gl::use_program(0);
        gl::delete_program(self.program);
    }
}

#[inline]
// Window sizes are far below 2^24, so the conversion is exact.
#[allow(clippy::cast_precision_loss)]
fn aspect_ratio(width: u32, height: u32) -> f32 {
    if width == 0 || height == 0 {
        return 1.0;
    }
    width as f32 / height as f32
}

/// Focal length, in half screen heights, of a field of `fov_deg` degrees
/// across a 4:3 screen.
#[must_use]
pub fn focal(fov_deg: f32) -> f32 {
    let half = fov_deg.clamp(10.0, 170.0) * 0.5;
    4.0 / 3.0 * cos_deg(half) / sin_deg(half)
}

/// Perspective with that field of view on a screen of `aspect`.
#[must_use]
pub fn perspective_4_3(fov_deg: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let mut m = Mat4::perspective(90.0, aspect, near, far);
    let f = focal(fov_deg);
    m.m[0] = f / aspect;
    m.m[5] = f;
    m
}

/// Perspective projection of the world frame for a drawable size.
fn projection(width: u32, height: u32, fov_deg: f32) -> Mat4 {
    perspective_4_3(fov_deg, aspect_ratio(width, height), NEAR_Z, FAR_Z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_view_uses_the_core_convention() {
        let camera = Camera::new(Vec3::new(10.0, 36.0, -20.0), 37.5, -12.0);
        assert_eq!(
            camera.view(),
            Mat4::fps_view(Vec3::new(10.0, 36.0, -20.0), 37.5, -12.0)
        );
    }

    #[test]
    fn aspect_ratio_never_divides_by_zero() {
        assert!((aspect_ratio(1280, 720) - 16.0 / 9.0).abs() < 1e-6);
        assert!(aspect_ratio(0, 0).is_finite());
    }

    #[test]
    fn the_projection_follows_the_resolution() {
        // `11`: the projection is a function of the chosen resolution and of
        // the chosen field of view.
        let hd = projection(1280, 720, DEFAULT_FOV);
        let xga = projection(1024, 768, DEFAULT_FOV);
        assert_ne!(
            hd, xga,
            "a different resolution gives a different projection"
        );
        // The height is the same on both; the wider screen sees more.
        assert!((hd.m[5] - xga.m[5]).abs() < 1e-6);
        assert!(hd.m[0] < xga.m[0]);
        // 90 degrees across a 4:3 screen: the side edge is at 45 degrees.
        assert!((xga.m[0] - 1.0).abs() < 1e-4);
        assert!(projection(1280, 720, 110.0).m[5] < hd.m[5]);
        assert!(projection(0, 0, DEFAULT_FOV)
            .m
            .iter()
            .all(|value| value.is_finite()));
    }
}
