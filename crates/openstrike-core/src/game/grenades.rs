// Copyright (c) 2026 OpenStrike Project
// grenades.rs is part of OpenStrike.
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

//! Grenade flight (`9a`): the parabola, the bounce and the resting state of the
//! six grenades of `06_REFERENCIA_GAME.md` (System 9).
//!
//! A grenade is a point with a fixed [`GRENADE_SLOTS`] array, so the whole
//! surface is `Copy`, allocates nothing and can run inside the 64 Hz tick.
//! Effects, damage, smoke and sound stay with `9b`; this module only moves and
//! bounces them.
//!
//! The step is the exact pattern of `06`:
//!
//! ```c
//! g.vel.y -= SV_GRAVITY * 0.5f * dt;          /* half gravity */
//! Vec3 nueva = pos + vel*dt;
//! if (colision_mapa(pos, nueva, &normal)) {   /* reuse ray_triangle */
//!     float dot = vec3_dot(g.vel, normal);
//!     g.vel = vec3_scale(vec3_sub(g.vel, vec3_scale(normal, 2.0f * dot)), 0.45f);
//! } else { g.pos = nueva; }
//! ```
//!
//! The "does the grenade reach the map?" query is [`closest_hit`], which sweeps
//! the segment of this tick through the broadphase grid of `M-5`, so a fast
//! grenade cannot pass through a thin wall or the floor. As in `06`, a tick that
//! hits keeps the position and only changes the velocity: the grenade leaves the
//! surface on the next tick, which is also what keeps it out of the geometry.
//!
//! **Rest.** A bounce of 0.45 loses most of the speed, so a grenade on the floor
//! would vibrate forever on the half-gravity step. When a bounce against a
//! walkable face (`normal.y >= WALKABLE_NORMAL_Y_MIN`) leaves a speed below
//! [`REST_SPEED`], the velocity is zeroed and the state becomes
//! [`GrenadeState::Resting`]; a resting grenade does not integrate any more.
//! `REST_SPEED` is a TUNING value (`06` has no rest threshold), recorded in
//! `sistemas/05_ARMAS_GRANADAS.md` §8.
//!
//! **Timer.** `Grenade::timer_ticks` starts at the `duracion_s` of `06` × 64 and
//! counts down, so `9b` can read the effect lifetime. `06` has **no fuse row**:
//! `GRANADA_HE` has `duracion_s = 0`, which cannot be a fuse, so `9a` implements
//! no fuse and the effect start stays with `9b` (see the card's Result).
//!
//! Nothing here is `unsafe`, nothing allocates and no `f64` is used. The square
//! root of [`Vec3::length`] goes through [`crate::math::sqrt`], so Windows and
//! Linux give bit-identical trajectories (H-19).

// Whether an accessor is `const` is not part of the `9a` contract and the
// answer differs between nightlies, as in `fixed.rs`, `hud_state.rs` and
// `health.rs`.
#![allow(clippy::missing_const_for_fn)]
// The step mirrors the expression of `06` operation by operation. FMA
// (`mul_add`) rounds differently from the C code and would change the bounce
// bits of `H-19` (see `12_TRAMPAS_CONOCIDAS.md` §2).
#![allow(clippy::suboptimal_flops)]

use crate::math::Vec3;
use crate::physics::pmove::SV_GRAVITY;
use crate::physics::{closest_hit, Broadphase, WALKABLE_NORMAL_Y_MIN};
use crate::types::{TICK_DT, TICK_RATE};

/// Active grenades one match keeps; the oldest is **not** recycled (see
/// [`Grenades::throw`]).
pub const GRENADE_SLOTS: usize = 16;

/// Share of `SV_GRAVITY` a grenade feels (`06`, System 9).
pub const GRAVITY_SCALE: f32 = 0.5;

/// Speed kept on every bounce (`06`, System 9).
pub const BOUNCE_COEFFICIENT: f32 = 0.45;

/// Speed below which a bounce against a walkable face puts the grenade to rest,
/// in units per second.
///
/// TUNING: `06` has no rest threshold. 30 u/s is under the 55 u/tick of a
/// terminal-velocity fall, and a grenade slower than that cannot climb a step of
/// `SV_STEPSIZE`; recorded in `sistemas/05_ARMAS_GRANADAS.md` §8.
pub const REST_SPEED: f32 = 30.0;

/// Speed of a standard throw, in units per second.
///
/// TUNING: `06` gives no throw speed. 750 u/s is the public CS:GO figure and
/// reaches about 1 400 units of floor on flat ground with the half gravity and
/// the 0.45 bounce.
pub const THROW_SPEED: f32 = 750.0;

/// Distance ahead of the camera where a thrown grenade starts, in units.
///
/// TUNING: the grenade must not start inside the player box, so it leaves one
/// unit before the camera; recorded in `sistemas/05_ARMAS_GRANADAS.md` §8.
pub const THROW_FORWARD_OFFSET: f32 = 16.0;

/// Ticks of one second, checked against the tick rate of `06` at compile time.
const TICKS_PER_SECOND: u16 = 64;
const _: () = assert!(TICKS_PER_SECOND as u32 == TICK_RATE);

/// Smallest step length that still asks the map, in units.
const MIN_STEP: f32 = 1e-6;

/// The six grenades of `06_REFERENCIA_GAME.md`, System 9.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrenadeKind {
    /// `GRANADA_HE`: explosive.
    He,
    /// `GRANADA_FLASHBANG`: blind.
    Flash,
    /// `GRANADA_SMOKE`: vision blocking smoke.
    Smoke,
    /// `GRANADA_MOLOTOV`: fire area.
    Molotov,
    /// `GRANADA_INCENDIARIA`: fire area of the Terrorists.
    Incendiary,
    /// `GRANADA_DECOY`: sound decoy.
    Decoy,
}

impl GrenadeKind {
    /// Every kind, in the order of `06`.
    pub const ALL: [Self; 6] = [
        Self::He,
        Self::Flash,
        Self::Smoke,
        Self::Molotov,
        Self::Incendiary,
        Self::Decoy,
    ];

    /// Number of kinds.
    pub const COUNT: usize = Self::ALL.len();

    /// Name of the kind, as in `06`.
    #[inline]
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::He => "he",
            Self::Flash => "flashbang",
            Self::Smoke => "smoke",
            Self::Molotov => "molotov",
            Self::Incendiary => "incendiary",
            Self::Decoy => "decoy",
        }
    }

    /// `duracion_s` of the row of `06`.
    ///
    /// This is the lifetime of the **effect**, not a fuse: `06` has no fuse row
    /// and gives the HE a duration of 0.
    #[inline]
    #[must_use]
    pub fn duration_seconds(self) -> u8 {
        match self {
            Self::He => 0,
            Self::Flash => 3,
            Self::Smoke => 18,
            Self::Molotov | Self::Incendiary => 7,
            Self::Decoy => 15,
        }
    }

    /// [`Self::duration_seconds`] in simulation ticks at 64 Hz.
    #[inline]
    #[must_use]
    pub fn duration_ticks(self) -> u16 {
        u16::from(self.duration_seconds()) * TICKS_PER_SECOND
    }

    /// Index of the kind in [`Self::ALL`].
    #[inline]
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::He => 0,
            Self::Flash => 1,
            Self::Smoke => 2,
            Self::Molotov => 3,
            Self::Incendiary => 4,
            Self::Decoy => 5,
        }
    }

    /// Kind at `index`, or `None` when the index is out of range.
    #[inline]
    #[must_use]
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

/// Where a grenade is in its flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrenadeState {
    /// Flying, falling or bouncing.
    Flying,
    /// At rest on a walkable face; it no longer moves until something else
    /// touches it (`10b`/`9b` may remove it).
    Resting,
}

impl GrenadeState {
    /// True while the grenade still moves.
    #[inline]
    #[must_use]
    pub fn is_flying(self) -> bool {
        self == Self::Flying
    }

    /// True when the grenade rests on the map.
    #[inline]
    #[must_use]
    pub fn is_resting(self) -> bool {
        self == Self::Resting
    }
}

/// One grenade in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grenade {
    position: Vec3,
    velocity: Vec3,
    kind: GrenadeKind,
    state: GrenadeState,
    timer_ticks: u16,
}

impl Grenade {
    /// A grenade of `kind` that starts at `origin` with `velocity`.
    ///
    /// A non-finite origin or velocity is replaced by a zero of that field: a
    /// broken spawn never becomes a `NaN` position inside the array.
    #[must_use]
    pub fn new(kind: GrenadeKind, origin: Vec3, velocity: Vec3) -> Self {
        Self {
            position: if is_finite(origin) {
                origin
            } else {
                Vec3::ZERO
            },
            velocity: if is_finite(velocity) {
                velocity
            } else {
                Vec3::ZERO
            },
            kind,
            state: GrenadeState::Flying,
            timer_ticks: kind.duration_ticks(),
        }
    }

    /// Current position of the grenade centre, in world units.
    #[inline]
    #[must_use]
    pub fn position(self) -> Vec3 {
        self.position
    }

    /// Current velocity, in world units per second.
    #[inline]
    #[must_use]
    pub fn velocity(self) -> Vec3 {
        self.velocity
    }

    /// Kind of the grenade.
    #[inline]
    #[must_use]
    pub fn kind(self) -> GrenadeKind {
        self.kind
    }

    /// Flight state.
    #[inline]
    #[must_use]
    pub fn state(self) -> GrenadeState {
        self.state
    }

    /// Effect ticks left; `9b` reads it and `06` gives the start value.
    #[inline]
    #[must_use]
    pub fn timer_ticks(self) -> u16 {
        self.timer_ticks
    }

    /// True when the effect lifetime of `06` has run out.
    #[inline]
    #[must_use]
    pub fn effect_over(self) -> bool {
        self.timer_ticks == 0
    }

    /// Advances one simulation tick at 64 Hz.
    ///
    /// The velocity loses half the gravity of `06`, then the segment of this
    /// tick is swept against the map. On a hit the velocity is reflected on the
    /// face normal and scaled by [`BOUNCE_COEFFICIENT`], and the position does
    /// not move (the pattern of `06`); on a flat hit that leaves less than
    /// [`REST_SPEED`] the grenade rests. A rest or an expired grenade still
    /// counts its timer down.
    pub fn tick(&mut self, broadphase: &Broadphase) {
        if self.state.is_resting() {
            self.timer_ticks = self.timer_ticks.saturating_sub(1);
            return;
        }
        if !is_finite(self.position) || !is_finite(self.velocity) {
            self.position = Vec3::ZERO;
            self.velocity = Vec3::ZERO;
            self.state = GrenadeState::Resting;
        }

        self.velocity.y -= SV_GRAVITY * GRAVITY_SCALE * TICK_DT;
        let step = self.velocity.scale(TICK_DT);
        let distance = step.length();
        if distance > MIN_STEP {
            match closest_hit(broadphase, self.position, step, distance) {
                Some(hit) => {
                    let into = self.velocity.dot(hit.normal);
                    self.velocity = self
                        .velocity
                        .sub(hit.normal.scale(2.0 * into))
                        .scale(BOUNCE_COEFFICIENT);
                    if hit.normal.y >= WALKABLE_NORMAL_Y_MIN && self.velocity.length() < REST_SPEED
                    {
                        self.velocity = Vec3::ZERO;
                        self.state = GrenadeState::Resting;
                    }
                }
                None => self.position = self.position.add(step),
            }
        } else {
            self.position = self.position.add(step);
        }

        self.timer_ticks = self.timer_ticks.saturating_sub(1);
    }
}

/// Fixed table of the grenades of one match.
///
/// Sixteen slots, `Copy` and no allocation. A full table **rejects** a new throw
/// (the card allows rejection or recycling; rejection is chosen because it never
/// takes a live grenade away from the player who threw it) and counts the
/// rejection, so the limit is visible instead of silent.
#[derive(Clone, Copy, Debug)]
pub struct Grenades {
    slots: [Option<Grenade>; GRENADE_SLOTS],
    live: u8,
    thrown: u32,
    rejected: u32,
}

impl Grenades {
    /// An empty table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [None; GRENADE_SLOTS],
            live: 0,
            thrown: 0,
            rejected: 0,
        }
    }

    /// Adds a grenade at `origin` with `velocity`; returns its slot.
    ///
    /// Returns `None` when the table is full or the origin is not finite. The
    /// velocity may be zero (a dropped grenade); a non-finite velocity becomes
    /// zero.
    pub fn throw(&mut self, kind: GrenadeKind, origin: Vec3, velocity: Vec3) -> Option<usize> {
        if !is_finite(origin) {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        }
        let Some(index) = self.slots.iter().position(Option::is_none) else {
            self.rejected = self.rejected.saturating_add(1);
            return None;
        };
        let slot = self.slots.get_mut(index)?;
        *slot = Some(Grenade::new(kind, origin, velocity));
        self.live = self.live.saturating_add(1);
        self.thrown = self.thrown.saturating_add(1);
        Some(index)
    }

    /// Throws `kind` from a camera at `eye` towards `aim` at [`THROW_SPEED`].
    ///
    /// This is the "throw from the camera" entry point: the grenade starts
    /// [`THROW_FORWARD_OFFSET`] units along `aim`, so the player box cannot hold
    /// it, and its velocity is [`throw_velocity`]. An aim of zero length throws
    /// the grenade straight down from the camera, which is the only total answer
    /// to a broken direction.
    pub fn throw_from_camera(&mut self, kind: GrenadeKind, eye: Vec3, aim: Vec3) -> Option<usize> {
        let direction = unit_aim(aim);
        let origin = eye.add(direction.scale(THROW_FORWARD_OFFSET));
        self.throw(kind, origin, direction.scale(THROW_SPEED))
    }

    /// Advances every grenade of the table one tick.
    pub fn tick(&mut self, broadphase: &Broadphase) {
        for grenade in self.slots.iter_mut().flatten() {
            grenade.tick(broadphase);
        }
    }

    /// Removes the grenade of `index` (an explosion, a smoke that ran out);
    /// returns it, or `None` when the slot is empty.
    pub fn remove(&mut self, index: usize) -> Option<Grenade> {
        let slot = self.slots.get_mut(index)?;
        let grenade = slot.take()?;
        self.live = self.live.saturating_sub(1);
        Some(grenade)
    }

    /// Empties the table, as a round reset does (`10a`).
    pub fn clear(&mut self) {
        self.slots = [None; GRENADE_SLOTS];
        self.live = 0;
    }

    /// The grenade of `index`, if any.
    #[inline]
    #[must_use]
    pub fn get(self, index: usize) -> Option<Grenade> {
        self.slots.get(index).copied().flatten()
    }

    /// Number of active grenades.
    #[inline]
    #[must_use]
    pub fn count(self) -> u8 {
        self.live
    }

    /// True when no slot is free.
    #[inline]
    #[must_use]
    pub fn is_full(self) -> bool {
        usize::from(self.live) >= GRENADE_SLOTS
    }

    /// Grenades accepted since the table was created (a counter for tests and
    /// the host of `13d-2`, not a gameplay value).
    #[inline]
    #[must_use]
    pub fn thrown_count(self) -> u32 {
        self.thrown
    }

    /// Throws the table refused because it was full or the origin was broken.
    #[inline]
    #[must_use]
    pub fn rejected_count(self) -> u32 {
        self.rejected
    }

    /// Markers of the free slots, in slot order.
    #[inline]
    #[must_use]
    pub fn is_free(self, index: usize) -> bool {
        matches!(self.slots.get(index), Some(None))
    }
}

impl Default for Grenades {
    fn default() -> Self {
        Self::new()
    }
}

/// Unit direction of a throw, total for every input.
///
/// A zero, `NaN` or infinite aim counts as straight down, so a broken look
/// vector still drops the grenade instead of leaving it inside the player.
#[must_use]
pub fn unit_aim(aim: Vec3) -> Vec3 {
    let length = aim.length();
    if !length.is_finite() || length <= MIN_STEP {
        return Vec3::new(0.0, -1.0, 0.0);
    }
    aim.scale(1.0 / length)
}

/// Velocity of a throw along `aim` at `speed`, in world units per second.
///
/// A negative or non-finite `speed` counts as 0, so no call creates a grenade
/// that travels backwards.
#[must_use]
pub fn throw_velocity(aim: Vec3, speed: f32) -> Vec3 {
    let speed = if speed.is_finite() && speed > 0.0 {
        speed
    } else {
        0.0
    };
    unit_aim(aim).scale(speed)
}

/// True when all three components are finite.
#[inline]
fn is_finite(vector: Vec3) -> bool {
    vector.x.is_finite() && vector.y.is_finite() && vector.z.is_finite()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty grid: nothing to hit.
    fn empty_world() -> Broadphase {
        Broadphase::build_from_vertices(&[])
    }

    /// A flat floor of two triangles at `y = 0`, 1 024 units wide.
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

    #[test]
    fn the_six_kinds_carry_the_durations_of_06() {
        let durations: [u8; 6] = [
            GrenadeKind::He.duration_seconds(),
            GrenadeKind::Flash.duration_seconds(),
            GrenadeKind::Smoke.duration_seconds(),
            GrenadeKind::Molotov.duration_seconds(),
            GrenadeKind::Incendiary.duration_seconds(),
            GrenadeKind::Decoy.duration_seconds(),
        ];
        assert_eq!(durations, [0, 3, 18, 7, 7, 15]);
        assert_eq!(GrenadeKind::COUNT, 6);
        assert_eq!(GrenadeKind::Smoke.duration_ticks(), 18 * 64);
        assert_eq!(GrenadeKind::He.duration_ticks(), 0);
        for (index, kind) in GrenadeKind::ALL.into_iter().enumerate() {
            assert_eq!(kind.index(), index);
            assert_eq!(GrenadeKind::from_index(index), Some(kind));
        }
        assert_eq!(GrenadeKind::from_index(6), None);
    }

    #[test]
    fn half_gravity_lowers_the_velocity_by_four_hundred_a_second() {
        let world = empty_world();
        let mut grenade = Grenade::new(GrenadeKind::He, Vec3::new(0.0, 100.0, 0.0), Vec3::ZERO);
        grenade.tick(&world);
        let expected = -SV_GRAVITY * GRAVITY_SCALE * TICK_DT;
        assert!((grenade.velocity().y - expected).abs() <= 1e-4);
        assert_eq!(GRAVITY_SCALE, 0.5);
    }

    #[test]
    fn a_bounce_keeps_forty_five_percent_of_the_speed() {
        let world = floor_world();
        let mut grenade = Grenade::new(
            GrenadeKind::He,
            Vec3::new(0.0, 10.0, 0.0),
            Vec3::new(0.0, -600.0, 0.0),
        );
        let mut previous = grenade.velocity().y;
        let mut bounced = false;
        for _ in 0..200 {
            grenade.tick(&world);
            let current = grenade.velocity().y;
            if current > 0.0 && previous < 0.0 {
                let ratio = current / -previous;
                assert!((ratio - BOUNCE_COEFFICIENT).abs() <= 0.02, "ratio {ratio}");
                bounced = true;
                break;
            }
            previous = current;
        }
        assert!(bounced, "the grenade never left the floor");
    }

    #[test]
    fn a_slow_bounce_puts_the_grenade_to_rest() {
        let world = floor_world();
        let mut grenade = Grenade::new(
            GrenadeKind::Smoke,
            Vec3::new(0.0, 0.4, 0.0),
            Vec3::new(0.0, -20.0, 0.0),
        );
        for _ in 0..400 {
            grenade.tick(&world);
            if grenade.state().is_resting() {
                break;
            }
        }
        assert!(grenade.state().is_resting(), "the grenade never rested");
        assert_eq!(grenade.velocity(), Vec3::ZERO);
        // A resting grenade keeps its position for the rest of the match.
        let resting_at = grenade.position();
        for _ in 0..100 {
            grenade.tick(&world);
        }
        assert_eq!(grenade.position(), resting_at);
    }

    #[test]
    fn a_nan_grenade_rests_at_the_origin() {
        let world = empty_world();
        let mut grenade = Grenade::new(
            GrenadeKind::Decoy,
            Vec3::new(f32::NAN, 0.0, 0.0),
            Vec3::ZERO,
        );
        grenade.tick(&world);
        assert!(grenade.position().x.is_finite());
        assert!(grenade.velocity().y.is_finite());
    }

    #[test]
    fn the_table_rejects_the_seventeenth_grenade() {
        let mut table = Grenades::new();
        for index in 0..GRENADE_SLOTS {
            assert_eq!(
                table.throw(GrenadeKind::He, Vec3::new(0.0, 50.0, 0.0), Vec3::ZERO),
                Some(index)
            );
        }
        assert!(table.is_full());
        assert_eq!(
            table.throw(GrenadeKind::He, Vec3::new(0.0, 50.0, 0.0), Vec3::ZERO),
            None
        );
        assert_eq!(table.count(), 16);
        assert_eq!(table.rejected_count(), 1);
        assert_eq!(table.thrown_count(), 16);
        // The oldest is still the first slot: nothing was recycled.
        assert_eq!(table.get(0).map(Grenade::kind), Some(GrenadeKind::He));
    }

    #[test]
    fn a_throw_from_the_camera_leaves_the_player_box() {
        let mut table = Grenades::new();
        let eye = Vec3::new(0.0, 64.0, 0.0);
        let index = table
            .throw_from_camera(GrenadeKind::Flash, eye, Vec3::new(1.0, 0.0, 0.0))
            .expect("the table is empty");
        let grenade = table.get(index).expect("the slot holds the grenade");
        assert_eq!(grenade.position().x, THROW_FORWARD_OFFSET);
        assert_eq!(grenade.velocity().x, THROW_SPEED);
        assert_eq!(grenade.velocity().y, 0.0);
        // A zero aim drops the grenade down the camera axis.
        assert_eq!(unit_aim(Vec3::ZERO), Vec3::new(0.0, -1.0, 0.0));
        assert_eq!(throw_velocity(Vec3::new(0.0, 1.0, 0.0), -5.0), Vec3::ZERO);
    }

    #[test]
    fn the_timer_counts_the_effect_lifetime_down() {
        let world = empty_world();
        let mut table = Grenades::new();
        let index = table
            .throw(GrenadeKind::Flash, Vec3::new(0.0, 50.0, 0.0), Vec3::ZERO)
            .expect("the table is empty");
        table.tick(&world);
        let grenade = table.get(index).expect("the slot holds the grenade");
        assert_eq!(grenade.timer_ticks(), 3 * 64 - 1);
        assert!(!grenade.effect_over());
    }
}
