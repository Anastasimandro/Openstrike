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
//! helmet, death and respawn; [`grenades`] (task `9a`): the flight of the
//! six grenades of `06`; and [`grenade_effects`] (task `9b`): the HE damage,
//! the flash blindness, the smoke, the fire area and the decoy; [`rounds`]
//! (task `10a`): the phase machine, the timers, the score, the side swap and
//! the reset callback of a match; and [`economy`] (task `10b`): money, round
//! bonuses and buying; and [`bomb`] (task `10c`): the C4 plant, defuse
//! timer and explosion.

pub mod bomb;
pub mod economy;
pub mod grenade_effects;
pub mod grenades;
pub mod health;
pub mod rounds;

pub use bomb::{
    bomb_site_at, validate_plant, Bomb, BombError, BombEvents, BombInput, BombSite, BombState,
    BOMB_DAMAGE, BOMB_RADIUS, BOMB_TIMER_S, BOMB_TIMER_TICKS, DEFUSE_KEEPS_PROGRESS,
    DEFUSE_KIT_TICKS, DEFUSE_KIT_TIME_S, DEFUSE_TICKS, DEFUSE_TIME_S, PLANT_TICKS, PLANT_TIME_S,
};
pub use economy::{
    loss_bonus, BuyCategory, BuyConditions, BuyError, BuyItem, Economy, Equipment,
    ARMOUR_HELMET_PRICE, ARMOUR_PRICE, BUY_LIST_MAX, DECOY_PRICE, DEFUSE_KIT_PRICE,
    FLASHBANG_PRICE, HE_GRENADE_PRICE, INCENDIARY_PRICE, KNIFE_KILL_BONUS, LOSS_BONUS,
    MAX_LOSS_STREAK, MAX_MONEY, MOLOTOV_PRICE, PLANT_BONUS, SMOKE_PRICE, START_MONEY,
    WEAPON_KILL_BONUS, WIN_BONUS,
};

pub use grenade_effects::{
    fire_damage, flash_strength, flash_ticks, he_damage, Blindness, Decoy, Fire, GrenadeEffects,
    Smoke, BLIND_SLOTS, DECOY_DURATION_TICKS, DECOY_RADIUS, DECOY_SLOTS, FIRE_DURATION_TICKS,
    FIRE_MAX_DAMAGE, FIRE_RADIUS, FIRE_SLOTS, FLASH_DURATION_TICKS, FLASH_RADIUS, HE_MAX_DAMAGE,
    HE_RADIUS, SMOKE_DURATION_TICKS, SMOKE_RADIUS, SMOKE_SLOTS,
};

pub use grenades::{
    throw_velocity, unit_aim, Grenade, GrenadeKind, GrenadeState, Grenades, BOUNCE_COEFFICIENT,
    GRAVITY_SCALE, GRENADE_SLOTS, REST_SPEED, THROW_SPEED,
};
pub use health::{explosion_damage, fall_damage, Health, Team};
pub use rounds::{
    NullReset, RoundEvent, RoundEventKind, RoundInput, RoundPhase, RoundReset, RoundResult,
    RoundStart, Rounds, ACTIVE_TICKS, BUY_TICKS, EVENTS_MAX, FREEZE_TICKS, MAX_ROUNDS, POST_TICKS,
    ROUNDS_TO_WIN, ROUND_TIME_TICKS, SIDE_SWAP_ROUND,
};
