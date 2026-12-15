// Copyright (c) 2026 OpenStrike Project
// mod.rs is part of OpenStrike.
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

//! Game rules that belong to no single system.
//!
//! The module holds the small, pure state machines of a player that several
//! systems share. Today it holds [`health`] (task `8e`): HP, armour, the
//! helmet, death and respawn; and [`grenades`] (task `9a`): the flight of the
//! six grenades of `06`. Economy (`10b`), rounds (`10a`) and the bomb (`10c`)
//! keep their own modules.

pub mod grenades;
pub mod health;

pub use grenades::{
    throw_velocity, unit_aim, Grenade, GrenadeKind, GrenadeState, Grenades, BOUNCE_COEFFICIENT,
    GRAVITY_SCALE, GRENADE_SLOTS, REST_SPEED, THROW_SPEED,
};
pub use health::{explosion_damage, fall_damage, Health, Team};
