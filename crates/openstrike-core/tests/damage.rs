// Copyright (c) 2026 OpenStrike Project
// damage.rs is part of OpenStrike.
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

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
// The test walks a counter through the public API: every cast is a small
// counter value that fits the target type, and clippy cannot see the range.

//! Damage of task `8b-2`: the zone order, the distance fall-off, armour and
//! helmet, the armour that runs out, the unusable input and the allocation
//! count.
//!
//! Every expected number is a hand figure of `sistemas/05_ARMAS_GRANADAS.md`
//! §4 and of the VERIFIED rows of `06_REFERENCIA_GAME.md`, so the tests fail if
//! a rule or a row moves.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::weapons::damage::{
    armour_ratio, calculate, range_modifier, DamageResult, HitZone, ARMOUR_MAX, LEG_DAMAGE_SCALE,
};
use openstrike_core::weapons::{weapon_data, WeaponCategory, WeaponId};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Zone order for one weapon, without armour and at point blank.
#[test]
fn head_beats_body_beats_legs() {
    for weapon in [
        WeaponId::Glock,
        WeaponId::Deagle,
        WeaponId::Ak47,
        WeaponId::M4A4,
        WeaponId::Awp,
        WeaponId::Negev,
    ] {
        let head = calculate(weapon, HitZone::Head, 0.0, 0, false);
        let body = calculate(weapon, HitZone::Body, 0.0, 0, false);
        let legs = calculate(weapon, HitZone::Legs, 0.0, 0, false);
        assert!(
            head.damage > body.damage && body.damage > legs.damage,
            "{weapon:?}: head {} body {} legs {}",
            head.damage,
            body.damage,
            legs.damage
        );
        assert_eq!(head.zone, HitZone::Head);
        assert_eq!(legs.zone, HitZone::Legs);
        assert!(!head.hit_armour);
        assert_eq!(head.armour_used, 0);
    }
}

/// Point blank, no armour: the numbers are the rows of `06`.
#[test]
fn point_blank_damage_is_the_row_of_06() {
    let rows = [
        (WeaponId::Ak47, 143, 36),
        (WeaponId::M4A4, 131, 33),
        (WeaponId::Awp, 459, 115),
        (WeaponId::Deagle, 158, 53),
        (WeaponId::Glock, 46, 28),
    ];
    for (weapon, head, body) in rows {
        let data = weapon_data(weapon);
        assert_eq!(head, data.head_damage);
        assert_eq!(body, data.body_damage);
        assert_eq!(
            calculate(weapon, HitZone::Head, 0.0, 0, false).damage,
            head,
            "{weapon:?} head"
        );
        assert_eq!(
            calculate(weapon, HitZone::Body, 0.0, 0, false).damage,
            body,
            "{weapon:?} body"
        );
    }
}

/// The head value of the table is about four times the body value; the rule
/// adds nothing on top of it.
#[test]
fn the_head_row_is_already_the_four_times_value() {
    for weapon in [WeaponId::Ak47, WeaponId::M4A4, WeaponId::Awp] {
        let data = weapon_data(weapon);
        let ratio = f32::from(data.head_damage) / f32::from(data.body_damage);
        assert!(
            (3.9..=4.05).contains(&ratio),
            "{weapon:?} head/body ratio {ratio}"
        );
        let body = calculate(weapon, HitZone::Body, 0.0, 0, false).damage;
        let head = calculate(weapon, HitZone::Head, 0.0, 0, false).damage;
        assert_eq!(head, data.head_damage);
        assert_eq!(body, data.body_damage);
    }
}

/// Legs are three quarters of the body value, rounded to an integer.
#[test]
fn legs_are_three_quarters_of_the_body() {
    let body = weapon_data(WeaponId::Ak47).body_damage;
    let expected = (f32::from(body) * LEG_DAMAGE_SCALE).round() as u16;
    assert_eq!(
        calculate(WeaponId::Ak47, HitZone::Legs, 0.0, 0, false).damage,
        expected
    );
    // 36 × 0.75 = 27 HP.
    assert_eq!(expected, 27);
}

/// Damage falls with distance; the knife keeps its value.
#[test]
fn damage_falls_with_distance() {
    let mut previous = calculate(WeaponId::Ak47, HitZone::Body, 0.0, 0, false).damage;
    assert_eq!(previous, 36);
    for distance in [200.0, 500.0, 1_000.0, 2_000.0, 4_000.0] {
        let current = calculate(WeaponId::Ak47, HitZone::Body, distance, 0, false).damage;
        assert!(
            current <= previous,
            "at {distance} u: {current} after {previous}"
        );
        previous = current;
    }
    assert!(previous < 36, "4 000 u must lose damage: {previous}");
    assert!(
        previous > 20,
        "4 000 u must not wipe the damage: {previous}"
    );

    // The knife does not fall off: 40 u and 4 000 u are the same.
    assert_eq!(
        calculate(WeaponId::Knife, HitZone::Body, 0.0, 0, false).damage,
        40
    );
    assert_eq!(
        calculate(WeaponId::Knife, HitZone::Body, 4_000.0, 0, false).damage,
        40
    );
}

/// Armour cuts the damage of the body and is spent.
#[test]
fn armour_reduces_damage_and_is_consumed() {
    let bare = calculate(WeaponId::Ak47, HitZone::Body, 0.0, 0, false);
    let armoured = calculate(WeaponId::Ak47, HitZone::Body, 0.0, 100, false);
    assert!(armoured.damage < bare.damage);
    assert!(armoured.hit_armour);
    assert!(armoured.armour_used > 0);
    assert!(armoured.absorbed > 0);
    assert!(
        !armoured.armour_broken,
        "100 armour cannot break on one AK hit"
    );
    // AK-47: penetration 2 → 0.70 through, 30 % absorbed at a cost of 0.5.
    assert_eq!(armoured.damage, 25);
    assert_eq!(armoured.absorbed, 11);
    assert_eq!(armoured.armour_used, 6);
    // Nothing is left over: health damage plus absorbed is the base damage.
    let total = u32::from(armoured.damage) + u32::from(armoured.absorbed);
    assert_eq!(total, u32::from(bare.damage));
}

/// The helmet, not the armour, is what protects the head.
#[test]
fn the_helmet_is_what_protects_the_head() {
    let bare = calculate(WeaponId::Ak47, HitZone::Head, 0.0, 0, false);
    let with_armour = calculate(WeaponId::Ak47, HitZone::Head, 0.0, 100, false);
    let with_helmet = calculate(WeaponId::Ak47, HitZone::Head, 0.0, 100, true);

    assert_eq!(bare.damage, 143);
    assert_eq!(with_armour.damage, 143, "no helmet, no protection");
    assert!(!with_armour.hit_armour);
    assert_eq!(with_armour.armour_used, 0);

    assert!(with_helmet.hit_armour);
    assert!(with_helmet.damage < bare.damage);
    assert!(with_helmet.armour_used > 0);
    // No helmet is still no protection when the armour is low.
    let low = calculate(WeaponId::Ak47, HitZone::Head, 0.0, 10, false);
    assert_eq!(low.damage, 143);
    assert_eq!(low.armour_used, 0);
}

/// An armour too small for the hit absorbs what it can and breaks.
#[test]
fn a_low_armour_absorbs_what_it_has_and_breaks() {
    let hit = calculate(WeaponId::Awp, HitZone::Body, 0.0, 1, false);
    assert!(hit.hit_armour);
    assert!(hit.armour_broken);
    assert_eq!(hit.armour_used, 1);
    // One point of armour pays two points of damage.
    assert_eq!(hit.absorbed, 2);
    assert_eq!(hit.damage, 113, "115 - 2 through a broken armour");

    // Full armour on the same shot never breaks and keeps 85 % (pen 3).
    let full = calculate(WeaponId::Awp, HitZone::Body, 0.0, 100, false);
    assert!(!full.armour_broken);
    assert_eq!(full.damage, 98);
    assert_eq!(full.absorbed, 17);
    assert_eq!(full.armour_used, 9);
}

/// The penetration column of `06` sets how much armour helps.
#[test]
fn more_penetration_keeps_more_damage() {
    assert!(armour_ratio(1) < armour_ratio(2));
    assert!(armour_ratio(2) < armour_ratio(3));
    // Same body value, different rows: the pistol with pen 1 loses more.
    let glock = calculate(WeaponId::Glock, HitZone::Body, 0.0, 100, false);
    let glock_bare = calculate(WeaponId::Glock, HitZone::Body, 0.0, 0, false);
    assert_eq!(weapon_data(WeaponId::Glock).penetration, 1);
    assert_eq!(glock.damage, 14, "28 at 0.50");
    assert_eq!(glock_bare.damage, 28);
}

/// Armour above the maximum is cut to 100, not trusted.
#[test]
fn armour_is_clamped_to_the_maximum() {
    let full = calculate(WeaponId::Ak47, HitZone::Body, 0.0, ARMOUR_MAX, false);
    let too_much = calculate(WeaponId::Ak47, HitZone::Body, 0.0, u8::MAX, false);
    assert_eq!(full, too_much);
    assert_eq!(too_much.armour_used, 6);
}

/// A weapon with no damage and a broken distance are no-damage results.
#[test]
fn an_unusable_input_is_no_damage() {
    for distance in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let hit = calculate(WeaponId::Ak47, HitZone::Body, distance, 100, true);
        assert_eq!(
            hit,
            DamageResult::none(HitZone::Body),
            "distance {distance}"
        );
        assert_eq!(hit.damage, 0);
        assert_eq!(hit.armour_used, 0);
    }
    // A negative distance counts as 0.
    assert_eq!(
        calculate(WeaponId::Ak47, HitZone::Body, -50.0, 0, false),
        calculate(WeaponId::Ak47, HitZone::Body, 0.0, 0, false)
    );
    // The C4 does no bullet damage, and its zone still comes back.
    let c4 = calculate(WeaponId::C4, HitZone::Head, 0.0, 0, false);
    assert_eq!(c4.damage, 0);
    assert_eq!(c4.zone, HitZone::Head);
    assert_eq!(c4, DamageResult::none(HitZone::Head));
}

/// The function is pure: the same call twice gives the same value.
#[test]
fn the_same_hit_always_gives_the_same_damage() {
    for weapon in WeaponId::ALL {
        for zone in [HitZone::Head, HitZone::Body, HitZone::Legs] {
            for armour in [0, 1, 50, 100] {
                let first = calculate(weapon, zone, 731.5, armour, true);
                let second = calculate(weapon, zone, 731.5, armour, true);
                assert_eq!(first, second, "{weapon:?} {zone:?} {armour}");
            }
        }
        assert!(range_modifier(weapon_data(weapon).category) > 0.0);
    }
}

/// 1,000 hits allocate nothing: the function can run inside the tick.
#[test]
fn damage_calculations_do_not_allocate() {
    let weapons = WeaponId::ALL;
    assert_no_alloc(|| {
        for index in 0..1_000_usize {
            let weapon = weapons[index % weapons.len()];
            let zone = match index % 3 {
                0 => HitZone::Head,
                1 => HitZone::Body,
                _ => HitZone::Legs,
            };
            let hit = calculate(
                weapon,
                zone,
                index as f32,
                (index % 101) as u8,
                index % 2 == 0,
            );
            assert!(hit.damage <= 1_000);
        }
    });
}

/// Every category of the table has a defined range modifier.
#[test]
fn every_category_has_a_range_modifier() {
    assert_eq!(WeaponCategory::ALL.len(), 7);
    for category in WeaponCategory::ALL {
        let modifier = range_modifier(category);
        assert!(modifier > 0.0 && modifier <= 1.0, "{category:?}");
    }
}
