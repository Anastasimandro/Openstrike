// Copyright (c) 2026 OpenStrike Project
// table.rs is part of OpenStrike.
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

//! The weapon table (`8a`): `WeaponId`, `WeaponData` and the lookups.
//!
//! `06_REFERENCIA_GAME.md` fixes the enum order, the data fields and five
//! VERIFIED rows (AK-47, M4A4, AWP, Desert Eagle, Glock-18). Those five rows
//! are copied literally. The other rows are coherent public CS:GO data and
//! carry a `// TUNING` comment: they are provisional tuning, not values of
//! `06` (`07_DECISIONES.md` `D-31`).
//!
//! The enum has the 31 firearms and the knife of `06` plus the C4, so
//! [`WeaponId::COUNT`] is 33. The C4 is objective equipment, not a weapon
//! (`sistemas/05_ARMAS_GRANADAS.md` §1); it stays in the enum because `06`
//! lists it there, and its category says so.
//!
//! The table is `const`, `Copy` and build-time data: reading it in the 64 Hz
//! loop neither allocates nor calls trigonometry, so the values are identical
//! on Windows and Linux (`04_REFERENCIA_C99.md` §6).

/// Category of a weapon: `TipoArma` of `06`, plus the two special entries.
///
/// The categories are the groups of the `ArmaID` enum of `06` in the same
/// order, so counting the variants of the table gives 7 + 7 + 11 + 4 + 2 + 1 +
/// 1 = 33 rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponCategory {
    /// Pistol (`ARMA_GLOCK` … `ARMA_DEAGLE`).
    Pistol,
    /// Submachine gun (`ARMA_MAC10` … `ARMA_UMP45`).
    Smg,
    /// Rifle and sniper rifle (`ARMA_AK47` … `ARMA_SCAR20`).
    Rifle,
    /// Shotgun (`ARMA_NOVA` … `ARMA_SAWEDOFF`).
    Shotgun,
    /// Light machine gun (`ARMA_M249`, `ARMA_NEGEV`).
    Lmg,
    /// Melee weapon (`ARMA_CUCHILLO`).
    Knife,
    /// Objective equipment, not a weapon (`ARMA_BOMBA_C4`).
    Bomb,
}

/// Number of categories of [`WeaponCategory`].
pub const WEAPON_CATEGORY_COUNT: usize = 7;

impl WeaponCategory {
    /// Every category, in enum order (the order of the `06` groups).
    pub const ALL: [Self; WEAPON_CATEGORY_COUNT] = [
        Self::Pistol,
        Self::Smg,
        Self::Rifle,
        Self::Shotgun,
        Self::Lmg,
        Self::Knife,
        Self::Bomb,
    ];

    /// Short name of the category, as the interface and the logs print it.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pistol => "pistol",
            Self::Smg => "smg",
            Self::Rifle => "rifle",
            Self::Shotgun => "shotgun",
            Self::Lmg => "lmg",
            Self::Knife => "knife",
            Self::Bomb => "bomb",
        }
    }
}

/// The weapons of `06_REFERENCIA_GAME.md`, in the order of `ArmaID`.
///
/// [`WeaponId::C4`] is the last entry before [`WeaponId::COUNT`], exactly as
/// the C enum has it. The variant order is the table order: index `i` of
/// [`WEAPONS`] belongs to the variant with discriminant `i`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WeaponId {
    /// Glock-18 (`ARMA_GLOCK`). VERIFIED row of `06`.
    Glock,
    /// USP-S (`ARMA_USP_S`). TUNING row.
    UspS,
    /// P2000 (`ARMA_P2000`). TUNING row.
    P2000,
    /// P250 (`ARMA_P250`). TUNING row.
    P250,
    /// Five-SeveN (`ARMA_FIVE_SEVEN`). TUNING row.
    FiveSeven,
    /// Tec-9 (`ARMA_TEC9`). TUNING row.
    Tec9,
    /// Desert Eagle (`ARMA_DEAGLE`). VERIFIED row of `06`.
    Deagle,
    /// MAC-10 (`ARMA_MAC10`). TUNING row.
    Mac10,
    /// MP5-SD (`ARMA_MP5`). TUNING row.
    Mp5,
    /// MP7 (`ARMA_MP7`). TUNING row.
    Mp7,
    /// MP9 (`ARMA_MP9`). TUNING row.
    Mp9,
    /// PP-Bizon (`ARMA_PP_BIZON`). TUNING row.
    PpBizon,
    /// P90 (`ARMA_P90`). TUNING row.
    P90,
    /// UMP-45 (`ARMA_UMP45`). TUNING row.
    Ump45,
    /// AK-47 (`ARMA_AK47`). VERIFIED row of `06`.
    Ak47,
    /// M4A4 (`ARMA_M4A4`). VERIFIED row of `06`.
    M4A4,
    /// M4A1-S (`ARMA_M4A1_S`). TUNING row.
    M4A1S,
    /// FAMAS (`ARMA_FAMAS`). TUNING row.
    Famas,
    /// Galil AR (`ARMA_GALIL`). TUNING row.
    Galil,
    /// AUG (`ARMA_AUG`). TUNING row.
    Aug,
    /// SG 553 (`ARMA_SG553`). TUNING row.
    Sg553,
    /// AWP (`ARMA_AWP`). VERIFIED row of `06`.
    Awp,
    /// SSG 08 (`ARMA_SSG08`). TUNING row.
    Ssg08,
    /// G3SG1 (`ARMA_G3SG1`). TUNING row.
    G3sg1,
    /// SCAR-20 (`ARMA_SCAR20`). TUNING row.
    Scar20,
    /// Nova (`ARMA_NOVA`). TUNING row.
    Nova,
    /// XM1014 (`ARMA_XM1014`). TUNING row.
    Xm1014,
    /// MAG-7 (`ARMA_MAG7`). TUNING row.
    Mag7,
    /// Sawed-Off (`ARMA_SAWEDOFF`). TUNING row.
    SawedOff,
    /// M249 (`ARMA_M249`). TUNING row.
    M249,
    /// Negev (`ARMA_NEGEV`). TUNING row.
    Negev,
    /// Knife (`ARMA_CUCHILLO`), the melee weapon. TUNING row.
    Knife,
    /// C4 (`ARMA_BOMBA_C4`), objective equipment rather than a weapon.
    C4,
}

impl WeaponId {
    /// Number of weapons: the 31 firearms and the knife of `06`, plus the C4.
    ///
    /// It is derived from the last variant, so adding a variant to the enum
    /// moves the count and the table length with it (a missing row then fails
    /// to compile instead of shifting the lookups).
    pub const COUNT: usize = Self::C4 as usize + 1;

    /// Every weapon, in enum order (the same order as [`WEAPONS`]).
    pub const ALL: [Self; Self::COUNT] = [
        Self::Glock,
        Self::UspS,
        Self::P2000,
        Self::P250,
        Self::FiveSeven,
        Self::Tec9,
        Self::Deagle,
        Self::Mac10,
        Self::Mp5,
        Self::Mp7,
        Self::Mp9,
        Self::PpBizon,
        Self::P90,
        Self::Ump45,
        Self::Ak47,
        Self::M4A4,
        Self::M4A1S,
        Self::Famas,
        Self::Galil,
        Self::Aug,
        Self::Sg553,
        Self::Awp,
        Self::Ssg08,
        Self::G3sg1,
        Self::Scar20,
        Self::Nova,
        Self::Xm1014,
        Self::Mag7,
        Self::SawedOff,
        Self::M249,
        Self::Negev,
        Self::Knife,
        Self::C4,
    ];

    /// `true` when holding the trigger keeps firing. Pistols, bolt-action
    /// snipers and pump shotguns need one click per shot.
    #[must_use]
    pub const fn is_automatic(self) -> bool {
        !matches!(
            self,
            Self::Glock
                | Self::UspS
                | Self::P2000
                | Self::P250
                | Self::FiveSeven
                | Self::Tec9
                | Self::Deagle
                | Self::Awp
                | Self::Ssg08
                | Self::Nova
                | Self::Mag7
                | Self::SawedOff
        )
    }

    /// Position of the weapon in the table, `0..WeaponId::COUNT`.
    #[inline]
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Weapon at `index`, or `None` when the index is out of range.
    ///
    /// This is the entry point for an id that comes from a file or from the
    /// network: an id of 200 or of `usize::MAX` is refused here instead of
    /// indexing the table (`04_REFERENCIA_C99.md` §10).
    #[inline]
    #[must_use]
    pub const fn from_index(index: usize) -> Option<Self> {
        if index < Self::COUNT {
            Some(Self::ALL[index])
        } else {
            None
        }
    }
}

/// One row of the weapon table: `DatosArma` of `06`.
///
/// Damages are the head and body values of `06` without a helmet at point
/// blank; the armour and distance rules belong to `8b-2`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponData {
    /// Name the interface and the kill feed print (`nombre`).
    pub name: &'static str,
    /// Group of the weapon (`tipo`).
    pub category: WeaponCategory,
    /// Price in dollars (`precio`).
    pub price: u16,
    /// Rounds per minute (`cadencia`).
    pub rpm: u16,
    /// Head damage without a helmet (`dano_cabeza`).
    ///
    /// The field is `u16` even though `06` declares `u8`: the VERIFIED AWP row
    /// has 459 head damage, which does not fit `u8`. The protected value wins
    /// over the declared C width; no value of `06` is changed.
    pub head_damage: u16,
    /// Body damage without armour (`dano_cuerpo`). `u16` for symmetry with
    /// [`Self::head_damage`].
    pub body_damage: u16,
    /// Wall penetration level, 1 to 3 (`penetracion`); 0 for melee and C4.
    pub penetration: u8,
    /// Rounds of the magazine (`cargador`).
    pub magazine: u8,
    /// Rounds of the reserve (`reserva`).
    pub reserve: u8,
    /// Movement-speed multiplier, 1.0 = no penalty (`velocidad_mov`).
    pub speed: f32,
}

// A row is read-only data: it must stay small enough to be copied by value
// and to fit the fixed arrays of the inventory (`8d`). 64 bytes leaves room
// for one more field without a layout change.
const _: () = assert!(core::mem::size_of::<WeaponData>() <= 64);

// The five rows of the `VERIFIED` table of `06` are the first, seventh,
// fifteenth, sixteenth and twenty-second rows. The constants below are written
// once so the table cannot drift from the verified values by a typo in an
// unrelated row.
const AK47_PRICE: u16 = 2700;
const AK47_RPM: u16 = 600;
const AK47_HEAD: u16 = 143;
const AK47_BODY: u16 = 36;
const AK47_PEN: u8 = 2;
const AK47_MAG: u8 = 30;
const AK47_RESERVE: u8 = 90;
const AK47_SPEED: f32 = 0.98;

/// The complete table, one row per [`WeaponId`] in enum order.
///
/// The five `06` rows are exact; every other row ends with `// TUNING`.
pub const WEAPONS: [WeaponData; WeaponId::COUNT] = [
    // VERIFIED (06): $0 (T), 46 head, 28 body, pen 1, 400 RPM, 20/120, 1.00.
    WeaponData {
        name: "Glock-18",
        category: WeaponCategory::Pistol,
        price: 0,
        rpm: 400,
        head_damage: 46,
        body_damage: 28,
        penetration: 1,
        magazine: 20,
        reserve: 120,
        speed: 1.0,
    },
    // TUNING
    WeaponData {
        name: "USP-S",
        category: WeaponCategory::Pistol,
        price: 200,
        rpm: 352,
        head_damage: 140,
        body_damage: 35,
        penetration: 1,
        magazine: 12,
        reserve: 24,
        speed: 1.0,
    },
    // TUNING
    WeaponData {
        name: "P2000",
        category: WeaponCategory::Pistol,
        price: 200,
        rpm: 352,
        head_damage: 140,
        body_damage: 35,
        penetration: 1,
        magazine: 13,
        reserve: 52,
        speed: 1.0,
    },
    // TUNING
    WeaponData {
        name: "P250",
        category: WeaponCategory::Pistol,
        price: 300,
        rpm: 400,
        head_damage: 151,
        body_damage: 38,
        penetration: 2,
        magazine: 13,
        reserve: 26,
        speed: 1.0,
    },
    // TUNING
    WeaponData {
        name: "Five-SeveN",
        category: WeaponCategory::Pistol,
        price: 500,
        rpm: 400,
        head_damage: 126,
        body_damage: 32,
        penetration: 2,
        magazine: 20,
        reserve: 100,
        speed: 1.0,
    },
    // TUNING
    WeaponData {
        name: "Tec-9",
        category: WeaponCategory::Pistol,
        price: 500,
        rpm: 500,
        head_damage: 123,
        body_damage: 33,
        penetration: 1,
        magazine: 18,
        reserve: 90,
        speed: 1.0,
    },
    // VERIFIED (06): $700, 158 head, 53 body, pen 2, 267 RPM, 7/35, 1.00.
    WeaponData {
        name: "Desert Eagle",
        category: WeaponCategory::Pistol,
        price: 700,
        rpm: 267,
        head_damage: 158,
        body_damage: 53,
        penetration: 2,
        magazine: 7,
        reserve: 35,
        speed: 1.0,
    },
    // TUNING
    WeaponData {
        name: "MAC-10",
        category: WeaponCategory::Smg,
        price: 1050,
        rpm: 800,
        head_damage: 105,
        body_damage: 29,
        penetration: 1,
        magazine: 30,
        reserve: 100,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "MP5-SD",
        category: WeaponCategory::Smg,
        price: 1500,
        rpm: 750,
        head_damage: 106,
        body_damage: 27,
        penetration: 1,
        magazine: 30,
        reserve: 120,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "MP7",
        category: WeaponCategory::Smg,
        price: 1500,
        rpm: 750,
        head_damage: 105,
        body_damage: 29,
        penetration: 1,
        magazine: 30,
        reserve: 120,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "MP9",
        category: WeaponCategory::Smg,
        price: 1250,
        rpm: 857,
        head_damage: 110,
        body_damage: 26,
        penetration: 1,
        magazine: 30,
        reserve: 120,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "PP-Bizon",
        category: WeaponCategory::Smg,
        price: 1400,
        rpm: 750,
        head_damage: 92,
        body_damage: 27,
        penetration: 1,
        magazine: 64,
        reserve: 120,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "P90",
        category: WeaponCategory::Smg,
        price: 2350,
        rpm: 857,
        head_damage: 105,
        body_damage: 26,
        penetration: 1,
        magazine: 50,
        reserve: 100,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "UMP-45",
        category: WeaponCategory::Smg,
        price: 1200,
        rpm: 666,
        head_damage: 120,
        body_damage: 35,
        penetration: 1,
        magazine: 25,
        reserve: 100,
        speed: 0.94,
    },
    // VERIFIED (06): $2700, 143 head, 36 body, pen 2, 600 RPM, 30/90, 0.98.
    WeaponData {
        name: "AK-47",
        category: WeaponCategory::Rifle,
        price: AK47_PRICE,
        rpm: AK47_RPM,
        head_damage: AK47_HEAD,
        body_damage: AK47_BODY,
        penetration: AK47_PEN,
        magazine: AK47_MAG,
        reserve: AK47_RESERVE,
        speed: AK47_SPEED,
    },
    // VERIFIED (06): $3100, 131 head, 33 body, pen 2, 666 RPM, 30/90, 0.98.
    WeaponData {
        name: "M4A4",
        category: WeaponCategory::Rifle,
        price: 3100,
        rpm: 666,
        head_damage: 131,
        body_damage: 33,
        penetration: 2,
        magazine: 30,
        reserve: 90,
        speed: 0.98,
    },
    // TUNING
    WeaponData {
        name: "M4A1-S",
        category: WeaponCategory::Rifle,
        price: 2900,
        rpm: 600,
        head_damage: 132,
        body_damage: 33,
        penetration: 2,
        magazine: 20,
        reserve: 80,
        speed: 0.98,
    },
    // TUNING
    WeaponData {
        name: "FAMAS",
        category: WeaponCategory::Rifle,
        price: 2050,
        rpm: 666,
        head_damage: 124,
        body_damage: 30,
        penetration: 2,
        magazine: 25,
        reserve: 90,
        speed: 0.98,
    },
    // TUNING
    WeaponData {
        name: "Galil AR",
        category: WeaponCategory::Rifle,
        price: 1800,
        rpm: 666,
        head_damage: 126,
        body_damage: 30,
        penetration: 2,
        magazine: 35,
        reserve: 90,
        speed: 0.98,
    },
    // TUNING
    WeaponData {
        name: "AUG",
        category: WeaponCategory::Rifle,
        price: 3300,
        rpm: 666,
        head_damage: 132,
        body_damage: 28,
        penetration: 2,
        magazine: 30,
        reserve: 90,
        speed: 0.98,
    },
    // TUNING
    WeaponData {
        name: "SG 553",
        category: WeaponCategory::Rifle,
        price: 3000,
        rpm: 545,
        head_damage: 150,
        body_damage: 30,
        penetration: 2,
        magazine: 30,
        reserve: 90,
        speed: 0.98,
    },
    // VERIFIED (06): $4750, 459 head, 115 body, pen 3, 41 RPM, 10/30, 0.87.
    WeaponData {
        name: "AWP",
        category: WeaponCategory::Rifle,
        price: 4750,
        rpm: 41,
        head_damage: 459,
        body_damage: 115,
        penetration: 3,
        magazine: 10,
        reserve: 30,
        speed: 0.87,
    },
    // TUNING
    WeaponData {
        name: "SSG 08",
        category: WeaponCategory::Rifle,
        price: 1700,
        rpm: 48,
        head_damage: 440,
        body_damage: 88,
        penetration: 2,
        magazine: 10,
        reserve: 90,
        speed: 0.95,
    },
    // TUNING
    WeaponData {
        name: "G3SG1",
        category: WeaponCategory::Rifle,
        price: 5000,
        rpm: 240,
        head_damage: 448,
        body_damage: 98,
        penetration: 3,
        magazine: 20,
        reserve: 90,
        speed: 0.9,
    },
    // TUNING
    WeaponData {
        name: "SCAR-20",
        category: WeaponCategory::Rifle,
        price: 5000,
        rpm: 240,
        head_damage: 448,
        body_damage: 98,
        penetration: 3,
        magazine: 20,
        reserve: 90,
        speed: 0.9,
    },
    // TUNING
    WeaponData {
        name: "Nova",
        category: WeaponCategory::Shotgun,
        price: 1050,
        rpm: 68,
        head_damage: 104,
        body_damage: 26,
        penetration: 1,
        magazine: 8,
        reserve: 32,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "XM1014",
        category: WeaponCategory::Shotgun,
        price: 2000,
        rpm: 171,
        head_damage: 100,
        body_damage: 20,
        penetration: 1,
        magazine: 7,
        reserve: 32,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "MAG-7",
        category: WeaponCategory::Shotgun,
        price: 1800,
        rpm: 68,
        head_damage: 120,
        body_damage: 30,
        penetration: 1,
        magazine: 5,
        reserve: 32,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "Sawed-Off",
        category: WeaponCategory::Shotgun,
        price: 1100,
        rpm: 68,
        head_damage: 128,
        body_damage: 32,
        penetration: 1,
        magazine: 7,
        reserve: 32,
        speed: 0.94,
    },
    // TUNING
    WeaponData {
        name: "M249",
        category: WeaponCategory::Lmg,
        price: 5200,
        rpm: 750,
        head_damage: 160,
        body_damage: 32,
        penetration: 2,
        magazine: 100,
        reserve: 200,
        speed: 0.8,
    },
    // TUNING
    WeaponData {
        name: "Negev",
        category: WeaponCategory::Lmg,
        price: 1700,
        rpm: 1000,
        head_damage: 144,
        body_damage: 35,
        penetration: 2,
        magazine: 150,
        reserve: 200,
        speed: 0.8,
    },
    // TUNING: melee, no head multiplier (the backstab of `8b-2` decides the
    // damage) and no ammo, so the magazine and the reserve stay at zero.
    WeaponData {
        name: "Knife",
        category: WeaponCategory::Knife,
        price: 0,
        rpm: 60,
        head_damage: 40,
        body_damage: 40,
        penetration: 0,
        magazine: 0,
        reserve: 0,
        speed: 1.0,
    },
    // TUNING: objective equipment. The explosion is the job of `10c`, so the
    // weapon table keeps it at zero damage and zero ammo.
    WeaponData {
        name: "C4",
        category: WeaponCategory::Bomb,
        price: 0,
        rpm: 0,
        head_damage: 0,
        body_damage: 0,
        penetration: 0,
        magazine: 0,
        reserve: 0,
        speed: 1.0,
    },
];

/// Row of `id`.
///
/// Every [`WeaponId`] has one row, so the call is total and cannot panic:
/// the index is the variant discriminant and always below
/// [`WeaponId::COUNT`].
#[inline]
#[must_use]
pub fn weapon_data(id: WeaponId) -> &'static WeaponData {
    // Defensive fallback: unreachable for a valid `WeaponId`, and the loop
    // must never panic (`04_REFERENCIA_C99.md` §5).
    WEAPONS.get(id.index()).unwrap_or(&WEAPONS[0])
}

/// Row at `index`, or `None` when `index` is not a weapon.
///
/// This is the bounds-checked form of [`weapon_data`] for an id that arrives
/// from a file or the network.
#[inline]
#[must_use]
pub fn weapon_data_at(index: usize) -> Option<&'static WeaponData> {
    WEAPONS.get(index)
}

/// Name of `id` (`nombre` of `06`).
#[inline]
#[must_use]
pub fn weapon_name(id: WeaponId) -> &'static str {
    weapon_data(id).name
}

/// Price of `id` in dollars (`precio` of `06`).
#[inline]
#[must_use]
pub fn weapon_price(id: WeaponId) -> u16 {
    weapon_data(id).price
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_covers_all_33_entries_of_06() {
        assert_eq!(WeaponId::COUNT, 33);
        assert_eq!(WEAPONS.len(), WeaponId::COUNT);
        assert_eq!(WeaponId::ALL.len(), WeaponId::COUNT);
        assert_eq!(
            WeaponId::from_index(WeaponId::COUNT - 1),
            Some(WeaponId::C4)
        );
        assert_eq!(WeaponId::from_index(WeaponId::COUNT), None);
        assert_eq!(WeaponId::from_index(usize::MAX), None);
    }

    #[test]
    fn the_verified_ak47_row_is_exact() {
        let ak = weapon_data(WeaponId::Ak47);
        assert_eq!(ak.name, "AK-47");
        assert_eq!(ak.price, 2700);
        assert_eq!(ak.head_damage, 143);
        assert_eq!(ak.body_damage, 36);
        assert_eq!(ak.penetration, 2);
        assert_eq!(ak.rpm, 600);
        assert_eq!(ak.magazine, 30);
        assert_eq!(ak.reserve, 90);
        assert_eq!(ak.speed, 0.98);
    }

    #[test]
    fn a_lookup_never_reads_outside_the_table() {
        assert_eq!(weapon_data_at(0), Some(&WEAPONS[0]));
        assert_eq!(
            weapon_data_at(WeaponId::C4.index()).map(|row| row.name),
            Some("C4")
        );
        assert_eq!(weapon_data_at(WeaponId::COUNT), None);
        assert_eq!(weapon_data_at(usize::MAX), None);
    }
}
