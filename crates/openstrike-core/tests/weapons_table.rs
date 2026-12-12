// Copyright (c) 2026 OpenStrike Project
// weapons_table.rs is part of OpenStrike.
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

//! `8a` acceptance tests: the table of `06` is complete, the five VERIFIED
//! rows are literal, the categories add up and no lookup reads out of range.

#![allow(clippy::float_cmp)] // the table stores the exact literals it compares

use openstrike_core::hud_state::HUD_WEAPON_MAX;
use openstrike_core::weapons::{
    weapon_data, weapon_data_at, weapon_name, weapon_price, WeaponCategory, WeaponId, WEAPONS,
};

/// One VERIFIED row of `06_REFERENCIA_GAME.md`: without a helmet at point
/// blank, exactly as the protected table prints it.
struct Verified {
    id: WeaponId,
    name: &'static str,
    price: u16,
    head: u16,
    body: u16,
    penetration: u8,
    rpm: u16,
    magazine: u8,
    reserve: u8,
    speed: f32,
}

/// The five VERIFIED rows, in the order of the `06` table.
const VERIFIED: [Verified; 5] = [
    Verified {
        id: WeaponId::Ak47,
        name: "AK-47",
        price: 2700,
        head: 143,
        body: 36,
        penetration: 2,
        rpm: 600,
        magazine: 30,
        reserve: 90,
        speed: 0.98,
    },
    Verified {
        id: WeaponId::M4A4,
        name: "M4A4",
        price: 3100,
        head: 131,
        body: 33,
        penetration: 2,
        rpm: 666,
        magazine: 30,
        reserve: 90,
        speed: 0.98,
    },
    Verified {
        id: WeaponId::Awp,
        name: "AWP",
        price: 4750,
        head: 459,
        body: 115,
        penetration: 3,
        rpm: 41,
        magazine: 10,
        reserve: 30,
        speed: 0.87,
    },
    Verified {
        id: WeaponId::Deagle,
        name: "Desert Eagle",
        price: 700,
        head: 158,
        body: 53,
        penetration: 2,
        rpm: 267,
        magazine: 7,
        reserve: 35,
        speed: 1.0,
    },
    Verified {
        id: WeaponId::Glock,
        name: "Glock-18",
        price: 0,
        head: 46,
        body: 28,
        penetration: 1,
        rpm: 400,
        magazine: 20,
        reserve: 120,
        speed: 1.0,
    },
];

#[test]
fn the_table_has_one_row_per_weapon_in_enum_order() {
    assert_eq!(WeaponId::COUNT, 33, "31 firearms + knife + C4");
    assert_eq!(WEAPONS.len(), WeaponId::COUNT);
    assert_eq!(WeaponId::ALL.len(), WeaponId::COUNT);
    for (index, id) in WeaponId::ALL.iter().enumerate() {
        assert_eq!(
            id.index(),
            index,
            "the variant order of `06` must be the table order"
        );
        assert_eq!(
            WeaponId::from_index(index),
            Some(*id),
            "every index maps back to its weapon"
        );
        assert_eq!(weapon_data(*id), &WEAPONS[index]);
    }
}

#[test]
fn the_five_verified_rows_equal_06_literally() {
    for row in &VERIFIED {
        let data = weapon_data(row.id);
        let name = row.name;
        assert_eq!(data.name, name);
        assert_eq!(data.price, row.price, "{name} price");
        assert_eq!(data.head_damage, row.head, "{name} head damage");
        assert_eq!(data.body_damage, row.body, "{name} body damage");
        assert_eq!(data.penetration, row.penetration, "{name} penetration");
        assert_eq!(data.rpm, row.rpm, "{name} rounds per minute");
        assert_eq!(data.magazine, row.magazine, "{name} magazine");
        assert_eq!(data.reserve, row.reserve, "{name} reserve");
        assert_eq!(data.speed, row.speed, "{name} move speed");
    }
}

#[test]
fn every_entry_has_a_name_and_a_category() {
    let mut names: [&str; WeaponId::COUNT] = [""; WeaponId::COUNT];
    for (index, id) in WeaponId::ALL.iter().enumerate() {
        let data = weapon_data(*id);
        assert!(!data.name.is_empty(), "{id:?} needs a name");
        assert!(
            data.name.len() <= HUD_WEAPON_MAX,
            "{name} does not fit the {HUD_WEAPON_MAX} bytes of the HUD",
            name = data.name
        );
        assert!(
            !names.contains(&data.name),
            "duplicate name {name}",
            name = data.name
        );
        names[index] = data.name;
        assert_eq!(weapon_name(*id), data.name);
        assert_eq!(weapon_price(*id), data.price);
        assert!(
            WeaponCategory::ALL.contains(&data.category),
            "{name} has no category",
            name = data.name
        );
    }
}

#[test]
fn the_categories_add_up_to_the_groups_of_06() {
    let mut counts = [0_usize; WeaponCategory::ALL.len()];
    for id in WeaponId::ALL {
        let category = weapon_data(id).category;
        let index = WeaponCategory::ALL
            .iter()
            .position(|candidate| *candidate == category)
            .expect("every category is in ALL");
        counts[index] += 1;
    }
    // 7 pistols, 7 SMGs, 11 rifles, 4 shotguns, 2 LMGs, the knife and the C4.
    assert_eq!(counts, [7, 7, 11, 4, 2, 1, 1]);
    assert_eq!(counts.iter().sum::<usize>(), WeaponId::COUNT);
    for (index, category) in WeaponCategory::ALL.iter().enumerate() {
        assert!(counts[index] > 0, "category {category:?} is unused");
        assert!(!category.label().is_empty());
    }
    // The C4 is objective equipment, the knife is the melee weapon.
    assert_eq!(weapon_data(WeaponId::C4).category, WeaponCategory::Bomb);
    assert_eq!(weapon_data(WeaponId::Knife).category, WeaponCategory::Knife);
}

#[test]
fn no_row_holds_an_absurd_value() {
    for id in WeaponId::ALL {
        let data = weapon_data(id);
        let name = data.name;
        assert!(data.speed > 0.0 && data.speed <= 1.0, "{name} move speed");
        assert!(data.penetration <= 3, "{name} penetration");
        assert!(data.rpm <= 1200, "{name} fire rate");
        assert!(data.magazine <= 200, "{name} magazine");
        assert!(data.reserve <= 200, "{name} reserve");
        assert!(data.price <= 5200, "{name} price");
        match data.category {
            // A firearm does more damage on a headshot than on a body hit.
            WeaponCategory::Pistol
            | WeaponCategory::Smg
            | WeaponCategory::Rifle
            | WeaponCategory::Shotgun
            | WeaponCategory::Lmg => {
                assert!(data.head_damage > data.body_damage, "{name} head vs body");
                assert!(!data.name.is_empty());
                assert!(data.magazine > 0, "{name} must hold ammunition");
                assert!(data.reserve > 0, "{name} must have a reserve");
                assert!(data.penetration >= 1, "{name} penetration level");
            }
            // The knife and the C4 carry no ammunition and no wall penetration.
            WeaponCategory::Knife | WeaponCategory::Bomb => {
                assert_eq!(data.magazine, 0, "{name} has no magazine");
                assert_eq!(data.reserve, 0, "{name} has no reserve");
                assert_eq!(data.penetration, 0, "{name} has no penetration");
            }
        }
    }
}

#[test]
fn an_out_of_range_id_is_refused_instead_of_read() {
    assert_eq!(weapon_data_at(0), Some(&WEAPONS[0]));
    assert_eq!(
        weapon_data_at(WeaponId::C4.index()).map(|row| row.name),
        Some("C4")
    );
    // One past the last weapon and the two extremes: no panic, no read.
    assert_eq!(weapon_data_at(WeaponId::COUNT), None);
    assert_eq!(weapon_data_at(usize::MAX), None);
    assert_eq!(WeaponId::from_index(WeaponId::COUNT), None);
    assert_eq!(WeaponId::from_index(usize::MAX), None);
}

#[test]
fn the_table_allocates_nothing_to_read() {
    // The same lookup 10 000 times: the table is `const` data, so the calls
    // are plain loads. This is a smoke test of the API shape, not the
    // `no_alloc` harness (this module adds no per-tick code).
    let mut total = 0_u32;
    for _ in 0..10_000 {
        for id in WeaponId::ALL {
            total += u32::from(weapon_price(id));
            total += u32::from(weapon_data(id).magazine);
            total += weapon_name(id).len() as u32;
        }
    }
    assert!(total > 0);
}
