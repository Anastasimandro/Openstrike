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

//! Weapons (`8a`): the single table of `WeaponId` and `WeaponData`.
//!
//! `06_REFERENCIA_GAME.md` fixes the enum (`ArmaID`), the data struct
//! (`DatosArma`) and five VERIFIED rows. The table lives in
//! [`table`](crate::weapons::table) and nowhere else: shooting (`8b-*`),
//! the inventory (`8d`) and the HUD read it through the lookup functions and
//! never copy a value (`sistemas/05_ARMAS_GRANADAS.md` §2).
//!
//! The bullet trace of `8b-1` is [`raycast`](crate::weapons::raycast): it
//! reuses the collision module and the broadphase of `M-5`. The damage rule of
//! `8b-2` is [`damage`](crate::weapons::damage): a pure function over one row
//! of the table. Recoil and spread of `8b-3` are
//! [`recoil`](crate::weapons::recoil): a fixed, learnable pattern per weapon
//! plus a deterministic cone. The state machine of `8c` is
//! [`reload`](crate::weapons::reload): the per-weapon reload, the draw and the
//! switch, all counted in ticks. The inventory of `8d` is
//! [`inventory`](crate::weapons::inventory): the five slots, the switch
//! transition and the ammo of every owned weapon.

pub mod damage;
pub mod inventory;
pub mod raycast;
pub mod recoil;
pub mod reload;
pub mod shot;
pub mod table;

pub use damage::{
    armour_ratio, calculate, range_modifier, DamageResult, HitZone, ARMOUR_COST_SCALE, ARMOUR_MAX,
    FALLOFF_DISTANCE, LEG_DAMAGE_SCALE, MAX_FALLOFF_STEPS,
};

pub use recoil::{
    angles_of, base_spread, direction_of, pattern, recoil_seed, shot_direction, spread_degrees,
    xorshift32, Recoil, RecoilPattern, BURST_RESET_TICKS, PITCH_LIMIT_DEG, RECOIL_PATTERN_MAX,
    SPEED_SPREAD_REFERENCE, SPREAD_AIR, SPREAD_BURST_MAX, SPREAD_CROUCH_SCALE, SPREAD_MAX,
    SPREAD_PER_SHOT, SPREAD_SPEED_SCALE,
};

pub use raycast::{
    raycast_bullet, PlayerBox, RaycastHit, RaycastKind, MAX_RAYCAST_TARGETS, NO_ENTITY, NO_TRIANGLE,
};

pub use inventory::{Inventory, Slot, SLOT_COUNT, SWITCH_DRAW_TICKS};
pub use reload::{
    cancel, reload_ticks, start, tick, Reload, WeaponState, DRAW_TICKS, RELOAD_TICKS, SWITCH_TICKS,
};
pub use table::{
    weapon_data, weapon_data_at, weapon_name, weapon_price, WeaponCategory, WeaponData, WeaponId,
    WEAPONS,
};
