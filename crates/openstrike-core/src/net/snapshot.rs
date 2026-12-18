// Copyright (c) 2026 OpenStrike Project
// snapshot.rs is part of OpenStrike.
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

//! `PKT_SNAPSHOT` codec, per-player history and 20 Hz send schedule
//! (`13b-3`, `multiplayer/04_SNAPSHOTS_PREDICCION.md`).
//!
//! The packet is one 15 B feedback header ([`SnapshotHeader`]) followed by
//! `N` player states of 31 B ([`PlayerState`]), so the application payload is
//! `15 + N * 31` bytes (15 / 46 / 170 / 325 B for `N = 0/1/5/10`). Every field
//! is encoded little-endian through [`Writer`] and decoded through the
//! bounds-checked [`Reader`]; no cast reads a struct from the wire and no
//! path of a decoder can panic on arbitrary bytes.
//!
//! The snapshot is sent by **unicast** on channel 1 (unreliable sequenced):
//! the world state is the same for every client, but the header carries each
//! recipient's own `lastInputTick` and that recipient's entry carries the
//! authoritative state at that tick. [`build_snapshot`] builds one packet per
//! recipient from the same [`PlayerState`] list and [`SnapshotHistory`].
//!
//! [`SnapshotHistory`] keeps the last [`SNAPSHOT_HISTORY_TICKS`] (128) ticks
//! of position, velocity and tick per player slot in fixed arrays. It is
//! allocated once at session creation and allocates nothing afterwards.
//! [`SnapshotScheduler`] turns the 64 Hz tick into the 20 Hz snapshot
//! accumulator (16 units of 1/320 s per snapshot, 5 units per tick). The
//! socket send itself belongs to `openstrike-net` (`send_realtime`).

// Whether an accessor is `const` is not part of the `13b-3` contract and the
// answer differs between nightlies, as in `fixed.rs` and `session.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;

use crate::game::rounds::RoundPhase;
use crate::math::Vec3;
use crate::net::protocol::{
    Reader, WireError, Writer, PKT_SNAPSHOT, SNAPSHOT_FLAG_RESERVED_MASK, SNAPSHOT_HEADER_LEN,
    SNAPSHOT_MAX_HP, SNAPSHOT_MAX_PLAYERS, SNAPSHOT_PLAYER_LEN,
};

/// Ticks kept in the authoritative history of one player (`06`).
pub const SNAPSHOT_HISTORY_TICKS: usize = 128;

/// Snapshot send frequency in hertz (`06`, `multiplayer/04` §1).
pub const SNAPSHOT_RATE_HZ: u32 = 20;

/// One 64 Hz tick in 1/320 s units: 5 units = 15.625 ms.
pub const SNAPSHOT_TICK_UNITS: u32 = 5;

/// One snapshot period (50 ms) in 1/320 s units: 16 units.
pub const SNAPSHOT_PERIOD_UNITS: u32 = 16;

/// Modulus of the history ring; kept in `u32` for the tick arithmetic.
const HISTORY_TICKS_U32: u32 = 128;

/// Why a snapshot or one of its fields was discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    /// The wire codec failed (`Truncated`, `InvalidType`, `TrailingBytes`).
    Wire(WireError),
    /// `num_jugadores` is above 10 or too many states were supplied.
    TooManyPlayers,
    /// A player `id` is outside the slot range 0–9.
    SlotOutOfRange,
    /// Two player states use the same slot.
    DuplicateSlot,
    /// The states are not in strictly ascending slot order.
    OutOfOrder,
    /// A position or velocity component is NaN or infinite.
    NonFinite,
    /// `flags` has a reserved bit (4–7) set.
    ReservedBits,
    /// `hp` is above 100.
    InvalidHp,
    /// `fase` is not one of freeze, buy, active or post.
    UnknownPhase,
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(err) => write!(f, "malformed snapshot: {err}"),
            Self::TooManyPlayers => f.write_str("snapshot has more than 10 players"),
            Self::SlotOutOfRange => f.write_str("snapshot player slot is out of range"),
            Self::DuplicateSlot => f.write_str("snapshot repeats a player slot"),
            Self::OutOfOrder => f.write_str("snapshot players are not ordered by slot"),
            Self::NonFinite => f.write_str("snapshot position or velocity is not finite"),
            Self::ReservedBits => f.write_str("snapshot reserved flag bits are set"),
            Self::InvalidHp => f.write_str("snapshot hp is above 100"),
            Self::UnknownPhase => f.write_str("unknown snapshot round phase"),
        }
    }
}

impl std::error::Error for SnapshotError {}

impl From<WireError> for SnapshotError {
    fn from(err: WireError) -> Self {
        Self::Wire(err)
    }
}

/// Round phase carried by the `fase` byte of the snapshot header.
///
/// Wire values follow the order of `multiplayer/04` §2: freeze 0, buy 1,
/// active 2, post 3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SnapshotPhase {
    /// Freeze time before the round.
    #[default]
    Freeze = 0,
    /// Buy window.
    Buy = 1,
    /// Live round.
    Active = 2,
    /// Post-round result.
    Post = 3,
}

impl SnapshotPhase {
    /// The wire value of this phase.
    #[inline]
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Parses a wire value; an unknown byte is `None`.
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Freeze),
            1 => Some(Self::Buy),
            2 => Some(Self::Active),
            3 => Some(Self::Post),
            _ => None,
        }
    }

    /// Maps a round phase of `10a` to its wire value.
    #[must_use]
    pub const fn from_round_phase(phase: RoundPhase) -> Self {
        match phase {
            RoundPhase::Freeze => Self::Freeze,
            RoundPhase::Buy => Self::Buy,
            RoundPhase::Active => Self::Active,
            RoundPhase::Post => Self::Post,
        }
    }
}

/// 15 B feedback header of `PKT_SNAPSHOT` (`multiplayer/04` §2).
///
/// Field order: `tipo` (1), `num_jugadores` (1), `ronda` (2), `tick_servidor`
/// (4), `fase` (1), `score_ct` (1), `score_t` (1), `lastInputTick` (4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotHeader {
    /// Included players, 0–10.
    pub num_players: u8,
    /// Round number.
    pub round: u16,
    /// Tick at which the snapshot was built.
    pub server_tick: u32,
    /// Round phase.
    pub phase: SnapshotPhase,
    /// Rounds won by CT.
    pub score_ct: u8,
    /// Rounds won by T.
    pub score_t: u8,
    /// Last `InputCmd.tick` applied for the recipient; 0 when none.
    pub last_input_tick: u32,
}

impl SnapshotHeader {
    /// Wire size of the header: 15 bytes.
    pub const WIRE_SIZE: usize = SNAPSHOT_HEADER_LEN;

    /// Checks that `num_players` is in `0..=10`.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError::TooManyPlayers`] when `num_players > 10`.
    pub fn validate(&self) -> Result<(), SnapshotError> {
        if usize::from(self.num_players) > SNAPSHOT_MAX_PLAYERS {
            return Err(SnapshotError::TooManyPlayers);
        }
        Ok(())
    }

    /// Encodes the 15 B header into `out` and returns the bytes written.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError::Truncated`](SnapshotError::Wire) when `out` is
    /// shorter than 15 bytes and [`SnapshotError::TooManyPlayers`] when
    /// `num_players > 10`.
    pub fn encode_into(&self, out: &mut [u8]) -> Result<usize, SnapshotError> {
        self.validate()?;
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)?;
        Ok(writer.written())
    }

    /// Decodes a header that must be exactly 15 B long.
    ///
    /// # Errors
    ///
    /// Returns a [`SnapshotError`] on a short buffer, a wrong type byte, an
    /// unknown phase, `num_players > 10` or trailing bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, SnapshotError> {
        let mut reader = Reader::new(bytes);
        let header = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(header)
    }

    fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), SnapshotError> {
        writer.u8(PKT_SNAPSHOT)?;
        writer.u8(self.num_players)?;
        writer.u16(self.round)?;
        writer.u32(self.server_tick)?;
        writer.u8(self.phase.as_u8())?;
        writer.u8(self.score_ct)?;
        writer.u8(self.score_t)?;
        writer.u32(self.last_input_tick)?;
        Ok(())
    }

    fn read_from(reader: &mut Reader<'_>) -> Result<Self, SnapshotError> {
        if reader.u8()? != PKT_SNAPSHOT {
            return Err(SnapshotError::Wire(WireError::InvalidType));
        }
        let num_players = reader.u8()?;
        if usize::from(num_players) > SNAPSHOT_MAX_PLAYERS {
            return Err(SnapshotError::TooManyPlayers);
        }
        let round = reader.u16()?;
        let server_tick = reader.u32()?;
        Ok(Self {
            num_players,
            round,
            server_tick,
            phase: SnapshotPhase::from_u8(reader.u8()?).ok_or(SnapshotError::UnknownPhase)?,
            score_ct: reader.u8()?,
            score_t: reader.u8()?,
            last_input_tick: reader.u32()?,
        })
    }
}

/// One player state of `PKT_SNAPSHOT`: 31 B serialized (D-15).
///
/// Offsets (`multiplayer/04` §3): `id` 0, `pos` 1–12, `vel` 13–24, `yaw`
/// 25–26, `pitch` 27–28, `hp` 29, `flags` 30. The struct in memory is larger
/// than 31 B because of alignment; the network layout is written field by
/// field at these offsets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerState {
    /// Player slot, 0–9.
    pub id: u8,
    /// World position in units.
    pub pos: Vec3,
    /// Velocity in units per second.
    pub vel: Vec3,
    /// Yaw in degrees ×100.
    pub yaw: i16,
    /// Pitch in degrees ×100.
    pub pitch: i16,
    /// Health points, 0–100.
    pub hp: u8,
    /// Status bits (`SNAPSHOT_FLAG_*`); bits 4–7 reserved at 0.
    pub flags: u8,
}

impl PlayerState {
    /// Wire size of one player state: 31 bytes.
    pub const WIRE_SIZE: usize = SNAPSHOT_PLAYER_LEN;

    /// A zeroed state of slot `id`.
    pub const ZERO: Self = Self {
        id: 0,
        pos: Vec3::ZERO,
        vel: Vec3::ZERO,
        yaw: 0,
        pitch: 0,
        hp: 0,
        flags: 0,
    };

    /// Validates slot, finite pos/vel, hp and reserved flag bits.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError::SlotOutOfRange`], [`SnapshotError::NonFinite`],
    /// [`SnapshotError::InvalidHp`] or [`SnapshotError::ReservedBits`].
    pub fn validate(&self) -> Result<(), SnapshotError> {
        if usize::from(self.id) >= SNAPSHOT_MAX_PLAYERS {
            return Err(SnapshotError::SlotOutOfRange);
        }
        if !vec3_finite(self.pos) || !vec3_finite(self.vel) {
            return Err(SnapshotError::NonFinite);
        }
        if self.hp > SNAPSHOT_MAX_HP {
            return Err(SnapshotError::InvalidHp);
        }
        if self.flags & SNAPSHOT_FLAG_RESERVED_MASK != 0 {
            return Err(SnapshotError::ReservedBits);
        }
        Ok(())
    }

    /// Encodes the 31 B state (no type byte) into `out`.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError::Truncated`](SnapshotError::Wire) when `out` is
    /// shorter than 31 bytes and the validation errors of [`Self::validate`].
    pub fn encode_into(&self, out: &mut [u8]) -> Result<usize, SnapshotError> {
        self.validate()?;
        let mut writer = Writer::new(out);
        self.write_to(&mut writer)?;
        Ok(writer.written())
    }

    /// Decodes a bare 31 B player state (no type byte).
    ///
    /// # Errors
    ///
    /// Returns a [`SnapshotError`] on a short buffer, validation failure or
    /// trailing bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, SnapshotError> {
        let mut reader = Reader::new(bytes);
        let state = Self::read_from(&mut reader)?;
        reader.finish()?;
        Ok(state)
    }

    fn write_to(&self, writer: &mut Writer<'_>) -> Result<(), SnapshotError> {
        writer.u8(self.id)?;
        writer.f32(self.pos.x)?;
        writer.f32(self.pos.y)?;
        writer.f32(self.pos.z)?;
        writer.f32(self.vel.x)?;
        writer.f32(self.vel.y)?;
        writer.f32(self.vel.z)?;
        writer.i16(self.yaw)?;
        writer.i16(self.pitch)?;
        writer.u8(self.hp)?;
        writer.u8(self.flags)?;
        Ok(())
    }

    fn read_from(reader: &mut Reader<'_>) -> Result<Self, SnapshotError> {
        let state = Self {
            id: reader.u8()?,
            pos: Vec3::new(reader.f32()?, reader.f32()?, reader.f32()?),
            vel: Vec3::new(reader.f32()?, reader.f32()?, reader.f32()?),
            yaw: reader.i16()?,
            pitch: reader.i16()?,
            hp: reader.u8()?,
            flags: reader.u8()?,
        };
        state.validate()?;
        Ok(state)
    }
}

/// One complete `PKT_SNAPSHOT` packet: the 15 B header plus up to 10 states.
///
/// Only the first `header.num_players` entries of `players` are meaningful;
/// the rest are kept zeroed so two equal snapshots compare equal and nothing
/// leaks from a previous packet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapshot {
    /// Feedback header.
    pub header: SnapshotHeader,
    /// Player states in ascending slot order; the first `num_players` are used.
    pub players: [PlayerState; SNAPSHOT_MAX_PLAYERS],
}

impl Snapshot {
    /// Application payload length for `num_players` states: `15 + N * 31`.
    #[must_use]
    pub fn encoded_len(num_players: u8) -> usize {
        SNAPSHOT_HEADER_LEN + usize::from(num_players) * SNAPSHOT_PLAYER_LEN
    }

    /// Encoded application payload length of this snapshot.
    #[must_use]
    pub fn payload_len(&self) -> usize {
        Self::encoded_len(self.header.num_players)
    }

    /// State at position `index` when it is below `num_players`.
    #[must_use]
    pub fn player(&self, index: usize) -> Option<&PlayerState> {
        if index >= usize::from(self.header.num_players) {
            return None;
        }
        self.players.get(index)
    }

    /// Validates the header and every included state, including the strict
    /// ascending slot order.
    ///
    /// # Errors
    ///
    /// Returns the first [`SnapshotError`] of the header or of a state;
    /// [`SnapshotError::DuplicateSlot`] on a repeated slot and
    /// [`SnapshotError::OutOfOrder`] on a descending slot.
    pub fn validate(&self) -> Result<(), SnapshotError> {
        self.header.validate()?;
        let count = usize::from(self.header.num_players);
        let mut previous: Option<u8> = None;
        for index in 0..count {
            let state = self
                .players
                .get(index)
                .ok_or(SnapshotError::TooManyPlayers)?;
            state.validate()?;
            if let Some(last) = previous {
                if state.id == last {
                    return Err(SnapshotError::DuplicateSlot);
                }
                if state.id < last {
                    return Err(SnapshotError::OutOfOrder);
                }
            }
            previous = Some(state.id);
        }
        Ok(())
    }

    /// Encodes the complete packet (type byte + header + states) into `out`.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError::Truncated`](SnapshotError::Wire) when `out` is
    /// too short and the validation errors of [`Self::validate`].
    pub fn encode_into(&self, out: &mut [u8]) -> Result<usize, SnapshotError> {
        self.validate()?;
        let mut writer = Writer::new(out);
        self.header.write_to(&mut writer)?;
        for index in 0..usize::from(self.header.num_players) {
            let state = self
                .players
                .get(index)
                .ok_or(SnapshotError::TooManyPlayers)?;
            state.write_to(&mut writer)?;
        }
        Ok(writer.written())
    }

    /// Decodes a complete `PKT_SNAPSHOT` packet; `N` comes from the header.
    ///
    /// # Errors
    ///
    /// Returns a [`SnapshotError`] on a short buffer, a wrong type byte,
    /// `num_players > 10`, an invalid state (slot, NaN/Inf, flags, hp), a
    /// duplicate or out-of-order slot, an unknown phase or trailing bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, SnapshotError> {
        let mut reader = Reader::new(bytes);
        let header = SnapshotHeader::read_from(&mut reader)?;
        let count = usize::from(header.num_players);
        let mut players = [PlayerState::ZERO; SNAPSHOT_MAX_PLAYERS];
        let mut previous: Option<u8> = None;
        for index in 0..count {
            let state = PlayerState::read_from(&mut reader)?;
            if let Some(last) = previous {
                if state.id == last {
                    return Err(SnapshotError::DuplicateSlot);
                }
                if state.id < last {
                    return Err(SnapshotError::OutOfOrder);
                }
            }
            if let Some(slot) = players.get_mut(index) {
                *slot = state;
            }
            previous = Some(state.id);
        }
        reader.finish()?;
        Ok(Self { header, players })
    }
}

/// One entry of the authoritative history: tick, position and velocity.
///
/// Size in memory is 28 B: `tick` 4 B + `pos` 12 B + `vel` 12 B.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HistoryEntry {
    /// Server tick of this state.
    pub tick: u32,
    /// Authoritative position at `tick`.
    pub pos: Vec3,
    /// Authoritative velocity at `tick`.
    pub vel: Vec3,
}

impl HistoryEntry {
    /// Size of one entry: 28 bytes (4 + 12 + 12).
    pub const SIZE: usize = 28;

    const ZERO: Self = Self {
        tick: 0,
        pos: Vec3::ZERO,
        vel: Vec3::ZERO,
    };
}

/// Fixed 128-tick authoritative history of every player slot.
///
/// The entry table is `10 * 128 * 28 = 35,840 B`; a 10 × 128-bit validity
/// mask adds 160 B, so the struct is 36,000 B and must be created at session
/// creation, never per frame.
#[derive(Clone, Debug)]
pub struct SnapshotHistory {
    entries: [[HistoryEntry; SNAPSHOT_HISTORY_TICKS]; SNAPSHOT_MAX_PLAYERS],
    valid: [u128; SNAPSHOT_MAX_PLAYERS],
}

impl Default for SnapshotHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl SnapshotHistory {
    /// Entry table bytes: `10 * 128 * 28 = 35,840 B`.
    pub const BYTES: usize = SNAPSHOT_MAX_PLAYERS * SNAPSHOT_HISTORY_TICKS * HistoryEntry::SIZE;

    /// Creates an empty history; the whole table is initialized up front.
    // The fixed 36 KB table is created once at session creation, never in the
    // loop; the heap alternative of this lint is forbidden by the no-alloc rule.
    #[allow(clippy::large_stack_arrays)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: [[HistoryEntry::ZERO; SNAPSHOT_HISTORY_TICKS]; SNAPSHOT_MAX_PLAYERS],
            valid: [0; SNAPSHOT_MAX_PLAYERS],
        }
    }

    /// Records `pos` and `vel` of `slot` at `tick`, overwriting the entry
    /// 128 ticks older. Returns `false` for an invalid slot or a non-finite
    /// position/velocity, leaving the history unchanged.
    pub fn record(&mut self, slot: u8, tick: u32, pos: Vec3, vel: Vec3) -> bool {
        if usize::from(slot) >= SNAPSHOT_MAX_PLAYERS || !vec3_finite(pos) || !vec3_finite(vel) {
            return false;
        }
        let index = history_index(tick);
        let Some(entry) = self
            .entries
            .get_mut(usize::from(slot))
            .and_then(|player| player.get_mut(index))
        else {
            return false;
        };
        *entry = HistoryEntry { tick, pos, vel };
        let mask = 1_u128 << index;
        if let Some(bits) = self.valid.get_mut(usize::from(slot)) {
            *bits |= mask;
        }
        true
    }

    /// Looks up the entry of `slot` whose stored tick equals `tick`.
    ///
    /// Returns `None` when the slot is invalid, that tick was overwritten or
    /// never recorded.
    #[must_use]
    pub fn lookup(&self, slot: u8, tick: u32) -> Option<HistoryEntry> {
        let index = history_index(tick);
        let bits = *self.valid.get(usize::from(slot))?;
        if (bits >> index) & 1 == 0 {
            return None;
        }
        let entry = *self.entries.get(usize::from(slot))?.get(index)?;
        if entry.tick == tick {
            Some(entry)
        } else {
            None
        }
    }

    /// Invalidates every entry of `slot` (called when a player leaves).
    pub fn clear_slot(&mut self, slot: u8) {
        if let Some(bits) = self.valid.get_mut(usize::from(slot)) {
            *bits = 0;
        }
    }
}

/// Builds the snapshot of one recipient.
///
/// `states` are the current authoritative states at `header.server_tick`.
/// They are validated, sorted by ascending slot (at most 10) and the header
/// gets `num_players = states.len()`. When `header.last_input_tick` is not 0
/// and not a future tick relative to `server_tick`, the entry of
/// `recipient_slot` carries the recorded position and velocity at
/// `last_input_tick` instead of the current state; without a recorded entry
/// the current state is kept.
///
/// # Errors
///
/// Returns [`SnapshotError::TooManyPlayers`], [`SnapshotError::DuplicateSlot`]
/// or the validation error of a state.
pub fn build_snapshot(
    header: SnapshotHeader,
    states: &[PlayerState],
    history: &SnapshotHistory,
    recipient_slot: u8,
) -> Result<Snapshot, SnapshotError> {
    if states.len() > SNAPSHOT_MAX_PLAYERS {
        return Err(SnapshotError::TooManyPlayers);
    }
    let mut ordered = [PlayerState::ZERO; SNAPSHOT_MAX_PLAYERS];
    let mut count = 0_usize;
    for state in states {
        state.validate()?;
        let duplicate = ordered
            .get(..count)
            .is_some_and(|used| used.iter().any(|other| other.id == state.id));
        if duplicate {
            return Err(SnapshotError::DuplicateSlot);
        }
        let mut index = count;
        while index > 0 {
            let previous = ordered.get(index - 1).copied().unwrap_or(PlayerState::ZERO);
            if previous.id <= state.id {
                break;
            }
            if let Some(destination) = ordered.get_mut(index) {
                *destination = previous;
            }
            index -= 1;
        }
        if let Some(destination) = ordered.get_mut(index) {
            *destination = *state;
        }
        count += 1;
    }

    let last_input_tick = header.last_input_tick;
    let future = last_input_tick
        .wrapping_sub(header.server_tick)
        .cast_signed()
        > 0;
    let historic = if last_input_tick != 0 && !future {
        history.lookup(recipient_slot, last_input_tick)
    } else {
        None
    };
    if let (Some(entry), Some(target)) = (
        historic,
        ordered
            .get_mut(..count)
            .and_then(|used| used.iter_mut().find(|state| state.id == recipient_slot)),
    ) {
        target.pos = entry.pos;
        target.vel = entry.vel;
    }

    let mut snapshot_header = header;
    snapshot_header.num_players = u8::try_from(count).map_err(|_| SnapshotError::TooManyPlayers)?;
    Ok(Snapshot {
        header: snapshot_header,
        players: ordered,
    })
}

/// 20 Hz snapshot schedule over the 64 Hz tick accumulator.
///
/// Every tick adds [`SNAPSHOT_TICK_UNITS`] (5) to the accumulator; reaching
/// [`SNAPSHOT_PERIOD_UNITS`] (16) emits one snapshot and subtracts the period.
/// 64 ticks therefore emit exactly 20 snapshots with no drift.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SnapshotScheduler {
    accumulator: u32,
}

impl SnapshotScheduler {
    /// Creates a scheduler with an empty accumulator.
    #[must_use]
    pub const fn new() -> Self {
        Self { accumulator: 0 }
    }

    /// Clears the accumulator (called at match or connection start).
    pub fn reset(&mut self) {
        self.accumulator = 0;
    }

    /// Advances one 64 Hz tick; `true` means a snapshot is due.
    pub fn tick(&mut self) -> bool {
        self.accumulator = self.accumulator.saturating_add(SNAPSHOT_TICK_UNITS);
        if self.accumulator >= SNAPSHOT_PERIOD_UNITS {
            self.accumulator -= SNAPSHOT_PERIOD_UNITS;
            true
        } else {
            false
        }
    }

    /// Current accumulator value in 1/320 s units (`0..16`).
    #[must_use]
    pub const fn accumulator(&self) -> u32 {
        self.accumulator
    }
}

#[inline]
fn vec3_finite(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

#[inline]
fn history_index(tick: u32) -> usize {
    usize::try_from(tick % HISTORY_TICKS_U32).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_map_to_the_documented_wire_values() {
        assert_eq!(SnapshotPhase::Freeze.as_u8(), 0);
        assert_eq!(SnapshotPhase::Buy.as_u8(), 1);
        assert_eq!(SnapshotPhase::Active.as_u8(), 2);
        assert_eq!(SnapshotPhase::Post.as_u8(), 3);
        for phase in [
            SnapshotPhase::Freeze,
            SnapshotPhase::Buy,
            SnapshotPhase::Active,
            SnapshotPhase::Post,
        ] {
            assert_eq!(SnapshotPhase::from_u8(phase.as_u8()), Some(phase));
        }
        assert_eq!(SnapshotPhase::from_u8(4), None);
        assert_eq!(
            SnapshotPhase::from_round_phase(RoundPhase::Active),
            SnapshotPhase::Active
        );
        assert_eq!(SnapshotPhase::default(), SnapshotPhase::Freeze);
    }

    #[test]
    fn scheduler_emits_twenty_snapshots_every_sixty_four_ticks() {
        let mut scheduler = SnapshotScheduler::default();
        assert_eq!(scheduler.accumulator(), 0);
        let mut emitted = 0_u32;
        for _ in 0..64 {
            if scheduler.tick() {
                emitted += 1;
            }
            assert!(scheduler.accumulator() < SNAPSHOT_PERIOD_UNITS);
        }
        assert_eq!(emitted, 20);
        assert_eq!(SNAPSHOT_RATE_HZ, 20);
        scheduler.reset();
        assert_eq!(scheduler.accumulator(), 0);
    }

    #[test]
    fn error_displays_and_converts_from_wire_errors() {
        let wrapped: SnapshotError = WireError::InvalidType.into();
        assert_eq!(wrapped, SnapshotError::Wire(WireError::InvalidType));
        assert!(wrapped.to_string().contains("malformed snapshot"));
        assert_eq!(
            SnapshotError::TooManyPlayers.to_string(),
            "snapshot has more than 10 players"
        );
        assert_eq!(
            SnapshotError::ReservedBits.to_string(),
            "snapshot reserved flag bits are set"
        );
    }
}
