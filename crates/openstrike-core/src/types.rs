// Copyright (c) 2026 OpenStrike Project
// types.rs is part of OpenStrike.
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

//! Shared constants of the simulation.
//!
//! The legacy `types.h` only contained primitive aliases (`u8`, `u16`, …,
//! `f32`, `f64`). In Rust the primitive types are used directly, so this
//! module keeps only the constants that several modules must agree on
//! (`04_REFERENCIA_C99.md` §2).

/// Simulation frequency in hertz; physics runs exactly at this rate.
pub const TICK_RATE: u32 = 64;

/// Duration of one simulation tick in seconds (`1 / TICK_RATE`).
///
/// `1 / 64` is exact in binary floating point, so `TICK_DT * TICK_RATE as f32`
/// is exactly `1.0`.
pub const TICK_DT: f32 = 1.0 / 64.0;

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // exact equality is the property under test

    use super::*;

    #[test]
    // Pinning the constant values is the purpose of this test.
    #[allow(clippy::assertions_on_constants)]
    fn tick_constants_are_consistent() {
        assert_eq!(TICK_RATE, 64);
        assert_eq!(TICK_DT, 1.0 / 64.0);
        // 64 ticks of 1/64 s are exactly one second (no rounding: 1/64 is a
        // power of two, so both constants are exact in `f32`).
        assert_eq!(TICK_DT * 64.0, 1.0);
    }
}
