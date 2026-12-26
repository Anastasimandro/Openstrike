// Copyright (c) 2026 OpenStrike Project
// md2.rs is part of OpenStrike.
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

//! MD2 player renderer (`14b-2`): two team models, four animated clips,
//! per-model matrix and a placeholder fallback.
//!
//! The parser lives in `openstrike_core::md2`; at load time this module expands
//! every frame's triangles into an interleaved `position + normal` buffer
//! (6 floats per expanded vertex) and computes flat face normals from the
//! frame geometry. Drawing blends two frames on the CPU (`frame_pose`) into a
//! fixed scratch buffer, uploads it to one `GL_DYNAMIC_DRAW` buffer and issues
//! one `glDrawArrays` per visible model with its own matrix and team colour.
//! There are no VAOs, no UBOs, no per-model shader programs and no textures:
//! GLSL 1.20 only, all GL calls through `platform/gl.rs`.
//!
//! The steady-state path allocates nothing (`tests/gl_smoke.rs` measures it
//! with the counting allocator). When a model file is missing or rejected,
//! [`Md2Renderer::is_placeholder`] is true for that team and its instances are
//! drawn as the fixed `13e-1` world-space placeholder in one 2D batch instead
//! of crashing.

// Pixel/world conversions are far below 2^24 and whole pixels are intended,
// as in `remote.rs`.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
// Whether an accessor is `const` is not part of the `14b-2` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]
// No `f32::mul_add`: `04_REFERENCIA_C99.md` §6 rules FMA out, as in `remote.rs`.
#![allow(clippy::suboptimal_flops)]

use core::ffi::CStr;
use core::fmt;
use core::mem::size_of;

use openstrike_core::math::{cos_deg, sin_deg, Mat4, Vec3};
use openstrike_core::md2::{select_animation, Md2Error, Md2Model, MD2_MAX_TRIANGLES};

use crate::platform::gl;
use crate::renderer::remote::placeholder_rect;
use crate::renderer::{perspective_4_3, Camera, Renderer, FAR_Z, NEAR_Z};

/// Floats per expanded vertex: position (3) and flat normal (3).
pub const MODEL_VERTEX_FLOATS: usize = 6;

/// Size of one expanded vertex in bytes (`MODEL_VERTEX_FLOATS * f32`).
pub const MODEL_VERTEX_BYTES: usize = MODEL_VERTEX_FLOATS * size_of::<f32>();

/// Byte offset of the normal inside one expanded vertex.
pub const NORMAL_OFFSET: usize = 3 * size_of::<f32>();

/// Expanded vertices of one frame (3 per triangle, the parser limit).
pub const MAX_MODEL_VERTICES: usize = MD2_MAX_TRIANGLES * 3;

/// Floats of the fixed scratch buffer and dynamic vertex buffer.
pub const MAX_MODEL_FLOATS: usize = MAX_MODEL_VERTICES * MODEL_VERTEX_FLOATS;

/// Maximum remote instances drawn in one frame (the ten player slots).
pub const MAX_MD2_INSTANCES: usize = 10;

/// CPU + scratch + GPU buffer budget for the two team models: 1 MiB.
///
/// The generated models use about 240 KiB in total, well under the 512 MB
/// VRAM target; the `gl_smoke` test asserts the measured value stays below
/// this limit.
pub const MD2_MEMORY_BUDGET_BYTES: usize = 1024 * 1024;

/// Team colour of the Counter-Terrorist model.
pub const MD2_COLOR_CT: [f32; 4] = [0.28, 0.52, 0.92, 1.0];

/// Team colour of the Terrorist model.
pub const MD2_COLOR_T: [f32; 4] = [0.92, 0.42, 0.20, 1.0];

/// Colour of the placeholder of a dead remote player.
pub const MD2_DEAD_COLOR: [f32; 4] = [0.25, 0.25, 0.28, 0.55];

/// Colour of the placeholder of an unstable remote player.
pub const MD2_UNSTABLE_COLOR: [f32; 4] = [0.65, 0.65, 0.65, 0.55];

/// Model path of the Counter-Terrorist team.
pub const MD2_MODEL_CT: &str = "assets/models/player_ct.md2";

/// Model path of the Terrorist team.
pub const MD2_MODEL_T: &str = "assets/models/player_t.md2";

const ATTRIB_POSITION: &CStr = c"a_position";
const ATTRIB_NORMAL: &CStr = c"a_normal";
const UNIFORM_PROJECTION: &CStr = c"u_proj";
const UNIFORM_VIEW: &CStr = c"u_view";
const UNIFORM_MODEL: &CStr = c"u_model";
const UNIFORM_COLOR: &CStr = c"u_color";

/// GLSL 1.20 vertex shader of the player models: model/view/projection and a
/// single directional light.
const MODEL_VERTEX_SOURCE: &str = "\
#version 120
attribute vec3 a_position;
attribute vec3 a_normal;
uniform mat4 u_proj;
uniform mat4 u_view;
uniform mat4 u_model;
varying float v_light;
void main() {
    vec3 n = normalize((u_model * vec4(a_normal, 0.0)).xyz);
    vec3 light_dir = normalize(vec3(0.35, 0.85, 0.25));
    v_light = 0.45 + 0.55 * max(dot(n, light_dir), 0.0);
    gl_Position = u_proj * u_view * u_model * vec4(a_position, 1.0);
}
";

/// GLSL 1.20 fragment shader of the player models: team colour times light.
const MODEL_FRAGMENT_SOURCE: &str = "\
#version 120
varying float v_light;
uniform vec4 u_color;
void main() {
    gl_FragColor = vec4(u_color.rgb * v_light, u_color.a);
}
";

/// A team of the player model pair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Md2Team {
    /// Counter-Terrorist team (blue).
    #[default]
    CounterTerrorist,
    /// Terrorist team (orange).
    Terrorist,
}

impl Md2Team {
    /// Both teams in index order (index of [`Self::index`]).
    pub const ALL: [Self; 2] = [Self::CounterTerrorist, Self::Terrorist];

    /// Stable index in `0..2`.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::CounterTerrorist => 0,
            Self::Terrorist => 1,
        }
    }

    /// Team colour applied as the `u_color` uniform.
    #[must_use]
    pub const fn color(self) -> [f32; 4] {
        match self {
            Self::CounterTerrorist => MD2_COLOR_CT,
            Self::Terrorist => MD2_COLOR_T,
        }
    }

    /// Model file path relative to the workspace root.
    #[must_use]
    pub const fn model_path(self) -> &'static str {
        match self {
            Self::CounterTerrorist => MD2_MODEL_CT,
            Self::Terrorist => MD2_MODEL_T,
        }
    }

    /// Short team label (`CT` / `T`).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::CounterTerrorist => "CT",
            Self::Terrorist => "T",
        }
    }
}

/// One remote player to draw this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Md2Instance {
    /// Team whose model and colour are drawn.
    pub team: Md2Team,
    /// Feet position in world units.
    pub pos: Vec3,
    /// Yaw in degrees (the same convention as the camera: 0 looks at `-Z`).
    pub yaw_deg: f32,
    /// Horizontal speed in units/s, used to select `idle` or `run`.
    pub speed: f32,
    /// Shooting flag, selects `shoot` while alive.
    pub shooting: bool,
    /// Health points; `0` selects `die`.
    pub hp: u8,
    /// 64 Hz tick that drives the frame interpolation.
    pub tick: u32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Locations {
    position: i32,
    normal: i32,
    projection: i32,
    view: i32,
    model: i32,
    color: i32,
}

/// One model expanded to non-indexed `position + normal` floats per frame.
#[derive(Clone, Debug)]
struct LoadedModel {
    model: Md2Model,
    frames: Vec<Vec<f32>>,
    memory_bytes: usize,
}

impl LoadedModel {
    fn from_model(model: Md2Model) -> Result<Self, Md2Error> {
        if !model.has_all_animations() {
            return Err(Md2Error::InvalidHeader);
        }
        let triangles = model.triangles();
        let frames = model
            .frames()
            .iter()
            .map(|frame| expand_frame(frame, triangles))
            .collect::<Result<Vec<_>, Md2Error>>()?;
        let frames_bytes: usize = frames
            .iter()
            .map(|frame| frame.len() * size_of::<f32>())
            .sum();
        let memory_bytes =
            model.estimated_bytes() + frames_bytes + frames.len() * size_of::<Vec<f32>>();
        Ok(Self {
            model,
            frames,
            memory_bytes,
        })
    }
}

/// The player model renderer: one shader program, one dynamic vertex buffer,
/// the two team models and the fixed scratch buffer.
pub struct Md2Renderer {
    program: u32,
    buffer: u32,
    locations: Locations,
    scratch: Box<[f32]>,
    models: [Option<LoadedModel>; 2],
    failed: [bool; 2],
    draw_calls: u32,
    instances_drawn: u32,
    vertices_drawn: u32,
}

impl fmt::Debug for Md2Renderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Md2Renderer")
            .field("loaded_ct", &self.models[0].is_some())
            .field("loaded_t", &self.models[1].is_some())
            .field("draw_calls", &self.draw_calls)
            .field("instances_drawn", &self.instances_drawn)
            .field("vertices_drawn", &self.vertices_drawn)
            .field("scratch_floats", &self.scratch.len())
            .finish_non_exhaustive()
    }
}

impl Md2Renderer {
    /// Compiles the GLSL 1.20 model shader and creates the dynamic buffer.
    ///
    /// Model files are loaded separately by [`Self::load_default_models`] or
    /// [`Self::load_model_bytes`], so a missing asset never fails startup.
    pub fn new() -> Result<Self, crate::renderer::RenderError> {
        let program = gl::program_from_sources(MODEL_VERTEX_SOURCE, MODEL_FRAGMENT_SOURCE)?;
        let locations = Locations {
            position: gl::attribute_location(program, ATTRIB_POSITION),
            normal: gl::attribute_location(program, ATTRIB_NORMAL),
            projection: gl::uniform_location(program, UNIFORM_PROJECTION),
            view: gl::uniform_location(program, UNIFORM_VIEW),
            model: gl::uniform_location(program, UNIFORM_MODEL),
            color: gl::uniform_location(program, UNIFORM_COLOR),
        };
        let scratch: Box<[f32]> = vec![0.0_f32; MAX_MODEL_FLOATS].into_boxed_slice();
        let buffer = match gl::create_dynamic_float_buffer(&scratch) {
            Ok(buffer) => buffer,
            Err(error) => {
                gl::delete_program(program);
                return Err(error.into());
            }
        };
        Ok(Self {
            program,
            buffer,
            locations,
            scratch,
            models: [None, None],
            failed: [false, false],
            draw_calls: 0,
            instances_drawn: 0,
            vertices_drawn: 0,
        })
    }

    /// Loads the two default team models from `assets/models/`.
    ///
    /// A missing or malformed file only logs a warning; that team falls back to
    /// the placeholder. The other team is still loaded.
    pub fn load_default_models(&mut self) {
        for team in Md2Team::ALL {
            match std::fs::read(team.model_path()) {
                Ok(bytes) => {
                    if let Err(error) = self.load_model_bytes(team, &bytes) {
                        log::warn!("{} model rejected: {error}", team.label());
                    }
                }
                Err(error) => {
                    self.models[team.index()] = None;
                    self.failed[team.index()] = true;
                    log::warn!("{} model missing: {error}", team.label());
                }
            }
        }
    }

    /// Parses `bytes` as an MD2 model for `team` and uploads its expanded
    /// frames. On error the previous model of the team is dropped and the
    /// team switches to the placeholder (`corrupt file does not crash`).
    pub fn load_model_bytes(&mut self, team: Md2Team, bytes: &[u8]) -> Result<(), Md2Error> {
        let result = Md2Model::parse(bytes).and_then(LoadedModel::from_model);
        match result {
            Ok(model) => {
                self.models[team.index()] = Some(model);
                self.failed[team.index()] = false;
                Ok(())
            }
            Err(error) => {
                self.models[team.index()] = None;
                self.failed[team.index()] = true;
                Err(error)
            }
        }
    }

    /// Whether `team` currently draws the placeholder (missing/rejected model).
    #[must_use]
    pub fn is_placeholder(&self, team: Md2Team) -> bool {
        self.models[team.index()].is_none() || self.failed[team.index()]
    }

    /// Number of loaded team models (`0..=2`).
    #[must_use]
    pub fn loaded_models(&self) -> usize {
        self.models.iter().filter(|model| model.is_some()).count()
    }

    /// CPU memory of the loaded models plus the scratch and dynamic buffer
    /// sizes, in bytes.
    #[must_use]
    pub fn memory_bytes(&self) -> usize {
        let models: usize = self
            .models
            .iter()
            .flatten()
            .map(|model| model.memory_bytes)
            .sum();
        models + self.scratch.len() * size_of::<f32>() + MAX_MODEL_FLOATS * size_of::<f32>()
    }

    /// CPU memory of the two parsed models without GL buffers, in bytes.
    #[must_use]
    pub fn model_memory_bytes(&self) -> usize {
        self.models
            .iter()
            .flatten()
            .map(|model| model.memory_bytes)
            .sum()
    }

    /// Draws up to [`MAX_MD2_INSTANCES`] instances after [`Renderer::draw_frame`].
    ///
    /// Loaded team models cost one draw call each (interpolated frames uploaded
    /// to the shared dynamic buffer); instances of a missing/corrupt model are
    /// drawn as `13e-1` placeholders in at most one additional 2D batch. The
    /// steady-state path allocates nothing. Returns the draw calls issued.
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        camera: &Camera,
        instances: &[Md2Instance],
    ) -> u32 {
        self.draw_calls = 0;
        self.instances_drawn = 0;
        self.vertices_drawn = 0;
        if instances.is_empty() {
            return 0;
        }
        let (width, height) = renderer.size();
        let view = camera.view();
        let aspect = if width == 0 || height == 0 {
            1.0
        } else {
            width as f32 / height as f32
        };
        let projection = perspective_4_3(camera.fov_deg, aspect, NEAR_Z, FAR_Z);
        let model_calls = self.draw_models(&view, &projection, instances);
        let placeholder_calls = self.draw_placeholders(renderer, camera, instances, width, height);
        self.draw_calls = model_calls.saturating_add(placeholder_calls);
        self.draw_calls
    }

    fn draw_models(&mut self, view: &Mat4, projection: &Mat4, instances: &[Md2Instance]) -> u32 {
        if !instances
            .iter()
            .take(MAX_MD2_INSTANCES)
            .any(|instance| self.models[instance.team.index()].is_some())
        {
            return 0;
        }
        let mut model_calls = 0_u32;
        gl::configure_3d_state();
        gl::use_program(self.program);
        gl::set_matrix(self.locations.projection, &projection.m);
        gl::set_matrix(self.locations.view, &view.m);
        for instance in instances.iter().take(MAX_MD2_INSTANCES) {
            let Some(loaded) = self.models[instance.team.index()].as_ref() else {
                continue;
            };
            if !finite_position(instance.pos) {
                continue;
            }
            let animation = select_animation(instance.speed, instance.shooting, instance.hp);
            let Some(pose) = loaded.model.frame_pose(animation, instance.tick) else {
                continue;
            };
            let Some(from) = loaded.frames.get(usize::from(pose.from)) else {
                continue;
            };
            let Some(to) = loaded.frames.get(usize::from(pose.to)) else {
                continue;
            };
            if !blend_frames(from, to, pose.blend, &mut self.scratch) {
                continue;
            }
            let floats = from.len();
            if gl::upload_floats(self.buffer, &self.scratch[..floats]).is_err() {
                continue;
            }
            gl::bind_array_buffer(self.buffer);
            gl::enable_interleaved_vertex_attribute(
                self.locations.position,
                3,
                MODEL_VERTEX_BYTES,
                0,
            );
            gl::enable_interleaved_vertex_attribute(
                self.locations.normal,
                3,
                MODEL_VERTEX_BYTES,
                NORMAL_OFFSET,
            );
            let matrix = model_matrix(instance.pos, instance.yaw_deg);
            gl::set_matrix(self.locations.model, &matrix.m);
            gl::set_float4(self.locations.color, instance.team.color());
            let vertex_count = i32::try_from(floats / MODEL_VERTEX_FLOATS).unwrap_or(0);
            gl::draw_arrays(0, vertex_count);
            gl::disable_vertex_attribute(self.locations.position);
            gl::disable_vertex_attribute(self.locations.normal);
            gl::bind_array_buffer(0);
            model_calls = model_calls.saturating_add(1);
            self.instances_drawn = self.instances_drawn.saturating_add(1);
            self.vertices_drawn = self
                .vertices_drawn
                .saturating_add(vertex_count.unsigned_abs());
        }
        gl::use_program(0);
        model_calls
    }

    fn draw_placeholders(
        &mut self,
        renderer: &mut Renderer,
        camera: &Camera,
        instances: &[Md2Instance],
        width: u32,
        height: u32,
    ) -> u32 {
        let needs_placeholder = instances
            .iter()
            .take(MAX_MD2_INSTANCES)
            .any(|instance| self.models[instance.team.index()].is_none());
        if !needs_placeholder {
            return 0;
        }
        let calls_before = renderer.draw_calls();
        let shapes = renderer.begin_2d();
        let mut quads = 0_u32;
        for instance in instances.iter().take(MAX_MD2_INSTANCES) {
            if self.models[instance.team.index()].is_some() {
                continue;
            }
            let Some(quad) = placeholder_rect(camera, instance.pos, width, height) else {
                continue;
            };
            let color = if instance.hp == 0 {
                MD2_DEAD_COLOR
            } else {
                instance.team.color()
            };
            let left = quad.corners[0][0];
            let top = quad.corners[0][1];
            let body_width = (quad.corners[1][0] - left).max(2.0);
            let body_height = (quad.corners[2][1] - top).max(1.0);
            shapes.rect(left, top, body_width, body_height, color);
            let facing = sin_deg(instance.yaw_deg);
            let marker_width = body_width * 0.25;
            let marker_x = if facing >= 0.0 {
                quad.corners[1][0] - marker_width
            } else {
                left
            };
            shapes.rect(
                marker_x,
                top + body_height * 0.18,
                marker_width,
                body_height * 0.22,
                [color[0] * 0.65, color[1] * 1.4, color[2] * 0.65, color[3]],
            );
            quads = quads.saturating_add(2);
            self.instances_drawn = self.instances_drawn.saturating_add(1);
        }
        renderer.end_2d();
        if quads > 0 {
            renderer.draw_calls().saturating_sub(calls_before)
        } else {
            0
        }
    }

    /// Draw calls issued by the last [`Self::draw`].
    #[must_use]
    pub const fn draw_calls(&self) -> u32 {
        self.draw_calls
    }

    /// Instances drawn by the last [`Self::draw`].
    #[must_use]
    pub const fn instances_drawn(&self) -> u32 {
        self.instances_drawn
    }

    /// Vertices issued by the last [`Self::draw`] through the model shader.
    #[must_use]
    pub const fn vertices_drawn(&self) -> u32 {
        self.vertices_drawn
    }
}

impl Drop for Md2Renderer {
    fn drop(&mut self) {
        gl::delete_buffer(self.buffer);
        gl::use_program(0);
        gl::delete_program(self.program);
    }
}

/// Model matrix of one instance: translation by `pos` and yaw around `+Y`.
///
/// Local `-Z` is forward, matching [`openstrike_core::math::Mat4::fps_view`];
/// local `+Y` is up and local `+X` is right. A non-finite yaw counts as zero.
#[must_use]
pub fn model_matrix(pos: Vec3, yaw_deg: f32) -> Mat4 {
    let yaw = if yaw_deg.is_finite() { yaw_deg } else { 0.0 };
    let s = sin_deg(yaw);
    let c = cos_deg(yaw);
    let mut matrix = Mat4::identity();
    matrix.m[0] = c;
    matrix.m[1] = 0.0;
    matrix.m[2] = s;
    matrix.m[3] = 0.0;
    matrix.m[4] = 0.0;
    matrix.m[5] = 1.0;
    matrix.m[6] = 0.0;
    matrix.m[7] = 0.0;
    matrix.m[8] = -s;
    matrix.m[9] = 0.0;
    matrix.m[10] = c;
    matrix.m[11] = 0.0;
    matrix.m[12] = pos.x;
    matrix.m[13] = pos.y;
    matrix.m[14] = pos.z;
    matrix.m[15] = 1.0;
    matrix
}

/// Blends two frame vertex arrays into `out` and returns `true` on success.
///
/// All three slices must have the same length, a multiple of
/// [`MODEL_VERTEX_FLOATS`]; `blend` is clamped to `0..=1` (non-finite means 0).
#[must_use]
pub fn blend_frames(from: &[f32], to: &[f32], blend: f32, out: &mut [f32]) -> bool {
    if from.len() != to.len()
        || from.len() > out.len()
        || !from.len().is_multiple_of(MODEL_VERTEX_FLOATS)
    {
        return false;
    }
    let t = if blend.is_finite() {
        blend.clamp(0.0, 1.0)
    } else {
        0.0
    };
    for ((slot, a), b) in out.iter_mut().zip(from).zip(to) {
        *slot = a + (b - a) * t;
    }
    true
}

fn expand_frame(
    frame: &openstrike_core::md2::Md2Frame,
    triangles: &[openstrike_core::md2::Md2Triangle],
) -> Result<Vec<f32>, Md2Error> {
    let mut expanded = vec![0.0_f32; triangles.len() * 3 * MODEL_VERTEX_FLOATS];
    for (triangle_index, triangle) in triangles.iter().enumerate() {
        let indices = triangle.vertices;
        let Some(vertex0) = frame.vertices.get(usize::from(indices[0])) else {
            return Err(Md2Error::InvalidIndex);
        };
        let Some(vertex1) = frame.vertices.get(usize::from(indices[1])) else {
            return Err(Md2Error::InvalidIndex);
        };
        let Some(vertex2) = frame.vertices.get(usize::from(indices[2])) else {
            return Err(Md2Error::InvalidIndex);
        };
        let p0 = vertex0.position;
        let p1 = vertex1.position;
        let p2 = vertex2.position;
        let normal = triangle_normal(p0, p1, p2);
        for (corner, point) in [p0, p1, p2].iter().enumerate() {
            let base = (triangle_index * 3 + corner) * MODEL_VERTEX_FLOATS;
            expanded[base] = point.x;
            expanded[base + 1] = point.y;
            expanded[base + 2] = point.z;
            expanded[base + 3] = normal.x;
            expanded[base + 4] = normal.y;
            expanded[base + 5] = normal.z;
        }
    }
    Ok(expanded)
}

fn finite_position(pos: Vec3) -> bool {
    pos.x.is_finite() && pos.y.is_finite() && pos.z.is_finite()
}

fn triangle_normal(p0: Vec3, p1: Vec3, p2: Vec3) -> Vec3 {
    let normal = p1.sub(p0).cross(p2.sub(p0)).normalize();
    if normal == Vec3::ZERO {
        Vec3::new(0.0, 1.0, 0.0)
    } else {
        normal
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;

    #[test]
    fn model_matrix_maps_forward_and_translation() {
        let origin = model_matrix(Vec3::new(10.0, 20.0, 30.0), 0.0);
        assert_eq!(origin.m[12], 10.0);
        assert_eq!(origin.m[13], 20.0);
        assert_eq!(origin.m[14], 30.0);
        // Local forward -Z maps to world -Z at yaw 0.
        let z = Vec3::new(-origin.m[8], -origin.m[9], -origin.m[10]);
        assert_eq!(z, Vec3::new(0.0, 0.0, -1.0));
        // Yaw 90 looks at +X: local -Z maps to +X.
        let right = model_matrix(Vec3::ZERO, 90.0);
        let forward = Vec3::new(-right.m[8], -right.m[9], -right.m[10]);
        assert!((forward.x - 1.0).abs() < 1e-6);
        assert!(forward.z.abs() < 1e-6);
        // Non-finite yaw falls back to zero.
        assert_eq!(model_matrix(Vec3::ZERO, f32::NAN), Mat4::identity());
    }

    #[test]
    fn blend_frames_interpolates_linearly_and_rejects_bad_shapes() {
        let from = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let to = [3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let mut out = [0.0; 6];
        assert!(blend_frames(&from, &to, 0.5, &mut out));
        assert_eq!(out, [2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
        assert!(blend_frames(&from, &to, 0.0, &mut out));
        assert_eq!(out, from);
        assert!(blend_frames(&from, &to, 1.0, &mut out));
        assert_eq!(out, to);
        assert!(blend_frames(&from, &to, f32::NAN, &mut out));
        assert_eq!(out, from);
        assert!(!blend_frames(&from, &to, 0.5, &mut [0.0; 3]));
        assert!(!blend_frames(&from, &to[..5], 0.5, &mut out));
    }

    #[test]
    fn team_constants_and_limits_are_consistent() {
        assert_eq!(Md2Team::CounterTerrorist.index(), 0);
        assert_eq!(Md2Team::Terrorist.index(), 1);
        assert_eq!(Md2Team::CounterTerrorist.color(), MD2_COLOR_CT);
        assert_eq!(Md2Team::Terrorist.color(), MD2_COLOR_T);
        assert_eq!(Md2Team::CounterTerrorist.model_path(), MD2_MODEL_CT);
        assert_eq!(Md2Team::Terrorist.model_path(), MD2_MODEL_T);
        assert_eq!(Md2Team::CounterTerrorist.label(), "CT");
        assert_eq!(Md2Team::Terrorist.label(), "T");
        assert_eq!(Md2Team::default(), Md2Team::CounterTerrorist);
        assert_eq!(MODEL_VERTEX_BYTES, 24);
        assert_eq!(NORMAL_OFFSET, 12);
        assert_eq!(MAX_MODEL_VERTICES, 3072);
        assert_eq!(MAX_MODEL_FLOATS, 18_432);
    }
}
