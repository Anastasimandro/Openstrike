// Copyright (c) 2026 OpenStrike Project
// reload.rs is part of OpenStrike.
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

//! Reload of task `8c`: the phases, the transfer from the reserve, the
//! cancellation by a switch or a death, the ticks of every timer and the
//! allocation count.
//!
//! Every expected number is a hand figure of `sistemas/05_ARMAS_GRANADAS.md`
//! §6 and of the rows of `06_REFERENCIA_GAME.md`, so a test fails when a rule,
//! a timing or a row moves.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::weapons::reload::{
    cancel, reload_ticks, start, tick, Reload, WeaponState, DRAW_TICKS, RELOAD_TICKS, SWITCH_TICKS,
};
use openstrike_core::weapons::{weapon_data, WeaponId};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Reload cycles of the allocation test.
#[cfg(not(miri))]
const RELOAD_CYCLES: usize = 1_000;

/// Reload cycles of the allocation test, cut down for Miri: it interprets every
/// instruction and one cycle is 188 ticks (`tests/collision.rs` does the same).
#[cfg(miri)]
const RELOAD_CYCLES: usize = 8;

/// Shoots `rounds` times and fails if the weapon refuses a shot.
fn shoot(state: &mut Reload, rounds: u32) {
    for _ in 0..rounds {
        assert!(state.consume_round(), "a ready weapon must fire");
    }
}

/// No firing during the drawing, reloading or switching phase.
#[test]
fn no_firing_during_the_busy_phases() {
    let mut state = Reload::new(WeaponId::Ak47);
    shoot(&mut state, 10);
    assert_eq!(state.magazine(), 20);
    assert!(state.start());
    assert_eq!(state.state(), WeaponState::Reloading);
    assert!(!state.can_fire());
    assert!(!state.consume_round(), "the trigger is blocked by a reload");
    assert_eq!(state.magazine(), 20, "a blocked shot spends no round");

    // The switch and the draw block the trigger too.
    assert!(state.switch_to(WeaponId::M4A4));
    assert_eq!(state.state(), WeaponState::Switching);
    assert!(!state.consume_round());
    for _ in 0..SWITCH_TICKS {
        tick(&mut state);
    }
    assert_eq!(state.state(), WeaponState::Drawing);
    assert!(!state.consume_round());
    for _ in 0..DRAW_TICKS {
        tick(&mut state);
    }
    assert_eq!(state.state(), WeaponState::Ready);
    assert!(state.consume_round(), "the drawn weapon fires again");
}

/// A reload fills the magazine and deducts exactly the missing rounds.
#[test]
fn a_reload_fills_the_magazine_and_spends_the_reserve() {
    let mut state = Reload::new(WeaponId::Ak47);
    // The VERIFIED row of `06`: 30 in the magazine, 90 in the reserve.
    assert_eq!(state.magazine(), 30);
    assert_eq!(state.reserve(), 90);
    shoot(&mut state, 27);
    assert_eq!(state.magazine(), 3);

    assert!(start(&mut state));
    for _ in 0..reload_ticks(WeaponId::Ak47) {
        tick(&mut state);
    }
    assert_eq!(state.state(), WeaponState::Ready);
    assert_eq!(state.magazine(), 30);
    assert_eq!(state.reserve(), 63, "27 rounds left the reserve");
    assert!(state.can_fire());
}

/// The reserve is the only source: a reload never creates ammo.
#[test]
fn a_reload_takes_only_what_the_reserve_holds() {
    let mut state = Reload::new(WeaponId::Awp);
    // The VERIFIED AWP row of `06`: 10 in the magazine, 30 in the reserve.
    assert_eq!((state.magazine(), state.reserve()), (10, 30));

    // Three full magazines empty the reserve.
    for expected_reserve in [20, 10, 0] {
        shoot(&mut state, 10);
        assert!(state.start());
        for _ in 0..reload_ticks(WeaponId::Awp) {
            state.tick();
        }
        assert_eq!(state.magazine(), 10);
        assert_eq!(state.reserve(), expected_reserve);
    }

    // With no reserve a reload does not start at all.
    shoot(&mut state, 10);
    assert_eq!((state.magazine(), state.reserve()), (0, 0));
    assert!(!state.start());
    assert_eq!(state.state(), WeaponState::Ready);

    // A reserve smaller than the missing rounds moves only what it has.
    let mut partial = Reload::new(WeaponId::Awp);
    shoot(&mut partial, 10);
    assert!(partial.start());
    for _ in 0..reload_ticks(WeaponId::Awp) {
        partial.tick();
    }
    shoot(&mut partial, 10);
    assert!(partial.start());
    for _ in 0..reload_ticks(WeaponId::Awp) {
        partial.tick();
    }
    // 10/10 now: three shots leave 7/10 and the reload moves exactly three.
    shoot(&mut partial, 3);
    assert_eq!((partial.magazine(), partial.reserve()), (7, 10));
    assert!(partial.start());
    for _ in 0..reload_ticks(WeaponId::Awp) {
        partial.tick();
    }
    assert_eq!((partial.magazine(), partial.reserve()), (10, 7));

    // A reserve smaller than the missing rounds moves only what it has.
    shoot(&mut partial, 10);
    assert!(partial.start());
    for _ in 0..reload_ticks(WeaponId::Awp) {
        partial.tick();
    }
    assert_eq!((partial.magazine(), partial.reserve()), (7, 0));
}

/// A full magazine starts no reload, and the knife and the C4 never reload.
#[test]
fn a_full_magazine_or_an_ammoless_weapon_has_no_reload() {
    let mut full = Reload::new(WeaponId::M4A4);
    assert!(!full.start());
    assert_eq!(full.state(), WeaponState::Ready);
    assert_eq!(full.ticks_left(), 0);

    for weapon in [WeaponId::Knife, WeaponId::C4] {
        let mut state = Reload::new(weapon);
        assert_eq!(state.magazine(), 0);
        assert_eq!(reload_ticks(weapon), 0);
        assert!(!state.consume_round(), "{weapon:?} has no round to fire");
        assert!(!state.start(), "{weapon:?} cannot reload");
    }
}

/// The timer is a tick counter, not the wall clock: reload time ± one tick.
#[test]
fn the_reload_timer_counts_ticks() {
    for weapon in [WeaponId::Ak47, WeaponId::Awp, WeaponId::Negev] {
        let ticks = reload_ticks(weapon);
        let mut state = Reload::new(weapon);
        shoot(&mut state, 1);
        assert!(state.start());
        assert_eq!(state.ticks_left(), ticks);
        for _ in 0..ticks - 1 {
            state.tick();
            assert_eq!(state.state(), WeaponState::Reloading);
        }
        assert_eq!(state.ticks_left(), 1);
        state.tick();
        assert_eq!(state.state(), WeaponState::Ready);
        assert_eq!(
            state.magazine(),
            weapon_data(weapon).magazine,
            "{weapon:?} must be full after {ticks} ticks"
        );
    }
    // 2.5 s at 64 Hz for the AK-47.
    assert_eq!(reload_ticks(WeaponId::Ak47), 160);
    assert_eq!(RELOAD_TICKS.len(), WeaponId::COUNT);
}

/// A death cancels the reload: the phase is ready and no ammo appears.
#[test]
fn a_death_cancels_the_reload_without_a_transfer() {
    let mut state = Reload::new(WeaponId::Ak47);
    shoot(&mut state, 20);
    assert!(state.start());
    for _ in 0..100 {
        state.tick();
    }
    assert_eq!(state.state(), WeaponState::Reloading);

    assert!(cancel(&mut state), "a death cancels the reload");
    assert_eq!(state.state(), WeaponState::Ready);
    assert_eq!(state.ticks_left(), 0);
    assert_eq!((state.magazine(), state.reserve()), (10, 90));
    assert!(state.can_fire(), "the weapon is coherent after the death");
    // A second cancel has nothing to cancel.
    assert!(!state.cancel());
}

/// A switch cancels the reload and equips the new weapon with its own ammo.
#[test]
fn a_switch_cancels_the_reload() {
    let mut state = Reload::new(WeaponId::Ak47);
    shoot(&mut state, 10);
    assert!(state.start());
    state.tick();
    assert_eq!(state.state(), WeaponState::Reloading);

    assert!(state.switch_to(WeaponId::Deagle));
    assert_eq!(state.state(), WeaponState::Switching);
    for _ in 0..SWITCH_TICKS {
        state.tick();
    }
    assert_eq!(state.weapon(), WeaponId::Deagle);
    assert_eq!(state.state(), WeaponState::Drawing);
    // The Desert Eagle row of `06`: 7 in the magazine, 35 in the reserve.
    assert_eq!((state.magazine(), state.reserve()), (7, 35));
    for _ in 0..DRAW_TICKS {
        state.tick();
    }
    assert_eq!(state.state(), WeaponState::Ready);
    assert!(state.can_fire());
}

/// Every weapon with a magazine reloads to its own row.
#[test]
fn every_weapon_with_a_magazine_reloads() {
    for weapon in WeaponId::ALL {
        let data = weapon_data(weapon);
        let mut state = Reload::new(weapon);
        if data.magazine == 0 {
            assert!(!state.start(), "{weapon:?} must not reload");
            continue;
        }
        shoot(&mut state, 1);
        assert!(state.start(), "{weapon:?} must reload");
        for _ in 0..reload_ticks(weapon) {
            state.tick();
        }
        assert_eq!(state.magazine(), data.magazine, "{weapon:?}");
        assert_eq!(
            state.reserve(),
            data.reserve.saturating_sub(1),
            "{weapon:?}"
        );
    }
}

/// The module functions of the card are the methods of the state.
#[test]
fn the_module_functions_drive_the_state() {
    let mut state = Reload::new(WeaponId::Glock);
    shoot(&mut state, 5);
    assert!(start(&mut state));
    for _ in 0..reload_ticks(WeaponId::Glock) {
        tick(&mut state);
    }
    assert_eq!(state.state(), WeaponState::Ready);
    assert_eq!(state.magazine(), weapon_data(WeaponId::Glock).magazine);
    assert!(!start(&mut state), "a full magazine is not reloaded");
    assert!(!cancel(&mut state));
}

/// The state stays small enough for the fixed player array of the network.
#[test]
fn the_state_is_copy_and_small() {
    assert_eq!(
        core::mem::size_of::<Reload>(),
        core::mem::size_of::<[u8; 12]>()
    );
    let state = Reload::new(WeaponId::Ak47);
    let copy = state;
    assert_eq!(copy, state);
    assert!(core::mem::size_of::<WeaponState>() <= 1);
}

/// 1,000 full reloads allocate nothing: the state machine runs in the tick.
#[test]
fn reload_cycles_do_not_allocate() {
    let ticks = reload_ticks(WeaponId::Ak47);
    let mut cycles = 0_usize;
    assert_no_alloc(|| {
        for _ in 0..RELOAD_CYCLES {
            // A fresh state per cycle: the AK-47 30/90 cannot pay 1,000
            // reloads, and `Reload::new` reads the table on the stack.
            let mut state = Reload::new(WeaponId::Ak47);
            shoot(&mut state, 27);
            assert!(state.start());
            for _ in 0..ticks {
                state.tick();
            }
            assert_eq!(state.magazine(), 30);
            assert_eq!(state.reserve(), 63);
            cycles += 1;
        }
    });
    // The result stays observable, so the loop is not optimised away.
    assert_eq!(cycles, RELOAD_CYCLES);
}
