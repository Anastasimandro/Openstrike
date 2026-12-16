// Copyright (c) 2026 OpenStrike Project
// bomb.rs is part of OpenStrike.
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

//! C4 bomb (`10c`): plant, defuse, timer, explosion and victory hooks.
//!
//! The values are the ones of `06_REFERENCIA_GAME.md`:
//!
//! - plant for 3 s ([`PLANT_TICKS`] 192 ticks at 64 Hz) inside bomb site A/B;
//! - 40 s timer ([`BOMB_TIMER_TICKS`] 2 560 ticks);
//! - defuse in 10 s without kit ([`DEFUSE_TICKS`] 640) or 5 s with kit
//!   ([`DEFUSE_KIT_TICKS`] 320);
//! - interrupted defuse progress is lost: [`DEFUSE_KEEPS_PROGRESS`] is `false`
//!   (`D-42`, provisional until the user answers `PD-4`).
//!
//! `06` defines no radius or damage for the C4, so [`BOMB_RADIUS`] and
//! [`BOMB_DAMAGE`] are TUNING values recorded in
//! `sistemas/06_RONDAS_ECONOMIA_C4.md` §11. The explosion uses
//! [`crate::game::health::explosion_damage`], the same fall-off and armour rule
//! as the HE grenade of `9b`.
//!
//! The state is plain `Copy` values and counts 64 Hz ticks injected by the
//! caller: it reads no wall clock, allocates nothing and gives the same bits on
//! Windows and Linux. The host validates the plant, the defuse and the
//! explosion: the client never decides them (`sistemas/06` §5). The events of a
//! tick feed [`RoundInput`] through [`BombEvents::apply`] so the round machine
//! of `10a` ends the round with [`RoundResult::BombExploded`] or
//! [`RoundResult::BombDefused`].

// Accessors stay plain functions: whether they are `const` is not part of the
// `10c` contract and the answer differs between nightlies, as in `fixed.rs`.
#![allow(clippy::missing_const_for_fn)]

use crate::game::health::{explosion_damage, Team};
use crate::game::rounds::{RoundInput, RoundReset, RoundStart};
use crate::map::Map;
use crate::math::Vec3;
use crate::types::TICK_RATE;
use crate::weapons::damage::{DamageResult, HitZone};

/// `TIEMPO_BOMBA_S` of `06`: the planted C4 burns for 40 s.
pub const BOMB_TIMER_S: u32 = 40;

/// Time to plant the C4: 3 s (`sistemas/06` §5, `10c` scope).
pub const PLANT_TIME_S: u32 = 3;

/// `DEFUSE_SIN_KIT_S` of `06`: defuse without a kit takes 10 s.
pub const DEFUSE_TIME_S: u32 = 10;

/// `DEFUSE_CON_KIT_S` of `06`: defuse with a kit takes 5 s.
pub const DEFUSE_KIT_TIME_S: u32 = 5;

/// Plant time in 64 Hz ticks (3 s).
pub const PLANT_TICKS: u32 = PLANT_TIME_S * TICK_RATE;

/// C4 timer in 64 Hz ticks (40 s).
pub const BOMB_TIMER_TICKS: u32 = BOMB_TIMER_S * TICK_RATE;

/// Defuse time without kit in 64 Hz ticks (10 s).
pub const DEFUSE_TICKS: u32 = DEFUSE_TIME_S * TICK_RATE;

/// Defuse time with kit in 64 Hz ticks (5 s).
pub const DEFUSE_KIT_TICKS: u32 = DEFUSE_KIT_TIME_S * TICK_RATE;

/// Decision `D-42`: an interrupted defuse loses its progress.
///
/// `06` says "keeps progress if released (CS:GO) — decide in 10c". This task
/// decides "lost" (`D-42`, provisional until the user answers `PD-4`). The
/// constant lets a later decision flip the rule in one place.
pub const DEFUSE_KEEPS_PROGRESS: bool = false;

/// Blast radius of the C4 in units (TUNING: `06` has no C4 row).
pub const BOMB_RADIUS: f32 = 500.0;

/// Maximum damage of the C4 at the centre (TUNING: `06` has no C4 row).
pub const BOMB_DAMAGE: u16 = 500;

/// Bomb site the C4 is planted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BombSite {
    /// `bomb_site_a` of the map.
    A,
    /// `bomb_site_b` of the map.
    B,
}

/// State of the C4 of one round.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BombState {
    /// The Terrorists hold the C4 and can plant it.
    #[default]
    Carried,
    /// The C4 is planted and its 40 s timer runs.
    Planted,
    /// The timer reached zero: the C4 exploded.
    Exploded,
    /// A Counter-Terrorist defused the C4.
    Defused,
}

/// Why a plant is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BombError {
    /// Only a Terrorist can plant the C4.
    NotTerrorist,
    /// A dead player cannot plant.
    Dead,
    /// The player is not inside bomb site A or B.
    OutsideBombSite,
}

impl core::fmt::Display for BombError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::NotTerrorist => "only a Terrorist can plant the C4",
            Self::Dead => "a dead player cannot plant",
            Self::OutsideBombSite => "not inside bomb site A or B",
        })
    }
}

impl std::error::Error for BombError {}

/// The host facts of one 64 Hz tick of the C4.
///
/// The host fills it from the player it validates: the team, whether the
/// player is alive, the position, whether the plant/defuse key is held, whether
/// the player moves, and whether the defusing player carries a kit (`10b`). The
/// client never sends a plant, a defuse or an explosion on its own.
// The fields are independent host facts (team, alive, key, motion, kit); the
// bools keep the input flat and `Copy` in the tick.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BombInput {
    /// Team of the player acting this tick.
    pub team: Team,
    /// True while the player is alive.
    pub alive: bool,
    /// Position of the player, in map units.
    pub pos: Vec3,
    /// True while the plant key is held.
    pub holding_plant: bool,
    /// True while the defuse key is held.
    pub holding_defuse: bool,
    /// True while the player moves: a moving player interrupts the action.
    pub moving: bool,
    /// True when the defusing Counter-Terrorist owns a defuse kit.
    pub has_kit: bool,
}

/// What the C4 did on one 64 Hz tick.
///
/// The host applies it to the [`RoundInput`] of the round machine (`10a`) on
/// the same tick, so the round ends with `BombExploded` or `BombDefused`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BombEvents {
    /// The C4 finished planting this tick.
    pub planted: bool,
    /// The C4 was defused this tick.
    pub defused: bool,
    /// The C4 exploded this tick.
    pub exploded: bool,
}

impl BombEvents {
    /// Copies the bomb events of this tick into a round input.
    #[must_use]
    pub fn apply(self, input: RoundInput) -> RoundInput {
        RoundInput {
            bomb_exploded: input.bomb_exploded || self.exploded,
            bomb_defused: input.bomb_defused || self.defused,
            ..input
        }
    }
}

/// The bomb site that contains `pos`, or `None` outside both sites.
#[inline]
#[must_use]
pub fn bomb_site_at(map: &Map, pos: Vec3) -> Option<BombSite> {
    if map.is_bomb_site_a(pos) {
        Some(BombSite::A)
    } else if map.is_bomb_site_b(pos) {
        Some(BombSite::B)
    } else {
        None
    }
}

/// Checks who may plant and where, without changing any state.
///
/// Only a living Terrorist inside bomb site A or B can plant (`10c` §10).
/// The checks run in this order: team, alive, zone.
pub fn validate_plant(
    team: Team,
    alive: bool,
    map: &Map,
    pos: Vec3,
) -> Result<BombSite, BombError> {
    if team != Team::T {
        return Err(BombError::NotTerrorist);
    }
    if !alive {
        return Err(BombError::Dead);
    }
    bomb_site_at(map, pos).ok_or(BombError::OutsideBombSite)
}

/// The C4 state machine of one round (`10c`).
///
/// At the start of a round the C4 is [`BombState::Carried`] by the Terrorists.
/// [`Bomb::tick`] advances the plant, the timer and the defuse, all measured in
/// 64 Hz ticks; the state holds no heap data and is `Copy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bomb {
    state: BombState,
    ticks_left: u32,
    plant_ticks: u32,
    defuse_ticks: u32,
    defuse_with_kit: bool,
    defusing: bool,
    position: Vec3,
    site: Option<BombSite>,
}

impl Bomb {
    /// A fresh round: the Terrorists carry the C4, nothing is planted.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: BombState::Carried,
            ticks_left: 0,
            plant_ticks: 0,
            defuse_ticks: 0,
            defuse_with_kit: false,
            defusing: false,
            position: Vec3::ZERO,
            site: None,
        }
    }

    /// Current state of the C4.
    #[inline]
    #[must_use]
    pub fn state(&self) -> BombState {
        self.state
    }

    /// True while the C4 is carried and can be planted.
    #[inline]
    #[must_use]
    pub fn is_carried(&self) -> bool {
        self.state == BombState::Carried
    }

    /// True while the C4 is planted and its timer runs.
    #[inline]
    #[must_use]
    pub fn is_planted(&self) -> bool {
        self.state == BombState::Planted
    }

    /// True once the C4 exploded.
    #[inline]
    #[must_use]
    pub fn is_exploded(&self) -> bool {
        self.state == BombState::Exploded
    }

    /// True once the C4 was defused.
    #[inline]
    #[must_use]
    pub fn is_defused(&self) -> bool {
        self.state == BombState::Defused
    }

    /// Ticks left on the planted C4; `0` when it is not planted.
    #[inline]
    #[must_use]
    pub fn ticks_left(&self) -> u32 {
        if self.state == BombState::Planted {
            self.ticks_left
        } else {
            0
        }
    }

    /// True while a Counter-Terrorist is defusing the C4 this tick.
    #[inline]
    #[must_use]
    pub fn is_defusing(&self) -> bool {
        self.defusing && self.state == BombState::Planted
    }

    /// Scripted position of the planted C4; [`Vec3::ZERO`] before the plant.
    #[inline]
    #[must_use]
    pub fn position(&self) -> Vec3 {
        self.position
    }

    /// Site of the planted C4, `None` before the plant.
    #[inline]
    #[must_use]
    pub fn site(&self) -> Option<BombSite> {
        self.site
    }

    /// Ticks of plant progress so far, `0..PLANT_TICKS`.
    #[inline]
    #[must_use]
    pub fn plant_progress_ticks(&self) -> u32 {
        if self.state == BombState::Carried {
            self.plant_ticks
        } else {
            0
        }
    }

    /// Ticks of defuse progress so far.
    #[inline]
    #[must_use]
    pub fn defuse_progress_ticks(&self) -> u32 {
        if self.state == BombState::Planted {
            self.defuse_ticks
        } else {
            0
        }
    }

    /// Ticks a defuse needs with the kit state of the current attempt.
    #[inline]
    #[must_use]
    pub fn defuse_total_ticks(&self) -> u32 {
        if self.defuse_with_kit {
            DEFUSE_KIT_TICKS
        } else {
            DEFUSE_TICKS
        }
    }

    /// Progress of the current action (`0.0..=1.0`) for the HUD.
    ///
    /// While the C4 is carried it is the plant progress; while it is planted it
    /// is the defuse progress. It is `0.0` when there is no action or after the
    /// explosion/defuse.
    #[inline]
    #[must_use]
    pub fn progress_fraction(&self) -> f32 {
        let (done, total) = match self.state {
            BombState::Carried => (self.plant_ticks, PLANT_TICKS),
            BombState::Planted => (self.defuse_ticks, self.defuse_total_ticks()),
            BombState::Exploded | BombState::Defused => return 0.0,
        };
        if total == 0 {
            return 0.0;
        }
        // The ticks are bounded by BOMB_TIMER_TICKS (2 560), so they fit u16
        // and convert to f32 without rounding.
        let Ok(done) = u16::try_from(done.min(total)) else {
            return 1.0;
        };
        let Ok(total) = u16::try_from(total) else {
            return 0.0;
        };
        (f32::from(done) / f32::from(total)).clamp(0.0, 1.0)
    }

    /// Advances the C4 by one 64 Hz tick with the host facts.
    ///
    /// Plant: only a living, still Terrorist holding the plant key inside bomb
    /// site A or B progresses; releasing, moving, dying or leaving the site
    /// resets the progress. Defuse: only a living, still Counter-Terrorist
    /// holding the defuse key progresses, in 10 s or 5 s with a kit; any
    /// interruption loses the progress through [`DEFUSE_KEEPS_PROGRESS`]. The
    /// timer decrements every planted tick and the explosion wins over a defuse
    /// that finishes on the same tick, as `RoundInput::bomb` of `10a` says.
    pub fn tick(&mut self, map: &Map, input: BombInput) -> BombEvents {
        let mut events = BombEvents::default();
        match self.state {
            BombState::Carried => {
                let eligible = input.holding_plant
                    && !input.moving
                    && validate_plant(input.team, input.alive, map, input.pos).is_ok();
                if eligible {
                    self.plant_ticks = self.plant_ticks.saturating_add(1);
                    if self.plant_ticks >= PLANT_TICKS {
                        self.state = BombState::Planted;
                        self.plant_ticks = 0;
                        self.ticks_left = BOMB_TIMER_TICKS;
                        self.position = input.pos;
                        self.site = bomb_site_at(map, input.pos);
                        self.defuse_ticks = 0;
                        self.defusing = false;
                        events.planted = true;
                    }
                } else {
                    self.plant_ticks = 0;
                }
            }
            BombState::Planted => {
                // Explosion first: it wins over a defuse that ends on this tick.
                self.ticks_left = self.ticks_left.saturating_sub(1);
                if self.ticks_left == 0 {
                    self.state = BombState::Exploded;
                    self.defuse_ticks = 0;
                    self.defusing = false;
                    events.exploded = true;
                    return events;
                }
                if input.has_kit {
                    self.defuse_with_kit = true;
                }
                let can_defuse =
                    input.alive && input.team == Team::Ct && input.holding_defuse && !input.moving;
                if can_defuse {
                    self.defusing = true;
                    self.defuse_ticks = self.defuse_ticks.saturating_add(1);
                    if self.defuse_ticks >= self.defuse_total_ticks() {
                        self.state = BombState::Defused;
                        self.ticks_left = 0;
                        self.defuse_ticks = 0;
                        self.defusing = false;
                        events.defused = true;
                    }
                } else {
                    self.defusing = false;
                    if !DEFUSE_KEEPS_PROGRESS {
                        self.defuse_ticks = 0;
                    }
                }
            }
            BombState::Exploded | BombState::Defused => {}
        }
        events
    }

    /// Damage the exploded C4 deals to a target at `target` with `armour`.
    ///
    /// The fall-off and the armour rule are those of
    /// [`explosion_damage`](crate::game::health::explosion_damage): full
    /// [`BOMB_DAMAGE`] at the centre, zero at [`BOMB_RADIUS`]. A C4 that has
    /// not exploded does no damage.
    #[must_use]
    pub fn explosion_damage_to(&self, target: Vec3, armour: u8) -> DamageResult {
        if self.state != BombState::Exploded {
            return DamageResult::none(HitZone::Body);
        }
        let distance = target.sub(self.position).length();
        explosion_damage(distance, BOMB_RADIUS, BOMB_DAMAGE, armour)
    }

    /// Back to the start of a round: the Terrorists carry the C4 again.
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

impl Default for Bomb {
    fn default() -> Self {
        Self::new()
    }
}

impl RoundReset for Bomb {
    fn reset_players(&mut self, _start: RoundStart) {}

    fn clear_bomb(&mut self) {
        self.reset();
    }
}
