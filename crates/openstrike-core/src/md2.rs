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

//! Quake II MD2 model parser and animation selection (`14b-2`).
//!
//! The parser reads the little-endian MD2 v8 layout — header, skins, texture
//! coordinates, triangles and frames — with bounds-checked reads. Every
//! malformed input returns an [`Md2Error`]: no offset, count or index of the
//! file is trusted, and every array is capped by the `MD2_MAX_*` limits so an
//! arbitrary byte slice cannot allocate unbounded memory.
//!
//! MD2 coordinates use +X forward, +Y left and +Z up. [`md2_to_world`] maps
//! them to the game convention (+X right, +Y up, -Z forward) without changing
//! handedness. Frame scale and translation are validated (finite, positive
//! scale) before the byte vertices are decoded.
//!
//! Animation clips are the contiguous frame groups whose names share the
//! `idle`, `run`, `shoot` or `die` prefix (`idle0`/`idle1`, `run0` …). The
//! renderer asks [`Md2Model::frame_pose`] for the two frames and the blend
//! fraction of a 64 Hz tick; [`select_animation`] picks the clip from speed,
//! the shooting flag and health (`hp == 0` means dead). Nothing in the per-tick
//! path allocates.

// Whether an accessor is `const` is not part of the `14b-2` contract and the
// answer differs between nightlies, as in `fixed.rs`/`remote.rs`.
#![allow(clippy::missing_const_for_fn)]
// FMA rounds differently from the C baseline (`04_REFERENCIA_C99.md` §6).
#![allow(clippy::suboptimal_flops)]
// File bytes are small (bounded by `MD2_MAX_*`), so the conversions are exact.
#![allow(clippy::cast_precision_loss)]

use core::fmt;
use core::mem::size_of;

use crate::math::Vec3;

/// Magic of an MD2 file: `IDP2`.
pub const MD2_MAGIC: [u8; 4] = *b"IDP2";

/// Version of the MD2 format supported by this parser.
pub const MD2_VERSION: i32 = 8;

/// Size of the MD2 header in bytes.
pub const MD2_HEADER_SIZE: usize = 68;

/// Size of one frame header (`scale`, `translate`, `name`) in bytes.
pub const MD2_FRAME_HEADER_SIZE: usize = 40;

/// Size of one encoded frame vertex in bytes (x, y, z, normal index).
pub const MD2_VERTEX_SIZE: usize = 4;

/// Size of one triangle in bytes.
pub const MD2_TRIANGLE_SIZE: usize = 12;

/// Size of one texture coordinate in bytes.
pub const MD2_TEXCOORD_SIZE: usize = 4;

/// Size of one skin name in bytes.
pub const MD2_SKIN_NAME_SIZE: usize = 64;

/// Size of a frame name in bytes.
pub const MD2_FRAME_NAME_SIZE: usize = 16;

/// Number of standard MD2 normal vectors (indices `0..162`).
pub const MD2_NORMAL_COUNT: u8 = 162;

/// Maximum vertices of one model (310M budget; larger models are rejected).
pub const MD2_MAX_VERTICES: usize = 512;

/// Maximum triangles of one model (310M budget; larger models are rejected).
pub const MD2_MAX_TRIANGLES: usize = 1024;

/// Maximum frames of one model.
pub const MD2_MAX_FRAMES: usize = 128;

/// Maximum texture coordinates of one model.
pub const MD2_MAX_TEXCOORDS: usize = 1024;

/// Maximum skins of one model.
pub const MD2_MAX_SKINS: usize = 16;

/// Maximum `glcmds` entries accepted (not parsed, only bounds-checked).
pub const MD2_MAX_GLCMDS: usize = 65_536;

/// Speed above which a remote player shows the `run` animation, in units/s.
///
/// TUNING: the player walks at ~250 u/s and stops below a small dead band, so
/// 20 u/s distinguishes standing from moving without noise.
pub const MD2_RUN_SPEED_THRESHOLD: f32 = 20.0;

/// Ticks at 64 Hz of one `idle` frame (4 fps).
pub const MD2_IDLE_FRAME_TICKS: u32 = 16;

/// Ticks at 64 Hz of one `run` frame (~10.7 fps).
pub const MD2_RUN_FRAME_TICKS: u32 = 6;

/// Ticks at 64 Hz of one `shoot` frame (~12.8 fps).
pub const MD2_SHOOT_FRAME_TICKS: u32 = 5;

/// Ticks at 64 Hz of one `die` frame (8 fps).
pub const MD2_DIE_FRAME_TICKS: u32 = 8;

/// The four player animations of `14b-2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Md2Animation {
    /// Standing still.
    Idle,
    /// Moving above [`MD2_RUN_SPEED_THRESHOLD`].
    Run,
    /// Shooting (`shooting` flag set).
    Shoot,
    /// Dead (`hp == 0`); plays once and holds its last frame.
    Die,
}

impl Md2Animation {
    /// All animations in declaration order (index of [`Self::index`]).
    pub const ALL: [Self; 4] = [Self::Idle, Self::Run, Self::Shoot, Self::Die];

    /// Name prefix of the animation in the MD2 frame names.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Run => "run",
            Self::Shoot => "shoot",
            Self::Die => "die",
        }
    }

    /// Stable index in `0..4`.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Idle => 0,
            Self::Run => 1,
            Self::Shoot => 2,
            Self::Die => 3,
        }
    }

    /// Ticks at 64 Hz that one frame of this animation lasts.
    #[must_use]
    pub const fn frame_ticks(self) -> u32 {
        match self {
            Self::Idle => MD2_IDLE_FRAME_TICKS,
            Self::Run => MD2_RUN_FRAME_TICKS,
            Self::Shoot => MD2_SHOOT_FRAME_TICKS,
            Self::Die => MD2_DIE_FRAME_TICKS,
        }
    }

    /// Whether the animation wraps after its last frame.
    #[must_use]
    pub const fn looping(self) -> bool {
        !matches!(self, Self::Die)
    }
}

/// One normalised texture coordinate of the model.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Md2TexCoord {
    /// Horizontal coordinate, `s / skin_width`.
    pub u: f32,
    /// Vertical coordinate, `t / skin_height`.
    pub v: f32,
}

/// One triangle of the model: three vertex and three texture-coordinate
/// indices into the model frames and [`Md2Model::texcoords`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Md2Triangle {
    /// Vertex indices (`0..vertex_count`).
    pub vertices: [u16; 3],
    /// Texture-coordinate indices (`0..texcoord_count`).
    pub texcoords: [u16; 3],
}

/// One decoded vertex of a frame, already in game axes and world units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Md2FrameVertex {
    /// Position after applying the frame scale/translation and [`md2_to_world`].
    pub position: Vec3,
    /// Raw MD2 normal index (`0..162`).
    pub normal_index: u8,
}

/// One animation frame of the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Md2Frame {
    /// Raw 16-byte MD2 frame name (NUL padded).
    pub name: [u8; MD2_FRAME_NAME_SIZE],
    /// Decoded vertices in file order (`vertex_count` entries).
    pub vertices: Vec<Md2FrameVertex>,
}

impl Md2Frame {
    /// Frame name up to the first NUL byte, or `""` when it is not UTF-8.
    #[must_use]
    pub fn name(&self) -> &str {
        let end = self
            .name
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(self.name.len());
        core::str::from_utf8(&self.name[..end]).unwrap_or("")
    }
}

/// A contiguous group of frames of one animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Md2Clip {
    /// Index of the first frame in [`Md2Model::frames`].
    pub first_frame: u16,
    /// Number of frames in the clip (`>= 1`).
    pub frame_count: u16,
}

/// Two frames and the blend fraction of one 64 Hz tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Md2FramePose {
    /// Index of the frame being left.
    pub from: u16,
    /// Index of the frame being approached (`from` when holding a frame).
    pub to: u16,
    /// Linear blend in `[0, 1]` between `from` (0) and `to` (1).
    pub blend: f32,
}

/// Why an MD2 byte slice was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Md2Error {
    /// The slice ends before a required field.
    Truncated,
    /// The first four bytes are not `IDP2`.
    BadMagic,
    /// The version field is not [`MD2_VERSION`].
    UnsupportedVersion,
    /// A header value is negative, zero where forbidden or inconsistent.
    InvalidHeader,
    /// A frame scale is non-finite or not strictly positive, or a translate
    /// field is non-finite.
    InvalidScale,
    /// An offset or region points outside the file or past `offset_end`.
    InvalidOffset,
    /// `framesize` does not equal `40 + 4 * num_vertices`.
    InvalidFrameSize,
    /// A triangle index points outside the vertices or texture coordinates.
    InvalidIndex,
    /// A vertex normal index is `>= 162`.
    InvalidNormal,
    /// A count exceeds its `MD2_MAX_*` limit.
    LimitExceeded,
}

impl fmt::Display for Md2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Truncated => "the MD2 file is truncated",
            Self::BadMagic => "the MD2 magic is not IDP2",
            Self::UnsupportedVersion => "unsupported MD2 version",
            Self::InvalidHeader => "invalid MD2 header value",
            Self::InvalidScale => "invalid MD2 frame scale or translation",
            Self::InvalidOffset => "an MD2 offset points outside the file",
            Self::InvalidFrameSize => "the MD2 frame size does not match the vertices",
            Self::InvalidIndex => "an MD2 triangle index is out of range",
            Self::InvalidNormal => "an MD2 normal index is out of range",
            Self::LimitExceeded => "an MD2 count exceeds the model limit",
        };
        f.write_str(text)
    }
}

impl std::error::Error for Md2Error {}

/// Converts an MD2 position (+X forward, +Y left, +Z up) to game coordinates
/// (+X right, +Y up, -Z forward), preserving handedness.
#[inline]
#[must_use]
pub const fn md2_to_world(position: Vec3) -> Vec3 {
    Vec3::new(-position.y, position.z, -position.x)
}

/// Picks the animation of a remote player from speed, shooting and health.
///
/// The order is dead (`hp == 0`) → shoot → run → idle. A non-finite or negative
/// speed counts as standing still.
#[inline]
#[must_use]
pub fn select_animation(speed: f32, shooting: bool, hp: u8) -> Md2Animation {
    if hp == 0 {
        Md2Animation::Die
    } else if shooting {
        Md2Animation::Shoot
    } else if speed.is_finite() && speed > MD2_RUN_SPEED_THRESHOLD {
        Md2Animation::Run
    } else {
        Md2Animation::Idle
    }
}

/// A parsed MD2 model: texture coordinates, triangles, decoded frames and the
/// four animation clips of the game.
#[derive(Clone, Debug, PartialEq)]
pub struct Md2Model {
    skin_width: u16,
    skin_height: u16,
    vertex_count: usize,
    texcoords: Vec<Md2TexCoord>,
    triangles: Vec<Md2Triangle>,
    frames: Vec<Md2Frame>,
    clips: [Option<Md2Clip>; 4],
}

impl Md2Model {
    /// Parses an MD2 v8 byte slice.
    ///
    /// Every read is bounds-checked and every count is capped by the
    /// `MD2_MAX_*` constants; malformed input returns an [`Md2Error`] and
    /// never panics.
    pub fn parse(bytes: &[u8]) -> Result<Self, Md2Error> {
        let magic = bytes.get(..4).ok_or(Md2Error::Truncated)?;
        if magic != MD2_MAGIC {
            return Err(Md2Error::BadMagic);
        }
        let version = read_i32(bytes, 4)?;
        if version != MD2_VERSION {
            return Err(Md2Error::UnsupportedVersion);
        }

        let skin_width = positive_u16(read_i32(bytes, 8)?)?;
        let skin_height = positive_u16(read_i32(bytes, 12)?)?;
        let frame_size = read_i32(bytes, 16)?;
        if frame_size < 0 {
            return Err(Md2Error::InvalidFrameSize);
        }
        let num_skins = count_field(read_i32(bytes, 20)?, MD2_MAX_SKINS)?;
        let num_vertices = count_field(read_i32(bytes, 24)?, MD2_MAX_VERTICES)?;
        let num_texcoords = count_field(read_i32(bytes, 28)?, MD2_MAX_TEXCOORDS)?;
        let num_triangles = count_field(read_i32(bytes, 32)?, MD2_MAX_TRIANGLES)?;
        let num_glcmds = count_field(read_i32(bytes, 36)?, MD2_MAX_GLCMDS)?;
        let num_frames = count_field(read_i32(bytes, 40)?, MD2_MAX_FRAMES)?;

        if num_vertices == 0 || num_texcoords == 0 || num_triangles == 0 || num_frames == 0 {
            return Err(Md2Error::InvalidHeader);
        }

        let expected_frame_size = MD2_FRAME_HEADER_SIZE
            .checked_add(num_vertices * MD2_VERTEX_SIZE)
            .ok_or(Md2Error::InvalidFrameSize)?;
        let expected_frame_size_i32 =
            i32::try_from(expected_frame_size).map_err(|_| Md2Error::InvalidFrameSize)?;
        if frame_size != expected_frame_size_i32 {
            return Err(Md2Error::InvalidFrameSize);
        }

        let offset_end = offset_field(bytes, 64)?;
        if offset_end < MD2_HEADER_SIZE || offset_end > bytes.len() {
            return Err(Md2Error::InvalidOffset);
        }
        let available = offset_end.min(bytes.len());

        optional_region(
            read_i32(bytes, 44)?,
            MD2_SKIN_NAME_SIZE,
            num_skins,
            available,
        )?;
        let offset_texcoords = region(
            read_i32(bytes, 48)?,
            MD2_TEXCOORD_SIZE,
            num_texcoords,
            available,
        )?;
        let offset_triangles = region(
            read_i32(bytes, 52)?,
            MD2_TRIANGLE_SIZE,
            num_triangles,
            available,
        )?;
        let offset_frames = region(
            read_i32(bytes, 56)?,
            expected_frame_size,
            num_frames,
            available,
        )?;
        if num_glcmds > 0 {
            region(read_i32(bytes, 60)?, 4, num_glcmds, available)?;
        }

        let texcoords = parse_texcoords(
            bytes,
            offset_texcoords,
            num_texcoords,
            skin_width,
            skin_height,
        )?;
        let triangles = parse_triangles(
            bytes,
            offset_triangles,
            num_triangles,
            num_vertices,
            num_texcoords,
        )?;
        let frames = parse_frames(
            bytes,
            offset_frames,
            expected_frame_size,
            num_frames,
            num_vertices,
        )?;
        let clips = collect_clips(&frames)?;

        Ok(Self {
            skin_width,
            skin_height,
            vertex_count: num_vertices,
            texcoords,
            triangles,
            frames,
            clips,
        })
    }

    /// Skin size of the model in pixels.
    #[must_use]
    pub const fn skin_size(&self) -> (u16, u16) {
        (self.skin_width, self.skin_height)
    }

    /// Number of vertices of every frame.
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.vertex_count
    }

    /// Texture coordinates parsed from the file.
    #[must_use]
    pub fn texcoords(&self) -> &[Md2TexCoord] {
        &self.texcoords
    }

    /// Triangles parsed from the file.
    #[must_use]
    pub fn triangles(&self) -> &[Md2Triangle] {
        &self.triangles
    }

    /// Decoded animation frames in file order.
    #[must_use]
    pub fn frames(&self) -> &[Md2Frame] {
        &self.frames
    }

    /// Clip of an animation, or `None` when the model has no frames for it.
    #[must_use]
    pub fn clip(&self, animation: Md2Animation) -> Option<Md2Clip> {
        self.clips.get(animation.index()).copied().flatten()
    }

    /// True when all four game animations (idle, run, shoot, die) are present.
    #[must_use]
    pub fn has_all_animations(&self) -> bool {
        Md2Animation::ALL
            .iter()
            .all(|animation| self.clip(*animation).is_some())
    }

    /// Two-frame pose of `animation` at 64 Hz `tick`, or `None` without a clip.
    ///
    /// Looping clips blend the last frame into the first; `Die` plays once and
    /// holds its last frame. A wrap of `tick` keeps the phase continuous.
    #[must_use]
    pub fn frame_pose(&self, animation: Md2Animation, tick: u32) -> Option<Md2FramePose> {
        let clip = self.clip(animation)?;
        let count = usize::from(clip.frame_count);
        let first = usize::from(clip.first_frame);
        if count == 0 || first + count > self.frames.len() {
            return None;
        }
        let ticks = animation.frame_ticks().max(1);
        let raw = tick / ticks;
        let phase = tick % ticks;
        let (local_from, local_to, blend) = if count == 1 {
            (0_usize, 0_usize, 0.0_f32)
        } else if animation.looping() {
            let count_u32 = u32::try_from(count).ok()?;
            let from = usize::try_from(raw % count_u32).ok()?;
            let to = (from + 1) % count;
            let blend = phase as f32 / ticks as f32;
            (from, to, blend)
        } else {
            let last = count - 1;
            let from = usize::try_from(raw.min(u32::try_from(last).ok()?)).ok()?;
            if from == last {
                (from, from, 0.0_f32)
            } else {
                let blend = phase as f32 / ticks as f32;
                (from, from + 1, blend)
            }
        };
        Some(Md2FramePose {
            from: u16::try_from(first + local_from).ok()?,
            to: u16::try_from(first + local_to).ok()?,
            blend,
        })
    }

    /// Approximate heap memory owned by the model on the CPU, in bytes.
    #[must_use]
    pub fn estimated_bytes(&self) -> usize {
        let frames: usize = self
            .frames
            .iter()
            .map(|frame| size_of::<Md2Frame>() + frame.vertices.len() * size_of::<Md2FrameVertex>())
            .sum();
        size_of::<Self>()
            + self.texcoords.len() * size_of::<Md2TexCoord>()
            + self.triangles.len() * size_of::<Md2Triangle>()
            + frames
    }
}

fn positive_u16(value: i32) -> Result<u16, Md2Error> {
    if value <= 0 || value > 4096 {
        return Err(Md2Error::InvalidHeader);
    }
    u16::try_from(value).map_err(|_| Md2Error::InvalidHeader)
}

fn count_field(value: i32, limit: usize) -> Result<usize, Md2Error> {
    if value < 0 {
        return Err(Md2Error::InvalidHeader);
    }
    let count = usize::try_from(value).map_err(|_| Md2Error::InvalidHeader)?;
    if count > limit {
        return Err(Md2Error::LimitExceeded);
    }
    Ok(count)
}

fn offset_field(bytes: &[u8], at: usize) -> Result<usize, Md2Error> {
    let value = read_i32(bytes, at)?;
    if value < 0 {
        return Err(Md2Error::InvalidOffset);
    }
    usize::try_from(value).map_err(|_| Md2Error::InvalidOffset)
}

fn region(
    offset: i32,
    element_size: usize,
    count: usize,
    available: usize,
) -> Result<usize, Md2Error> {
    if offset < 0 {
        return Err(Md2Error::InvalidOffset);
    }
    let offset = usize::try_from(offset).map_err(|_| Md2Error::InvalidOffset)?;
    let length = element_size
        .checked_mul(count)
        .ok_or(Md2Error::InvalidOffset)?;
    let end = offset.checked_add(length).ok_or(Md2Error::InvalidOffset)?;
    if end > available {
        return Err(Md2Error::InvalidOffset);
    }
    Ok(offset)
}

fn optional_region(
    offset: i32,
    element_size: usize,
    count: usize,
    available: usize,
) -> Result<usize, Md2Error> {
    if count == 0 {
        if offset < 0 {
            return Err(Md2Error::InvalidOffset);
        }
        let offset = usize::try_from(offset).map_err(|_| Md2Error::InvalidOffset)?;
        if offset > available {
            return Err(Md2Error::InvalidOffset);
        }
        return Ok(offset);
    }
    region(offset, element_size, count, available)
}

fn read_i32(bytes: &[u8], at: usize) -> Result<i32, Md2Error> {
    let raw = read_array::<4>(bytes, at)?;
    Ok(i32::from_le_bytes(raw))
}

fn read_i16(bytes: &[u8], at: usize) -> Result<i16, Md2Error> {
    let raw = read_array::<2>(bytes, at)?;
    Ok(i16::from_le_bytes(raw))
}

fn read_f32(bytes: &[u8], at: usize) -> Result<f32, Md2Error> {
    let raw = read_array::<4>(bytes, at)?;
    Ok(f32::from_le_bytes(raw))
}

fn read_array<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N], Md2Error> {
    let end = at.checked_add(N).ok_or(Md2Error::Truncated)?;
    let slice = bytes.get(at..end).ok_or(Md2Error::Truncated)?;
    slice.try_into().map_err(|_| Md2Error::Truncated)
}

fn parse_texcoords(
    bytes: &[u8],
    offset: usize,
    count: usize,
    skin_width: u16,
    skin_height: u16,
) -> Result<Vec<Md2TexCoord>, Md2Error> {
    let width = f32::from(skin_width);
    let height = f32::from(skin_height);
    (0..count)
        .map(|index| {
            let at = offset + index * MD2_TEXCOORD_SIZE;
            let s = read_i16(bytes, at)?;
            let t = read_i16(bytes, at + 2)?;
            Ok(Md2TexCoord {
                u: f32::from(s) / width,
                v: f32::from(t) / height,
            })
        })
        .collect()
}

fn parse_triangles(
    bytes: &[u8],
    offset: usize,
    count: usize,
    num_vertices: usize,
    num_texcoords: usize,
) -> Result<Vec<Md2Triangle>, Md2Error> {
    let mut triangles = vec![Md2Triangle::default(); count];
    for (index, slot) in triangles.iter_mut().enumerate() {
        let at = offset + index * MD2_TRIANGLE_SIZE;
        let mut vertices = [0_u16; 3];
        let mut texcoords = [0_u16; 3];
        for (slot_index, vertex) in vertices.iter_mut().enumerate() {
            let raw = read_array::<2>(bytes, at + slot_index * 2)?;
            let value = u16::from_le_bytes(raw);
            if usize::from(value) >= num_vertices {
                return Err(Md2Error::InvalidIndex);
            }
            *vertex = value;
        }
        for (slot_index, texcoord) in texcoords.iter_mut().enumerate() {
            let raw = read_array::<2>(bytes, at + 6 + slot_index * 2)?;
            let value = u16::from_le_bytes(raw);
            if usize::from(value) >= num_texcoords {
                return Err(Md2Error::InvalidIndex);
            }
            *texcoord = value;
        }
        *slot = Md2Triangle {
            vertices,
            texcoords,
        };
    }
    Ok(triangles)
}

fn parse_frames(
    bytes: &[u8],
    offset: usize,
    frame_size: usize,
    count: usize,
    num_vertices: usize,
) -> Result<Vec<Md2Frame>, Md2Error> {
    let mut frames = vec![
        Md2Frame {
            name: [0_u8; MD2_FRAME_NAME_SIZE],
            vertices: Vec::new(),
        };
        count
    ];
    for (frame_index, frame) in frames.iter_mut().enumerate() {
        let base = offset + frame_index * frame_size;
        let scale = [
            read_f32(bytes, base)?,
            read_f32(bytes, base + 4)?,
            read_f32(bytes, base + 8)?,
        ];
        let translate = [
            read_f32(bytes, base + 12)?,
            read_f32(bytes, base + 16)?,
            read_f32(bytes, base + 20)?,
        ];
        if !valid_scale(scale) || !translate.iter().all(|value| value.is_finite()) {
            return Err(Md2Error::InvalidScale);
        }
        let name = read_array::<MD2_FRAME_NAME_SIZE>(bytes, base + 24)?;
        let vertex_base = base + MD2_FRAME_HEADER_SIZE;
        let vertices = (0..num_vertices)
            .map(|vertex_index| {
                let raw = read_array::<MD2_VERTEX_SIZE>(bytes, vertex_base + vertex_index * 4)?;
                if raw[3] >= MD2_NORMAL_COUNT {
                    return Err(Md2Error::InvalidNormal);
                }
                let local = Vec3::new(
                    scale[0] * f32::from(raw[0]) + translate[0],
                    scale[1] * f32::from(raw[1]) + translate[1],
                    scale[2] * f32::from(raw[2]) + translate[2],
                );
                Ok(Md2FrameVertex {
                    position: md2_to_world(local),
                    normal_index: raw[3],
                })
            })
            .collect::<Result<Vec<_>, Md2Error>>()?;
        *frame = Md2Frame { name, vertices };
    }
    Ok(frames)
}

fn valid_scale(scale: [f32; 3]) -> bool {
    scale.iter().all(|value| value.is_finite() && *value > 0.0)
}

fn collect_clips(frames: &[Md2Frame]) -> Result<[Option<Md2Clip>; 4], Md2Error> {
    let mut clips = [None; 4];
    let mut current: Option<(Md2Animation, usize, usize)> = None;
    for (index, frame) in frames.iter().enumerate() {
        let frame_name = frame.name();
        if frame_name.is_empty() {
            // Some exporters leave the name of every frame after the first one
            // empty: keep the current animation run going.
            if let Some((_, _, len)) = current.as_mut() {
                *len += 1;
            }
            continue;
        }
        let Some(animation) = animation_for_name(frame_name.as_bytes()) else {
            finish_clip(&mut clips, current)?;
            current = None;
            continue;
        };
        let continue_run = matches!(current, Some((active, _, _)) if active == animation);
        if continue_run {
            if let Some((_, _, len)) = current.as_mut() {
                *len += 1;
            }
        } else {
            finish_clip(&mut clips, current)?;
            current = Some((animation, index, 1));
        }
    }
    finish_clip(&mut clips, current)?;
    Ok(clips)
}

fn finish_clip(
    clips: &mut [Option<Md2Clip>; 4],
    current: Option<(Md2Animation, usize, usize)>,
) -> Result<(), Md2Error> {
    let Some((animation, start, len)) = current else {
        return Ok(());
    };
    let slot = clips
        .get_mut(animation.index())
        .ok_or(Md2Error::InvalidHeader)?;
    if slot.is_none() {
        *slot = Some(Md2Clip {
            first_frame: u16::try_from(start).map_err(|_| Md2Error::InvalidHeader)?,
            frame_count: u16::try_from(len).map_err(|_| Md2Error::InvalidHeader)?,
        });
    }
    Ok(())
}

fn animation_for_name(text: &[u8]) -> Option<Md2Animation> {
    if text.is_empty() {
        return None;
    }
    let cut = text
        .iter()
        .position(u8::is_ascii_digit)
        .unwrap_or(text.len());
    let prefix = text.get(..cut)?;
    if prefix.eq_ignore_ascii_case(b"idle") || prefix.eq_ignore_ascii_case(b"stand") {
        Some(Md2Animation::Idle)
    } else if prefix.eq_ignore_ascii_case(b"run") {
        Some(Md2Animation::Run)
    } else if prefix.eq_ignore_ascii_case(b"shoot") {
        Some(Md2Animation::Shoot)
    } else if prefix.eq_ignore_ascii_case(b"die") {
        Some(Md2Animation::Die)
    } else {
        None
    }
}
