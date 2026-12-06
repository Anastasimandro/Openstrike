// Copyright (c) 2026 OpenStrike Project
// textures.rs is part of OpenStrike.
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

//! GL textures and the material table (`M-7`).
//!
//! The behaviour is the one recorded for the legacy `2b` build
//! (`sistemas/01` §4): index 0 is a visible 64×64 checkerboard, `load_for_map`
//! registers the unique names of the faces and then uploads `<name>.png` from
//! `assets/textures/`, a missing or oversized file keeps the fallback with a
//! warning, and nothing ever crashes. Only PNG is supported (`D-35`).
//!
//! The name → index table is split out of the GL side ([`MaterialTable`]) so
//! the mapping and the fallback rule are unit-tested without a context.

// Whether an accessor is `const` is not part of the `M-7` contract and the
// answer differs between nightlies, as in `openstrike-core/src/map/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;

use openstrike_core::fixed::FixedStr;
use openstrike_core::map::{Map, MAP_MAX_TEX_NAME};

use crate::platform::gl;

/// Maximum number of simultaneous materials (`TEXTURAS_MAX_MATERIALES`).
pub const MAX_MATERIALS: usize = 64;

/// Index of the visible checkerboard fallback (`TEXTURA_FALLBACK_IDX`).
pub const FALLBACK_INDEX: usize = 0;

/// Largest texture side the 310M accepts; a bigger PNG keeps the fallback.
pub const MAX_TEXTURE_SIZE: u32 = 512;

/// Side of the procedural checkerboard fallback in pixels.
pub const FALLBACK_SIZE: u32 = 64;

/// Number of bytes of the procedural fallback (`FALLBACK_SIZE² × RGBA`).
pub const FALLBACK_BYTES: usize = (FALLBACK_SIZE as usize) * (FALLBACK_SIZE as usize) * 4;

/// Folder where the map texture names are resolved.
pub const TEXTURE_DIR: &str = "assets/textures/";

/// The material table is full: the extra name keeps the fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableFull;

impl fmt::Display for TableFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the material table already holds {MAX_MATERIALS} materials"
        )
    }
}

impl std::error::Error for TableFull {}

/// A texture that cannot be used.
#[derive(Debug)]
pub enum TextureError {
    /// The GL side rejected a texture.
    Gl(gl::GlError),
    /// The file does not exist or cannot be read.
    Missing(String),
    /// The bytes are not a PNG the `image` crate can decode.
    Decode(String),
    /// The image exceeds [`MAX_TEXTURE_SIZE`].
    TooLarge {
        /// Path of the offending PNG.
        path: String,
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
    },
}

impl fmt::Display for TextureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gl(error) => write!(f, "GL texture error: {error}"),
            Self::Missing(path) => write!(f, "texture '{path}' is missing"),
            Self::Decode(path) => write!(f, "texture '{path}' is not a decodable PNG"),
            Self::TooLarge { path, width, height } => write!(
                f,
                "texture '{path}' is {width}x{height}, larger than {MAX_TEXTURE_SIZE}x{MAX_TEXTURE_SIZE}"
            ),
        }
    }
}

impl std::error::Error for TextureError {}

impl From<gl::GlError> for TextureError {
    fn from(error: gl::GlError) -> Self {
        Self::Gl(error)
    }
}

/// A decoded PNG ready for `glTexImage2D`.
pub struct DecodedImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Tightly packed RGBA rows, already flipped to the GL origin.
    pub rgba: Vec<u8>,
}

impl fmt::Debug for DecodedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecodedImage")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bytes", &self.rgba.len())
            .finish_non_exhaustive()
    }
}

/// Decodes one PNG into flipped RGBA, enforcing the 512×512 limit.
///
/// The CPU buffer is returned so the caller can upload and drop it: nothing
/// keeps the decoded image alive after `glTexImage2D` returns.
pub fn decode_png(path: &str) -> Result<DecodedImage, TextureError> {
    let bytes = std::fs::read(path).map_err(|_| TextureError::Missing(path.to_owned()))?;
    let image =
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).map_err(|error| {
            log::warn!("texture '{path}' is not a decodable PNG: {error}");
            TextureError::Decode(path.to_owned())
        })?;
    // GL's origin is bottom-left, PNG's is top-left (`05_REFERENCIA_LIBS.md` §5).
    let flipped = image.flipv().into_rgba8();
    let (width, height) = flipped.dimensions();
    if width > MAX_TEXTURE_SIZE || height > MAX_TEXTURE_SIZE {
        return Err(TextureError::TooLarge {
            path: path.to_owned(),
            width,
            height,
        });
    }
    Ok(DecodedImage {
        width,
        height,
        rgba: flipped.into_raw(),
    })
}

/// Texture name → material index, without any GL object.
///
/// Index [`FALLBACK_INDEX`] is reserved for the checkerboard; real materials
/// start at 1, in first-appearance order, exactly like the legacy
/// `buscar_o_crear_material`.
pub struct MaterialTable {
    names: [FixedStr<MAP_MAX_TEX_NAME>; MAX_MATERIALS],
    count: usize,
}

impl MaterialTable {
    /// An empty table: no fallback, no material.
    #[must_use]
    pub fn new() -> Self {
        Self {
            names: [FixedStr::new(); MAX_MATERIALS],
            count: 0,
        }
    }

    /// A table whose index 0 is the fallback material.
    #[must_use]
    pub fn with_fallback() -> Self {
        let mut table = Self::new();
        // Cannot fail on an empty table; the fallback name is always index 0.
        let _ = table.register("fallback_checkerboard");
        table
    }

    /// Number of registered entries, fallback included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.count
    }

    /// `true` when nothing is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Registers `name` and returns its index, or the existing index.
    ///
    /// Returns [`TableFull`] when [`MAX_MATERIALS`] entries exist already; the
    /// caller warns and uses the fallback, as the legacy code did.
    pub fn register(&mut self, name: &str) -> Result<usize, TableFull> {
        if name.is_empty() {
            return Ok(FALLBACK_INDEX);
        }
        if let Some(index) = self.existing(name) {
            return Ok(index);
        }
        if self.count >= MAX_MATERIALS {
            return Err(TableFull);
        }
        let index = self.count;
        self.names[index] = FixedStr::from_text(name);
        self.count += 1;
        Ok(index)
    }

    /// Index of `name`, or [`FALLBACK_INDEX`] when it is empty or unknown.
    #[must_use]
    pub fn index_by_name(&self, name: &str) -> usize {
        self.existing(name).unwrap_or(FALLBACK_INDEX)
    }

    /// The name registered at `index`.
    #[must_use]
    pub fn name(&self, index: usize) -> Option<&str> {
        if index < self.count {
            Some(self.names[index].as_str())
        } else {
            None
        }
    }

    /// Forgets every material except the fallback.
    pub fn clear_real(&mut self) {
        self.count = self.count.min(1);
    }

    fn existing(&self, name: &str) -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        (0..self.count).find(|index| self.names[*index].as_str() == name)
    }
}

impl Default for MaterialTable {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for MaterialTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MaterialTable")
            .field("count", &self.count)
            .finish_non_exhaustive()
    }
}

/// The GL textures of the current map, plus the table that names them.
pub struct Textures {
    table: MaterialTable,
    ids: [u32; MAX_MATERIALS],
    sizes: [(u32, u32); MAX_MATERIALS],
}

impl Textures {
    /// Creates the checkerboard fallback at index 0.
    ///
    /// Must run after the GL context exists and after `load_gl`.
    pub fn new() -> Result<Self, TextureError> {
        let mut textures = Self {
            table: MaterialTable::with_fallback(),
            ids: [0; MAX_MATERIALS],
            sizes: [(0, 0); MAX_MATERIALS],
        };
        let pixels = checkerboard_rgba();
        let id = gl::create_texture(FALLBACK_SIZE, FALLBACK_SIZE, &pixels)?;
        textures.ids[FALLBACK_INDEX] = id;
        textures.sizes[FALLBACK_INDEX] = (FALLBACK_SIZE, FALLBACK_SIZE);
        Ok(textures)
    }

    /// Registers the materials of `map` and uploads their PNGs.
    ///
    /// A missing, undecodable or oversized PNG, a map with more than
    /// [`MAX_MATERIALS`] materials: all of them log a warning and keep the
    /// fallback. Only a GL failure of the fallback itself is an error.
    pub fn load_for_map(&mut self, map: &Map) -> Result<(), TextureError> {
        self.release_real_materials();
        for face in map.faces() {
            let name = face.texture.as_str();
            if let Err(full) = self.table.register(name) {
                log::warn!("texture '{name}': {full}; keeping the fallback");
            }
        }
        for index in 1..self.table.len() {
            let Some(name) = self.table.name(index) else {
                continue;
            };
            let path = format!("{TEXTURE_DIR}{name}.png");
            match Self::upload(&path) {
                Ok((id, width, height)) => {
                    self.ids[index] = id;
                    self.sizes[index] = (width, height);
                    log::info!("texture '{name}' loaded ({width}x{height}) from {path}");
                }
                Err(error) => {
                    log::warn!("{error}; using the checkerboard fallback");
                    self.ids[index] = self.ids[FALLBACK_INDEX];
                    self.sizes[index] = self.sizes[FALLBACK_INDEX];
                }
            }
        }
        Ok(())
    }

    fn upload(path: &str) -> Result<(u32, u32, u32), TextureError> {
        let decoded = decode_png(path)?;
        let id = gl::create_texture(decoded.width, decoded.height, &decoded.rgba)?;
        Ok((id, decoded.width, decoded.height))
    }

    fn release_real_materials(&mut self) {
        let fallback = self.ids[FALLBACK_INDEX];
        let count = self.table.len();
        for (id, size) in self.ids[1..count]
            .iter_mut()
            .zip(self.sizes[1..count].iter_mut())
        {
            let texture = std::mem::replace(id, 0);
            if texture != 0 && texture != fallback {
                gl::delete_texture(texture);
            }
            *size = (0, 0);
        }
        self.table.clear_real();
    }

    /// Index of `name`, or [`FALLBACK_INDEX`] when the map does not use it.
    #[must_use]
    pub fn index_by_name(&self, name: &str) -> usize {
        self.table.index_by_name(name)
    }

    /// Binds the texture of `index` to unit 0; out-of-range indices fall back.
    pub fn bind(&self, index: usize) {
        let id = if index < self.table.len() && self.ids[index] != 0 {
            self.ids[index]
        } else {
            self.ids[FALLBACK_INDEX]
        };
        gl::bind_texture(0, id);
    }

    /// Number of table entries, fallback included.
    #[must_use]
    pub fn material_count(&self) -> usize {
        self.table.len()
    }

    /// Registered name at `index`.
    #[must_use]
    pub fn material_name(&self, index: usize) -> Option<&str> {
        self.table.name(index)
    }

    /// Size of the texture at `index`, when it has one.
    #[must_use]
    pub fn size(&self, index: usize) -> Option<(u32, u32)> {
        (index < self.table.len()).then(|| self.sizes[index])
    }
}

impl fmt::Debug for Textures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Textures")
            .field("materials", &self.table.len())
            .finish_non_exhaustive()
    }
}

impl Drop for Textures {
    fn drop(&mut self) {
        let fallback = self.ids[FALLBACK_INDEX];
        let count = self.table.len();
        for id in &self.ids[1..count] {
            if *id != 0 && *id != fallback {
                gl::delete_texture(*id);
            }
        }
        gl::delete_texture(fallback);
    }
}

/// The procedural 64×64 checkerboard of the legacy `crear_textura_checkerboard`.
fn checkerboard_rgba() -> [u8; FALLBACK_BYTES] {
    let side = FALLBACK_SIZE as usize;
    let mut pixels = [0_u8; FALLBACK_BYTES];
    for y in 0..side {
        for x in 0..side {
            let offset = (y * side + x) * 4;
            let cell = ((x / 8) + (y / 8)) % 2;
            let (red, green, blue) = if cell == 0 {
                (210, 200, 179)
            } else {
                (80, 76, 68)
            };
            pixels[offset] = red;
            pixels[offset + 1] = green;
            pixels[offset + 2] = blue;
            pixels[offset + 3] = 255;
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_png(name: &str, width: u32, height: u32) -> String {
        let path = std::env::temp_dir().join(name);
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([12, 34, 56, 255]));
        image
            .save_with_format(&path, image::ImageFormat::Png)
            .expect("the fixture PNG must be written");
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn table_registers_each_name_once_and_keeps_file_order() {
        let mut table = MaterialTable::with_fallback();
        assert_eq!(table.len(), 1);
        assert_eq!(table.register("floor").unwrap(), 1);
        assert_eq!(table.register("wall").unwrap(), 2);
        assert_eq!(table.register("floor").unwrap(), 1, "names are unique");
        assert_eq!(table.len(), 3);
        assert_eq!(table.name(1), Some("floor"));
        assert_eq!(table.name(2), Some("wall"));
    }

    #[test]
    fn unknown_or_empty_names_use_the_fallback() {
        let mut table = MaterialTable::with_fallback();
        let _ = table.register("floor");
        assert_eq!(table.index_by_name("floor"), 1);
        assert_eq!(table.index_by_name("missing"), FALLBACK_INDEX);
        assert_eq!(table.index_by_name(""), FALLBACK_INDEX);
    }

    #[test]
    fn a_full_table_reports_full_instead_of_overwriting() {
        let mut table = MaterialTable::new();
        for index in 0..MAX_MATERIALS {
            let name = format!("material_{index}");
            assert_eq!(table.register(&name).unwrap(), index);
        }
        assert_eq!(table.register("one_too_many"), Err(TableFull));
        assert_eq!(table.len(), MAX_MATERIALS);
        // Clearing keeps the fallback only, so the table can be reused.
        table.clear_real();
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn decode_png_loads_flipped_rgba() {
        let path = write_png("openstrike_m7_ok.png", 4, 2);
        let decoded = decode_png(&path).expect("the fixture must decode");
        assert_eq!((decoded.width, decoded.height), (4, 2));
        assert_eq!(decoded.rgba.len(), 4 * 2 * 4);
        assert_eq!(&decoded.rgba[..4], &[12, 34, 56, 255]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn decode_png_rejects_a_missing_file() {
        let missing = std::env::temp_dir().join("openstrike_m7_missing.png");
        let _ = std::fs::remove_file(&missing);
        let error = decode_png(&missing.to_string_lossy()).unwrap_err();
        assert!(matches!(error, TextureError::Missing(_)));
    }

    #[test]
    fn decode_png_rejects_bytes_that_are_not_a_png() {
        let path = std::env::temp_dir().join("openstrike_m7_not_a_png.png");
        std::fs::write(&path, b"not a png at all").expect("fixture");
        let error = decode_png(&path.to_string_lossy()).unwrap_err();
        assert!(matches!(error, TextureError::Decode(_)));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn decode_png_rejects_images_over_512() {
        let path = write_png("openstrike_m7_too_large.png", MAX_TEXTURE_SIZE + 1, 8);
        let error = decode_png(&path).expect_err("513 px wide must be rejected");
        match error {
            TextureError::TooLarge { width, .. } => assert_eq!(width, MAX_TEXTURE_SIZE + 1),
            other => panic!("expected TooLarge, got {other:?}"),
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn checkerboard_is_opaque_and_two_coloured() {
        let pixels = checkerboard_rgba();
        assert_eq!(pixels.len(), 64 * 64 * 4);
        assert!(pixels
            .chunks(4)
            .all(|pixel| pixel.len() == 4 && pixel[3] == 255));
        assert_ne!(&pixels[..4], &pixels[4 * 8..4 * 8 + 4]);
    }
}
