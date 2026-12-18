// Copyright (c) 2026 OpenStrike Project
// client_input.rs is part of OpenStrike.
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

//! Client input capture, 30 Hz send schedule and prediction ring buffer
//! (`13c-1`, `multiplayer/03_INPUT_Y_EVENTOS.md` §2–3).
//!
//! The client captures its local input every frame, builds an [`InputCmd`]
//! (17 B) and packs it as the 18 B `PKT_INPUT` packet (1 B type + 17 B) with
//! [`InputCmd::encode_packet_into`]. Commands go out at
//! [`INPUT_RATE_HZ`] (30 Hz) through the [`InputClock`] accumulator, which is
//! driven by injected microseconds and is independent of the render rate and
//! of the 64 Hz simulation tick. Each sent command is stored in the fixed
//! [`INPUT_HISTORY_LEN`] (128-entry) prediction ring buffer so `13c-2` can
//! re-simulate it; the stored copy is the same [`InputCmd`] that went on the
//! wire.
//!
//! Nothing is sent while there is no active connection: [`ClientInput::poll`]
//! returns `Ok(None)` until [`ClientInput::set_connected`] enables the link,
//! and the clock stays empty while disconnected so a reconnect cannot burst.
//! The local tick is monotonic and wraps with [`u32::wrapping_add`]. The
//! socket send itself (`Transport::send_realtime` on channel 1, sequenced
//! unreliable) belongs to `openstrike-net`; this module never allocates.

// Whether an accessor is `const` depends on the nightly, as in `fixed.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;

use crate::net::protocol::{
    encode_pitch_x100, encode_yaw_x100, InputCmd, InputError, WireError, INPUT_PACKET_LEN,
    INPUT_RATE_HZ,
};

/// Commands kept in the client prediction ring buffer: 128 ticks = 2 s at
/// 64 Hz (`06_REFERENCIA_GAME.md` `HISTORIAL_LEN`).
pub const INPUT_HISTORY_LEN: usize = 128;

/// Modulus of the history ring in `u32` for the tick arithmetic.
const HISTORY_MOD: u32 = 128;

/// Microseconds in one second, the unit of [`InputClock`].
const MICROS_PER_SECOND: u64 = 1_000_000;

/// Local input of one frame: movement direction, view angles in degrees and
/// held/edge buttons (`INPUT_FLAG_*`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LocalInput {
    /// Movement direction on X (−1…1).
    pub wish_x: f32,
    /// Movement direction on Z (−1…1).
    pub wish_z: f32,
    /// Yaw in degrees; wrapped into [-180, 180) on the wire.
    pub yaw_degrees: f32,
    /// Pitch in degrees; clamped to the `i16` wire range.
    pub pitch_degrees: f32,
    /// Held and edge buttons (`INPUT_FLAG_*`).
    pub flags: u8,
}

/// Why a client input command could not be built or encoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientInputError {
    /// `InputCmd::validate` refused the command (NaN, wish > 1, reserved
    /// bits).
    Invalid(InputError),
    /// The wire codec failed (only possible with a short buffer).
    Wire(WireError),
}

impl fmt::Display for ClientInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(err) => write!(f, "invalid client input: {err}"),
            Self::Wire(err) => write!(f, "client input codec error: {err}"),
        }
    }
}

impl std::error::Error for ClientInputError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Invalid(err) => Some(err),
            Self::Wire(err) => Some(err),
        }
    }
}

impl From<InputError> for ClientInputError {
    fn from(err: InputError) -> Self {
        Self::Invalid(err)
    }
}

impl From<WireError> for ClientInputError {
    fn from(err: WireError) -> Self {
        Self::Wire(err)
    }
}

/// 30 Hz send accumulator driven by injected microseconds.
///
/// The phase keeps the exact rational remainder of `rate × elapsed`, so
/// 10 s at 30 Hz gives exactly 300 commands with no drift and no `f64`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputClock {
    phase: u64,
}

impl InputClock {
    /// Creates an empty accumulator.
    #[must_use]
    pub const fn new() -> Self {
        Self { phase: 0 }
    }

    /// Clears the accumulator (called when the connection ends).
    pub fn reset(&mut self) {
        self.phase = 0;
    }

    /// Adds `dt_us` microseconds of time and returns how many 30 Hz sends are
    /// due. One call can return more than 1 after a long frame.
    pub fn advance_micros(&mut self, dt_us: u64) -> u32 {
        let scaled = dt_us.saturating_mul(u64::from(INPUT_RATE_HZ));
        let total = self.phase.saturating_add(scaled);
        let due = total / MICROS_PER_SECOND;
        self.phase = total % MICROS_PER_SECOND;
        u32::try_from(due).unwrap_or(u32::MAX)
    }

    /// Current phase in 1/30 µs units (`0..1_000_000`); unit tests only.
    #[cfg(test)]
    #[must_use]
    pub const fn phase(&self) -> u64 {
        self.phase
    }
}

/// Client input sender: 30 Hz clock, local tick, connected gate and the
/// prediction ring buffer.
#[derive(Clone, Debug)]
pub struct ClientInput {
    clock: InputClock,
    connected: bool,
    pending_sends: u32,
    local_tick: u32,
    sent_commands: u32,
    last_sent: Option<InputCmd>,
    history: [InputCmd; INPUT_HISTORY_LEN],
    history_valid: [bool; INPUT_HISTORY_LEN],
    history_len: usize,
}

impl Default for ClientInput {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientInput {
    /// Creates a disconnected sender with the local tick at 0.
    #[must_use]
    pub fn new() -> Self {
        Self::starting_at(0)
    }

    /// Creates a disconnected sender whose monotonic local tick starts at
    /// `tick`.
    #[must_use]
    pub fn starting_at(tick: u32) -> Self {
        Self {
            clock: InputClock::new(),
            connected: false,
            pending_sends: 0,
            local_tick: tick,
            sent_commands: 0,
            last_sent: None,
            history: [InputCmd::zero(tick); INPUT_HISTORY_LEN],
            history_valid: [false; INPUT_HISTORY_LEN],
            history_len: 0,
        }
    }

    /// Current local simulation tick.
    #[must_use]
    pub const fn local_tick(&self) -> u32 {
        self.local_tick
    }

    /// Advances the local tick by one with `u32` wrap and returns the new
    /// value. The client calls it once per 64 Hz simulation tick.
    pub fn advance_local_tick(&mut self) -> u32 {
        // The wrap is intended: the tick is a monotonic `u32` counter
        // (`04_REFERENCIA_C99.md` §5).
        self.local_tick = self.local_tick.wrapping_add(1);
        self.local_tick
    }

    /// Sets whether a connection is active. Leaving the connected state
    /// clears the clock and the pending sends, so no command is sent or
    /// buffered while disconnected.
    pub fn set_connected(&mut self, connected: bool) {
        if self.connected && !connected {
            self.clock.reset();
            self.pending_sends = 0;
        }
        self.connected = connected;
    }

    /// `true` while commands may be sent.
    #[must_use]
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Number of `PKT_INPUT` packets produced since creation.
    #[must_use]
    pub const fn sent_commands(&self) -> u32 {
        self.sent_commands
    }

    /// Sends still owed after a long frame; they drain one per [`Self::poll`].
    #[must_use]
    pub const fn pending_sends(&self) -> u32 {
        self.pending_sends
    }

    /// Last command that was packed and stored.
    #[must_use]
    pub const fn last_sent(&self) -> Option<InputCmd> {
        self.last_sent
    }

    /// Number of commands currently held in the prediction ring (up to
    /// [`INPUT_HISTORY_LEN`]).
    #[must_use]
    pub const fn history_len(&self) -> usize {
        self.history_len
    }

    /// Command stored for `tick`, if it is still inside the 128-entry ring.
    #[must_use]
    pub fn history_at(&self, tick: u32) -> Option<InputCmd> {
        let index = history_index(tick);
        let valid = self.history_valid.get(index).copied().unwrap_or(false);
        let entry = self.history.get(index).copied()?;
        if valid && entry.tick == tick {
            Some(entry)
        } else {
            None
        }
    }

    /// Advances the 30 Hz clock by `dt_us` and, when a send is due and a
    /// connection is active, builds the [`InputCmd`] from `sample`, packs the
    /// 18 B `PKT_INPUT` into `out`, stores the copy in the prediction ring
    /// and returns it.
    ///
    /// At most one packet is produced per call; extra sends owed after a long
    /// frame are returned by later calls with `dt_us == 0`.
    ///
    /// # Errors
    ///
    /// Returns [`ClientInputError::Invalid`] when `sample` has a non-finite
    /// or too-long wish direction or reserved flag bits, and
    /// [`ClientInputError::Wire`] if the encoder fails. Nothing is stored and
    /// no send is counted on error.
    pub fn poll(
        &mut self,
        dt_us: u64,
        sample: LocalInput,
        out: &mut [u8; INPUT_PACKET_LEN],
    ) -> Result<Option<InputCmd>, ClientInputError> {
        if !self.connected {
            return Ok(None);
        }
        let due = self.clock.advance_micros(dt_us);
        self.pending_sends = self.pending_sends.saturating_add(due);
        if self.pending_sends == 0 {
            return Ok(None);
        }
        let cmd = self.build(sample)?;
        cmd.encode_packet_into(out)?;
        self.pending_sends -= 1;
        self.store_history(cmd);
        self.last_sent = Some(cmd);
        self.sent_commands = self.sent_commands.saturating_add(1);
        Ok(Some(cmd))
    }

    fn build(&self, sample: LocalInput) -> Result<InputCmd, ClientInputError> {
        let cmd = InputCmd {
            tick: self.local_tick,
            wish_x: sample.wish_x,
            wish_z: sample.wish_z,
            yaw: encode_yaw_x100(sample.yaw_degrees),
            pitch: encode_pitch_x100(sample.pitch_degrees),
            flags: sample.flags,
        };
        cmd.validate().map_err(ClientInputError::Invalid)?;
        Ok(cmd)
    }

    fn store_history(&mut self, cmd: InputCmd) {
        let index = history_index(cmd.tick);
        let was_valid = self.history_valid.get(index).copied().unwrap_or(false);
        if let Some(entry) = self.history.get_mut(index) {
            *entry = cmd;
        }
        if let Some(valid) = self.history_valid.get_mut(index) {
            *valid = true;
        }
        if !was_valid {
            self.history_len = self.history_len.saturating_add(1).min(INPUT_HISTORY_LEN);
        }
    }
}

#[inline]
fn history_index(tick: u32) -> usize {
    usize::try_from(tick % HISTORY_MOD).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> LocalInput {
        LocalInput {
            wish_x: 0.6,
            wish_z: -0.8,
            yaw_degrees: 90.0,
            pitch_degrees: -15.0,
            flags: 0,
        }
    }

    #[test]
    fn clock_emits_thirty_sends_per_second_without_drift() {
        let mut clock = InputClock::new();
        let mut total = 0_u32;
        for _ in 0..10_000 {
            total += clock.advance_micros(1_000);
            assert!(clock.phase() < MICROS_PER_SECOND);
        }
        assert_eq!(total, 300);
        assert_eq!(clock.phase(), 0);
        clock.reset();
        assert_eq!(clock.phase(), 0);
    }

    #[test]
    fn clock_handles_a_long_frame_without_losing_sends() {
        let mut clock = InputClock::new();
        assert_eq!(clock.advance_micros(1_000_000), 30);
        assert_eq!(clock.phase(), 0);
        assert_eq!(clock.advance_micros(33_333), 0);
        assert_eq!(clock.advance_micros(34), 1);
    }

    #[test]
    fn ring_index_follows_the_tick_wrap() {
        assert_eq!(history_index(0), 0);
        assert_eq!(history_index(127), 127);
        assert_eq!(history_index(128), 0);
        assert_eq!(history_index(u32::MAX), 127);
    }

    #[test]
    fn disconnected_sender_ignores_poll() {
        let mut input = ClientInput::new();
        let mut out = [0_u8; INPUT_PACKET_LEN];
        assert!(!input.is_connected());
        assert_eq!(input.poll(1_000_000, sample(), &mut out), Ok(None));
        assert_eq!(input.sent_commands(), 0);
        input.set_connected(true);
        assert_eq!(input.poll(1_000, sample(), &mut out), Ok(None));
    }
}
