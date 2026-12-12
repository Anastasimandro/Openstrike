// Copyright (c) 2026 OpenStrike Project
// reload.rs is part of OpenStrike.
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

//! Reload (`8c`): the per-weapon state machine of drawing, reloading and
//! switching.
//!
//! `sistemas/05_ARMAS_GRANADAS.md` §6 fixes the rules of this module:
//!
//! 1. **States.** A weapon is [`WeaponState::Ready`], [`WeaponState::Drawing`],
//!    [`WeaponState::Reloading`] or [`WeaponState::Switching`]. Only `Ready`
//!    can fire: [`Reload::can_fire`] is the single check the shot path needs.
//! 2. **Ticks, not the wall clock.** Every phase counts simulation ticks at
//!    64 Hz, so the host and a predicting client get the same result
//!    (`04_REFERENCIA_C99.md` §11). [`start`] and [`tick`] are called from the
//!    64 Hz tick; nothing reads a time source.
//! 3. **The reserve is the only source.** A reload moves rounds from the
//!    reserve into the magazine, never past the magazine of the row, and it
//!    never creates ammo. A weapon with a full magazine or an empty reserve
//!    cannot start a reload.
//! 4. **Cancellation.** Only a weapon switch or a death cancels a reload, and
//!    both go through [`Reload::cancel`]: the phase returns to `Ready`, the
//!    rounds stay where they were (the switch or the respawn of `8d`/`8e`
//!    decides what happens next) and no ammo is created.
//!
//! The timings are **TUNING** values: `06_REFERENCIA_GAME.md` has no reload
//! column and leaves them to this task. They are recorded in
//! `sistemas/05_ARMAS_GRANADAS.md` §6 and in the card's Result. No value of
//! `06` changes.
//!
//! Firing, the inventory and the network validation are not here: the shot
//! path (`8b-*`, `13d-2`) reads [`Reload::can_fire`], the inventory and the
//! switch keys belong to `8d`, and `13d-2` validates the reload on the host.

use crate::weapons::table::{weapon_data, WeaponId};

/// Reload time of every weapon in ticks at 64 Hz.
///
/// TUNING: `06` has no reload column. The values are the public reload times
/// of each weapon in seconds, rounded to the nearest tick
/// (`RELOAD_TICKS = round(seconds × 64)`). The knife and the C4 have no
/// magazine and stay at 0; they can never start a reload.
pub const RELOAD_TICKS: [u32; WeaponId::COUNT] = [
    141, // Glock-18  2.2 s
    141, // USP-S     2.2 s
    141, // P2000     2.2 s
    141, // P250      2.2 s
    173, // Five-SeveN 2.7 s
    141, // Tec-9     2.2 s
    141, // Desert Eagle 2.2 s
    166, // MAC-10    2.6 s
    173, // MP5-SD    2.7 s
    198, // MP7       3.1 s
    134, // MP9       2.1 s
    154, // PP-Bizon  2.4 s
    218, // P90       3.4 s
    224, // UMP-45    3.5 s
    160, // AK-47     2.5 s
    198, // M4A4      3.1 s
    198, // M4A1-S    3.1 s
    211, // FAMAS     3.3 s
    192, // Galil AR  3.0 s
    243, // AUG       3.8 s
    179, // SG 553    2.8 s
    237, // AWP       3.7 s
    237, // SSG 08    3.7 s
    301, // G3SG1     4.7 s
    237, // SCAR-20   3.7 s
    192, // Nova      3.0 s
    192, // XM1014    3.0 s
    173, // MAG-7     2.7 s
    237, // Sawed-Off 3.7 s
    365, // M249      5.7 s
    365, // Negev     5.7 s
    0,   // Knife     no magazine
    0,   // C4        not a weapon
];

// The table is indexed by the variant discriminant of `WeaponId`, so its
// length must follow the enum (`8a`). A missing row fails to compile instead
// of shifting every reload time by one.
const _: () = assert!(RELOAD_TICKS.len() == WeaponId::COUNT);

/// Ticks of drawing a weapon before it can fire (12 ticks = 0.19 s). TUNING.
pub const DRAW_TICKS: u32 = 12;

/// Ticks of a weapon switch before the draw starts (26 ticks = 0.41 s).
/// TUNING.
pub const SWITCH_TICKS: u32 = 26;

/// Reload time of `weapon` in ticks; 0 for a weapon with no magazine.
///
/// The index is the variant discriminant of [`WeaponId`] and is always inside
/// [`RELOAD_TICKS`]; the bounds check keeps the call total and panic-free
/// anyway (`04_REFERENCIA_C99.md` §5).
#[inline]
#[must_use]
pub const fn reload_ticks(weapon: WeaponId) -> u32 {
    let index = weapon.index();
    if index < RELOAD_TICKS.len() {
        RELOAD_TICKS[index]
    } else {
        0
    }
}

/// Phase of one player's weapon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeaponState {
    /// The weapon can fire and can start a reload.
    #[default]
    Ready,
    /// The weapon was just equipped and still cannot fire.
    Drawing,
    /// The reload timer is running; the transfer happens at its end.
    Reloading,
    /// The player is changing weapon; nothing can fire.
    Switching,
}

impl WeaponState {
    /// Number of phases.
    pub const COUNT: usize = 4;

    /// Every phase, in enum order.
    pub const ALL: [Self; Self::COUNT] =
        [Self::Ready, Self::Drawing, Self::Reloading, Self::Switching];

    /// Short name of the phase, as the network and the logs print it.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Drawing => "drawing",
            Self::Reloading => "reloading",
            Self::Switching => "switching",
        }
    }

    /// True only in [`Self::Ready`], the phase that may fire.
    #[inline]
    #[must_use]
    pub const fn can_fire(self) -> bool {
        matches!(self, Self::Ready)
    }

    /// True for every phase that blocks the trigger.
    #[inline]
    #[must_use]
    pub const fn is_busy(self) -> bool {
        !self.can_fire()
    }
}

/// Reload state of one player: the weapon, its ammo and the phase timer.
///
/// The state is a few integers, so it is `Copy` and fits a fixed player array
/// of the network (`13b-*`). Call [`Reload::tick`] once per simulation tick,
/// [`Reload::start`] on the reload key and [`Reload::cancel`] on a death. The
/// weapon change of `8d` uses [`Reload::switch_to`], which cancels a reload and
/// blocks the trigger for the switch and the draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reload {
    weapon: WeaponId,
    pending: WeaponId,
    magazine: u8,
    reserve: u8,
    state: WeaponState,
    ticks_left: u32,
}

impl Reload {
    /// State of `weapon` with the full magazine and reserve of its row.
    #[must_use]
    pub fn new(weapon: WeaponId) -> Self {
        let data = weapon_data(weapon);
        Self {
            weapon,
            pending: weapon,
            magazine: data.magazine,
            reserve: data.reserve,
            state: WeaponState::Ready,
            ticks_left: 0,
        }
    }

    /// Weapon in hand.
    #[inline]
    #[must_use]
    pub const fn weapon(&self) -> WeaponId {
        self.weapon
    }

    /// Current phase.
    #[inline]
    #[must_use]
    pub const fn state(&self) -> WeaponState {
        self.state
    }

    /// Rounds in the magazine.
    #[inline]
    #[must_use]
    pub const fn magazine(&self) -> u8 {
        self.magazine
    }

    /// Rounds in the reserve.
    #[inline]
    #[must_use]
    pub const fn reserve(&self) -> u8 {
        self.reserve
    }

    /// Ticks left in the current phase; 0 while [`WeaponState::Ready`].
    #[inline]
    #[must_use]
    pub const fn ticks_left(&self) -> u32 {
        self.ticks_left
    }

    /// Magazine of the weapon, the ceiling of a reload.
    #[must_use]
    pub fn magazine_capacity(&self) -> u8 {
        weapon_data(self.weapon).magazine
    }

    /// True only while the weapon may fire; the shot path must ask this.
    #[inline]
    #[must_use]
    pub const fn can_fire(&self) -> bool {
        self.state.can_fire()
    }

    /// Starts a reload; returns true when one began.
    ///
    /// A reload needs [`WeaponState::Ready`], a magazine below its capacity
    /// and at least one round in the reserve. Otherwise nothing changes and
    /// the call returns false, so the host can reject an impossible reload
    /// without a second rule (`13d-2`).
    #[must_use]
    pub fn start(&mut self) -> bool {
        if self.state != WeaponState::Ready {
            return false;
        }
        let capacity = self.magazine_capacity();
        if self.magazine >= capacity || self.reserve == 0 || capacity == 0 {
            return false;
        }
        self.state = WeaponState::Reloading;
        self.ticks_left = reload_ticks(self.weapon);
        true
    }

    /// Advances the current phase by one simulation tick.
    ///
    /// The reload fills the magazine at the end of its timer; the switch
    /// equips the pending weapon and starts its draw; the draw returns the
    /// weapon to `Ready`. `Ready` has nothing to advance.
    pub fn tick(&mut self) {
        if self.state == WeaponState::Ready {
            return;
        }
        if self.ticks_left > 0 {
            self.ticks_left -= 1;
        }
        if self.ticks_left > 0 {
            return;
        }
        match self.state {
            WeaponState::Reloading => {
                self.finish_reload();
                self.state = WeaponState::Ready;
            }
            WeaponState::Switching => {
                self.equip(self.pending);
                self.state = WeaponState::Drawing;
                self.ticks_left = DRAW_TICKS;
            }
            WeaponState::Drawing => {
                self.state = WeaponState::Ready;
            }
            WeaponState::Ready => {}
        }
    }

    /// Removes one round for one shot; false (and no change) while the weapon
    /// is busy or the magazine is empty.
    ///
    /// This is the ammo side of the shot path: `8b-*` fires only when this
    /// returns true, so the state itself is what forbids a shot during
    /// [`WeaponState::Drawing`], [`WeaponState::Reloading`] and
    /// [`WeaponState::Switching`].
    #[must_use]
    pub const fn consume_round(&mut self) -> bool {
        if !self.can_fire() || self.magazine == 0 {
            return false;
        }
        self.magazine -= 1;
        true
    }

    /// Cancels the current phase after a weapon switch or a death.
    ///
    /// Returns true when a phase was cancelled. The ammo is not touched: a
    /// reload that had not finished transfers nothing, and the respawn of
    /// `8e` decides the ammo of the next life.
    #[must_use]
    pub fn cancel(&mut self) -> bool {
        if self.state == WeaponState::Ready {
            return false;
        }
        self.state = WeaponState::Ready;
        self.ticks_left = 0;
        self.pending = self.weapon;
        true
    }

    /// Changes weapon the way `8d` will drive it: cancels any reload, then
    /// spends [`SWITCH_TICKS`] switching and [`DRAW_TICKS`] drawing.
    ///
    /// Only a weapon other than the one in hand starts a switch; the slots,
    /// the keys and the ownership of a weapon stay with `8d`.
    #[must_use]
    pub fn switch_to(&mut self, weapon: WeaponId) -> bool {
        if weapon == self.weapon && self.state == WeaponState::Ready {
            return false;
        }
        if weapon == self.pending && self.state == WeaponState::Switching {
            return false;
        }
        self.pending = weapon;
        self.state = WeaponState::Switching;
        self.ticks_left = SWITCH_TICKS;
        true
    }

    /// Moves rounds from the reserve into the magazine, never past the row.
    fn finish_reload(&mut self) {
        let capacity = self.magazine_capacity();
        let missing = capacity.saturating_sub(self.magazine);
        let taken = missing.min(self.reserve);
        self.magazine = self.magazine.saturating_add(taken);
        self.reserve -= taken;
    }

    /// Puts `weapon` in hand with the full magazine and reserve of its row.
    fn equip(&mut self, weapon: WeaponId) {
        let data = weapon_data(weapon);
        self.weapon = weapon;
        self.pending = weapon;
        self.magazine = data.magazine;
        self.reserve = data.reserve;
    }
}

/// Starts a reload of `state`; the module form of [`Reload::start`].
#[inline]
#[must_use]
pub fn start(state: &mut Reload) -> bool {
    state.start()
}

/// Advances `state` by one simulation tick; the module form of
/// [`Reload::tick`].
#[inline]
pub fn tick(state: &mut Reload) {
    state.tick();
}

/// Cancels the current phase of `state`; the module form of [`Reload::cancel`].
#[inline]
#[must_use]
pub fn cancel(state: &mut Reload) -> bool {
    state.cancel()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_weapon_has_a_reload_time_that_fits_the_order() {
        assert_eq!(RELOAD_TICKS.len(), WeaponId::COUNT);
        assert_eq!(reload_ticks(WeaponId::Ak47), 160);
        assert_eq!(reload_ticks(WeaponId::Awp), 237);
        assert_eq!(reload_ticks(WeaponId::Knife), 0);
        assert_eq!(reload_ticks(WeaponId::C4), 0);
        // A weapon with a magazine always needs time to reload it.
        for weapon in WeaponId::ALL {
            let ticks = reload_ticks(weapon);
            if weapon_data(weapon).magazine > 0 {
                assert!(ticks > 0, "{weapon:?} must need time to reload");
            } else {
                assert_eq!(ticks, 0, "{weapon:?} has no magazine");
            }
        }
    }

    #[test]
    fn the_phases_have_their_names_and_only_ready_fires() {
        assert_eq!(WeaponState::COUNT, 4);
        assert_eq!(
            WeaponState::ALL.map(WeaponState::label),
            ["ready", "drawing", "reloading", "switching"]
        );
        assert!(WeaponState::Ready.can_fire());
        assert!(!WeaponState::Ready.is_busy());
        for phase in [
            WeaponState::Drawing,
            WeaponState::Reloading,
            WeaponState::Switching,
        ] {
            assert!(!phase.can_fire(), "{phase:?} must block the trigger");
            assert!(phase.is_busy());
        }
        assert_eq!(WeaponState::default(), WeaponState::Ready);
    }

    #[test]
    fn a_full_magazine_or_an_empty_reserve_refuses_the_reload() {
        let mut full = Reload::new(WeaponId::Ak47);
        assert!(!full.start());
        assert_eq!(full.state(), WeaponState::Ready);

        let mut empty = Reload::new(WeaponId::Ak47);
        empty.magazine = 0;
        empty.reserve = 0;
        assert!(!empty.start());
        assert_eq!(empty.state(), WeaponState::Ready);

        // The knife and the C4 have neither a magazine nor a reserve.
        for weapon in [WeaponId::Knife, WeaponId::C4] {
            let mut state = Reload::new(weapon);
            assert!(!state.start(), "{weapon:?} cannot reload");
        }
    }

    #[test]
    fn the_reload_fills_the_magazine_from_the_reserve_and_stops() {
        let mut state = Reload::new(WeaponId::Ak47);
        state.magazine = 4;
        state.reserve = 10;
        assert!(state.start());
        assert_eq!(state.state(), WeaponState::Reloading);
        assert_eq!(state.ticks_left(), RELOAD_TICKS[WeaponId::Ak47.index()]);
        // Nothing moves while the timer runs.
        for _ in 0..159 {
            state.tick();
        }
        assert_eq!(state.magazine(), 4);
        assert_eq!(state.reserve(), 10);
        state.tick();
        assert_eq!(state.state(), WeaponState::Ready);
        assert_eq!(state.magazine(), 14);
        assert_eq!(state.reserve(), 0);
    }

    #[test]
    fn a_switch_spends_the_switch_and_the_draw() {
        let mut state = Reload::new(WeaponId::Glock);
        assert!(state.switch_to(WeaponId::Ak47));
        assert_eq!(state.state(), WeaponState::Switching);
        assert!(!state.can_fire());
        for _ in 0..SWITCH_TICKS {
            state.tick();
        }
        assert_eq!(state.weapon(), WeaponId::Ak47);
        assert_eq!(state.state(), WeaponState::Drawing);
        assert_eq!(state.magazine(), weapon_data(WeaponId::Ak47).magazine);
        assert_eq!(state.ticks_left(), DRAW_TICKS);
        for _ in 0..DRAW_TICKS {
            state.tick();
        }
        assert_eq!(state.state(), WeaponState::Ready);
        assert!(state.can_fire());
        // A switch to the weapon in hand changes nothing.
        assert!(!state.switch_to(WeaponId::Ak47));
        assert_eq!(state.state(), WeaponState::Ready);
    }
}
