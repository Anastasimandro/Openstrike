// Copyright (c) 2026 OpenStrike Project
// grenades_physics.rs is part of OpenStrike.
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

//! Grenade flight of task `9a`: the half-gravity parabola, the 0.45 bounce, the
//! rest threshold, the maps that may not be crossed, the fixed array of 16, the
//! `H-19` hash of a whole trajectory and the allocation count.
//!
//! Every expected number is a hand figure of `06_REFERENCIA_GAME.md` (System 9)
//! or of `sistemas/05_ARMAS_GRANADAS.md` §8; a change of the rule turns these
//! tests red.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::game::grenades::{
    throw_velocity, unit_aim, Grenade, GrenadeKind, GrenadeState, Grenades, BOUNCE_COEFFICIENT,
    GRAVITY_SCALE, GRENADE_SLOTS, REST_SPEED, THROW_SPEED,
};
use openstrike_core::math::Vec3;
use openstrike_core::physics::pmove::SV_GRAVITY;
use openstrike_core::physics::Broadphase;
use openstrike_core::types::TICK_DT;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Ticks of the allocation test.
#[cfg(not(miri))]
const TICKS: usize = 1_000;

/// Ticks of the allocation test, cut down for Miri.
#[cfg(miri)]
const TICKS: usize = 8;

/// FNV-1a offset basis (64 bit), as in `physics.rs`.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a prime (64 bit).
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// A flat floor of two triangles at `y = 0` (a `1024 × 1024` square).
fn floor_world() -> Broadphase {
    let vertices = [
        [
            Vec3::new(-512.0, 0.0, -512.0),
            Vec3::new(-512.0, 0.0, 512.0),
            Vec3::new(512.0, 0.0, -512.0),
        ],
        [
            Vec3::new(512.0, 0.0, -512.0),
            Vec3::new(-512.0, 0.0, 512.0),
            Vec3::new(512.0, 0.0, 512.0),
        ],
    ];
    Broadphase::build_from_vertices(&vertices)
}

/// A wall of two triangles in the plane `x = 100`, 400 units tall.
fn wall_world() -> Broadphase {
    let vertices = [
        [
            Vec3::new(100.0, -100.0, -200.0),
            Vec3::new(100.0, -100.0, 200.0),
            Vec3::new(100.0, 300.0, -200.0),
        ],
        [
            Vec3::new(100.0, 300.0, -200.0),
            Vec3::new(100.0, -100.0, 200.0),
            Vec3::new(100.0, 300.0, 200.0),
        ],
    ];
    Broadphase::build_from_vertices(&vertices)
}

/// A floor of two triangles at `y = 0` and a wall at `x = 100`, both facing the
/// inside of the box.
fn floor_and_wall_world() -> Broadphase {
    let vertices = [
        [
            Vec3::new(-8192.0, 0.0, -8192.0),
            Vec3::new(-8192.0, 0.0, 8192.0),
            Vec3::new(8192.0, 0.0, -8192.0),
        ],
        [
            Vec3::new(8192.0, 0.0, -8192.0),
            Vec3::new(-8192.0, 0.0, 8192.0),
            Vec3::new(8192.0, 0.0, 8192.0),
        ],
        [
            Vec3::new(100.0, 0.0, -200.0),
            Vec3::new(100.0, 0.0, 200.0),
            Vec3::new(100.0, 300.0, -200.0),
        ],
        [
            Vec3::new(100.0, 300.0, -200.0),
            Vec3::new(100.0, 0.0, 200.0),
            Vec3::new(100.0, 300.0, 200.0),
        ],
    ];
    Broadphase::build_from_vertices(&vertices)
}

/// The expected height of an explicit-Euler half-gravity parabola.
fn parabola_y(y0: f32, v0: f32, ticks: usize) -> f32 {
    let ticks = ticks as f32;
    let gravity = SV_GRAVITY * GRAVITY_SCALE;
    y0 + v0 * ticks * TICK_DT - gravity * TICK_DT * TICK_DT * ticks * (ticks + 1.0) / 2.0
}

/// FNV-1a of a 32-bit value, the accumulator of the `H-19` hash.
fn hash_u32(mut hash: u64, value: u32) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// FNV-1a of every position and velocity of a trajectory.
fn trajectory_hash(grenade: &Grenade, world: &Broadphase, ticks: usize) -> u64 {
    let mut hash = FNV_OFFSET;
    let mut flying = *grenade;
    for _ in 0..ticks {
        flying.tick(world);
        for value in [
            flying.position().x,
            flying.position().y,
            flying.position().z,
            flying.velocity().x,
            flying.velocity().y,
            flying.velocity().z,
        ] {
            hash = hash_u32(hash, value.to_bits());
        }
    }
    hash
}

/// Criterion 1: the flight is a parabola of half gravity (`06`, System 9).
#[test]
fn the_flight_is_a_half_gravity_parabola() {
    let world = Broadphase::build_from_vertices(&[]);
    let mut grenade = Grenade::new(
        GrenadeKind::He,
        Vec3::new(0.0, 100.0, 0.0),
        Vec3::new(100.0, 200.0, 0.0),
    );
    for ticks in 1..=64_usize {
        grenade.tick(&world);
        let expected_y = parabola_y(100.0, 200.0, ticks);
        let expected_x = 100.0 * ticks as f32 * TICK_DT;
        assert!(
            (grenade.position().y - expected_y).abs() <= 1e-3,
            "tick {ticks}: y {} vs {expected_y}",
            grenade.position().y
        );
        assert!(
            (grenade.position().x - expected_x).abs() <= 1e-3,
            "tick {ticks}: x {} vs {expected_x}",
            grenade.position().x
        );
        assert_eq!(grenade.position().z, 0.0);
    }
    // The apex is lower than a full-gravity flight would reach: the grenade
    // still has upward speed after 32 ticks with half gravity.
    assert!((grenade.velocity().y - (200.0 - 400.0 * 64.0 * TICK_DT)).abs() <= 1e-3);
}

/// Criterion 2: every bounce keeps 0.45 of the incoming speed.
#[test]
fn every_bounce_keeps_forty_five_percent() {
    let world = floor_world();
    let mut grenade = Grenade::new(
        GrenadeKind::He,
        Vec3::new(0.0, 128.0, 0.0),
        Vec3::new(30.0, -400.0, 0.0),
    );
    let mut bounces = 0;
    let mut previous = grenade.velocity().y;
    let mut previous_speed = grenade.velocity().length();
    for _ in 0..400 {
        grenade.tick(&world);
        let current = grenade.velocity().y;
        if current > 0.0 && previous < 0.0 {
            let before = previous_speed;
            let after = grenade.velocity().length();
            let ratio = after / before;
            assert!(
                (ratio - BOUNCE_COEFFICIENT).abs() <= 0.05,
                "bounce {bounces}: ratio {ratio} (before {before}, after {after})"
            );
            bounces += 1;
        }
        previous = current;
        previous_speed = grenade.velocity().length();
    }
    assert!(bounces >= 2, "only {bounces} bounce(s) were seen");
}

/// Criterion 2: a grenade on the floor comes to rest and stays there.
#[test]
fn a_grenade_comes_to_rest_and_stays_put() {
    let world = floor_world();
    let mut grenade = Grenade::new(
        GrenadeKind::Smoke,
        Vec3::new(0.0, 4.0, 0.0),
        Vec3::new(10.0, -50.0, 0.0),
    );
    let mut rested_at = None;
    for tick in 0..1_000 {
        grenade.tick(&world);
        if grenade.state() == GrenadeState::Resting {
            rested_at = Some(tick);
            break;
        }
    }
    let tick = rested_at.expect("the grenade must rest inside a second of flight");
    assert!(tick < 1_000);
    assert_eq!(grenade.velocity(), Vec3::ZERO);
    assert!(grenade.velocity().length() < REST_SPEED);
    let resting_at = grenade.position();
    for _ in 0..200 {
        grenade.tick(&world);
    }
    assert_eq!(grenade.position(), resting_at, "a resting grenade moved");
    assert_eq!(grenade.state(), GrenadeState::Resting);
}

/// Criterion 3: a fast grenade cannot fall through the floor.
#[test]
fn a_fast_fall_does_not_cross_the_floor() {
    let world = floor_world();
    let mut grenade = Grenade::new(
        GrenadeKind::He,
        Vec3::new(0.0, 400.0, 0.0),
        Vec3::new(0.0, -6_000.0, 0.0),
    );
    for tick in 0..200 {
        grenade.tick(&world);
        assert!(
            grenade.position().y >= -1e-3,
            "tick {tick}: the grenade fell to {}",
            grenade.position().y
        );
    }
    // It bounced back up, so the floor was seen.
    assert!(grenade.position().y > 0.0);
}

/// Criterion 3: a fast grenade cannot pass through a wall.
#[test]
fn a_fast_throw_does_not_cross_a_wall() {
    let world = wall_world();
    let mut grenade = Grenade::new(
        GrenadeKind::He,
        Vec3::new(0.0, 40.0, 0.0),
        Vec3::new(6_000.0, 0.0, 0.0),
    );
    let mut bounced = false;
    for tick in 0..100 {
        grenade.tick(&world);
        assert!(
            grenade.position().x < 100.0,
            "tick {tick}: the grenade crossed the wall to {}",
            grenade.position().x
        );
        if grenade.velocity().x < 0.0 {
            bounced = true;
        }
    }
    assert!(bounced, "the wall did not reverse the throw");
}

/// Criterion 3 on one map: floor and wall of the same grid.
#[test]
fn a_thrown_grenade_stays_inside_the_box() {
    let world = floor_and_wall_world();
    let mut grenade = Grenade::new(
        GrenadeKind::Molotov,
        Vec3::new(0.0, 64.0, 0.0),
        Vec3::new(2_000.0, 300.0, 0.0),
    );
    for tick in 0..600 {
        grenade.tick(&world);
        assert!(grenade.position().x < 100.0, "tick {tick}: x");
        assert!(
            grenade.position().y >= -1e-3,
            "tick {tick}: the grenade left the box at {:?} with {:?}",
            grenade.position(),
            grenade.velocity()
        );
    }
}

/// Criterion 4: the array stops at 16 and reports the refusal.
#[test]
fn the_array_keeps_at_most_sixteen_grenades() {
    let world = floor_world();
    let mut table = Grenades::new();
    for index in 0..GRENADE_SLOTS {
        let slot = table.throw(GrenadeKind::He, Vec3::new(0.0, 64.0, 0.0), Vec3::ZERO);
        assert_eq!(slot, Some(index));
    }
    assert!(table.is_full());
    assert_eq!(
        table.throw(GrenadeKind::Flash, Vec3::new(0.0, 64.0, 0.0), Vec3::ZERO),
        None
    );
    assert_eq!(table.count(), 16);
    assert_eq!(table.rejected_count(), 1);
    // A removed slot is free again and takes the next throw.
    assert!(table.remove(3).is_some());
    assert_eq!(table.count(), 15);
    assert!(table.is_free(3));
    assert!(table
        .throw(GrenadeKind::Decoy, Vec3::new(0.0, 64.0, 0.0), Vec3::ZERO)
        .is_some());
    assert_eq!(table.count(), 16);

    table.tick(&world);
    for index in 0..GRENADE_SLOTS {
        assert!(table.get(index).is_some(), "slot {index} is empty");
    }
    table.clear();
    assert_eq!(table.count(), 0);
}

/// The six kinds travel the same way; only the timer differs.
#[test]
fn all_six_kinds_fly_the_same_way() {
    let world = Broadphase::build_from_vertices(&[]);
    let origin = Vec3::new(0.0, 64.0, 0.0);
    let velocity = throw_velocity(Vec3::new(1.0, 0.5, 0.0), THROW_SPEED);
    let mut expected: Option<Grenade> = None;
    for kind in GrenadeKind::ALL {
        let mut grenade = Grenade::new(kind, origin, velocity);
        for _ in 0..16 {
            grenade.tick(&world);
        }
        match expected {
            None => expected = Some(grenade),
            Some(reference) => {
                assert_eq!(grenade.position(), reference.position(), "{kind:?}");
                assert_eq!(grenade.velocity(), reference.velocity(), "{kind:?}");
            }
        }
        assert_eq!(
            grenade.timer_ticks(),
            kind.duration_ticks().saturating_sub(16)
        );
    }
    // A zero aim drops the grenade instead of leaving it in the player.
    assert_eq!(unit_aim(Vec3::ZERO), Vec3::new(0.0, -1.0, 0.0));
    assert!(throw_velocity(Vec3::new(f32::NAN, 0.0, 0.0), THROW_SPEED).y < 0.0);
}

/// `H-19`: the hash of a 512-tick trajectory is the same on every target.
#[test]
fn the_trajectory_hashes_the_same_everywhere() {
    assert_eq!(h19_hash(), H19_HASH);
}

/// The `H-19` hash of the 512-tick trajectory; recorded in the card's Result.
///
/// The Windows job of run `9a` printed this value; the Linux job must print the
/// same, or the arithmetic of the module is not portable.
const H19_HASH: u64 = 1_030_839_618_050_519_675;

/// 512 ticks of a thrown grenade in the box, hashed.
fn h19_hash() -> u64 {
    let world = floor_and_wall_world();
    let grenade = Grenade::new(
        GrenadeKind::He,
        Vec3::new(-50.0, 80.0, 20.0),
        throw_velocity(Vec3::new(0.8, 0.6, 0.1), THROW_SPEED),
    );
    trajectory_hash(&grenade, &world, 512)
}

/// Criterion 5: 16 grenades and 1 000 ticks allocate nothing.
#[test]
fn grenades_do_not_allocate() {
    let world = floor_and_wall_world();
    let mut table = Grenades::new();
    for _ in 0..GRENADE_SLOTS {
        table.throw(
            GrenadeKind::He,
            Vec3::new(0.0, 64.0, 0.0),
            throw_velocity(Vec3::new(1.0, 0.5, 0.0), THROW_SPEED),
        );
    }
    assert_no_alloc(|| {
        for _ in 0..TICKS {
            table.tick(&world);
        }
    });
    assert_eq!(table.count(), 16);
}
