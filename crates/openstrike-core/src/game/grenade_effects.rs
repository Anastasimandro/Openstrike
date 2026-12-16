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

//! Grenade effects (`9b`): HE damage, flash blindness, smoke, fire and decoy.
//!
//! The values of the six rows of `06_REFERENCIA_GAME.md` (System 9) are the
//! constants of this module (`HE_RADIUS` 350 / `HE_MAX_DAMAGE` 98, flash 500,
//! smoke 144 for 18 s, fire 120 / 40 for 7 s, decoy 15 s). The effects live in
//! fixed arrays of `Copy` state, so nothing allocates in the 64 Hz tick and the
//! whole surface is deterministic on Windows and Linux.
//!
//! The split follows the card:
//!
//! - **HE** is instant: [`he_damage`] returns the [`DamageResult`] of
//!   `8e::explosion_damage` for one target (linear fall-off to the radius,
//!   armour at the ratio of `8e`).
//! - **Flash** is instant per viewer: [`flash_strength`] compares the view
//!   direction with the direction to the flash and the distance, and
//!   [`GrenadeEffects::flash`] stores a [`Blindness`] that fades to zero.
//! - **Smoke** is a timed volume ([`Smoke`], 18 s) whose sphere blocks a
//!   segment through it: [`GrenadeEffects::blocks_vision`] is the cheap rule of
//!   the card, without map raycasts.
//! - **Molotov/incendiary** is a timed area ([`Fire`], 7 s) that pulses damage
//!   every [`FIRE_DAMAGE_INTERVAL_TICKS`] (TUNING) through [`Fire::damage_to`].
//! - **Decoy** is a timed sound source ([`Decoy`], 15 s) with
//!   [`GrenadeEffects::decoy_distracts`] and [`GrenadeEffects::decoy_pulse`].
//!
//! `06` has no fuse row (`9a`): the **host** decides when a flying grenade
//! detonates, calls [`GrenadeEffects::activate`] for the timed kinds and the
//! pure functions for HE and flash, and applies the resulting damage. Values
//! not in `06` are marked `// TUNING` and recorded in
//! `sistemas/05_ARMAS_GRANADAS.md` §8. Nothing here is `unsafe`, nothing uses
//! `f64` and every square root goes through [`crate::math::sqrt`] (none is
//! needed: the rules compare squared distances).

// Whether an accessor is `const` is not part of the `9b` contract and the
// answer differs between nightlies, as in `fixed.rs`, `hud_state.rs` and
// `health.rs`.
#![allow(clippy::missing_const_for_fn)]
// The distance helpers mirror plain IEEE arithmetic; FMA would round
// differently between targets (`04_REFERENCIA_C99.md` §6).
#![allow(clippy::suboptimal_flops)]

use crate::game::grenades::GrenadeKind;
use crate::game::health::explosion_damage;
use crate::math::Vec3;
use crate::weapons::damage::DamageResult;

/// Ticks of one second at the fixed 64 Hz rate.
pub const TICKS_PER_SECOND: u16 = 64;

/// Damage radius of the HE grenade, in world units (`06`, System 9).
pub const HE_RADIUS: f32 = 350.0;

/// Maximum HE damage at the centre (`06`, System 9).
pub const HE_MAX_DAMAGE: u16 = 98;

/// Radius of the flash in which a viewer can be blinded (`06`, System 9).
pub const FLASH_RADIUS: f32 = 500.0;

/// Longest blindness a flash can cause, in ticks (3 s of `06`).
pub const FLASH_DURATION_TICKS: u16 = 3 * TICKS_PER_SECOND;

/// Radius of the smoke volume (`06`, System 9).
pub const SMOKE_RADIUS: f32 = 144.0;

/// Lifetime of one smoke, in ticks (18 s of `06`).
pub const SMOKE_DURATION_TICKS: u16 = 18 * TICKS_PER_SECOND;

/// Radius of the fire area of a molotov or an incendiary (`06`, System 9).
pub const FIRE_RADIUS: f32 = 120.0;

/// Maximum fire damage at the centre of the area (`06`, System 9).
pub const FIRE_MAX_DAMAGE: u16 = 40;

/// Lifetime of one fire area, in ticks (7 s of `06`).
pub const FIRE_DURATION_TICKS: u16 = 7 * TICKS_PER_SECOND;

/// Lifetime of one decoy, in ticks (15 s of `06`).
pub const DECOY_DURATION_TICKS: u16 = 15 * TICKS_PER_SECOND;

/// Ticks between two damage pulses of a fire area.
///
/// TUNING: `06` gives the damage of the area but no rate; one pulse per
/// second (40 points at the centre) kills a full bar in 2.5 s and is recorded
/// in `sistemas/05_ARMAS_GRANADAS.md` §8.
pub const FIRE_DAMAGE_INTERVAL_TICKS: u16 = TICKS_PER_SECOND;

/// Range in which a decoy is heard and distracts a listener.
///
/// TUNING: `06` gives the decoy a `radio_dano` of 0; the sound must still
/// reach a player, so 1 024 u is recorded in `sistemas/05_ARMAS_GRANADAS.md`
/// §8.
pub const DECOY_RADIUS: f32 = 1024.0;

/// Ticks between two sound pulses of a decoy (4 pulses per second).
///
/// TUNING: `06` has no decoy pulse rate; recorded with [`DECOY_RADIUS`].
pub const DECOY_SOUND_INTERVAL_TICKS: u16 = 16;

/// Maximum active smokes in the fixed table.
pub const SMOKE_SLOTS: usize = 16;

/// Maximum active fire areas in the fixed table.
pub const FIRE_SLOTS: usize = 16;

/// Maximum active decoys in the fixed table.
pub const DECOY_SLOTS: usize = 16;

/// Maximum blinded viewers in the fixed table.
pub const BLIND_SLOTS: usize = 16;

/// One active smoke volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smoke {
    origin: Vec3,
    ticks_left: u16,
}

impl Smoke {
    /// A smoke at `origin` with the 18 s lifetime of `06`.
    #[must_use]
    pub fn new(origin: Vec3) -> Self {
        Self {
            origin,
            ticks_left: SMOKE_DURATION_TICKS,
        }
    }

    /// Centre of the volume, in world units.
    #[inline]
    #[must_use]
    pub fn origin(self) -> Vec3 {
        self.origin
    }

    /// Radius of the volume, in world units.
    #[inline]
    #[must_use]
    pub fn radius(self) -> f32 {
        SMOKE_RADIUS
    }

    /// Ticks left before the smoke fades.
    #[inline]
    #[must_use]
    pub fn ticks_left(self) -> u16 {
        self.ticks_left
    }

    /// True while the smoke blocks vision.
    #[inline]
    #[must_use]
    pub fn is_active(self) -> bool {
        self.ticks_left > 0
    }

    /// Remaining share of the lifetime in `0..=1`, for the visuals.
    #[inline]
    #[allow(clippy::cast_precision_loss)] // ticks are <= 1152, exact in f32
    #[must_use]
    pub fn fraction(self) -> f32 {
        f32::from(self.ticks_left) / f32::from(SMOKE_DURATION_TICKS)
    }

    /// Advances one tick.
    pub fn tick(&mut self) {
        self.ticks_left = self.ticks_left.saturating_sub(1);
    }

    /// True when the segment `from`–`to` passes through the smoke sphere.
    #[must_use]
    pub fn blocks_segment(self, from: Vec3, to: Vec3) -> bool {
        segment_hits_sphere(from, to, self.origin, SMOKE_RADIUS)
    }
}

/// One active fire area (molotov or incendiary).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire {
    origin: Vec3,
    ticks_left: u16,
    pulse_timer: u16,
    pulsing: bool,
}

impl Fire {
    /// A fire at `origin` with the 7 s lifetime of `06`.
    #[must_use]
    pub fn new(origin: Vec3) -> Self {
        Self {
            origin,
            ticks_left: FIRE_DURATION_TICKS,
            pulse_timer: 0,
            pulsing: false,
        }
    }

    /// Centre of the area, in world units.
    #[inline]
    #[must_use]
    pub fn origin(self) -> Vec3 {
        self.origin
    }

    /// Radius of the area, in world units.
    #[inline]
    #[must_use]
    pub fn radius(self) -> f32 {
        FIRE_RADIUS
    }

    /// Ticks left before the fire goes out.
    #[inline]
    #[must_use]
    pub fn ticks_left(self) -> u16 {
        self.ticks_left
    }

    /// True while the area burns.
    #[inline]
    #[must_use]
    pub fn is_active(self) -> bool {
        self.ticks_left > 0
    }

    /// True on the ticks that deal damage to every target in the area.
    #[inline]
    #[must_use]
    pub fn pulsing(self) -> bool {
        self.pulsing
    }

    /// Remaining share of the lifetime in `0..=1`, for the visuals.
    #[inline]
    #[allow(clippy::cast_precision_loss)] // ticks are <= 448, exact in f32
    #[must_use]
    pub fn fraction(self) -> f32 {
        f32::from(self.ticks_left) / f32::from(FIRE_DURATION_TICKS)
    }

    /// Advances one tick; [`Self::pulsing`] tells whether this tick is a
    /// damage pulse.
    pub fn tick(&mut self) {
        if self.ticks_left == 0 {
            self.pulsing = false;
            return;
        }
        self.ticks_left = self.ticks_left.saturating_sub(1);
        if self.pulse_timer == 0 {
            self.pulsing = true;
            self.pulse_timer = FIRE_DAMAGE_INTERVAL_TICKS.saturating_sub(1);
        } else {
            self.pulsing = false;
            self.pulse_timer = self.pulse_timer.saturating_sub(1);
        }
    }

    /// Damage this area deals to a target at `target` with `armour`.
    #[must_use]
    pub fn damage_to(self, target: Vec3, armour: u8) -> DamageResult {
        fire_damage(self.origin, target, armour)
    }
}

/// One active decoy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decoy {
    origin: Vec3,
    ticks_left: u16,
    sound_timer: u16,
    pulsing: bool,
}

impl Decoy {
    /// A decoy at `origin` with the 15 s lifetime of `06`.
    #[must_use]
    pub fn new(origin: Vec3) -> Self {
        Self {
            origin,
            ticks_left: DECOY_DURATION_TICKS,
            sound_timer: 0,
            pulsing: false,
        }
    }

    /// Position of the decoy, in world units.
    #[inline]
    #[must_use]
    pub fn origin(self) -> Vec3 {
        self.origin
    }

    /// Ticks left before the decoy stops.
    #[inline]
    #[must_use]
    pub fn ticks_left(self) -> u16 {
        self.ticks_left
    }

    /// True while the decoy still distracts.
    #[inline]
    #[must_use]
    pub fn is_active(self) -> bool {
        self.ticks_left > 0
    }

    /// True on the ticks that emit a sound pulse.
    #[inline]
    #[must_use]
    pub fn pulsing(self) -> bool {
        self.pulsing
    }

    /// Remaining share of the lifetime in `0..=1`, for the visuals.
    #[inline]
    #[allow(clippy::cast_precision_loss)] // ticks are <= 960, exact in f32
    #[must_use]
    pub fn fraction(self) -> f32 {
        f32::from(self.ticks_left) / f32::from(DECOY_DURATION_TICKS)
    }

    /// Advances one tick; [`Self::pulsing`] tells whether this tick emits a
    /// sound pulse.
    pub fn tick(&mut self) {
        if self.ticks_left == 0 {
            self.pulsing = false;
            return;
        }
        self.ticks_left = self.ticks_left.saturating_sub(1);
        if self.sound_timer == 0 {
            self.pulsing = true;
            self.sound_timer = DECOY_SOUND_INTERVAL_TICKS.saturating_sub(1);
        } else {
            self.pulsing = false;
            self.sound_timer = self.sound_timer.saturating_sub(1);
        }
    }

    /// True when a listener at `listener` hears the decoy.
    #[must_use]
    pub fn audible_at(self, listener: Vec3) -> bool {
        distance_squared(self.origin, listener)
            .is_some_and(|distance_sq| distance_sq <= DECOY_RADIUS * DECOY_RADIUS)
    }
}

/// Blindness caused by a flash for one viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blindness {
    viewer: u8,
    ticks_left: u16,
    peak_ticks: u16,
    peak_alpha: f32,
}

impl Blindness {
    /// Blindness for `viewer` at `strength` (`0..=1`, see
    /// [`flash_strength`]); `None` when the strength blinds nobody.
    #[must_use]
    pub fn new(viewer: u8, strength: f32) -> Option<Self> {
        let ticks = flash_ticks(strength);
        if ticks == 0 {
            return None;
        }
        let peak_alpha = if strength.is_finite() {
            strength.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some(Self {
            viewer,
            ticks_left: ticks,
            peak_ticks: ticks,
            peak_alpha,
        })
    }

    /// Viewer the blindness belongs to.
    #[inline]
    #[must_use]
    pub fn viewer(self) -> u8 {
        self.viewer
    }

    /// Ticks left before the eyes recover.
    #[inline]
    #[must_use]
    pub fn ticks_left(self) -> u16 {
        self.ticks_left
    }

    /// True while the viewer is still blinded.
    #[inline]
    #[must_use]
    pub fn is_active(self) -> bool {
        self.ticks_left > 0
    }

    /// White-overlay alpha in `0..=1`: the peak at the start, linear to 0.
    #[inline]
    #[allow(clippy::cast_precision_loss)] // ticks are <= 192, exact in f32
    #[must_use]
    pub fn alpha(self) -> f32 {
        if self.peak_ticks == 0 {
            return 0.0;
        }
        let ratio = f32::from(self.ticks_left) / f32::from(self.peak_ticks);
        (self.peak_alpha * ratio).clamp(0.0, 1.0)
    }

    /// Advances one tick; returns `true` while the blindness stays active.
    pub fn tick(&mut self) -> bool {
        self.ticks_left = self.ticks_left.saturating_sub(1);
        self.ticks_left > 0
    }
}

/// Fixed table of the active grenade effects of one match.
///
/// Four fixed arrays of [`SMOKE_SLOTS`], [`FIRE_SLOTS`], [`DECOY_SLOTS`] and
/// [`BLIND_SLOTS`] (16 each, the size of the grenade table of `9a`), `Copy`
/// and no allocation. A full table rejects a new entry and counts it in
/// [`Self::rejected_count`], so the limit is visible instead of silent. A
/// blindness update of a viewer that is already blind keeps the stronger of
/// the two.
#[derive(Clone, Copy, Debug)]
pub struct GrenadeEffects {
    smokes: [Option<Smoke>; SMOKE_SLOTS],
    fires: [Option<Fire>; FIRE_SLOTS],
    decoys: [Option<Decoy>; DECOY_SLOTS],
    blinds: [Option<Blindness>; BLIND_SLOTS],
    rejected: u32,
}

impl GrenadeEffects {
    /// An empty table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            smokes: [None; SMOKE_SLOTS],
            fires: [None; FIRE_SLOTS],
            decoys: [None; DECOY_SLOTS],
            blinds: [None; BLIND_SLOTS],
            rejected: 0,
        }
    }

    /// Empties every table, as a round reset does (`10a`). The counters stay.
    pub fn clear(&mut self) {
        self.smokes = [None; SMOKE_SLOTS];
        self.fires = [None; FIRE_SLOTS];
        self.decoys = [None; DECOY_SLOTS];
        self.blinds = [None; BLIND_SLOTS];
    }

    /// Adds a smoke at `origin`; returns its slot, or `None` when the table is
    /// full or the origin is not finite.
    pub fn add_smoke(&mut self, origin: Vec3) -> Option<usize> {
        if !is_finite(origin) {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        }
        let slot = place(&mut self.smokes, Smoke::new(origin));
        if slot.is_none() {
            self.rejected = self.rejected.saturating_add(1);
        }
        slot
    }

    /// Adds a fire area at `origin` (molotov or incendiary); returns its slot,
    /// or `None` when the table is full or the origin is not finite.
    pub fn add_fire(&mut self, origin: Vec3) -> Option<usize> {
        if !is_finite(origin) {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        }
        let slot = place(&mut self.fires, Fire::new(origin));
        if slot.is_none() {
            self.rejected = self.rejected.saturating_add(1);
        }
        slot
    }

    /// Adds a decoy at `origin`; returns its slot, or `None` when the table is
    /// full or the origin is not finite.
    pub fn add_decoy(&mut self, origin: Vec3) -> Option<usize> {
        if !is_finite(origin) {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        }
        let slot = place(&mut self.decoys, Decoy::new(origin));
        if slot.is_none() {
            self.rejected = self.rejected.saturating_add(1);
        }
        slot
    }

    /// Starts the timed effect of `kind` at `origin`; returns its slot.
    ///
    /// Smoke, molotov/incendiary and decoy start a timed entry. HE and flash
    /// are instant and handled by [`he_damage`] and [`Self::flash`], so they
    /// return `None` without changing the table.
    pub fn activate(&mut self, kind: GrenadeKind, origin: Vec3) -> Option<usize> {
        match kind {
            GrenadeKind::Smoke => self.add_smoke(origin),
            GrenadeKind::Molotov | GrenadeKind::Incendiary => self.add_fire(origin),
            GrenadeKind::Decoy => self.add_decoy(origin),
            GrenadeKind::He | GrenadeKind::Flash => None,
        }
    }

    /// Applies a flash at `origin` to `viewer` at `viewer_pos` looking along
    /// `view_dir`; returns the strength (`0..=1`) and stores the blindness.
    ///
    /// A viewer that is already blind keeps the stronger of the two effects.
    /// A full blind table rejects the new viewer and counts the rejection.
    pub fn flash(&mut self, origin: Vec3, viewer: u8, viewer_pos: Vec3, view_dir: Vec3) -> f32 {
        let strength = flash_strength(origin, viewer_pos, view_dir);
        let Some(fresh) = Blindness::new(viewer, strength) else {
            return 0.0;
        };
        for blind in self.blinds.iter_mut().flatten() {
            if blind.viewer == viewer {
                if fresh.ticks_left > blind.ticks_left || fresh.peak_alpha > blind.peak_alpha {
                    *blind = fresh;
                }
                return strength;
            }
        }
        for slot in &mut self.blinds {
            if slot.is_none() {
                *slot = Some(fresh);
                return strength;
            }
        }
        self.rejected = self.rejected.saturating_add(1);
        strength
    }

    /// Advances every active effect one tick and drops the expired ones.
    pub fn tick(&mut self) {
        for slot in &mut self.smokes {
            if let Some(smoke) = slot {
                smoke.tick();
                if !smoke.is_active() {
                    *slot = None;
                }
            }
        }
        for slot in &mut self.fires {
            if let Some(fire) = slot {
                fire.tick();
                if !fire.is_active() {
                    *slot = None;
                }
            }
        }
        for slot in &mut self.decoys {
            if let Some(decoy) = slot {
                decoy.tick();
                if !decoy.is_active() {
                    *slot = None;
                }
            }
        }
        for slot in &mut self.blinds {
            if let Some(blind) = slot {
                if !blind.tick() {
                    *slot = None;
                }
            }
        }
    }

    /// The smoke of `index`, if any.
    #[inline]
    #[must_use]
    pub fn smoke(self, index: usize) -> Option<Smoke> {
        self.smokes.get(index).copied().flatten()
    }

    /// The fire area of `index`, if any.
    #[inline]
    #[must_use]
    pub fn fire(self, index: usize) -> Option<Fire> {
        self.fires.get(index).copied().flatten()
    }

    /// The decoy of `index`, if any.
    #[inline]
    #[must_use]
    pub fn decoy(self, index: usize) -> Option<Decoy> {
        self.decoys.get(index).copied().flatten()
    }

    /// The blindness entry of `index`, if any.
    #[inline]
    #[must_use]
    pub fn blind_at(self, index: usize) -> Option<Blindness> {
        self.blinds.get(index).copied().flatten()
    }

    /// The blindness of `viewer`, if any.
    #[must_use]
    pub fn blindness(self, viewer: u8) -> Option<Blindness> {
        self.blinds
            .iter()
            .flatten()
            .find(|blind| blind.viewer == viewer)
            .copied()
    }

    /// White-overlay alpha of `viewer`: 0 when the viewer sees clearly.
    #[must_use]
    pub fn blindness_alpha(self, viewer: u8) -> f32 {
        self.blindness(viewer).map_or(0.0, Blindness::alpha)
    }

    /// Number of active smokes.
    #[must_use]
    pub fn smoke_count(self) -> usize {
        self.smokes.iter().flatten().count()
    }

    /// Number of active fire areas.
    #[must_use]
    pub fn fire_count(self) -> usize {
        self.fires.iter().flatten().count()
    }

    /// Number of active decoys.
    #[must_use]
    pub fn decoy_count(self) -> usize {
        self.decoys.iter().flatten().count()
    }

    /// Number of blinded viewers.
    #[must_use]
    pub fn blind_count(self) -> usize {
        self.blinds.iter().flatten().count()
    }

    /// True when a smoke blocks the segment `from`–`to`.
    ///
    /// The rule is a plain sphere test on every active smoke: no map raycast,
    /// which is what the card asks for in v1.
    #[must_use]
    pub fn blocks_vision(self, from: Vec3, to: Vec3) -> bool {
        self.smokes
            .iter()
            .flatten()
            .any(|smoke| smoke.blocks_segment(from, to))
    }

    /// True when an active decoy is within [`DECOY_RADIUS`] of `listener`.
    #[must_use]
    pub fn decoy_distracts(self, listener: Vec3) -> bool {
        self.decoys
            .iter()
            .flatten()
            .any(|decoy| decoy.audible_at(listener))
    }

    /// Origin of the first decoy that emits a sound pulse this tick and is
    /// audible at `listener`, for the audio host.
    #[must_use]
    pub fn decoy_pulse(self, listener: Vec3) -> Option<Vec3> {
        self.decoys
            .iter()
            .flatten()
            .find(|decoy| decoy.pulsing() && decoy.audible_at(listener))
            .map(|decoy| decoy.origin())
    }

    /// Entries the table refused because it was full or the origin was broken.
    #[inline]
    #[must_use]
    pub fn rejected_count(self) -> u32 {
        self.rejected
    }
}

impl Default for GrenadeEffects {
    fn default() -> Self {
        Self::new()
    }
}

/// Damage of an HE grenade at `origin` to a target at `target` with `armour`.
///
/// It uses the radius and the maximum damage of `06` (350 / 98) and the
/// fall-off and armour curve of [`explosion_damage`] (`8e`), so the damage
/// falls linearly with distance and stops at the radius.
#[must_use]
pub fn he_damage(origin: Vec3, target: Vec3, armour: u8) -> DamageResult {
    let Some(distance_sq) = distance_squared(origin, target) else {
        return explosion_damage(f32::NAN, HE_RADIUS, HE_MAX_DAMAGE, armour);
    };
    let distance = crate::math::sqrt(distance_sq);
    explosion_damage(distance, HE_RADIUS, HE_MAX_DAMAGE, armour)
}

/// Damage of one fire pulse at `origin` to a target at `target` with `armour`.
///
/// It uses the radius and the maximum damage of `06` (120 / 40) and the same
/// linear fall-off and armour curve as the HE grenade.
#[must_use]
pub fn fire_damage(origin: Vec3, target: Vec3, armour: u8) -> DamageResult {
    let Some(distance_sq) = distance_squared(origin, target) else {
        return explosion_damage(f32::NAN, FIRE_RADIUS, FIRE_MAX_DAMAGE, armour);
    };
    let distance = crate::math::sqrt(distance_sq);
    explosion_damage(distance, FIRE_RADIUS, FIRE_MAX_DAMAGE, armour)
}

/// Strength of a flash at `origin` for a viewer at `viewer_pos` looking along
/// `view_dir`, in `0..=1`.
///
/// The value is the product of the angle term (the cosine between the view
/// direction and the direction to the flash, clamped to `0..=1`, so looking
/// away blinds nobody) and the distance term (`1 - distance / FLASH_RADIUS`,
/// `0` at the radius). A flash at the viewer's own position blinds fully. A
/// non-finite input, a zero view direction or a viewer outside the radius
/// gives 0.
#[must_use]
pub fn flash_strength(origin: Vec3, viewer_pos: Vec3, view_dir: Vec3) -> f32 {
    if !is_finite(origin) || !is_finite(viewer_pos) || !is_finite(view_dir) {
        return 0.0;
    }
    let delta = origin.sub(viewer_pos);
    let distance_sq = delta.dot(delta);
    if !distance_sq.is_finite() || distance_sq >= FLASH_RADIUS * FLASH_RADIUS {
        return 0.0;
    }
    let distance = crate::math::sqrt(distance_sq);
    if !distance.is_finite() {
        return 0.0;
    }
    let distance_factor = (1.0 - distance / FLASH_RADIUS).clamp(0.0, 1.0);
    if distance <= 1e-6 {
        return distance_factor;
    }
    let view = view_dir.normalize();
    if view == Vec3::ZERO {
        return 0.0;
    }
    let facing = view.dot(delta.scale(1.0 / distance)).clamp(0.0, 1.0);
    (facing * distance_factor).clamp(0.0, 1.0)
}

/// Blindness duration in ticks for a flash `strength` in `0..=1`.
///
/// The longest blindness is [`FLASH_DURATION_TICKS`] (3 s of `06`); a weaker
/// flash collects proportionally fewer ticks, rounded to the nearest tick. A
/// non-finite or negative strength gives 0.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
// Strength is clamped to 0..=1 before the arithmetic, so the result is in
// 0..=FLASH_DURATION_TICKS and the cast to u16 cannot wrap or truncate.
pub fn flash_ticks(strength: f32) -> u16 {
    if !strength.is_finite() || strength <= 0.0 {
        return 0;
    }
    let strength = strength.min(1.0);
    (f32::from(FLASH_DURATION_TICKS) * strength).round() as u16
}

/// Places `value` in the first free slot of `slots`; `None` when it is full.
fn place<T: Copy>(slots: &mut [Option<T>], value: T) -> Option<usize> {
    let index = slots.iter().position(Option::is_none)?;
    let slot = slots.get_mut(index)?;
    *slot = Some(value);
    Some(index)
}

/// True when all three components are finite.
#[inline]
fn is_finite(vector: Vec3) -> bool {
    vector.x.is_finite() && vector.y.is_finite() && vector.z.is_finite()
}

/// Squared distance between two points, or `None` when either is not finite.
#[inline]
fn distance_squared(first: Vec3, second: Vec3) -> Option<f32> {
    if !is_finite(first) || !is_finite(second) {
        return None;
    }
    let delta = first.sub(second);
    let value = delta.dot(delta);
    if value.is_finite() {
        Some(value)
    } else {
        None
    }
}

/// True when the segment `from`–`to` touches the sphere of `center` and
/// `radius`.
///
/// The closest point of the segment to the centre is computed with a clamped
/// parameter and compared by squared distance, so no square root is needed.
/// A non-finite input, a negative radius or an empty segment is answered by
/// the point test of the two ends.
#[must_use]
fn segment_hits_sphere(from: Vec3, to: Vec3, center: Vec3, radius: f32) -> bool {
    if !is_finite(from)
        || !is_finite(to)
        || !is_finite(center)
        || !radius.is_finite()
        || radius < 0.0
    {
        return false;
    }
    let segment = to.sub(from);
    let length_sq = segment.dot(segment);
    let t = if length_sq > 0.0 && length_sq.is_finite() {
        let offset = center.sub(from);
        (offset.dot(segment) / length_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = from.add(segment.scale(t));
    distance_squared(closest, center).is_some_and(|distance_sq| distance_sq <= radius * radius)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::health::Health;

    #[test]
    fn the_constants_carry_the_rows_of_06() {
        assert_eq!(HE_RADIUS, 350.0);
        assert_eq!(HE_MAX_DAMAGE, 98);
        assert_eq!(FLASH_RADIUS, 500.0);
        assert_eq!(SMOKE_RADIUS, 144.0);
        assert_eq!(FIRE_RADIUS, 120.0);
        assert_eq!(FIRE_MAX_DAMAGE, 40);
        assert_eq!(GrenadeKind::Flash.duration_ticks(), FLASH_DURATION_TICKS);
        assert_eq!(GrenadeKind::Smoke.duration_ticks(), SMOKE_DURATION_TICKS);
        assert_eq!(GrenadeKind::Molotov.duration_ticks(), FIRE_DURATION_TICKS);
        assert_eq!(
            GrenadeKind::Incendiary.duration_ticks(),
            FIRE_DURATION_TICKS
        );
        assert_eq!(GrenadeKind::Decoy.duration_ticks(), DECOY_DURATION_TICKS);
    }

    #[test]
    fn a_segment_through_the_sphere_is_blocked() {
        let center = Vec3::new(0.0, 64.0, 0.0);
        assert!(segment_hits_sphere(
            Vec3::new(-500.0, 64.0, 0.0),
            Vec3::new(500.0, 64.0, 0.0),
            center,
            144.0
        ));
        assert!(!segment_hits_sphere(
            Vec3::new(-500.0, 500.0, 0.0),
            Vec3::new(500.0, 500.0, 0.0),
            center,
            144.0
        ));
        // The segment stops short of the sphere.
        assert!(!segment_hits_sphere(
            Vec3::new(-500.0, 64.0, 0.0),
            Vec3::new(-145.0, 64.0, 0.0),
            center,
            144.0
        ));
        assert!(!segment_hits_sphere(
            Vec3::new(f32::NAN, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
            center,
            144.0
        ));
    }

    #[test]
    fn the_flash_is_stronger_face_on_and_close() {
        let viewer = Vec3::ZERO;
        let forward = Vec3::new(0.0, 0.0, -1.0);
        let close = flash_strength(Vec3::new(0.0, 0.0, -100.0), viewer, forward);
        let far = flash_strength(Vec3::new(0.0, 0.0, -400.0), viewer, forward);
        assert!(close > far);
        assert!(close > 0.0 && close <= 1.0);
        assert_eq!(
            flash_strength(Vec3::new(0.0, 0.0, 100.0), viewer, forward),
            0.0
        );
        assert_eq!(
            flash_strength(Vec3::new(0.0, 0.0, -100.0), viewer, Vec3::ZERO),
            0.0
        );
        assert_eq!(
            flash_strength(Vec3::new(0.0, 0.0, -600.0), viewer, forward),
            0.0
        );
        assert_eq!(
            flash_strength(Vec3::new(f32::NAN, 0.0, 0.0), viewer, forward),
            0.0
        );
        assert_eq!(flash_ticks(f32::NAN), 0);
        assert_eq!(flash_ticks(10.0), FLASH_DURATION_TICKS);
    }

    #[test]
    fn a_he_grenade_damages_and_kills_a_player() {
        let origin = Vec3::ZERO;
        let mut health = Health::new();
        let hit = he_damage(origin, Vec3::new(175.0, 0.0, 0.0), 0);
        assert_eq!(hit.damage, 49, "half the radius is half the damage");
        assert!(!health.apply_damage(&he_damage(origin, origin, 0)));
        assert_eq!(health.hp(), 2, "98 points leave 2 of 100");
        assert!(health.apply_damage(&he_damage(origin, origin, 0)));
        assert!(health.is_dead());
    }
}
