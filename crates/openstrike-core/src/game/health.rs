// Copyright (c) 2026 OpenStrike Project
// health.rs is part of OpenStrike.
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

//! Health, death and respawn (`8e`): the HP, the armour and the helmet of one
//! player.
//!
//! [`Health`] owns the three values the player snapshot of `06` carries as a
//! `u8 hp` plus the armour, and the [`DamageResult`] of `8b-2` is what
//! [`Health::apply_damage`] consumes. The module never computes a damage
//! number of its own except for the two sources that have no weapon row:
//! [`fall_damage`] (gravity, for `M-6`/`13b-2` to call) and
//! [`explosion_damage`] (grenades of `9b` and the C4 of `10c`).
//!
//! The rules, in order:
//!
//! 1. **HP.** [`HEALTH_MAX`] is 100. `06_REFERENCIA_GAME.md` fixes the `u8 hp`
//!    of the snapshot and the AWP's 459 head damage, but no maximum row, so
//!    100 is the documented base value of the card (§12) and the full scale of
//!    the HUD bar of `7b`.
//! 2. **Armour and helmet.** The armour absorbs through [`DamageResult`]: this
//!    module subtracts the `armour_used` the damage rule already charged and
//!    nothing else, so `8b-2` stays the only owner of the armour curve. A
//!    helmet protects the head only while there is armour left, so an armour
//!    that reaches 0 loses the helmet too.
//! 3. **Death.** HP of 0 sets [`Health::is_dead`]; [`Health::can_move`],
//!    [`Health::can_fire`] and [`Health::can_buy`] answer `false` from then on,
//!    and a dead player takes no further damage. There is no timer here:
//!    `10a` decides when the round respawns the player.
//! 4. **Respawn.** [`Health::respawn`] puts the player on a spawn point of the
//!    map of `M-4` (`spawns_ct`/`spawns_t`), restores [`HEALTH_MAX`] HP and
//!    the `SPAWN_*` values. The armour is not given for free: it is bought
//!    (`10b`), so the default is no armour and no helmet;
//!    [`Health::respawn_with`] is the same call with an explicit kit, which is
//!    what `10a` uses when a round restores the armour.
//! 5. **Authority.** Only the host applies damage; a client receives the
//!    confirmed HP in the snapshot of `13b-3` (`sistemas/05` §4). This module
//!    holds no clock and no randomness, so both sides compute the same bits.
//!
//! `HEALTH_MAX`, the fall curve and the explosion curve are TUNING values:
//! `06` has no maximum-health row and no fall or explosion formula. They are
//! recorded in `sistemas/05_ARMAS_GRANADAS.md` §7 and in the card's Result.
//! Nothing allocates, nothing is `unsafe`, and no `f64` is used.

// Whether an accessor is `const` is not part of the `8e` contract and the
// answer differs between nightlies, as in `fixed.rs` and `hud_state.rs`.
#![allow(clippy::missing_const_for_fn)]

use crate::hud_state::HudState;
use crate::map::Map;
use crate::math::Vec3;
use crate::weapons::damage::{DamageResult, HitZone, ARMOUR_COST_SCALE};

/// Health of a full bar (100), the documented base value of the card (§12).
pub const HEALTH_MAX: u8 = 100;

/// Armour of a full bar (100); the same ceiling the damage rule uses.
pub const ARMOUR_MAX: u8 = 100;

/// Armour a respawn gives: none, because armour is bought (`10b`).
pub const SPAWN_ARMOUR: u8 = 0;

/// Whether a respawn gives a helmet: no, for the same reason.
pub const SPAWN_HELMET: bool = false;

/// Falling speed that hurts nothing, in units per second (580 u/s).
///
/// TUNING: `06` has no fall formula. 580 u/s is the public threshold, and it
/// sits just above the jump of `M-6`, so a normal jump never hurts.
pub const FALL_SAFE_SPEED: f32 = 580.0;

/// Extra falling speed that takes the damage from 0 to [`HEALTH_MAX`]
/// (400 u/s): 980 u/s of fall is 100 points of damage. TUNING, as above.
pub const FALL_DAMAGE_SPAN: f32 = 400.0;

/// Fraction of the explosion damage that reaches the health through armour.
///
/// The value is 0.50. TUNING: `06` has no explosion row; the value matches the
/// rifle penetration of `8b-2`, so an HE grenade is not weaker than a bullet.
pub const EXPLOSION_ARMOUR_RATIO: f32 = 0.50;

/// The side a player fights for; it only decides which spawn list `M-4`
/// provides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Team {
    /// Counter-Terrorists (`spawns_ct`).
    #[default]
    Ct,
    /// Terrorists (`spawns_t`).
    T,
}

impl Team {
    /// Number of spawn points the map defines for this team.
    #[inline]
    #[must_use]
    pub fn spawn_count(self, map: &Map) -> usize {
        match self {
            Self::Ct => usize::from(map.spawn_ct_count),
            Self::T => usize::from(map.spawn_t_count),
        }
    }

    /// Spawn point `index` of this team, or `None` when the map has none.
    ///
    /// Unlike [`Map::spawn_ct`], an index the map does not define is reported
    /// as `None` instead of the origin, so a broken spawn table can never put
    /// a player at (0, 0, 0) by accident.
    #[inline]
    #[must_use]
    pub fn spawn(self, map: &Map, index: usize) -> Option<Vec3> {
        if index >= self.spawn_count(map) {
            return None;
        }
        Some(match self {
            Self::Ct => map.spawn_ct(index),
            Self::T => map.spawn_t(index),
        })
    }
}

/// The health of one player: HP, armour, helmet and the dead flag (`8e`).
///
/// Four bytes of `Copy` state, so a player list is a plain array and the tick
/// copies it without touching the heap. Every value is a `u8`, the width of
/// the `hp` field of the snapshot of `06`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Health {
    hp: u8,
    armour: u8,
    helmet: bool,
    dead: bool,
}

impl Health {
    /// A player at full health with no armour and no helmet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            hp: HEALTH_MAX,
            armour: 0,
            helmet: false,
            dead: false,
        }
    }

    /// A player at full health with `armour` points and an optional helmet.
    ///
    /// The armour is clamped to [`ARMOUR_MAX`] and a helmet without armour is
    /// refused, because a helmet protects nothing on its own.
    #[must_use]
    pub const fn with_armour(armour: u8, helmet: bool) -> Self {
        let armour = if armour > ARMOUR_MAX {
            ARMOUR_MAX
        } else {
            armour
        };
        Self {
            hp: HEALTH_MAX,
            armour,
            helmet: helmet && armour > 0,
            dead: false,
        }
    }

    /// A player with a full HP bar, full armour and a helmet.
    ///
    /// This is the 100/100 base value the card names in §12. It is not what
    /// [`Self::respawn`] gives: armour is bought (`10b`).
    #[must_use]
    pub const fn full() -> Self {
        Self {
            hp: HEALTH_MAX,
            armour: ARMOUR_MAX,
            helmet: true,
            dead: false,
        }
    }

    /// Current health points, `0..=HEALTH_MAX`.
    #[inline]
    #[must_use]
    pub const fn hp(self) -> u8 {
        self.hp
    }

    /// Current armour points, `0..=ARMOUR_MAX`.
    #[inline]
    #[must_use]
    pub const fn armour(self) -> u8 {
        self.armour
    }

    /// True while a helmet protects the head: it needs armour left to work.
    #[inline]
    #[must_use]
    pub const fn has_helmet(self) -> bool {
        self.helmet
    }

    /// True once the HP reached 0.
    #[inline]
    #[must_use]
    pub const fn is_dead(self) -> bool {
        self.dead
    }

    /// True while the player is alive.
    #[inline]
    #[must_use]
    pub const fn is_alive(self) -> bool {
        !self.dead
    }

    /// A dead player neither walks nor jumps (`M-6`, `13b-2`).
    #[inline]
    #[must_use]
    pub const fn can_move(self) -> bool {
        !self.dead
    }

    /// A dead player cannot pull the trigger (`8b-1`, `8c`, `8d`).
    #[inline]
    #[must_use]
    pub const fn can_fire(self) -> bool {
        !self.dead
    }

    /// A dead player cannot buy (`10b`).
    #[inline]
    #[must_use]
    pub const fn can_buy(self) -> bool {
        !self.dead
    }

    /// Applies one [`DamageResult`] of `8b-2`; `true` when this hit killed the
    /// player.
    ///
    /// The armour spends the `armour_used` the damage rule charged, the HP
    /// loses `damage`, and both are saturated at 0, so a wrong number cannot
    /// wrap around. A hit on a player who is already dead changes nothing and
    /// returns `false`: the death is reported once, on the tick it happens.
    /// The helmet is lost with the last point of armour.
    pub fn apply_damage(&mut self, hit: &DamageResult) -> bool {
        if self.dead {
            return false;
        }
        self.armour = self.armour.saturating_sub(hit.armour_used);
        if self.armour == 0 {
            self.helmet = false;
        }
        let damage = u8::try_from(hit.damage).unwrap_or(HEALTH_MAX);
        self.hp = self.hp.saturating_sub(damage);
        if self.hp == 0 {
            self.dead = true;
            return true;
        }
        false
    }

    /// Applies a raw amount of damage that no weapon row produced: the fall of
    /// [`fall_damage`] or a scripted hit.
    ///
    /// Armour is not consulted: the call is for a source that already decided
    /// the number. `true` when this hit killed the player.
    pub fn take_damage(&mut self, damage: u16) -> bool {
        let hit = DamageResult {
            damage,
            ..DamageResult::none(HitZone::Body)
        };
        self.apply_damage(&hit)
    }

    /// Applies one [`DamageResult`] and writes the result to the HUD: the two
    /// bars and the red damage flash of `7b`.
    ///
    /// This is the call the loop uses: it keeps the three writes of the state
    /// together and returns `true` when the hit killed the player, so the
    /// caller can start the spectator (`15`) or the death event (`13d-1`).
    pub fn apply_damage_with_hud(&mut self, hit: &DamageResult, hud: &mut HudState) -> bool {
        let killed = self.apply_damage(hit);
        self.write_hud(hud);
        hud.hurt(i32::from(hit.damage));
        killed
    }

    /// Copies the HP and the armour into the HUD state of `7b`.
    ///
    /// The two maxima are the scales the bars are drawn at, so they are always
    /// [`HEALTH_MAX`] and [`ARMOUR_MAX`].
    pub fn write_hud(self, hud: &mut HudState) {
        hud.hp = self.hp;
        hud.hp_max = HEALTH_MAX;
        hud.armour = self.armour;
        hud.armour_max = ARMOUR_MAX;
    }

    /// Puts the player on spawn `index` of `team` with the default respawn
    /// values of the rule (`SPAWN_ARMOUR`, `SPAWN_HELMET`).
    ///
    /// Returns the spawn position, or `None` when the map defines no spawn for
    /// that team and index — in which case the state is left untouched, so a
    /// missing spawn never teleports a player to the origin. `10a` calls this
    /// at the start of a round; nothing here runs on a timer.
    pub fn respawn(&mut self, map: &Map, team: Team, index: usize) -> Option<Vec3> {
        self.respawn_with(map, team, index, SPAWN_ARMOUR, SPAWN_HELMET)
    }

    /// [`Self::respawn`] with an explicit kit: `armour` points and an optional
    /// helmet, both clamped by [`Self::with_armour`].
    pub fn respawn_with(
        &mut self,
        map: &Map,
        team: Team,
        index: usize,
        armour: u8,
        helmet: bool,
    ) -> Option<Vec3> {
        let pos = team.spawn(map, index)?;
        let fresh = Self::with_armour(armour, helmet);
        *self = fresh;
        Some(pos)
    }
}

impl Default for Health {
    fn default() -> Self {
        Self::new()
    }
}

/// Damage of a fall at `fall_speed` (units per second).
///
/// Below [`FALL_SAFE_SPEED`] (580 u/s) a fall hurts nothing; above it the
/// damage grows linearly to [`HEALTH_MAX`] over [`FALL_DAMAGE_SPAN`] (400 u/s)
/// and stops there. Armour does not protect a fall, so the result carries no
/// armour use. A non-finite or negative speed is a no-damage result.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
// The value is checked finite and positive and is cut to `HEALTH_MAX` first,
// so the cast to `u16` cannot truncate or lose a sign.
#[must_use]
pub fn fall_damage(fall_speed: f32) -> DamageResult {
    if !fall_speed.is_finite() || fall_speed <= FALL_SAFE_SPEED {
        return DamageResult::none(HitZone::Body);
    }
    let over = (fall_speed - FALL_SAFE_SPEED).min(FALL_DAMAGE_SPAN);
    let damage = (over / FALL_DAMAGE_SPAN) * f32::from(HEALTH_MAX);
    DamageResult {
        damage: round_damage(damage).min(u16::from(HEALTH_MAX)),
        ..DamageResult::none(HitZone::Body)
    }
}

/// Damage of an explosion at `distance` from the centre.
///
/// The damage is `max_damage` at the centre and falls linearly to 0 at
/// `radius`; outside the radius nothing happens. Armour absorbs it at
/// [`EXPLOSION_ARMOUR_RATIO`] and spends armour points at
/// [`ARMOUR_COST_SCALE`], the same rule the bullets of `8b-2` use, so `9b` and
/// `10c` pass the `max_damage` and the `radius` of their grenade and nothing
/// else.
///
/// A radius of 0 or less, a non-finite value and a non-finite distance are
/// no-damage results. A negative distance counts as 0 (the centre).
#[must_use]
pub fn explosion_damage(distance: f32, radius: f32, max_damage: u16, armour: u8) -> DamageResult {
    if !distance.is_finite() || !radius.is_finite() || radius <= 0.0 {
        return DamageResult::none(HitZone::Body);
    }
    if distance >= radius {
        return DamageResult::none(HitZone::Body);
    }
    let distance = if distance < 0.0 { 0.0 } else { distance };
    let base = f32::from(max_damage) * (1.0 - distance / radius);
    armour_pass(base, EXPLOSION_ARMOUR_RATIO, armour)
}

/// Applies the armour rule of `8b-2` to a base damage that has no weapon row.
///
/// The curve is the one of [`crate::weapons::damage::calculate`]: `ratio` of
/// the damage reaches the health, the armour spends `ARMOUR_COST_SCALE` points
/// per absorbed point, an armour that cannot pay absorbs
/// `1 / ARMOUR_COST_SCALE` points per point it has, and the rest goes through.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
// Every value is checked or clamped before the casts, as in `damage.rs`.
fn armour_pass(base: f32, ratio: f32, armour: u8) -> DamageResult {
    let zone = HitZone::Body;
    if !base.is_finite() || base <= 0.0 {
        return DamageResult::none(zone);
    }
    let armour = armour.min(ARMOUR_MAX);
    if armour == 0 {
        return DamageResult {
            damage: round_damage(base),
            ..DamageResult::none(zone)
        };
    }
    let through = base * ratio;
    let cost = (base - through) * ARMOUR_COST_SCALE;
    let available = f32::from(armour);
    if cost <= available {
        return DamageResult {
            damage: round_damage(through),
            armour_used: round_up_damage(cost).min(armour),
            absorbed: round_damage(base - through),
            zone,
            hit_armour: true,
            armour_broken: cost >= available,
        };
    }
    let absorbed = (available / ARMOUR_COST_SCALE).min(base);
    DamageResult {
        damage: round_damage(base - absorbed),
        armour_used: armour,
        absorbed: round_damage(absorbed),
        zone,
        hit_armour: true,
        armour_broken: true,
    }
}

/// Rounds a damage value to an integer HP value, never negative.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
// The value is checked finite and positive and is cut to `u16::MAX` first.
#[inline]
fn round_damage(value: f32) -> u16 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    value.round().min(f32::from(u16::MAX)) as u16
}

/// Rounds an armour cost up, never negative.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
// The value is checked finite and positive and is cut to `u8::MAX` first.
#[inline]
fn round_up_damage(value: f32) -> u8 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    value.ceil().min(f32::from(u8::MAX)) as u8
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the fall and explosion curves are exact here

    use super::*;

    #[test]
    fn a_fresh_player_has_a_full_bar_and_no_armour() {
        let health = Health::new();
        assert_eq!(health.hp(), HEALTH_MAX);
        assert_eq!(health.armour(), 0);
        assert!(!health.has_helmet());
        assert!(health.is_alive());
        assert_eq!(health, Health::default());
        // The helmet needs armour to work.
        let armoured = Health::with_armour(50, true);
        assert_eq!(armoured.armour(), 50);
        assert!(armoured.has_helmet());
        assert!(!Health::with_armour(0, true).has_helmet());
        // The armour is clamped to the full bar.
        assert_eq!(Health::with_armour(u8::MAX, true).armour(), ARMOUR_MAX);
        let full = Health::full();
        assert_eq!((full.hp(), full.armour()), (HEALTH_MAX, ARMOUR_MAX));
        assert!(full.has_helmet());
    }

    #[test]
    fn dead_is_reported_once_and_then_nothing_changes() {
        let mut health = Health::with_armour(100, true);
        assert!(!health.take_damage(40));
        assert_eq!(health.hp(), 60);
        assert!(health.take_damage(60), "the last point of HP is the death");
        assert!(health.is_dead());
        assert!(!health.can_move());
        assert!(!health.can_fire());
        assert!(!health.can_buy());
        // A hit on a corpse is ignored, so the death is only reported once.
        assert!(!health.take_damage(10));
        assert_eq!(health.hp(), 0);
    }

    #[test]
    fn the_helmet_is_lost_with_the_last_point_of_armour() {
        let mut health = Health::with_armour(1, true);
        let hit = DamageResult {
            damage: 0,
            armour_used: 1,
            ..DamageResult::none(HitZone::Head)
        };
        assert!(!health.apply_damage(&hit));
        assert_eq!(health.armour(), 0);
        assert!(!health.has_helmet());
    }

    #[test]
    fn fall_damage_is_the_curve_of_the_document() {
        for speed in [0.0, 100.0, FALL_SAFE_SPEED] {
            assert_eq!(fall_damage(speed).damage, 0, "{speed} u/s must not hurt");
        }
        let half_span = FALL_DAMAGE_SPAN / 2.0;
        assert_eq!(fall_damage(FALL_SAFE_SPEED + half_span).damage, 50);
        assert_eq!(fall_damage(FALL_SAFE_SPEED + FALL_DAMAGE_SPAN).damage, 100);
        // A huge fall is still capped at the full bar.
        assert_eq!(fall_damage(10_000.0).damage, u16::from(HEALTH_MAX));
        // A broken speed is a no-damage result and a fall ignores armour.
        assert_eq!(fall_damage(f32::NAN).damage, 0);
        assert_eq!(fall_damage(f32::INFINITY).damage, 0);
        assert_eq!(fall_damage(-900.0).damage, 0);
        assert_eq!(fall_damage(FALL_SAFE_SPEED + 200.0).armour_used, 0);
    }

    #[test]
    fn an_explosion_falls_off_and_respects_armour() {
        // At the centre the full damage, at the edge nothing.
        assert_eq!(explosion_damage(0.0, 100.0, 100, 0).damage, 100);
        assert_eq!(explosion_damage(50.0, 100.0, 100, 0).damage, 50);
        assert_eq!(explosion_damage(100.0, 100.0, 100, 0).damage, 0);
        assert_eq!(explosion_damage(500.0, 100.0, 100, 0).damage, 0);
        // A negative distance is the centre.
        assert_eq!(explosion_damage(-5.0, 100.0, 100, 0).damage, 100);
        // Armour halves it and is spent: 100 → 50 health, 25 armour.
        let armoured = explosion_damage(0.0, 100.0, 100, 100);
        assert_eq!(armoured.damage, 50);
        assert_eq!(armoured.armour_used, 25);
        assert!(armoured.hit_armour);
        // A small armour pays what it has (2 damage per point) and the rest
        // reaches the health.
        let weak = explosion_damage(0.0, 100.0, 100, 2);
        assert_eq!(weak.damage, 96);
        assert_eq!(weak.armour_used, 2);
        assert!(weak.armour_broken);
        // A broken radius or distance is a no-damage result.
        assert_eq!(explosion_damage(0.0, 0.0, 100, 0).damage, 0);
        assert_eq!(explosion_damage(0.0, -10.0, 100, 0).damage, 0);
        assert_eq!(explosion_damage(f32::NAN, 100.0, 100, 0).damage, 0);
        assert_eq!(explosion_damage(10.0, f32::NAN, 100, 0).damage, 0);
    }

    #[test]
    fn the_bar_writes_its_scale_into_the_hud() {
        let mut hud = HudState::new();
        Health::with_armour(30, true).write_hud(&mut hud);
        assert_eq!((hud.hp, hud.hp_max), (HEALTH_MAX, HEALTH_MAX));
        assert_eq!((hud.armour, hud.armour_max), (30, ARMOUR_MAX));
        assert_eq!(hud.health_fraction(), 1.0);
        assert_eq!(hud.armour_fraction(), 0.30);
    }

    #[test]
    fn a_hit_writes_the_hud_and_flashes() {
        let mut health = Health::with_armour(100, true);
        let mut hud = HudState::new();
        let hit = DamageResult {
            damage: 25,
            armour_used: 6,
            ..DamageResult::none(HitZone::Body)
        };
        assert!(!health.apply_damage_with_hud(&hit, &mut hud));
        assert_eq!(hud.hp, 75);
        assert_eq!(hud.armour, 94, "the armour spends what the hit charged");
        assert!(hud.flash.is_active(), "a hit must flash the screen");
        // A zero-damage hit changes no bar and starts no flash.
        let mut fresh = HudState::new();
        let mut other = Health::new();
        let none = DamageResult::none(HitZone::Body);
        assert!(!other.apply_damage_with_hud(&none, &mut fresh));
        assert!(!fresh.flash.is_active());
        assert_eq!(fresh.hp, HEALTH_MAX);
    }

    #[test]
    fn the_health_state_is_four_bytes() {
        assert_eq!(core::mem::size_of::<Health>(), 4);
        assert_eq!(core::mem::size_of::<Team>(), 1);
    }
}
