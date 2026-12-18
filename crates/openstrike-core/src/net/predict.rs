// Copyright (c) 2026 OpenStrike Project
// predict.rs is part of OpenStrike.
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

//! Local client prediction (`13c-2`, `multiplayer/04_SNAPSHOTS_PREDICCION.md`
//! §5).
//!
//! [`Prediction`] runs the same 64 Hz [`PhysPlayer::tick`] as the host with
//! the local [`InputCmd`] the client sends (`13c-1`), so the local player
//! moves at once without waiting for a snapshot. Every predicted tick is kept
//! in a fixed ring of [`PREDICTION_HISTORY_LEN`] (128) entries
//! `{ tick, pos, vel, input }`; [`Prediction::state_at`] answers a tick of the
//! ring for the reconciliation of `13c-3`.
//!
//! - The tick is the simulation tick: `TICK_DT = 1/64` s, no other value.
//! - Only movement is predicted. Damage, death, economy and rounds stay with
//!   the host; this module has no field and no call for them.
//! - The ring overwrites the oldest entry on wrap and counts it
//!   ([`Prediction::overwritten`]); a lookup verifies the stored tick, so an
//!   overwritten or never written slot is `None`, never stale data.
//! - A command with a non-increasing tick (duplicate, late) or a command
//!   refused by [`InputCmd::validate`] is rejected and counted
//!   ([`Prediction::rejected`]) without touching the player or the ring.
//! - Nothing here allocates and there is no `unsafe`.

// Const-ness of accessors depends on the nightly, as in `fixed.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;

use crate::map::Map;
use crate::math::Vec3;
use crate::net::client_input::INPUT_HISTORY_LEN;
use crate::net::protocol::{
    InputCmd, InputError, INPUT_FLAG_CROUCH, INPUT_FLAG_JUMP, INPUT_FLAG_WALK,
};
use crate::physics::{Broadphase, PhysInput, PhysPlayer};
use crate::types::TICK_DT;

/// Entries kept in the prediction ring: 128 ticks = 2 s at 64 Hz
/// (`06_REFERENCIA_GAME.md` `HISTORIAL_LEN`), the same depth as the input
/// ring of `13c-1`.
pub const PREDICTION_HISTORY_LEN: usize = INPUT_HISTORY_LEN;

/// Modulus of the ring in `u32` for the tick arithmetic (`2^32 % 128 == 0`,
/// so the wrap of the tick keeps the index continuous).
const HISTORY_MOD: u32 = 128;

/// Smallest wish direction that counts as movement (the caller of `pmove`
/// normalises the direction, as `Look::wish` does in the app).
const MIN_WISH_LENGTH: f32 = 0.001;

/// One predicted tick: the state after [`PhysPlayer::tick`] and the command
/// that produced it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PredictionEntry {
    /// Client simulation tick the command was predicted at.
    pub tick: u32,
    /// Predicted position of the feet after the tick.
    pub pos: Vec3,
    /// Predicted velocity after the tick.
    pub vel: Vec3,
    /// Command that was simulated (kept for the re-simulation of `13c-3`).
    pub input: InputCmd,
}

impl Default for PredictionEntry {
    fn default() -> Self {
        Self {
            tick: 0,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            input: InputCmd::zero(0),
        }
    }
}

/// Why a command was not predicted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredictionError {
    /// [`InputCmd::validate`] refused the command (NaN, wish > 1, reserved
    /// bits).
    Invalid(InputError),
    /// The tick is equal to or older than the last predicted tick (wrapping
    /// signed difference).
    TickOrder,
}

impl fmt::Display for PredictionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(err) => write!(f, "invalid prediction input: {err}"),
            Self::TickOrder => f.write_str("prediction tick is not newer than the last tick"),
        }
    }
}

impl std::error::Error for PredictionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Invalid(err) => Some(err),
            Self::TickOrder => None,
        }
    }
}

impl From<InputError> for PredictionError {
    fn from(err: InputError) -> Self {
        Self::Invalid(err)
    }
}

/// Converts a wire [`InputCmd`] into the [`PhysInput`] of one tick.
///
/// - `wish_x`/`wish_z` are the world-space direction on the XZ plane; a
///   direction longer than [`MIN_WISH_LENGTH`] is normalised, exactly like
///   `Look::wish` in the app, and anything shorter is no movement.
/// - `flags` bit 0 is `saltar_held`: `jump` is the rising edge against
///   `jump_held_before` (the flag on the previous tick), so holding SPACE
///   jumps once. `jump_held` carries the held state for the jump cut.
/// - `flags` bits 1 and 2 are the held crouch and walk keys. The other flags
///   (fire, reload, use) are not movement and are ignored here.
#[inline]
#[must_use]
pub fn phys_input_from_cmd(cmd: InputCmd, jump_held_before: bool) -> PhysInput {
    let wish = Vec3::new(cmd.wish_x, 0.0, cmd.wish_z);
    let wish_dir = if wish.length() > MIN_WISH_LENGTH {
        wish.normalize()
    } else {
        Vec3::ZERO
    };
    let jump_held = cmd.flags & INPUT_FLAG_JUMP != 0;
    PhysInput {
        wish_dir,
        jump: jump_held && !jump_held_before,
        jump_held,
        crouch: cmd.flags & INPUT_FLAG_CROUCH != 0,
        walk: cmd.flags & INPUT_FLAG_WALK != 0,
    }
}

/// Predicted local player with its 128-tick history ring.
#[derive(Clone, Debug)]
pub struct Prediction {
    player: PhysPlayer,
    entries: [PredictionEntry; PREDICTION_HISTORY_LEN],
    valid: [bool; PREDICTION_HISTORY_LEN],
    len: usize,
    overwritten: u32,
    rejected: u32,
    last_tick: Option<u32>,
    jump_held: bool,
}

impl Default for Prediction {
    fn default() -> Self {
        Self::new(PhysPlayer::default())
    }
}

impl Prediction {
    /// Creates a prediction that starts from `player` (for example the state
    /// of the host or a spawn).
    #[must_use]
    pub fn new(player: PhysPlayer) -> Self {
        Self {
            player,
            entries: [PredictionEntry::default(); PREDICTION_HISTORY_LEN],
            valid: [false; PREDICTION_HISTORY_LEN],
            len: 0,
            overwritten: 0,
            rejected: 0,
            last_tick: None,
            jump_held: false,
        }
    }

    /// Creates a prediction with a fresh [`PhysPlayer::at`] at `spawn`.
    #[must_use]
    pub fn at(spawn: Vec3) -> Self {
        Self::new(PhysPlayer::at(spawn))
    }

    /// Current predicted player; the local render reads it without waiting
    /// for the host.
    #[must_use]
    pub fn player(&self) -> &PhysPlayer {
        &self.player
    }

    /// Current predicted position of the feet.
    #[must_use]
    pub fn pos(&self) -> Vec3 {
        self.player.pos
    }

    /// Current predicted velocity.
    #[must_use]
    pub fn vel(&self) -> Vec3 {
        self.player.vel
    }

    /// Last predicted tick, or `None` before the first prediction.
    #[must_use]
    pub fn last_tick(&self) -> Option<u32> {
        self.last_tick
    }

    /// Entries currently held in the ring (up to
    /// [`PREDICTION_HISTORY_LEN`]).
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// `true` while the ring holds no entry.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Entries overwritten because the ring was full (overflow signal).
    #[must_use]
    pub fn overwritten(&self) -> u32 {
        self.overwritten
    }

    /// Commands refused by [`Self::predict`] (invalid or out of order).
    #[must_use]
    pub fn rejected(&self) -> u32 {
        self.rejected
    }

    /// Entry stored for `tick`, or `None` when the tick was never predicted
    /// or was overwritten by the ring.
    #[must_use]
    pub fn state_at(&self, tick: u32) -> Option<PredictionEntry> {
        let index = history_index(tick);
        let valid = self.valid.get(index).copied().unwrap_or(false);
        let entry = self.entries.get(index).copied()?;
        if valid && entry.tick == tick {
            Some(entry)
        } else {
            None
        }
    }

    /// Command stored for `tick`, or `None` when it is not in the ring.
    #[must_use]
    pub fn input_at(&self, tick: u32) -> Option<InputCmd> {
        self.state_at(tick).map(|entry| entry.input)
    }

    /// Runs one 64 Hz [`PhysPlayer::tick`] with `cmd`, stores the result in
    /// the ring and returns the entry.
    ///
    /// `cmd.tick` must be newer than the last predicted tick (wrapping signed
    /// difference) and the command must pass [`InputCmd::validate`].
    ///
    /// # Errors
    ///
    /// Returns [`PredictionError::Invalid`] when the command is refused by
    /// [`InputCmd::validate`] and [`PredictionError::TickOrder`] when the
    /// tick is equal to or older than the last one. Nothing is stored and the
    /// player does not move on error.
    pub fn predict(
        &mut self,
        cmd: InputCmd,
        map: &Map,
        broadphase: &Broadphase,
    ) -> Result<PredictionEntry, PredictionError> {
        if let Err(err) = cmd.validate() {
            self.rejected = self.rejected.saturating_add(1);
            return Err(PredictionError::Invalid(err));
        }
        if let Some(last) = self.last_tick {
            if cmd.tick.wrapping_sub(last).cast_signed() <= 0 {
                self.rejected = self.rejected.saturating_add(1);
                return Err(PredictionError::TickOrder);
            }
        }

        let physics = phys_input_from_cmd(cmd, self.jump_held);
        self.player.tick(&physics, map, broadphase, TICK_DT);
        self.jump_held = physics.jump_held;

        let entry = PredictionEntry {
            tick: cmd.tick,
            pos: self.player.pos,
            vel: self.player.vel,
            input: cmd,
        };
        self.store(entry);
        self.last_tick = Some(cmd.tick);
        Ok(entry)
    }

    fn store(&mut self, entry: PredictionEntry) {
        let index = history_index(entry.tick);
        let was_valid = self.valid.get(index).copied().unwrap_or(false);
        if was_valid {
            self.overwritten = self.overwritten.saturating_add(1);
        }
        if let Some(slot) = self.entries.get_mut(index) {
            *slot = entry;
        }
        if let Some(valid) = self.valid.get_mut(index) {
            *valid = true;
        }
        if !was_valid {
            self.len = self.len.saturating_add(1).min(PREDICTION_HISTORY_LEN);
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
    use crate::net::protocol::{INPUT_FLAG_FIRE, INPUT_FLAG_RELOAD, INPUT_FLAG_USE};

    #[test]
    fn ring_index_wraps_by_128_including_the_u32_wrap() {
        assert_eq!(history_index(0), 0);
        assert_eq!(history_index(127), 127);
        assert_eq!(history_index(128), 0);
        assert_eq!(history_index(u32::MAX), 127);
        // 2^32 is a multiple of 128, so the index after u32::MAX is 0 again.
        assert_eq!(history_index(u32::MAX.wrapping_add(1)), history_index(0));
    }

    #[test]
    fn phys_input_maps_flags_and_normalises_the_wish() {
        let base = InputCmd {
            tick: 7,
            wish_x: 0.6,
            wish_z: -0.8,
            yaw: 0,
            pitch: 0,
            flags: 0,
        };
        let neutral = phys_input_from_cmd(base, false);
        assert!((neutral.wish_dir.x - 0.6).abs() < 1e-6);
        assert!((neutral.wish_dir.z + 0.8).abs() < 1e-6);
        assert_eq!(neutral.wish_dir.y, 0.0);
        assert!(!neutral.jump);
        assert!(!neutral.jump_held);
        assert!(!neutral.crouch);
        assert!(!neutral.walk);

        let zero = phys_input_from_cmd(InputCmd::zero(7), false);
        assert_eq!(zero.wish_dir, Vec3::ZERO);

        let held = InputCmd {
            flags: INPUT_FLAG_JUMP | INPUT_FLAG_CROUCH | INPUT_FLAG_WALK,
            ..base
        };
        let first = phys_input_from_cmd(held, false);
        assert!(first.jump, "the first held tick is the jump edge");
        assert!(first.jump_held);
        assert!(first.crouch);
        assert!(first.walk);
        let repeat = phys_input_from_cmd(held, true);
        assert!(!repeat.jump, "a held jump is not a second edge");
        assert!(repeat.jump_held);

        // Fire, reload and use are not movement and change nothing here.
        let buttons = InputCmd {
            flags: INPUT_FLAG_FIRE | INPUT_FLAG_RELOAD | INPUT_FLAG_USE,
            ..base
        };
        assert_eq!(phys_input_from_cmd(buttons, false), neutral);
    }

    #[test]
    fn error_display_and_conversion() {
        let invalid = PredictionError::from(InputError::NonFinite);
        assert_eq!(invalid, PredictionError::Invalid(InputError::NonFinite));
        assert!(invalid.to_string().contains("not finite"));
        assert!(std::error::Error::source(&invalid).is_some());
        assert_eq!(
            PredictionError::TickOrder.to_string(),
            "prediction tick is not newer than the last tick"
        );
        assert!(std::error::Error::source(&PredictionError::TickOrder).is_none());
    }

    #[test]
    fn empty_prediction_answers_none_and_counts_nothing() {
        let prediction = Prediction::at(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(prediction.pos(), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(prediction.vel(), Vec3::ZERO);
        assert_eq!(prediction.last_tick(), None);
        assert!(prediction.is_empty());
        assert_eq!(prediction.len(), 0);
        assert_eq!(prediction.overwritten(), 0);
        assert_eq!(prediction.rejected(), 0);
        assert_eq!(prediction.state_at(0), None);
        assert_eq!(prediction.input_at(0), None);
        let empty = PredictionEntry::default();
        assert_eq!(empty.tick, 0);
        assert_eq!(empty.pos, Vec3::ZERO);
        assert_eq!(empty.input, InputCmd::zero(0));
        let default = Prediction::default();
        assert_eq!(default.len(), 0);
        assert_eq!(default.last_tick(), None);
    }
}
