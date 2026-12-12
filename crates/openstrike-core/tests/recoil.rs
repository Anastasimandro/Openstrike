// Copyright (c) 2026 OpenStrike Project
// recoil.rs is part of OpenStrike.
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

//! Recoil and spread of task `8b-3`: the accurate first shot, the pattern that
//! scales with the burst, the spread of movement, air and crouch, the recovery
//! after the trigger is released, the reproducibility of a seed, the
//! cross-platform hash of `H-19` and the allocation count.
//!
//! Every expected number is a hand figure of `sistemas/05_ARMAS_GRANADAS.md`
//! §5 or of a constant of the module, so a test fails when a rule moves.

#![allow(clippy::cast_possible_truncation)]
// The test walks a counter through the public API: every cast is a small
// counter value that fits the target type, and clippy cannot see the range.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::math::Vec3;
use openstrike_core::weapons::recoil::{
    angles_of, base_spread, direction_of, pattern, recoil_seed, shot_direction, spread_degrees,
    Recoil, BURST_RESET_TICKS, RECOIL_PATTERN_MAX, SPEED_SPREAD_REFERENCE, SPREAD_AIR,
    SPREAD_CROUCH_SCALE, SPREAD_MAX,
};
use openstrike_core::weapons::{weapon_data, WeaponId};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Looking at `-Z` with no pitch: the reference aim of most tests.
const FORWARD: Vec3 = Vec3::new(0.0, 0.0, -1.0);

/// Tolerance of an angle in degrees.
const ANGLE_TOLERANCE: f32 = 1e-3;

/// How far the direction of a shot is from `reference`, in degrees.
fn angle_between(reference: Vec3, direction: Vec3) -> f32 {
    // `acos` is not in `math`; the yaw and the pitch make the comparison exact
    // enough for a hand figure and keep the test on the same trigonometry the
    // module uses.
    let (yaw_a, pitch_a) = angles_of(reference);
    let (yaw_b, pitch_b) = angles_of(direction);
    let yaw = (yaw_b - yaw_a).abs();
    let pitch = (pitch_b - pitch_a).abs();
    yaw.max(pitch)
}

/// FNV-1a of a 32-bit value, the accumulator of the `H-19` hash.
fn fnv1a(state: u64, value: u32) -> u64 {
    let mut hash = state;
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

/// Hash of the `H-19` sequence: 1,000 shots of the AK-47 with a walking seed.
fn h19_hash() -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325_u64;
    let seed = recoil_seed(12_345, 7);
    for index in 0..1_000_u32 {
        let shot = shot_direction(
            WeaponId::Ak47,
            FORWARD,
            index % RECOIL_PATTERN_MAX as u32,
            100.0,
            index % 7 == 0,
            index % 3 == 0,
            seed.wrapping_add(index),
        );
        hash = fnv1a(hash, shot.x.to_bits());
        hash = fnv1a(hash, shot.y.to_bits());
        hash = fnv1a(hash, shot.z.to_bits());
    }
    hash
}

/// The first shot of a burst is accurate: no pattern offset and only the base
/// spread of the weapon.
#[test]
fn the_first_shot_is_accurate() {
    for weapon in [
        WeaponId::Ak47,
        WeaponId::M4A4,
        WeaponId::Deagle,
        WeaponId::Awp,
        WeaponId::Negev,
        WeaponId::Glock,
        WeaponId::P90,
    ] {
        let base = base_spread(weapon_data(weapon).category);
        let direction = shot_direction(weapon, FORWARD, 0, 0.0, false, false, recoil_seed(100, 1));
        let offset = angle_between(FORWARD, direction);
        assert!(
            offset <= base + ANGLE_TOLERANCE,
            "{weapon:?}: first shot is {offset}° off, base spread is {base}°"
        );
        // Standing still, the first shot is nearly the aim itself.
        assert!(offset <= 2.0, "{weapon:?}: first shot is {offset}° off");
    }
    // The knife and the C4 have no cone at all: the shot is the aim.
    for weapon in [WeaponId::Knife, WeaponId::C4] {
        let direction = shot_direction(weapon, FORWARD, 0, 0.0, false, false, 99);
        assert_eq!(direction, FORWARD, "{weapon:?} must not kick");
    }
}

/// Automatic fire scales: each shot of the burst is further from the aim.
#[test]
fn automatic_fire_scales_with_the_burst() {
    let seed = recoil_seed(2_000, 1);
    let first_pitch = angles_of(shot_direction(
        WeaponId::Ak47,
        FORWARD,
        0,
        0.0,
        false,
        false,
        seed,
    ))
    .1;
    let last_pitch = angles_of(shot_direction(
        WeaponId::Ak47,
        FORWARD,
        9,
        0.0,
        false,
        false,
        seed,
    ))
    .1;
    // The cone of one shot is wider than one step of the pattern, so a single
    // shot can go down; the burst as a whole climbs.
    assert!(
        last_pitch - first_pitch > 4.0,
        "ten shots of the AK-47 climb only {}°",
        last_pitch - first_pitch
    );

    // Later steps of the pattern climb further than the first one.
    let pattern = pattern(WeaponId::Ak47);
    assert_eq!(pattern.step(0), (0.0, 0.0));
    assert!(pattern.step(1).1 > pattern.step(0).1);
    assert!(pattern.step(5).1 > pattern.step(1).1);
    assert!(pattern.step(20).1 > pattern.step(5).1);
    // The pattern ends at the last step, not out of the array.
    assert_eq!(
        pattern.step(1_000),
        pattern.step(RECOIL_PATTERN_MAX as u32 - 1)
    );

    // The AWP kicks once and hard; a follow-up shot is above the aim.
    let (_, awp_pitch) = angles_of(shot_direction(
        WeaponId::Awp,
        FORWARD,
        1,
        0.0,
        false,
        false,
        seed,
    ));
    assert!(awp_pitch > 3.0, "AWP pitch after one shot: {awp_pitch}°");
}

/// The same seed and the same arguments give the same direction, bit for bit.
#[test]
fn the_same_seed_gives_the_same_direction() {
    for weapon in WeaponId::ALL {
        for index in 0..8_u32 {
            let seed = recoil_seed(500 + index, 3);
            let first = shot_direction(weapon, FORWARD, index, 180.0, false, true, seed);
            let second = shot_direction(weapon, FORWARD, index, 180.0, false, true, seed);
            assert_eq!(
                (first.x.to_bits(), first.y.to_bits(), first.z.to_bits()),
                (second.x.to_bits(), second.y.to_bits(), second.z.to_bits()),
                "{weapon:?} shot {index} is not reproducible"
            );
        }
    }
}

/// Two players, or two ticks, do not share a pattern.
#[test]
fn different_players_get_different_cones() {
    let first = recoil_seed(64, 1);
    let second = recoil_seed(64, 2);
    assert_ne!(first, second);
    let a = shot_direction(WeaponId::Ak47, FORWARD, 0, 150.0, false, false, first);
    let b = shot_direction(WeaponId::Ak47, FORWARD, 0, 150.0, false, false, second);
    assert_ne!(
        (a.x.to_bits(), a.z.to_bits()),
        (b.x.to_bits(), b.z.to_bits())
    );
}

/// Moving raises the spread, crouching lowers it and the air raises it most.
#[test]
fn movement_air_and_crouch_change_the_spread() {
    let still = spread_degrees(WeaponId::Ak47, 0.0, false, false, 0);
    let walking = spread_degrees(WeaponId::Ak47, 130.0, false, false, 0);
    let running = spread_degrees(WeaponId::Ak47, SPEED_SPREAD_REFERENCE, false, false, 0);
    let faster = spread_degrees(WeaponId::Ak47, 10_000.0, false, false, 0);
    assert_eq!(still, base_spread(weapon_data(WeaponId::Ak47).category));
    assert!(walking > still, "walking {walking} vs still {still}");
    assert!(running > walking, "running {running} vs walking {walking}");
    assert!(
        faster <= running + ANGLE_TOLERANCE,
        "the speed term is capped: {faster} vs {running}"
    );

    // Crouching lowers the cone, moving or not.
    assert!(
        spread_degrees(WeaponId::Ak47, 0.0, false, true, 0)
            < spread_degrees(WeaponId::Ak47, 0.0, false, false, 0)
    );
    let crouched_running = spread_degrees(WeaponId::Ak47, SPEED_SPREAD_REFERENCE, false, true, 0);
    assert!(
        crouched_running < running,
        "crouched running {crouched_running} vs running {running}"
    );
    assert!((crouched_running - running * SPREAD_CROUCH_SCALE).abs() <= ANGLE_TOLERANCE);

    // The air is worse than the ground at the same speed, and worse than
    // standing still.
    let air = spread_degrees(WeaponId::Ak47, 0.0, true, false, 0);
    let air_running = spread_degrees(WeaponId::Ak47, SPEED_SPREAD_REFERENCE, true, false, 0);
    assert!(air >= still + SPREAD_AIR - ANGLE_TOLERANCE, "air {air}");
    assert!(
        air_running > air,
        "running in the air {air_running} vs {air}"
    );

    // A burst widens the cone, up to the ceiling.
    let first = spread_degrees(WeaponId::Ak47, 0.0, false, false, 0);
    let later = spread_degrees(WeaponId::Ak47, 0.0, false, false, 5);
    assert!(later > first, "burst {later} vs first {first}");
    assert!(spread_degrees(WeaponId::Ak47, 10_000.0, true, false, 500) <= SPREAD_MAX);

    // A broken speed counts as still; the result is always usable.
    for speed in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -20.0] {
        let value = spread_degrees(WeaponId::M4A4, speed, false, false, 0);
        assert!(value.is_finite() && value >= 0.0, "speed {speed}: {value}");
    }
}

/// The pattern recovers: after half a second without a shot the burst restarts
/// and the next shot is the accurate first one again.
#[test]
fn the_pattern_recovers_after_firing_stops() {
    let mut recoil = Recoil::new(4_000, 2);
    assert_eq!(recoil.burst(), 0);
    for expected in 1..=6_u32 {
        let _ = recoil.shot(WeaponId::Ak47, FORWARD, 0.0, false);
        assert_eq!(recoil.burst(), expected);
    }

    // The shot after a burst is above the aim.
    let (_, pattern_pitch) = pattern(WeaponId::Ak47).step(7);
    assert!(pattern_pitch > 4.0, "pattern pitch {pattern_pitch}°");
    let (_, burst_pitch) = angles_of(recoil.shot(WeaponId::Ak47, FORWARD, 0.0, false));
    assert!(
        burst_pitch > 3.0,
        "the eighth shot is only {burst_pitch}° above the aim"
    );

    // One tick short of the reset the burst is still there.
    for _ in 1..BURST_RESET_TICKS {
        recoil.tick();
    }
    assert_eq!(recoil.burst(), 7);
    recoil.tick();
    assert_eq!(recoil.burst(), 0, "the burst must restart");

    // The next shot is accurate again.
    let first = recoil.shot(WeaponId::Ak47, FORWARD, 0.0, false);
    let offset = angle_between(FORWARD, first);
    assert!(offset <= 2.0, "the recovered first shot is {offset}° off");
    assert_eq!(recoil.burst(), 1);

    // A reseed also clears the burst.
    let _ = recoil.shot(WeaponId::Ak47, FORWARD, 0.0, false);
    recoil.reseed(9_999, 2);
    assert_eq!(recoil.burst(), 0);
    assert_eq!(recoil.seed(), recoil_seed(9_999, 2));
}

/// The stateful shot gives what the pure function gives.
#[test]
fn the_state_calls_the_pure_function() {
    let mut recoil = Recoil::new(123, 5);
    for index in 0..5_u32 {
        let from_state = recoil.shot(WeaponId::M4A4, FORWARD, 60.0, true);
        let expected = shot_direction(
            WeaponId::M4A4,
            FORWARD,
            index,
            60.0,
            true,
            false,
            recoil.seed(),
        );
        assert_eq!(from_state, expected, "shot {index}");
    }
}

/// Every weapon has a usable pattern and a usable base spread.
#[test]
fn every_weapon_has_a_pattern() {
    for weapon in WeaponId::ALL {
        let pattern = pattern(weapon);
        assert!(pattern.steps <= RECOIL_PATTERN_MAX, "{weapon:?}");
        let base = base_spread(weapon_data(weapon).category);
        assert!(
            base.is_finite() && (0.0..=2.0).contains(&base),
            "{weapon:?}"
        );
        let direction = shot_direction(weapon, FORWARD, 3, 200.0, false, false, 1);
        assert!(
            direction.x.is_finite() && direction.y.is_finite() && direction.z.is_finite(),
            "{weapon:?} produced a broken direction"
        );
        assert!(
            (direction.length() - 1.0).abs() <= 1e-3,
            "{weapon:?} direction is not a unit vector"
        );
    }
}

/// A broken aim is a valid direction, never a `NaN`.
#[test]
fn a_broken_aim_is_safe() {
    for aim in [
        Vec3::ZERO,
        Vec3::new(f32::NAN, 0.0, 0.0),
        Vec3::new(f32::INFINITY, 0.0, 0.0),
        Vec3::new(0.0, 100.0, 0.0),
        Vec3::new(0.0, -100.0, 0.0),
    ] {
        let direction = shot_direction(WeaponId::Ak47, aim, 5, 100.0, true, false, 3);
        assert!(
            direction.x.is_finite() && direction.y.is_finite() && direction.z.is_finite(),
            "aim {aim:?} produced {direction:?}"
        );
    }
    // Straight up is clamped below the pole, so the yaw stays defined.
    let (yaw, pitch) = angles_of(shot_direction(
        WeaponId::Knife,
        Vec3::new(0.0, 1.0, 0.0),
        0,
        0.0,
        false,
        false,
        0,
    ));
    assert!(yaw.is_finite() && pitch <= 90.0, "yaw {yaw} pitch {pitch}");
}

/// `H-19`: the hash of 1,000 shots is the same on every target.
///
/// The CI runs this test on Linux and on Windows; the constant below is the
/// value of both, which pins the arithmetic of the module to the same bits.
#[test]
fn the_thousand_shot_sequence_hashes_the_same_everywhere() {
    assert_eq!(h19_hash(), H19_HASH);
}

/// The `H-19` hash of the 1,000-shot sequence; recorded in the card's Result.
const H19_HASH: u64 = 167_371_994_925_565_971;

/// 1,000 shots allocate nothing: the module can run inside the tick.
#[test]
fn shots_do_not_allocate() {
    let mut recoil = Recoil::new(77, 4);
    assert_no_alloc(|| {
        for index in 0..1_000_u32 {
            let weapon = WeaponId::ALL[index as usize % WeaponId::ALL.len()];
            let airborne = index % 5 == 0;
            let direction = recoil.shot(weapon, direction_of(1.0, 2.0), 120.0, airborne);
            if index % 8 == 0 {
                recoil.tick();
            }
            assert!(direction.z.is_finite());
        }
    });
}
