// Copyright (c) 2026 OpenStrike Project
// texture.rs is part of OpenStrike.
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

//! The one small detail texture of the weapons and hands, made at load.
//!
//! Red is mottling, green scratches, blue wood grain and alpha pores and
//! weave. It tiles, so any surface can be projected on it.

// Texel indices are below 256.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::suboptimal_flops,
    clippy::disallowed_methods
)]

/// Texels per side.
pub const SIZE: u32 = 256;

fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(0x27d4_eb2d) ^ y.wrapping_mul(0x1656_67b1) ^ seed;
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Smooth noise with `cells_x` by `cells_y` cells across the texture.
fn noise(x: u32, y: u32, cells_x: u32, cells_y: u32, seed: u32) -> f32 {
    let at = |v: u32, cells: u32| {
        let p = v as f32 * cells as f32 / SIZE as f32;
        let cell = p as u32;
        let f = p - cell as f32;
        (cell % cells, (cell + 1) % cells, f * f * (3.0 - 2.0 * f))
    };
    let ((x0, x1, fx), (y0, y1, fy)) = (at(x, cells_x), at(y, cells_y));
    let row = |yy| hash(x0, yy, seed) * (1.0 - fx) + hash(x1, yy, seed) * fx;
    row(y0) * (1.0 - fy) + row(y1) * fy
}

/// The RGBA texels.
#[must_use]
pub fn detail() -> Vec<u8> {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    let mut texels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mottle = noise(x, y, 8, 8, 1) * 0.5
                + noise(x, y, 24, 24, 2) * 0.3
                + noise(x, y, 96, 96, 3) * 0.2;
            // Thin streaks in two directions, only where a mask lets them.
            let streak = |a: f32| ((a - 0.78) * 5.0).clamp(0.0, 1.0);
            let scratch = streak(noise(x, y, 6, 128, 4)) * streak(noise(x, y, 16, 16, 5) + 0.15)
                + streak(noise((x + y) % SIZE, (y + SIZE - x) % SIZE, 128, 8, 6))
                    * streak(noise(x, y, 12, 12, 7) + 0.08);
            // Growth rings: bands along x, bent by noise.
            let bend = noise(x, y, 4, 8, 8) * 2.0 + noise(x, y, 12, 24, 9) * 0.45;
            let ring = (y as f32 * 18.0 / SIZE as f32 + bend).fract();
            let wood = (ring - 0.5).abs() * 1.3 + noise(x, y, 4, 96, 10) * 0.35;
            let pore = noise(x, y, 80, 80, 11) * 0.7 + noise(x, y, 128, 128, 12) * 0.3;
            texels.extend_from_slice(&[byte(mottle), byte(scratch), byte(wood), byte(pore)]);
        }
    }
    texels
}
