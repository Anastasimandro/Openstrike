// Copyright (c) 2026 OpenStrike Project
// grenade_effects.rs is part of OpenStrike.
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

//! Grenade effects of task `9b`: HE damage and fall-off, flash blindness by
//! angle and distance with recovery, smoke for 18 s blocking vision, fire for
//! 7 s with damage, decoy for 15 s, the fixed tables and the allocation count.
//!
//! Every expected number is a hand figure of `06_REFERENCIA_GAME.md` (System 9)
//! or of `sistemas/05_ARMAS_GRANADAS.md` §8; a change of the rule turns these
//! tests red.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::game::grenade_effects::{
    fire_damage, flash_strength, flash_ticks, he_damage, Blindness, GrenadeEffects, BLIND_SLOTS,
    DECOY_DURATION_TICKS, DECOY_RADIUS, DECOY_SLOTS, FIRE_DAMAGE_INTERVAL_TICKS,
    FIRE_DURATION_TICKS, FIRE_MAX_DAMAGE, FIRE_RADIUS, FIRE_SLOTS, FLASH_DURATION_TICKS,
    FLASH_RADIUS, HE_MAX_DAMAGE, HE_RADIUS, SMOKE_DURATION_TICKS, SMOKE_RADIUS, SMOKE_SLOTS,
};
use openstrike_core::game::grenades::GrenadeKind;
use openstrike_core::game::health::Health;
use openstrike_core::math::Vec3;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Ticks of the allocation test.
#[cfg(not(miri))]
const TICKS: usize = 1_000;

/// Ticks of the allocation test, cut down for Miri.
#[cfg(miri)]
const TICKS: usize = 8;

/// HE: the values of `06`, a linear fall-off and a kill after two hits.
#[test]
fn he_damages_with_fall_off_and_can_kill() {
    let origin = Vec3::new(10.0, 36.0, -20.0);
    assert_eq!(HE_RADIUS, 350.0);
    assert_eq!(HE_MAX_DAMAGE, 98);
    // At the centre: 98, half the radius: 49, at the radius and beyond: 0.
    assert_eq!(he_damage(origin, origin, 0).damage, 98);
    assert_eq!(
        he_damage(origin, Vec3::new(10.0, 36.0, -20.0 + 175.0), 0).damage,
        49
    );
    assert_eq!(
        he_damage(origin, Vec3::new(10.0, 36.0, -20.0 + 350.0), 0).damage,
        0
    );
    assert_eq!(
        he_damage(origin, Vec3::new(10.0, 36.0, -20.0 + 500.0), 0).damage,
        0
    );
    // Closer is always stronger.
    let mut previous = 0;
    for step in 0..=10 {
        let distance = 35.0 * step as f32;
        let damage = he_damage(origin, origin.add(Vec3::new(distance, 0.0, 0.0)), 0).damage;
        assert!(damage <= previous || step == 0);
        previous = damage;
    }
    // Armour absorbs at the ratio of 8e and is spent.
    let armoured = he_damage(origin, origin, 100);
    assert_eq!(armoured.damage, 49);
    assert!(armoured.armour_used > 0);
    // A full bar (100 HP) survives one 98-point blast with 2 HP and dies on
    // the second.
    let mut health = Health::new();
    assert!(!health.apply_damage(&he_damage(origin, origin, 0)));
    assert_eq!(health.hp(), 2);
    assert!(health.apply_damage(&he_damage(origin, origin, 0)));
    assert!(health.is_dead());
    // A broken input never damages.
    assert_eq!(
        he_damage(Vec3::new(f32::NAN, 0.0, 0.0), origin, 0).damage,
        0
    );
    assert_eq!(
        he_damage(origin, Vec3::new(f32::INFINITY, 0.0, 0.0), 0).damage,
        0
    );
}

/// Flash: stronger close and face-on, zero behind or outside the radius, and
/// the blindness recovers to zero.
#[test]
fn flash_blinds_by_angle_and_distance_and_recovers() {
    assert_eq!(FLASH_RADIUS, 500.0);
    assert_eq!(FLASH_DURATION_TICKS, 192);
    let viewer = Vec3::ZERO;
    let forward = Vec3::new(0.0, 0.0, -1.0);
    let close = flash_strength(Vec3::new(0.0, 0.0, -100.0), viewer, forward);
    let far = flash_strength(Vec3::new(0.0, 0.0, -400.0), viewer, forward);
    assert!(close > far && far > 0.0);
    // Looking sideways or away blinds nobody, and so does a flash past 500 u.
    assert_eq!(
        flash_strength(Vec3::new(100.0, 0.0, 0.0), viewer, forward),
        0.0
    );
    assert_eq!(
        flash_strength(Vec3::new(0.0, 0.0, 100.0), viewer, forward),
        0.0
    );
    assert_eq!(
        flash_strength(Vec3::new(0.0, 0.0, -500.0), viewer, forward),
        0.0
    );
    // Ticks scale with the strength and never pass the 3 s bound.
    assert_eq!(flash_ticks(0.0), 0);
    assert_eq!(flash_ticks(-1.0), 0);
    assert_eq!(flash_ticks(f32::NAN), 0);
    assert_eq!(flash_ticks(1.0), FLASH_DURATION_TICKS);
    assert_eq!(flash_ticks(50.0), FLASH_DURATION_TICKS);
    assert!(flash_ticks(0.5) < flash_ticks(1.0));

    let mut effects = GrenadeEffects::new();
    let strength = effects.flash(Vec3::new(0.0, 0.0, -100.0), 7, viewer, forward);
    assert!(strength > 0.0);
    assert_eq!(effects.blind_count(), 1);
    assert_eq!(effects.blindness(7).map(Blindness::viewer), Some(7));
    let peak = effects.blindness_alpha(7);
    assert!(peak > 0.0 && peak <= 1.0);
    let ticks = effects
        .blindness(7)
        .expect("the viewer is blind")
        .ticks_left();
    assert!(ticks > 0 && ticks <= FLASH_DURATION_TICKS);
    // A second weaker flash does not shorten the blindness.
    let weak = effects.flash(Vec3::new(0.0, 0.0, -450.0), 7, viewer, forward);
    assert!(weak > 0.0);
    assert_eq!(effects.blind_count(), 1);
    assert_eq!(
        effects.blindness(7).expect("still blind").ticks_left(),
        ticks
    );
    // Recovery: the alpha falls and the entry disappears after the duration.
    for _ in 0..ticks {
        effects.tick();
    }
    assert_eq!(effects.blind_count(), 0);
    assert_eq!(effects.blindness_alpha(7), 0.0);
    // A flash behind the viewer does nothing.
    assert_eq!(
        effects.flash(Vec3::new(0.0, 0.0, 100.0), 8, viewer, forward),
        0.0
    );
    assert_eq!(effects.blind_count(), 0);
}

/// Smoke lasts 18 s and blocks a line through its sphere.
#[test]
fn smoke_lasts_eighteen_seconds_and_blocks_vision() {
    assert_eq!(SMOKE_RADIUS, 144.0);
    assert_eq!(SMOKE_DURATION_TICKS, 18 * 64);
    let mut effects = GrenadeEffects::new();
    let index = effects
        .activate(GrenadeKind::Smoke, Vec3::new(0.0, 36.0, 0.0))
        .expect("an empty table accepts a smoke");
    assert_eq!(index, 0);
    assert_eq!(effects.smoke_count(), 1);
    let from = Vec3::new(-500.0, 36.0, 0.0);
    let through = Vec3::new(500.0, 36.0, 0.0);
    let over = Vec3::new(0.0, 500.0, 0.0);
    assert!(effects.blocks_vision(from, through), "through the volume");
    assert!(!effects.blocks_vision(from, over), "above the volume");
    let smoke = effects.smoke(index).expect("the smoke is active");
    assert_eq!(smoke.origin(), Vec3::new(0.0, 36.0, 0.0));
    assert_eq!(smoke.radius(), SMOKE_RADIUS);
    // Lasts the full 18 s: active after 1151 ticks, gone after the 1152nd.
    for _ in 0..SMOKE_DURATION_TICKS - 1 {
        effects.tick();
    }
    assert_eq!(effects.smoke_count(), 1);
    assert!(effects.blocks_vision(from, through));
    effects.tick();
    assert_eq!(effects.smoke_count(), 0);
    assert!(!effects.blocks_vision(from, through));
}

/// Fire lasts 7 s, pulses and deals damage inside its radius.
#[test]
fn fire_lasts_seven_seconds_and_damages() {
    assert_eq!(FIRE_RADIUS, 120.0);
    assert_eq!(FIRE_MAX_DAMAGE, 40);
    assert_eq!(FIRE_DURATION_TICKS, 7 * 64);
    assert_eq!(FIRE_DAMAGE_INTERVAL_TICKS, 64);
    let origin = Vec3::new(0.0, 0.0, 0.0);
    assert_eq!(fire_damage(origin, origin, 0).damage, 40);
    assert_eq!(fire_damage(origin, Vec3::new(60.0, 0.0, 0.0), 0).damage, 20);
    assert_eq!(fire_damage(origin, Vec3::new(120.0, 0.0, 0.0), 0).damage, 0);
    // Both fire kinds start the same area.
    for kind in [GrenadeKind::Molotov, GrenadeKind::Incendiary] {
        let mut effects = GrenadeEffects::new();
        assert_eq!(effects.activate(kind, origin), Some(0));
        assert_eq!(effects.fire_count(), 1);
        // The first tick is a damage pulse; the next one is not.
        effects.tick();
        let fire = effects.fire(0).expect("the fire is active");
        assert!(fire.pulsing());
        let mut health = Health::new();
        assert!(!health.apply_damage(&fire.damage_to(origin, 0)));
        assert_eq!(health.hp(), 60);
        effects.tick();
        assert!(!effects.fire(0).expect("still burning").pulsing());
        // The area burns for 7 s and then disappears.
        for _ in 2..FIRE_DURATION_TICKS {
            effects.tick();
        }
        assert_eq!(effects.fire_count(), 0);
    }
    // 7 pulses over the 7 s lifetime, one per second.
    let mut effects = GrenadeEffects::new();
    let _ = effects.activate(GrenadeKind::Molotov, origin);
    let mut pulses = 0_u32;
    for _ in 0..FIRE_DURATION_TICKS {
        effects.tick();
        if let Some(fire) = effects.fire(0) {
            if fire.pulsing() {
                pulses += 1;
            }
        }
    }
    assert_eq!(pulses, 7);
    assert_eq!(effects.fire_count(), 0);
    // A full health bar dies in the fire after a few pulses.
    let mut effects = GrenadeEffects::new();
    let _ = effects.activate(GrenadeKind::Molotov, origin);
    let mut health = Health::new();
    for _ in 0..FIRE_DURATION_TICKS {
        effects.tick();
        if let Some(fire) = effects.fire(0) {
            if fire.pulsing() {
                let hit = fire.damage_to(origin, 0);
                let _ = health.apply_damage(&hit);
            }
        }
    }
    assert!(health.is_dead(), "standing in the fire kills");
}

/// Decoy lasts 15 s, distracts inside its range and emits sound pulses.
#[test]
fn decoy_lasts_fifteen_seconds_and_distracts() {
    assert_eq!(DECOY_DURATION_TICKS, 15 * 64);
    let origin = Vec3::new(100.0, 0.0, 0.0);
    let mut effects = GrenadeEffects::new();
    assert_eq!(effects.activate(GrenadeKind::Decoy, origin), Some(0));
    assert_eq!(effects.decoy_count(), 1);
    assert!(effects.decoy_distracts(Vec3::ZERO));
    assert!(effects.decoy_distracts(Vec3::new(100.0 + DECOY_RADIUS - 1.0, 0.0, 0.0)));
    assert!(!effects.decoy_distracts(Vec3::new(100.0 + DECOY_RADIUS + 1.0, 0.0, 0.0)));
    // The first tick emits a sound pulse the listener hears.
    effects.tick();
    assert_eq!(effects.decoy_pulse(Vec3::ZERO), Some(origin));
    assert_eq!(
        effects.decoy_pulse(Vec3::new(100.0 + DECOY_RADIUS + 1.0, 0.0, 0.0)),
        None
    );
    // Lasts the full 15 s.
    for _ in 1..DECOY_DURATION_TICKS - 1 {
        effects.tick();
    }
    assert_eq!(effects.decoy_count(), 1);
    assert!(effects.decoy_distracts(Vec3::ZERO));
    effects.tick();
    assert_eq!(effects.decoy_count(), 0);
    assert!(!effects.decoy_distracts(Vec3::ZERO));
}

/// The fixed tables cap every effect, reject the overflow with a counter and
/// never touch the heap.
#[test]
fn the_fixed_tables_are_bounded_and_count_rejections() {
    assert_eq!(SMOKE_SLOTS, 16);
    assert_eq!(FIRE_SLOTS, 16);
    assert_eq!(DECOY_SLOTS, 16);
    assert_eq!(BLIND_SLOTS, 16);
    let mut effects = GrenadeEffects::new();
    for index in 0..SMOKE_SLOTS {
        assert_eq!(effects.add_smoke(Vec3::ZERO), Some(index));
    }
    assert_eq!(effects.add_smoke(Vec3::ZERO), None);
    assert_eq!(effects.activate(GrenadeKind::Smoke, Vec3::ZERO), None);
    assert_eq!(effects.rejected_count(), 2);
    assert_eq!(effects.smoke_count(), SMOKE_SLOTS);
    assert_eq!(effects.smoke(SMOKE_SLOTS), None);

    for index in 0..FIRE_SLOTS {
        assert_eq!(effects.add_fire(Vec3::ZERO), Some(index));
    }
    assert_eq!(effects.add_fire(Vec3::ZERO), None);
    for index in 0..DECOY_SLOTS {
        assert_eq!(effects.add_decoy(Vec3::ZERO), Some(index));
    }
    assert_eq!(effects.add_decoy(Vec3::ZERO), None);
    // A broken origin is refused and counted; HE/flash start no timed entry
    // and are not rejections.
    let rejected = effects.rejected_count();
    assert_eq!(effects.add_smoke(Vec3::new(f32::NAN, 0.0, 0.0)), None);
    assert_eq!(effects.rejected_count(), rejected + 1);
    assert_eq!(effects.activate(GrenadeKind::He, Vec3::ZERO), None);
    assert_eq!(effects.activate(GrenadeKind::Flash, Vec3::ZERO), None);
    assert_eq!(effects.rejected_count(), rejected + 1);
    effects.clear();
    assert_eq!(
        (
            effects.smoke_count(),
            effects.fire_count(),
            effects.decoy_count(),
            effects.blind_count()
        ),
        (0, 0, 0, 0)
    );
    // Every blind slot fills and the seventeenth viewer is rejected.
    for viewer in 0..BLIND_SLOTS as u8 {
        let strength = effects.flash(
            Vec3::new(0.0, 0.0, -50.0),
            viewer,
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, -1.0),
        );
        assert!(strength > 0.0);
    }
    assert_eq!(effects.blind_count(), BLIND_SLOTS);
    let _ = effects.flash(
        Vec3::new(0.0, 0.0, -50.0),
        99,
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -1.0),
    );
    assert_eq!(effects.blind_count(), BLIND_SLOTS);
    assert_eq!(effects.blind_at(BLIND_SLOTS), None);
}

/// The whole effects path allocates nothing: no heap in the 64 Hz loop.
#[test]
fn the_grenade_effects_allocate_nothing() {
    let mut effects = GrenadeEffects::new();
    assert_no_alloc(|| {
        for tick in 0..TICKS {
            if tick % 100 == 0 {
                let _ = effects.activate(GrenadeKind::Smoke, Vec3::new(0.0, 0.0, tick as f32));
                let _ = effects.activate(GrenadeKind::Molotov, Vec3::new(10.0, 0.0, 0.0));
                let _ = effects.activate(GrenadeKind::Incendiary, Vec3::new(-10.0, 0.0, 0.0));
                let _ = effects.activate(GrenadeKind::Decoy, Vec3::new(20.0, 0.0, 0.0));
            }
            let _ = effects.flash(
                Vec3::new(0.0, 0.0, -50.0),
                1,
                Vec3::ZERO,
                Vec3::new(0.0, 0.0, -1.0),
            );
            let _ =
                effects.blocks_vision(Vec3::new(-500.0, 64.0, 0.0), Vec3::new(500.0, 64.0, 0.0));
            let _ = effects.decoy_distracts(Vec3::ZERO);
            let _ = effects.decoy_pulse(Vec3::ZERO);
            let _ = effects.blindness_alpha(1);
            for index in 0..FIRE_SLOTS {
                if let Some(fire) = effects.fire(index) {
                    if fire.pulsing() {
                        let _ = fire.damage_to(Vec3::ZERO, 0);
                    }
                }
            }
            effects.tick();
        }
    });
    // The result stays observable, so the loop is not optimised away.
    assert_eq!(effects.blind_count(), 1, "the viewer stays blinded");
    assert!(effects.decoy_count() > 0, "the decoys stay active");
}
