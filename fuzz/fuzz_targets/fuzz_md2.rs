// Copyright (c) 2026 OpenStrike Project
// fuzz_md2.rs is part of OpenStrike.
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

//! Fuzz target: the MD2 model parser and its animation queries.
//!
//! Arbitrary bytes must always produce `Ok` or `Err`, never a panic
//! (`04_REFERENCIA_C99.md` §10).

#![no_main]

use libfuzzer_sys::fuzz_target;
use openstrike_core::md2::{select_animation, Md2Animation, Md2Model};

fuzz_target!(|data: &[u8]| {
    if let Ok(model) = Md2Model::parse(data) {
        let _ = model.has_all_animations();
        let _ = model.estimated_bytes();
        for animation in Md2Animation::ALL {
            let _ = model.frame_pose(animation, 0);
            let _ = model.frame_pose(animation, u32::MAX);
        }
        for byte in data.iter().take(8) {
            let speed = f32::from(*byte) * 7.5;
            let _ = select_animation(speed, byte & 1 == 1, byte ^ 0x55);
        }
    }
});
