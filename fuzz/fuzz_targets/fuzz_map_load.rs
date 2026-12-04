// Copyright (c) 2026 OpenStrike Project
// fuzz_map_load.rs is part of OpenStrike.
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

//! Fuzz target of the map loader (task `M-4`).
//!
//! Arbitrary bytes must always produce `Ok` or `Err`, never a panic: the
//! loader bounds-checks every array, rejects non-finite numbers and never
//! truncates (`04_REFERENCIA_C99.md` §9).

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = openstrike_core::map::Map::from_json_bytes(data);
});
