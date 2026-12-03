// Copyright (c) 2026 OpenStrike Project
// main.rs is part of OpenStrike.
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

//! `OpenStrike` game binary entry point.
//!
//! This is a placeholder for M-1. The real main loop with 64 Hz accumulator,
//! SDL2 initialization, OpenGL context, and input handling will be implemented in M-9.

#![deny(unsafe_code)]
#![warn(
    missing_docs,
    missing_debug_implementations,
    rust_2018_idioms,
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::cargo,
)]
#![allow(
    clippy::module_name_repetitions,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::multiple_crate_versions,
)]

use openstrike_core::version;

fn main() {
    // Initialize logger (will be replaced by env_logger in M-9)
    eprintln!("OpenStrike {}", version());
    eprintln!("This is a placeholder build (M-1). The real game loop will be implemented in M-9.");
}