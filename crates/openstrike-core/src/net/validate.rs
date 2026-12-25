// Copyright (c) 2026 OpenStrike Project
// validate.rs is part of OpenStrike.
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

//! Host validation of discrete actions (`13d-2`,
//! `multiplayer/03_INPUT_Y_EVENTOS.md` §8).
//!
//! Every event of [`crate::net::events::EventPayload`] has one pure check
//! function over the host state of the current tick:
//! [`check_fire`], [`check_reload`], [`check_switch`], [`check_grenade`],
//! [`check_plant`], [`check_defuse`], [`check_buy`] and [`check_radio`]. The
//! checks never read the client tick or any client-computed state: they read
//! [`HostView`] and [`PlayerView`], which the host fills from its own state at
//! the tick in which it processes the event (`D-24`, `D-25`).
//!
//! [`Validator`] composes the pure checks with the per-player, per-event-type
//! rate limiter, the per-weapon fire interval, the per-round grenade limit, the
//! thrown-grenade lock and the bounded reason log. A rejected event is never
//! applied and produces a [`Correction`]: the authoritative state of the host
//! tick in the next snapshot. The correction carries only the host tick, so it
//! leaks no hidden information (no enemy coordinates, no bomb position, no
//! rejection detail beyond the host-side log). There is no ban: repeated
//! rejections only increment counters and fill the bounded log.
//!
//! Nothing here allocates: all tables are fixed arrays, every arithmetic
//! operation saturates or wraps explicitly and every index is checked.

// Accessors stay plain functions: whether they are `const` is not part of the
// `13d-2` contract and the answer differs between nightlies, as in `fixed.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;

use crate::game::bomb::{
    validate_plant, Bomb, BombError, BombSite, DEFUSE_KIT_TICKS, DEFUSE_TICKS,
};
use crate::game::economy::{BuyConditions, BuyError, BuyItem, Economy, Equipment};
use crate::game::grenades::GrenadeKind;
use crate::game::health::Team;
use crate::game::rounds::RoundPhase;
use crate::map::Map;
use crate::math::Vec3;
use crate::net::events::{Event, EventPayload};
use crate::net::session::MAX_PLAYERS;
use crate::types::TICK_RATE;
use crate::weapons::inventory::{Inventory, Slot};
use crate::weapons::table::{weapon_data, WeaponCategory, WeaponId};

/// Number of event types checked by the validator: the eight `evento` ids of
/// `multiplayer/03_INPUT_Y_EVENTOS.md` §6 (`Fire` to `Radio`).
pub const EVENT_TYPE_COUNT: usize = 8;

/// Fixed rate-limit window in ticks for the event types whose window is the
/// nominal one second at 64 Hz.
pub const EVENT_RATE_WINDOW_TICKS: u32 = 64;

/// Fixed rate-limit window in ticks for `Radio`: one message every 2 s (128
/// ticks), the example of task `17` and `sistemas/08` §7.
pub const RADIO_RATE_WINDOW_TICKS: u32 = 128;

/// Maximum accepted events of each type in its window, in event id order
/// (`Fire`, `Reload`, `Switch`, `Grenade`, `Plant`, `Defuse`, `Buy`, `Radio`).
///
/// TUNING: `06_REFERENCIA_GAME.md` fixes no event-rate table; the caps are at
/// least twice the nominal action rate, except `Radio` (1 per 128 ticks). A
/// refusal is [`RejectReason::RateLimited`] and follows the normal rejection
/// path; it never bans the player.
pub const EVENT_RATE_MAX: [u16; EVENT_TYPE_COUNT] = [32, 4, 8, 8, 4, 8, 16, 1];

/// Window in ticks of each event type, in event id order.
pub const EVENT_RATE_WINDOW: [u32; EVENT_TYPE_COUNT] = [
    EVENT_RATE_WINDOW_TICKS,
    EVENT_RATE_WINDOW_TICKS,
    EVENT_RATE_WINDOW_TICKS,
    EVENT_RATE_WINDOW_TICKS,
    EVENT_RATE_WINDOW_TICKS,
    EVENT_RATE_WINDOW_TICKS,
    EVENT_RATE_WINDOW_TICKS,
    RADIO_RATE_WINDOW_TICKS,
];

/// Maximum distance in map units between a Counter-Terrorist and the planted
/// C4 for a defuse to start.
///
/// TUNING: neither `06_REFERENCIA_GAME.md` nor `10c` defines a defuse reach;
/// 80 units cover the 32-unit player box next to the bomb without allowing a
/// defuse from another room. Recorded in `multiplayer/03_INPUT_Y_EVENTOS.md`.
pub const DEFUSE_RANGE: f32 = 80.0;

/// Ticks a player cannot throw another grenade after a confirmed throw (26
/// ticks = 0.41 s at 64 Hz).
///
/// TUNING: `06` defines no throw animation time; the value equals the switch
/// phase of `8c` (`SWITCH_TICKS`). Recorded in
/// `multiplayer/03_INPUT_Y_EVENTOS.md`.
pub const GRENADE_THROW_TICKS: u32 = 26;

/// Maximum grenades one player may throw in one round.
///
/// TUNING: `06` fixes no per-round throw cap; 4 is the carried grenade count
/// of the game and is reset at each new round. Recorded in
/// `multiplayer/03_INPUT_Y_EVENTOS.md`.
pub const GRENADE_PER_ROUND_LIMIT: u8 = 4;

/// Largest `quantity` accepted in a `COMPRA` (`Buy`) event for equipment.
///
/// TUNING: weapons can only be bought one at a time (one inventory slot), and
/// an equipment purchase accepts `1..=4` units; the total price of the
/// quantity must fit in the balance. Recorded in
/// `multiplayer/03_INPUT_Y_EVENTOS.md`.
pub const BUY_MAX_QUANTITY: u8 = 4;

/// First wire item id that maps to [`Equipment`] (`WeaponId::COUNT`, 33).
pub const BUY_EQUIPMENT_ID_BASE: u8 = 33;

/// Number of wire item ids (`WeaponId::COUNT` + `Equipment::ALL.len()`, 42).
pub const BUY_ITEM_COUNT: u8 = 42;

// The wire bases are tied to the real tables at compile time.
const _: () = assert!(BUY_EQUIPMENT_ID_BASE as usize == WeaponId::COUNT);
const _: () = assert!(BUY_ITEM_COUNT as usize == WeaponId::COUNT + Equipment::ALL.len());

/// Inclusive highest fire mode byte accepted in `DISPARO` (`Fire`).
///
/// The event payload of `13d-1` carries `u8 weapon` and `u8 mode`; the weapon
/// table defines no per-weapon mode column, so the host accepts `0` (primary)
/// and `1` (alternate) and rejects every other byte as
/// [`RejectReason::InvalidFireMode`]. Recorded in
/// `multiplayer/03_INPUT_Y_EVENTOS.md`.
pub const FIRE_MODE_MAX: u8 = 1;

/// Number of valid radio message ids: the eight messages listed for task `17`
/// (`0..8`). Task `17` owns the text table and reuses this range.
pub const RADIO_MESSAGE_COUNT: u8 = 8;

/// Capacity of the bounded rejection log: newest entries are kept.
pub const REASON_LOG_CAPACITY: usize = 64;

/// Why the host refused an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectReason {
    /// The player slot is not one of the ten slots of a session.
    UnknownPlayer,
    /// The event type is not one of the eight event ids.
    UnknownEvent,
    /// The per-player, per-event-type rate limit was exceeded.
    RateLimited,
    /// The player is dead and cannot perform the action.
    Dead,
    /// The round phase does not allow the action.
    PhaseClosed,
    /// `Fire.mode` is above [`FIRE_MODE_MAX`].
    InvalidFireMode,
    /// There is no weapon in hand.
    NoActiveWeapon,
    /// `Fire.weapon` is not a valid [`WeaponId`] index.
    InvalidWeapon,
    /// `Fire.weapon` does not match the weapon in hand.
    WeaponMismatch,
    /// The weapon is switching, drawing or reloading.
    NotReady,
    /// The weapon in hand has an empty magazine.
    NoAmmo,
    /// The shot arrives before the weapon's fire interval elapses.
    FireRateLimited,
    /// The weapon in hand has no magazine (knife or C4).
    NoMagazine,
    /// A weapon switch is in progress and blocks the reload.
    Switching,
    /// The magazine is already full.
    MagazineFull,
    /// The weapon has no rounds in the reserve.
    NoReserve,
    /// `Switch.slot` is not a slot index `0..5`.
    InvalidSlot,
    /// The requested slot is already the slot in hand.
    AlreadyActive,
    /// The requested slot owns no weapon.
    SlotNotOwned,
    /// Another switch is already in progress.
    SwitchInProgress,
    /// `Grenade.grenade_type` is not a valid [`GrenadeKind`] index.
    InvalidGrenadeType,
    /// The player does not own a grenade of the requested kind.
    GrenadeNotOwned,
    /// The per-round grenade limit has been reached.
    GrenadeRoundLimit,
    /// The previous grenade throw is still in progress.
    ThrowInProgress,
    /// The player does not carry the C4.
    NoC4,
    /// The C4 is already planted, exploded or defused.
    BombNotCarried,
    /// Only a Terrorist can plant the C4.
    NotTerrorist,
    /// The player is outside bomb sites A and B.
    OutsideBombSite,
    /// Only a Counter-Terrorist can defuse the C4.
    NotCounterTerrorist,
    /// `Defuse.start` is neither `0` (stop) nor `1` (start).
    InvalidDefuseFlag,
    /// The C4 is not planted.
    BombNotPlanted,
    /// The player is farther than [`DEFUSE_RANGE`] from the planted C4.
    TooFarFromBomb,
    /// `Buy.item` is not a valid wire item id.
    InvalidItem,
    /// `Buy.quantity` is zero or outside its allowed range.
    InvalidQuantity,
    /// The purchase is outside the buy phase.
    OutsideBuyPhase,
    /// The purchase is outside the buy zone of the player's team.
    OutsideBuyZone,
    /// The item has no buyable slot (knife or C4).
    NoSlot,
    /// The destination slot or equipment allowance is not free.
    SlotOccupied,
    /// The balance does not cover the total price of the purchase.
    InsufficientFunds,
    /// `Radio.message` is not a valid radio message id.
    InvalidRadioMessage,
}

impl RejectReason {
    /// Short stable name for the host log and tests.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::UnknownPlayer => "unknown_player",
            Self::UnknownEvent => "unknown_event",
            Self::RateLimited => "rate_limited",
            Self::Dead => "dead",
            Self::PhaseClosed => "phase_closed",
            Self::InvalidFireMode => "invalid_fire_mode",
            Self::NoActiveWeapon => "no_active_weapon",
            Self::InvalidWeapon => "invalid_weapon",
            Self::WeaponMismatch => "weapon_mismatch",
            Self::NotReady => "not_ready",
            Self::NoAmmo => "no_ammo",
            Self::FireRateLimited => "fire_rate_limited",
            Self::NoMagazine => "no_magazine",
            Self::Switching => "switching",
            Self::MagazineFull => "magazine_full",
            Self::NoReserve => "no_reserve",
            Self::InvalidSlot => "invalid_slot",
            Self::AlreadyActive => "already_active",
            Self::SlotNotOwned => "slot_not_owned",
            Self::SwitchInProgress => "switch_in_progress",
            Self::InvalidGrenadeType => "invalid_grenade_type",
            Self::GrenadeNotOwned => "grenade_not_owned",
            Self::GrenadeRoundLimit => "grenade_round_limit",
            Self::ThrowInProgress => "throw_in_progress",
            Self::NoC4 => "no_c4",
            Self::BombNotCarried => "bomb_not_carried",
            Self::NotTerrorist => "not_terrorist",
            Self::OutsideBombSite => "outside_bomb_site",
            Self::NotCounterTerrorist => "not_counter_terrorist",
            Self::InvalidDefuseFlag => "invalid_defuse_flag",
            Self::BombNotPlanted => "bomb_not_planted",
            Self::TooFarFromBomb => "too_far_from_bomb",
            Self::InvalidItem => "invalid_item",
            Self::InvalidQuantity => "invalid_quantity",
            Self::OutsideBuyPhase => "outside_buy_phase",
            Self::OutsideBuyZone => "outside_buy_zone",
            Self::NoSlot => "no_slot",
            Self::SlotOccupied => "slot_occupied",
            Self::InsufficientFunds => "insufficient_funds",
            Self::InvalidRadioMessage => "invalid_radio_message",
        }
    }
}

impl fmt::Display for RejectReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

impl From<BuyError> for RejectReason {
    fn from(error: BuyError) -> Self {
        match error {
            BuyError::PhaseClosed => Self::OutsideBuyPhase,
            BuyError::OutsideBuyZone => Self::OutsideBuyZone,
            BuyError::NoSlot => Self::NoSlot,
            BuyError::SlotOccupied => Self::SlotOccupied,
            BuyError::InsufficientFunds => Self::InsufficientFunds,
        }
    }
}

/// How the host corrects the client after a rejected event.
///
/// `multiplayer/03` §8 allows a correction `PKT_EVENTO` or the authoritative
/// state in the next snapshot. The event table of `13d-1` has no rejection
/// event, so the correction is the next authoritative snapshot of the host
/// tick. It carries no coordinates, no bomb or enemy data and no extra reason
/// code, so it cannot reveal hidden information.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Correction {
    /// The authoritative state of `host_tick` goes in the next snapshot.
    NextSnapshot {
        /// Host tick whose authoritative state answers the rejected event.
        host_tick: u32,
    },
}

/// Result of validating one event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidationOutcome {
    /// All checks passed; the host may apply the action.
    Accepted,
    /// The action was not applied; the client receives [`Self::Rejected::correction`].
    Rejected {
        /// Host-side reason, also recorded in the bounded reason log.
        reason: RejectReason,
        /// Reliable correction path for the client.
        correction: Correction,
    },
}

impl ValidationOutcome {
    /// True when the event was accepted.
    #[inline]
    #[must_use]
    pub const fn is_accepted(self) -> bool {
        matches!(self, Self::Accepted)
    }

    /// The rejection reason, or `None` when accepted.
    #[inline]
    #[must_use]
    pub const fn reason(self) -> Option<RejectReason> {
        match self {
            Self::Accepted => None,
            Self::Rejected { reason, .. } => Some(reason),
        }
    }

    /// The correction to send, or `None` when accepted.
    #[inline]
    #[must_use]
    pub const fn correction(self) -> Option<Correction> {
        match self {
            Self::Accepted => None,
            Self::Rejected { correction, .. } => Some(correction),
        }
    }
}

/// One bounded reason-log record: player slot, event type, reason and tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReasonLogEntry {
    /// Player slot of the rejected event.
    pub slot: u8,
    /// Event id (`1..=8`).
    pub event: u8,
    /// Why the event was rejected.
    pub reason: RejectReason,
    /// Host tick at which the event was validated.
    pub host_tick: u32,
}

/// Fixed-capacity rejection log, oldest entries dropped first.
#[derive(Clone, Debug)]
pub struct ReasonLog {
    entries: [ReasonLogEntry; REASON_LOG_CAPACITY],
    len: usize,
    dropped: u32,
}

impl ReasonLog {
    /// An empty log.
    #[must_use]
    pub fn new() -> Self {
        let empty = ReasonLogEntry {
            slot: 0,
            event: 0,
            reason: RejectReason::UnknownEvent,
            host_tick: 0,
        };
        Self {
            entries: [empty; REASON_LOG_CAPACITY],
            len: 0,
            dropped: 0,
        }
    }

    /// Stored entries, oldest first.
    #[inline]
    #[must_use]
    pub fn entries(&self) -> &[ReasonLogEntry] {
        self.entries.get(..self.len).unwrap_or(&[])
    }

    /// Number of stored entries.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// True when no entry is stored.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Number of entries evicted because the log was full.
    #[inline]
    #[must_use]
    pub const fn dropped(&self) -> u32 {
        self.dropped
    }

    /// Empties the log.
    pub fn clear(&mut self) {
        self.len = 0;
        self.dropped = 0;
    }

    fn push(&mut self, entry: ReasonLogEntry) {
        if self.len < REASON_LOG_CAPACITY {
            if let Some(slot) = self.entries.get_mut(self.len) {
                *slot = entry;
            }
            self.len += 1;
            return;
        }
        self.entries.copy_within(1..REASON_LOG_CAPACITY, 0);
        if let Some(last) = self.entries.last_mut() {
            *last = entry;
        }
        self.dropped = self.dropped.saturating_add(1);
    }
}

impl Default for ReasonLog {
    fn default() -> Self {
        Self::new()
    }
}

/// Host facts shared by every player at the current 64 Hz tick.
#[derive(Clone, Copy, Debug)]
pub struct HostView<'a> {
    /// Map with the bomb sites and the buy zones.
    pub map: &'a Map,
    /// Round phase of the host tick (`10a`).
    pub phase: RoundPhase,
    /// Round number of the host tick; a change resets the per-round limits.
    pub round: u16,
    /// True when the match is over (`Rounds::can_buy` also closes buying).
    pub match_over: bool,
    /// Bomb state of the host tick (`10c`).
    pub bomb: Bomb,
}

impl<'a> HostView<'a> {
    /// Builds the host facts for a tick; `match_over` starts as `false`.
    #[must_use]
    pub fn new(map: &'a Map, phase: RoundPhase, round: u16, bomb: Bomb) -> Self {
        Self {
            map,
            phase,
            round,
            match_over: false,
            bomb,
        }
    }
}

/// Host facts of one player at the current 64 Hz tick.
///
/// The values are copied from the authoritative host state, never from the
/// client event or a client prediction. `grenades` holds how many grenades of
/// each [`GrenadeKind`] the player owns, in [`GrenadeKind::ALL`] order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerView {
    /// Team of the player.
    pub team: Team,
    /// True while the player is alive.
    pub alive: bool,
    /// Authoritative position in map units.
    pub pos: Vec3,
    /// Inventory with the owned weapons, ammo and switch state (`8d`).
    pub inventory: Inventory,
    /// Money and buy state of the player (`10b`).
    pub economy: Economy,
    /// True when the player owns a defuse kit (`10b`).
    pub has_kit: bool,
    /// True when the player carries the C4 (`10c`).
    pub has_c4: bool,
    /// Grenades owned per kind, indexed like [`GrenadeKind::ALL`].
    pub grenades: [u8; GrenadeKind::COUNT],
}

impl PlayerView {
    /// A living player of `team` with an empty inventory, starting money and
    /// no equipment or grenades.
    #[must_use]
    pub fn new(team: Team) -> Self {
        Self {
            team,
            alive: true,
            pos: Vec3::ZERO,
            inventory: Inventory::new(),
            economy: Economy::new(),
            has_kit: false,
            has_c4: false,
            grenades: [0; GrenadeKind::COUNT],
        }
    }
}

/// Per-player validation counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ValidationCounters {
    /// Events that passed every check.
    pub accepted: u32,
    /// Events refused by any check, including the rate limit.
    pub rejected: u32,
    /// Refusals caused specifically by the per-event-type rate limit.
    pub rate_limited: u32,
}

/// Fixed-window counter of one event type of one player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RateWindow {
    start: u32,
    count: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PlayerTrack {
    windows: [RateWindow; EVENT_TYPE_COUNT],
    last_fire_tick: Option<u32>,
    last_throw_tick: Option<u32>,
    thrown_this_round: u8,
    accepted: u32,
    rejected: u32,
    rate_limited: u32,
}

impl PlayerTrack {
    fn allow_rate(&mut self, index: usize, host_tick: u32) -> bool {
        let Some(window) = self.windows.get_mut(index) else {
            return false;
        };
        let max = EVENT_RATE_MAX.get(index).copied().unwrap_or(0);
        let period = EVENT_RATE_WINDOW.get(index).copied().unwrap_or(1);
        if max == 0 {
            return false;
        }
        let elapsed = host_tick.wrapping_sub(window.start);
        if window.count == 0 || elapsed >= period {
            window.start = host_tick;
            window.count = 1;
            return true;
        }
        if window.count < max {
            window.count = window.count.saturating_add(1);
            return true;
        }
        false
    }
}

/// Timing values copied out of [`Validator`] for the pure checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Timing {
    last_fire_tick: Option<u32>,
    last_throw_tick: Option<u32>,
    thrown_this_round: u8,
}

/// Host validator: rate limits, fire/throw timers, per-round limits and log.
///
/// The validator never mutates the game state: it only reads [`HostView`] and
/// [`PlayerView`] and updates its own validation bookkeeping on accepted
/// events. Applying an accepted event (consuming a round, spending money,
/// advancing the plant) belongs to the host and happens only when
/// [`ValidationOutcome::Accepted`] is returned.
#[derive(Clone, Debug)]
pub struct Validator {
    players: [PlayerTrack; MAX_PLAYERS],
    log: ReasonLog,
    round: Option<u16>,
}

impl Validator {
    /// A validator with no rate history, no timers and an empty log.
    #[must_use]
    pub fn new() -> Self {
        Self {
            players: [PlayerTrack::default(); MAX_PLAYERS],
            log: ReasonLog::new(),
            round: None,
        }
    }

    /// The bounded reason log.
    #[inline]
    #[must_use]
    pub fn reason_log(&self) -> &ReasonLog {
        &self.log
    }

    /// Validation counters of `slot`, or `None` when the slot is invalid.
    #[must_use]
    pub fn counters(&self, slot: u8) -> Option<ValidationCounters> {
        let track = self.players.get(usize::from(slot))?;
        Some(ValidationCounters {
            accepted: track.accepted,
            rejected: track.rejected,
            rate_limited: track.rate_limited,
        })
    }

    /// Forgets the validation history of `slot` when a player leaves.
    pub fn remove_player(&mut self, slot: u8) {
        if let Some(track) = self.players.get_mut(usize::from(slot)) {
            *track = PlayerTrack::default();
        }
    }

    /// Resets the per-round state (grenade throws) when `round` changes.
    pub fn reset_round(&mut self, round: u16) {
        if self.round == Some(round) {
            return;
        }
        self.round = Some(round);
        for track in &mut self.players {
            track.thrown_this_round = 0;
        }
    }

    /// Validates one `PKT_EVENTO` against the host state of `host_tick`.
    ///
    /// The order is: slot, round reset, per-event-type rate limit, pure check
    /// of the payload. An accepted event updates only the validator timers
    /// (fire interval, throw lock, per-round throw count) and counters; a
    /// rejected event is logged and returns [`Correction::NextSnapshot`].
    /// There is no automatic ban and no state change on rejection.
    pub fn validate_event(
        &mut self,
        host_tick: u32,
        slot: u8,
        event: &Event,
        host: &HostView<'_>,
        player: &PlayerView,
    ) -> ValidationOutcome {
        self.reset_round(host.round);
        let event_id = event.payload.event_id();
        let Some(event_index) = event_type_index(event_id) else {
            return self.reject(host_tick, slot, event_id, RejectReason::UnknownEvent);
        };
        let slot_index = usize::from(slot);
        if slot_index >= MAX_PLAYERS {
            return self.reject(host_tick, slot, event_id, RejectReason::UnknownPlayer);
        }
        let allowed = self
            .players
            .get_mut(slot_index)
            .is_some_and(|track| track.allow_rate(event_index, host_tick));
        if !allowed {
            return self.reject(host_tick, slot, event_id, RejectReason::RateLimited);
        }
        let timing = self
            .players
            .get(slot_index)
            .map_or_else(Timing::default, |track| Timing {
                last_fire_tick: track.last_fire_tick,
                last_throw_tick: track.last_throw_tick,
                thrown_this_round: track.thrown_this_round,
            });
        let result = match event.payload {
            EventPayload::Fire { weapon, mode } => {
                check_fire(player, host, weapon, mode, host_tick, timing.last_fire_tick)
            }
            EventPayload::Reload => check_reload(player),
            EventPayload::Switch { slot } => check_switch(player, slot).map(|_| ()),
            EventPayload::Grenade { grenade_type, .. } => check_grenade(
                player,
                grenade_type,
                host_tick,
                timing.thrown_this_round,
                timing.last_throw_tick,
            )
            .map(|_| ()),
            EventPayload::Plant => check_plant(player, host).map(|_| ()),
            EventPayload::Defuse { start } => check_defuse(player, host, start).map(|_| ()),
            EventPayload::Buy { item, quantity } => {
                check_buy(player, host, item, quantity).map(|_| ())
            }
            EventPayload::Radio { message } => check_radio(message),
        };
        match result {
            Ok(()) => {
                if let Some(track) = self.players.get_mut(slot_index) {
                    track.accepted = track.accepted.saturating_add(1);
                    match event.payload {
                        EventPayload::Fire { .. } => {
                            track.last_fire_tick =
                                Some(player.inventory.active_weapon().map_or(host_tick, |w| {
                                    next_fire_credit(w, host_tick, track.last_fire_tick)
                                }));
                        }
                        EventPayload::Grenade { .. } => {
                            track.last_throw_tick = Some(host_tick);
                            track.thrown_this_round = track.thrown_this_round.saturating_add(1);
                        }
                        _ => {}
                    }
                }
                ValidationOutcome::Accepted
            }
            Err(reason) => self.reject(host_tick, slot, event_id, reason),
        }
    }

    fn reject(
        &mut self,
        host_tick: u32,
        slot: u8,
        event: u8,
        reason: RejectReason,
    ) -> ValidationOutcome {
        if let Some(track) = self.players.get_mut(usize::from(slot)) {
            track.rejected = track.rejected.saturating_add(1);
            if reason == RejectReason::RateLimited {
                track.rate_limited = track.rate_limited.saturating_add(1);
            }
        }
        self.log.push(ReasonLogEntry {
            slot,
            event,
            reason,
            host_tick,
        });
        ValidationOutcome::Rejected {
            reason,
            correction: Correction::NextSnapshot { host_tick },
        }
    }
}

impl Default for Validator {
    fn default() -> Self {
        Self::new()
    }
}

/// Index `0..EVENT_TYPE_COUNT` of an `evento` byte `1..=8`, or `None`.
#[inline]
#[must_use]
pub const fn event_type_index(event: u8) -> Option<usize> {
    let Some(zero_based) = event.checked_sub(1) else {
        return None;
    };
    let index = zero_based as usize;
    if index < EVENT_TYPE_COUNT {
        Some(index)
    } else {
        None
    }
}

/// Ticks between two shots of `weapon`: `ceil(64 * 60 / rpm)`.
///
/// Derived from the `rpm` column of the weapon table (`8a`), never from a
/// second table. A weapon without RPM (C4) answers `u32::MAX`, so it can
/// never satisfy the fire rate check; the ammo check refuses it first.
#[inline]
#[must_use]
pub fn fire_interval_ticks(weapon: WeaponId) -> u32 {
    let rpm = u32::from(weapon_data(weapon).rpm);
    if rpm == 0 {
        return u32::MAX;
    }
    let rounds_per_minute = TICK_RATE.saturating_mul(60);
    rounds_per_minute.saturating_add(rpm - 1) / rpm
}

/// Defuse time of a Counter-Terrorist: the short 5 s with kit, otherwise 10 s.
#[inline]
#[must_use]
pub const fn defuse_time_ticks(has_kit: bool) -> u32 {
    if has_kit {
        DEFUSE_KIT_TICKS
    } else {
        DEFUSE_TICKS
    }
}

/// Wire item id of a [`BuyItem`] (`WeaponId` index, then `Equipment::ALL`).
///
/// The wire id is the `WeaponId` index for weapons (`0..33`, where the knife
/// and the C4 map but are refused as [`RejectReason::NoSlot`]) and `33 +
/// equipment index` for equipment (`33..42`).
#[inline]
#[must_use]
pub fn buy_item_id(item: BuyItem) -> Option<u8> {
    match item {
        BuyItem::Weapon(weapon) => {
            let index = u8::try_from(weapon.index()).ok()?;
            (index < BUY_EQUIPMENT_ID_BASE).then_some(index)
        }
        BuyItem::Equipment(equipment) => {
            let index = Equipment::ALL
                .iter()
                .position(|candidate| *candidate == equipment)?;
            let offset = u8::try_from(index).ok()?;
            BUY_EQUIPMENT_ID_BASE.checked_add(offset)
        }
    }
}

/// [`BuyItem`] of a wire item id `0..BUY_ITEM_COUNT`, or `None`.
///
/// This is the checked form for an item id that comes from `PKT_EVENTO`; an
/// id outside the weapon table and the equipment table is
/// [`RejectReason::InvalidItem`].
#[inline]
#[must_use]
pub fn buy_item_from_id(item: u8) -> Option<BuyItem> {
    if item < BUY_EQUIPMENT_ID_BASE {
        return WeaponId::from_index(usize::from(item)).map(BuyItem::Weapon);
    }
    let index = usize::from(item - BUY_EQUIPMENT_ID_BASE);
    Equipment::ALL.get(index).copied().map(BuyItem::Equipment)
}

/// Checks whether `message` is a valid radio message id
/// (`0..RADIO_MESSAGE_COUNT`).
#[inline]
#[must_use]
pub fn radio_message_valid(message: u8) -> bool {
    message < RADIO_MESSAGE_COUNT
}

/// TUNING: how many ticks early a shot may arrive and still be accepted (about
/// 63 ms), so network jitter does not drop shots. The long-run rate of fire
/// does not grow, see [`next_fire_credit`].
pub const FIRE_JITTER_TICKS: u32 = 4;

/// The slack for an interval: always shorter than the interval itself, so two
/// shots are never accepted on the same tick.
fn fire_slack(interval: u32) -> u32 {
    FIRE_JITTER_TICKS.min(interval.saturating_sub(1))
}

/// The tick to remember after accepting a shot at `host_tick`: an early shot
/// is charged to the tick it was due, not to the tick it arrived.
#[must_use]
pub fn next_fire_credit(weapon: WeaponId, host_tick: u32, last_fire_tick: Option<u32>) -> u32 {
    let Some(last) = last_fire_tick else {
        return host_tick;
    };
    let due = last.wrapping_add(fire_interval_ticks(weapon));
    // Early: `due` is ahead of `host_tick`, by no more than the slack.
    if due.wrapping_sub(host_tick) <= FIRE_JITTER_TICKS {
        due
    } else {
        host_tick
    }
}

/// Checks `DISPARO` (`Fire`): alive, phase, active weapon and mode, ammo,
/// fire interval.
///
/// `last_fire_tick` is what [`next_fire_credit`] returned for the last accepted
/// shot of the player, or `None`; `host_tick` is the current host tick. The check never reads
/// `event.client_tick` (`D-24`, `D-25`).
pub fn check_fire(
    player: &PlayerView,
    host: &HostView<'_>,
    weapon: u8,
    mode: u8,
    host_tick: u32,
    last_fire_tick: Option<u32>,
) -> Result<(), RejectReason> {
    if !player.alive {
        return Err(RejectReason::Dead);
    }
    if !matches!(host.phase, RoundPhase::Buy | RoundPhase::Active) {
        return Err(RejectReason::PhaseClosed);
    }
    if mode > FIRE_MODE_MAX {
        return Err(RejectReason::InvalidFireMode);
    }
    let Some(active) = player.inventory.active_weapon() else {
        return Err(RejectReason::NoActiveWeapon);
    };
    let Some(requested) = WeaponId::from_index(usize::from(weapon)) else {
        return Err(RejectReason::InvalidWeapon);
    };
    if requested != active {
        return Err(RejectReason::WeaponMismatch);
    }
    if !player.inventory.can_fire() {
        return Err(RejectReason::NotReady);
    }
    // The knife is the only ammoless weapon that can attack (its row has
    // `magazine = 0` and `Inventory::can_fire` lets it swing). Firearms with
    // an empty magazine and the C4 are refused: the C4 is objective equipment,
    // not a firearm and has RPM 0.
    if weapon_data(active).category != WeaponCategory::Knife && player.inventory.magazine() == 0 {
        return Err(RejectReason::NoAmmo);
    }
    if let Some(last) = last_fire_tick {
        let interval = fire_interval_ticks(active);
        let elapsed = host_tick
            .wrapping_add(fire_slack(interval))
            .wrapping_sub(last);
        if elapsed < interval {
            return Err(RejectReason::FireRateLimited);
        }
    }
    Ok(())
}

/// Checks `RECARGA` (`Reload`): alive, weapon with a magazine, not switching,
/// ready state, magazine below capacity, reserve above zero.
pub fn check_reload(player: &PlayerView) -> Result<(), RejectReason> {
    if !player.alive {
        return Err(RejectReason::Dead);
    }
    let Some(weapon) = player.inventory.active_weapon() else {
        return Err(RejectReason::NoActiveWeapon);
    };
    if weapon_data(weapon).magazine == 0 {
        return Err(RejectReason::NoMagazine);
    }
    if player.inventory.is_switching() {
        return Err(RejectReason::Switching);
    }
    if !player.inventory.can_fire() {
        return Err(RejectReason::NotReady);
    }
    if player.inventory.magazine() >= weapon_data(weapon).magazine {
        return Err(RejectReason::MagazineFull);
    }
    if player.inventory.reserve() == 0 {
        return Err(RejectReason::NoReserve);
    }
    Ok(())
}

/// Checks `CAMBIO_ARMA` (`Switch`): alive, valid slot index, slot owned and
/// different from the slot in hand, no switch already running.
///
/// Switching during a reload is accepted: `8c`/`8d` define the switch as the
/// compatible cancellation of the reload (`Inventory::request_switch` cancels
/// it and creates no ammo), so no incompatible reload can pass.
pub fn check_switch(player: &PlayerView, slot: u8) -> Result<Slot, RejectReason> {
    if !player.alive {
        return Err(RejectReason::Dead);
    }
    let Some(slot) = Slot::from_index(usize::from(slot)) else {
        return Err(RejectReason::InvalidSlot);
    };
    if player.inventory.active_slot() == Some(slot) {
        return Err(RejectReason::AlreadyActive);
    }
    if !player.inventory.owns(slot) {
        return Err(RejectReason::SlotNotOwned);
    }
    if player.inventory.is_switching() {
        return Err(RejectReason::SwitchInProgress);
    }
    Ok(slot)
}

/// Checks `GRANADA` (`Grenade`): alive, valid kind, owned kind, per-round
/// limit and no throw in progress.
pub fn check_grenade(
    player: &PlayerView,
    grenade_type: u8,
    host_tick: u32,
    thrown_this_round: u8,
    last_throw_tick: Option<u32>,
) -> Result<GrenadeKind, RejectReason> {
    if !player.alive {
        return Err(RejectReason::Dead);
    }
    let Some(kind) = GrenadeKind::from_index(usize::from(grenade_type)) else {
        return Err(RejectReason::InvalidGrenadeType);
    };
    let owned = player.grenades.get(kind.index()).copied().unwrap_or(0);
    if owned == 0 {
        return Err(RejectReason::GrenadeNotOwned);
    }
    if thrown_this_round >= GRENADE_PER_ROUND_LIMIT {
        return Err(RejectReason::GrenadeRoundLimit);
    }
    if let Some(last) = last_throw_tick {
        if host_tick.wrapping_sub(last) < GRENADE_THROW_TICKS {
            return Err(RejectReason::ThrowInProgress);
        }
    }
    Ok(kind)
}

/// Checks `PLANTA` (`Plant`): active phase, C4 carried by the player and
/// still carried by the bomb state, then team, alive and bomb site A/B.
pub fn check_plant(player: &PlayerView, host: &HostView<'_>) -> Result<BombSite, RejectReason> {
    if host.phase != RoundPhase::Active {
        return Err(RejectReason::PhaseClosed);
    }
    if !player.has_c4 {
        return Err(RejectReason::NoC4);
    }
    if !host.bomb.is_carried() {
        return Err(RejectReason::BombNotCarried);
    }
    validate_plant(player.team, player.alive, host.map, player.pos).map_err(|error| match error {
        BombError::NotTerrorist => RejectReason::NotTerrorist,
        BombError::Dead => RejectReason::Dead,
        BombError::OutsideBombSite => RejectReason::OutsideBombSite,
    })
}

/// Checks `DEFUSE`: `start` flag `0`/`1`, Counter-Terrorist team, alive,
/// planted bomb, distance at most [`DEFUSE_RANGE`] from the bomb.
///
/// Returns the defuse time expected with the player's kit:
/// [`DEFUSE_KIT_TICKS`] (5 s) with kit, [`DEFUSE_TICKS`] (10 s) without.
pub fn check_defuse(
    player: &PlayerView,
    host: &HostView<'_>,
    start: u8,
) -> Result<u32, RejectReason> {
    if start > 1 {
        return Err(RejectReason::InvalidDefuseFlag);
    }
    if player.team != Team::Ct {
        return Err(RejectReason::NotCounterTerrorist);
    }
    if !player.alive {
        return Err(RejectReason::Dead);
    }
    if !host.bomb.is_planted() {
        return Err(RejectReason::BombNotPlanted);
    }
    let distance = player.pos.sub(host.bomb.position()).length();
    if !distance.is_finite() || distance > DEFUSE_RANGE {
        return Err(RejectReason::TooFarFromBomb);
    }
    Ok(defuse_time_ticks(player.has_kit))
}

/// Checks `COMPRA` (`Buy`): valid item and quantity, buy phase, buy zone of
/// the team, free weapon slot and balance for the total price.
pub fn check_buy(
    player: &PlayerView,
    host: &HostView<'_>,
    item: u8,
    quantity: u8,
) -> Result<BuyItem, RejectReason> {
    let Some(buy_item) = buy_item_from_id(item) else {
        return Err(RejectReason::InvalidItem);
    };
    if quantity == 0 {
        return Err(RejectReason::InvalidQuantity);
    }
    match buy_item {
        BuyItem::Weapon(_) if quantity != 1 => return Err(RejectReason::InvalidQuantity),
        BuyItem::Equipment(_) if quantity > BUY_MAX_QUANTITY => {
            return Err(RejectReason::InvalidQuantity);
        }
        _ => {}
    }
    let buy_phase = host.phase == RoundPhase::Buy && !host.match_over;
    let in_buy_zone = match player.team {
        Team::Ct => host.map.can_buy_ct(player.pos),
        Team::T => host.map.can_buy_t(player.pos),
    };
    let slot_free = buy_item
        .weapon_slot()
        .is_none_or(|slot| !player.inventory.owns(slot));
    let conditions = BuyConditions {
        buy_phase,
        in_buy_zone,
        slot_free,
    };
    player
        .economy
        .validate(buy_item, conditions)
        .map_err(RejectReason::from)?;
    let total = u32::from(buy_item.price()).saturating_mul(u32::from(quantity));
    if u32::from(player.economy.money()) < total {
        return Err(RejectReason::InsufficientFunds);
    }
    Ok(buy_item)
}

/// Checks `RADIO`: the message id is one of the eight valid ids.
///
/// The rate limit (one message per [`RADIO_RATE_WINDOW_TICKS`]) is enforced by
/// [`Validator`] for every event type, including `Radio`.
pub fn check_radio(message: u8) -> Result<(), RejectReason> {
    if radio_message_valid(message) {
        Ok(())
    } else {
        Err(RejectReason::InvalidRadioMessage)
    }
}

#[cfg(test)]
mod fire_credit_tests {
    use super::*;

    #[test]
    fn early_shots_keep_the_schedule() {
        let interval = fire_interval_ticks(WeaponId::Ak47);
        let first = next_fire_credit(WeaponId::Ak47, 100, None);
        assert_eq!(first, 100);
        // Arrives early by the whole slack: charged to the tick it was due.
        let early = 100 + interval - FIRE_JITTER_TICKS;
        assert_eq!(
            next_fire_credit(WeaponId::Ak47, early, Some(first)),
            100 + interval
        );
        // A late shot restarts the schedule at its own tick.
        assert_eq!(next_fire_credit(WeaponId::Ak47, 500, Some(first)), 500);
    }
}
