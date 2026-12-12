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

//! Damage (`8b-2`): the pure function that turns an impact into HP damage.
//!
//! [`calculate`] reads one row of the `8a` table and returns the damage of a
//! hit. It never writes state, never allocates and never draws a random
//! number, so the host and a predicting client get the same number
//! (`04_REFERENCIA_C99.md` §6). Applying the damage to HP and the death check
//! belong to `8e`; the grenades belong to `9b`.
//!
//! The rules of `sistemas/05_ARMAS_GRANADAS.md` §4, in order:
//!
//! 1. **Zone.** Head is [`WeaponData::head_damage`], body is
//!    [`WeaponData::body_damage`] and legs are [`LEG_DAMAGE_SCALE`] (0.75) of
//!    the body value. `06_REFERENCIA_GAME.md` says "head ≈ 4× body", and the
//!    table already holds that value (AK-47 143/36, M4A4 131/33, AWP 459/115),
//!    so no multiplier is applied on top. The knife has 40/40 and therefore no
//!    head bonus.
//! 2. **Distance.** The category gives a range modifier, applied once per
//!    [`FALLOFF_DISTANCE`] (500 u): the factor is `modifier ^ (distance / 500)`,
//!    evaluated as the whole power at each completed step and a linear
//!    interpolation inside the step, so it needs no platform maths library
//!    (`libm::powf` is inline assembly on x86 and Miri cannot run it). At 0 u
//!    the factor is 1.0, so the table numbers are the point-blank values. The
//!    knife and the C4 do not lose damage.
//! 3. **Armour.** Armour of 0 protects nothing. Armour above 0 keeps
//!    [`armour_ratio`] of the damage (a function of the `penetracion` column
//!    of `06`: 1 → 0.50, 2 → 0.70, 3 → 0.85) and spends armour points at
//!    [`ARMOUR_COST_SCALE`] (0.5) per absorbed point of damage. A head hit is
//!    protected only when the helmet is worn. When the armour cannot pay the
//!    full cost it absorbs what it has (2 points per point of armour) and the
//!    rest reaches the health, with `armour_broken` set.
//!
//! The armour, fall-off and penetration figures are TUNING values: `06` fixes
//! the base damage of the VERIFIED rows and leaves this rule to `8b-2`. They
//! are recorded in `sistemas/05_ARMAS_GRANADAS.md` §4 and in the card's Result.
//! No value of `06` changes.

use crate::weapons::table::{weapon_data, WeaponCategory, WeaponData, WeaponId};

/// Damage on the legs as a fraction of the body value (0.75).
pub const LEG_DAMAGE_SCALE: f32 = 0.75;

/// Distance of one application of the range modifier, in world units (500 u).
pub const FALLOFF_DISTANCE: f32 = 500.0;

/// Largest number of fall-off steps one hit evaluates (64 × 500 u = 32,000 u),
/// which no v1 map reaches. It bounds the loop of [`integer_power`].
pub const MAX_FALLOFF_STEPS: f32 = 64.0;

/// Highest armour value the rule accepts; a bigger value is cut to this one.
pub const ARMOUR_MAX: u8 = 100;

/// Armour points spent per point of damage the armour absorbs (0.5).
pub const ARMOUR_COST_SCALE: f32 = 0.5;

/// Where the bullet hit the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HitZone {
    /// The head.
    Head,
    /// The torso or the arms.
    #[default]
    Body,
    /// The legs.
    Legs,
}

impl HitZone {
    /// True for [`HitZone::Head`], the zone the helmet protects.
    #[inline]
    #[must_use]
    pub const fn is_head(self) -> bool {
        matches!(self, Self::Head)
    }
}

/// Result of [`calculate`].
///
/// The fields are the final numbers `8e` applies: [`Self::damage`] to the HP
/// and [`Self::armour_used`] to the armour. A no-damage result (`damage` 0,
/// no armour) is what an unusable input and a zero-damage row return.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DamageResult {
    /// HP damage after the zone, the distance and the armour, rounded to an
    /// integer and never negative.
    pub damage: u16,
    /// Armour points this hit spends; `8e` subtracts them from the armour.
    pub armour_used: u8,
    /// Damage the armour took instead of the health, before rounding.
    pub absorbed: u16,
    /// Zone of the hit, copied from the call.
    pub zone: HitZone,
    /// True when this hit was reduced by armour.
    pub hit_armour: bool,
    /// True when the armour reached 0 on this hit.
    pub armour_broken: bool,
}

impl DamageResult {
    /// A hit that does nothing: a zero-damage row or an unusable distance.
    #[inline]
    #[must_use]
    pub const fn none(zone: HitZone) -> Self {
        Self {
            damage: 0,
            armour_used: 0,
            absorbed: 0,
            zone,
            hit_armour: false,
            armour_broken: false,
        }
    }
}

/// Range modifier of a category: the base of the distance fall-off.
///
/// TUNING, near the public CS:GO range modifiers of each group. A value of 1.0
/// means the category loses no damage with distance.
#[inline]
#[must_use]
pub const fn range_modifier(category: WeaponCategory) -> f32 {
    match category {
        WeaponCategory::Pistol => 0.85,
        WeaponCategory::Smg => 0.84,
        WeaponCategory::Rifle | WeaponCategory::Lmg => 0.97,
        WeaponCategory::Shotgun => 0.70,
        WeaponCategory::Knife | WeaponCategory::Bomb => 1.0,
    }
}

/// Fraction of the damage that reaches the health through armour.
///
/// It is a function of the `penetracion` column of `06` (1 to 3): 1 → 0.50,
/// 2 → 0.70, 3 (and any larger value) → 0.85. The knife and the C4 carry 0 and
/// get the 0.50 of a weapon with no penetration. TUNING: `06` fixes the column,
/// not this curve.
#[inline]
#[must_use]
pub const fn armour_ratio(penetration: u8) -> f32 {
    match penetration {
        0 | 1 => 0.50,
        2 => 0.70,
        _ => 0.85,
    }
}

/// Base damage of a row and a zone, before distance and armour.
#[allow(clippy::cast_precision_loss)] // the damages are at most 459, exact in f32
#[inline]
fn base_damage(data: &WeaponData, zone: HitZone) -> f32 {
    match zone {
        HitZone::Head => f32::from(data.head_damage),
        HitZone::Body => f32::from(data.body_damage),
        HitZone::Legs => f32::from(data.body_damage) * LEG_DAMAGE_SCALE,
    }
}

/// `base ^ exponent` for a whole exponent, by multiplication.
///
/// Only additions and multiplications, which are IEEE-exact on every target
/// (`04_REFERENCIA_C99.md` §6) and executable under Miri. `libm::powf` is
/// inline assembly on x86 and Miri refuses it, exactly like `libm::sqrtf` in
/// [`crate::math::sqrt`].
#[inline]
fn integer_power(base: f32, exponent: u32) -> f32 {
    let mut result = 1.0;
    for _ in 0..exponent {
        result *= base;
    }
    result
}

/// Factor of the distance fall-off, `1.0` for a category that keeps its
/// damage and at 0 u.
///
/// The curve is `modifier ^ (distance / 500)`, evaluated as the whole power at
/// every completed step and a straight line inside the step. The result is
/// identical on Windows and Linux and runs under Miri.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::suboptimal_flops
)]
// `steps` is clamped to `0.0..=MAX_FALLOFF_STEPS` first, so every cast is exact
// and cannot lose a sign (the whole part is at most 64). FMA (`mul_add`) would
// round differently from the C baseline and from the rest of the simulation
// (`04_REFERENCIA_C99.md` §6), so the plain multiply and add stay.
#[inline]
fn distance_factor(category: WeaponCategory, distance: f32) -> f32 {
    let modifier = range_modifier(category);
    if modifier >= 1.0 || distance <= 0.0 {
        return 1.0;
    }
    let steps = (distance / FALLOFF_DISTANCE).min(MAX_FALLOFF_STEPS);
    let whole = steps as u32;
    let fraction = steps - whole as f32;
    let low = integer_power(modifier, whole);
    let high = low * modifier;
    low + (high - low) * fraction
}

/// Rounds a damage value to an integer HP value, never negative.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
// The value is checked finite and positive and is cut to `u16::MAX` first, so
// the cast cannot truncate a fraction or lose a sign.
#[inline]
fn round_to_u16(value: f32) -> u16 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    value.round().min(f32::from(u16::MAX)) as u16
}

/// Rounds a cost in armour points up, never negative.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
// The value is checked finite and positive and is cut to `u8::MAX` first, so
// the cast cannot truncate a fraction or lose a sign.
#[inline]
fn round_up_to_u8(value: f32) -> u8 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    value.ceil().min(f32::from(u8::MAX)) as u8
}

/// Damage of an impact (`dano_calcular` of the legacy map, `09_GLOSARIO.md`).
///
/// `distance` is the length of the bullet trace in world units
/// ([`crate::weapons::RaycastHit::distance`]); `armour` is the armour of the
/// target, `0..=100`, and `helmet` says whether it also protects the head.
///
/// The call modifies no state. A distance that is not finite returns a
/// no-damage result, and a negative distance counts as 0. The damage is
/// rounded to an integer HP value; the armour cost is rounded up, so a hit
/// never spends less armour than it absorbed.
///
/// # Examples
///
/// ```
/// use openstrike_core::weapons::damage::{calculate, HitZone};
/// use openstrike_core::weapons::WeaponId;
///
/// // The AK-47 head damage of the VERIFIED row of `06`, point blank, no armour.
/// let hit = calculate(WeaponId::Ak47, HitZone::Head, 0.0, 0, false);
/// assert_eq!(hit.damage, 143);
/// assert!(!hit.hit_armour);
/// ```
#[must_use]
pub fn calculate(
    weapon: WeaponId,
    zone: HitZone,
    distance: f32,
    armour: u8,
    helmet: bool,
) -> DamageResult {
    let data = weapon_data(weapon);
    if !distance.is_finite() {
        return DamageResult::none(zone);
    }
    let distance = if distance < 0.0 { 0.0 } else { distance };

    let base = base_damage(data, zone) * distance_factor(data.category, distance);
    if base <= 0.0 {
        return DamageResult::none(zone);
    }

    let armour = armour.min(ARMOUR_MAX);
    if armour == 0 || (zone.is_head() && !helmet) {
        return DamageResult {
            damage: round_to_u16(base),
            armour_used: 0,
            absorbed: 0,
            zone,
            hit_armour: false,
            armour_broken: false,
        };
    }

    let through = base * armour_ratio(data.penetration);
    let cost = (base - through) * ARMOUR_COST_SCALE;
    let available = f32::from(armour);
    if cost <= available {
        return DamageResult {
            damage: round_to_u16(through),
            // A cost of exactly the armour left empties it: it counts as broken.
            armour_used: round_up_to_u8(cost).min(armour),
            absorbed: round_to_u16(base - through),
            zone,
            hit_armour: true,
            armour_broken: cost >= available,
        };
    }

    // The armour runs dry: it absorbs two points of damage per point it has,
    // and the rest of the hit reaches the health.
    let absorbed = (available / ARMOUR_COST_SCALE).min(base);
    DamageResult {
        damage: round_to_u16(base - absorbed),
        armour_used: armour,
        absorbed: round_to_u16(absorbed),
        zone,
        hit_armour: true,
        armour_broken: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zone_multipliers_are_the_ones_of_the_document() {
        assert!((LEG_DAMAGE_SCALE - 0.75).abs() <= f32::EPSILON);
        assert!((FALLOFF_DISTANCE - 500.0).abs() <= f32::EPSILON);
        assert!((ARMOUR_COST_SCALE - 0.5).abs() <= f32::EPSILON);
        assert_eq!(ARMOUR_MAX, 100);
        assert_eq!(armour_ratio(0), armour_ratio(1));
        assert!(armour_ratio(2) > armour_ratio(1));
        assert!(armour_ratio(3) > armour_ratio(2));
        assert_eq!(armour_ratio(200), armour_ratio(3));
    }

    #[test]
    fn only_the_firearms_lose_damage_with_distance() {
        for category in WeaponCategory::ALL {
            let modifier = range_modifier(category);
            match category {
                WeaponCategory::Knife | WeaponCategory::Bomb => {
                    assert!((modifier - 1.0).abs() <= f32::EPSILON);
                    assert!((distance_factor(category, 1_000.0) - 1.0).abs() <= f32::EPSILON);
                }
                WeaponCategory::Pistol
                | WeaponCategory::Smg
                | WeaponCategory::Rifle
                | WeaponCategory::Shotgun
                | WeaponCategory::Lmg => {
                    assert!(modifier < 1.0, "{category:?} must lose damage");
                    assert!(modifier > 0.0, "{category:?} must stay positive");
                    assert!(distance_factor(category, 1_000.0) < 1.0);
                }
            }
        }
        // At 0 u the factor is 1.0 for every category.
        for category in WeaponCategory::ALL {
            assert!((distance_factor(category, 0.0) - 1.0).abs() <= f32::EPSILON);
        }
        // A whole step is the modifier by itself, and the half step sits
        // between it and 1.0 (the straight line inside the step).
        let rifle = range_modifier(WeaponCategory::Rifle);
        assert!((distance_factor(WeaponCategory::Rifle, FALLOFF_DISTANCE) - rifle).abs() <= 1e-5);
        let half = distance_factor(WeaponCategory::Rifle, FALLOFF_DISTANCE * 0.5);
        assert!(half < 1.0 && half > rifle, "half step {half}");
        // The two-step value is the square of the modifier.
        let two = distance_factor(WeaponCategory::Rifle, FALLOFF_DISTANCE * 2.0);
        let squared = integer_power(rifle, 2);
        assert!((two - squared).abs() <= 1e-5, "two steps {two}");
        // A very long shot stays inside the loop bound and keeps a positive
        // factor.
        let far = distance_factor(WeaponCategory::Rifle, 1.0e9);
        assert!(far > 0.0, "a huge distance must stay positive: {far}");
        assert!((MAX_FALLOFF_STEPS - 64.0).abs() <= f32::EPSILON);
        assert!((far - integer_power(rifle, 64)).abs() <= 1e-6);
    }

    #[test]
    fn the_rounding_helpers_refuse_bad_values() {
        assert_eq!(round_to_u16(f32::NAN), 0);
        assert_eq!(round_to_u16(f32::INFINITY), 0);
        assert_eq!(round_to_u16(-3.0), 0);
        assert_eq!(round_to_u16(25.4), 25);
        assert_eq!(round_to_u16(25.5), 26);
        assert_eq!(round_to_u16(1.0e9), u16::MAX);
        assert_eq!(round_up_to_u8(f32::NAN), 0);
        assert_eq!(round_up_to_u8(-1.0), 0);
        assert_eq!(round_up_to_u8(5.0), 5);
        assert_eq!(round_up_to_u8(5.1), 6);
        assert_eq!(round_up_to_u8(1.0e9), u8::MAX);
    }
}
