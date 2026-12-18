// Copyright (c) 2026 OpenStrike Project
// events.rs is part of OpenStrike.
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

//! `PKT_EVENTO` codec, sequence counter and 64-event deduplication window
//! (`13d-1`, `multiplayer/03_INPUT_Y_EVENTOS.md` §6–7).
//!
//! The packet is an 8 B header (`tipo`, `seq`, `tick_cliente`, `evento`)
//! followed by the payload of its event (0–5 B), so the largest packet is
//! 13 B. It travels on channel 0 with the reliable packet mode
//! ([`EVENT_CHANNEL`]). Every field is encoded little-endian through
//! [`Writer`] and decoded through the bounds-checked [`Reader`]; no cast reads
//! a struct from the wire and no path of a decoder can panic on arbitrary
//! bytes.
//!
//! The payload table carries only intent (weapon id, slot, angles, item,
//! message): there is no position and no client-computed damage. An unknown
//! `evento` byte is [`EventError::UnknownEvent`], never a default.
//!
//! [`EventSeq`] is the per-player, per-session sender counter (from 0,
//! wrapping at `u16::MAX`). [`EventWindows`] is the defensive receiver: one
//! fixed 64-bit bitmap per player slot, where bit 0 is the highest accepted
//! `seq` and bit `k` is `highest - k`. A duplicate inside the window is
//! discarded, an old `seq` outside it is discarded as late, and an event
//! whose `tick_cliente` is outside the 128-tick window around the host tick
//! is discarded without replay (`D-24`). Nothing here allocates.

// Whether an accessor is `const` differs between nightlies, as in `fixed.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::cmp::Ordering;
use core::fmt;

use crate::net::protocol::{
    Reader, WireError, Writer, EVENT_BUY, EVENT_BUY_LEN, EVENT_CHANNEL, EVENT_DEFUSE,
    EVENT_DEFUSE_LEN, EVENT_FIRE, EVENT_FIRE_LEN, EVENT_GRENADE, EVENT_GRENADE_LEN,
    EVENT_HEADER_LEN, EVENT_PLANT, EVENT_PLANT_LEN, EVENT_RADIO, EVENT_RADIO_LEN, EVENT_RELOAD,
    EVENT_RELOAD_LEN, EVENT_SWITCH, EVENT_SWITCH_LEN, PKT_EVENTO,
};
use crate::net::session::{HOST_SLOT, MAX_PLAYERS};

/// Number of events in the deduplication window of one player.
pub const EVENT_WINDOW: u32 = 64;

/// Maximum distance in ticks between `tick_cliente` and the host tick; an
/// event outside the window is discarded without replay (`D-24`).
pub const EVENT_TICK_WINDOW: i32 = 128;

/// Payload length in bytes of an `evento` value, or `None` if unknown.
#[must_use]
pub const fn payload_len(event: u8) -> Option<usize> {
    match event {
        EVENT_FIRE => Some(EVENT_FIRE_LEN),
        EVENT_RELOAD => Some(EVENT_RELOAD_LEN),
        EVENT_SWITCH => Some(EVENT_SWITCH_LEN),
        EVENT_GRENADE => Some(EVENT_GRENADE_LEN),
        EVENT_PLANT => Some(EVENT_PLANT_LEN),
        EVENT_DEFUSE => Some(EVENT_DEFUSE_LEN),
        EVENT_BUY => Some(EVENT_BUY_LEN),
        EVENT_RADIO => Some(EVENT_RADIO_LEN),
        _ => None,
    }
}

/// Why a `PKT_EVENTO` packet or event was refused by the codec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventError {
    /// The wire codec failed (`Truncated`, `InvalidType`, `TrailingBytes`).
    Wire(WireError),
    /// The `evento` byte is not one of 1–8.
    UnknownEvent(u8),
    /// The payload length does not match the event table.
    WrongLength {
        /// The `evento` byte of the packet.
        event: u8,
        /// Payload bytes required by the event table.
        expected: usize,
        /// Payload bytes present in the packet.
        actual: usize,
    },
}

impl fmt::Display for EventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(err) => write!(f, "malformed event packet: {err}"),
            Self::UnknownEvent(event) => write!(f, "unknown event type {event}"),
            Self::WrongLength {
                event,
                expected,
                actual,
            } => write!(
                f,
                "event {event} has {actual} payload bytes, expected {expected}"
            ),
        }
    }
}

impl std::error::Error for EventError {}

impl From<WireError> for EventError {
    fn from(err: WireError) -> Self {
        Self::Wire(err)
    }
}

/// Payload of one `PKT_EVENTO` event (`multiplayer/03_INPUT_Y_EVENTOS.md` §6).
///
/// Every variant carries intent only: no position and no client-computed
/// damage exists in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventPayload {
    /// `DISPARO` (1): weapon id and fire mode.
    Fire {
        /// Weapon id.
        weapon: u8,
        /// Fire mode.
        mode: u8,
    },
    /// `RECARGA` (2): no payload.
    Reload,
    /// `CAMBIO_ARMA` (3): weapon slot.
    Switch {
        /// Weapon slot.
        slot: u8,
    },
    /// `GRANADA` (4): grenade type and aim angles ×100.
    Grenade {
        /// Grenade type.
        grenade_type: u8,
        /// Yaw in degrees ×100.
        yaw: i16,
        /// Pitch in degrees ×100.
        pitch: i16,
    },
    /// `PLANTA` (5): no payload.
    Plant,
    /// `DEFUSE` (6): start flag.
    Defuse {
        /// `1` when the defuse starts, `0` when it stops.
        start: u8,
    },
    /// `COMPRA` (7): item id and quantity.
    Buy {
        /// Item id.
        item: u8,
        /// Quantity bought.
        quantity: u8,
    },
    /// `RADIO` (8): radio message id.
    Radio {
        /// Radio message id.
        message: u8,
    },
}

impl EventPayload {
    /// The `evento` wire byte of this payload.
    #[must_use]
    pub const fn event_id(&self) -> u8 {
        match self {
            Self::Fire { .. } => EVENT_FIRE,
            Self::Reload => EVENT_RELOAD,
            Self::Switch { .. } => EVENT_SWITCH,
            Self::Grenade { .. } => EVENT_GRENADE,
            Self::Plant => EVENT_PLANT,
            Self::Defuse { .. } => EVENT_DEFUSE,
            Self::Buy { .. } => EVENT_BUY,
            Self::Radio { .. } => EVENT_RADIO,
        }
    }

    /// Payload length in bytes, without the 8 B header.
    #[must_use]
    pub const fn wire_len(&self) -> usize {
        match self {
            Self::Fire { .. } => EVENT_FIRE_LEN,
            Self::Reload => EVENT_RELOAD_LEN,
            Self::Switch { .. } => EVENT_SWITCH_LEN,
            Self::Grenade { .. } => EVENT_GRENADE_LEN,
            Self::Plant => EVENT_PLANT_LEN,
            Self::Defuse { .. } => EVENT_DEFUSE_LEN,
            Self::Buy { .. } => EVENT_BUY_LEN,
            Self::Radio { .. } => EVENT_RADIO_LEN,
        }
    }
}

/// One `PKT_EVENTO` packet: 8 B header plus the payload of its event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// Per-player, per-session sequence number, from 0.
    pub seq: u16,
    /// Client simulation tick when the action happened.
    pub client_tick: u32,
    /// The discrete action.
    pub payload: EventPayload,
}

impl Event {
    /// Wire size of the header: 8 bytes.
    pub const HEADER_SIZE: usize = EVENT_HEADER_LEN;
    /// Largest packet size: 8 B header + 5 B `GRANADA` payload = 13 bytes.
    pub const MAX_SIZE: usize = EVENT_HEADER_LEN + EVENT_GRENADE_LEN;

    /// Builds an event.
    #[must_use]
    pub const fn new(seq: u16, client_tick: u32, payload: EventPayload) -> Self {
        Self {
            seq,
            client_tick,
            payload,
        }
    }

    /// Total wire length of this event: 8 B header + payload.
    #[must_use]
    pub const fn wire_len(&self) -> usize {
        EVENT_HEADER_LEN + self.payload.wire_len()
    }

    /// Channel of `PKT_EVENTO`: channel 0, reliable ordered.
    #[must_use]
    pub const fn channel(&self) -> u8 {
        EVENT_CHANNEL
    }

    /// Encodes the complete packet (type byte, header and payload) into `out`
    /// and returns the number of bytes written.
    ///
    /// # Errors
    ///
    /// Returns [`EventError::Wire`] with [`WireError::Truncated`] when `out`
    /// is shorter than [`Event::wire_len`].
    pub fn encode_into(&self, out: &mut [u8]) -> Result<usize, EventError> {
        let mut writer = Writer::new(out);
        writer.u8(PKT_EVENTO)?;
        writer.u16(self.seq)?;
        writer.u32(self.client_tick)?;
        writer.u8(self.payload.event_id())?;
        match self.payload {
            EventPayload::Fire { weapon, mode } => {
                writer.u8(weapon)?;
                writer.u8(mode)?;
            }
            EventPayload::Reload | EventPayload::Plant => {}
            EventPayload::Switch { slot } => writer.u8(slot)?,
            EventPayload::Grenade {
                grenade_type,
                yaw,
                pitch,
            } => {
                writer.u8(grenade_type)?;
                writer.i16(yaw)?;
                writer.i16(pitch)?;
            }
            EventPayload::Defuse { start } => writer.u8(start)?,
            EventPayload::Buy { item, quantity } => {
                writer.u8(item)?;
                writer.u8(quantity)?;
            }
            EventPayload::Radio { message } => writer.u8(message)?,
        }
        Ok(writer.written())
    }

    /// Decodes a complete `PKT_EVENTO` packet.
    ///
    /// # Errors
    ///
    /// Returns [`EventError::Wire`] on a short header, another packet type or
    /// trailing bytes, [`EventError::UnknownEvent`] on an `evento` byte
    /// outside 1–8 and [`EventError::WrongLength`] when the payload length
    /// does not match the event table.
    pub fn decode(bytes: &[u8]) -> Result<Self, EventError> {
        let mut reader = Reader::new(bytes);
        if reader.u8()? != PKT_EVENTO {
            return Err(EventError::Wire(WireError::InvalidType));
        }
        let seq = reader.u16()?;
        let client_tick = reader.u32()?;
        let event = reader.u8()?;
        let expected = payload_len(event).ok_or(EventError::UnknownEvent(event))?;
        let actual = reader.remaining();
        if actual != expected {
            return Err(EventError::WrongLength {
                event,
                expected,
                actual,
            });
        }
        let payload = match event {
            EVENT_FIRE => EventPayload::Fire {
                weapon: reader.u8()?,
                mode: reader.u8()?,
            },
            EVENT_RELOAD => EventPayload::Reload,
            EVENT_SWITCH => EventPayload::Switch { slot: reader.u8()? },
            EVENT_GRENADE => EventPayload::Grenade {
                grenade_type: reader.u8()?,
                yaw: reader.i16()?,
                pitch: reader.i16()?,
            },
            EVENT_PLANT => EventPayload::Plant,
            EVENT_DEFUSE => EventPayload::Defuse {
                start: reader.u8()?,
            },
            EVENT_BUY => EventPayload::Buy {
                item: reader.u8()?,
                quantity: reader.u8()?,
            },
            EVENT_RADIO => EventPayload::Radio {
                message: reader.u8()?,
            },
            _ => return Err(EventError::UnknownEvent(event)),
        };
        reader.finish()?;
        Ok(Self {
            seq,
            client_tick,
            payload,
        })
    }
}

/// Per-player, per-session `seq` counter of `PKT_EVENTO`, from 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventSeq {
    next: u16,
}

impl EventSeq {
    /// Creates a counter at 0.
    #[must_use]
    pub const fn new() -> Self {
        Self { next: 0 }
    }

    /// Returns the next sequence number and advances by one (wrapping at
    /// `u16::MAX`).
    pub fn next_seq(&mut self) -> u16 {
        let seq = self.next;
        self.next = self.next.wrapping_add(1);
        seq
    }

    /// The sequence number the next call to [`EventSeq::next_seq`] returns.
    #[must_use]
    pub const fn peek(&self) -> u16 {
        self.next
    }

    /// Restarts the counter at 0 (new session).
    pub fn reset(&mut self) {
        self.next = 0;
    }
}

/// Why a received `PKT_EVENTO` packet or event was discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventReject {
    /// The packet failed the codec (wire error, unknown event, wrong length).
    Malformed(EventError),
    /// A packet for the host slot 0 came through the network path.
    HostSlot,
    /// The slot is above the last player slot.
    UnknownPlayer,
    /// `tick_cliente` is outside the 128-tick window around the host tick.
    TickOutOfWindow,
    /// The `seq` was already seen inside the 64-event window.
    Duplicate,
    /// The `seq` is older than the 64-event window.
    Late,
}

impl fmt::Display for EventReject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(err) => write!(f, "malformed event packet: {err}"),
            Self::HostSlot => f.write_str("event packet for the host slot"),
            Self::UnknownPlayer => f.write_str("event packet for an unknown slot"),
            Self::TickOutOfWindow => f.write_str("event tick outside the 128-tick window"),
            Self::Duplicate => f.write_str("duplicate event sequence"),
            Self::Late => f.write_str("late event sequence"),
        }
    }
}

impl std::error::Error for EventReject {}

/// Discard and acceptance counters of one player slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventCounters {
    /// Events accepted and passed to the host.
    pub accepted: u32,
    /// Packets that failed the wire codec.
    pub malformed: u32,
    /// Packets with an unknown `evento` byte.
    pub unknown_event: u32,
    /// Packets whose payload length does not match the event table.
    pub wrong_length: u32,
    /// Events whose `tick_cliente` is outside the 128-tick window.
    pub tick_out_of_window: u32,
    /// Events whose `seq` was already seen inside the window.
    pub duplicate: u32,
    /// Events whose `seq` is older than the window.
    pub late: u32,
}

#[derive(Clone, Copy, Debug)]
struct PlayerWindow {
    highest: u16,
    seen: u64,
    has_seen: bool,
    counters: EventCounters,
}

impl PlayerWindow {
    fn new() -> Self {
        Self {
            highest: 0,
            seen: 0,
            has_seen: false,
            counters: EventCounters::default(),
        }
    }
}

/// Fixed 64-event deduplication windows of the 10 player slots.
#[derive(Clone, Debug)]
pub struct EventWindows {
    players: [PlayerWindow; MAX_PLAYERS],
    host_slot_rejects: u32,
    unknown_slot_rejects: u32,
}

impl Default for EventWindows {
    fn default() -> Self {
        Self::new()
    }
}

impl EventWindows {
    /// Creates empty windows for every player slot.
    #[must_use]
    pub fn new() -> Self {
        Self {
            players: core::array::from_fn(|_| PlayerWindow::new()),
            host_slot_rejects: 0,
            unknown_slot_rejects: 0,
        }
    }

    /// Decodes, validates and deduplicates one received `PKT_EVENTO` packet
    /// for remote player `slot` (1–9).
    ///
    /// # Errors
    ///
    /// Returns [`EventReject`] with the discard reason; the discard is also
    /// counted.
    pub fn receive_packet(
        &mut self,
        slot: u8,
        packet: &[u8],
        host_tick: u32,
    ) -> Result<Event, EventReject> {
        let index = self.slot_index(slot)?;
        match Event::decode(packet) {
            Ok(event) => {
                self.accept_event(index, event, host_tick)?;
                Ok(event)
            }
            Err(err) => {
                if let Some(player) = self.players.get_mut(index) {
                    match err {
                        EventError::Wire(_) => {
                            player.counters.malformed = player.counters.malformed.saturating_add(1);
                        }
                        EventError::UnknownEvent(_) => {
                            player.counters.unknown_event =
                                player.counters.unknown_event.saturating_add(1);
                        }
                        EventError::WrongLength { .. } => {
                            player.counters.wrong_length =
                                player.counters.wrong_length.saturating_add(1);
                        }
                    }
                }
                Err(EventReject::Malformed(err))
            }
        }
    }

    /// Validates and deduplicates an already decoded event for remote player
    /// `slot` (1–9).
    ///
    /// # Errors
    ///
    /// Returns [`EventReject`] with the discard reason; the discard is also
    /// counted.
    pub fn receive_event(
        &mut self,
        slot: u8,
        event: Event,
        host_tick: u32,
    ) -> Result<(), EventReject> {
        let index = self.slot_index(slot)?;
        self.accept_event(index, event, host_tick)
    }

    fn accept_event(
        &mut self,
        index: usize,
        event: Event,
        host_tick: u32,
    ) -> Result<(), EventReject> {
        let Some(player) = self.players.get_mut(index) else {
            return Err(EventReject::UnknownPlayer);
        };
        let tick_diff = event.client_tick.wrapping_sub(host_tick).cast_signed();
        if !(-EVENT_TICK_WINDOW..=EVENT_TICK_WINDOW).contains(&tick_diff) {
            player.counters.tick_out_of_window =
                player.counters.tick_out_of_window.saturating_add(1);
            return Err(EventReject::TickOutOfWindow);
        }
        if player.has_seen {
            let diff = event.seq.wrapping_sub(player.highest).cast_signed();
            match diff.cmp(&0) {
                Ordering::Greater => {
                    let shift = u32::from(diff.cast_unsigned());
                    if shift >= EVENT_WINDOW {
                        player.seen = 1;
                    } else {
                        player.seen = (player.seen << shift) | 1;
                    }
                    player.highest = event.seq;
                }
                Ordering::Equal => {
                    player.counters.duplicate = player.counters.duplicate.saturating_add(1);
                    return Err(EventReject::Duplicate);
                }
                Ordering::Less => {
                    let age = (-i32::from(diff)).cast_unsigned();
                    if age >= EVENT_WINDOW {
                        player.counters.late = player.counters.late.saturating_add(1);
                        return Err(EventReject::Late);
                    }
                    let mask = 1_u64 << age;
                    if player.seen & mask != 0 {
                        player.counters.duplicate = player.counters.duplicate.saturating_add(1);
                        return Err(EventReject::Duplicate);
                    }
                    player.seen |= mask;
                }
            }
        } else {
            player.has_seen = true;
            player.highest = event.seq;
            player.seen = 1;
        }
        player.counters.accepted = player.counters.accepted.saturating_add(1);
        Ok(())
    }

    /// Highest accepted `seq` of `slot`, or `None` when no event was accepted.
    #[must_use]
    pub fn highest_seq(&self, slot: u8) -> Option<u16> {
        self.players
            .get(usize::from(slot))
            .filter(|player| player.has_seen)
            .map(|player| player.highest)
    }

    /// Discard and acceptance counters of `slot`, or `None` for an invalid
    /// slot.
    #[must_use]
    pub fn counters(&self, slot: u8) -> Option<EventCounters> {
        self.players
            .get(usize::from(slot))
            .map(|player| player.counters)
    }

    /// Packets rejected for the host slot 0.
    #[must_use]
    pub const fn host_slot_rejects(&self) -> u32 {
        self.host_slot_rejects
    }

    /// Packets rejected for a slot above the last player slot.
    #[must_use]
    pub const fn unknown_slot_rejects(&self) -> u32 {
        self.unknown_slot_rejects
    }

    /// Clears the window and counters of `slot` (called when a player leaves
    /// and its slot is reused; the new session restarts `seq` at 0).
    pub fn remove_player(&mut self, slot: u8) {
        if let Some(player) = self.players.get_mut(usize::from(slot)) {
            *player = PlayerWindow::new();
        }
    }

    fn slot_index(&mut self, slot: u8) -> Result<usize, EventReject> {
        if slot == HOST_SLOT {
            self.host_slot_rejects = self.host_slot_rejects.saturating_add(1);
            return Err(EventReject::HostSlot);
        }
        if usize::from(slot) >= MAX_PLAYERS {
            self.unknown_slot_rejects = self.unknown_slot_rejects.saturating_add(1);
            return Err(EventReject::UnknownPlayer);
        }
        Ok(usize::from(slot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_lengths_match_the_event_table() {
        assert_eq!(EVENT_HEADER_LEN, 8);
        assert_eq!(Event::HEADER_SIZE, 8);
        assert_eq!(Event::MAX_SIZE, 13);
        assert_eq!(payload_len(EVENT_FIRE), Some(2));
        assert_eq!(payload_len(EVENT_RELOAD), Some(0));
        assert_eq!(payload_len(EVENT_SWITCH), Some(1));
        assert_eq!(payload_len(EVENT_GRENADE), Some(5));
        assert_eq!(payload_len(EVENT_PLANT), Some(0));
        assert_eq!(payload_len(EVENT_DEFUSE), Some(1));
        assert_eq!(payload_len(EVENT_BUY), Some(2));
        assert_eq!(payload_len(EVENT_RADIO), Some(1));
        assert_eq!(payload_len(0), None);
        assert_eq!(payload_len(9), None);
        assert_eq!(payload_len(255), None);
    }

    #[test]
    fn sequence_counter_starts_at_zero_and_wraps() {
        let mut seq = EventSeq::new();
        assert_eq!(seq.peek(), 0);
        assert_eq!(seq.next_seq(), 0);
        assert_eq!(seq.next_seq(), 1);
        assert_eq!(seq.peek(), 2);
        seq.reset();
        assert_eq!(seq.next_seq(), 0);
        let mut near_wrap = EventSeq::default();
        for _ in 0..=u16::MAX {
            let _ = near_wrap.next_seq();
        }
        assert_eq!(near_wrap.peek(), 0);
        assert_eq!(near_wrap.next_seq(), 0);
    }

    #[test]
    fn window_shifts_and_marks_out_of_order_sequences() {
        let mut windows = EventWindows::new();
        let event = |seq: u16| Event::new(seq, 100, EventPayload::Reload);
        assert_eq!(windows.receive_event(1, event(5), 100), Ok(()));
        assert_eq!(windows.highest_seq(1), Some(5));
        // Out of order but inside the window: accepted once.
        assert_eq!(windows.receive_event(1, event(3), 100), Ok(()));
        assert_eq!(
            windows.receive_event(1, event(3), 100),
            Err(EventReject::Duplicate)
        );
        // A new highest shifts the bitmap: 3 is now age 3, still a duplicate.
        assert_eq!(windows.receive_event(1, event(6), 100), Ok(()));
        assert_eq!(
            windows.receive_event(1, event(3), 100),
            Err(EventReject::Duplicate)
        );
        assert_eq!(windows.highest_seq(1), Some(6));
        let counters = windows.counters(1).expect("slot 1");
        assert_eq!(counters.accepted, 3);
        assert_eq!(counters.duplicate, 2);
    }

    #[test]
    fn tick_window_is_symmetric_and_handles_the_u32_wrap() {
        let mut windows = EventWindows::new();
        let event = |seq: u16, tick: u32| Event::new(seq, tick, EventPayload::Plant);
        let host = u32::MAX - 10;
        assert_eq!(windows.receive_event(2, event(0, 5), host), Ok(()));
        assert_eq!(
            windows.receive_event(2, event(1, 5 + 113), host),
            Err(EventReject::TickOutOfWindow)
        );
        assert_eq!(windows.receive_event(2, event(1, 5 + 112), host), Ok(()));
        // Behind the host tick by 128 is accepted, 129 is discarded.
        assert_eq!(windows.receive_event(2, event(2, 1000 - 128), 1000), Ok(()));
        assert_eq!(
            windows.receive_event(2, event(3, 1000 - 129), 1000),
            Err(EventReject::TickOutOfWindow)
        );
        // A discarded event does not move the sequence window.
        assert_eq!(windows.highest_seq(2), Some(2));
    }
}
