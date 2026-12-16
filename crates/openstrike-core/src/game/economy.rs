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

//! Per-player money and buying (`10b`): the values of `06_REFERENCIA_GAME.md`
//! and the purchase rules of `sistemas/06_RONDAS_ECONOMIA_C4.md` §3–§4.
//!
//! The economy is plain `Copy` state plus pure functions, so the 64 Hz loop
//! allocates nothing and gets the same bits on Windows and Linux:
//!
//! 1. **Money.** It starts at `DINERO_INICIAL` 800 and never leaves
//!    `0..=DINERO_MAXIMO` (16 000): every change clamps, exactly like the
//!    protected snippet of `06`.
//! 2. **Round bonuses.** A round win gives `BONUS_VICTORIA` 3 250 and resets the
//!    loss streak. A round loss gives `BONUS_DERROTA[streak]` — 1 400, 1 900,
//!    2 400, 2 900, 3 400 — and the streak stops at index 4.
//! 3. **Events.** A weapon kill gives `BONUS_KILL_ARMA` 300, a knife kill gives
//!    `BONUS_KILL_CUCHILLO` 1 500 and the bomb plant gives `BONUS_PLANT_BOMBA`
//!    300.
//! 4. **Buying.** A purchase is legal only in the buy phase (`Rounds::can_buy`)
//!    and inside the buy zone; the item needs a free slot and the balance must
//!    cover the price. Weapon prices come from
//!    [`crate::weapons::table::weapon_price`], never from a second table.
//!    Equipment (armour, helmet, defuse kit, the six grenades) has no price in
//!    `06`: the constants below are TUNING values recorded in
//!    `sistemas/06_RONDAS_ECONOMIA_C4.md` §10.
//! 5. **Host authority.** The client never changes its own balance: the host
//!    runs [`Economy`] and [`Economy::buy_weapon`] and sends the confirmed
//!    money to the HUD ([`Economy::write_hud`]).

use crate::hud_state::HudState;
use crate::weapons::inventory::{Inventory, Slot};
use crate::weapons::table::{weapon_data, WeaponCategory, WeaponId};

/// `DINERO_INICIAL` of `06`: money at the start of a match.
pub const START_MONEY: u16 = 800;

/// `DINERO_MAXIMO` of `06`: the balance never goes above this value.
pub const MAX_MONEY: u16 = 16_000;

/// `BONUS_VICTORIA` of `06`: money for winning the round.
pub const WIN_BONUS: u16 = 3_250;

/// `BONUS_KILL_ARMA` of `06`: money for a kill with a firearm.
pub const WEAPON_KILL_BONUS: u16 = 300;

/// `BONUS_KILL_CUCHILLO` of `06`: money for a kill with the knife.
pub const KNIFE_KILL_BONUS: u16 = 1_500;

/// `BONUS_PLANT_BOMBA` of `06`: money for planting the bomb.
pub const PLANT_BONUS: u16 = 300;

/// `BONUS_DERROTA[5]` of `06`: money for losing a round, indexed by streak.
pub const LOSS_BONUS: [u16; 5] = [1_400, 1_900, 2_400, 2_900, 3_400];

/// Highest loss-streak index: more losses keep the last bonus.
pub const MAX_LOSS_STREAK: u8 = 4;

/// Price of the armour vest (TUNING, `06` has no equipment price).
pub const ARMOUR_PRICE: u16 = 650;

/// Price of the helmet plus the armour vest (TUNING).
pub const ARMOUR_HELMET_PRICE: u16 = 1_000;

/// Price of the defuse kit (TUNING).
pub const DEFUSE_KIT_PRICE: u16 = 400;

/// Price of an HE grenade (TUNING).
pub const HE_GRENADE_PRICE: u16 = 300;

/// Price of a flashbang (TUNING).
pub const FLASHBANG_PRICE: u16 = 200;

/// Price of a smoke grenade (TUNING).
pub const SMOKE_PRICE: u16 = 300;

/// Price of a molotov (TUNING).
pub const MOLOTOV_PRICE: u16 = 400;

/// Price of an incendiary grenade (TUNING).
pub const INCENDIARY_PRICE: u16 = 600;

/// Price of a decoy (TUNING).
pub const DECOY_PRICE: u16 = 50;

/// Largest number of items one buy category shows (rifles: 11 rows).
pub const BUY_LIST_MAX: usize = 11;

/// Loss bonus for `streak` consecutive losses; the index saturates at
/// [`MAX_LOSS_STREAK`] (the last row of `BONUS_DERROTA` of `06`).
#[inline]
#[must_use]
pub fn loss_bonus(streak: u8) -> u16 {
    LOSS_BONUS[usize::from(streak.min(MAX_LOSS_STREAK))]
}

/// Money and loss streak of one player (`10b`).
///
/// The state is two small integers, so it is `Copy` and can live in the
/// player array of the network (`13b-*`). Every method clamps: the balance
/// never drops below 0 and never passes [`MAX_MONEY`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Economy {
    money: u16,
    loss_streak: u8,
}

impl Economy {
    /// A fresh player: [`START_MONEY`] and a loss streak of zero.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            money: START_MONEY,
            loss_streak: 0,
        }
    }

    /// Current balance in dollars, `0..=MAX_MONEY`.
    #[inline]
    #[must_use]
    pub const fn money(&self) -> u16 {
        self.money
    }

    /// Number of consecutive round losses, `0..=MAX_LOSS_STREAK`.
    #[inline]
    #[must_use]
    pub const fn loss_streak(&self) -> u8 {
        self.loss_streak
    }

    /// Bonus the next lost round gives, without changing the state.
    #[inline]
    #[must_use]
    pub fn next_loss_bonus(&self) -> u16 {
        loss_bonus(self.loss_streak)
    }

    /// Adds `amount` (negative removes) with a clamp to `0..=MAX_MONEY`.
    ///
    /// Returns the new balance. The clamp is the one of the protected snippet
    /// of `06`: money is always clamped when given.
    pub fn add(&mut self, amount: i32) -> u16 {
        let total = i64::from(self.money) + i64::from(amount);
        let clamped = total.clamp(0, i64::from(MAX_MONEY));
        self.money = u16::try_from(clamped).unwrap_or(0);
        self.money
    }

    /// Whether the player can pay `price`.
    #[inline]
    #[must_use]
    pub const fn can_afford(&self, price: u16) -> bool {
        self.money >= price
    }

    /// Spends `price`; `false` and no change when the balance is too small.
    #[must_use]
    pub const fn spend(&mut self, price: u16) -> bool {
        if self.money < price {
            return false;
        }
        self.money -= price;
        true
    }

    /// Gives the winner bonus of `06` and resets the loss streak.
    pub fn award_win(&mut self) -> u16 {
        self.loss_streak = 0;
        self.add(i32::from(WIN_BONUS));
        WIN_BONUS
    }

    /// Gives the scaled loss bonus of `06` and increases the streak up to
    /// [`MAX_LOSS_STREAK`].
    pub fn award_loss(&mut self) -> u16 {
        let bonus = loss_bonus(self.loss_streak);
        self.loss_streak = self.loss_streak.saturating_add(1).min(MAX_LOSS_STREAK);
        self.add(i32::from(bonus));
        bonus
    }

    /// Gives the kill bonus of `06`: 1 500 for the knife, 300 otherwise.
    pub fn award_kill(&mut self, weapon: WeaponId) -> u16 {
        let bonus = if weapon_data(weapon).category == WeaponCategory::Knife {
            KNIFE_KILL_BONUS
        } else {
            WEAPON_KILL_BONUS
        };
        self.add(i32::from(bonus));
        bonus
    }

    /// Gives `BONUS_PLANT_BOMBA` of `06` for planting the bomb.
    pub fn award_plant(&mut self) -> u16 {
        self.add(i32::from(PLANT_BONUS));
        PLANT_BONUS
    }

    /// Back to the start of a match: [`START_MONEY`] and no loss streak.
    pub const fn reset(&mut self) {
        self.money = START_MONEY;
        self.loss_streak = 0;
    }

    /// Copies the confirmed balance into the HUD state (`7b`).
    ///
    /// The HUD only reads the state; the host writes the balance here after
    /// every confirmed change (`sistemas/06` §3).
    pub const fn write_hud(&self, hud: &mut HudState) {
        hud.money = self.money;
    }

    /// Checks a purchase against the buy rules without changing anything.
    ///
    /// The checks run in this order: buy phase, buy zone, slot, balance. The
    /// `conditions` come from the host, which owns the round machine (`10a`)
    /// and the buy zones of the map (`M-4`).
    pub fn validate(&self, item: BuyItem, conditions: BuyConditions) -> Result<u16, BuyError> {
        if !conditions.buy_phase {
            return Err(BuyError::PhaseClosed);
        }
        if !conditions.in_buy_zone {
            return Err(BuyError::OutsideBuyZone);
        }
        if item.weapon_slot().is_none() && matches!(item, BuyItem::Weapon(_)) {
            return Err(BuyError::NoSlot);
        }
        if !conditions.slot_free {
            return Err(BuyError::SlotOccupied);
        }
        let price = item.price();
        if !self.can_afford(price) {
            return Err(BuyError::InsufficientFunds);
        }
        Ok(price)
    }

    /// Buys `item` after [`Self::validate`]: spends the price and returns it.
    ///
    /// For a weapon the caller applies the result with [`Self::buy_weapon`];
    /// for equipment the host applies the effect (armour, kit or a grenade of
    /// `9a`/`9b`) after this returns `Ok`. A refused purchase changes nothing.
    pub fn buy(&mut self, item: BuyItem, conditions: BuyConditions) -> Result<u16, BuyError> {
        let price = self.validate(item, conditions)?;
        if !self.spend(price) {
            return Err(BuyError::InsufficientFunds);
        }
        Ok(price)
    }

    /// Host purchase of a weapon: validates, spends and equips `weapon` into
    /// the inventory (`8d`).
    ///
    /// The destination slot comes from the weapon category, so a knife, the
    /// C4 or a weapon of the wrong category is refused with
    /// [`BuyError::NoSlot`]. A slot that already owns a weapon is refused with
    /// [`BuyError::SlotOccupied`], so the player never pays for a weapon that
    /// cannot be held. The `slot_free` flag of `conditions` is not read here:
    /// for weapons the inventory is the slot authority.
    pub fn buy_weapon(
        &mut self,
        inventory: &mut Inventory,
        weapon: WeaponId,
        conditions: BuyConditions,
    ) -> Result<u16, BuyError> {
        if !conditions.buy_phase {
            return Err(BuyError::PhaseClosed);
        }
        if !conditions.in_buy_zone {
            return Err(BuyError::OutsideBuyZone);
        }
        let item = BuyItem::Weapon(weapon);
        let Some(slot) = item.weapon_slot() else {
            return Err(BuyError::NoSlot);
        };
        if !slot.accepts(weapon) || inventory.owns(slot) {
            return Err(BuyError::SlotOccupied);
        }
        let price = item.price();
        if !self.spend(price) {
            return Err(BuyError::InsufficientFunds);
        }
        let _ = inventory.equip(slot, weapon);
        Ok(price)
    }
}

impl Default for Economy {
    fn default() -> Self {
        Self::new()
    }
}

/// Equipment of the buy menu: it has no [`WeaponId`], so it has its own table.
///
/// The prices are TUNING values (`sistemas/06_RONDAS_ECONOMIA_C4.md` §10):
/// `06` defines the economy figures but no equipment price.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Equipment {
    /// Armour vest (100 armour).
    Armour,
    /// Armour vest plus helmet.
    ArmourHelmet,
    /// Defuse kit (`10c`).
    DefuseKit,
    /// HE grenade (`9a`, `9b`).
    HeGrenade,
    /// Flashbang (`9a`, `9b`).
    Flashbang,
    /// Smoke grenade (`9a`, `9b`).
    Smoke,
    /// Molotov (`9a`, `9b`).
    Molotov,
    /// Incendiary grenade (`9a`, `9b`).
    Incendiary,
    /// Decoy (`9a`, `9b`).
    Decoy,
}

impl Equipment {
    /// Every equipment item, in menu order.
    pub const ALL: [Self; 9] = [
        Self::Armour,
        Self::ArmourHelmet,
        Self::DefuseKit,
        Self::HeGrenade,
        Self::Flashbang,
        Self::Smoke,
        Self::Molotov,
        Self::Incendiary,
        Self::Decoy,
    ];

    /// Name the buy menu shows.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Armour => "Kevlar Vest",
            Self::ArmourHelmet => "Kevlar + Helmet",
            Self::DefuseKit => "Defuse Kit",
            Self::HeGrenade => "HE Grenade",
            Self::Flashbang => "Flashbang",
            Self::Smoke => "Smoke Grenade",
            Self::Molotov => "Molotov",
            Self::Incendiary => "Incendiary",
            Self::Decoy => "Decoy",
        }
    }

    /// TUNING price of the item in dollars.
    #[inline]
    #[must_use]
    pub const fn price(self) -> u16 {
        match self {
            Self::Armour => ARMOUR_PRICE,
            Self::ArmourHelmet => ARMOUR_HELMET_PRICE,
            Self::DefuseKit => DEFUSE_KIT_PRICE,
            Self::HeGrenade => HE_GRENADE_PRICE,
            Self::Flashbang => FLASHBANG_PRICE,
            Self::Smoke => SMOKE_PRICE,
            Self::Molotov => MOLOTOV_PRICE,
            Self::Incendiary => INCENDIARY_PRICE,
            Self::Decoy => DECOY_PRICE,
        }
    }
}

/// The six buy categories of `sistemas/06` §4.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BuyCategory {
    /// Pistols (secondary slot).
    Pistols,
    /// SMGs (primary slot).
    Smgs,
    /// Rifles and sniper rifles (primary slot).
    #[default]
    Rifles,
    /// Shotguns (primary slot).
    Shotguns,
    /// Light machine guns (primary slot).
    Lmgs,
    /// Armour, kits and grenades.
    Equipment,
}

impl BuyCategory {
    /// Every category, in menu order.
    pub const ALL: [Self; 6] = [
        Self::Pistols,
        Self::Smgs,
        Self::Rifles,
        Self::Shotguns,
        Self::Lmgs,
        Self::Equipment,
    ];

    /// Short tab name of the category.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pistols => "PISTOLS",
            Self::Smgs => "SMGS",
            Self::Rifles => "RIFLES",
            Self::Shotguns => "SHOTGUNS",
            Self::Lmgs => "LMGS",
            Self::Equipment => "EQUIPMENT",
        }
    }

    /// Weapon category of this buy tab, or `None` for the equipment tab.
    #[inline]
    #[must_use]
    pub const fn weapon_category(self) -> Option<WeaponCategory> {
        match self {
            Self::Pistols => Some(WeaponCategory::Pistol),
            Self::Smgs => Some(WeaponCategory::Smg),
            Self::Rifles => Some(WeaponCategory::Rifle),
            Self::Shotguns => Some(WeaponCategory::Shotgun),
            Self::Lmgs => Some(WeaponCategory::Lmg),
            Self::Equipment => None,
        }
    }

    /// Fills `out` with the items of this category and returns how many fit.
    ///
    /// It is the list the buy menu draws; prices are read from the weapon
    /// table of `8a` and from [`Equipment::price`], never copied here.
    pub fn items(self, out: &mut [BuyItem; BUY_LIST_MAX]) -> usize {
        let mut count = 0_usize;
        if let Some(category) = self.weapon_category() {
            for weapon in WeaponId::ALL {
                if count >= BUY_LIST_MAX {
                    break;
                }
                if weapon_data(weapon).category == category {
                    out[count] = BuyItem::Weapon(weapon);
                    count += 1;
                }
            }
        } else {
            for equipment in Equipment::ALL {
                if count >= BUY_LIST_MAX {
                    break;
                }
                out[count] = BuyItem::Equipment(equipment);
                count += 1;
            }
        }
        count
    }
}

/// One line of the buy menu: a weapon of `8a` or an equipment item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuyItem {
    /// A weapon; its price is the `precio` column of the table of `06`.
    Weapon(WeaponId),
    /// Equipment with a TUNING price.
    Equipment(Equipment),
}

impl BuyItem {
    /// Price in dollars, always read from the single source of the item.
    #[inline]
    #[must_use]
    pub fn price(self) -> u16 {
        match self {
            Self::Weapon(weapon) => weapon_data(weapon).price,
            Self::Equipment(equipment) => equipment.price(),
        }
    }

    /// Name the buy menu shows.
    #[inline]
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Weapon(weapon) => weapon_data(weapon).name,
            Self::Equipment(equipment) => equipment.label(),
        }
    }

    /// Buy tab the item belongs to, or `None` for the knife and the C4.
    #[must_use]
    pub fn category(self) -> Option<BuyCategory> {
        match self {
            Self::Weapon(weapon) => match weapon_data(weapon).category {
                WeaponCategory::Pistol => Some(BuyCategory::Pistols),
                WeaponCategory::Smg => Some(BuyCategory::Smgs),
                WeaponCategory::Rifle => Some(BuyCategory::Rifles),
                WeaponCategory::Shotgun => Some(BuyCategory::Shotguns),
                WeaponCategory::Lmg => Some(BuyCategory::Lmgs),
                WeaponCategory::Knife | WeaponCategory::Bomb => None,
            },
            Self::Equipment(_) => Some(BuyCategory::Equipment),
        }
    }

    /// Inventory slot a purchase goes into, or `None` when the item cannot be
    /// bought into a slot (knife, C4, equipment).
    #[must_use]
    pub fn weapon_slot(self) -> Option<Slot> {
        match self {
            Self::Weapon(weapon) => match weapon_data(weapon).category {
                WeaponCategory::Pistol => Some(Slot::Secondary),
                WeaponCategory::Smg
                | WeaponCategory::Rifle
                | WeaponCategory::Shotgun
                | WeaponCategory::Lmg => Some(Slot::Primary),
                WeaponCategory::Knife | WeaponCategory::Bomb => None,
            },
            Self::Equipment(_) => None,
        }
    }
}

/// Why a purchase was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuyError {
    /// The round is not in its buy phase.
    PhaseClosed,
    /// The player is not inside a buy zone.
    OutsideBuyZone,
    /// The item has no buyable slot (knife, C4).
    NoSlot,
    /// The destination slot is already taken.
    SlotOccupied,
    /// The balance does not cover the price.
    InsufficientFunds,
}

impl core::fmt::Display for BuyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::PhaseClosed => "the buy phase is over",
            Self::OutsideBuyZone => "not inside a buy zone",
            Self::NoSlot => "the item has no buyable slot",
            Self::SlotOccupied => "the slot is already taken",
            Self::InsufficientFunds => "not enough money",
        })
    }
}

impl std::error::Error for BuyError {}

/// Host facts of a purchase: the round phase, the zone and the free slot.
///
/// The host fills it from `Rounds::can_buy` (`10a`) and the buy zones of the
/// map (`M-4`), so the client cannot grant itself a purchase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuyConditions {
    /// True during the buy phase (`Rounds::can_buy`).
    pub buy_phase: bool,
    /// True while the player stands inside a buy zone.
    pub in_buy_zone: bool,
    /// True while the destination slot (or equipment allowance) is free.
    pub slot_free: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_match_the_reference() {
        // Values of the `Economy — System 10b` block of `06_REFERENCIA_GAME.md`.
        assert_eq!(START_MONEY, 800, "DINERO_INICIAL");
        assert_eq!(MAX_MONEY, 16_000, "DINERO_MAXIMO");
        assert_eq!(WIN_BONUS, 3_250, "BONUS_VICTORIA");
        assert_eq!(WEAPON_KILL_BONUS, 300, "BONUS_KILL_ARMA");
        assert_eq!(KNIFE_KILL_BONUS, 1_500, "BONUS_KILL_CUCHILLO");
        assert_eq!(PLANT_BONUS, 300, "BONUS_PLANT_BOMBA");
        assert_eq!(LOSS_BONUS, [1_400, 1_900, 2_400, 2_900, 3_400]);
        assert_eq!(loss_bonus(0), 1_400);
        assert_eq!(loss_bonus(4), 3_400);
        assert_eq!(loss_bonus(200), 3_400, "the streak saturates");
    }

    #[test]
    fn the_balance_clamps_at_both_ends() {
        let mut economy = Economy::new();
        assert_eq!(economy.money(), START_MONEY);
        assert_eq!(economy.add(i32::MAX), MAX_MONEY);
        assert_eq!(economy.add(1), MAX_MONEY);
        assert_eq!(economy.add(i32::MIN), 0);
        assert_eq!(economy.add(-5), 0);
        assert_eq!(economy.add(120), 120);
        assert_eq!(economy.money(), 120);
    }

    #[test]
    fn buying_checks_phase_zone_slot_and_money() {
        let mut economy = Economy::new();
        let item = BuyItem::Weapon(WeaponId::Glock);
        let ok = BuyConditions {
            buy_phase: true,
            in_buy_zone: true,
            slot_free: true,
        };
        assert_eq!(economy.buy(item, ok), Ok(0), "the Glock is free");
        assert_eq!(
            economy.buy(
                BuyItem::Weapon(WeaponId::Ak47),
                BuyConditions {
                    buy_phase: false,
                    ..ok
                }
            ),
            Err(BuyError::PhaseClosed)
        );
        assert_eq!(
            economy.buy(
                BuyItem::Weapon(WeaponId::Ak47),
                BuyConditions {
                    in_buy_zone: false,
                    ..ok
                }
            ),
            Err(BuyError::OutsideBuyZone)
        );
        assert_eq!(
            economy.buy(
                BuyItem::Weapon(WeaponId::Ak47),
                BuyConditions {
                    slot_free: false,
                    ..ok
                }
            ),
            Err(BuyError::SlotOccupied)
        );
        assert_eq!(
            economy.buy(BuyItem::Weapon(WeaponId::Ak47), ok),
            Err(BuyError::InsufficientFunds),
            "800 is less than 2700"
        );
        assert_eq!(
            economy.buy(BuyItem::Weapon(WeaponId::Knife), ok),
            Err(BuyError::NoSlot)
        );
        assert_eq!(
            economy.money(),
            START_MONEY,
            "a refused buy changes nothing"
        );
    }

    #[test]
    fn categories_list_every_weapon_once() {
        let mut listed = 0_usize;
        for category in BuyCategory::ALL {
            let mut out = [BuyItem::Equipment(Equipment::Decoy); BUY_LIST_MAX];
            let count = category.items(&mut out);
            assert!(count <= BUY_LIST_MAX);
            for item in &out[..count] {
                assert_eq!(item.category(), Some(category));
                let BuyItem::Weapon(weapon) = item else {
                    continue;
                };
                assert_ne!(weapon_data(*weapon).category, WeaponCategory::Knife);
                assert_ne!(weapon_data(*weapon).category, WeaponCategory::Bomb);
            }
            if category != BuyCategory::Equipment {
                listed += count;
            }
        }
        // The 31 firearms of `06` plus no knife and no C4.
        assert_eq!(listed, 31);
    }

    #[test]
    fn buy_weapon_uses_the_inventory_and_the_table_price() {
        let mut economy = Economy::new();
        let mut inventory = Inventory::new();
        let ok = BuyConditions {
            buy_phase: true,
            in_buy_zone: true,
            slot_free: true,
        };
        // 800 is not enough for the AK-47.
        assert_eq!(
            economy.buy_weapon(&mut inventory, WeaponId::Ak47, ok),
            Err(BuyError::InsufficientFunds)
        );
        // The Glock is free and goes into the secondary slot.
        assert_eq!(
            economy.buy_weapon(&mut inventory, WeaponId::Glock, ok),
            Ok(0)
        );
        assert_eq!(inventory.slot(Slot::Secondary), Some(WeaponId::Glock));
        // The secondary slot is taken now.
        assert_eq!(
            economy.buy_weapon(&mut inventory, WeaponId::Deagle, ok),
            Err(BuyError::SlotOccupied)
        );
        // Knife and C4 have no buyable slot.
        assert_eq!(
            economy.buy_weapon(&mut inventory, WeaponId::Knife, ok),
            Err(BuyError::NoSlot)
        );
        assert_eq!(
            economy.buy_weapon(&mut inventory, WeaponId::C4, ok),
            Err(BuyError::NoSlot)
        );
    }

    #[test]
    fn equipment_prices_are_positive_and_cover_every_item() {
        for equipment in Equipment::ALL {
            assert!(equipment.price() > 0, "{equipment:?} must cost something");
            assert!(
                equipment.label().len() >= 3,
                "{equipment:?} needs a menu label"
            );
        }
        let mut out = [BuyItem::Equipment(Equipment::Decoy); BUY_LIST_MAX];
        let count = BuyCategory::Equipment.items(&mut out);
        assert_eq!(count, Equipment::ALL.len());
    }
}
