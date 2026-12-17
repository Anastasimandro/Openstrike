// Copyright (c) 2026 OpenStrike Project
// stats.rs is part of OpenStrike.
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

//! Light transport counters behind the `net-stats` feature (`13a-3`).
//!
//! [`NetStats`] is a fixed `Copy` record: packet and byte totals, discards by
//! reason and a one-second window rate (bytes/s). It never allocates. The
//! crate feature `net-stats` is on by default and can be switched off to
//! compile the transport without counters (`multiplayer/02_TRANSPORTE_ENET.md`
//! §10).

/// Length of the window used for the bytes/s rate.
pub const STATS_WINDOW_MS: u64 = 1000;

/// Why a sent or received packet was discarded at the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscardReason {
    /// The payload is shorter than the minimum of its type or larger than its limit.
    Size,
    /// The type byte is unknown, does not match the channel or the declared kind.
    Type,
}

/// Fixed counters of one transport (no heap, no floating point).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetStats {
    /// Packets accepted for sending.
    pub packets_sent: u32,
    /// Packets accepted on receive.
    pub packets_received: u32,
    /// Payload bytes accepted for sending.
    pub bytes_sent: u64,
    /// Payload bytes accepted on receive.
    pub bytes_received: u64,
    /// Discards caused by the size limits (too short or too long).
    pub discarded_size: u32,
    /// Discards caused by an unknown type, a kind mismatch or a wrong channel.
    pub discarded_type: u32,
    /// Bytes per second sent, from the last completed window.
    pub bytes_per_second_sent: u32,
    /// Bytes per second received, from the last completed window.
    pub bytes_per_second_received: u32,
    window_start_ms: u64,
    window_sent: u64,
    window_received: u64,
    started: bool,
}

impl NetStats {
    /// Creates zeroed counters.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            packets_sent: 0,
            packets_received: 0,
            bytes_sent: 0,
            bytes_received: 0,
            discarded_size: 0,
            discarded_type: 0,
            bytes_per_second_sent: 0,
            bytes_per_second_received: 0,
            window_start_ms: 0,
            window_sent: 0,
            window_received: 0,
            started: false,
        }
    }

    /// Counts one packet accepted for sending.
    pub fn record_sent(&mut self, len: usize) {
        let len = u64::try_from(len).unwrap_or(u64::MAX);
        self.packets_sent = self.packets_sent.saturating_add(1);
        self.bytes_sent = self.bytes_sent.saturating_add(len);
        self.window_sent = self.window_sent.saturating_add(len);
    }

    /// Counts one packet accepted on receive.
    pub fn record_received(&mut self, len: usize) {
        let len = u64::try_from(len).unwrap_or(u64::MAX);
        self.packets_received = self.packets_received.saturating_add(1);
        self.bytes_received = self.bytes_received.saturating_add(len);
        self.window_received = self.window_received.saturating_add(len);
    }

    /// Counts one discarded packet.
    pub fn record_discard(&mut self, reason: DiscardReason) {
        match reason {
            DiscardReason::Size => {
                self.discarded_size = self.discarded_size.saturating_add(1);
            }
            DiscardReason::Type => {
                self.discarded_type = self.discarded_type.saturating_add(1);
            }
        }
    }

    /// Closes the current window when at least [`STATS_WINDOW_MS`] elapsed and
    /// updates both bytes/s rates.
    pub fn sample(&mut self, now_ms: u64) {
        if !self.started {
            self.started = true;
            self.window_start_ms = now_ms;
            return;
        }
        let elapsed = now_ms.saturating_sub(self.window_start_ms);
        if elapsed < STATS_WINDOW_MS {
            return;
        }
        self.bytes_per_second_sent = rate(self.window_sent, elapsed);
        self.bytes_per_second_received = rate(self.window_received, elapsed);
        self.window_sent = 0;
        self.window_received = 0;
        self.window_start_ms = now_ms;
    }
}

impl Default for NetStats {
    fn default() -> Self {
        Self::new()
    }
}

fn rate(bytes: u64, elapsed_ms: u64) -> u32 {
    if elapsed_ms == 0 {
        return 0;
    }
    let scaled = bytes.saturating_mul(1000) / elapsed_ms;
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_and_discards_saturate_without_wrapping() {
        let mut stats = NetStats::new();
        stats.record_sent(100);
        stats.record_sent(20);
        stats.record_received(31);
        stats.record_discard(DiscardReason::Size);
        stats.record_discard(DiscardReason::Type);
        stats.record_discard(DiscardReason::Type);
        assert_eq!(stats.packets_sent, 2);
        assert_eq!(stats.packets_received, 1);
        assert_eq!(stats.bytes_sent, 120);
        assert_eq!(stats.bytes_received, 31);
        assert_eq!(stats.discarded_size, 1);
        assert_eq!(stats.discarded_type, 2);

        let mut full = NetStats::new();
        full.packets_sent = u32::MAX;
        full.bytes_sent = u64::MAX;
        full.discarded_size = u32::MAX;
        full.record_sent(usize::MAX);
        full.record_discard(DiscardReason::Size);
        assert_eq!(full.packets_sent, u32::MAX);
        assert_eq!(full.bytes_sent, u64::MAX);
        assert_eq!(full.discarded_size, u32::MAX);
    }

    #[test]
    fn sample_updates_the_rates_once_per_window() {
        let mut stats = NetStats::new();
        stats.sample(0);
        stats.record_sent(600);
        stats.record_received(300);
        stats.sample(500);
        assert_eq!(stats.bytes_per_second_sent, 0);
        assert_eq!(stats.bytes_per_second_received, 0);
        stats.sample(1000);
        assert_eq!(stats.bytes_per_second_sent, 600);
        assert_eq!(stats.bytes_per_second_received, 300);
        // The window restarted at 1000 ms.
        stats.sample(1500);
        assert_eq!(stats.bytes_per_second_sent, 600);
        stats.record_sent(100);
        stats.sample(2000);
        assert_eq!(stats.bytes_per_second_sent, 100);
        assert_eq!(stats.bytes_per_second_received, 0);
    }

    #[test]
    fn rate_handles_zero_and_huge_values() {
        assert_eq!(rate(100, 0), 0);
        assert_eq!(rate(u64::MAX, 1), u32::MAX);
        assert_eq!(rate(0, 1000), 0);
    }
}
