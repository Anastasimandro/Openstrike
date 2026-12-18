// Copyright (c) 2026 OpenStrike Project
// reconcile.rs is part of OpenStrike.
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

//! Client-side reconciliation (`13c-3`, `multiplayer/04_SNAPSHOTS_PREDICCION.md`
//! §6).
//!
//! When a `PKT_SNAPSHOT` arrives, [`Reconciler`] compares the prediction at the
//! header's `lastInputTick` with the authoritative state of the local player:
//!
//! 1. `lastInputTick == 0` → the host has not applied any input yet; nothing is
//!    reconciled ([`ReconcileAction::Waiting`]).
//! 2. A future `lastInputTick` (relative to `server_tick` or to the last
//!    predicted tick) or an invalid local state → discarded
//!    ([`ReconcileAction::Discarded`]).
//! 3. `lastInputTick` is not in the 128-tick prediction ring → snap to the host
//!    state ([`ReconcileAction::Snapped`]).
//! 4. `error = distance(predicted_pos_at_lastInputTick, host_pos)`.
//!    An error below [`RECONCILE_THRESHOLD`] (1.0 u of `06`) is ignored
//!    ([`ReconcileAction::Ignored`]).
//! 5. An error at or above the threshold re-simulates the stored inputs from
//!    `lastInputTick + 1` to the current predicted tick, starting from the host
//!    state at `lastInputTick` ([`ReconcileAction::Corrected`]). A missing
//!    input or a failed replay snaps instead.
//!
//! The snap places the host position and velocity without smoothing, as v1
//! requires. Only the local player is corrected; the world and the other
//! players are not rewound. Nothing here allocates and there is no `unsafe`.
//!
//! The 31 B snapshot carries position, velocity and the crouch/ground/walk
//! flags, not the internal timers of [`PhysPlayer`] (`ticks_on_ground`,
//! `coyote_ticks`, `jump_buffer_ticks`, crouch transition). Replay therefore
//! starts from the predicted player's timers with the host position, velocity
//! and flags: the wire format is not extended here.

// Const-ness of accessors depends on the nightly, as in `fixed.rs` and `predict.rs`.
#![allow(clippy::missing_const_for_fn)]

use crate::map::Map;
use crate::math::Vec3;
use crate::net::predict::{phys_input_from_cmd, Prediction, PredictionEntry, PredictionError};
use crate::net::protocol::{
    InputCmd, INPUT_FLAG_JUMP, SNAPSHOT_FLAG_CROUCHED, SNAPSHOT_FLAG_ON_GROUND,
    SNAPSHOT_FLAG_WALKING,
};
use crate::net::snapshot::{PlayerState, SnapshotHeader};
use crate::physics::{Broadphase, PhysPlayer, CROUCH_HEIGHT_DUCK, CROUCH_HEIGHT_STAND};
use crate::types::TICK_DT;

/// Reconciliation threshold of `06_REFERENCIA_GAME.md`: an error below 1.0 u
/// is a micro-error and is ignored; at 1.0 u or more the prediction corrects.
pub const RECONCILE_THRESHOLD: f32 = 1.0;

/// What [`Reconciler::reconcile`] did with one snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconcileAction {
    /// `lastInputTick == 0`: the host has not applied any input yet.
    Waiting,
    /// The snapshot was discarded: future `lastInputTick` or invalid state.
    Discarded,
    /// The error was below [`RECONCILE_THRESHOLD`]: the prediction is kept.
    Ignored,
    /// The error was at or above the threshold and the replay succeeded.
    Corrected,
    /// No history or a failed replay: the state snapped to the host.
    Snapped,
}

/// Result of the pure decision table of `multiplayer/04` §6.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReconcileDecision {
    /// `lastInputTick == 0`: do not reconcile yet.
    Waiting,
    /// Future `lastInputTick` or invalid header/state: discard.
    Discarded,
    /// There is no prediction entry for `lastInputTick`: snap.
    NoHistory,
    /// Error below the threshold: ignore the micro-error.
    Ignore {
        /// Distance between the predicted and the host position.
        error: f32,
    },
    /// Error at or above the threshold: re-simulate from the checkpoint.
    Resimulate {
        /// Distance between the predicted and the host position.
        error: f32,
    },
}

/// Aggregated reconciliation counters (diagnostics, no allocation).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReconcileCounters {
    /// Applied corrections: re-simulations plus snaps.
    pub corrections: u32,
    /// Corrections that snapped (no history or failed replay).
    pub snaps: u32,
    /// Snapshots whose measured error was below [`RECONCILE_THRESHOLD`].
    pub ignored: u32,
    /// Snapshots discarded (future `lastInputTick` or invalid state).
    pub discarded: u32,
    /// Number of measured errors (`ignored` plus corrections with a history
    /// entry; a snap without history has no error to measure).
    pub errors: u32,
    /// Mean of the measured errors.
    pub mean_error: f32,
    /// Maximum measured error.
    pub max_error: f32,
}

impl ReconcileCounters {
    // Diagnostic counter converted for the running mean; mean_error is f32 as
    // every value of the loop (04_REFERENCIA_C99.md §2).
    #[allow(clippy::cast_precision_loss)]
    fn record_error(&mut self, error: f32) {
        self.errors = self.errors.saturating_add(1);
        let count = self.errors as f32;
        self.mean_error += (error - self.mean_error) / count;
        if error > self.max_error {
            self.max_error = error;
        }
    }
}

/// Result of applying the decision table to one snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReconcileOutcome {
    /// Action taken.
    pub action: ReconcileAction,
    /// `lastInputTick` of the snapshot.
    pub tick: u32,
    /// Measured error, or `None` when there was no history to compare.
    pub error: Option<f32>,
    /// Ticks re-simulated from the host checkpoint (0 for a snap or no change).
    pub replayed: u32,
    /// Local player state after the call.
    pub player: PhysPlayer,
}

/// The pure decision table of `multiplayer/04` §6 (steps 1–5 and the future
/// check of §10).
///
/// It changes nothing and needs no map: the caller passes the prediction ring,
/// the snapshot header and the local player state from that snapshot.
#[must_use]
pub fn decide(
    prediction: &Prediction,
    header: &SnapshotHeader,
    local_state: &PlayerState,
) -> ReconcileDecision {
    if header.validate().is_err() || local_state.validate().is_err() {
        return ReconcileDecision::Discarded;
    }
    let last_input_tick = header.last_input_tick;
    if last_input_tick == 0 {
        return ReconcileDecision::Waiting;
    }
    if last_input_tick
        .wrapping_sub(header.server_tick)
        .cast_signed()
        > 0
    {
        return ReconcileDecision::Discarded;
    }
    if let Some(current) = prediction.last_tick() {
        if last_input_tick.wrapping_sub(current).cast_signed() > 0 {
            return ReconcileDecision::Discarded;
        }
    }
    let Some(entry) = prediction.state_at(last_input_tick) else {
        return ReconcileDecision::NoHistory;
    };
    let error = entry.pos.sub(local_state.pos).length();
    if error < RECONCILE_THRESHOLD {
        ReconcileDecision::Ignore { error }
    } else {
        ReconcileDecision::Resimulate { error }
    }
}

/// Local prediction plus its reconciliation: 128-tick ring of [`Prediction`]
/// and the [`ReconcileCounters`].
///
/// The client calls [`Self::predict`] every tick as it called
/// [`Prediction::predict`] in `13c-2`, and [`Self::reconcile`] when a snapshot
/// arrives (20 Hz, not every frame).
#[derive(Clone, Debug, Default)]
pub struct Reconciler {
    prediction: Prediction,
    counters: ReconcileCounters,
}

impl Reconciler {
    /// Creates a reconciler around `prediction`.
    #[must_use]
    pub fn new(prediction: Prediction) -> Self {
        Self {
            prediction,
            counters: ReconcileCounters::default(),
        }
    }

    /// Creates a reconciler with a fresh [`PhysPlayer::at`] at `spawn`.
    #[must_use]
    pub fn at(spawn: Vec3) -> Self {
        Self::new(Prediction::at(spawn))
    }

    /// The underlying prediction ring.
    #[must_use]
    pub fn prediction(&self) -> &Prediction {
        &self.prediction
    }

    /// Current corrected local player.
    #[must_use]
    pub fn player(&self) -> &PhysPlayer {
        self.prediction.player()
    }

    /// Current corrected position of the feet.
    #[must_use]
    pub fn pos(&self) -> Vec3 {
        self.prediction.pos()
    }

    /// Current corrected velocity.
    #[must_use]
    pub fn vel(&self) -> Vec3 {
        self.prediction.vel()
    }

    /// Last predicted tick, or `None` before the first prediction or after a
    /// snap that reset the ring.
    #[must_use]
    pub fn last_tick(&self) -> Option<u32> {
        self.prediction.last_tick()
    }

    /// Counters of all reconciliations so far.
    #[must_use]
    pub fn counters(&self) -> ReconcileCounters {
        self.counters
    }

    /// Runs one 64 Hz prediction tick (delegates to [`Prediction::predict`]).
    ///
    /// # Errors
    ///
    /// Returns [`PredictionError::Invalid`] for a command refused by
    /// [`InputCmd::validate`] and [`PredictionError::TickOrder`] when the tick
    /// is equal to or older than the last one.
    pub fn predict(
        &mut self,
        cmd: InputCmd,
        map: &Map,
        broadphase: &Broadphase,
    ) -> Result<PredictionEntry, PredictionError> {
        self.prediction.predict(cmd, map, broadphase)
    }

    /// Applies the decision table of `multiplayer/04` §6 to one snapshot.
    ///
    /// `local_state` is the local player's entry of that snapshot (its
    /// `pos`/`vel` are already at `header.last_input_tick` for the recipient,
    /// as `build_snapshot` of `13b-3` does). The counters are updated for every
    /// call; `player` in the outcome and in [`Self::player`] is the state after
    /// the call.
    #[must_use]
    pub fn reconcile(
        &mut self,
        header: &SnapshotHeader,
        local_state: &PlayerState,
        map: &Map,
        broadphase: &Broadphase,
    ) -> ReconcileOutcome {
        let tick = header.last_input_tick;
        match decide(&self.prediction, header, local_state) {
            ReconcileDecision::Waiting => self.outcome(ReconcileAction::Waiting, tick, None, 0),
            ReconcileDecision::Discarded => {
                self.counters.discarded = self.counters.discarded.saturating_add(1);
                self.outcome(ReconcileAction::Discarded, tick, None, 0)
            }
            ReconcileDecision::NoHistory => {
                self.snap(local_state);
                self.counters.corrections = self.counters.corrections.saturating_add(1);
                self.counters.snaps = self.counters.snaps.saturating_add(1);
                self.outcome(ReconcileAction::Snapped, tick, None, 0)
            }
            ReconcileDecision::Ignore { error } => {
                self.counters.ignored = self.counters.ignored.saturating_add(1);
                self.counters.record_error(error);
                self.outcome(ReconcileAction::Ignored, tick, Some(error), 0)
            }
            ReconcileDecision::Resimulate { error } => {
                let template = *self.prediction.player();
                let host_player = player_from_state(local_state, &template);
                let Some((corrected, replayed)) =
                    replay_player(&self.prediction, tick, host_player, map, broadphase)
                else {
                    self.prediction = Prediction::new(host_player);
                    self.counters.corrections = self.counters.corrections.saturating_add(1);
                    self.counters.snaps = self.counters.snaps.saturating_add(1);
                    self.counters.record_error(error);
                    return self.outcome(ReconcileAction::Snapped, tick, Some(error), 0);
                };
                let rebuilt = if jump_edge_matches(&self.prediction, tick, replayed) {
                    rebuild_prediction(&self.prediction, tick, host_player, map, broadphase)
                } else {
                    None
                };
                self.prediction = rebuilt.unwrap_or_else(|| Prediction::new(corrected));
                self.counters.corrections = self.counters.corrections.saturating_add(1);
                self.counters.record_error(error);
                self.outcome(ReconcileAction::Corrected, tick, Some(error), replayed)
            }
        }
    }

    fn snap(&mut self, local_state: &PlayerState) {
        let template = *self.prediction.player();
        let snapped = player_from_state(local_state, &template);
        self.prediction = Prediction::new(snapped);
    }

    fn outcome(
        &self,
        action: ReconcileAction,
        tick: u32,
        error: Option<f32>,
        replayed: u32,
    ) -> ReconcileOutcome {
        ReconcileOutcome {
            action,
            tick,
            error,
            replayed,
            player: *self.prediction.player(),
        }
    }
}

/// Builds a [`PhysPlayer`] starting from the authoritative snapshot state.
///
/// Position, velocity and the crouch/ground/walk flags come from the wire;
/// the internal timers and `hull_pass` come from `template` because the 31 B
/// state does not carry them. When the crouch flag differs from the template
/// the crouch box starts at rest at the height of that flag.
fn player_from_state(state: &PlayerState, template: &PhysPlayer) -> PhysPlayer {
    let mut player = *template;
    player.pos = state.pos;
    player.vel = state.vel;
    player.on_ground = state.flags & SNAPSHOT_FLAG_ON_GROUND != 0;
    let crouched = state.flags & SNAPSHOT_FLAG_CROUCHED != 0;
    player.walking = state.flags & SNAPSHOT_FLAG_WALKING != 0;
    let crouch_changed = crouched != template.crouched;
    player.crouched = crouched;
    if crouch_changed {
        player.crouch_target = if crouched {
            CROUCH_HEIGHT_DUCK
        } else {
            CROUCH_HEIGHT_STAND
        };
        player.crouch_height = player.crouch_target;
        player.crouch_transition = 0;
    }
    if !player.on_ground {
        player.ticks_on_ground = 0;
    }
    player
}

/// Replays the stored inputs from `last_input_tick + 1` to the last predicted
/// tick, starting from `host_player`.
///
/// Returns the re-simulated state and the number of ticks replayed, or `None`
/// when an input is missing, invalid or the simulation goes non-finite.
fn replay_player(
    history: &Prediction,
    last_input_tick: u32,
    host_player: PhysPlayer,
    map: &Map,
    broadphase: &Broadphase,
) -> Option<(PhysPlayer, u32)> {
    let current = history.last_tick()?;
    let steps_signed = current.wrapping_sub(last_input_tick).cast_signed();
    if steps_signed < 0 {
        return None;
    }
    let steps = steps_signed.unsigned_abs();
    let previous = history.state_at(last_input_tick)?;
    let mut jump_held = previous.input.flags & INPUT_FLAG_JUMP != 0;
    let mut player = host_player;
    for offset in 1..=steps {
        let tick = last_input_tick.wrapping_add(offset);
        let cmd = history.input_at(tick)?;
        if cmd.validate().is_err() {
            return None;
        }
        let input = phys_input_from_cmd(cmd, jump_held);
        jump_held = input.jump_held;
        player.tick(&input, map, broadphase, TICK_DT);
        if !finite_vec(player.pos) || !finite_vec(player.vel) {
            return None;
        }
    }
    Some((player, steps))
}

/// `true` when a fresh [`Prediction`] reproduces the same jump edge as
/// [`replay_player`] on the first replayed tick.
///
/// A fresh `Prediction` starts with `jump_held = false`; the replay of
/// `13c-2` derives the edge from the input stored at `last_input_tick`. The
/// edge differs only when the jump flag was already held at `last_input_tick`
/// and is still held on the first replayed tick.
fn jump_edge_matches(history: &Prediction, last_input_tick: u32, replayed: u32) -> bool {
    if replayed == 0 {
        return true;
    }
    let previous_held = history
        .state_at(last_input_tick)
        .is_some_and(|entry| entry.input.flags & INPUT_FLAG_JUMP != 0);
    let first_held = history
        .input_at(last_input_tick.wrapping_add(1))
        .is_some_and(|cmd| cmd.flags & INPUT_FLAG_JUMP != 0);
    !(previous_held && first_held)
}

/// Re-simulates the stored inputs into a fresh [`Prediction`] so the 128-tick
/// ring stays populated after a correction.
fn rebuild_prediction(
    history: &Prediction,
    last_input_tick: u32,
    host_player: PhysPlayer,
    map: &Map,
    broadphase: &Broadphase,
) -> Option<Prediction> {
    let current = history.last_tick()?;
    let steps_signed = current.wrapping_sub(last_input_tick).cast_signed();
    if steps_signed < 0 {
        return None;
    }
    let steps = steps_signed.unsigned_abs();
    let mut rebuilt = Prediction::new(host_player);
    for offset in 1..=steps {
        let tick = last_input_tick.wrapping_add(offset);
        let cmd = history.input_at(tick)?;
        if cmd.validate().is_err() {
            return None;
        }
        rebuilt.predict(cmd, map, broadphase).ok()?;
        if !finite_vec(rebuilt.pos()) || !finite_vec(rebuilt.vel()) {
            return None;
        }
    }
    Some(rebuilt)
}

#[inline]
fn finite_vec(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::snapshot::SnapshotPhase;

    fn header(server_tick: u32, last_input_tick: u32) -> SnapshotHeader {
        SnapshotHeader {
            num_players: 1,
            round: 1,
            server_tick,
            phase: SnapshotPhase::Active,
            score_ct: 0,
            score_t: 0,
            last_input_tick,
        }
    }

    fn state_at(pos: Vec3) -> PlayerState {
        PlayerState {
            id: 1,
            pos,
            vel: Vec3::new(10.0, 0.0, -20.0),
            yaw: 0,
            pitch: 0,
            hp: 100,
            flags: SNAPSHOT_FLAG_ON_GROUND,
        }
    }

    #[test]
    fn decision_handles_waiting_future_and_no_history_without_a_map() {
        let prediction = Prediction::at(Vec3::new(1.0, 2.0, 3.0));
        let local = state_at(Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(
            decide(&prediction, &header(10, 0), &local),
            ReconcileDecision::Waiting
        );
        assert_eq!(
            decide(&prediction, &header(10, 11), &local),
            ReconcileDecision::Discarded
        );
        assert_eq!(
            decide(&prediction, &header(10, 5), &local),
            ReconcileDecision::NoHistory
        );
        let mut invalid = local;
        invalid.pos.x = f32::NAN;
        assert_eq!(
            decide(&prediction, &header(10, 5), &invalid),
            ReconcileDecision::Discarded
        );
        let mut bad_header = header(10, 5);
        bad_header.num_players = 11;
        assert_eq!(
            decide(&prediction, &bad_header, &local),
            ReconcileDecision::Discarded
        );
    }

    #[test]
    fn counters_track_running_mean_and_max_error() {
        let mut counters = ReconcileCounters::default();
        counters.record_error(0.25);
        counters.record_error(0.75);
        counters.record_error(2.0);
        assert_eq!(counters.errors, 3);
        assert!((counters.mean_error - 1.0).abs() < 1e-6);
        assert_eq!(counters.max_error, 2.0);
    }

    #[test]
    fn player_from_state_takes_wire_flags_and_keeps_the_timers() {
        let mut template = PhysPlayer::at(Vec3::new(0.0, 0.0, 0.0));
        template.ticks_on_ground = 9;
        template.coyote_ticks = 2;
        let mut state = state_at(Vec3::new(4.0, 1.0, -2.0));
        state.flags = SNAPSHOT_FLAG_CROUCHED | SNAPSHOT_FLAG_WALKING;
        let player = player_from_state(&state, &template);
        assert_eq!(player.pos, state.pos);
        assert_eq!(player.vel, state.vel);
        assert!(!player.on_ground);
        assert!(player.crouched);
        assert!(player.walking);
        assert_eq!(player.crouch_height, CROUCH_HEIGHT_DUCK);
        assert_eq!(player.crouch_target, CROUCH_HEIGHT_DUCK);
        assert_eq!(player.crouch_transition, 0);
        assert_eq!(player.ticks_on_ground, 0);
        assert_eq!(player.coyote_ticks, 2);
        assert!(player.hull_pass);
    }
}
