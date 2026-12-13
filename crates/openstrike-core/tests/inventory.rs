// Copyright (c) 2026 OpenStrike Project
// inventory.rs is part of OpenStrike.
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

//! Inventory and weapon switching of task `8d`: the five slots, the switch
//! transition, the ammo kept per weapon and the HUD fields.
//!
//! Every expected number is a hand figure of `sistemas/05_ARMAS_GRANADAS.md`
//! §6 and of the rows of `06_REFERENCIA_GAME.md`, so a test fails when a rule,
//! a timing or a row moves.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::hud_state::HudState;
use openstrike_core::weapons::inventory::{Inventory, Slot, SLOT_COUNT, SWITCH_DRAW_TICKS};
use openstrike_core::weapons::reload::{reload_ticks, DRAW_TICKS, SWITCH_TICKS};
use openstrike_core::weapons::{weapon_data, WeaponId};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Switch cycles of the allocation test.
#[cfg(not(miri))]
const SWITCH_CYCLES: usize = 1_000;

/// Switch cycles of the allocation test, cut down for Miri: it interprets
/// every instruction (`tests/reload.rs` does the same).
#[cfg(miri)]
const SWITCH_CYCLES: usize = 8;

/// Shoots `rounds` times and fails when the inventory refuses a shot.
fn shoot(inventory: &mut Inventory, rounds: u32) {
    for _ in 0..rounds {
        assert!(inventory.consume_round(), "a ready weapon must fire");
    }
}

/// Runs the transition down to its last tick.
fn finish_switch(inventory: &mut Inventory) {
    for _ in 0..SWITCH_DRAW_TICKS {
        inventory.tick();
    }
    assert!(!inventory.is_switching());
}

/// The keys 1–5 select the five slots of `sistemas/05_ARMAS_GRANADAS.md` §6.
#[test]
fn the_keys_one_to_five_select_the_five_slots() {
    assert_eq!(Slot::COUNT, SLOT_COUNT);
    assert_eq!(SLOT_COUNT, 5);
    assert_eq!(Slot::ALL.map(Slot::key), [1, 2, 3, 4, 5]);
    assert_eq!(Slot::Primary.index(), 0);
    assert_eq!(Slot::C4.index(), 4);
    assert_eq!(Slot::from_index(5), None);
    // The transition is the switch plus the draw of `8c`: 26 + 12 = 38 ticks
    // at 64 Hz, which is 0.59 s.
    assert_eq!(SWITCH_DRAW_TICKS, SWITCH_TICKS + DRAW_TICKS);
    assert_eq!(SWITCH_DRAW_TICKS, 38);
}

/// Only the slot of the category owns the weapon; no weapon is invented.
#[test]
fn the_slots_validate_the_category_of_an_owned_weapon() {
    let mut inventory = Inventory::new();
    assert!(inventory.equip(Slot::Primary, WeaponId::Ak47));
    assert!(inventory.equip(Slot::Secondary, WeaponId::Glock));
    assert!(inventory.equip(Slot::Knife, WeaponId::Knife));
    assert_eq!(inventory.owned_count(), 3);
    assert_eq!(inventory.slot(Slot::Primary), Some(WeaponId::Ak47));
    // The host refuses a weapon in the wrong slot and the slot stays as it was.
    assert!(!inventory.equip(Slot::Secondary, WeaponId::M4A4));
    assert!(!inventory.equip(Slot::Primary, WeaponId::C4));
    assert_eq!(inventory.slot(Slot::Secondary), Some(WeaponId::Glock));
    // The grenade slot cannot own a weapon of the table.
    assert!(!inventory.equip(Slot::Grenades, WeaponId::Knife));
    assert!(!inventory.owns(Slot::Grenades));
    // The C4 is objective equipment and belongs to its own slot.
    assert!(inventory.equip(Slot::C4, WeaponId::C4));
    assert!(inventory.owns(Slot::C4));
}

/// An empty slot equips nothing: no weapon, no ammo and no shot.
#[test]
fn an_empty_slot_equips_nothing() {
    let mut inventory = Inventory::new();
    for slot in Slot::ALL {
        assert!(!inventory.request_switch(slot), "{slot:?} is empty");
    }
    assert_eq!(inventory.active_weapon(), None);
    assert!(!inventory.can_fire());
    assert!(!inventory.consume_round());
    assert!(!inventory.start_reload());
    assert_eq!((inventory.magazine(), inventory.reserve()), (0, 0));
    let mut hud = HudState::stub();
    inventory.write_hud(&mut hud);
    assert!(hud.weapon.is_empty(), "an empty hand shows no weapon name");
    assert_eq!((hud.ammo_mag, hud.ammo_reserve), (0, 0));
}

/// You can switch between the owned weapons, and no shot leaves the barrel
/// during the transition.
#[test]
fn no_firing_during_the_switch() {
    let mut inventory = Inventory::new();
    let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
    let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
    assert_eq!(inventory.active_slot(), Some(Slot::Primary));

    assert!(inventory.request_switch(Slot::Secondary));
    assert_eq!(inventory.switch_ticks(), SWITCH_DRAW_TICKS);
    for _ in 0..SWITCH_DRAW_TICKS {
        assert!(!inventory.can_fire(), "the transition blocks the trigger");
        assert!(!inventory.consume_round(), "a blocked shot spends nothing");
        inventory.tick();
    }
    assert!(!inventory.is_switching());
    assert_eq!(inventory.active_weapon(), Some(WeaponId::Glock));
    assert_eq!(inventory.magazine(), 20, "the blocked shots spent no round");
    assert!(inventory.consume_round(), "the drawn weapon fires again");
    assert_eq!(inventory.magazine(), 19);

    // The same through the wheel of the mouse.
    assert!(inventory.cycle(true));
    finish_switch(&mut inventory);
    assert_eq!(inventory.active_weapon(), Some(WeaponId::Ak47));
    assert!(inventory.cycle(false));
    finish_switch(&mut inventory);
    assert_eq!(inventory.active_weapon(), Some(WeaponId::Glock));
}

/// Each weapon keeps its own magazine and reserve across the switches.
#[test]
fn the_ammo_of_each_weapon_is_kept() {
    let mut inventory = Inventory::new();
    let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
    let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
    let _ = inventory.equip(Slot::Knife, WeaponId::Knife);

    shoot(&mut inventory, 27);
    assert_eq!(inventory.magazine(), 3);

    assert!(inventory.request_switch(Slot::Secondary));
    finish_switch(&mut inventory);
    // The VERIFIED Glock row of `06`: 20 / 120.
    assert_eq!((inventory.magazine(), inventory.reserve()), (20, 120));
    shoot(&mut inventory, 5);
    assert_eq!(inventory.magazine(), 15);

    assert!(inventory.request_switch(Slot::Primary));
    finish_switch(&mut inventory);
    assert_eq!(inventory.active_weapon(), Some(WeaponId::Ak47));
    assert_eq!(inventory.magazine(), 3, "the AK kept its three rounds");
    assert_eq!(inventory.reserve(), 90);
    assert_eq!(inventory.magazine_in(Slot::Secondary), 15);

    // The knife has no ammo and never counts as an empty weapon.
    assert!(inventory.request_switch(Slot::Knife));
    finish_switch(&mut inventory);
    assert_eq!(inventory.active_weapon(), Some(WeaponId::Knife));
    assert_eq!((inventory.magazine(), inventory.reserve()), (0, 0));
    assert!(inventory.can_fire(), "the knife still swings");
}

/// A switch cancels a reload of the weapon left behind and creates no ammo.
#[test]
fn a_switch_cancels_a_reload_and_creates_no_ammo() {
    let mut inventory = Inventory::new();
    let _ = inventory.equip(Slot::Primary, WeaponId::Awp);
    let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
    // The VERIFIED AWP row of `06`: 10 / 30.
    shoot(&mut inventory, 10);
    assert!(inventory.start_reload());
    assert!(!inventory.can_fire(), "a reload blocks the trigger");
    assert!(!inventory.start_reload(), "a second reload is refused");

    assert!(inventory.request_switch(Slot::Secondary));
    finish_switch(&mut inventory);
    assert!(inventory.request_switch(Slot::Primary));
    finish_switch(&mut inventory);
    assert_eq!(
        inventory.magazine(),
        0,
        "the cancelled reload moved nothing"
    );
    assert_eq!(inventory.reserve(), 30, "no round was created");
    // An empty magazine with a full reserve reloads normally again.
    assert!(inventory.start_reload());
    for _ in 0..reload_ticks(WeaponId::Awp) {
        inventory.tick();
    }
    assert_eq!(inventory.magazine(), 10);
    assert_eq!(inventory.reserve(), 20);
}

/// The HUD receives the weapon in hand and its ammo, and nothing stale.
#[test]
fn the_hud_shows_the_weapon_in_hand_and_its_ammo() {
    let mut inventory = Inventory::new();
    let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
    let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
    let mut hud = HudState::stub();

    inventory.write_hud(&mut hud);
    assert_eq!(hud.weapon.as_str(), "AK-47");
    assert_eq!((hud.ammo_mag, hud.ammo_reserve), (30, 90));
    shoot(&mut inventory, 4);
    inventory.write_hud(&mut hud);
    assert_eq!(hud.ammo_mag, 26);

    assert!(inventory.request_switch(Slot::Secondary));
    finish_switch(&mut inventory);
    inventory.write_hud(&mut hud);
    assert_eq!(hud.weapon.as_str(), "Glock-18");
    assert_eq!((hud.ammo_mag, hud.ammo_reserve), (20, 120));

    // The HUD keeps the rest of the state it already had.
    assert_eq!(hud.money, 800);
    assert_eq!(hud.hp, 100);
}

/// The host can validate a switch before it happens.
#[test]
fn the_host_can_validate_a_switch() {
    let mut inventory = Inventory::new();
    let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
    let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
    assert!(inventory.validate_switch(Slot::Secondary));
    assert!(!inventory.validate_switch(Slot::Primary), "already in hand");
    assert!(!inventory.validate_switch(Slot::Knife), "the slot is empty");
    // The request and the validation agree.
    let allowed = inventory.validate_switch(Slot::Secondary);
    assert_eq!(inventory.request_switch(Slot::Secondary), allowed);
    assert_eq!(inventory.active_slot(), Some(Slot::Secondary));
    assert!(!inventory.validate_switch(Slot::Secondary));
    // An unknown index is refused before it can reach a slot.
    assert_eq!(Slot::from_index(SLOT_COUNT), None);
    assert_eq!(
        Slot::from_index(SLOT_COUNT).map(|slot| inventory.request_switch(slot)),
        None
    );
}

/// The whole switch path allocates nothing: no heap in the 64 Hz loop.
#[test]
fn switching_allocates_nothing() {
    let mut hud = HudState::stub();
    assert_no_alloc(|| {
        let mut inventory = Inventory::new();
        let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
        let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
        let _ = inventory.equip(Slot::Knife, WeaponId::Knife);
        for step in 0..SWITCH_CYCLES {
            if step % 3 == 0 {
                inventory.tick();
            }
            if step % 7 == 0 {
                let _ = inventory.cycle(true);
            }
            if step % 11 == 0 {
                let _ = inventory.request_switch(Slot::Secondary);
            }
            let _ = inventory.consume_round();
            let _ = inventory.start_reload();
            inventory.tick();
            inventory.write_hud(&mut hud);
        }
    });
}

/// The table row of the weapon in hand is the one of `06`, never a copy.
#[test]
fn the_weapon_in_hand_reads_its_row() {
    let mut inventory = Inventory::new();
    let _ = inventory.equip(Slot::Primary, WeaponId::M4A4);
    let weapon = inventory.active_weapon().expect("a weapon in hand");
    assert_eq!(weapon_data(weapon).name, "M4A4");
    assert_eq!(inventory.magazine(), weapon_data(weapon).magazine);
    assert_eq!(inventory.reserve(), weapon_data(weapon).reserve);
}
