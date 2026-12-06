// Copyright (c) 2026 OpenStrike Project
// gl_asan.rs is part of OpenStrike.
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

//! AddressSanitizer test of the GL wrappers (task `I-1`, CI job `asan`).
//!
//! `platform/gl.rs` is the only module of the application with `unsafe`
//! (`04_REFERENCIA_C99.md` §3), so this test hands the driver every kind of
//! buffer the wrappers pass it: a vertex-buffer upload over the 32-byte
//! `MapVertex` stride, a texture upload, the two shader sources and their
//! 1 KiB info logs, one draw and a full framebuffer readback. The ASan runtime
//! of the job then fails on any out-of-bounds access instead of letting the
//! driver read or write past the end silently.
//!
//! Like `gl_smoke.rs` it needs a real OpenGL 2.1 context, so it is gated twice:
//! by the Cargo feature `gl-smoke` (`[[test]] required-features`) and by
//! `target_os = "linux"`, because the Windows runners only expose GL 1.1. The
//! job runs it under `xvfb-run` with Mesa software GL, and it is not skipped or
//! ignored anywhere.
#![cfg(all(target_os = "linux", feature = "gl-smoke"))]

use openstrike::platform::{gl, window::Window};
use openstrike_core::map::MapVertex;

/// Minimal GLSL 1.20 vertex shader: one attribute, no uniforms.
const VERTEX_SOURCE: &str =
    "#version 120\nattribute vec3 a_position;\nvoid main() { gl_Position = vec4(a_position, 1.0); }\n";

/// Minimal GLSL 1.20 fragment shader.
const FRAGMENT_SOURCE: &str =
    "#version 120\nvoid main() { gl_FragColor = vec4(0.25, 0.5, 0.75, 1.0); }\n";

/// A triangle that covers the viewport in clip space.
fn triangle() -> [MapVertex; 3] {
    [
        MapVertex {
            pos: [-1.0, -1.0, 0.0],
            uv: [0.0, 0.0],
            light: [1.0, 1.0, 1.0],
        },
        MapVertex {
            pos: [3.0, -1.0, 0.0],
            uv: [2.0, 0.0],
            light: [1.0, 1.0, 1.0],
        },
        MapVertex {
            pos: [-1.0, 3.0, 0.0],
            uv: [0.0, 2.0],
            light: [1.0, 1.0, 1.0],
        },
    ]
}

#[test]
fn the_gl_wrappers_are_clean_under_asan() {
    let window = Window::with_size("OpenStrike asan", 64, 64).expect("SDL window + GL 2.1 context");
    window.load_gl();
    assert!(
        window.is_context_current(),
        "the GL context must be current on the test thread"
    );
    let (width, height) = window.size();
    let before = gl::live_objects();
    eprintln!("asan: {width}x{height} on {}", gl::renderer_string());

    // Vertex buffer: create, upload twice (the reload path), then point the
    // attribute at the stride and offsets of `MapVertex`.
    let vertices = triangle();
    let buffer = gl::create_vertex_buffer(&vertices).expect("vertex buffer");
    gl::upload_vertices(buffer, &vertices).expect("re-upload");
    gl::bind_array_buffer(buffer);

    // Texture: a 4x4 RGBA image on the stack, uploaded as one row block.
    let mut rgba = [0_u8; 4 * 4 * 4];
    for (index, byte) in rgba.iter_mut().enumerate() {
        *byte = u8::try_from(index % 256).unwrap_or(0);
    }
    let texture = gl::create_texture(4, 4, &rgba).expect("texture");
    gl::bind_texture(0, texture);
    // A buffer that does not match the requested size is rejected before any
    // GL call; the check is the reason the pointer above is in bounds.
    assert_eq!(
        gl::create_texture(4, 4, &rgba[..16]),
        Err(gl::GlError::ObjectCreate)
    );

    // Program: both sources and both info logs cross the FFI boundary.
    let program =
        gl::program_from_sources(VERTEX_SOURCE, FRAGMENT_SOURCE).expect("GLSL 1.20 program");
    let position = gl::attribute_location(program, c"a_position");
    assert!(position >= 0, "the vertex shader uses a_position");
    // The uniform setters must not call the driver for a location of -1.
    gl::set_matrix(-1, &[0.0; 16]);
    gl::set_int(-1, 0);

    gl::use_program(program);
    gl::enable_map_vertex_attribute(position, 3, 0);
    gl::configure_3d_state();
    gl::begin_frame(width, height, [0.0, 0.0, 0.0, 1.0]);
    gl::reset_draw_calls();
    gl::draw_arrays(0, 3);
    assert_eq!(gl::draw_calls(), 1, "draw_arrays must count the call");
    gl::disable_map_vertex_attribute(position);
    gl::use_program(0);

    // Full framebuffer readback into a heap buffer: the largest write of the
    // wrappers, and the one an off-by-one size would corrupt.
    let pixels = gl::read_rgba_pixels(width, height).expect("framebuffer readback");
    assert_eq!(
        pixels.len(),
        (width as usize) * (height as usize) * 4,
        "the readback must fill the whole viewport"
    );

    // The two SDL calls the real loop makes between two frames.
    window.swap();
    assert!(window.event_pump().is_ok(), "the event pump must open");

    gl::bind_array_buffer(0);
    gl::delete_buffer(buffer);
    gl::delete_texture(texture);
    gl::delete_program(program);

    let after = gl::live_objects();
    assert_eq!(
        before, after,
        "the wrappers leaked a GL object: {before:?} -> {after:?}"
    );
    eprintln!("asan: GL wrappers clean, live objects {after:?}");
}
