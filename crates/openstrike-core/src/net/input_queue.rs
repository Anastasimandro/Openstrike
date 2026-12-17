// Copyright (c) 2026 OpenStrike Project
// input_queue.rs is part of OpenStrike.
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

//! Host input queue and tick application (`13b-2`,
//! `multiplayer/03_INPUT_Y_EVENTOS.md`).
//!
//! [`InputQueues`] holds one fixed queue of [`INPUT_QUEUE_CAPACITY`] (8)
//! validated [`InputCmd`] values per player slot and applies them in order at
//! the 64 Hz simulation tick. Nothing here allocates: the table is a fixed
//! array of [`MAX_PLAYERS`] slots and every queue is inline.
//!
//! Validation follows `03_INPUT_Y_EVENTOS.md` §4–5: exact 18-byte packet
//! (`Reader` only), finite wish of length ≤ 1, reserved bits at 0, tick not
//! equal or older than the last accepted one (duplicate or late), tick at
//! most [`INPUT_MAX_AHEAD`] (128) ahead of the host clock with a wrapping
//! signed difference, rate limit of [`INPUT_RATE_MAX`] (60) commands per
//! [`INPUT_RATE_WINDOW_TICKS`] (64) ticks per player, and the fixed 8-entry
//! queue. Every discard is counted by reason.
//!
//! The host never waits for input: [`InputQueues::apply_tick`] always returns
//! a command. The last applied command is repeated for up to
//! [`INPUT_REPEAT_TICKS`] (4) ticks to absorb jitter (~62 ms); after that the
//! movement and the buttons are zeroed and the starvation counter rises.
//! Edges are never invented on a repeat or on a zero command.

// Const-ness of accessors depends on the nightly, as in `fixed.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;

use crate::net::protocol::{InputCmd, InputError, WireError};
use crate::net::session::{HOST_SLOT, MAX_PLAYERS};

/// Commands kept in the queue of one player.
pub const INPUT_QUEUE_CAPACITY: usize = 8;

/// A command whose tick is more than this many ticks ahead of the host clock
/// is discarded (signed difference, handles the `u32` wrap).
pub const INPUT_MAX_AHEAD: i32 = 128;

/// Ticks the last applied command is repeated while no new input arrives.
pub const INPUT_REPEAT_TICKS: u32 = 4;

/// Maximum accepted commands per player in one rate window (2× the 30 Hz
/// nominal rate).
pub const INPUT_RATE_MAX: u32 = 60;

/// Length of the rate window in 64 Hz ticks (1 second).
pub const INPUT_RATE_WINDOW_TICKS: u32 = 64;

/// Why an input packet or command was discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputReject {
    /// The packet was truncated, had another type or trailing bytes.
    Malformed(WireError),
    /// `InputCmd::validate` refused the command (NaN, wish > 1, reserved
    /// bits).
    Invalid(InputError),
    /// A packet for the host slot 0 came through the network path.
    HostSlot,
    /// The slot is above the last player slot.
    UnknownPlayer,
    /// The tick is equal to the last accepted tick.
    Duplicate,
    /// The tick is older than the last accepted tick.
    Late,
    /// The tick is more than [`INPUT_MAX_AHEAD`] ahead of the host clock.
    FarAhead,
    /// The player sent more than [`INPUT_RATE_MAX`] commands in the window.
    RateLimited,
    /// The 8-entry queue of the player is full.
    QueueFull,
}

impl fmt::Display for InputReject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(err) => write!(f, "malformed input packet: {err}"),
            Self::Invalid(err) => write!(f, "invalid input command: {err}"),
            Self::HostSlot => f.write_str("input packet for the host slot"),
            Self::UnknownPlayer => f.write_str("input packet for an unknown slot"),
            Self::Duplicate => f.write_str("duplicate input tick"),
            Self::Late => f.write_str("late input tick"),
            Self::FarAhead => f.write_str("input tick too far ahead"),
            Self::RateLimited => f.write_str("input rate limit exceeded"),
            Self::QueueFull => f.write_str("input queue is full"),
        }
    }
}

impl std::error::Error for InputReject {}

/// Discard and starvation counters of one player slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputCounters {
    /// Packets that failed the wire codec.
    pub malformed: u32,
    /// Commands that failed `InputCmd::validate`.
    pub invalid: u32,
    /// Commands with a tick equal to the last accepted tick.
    pub duplicate: u32,
    /// Commands with a tick older than the last accepted tick.
    pub late: u32,
    /// Commands more than [`INPUT_MAX_AHEAD`] ahead of the host clock.
    pub far_ahead: u32,
    /// Commands refused by the rate limit.
    pub rate_limited: u32,
    /// Commands refused because the 8-entry queue was full.
    pub queue_full: u32,
    /// Ticks simulated with zero movement after the repeat budget ran out.
    pub starved: u32,
}

/// Result of applying one tick of one player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppliedInput {
    /// Command to simulate this tick.
    pub cmd: InputCmd,
    /// `true` when `cmd` is a repeat of the last command (no new input).
    pub repeated: bool,
    /// `true` when the repeat budget ran out and the movement is zero.
    pub starved: bool,
}

#[derive(Clone, Debug)]
struct PlayerQueue {
    pending: [InputCmd; INPUT_QUEUE_CAPACITY],
    pending_len: usize,
    last_cmd: Option<InputCmd>,
    last_accepted_tick: u32,
    last_applied_tick: u32,
    has_accepted: bool,
    repeat_count: u32,
    rate_window_start: u32,
    rate_count: u32,
    counters: InputCounters,
}

impl PlayerQueue {
    fn new() -> Self {
        Self {
            pending: [InputCmd::zero(0); INPUT_QUEUE_CAPACITY],
            pending_len: 0,
            last_cmd: None,
            last_accepted_tick: 0,
            last_applied_tick: 0,
            has_accepted: false,
            repeat_count: 0,
            rate_window_start: 0,
            rate_count: 0,
            counters: InputCounters::default(),
        }
    }

    fn pop_front(&mut self) -> Option<InputCmd> {
        if self.pending_len == 0 {
            return None;
        }
        let cmd = *self.pending.first()?;
        for index in 1..self.pending_len {
            if let (Some(src), Some(dst)) = (
                self.pending.get(index).copied(),
                self.pending.get_mut(index - 1),
            ) {
                *dst = src;
            }
        }
        self.pending_len -= 1;
        Some(cmd)
    }
}

/// Fixed input queues of the 10 player slots.
#[derive(Clone, Debug)]
pub struct InputQueues {
    players: [PlayerQueue; MAX_PLAYERS],
    host_slot_rejects: u32,
    unknown_slot_rejects: u32,
}

impl Default for InputQueues {
    fn default() -> Self {
        Self::new()
    }
}

impl InputQueues {
    /// Creates empty queues for every player slot.
    #[must_use]
    pub fn new() -> Self {
        Self {
            players: core::array::from_fn(|_| PlayerQueue::new()),
            host_slot_rejects: 0,
            unknown_slot_rejects: 0,
        }
    }

    /// Decodes, validates and queues one received `PKT_INPUT` packet (18 B)
    /// for remote player `slot` (1–9).
    ///
    /// # Errors
    ///
    /// Returns [`InputReject`] with the discard reason; the discard is also
    /// counted.
    pub fn receive_packet(
        &mut self,
        slot: u8,
        packet: &[u8],
        host_tick: u32,
    ) -> Result<InputCmd, InputReject> {
        let index = self.slot_index(slot)?;
        match InputCmd::decode_packet(packet) {
            Ok(cmd) => {
                self.receive_cmd(slot, cmd, host_tick)?;
                Ok(cmd)
            }
            Err(err) => {
                if let Some(player) = self.players.get_mut(index) {
                    player.counters.malformed = player.counters.malformed.saturating_add(1);
                }
                Err(InputReject::Malformed(err))
            }
        }
    }

    /// Validates and queues an already decoded command for remote player
    /// `slot` (1–9).
    ///
    /// # Errors
    ///
    /// Returns [`InputReject`] with the discard reason; the discard is also
    /// counted.
    pub fn receive_cmd(
        &mut self,
        slot: u8,
        cmd: InputCmd,
        host_tick: u32,
    ) -> Result<(), InputReject> {
        let index = self.slot_index(slot)?;
        let Some(player) = self.players.get_mut(index) else {
            return Err(InputReject::UnknownPlayer);
        };
        if let Err(err) = cmd.validate() {
            player.counters.invalid = player.counters.invalid.saturating_add(1);
            return Err(InputReject::Invalid(err));
        }
        if player.has_accepted {
            let diff = cmd
                .tick
                .wrapping_sub(player.last_accepted_tick)
                .cast_signed();
            if diff <= 0 {
                if diff == 0 {
                    player.counters.duplicate = player.counters.duplicate.saturating_add(1);
                    return Err(InputReject::Duplicate);
                }
                player.counters.late = player.counters.late.saturating_add(1);
                return Err(InputReject::Late);
            }
        }
        let ahead = cmd.tick.wrapping_sub(host_tick).cast_signed();
        if ahead > INPUT_MAX_AHEAD {
            player.counters.far_ahead = player.counters.far_ahead.saturating_add(1);
            return Err(InputReject::FarAhead);
        }
        if host_tick.wrapping_sub(player.rate_window_start) >= INPUT_RATE_WINDOW_TICKS {
            player.rate_window_start = host_tick;
            player.rate_count = 0;
        }
        if player.rate_count >= INPUT_RATE_MAX {
            player.counters.rate_limited = player.counters.rate_limited.saturating_add(1);
            return Err(InputReject::RateLimited);
        }
        if player.pending_len >= INPUT_QUEUE_CAPACITY {
            player.counters.queue_full = player.counters.queue_full.saturating_add(1);
            return Err(InputReject::QueueFull);
        }
        if let Some(entry) = player.pending.get_mut(player.pending_len) {
            *entry = cmd;
            player.pending_len += 1;
        }
        player.last_accepted_tick = cmd.tick;
        player.has_accepted = true;
        player.rate_count = player.rate_count.saturating_add(1);
        Ok(())
    }

    /// Applies one 64 Hz simulation tick of `slot`: pops the oldest queued
    /// command, repeats the last applied one for up to [`INPUT_REPEAT_TICKS`]
    /// ticks, then returns a zero-movement command and counts the starvation.
    ///
    /// This never blocks and never fails: an empty slot returns a neutral
    /// command with `starved == false`.
    pub fn apply_tick(&mut self, slot: u8, host_tick: u32) -> AppliedInput {
        let Some(player) = self.players.get_mut(usize::from(slot)) else {
            return AppliedInput {
                cmd: InputCmd::zero(host_tick),
                repeated: false,
                starved: false,
            };
        };
        if let Some(cmd) = player.pop_front() {
            player.last_cmd = Some(cmd);
            player.last_applied_tick = cmd.tick;
            player.repeat_count = 0;
            return AppliedInput {
                cmd,
                repeated: false,
                starved: false,
            };
        }
        if let Some(last) = player.last_cmd {
            if player.repeat_count < INPUT_REPEAT_TICKS {
                player.repeat_count = player.repeat_count.saturating_add(1);
                return AppliedInput {
                    cmd: last,
                    repeated: true,
                    starved: false,
                };
            }
            player.counters.starved = player.counters.starved.saturating_add(1);
            return AppliedInput {
                cmd: InputCmd {
                    tick: host_tick,
                    wish_x: 0.0,
                    wish_z: 0.0,
                    yaw: last.yaw,
                    pitch: last.pitch,
                    flags: 0,
                },
                repeated: false,
                starved: true,
            };
        }
        AppliedInput {
            cmd: InputCmd::zero(host_tick),
            repeated: false,
            starved: false,
        }
    }

    /// Last accepted client tick of `slot` for the snapshot `lastInputTick`,
    /// or 0 when no input was ever applied.
    #[must_use]
    pub fn last_input_tick(&self, slot: u8) -> u32 {
        self.players
            .get(usize::from(slot))
            .filter(|player| player.last_cmd.is_some())
            .map_or(0, |player| player.last_applied_tick)
    }

    /// Commands waiting in the queue of `slot`, or `None` for an invalid
    /// slot.
    #[must_use]
    pub fn pending_len(&self, slot: u8) -> Option<usize> {
        self.players
            .get(usize::from(slot))
            .map(|player| player.pending_len)
    }

    /// Discard and starvation counters of `slot`, or `None` for an invalid
    /// slot.
    #[must_use]
    pub fn counters(&self, slot: u8) -> Option<InputCounters> {
        self.players
            .get(usize::from(slot))
            .map(|player| player.counters)
    }

    /// Packets rejected for the host slot 0.
    #[must_use]
    pub const fn host_slot_rejects(&self) -> u32 {
        self.host_slot_rejects
    }

    /// Packets or commands rejected for a slot above the last player slot.
    #[must_use]
    pub const fn unknown_slot_rejects(&self) -> u32 {
        self.unknown_slot_rejects
    }

    /// Clears the queue, the last command, the repeat state and the counters
    /// of `slot` (called when a player leaves and its slot is reused).
    pub fn remove_player(&mut self, slot: u8) {
        if let Some(player) = self.players.get_mut(usize::from(slot)) {
            *player = PlayerQueue::new();
        }
    }

    fn slot_index(&mut self, slot: u8) -> Result<usize, InputReject> {
        if slot == HOST_SLOT {
            self.host_slot_rejects = self.host_slot_rejects.saturating_add(1);
            return Err(InputReject::HostSlot);
        }
        if usize::from(slot) >= MAX_PLAYERS {
            self.unknown_slot_rejects = self.unknown_slot_rejects.saturating_add(1);
            return Err(InputReject::UnknownPlayer);
        }
        Ok(usize::from(slot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::protocol::{
        INPUT_FLAG_FIRE, INPUT_FLAG_JUMP, INPUT_FLAG_RESERVED_MASK, INPUT_PACKET_LEN,
    };

    fn cmd(tick: u32) -> InputCmd {
        InputCmd {
            tick,
            wish_x: 1.0,
            wish_z: 0.0,
            yaw: 9000,
            pitch: -1500,
            flags: INPUT_FLAG_JUMP | INPUT_FLAG_FIRE,
        }
    }

    #[test]
    fn packet_len_matches_the_documented_layout() {
        assert_eq!(INPUT_QUEUE_CAPACITY, 8);
        assert_eq!(INPUT_MAX_AHEAD, 128);
        assert_eq!(INPUT_REPEAT_TICKS, 4);
        assert_eq!(INPUT_RATE_MAX, 60);
        assert_eq!(INPUT_RATE_WINDOW_TICKS, 64);
        assert_eq!(InputCmd::WIRE_SIZE, 17);
        assert_eq!(InputCmd::PACKET_SIZE, 18);
        assert_eq!(INPUT_PACKET_LEN, 18);
        assert_eq!(INPUT_FLAG_RESERVED_MASK, 0xC0);
    }

    #[test]
    fn packet_received_and_applied_on_the_same_tick() {
        let mut queues = InputQueues::new();
        let command = cmd(100);
        let mut packet = [0_u8; INPUT_PACKET_LEN];
        command.encode_packet_into(&mut packet).expect("encode");
        assert_eq!(
            queues.receive_packet(1, &packet, 100).expect("accept"),
            command
        );
        let applied = queues.apply_tick(1, 100);
        assert_eq!(applied.cmd, command);
        assert!(!applied.repeated);
        assert!(!applied.starved);
        assert_eq!(queues.last_input_tick(1), 100);
        assert_eq!(queues.pending_len(1), Some(0));
    }

    #[test]
    fn reject_reasons_are_counted_per_slot() {
        let mut queues = InputQueues::new();
        let mut packet = [0_u8; INPUT_PACKET_LEN];
        cmd(50).encode_packet_into(&mut packet).expect("encode");
        // Host slot and unknown slot are refused and counted globally.
        assert_eq!(
            queues.receive_packet(0, &packet, 50),
            Err(InputReject::HostSlot)
        );
        assert_eq!(
            queues.receive_packet(10, &packet, 50),
            Err(InputReject::UnknownPlayer)
        );
        assert_eq!(queues.host_slot_rejects(), 1);
        assert_eq!(queues.unknown_slot_rejects(), 1);
        // Malformed bytes are counted per slot.
        assert_eq!(
            queues.receive_packet(1, &packet[..5], 50),
            Err(InputReject::Malformed(WireError::Truncated))
        );
        let mut bad = cmd(50);
        bad.flags |= INPUT_FLAG_RESERVED_MASK;
        assert_eq!(
            queues.receive_cmd(1, bad, 50),
            Err(InputReject::Invalid(InputError::ReservedBits))
        );
        assert_eq!(queues.receive_cmd(1, cmd(50), 50), Ok(()));
        assert_eq!(
            queues.receive_cmd(1, cmd(50), 50),
            Err(InputReject::Duplicate)
        );
        let counters = queues.counters(1).expect("slot 1");
        assert_eq!(counters.malformed, 1);
        assert_eq!(counters.invalid, 1);
        assert_eq!(counters.duplicate, 1);
    }
}
