// Copyright (c) 2026 OpenStrike Project
// determinism.rs is part of OpenStrike.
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

//! Cross-platform determinism of the simulation maths (H-19).
//!
//! The host and a predicting client must produce bit-identical results on
//! Windows and Linux (`04_REFERENCIA_C99.md` §6). This test runs a fixed
//! pseudo-simulation built only from the core maths and compares its `u64`
//! hash with the committed value; both CI operating systems must produce it.

use openstrike_core::math::{atan2_deg, cos_deg, sin_deg, sqrt, Mat4, Vec3};
use openstrike_core::types::TICK_DT;

/// Ticks of the pseudo-simulation.
const STEPS: u32 = 512;

/// FNV-1a offset basis (64 bit).
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a prime (64 bit).
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Expected hash; it must be identical on Windows and Linux CI (H-19).
const EXPECTED_HASH: u64 = 0x1122_d230_a521_9663;

#[inline]
fn mix(hash: u64, value: u32) -> u64 {
    (hash ^ u64::from(value)).wrapping_mul(FNV_PRIME)
}

fn simulation_hash() -> u64 {
    // `black_box` keeps the compiler from evaluating the whole loop at compile
    // time, so the hash covers the real `libm` calls of the target platform.
    let mut pos = Vec3::new(0.0, std::hint::black_box(36.0), 0.0);
    let mut vel = Vec3::new(std::hint::black_box(1.0), 0.0, 0.0);
    let mut yaw = 0.0_f32;
    let mut pitch = 12.0_f32;
    let mut slot = 0_usize;
    let mut hash = FNV_OFFSET;

    for _ in 0..STEPS {
        let forward = Vec3::new(sin_deg(yaw), 0.0, -cos_deg(yaw));
        vel = vel.add(forward.normalize().scale(250.0 * TICK_DT));
        if vel.length() > 3500.0 {
            vel = vel.normalize().scale(3500.0);
        }
        pos = pos.add(vel.scale(TICK_DT));

        let view = Mat4::fps_view(pos, yaw, pitch);
        hash = mix(hash, view.m[slot].to_bits());
        hash = mix(hash, pos.x.to_bits());
        hash = mix(hash, pos.y.to_bits());
        hash = mix(hash, pos.z.to_bits());
        hash = mix(hash, vel.length().to_bits());
        hash = mix(hash, atan2_deg(vel.x, -vel.z).to_bits());
        hash = mix(hash, sqrt(pos.length()).to_bits());

        slot = (slot + 1) % 16;
        yaw += 0.5;
        pitch += 0.25;
        if pitch > 40.0 {
            pitch = -40.0;
        }
    }

    hash
}

#[test]
fn maths_hash_is_identical_across_targets() {
    assert_eq!(
        simulation_hash(),
        EXPECTED_HASH,
        "the deterministic maths hash must be identical on Windows and Linux (H-19)"
    );
}
