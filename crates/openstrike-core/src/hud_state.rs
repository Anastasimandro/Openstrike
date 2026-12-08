// Copyright (c) 2026 OpenStrike Project
// hud_state.rs is part of OpenStrike.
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

//! HUD data model (`7b`): the confirmed state one interface frame draws.
//!
//! The interface must not read the physics or the systems that will own health,
//! weapons, economy and rounds (`sistemas/07_HUD_MENUS_AJUSTES.md` §3): it
//! receives one [`HudState`] per frame and only reads it. `main.rs` fills the
//! state from the player it already owns and, until `8a`/`8e`/`10a`/`10b`/`10c`
//! exist, from the documented placeholder of [`HudState::stub`].
//!
//! Everything here is pure — no GL, no SDL, no heap and no trigonometry — so the
//! crosshair and the damage flash are unit-tested without a window and give the
//! same bits on Windows and Linux (`04_REFERENCIA_C99.md` §6). The numbers are
//! formatted into a [`FixedStr`] on the stack: `format!` never runs in the loop
//! (`AGENTS.md` §4, `04_REFERENCIA_C99.md` §7).

// Whether an accessor is `const` is not part of the `7b` contract and the
// answer differs between nightlies, as in `fixed.rs`.
#![allow(clippy::missing_const_for_fn)]

use crate::fixed::FixedStr;

/// Longest weapon name the HUD draws, in bytes (the widest name of `06` is
/// `"Desert Eagle"`, 12 characters).
pub const HUD_WEAPON_MAX: usize = 24;

/// Longest integer the HUD formats; `-2147483648` is eleven characters.
pub const HUD_NUMBER_MAX: usize = 12;

/// Ticks the damage flash lasts: sixteen ticks are 0.25 s at the 64 Hz tick.
pub const HUD_FLASH_TICKS: u8 = 16;

/// Opacity of the damage flash on the tick it is triggered.
pub const HUD_FLASH_ALPHA: f32 = 0.42;

/// Gap of the crosshair, in pixels, while the player stands still.
pub const CROSSHAIR_CLOSED: f32 = 4.0;

/// Extra gap of the crosshair at [`CROSSHAIR_SPEED_REFERENCE`].
pub const CROSSHAIR_MOVE: f32 = 10.0;

/// Extra gap of the crosshair for one shot.
pub const CROSSHAIR_SHOT: f32 = 6.0;

/// Largest gap of the crosshair, in pixels.
pub const CROSSHAIR_MAX: f32 = 26.0;

/// Pixels per tick the crosshair opens with.
pub const CROSSHAIR_OPEN_RATE: f32 = 3.0;

/// Pixels per tick the crosshair closes with.
pub const CROSSHAIR_CLOSE_RATE: f32 = 2.0;

/// Horizontal speed at which the crosshair reaches its moving gap.
///
/// `SPEED_RUN` of `06_REFERENCIA_GAME.md` (250 u/s) is used as a presentation
/// scale only: the HUD does not own the movement rules and this value does not
/// change the physics.
pub const CROSSHAIR_SPEED_REFERENCE: f32 = 250.0;

/// Round phase the HUD shows, mirroring the four phases of `06`
/// (`FASE_FREEZE → FASE_COMPRA → FASE_ACTIVA → FASE_POST`).
///
/// The round system is `10a`; until it exists the state carries
/// [`HudPhase::None`] and the HUD draws no phase label. No phase value is
/// invented here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudPhase {
    /// No round system yet (`10a`): the HUD draws no label.
    #[default]
    None,
    /// `FASE_FREEZE`: the round has not started yet.
    Freeze,
    /// `FASE_COMPRA`: the buy window at the start of the round.
    Buy,
    /// `FASE_ACTIVA`: the round is live.
    Live,
    /// `FASE_POST`: the round ended and the next one is being prepared.
    Post,
}

impl HudPhase {
    /// Text the HUD draws for this phase; empty for [`HudPhase::None`].
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Freeze => "FREEZE",
            Self::Buy => "BUY",
            Self::Live => "LIVE",
            Self::Post => "POST",
        }
    }
}

/// Dynamic crosshair gap (`7b`): opens while the player moves or shoots and
/// closes again once the player stands still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crosshair {
    /// Current gap in pixels, always inside `CROSSHAIR_CLOSED..=CROSSHAIR_MAX`.
    gap: f32,
}

impl Crosshair {
    /// A closed crosshair: the state of a player standing still.
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            gap: CROSSHAIR_CLOSED,
        }
    }

    /// Current gap in pixels: the distance from the centre to each arm.
    #[inline]
    #[must_use]
    pub fn gap(self) -> f32 {
        self.gap
    }

    /// Advances the gap by one 64 Hz tick.
    ///
    /// `speed` is the horizontal speed of the player in units per second and
    /// `shooting` is true on the tick the weapon fired. A negative or
    /// non-finite speed counts as still, so a broken state can never make the
    /// crosshair jump; the gap opens at [`CROSSHAIR_OPEN_RATE`] and closes at
    /// [`CROSSHAIR_CLOSE_RATE`], which is what makes it return after a shot.
    // No `mul_add` here: FMA rounds differently from the plain product the rest
    // of the game uses, and `04_REFERENCIA_C99.md` §6 rules it out.
    #[allow(clippy::suboptimal_flops)]
    #[inline]
    pub fn update(&mut self, speed: f32, shooting: bool) {
        let ratio = if speed.is_finite() {
            (speed / CROSSHAIR_SPEED_REFERENCE).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut target = CROSSHAIR_CLOSED + CROSSHAIR_MOVE * ratio;
        if shooting {
            target += CROSSHAIR_SHOT;
        }
        let target = target.min(CROSSHAIR_MAX);
        self.gap = if target > self.gap {
            (self.gap + CROSSHAIR_OPEN_RATE).min(target)
        } else {
            (self.gap - CROSSHAIR_CLOSE_RATE).max(target)
        };
    }
}

impl Default for Crosshair {
    fn default() -> Self {
        Self::new()
    }
}

/// Red damage flash (`7b`): a timer the health system triggers and the HUD
/// fades out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DamageFlash {
    /// Ticks left of the flash; `0` means no flash.
    ticks_left: u8,
}

impl DamageFlash {
    /// No flash: the state of a player that has not been hit.
    #[must_use]
    pub const fn new() -> Self {
        Self { ticks_left: 0 }
    }

    /// Starts — or restarts — the flash for a hit of `damage` health points.
    ///
    /// A hit of zero or less changes nothing, so an unrelated call cannot make
    /// the screen blink.
    #[inline]
    pub fn trigger(&mut self, damage: i32) {
        if damage > 0 {
            self.ticks_left = HUD_FLASH_TICKS;
        }
    }

    /// Advances the timer by one 64 Hz tick.
    #[inline]
    pub fn tick(&mut self) {
        self.ticks_left = self.ticks_left.saturating_sub(1);
    }

    /// Whether the flash is being drawn.
    #[inline]
    #[must_use]
    pub const fn is_active(self) -> bool {
        self.ticks_left > 0
    }

    /// Ticks left of the flash.
    #[inline]
    #[must_use]
    pub const fn ticks_left(self) -> u8 {
        self.ticks_left
    }

    /// Opacity of the flash this tick, `0.0` once it is over.
    ///
    /// The fade is linear over [`HUD_FLASH_TICKS`], so the flash is brightest on
    /// the hit and disappears exactly when the timer reaches zero.
    #[inline]
    #[must_use]
    pub fn alpha(self) -> f32 {
        if self.ticks_left == 0 {
            return 0.0;
        }
        HUD_FLASH_ALPHA * (f32::from(self.ticks_left) / f32::from(HUD_FLASH_TICKS))
    }
}

/// The confirmed state of one HUD frame.
///
/// The field types are the ones `06_REFERENCIA_GAME.md` already fixes: `hp` is
/// the `u8` of the player snapshot, `money` the `u16` of the economy (clamped
/// to `DINERO_MAXIMO` by `10b`, never by the HUD) and `ammo_mag`/`ammo_reserve`
/// the `u8` of `DatosArma`. The HUD reads the state and never writes it back:
/// it holds no weapon, health or round logic of its own (`7b` §12).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudState {
    /// Current health points.
    pub hp: u8,
    /// Health the bar is full at; `0` leaves the health bar empty.
    pub hp_max: u8,
    /// Current armour points.
    pub armour: u8,
    /// Armour the bar is full at; `0` hides the armour bar.
    pub armour_max: u8,
    /// Money in dollars (`DINERO_MAXIMO` 16000 is the cap of `10b`).
    pub money: u16,
    /// Rounds in the magazine.
    pub ammo_mag: u8,
    /// Rounds in reserve.
    pub ammo_reserve: u8,
    /// Name of the active weapon, as the weapon table of `8a` reports it.
    pub weapon: FixedStr<HUD_WEAPON_MAX>,
    /// True while the crouch key keeps the player low (`M-6`).
    pub crouched: bool,
    /// Round phase (`10a`); [`HudPhase::None`] until it exists.
    pub phase: HudPhase,
    /// True while the C4 is planted (`10c`).
    pub bomb_active: bool,
    /// Dynamic crosshair gap.
    pub crosshair: Crosshair,
    /// Damage flash timer.
    pub flash: DamageFlash,
}

impl Default for HudState {
    fn default() -> Self {
        Self {
            hp: 0,
            hp_max: 0,
            armour: 0,
            armour_max: 0,
            money: 0,
            ammo_mag: 0,
            ammo_reserve: 0,
            weapon: FixedStr::new(),
            crouched: false,
            phase: HudPhase::None,
            bomb_active: false,
            crosshair: Crosshair::new(),
            flash: DamageFlash::new(),
        }
    }
}

impl HudState {
    /// An empty state: no health bar, no money, no weapon, no flash.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The documented placeholder of `7b`.
    ///
    /// `8e` (health), `8a`/`8c` (weapons), `10b` (economy), `10a` (rounds) and
    /// `10c` (bomb) do not exist yet, so no system can report real values. The
    /// numbers below are **not** new gameplay rules: the ones `06` defines are
    /// read from it — `DINERO_INICIAL` 800 and the VERIFIED `AK-47` row
    /// (magazine 30, reserve 90) — and the two full-bar scales (100 health,
    /// 100 armour) are presentation placeholders that `8e` replaces with the
    /// real health rule. Nothing else is invented: the placeholder never
    /// flashes, is [`HudPhase::None`] and has no bomb planted.
    #[must_use]
    pub fn stub() -> Self {
        Self {
            hp: 100,
            hp_max: 100,
            armour: 50,
            armour_max: 100,
            money: 800,
            ammo_mag: 30,
            ammo_reserve: 90,
            weapon: FixedStr::from_text("AK-47"),
            crouched: false,
            phase: HudPhase::None,
            bomb_active: false,
            crosshair: Crosshair::new(),
            flash: DamageFlash::new(),
        }
    }

    /// Advances the two timers of the HUD by one 64 Hz tick.
    ///
    /// Only the crosshair and the flash move: `hp`, `money`, the ammo and the
    /// phase belong to their systems and the HUD must not touch them.
    #[inline]
    pub fn tick(&mut self, speed: f32, shooting: bool) {
        self.crosshair.update(speed, shooting);
        self.flash.tick();
    }

    /// Starts the damage flash for a hit of `damage` health points (`8e`).
    #[inline]
    pub fn hurt(&mut self, damage: i32) {
        self.flash.trigger(damage);
    }

    /// Fraction of the health bar, `0.0..=1.0`; `0.0` when `hp_max` is zero.
    #[inline]
    #[must_use]
    pub fn health_fraction(&self) -> f32 {
        fraction(self.hp, self.hp_max)
    }

    /// Fraction of the armour bar, `0.0..=1.0`; `0.0` when `armour_max` is zero.
    #[inline]
    #[must_use]
    pub fn armour_fraction(&self) -> f32 {
        fraction(self.armour, self.armour_max)
    }
}

/// `value / max` clamped to `0.0..=1.0`; `0.0` when `max` is zero.
#[inline]
fn fraction(value: u8, max: u8) -> f32 {
    if max == 0 {
        return 0.0;
    }
    (f32::from(value) / f32::from(max)).clamp(0.0, 1.0)
}

/// Writes `value` in decimal into `out` and returns the text.
///
/// This is the stack-buffer formatter of `04_REFERENCIA_C99.md` §7: the HUD
/// numbers are written into a [`FixedStr`] every frame, so `format!` and
/// `to_string` never run in the loop. The magnitude is taken with
/// [`i32::unsigned_abs`], which also covers `i32::MIN` (its negation would
/// overflow), and `HUD_NUMBER_MAX` is wide enough for every `i32`, so the
/// container never truncates.
#[must_use]
pub fn format_i32(value: i32, out: &mut FixedStr<HUD_NUMBER_MAX>) -> &str {
    out.clear();
    if value < 0 {
        let _ = out.push_char('-');
    }
    let mut magnitude = value.unsigned_abs();
    // Ten decimal digits are the widest an `i32` magnitude can be.
    let mut digits = [0_u8; 10];
    let mut count = 0;
    loop {
        digits[count] = u8::try_from(magnitude % 10).unwrap_or(0);
        magnitude /= 10;
        count += 1;
        if magnitude == 0 {
            break;
        }
    }
    while let Some(next) = count.checked_sub(1) {
        count = next;
        let _ = out.push_char(char::from(b'0' + digits[next]));
    }
    out.as_str()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)] // the crosshair and flash maths is exact here

    use super::*;

    #[test]
    fn the_crosshair_opens_while_moving_and_closes_again() {
        let mut crosshair = Crosshair::new();
        assert_eq!(crosshair.gap(), CROSSHAIR_CLOSED);
        // One tick at the reference speed already opens it.
        crosshair.update(CROSSHAIR_SPEED_REFERENCE, false);
        assert!(
            crosshair.gap() > CROSSHAIR_CLOSED,
            "walking must open the crosshair"
        );
        // Four more ticks reach the full moving gap and stay there.
        for _ in 0..8 {
            crosshair.update(CROSSHAIR_SPEED_REFERENCE, false);
        }
        assert_eq!(crosshair.gap(), CROSSHAIR_CLOSED + CROSSHAIR_MOVE);
        // Standing still closes it back to the resting gap.
        for _ in 0..16 {
            crosshair.update(0.0, false);
        }
        assert_eq!(
            crosshair.gap(),
            CROSSHAIR_CLOSED,
            "the crosshair must return when the player stops"
        );
    }

    #[test]
    fn a_shot_opens_the_crosshair_for_one_tick() {
        let mut crosshair = Crosshair::new();
        crosshair.update(0.0, true);
        assert_eq!(crosshair.gap(), CROSSHAIR_CLOSED + CROSSHAIR_OPEN_RATE);
        // The shot is an impulse: the gap closes again without another shot,
        // and a closing tick never goes below the resting gap.
        crosshair.update(0.0, false);
        assert_eq!(
            crosshair.gap(),
            CROSSHAIR_CLOSED + CROSSHAIR_OPEN_RATE - CROSSHAIR_CLOSE_RATE
        );
        crosshair.update(0.0, false);
        assert_eq!(crosshair.gap(), CROSSHAIR_CLOSED);
        crosshair.update(0.0, false);
        assert_eq!(crosshair.gap(), CROSSHAIR_CLOSED);
    }

    #[test]
    fn the_crosshair_never_leaves_its_range() {
        let mut crosshair = Crosshair::new();
        // A held trigger and a superhuman speed saturate at the widest gap the
        // three open targets add up to, and never reach the defensive ceiling.
        for _ in 0..64 {
            crosshair.update(10_000.0, true);
        }
        assert_eq!(
            crosshair.gap(),
            CROSSHAIR_CLOSED + CROSSHAIR_MOVE + CROSSHAIR_SHOT
        );
        assert!(crosshair.gap() <= CROSSHAIR_MAX);
        // A negative or NaN speed is treated as standing still.
        let mut still = Crosshair::new();
        still.update(-300.0, false);
        assert_eq!(still.gap(), CROSSHAIR_CLOSED);
        still.update(f32::NAN, false);
        assert_eq!(still.gap(), CROSSHAIR_CLOSED);
        still.update(f32::INFINITY, false);
        assert_eq!(still.gap(), CROSSHAIR_CLOSED);
    }

    #[test]
    fn the_damage_flash_appears_and_disappears() {
        let mut flash = DamageFlash::new();
        assert!(!flash.is_active());
        assert_eq!(flash.alpha(), 0.0);
        flash.trigger(25);
        assert!(flash.is_active());
        assert_eq!(flash.ticks_left(), HUD_FLASH_TICKS);
        assert_eq!(flash.alpha(), HUD_FLASH_ALPHA);
        // Halfway through, the fade is half of the initial opacity.
        for _ in 0..u32::from(HUD_FLASH_TICKS) / 2 {
            flash.tick();
        }
        assert!(
            (flash.alpha() - HUD_FLASH_ALPHA / 2.0).abs() < 1e-6,
            "the fade is linear: {}",
            flash.alpha()
        );
        for _ in 0..u32::from(HUD_FLASH_TICKS) {
            flash.tick();
        }
        assert!(!flash.is_active());
        assert_eq!(flash.alpha(), 0.0, "the flash must disappear completely");
    }

    #[test]
    fn a_hit_of_zero_points_does_not_flash() {
        let mut flash = DamageFlash::new();
        flash.trigger(0);
        assert!(!flash.is_active());
        flash.trigger(-40);
        assert!(!flash.is_active());
        // A second hit restarts the timer.
        flash.trigger(10);
        for _ in 0..4 {
            flash.tick();
        }
        flash.trigger(10);
        assert_eq!(flash.ticks_left(), HUD_FLASH_TICKS);
    }

    #[test]
    fn the_bar_fractions_follow_the_state() {
        let mut state = HudState::stub();
        assert_eq!(state.health_fraction(), 1.0);
        state.hp = 50;
        assert_eq!(state.health_fraction(), 0.5);
        state.hp = 0;
        assert_eq!(state.health_fraction(), 0.0);
        // A value above the maximum cannot overflow the bar.
        state.hp = 200;
        assert_eq!(state.health_fraction(), 1.0);
        // A zero maximum is an empty bar, never a division by zero.
        state.hp_max = 0;
        assert_eq!(state.health_fraction(), 0.0);
        state.armour_max = 0;
        assert_eq!(state.armour_fraction(), 0.0);
        state.armour = 25;
        state.armour_max = 50;
        assert_eq!(state.armour_fraction(), 0.5);
    }

    #[test]
    fn the_hud_tick_only_moves_the_timers() {
        let mut state = HudState::stub();
        state.hurt(30);
        let before = state;
        state.tick(200.0, true);
        assert_eq!(state.hp, before.hp, "the HUD must not change health");
        assert_eq!(state.money, before.money, "the HUD must not change money");
        assert_eq!(state.ammo_mag, before.ammo_mag);
        assert_eq!(state.weapon, before.weapon);
        assert_eq!(state.phase, before.phase);
        assert!(state.crosshair.gap() > before.crosshair.gap());
        assert_eq!(state.flash.ticks_left(), before.flash.ticks_left() - 1);
    }

    #[test]
    fn the_stub_uses_the_values_of_the_reference() {
        let state = HudState::stub();
        // 800 = DINERO_INICIAL and 30/90 = the magazine and reserve of the
        // VERIFIED AK-47 row of `06_REFERENCIA_GAME.md`.
        assert_eq!(state.money, 800);
        assert_eq!(state.ammo_mag, 30);
        assert_eq!(state.ammo_reserve, 90);
        assert_eq!(state.weapon.as_str(), "AK-47");
        // Nothing that belongs to a later system is faked.
        assert_eq!(state.phase, HudPhase::None);
        assert!(!state.bomb_active);
        assert!(!state.flash.is_active());
        assert!(!state.crouched);
        // The empty state shows nothing at all.
        let empty = HudState::new();
        assert_eq!(empty.health_fraction(), 0.0);
        assert_eq!(empty.weapon.as_str(), "");
    }

    #[test]
    fn the_phase_labels_are_the_four_phases_of_the_reference() {
        assert_eq!(HudPhase::None.label(), "");
        assert_eq!(HudPhase::Freeze.label(), "FREEZE");
        assert_eq!(HudPhase::Buy.label(), "BUY");
        assert_eq!(HudPhase::Live.label(), "LIVE");
        assert_eq!(HudPhase::Post.label(), "POST");
        assert_eq!(HudPhase::default(), HudPhase::None);
    }

    #[test]
    fn numbers_are_formatted_on_the_stack() {
        let mut buffer = FixedStr::<HUD_NUMBER_MAX>::new();
        assert_eq!(format_i32(0, &mut buffer), "0");
        assert_eq!(format_i32(7, &mut buffer), "7");
        assert_eq!(format_i32(800, &mut buffer), "800");
        assert_eq!(format_i32(16_000, &mut buffer), "16000");
        assert_eq!(format_i32(-5, &mut buffer), "-5");
        assert_eq!(format_i32(i32::MAX, &mut buffer), "2147483647");
        assert_eq!(format_i32(i32::MIN, &mut buffer), "-2147483648");
        // The formatter reuses the buffer: the previous text is replaced.
        assert_eq!(format_i32(1, &mut buffer), "1");
        assert_eq!(buffer.len(), 1);
    }
}
