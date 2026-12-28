// Copyright (c) 2026 OpenStrike Project
// gl_smoke.rs is part of OpenStrike.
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

//! Headless GL smoke test of `M-7` (CI job `gl-smoke`).
//!
//! It needs a real OpenGL 2.1 context, which only the Linux job provides
//! (`xvfb-run` + Mesa software GL). The target is gated twice so the default
//! `cargo test --workspace` never needs a display:
//!
//! * the Cargo feature `gl-smoke` (`[[test]] required-features`), and
//! * `target_os = "linux"`, because the Windows runners only expose GL 1.1.
//!
//! The CI job runs exactly this test; it is not skipped or ignored anywhere.
//! It proves, in one process: the test room renders non-background pixels with
//! ≤ 10 draw calls, the PNG textures are distinct, `draw_frame` makes zero
//! Rust-side allocations in steady state, and reloading the map ten times does
//! not leak a GL object.
#![cfg(all(target_os = "linux", feature = "gl-smoke"))]

#[path = "support/counting_alloc.rs"]
mod counting_alloc;
// `12a`: the menu scene and the state machine live in the binary crate's
// `src/ui/`; the integration test compiles them through path attributes.
// `12b`: the main-menu panel is compiled the same way for its pixel checks.
#[path = "../src/ui/menu.rs"]
mod menu;
#[path = "../src/ui/menu_scene.rs"]
mod menu_scene;
#[path = "../src/ui/state.rs"]
mod state;
#[path = "../src/ui/theme.rs"]
// Only the main menu is drawn here; the other screens use the rest.
#[allow(dead_code)]
mod theme;

use std::path::PathBuf;

use openstrike::platform::{gl, window::Window};
use openstrike::renderer::draw2d::Quad;
use openstrike::renderer::remote::{RemoteLayer, RemotePlaceholder};
use openstrike::renderer::{
    hud::{Hud, HudLayout},
    md2,
    radar::{self, KillFeedLayout, RadarLayout},
    text,
    textures::{FALLBACK_INDEX, FALLBACK_SIZE},
    viewmodel::ViewModel,
    Camera, Renderer, DRAW_CALL_BUDGET, TEST_ROOM_DRAW_CALL_BUDGET,
};
use openstrike_core::hud_state::{HudState, HUD_FLASH_TICKS};
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::settings::DEFAULT_WEAPON_FOV;
use openstrike_core::weapons::WeaponId;

#[global_allocator]
static ALLOCATOR: counting_alloc::CountingAlloc = counting_alloc::CountingAlloc;

/// Clear colour of the renderer as 8-bit RGB (`0.10, 0.10, 0.14`).
const CLEAR_RGB: [i32; 3] = [26, 26, 36];

/// Distance from the clear colour a pixel must have to count as drawn.
const BACKGROUND_TOLERANCE: i32 = 8;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Number of pixels that differ between two readbacks in a rectangle.
fn changed_pixels(
    before: &[u8],
    after: &[u8],
    width: u32,
    height: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> usize {
    let mut changed = 0;
    for y in y0..y1.min(height) {
        for x in x0..x1.min(width) {
            if pixel_at(before, width, height, x, y) != pixel_at(after, width, height, x, y) {
                changed += 1;
            }
        }
    }
    changed
}

/// RGB of one pixel of a `glReadPixels` buffer.
///
/// `glReadPixels` returns the rows bottom-up, so a pixel of the interface (whose
/// origin is the top left) is at row `height - 1 - y`.
#[allow(clippy::cast_possible_truncation)] // a viewport pixel index fits a usize
fn pixel_at(pixels: &[u8], width: u32, height: u32, x: u32, y: u32) -> [i32; 3] {
    let index = ((height - 1 - y) * width + x) as usize * 4;
    [
        i32::from(pixels[index]),
        i32::from(pixels[index + 1]),
        i32::from(pixels[index + 2]),
    ]
}

/// Whether `actual` is `expected` within `tolerance` per channel.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0..=255 from a colour
fn matches_color(actual: [i32; 3], expected: [f32; 4], tolerance: i32) -> bool {
    (0..3).all(|channel| {
        let value = (expected[channel] * 255.0).round() as i32;
        (actual[channel] - value).abs() <= tolerance
    })
}

/// Top-left interior point of a layout quad moved `inset` pixels in.
#[allow(clippy::cast_possible_truncation)] // coordinates are whole viewport pixels
fn inset_point(quad: Quad, inset: u32) -> (u32, u32) {
    (
        quad.corners[0][0] as u32 + inset,
        quad.corners[0][1] as u32 + inset,
    )
}

/// Checks the main-menu panel painted inside its layout quads at this size and
/// left the scene outside the panel untouched (`12b`).
fn assert_menu_panel(
    without: &[u8],
    with: &[u8],
    width: u32,
    height: u32,
    layout: &menu::MenuLayout,
) {
    let panel = inset_point(layout.panel, 6);
    assert_ne!(
        pixel_at(with, width, height, panel.0, panel.1),
        pixel_at(without, width, height, panel.0, panel.1),
        "the menu panel was not painted at {panel:?}"
    );
    for (index, button) in layout.buttons.iter().enumerate() {
        let point = inset_point(*button, 6);
        assert_ne!(
            pixel_at(with, width, height, point.0, point.1),
            pixel_at(without, width, height, point.0, point.1),
            "menu button {index} was not painted at {point:?}"
        );
    }
    // The column fades out, so the right half of the scene stays as it was.
    for point in [(width - 8, 4), (width - 8, height / 2)] {
        assert_eq!(
            pixel_at(with, width, height, point.0, point.1),
            pixel_at(without, width, height, point.0, point.1),
            "the menu panel changed the scene outside its bounds at {point:?}"
        );
    }
}

#[test]
fn the_test_room_draws_without_leaks_or_allocations() {
    let root = workspace_root();
    std::env::set_current_dir(&root).expect("the workspace root must exist");

    let window = Window::new("OpenStrike gl-smoke").expect("SDL window + GL 2.1 context");
    window.load_gl();
    assert!(
        window.is_context_current(),
        "the GL context must be current on the test thread"
    );
    let (width, height) = window.size();
    eprintln!("gl-smoke: {width}x{height} on {}", gl::renderer_string());

    let mut renderer = Renderer::new(width, height).expect("renderer");
    let map = Map::load("assets/maps/sala_prueba.json").expect("the test room must load");
    renderer.load_map(&map).expect("the test room must render");
    eprintln!(
        "gl-smoke: {} vertices, {} batches, {} materials",
        renderer.vertex_count(),
        renderer.batch_count(),
        renderer.material_count()
    );

    // The test room uses nine distinct PNGs, plus the fallback at index 0.
    assert_eq!(
        renderer.material_count(),
        10,
        "the test room must use nine distinct textures plus the fallback"
    );
    assert!(
        renderer.batch_count() <= TEST_ROOM_DRAW_CALL_BUDGET as usize,
        "{} batches exceed the {} draw-call budget",
        renderer.batch_count(),
        TEST_ROOM_DRAW_CALL_BUDGET
    );

    let camera = Camera::new(Vec3::new(0.0, 64.0, 0.0), 0.0, 0.0);

    // Warm up (shader, texture and buffer binding paths of the driver).
    for _ in 0..10 {
        renderer.draw_frame(&camera, 0.0);
    }
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..11 {
            renderer.draw_frame(&camera, 0.0);
        }
    });
    assert_eq!(
        allocations, 0,
        "draw_frame made {allocations} heap allocation(s) over frames 10-20"
    );

    renderer.draw_frame(&camera, 0.0);
    let draw_calls = renderer.draw_calls();
    assert!(draw_calls > 0, "the test room must issue draw calls");
    assert!(
        draw_calls <= TEST_ROOM_DRAW_CALL_BUDGET,
        "{draw_calls} draw calls exceed the {TEST_ROOM_DRAW_CALL_BUDGET} budget"
    );

    // ---- 13e-1: fixed remote-player placeholder ---------------------------
    let mut remote_layer = RemoteLayer::new();
    let placeholder = RemotePlaceholder {
        slot: 1,
        pos: Vec3::new(0.0, 0.0, -100.0),
        yaw: 0,
        pitch: 0,
        alive: true,
        unstable: false,
    };
    let placeholders = [placeholder];
    renderer.draw_frame(&camera, 0.0);
    let objects_before = gl::live_objects();
    let calls = remote_layer.draw(&mut renderer, &camera, &placeholders);
    assert!(
        calls <= 1,
        "the remote placeholder must cost at most one draw call"
    );
    assert_eq!(remote_layer.quads(), 2, "one body and one facing marker");
    assert!(renderer.draw_calls() <= DRAW_CALL_BUDGET);
    assert_eq!(
        gl::live_objects(),
        objects_before,
        "the remote placeholder must not create a GL object or texture"
    );
    // Steady placeholder frames allocate nothing (counting allocator).
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..30 {
            renderer.draw_frame(&camera, 0.0);
            let _ = remote_layer.draw(&mut renderer, &camera, &placeholders);
        }
    });
    assert_eq!(
        allocations, 0,
        "steady remote placeholder frames made {allocations} heap allocation(s)"
    );

    // ---- 14b-2: MD2 team models, animations and placeholder fallback -------
    let mut md2_renderer = md2::Md2Renderer::new().expect("MD2 renderer");
    md2_renderer.load_default_models();
    assert_eq!(
        md2_renderer.loaded_models(),
        2,
        "both team MD2 files must load"
    );
    assert!(!md2_renderer.is_placeholder(md2::Md2Team::CounterTerrorist));
    assert!(!md2_renderer.is_placeholder(md2::Md2Team::Terrorist));
    assert!(
        md2_renderer.memory_bytes() <= md2::MD2_MEMORY_BUDGET_BYTES,
        "MD2 models use {} bytes, over the {} budget",
        md2_renderer.memory_bytes(),
        md2::MD2_MEMORY_BUDGET_BYTES
    );
    eprintln!(
        "gl-smoke: MD2 models use {} bytes (CPU + scratch + GPU buffer)",
        md2_renderer.memory_bytes()
    );
    let model_instance = md2::Md2Instance {
        team: md2::Md2Team::CounterTerrorist,
        pos: Vec3::new(0.0, 0.0, -110.0),
        yaw_deg: 0.0,
        speed: 0.0,
        shooting: false,
        hp: 100,
        tick: 0,
    };
    renderer.draw_frame(&camera, 0.0);
    let without_model = gl::read_rgba_pixels(width, height).expect("readback without model");
    let objects_before = gl::live_objects();
    let calls = md2_renderer.draw(&mut renderer, &camera, &[model_instance]);
    assert_eq!(calls, 1, "one loaded MD2 model must cost one draw call");
    assert_eq!(md2_renderer.instances_drawn(), 1);
    assert_eq!(md2_renderer.vertices_drawn(), 72 * 3);
    assert!(
        gl::draw_calls() <= DRAW_CALL_BUDGET,
        "the MD2 model exceeded the {DRAW_CALL_BUDGET} draw-call budget"
    );
    assert_eq!(
        gl::live_objects(),
        objects_before,
        "drawing an MD2 model must not create a GL object"
    );
    let with_model = gl::read_rgba_pixels(width, height).expect("readback with model");
    let painted = changed_pixels(
        &without_model,
        &with_model,
        width,
        height,
        0,
        0,
        width,
        height,
    );
    assert!(painted > 100, "the MD2 model painted only {painted} pixels");
    eprintln!("gl-smoke: MD2 model painted {painted} pixel(s)");

    // Idle, run, shoot and die are all drawn (one call each) and look
    // different from the previous state.
    let animation_states = [
        md2::Md2Instance {
            speed: 0.0,
            shooting: false,
            hp: 100,
            tick: 0,
            ..model_instance
        },
        md2::Md2Instance {
            speed: 250.0,
            shooting: false,
            hp: 100,
            tick: 12,
            ..model_instance
        },
        md2::Md2Instance {
            speed: 0.0,
            shooting: true,
            hp: 100,
            tick: 5,
            ..model_instance
        },
        md2::Md2Instance {
            speed: 0.0,
            shooting: false,
            hp: 0,
            tick: 24,
            ..model_instance
        },
    ];
    let mut previous_animation: Option<Vec<u8>> = None;
    for (index, instance) in animation_states.iter().enumerate() {
        renderer.draw_frame(&camera, 0.0);
        let before = gl::read_rgba_pixels(width, height).expect("readback before animation");
        let calls = md2_renderer.draw(&mut renderer, &camera, &[*instance]);
        assert_eq!(calls, 1, "animation {index} must cost one draw call");
        let after = gl::read_rgba_pixels(width, height).expect("readback after animation");
        let painted = changed_pixels(&before, &after, width, height, 0, 0, width, height);
        assert!(
            painted > 100,
            "animation {index} painted only {painted} pixels"
        );
        if let Some(previous) = previous_animation.as_ref() {
            let difference = changed_pixels(previous, &after, width, height, 0, 0, width, height);
            assert!(
                difference > 0,
                "animation {index} looks identical to the previous animation"
            );
        }
        previous_animation = Some(after);
    }

    // Ten models: ten draw calls, within the budget and zero allocations.
    let mut ten_instances = [model_instance; 10];
    for (index, instance) in ten_instances.iter_mut().enumerate() {
        instance.pos = Vec3::new((index as f32 - 4.5) * 18.0, 0.0, -110.0);
        instance.speed = 250.0;
    }
    renderer.draw_frame(&camera, 0.0);
    let calls = md2_renderer.draw(&mut renderer, &camera, &ten_instances);
    assert_eq!(calls, 10, "ten MD2 models must cost ten draw calls");
    assert_eq!(md2_renderer.instances_drawn(), 10);
    assert!(
        gl::draw_calls() <= DRAW_CALL_BUDGET,
        "ten MD2 models exceeded the {DRAW_CALL_BUDGET} draw-call budget"
    );
    let allocations = counting_alloc::measure_allocations(|| {
        for frame in 0..30_u32 {
            renderer.draw_frame(&camera, 0.0);
            for (index, instance) in ten_instances.iter_mut().enumerate() {
                instance.pos = Vec3::new((index as f32 - 4.5) * 18.0, 0.0, -110.0);
                instance.tick = frame.saturating_mul(3);
            }
            let calls = md2_renderer.draw(&mut renderer, &camera, &ten_instances);
            assert_eq!(calls, 10, "ten MD2 models must cost ten draw calls");
        }
    });
    assert_eq!(
        allocations, 0,
        "steady MD2 model frames made {allocations} heap allocation(s)"
    );

    // A corrupt file switches the team to the placeholder without crashing,
    // and the placeholder still paints pixels in at most one draw call.
    assert!(md2_renderer
        .load_model_bytes(md2::Md2Team::Terrorist, b"not an MD2 model")
        .is_err());
    assert!(md2_renderer.is_placeholder(md2::Md2Team::Terrorist));
    let placeholder_instance = md2::Md2Instance {
        team: md2::Md2Team::Terrorist,
        ..model_instance
    };
    renderer.draw_frame(&camera, 0.0);
    let without_fallback = gl::read_rgba_pixels(width, height).expect("readback without fallback");
    let calls = md2_renderer.draw(&mut renderer, &camera, &[placeholder_instance]);
    assert_eq!(calls, 1, "the placeholder fallback must cost one draw call");
    let with_fallback = gl::read_rgba_pixels(width, height).expect("readback with fallback");
    let painted = changed_pixels(
        &without_fallback,
        &with_fallback,
        width,
        height,
        0,
        0,
        width,
        height,
    );
    assert!(
        painted > 100,
        "the placeholder fallback painted only {painted} pixels"
    );
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..30 {
            renderer.draw_frame(&camera, 0.0);
            let _ = md2_renderer.draw(&mut renderer, &camera, &[placeholder_instance]);
        }
    });
    assert_eq!(
        allocations, 0,
        "steady placeholder fallback frames made {allocations} heap allocation(s)"
    );
    drop(md2_renderer);

    // ---- 7a-0: viewmodel ---------------------------------------------------
    // The weapon of the build report: the AK-47 with its hands, drawn over the
    // map through the lens the game gives it. The screenshot below is what the
    // player sees, so a model change is visible in the CI artifact.
    let before_weapon = gl::read_rgba_pixels(width, height).expect("readback before the viewmodel");
    let mut view_model = ViewModel::default();
    view_model
        .load()
        .expect("the viewmodel must upload every weapon and hand");
    view_model.set_fov(DEFAULT_WEAPON_FOV);
    for _ in 0..120 {
        view_model.tick(Some(WeaponId::Ak47), 0, 0.0, (0.0, 0.0), false);
    }
    view_model.draw(&mut renderer);
    let with_weapon = gl::read_rgba_pixels(width, height).expect("readback after the viewmodel");
    let painted = changed_pixels(
        &before_weapon,
        &with_weapon,
        width,
        height,
        0,
        0,
        width,
        height,
    );
    let area = usize::try_from(width).unwrap_or(0) * usize::try_from(height).unwrap_or(0);
    eprintln!("gl-smoke: the viewmodel changed {painted} of {area} pixel(s)");
    assert!(
        painted > area / 20,
        "the viewmodel painted {painted} of {area} pixel(s)"
    );
    drop(view_model);

    // ---- 7a-1: TTF text ---------------------------------------------------
    let line = "OpenStrike 0123";
    let origin = (48, 48);
    assert!(
        renderer.measure_text(line).0 > 0,
        "the font must measure a line"
    );
    let without_text = gl::read_rgba_pixels(width, height).expect("readback without text");
    let objects_before = gl::live_objects();
    assert!(
        renderer.draw_text(line, origin.0, origin.1, text::TEXT_WHITE),
        "the first line of text must be drawn"
    );
    let objects_after = gl::live_objects();
    assert_eq!(
        objects_after.textures,
        objects_before.textures + 1,
        "a new line must upload exactly one texture"
    );
    // The cached size is the size of the uploaded texture, so it bounds the
    // pixels the quad may change: glyph pads are transparent.
    let (text_width, text_height) = renderer.measure_text(line);
    assert!(text_width <= text::MAX_TEXT_TEXTURE_SIZE);
    assert!(text_height <= text::MAX_TEXT_HEIGHT);

    // The same line ten more times must hit the cache: no allocation, no
    // upload, no GL object.
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..10 {
            assert!(renderer.draw_text(line, origin.0, origin.1, text::TEXT_WHITE));
        }
    });
    assert_eq!(
        allocations, 0,
        "cached text made {allocations} heap allocation(s) over 10 draws"
    );
    let stats = renderer.text_stats();
    assert_eq!(stats.misses, 1, "only the first draw renders the line");
    assert_eq!(stats.hits, 10, "the other ten draws must be cache hits");
    assert_eq!(stats.cached, 1);
    assert_eq!(stats.rejected, 0);
    assert_eq!(
        gl::live_objects(),
        objects_after,
        "redrawing a cached line leaked a GL object"
    );

    let pixels = gl::read_rgba_pixels(width, height).expect("framebuffer readback");
    let mut changed = 0_usize;
    for (with_text, without) in pixels.chunks_exact(4).zip(without_text.chunks_exact(4)) {
        if with_text != without {
            changed += 1;
        }
    }
    let area = usize::try_from(text_width).unwrap_or(0) * usize::try_from(text_height).unwrap_or(0);
    eprintln!("gl-smoke: the text line changed {changed} pixel(s) of its {area}-pixel quad");
    assert!(changed > 100, "the text line did not paint any pixel");
    assert!(
        changed <= area,
        "the text painted {changed} pixels, more than its {area}-pixel quad"
    );
    let expected = (width as usize) * (height as usize);
    assert_eq!(
        pixels.len(),
        expected * 4,
        "readback size must match the viewport"
    );
    let mut drawn = 0_usize;
    for pixel in 0..expected {
        let offset = pixel * 4;
        let differs = (0..3).any(|channel| {
            let value = i32::from(pixels[offset + channel]);
            (value - CLEAR_RGB[channel]).abs() > BACKGROUND_TOLERANCE
        });
        if differs {
            drawn += 1;
        }
    }
    eprintln!("gl-smoke: {drawn} of {expected} pixels are not the clear colour");
    assert!(
        drawn > expected / 4,
        "the frame is (mostly) the clear colour: the map did not render"
    );

    // The screenshot of the build report is the CI artifact of this job.
    let directory = root.join("target/gl-smoke");
    std::fs::create_dir_all(&directory).expect("screenshot directory");
    let image = image::RgbaImage::from_raw(width, height, pixels).expect("RGBA buffer");
    let upright = image::imageops::flip_vertical(&image);
    upright
        .save_with_format(directory.join("screenshot.png"), image::ImageFormat::Png)
        .expect("screenshot");
    eprintln!("gl-smoke: screenshot written to target/gl-smoke/screenshot.png");

    // ---- 7a-2: 2D shapes ---------------------------------------------------
    // One batch of eight quads (panel + four border sides + bar background and
    // fill + separator line) must cost one draw call and create no GL object.
    const PANEL: [f32; 4] = [0.16, 0.16, 0.20, 1.0];
    const FRAME: [f32; 4] = [0.95, 0.45, 0.10, 1.0];
    const BAR_BG: [f32; 4] = [0.05, 0.05, 0.05, 1.0];

    let without_shapes = gl::read_rgba_pixels(width, height).expect("readback before shapes");
    let objects_before = gl::live_objects();
    let calls_before = renderer.draw_calls();
    {
        let shapes = renderer.begin_2d();
        shapes.rect(32.0, 32.0, 320.0, 96.0, PANEL);
        shapes.border(32.0, 32.0, 320.0, 96.0, 3.0, FRAME);
        shapes.bar(48.0, 100.0, 288.0, 16.0, 0.5, BAR_BG, FRAME);
        shapes.line(32.0, 160.0, 352.0, 160.0, 2.0, FRAME);
        assert_eq!(
            shapes.quad_count(),
            8,
            "one panel + 4 sides + 2 bar + 1 line"
        );
    }
    // Ends the batch: one upload and one draw call, world state restored.
    renderer.end_2d();
    assert_eq!(
        gl::live_objects(),
        objects_before,
        "the 2D shapes must not create a GL object"
    );
    assert_eq!(
        renderer.draw_calls(),
        calls_before + 1,
        "eight quads must be batched into one draw call"
    );
    let with_shapes = gl::read_rgba_pixels(width, height).expect("readback after shapes");

    // Every primitive must have painted its own rectangle, at the pixel the
    // layout asked for (the projection maps one unit to one pixel).
    assert!(
        matches_color(pixel_at(&with_shapes, width, height, 60, 60), PANEL, 4),
        "the panel is not filled: {:?}",
        pixel_at(&with_shapes, width, height, 60, 60)
    );
    assert!(
        matches_color(pixel_at(&with_shapes, width, height, 100, 33), FRAME, 4),
        "the border is not drawn: {:?}",
        pixel_at(&with_shapes, width, height, 100, 33)
    );
    assert!(
        matches_color(pixel_at(&with_shapes, width, height, 100, 108), FRAME, 4),
        "the filled half of the bar is not drawn: {:?}",
        pixel_at(&with_shapes, width, height, 100, 108)
    );
    assert!(
        matches_color(pixel_at(&with_shapes, width, height, 250, 108), BAR_BG, 4),
        "the empty half of the bar is not its background: {:?}",
        pixel_at(&with_shapes, width, height, 250, 108)
    );
    assert!(
        matches_color(pixel_at(&with_shapes, width, height, 200, 160), FRAME, 4),
        "the separator line is not drawn: {:?}",
        pixel_at(&with_shapes, width, height, 200, 160)
    );
    // Restoring the world state after the batch must leave the map untouched
    // outside the shapes.
    assert_eq!(
        pixel_at(&with_shapes, width, height, 600, 400),
        pixel_at(&without_shapes, width, height, 600, 400),
        "a pixel outside every shape changed: the 2D state leaked"
    );

    // The steady-state frame of the interface allocates nothing.
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..60 {
            let shapes = renderer.begin_2d();
            shapes.rect(32.0, 32.0, 320.0, 96.0, PANEL);
            shapes.border(32.0, 32.0, 320.0, 96.0, 3.0, FRAME);
            shapes.bar(48.0, 100.0, 288.0, 16.0, 0.5, BAR_BG, FRAME);
            shapes.line(32.0, 160.0, 352.0, 160.0, 2.0, FRAME);
            renderer.end_2d();
        }
    });
    assert_eq!(
        allocations, 0,
        "the 2D shapes made {allocations} heap allocation(s) over 60 frames"
    );

    // ---- 7b: HUD -----------------------------------------------------------
    // The whole HUD is one shape batch plus one call per line already cached.
    let mut hud = Hud::new();
    let state = HudState::stub();
    let layout = HudLayout::new(width, height);
    let (centre_x, centre_y) = (layout.centre.0 as u32, layout.centre.1 as u32);

    renderer.draw_frame(&camera, 0.0);
    let without_hud = gl::read_rgba_pixels(width, height).expect("readback before the HUD");
    let calls_before = renderer.draw_calls();
    let hud_calls = hud.draw(&mut renderer, &state);
    assert_eq!(
        hud_calls,
        renderer.draw_calls() - calls_before,
        "the counter must be the draw calls of this HUD frame"
    );
    assert!(
        (2..=12).contains(&hud_calls),
        "the HUD must stay near ten draw calls, saw {hud_calls}"
    );
    assert!(
        hud.quads() >= 8,
        "the panels, a track, its fill and the arms are at least eight quads, saw {}",
        hud.quads()
    );
    let with_hud = gl::read_rgba_pixels(width, height).expect("readback after the HUD");

    // The health and ammo panels cover their corners of the viewport.
    let health_panel = (
        layout.health_panel.corners[0][0] as u32 + 6,
        layout.health_panel.corners[0][1] as u32 + 6,
    );
    assert_ne!(
        pixel_at(&with_hud, width, height, health_panel.0, health_panel.1),
        pixel_at(&without_hud, width, height, health_panel.0, health_panel.1),
        "the health panel was not drawn"
    );
    let ammo_panel = (
        layout.ammo_panel.corners[0][0] as u32 + 6,
        layout.ammo_panel.corners[0][1] as u32 + 6,
    );
    assert_ne!(
        pixel_at(&with_hud, width, height, ammo_panel.0, ammo_panel.1),
        pixel_at(&without_hud, width, height, ammo_panel.0, ammo_panel.1),
        "the ammo panel was not drawn"
    );
    // The stub has 100/100 health, so its progress line is painted at the left.
    let bar = (
        layout.health.corners[0][0] as u32 + 4,
        layout.health.corners[0][1] as u32 + 1,
    );
    assert_ne!(
        pixel_at(&with_hud, width, height, bar.0, bar.1),
        pixel_at(&without_hud, width, height, bar.0, bar.1),
        "the health progress line is not painted"
    );
    // The crosshair: an arm is drawn and the middle stays free to aim.
    assert_ne!(
        pixel_at(&with_hud, width, height, centre_x, centre_y - 7),
        pixel_at(&without_hud, width, height, centre_x, centre_y - 7),
        "the upper crosshair arm was not drawn"
    );
    assert_eq!(
        pixel_at(&with_hud, width, height, centre_x, centre_y),
        pixel_at(&without_hud, width, height, centre_x, centre_y),
        "the crosshair must not cover its centre"
    );

    // The damage flash covers the screen and then disappears with its timer.
    let mut hurt_state = state;
    hurt_state.hurt(25);
    assert!(hurt_state.flash.alpha() > 0.0);
    renderer.draw_frame(&camera, 0.0);
    let without_flash = gl::read_rgba_pixels(width, height).expect("readback before the flash");
    hud.draw(&mut renderer, &hurt_state);
    let with_flash = gl::read_rgba_pixels(width, height).expect("readback after the flash");
    assert_ne!(
        pixel_at(&with_flash, width, height, 8, 8),
        pixel_at(&without_flash, width, height, 8, 8),
        "the damage flash did not paint the top-left corner"
    );
    for _ in 0..HUD_FLASH_TICKS {
        hurt_state.tick(0.0, false);
    }
    assert_eq!(hurt_state.flash.alpha(), 0.0);
    renderer.draw_frame(&camera, 0.0);
    let before_gone = gl::read_rgba_pixels(width, height).expect("readback before the fade");
    hud.draw(&mut renderer, &hurt_state);
    let after_gone = gl::read_rgba_pixels(width, height).expect("readback after the fade");
    assert_eq!(
        pixel_at(&after_gone, width, height, 8, 8),
        pixel_at(&before_gone, width, height, 8, 8),
        "the damage flash must disappear when its timer runs out"
    );

    // The C4 indicator appears only when the bomb is planted (`10c`).
    let mut bomb_state = state;
    bomb_state.bomb_active = true;
    let bomb_y = (layout.bomb.corners[0][1] + 4.0) as u32;
    renderer.draw_frame(&camera, 0.0);
    let without_bomb = gl::read_rgba_pixels(width, height).expect("readback before the bomb");
    hud.draw(&mut renderer, &bomb_state);
    let with_bomb = gl::read_rgba_pixels(width, height).expect("readback after the bomb");
    assert_ne!(
        pixel_at(&with_bomb, width, height, centre_x, bomb_y),
        pixel_at(&without_bomb, width, height, centre_x, bomb_y),
        "the C4 indicator was not drawn"
    );
    assert_eq!(
        pixel_at(&with_bomb, width, height, centre_x, centre_y),
        pixel_at(&without_bomb, width, height, centre_x, centre_y),
        "the C4 indicator must stay above the crosshair"
    );

    // ---- 7c-1: radar and kill feed -----------------------------------------
    // The radar is a corner panel of the same shape batch and the kill feed one
    // text line per entry; an enemy is drawn only when the host confirmed it.
    let mut radar_state = state;
    radar_state.radar.set_bounds(-512.0, -512.0, 512.0, 512.0);
    assert!(radar_state.radar.push_teammate(-512.0, -512.0));
    assert!(radar_state.radar.push_teammate(512.0, 512.0));
    assert!(
        !radar_state.radar.push_enemy(0.0, 0.0, false),
        "an unconfirmed enemy must be refused by the state"
    );
    radar_state.kill_feed.add("killer", "victim", "AK-47");
    let radar_layout = RadarLayout::new(width, height);
    let feed_layout = KillFeedLayout::new(width);
    let radar_pixel = (
        (radar_layout.panel.corners[0][0] + 4.0) as u32,
        (radar_layout.panel.corners[0][1] + 4.0) as u32,
    );
    renderer.draw_frame(&camera, 0.0);
    let without_radar = gl::read_rgba_pixels(width, height).expect("readback before the radar");
    let radar_calls = hud.draw(&mut renderer, &radar_state);
    let with_radar = gl::read_rgba_pixels(width, height).expect("readback after the radar");
    assert_ne!(
        pixel_at(&with_radar, width, height, radar_pixel.0, radar_pixel.1),
        pixel_at(&without_radar, width, height, radar_pixel.0, radar_pixel.1),
        "the radar panel was not drawn"
    );
    let bounds = ((-512.0_f32, -512.0_f32), (512.0_f32, 512.0_f32));
    // The first teammate sits on the top-left corner of the map.
    let blip = radar::project(-512.0, -512.0, bounds.0, bounds.1, radar_layout.inner)
        .expect("the corner projects");
    assert_ne!(
        pixel_at(&with_radar, width, height, blip.0 as u32, blip.1 as u32),
        pixel_at(&without_radar, width, height, blip.0 as u32, blip.1 as u32),
        "the teammate blip was not drawn"
    );
    assert!(
        radar_calls >= hud_calls,
        "the radar and the feed only add draw calls: {radar_calls} < {hud_calls}"
    );
    // The radar is a corner panel, so the crosshair of the plain HUD frame stays.
    assert_eq!(
        pixel_at(&with_radar, width, height, centre_x, centre_y),
        pixel_at(&without_radar, width, height, centre_x, centre_y),
        "the radar must not cover the crosshair"
    );
    // The kill feed paints its line in the top-right band.
    let feed_changed = changed_pixels(
        &without_radar,
        &with_radar,
        width,
        height,
        width.saturating_sub(420),
        feed_layout.top as u32,
        width.saturating_sub(4),
        (feed_layout.top as u32) + 24,
    );
    assert!(feed_changed > 0, "the kill feed line was not drawn");
    // An enemy appears only after the host confirms it as visible.
    let enemy = radar::project(0.0, 0.0, bounds.0, bounds.1, radar_layout.inner)
        .expect("the centre projects");
    let enemy_pixel = (enemy.0 as u32 + 1, enemy.1 as u32 + 1);
    let mut confirmed = radar_state;
    assert!(confirmed.radar.push_enemy(0.0, 0.0, true));
    renderer.draw_frame(&camera, 0.0);
    hud.draw(&mut renderer, &radar_state);
    let without_enemy = gl::read_rgba_pixels(width, height).expect("readback before the enemy");
    renderer.draw_frame(&camera, 0.0);
    hud.draw(&mut renderer, &confirmed);
    let with_enemy = gl::read_rgba_pixels(width, height).expect("readback after the enemy");
    assert_ne!(
        pixel_at(&with_enemy, width, height, enemy_pixel.0, enemy_pixel.1),
        pixel_at(&without_enemy, width, height, enemy_pixel.0, enemy_pixel.1),
        "the confirmed enemy was not drawn"
    );

    // The steady-state HUD frame — radar and kill feed included — allocates
    // nothing: the first draw uploads the lines it does not have yet, every
    // later one is a cache hit.
    hud.draw(&mut renderer, &radar_state);
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..60 {
            hud.draw(&mut renderer, &radar_state);
        }
    });
    assert_eq!(
        allocations, 0,
        "the HUD made {allocations} heap allocation(s) over 60 frames"
    );

    // Ten reloads must leave the GL object counters and the batches unchanged.
    let before = gl::live_objects();
    let batches = renderer.batch_count();
    for _ in 0..10 {
        renderer.load_map(&map).expect("reload");
    }
    let after = gl::live_objects();
    assert_eq!(
        before, after,
        "reloading the map leaked a GL object: {before:?} -> {after:?}"
    );
    assert_eq!(renderer.batch_count(), batches);

    // A map whose texture does not exist must draw with the fallback, not crash.
    let tiny = br#"{
        "nombre": "fallback",
        "version": 1,
        "faces": [
            {
                "textura": "does_not_exist",
                "light": [1.0, 1.0, 1.0],
                "vertices": [
                    { "pos": [-64.0, 0.0, -64.0], "uv": [0.0, 0.0] },
                    { "pos": [64.0, 0.0, -64.0], "uv": [1.0, 0.0] },
                    { "pos": [-64.0, 0.0, 64.0], "uv": [0.0, 1.0] }
                ]
            }
        ]
    }"#;
    let fallback_map = Map::from_json_bytes(tiny).expect("the fallback map must load");
    renderer
        .load_map(&fallback_map)
        .expect("a missing texture must not abort the load");
    // The name is registered (so it has its own slot), but its PNG does not
    // exist: the slot must carry the 64x64 checkerboard, not a loaded image.
    let missing = renderer.texture_index("does_not_exist");
    assert_ne!(
        missing, FALLBACK_INDEX,
        "a named material gets its own slot"
    );
    assert_eq!(
        renderer.textures().size(missing),
        Some((FALLBACK_SIZE, FALLBACK_SIZE)),
        "a missing PNG must keep the checkerboard fallback"
    );
    renderer.draw_frame(&camera, 0.0);
    assert!(renderer.draw_calls() > 0);

    // ---- 12a: 3D menu scene ------------------------------------------------
    // The menu scene is a light map in the usual format, drawn by the same
    // renderer with the orbital camera of `MenuScene`; steady-state frames
    // allocate nothing and the orbit moves the view.
    let menu_map = Map::load(menu_scene::MENU_SCENE_PATH).expect("the menu scene must load");
    menu_map.validate().expect("the menu scene must validate");
    assert!(
        menu_map.face_count < map.face_count && menu_map.vertex_count < map.vertex_count,
        "the menu scene must stay lighter than the test room"
    );
    renderer
        .load_map(&menu_map)
        .expect("the menu scene must render");
    let menu_batches = renderer.batch_count();
    eprintln!(
        "gl-smoke: menu scene {} vertices, {menu_batches} batches, {} materials",
        renderer.vertex_count(),
        renderer.material_count()
    );
    assert!(menu_batches > 0, "the menu scene must have a batch");
    assert!(
        menu_batches <= menu_scene::MENU_SCENE_DRAW_CALL_BUDGET as usize,
        "{menu_batches} batches exceed the {} draw-call budget of the menu scene",
        menu_scene::MENU_SCENE_DRAW_CALL_BUDGET
    );

    let mut menu = menu_scene::MenuScene::new();
    let start_camera = menu.camera();
    for _ in 0..10 {
        menu.update(1.0 / 60.0);
        renderer.draw_frame(&menu.camera(), 0.0);
    }
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..60 {
            menu.update(1.0 / 60.0);
            renderer.draw_frame(&menu.camera(), 0.0);
        }
    });
    assert_eq!(
        allocations, 0,
        "the menu scene made {allocations} heap allocation(s) over 60 frames"
    );
    let end_camera = menu.camera();
    let moved = (start_camera.pos.x - end_camera.pos.x).abs()
        + (start_camera.pos.z - end_camera.pos.z).abs();
    assert!(moved > 1.0, "the menu camera must orbit between frames");
    let menu_calls = renderer.draw_calls();
    assert!(menu_calls > 0, "the menu scene must issue draw calls");
    assert!(
        menu_calls <= menu_scene::MENU_SCENE_DRAW_CALL_BUDGET,
        "{menu_calls} draw calls exceed the {} budget of the menu scene",
        menu_scene::MENU_SCENE_DRAW_CALL_BUDGET
    );
    renderer.draw_frame(&end_camera, 0.0);
    let menu_pixels = gl::read_rgba_pixels(width, height).expect("menu scene readback");
    let mut menu_drawn = 0_usize;
    for pixel in 0..expected {
        let offset = pixel * 4;
        let differs = (0..3).any(|channel| {
            let value = i32::from(menu_pixels[offset + channel]);
            (value - CLEAR_RGB[channel]).abs() > BACKGROUND_TOLERANCE
        });
        if differs {
            menu_drawn += 1;
        }
    }
    eprintln!("gl-smoke: menu scene {menu_drawn} of {expected} pixels are not the clear colour");
    assert!(
        menu_drawn > expected / 4,
        "the menu scene did not render: only {menu_drawn} of {expected} pixels are not clear"
    );

    // The global state machine starts in the menu and moves both ways.
    let mut app_state = state::AppState::default();
    assert!(app_state.is_menu());
    assert!(app_state.apply(state::StateEvent::StartGame));
    assert!(app_state.is_game());
    assert!(app_state.apply(state::StateEvent::ReturnToMenu));
    assert!(app_state.is_menu());

    // ---- 12b: main-menu panel ----------------------------------------------
    // The side panel (Play, Multiplayer, Settings, Credits, Quit) sits on top of the menu
    // scene: pure layout plus cached text in one shape batch, zero steady-state
    // allocations, visible focus and a fixed credits overlay.
    let mut main_menu = menu::MainMenu::new();
    let ui_camera = menu.camera();
    let layout_720 = menu::MenuLayout::new(width, height);

    // Warm up the text cache of the panel (first draw uploads its six lines).
    renderer.draw_frame(&ui_camera, 0.0);
    let _ = main_menu.draw(&mut renderer);

    renderer.draw_frame(&ui_camera, 0.0);
    let calls_before_panel = renderer.draw_calls();
    let panel_calls = main_menu.draw(&mut renderer);
    assert!(
        panel_calls >= 2,
        "the panel must batch shapes and draw text, saw {panel_calls} draw call(s)"
    );
    assert_eq!(
        panel_calls,
        renderer.draw_calls() - calls_before_panel,
        "the panel draw counter must match the renderer"
    );
    let total_calls = renderer.draw_calls();
    assert!(
        total_calls <= DRAW_CALL_BUDGET,
        "the menu frame made {total_calls} draw calls, over the {DRAW_CALL_BUDGET} budget"
    );

    // A steady menu frame — scene, orbital camera and panel — allocates 0.
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..60 {
            menu.update(1.0 / 60.0);
            renderer.draw_frame(&menu.camera(), 0.0);
            let _ = main_menu.draw(&mut renderer);
        }
    });
    assert_eq!(
        allocations, 0,
        "the menu UI made {allocations} heap allocation(s) over 60 frames"
    );

    // Pixel alignment at 1280x720: panel and all five buttons paint where the
    // layout says, the scene outside the panel is untouched, and the focused
    // button is visibly highlighted compared to another focus.
    renderer.draw_frame(&ui_camera, 0.0);
    let without_panel = gl::read_rgba_pixels(width, height).expect("readback before the panel");
    renderer.draw_frame(&ui_camera, 0.0);
    let _ = main_menu.draw(&mut renderer);
    let with_panel = gl::read_rgba_pixels(width, height).expect("readback after the panel");
    assert_menu_panel(&without_panel, &with_panel, width, height, &layout_720);

    let first_button = inset_point(layout_720.buttons[0], 6);
    let second_button = inset_point(layout_720.buttons[1], 6);
    renderer.draw_frame(&ui_camera, 0.0);
    let _ = main_menu.draw(&mut renderer);
    let focus_play = gl::read_rgba_pixels(width, height).expect("readback with Play focused");
    main_menu.set_focus(1);
    renderer.draw_frame(&ui_camera, 0.0);
    let _ = main_menu.draw(&mut renderer);
    let focus_settings =
        gl::read_rgba_pixels(width, height).expect("readback with Settings focused");
    assert_ne!(
        pixel_at(&focus_play, width, height, first_button.0, first_button.1),
        pixel_at(
            &focus_settings,
            width,
            height,
            first_button.0,
            first_button.1
        ),
        "the Play button must lose its focused colour"
    );
    assert_ne!(
        pixel_at(&focus_play, width, height, second_button.0, second_button.1),
        pixel_at(
            &focus_settings,
            width,
            height,
            second_button.0,
            second_button.1
        ),
        "the Settings button must gain the focused colour"
    );

    // Credits (index 3 since 12c added Multiplayer) opens its fixed overlay;
    // the overlay replaces the panel and its steady frame allocates nothing.
    main_menu.set_focus(3);
    assert_eq!(main_menu.activate(), Some(menu::MenuAction::Credits));
    assert!(main_menu.credits_open());
    renderer.draw_frame(&ui_camera, 0.0);
    let without_credits = gl::read_rgba_pixels(width, height).expect("readback before credits");
    renderer.draw_frame(&ui_camera, 0.0);
    let _ = main_menu.draw(&mut renderer);
    assert!(
        renderer.draw_calls() <= DRAW_CALL_BUDGET,
        "the credits frame exceeded the {DRAW_CALL_BUDGET} draw-call budget"
    );
    let with_credits = gl::read_rgba_pixels(width, height).expect("readback after credits");
    let credits_corner = inset_point(layout_720.credits_panel, 6);
    assert_ne!(
        pixel_at(
            &with_credits,
            width,
            height,
            credits_corner.0,
            credits_corner.1
        ),
        pixel_at(
            &without_credits,
            width,
            height,
            credits_corner.0,
            credits_corner.1
        ),
        "the credits overlay was not painted at {credits_corner:?}"
    );
    // Over the Credits entry only the dimmed scene remains: no column, no
    // highlight. The overlay dims with 55 % black.
    let entry = inset_point(layout_720.buttons[3], 2);
    let dimmed = pixel_at(&with_credits, width, height, entry.0, entry.1);
    let scene = pixel_at(&without_credits, width, height, entry.0, entry.1);
    for (dim, lit) in dimmed.iter().zip(scene).take(3) {
        assert!(
            (f64::from(*dim) - f64::from(lit) * 0.45).abs() <= 3.0,
            "the main menu must be hidden behind the credits overlay"
        );
    }
    let allocations = counting_alloc::measure_allocations(|| {
        for _ in 0..30 {
            renderer.draw_frame(&ui_camera, 0.0);
            let _ = main_menu.draw(&mut renderer);
        }
    });
    assert_eq!(
        allocations, 0,
        "the credits overlay made {allocations} heap allocation(s) over 30 frames"
    );
    assert_eq!(
        main_menu.activate(),
        None,
        "a second activation closes Credits"
    );
    assert!(!main_menu.credits_open());
    assert_eq!(main_menu.focus(), 3, "the credits overlay keeps the focus");

    // The Escape path closes the overlay directly and keeps the focus too.
    assert_eq!(main_menu.activate(), Some(menu::MenuAction::Credits));
    assert!(main_menu.credits_open());
    assert!(main_menu.close_credits());
    assert!(!main_menu.credits_open());
    assert!(
        !main_menu.close_credits(),
        "closing a closed overlay is a no-op"
    );
    assert_eq!(main_menu.focus(), 3, "Escape keeps the focus on Credits");

    // Keep a known focus across the resolution change and release the first
    // window before opening the 1024x768 one (the Xvfb screen is 1280x720).
    main_menu.set_focus(0);
    main_menu.move_focus(1);
    assert_eq!(main_menu.focus(), 1);
    drop(renderer);
    drop(window);

    // ---- 12b: 1024x768 alignment -------------------------------------------
    let small_window = Window::with_size("OpenStrike gl-smoke 1024", 1024, 768)
        .expect("SDL window + GL 2.1 context at 1024x768");
    small_window.load_gl();
    let (small_width, small_height) = small_window.size();
    assert_eq!(
        (small_width, small_height),
        (1024, 768),
        "the second window must be 1024x768"
    );
    let mut small_renderer = Renderer::new(small_width, small_height).expect("renderer");
    small_renderer
        .load_map(&menu_map)
        .expect("the menu scene must render at 1024x768");
    let layout_768 = menu::MenuLayout::new(small_width, small_height);
    assert_eq!(layout_768.size, (1024, 768));

    // Warm up the text cache of the new renderer, then check the panel lands
    // on the layout pixels and keeps the focus across the resolution change.
    small_renderer.draw_frame(&ui_camera, 0.0);
    let _ = main_menu.draw(&mut small_renderer);
    assert_eq!(
        main_menu.focus(),
        1,
        "the focus must survive a resolution change"
    );

    small_renderer.draw_frame(&ui_camera, 0.0);
    let without_small =
        gl::read_rgba_pixels(small_width, small_height).expect("readback 1024 before panel");
    small_renderer.draw_frame(&ui_camera, 0.0);
    let _ = main_menu.draw(&mut small_renderer);
    let with_small =
        gl::read_rgba_pixels(small_width, small_height).expect("readback 1024 after panel");
    assert_menu_panel(
        &without_small,
        &with_small,
        small_width,
        small_height,
        &layout_768,
    );

    let play_small = inset_point(layout_768.buttons[0], 6);
    let settings_small = inset_point(layout_768.buttons[1], 6);
    main_menu.set_focus(0);
    small_renderer.draw_frame(&ui_camera, 0.0);
    let _ = main_menu.draw(&mut small_renderer);
    let focus_play_small =
        gl::read_rgba_pixels(small_width, small_height).expect("readback 1024 with Play focused");
    assert_ne!(
        pixel_at(
            &with_small,
            small_width,
            small_height,
            play_small.0,
            play_small.1
        ),
        pixel_at(
            &focus_play_small,
            small_width,
            small_height,
            play_small.0,
            play_small.1
        ),
        "at 1024x768 Play must be highlighted only when focused"
    );
    assert_ne!(
        pixel_at(
            &with_small,
            small_width,
            small_height,
            settings_small.0,
            settings_small.1
        ),
        pixel_at(
            &focus_play_small,
            small_width,
            small_height,
            settings_small.0,
            settings_small.1
        ),
        "at 1024x768 Settings must be highlighted only when focused"
    );
    assert!(
        small_renderer.draw_calls() <= DRAW_CALL_BUDGET,
        "the 1024x768 menu frame made {} draw calls, over the {DRAW_CALL_BUDGET} budget",
        small_renderer.draw_calls()
    );
}
