// Copyright (c) 2026 OpenStrike Project
// log.rs is part of OpenStrike.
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

//! Physics event log (decision `D-40`, finding F-26).
//!
//! The C code opened and wrote a file from inside `phys_tick`. Here nothing
//! touches the filesystem from the tick:
//!
//! - with the `phys-log` cargo feature **off** (the default, and every release
//!   build) [`event`] is an empty inline function, so the tick pays nothing and
//!   cannot write anything;
//! - with the feature **on** (development only) the events are pushed into a
//!   thread-local fixed ring, and the caller drains them outside the tick with
//!   [`snapshot`] or [`clear`], writing wherever it wants.
//!
//! Neither path allocates inside the tick: the ring has a compile-time capacity
//! and counts the events it drops instead of growing a `Vec`.

use super::pmove::PhysPlayer;
use crate::math::Vec3;

/// One logged movement event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// The crouch target changed (value 1.0 entering, 0.0 leaving).
    Crouch,
    /// A jump press was buffered in the air (value is the ticks buffered).
    JumpBuffer,
    /// A jump was performed (value 1.0 coyote, 2.0 buffer, 3.0 both).
    Jump,
    /// The player landed (value is the impact vertical speed).
    Land,
    /// The player climbed a step (value is the height climbed).
    StepUp,
    /// The coyote window opened (value is the ticks granted).
    Coyote,
}

/// Event capacity of the buffer.
pub const LOG_CAPACITY: usize = 512;

/// One entry of the physics log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogEntry {
    /// What happened.
    pub kind: EventKind,
    /// Feet position after the step that logged it.
    pub pos: Vec3,
    /// Velocity after the step that logged it.
    pub vel: Vec3,
    /// Event-specific value (see [`EventKind`]).
    pub value: f32,
    /// Box height after the step that logged it.
    pub crouch_height: f32,
}

/// Records one event; a no-op unless the `phys-log` feature is enabled.
#[cfg(not(feature = "phys-log"))]
#[inline]
pub fn event(_kind: EventKind, _player: &PhysPlayer, _value: f32) {}

/// Records a jump with its source flags.
#[inline]
pub fn jump(player: &PhysPlayer, from_coyote: bool, from_buffer: bool) {
    let mut flags = 0.0;
    if from_coyote {
        flags += 1.0;
    }
    if from_buffer {
        flags += 2.0;
    }
    event(EventKind::Jump, player, flags);
}

/// Records a landing with the impact vertical speed.
#[inline]
pub fn land(player: &PhysPlayer, impact_vel_y: f32) {
    event(EventKind::Land, player, impact_vel_y);
}

/// Records a step-up with the height climbed.
#[inline]
pub fn step_up(player: &PhysPlayer, climbed: f32) {
    event(EventKind::StepUp, player, climbed);
}

#[cfg(feature = "phys-log")]
mod enabled {
    use super::{LogEntry, LOG_CAPACITY};
    use std::cell::RefCell;

    /// Fixed ring of events plus the number dropped while full.
    #[derive(Debug)]
    struct Ring {
        /// Slots in write order, wrapping at [`LOG_CAPACITY`].
        entries: [Option<LogEntry>; LOG_CAPACITY],
        /// Next slot to write.
        next: usize,
        /// Slots currently holding an event.
        len: usize,
        /// Events lost because the ring was full.
        dropped: u32,
    }

    impl Ring {
        const fn new() -> Self {
            Self {
                entries: [None; LOG_CAPACITY],
                next: 0,
                len: 0,
                dropped: 0,
            }
        }

        fn push(&mut self, entry: LogEntry) {
            if let Some(slot) = self.entries.get_mut(self.next) {
                if slot.is_some() {
                    self.dropped = self.dropped.saturating_add(1);
                } else {
                    self.len += 1;
                }
                *slot = Some(entry);
            }
            self.next = (self.next + 1) % LOG_CAPACITY;
        }

        /// Oldest slot index among the `len` live events.
        fn start(&self) -> usize {
            if self.len == LOG_CAPACITY {
                self.next
            } else {
                0
            }
        }
    }

    thread_local! {
        static RING: RefCell<Ring> = const { RefCell::new(Ring::new()) };
    }

    /// Appends one entry to the ring (never allocates).
    pub(super) fn record(entry: LogEntry) {
        RING.with(|ring| ring.borrow_mut().push(entry));
    }

    /// Number of events dropped because the ring was full.
    #[must_use]
    pub fn dropped() -> u32 {
        RING.with(|ring| ring.borrow().dropped)
    }

    /// Copies the buffered events, oldest first, into `out`; returns how many.
    ///
    /// This runs outside the tick, so a test or a tool may call it and write
    /// the entries wherever it likes.
    pub fn snapshot(out: &mut [LogEntry]) -> usize {
        RING.with(|ring| {
            let ring = ring.borrow();
            let start = ring.start();
            let mut written = 0;
            for offset in 0..ring.len {
                let index = (start + offset) % LOG_CAPACITY;
                let Some(entry) = ring.entries.get(index).copied().flatten() else {
                    continue;
                };
                let Some(target) = out.get_mut(written) else {
                    break;
                };
                *target = entry;
                written += 1;
            }
            written
        })
    }

    /// Empties the ring and returns how many entries had been dropped.
    #[must_use]
    pub fn clear() -> u32 {
        RING.with(|ring| {
            let mut ring = ring.borrow_mut();
            let dropped = ring.dropped;
            *ring = Ring::new();
            dropped
        })
    }
}

#[cfg(feature = "phys-log")]
pub use enabled::{clear, dropped, snapshot};

#[cfg(feature = "phys-log")]
#[inline]
/// Records one event into the ring; only compiled with the `phys-log` feature.
pub fn event(kind: EventKind, player: &PhysPlayer, value: f32) {
    enabled::record(LogEntry {
        kind,
        pos: player.pos,
        vel: player.vel,
        value,
        crouch_height: player.crouch_height,
    });
}

/// Buffered events dropped; always zero when the feature is off.
#[cfg(not(feature = "phys-log"))]
#[must_use]
pub fn dropped() -> u32 {
    0
}

/// Copies the buffered events when the feature is on; always zero when off.
#[cfg(not(feature = "phys-log"))]
pub fn snapshot(_out: &mut [LogEntry]) -> usize {
    0
}

/// Empties the buffer when the feature is on; always zero when off.
#[cfg(not(feature = "phys-log"))]
#[must_use]
pub fn clear() -> u32 {
    0
}
