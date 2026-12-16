// Copyright (c) 2026 OpenStrike Project
// fuzz_settings.rs is part of OpenStrike.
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

//! Fuzz target of the settings parser (task `11`).
//!
//! Arbitrary bytes must always produce a valid `Settings` value, never a panic
//! (`04_REFERENCIA_C99.md` §9 and §12): unknown keys, broken lines and values
//! outside their range fall back to the defaults.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let settings = openstrike_core::settings::Settings::parse_bytes(data);
    // A parsed value is always normalized, so the fuzz run also checks it.
    let again = settings.validated();
    assert_eq!(settings, again);
});
