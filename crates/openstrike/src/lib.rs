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
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! `OpenStrike` application library: platform glue and renderer.
//!
//! The binary target (`main.rs`) is only the entry point that `M-9` replaces
//! with the real 64 Hz loop. Everything that can be driven without an event
//! loop lives here, so the integration tests in `tests/` can open a window,
//! load the test room and read the framebuffer back (`M-7`).

#![deny(unsafe_code)]
#![warn(
    missing_docs,
    missing_debug_implementations,
    rust_2018_idioms,
    clippy::all,
    clippy::cargo,
    clippy::nursery,
    clippy::pedantic
)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::module_name_repetitions,
    clippy::multiple_crate_versions
)]

pub mod frame_stats;
pub mod platform;
pub mod renderer;
pub mod telemetry;
