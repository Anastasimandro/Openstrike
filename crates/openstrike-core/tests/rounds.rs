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

//! Round phases, timers, victory conditions, score, side swap and reset of
//! task `10a`. Ticks are injected: no real clock is used.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::game::health::{Health, Team, HEALTH_MAX};
use openstrike_core::game::rounds::{
    NullReset, RoundEventKind, RoundInput, RoundPhase, RoundReset, RoundResult, RoundStart, Rounds,
    ACTIVE_TICKS, BUY_TICKS, FREEZE_TICKS, MAX_ROUNDS, POST_TICKS, ROUNDS_TO_WIN, ROUND_TIME_TICKS,
    SIDE_SWAP_ROUND,
};
use openstrike_core::hud_state::HudPhase;
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Spawn table used by the reset callback: two CT and two T spawns.
const SPAWN_JSON: &str = r#"{
    "nombre": "spawns",
    "spawns_ct": [{"pos": [0, 0, 0]}, {"pos": [64, 0, 0]}],
    "spawns_t": [{"pos": [-64, 0, 32]}, {"pos": [-128, 0, 32]}]
}"#;

/// A small host world that checks the reset callbacks: two players with
/// health and a position, a grenade counter and a bomb flag.
struct TestHost {
    map: Box<Map>,
    health: [Health; 2],
    pos: [Vec3; 2],
    base_team: [Team; 2],
    grenades_live: u8,
    bomb_planted: bool,
    resets: u16,
    swaps: u16,
    cleared_grenades: u16,
    cleared_bombs: u16,
}

impl TestHost {
    fn new() -> Self {
        Self {
            map: Map::from_json_bytes(SPAWN_JSON.as_bytes()).expect("the spawn table must load"),
            health: [Health::with_armour(7, true), Health::new()],
            pos: [Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 5.0, 6.0)],
            base_team: [Team::Ct, Team::T],
            grenades_live: 3,
            bomb_planted: true,
            resets: 0,
            swaps: 0,
            cleared_grenades: 0,
            cleared_bombs: 0,
        }
    }
}

impl RoundReset for TestHost {
    fn reset_players(&mut self, start: RoundStart) {
        self.resets += 1;
        if start.swapped {
            self.swaps += 1;
        }
        let swapped = start.swapped;
        for index in 0..2 {
            let base = self.base_team[index];
            let side = if swapped {
                match base {
                    Team::Ct => Team::T,
                    Team::T => Team::Ct,
                }
            } else {
                base
            };
            let pos = self.health[index]
                .respawn(&self.map, side, 0)
                .expect("the spawn must exist");
            self.pos[index] = pos;
        }
    }

    fn clear_grenades(&mut self) {
        self.cleared_grenades += 1;
        self.grenades_live = 0;
    }

    fn clear_bomb(&mut self) {
        self.cleared_bombs += 1;
        self.bomb_planted = false;
    }
}

/// Ticks until the phase changes, with both teams alive.
fn tick_until_phase(rounds: &mut Rounds, target: RoundPhase) -> u32 {
    let mut ticks = 0_u32;
    let mut reset = NullReset;
    while rounds.phase() != target {
        rounds.tick(RoundInput::alive(2, 2), &mut reset);
        ticks += 1;
        assert!(ticks < 20_000, "the phase {target:?} never came");
    }
    ticks
}

/// Ends the current round with an elimination and ticks through `Post` into
/// the next round. Elimination is ignored during `Freeze`, so the loop waits
/// for `Buy` first. `t_wins` picks who eliminates the other team.
fn finish_round_for(rounds: &mut Rounds, t_wins: bool) -> u32 {
    let mut reset = NullReset;
    let alive = if t_wins {
        RoundInput::alive(0, 2)
    } else {
        RoundInput::alive(2, 0)
    };
    let mut ticks = 0_u32;
    while rounds.phase() != RoundPhase::Post && !rounds.is_match_over() {
        rounds.tick(alive, &mut reset);
        ticks += 1;
        assert!(ticks < 2_000, "the round never ended");
    }
    let ended_round = rounds.round();
    while rounds.round() == ended_round && !rounds.is_match_over() {
        rounds.tick(RoundInput::alive(2, 2), &mut reset);
        ticks += 1;
        assert!(ticks < 2_000, "the next round never came");
    }
    ticks
}

/// Ends the current round with an elimination of the Terrorists.
fn finish_round(rounds: &mut Rounds) -> u32 {
    finish_round_for(rounds, false)
}

/// Each phase lasts its exact number of ticks and transitions only once.
#[test]
fn phases_last_the_ticks_of_the_reference_and_transition_once() {
    let mut rounds = Rounds::new();
    let mut reset = NullReset;
    rounds.start(&mut reset);
    assert_eq!(rounds.phase(), RoundPhase::Freeze);
    assert_eq!(rounds.phase_ticks_left(), FREEZE_TICKS);
    assert_eq!(rounds.hud_phase(), HudPhase::Freeze);
    assert!(!rounds.can_buy());

    // Freeze: 448 ticks, then Buy with its own fresh timer.
    for _ in 0..FREEZE_TICKS - 1 {
        rounds.tick(RoundInput::alive(2, 2), &mut reset);
        assert_eq!(rounds.phase(), RoundPhase::Freeze);
    }
    rounds.tick(RoundInput::alive(2, 2), &mut reset);
    assert_eq!(rounds.phase(), RoundPhase::Buy);
    assert_eq!(rounds.phase_ticks_left(), BUY_TICKS);
    assert!(rounds.can_buy());

    // Buy: 1 280 ticks, then Active. You can buy while moving only in Buy.
    for _ in 0..BUY_TICKS - 1 {
        rounds.tick(RoundInput::alive(2, 2), &mut reset);
        assert_eq!(rounds.phase(), RoundPhase::Buy);
    }
    rounds.tick(RoundInput::alive(2, 2), &mut reset);
    assert_eq!(rounds.phase(), RoundPhase::Active);
    assert_eq!(rounds.phase_ticks_left(), ACTIVE_TICKS);
    assert!(!rounds.can_buy());
    assert_eq!(rounds.hud_phase(), HudPhase::Live);

    // Active: 6 080 ticks, then time runs out and the CT win the round.
    for _ in 0..ACTIVE_TICKS - 1 {
        rounds.tick(RoundInput::alive(2, 2), &mut reset);
        assert_eq!(rounds.phase(), RoundPhase::Active);
    }
    rounds.tick(RoundInput::alive(2, 2), &mut reset);
    assert_eq!(rounds.phase(), RoundPhase::Post);
    assert_eq!(rounds.result(), Some(RoundResult::TimeExpired));
    assert_eq!(rounds.ct_score(), 1);
    assert_eq!(rounds.t_score(), 0);
    assert_eq!(rounds.hud_phase(), HudPhase::Post);
    assert_eq!(rounds.round_ticks_left(), 0);

    // Total live round time is 1:55 after the 7 s freeze.
    assert_eq!(BUY_TICKS + ACTIVE_TICKS, ROUND_TIME_TICKS);

    // Post lasts 320 ticks and starts exactly round 2 in Freeze.
    for _ in 0..POST_TICKS - 1 {
        rounds.tick(RoundInput::alive(2, 2), &mut reset);
        assert_eq!(rounds.phase(), RoundPhase::Post);
        assert_eq!(rounds.round(), 1);
    }
    rounds.tick(RoundInput::alive(2, 2), &mut reset);
    assert_eq!(rounds.round(), 2);
    assert_eq!(rounds.phase(), RoundPhase::Freeze);
    assert_eq!(rounds.phase_ticks_left(), FREEZE_TICKS);
    assert_eq!(rounds.result(), None);
}

/// The five results of `06` end the round with the right winner and score.
#[test]
fn the_victory_conditions_award_the_round_of_the_reference() {
    // CT eliminates all T (during the buy window the elimination also counts).
    let mut rounds = Rounds::new();
    let mut reset = NullReset;
    tick_until_phase(&mut rounds, RoundPhase::Buy);
    rounds.tick(RoundInput::alive(2, 0), &mut reset);
    assert_eq!(rounds.result(), Some(RoundResult::CtEliminates));
    assert_eq!((rounds.ct_score(), rounds.t_score()), (1, 0));
    assert_eq!(rounds.phase(), RoundPhase::Post);

    // T eliminates all CT.
    let mut rounds = Rounds::new();
    tick_until_phase(&mut rounds, RoundPhase::Active);
    rounds.tick(RoundInput::alive(0, 2), &mut reset);
    assert_eq!(rounds.result(), Some(RoundResult::TEliminates));
    assert_eq!((rounds.ct_score(), rounds.t_score()), (0, 1));

    // Bomb exploded.
    let mut rounds = Rounds::new();
    tick_until_phase(&mut rounds, RoundPhase::Active);
    let bomb = RoundInput {
        bomb_exploded: true,
        ..RoundInput::alive(1, 1)
    };
    rounds.tick(bomb, &mut reset);
    assert_eq!(rounds.result(), Some(RoundResult::BombExploded));
    assert_eq!((rounds.ct_score(), rounds.t_score()), (0, 1));

    // Bomb defused.
    let mut rounds = Rounds::new();
    tick_until_phase(&mut rounds, RoundPhase::Active);
    let defuse = RoundInput {
        bomb_defused: true,
        ..RoundInput::alive(1, 1)
    };
    rounds.tick(defuse, &mut reset);
    assert_eq!(rounds.result(), Some(RoundResult::BombDefused));
    assert_eq!((rounds.ct_score(), rounds.t_score()), (1, 0));

    // Time expired during Freeze or Buy does nothing.
    let mut rounds = Rounds::new();
    for _ in 0..FREEZE_TICKS {
        rounds.tick(RoundInput::alive(1, 1), &mut reset);
    }
    assert_eq!(rounds.phase(), RoundPhase::Buy);
    assert!(rounds.result().is_none());
}

/// The score advances per round and the first team to 16 wins the match.
#[test]
fn the_score_advances_and_sixteen_rounds_win_the_match() {
    let mut rounds = Rounds::new();
    let mut reset = NullReset;
    rounds.start(&mut reset);
    for expected in 1..=ROUNDS_TO_WIN {
        assert_eq!(rounds.round(), u16::from(expected));
        assert!(!rounds.is_match_over());
        // The CT win every round by elimination.
        finish_round(&mut rounds);
        assert_eq!(rounds.ct_score(), expected);
    }
    assert!(rounds.is_match_over());
    assert_eq!(rounds.match_winner(), Some(Team::Ct));
    assert_eq!(rounds.ct_score(), ROUNDS_TO_WIN);
    assert_eq!(rounds.t_score(), 0);
    // The match does not start round 17.
    for _ in 0..(POST_TICKS * 2) {
        rounds.tick(RoundInput::alive(2, 2), &mut reset);
    }
    assert_eq!(rounds.round(), u16::from(ROUNDS_TO_WIN));
    assert_eq!(rounds.phase(), RoundPhase::Post);
}

/// The sides swap at the start of round 16 (the round 16 of `06`).
#[test]
fn the_sides_swap_on_round_sixteen() {
    let mut rounds = Rounds::new();
    let mut reset = NullReset;
    rounds.start(&mut reset);
    for round in 1..SIDE_SWAP_ROUND {
        assert!(!rounds.swapped());
        assert_eq!(rounds.side_for(Team::Ct), Team::Ct);
        // Alternate the winner so neither team reaches 16 before round 16.
        finish_round_for(&mut rounds, round % 2 == 0);
    }
    assert_eq!(rounds.round(), SIDE_SWAP_ROUND);
    assert!(rounds.swapped(), "round 16 is the side swap");
    assert_eq!(rounds.side_for(Team::Ct), Team::T);
    assert_eq!(rounds.side_for(Team::T), Team::Ct);
    // The flag stays for the rest of the match: round 17 keeps the sides.
    finish_round(&mut rounds);
    assert_eq!(rounds.round(), SIDE_SWAP_ROUND + 1);
    assert!(rounds.swapped());
}

/// The reset callback cleans HP, positions, grenades and the bomb, and the
/// round machine restarts its timers and result.
#[test]
fn the_reset_leaves_a_clean_state_for_the_next_round() {
    let mut rounds = Rounds::new();
    let mut host = TestHost::new();
    rounds.start(&mut host);
    assert_eq!(host.resets, 1);
    assert_eq!(host.health[0].hp(), HEALTH_MAX);
    assert_eq!(host.pos[0], Vec3::new(0.0, 0.0, 0.0));
    assert_eq!(host.pos[1], Vec3::new(-64.0, 0.0, 32.0));
    assert_eq!(host.grenades_live, 0);
    assert!(!host.bomb_planted);

    // Dirty the world in the middle of round 1.
    for _ in 0..(FREEZE_TICKS + BUY_TICKS) {
        rounds.tick(RoundInput::alive(2, 2), &mut host);
    }
    assert_eq!(rounds.phase(), RoundPhase::Active);
    assert!(host.health[0].take_damage(u16::from(HEALTH_MAX)));
    host.pos[0] = Vec3::new(99.0, 99.0, 99.0);
    host.health[1] = Health::with_armour(40, true);
    host.grenades_live = 4;
    host.bomb_planted = true;
    // Bomb explosion ends the round and clears grenades and bomb.
    let bomb = RoundInput {
        bomb_exploded: true,
        ..RoundInput::alive(2, 2)
    };
    rounds.tick(bomb, &mut host);
    assert_eq!(host.grenades_live, 0);
    assert!(!host.bomb_planted);
    assert_eq!(
        host.cleared_grenades, 2,
        "one at start, one at round end"
    );
    assert_eq!(host.cleared_bombs, 2, "one at start, one at round end");

    // Post ends: the next round resets every player.
    for _ in 0..POST_TICKS {
        rounds.tick(RoundInput::alive(2, 2), &mut host);
    }
    assert_eq!(rounds.round(), 2);
    assert_eq!(rounds.phase(), RoundPhase::Freeze);
    assert_eq!(host.resets, 2);
    assert!(host.health[0].is_alive());
    assert_eq!(host.health[0].hp(), HEALTH_MAX);
    assert_eq!(host.health[1].hp(), HEALTH_MAX);
    assert_eq!(host.health[1].armour(), 0);
    assert_eq!(host.pos[0], Vec3::new(0.0, 0.0, 0.0));
    assert_eq!(host.pos[1], Vec3::new(-64.0, 0.0, 32.0));
}

/// The host drains the reliable events: one `RoundStarted`, one `PhaseChanged`
/// per transition, `RoundEnded`, `SideSwapped` and `MatchEnded`.
#[test]
fn the_event_queue_reports_phase_round_swap_and_match_end() {
    let mut rounds = Rounds::new();
    let mut reset = NullReset;
    rounds.start(&mut reset);
    let started = rounds.pop_event().expect("round 1 started");
    assert_eq!(started.kind, RoundEventKind::RoundStarted);
    assert_eq!(started.round, 1);
    assert_eq!(started.phase, RoundPhase::Freeze);
    assert!(rounds.pop_event().is_none());

    // Freeze -> Buy -> Active gives two PhaseChanged events.
    tick_until_phase(&mut rounds, RoundPhase::Buy);
    let buy = rounds.pop_event().expect("phase changed to Buy");
    assert_eq!(buy.kind, RoundEventKind::PhaseChanged);
    assert_eq!(buy.phase, RoundPhase::Buy);
    tick_until_phase(&mut rounds, RoundPhase::Active);
    let active = rounds.pop_event().expect("phase changed to Active");
    assert_eq!(active.phase, RoundPhase::Active);
    assert!(rounds.pop_event().is_none());

    // Elimination gives RoundEnded with its result and new score.
    rounds.tick(RoundInput::alive(2, 0), &mut reset);
    let ended = rounds.pop_event().expect("round ended");
    assert_eq!(ended.kind, RoundEventKind::RoundEnded);
    assert_eq!(ended.result, Some(RoundResult::CtEliminates));
    assert_eq!(ended.winner, Some(Team::Ct));
    assert_eq!(ended.ct_score, 1);
    assert!(ended.tick >= 1);

    // Play to the side-swap round and look for the SideSwapped event.
    let mut saw_swap = false;
    while rounds.round() < SIDE_SWAP_ROUND {
        finish_round(&mut rounds);
        while let Some(event) = rounds.pop_event() {
            if event.kind == RoundEventKind::SideSwapped {
                saw_swap = true;
                assert_eq!(event.round, SIDE_SWAP_ROUND);
                assert!(event.swapped);
            }
        }
    }
    assert!(saw_swap, "round 16 must emit SideSwapped");
    // The match ends at round 30 or at 16 wins, with a MatchEnded event.
    let mut saw_match_end = false;
    while !rounds.is_match_over() {
        finish_round(&mut rounds);
        while let Some(event) = rounds.pop_event() {
            if event.kind == RoundEventKind::MatchEnded {
                saw_match_end = true;
            }
        }
    }
    assert!(saw_match_end, "the last round must emit MatchEnded");
    assert_eq!(
        rounds.round(),
        u16::from(ROUNDS_TO_WIN),
        "sixteen CT wins end it early"
    );
    assert!(rounds.ct_score() + rounds.t_score() <= MAX_ROUNDS as u8);
}

/// A full match runs with zero heap allocations in the tick.
#[test]
fn the_round_tick_allocates_nothing() {
    let mut rounds = Rounds::new();
    let mut reset = NullReset;
    let mut drained = 0_usize;
    assert_no_alloc(|| {
        rounds.start(&mut reset);
        while !rounds.is_match_over() {
            rounds.tick(RoundInput::alive(2, 0), &mut reset);
            let mut guard = 0_u32;
            while rounds.phase() != RoundPhase::Freeze && !rounds.is_match_over() {
                rounds.tick(RoundInput::alive(2, 0), &mut reset);
                guard += 1;
                assert!(guard < 2_000);
            }
            while rounds.pop_event().is_some() {
                drained += 1;
            }
        }
        // Drain the last events as well.
        while rounds.pop_event().is_some() {
            drained += 1;
        }
    });
    assert!(drained > 0, "events were produced and drained");
    assert!(rounds.is_match_over());
    assert_eq!(rounds.match_winner(), Some(Team::Ct));
}
