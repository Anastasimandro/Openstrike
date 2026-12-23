// Copyright (c) 2026 OpenStrike Project
// remote.rs is part of OpenStrike.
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

//! Remote player state (`14a`, `multiplayer/04_SNAPSHOTS_PREDICCION.md` §7).
//!
//! [`RemotePlayer`] keeps the last [`REMOTE_SNAPSHOT_CAPACITY`] (3) snapshots
//! of one remote player in a fixed ring of [`RemoteSnapshot`] values ordered
//! by `server_tick`. Each entry keeps what the 31 B snapshot of `13b-3`
//! carries plus `alive` (`hp > 0`, `8e`): `server_tick`, `pos`, `vel`, `yaw`,
//! `pitch`, `hp`, `flags` and `alive`. The snapshot wire format is unchanged.
//!
//! Insertion is ordered by tick with the wrap-safe signed difference of `u32`
//! (`multiplayer/04` §8). A duplicate tick, a snapshot older than the stored
//! window or an invalid [`PlayerState`] is discarded; when the ring is full
//! the oldest snapshot is overwritten. Nothing here allocates and there is no
//! `unsafe`.
//!
//! Interpolation and extrapolation are not part of this task (`14b-1`):
//! [`RemotePlayer::pose_at`] returns the stored snapshot that governs `tick`
//! without blending, clamping to the oldest stored snapshot before the window
//! and keeping the latest pose after it.
//!
//! Time is injected in milliseconds through [`RemotePlayer::advance_time`].
//! After [`REMOTE_UNSTABLE_MS`] (500 ms) without an accepted snapshot the
//! player is shown frozen on its last pose and marked unstable
//! ([`RemotePlayer::is_unstable`], [`RemotePlayer::is_frozen`]); a newer
//! accepted snapshot clears the mark.

// Accessors stay plain functions: whether they are `const` is not part of the
// `14a` contract and the answer differs between nightlies, as in `fixed.rs`.
#![allow(clippy::missing_const_for_fn)]

use crate::math::Vec3;
use crate::net::snapshot::PlayerState;

/// Snapshots kept per remote player (`multiplayer/04` §7): 3.
pub const REMOTE_SNAPSHOT_CAPACITY: usize = 3;

/// Time without accepted data after which a remote player is marked unstable:
/// 500 ms (`multiplayer/04` §7).
pub const REMOTE_UNSTABLE_MS: u64 = 500;

/// One stored remote snapshot: the 31 B `PlayerState` plus `server_tick` and
/// the derived `alive` flag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemoteSnapshot {
    /// Server tick of the snapshot header.
    pub server_tick: u32,
    /// World position in units.
    pub pos: Vec3,
    /// Velocity in units per second.
    pub vel: Vec3,
    /// Yaw in degrees ×100 (`PlayerState::yaw`).
    pub yaw: i16,
    /// Pitch in degrees ×100 (`PlayerState::pitch`).
    pub pitch: i16,
    /// Health points, 0–100.
    pub hp: u8,
    /// Status bits (`SNAPSHOT_FLAG_*`).
    pub flags: u8,
    /// True while `hp > 0` (`8e`).
    pub alive: bool,
}

impl RemoteSnapshot {
    /// Zeroed snapshot at tick 0 (empty ring slot).
    pub const ZERO: Self = Self {
        server_tick: 0,
        pos: Vec3::ZERO,
        vel: Vec3::ZERO,
        yaw: 0,
        pitch: 0,
        hp: 0,
        flags: 0,
        alive: false,
    };
}

impl Default for RemoteSnapshot {
    fn default() -> Self {
        Self::ZERO
    }
}

/// Fixed 3-snapshot buffer of one remote player plus staleness tracking.
///
/// The stored snapshots are kept in ascending wrap-safe `server_tick` order
/// (oldest first, newest last). The struct is `Copy`, created at connection
/// start and reused every frame; no operation allocates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemotePlayer {
    entries: [RemoteSnapshot; REMOTE_SNAPSHOT_CAPACITY],
    len: usize,
    last_data_ms: Option<u64>,
    unstable: bool,
}

impl Default for RemotePlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl RemotePlayer {
    /// Creates an empty remote player with no data and no unstable mark.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: [RemoteSnapshot::ZERO; REMOTE_SNAPSHOT_CAPACITY],
            len: 0,
            last_data_ms: None,
            unstable: false,
        }
    }

    /// Number of stored snapshots (`0..=3`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// True while no snapshot has been stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Stored snapshots in ascending wrap-safe tick order (oldest to newest).
    #[must_use]
    pub fn snapshots(&self) -> &[RemoteSnapshot] {
        self.entries.get(..self.len).unwrap_or(&[])
    }

    /// Records `state` from a snapshot with header tick `server_tick`
    /// received at the injected time `now_ms`.
    ///
    /// Returns `true` when the snapshot was stored. Returns `false` and leaves
    /// the buffer and its data time unchanged when [`PlayerState::validate`]
    /// refuses the state, the tick duplicates a stored snapshot, or the tick
    /// is older than the oldest stored snapshot (wrap-safe signed comparison).
    /// An out-of-order tick inside the stored window is inserted in tick
    /// order; when the ring is full the oldest snapshot is overwritten.
    ///
    /// A stored snapshot refreshes the injected data time and clears the
    /// unstable/frozen mark.
    pub fn record(&mut self, server_tick: u32, state: &PlayerState, now_ms: u64) -> bool {
        if state.validate().is_err() {
            return false;
        }
        for index in 0..self.len {
            let Some(existing) = self.entries.get(index) else {
                return false;
            };
            if tick_diff(server_tick, existing.server_tick) == 0 {
                return false;
            }
        }
        if self.len > 0 {
            let Some(oldest) = self.entries.first() else {
                return false;
            };
            if tick_diff(server_tick, oldest.server_tick) < 0 {
                return false;
            }
        }

        let entry = RemoteSnapshot {
            server_tick,
            pos: state.pos,
            vel: state.vel,
            yaw: state.yaw,
            pitch: state.pitch,
            hp: state.hp,
            flags: state.flags,
            alive: state.hp > 0,
        };
        let mut insert_at = self.len;
        for index in 0..self.len {
            let Some(existing) = self.entries.get(index) else {
                return false;
            };
            if tick_diff(server_tick, existing.server_tick) < 0 {
                insert_at = index;
                break;
            }
        }

        if self.len < REMOTE_SNAPSHOT_CAPACITY {
            let mut index = self.len;
            while index > insert_at {
                if let (Some(previous), Some(target)) = (
                    self.entries.get(index - 1).copied(),
                    self.entries.get_mut(index),
                ) {
                    *target = previous;
                }
                index -= 1;
            }
            if let Some(slot) = self.entries.get_mut(insert_at) {
                *slot = entry;
            }
            self.len += 1;
        } else {
            // Full: dropping the oldest at index 0 shifts the window left and
            // leaves the insertion point one slot earlier.
            let target = insert_at.saturating_sub(1);
            let mut index = 1;
            while index < insert_at {
                if let (Some(previous), Some(destination)) = (
                    self.entries.get(index).copied(),
                    self.entries.get_mut(index - 1),
                ) {
                    *destination = previous;
                }
                index += 1;
            }
            if let Some(slot) = self.entries.get_mut(target) {
                *slot = entry;
            }
        }

        self.last_data_ms = Some(now_ms);
        self.unstable = false;
        true
    }

    /// Advances the injected time to `now_ms` and returns the unstable mark.
    ///
    /// Once at least one snapshot was stored, reaching [`REMOTE_UNSTABLE_MS`]
    /// (500 ms) since the last accepted snapshot freezes the last pose and
    /// marks the player unstable. The mark stays until a newer accepted
    /// snapshot arrives; an empty player is never marked unstable.
    pub fn advance_time(&mut self, now_ms: u64) -> bool {
        if let Some(last) = self.last_data_ms {
            if now_ms.saturating_sub(last) >= REMOTE_UNSTABLE_MS {
                self.unstable = true;
            }
        }
        self.unstable
    }

    /// True after [`REMOTE_UNSTABLE_MS`] without an accepted snapshot.
    #[must_use]
    pub fn is_unstable(&self) -> bool {
        self.unstable
    }

    /// True while the last pose is frozen because the connection is unstable.
    ///
    /// There is no extrapolation: the last stored pose is kept until a newer
    /// accepted snapshot arrives. Same condition as [`Self::is_unstable`].
    #[must_use]
    pub fn is_frozen(&self) -> bool {
        self.unstable
    }

    /// Latest stored snapshot (newest tick), or `None` when empty.
    #[must_use]
    pub fn latest(&self) -> Option<RemoteSnapshot> {
        self.snapshots().last().copied()
    }

    /// Stored snapshot governing `tick` (no interpolation; `14b-1` blends).
    ///
    /// Returns the newest stored snapshot whose `server_tick` is at or before
    /// `tick` in wrap-safe order. Before the oldest stored snapshot the oldest
    /// is returned; after the newest, the newest is kept (no extrapolation).
    /// `None` only when no snapshot is stored. Allocates nothing.
    #[must_use]
    pub fn pose_at(&self, tick: u32) -> Option<RemoteSnapshot> {
        let snapshots = self.snapshots();
        let mut found = snapshots.first().copied();
        for snapshot in snapshots {
            if tick_diff(snapshot.server_tick, tick) <= 0 {
                found = Some(*snapshot);
            } else {
                break;
            }
        }
        found
    }

    /// Injected time of the last accepted snapshot in milliseconds, if any.
    #[must_use]
    pub fn last_data_ms(&self) -> Option<u64> {
        self.last_data_ms
    }
}

/// Wrap-safe ordering of two `u32` server ticks: negative when `a < b`.
#[inline]
fn tick_diff(a: u32, b: u32) -> i32 {
    a.wrapping_sub(b).cast_signed()
}
