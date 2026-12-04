// Copyright (c) 2026 OpenStrike Project
// math_parity.rs is part of OpenStrike.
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

//! Parity between [`openstrike_core::math`] and the C baseline trace.
//!
//! The C trace is `golden/math.json`, produced by `legacy-c/tests/golden_dump.c`
//! from the fixed inputs listed in `golden/MANIFEST.md`. The repository
//! `.gitignore` excludes every `golden/` directory, so the same trace is
//! committed as `tests/data/math_golden.json` and embedded with `include_str!`
//! (no file I/O, so the test also runs under Miri). Tolerance: `1e-5`
//! relative, as required by task `M-3`.

use openstrike_core::math::{Mat4, Vec3};

/// Golden trace, embedded at compile time.
const GOLDEN: &str = include_str!("data/math_golden.json");

/// Relative tolerance required by the task.
const TOLERANCE: f64 = 1e-5;

fn golden() -> serde_json::Value {
    serde_json::from_str(GOLDEN).expect("math golden trace must be valid JSON")
}

fn entry<'a>(golden: &'a serde_json::Value, key: &str) -> &'a Vec<serde_json::Value> {
    golden[key]
        .as_array()
        .unwrap_or_else(|| panic!("golden entry `{key}` must be an array"))
}

fn numbers(golden: &serde_json::Value, key: &str) -> Vec<f64> {
    entry(golden, key)
        .iter()
        .map(|value| {
            value
                .as_f64()
                .unwrap_or_else(|| panic!("golden entry `{key}` must contain numbers"))
        })
        .collect()
}

fn assert_close(actual: f32, expected: f64, context: &str) {
    let actual = f64::from(actual);
    let tolerance = TOLERANCE * expected.abs().max(1.0);
    assert!(
        (actual - expected).abs() <= tolerance,
        "{context}: expected {expected}, got {actual} (tolerance {tolerance})"
    );
}

fn assert_matrix_close(actual: &Mat4, expected: &[f64], context: &str) {
    assert_eq!(
        expected.len(),
        16,
        "{context}: a 4x4 matrix has 16 elements"
    );
    for (index, value) in expected.iter().enumerate() {
        assert_close(actual.m[index], *value, &format!("{context}[{index}]"));
    }
}

fn assert_vector_close(actual: Vec3, expected: &[f64], context: &str) {
    assert_eq!(expected.len(), 3, "{context}: a Vec3 has 3 components");
    assert_close(actual.x, expected[0], &format!("{context}.x"));
    assert_close(actual.y, expected[1], &format!("{context}.y"));
    assert_close(actual.z, expected[2], &format!("{context}.z"));
}

#[test]
fn perspective_matches_the_c_trace() {
    let golden = golden();
    let expected = numbers(&golden, "perspective_90_16_9_0_1_1000");
    let actual = Mat4::perspective(90.0, 16.0 / 9.0, 0.1, 1000.0);
    assert_matrix_close(&actual, &expected, "perspective");
}

#[test]
fn look_at_matches_the_c_trace() {
    let golden = golden();
    let expected = numbers(&golden, "look_at_0_0_5_to_0_0_0_up_0_1_0");
    let actual = Mat4::look_at(
        Vec3::new(0.0, 0.0, 5.0),
        Vec3::ZERO,
        Vec3::new(0.0, 1.0, 0.0),
    );
    assert_matrix_close(&actual, &expected, "look_at");
}

#[test]
fn fps_view_matches_the_c_trace() {
    let golden = golden();
    let expected = numbers(&golden, "fps_view_0_0_0_yaw45_pitch30");
    let actual = Mat4::fps_view(Vec3::ZERO, 45.0, 30.0);
    assert_matrix_close(&actual, &expected, "fps_view");
}

#[test]
fn normalize_and_cross_match_the_c_trace() {
    let golden = golden();
    assert_vector_close(
        Vec3::new(3.0, 4.0, 0.0).normalize(),
        &numbers(&golden, "normalize_3_4_0"),
        "normalize",
    );
    assert_vector_close(
        Vec3::new(1.0, 0.0, 0.0).cross(Vec3::new(0.0, 1.0, 0.0)),
        &numbers(&golden, "cross_1_0_0_x_0_1_0"),
        "cross",
    );
}
