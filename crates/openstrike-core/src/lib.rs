// Copyright (c) 2026 OpenStrike Project
// lib.rs is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY OR FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! openstrike-core — Safe, deterministic game logic for `OpenStrike`.
//!
//! This crate contains all simulation code: physics, map handling, weapons,
//! game rules, and network protocol types. It has **no `unsafe` code** and
//! no dependencies on SDL, OpenGL, or any platform-specific libraries.

#![forbid(unsafe_code)]
#![deny(clippy::disallowed_methods)]
#![warn(
    missing_docs,
    missing_debug_implementations,
    rust_2018_idioms,
    clippy::all,
    clippy::cargo,
    clippy::nursery,
    clippy::pedantic,
)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::module_name_repetitions,
    clippy::multiple_crate_versions,
    unused_crate_dependencies,
)]

pub mod fixed;
pub mod game;
pub mod hud_state;
pub mod map;
pub mod math;
pub mod md2;
pub mod net;
pub mod physics;
pub mod settings;
pub mod types;
pub mod weapons;

/// Returns the game version from the workspace Cargo.toml.
#[must_use]
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matches_workspace() {
        // The version should be a valid semver string
        let v = version();
        assert_ne!(v, "");
        // Basic semver pattern: major.minor.patch
        let parts: Vec<&str> = v.split('.').collect();
        assert_eq!(parts.len(), 3);
        for part in parts {
            assert!(
                part.parse::<u32>().is_ok(),
                "version part must be numeric: {part}"
            );
        }
    }
}