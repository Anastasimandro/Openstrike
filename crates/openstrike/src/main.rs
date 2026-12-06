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
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! `OpenStrike` game binary entry point.
//!
//! `M-7` stops at the minimum that opens a window and draws the test room
//! with a static camera: window, GL context, renderer and map load. `M-9`
//! replaces the loop with the 64 Hz accumulator, the input and the parity
//! gate; nothing here may grow into that meanwhile.

#![deny(unsafe_code)]
#![warn(
    missing_docs,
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

use sdl2::event::Event;
use sdl2::keyboard::Keycode;

use openstrike::platform::window::Window;
use openstrike::renderer::{Camera, Renderer};
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;

/// Map drawn until `M-9` wires the game state.
const TEST_ROOM: &str = "assets/maps/sala_prueba.json";

/// Eye position of the static camera: room centre, mid height, looking `-Z`.
const CAMERA_POSITION: Vec3 = Vec3::new(0.0, 64.0, 0.0);

fn main() {
    if std::env::args().any(|argument| argument == "--version") {
        // The Wine smoke gate of `M-2` runs `openstrike.exe --version` with no
        // display, so the version path must not touch SDL.
        println!(
            "OpenStrike {} (core {})",
            env!("CARGO_PKG_VERSION"),
            openstrike_core::version()
        );
        return;
    }
    let _ = env_logger::try_init();
    if let Err(error) = run() {
        // There is no console in a release build on Windows (finding A.7).
        log::error!("OpenStrike cannot start: {error}");
        eprintln!("OpenStrike cannot start: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let window = Window::new("OpenStrike")?;
    window.load_gl();
    let (width, height) = window.size();
    let mut renderer = Renderer::new(width, height)?;
    let map = Map::load(TEST_ROOM)?;
    renderer.load_map(&map)?;
    window.set_relative_mouse(false);

    let camera = Camera::new(CAMERA_POSITION, 0.0, 0.0);
    let mut events = window.event_pump()?;
    let mut running = true;
    while running {
        for event in events.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => running = false,
                _ => {}
            }
        }
        renderer.draw_frame(&camera, 0.0);
        window.swap();
    }
    Ok(())
}
