// Copyright (c) 2026 OpenStrike Project
// debug_panel_smoke.rs is part of OpenStrike.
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

//! GL smoke test of the debug panel: it must paint its own rectangle, stay out
//! of the crosshair and the bottom HUD, and disappear when switched off. The
//! two screenshots (`compact` and `full`) land in `target/gl-smoke/`.
#![cfg(all(target_os = "linux", feature = "gl-smoke"))]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use openstrike::platform::{gl, window::Window};
use openstrike::renderer::debug_panel::{
    self, COMPACT_HEIGHT, COMPACT_WIDTH, FULL_HEIGHT, FULL_WIDTH, MARGIN_RIGHT, TOP,
};
use openstrike::renderer::{hud::Hud, Camera, Renderer};
use openstrike::telemetry::{FrameSample, PanelMode, Telemetry, TelemetryConfig};
use openstrike_core::hud_state::HudState;
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Pixels that differ between two readbacks inside a rectangle.
fn changed(before: &[u8], after: &[u8], width: u32, rect: (u32, u32, u32, u32)) -> usize {
    let (x0, y0, x1, y1) = rect;
    let mut count = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let index = ((y * width + x) * 4) as usize;
            if before[index..index + 3] != after[index..index + 3] {
                count += 1;
            }
        }
    }
    count
}

fn frame(renderer: &mut Renderer, hud: &mut Hud, state: &HudState, panel: &Telemetry) -> Vec<u8> {
    let camera = Camera::new(Vec3::new(0.0, 64.0, 0.0), 0.0, 0.0);
    renderer.draw_frame(&camera, 0.0);
    hud.draw(renderer, state);
    debug_panel::draw(renderer, panel);
    let (width, height) = renderer.size();
    gl::read_rgba_pixels(width, height).expect("readback")
}

fn save(pixels: Vec<u8>, width: u32, height: u32, name: &str) {
    let directory = root().join("target/gl-smoke");
    std::fs::create_dir_all(&directory).expect("directory");
    let image = image::RgbaImage::from_raw(width, height, pixels).expect("RGBA buffer");
    image::imageops::flip_vertical(&image)
        .save_with_format(directory.join(name), image::ImageFormat::Png)
        .expect("screenshot");
}

#[test]
fn the_debug_panel_paints_its_rectangle_and_only_that() {
    std::env::set_current_dir(root()).expect("workspace root");
    let window = Window::new("OpenStrike debug panel").expect("window");
    window.load_gl();
    let (width, height) = window.size();
    let mut renderer = Renderer::new(width, height).expect("renderer");
    let map = Map::load("assets/maps/sala_prueba.json").expect("map");
    renderer.load_map(&map).expect("map render");
    let mut hud = Hud::new();
    let state = HudState::stub();

    let directory = std::env::temp_dir().join(format!("openstrike_panel_{}", std::process::id()));
    let mut telemetry = Telemetry::new(TelemetryConfig {
        directory: directory.clone(),
        autostart: false,
        gpu_name: gl::renderer_string(),
        notes: Vec::new(),
        probe_vram: true,
    });

    // Off: the panel draws nothing.
    let baseline = frame(&mut renderer, &mut hud, &state, &telemetry);

    // Compact, with a believable history: mostly 60 fps with a few hitches.
    telemetry.cycle_mode();
    assert_eq!(telemetry.mode(), PanelMode::Compact);
    let begun = Instant::now();
    let mut number = 0_u32;
    while begun.elapsed() < Duration::from_millis(1_600) {
        number += 1;
        let spike = number.is_multiple_of(37);
        telemetry.push_frame(FrameSample {
            frame_ms: if spike {
                31.0
            } else {
                15.5 + (number % 5) as f32 * 0.5
            },
            submit_ms: 1.2,
            render_ms: 3.0 + (number % 11) as f32 * 0.2,
            ticks: 1,
        });
        telemetry.refresh();
        std::thread::sleep(Duration::from_millis(8));
    }
    let compact = frame(&mut renderer, &mut hud, &state, &telemetry);
    let left = (width as f32 - COMPACT_WIDTH - MARGIN_RIGHT) as u32;
    let panel = (
        left,
        TOP as u32,
        left + COMPACT_WIDTH as u32,
        TOP as u32 + COMPACT_HEIGHT as u32,
    );
    assert!(
        changed(&baseline, &compact, width, flip(panel, height)) > 3_000,
        "the compact panel must repaint most of its rectangle"
    );
    // The middle of the screen (crosshair) and the bottom bar are untouched.
    let centre = (
        width / 2 - 40,
        height / 2 - 40,
        width / 2 + 40,
        height / 2 + 40,
    );
    assert_eq!(changed(&baseline, &compact, width, flip(centre, height)), 0);
    let bottom = (0, height - 100, width, height);
    assert_eq!(changed(&baseline, &compact, width, flip(bottom, height)), 0);
    save(compact, width, height, "debug_panel_compact.png");

    // Full.
    telemetry.cycle_mode();
    assert_eq!(telemetry.mode(), PanelMode::Full);
    let full = frame(&mut renderer, &mut hud, &state, &telemetry);
    let left = (width as f32 - FULL_WIDTH - MARGIN_RIGHT) as u32;
    let panel = (
        left,
        TOP as u32,
        left + FULL_WIDTH as u32,
        TOP as u32 + FULL_HEIGHT as u32,
    );
    assert!(changed(&baseline, &full, width, flip(panel, height)) > 12_000);
    assert_eq!(changed(&baseline, &full, width, flip(centre, height)), 0);
    assert_eq!(changed(&baseline, &full, width, flip(bottom, height)), 0);
    save(full, width, height, "debug_panel_full.png");

    // Off again: back to the baseline, pixel for pixel.
    telemetry.cycle_mode();
    assert_eq!(telemetry.mode(), PanelMode::Off);
    let off = frame(&mut renderer, &mut hud, &state, &telemetry);
    assert_eq!(changed(&baseline, &off, width, (0, 0, width, height)), 0);

    drop(telemetry);
    let _ = std::fs::remove_dir_all(directory);
}

/// The readback is bottom-up and the panel is described top-down.
fn flip(rect: (u32, u32, u32, u32), height: u32) -> (u32, u32, u32, u32) {
    (rect.0, height - rect.3, rect.2, height - rect.1)
}
