// Copyright (c) 2026 OpenStrike Project
// gl.rs is part of OpenStrike.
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

//! Safe wrappers around the OpenGL 2.1 entry points (`M-7`).
//!
//! The `gl` crate exposes every function as an `unsafe fn` over a global
//! table that [`load_with`] fills from the current context. This module — and
//! only this module — is allowed to contain `unsafe` (`04_REFERENCIA_C99.md`
//! §3): each block wraps exactly one call and states the invariant that makes
//! it sound.
//!
//! The module also owns the object counters. `glGenBuffers`/`glGenTextures`
//! cannot be observed from outside, so the wrappers count every creation and
//! deletion and expose [`live_objects`]: the `M-7` leak criterion is checked
//! against it.
#![allow(unsafe_code)]

use core::ffi::c_void;
use core::fmt;
use core::mem::size_of;
use core::ptr;
use std::ffi::CStr;
use std::sync::atomic::{AtomicU32, Ordering};

use openstrike_core::map::MapVertex;

/// Vertex buffers, textures, programs and shaders alive in the context.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiveObjects {
    /// Vertex buffers created minus deleted.
    pub buffers: u32,
    /// Textures created minus deleted.
    pub textures: u32,
    /// Linked programs that are still alive.
    pub programs: u32,
    /// Shader objects created minus deleted; zero between loads.
    pub shaders: u32,
}

static LIVE_BUFFERS: AtomicU32 = AtomicU32::new(0);
static LIVE_TEXTURES: AtomicU32 = AtomicU32::new(0);
static LIVE_PROGRAMS: AtomicU32 = AtomicU32::new(0);
static LIVE_SHADERS: AtomicU32 = AtomicU32::new(0);
static DRAW_CALLS: AtomicU32 = AtomicU32::new(0);

/// A GL call failed (`M-7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlError {
    /// `glCreateShader` returned 0.
    ShaderCreate,
    /// The vertex or fragment source did not compile.
    ShaderCompile,
    /// `glCreateProgram` returned 0.
    ProgramCreate,
    /// The program did not link.
    ProgramLink,
    /// `glGenBuffers`, `glGenTextures`, `glGenBuffers` or a size conversion failed.
    ObjectCreate,
    /// `glReadPixels` returned a buffer smaller than the requested image.
    Readback,
}

impl fmt::Display for GlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::ShaderCreate => "glCreateShader returned 0",
            Self::ShaderCompile => "shader compilation failed",
            Self::ProgramCreate => "glCreateProgram returned 0",
            Self::ProgramLink => "program link failed",
            Self::ObjectCreate => "a GL object or a size could not be created",
            Self::Readback => "the framebuffer readback size does not match the request",
        };
        f.write_str(text)
    }
}

impl std::error::Error for GlError {}

/// Loads the GL entry points into the `gl` crate table.
///
/// Must run **after** the context exists and is current (`05_REFERENCIA_LIBS.md`
/// §3): before that, every `SDL_GL_GetProcAddress` returns null.
pub fn load_with<F>(loader: F)
where
    F: FnMut(&str) -> *const c_void,
{
    // `gl::load_with` fills the crate's global table with the pointers the
    // loader returns; the caller guarantees a current context, which is the
    // precondition of every one of those pointers.
    gl::load_with(loader);
}

/// The `GL_VERSION` string of the current context.
#[must_use]
pub fn version_string() -> String {
    gl_string(gl::VERSION)
}

/// The `GL_RENDERER` string of the current context.
#[must_use]
pub fn renderer_string() -> String {
    gl_string(gl::RENDERER)
}

/// Video memory reported by the driver, in kibibytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VramInfo {
    /// Total dedicated video memory; `0` when the driver only reports the free part.
    pub total_kb: u32,
    /// Video memory that is still free right now.
    pub free_kb: u32,
}

/// `GL_GPU_MEM_INFO_TOTAL_AVAILABLE_MEM_NVX` of `GL_NVX_gpu_memory_info`.
const NVX_TOTAL_MEM: u32 = 0x9048;
/// `GL_GPU_MEM_INFO_CURRENT_AVAILABLE_MEM_NVX` of `GL_NVX_gpu_memory_info`.
const NVX_FREE_MEM: u32 = 0x9049;
/// Largest video memory the panel believes, in kibibytes (64 GiB).
const MAX_PLAUSIBLE_KB: u32 = 64 * 1024 * 1024;
/// `GL_TEXTURE_FREE_MEMORY_ATI` of `GL_ATI_meminfo`.
const ATI_TEXTURE_FREE_MEM: u32 = 0x87FC;

/// Whether the extension string of the current context names `extension`.
#[must_use]
pub fn has_extension(extension: &str) -> bool {
    gl_string(gl::EXTENSIONS)
        .split_ascii_whitespace()
        .any(|name| name == extension)
}

/// Asks the driver how much video memory is left.
///
/// It uses the vendor extensions that GL 2.1 drivers expose
/// (`GL_NVX_gpu_memory_info` on NVIDIA, `GL_ATI_meminfo` on AMD). `None` when the driver offers neither (Intel,
/// Mesa and older NVIDIA mobile drivers); the question is asked at most a few
/// times per second and never inside the tick.
#[must_use]
pub fn vram_info(nvidia: bool, amd: bool) -> Option<VramInfo> {
    let mut values = [0_i32; 4];
    if nvidia {
        // SAFETY: `values` is writable for the one `GLint` the query returns.
        unsafe { gl::GetIntegerv(NVX_TOTAL_MEM, values.as_mut_ptr()) };
        // SAFETY: as above, one `GLint` at the second slot.
        unsafe { gl::GetIntegerv(NVX_FREE_MEM, values[1..].as_mut_ptr()) };
        // SAFETY: `glGetError` only clears and returns the error flag.
        let _ = unsafe { gl::GetError() };
        let total = u32::try_from(values[0]).ok()?;
        let free = u32::try_from(values[1]).ok()?;
        // Software drivers (Mesa llvmpipe) fill the query with unrelated
        // numbers; no graphics card of this era has 64 GiB.
        return (total > 0 && total <= MAX_PLAUSIBLE_KB).then_some(VramInfo {
            total_kb: total,
            free_kb: free.min(total),
        });
    }
    if amd {
        // SAFETY: the ATI query writes exactly four `GLint`s and `values` has four.
        unsafe { gl::GetIntegerv(ATI_TEXTURE_FREE_MEM, values.as_mut_ptr()) };
        // SAFETY: `glGetError` only clears and returns the error flag.
        let _ = unsafe { gl::GetError() };
        let free = u32::try_from(values[0]).ok()?;
        return (free > 0 && free <= MAX_PLAUSIBLE_KB).then_some(VramInfo {
            total_kb: 0,
            free_kb: free,
        });
    }
    None
}

/// Blocks until the GPU has finished every command issued so far.
///
/// Used only by the debug panel to measure how long a frame really takes on
/// the GPU; the game never calls it while the panel is closed.
pub fn finish() {
    // SAFETY: `glFinish` has no precondition beyond a current context.
    unsafe { gl::Finish() };
}

fn gl_string(name: u32) -> String {
    // SAFETY: `glGetString` returns a pointer to a NUL-terminated string owned
    // by the GL implementation for as long as the context is alive; the
    // context is alive because `load_with` already succeeded.
    let raw = unsafe { gl::GetString(name) };
    if raw.is_null() {
        return String::from("unknown");
    }
    // SAFETY: the GL specification guarantees a NUL-terminated string; the
    // pointer stays valid while the context lives.
    let text = unsafe { CStr::from_ptr(raw.cast::<i8>()) };
    text.to_string_lossy().into_owned()
}

/// Compiles and links the two GLSL 1.20 sources into one program.
///
/// The shader and program info logs go to the log on failure, so a CI failure
/// carries the driver message instead of a bare error code.
pub fn program_from_sources(vertex_source: &str, fragment_source: &str) -> Result<u32, GlError> {
    let vertex = compile_shader(gl::VERTEX_SHADER, vertex_source)?;
    let fragment = match compile_shader(gl::FRAGMENT_SHADER, fragment_source) {
        Ok(fragment) => fragment,
        Err(error) => {
            delete_shader(vertex);
            return Err(error);
        }
    };
    let linked = match create_program() {
        Ok(program) => link_program(program, vertex, fragment),
        Err(error) => Err(error),
    };
    delete_shader(vertex);
    delete_shader(fragment);
    linked
}

fn compile_shader(kind: u32, source: &str) -> Result<u32, GlError> {
    // SAFETY: `glCreateShader` has no precondition beyond a current context.
    let shader = unsafe { gl::CreateShader(kind) };
    if shader == 0 {
        return Err(GlError::ShaderCreate);
    }
    LIVE_SHADERS.fetch_add(1, Ordering::Relaxed);
    let length = i32::try_from(source.len()).unwrap_or(i32::MAX);
    let pointer = source.as_ptr().cast::<i8>();
    // SAFETY: `pointer`/`length` describe one valid UTF-8 slice that outlives
    // the call and `count` is 1, as the GL signature requires.
    unsafe { gl::ShaderSource(shader, 1, ptr::from_ref(&pointer), ptr::from_ref(&length)) };
    // SAFETY: `shader` is a live shader name.
    unsafe { gl::CompileShader(shader) };
    if status_of_shader(shader) != 0 {
        return Ok(shader);
    }
    log::error!("shader compile failed: {}", shader_log(shader));
    delete_shader(shader);
    Err(GlError::ShaderCompile)
}

fn status_of_shader(shader: u32) -> i32 {
    let mut status: i32 = 0;
    // SAFETY: `status` is a valid out-pointer for one `GLint`.
    unsafe { gl::GetShaderiv(shader, gl::COMPILE_STATUS, ptr::from_mut(&mut status)) };
    status
}

fn shader_log(shader: u32) -> String {
    let mut buffer = [0_u8; 1024];
    let mut length: i32 = 0;
    // SAFETY: `buffer` is writable for its whole length and `length` is a
    // valid out-pointer for one `GLsizei`.
    unsafe {
        gl::GetShaderInfoLog(
            shader,
            i32::try_from(buffer.len()).unwrap_or(0),
            ptr::from_mut(&mut length),
            buffer.as_mut_ptr().cast::<i8>(),
        );
    }
    let bytes = match CStr::from_bytes_until_nul(&buffer) {
        Ok(text) => text.to_bytes(),
        Err(_) => &buffer,
    };
    String::from_utf8_lossy(bytes).into_owned()
}

fn create_program() -> Result<u32, GlError> {
    // SAFETY: `glCreateProgram` has no precondition beyond a current context.
    let program = unsafe { gl::CreateProgram() };
    if program == 0 {
        return Err(GlError::ProgramCreate);
    }
    LIVE_PROGRAMS.fetch_add(1, Ordering::Relaxed);
    Ok(program)
}

fn link_program(program: u32, vertex: u32, fragment: u32) -> Result<u32, GlError> {
    // SAFETY: `program` is a live program name and both shaders are live.
    unsafe {
        gl::AttachShader(program, vertex);
        gl::AttachShader(program, fragment);
        gl::LinkProgram(program);
    }
    let mut status: i32 = 0;
    // SAFETY: `status` is a valid out-pointer for one `GLint`.
    unsafe { gl::GetProgramiv(program, gl::LINK_STATUS, ptr::from_mut(&mut status)) };
    if status != 0 {
        return Ok(program);
    }
    log::error!("program link failed: {}", program_log(program));
    delete_program(program);
    Err(GlError::ProgramLink)
}

fn program_log(program: u32) -> String {
    let mut buffer = [0_u8; 1024];
    let mut length: i32 = 0;
    // SAFETY: `buffer` is writable for its whole length and `length` is a
    // valid out-pointer for one `GLsizei`.
    unsafe {
        gl::GetProgramInfoLog(
            program,
            i32::try_from(buffer.len()).unwrap_or(0),
            ptr::from_mut(&mut length),
            buffer.as_mut_ptr().cast::<i8>(),
        );
    }
    let bytes = match CStr::from_bytes_until_nul(&buffer) {
        Ok(text) => text.to_bytes(),
        Err(_) => &buffer,
    };
    String::from_utf8_lossy(bytes).into_owned()
}

fn delete_shader(shader: u32) {
    if shader == 0 {
        return;
    }
    // SAFETY: the caller hands over a shader name it will not use again.
    unsafe { gl::DeleteShader(shader) };
    LIVE_SHADERS.fetch_sub(1, Ordering::Relaxed);
}

/// Deletes a program created by [`program_from_sources`].
pub fn delete_program(program: u32) {
    if program == 0 {
        return;
    }
    // SAFETY: the caller hands over a program name it will not use again.
    unsafe { gl::DeleteProgram(program) };
    LIVE_PROGRAMS.fetch_sub(1, Ordering::Relaxed);
}

/// Creates a static vertex buffer and uploads `vertices` into it.
///
/// The data is uploaded once per map load (`GL_STATIC_DRAW`), never per frame.
pub fn create_vertex_buffer(vertices: &[MapVertex]) -> Result<u32, GlError> {
    create_static_buffer(size_of_val(vertices), vertices.as_ptr().cast::<c_void>())
}

/// Creates a static vertex buffer over a tightly packed `f32` array.
///
/// Used by the interface (`7a-1`) for the unit quad of the text: two floats per
/// vertex, uploaded once when the module is created.
pub fn create_float_buffer(data: &[f32]) -> Result<u32, GlError> {
    create_static_buffer(size_of_val(data), data.as_ptr().cast::<c_void>())
}

/// Creates a `GL_DYNAMIC_DRAW` vertex buffer over a tightly packed `f32` array.
///
/// Used by the 2D shape batch (`7a-2`), whose contents change every frame. The
/// initial upload is the zeroed fixed buffer of the batch, so the driver-side
/// size is fixed at creation and [`upload_floats`] never reallocates it.
pub fn create_dynamic_float_buffer(data: &[f32]) -> Result<u32, GlError> {
    create_buffer(
        size_of_val(data),
        data.as_ptr().cast::<c_void>(),
        gl::DYNAMIC_DRAW,
    )
}

/// Replaces the contents of a dynamic `f32` vertex buffer.
///
/// Same contract as [`upload_vertices`] for the interleaved 2D vertices
/// (`7a-2`): the buffer keeps its size, so this uploads at most the floats the
/// buffer was created with.
pub fn upload_floats(buffer: u32, data: &[f32]) -> Result<(), GlError> {
    let size = isize::try_from(size_of_val(data)).map_err(|_| GlError::ObjectCreate)?;
    // SAFETY: `buffer` is a live buffer name created by this module, the bound
    // target is the array buffer and `data` is readable for `size` bytes
    // during the call.
    unsafe {
        gl::BindBuffer(gl::ARRAY_BUFFER, buffer);
        gl::BufferData(
            gl::ARRAY_BUFFER,
            size,
            data.as_ptr().cast::<c_void>(),
            gl::DYNAMIC_DRAW,
        );
        gl::BindBuffer(gl::ARRAY_BUFFER, 0);
    }
    check_error("upload_floats");
    Ok(())
}

/// Allocates a static buffer, fills it with `size` bytes from `pointer` and
/// restores the array-buffer binding to none.
fn create_static_buffer(size: usize, pointer: *const c_void) -> Result<u32, GlError> {
    create_buffer(size, pointer, gl::STATIC_DRAW)
}

/// Allocates a buffer with the given `usage`, fills it and unbinds it.
fn create_buffer(size: usize, pointer: *const c_void, usage: u32) -> Result<u32, GlError> {
    let mut buffer: u32 = 0;
    // SAFETY: `buffer` is a valid out-pointer for one `GLuint`.
    unsafe { gl::GenBuffers(1, ptr::from_mut(&mut buffer)) };
    if buffer == 0 {
        return Err(GlError::ObjectCreate);
    }
    LIVE_BUFFERS.fetch_add(1, Ordering::Relaxed);
    let size = isize::try_from(size).map_err(|_| GlError::ObjectCreate)?;
    // SAFETY: `buffer` is a live buffer name, the target is the array buffer
    // and `pointer` is readable for `size` bytes during the call, because the
    // callers pass a live slice they keep for the whole statement.
    unsafe {
        gl::BindBuffer(gl::ARRAY_BUFFER, buffer);
        gl::BufferData(gl::ARRAY_BUFFER, size, pointer, usage);
        gl::BindBuffer(gl::ARRAY_BUFFER, 0);
    }
    check_error("create_buffer");
    Ok(buffer)
}

/// Creates a `GL_STATIC_DRAW` vertex buffer over packed bytes.
pub fn create_byte_buffer(data: &[u8]) -> Result<u32, GlError> {
    create_static_buffer(data.len(), data.as_ptr().cast::<c_void>())
}

/// Creates a `GL_STATIC_DRAW` buffer of 16-bit indices.
pub fn create_index_buffer(data: &[u16]) -> Result<u32, GlError> {
    let buffer = create_byte_buffer(&[])?;
    let size = isize::try_from(size_of_val(data)).map_err(|_| GlError::ObjectCreate)?;
    // SAFETY: `buffer` is a live buffer name and `data` is readable for `size`
    // bytes during the call.
    unsafe {
        gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, buffer);
        gl::BufferData(
            gl::ELEMENT_ARRAY_BUFFER,
            size,
            data.as_ptr().cast::<c_void>(),
            gl::STATIC_DRAW,
        );
        gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, 0);
    }
    check_error("create_index_buffer");
    Ok(buffer)
}

/// Binds an index buffer; `0` unbinds the current one.
pub fn bind_index_buffer(buffer: u32) {
    // SAFETY: `buffer` is 0 or a name created by this module.
    unsafe { gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, buffer) };
}

/// How the bytes of a packed vertex attribute are read.
#[derive(Clone, Copy, Debug)]
pub enum Component {
    /// Whole numbers in two bytes.
    Short,
    /// `-1..1` in one signed byte.
    UnitByte,
    /// `0..1` in one byte.
    UnitUnsignedByte,
    /// `0..255` in one byte.
    UnsignedByte,
}

/// Points attribute `location` at a packed field of the bound vertex buffer.
pub fn enable_packed_vertex_attribute(
    location: i32,
    components: i32,
    component: Component,
    stride_bytes: usize,
    offset_bytes: usize,
) {
    let Ok(index) = u32::try_from(location) else {
        return;
    };
    let (kind, normalised) = match component {
        Component::Short => (gl::SHORT, gl::FALSE),
        Component::UnitByte => (gl::BYTE, gl::TRUE),
        Component::UnitUnsignedByte => (gl::UNSIGNED_BYTE, gl::TRUE),
        Component::UnsignedByte => (gl::UNSIGNED_BYTE, gl::FALSE),
    };
    let stride = i32::try_from(stride_bytes).unwrap_or(0);
    // SAFETY: a vertex buffer is bound; the caller's layout keeps every field
    // inside one vertex of `stride` bytes, and its indices stay in the buffer.
    unsafe {
        gl::VertexAttribPointer(
            index,
            components,
            kind,
            normalised,
            stride,
            offset_bytes as *const c_void,
        );
        gl::EnableVertexAttribArray(index);
    }
}

/// Draws `count` indices of the bound index buffer, from the index `first`.
pub fn draw_elements(first: usize, count: i32) {
    // SAFETY: the bound index buffer holds `[first, first + count)` and every
    // index names a vertex of the bound attribute arrays; both are built
    // together from the same meshes.
    unsafe {
        gl::DrawElements(
            gl::TRIANGLES,
            count,
            gl::UNSIGNED_SHORT,
            (first * size_of::<u16>()) as *const c_void,
        );
    }
    DRAW_CALLS.fetch_add(1, Ordering::Relaxed);
}

/// Replaces the contents of an existing static vertex buffer.
pub fn upload_vertices(buffer: u32, vertices: &[MapVertex]) -> Result<(), GlError> {
    let size = size_of_val(vertices);
    let size = isize::try_from(size).map_err(|_| GlError::ObjectCreate)?;
    // SAFETY: `buffer` is a live buffer name, the bound target is the array
    // buffer and `vertices` is readable for `size` bytes during the call.
    unsafe {
        gl::BindBuffer(gl::ARRAY_BUFFER, buffer);
        gl::BufferData(
            gl::ARRAY_BUFFER,
            size,
            vertices.as_ptr().cast::<c_void>(),
            gl::STATIC_DRAW,
        );
        gl::BindBuffer(gl::ARRAY_BUFFER, 0);
    }
    check_error("upload_vertices");
    Ok(())
}

/// Binds a vertex buffer to `GL_ARRAY_BUFFER`; `0` unbinds it.
pub fn bind_array_buffer(buffer: u32) {
    // SAFETY: `GL_ARRAY_BUFFER` is a valid target and `buffer` is 0 or a name
    // created by this module.
    unsafe { gl::BindBuffer(gl::ARRAY_BUFFER, buffer) };
}

/// Deletes a vertex buffer created by [`create_vertex_buffer`].
pub fn delete_buffer(buffer: u32) {
    if buffer == 0 {
        return;
    }
    // SAFETY: the caller hands over a buffer name it will not use again.
    unsafe { gl::DeleteBuffers(1, ptr::from_ref(&buffer)) };
    LIVE_BUFFERS.fetch_sub(1, Ordering::Relaxed);
}

/// Creates an RGBA texture with the fixed sampling state of the 310M target:
/// `GL_NEAREST` filtering and `GL_REPEAT` wrapping, no mipmaps.
pub fn create_texture(width: u32, height: u32, rgba: &[u8]) -> Result<u32, GlError> {
    sampled_texture(width, height, rgba, gl::NEAREST, gl::REPEAT)
}

/// Creates the RGBA texture of one cached line of text (`7a-1`).
///
/// Same size check and 310M filtering as [`create_texture`], but
/// `GL_CLAMP_TO_EDGE` wrapping: a text quad samples `0..1` exactly once and
/// must never repeat the edge texel into a visible stripe. `GL_NEAREST` keeps
/// the glyphs pixel-exact because the quad is drawn at the font's own pixel
/// size (the orthographic projection is 1:1), so no resampling happens at all —
/// confirmed on the `gl-smoke` screenshot of the CI job.
pub fn create_text_texture(width: u32, height: u32, rgba: &[u8]) -> Result<u32, GlError> {
    sampled_texture(width, height, rgba, gl::NEAREST, gl::CLAMP_TO_EDGE)
}

/// Creates the smoothly filtered, repeating RGBA texture of the first-person
/// detail: it is seen at one fixed distance, so it needs no mipmaps.
pub fn create_smooth_texture(width: u32, height: u32, rgba: &[u8]) -> Result<u32, GlError> {
    sampled_texture(width, height, rgba, gl::LINEAR, gl::REPEAT)
}

/// Uploads one RGBA texture with the given `filter` and `wrap` parameters.
fn sampled_texture(
    width: u32,
    height: u32,
    rgba: &[u8],
    filter: u32,
    wrap: u32,
) -> Result<u32, GlError> {
    let width = i32::try_from(width).map_err(|_| GlError::ObjectCreate)?;
    let height = i32::try_from(height).map_err(|_| GlError::ObjectCreate)?;
    let expected = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().map(|h| w * h * 4));
    if expected != Some(rgba.len()) {
        return Err(GlError::ObjectCreate);
    }
    let mut texture: u32 = 0;
    // SAFETY: `texture` is a valid out-pointer for one `GLuint`.
    unsafe { gl::GenTextures(1, ptr::from_mut(&mut texture)) };
    if texture == 0 {
        return Err(GlError::ObjectCreate);
    }
    LIVE_TEXTURES.fetch_add(1, Ordering::Relaxed);
    bind_texture(0, texture);
    // SAFETY: the texture is bound to unit 0 on `GL_TEXTURE_2D`; `rgba` is
    // readable for `width * height * 4` bytes, which the check above proves,
    // and the parameters are the constants of `sistemas/01` §4.
    unsafe {
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, filter.cast_signed());
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, filter.cast_signed());
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, wrap.cast_signed());
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, wrap.cast_signed());
        gl::TexImage2D(
            gl::TEXTURE_2D,
            0,
            gl::RGBA.cast_signed(),
            width,
            height,
            0,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            rgba.as_ptr().cast::<c_void>(),
        );
    }
    check_error("sampled_texture");
    Ok(texture)
}

/// `GL_LUMINANCE`, which the bindings of the core profile leave out.
const LUMINANCE: u32 = 0x1909;

/// Uploads one single-channel texture, linear and clamped at its edges.
pub fn create_luminance_texture(width: u32, height: u32, texels: &[u8]) -> Result<u32, GlError> {
    let width = i32::try_from(width).map_err(|_| GlError::ObjectCreate)?;
    let height = i32::try_from(height).map_err(|_| GlError::ObjectCreate)?;
    let expected = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().map(|h| w * h));
    if expected != Some(texels.len()) {
        return Err(GlError::ObjectCreate);
    }
    let mut texture: u32 = 0;
    // SAFETY: `texture` is a valid out-pointer for one `GLuint`.
    unsafe { gl::GenTextures(1, ptr::from_mut(&mut texture)) };
    if texture == 0 {
        return Err(GlError::ObjectCreate);
    }
    LIVE_TEXTURES.fetch_add(1, Ordering::Relaxed);
    bind_texture(0, texture);
    // SAFETY: the texture is bound to unit 0; `texels` holds `width * height`
    // bytes, checked above, and rows of one byte need no padding.
    unsafe {
        gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
        gl::TexParameteri(
            gl::TEXTURE_2D,
            gl::TEXTURE_MIN_FILTER,
            gl::LINEAR.cast_signed(),
        );
        gl::TexParameteri(
            gl::TEXTURE_2D,
            gl::TEXTURE_MAG_FILTER,
            gl::LINEAR.cast_signed(),
        );
        gl::TexParameteri(
            gl::TEXTURE_2D,
            gl::TEXTURE_WRAP_S,
            gl::CLAMP_TO_EDGE.cast_signed(),
        );
        gl::TexParameteri(
            gl::TEXTURE_2D,
            gl::TEXTURE_WRAP_T,
            gl::CLAMP_TO_EDGE.cast_signed(),
        );
        gl::TexImage2D(
            gl::TEXTURE_2D,
            0,
            LUMINANCE.cast_signed(),
            width,
            height,
            0,
            LUMINANCE,
            gl::UNSIGNED_BYTE,
            texels.as_ptr().cast::<c_void>(),
        );
        gl::PixelStorei(gl::UNPACK_ALIGNMENT, 4);
    }
    check_error("create_luminance_texture");
    Ok(texture)
}

/// Binds `texture` to a texture unit for the next draw.
pub fn bind_texture(unit: u32, texture: u32) {
    // SAFETY: `GL_TEXTURE0 + unit` is a valid texture unit as long as the
    // implementation exposes it; the renderer only uses unit 0.
    unsafe {
        gl::ActiveTexture(gl::TEXTURE0 + unit);
        gl::BindTexture(gl::TEXTURE_2D, texture);
    }
}

/// Deletes a texture created by [`create_texture`].
pub fn delete_texture(texture: u32) {
    if texture == 0 {
        return;
    }
    // SAFETY: the caller hands over a texture name it will not use again.
    unsafe { gl::DeleteTextures(1, ptr::from_ref(&texture)) };
    LIVE_TEXTURES.fetch_sub(1, Ordering::Relaxed);
}

/// Looks up a shader attribute; `-1` means the shader does not use it.
#[must_use]
pub fn attribute_location(program: u32, name: &CStr) -> i32 {
    // SAFETY: `program` is a live program name and `name` is NUL-terminated.
    unsafe { gl::GetAttribLocation(program, name.as_ptr()) }
}

/// Looks up a program uniform; `-1` means the shader does not use it.
#[must_use]
pub fn uniform_location(program: u32, name: &CStr) -> i32 {
    // SAFETY: `program` is a live program name and `name` is NUL-terminated.
    unsafe { gl::GetUniformLocation(program, name.as_ptr()) }
}

/// Points one attribute at a field of [`MapVertex`] and enables the array.
///
/// `offset` is a field offset of the 32-byte `MapVertex`, so the pointer stays
/// inside every vertex of the buffer; a location of `-1` (the shader optimised
/// the attribute away) is a no-op, as in the legacy renderer.
pub fn enable_map_vertex_attribute(location: i32, components: i32, offset: usize) {
    enable_interleaved_vertex_attribute(location, components, size_of::<MapVertex>(), offset);
}

/// Points one attribute at a tightly packed array of `f32`, offset 0.
///
/// Same contract as [`enable_map_vertex_attribute`] for the unit quad of the
/// interface (`7a-1`), which has no per-vertex structure of its own.
pub fn enable_float_vertex_attribute(location: i32, components: i32, stride_bytes: usize) {
    enable_interleaved_vertex_attribute(location, components, stride_bytes, 0);
}

/// Points one attribute at `offset_bytes` inside an interleaved vertex of
/// `stride_bytes` and enables the array (`7a-2`).
///
/// The 2D shape batch is one array of `x y r g b a` floats per vertex: the
/// position starts at byte 0 and the colour at byte 8, so both attributes read
/// the same buffer with an explicit offset.
pub fn enable_interleaved_vertex_attribute(
    location: i32,
    components: i32,
    stride_bytes: usize,
    offset_bytes: usize,
) {
    let Ok(index) = u32::try_from(location) else {
        return;
    };
    let stride = i32::try_from(stride_bytes).unwrap_or(0);
    // SAFETY: a buffer of `f32` data is bound; `stride` is the size of one
    // vertex and `offset_bytes` is a field offset inside it, so every read
    // stays inside the buffer. `GL_FLOAT` matches the type of every field.
    unsafe {
        gl::VertexAttribPointer(
            index,
            components,
            gl::FLOAT,
            gl::FALSE,
            stride,
            offset_bytes as *const c_void,
        );
        gl::EnableVertexAttribArray(index);
    }
}

/// Disables an attribute array enabled by [`enable_map_vertex_attribute`] or
/// [`enable_float_vertex_attribute`].
pub fn disable_vertex_attribute(location: i32) {
    let Ok(index) = u32::try_from(location) else {
        return;
    };
    // SAFETY: `index` was enabled by this module; disabling it again is legal.
    unsafe { gl::DisableVertexAttribArray(index) };
}

/// Disables an attribute array enabled by [`enable_map_vertex_attribute`].
pub fn disable_map_vertex_attribute(location: i32) {
    disable_vertex_attribute(location);
}

/// Selects a program; `0` unbinds the current one.
pub fn use_program(program: u32) {
    // SAFETY: `program` is 0 or a name created by this module.
    unsafe { gl::UseProgram(program) };
}

/// Uploads a column-major matrix to a `mat4` uniform.
pub fn set_matrix(location: i32, matrix: &[f32; 16]) {
    if location < 0 {
        return;
    }
    // SAFETY: `matrix` is 16 floats, the size of one `mat4`, and `location`
    // came from `uniform_location` on the program in use.
    unsafe { gl::UniformMatrix4fv(location, 1, gl::FALSE, matrix.as_ptr()) };
}

/// Uploads an array of column-major matrices to a `mat4[]` uniform.
pub fn set_matrices(location: i32, matrices: &[[f32; 16]]) {
    let Ok(count) = i32::try_from(matrices.len()) else {
        return;
    };
    if location < 0 || count == 0 {
        return;
    }
    // SAFETY: `matrices` is `count` contiguous 16-float matrices and
    // `location` is the first element of an array of at least that size.
    unsafe { gl::UniformMatrix4fv(location, count, gl::FALSE, matrices.as_ptr().cast::<f32>()) };
}

/// Sets a `float` uniform of the program in use.
pub fn set_float(location: i32, value: f32) {
    if location < 0 {
        return;
    }
    // SAFETY: `location` came from `uniform_location` on the program in use.
    unsafe { gl::Uniform1f(location, value) };
}

/// Uploads an integer to a `sampler2D`/`int` uniform.
pub fn set_int(location: i32, value: i32) {
    if location < 0 {
        return;
    }
    // SAFETY: `location` came from `uniform_location` on the program in use.
    unsafe { gl::Uniform1i(location, value) };
}

/// Uploads a four-component vector to a `vec4` uniform.
pub fn set_float4(location: i32, values: [f32; 4]) {
    if location < 0 {
        return;
    }
    // SAFETY: `location` came from `uniform_location` on the program in use.
    unsafe { gl::Uniform4f(location, values[0], values[1], values[2], values[3]) };
}

/// Sets the viewport and the clear colour of the frame.
pub fn begin_frame(width: u32, height: u32, clear_color: [f32; 4]) {
    let width = i32::try_from(width).unwrap_or(1).max(1);
    let height = i32::try_from(height).unwrap_or(1).max(1);
    // SAFETY: the viewport only needs non-negative sizes, which the `.max(1)`
    // guarantees.
    unsafe { gl::Viewport(0, 0, width, height) };
    // SAFETY: `glClearColor` takes four floats and `glClear` one bitmask.
    unsafe {
        gl::ClearColor(
            clear_color[0],
            clear_color[1],
            clear_color[2],
            clear_color[3],
        );
        gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
    }
}

/// Clears only the depth buffer, so the first-person weapon is drawn over the
/// world and never sinks into a wall.
pub fn clear_depth() {
    // SAFETY: `glClear` takes one bitmask of the GL 2.1 core.
    unsafe { gl::Clear(gl::DEPTH_BUFFER_BIT) };
}

/// Applies the fixed 3D state of the renderer: depth test and back-face
/// culling, both constant for every frame.
pub fn configure_3d_state() {
    // SAFETY: enabling a capability and setting the cull face are state-only
    // calls with constants of the GL 2.1 core.
    unsafe {
        gl::Enable(gl::DEPTH_TEST);
        gl::Enable(gl::CULL_FACE);
        gl::CullFace(gl::BACK);
    }
    check_error("configure_3d_state");
}

/// Selects the 2D state of the interface (`7a-1`): depth test and culling off,
/// source-alpha blending on.
///
/// GL 2.1 has no `glPushAttrib` in this project's path, so the previous state is
/// restored by [`restore_world_state`] instead of a stack: the interface is
/// always drawn between two world frames and never interleaved with them.
pub fn configure_text_state() {
    // SAFETY: capability toggles and one blend function are state-only calls of
    // the GL 2.1 core; `SRC_ALPHA`/`ONE_MINUS_SRC_ALPHA` is the usual glyph
    // blend, which keeps the antialiased edges of the TTF rasteriser.
    unsafe {
        gl::Disable(gl::DEPTH_TEST);
        gl::Disable(gl::CULL_FACE);
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    }
    check_error("configure_text_state");
}

/// Restores the 3D state after a batch of interface quads.
pub fn restore_world_state() {
    // SAFETY: disabling blending is a state-only call of the GL 2.1 core.
    unsafe { gl::Disable(gl::BLEND) };
    configure_3d_state();
}

/// Issues one `glDrawArrays(GL_TRIANGLES)` and counts it.
pub fn draw_arrays(first: i32, count: i32) {
    // SAFETY: the current program, the bound buffer and the enabled attribute
    // arrays describe `[first, first + count)` inside the buffer; the renderer
    // builds both from the same map.
    unsafe { gl::DrawArrays(gl::TRIANGLES, first, count) };
    DRAW_CALLS.fetch_add(1, Ordering::Relaxed);
}

/// Issues one `glDrawArrays(GL_TRIANGLE_STRIP)` and counts it.
///
/// The interface draws its unit quad this way (`7a-1`): four vertices, one draw
/// call, inside the 150-call budget of `AGENTS.md` §4.
pub fn draw_triangle_strip(first: i32, count: i32) {
    // SAFETY: the current program and the bound quad buffer describe
    // `[first, first + count)` as a strip; the text module owns both.
    unsafe { gl::DrawArrays(gl::TRIANGLE_STRIP, first, count) };
    DRAW_CALLS.fetch_add(1, Ordering::Relaxed);
}

/// Resets the draw-call counter of the current frame.
pub fn reset_draw_calls() {
    DRAW_CALLS.store(0, Ordering::Relaxed);
}

/// Number of `glDrawArrays` calls issued since [`reset_draw_calls`].
#[must_use]
pub fn draw_calls() -> u32 {
    DRAW_CALLS.load(Ordering::Relaxed)
}

/// Reads the current back buffer as tightly packed RGBA rows.
///
/// Used by the headless `gl-smoke` test to prove that the frame is not the
/// clear colour; it allocates, so it must never be called from the game loop.
pub fn read_rgba_pixels(width: u32, height: u32) -> Result<Vec<u8>, GlError> {
    let width_i = i32::try_from(width).map_err(|_| GlError::Readback)?;
    let height_i = i32::try_from(height).map_err(|_| GlError::Readback)?;
    let length = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(GlError::Readback)?;
    let mut pixels = vec![0_u8; length];
    // SAFETY: `pixels` is writable for `length` bytes, which is exactly
    // `width * height * 4` RGBA bytes; `PACK_ALIGNMENT` 1 makes the rows
    // tightly packed.
    unsafe {
        gl::PixelStorei(gl::PACK_ALIGNMENT, 1);
        gl::ReadPixels(
            0,
            0,
            width_i,
            height_i,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            pixels.as_mut_ptr().cast::<c_void>(),
        );
    }
    if pixels.len() != length {
        return Err(GlError::Readback);
    }
    check_error("read_rgba_pixels");
    Ok(pixels)
}

/// Snapshot of the GL object counters.
#[must_use]
pub fn live_objects() -> LiveObjects {
    LiveObjects {
        buffers: LIVE_BUFFERS.load(Ordering::Relaxed),
        textures: LIVE_TEXTURES.load(Ordering::Relaxed),
        programs: LIVE_PROGRAMS.load(Ordering::Relaxed),
        shaders: LIVE_SHADERS.load(Ordering::Relaxed),
    }
}

/// Drains `glGetError` in debug builds and logs whatever it finds.
fn check_error(context: &str) {
    if !cfg!(debug_assertions) {
        return;
    }
    // SAFETY: `glGetError` only clears and returns the error flag.
    let error = unsafe { gl::GetError() };
    if error != gl::NO_ERROR {
        log::error!("GL error 0x{error:04x} after {context}");
    }
}
