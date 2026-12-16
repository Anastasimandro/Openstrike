// Copyright (c) 2026 OpenStrike Project
// state.rs is part of OpenStrike.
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

//! Global state machine of the application (`12a`): `Menu` ↔ `Game`.
//!
//! The menu and the match share the renderer but not the world: this pure
//! state machine says which side owns the frame. It has no dependencies on
//! SDL, GL or the simulation, so both `main.rs` and the tests can drive it.
//! Every transition is explicit and is called once per input event, never per
//! frame, so it allocates nothing.

// Whether the accessors are `const` is not part of the `12a` contract and the
// answer differs between nightlies, as in `renderer/mod.rs`.
#![allow(clippy::missing_const_for_fn)]

/// Top-level state of the application.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppState {
    /// Main-menu background scene with its orbital camera (`12a`).
    #[default]
    Menu,
    /// Offline match with the 64 Hz simulation.
    Game,
}

/// Request that may change the global state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateEvent {
    /// Play: leave the menu and start the offline match.
    StartGame,
    /// Return from the match to the menu.
    ReturnToMenu,
}

impl AppState {
    /// `true` while the menu scene owns the frame.
    #[must_use]
    pub const fn is_menu(self) -> bool {
        matches!(self, Self::Menu)
    }

    /// `true` while the offline match owns the frame and the simulation ticks.
    #[must_use]
    pub const fn is_game(self) -> bool {
        matches!(self, Self::Game)
    }

    /// Applies one event and returns whether the state changed.
    ///
    /// An event that does not belong to the current state is ignored, so a
    /// duplicated key press cannot skip a state.
    #[must_use]
    pub fn apply(&mut self, event: StateEvent) -> bool {
        let next = match (*self, event) {
            (Self::Menu, StateEvent::StartGame) => Self::Game,
            (Self::Game, StateEvent::ReturnToMenu) => Self::Menu,
            (Self::Menu, StateEvent::ReturnToMenu) | (Self::Game, StateEvent::StartGame) => {
                return false
            }
        };
        *self = next;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_in_menu_and_switches_between_menu_and_game() {
        let mut state = AppState::default();
        assert_eq!(state, AppState::Menu);
        assert!(state.is_menu());
        assert!(!state.is_game());

        assert!(state.apply(StateEvent::StartGame));
        assert_eq!(state, AppState::Game);
        assert!(state.is_game());
        assert!(!state.is_menu());

        assert!(state.apply(StateEvent::ReturnToMenu));
        assert_eq!(state, AppState::Menu);
        assert!(state.is_menu());
        assert!(!state.is_game());
    }

    #[test]
    fn unrelated_events_are_ignored() {
        let mut state = AppState::Menu;
        assert!(!state.apply(StateEvent::ReturnToMenu));
        assert_eq!(state, AppState::Menu);

        state = AppState::Game;
        assert!(!state.apply(StateEvent::StartGame));
        assert_eq!(state, AppState::Game);
    }
}
