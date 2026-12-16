// Copyright (c) 2026 OpenStrike Project
// rounds.rs is part of OpenStrike.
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

//! Round phases and timer (`10a`): the state machine of one match.
//!
//! The machine follows the values of `06_REFERENCIA_GAME.md`:
//!
//! - phases `FREEZE -> BUY -> ACTIVE -> POST -> next round`;
//! - `FREEZE_TIME_S` 7 s (448 ticks at 64 Hz);
//! - `BUY_TIME_S` 20 s (1 280 ticks), the first 20 s of the 1:55 round, so
//!   `ACTIVE` lasts the other 95 s (6 080 ticks);
//! - `RONDAS_PARA_GANAR` 16 of a best-of-30 match and `CAMBIO_LADO_RONDA` 16:
//!   the sides swap at the start of round 16.
//!
//! `06` defines no duration for `POST`: [`POST_TICKS`] is 5 s and is a TUNING
//! value (recorded in `sistemas/06_RONDAS_ECONOMIA_C4.md`).
//!
//! The time source is the 64 Hz tick: `tick` counts ticks that the caller
//! injects, never the wall clock. The machine allocates nothing and is pure
//! `Copy` state plus a fixed event queue, so it gives the same bits on Windows
//! and Linux. The host decides the result and reads it from the queue as a
//! [`RoundEvent`] to send it as a reliable round event (`13d-*`).
//!
//! The reset of players, grenades and the bomb lives in the [`RoundReset`]
//! trait. A system that does not exist yet (weapons `8d`, C4 `10c`, the player
//! list of the host) uses [`NullReset`] or its own implementation; the round
//! machine itself resets only the timers, the phase and the score.

// Whether an accessor is `const` is not part of the `10a` contract and the
// answer differs between nightlies, as in `fixed.rs` and `hud_state.rs`.
#![allow(clippy::missing_const_for_fn)]

use crate::fixed::FixedVec;
use crate::game::health::Team;
use crate::hud_state::HudPhase;

/// Duration of `FREEZE_TIME_S` (7 s of `06`) in 64 Hz ticks.
pub const FREEZE_TICKS: u32 = 7 * crate::types::TICK_RATE;

/// Duration of `BUY_TIME_S` (20 s of `06`) in 64 Hz ticks.
pub const BUY_TICKS: u32 = 20 * crate::types::TICK_RATE;

/// Duration of `TIEMPO_RONDA_S` (1:55 of `06` = 115 s) in 64 Hz ticks.
///
/// The buy window is the first 20 s of this time, so
/// [`ACTIVE_TICKS`] = `ROUND_TIME_TICKS - BUY_TICKS` (95 s).
pub const ROUND_TIME_TICKS: u32 = 115 * crate::types::TICK_RATE;

/// Duration of the `ACTIVE` phase in 64 Hz ticks (95 s).
pub const ACTIVE_TICKS: u32 = ROUND_TIME_TICKS - BUY_TICKS;

/// Duration of the `POST` phase in 64 Hz ticks (5 s).
///
/// TUNING: `06_REFERENCIA_GAME.md` defines no duration for `POST`.
pub const POST_TICKS: u32 = 5 * crate::types::TICK_RATE;

/// `RONDAS_PARA_GANAR` of `06`: 16 rounds win the match.
pub const ROUNDS_TO_WIN: u8 = 16;

/// `CAMBIO_LADO_RONDA` of `06`: the sides swap at the start of round 16.
pub const SIDE_SWAP_ROUND: u16 = 16;

/// Best-of-30 format of `06`: at most 30 rounds are played.
pub const MAX_ROUNDS: u16 = 30;

/// Capacity of the round event queue of one tick burst.
pub const EVENTS_MAX: usize = 16;

/// The four phases of a round (`FASE_FREEZE`, `FASE_COMPRA`, `FASE_ACTIVA`,
/// `FASE_POST`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoundPhase {
    /// `FASE_FREEZE`: players frozen, preparation.
    #[default]
    Freeze,
    /// `FASE_COMPRA`: the 20 s buy window at the start of the round.
    Buy,
    /// `FASE_ACTIVA`: the round is live.
    Active,
    /// `FASE_POST`: the result is shown; the next round is prepared.
    Post,
}

impl RoundPhase {
    /// The phase of the HUD (`7b`); the name mirrors [`HudPhase`].
    #[inline]
    #[must_use]
    pub const fn hud_phase(self) -> HudPhase {
        match self {
            Self::Freeze => HudPhase::Freeze,
            Self::Buy => HudPhase::Buy,
            Self::Active => HudPhase::Live,
            Self::Post => HudPhase::Post,
        }
    }
}

/// The results of `06` (`CT_ELIMINO`, `T_ELIMINO`, `BOMBA_EXPLOTO`,
/// `BOMBA_DESACTIVADA`, `TIEMPO_AGOTADO`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundResult {
    /// The Counter-Terrorists eliminated all Terrorists.
    CtEliminates,
    /// The Terrorists eliminated all Counter-Terrorists.
    TEliminates,
    /// The bomb exploded.
    BombExploded,
    /// The bomb was defused.
    BombDefused,
    /// The round time ran out without a planted bomb.
    TimeExpired,
}

impl RoundResult {
    /// The team that wins the round with this result.
    ///
    /// `TimeExpired` goes to the Counter-Terrorists (`sistemas/06` §2).
    /// `BombExploded` goes to the Terrorists and `BombDefused` to the
    /// Counter-Terrorists.
    #[inline]
    #[must_use]
    pub const fn winner(self) -> Team {
        match self {
            Self::CtEliminates | Self::BombDefused | Self::TimeExpired => Team::Ct,
            Self::TEliminates | Self::BombExploded => Team::T,
        }
    }
}

/// What the host reports to the round machine on each 64 Hz tick.
///
/// The host is the authority (`sistemas/06` §2): it counts the living players
/// and reports the bomb state of `10c`. The round machine never guesses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoundInput {
    /// Living Counter-Terrorists at this tick.
    pub ct_alive: u8,
    /// Living Terrorists at this tick.
    pub t_alive: u8,
    /// True on the tick the C4 exploded (`10c`).
    pub bomb_exploded: bool,
    /// True on the tick the C4 was defused (`10c`).
    pub bomb_defused: bool,
}

impl RoundInput {
    /// An input with only the two living counts: no bomb event.
    #[inline]
    #[must_use]
    pub const fn alive(ct_alive: u8, t_alive: u8) -> Self {
        Self {
            ct_alive,
            t_alive,
            bomb_exploded: false,
            bomb_defused: false,
        }
    }

    /// The elimination result of this tick, or `None` while both teams have a
    /// living player. If both teams are empty in the same tick the round goes
    /// to the Counter-Terrorists, as with no planted bomb.
    #[inline]
    #[must_use]
    fn elimination(self) -> Option<RoundResult> {
        if self.t_alive == 0 {
            Some(RoundResult::CtEliminates)
        } else if self.ct_alive == 0 {
            Some(RoundResult::TEliminates)
        } else {
            None
        }
    }

    /// The bomb result of this tick.
    ///
    /// An explosion wins over a defuse in the same tick: the bomb is gone and
    /// the Terrorists reached their objective.
    #[inline]
    #[must_use]
    fn bomb(self) -> Option<RoundResult> {
        if self.bomb_exploded {
            Some(RoundResult::BombExploded)
        } else if self.bomb_defused {
            Some(RoundResult::BombDefused)
        } else {
            None
        }
    }
}

/// What the round machine tells the reset callback when a round begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundStart {
    /// Round number, from 1 to [`MAX_ROUNDS`].
    pub round: u16,
    /// True after the side swap of round 16.
    pub swapped: bool,
}

/// The reset callbacks the host provides for the systems of a round.
///
/// `10a` does not own the players, the grenades or the bomb (`10b`, `10c`,
/// `8d`), so the round machine calls this trait and the host decides what a
/// clean state is. [`NullReset`] is the documented no-op for a test or a host
/// that has no such systems yet.
pub trait RoundReset {
    /// Restores HP, positions, weapons and the rest of one round's start.
    ///
    /// The host walks its players, uses [`Rounds::side_for`] to know the side
    /// after the swap, and respawns each one on its spawn point (`8e`).
    fn reset_players(&mut self, start: &RoundStart);

    /// Clears every live grenade and its effect (`9a`, `9b`); default no-op.
    fn clear_grenades(&mut self) {}

    /// Clears the planted C4 (`10c`); default no-op.
    fn clear_bomb(&mut self) {}
}

/// The null reset: a host with no system to reset yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NullReset;

impl RoundReset for NullReset {
    fn reset_players(&mut self, _start: &RoundStart) {}
}

/// Kind of a round event sent to the HUD and the network.
///
/// `Default` is `RoundStarted`, the first event of a match, because the empty
/// slot of the fixed queue of `FixedVec` needs a value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoundEventKind {
    /// A round began (freeze phase entered).
    #[default]
    RoundStarted,
    /// The phase changed.
    PhaseChanged,
    /// The round ended with a result and a score change.
    RoundEnded,
    /// The sides swapped.
    SideSwapped,
    /// The match ended (a team reached 16 rounds or 30 rounds were played).
    MatchEnded,
}

/// One event of the round machine: the payload of the reliable round event.
///
/// `Default` is the empty event that fills the fixed queue of `FixedVec`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoundEvent {
    /// Kind of the event.
    pub kind: RoundEventKind,
    /// Tick count of the machine since it started.
    pub tick: u32,
    /// Round number, from 1 to [`MAX_ROUNDS`].
    pub round: u16,
    /// Phase after the event.
    pub phase: RoundPhase,
    /// Result of the round, when the event is `RoundEnded` or `MatchEnded`.
    pub result: Option<RoundResult>,
    /// Winner of the round or of the match, when there is one.
    pub winner: Option<Team>,
    /// Counter-Terrorist score after the event.
    pub ct_score: u8,
    /// Terrorist score after the event.
    pub t_score: u8,
    /// True after the side swap of round 16.
    pub swapped: bool,
}

/// The round state machine of one match (`10a`).
///
/// It holds the phase, the phase timer, the round number, both scores, the
/// swap flag and the result of the last round. Every field is `Copy` and the
/// event queue is a fixed array, so the 64 Hz tick never allocates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rounds {
    phase: RoundPhase,
    ticks_left: u32,
    round: u16,
    ct_score: u8,
    t_score: u8,
    swapped: bool,
    result: Option<RoundResult>,
    match_over: bool,
    match_winner: Option<Team>,
    elapsed_ticks: u32,
    events: FixedVec<RoundEvent, EVENTS_MAX>,
}

impl Rounds {
    /// A fresh match: round 1 in `Freeze` with the full freeze timer.
    ///
    /// Call [`Self::start`] once with the host reset before the first tick so
    /// round 1 also gets its clean state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            phase: RoundPhase::Freeze,
            ticks_left: FREEZE_TICKS,
            round: 1,
            ct_score: 0,
            t_score: 0,
            swapped: false,
            result: None,
            match_over: false,
            match_winner: None,
            elapsed_ticks: 0,
            events: FixedVec::new(),
        }
    }

    /// Resets the systems for round 1 and emits `RoundStarted`.
    ///
    /// This is the initial clean state; [`Self::tick`] does the same for every
    /// later round.
    pub fn start(&mut self, reset: &mut impl RoundReset) {
        reset.clear_grenades();
        reset.clear_bomb();
        self.phase = RoundPhase::Freeze;
        self.ticks_left = FREEZE_TICKS;
        self.result = None;
        let begin = RoundStart {
            round: self.round,
            swapped: self.swapped,
        };
        reset.reset_players(&begin);
        self.push_event(RoundEventKind::RoundStarted, None);
    }

    /// Current phase of the round.
    #[inline]
    #[must_use]
    pub const fn phase(&self) -> RoundPhase {
        self.phase
    }

    /// Phase mapped to the enum the HUD of `7b` reads.
    #[inline]
    #[must_use]
    pub const fn hud_phase(&self) -> HudPhase {
        self.phase.hud_phase()
    }

    /// Ticks left in the current phase.
    #[inline]
    #[must_use]
    pub const fn phase_ticks_left(&self) -> u32 {
        self.ticks_left
    }

    /// Current round, from 1 to [`MAX_ROUNDS`].
    #[inline]
    #[must_use]
    pub const fn round(&self) -> u16 {
        self.round
    }

    /// Counter-Terrorist score.
    #[inline]
    #[must_use]
    pub const fn ct_score(&self) -> u8 {
        self.ct_score
    }

    /// Terrorist score.
    #[inline]
    #[must_use]
    pub const fn t_score(&self) -> u8 {
        self.t_score
    }

    /// True after the side swap of round 16.
    #[inline]
    #[must_use]
    pub const fn swapped(&self) -> bool {
        self.swapped
    }

    /// Result of the last finished round, `None` while a round is live.
    #[inline]
    #[must_use]
    pub const fn result(&self) -> Option<RoundResult> {
        self.result
    }

    /// True once the match is decided.
    #[inline]
    #[must_use]
    pub const fn is_match_over(&self) -> bool {
        self.match_over
    }

    /// Winner of the match; `None` while the match runs or after a 15-15 draw.
    #[inline]
    #[must_use]
    pub const fn match_winner(&self) -> Option<Team> {
        self.match_winner
    }

    /// Tick count since [`Self::new`], wrapping at `u32::MAX`.
    #[inline]
    #[must_use]
    pub const fn elapsed_ticks(&self) -> u32 {
        self.elapsed_ticks
    }

    /// The side a player with `base` team fights for, after the side swap.
    #[inline]
    #[must_use]
    pub const fn side_for(&self, base: Team) -> Team {
        if self.swapped {
            match base {
                Team::Ct => Team::T,
                Team::T => Team::Ct,
            }
        } else {
            base
        }
    }

    /// True during the buy window (`FASE_COMPRA`): the first 20 s of the
    /// round. The check of the buy zone belongs to `10b`.
    #[inline]
    #[must_use]
    pub const fn can_buy(&self) -> bool {
        matches!(self.phase, RoundPhase::Buy) && !self.match_over
    }

    /// Time left of the round in ticks: the timer of the current phase while
    /// the round runs, and zero in `Post`.
    #[inline]
    #[must_use]
    pub const fn round_ticks_left(&self) -> u32 {
        match self.phase {
            RoundPhase::Post => 0,
            _ => self.ticks_left,
        }
    }

    /// Advances the machine by one 64 Hz tick with the host input.
    pub fn tick(&mut self, input: RoundInput, reset: &mut impl RoundReset) {
        self.elapsed_ticks = self.elapsed_ticks.wrapping_add(1);
        if self.match_over {
            return;
        }
        match self.phase {
            RoundPhase::Freeze => {
                if self.count_down() {
                    self.enter_phase(RoundPhase::Buy, BUY_TICKS);
                }
            }
            RoundPhase::Buy => {
                if let Some(result) = input.elimination() {
                    self.end_round(result, reset);
                    return;
                }
                if self.count_down() {
                    self.enter_phase(RoundPhase::Active, ACTIVE_TICKS);
                }
            }
            RoundPhase::Active => {
                if let Some(result) = input.bomb().or_else(|| input.elimination()) {
                    self.end_round(result, reset);
                    return;
                }
                if self.count_down() {
                    self.end_round(RoundResult::TimeExpired, reset);
                }
            }
            RoundPhase::Post => {
                if self.ticks_left > 0 {
                    self.ticks_left -= 1;
                }
                if self.ticks_left == 0 {
                    self.begin_next_round(reset);
                }
            }
        }
    }

    /// Takes the oldest pending event, or `None` when the queue is empty.
    ///
    /// The host drains the queue every tick and sends what it finds as the
    /// reliable round event (`13d-*`).
    pub fn pop_event(&mut self) -> Option<RoundEvent> {
        self.events.pop()
    }

    /// Decrements the phase timer; `true` when it reaches zero.
    #[inline]
    fn count_down(&mut self) -> bool {
        self.ticks_left = self.ticks_left.saturating_sub(1);
        self.ticks_left == 0
    }

    /// Moves to another live phase and emits `PhaseChanged`.
    fn enter_phase(&mut self, phase: RoundPhase, ticks_left: u32) {
        self.phase = phase;
        self.ticks_left = ticks_left;
        self.push_event(RoundEventKind::PhaseChanged, None);
    }

    /// Ends the round with `result`: score, `Post` timer, clears and events.
    fn end_round(&mut self, result: RoundResult, reset: &mut impl RoundReset) {
        let winner = result.winner();
        match winner {
            Team::Ct => self.ct_score = self.ct_score.saturating_add(1),
            Team::T => self.t_score = self.t_score.saturating_add(1),
        }
        self.result = Some(result);
        self.phase = RoundPhase::Post;
        self.ticks_left = POST_TICKS;
        reset.clear_grenades();
        reset.clear_bomb();
        self.push_event(RoundEventKind::RoundEnded, Some(winner));
        let reached = self.ct_score >= ROUNDS_TO_WIN || self.t_score >= ROUNDS_TO_WIN;
        if reached || self.round >= MAX_ROUNDS {
            self.match_over = true;
            self.match_winner = if self.ct_score >= ROUNDS_TO_WIN {
                Some(Team::Ct)
            } else if self.t_score >= ROUNDS_TO_WIN {
                Some(Team::T)
            } else {
                None
            };
            self.push_event(RoundEventKind::MatchEnded, self.match_winner);
        }
    }

    /// Starts the next round after `Post`: swap on round 16, reset, event.
    fn begin_next_round(&mut self, reset: &mut impl RoundReset) {
        if self.round >= MAX_ROUNDS {
            return;
        }
        self.round += 1;
        let mut swapped_now = false;
        if self.round == SIDE_SWAP_ROUND {
            self.swapped = !self.swapped;
            swapped_now = true;
        }
        self.result = None;
        self.phase = RoundPhase::Freeze;
        self.ticks_left = FREEZE_TICKS;
        let begin = RoundStart {
            round: self.round,
            swapped: self.swapped,
        };
        reset.reset_players(&begin);
        self.push_event(RoundEventKind::RoundStarted, None);
        if swapped_now {
            self.push_event(RoundEventKind::SideSwapped, None);
        }
    }

    /// Builds an event from the current state and pushes it into the queue.
    fn push_event(&mut self, kind: RoundEventKind, winner: Option<Team>) {
        let event = RoundEvent {
            kind,
            tick: self.elapsed_ticks,
            round: self.round,
            phase: self.phase,
            result: self.result,
            winner,
            ct_score: self.ct_score,
            t_score: self.t_score,
            swapped: self.swapped,
        };
        let _ = self.events.push(event);
    }
}

impl Default for Rounds {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_durations_match_the_reference() {
        assert_eq!(FREEZE_TICKS, 448, "7 s at 64 Hz");
        assert_eq!(BUY_TICKS, 1_280, "20 s at 64 Hz");
        assert_eq!(ROUND_TIME_TICKS, 7_360, "115 s at 64 Hz");
        assert_eq!(ACTIVE_TICKS, 6_080, "95 s at 64 Hz");
        assert_eq!(ROUNDS_TO_WIN, 16);
        assert_eq!(SIDE_SWAP_ROUND, 16);
        assert_eq!(MAX_ROUNDS, 30);
        // Each result wins for the team of `sistemas/06` §2.
        assert_eq!(RoundResult::CtEliminates.winner(), Team::Ct);
        assert_eq!(RoundResult::TEliminates.winner(), Team::T);
        assert_eq!(RoundResult::BombExploded.winner(), Team::T);
        assert_eq!(RoundResult::BombDefused.winner(), Team::Ct);
        assert_eq!(RoundResult::TimeExpired.winner(), Team::Ct);
    }

    #[test]
    fn the_hud_phase_maps_the_four_phases() {
        assert_eq!(RoundPhase::Freeze.hud_phase(), HudPhase::Freeze);
        assert_eq!(RoundPhase::Buy.hud_phase(), HudPhase::Buy);
        assert_eq!(RoundPhase::Active.hud_phase(), HudPhase::Live);
        assert_eq!(RoundPhase::Post.hud_phase(), HudPhase::Post);
        let mut rounds = Rounds::new();
        assert_eq!(rounds.hud_phase(), HudPhase::Freeze);
        assert_eq!(rounds, Rounds::default());
    }

    #[test]
    fn an_elimination_of_both_teams_goes_to_the_ct() {
        assert_eq!(
            RoundInput::alive(0, 0).elimination(),
            Some(RoundResult::CtEliminates)
        );
        assert_eq!(
            RoundInput::alive(0, 3).elimination(),
            Some(RoundResult::TEliminates)
        );
        assert_eq!(RoundInput::alive(1, 1).elimination(), None);
        // Explosion wins over a defuse on the same tick.
        let both = RoundInput {
            bomb_exploded: true,
            bomb_defused: true,
            ..RoundInput::default()
        };
        assert_eq!(both.bomb(), Some(RoundResult::BombExploded));
    }
}
