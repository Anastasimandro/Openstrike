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

//! Recoil and spread (`8b-3`): the learnable pattern and the spread cone of a
//! shot.
//!
//! `sistemas/05_ARMAS_GRANADAS.md` §5 fixes the three rules of this module:
//!
//! 1. **Fixed pattern.** Every weapon has a `const` array of yaw and pitch
//!    increments in degrees ([`RecoilPattern`]). Shot `k` of a burst adds the
//!    offset of step `k`, so the path is learnable and identical on every
//!    target. Step 0 is `(0, 0)` in every pattern: **the first shot of a burst
//!    is accurate**.
//! 2. **Spread** ([`spread_degrees`]) grows with the horizontal speed, with
//!    the previous shots of the burst, and, most of all, in the air. Crouching
//!    multiplies the whole cone by [`SPREAD_CROUCH_SCALE`], so it always
//!    lowers it.
//! 3. **Determinism.** The cone is drawn from an xorshift32 state seeded with
//!    `server_tick ^ player_id` ([`recoil_seed`]). There is no `rand` crate, no
//!    `f64` and no heap: the whole shot is a few arithmetic operations and the
//!    `libm` trigonometry of [`crate::math`], so the host and a predicting
//!    client get the same bits (`04_REFERENCIA_C99.md` §6).
//!
//! The angles follow [`crate::math`]: yaw 0 / pitch 0 looks at `-Z`, positive
//! yaw turns right and positive pitch looks up. A positive pattern yaw
//! therefore kicks the aim to the right and a positive pattern pitch kicks it
//! up.
//!
//! The pattern and spread numbers are **TUNING** values: `06_REFERENCIA_GAME.md`
//! has no recoil column, and this task owns the curve. They are recorded in
//! `sistemas/05_ARMAS_GRANADAS.md` §5 and in the card's Result. Damage
//! (`8b-2`), the trace (`8b-1`), reload (`8c`) and the network prediction of
//! recoil (`13c-*`) are not here.

use crate::math::{atan2_deg, cos_deg, sin_deg, sqrt, Vec3};
use crate::weapons::table::{weapon_data, WeaponCategory, WeaponId};

/// Largest number of steps one recoil pattern holds.
///
/// A 30-round magazine of the AK-47 or the M4A4 fills it exactly; a longer
/// burst keeps the offset of the last step instead of reading out of range.
pub const RECOIL_PATTERN_MAX: usize = 30;

/// Ticks without a shot after which the burst restarts, so the next shot is
/// the accurate first one again (32 ticks = 0.5 s at 64 Hz).
pub const BURST_RESET_TICKS: u32 = 32;

/// Horizontal speed of the body on foot, the reference of the spread curve
/// (`SPEED_RUN` of `06_REFERENCIA_GAME.md`, 250 u/s).
pub const SPEED_SPREAD_REFERENCE: f32 = 250.0;

/// Extra spread at [`SPEED_SPREAD_REFERENCE`], in degrees (2.5°).
pub const SPREAD_SPEED_SCALE: f32 = 2.5;

/// Extra spread of a shot fired in the air, in degrees (5°).
pub const SPREAD_AIR: f32 = 5.0;

/// Factor applied to the whole cone while crouched (0.75).
pub const SPREAD_CROUCH_SCALE: f32 = 0.75;

/// Extra spread of every earlier shot of the burst, in degrees (0.25°).
pub const SPREAD_PER_SHOT: f32 = 0.25;

/// Ceiling of the burst term of the spread, in degrees (1.5°).
pub const SPREAD_BURST_MAX: f32 = 1.5;

/// Ceiling of the whole cone, in degrees (12°).
pub const SPREAD_MAX: f32 = 12.0;

/// Half-angle of the pitch clamp of a shot, in degrees.
///
/// A shot never points straight up or straight down: the yaw of such a
/// direction is undefined, which would make the result of the same seed depend
/// on the order of the operations.
pub const PITCH_LIMIT_DEG: f32 = 89.0;

/// The recoil pattern of one weapon: `steps` yaw and pitch increments in
/// degrees, one per shot of a burst.
///
/// The arrays are fixed and the struct is `Copy`, so a pattern never allocates.
/// Use [`Self::step`] instead of indexing the arrays: it clamps the shot index
/// and is total for every pattern, including an empty one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecoilPattern {
    /// Number of usable steps, `0..=RECOIL_PATTERN_MAX`.
    pub steps: usize,
    /// Yaw increment of every step in degrees; positive kicks to the right.
    pub yaw: [f32; RECOIL_PATTERN_MAX],
    /// Pitch increment of every step in degrees; positive kicks up.
    pub pitch: [f32; RECOIL_PATTERN_MAX],
}

impl RecoilPattern {
    /// Total yaw and pitch offset of shot `shot_index` of a burst, in degrees.
    ///
    /// The arrays hold the increment of every shot, so the offset of shot `k`
    /// is the sum of the increments `0..=k`: the pattern climbs as the burst
    /// goes on. A step beyond the pattern keeps the last one (a burst longer
    /// than the magazine cannot walk out of the array), and an empty pattern is
    /// `(0, 0)`. The sum runs in index order, so the result is bit-identical on
    /// every target.
    #[inline]
    #[must_use]
    pub fn step(&self, shot_index: u32) -> (f32, f32) {
        if self.steps == 0 {
            return (0.0, 0.0);
        }
        let last = self.steps - 1;
        let index = (shot_index as usize).min(last);
        let mut yaw = 0.0;
        let mut pitch = 0.0;
        let mut step = 0;
        while step <= index {
            yaw += self.yaw[step];
            pitch += self.pitch[step];
            step += 1;
        }
        (yaw, pitch)
    }
}

/// Copies `source` into a fixed array, zero-filling the rest.
const fn padded(source: &[f32]) -> [f32; RECOIL_PATTERN_MAX] {
    let mut out = [0.0; RECOIL_PATTERN_MAX];
    let mut index = 0;
    while index < source.len() && index < RECOIL_PATTERN_MAX {
        out[index] = source[index];
        index += 1;
    }
    out
}

/// Builds a pattern from two constant slices; the shorter one sets `steps`.
const fn build_pattern(yaw: &[f32], pitch: &[f32]) -> RecoilPattern {
    let yaw_steps = if yaw.len() < pitch.len() {
        yaw.len()
    } else {
        pitch.len()
    };
    let steps = if yaw_steps < RECOIL_PATTERN_MAX {
        yaw_steps
    } else {
        RECOIL_PATTERN_MAX
    };
    RecoilPattern {
        steps,
        yaw: padded(yaw),
        pitch: padded(pitch),
    }
}

// TUNING: every pattern below holds the increment of one shot, starts at
// `0.0` — the accurate first shot — and climbs as the burst goes on, so the
// offset of shot `k` (`RecoilPattern::step`) is the sum of the first `k + 1`
// increments. The yaw goes right and then back to the left, so the path is
// learnable, and the pitch of a rifle is larger than the one of an SMG because
// the table gives it more kick per round.
const AK47: RecoilPattern = build_pattern(
    &[
        0.0, 0.15, 0.20, 0.25, 0.30, 0.35, 0.40, 0.35, 0.30, 0.25, 0.20, 0.15, 0.10, 0.05, 0.00,
        -0.10, -0.20, -0.30, -0.40, -0.35, -0.30, -0.25, -0.20, -0.15, -0.10, -0.05, 0.05, 0.10,
        0.15, 0.20,
    ],
    &[
        0.0, 0.60, 0.70, 0.75, 0.80, 0.85, 0.85, 0.85, 0.85, 0.85, 0.80, 0.80, 0.75, 0.70, 0.70,
        0.65, 0.65, 0.60, 0.60, 0.55, 0.55, 0.50, 0.50, 0.45, 0.45, 0.40, 0.40, 0.35, 0.35, 0.30,
    ],
);

const M4A4: RecoilPattern = build_pattern(
    &[
        0.0, -0.10, 0.15, 0.20, 0.25, 0.20, 0.15, 0.10, 0.05, 0.00, -0.05, -0.10, -0.15, -0.20,
        -0.15, -0.10, -0.05, 0.05, 0.10, 0.15, 0.10, 0.05, 0.00, -0.05, -0.10, -0.05, 0.05, 0.10,
        0.05, 0.00,
    ],
    &[
        0.0, 0.50, 0.55, 0.60, 0.62, 0.62, 0.60, 0.58, 0.58, 0.55, 0.55, 0.52, 0.50, 0.48, 0.45,
        0.45, 0.42, 0.40, 0.38, 0.35, 0.35, 0.32, 0.30, 0.28, 0.25, 0.25, 0.22, 0.20, 0.20, 0.18,
    ],
);

const DEAGLE: RecoilPattern = build_pattern(
    &[0.0, 0.20, 0.30, 0.35, 0.30, 0.25, 0.20],
    &[0.0, 1.80, 1.60, 1.40, 1.20, 1.00, 0.80],
);

const AWP: RecoilPattern = build_pattern(&[0.0, 0.15], &[0.0, 3.50]);

const NEGEV: RecoilPattern = build_pattern(
    &[
        0.0, 0.20, 0.30, 0.35, 0.40, 0.45, 0.50, 0.45, 0.40, 0.35, 0.30, 0.20, 0.10, 0.00, -0.10,
        -0.20, -0.30, -0.40, -0.35, -0.30, -0.20, -0.10, 0.00, 0.10, 0.20, 0.15, 0.05, -0.05,
        -0.10, -0.15,
    ],
    &[
        0.0, 0.75, 0.80, 0.85, 0.90, 0.95, 0.95, 0.95, 0.95, 0.90, 0.90, 0.85, 0.85, 0.80, 0.80,
        0.75, 0.75, 0.70, 0.70, 0.65, 0.65, 0.60, 0.60, 0.55, 0.55, 0.50, 0.50, 0.45, 0.45, 0.40,
    ],
);

const PISTOL: RecoilPattern = build_pattern(
    &[0.0, 0.20, 0.25, 0.30, 0.25, 0.20, 0.15, 0.10, 0.05],
    &[0.0, 1.20, 1.30, 1.30, 1.20, 1.10, 1.00, 0.90, 0.80],
);

const SMG: RecoilPattern = build_pattern(
    &[
        0.0, 0.10, 0.15, 0.20, 0.25, 0.30, 0.25, 0.20, 0.15, 0.10, 0.05, 0.00, -0.05, -0.10, -0.15,
        -0.10, -0.05, 0.00, 0.05, 0.10, 0.15, 0.10, 0.05, 0.00, -0.05, -0.10, -0.05, 0.00, 0.05,
        0.10,
    ],
    &[
        0.0, 0.40, 0.45, 0.48, 0.50, 0.52, 0.52, 0.50, 0.48, 0.45, 0.45, 0.42, 0.40, 0.38, 0.35,
        0.35, 0.32, 0.30, 0.28, 0.25, 0.25, 0.22, 0.20, 0.20, 0.18, 0.15, 0.15, 0.12, 0.10, 0.10,
    ],
);

const SHOTGUN: RecoilPattern = build_pattern(
    &[0.0, 0.25, 0.30, 0.30, 0.25, 0.20, 0.15],
    &[0.0, 2.20, 2.00, 1.80, 1.60, 1.40, 1.20],
);

const LMG: RecoilPattern = build_pattern(
    &[
        0.0, 0.15, 0.25, 0.30, 0.35, 0.40, 0.45, 0.40, 0.35, 0.30, 0.25, 0.20, 0.15, 0.10, 0.05,
        0.00, -0.10, -0.20, -0.30, -0.25, -0.20, -0.15, -0.10, -0.05, 0.00, 0.05, 0.10, 0.05, 0.00,
        -0.05,
    ],
    &[
        0.0, 0.60, 0.65, 0.70, 0.75, 0.78, 0.80, 0.80, 0.78, 0.78, 0.75, 0.75, 0.72, 0.70, 0.68,
        0.65, 0.65, 0.62, 0.60, 0.58, 0.58, 0.55, 0.52, 0.50, 0.50, 0.48, 0.45, 0.45, 0.42, 0.40,
    ],
);

/// A weapon with no recoil: the knife and the C4 kick nowhere.
const NO_RECOIL: RecoilPattern = build_pattern(&[], &[]);

/// Base spread of a category in degrees, before movement and burst.
///
/// TUNING: a rifle is the most accurate, a shotgun the least. The knife and
/// the C4 have none.
#[inline]
#[must_use]
pub const fn base_spread(category: WeaponCategory) -> f32 {
    match category {
        WeaponCategory::Pistol => 0.20,
        WeaponCategory::Smg => 0.35,
        WeaponCategory::Rifle => 0.10,
        WeaponCategory::Shotgun => 1.00,
        WeaponCategory::Lmg => 0.30,
        WeaponCategory::Knife | WeaponCategory::Bomb => 0.0,
    }
}

/// Pattern of a category, used by a weapon without a pattern of its own.
#[inline]
#[must_use]
const fn category_pattern(category: WeaponCategory) -> &'static RecoilPattern {
    match category {
        WeaponCategory::Pistol => &PISTOL,
        WeaponCategory::Smg => &SMG,
        WeaponCategory::Rifle => &M4A4,
        WeaponCategory::Shotgun => &SHOTGUN,
        WeaponCategory::Lmg => &LMG,
        WeaponCategory::Knife | WeaponCategory::Bomb => &NO_RECOIL,
    }
}

/// Recoil pattern of `weapon`.
///
/// The AK-47, the M4A4, the Desert Eagle, the AWP and the Negev have their own
/// learnable pattern; every other weapon uses the one of its category. The
/// knife and the C4 have none.
#[must_use]
pub fn pattern(weapon: WeaponId) -> &'static RecoilPattern {
    match weapon {
        WeaponId::Ak47 => &AK47,
        WeaponId::M4A4 => &M4A4,
        WeaponId::Deagle => &DEAGLE,
        WeaponId::Awp | WeaponId::Ssg08 | WeaponId::G3sg1 | WeaponId::Scar20 => &AWP,
        WeaponId::Negev | WeaponId::M249 => &NEGEV,
        _ => category_pattern(weapon_data(weapon).category),
    }
}

/// Mixes `server_tick ^ player_id` into the xorshift32 state of a shot.
///
/// Two players shooting in the same tick get different cones, and the same
/// tick of two different servers gives the same one. A finaliser (integer
/// multiplication and XOR only) spreads the seed, so neighbouring ticks do not
/// start with neighbouring states.
#[inline]
#[must_use]
pub const fn recoil_seed(server_tick: u32, player_id: u32) -> u32 {
    let mut state = server_tick ^ player_id.wrapping_mul(0x9E37_79B9);
    state ^= state >> 16;
    state = state.wrapping_mul(0x7FEB_352D);
    state ^= state >> 15;
    state = state.wrapping_mul(0x846C_A68B);
    state ^= state >> 16;
    if state == 0 {
        // The all-zero state is a fixed point of xorshift32.
        0x9E37_79B9
    } else {
        state
    }
}

/// One step of the xorshift32 generator of Marsaglia.
///
/// It is the only randomness of a shot: 32 bits of state, three shifts and
/// three XORs, no allocation and no platform call, so Windows and Linux give
/// the same sequence. A state of 0 is replaced by a constant, because 0 is a
/// fixed point of the generator.
#[inline]
#[must_use]
pub const fn xorshift32(state: &mut u32) -> u32 {
    let mut value = if *state == 0 { 0x9E37_79B9 } else { *state };
    value ^= value << 13;
    value ^= value >> 17;
    value ^= value << 5;
    *state = value;
    value
}

/// Uniform value in `[0, 1)` from the generator.
#[allow(clippy::cast_precision_loss)] // 24 bits of the value are exact in f32
#[inline]
fn next_unit(state: &mut u32) -> f32 {
    let value = xorshift32(state);
    (value >> 8) as f32 / 16_777_216.0
}

/// Yaw and pitch of a direction in degrees, following [`crate::math`].
///
/// A zero, infinite or `NaN` direction is treated as yaw 0 / pitch 0.
#[allow(clippy::suboptimal_flops)] // FMA rounds differently from the C baseline (`04` §6)
#[inline]
#[must_use]
pub fn angles_of(direction: Vec3) -> (f32, f32) {
    let dir = direction.normalize();
    if dir.x == 0.0 && dir.y == 0.0 && dir.z == 0.0 {
        // A direction that cannot be normalised has no yaw; `-0.0` on the Z
        // axis would otherwise give 180° instead of 0°.
        return (0.0, 0.0);
    }
    let flat = sqrt(dir.x * dir.x + dir.z * dir.z);
    let pitch = atan2_deg(dir.y, flat);
    let yaw = atan2_deg(dir.x, -dir.z);
    (yaw, pitch)
}

/// Unit direction of a yaw and a pitch in degrees, following [`crate::math`].
#[inline]
#[must_use]
pub fn direction_of(yaw_deg: f32, pitch_deg: f32) -> Vec3 {
    let cos_pitch = cos_deg(pitch_deg);
    Vec3::new(
        sin_deg(yaw_deg) * cos_pitch,
        sin_deg(pitch_deg),
        -cos_deg(yaw_deg) * cos_pitch,
    )
}

/// Half-angle of the spread cone of a shot, in degrees.
///
/// The cone is the base spread of the category plus the term of the horizontal
/// speed (up to [`SPREAD_SPEED_SCALE`] at [`SPEED_SPREAD_REFERENCE`]) plus the
/// term of the earlier shots of the burst (up to [`SPREAD_BURST_MAX`]). A shot
/// in the air adds [`SPREAD_AIR`] and the full speed term, because a player in
/// the air cannot stop the movement of the shot. Crouching multiplies the
/// result by [`SPREAD_CROUCH_SCALE`], so it always lowers it, and the result
/// never exceeds [`SPREAD_MAX`].
///
/// `shots_so_far` is the index of the shot in its burst: 0 is the first, the
/// accurate one.
#[allow(clippy::cast_precision_loss)] // the burst index is bounded by a magazine
#[must_use]
pub fn spread_degrees(
    weapon: WeaponId,
    speed: f32,
    airborne: bool,
    crouched: bool,
    shots_so_far: u32,
) -> f32 {
    let base = base_spread(weapon_data(weapon).category);
    let speed = if speed.is_finite() {
        speed.max(0.0)
    } else {
        0.0
    };
    let movement = (speed / SPEED_SPREAD_REFERENCE).clamp(0.0, 1.0) * SPREAD_SPEED_SCALE;
    let burst = (shots_so_far as f32 * SPREAD_PER_SHOT).min(SPREAD_BURST_MAX);
    let mut total = base + movement + burst;
    if airborne {
        total += SPREAD_AIR + SPREAD_SPEED_SCALE;
    }
    if crouched {
        total *= SPREAD_CROUCH_SCALE;
    }
    total.clamp(0.0, SPREAD_MAX)
}

/// Final direction of one shot: the aim, the pattern step and the spread cone.
///
/// `aim` is the direction the player looks at (any length; it is normalised),
/// `shot_index` the position of the shot in its burst (0 for the first, which
/// adds no pattern offset), `speed` the horizontal speed of the body in units
/// per second, `seed` the state from [`recoil_seed`].
///
/// The call is pure: the same arguments always give the same direction, bit
/// for bit. It allocates nothing and contains no `f64`.
// The two cones are a plain multiply and add: FMA would round differently
// from the rest of the simulation (`04_REFERENCIA_C99.md` §6).
#[allow(clippy::suboptimal_flops, clippy::too_many_arguments)]
#[must_use]
pub fn shot_direction(
    weapon: WeaponId,
    aim: Vec3,
    shot_index: u32,
    walk_speed: f32,
    airborne: bool,
    crouched: bool,
    seed: u32,
) -> Vec3 {
    let (pattern_yaw, pattern_pitch) = pattern(weapon).step(shot_index);
    let cone = spread_degrees(weapon, walk_speed, airborne, crouched, shot_index);
    let mut state = seed ^ shot_index.wrapping_mul(0x9E37_79B9);
    let yaw_spread = (next_unit(&mut state) * 2.0 - 1.0) * cone;
    let pitch_spread = (next_unit(&mut state) * 2.0 - 1.0) * cone;
    let (yaw, pitch) = angles_of(aim);
    direction_of(
        yaw + pattern_yaw + yaw_spread,
        (pitch + pattern_pitch + pitch_spread).clamp(-PITCH_LIMIT_DEG, PITCH_LIMIT_DEG),
    )
}

/// Recoil state of one player: how many shots of the burst are done and how
/// long the trigger has been released.
///
/// Call [`Self::tick`] once per simulation tick and [`Self::shot`] when the
/// player fires. The state is four integers, so it is `Copy`, small enough for
/// a fixed player array, and its [`Self::shot`] allocates nothing.
///
/// A burst longer than the pattern keeps its last step. [`Self::tick`] clears
/// the burst after [`BURST_RESET_TICKS`] ticks without a shot, so the pattern
/// recovers and the next first shot is accurate again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Recoil {
    seed: u32,
    burst: u32,
    idle_ticks: u32,
}

impl Recoil {
    /// Recoil of a player, seeded with the tick and the player id.
    #[must_use]
    pub const fn new(server_tick: u32, player_id: u32) -> Self {
        Self {
            seed: recoil_seed(server_tick, player_id),
            burst: 0,
            idle_ticks: BURST_RESET_TICKS,
        }
    }

    /// Reseeds the state at the start of a round or of a spawn.
    pub const fn reseed(&mut self, server_tick: u32, player_id: u32) {
        self.seed = recoil_seed(server_tick, player_id);
        self.burst = 0;
        self.idle_ticks = BURST_RESET_TICKS;
    }

    /// Seed of the shots of this player.
    #[inline]
    #[must_use]
    pub const fn seed(&self) -> u32 {
        self.seed
    }

    /// Shots already fired in the current burst: the index of the next one.
    #[inline]
    #[must_use]
    pub const fn burst(&self) -> u32 {
        self.burst
    }

    /// Advances the recovery of the pattern by one tick without a shot.
    ///
    /// After [`BURST_RESET_TICKS`] idle ticks the burst is cleared and the
    /// next shot is the accurate first one.
    pub const fn tick(&mut self) {
        if self.idle_ticks < BURST_RESET_TICKS {
            self.idle_ticks += 1;
        }
        if self.idle_ticks >= BURST_RESET_TICKS {
            self.burst = 0;
        }
    }

    /// One shot: advances the burst and returns the final direction.
    ///
    /// The arguments are those of [`shot_direction`] minus the seed and the
    /// index, which the state owns.
    pub fn shot(&mut self, weapon: WeaponId, aim: Vec3, speed: f32, airborne: bool) -> Vec3 {
        self.shot_stance(weapon, aim, speed, airborne, false)
    }

    /// [`Self::shot`] with the stance: crouching narrows the spread cone.
    pub fn shot_stance(
        &mut self,
        weapon: WeaponId,
        aim: Vec3,
        speed: f32,
        airborne: bool,
        crouched: bool,
    ) -> Vec3 {
        let index = self.burst;
        self.burst = self.burst.saturating_add(1);
        self.idle_ticks = 0;
        shot_direction(weapon, aim, index, speed, airborne, crouched, self.seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_starts_accurate_and_stays_finite() {
        for weapon in WeaponId::ALL {
            let pattern = pattern(weapon);
            let (yaw, pitch) = pattern.step(0);
            assert_eq!((yaw, pitch), (0.0, 0.0), "{weapon:?} first step");
            for index in 0..pattern.steps {
                assert!(
                    pattern.yaw[index].abs() <= 5.0 && pattern.pitch[index].abs() <= 5.0,
                    "{weapon:?} step {index} is too large"
                );
                assert!(pattern.yaw[index].is_finite() && pattern.pitch[index].is_finite());
            }
        }
        assert_eq!(pattern(WeaponId::Knife).steps, 0);
        assert_eq!(pattern(WeaponId::C4).steps, 0);
        assert_eq!(pattern(WeaponId::Ak47).steps, RECOIL_PATTERN_MAX);
    }

    #[test]
    fn a_step_past_the_pattern_keeps_the_last_one() {
        let pattern = pattern(WeaponId::Awp);
        let last = pattern.step(u32::try_from(pattern.steps - 1).unwrap_or(u32::MAX));
        assert_eq!(pattern.step(u32::MAX), last);
        assert_eq!(pattern.step(9_999), last);
    }

    #[test]
    fn the_seed_mixes_the_tick_and_the_player() {
        assert_eq!(recoil_seed(7, 3), recoil_seed(7, 3));
        assert_ne!(recoil_seed(7, 3), recoil_seed(7, 4));
        assert_ne!(recoil_seed(7, 3), recoil_seed(8, 3));
        assert_ne!(recoil_seed(0, 0), 0, "the zero state is never returned");
    }

    #[test]
    fn the_generator_never_sticks_at_zero() {
        let mut state = 0;
        for _ in 0..8 {
            assert_ne!(xorshift32(&mut state), 0);
        }
    }

    #[test]
    fn the_angles_round_trip() {
        for (yaw, pitch) in [(0.0, 0.0), (90.0, 0.0), (-45.0, 30.0), (170.0, -20.0)] {
            let direction = direction_of(yaw, pitch);
            let (back_yaw, back_pitch) = angles_of(direction);
            assert!((back_yaw - yaw).abs() <= 1e-3, "yaw {yaw} -> {back_yaw}");
            assert!(
                (back_pitch - pitch).abs() <= 1e-3,
                "pitch {pitch} -> {back_pitch}"
            );
        }
        // A zero direction is yaw 0 / pitch 0, not a panic.
        assert_eq!(angles_of(Vec3::ZERO), (0.0, 0.0));
    }
}
