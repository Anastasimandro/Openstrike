// Copyright (c) 2026 OpenStrike Project
// mod.rs is part of OpenStrike.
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

//! Platform glue: the SDL2 window, the OpenGL 2.1 entry points and audio.
//!
//! `gl.rs` is the only module of the application that may contain `unsafe`
//! (`04_REFERENCIA_C99.md` §3); `window.rs` and `audio.rs` stay on the safe
//! `sdl2` API.
//!
//! `audio.rs` (`M-8`) is optional by contract: a missing device or a mixer
//! that cannot open disables sound instead of aborting the game (`D-39`).
//!
//! `file_log.rs` (`M-9`) is the log file and the panic hook of a build without
//! a console (Windows release, finding A.7).

pub mod audio;
pub mod file_log;
pub mod gl;
pub mod sysinfo;
pub mod window;
