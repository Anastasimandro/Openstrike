// Copyright (c) 2026 OpenStrike Project
// economy.rs is part of OpenStrike.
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

//! Economy and buying of task `10b`: money, bonuses, clamp, purchase rules
//! and the no-alloc check. The values are compared with `06_REFERENCIA_GAME.md`.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::game::economy::{
    loss_bonus, BuyCategory, BuyConditions, BuyError, BuyItem, Economy, Equipment, BUY_LIST_MAX,
    KNIFE_KILL_BONUS, LOSS_BONUS, MAX_MONEY, PLANT_BONUS, START_MONEY, WEAPON_KILL_BONUS,
    WIN_BONUS,
};
use openstrike_core::game::rounds::{NullReset, RoundInput, RoundPhase, Rounds};
use openstrike_core::hud_state::HudState;
use openstrike_core::weapons::inventory::{Inventory, Slot};
use openstrike_core::weapons::table::{weapon_price, WeaponCategory, WeaponId};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

const OK: BuyConditions = BuyConditions {
    buy_phase: true,
    in_buy_zone: true,
    slot_free: true,
};

#[test]
fn the_values_match_section_06() {
    // `Economy — System 10b` of 06_REFERENCIA_GAME.md.
    assert_eq!(START_MONEY, 800, "DINERO_INICIAL");
    assert_eq!(MAX_MONEY, 16_000, "DINERO_MAXIMO");
    assert_eq!(WIN_BONUS, 3_250, "BONUS_VICTORIA");
    assert_eq!(WEAPON_KILL_BONUS, 300, "BONUS_KILL_ARMA");
    assert_eq!(KNIFE_KILL_BONUS, 1_500, "BONUS_KILL_CUCHILLO");
    assert_eq!(PLANT_BONUS, 300, "BONUS_PLANT_BOMBA");
    assert_eq!(LOSS_BONUS, [1_400, 1_900, 2_400, 2_900, 3_400]);
}

#[test]
fn the_balance_never_exceeds_the_max_or_drops_below_zero() {
    let mut economy = Economy::new();
    assert_eq!(economy.money(), 800);
    assert_eq!(economy.add(50_000), MAX_MONEY);
    assert_eq!(economy.add(1), MAX_MONEY);
    assert_eq!(economy.add(-999_999), 0);
    assert_eq!(economy.add(-1), 0);
    assert!(!economy.spend(1));
    assert_eq!(economy.money(), 0);
    // Adding after the clamp works again.
    assert_eq!(economy.add(1_234), 1_234);
    // The win bonus clamps at 16 000 too.
    let mut rich = Economy::new();
    let _ = rich.add(15_000);
    rich.award_win();
    assert_eq!(rich.money(), MAX_MONEY);
}

#[test]
fn the_win_and_loss_bonuses_match_section_06() {
    let mut economy = Economy::new();
    let _ = economy.add(-800); // zero balance
    assert_eq!(economy.award_win(), 3_250);
    assert_eq!(economy.money(), 3_250);
    // Five losses follow the scaled table, then it stays at 3 400.
    let mut losses = Economy::new();
    let _ = losses.add(-800);
    for expected in [1_400, 1_900, 2_400, 2_900, 3_400, 3_400] {
        assert_eq!(losses.award_loss(), expected);
        assert_eq!(losses.next_loss_bonus(), 3_400.min(expected + 500));
    }
    assert_eq!(
        losses.money(),
        1_400 + 1_900 + 2_400 + 2_900 + 3_400 + 3_400
    );
    // A win resets the streak.
    losses.award_win();
    assert_eq!(losses.loss_streak(), 0);
    assert_eq!(losses.award_loss(), 1_400);
    assert_eq!(loss_bonus(0), 1_400);
    assert_eq!(loss_bonus(3), 2_900);
    assert_eq!(loss_bonus(9), 3_400);
}

#[test]
fn kills_and_plants_add_the_stated_amounts() {
    let mut economy = Economy::new();
    let _ = economy.add(-800);
    assert_eq!(economy.award_kill(WeaponId::Ak47), 300);
    assert_eq!(economy.money(), 300);
    assert_eq!(economy.award_kill(WeaponId::Awp), 300);
    assert_eq!(economy.award_kill(WeaponId::Deagle), 300);
    assert_eq!(economy.money(), 900);
    assert_eq!(economy.award_kill(WeaponId::Knife), 1_500);
    assert_eq!(economy.money(), 2_400);
    assert_eq!(economy.award_plant(), 300);
    assert_eq!(economy.money(), 2_700);
    // The plant clamps at the maximum.
    let mut rich = Economy::new();
    let _ = rich.add(16_000);
    assert_eq!(rich.award_kill(WeaponId::Knife), 1_500);
    assert_eq!(rich.money(), MAX_MONEY);
    assert_eq!(rich.award_plant(), 300);
    assert_eq!(rich.money(), MAX_MONEY);
}

#[test]
fn prices_come_from_the_weapon_table_and_no_other_list() {
    let mut seen = 0_usize;
    for category in BuyCategory::ALL {
        let mut list = [BuyItem::Equipment(Equipment::Decoy); BUY_LIST_MAX];
        let count = category.items(&mut list);
        for item in &list[..count] {
            seen += 1;
            if let BuyItem::Weapon(weapon) = item {
                assert_eq!(item.price(), weapon_price(*weapon));
                assert_eq!(
                    item.label(),
                    openstrike_core::weapons::table::weapon_name(*weapon)
                );
                let c = openstrike_core::weapons::table::weapon_data(*weapon).category;
                assert!(matches!(
                    c,
                    WeaponCategory::Pistol
                        | WeaponCategory::Smg
                        | WeaponCategory::Rifle
                        | WeaponCategory::Shotgun
                        | WeaponCategory::Lmg
                ));
            }
        }
    }
    assert_eq!(seen, 31 + Equipment::ALL.len());
    assert_eq!(BuyItem::Weapon(WeaponId::Knife).category(), None);
    assert_eq!(BuyItem::Weapon(WeaponId::C4).category(), None);
}

#[test]
fn you_cannot_buy_outside_the_zone_or_the_phase() {
    let mut economy = Economy::new();
    let _ = economy.add(16_000);
    let ak = BuyItem::Weapon(WeaponId::Ak47);
    let no_phase = BuyConditions {
        buy_phase: false,
        ..OK
    };
    let no_zone = BuyConditions {
        in_buy_zone: false,
        ..OK
    };
    assert_eq!(economy.buy(ak, no_phase), Err(BuyError::PhaseClosed));
    assert_eq!(economy.buy(ak, no_zone), Err(BuyError::OutsideBuyZone));
    assert_eq!(economy.money(), MAX_MONEY);
    // The round machine gate of `10a`: Freeze is not the buy phase, Buy is.
    let mut rounds = Rounds::new();
    let mut reset = NullReset;
    rounds.start(&mut reset);
    assert_eq!(rounds.phase(), RoundPhase::Freeze);
    assert!(!rounds.can_buy());
    let mut guard = 0_u32;
    while !rounds.can_buy() && guard < 1_000 {
        rounds.tick(RoundInput::alive(1, 1), &mut reset);
        guard += 1;
    }
    assert!(rounds.can_buy(), "the buy phase opens after Freeze");
    let conditions = BuyConditions {
        buy_phase: rounds.can_buy(),
        in_buy_zone: true,
        slot_free: true,
    };
    let mut inventory = Inventory::new();
    assert_eq!(
        economy.buy_weapon(&mut inventory, WeaponId::Ak47, conditions),
        Ok(2700)
    );
    assert_eq!(economy.money(), MAX_MONEY - 2700);
}

#[test]
fn you_cannot_buy_without_money_or_a_slot() {
    let mut economy = Economy::new(); // 800
    let mut inventory = Inventory::new();
    // Not enough money for a rifle.
    assert_eq!(
        economy.buy_weapon(&mut inventory, WeaponId::Ak47, OK),
        Err(BuyError::InsufficientFunds)
    );
    assert_eq!(inventory.owned_count(), 0);
    // Enough for a pistol: the secondary slot is free, then it is taken.
    assert_eq!(
        economy.buy_weapon(&mut inventory, WeaponId::Glock, OK),
        Ok(0)
    );
    assert_eq!(
        economy.buy_weapon(&mut inventory, WeaponId::P2000, OK),
        Err(BuyError::SlotOccupied)
    );
    assert_eq!(inventory.slot(Slot::Secondary), Some(WeaponId::Glock));
    // The knife and the C4 have no buyable slot.
    assert_eq!(
        economy.buy_weapon(&mut inventory, WeaponId::Knife, OK),
        Err(BuyError::NoSlot)
    );
    assert_eq!(
        economy.buy_weapon(&mut inventory, WeaponId::C4, OK),
        Err(BuyError::NoSlot)
    );
    // The equipment path checks the slot flag and the balance.
    let defuse = BuyItem::Equipment(Equipment::DefuseKit);
    assert_eq!(
        economy.buy(
            defuse,
            BuyConditions {
                slot_free: false,
                ..OK
            }
        ),
        Err(BuyError::SlotOccupied)
    );
    assert_eq!(economy.buy(defuse, OK), Ok(400), "800 covers the 400 kit");
    assert_eq!(economy.money(), 400);
    assert_eq!(economy.buy(defuse, OK), Ok(400), "400 covers a second kit");
    assert_eq!(economy.money(), 0);
    assert_eq!(
        economy.buy(defuse, OK),
        Err(BuyError::InsufficientFunds),
        "0 is not enough for a third kit"
    );
    assert_eq!(economy.money(), 0, "refused buys never take money");
}

#[test]
fn buying_a_rifle_deducts_the_table_price_and_equips_the_primary() {
    let mut economy = Economy::new();
    let _ = economy.add(10_000);
    let mut inventory = Inventory::new();
    let before = economy.money();
    let price = u16::from(weapon_price(WeaponId::Awp));
    assert_eq!(
        economy.buy_weapon(&mut inventory, WeaponId::Awp, OK),
        Ok(price)
    );
    assert_eq!(economy.money(), before - price);
    assert_eq!(inventory.slot(Slot::Primary), Some(WeaponId::Awp));
    assert_eq!(inventory.active_weapon(), Some(WeaponId::Awp));
}

#[test]
fn the_hud_reads_the_confirmed_balance() {
    let mut economy = Economy::new();
    let mut hud = HudState::stub();
    economy.write_hud(&mut hud);
    assert_eq!(hud.money, 800);
    let _ = economy.add(400);
    economy.write_hud(&mut hud);
    assert_eq!(hud.money, 1_200);
}

#[test]
fn the_economy_allocates_nothing() {
    let mut economy = Economy::new();
    let mut inventory = Inventory::new();
    let mut hud = HudState::new();
    let mut list = [BuyItem::Equipment(Equipment::Decoy); BUY_LIST_MAX];
    assert_no_alloc(|| {
        for turn in 0..1_000 {
            let _ = economy.add(16_000);
            if turn % 2 == 0 {
                economy.award_win();
            } else {
                economy.award_loss();
            }
            economy.award_kill(if turn % 3 == 0 {
                WeaponId::Knife
            } else {
                WeaponId::M4A4
            });
            economy.award_plant();
            let _ = economy.buy(BuyItem::Equipment(Equipment::ArmourHelmet), OK);
            let _ = BuyCategory::ALL[turn % BuyCategory::ALL.len()].items(&mut list);
            let _ = economy.buy_weapon(&mut inventory, WeaponId::Glock, OK);
            economy.write_hud(&mut hud);
        }
    });
}
