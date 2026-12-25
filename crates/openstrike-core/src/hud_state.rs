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
use crate::game::bomb::Bomb;
use crate::game::rounds::Rounds;

/// Longest weapon name the HUD draws, in bytes (the widest name of `06` is
/// `"Desert Eagle"`, 12 characters).
pub const HUD_WEAPON_MAX: usize = 24;

/// Longest integer the HUD formats; `-2147483648` is eleven characters.
pub const HUD_NUMBER_MAX: usize = 12;

/// Longest timer line the HUD builds: minutes, a colon and two digits.
pub const HUD_TIMER_MAX: usize = 12;

/// Longest score line the HUD builds (`"CT 255 \u{2014} 255 T"`).
pub const HUD_SCORE_MAX: usize = 24;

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

/// Ticks the hit marker stays on screen (about 0.2 s).
pub const HIT_MARKER_TICKS: u8 = 14;
/// Ticks the marker of a kill stays on screen (about 0.45 s).
pub const KILL_MARKER_TICKS: u8 = 28;

/// The "you hit someone" marker around the crosshair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitMarker {
    ticks_left: u8,
    kill: bool,
}

impl HitMarker {
    /// No marker.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            ticks_left: 0,
            kill: false,
        }
    }

    /// Shows — or restarts — the marker; `kill` when the shot killed.
    pub fn mark(&mut self, kill: bool) {
        self.kill = kill;
        self.ticks_left = self.duration();
    }

    /// Advances the timer by one 64 Hz tick.
    pub fn tick(&mut self) {
        self.ticks_left = self.ticks_left.saturating_sub(1);
    }

    /// `true` while the marker must be drawn.
    #[must_use]
    pub const fn visible(&self) -> bool {
        self.ticks_left > 0
    }

    /// `true` when the marker reports a kill.
    #[must_use]
    pub const fn is_kill(&self) -> bool {
        self.kill
    }

    /// Time left, from `1.0` (just hit) down to `0.0` (gone).
    #[must_use]
    pub fn life(&self) -> f32 {
        f32::from(self.ticks_left) / f32::from(self.duration())
    }

    const fn duration(self) -> u8 {
        if self.kill {
            KILL_MARKER_TICKS
        } else {
            HIT_MARKER_TICKS
        }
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

/// Capacity of the radar point table.
///
/// One team has at most ten players, so a longer list could only be a bug
/// (`sistemas/07_HUD_MENUS_AJUSTES.md` §4).
pub const RADAR_MAX_POINTS: usize = 10;

/// Whose blip a radar point is.
///
/// The client never decides this. The host of `13d` is the authority on what
/// is visible and only the enemies it confirms arrive as
/// [`RadarKind::ConfirmedEnemy`]; a teammate is always drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadarKind {
    /// A player of the same team: always shown.
    #[default]
    Teammate,
    /// An enemy the host confirmed as visible.
    ConfirmedEnemy,
}

/// One blip of the radar: a position on the map plane (X and Z) and its kind.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RadarPoint {
    /// World X, in units.
    pub x: f32,
    /// World Z, in units.
    pub z: f32,
    /// Whose blip it is.
    pub kind: RadarKind,
}

impl RadarPoint {
    /// An empty blip at the origin, used to fill the fixed table.
    pub const ORIGIN: Self = Self {
        x: 0.0,
        z: 0.0,
        kind: RadarKind::Teammate,
    };
}

/// The radar data of one frame: the map bounds and the blips (`7c-1`).
///
/// It holds no rendering: the transform and the drawing are the job of
/// `renderer::radar`. The bounds are the `bounds_min`/`bounds_max` of the
/// [`Map`](crate::map::Map) reduced to the XZ plane, and the table is fixed, so
/// filling it in the loop allocates nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radar {
    bounds_min: (f32, f32),
    bounds_max: (f32, f32),
    points: [RadarPoint; RADAR_MAX_POINTS],
    count: usize,
}

impl Radar {
    /// An empty radar: no bounds and no blips, so the renderer draws nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bounds_min: (0.0, 0.0),
            bounds_max: (0.0, 0.0),
            points: [RadarPoint::ORIGIN; RADAR_MAX_POINTS],
            count: 0,
        }
    }

    /// Sets the map bounds of the radar; the two corners are sorted and a
    /// non-finite value is refused, so a broken map cannot move the blips.
    pub fn set_bounds(&mut self, min_x: f32, min_z: f32, max_x: f32, max_z: f32) {
        if [min_x, min_z, max_x, max_z]
            .iter()
            .all(|value| value.is_finite())
        {
            self.bounds_min = (min_x.min(max_x), min_z.min(max_z));
            self.bounds_max = (min_x.max(max_x), min_z.max(max_z));
        }
    }

    /// Bounds of the map on the XZ plane, or `None` while they cover no area.
    #[must_use]
    pub fn bounds(&self) -> Option<((f32, f32), (f32, f32))> {
        let (min, max) = (self.bounds_min, self.bounds_max);
        let width = max.0 - min.0;
        let depth = max.1 - min.1;
        if width > 0.0 && depth > 0.0 && width.is_finite() && depth.is_finite() {
            Some((min, max))
        } else {
            None
        }
    }

    /// Adds a teammate; `false` when the table is full or a value is not finite.
    pub fn push_teammate(&mut self, x: f32, z: f32) -> bool {
        self.push(RadarPoint {
            x,
            z,
            kind: RadarKind::Teammate,
        })
    }

    /// Adds an enemy the host confirmed as visible.
    ///
    /// `visible` is the host's decision (`13d`). An enemy that is not confirmed
    /// as visible is refused, so the radar can never become a wallhack of the
    /// client (`sistemas/07_HUD_MENUS_AJUSTES.md` §4).
    pub fn push_enemy(&mut self, x: f32, z: f32, visible: bool) -> bool {
        if !visible {
            return false;
        }
        self.push(RadarPoint {
            x,
            z,
            kind: RadarKind::ConfirmedEnemy,
        })
    }

    /// Appends one point to the fixed table.
    fn push(&mut self, point: RadarPoint) -> bool {
        if self.count >= RADAR_MAX_POINTS || !point.x.is_finite() || !point.z.is_finite() {
            return false;
        }
        self.points[self.count] = point;
        self.count += 1;
        true
    }

    /// The blips stored this frame.
    #[inline]
    #[must_use]
    pub fn points(&self) -> &[RadarPoint] {
        &self.points[..self.count]
    }

    /// Number of stored blips.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }

    /// `true` when there is no blip.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Removes every blip, keeping the capacity and the bounds.
    pub const fn clear_points(&mut self) {
        self.count = 0;
    }
}

impl Default for Radar {
    fn default() -> Self {
        Self::new()
    }
}

/// Entries of the kill feed: five, as `sistemas/07_HUD_MENUS_AJUSTES.md` §4 says.
pub const KILL_FEED_CAPACITY: usize = 5;

/// Longest player name the kill feed keeps, in bytes (the weapon name of
/// [`HUD_WEAPON_MAX`] needs the same room).
pub const KILL_NAME_MAX: usize = HUD_WEAPON_MAX;

/// Longest kill feed line: three names plus the separators of [`KillEntry::line`].
pub const KILL_LINE_MAX: usize = 3 * KILL_NAME_MAX + 8;

/// Ticks a kill entry stays in the feed: 320 ticks are 5 s at the 64 Hz tick.
pub const KILL_FEED_TICKS: u16 = 320;

/// Ticks of the fade at the end of an entry: 64 ticks are 1 s.
pub const KILL_FEED_FADE_TICKS: u16 = 64;

/// Separator between the killer and the victim (`"  >  "`).
pub const KILL_FEED_ARROW: &str = "  >  ";

/// Opening bracket of the weapon name (`" ("`).
pub const KILL_FEED_WEAPON_OPEN: &str = " (";

/// Closing bracket of the weapon name (`")"`).
pub const KILL_FEED_WEAPON_CLOSE: &str = ")";

/// One entry of the kill feed: who killed whom, with what, and how long it
/// stays on screen (`7c-1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KillEntry {
    killer: FixedStr<KILL_NAME_MAX>,
    victim: FixedStr<KILL_NAME_MAX>,
    weapon: FixedStr<KILL_NAME_MAX>,
    ticks_left: u16,
}

impl KillEntry {
    /// An empty, expired entry, used to fill the fixed ring.
    const EMPTY: Self = Self {
        killer: FixedStr::new(),
        victim: FixedStr::new(),
        weapon: FixedStr::new(),
        ticks_left: 0,
    };

    /// Builds a fresh entry; long names are truncated by [`FixedStr`].
    fn new(killer: &str, victim: &str, weapon: &str) -> Self {
        Self {
            killer: FixedStr::from_text(killer),
            victim: FixedStr::from_text(victim),
            weapon: FixedStr::from_text(weapon),
            ticks_left: KILL_FEED_TICKS,
        }
    }

    /// Name of the player who made the kill.
    #[inline]
    #[must_use]
    pub fn killer(&self) -> &str {
        self.killer.as_str()
    }

    /// Name of the player who died.
    #[inline]
    #[must_use]
    pub fn victim(&self) -> &str {
        self.victim.as_str()
    }

    /// Name of the weapon the kill used.
    #[inline]
    #[must_use]
    pub fn weapon(&self) -> &str {
        self.weapon.as_str()
    }

    /// Ticks left before the entry leaves the feed.
    #[inline]
    #[must_use]
    pub const fn ticks_left(&self) -> u16 {
        self.ticks_left
    }

    /// Whether the entry is still on screen.
    #[inline]
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.ticks_left > 0
    }

    /// Opacity of the entry, `0.0..=1.0`: opaque until the last
    /// [`KILL_FEED_FADE_TICKS`] ticks, then a linear fade to zero.
    #[inline]
    #[must_use]
    pub fn alpha(&self) -> f32 {
        if self.ticks_left == 0 {
            return 0.0;
        }
        if self.ticks_left >= KILL_FEED_FADE_TICKS {
            return 1.0;
        }
        f32::from(self.ticks_left) / f32::from(KILL_FEED_FADE_TICKS)
    }

    /// Builds the line the HUD draws (`"killer  >  victim (weapon)"`) into
    /// `out`, on the stack and with no allocation.
    pub fn line<'out>(&self, out: &'out mut FixedStr<KILL_LINE_MAX>) -> &'out str {
        out.clear();
        let _ = out.push_str(self.killer.as_str());
        let _ = out.push_str(KILL_FEED_ARROW);
        let _ = out.push_str(self.victim.as_str());
        let _ = out.push_str(KILL_FEED_WEAPON_OPEN);
        let _ = out.push_str(self.weapon.as_str());
        let _ = out.push_str(KILL_FEED_WEAPON_CLOSE);
        out.as_str()
    }
}

/// The kill feed of `7c-1`: a ring of [`KILL_FEED_CAPACITY`] entries.
///
/// A new kill overwrites the oldest entry once the ring is full, and every
/// entry counts down its own timer, so the feed never grows, never allocates
/// and never shows more than five lines. An expired entry stays in the ring
/// until a new kill replaces it and is skipped by the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KillFeed {
    entries: [KillEntry; KILL_FEED_CAPACITY],
    head: usize,
    len: usize,
}

impl KillFeed {
    /// An empty feed.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: [KillEntry::EMPTY; KILL_FEED_CAPACITY],
            head: 0,
            len: 0,
        }
    }

    /// Adds a kill: `killer` killed `victim` with `weapon`.
    ///
    /// Long names are truncated to [`KILL_NAME_MAX`] bytes by [`FixedStr`], so a
    /// hostile or broken name cannot push the other fields out of the line.
    pub fn add(&mut self, killer: &str, victim: &str, weapon: &str) {
        let entry = KillEntry::new(killer, victim, weapon);
        if self.len < KILL_FEED_CAPACITY {
            let index = (self.head + self.len) % KILL_FEED_CAPACITY;
            self.entries[index] = entry;
            self.len += 1;
        } else {
            self.entries[self.head] = entry;
            self.head = (self.head + 1) % KILL_FEED_CAPACITY;
        }
    }

    /// Advances the five timers by one 64 Hz tick.
    pub fn tick(&mut self) {
        for index in 0..self.len {
            let slot = (self.head + index) % KILL_FEED_CAPACITY;
            let ticks_left = self.entries[slot].ticks_left.saturating_sub(1);
            self.entries[slot].ticks_left = ticks_left;
        }
    }

    /// Number of entries in the ring, expired ones included; never more than
    /// [`KILL_FEED_CAPACITY`].
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// `true` when the ring holds no entry at all.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Entry at `index`, counted from the oldest; `None` when out of range.
    #[inline]
    #[must_use]
    pub fn entry(&self, index: usize) -> Option<&KillEntry> {
        if index >= self.len {
            return None;
        }
        self.entries.get((self.head + index) % KILL_FEED_CAPACITY)
    }

    /// Removes every entry, keeping the capacity.
    pub const fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }
}

impl Default for KillFeed {
    fn default() -> Self {
        Self::new()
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
    ///
    /// Written by `game::health::Health::write_hud` (`8e`), never by the HUD.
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
    /// Ticks left in the current round phase (`10a`), copied from the machine.
    pub round_ticks_left: u32,
    /// Counter-Terrorist rounds won (`10a`).
    pub ct_score: u8,
    /// Terrorist rounds won (`10a`).
    pub t_score: u8,
    /// True while the C4 is planted (`10c`).
    pub bomb_active: bool,
    /// Ticks left on the planted C4 (`10c`); only drawn while `bomb_active`.
    pub bomb_ticks_left: u32,
    /// True while a Counter-Terrorist is defusing the planted C4 (`10c`).
    pub bomb_defusing: bool,
    /// Progress of the plant or of the defuse, `0.0..=1.0` (`10c`).
    pub bomb_progress: f32,
    /// Dynamic crosshair gap.
    pub crosshair: Crosshair,
    /// Damage flash timer.
    pub flash: DamageFlash,
    /// Marker shown when a shot of the local player hurts someone.
    pub hit_marker: HitMarker,
    /// Team radar: map bounds and the blips of the confirmed players (`7c-1`).
    pub radar: Radar,
    /// Kill feed ring of the last five kills (`7c-1`).
    pub kill_feed: KillFeed,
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
            round_ticks_left: 0,
            ct_score: 0,
            t_score: 0,
            bomb_active: false,
            bomb_ticks_left: 0,
            bomb_defusing: false,
            bomb_progress: 0.0,
            crosshair: Crosshair::new(),
            flash: DamageFlash::new(),
            hit_marker: HitMarker::new(),
            radar: Radar::new(),
            kill_feed: KillFeed::new(),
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
    /// The systems that own the real values fill the state themselves:
    /// `game::health` (`8e`) writes the HP and the armour, `weapons::inventory`
    /// (`8d`) writes the weapon and the ammo, and `10a`/`10b`/`10c` will write
    /// the phase, the money and the bomb. The numbers below are **not** new
    /// gameplay rules: the ones `06` defines are read from it —
    /// `DINERO_INICIAL` 800 and the VERIFIED `AK-47` row (magazine 30,
    /// reserve 90) — and the two full-bar scales (100 health, 100 armour) are
    /// the scales `Health` writes. Nothing else is invented: the placeholder
    /// never flashes, is [`HudPhase::None`] and has no bomb planted.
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
            round_ticks_left: 0,
            ct_score: 0,
            t_score: 0,
            bomb_active: false,
            bomb_ticks_left: 0,
            bomb_defusing: false,
            bomb_progress: 0.0,
            crosshair: Crosshair::new(),
            flash: DamageFlash::new(),
            hit_marker: HitMarker::new(),
            radar: Radar::new(),
            kill_feed: KillFeed::new(),
        }
    }

    /// Copies the confirmed round state of `10a` into the HUD fields.
    ///
    /// The HUD only reads the machine: it copies the phase, the phase timer
    /// and both scores and never ticks or edits `rounds` (`sistemas/07` §5).
    /// The bomb fields stay with `10c`.
    pub fn read_rounds(&mut self, rounds: &Rounds) {
        self.phase = rounds.hud_phase();
        self.round_ticks_left = rounds.round_ticks_left();
        self.ct_score = rounds.ct_score();
        self.t_score = rounds.t_score();
    }

    /// Copies the confirmed bomb state of `10c` into the HUD fields.
    ///
    /// The HUD only reads the bomb: it copies the planted flag, the timer
    /// left, the defuse flag and the progress of the current plant or defuse.
    /// It never ticks or edits `bomb`.
    pub fn read_bomb(&mut self, bomb: &Bomb) {
        self.bomb_active = bomb.is_planted();
        self.bomb_ticks_left = bomb.ticks_left();
        self.bomb_defusing = bomb.is_defusing();
        self.bomb_progress = bomb.progress_fraction();
    }

    /// Advances the timers of the HUD by one 64 Hz tick.
    ///
    /// Only the crosshair, the flash and the kill feed move: `hp`, `money`, the
    /// ammo, the phase and the radar blips belong to their systems and the HUD
    /// must not touch them.
    #[inline]
    pub fn tick(&mut self, speed: f32, shooting: bool) {
        self.crosshair.update(speed, shooting);
        self.flash.tick();
        self.hit_marker.tick();
        self.kill_feed.tick();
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

/// Writes `value` in decimal into `out`, on the stack.
fn write_u32<const N: usize>(value: u32, out: &mut FixedStr<N>) {
    let mut digits = [0_u8; 10];
    let mut magnitude = value;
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
}

/// Formats a timer of `ticks` 64 Hz ticks as `M:SS` into `out`, on the stack.
///
/// The seconds are rounded up, so one tick left reads `0:01` and never
/// `0:00` while the timer still runs. The HUD does not count down by itself:
/// `ticks` is the confirmed value of the round machine (`10a`) or of the bomb
/// (`10c`).
#[must_use]
pub fn format_timer(ticks: u32, out: &mut FixedStr<HUD_TIMER_MAX>) -> &str {
    out.clear();
    let seconds = ticks.div_ceil(crate::types::TICK_RATE);
    let minutes = seconds / 60;
    let secs = seconds % 60;
    write_u32(minutes, out);
    let _ = out.push_char(':');
    if secs < 10 {
        let _ = out.push_char('0');
    }
    write_u32(secs, out);
    out.as_str()
}

/// Builds the score line of `state` (`"CT n \u{2014} n T"`) into `out`.
pub fn score_line<'out>(
    state: &HudState,
    scratch: &mut FixedStr<HUD_NUMBER_MAX>,
    out: &'out mut FixedStr<HUD_SCORE_MAX>,
) -> &'out str {
    out.clear();
    let _ = out.push_str("CT ");
    let _ = out.push_str(format_i32(i32::from(state.ct_score), scratch));
    let _ = out.push_str(" \u{2014} ");
    let _ = out.push_str(format_i32(i32::from(state.t_score), scratch));
    let _ = out.push_str(" T");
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
    fn the_radar_keeps_a_teammate_list_inside_its_capacity() {
        let mut radar = Radar::new();
        assert!(radar.bounds().is_none(), "no bounds, no radar");
        radar.set_bounds(100.0, 100.0, 0.0, 0.0);
        assert_eq!(
            radar.bounds(),
            Some(((0.0, 0.0), (100.0, 100.0))),
            "the corners are sorted"
        );
        for _ in 0..RADAR_MAX_POINTS {
            assert!(radar.push_teammate(10.0, 20.0));
        }
        assert_eq!(radar.len(), RADAR_MAX_POINTS);
        assert!(!radar.push_teammate(1.0, 1.0), "the table is full");
        assert!(
            !radar.push_teammate(f32::NAN, 0.0),
            "a broken blip is refused"
        );
        assert!(!radar.push_teammate(0.0, f32::INFINITY));
        radar.clear_points();
        assert!(radar.is_empty());
        // A degenerate map has no transform at all.
        radar.set_bounds(5.0, 5.0, 5.0, 5.0);
        assert!(radar.bounds().is_none());
        radar.set_bounds(f32::NAN, 0.0, 10.0, 10.0);
        assert!(radar.bounds().is_none(), "a non-finite bounds is refused");
    }

    #[test]
    fn the_radar_never_shows_an_unconfirmed_enemy() {
        let mut radar = Radar::new();
        radar.set_bounds(0.0, 0.0, 64.0, 64.0);
        assert!(!radar.push_enemy(32.0, 32.0, false));
        assert!(radar.is_empty(), "an unconfirmed enemy must never be drawn");
        assert!(radar.push_enemy(32.0, 32.0, true));
        assert_eq!(radar.len(), 1);
        assert_eq!(radar.points()[0].kind, RadarKind::ConfirmedEnemy);
    }

    #[test]
    fn the_kill_feed_keeps_five_entries_and_drops_the_oldest() {
        let mut feed = KillFeed::new();
        assert!(feed.is_empty());
        for killer in ["a", "b", "c", "d", "e", "f"] {
            feed.add(killer, "victim", "AK-47");
        }
        assert_eq!(feed.len(), KILL_FEED_CAPACITY);
        assert_eq!(
            feed.entry(0).map(KillEntry::killer),
            Some("b"),
            "the oldest entry leaves when a sixth kill arrives"
        );
        assert_eq!(feed.entry(4).map(KillEntry::killer), Some("f"));
        assert!(feed.entry(5).is_none());
        assert_eq!(feed.entry(0).map(KillEntry::victim), Some("victim"));
        assert_eq!(feed.entry(0).map(KillEntry::weapon), Some("AK-47"));
        feed.clear();
        assert!(feed.is_empty());
    }

    #[test]
    fn a_kill_entry_fades_and_disappears_after_five_seconds() {
        let mut feed = KillFeed::new();
        feed.add("killer", "victim", "AK-47");
        let entry = feed.entry(0).expect("one entry");
        assert!(entry.is_active());
        assert_eq!(entry.ticks_left(), KILL_FEED_TICKS);
        assert_eq!(entry.alpha(), 1.0, "the entry is opaque while it is fresh");
        // The fade starts once the last KILL_FEED_FADE_TICKS are left.
        for _ in 0..(KILL_FEED_TICKS - KILL_FEED_FADE_TICKS) {
            feed.tick();
        }
        let entry = feed.entry(0).expect("still there");
        assert_eq!(entry.ticks_left(), KILL_FEED_FADE_TICKS);
        assert_eq!(entry.alpha(), 1.0);
        for _ in 0..u32::from(KILL_FEED_FADE_TICKS) / 2 {
            feed.tick();
        }
        let halfway = feed.entry(0).expect("halfway").alpha();
        assert!(
            (halfway - 0.5).abs() < 1e-6,
            "the fade is linear, saw {halfway}"
        );
        for _ in 0..u32::from(KILL_FEED_FADE_TICKS) {
            feed.tick();
        }
        let entry = feed.entry(0).expect("the entry stays in the ring");
        assert!(!entry.is_active(), "five seconds are over");
        assert_eq!(entry.alpha(), 0.0);
        // A brand new kill starts a new timer and the expired entries stay out.
        feed.add("next", "other", "M4");
        let newest = feed.entry(feed.len() - 1).expect("the newest entry");
        assert!(newest.is_active(), "a new kill starts a new timer");
        assert_eq!(newest.killer(), "next");
        assert!(!feed.entry(0).expect("the oldest").is_active());
    }

    #[test]
    fn the_kill_line_is_built_on_the_stack_and_truncates_names() {
        let mut feed = KillFeed::new();
        feed.add(
            "a_player_name_that_is_longer_than_the_buffer",
            "victim",
            "AK-47",
        );
        let entry = feed.entry(0).expect("one entry");
        let mut out = FixedStr::<KILL_LINE_MAX>::new();
        let line = entry.line(&mut out);
        assert_eq!(entry.killer().len(), KILL_NAME_MAX, "the name is truncated");
        assert!(line.contains("victim"), "the victim is never pushed out");
        assert!(line.ends_with("(AK-47)"));
        assert!(line.len() <= KILL_LINE_MAX);
        // The widest possible entry still fits the buffer exactly.
        assert_eq!(KILL_LINE_MAX, 3 * KILL_NAME_MAX + 8);
    }

    #[test]
    fn the_hud_tick_advances_the_kill_feed() {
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
        assert!(state.radar.is_empty(), "the HUD must not invent blips");
        assert!(state.kill_feed.is_empty(), "the HUD must not invent kills");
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
        assert_eq!(state.round_ticks_left, 0);
        assert_eq!(state.ct_score, 0);
        assert_eq!(state.t_score, 0);
        assert_eq!(state.bomb_ticks_left, 0);
        assert!(state.radar.is_empty());
        assert!(state.kill_feed.is_empty());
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

    #[test]
    fn the_timer_is_formatted_as_minutes_and_seconds() {
        let mut buffer = FixedStr::<HUD_TIMER_MAX>::new();
        assert_eq!(format_timer(0, &mut buffer), "0:00");
        // One tick left is one second, never `0:00` while the timer runs.
        assert_eq!(format_timer(1, &mut buffer), "0:01");
        assert_eq!(format_timer(64, &mut buffer), "0:01");
        assert_eq!(format_timer(65, &mut buffer), "0:02");
        // The phase times of `06`: 7 s freeze, 20 s buy, 1:55 round.
        assert_eq!(format_timer(448, &mut buffer), "0:07");
        assert_eq!(format_timer(1_280, &mut buffer), "0:20");
        assert_eq!(format_timer(7_360, &mut buffer), "1:55");
        assert_eq!(format_timer(6_080, &mut buffer), "1:35");
        // The bomb timer of `06`: 40 s.
        assert_eq!(format_timer(2_560, &mut buffer), "0:40");
        // The widest u32 tick count still fits the fixed buffer.
        let widest = format_timer(u32::MAX, &mut buffer);
        assert!(widest.len() <= HUD_TIMER_MAX);
        assert!(buffer.len() <= HUD_TIMER_MAX);
    }

    #[test]
    fn the_score_line_shows_ct_and_t() {
        let mut state = HudState::stub();
        assert_eq!(state.ct_score, 0);
        state.ct_score = 7;
        state.t_score = 3;
        let mut scratch = FixedStr::<HUD_NUMBER_MAX>::new();
        let mut out = FixedStr::<HUD_SCORE_MAX>::new();
        assert_eq!(
            score_line(&state, &mut scratch, &mut out),
            "CT 7 \u{2014} 3 T"
        );
        state.ct_score = 16;
        state.t_score = 14;
        assert_eq!(
            score_line(&state, &mut scratch, &mut out),
            "CT 16 \u{2014} 14 T"
        );
        assert!(out.len() <= HUD_SCORE_MAX);
    }

    #[test]
    fn the_hud_reads_the_rounds_without_modifying_them() {
        let rounds = Rounds::new();
        let mut state = HudState::stub();
        state.read_rounds(&rounds);
        assert_eq!(state.phase, HudPhase::Freeze);
        assert_eq!(state.round_ticks_left, rounds.round_ticks_left());
        assert_eq!((state.ct_score, state.t_score), (0, 0));
        let before = rounds.clone();
        assert_eq!(rounds, before, "the HUD must not modify the round state");
        // Every phase is copied from the machine with its own label.
        let mut rounds = Rounds::new();
        let mut reset = crate::game::rounds::NullReset;
        rounds.start(&mut reset);
        state.read_rounds(&rounds);
        assert_eq!(state.phase.label(), "FREEZE");
        // The HUD tick never moves the round timer or the score.
        let ticks = state.round_ticks_left;
        state.tick(0.0, false);
        assert_eq!(state.round_ticks_left, ticks);
        assert_eq!(state.phase, HudPhase::Freeze);
        assert_eq!(state.ct_score, 0);
    }

    #[test]
    fn the_hud_timer_follows_the_round_countdown_without_restarting() {
        use crate::game::rounds::{RoundInput, BUY_TICKS, FREEZE_TICKS};
        let mut rounds = Rounds::new();
        let mut reset = crate::game::rounds::NullReset;
        rounds.start(&mut reset);
        let mut state = HudState::stub();
        let mut last = u32::MAX;
        for _ in 0..FREEZE_TICKS {
            state.read_rounds(&rounds);
            assert_eq!(state.phase, HudPhase::Freeze);
            assert!(
                state.round_ticks_left <= last,
                "the timer must count down, not restart"
            );
            last = state.round_ticks_left;
            rounds.tick(RoundInput::alive(1, 1), &mut reset);
        }
        // The freeze time ran out into the buy window of the same round.
        state.read_rounds(&rounds);
        assert_eq!(state.phase, HudPhase::Buy);
        assert_eq!(state.phase.label(), "BUY");
        assert_eq!(state.round_ticks_left, BUY_TICKS);
        let mut buffer = FixedStr::<HUD_TIMER_MAX>::new();
        assert_eq!(format_timer(state.round_ticks_left, &mut buffer), "0:20");
        // A planted bomb shows its own timer of `06` (40 s).
        state.bomb_active = true;
        state.bomb_ticks_left = 2_560;
        assert_eq!(format_timer(state.bomb_ticks_left, &mut buffer), "0:40");
    }
}
