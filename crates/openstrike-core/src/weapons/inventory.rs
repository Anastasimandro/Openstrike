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

//! Inventory and weapon switching (`8d`): the five slots, the weapon each one
//! owns, the switch transition and the ammo of every weapon.
//!
//! `sistemas/05_ARMAS_GRANADAS.md` §6 fixes the rules of this module:
//!
//! 1. **Slots.** There are [`SLOT_COUNT`] slots in the key order of the game:
//!    primary (key 1), secondary (key 2), knife (key 3), grenades (key 4) and
//!    C4 (key 5). [`Slot::from_index`] is the checked form for an index that
//!    arrives from the keyboard or the network.
//! 2. **Ownership.** A slot holds at most one weapon, and [`Slot::accepts`] is
//!    the only rule that decides which one: a primary takes an SMG, a rifle, a
//!    shotgun or an LMG, the secondary takes a pistol, the knife takes the
//!    knife and the C4 takes the C4. The grenade slot accepts nothing, because
//!    no [`WeaponId`] is a grenade: grenades arrive with `9a`. An empty slot
//!    equips nothing and no weapon is invented here.
//! 3. **Ammo is kept per weapon.** Every owned weapon keeps its own [`Reload`]
//!    state machine of `8c`, so the magazine, the reserve and the phase of a
//!    weapon are exactly as it was left when the player switched away.
//!    [`Reload::switch_to`] re-equips a weapon with the full row of `06`, so
//!    this module switches the *active state* instead of moving one state
//!    machine from weapon to weapon.
//! 4. **The transition.** A switch spends [`SWITCH_DRAW_TICKS`] (the
//!    `SWITCH_TICKS` plus the `DRAW_TICKS` of `8c`, 38 ticks = 0.59 s) and the
//!    player cannot fire during it; [`Inventory::can_fire`] and
//!    [`Inventory::consume_round`] are the only checks the shot path needs. The
//!    reload of the weapon that is left behind is cancelled by
//!    [`Reload::cancel`], exactly as `8c` says.
//! 5. **Ticks, not the wall clock.** Everything is counted in simulation ticks
//!    at 64 Hz, so the host and a predicting client get the same result
//!    (`04_REFERENCIA_C99.md` §11).
//!
//! Dropping or picking up a weapon (`8f`) is deferred to v1.1 and is not here.
//! The host API of the network is [`Inventory::equip`] and
//! [`Inventory::validate_switch`]; buying (`10b`), health and respawn (`8e`)
//! and the network itself (`13d-*`) build on them.

use crate::fixed::FixedStr;
use crate::hud_state::HudState;
use crate::weapons::reload::{Reload, WeaponState, DRAW_TICKS, SWITCH_TICKS};
use crate::weapons::table::{weapon_data, WeaponCategory, WeaponId};

/// Number of slots of the inventory: primary, secondary, knife, grenades, C4.
pub const SLOT_COUNT: usize = 5;

/// Ticks one weapon switch takes: the switch plus the draw of `8c`.
///
/// 38 ticks are 0.59 s at the 64 Hz tick. The two parts are the TUNING values
/// of `8c` (`SWITCH_TICKS` 26 and `DRAW_TICKS` 12); this module adds no timing
/// of its own.
pub const SWITCH_DRAW_TICKS: u32 = SWITCH_TICKS + DRAW_TICKS;

/// One slot of the inventory, in the key order of the game (keys 1 to 5).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Key 1: SMG, rifle, shotgun or LMG.
    Primary,
    /// Key 2: pistol.
    Secondary,
    /// Key 3: the knife, always owned.
    Knife,
    /// Key 4: grenades (`9a`); no [`WeaponId`] is a grenade yet.
    Grenades,
    /// Key 5: the C4 (`10c`), objective equipment rather than a weapon.
    C4,
}

impl Slot {
    /// Number of slots; it is [`SLOT_COUNT`].
    pub const COUNT: usize = SLOT_COUNT;

    /// Every slot, in key order.
    pub const ALL: [Self; SLOT_COUNT] = [
        Self::Primary,
        Self::Secondary,
        Self::Knife,
        Self::Grenades,
        Self::C4,
    ];

    /// Position of the slot in key order, `0..SLOT_COUNT`.
    #[inline]
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Slot at `index`, or `None` when the index is out of range.
    ///
    /// This is the entry point for an index that comes from a keyboard event
    /// or from the network (`04_REFERENCIA_C99.md` §10).
    #[inline]
    #[must_use]
    pub const fn from_index(index: usize) -> Option<Self> {
        if index < SLOT_COUNT {
            Some(Self::ALL[index])
        } else {
            None
        }
    }

    /// Number of the key that selects the slot, `1..=5`.
    #[inline]
    #[must_use]
    pub const fn key(self) -> u8 {
        self as u8 + 1
    }

    /// Short name of the slot, as the interface and the logs print it.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Knife => "knife",
            Self::Grenades => "grenades",
            Self::C4 => "c4",
        }
    }

    /// Whether the slot can own `weapon`.
    ///
    /// The rule reads the category of the row of `06` and nothing else, so no
    /// weapon is invented and no list is duplicated here. The grenade slot
    /// accepts nothing: grenades are not a [`WeaponId`] and `9a` adds them.
    #[must_use]
    pub fn accepts(self, weapon: WeaponId) -> bool {
        let category = weapon_data(weapon).category;
        match self {
            Self::Primary => matches!(
                category,
                WeaponCategory::Smg
                    | WeaponCategory::Rifle
                    | WeaponCategory::Shotgun
                    | WeaponCategory::Lmg
            ),
            Self::Secondary => category == WeaponCategory::Pistol,
            Self::Knife => category == WeaponCategory::Knife,
            Self::Grenades => false,
            Self::C4 => category == WeaponCategory::Bomb,
        }
    }
}

// The enum and the array length must agree: a new slot without an entry here
// fails to compile instead of shifting every key by one.
const _: () = assert!(Slot::C4 as usize + 1 == SLOT_COUNT);

/// The weapon of one slot and its own state machine of `8c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SlotState {
    /// The owned weapon, or `None` while the slot is empty.
    weapon: Option<WeaponId>,
    /// Ammo and phase of that weapon; a placeholder while the slot is empty.
    reload: Reload,
}

impl SlotState {
    /// An empty slot. The knife is the placeholder state: it owns no ammo, so
    /// nothing of it can leak into the game while the slot holds no weapon.
    fn empty() -> Self {
        Self {
            weapon: None,
            reload: Reload::new(WeaponId::Knife),
        }
    }
}

/// The five slots of one player, which slot is in hand and the switch timer.
///
/// The state is a few fixed arrays, so it is `Copy`, it fits the player array
/// of the network (`13b-*`) and it allocates nothing in the 64 Hz loop. Call
/// [`Inventory::tick`] once per simulation tick, [`Inventory::request_switch`]
/// or [`Inventory::cycle`] on the keys and the wheel, and
/// [`Inventory::consume_round`] on the trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inventory {
    slots: [SlotState; SLOT_COUNT],
    active: Option<Slot>,
    switch_ticks: u32,
}

impl Inventory {
    /// An inventory that owns nothing: every slot is empty and no weapon is in
    /// hand.
    #[must_use]
    pub fn new() -> Self {
        Self {
            slots: [SlotState::empty(); SLOT_COUNT],
            active: None,
            switch_ticks: 0,
        }
    }

    /// The weapon of `slot`, or `None` when the slot is empty.
    #[inline]
    #[must_use]
    pub const fn slot(&self, slot: Slot) -> Option<WeaponId> {
        self.state(slot).weapon
    }

    /// Whether `slot` owns a weapon.
    #[inline]
    #[must_use]
    pub const fn owns(&self, slot: Slot) -> bool {
        self.state(slot).weapon.is_some()
    }

    /// The slot in hand, or `None` while the player holds nothing.
    #[inline]
    #[must_use]
    pub const fn active_slot(&self) -> Option<Slot> {
        self.active
    }

    /// The weapon in hand, or `None` while the player holds nothing.
    #[inline]
    #[must_use]
    pub fn active_weapon(&self) -> Option<WeaponId> {
        self.active.and_then(|slot| self.state(slot).weapon)
    }

    /// Number of slots that own a weapon.
    #[must_use]
    pub fn owned_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|state| state.weapon.is_some())
            .count()
    }

    /// Ticks left of the switch in progress; `0` when the weapon is in hand.
    #[inline]
    #[must_use]
    pub const fn switch_ticks(&self) -> u32 {
        self.switch_ticks
    }

    /// Whether a switch is still running and the trigger is blocked by it.
    #[inline]
    #[must_use]
    pub const fn is_switching(&self) -> bool {
        self.switch_ticks > 0
    }

    /// Ticks left of the reload of the weapon in hand; `0` when none runs.
    #[must_use]
    pub fn reload_ticks_left(&self) -> u32 {
        self.active.map_or(0, |slot| {
            let reload = self.state(slot).reload;
            if reload.state() == WeaponState::Reloading {
                reload.ticks_left()
            } else {
                0
            }
        })
    }

    /// Rounds in the magazine of the weapon in hand; `0` when there is none.
    #[inline]
    #[must_use]
    pub fn magazine(&self) -> u8 {
        self.active
            .map_or(0, |slot| self.state(slot).reload.magazine())
    }

    /// Rounds in the reserve of the weapon in hand; `0` when there is none.
    #[inline]
    #[must_use]
    pub fn reserve(&self) -> u8 {
        self.active
            .map_or(0, |slot| self.state(slot).reload.reserve())
    }

    /// Rounds in the magazine of `slot`; `0` when the slot is empty.
    #[inline]
    #[must_use]
    pub const fn magazine_in(&self, slot: Slot) -> u8 {
        self.state(slot).reload.magazine()
    }

    /// Whether the player can fire right now: a weapon in hand, no switch in
    /// progress and the phase of `8c` ready.
    #[must_use]
    pub fn can_fire(&self) -> bool {
        if self.switch_ticks > 0 {
            return false;
        }
        self.active.is_some_and(|slot| {
            let state = self.state(slot);
            state.weapon.is_some() && state.reload.can_fire()
        })
    }

    /// Removes one round for one shot; false and no change while there is no
    /// weapon, during a switch or in any busy phase of `8c`.
    ///
    /// This is the ammo side of the shot path: a shot happens only when this
    /// returns true, so the inventory itself is the rule that forbids firing
    /// during the transition.
    #[must_use]
    pub fn consume_round(&mut self) -> bool {
        if !self.can_fire() {
            return false;
        }
        self.active
            .is_some_and(|slot| self.state_mut(slot).reload.consume_round())
    }

    /// Starts a reload of the weapon in hand; false while it cannot reload.
    ///
    /// The rule of the reload is the one of `8c`: a ready weapon, a magazine
    /// below its capacity and at least one round in the reserve. A switch in
    /// progress blocks it, exactly like it blocks the trigger.
    #[must_use]
    pub fn start_reload(&mut self) -> bool {
        if !self.can_fire() {
            return false;
        }
        self.active
            .is_some_and(|slot| self.state_mut(slot).reload.start())
    }

    /// Gives `slot` the weapon `weapon` with the full row of `06`.
    ///
    /// Returns false when the category of the weapon does not belong to the
    /// slot ([`Slot::accepts`]), so the host can reject an impossible equip of
    /// the network (`13d-2`) and the buy menu of `10b` cannot put a rifle in
    /// the knife slot. The first weapon of an empty inventory comes to hand at
    /// once; replacing a weapon gives the new one a full magazine and reserve.
    #[must_use]
    pub fn equip(&mut self, slot: Slot, weapon: WeaponId) -> bool {
        if !slot.accepts(weapon) {
            return false;
        }
        self.slots[slot.index()] = SlotState {
            weapon: Some(weapon),
            reload: Reload::new(weapon),
        };
        if self.active.is_none() {
            self.active = Some(slot);
        }
        true
    }

    /// Removes the weapon of `slot`; false when the slot was already empty.
    ///
    /// The slot in hand falls back to the next owned slot with a full switch,
    /// and with no slot left the player holds nothing. It is the removal of
    /// `10b` and of the death rule of `8e`.
    #[must_use]
    pub fn remove(&mut self, slot: Slot) -> bool {
        if !self.owns(slot) {
            return false;
        }
        self.slots[slot.index()] = SlotState::empty();
        if self.active == Some(slot) {
            self.active = None;
            self.switch_ticks = 0;
            if self.owned_count() > 0 {
                let _ = self.cycle(true);
            }
        }
        true
    }

    /// Host check of a switch: true only when `slot` owns a weapon and is not
    /// the slot already in hand.
    ///
    /// The client sends the slot it wants and the host answers with this, so an
    /// empty slot or an unknown index can never change the state (`13d-1`).
    #[inline]
    #[must_use]
    pub fn validate_switch(&self, slot: Slot) -> bool {
        self.owns(slot) && self.active != Some(slot)
    }

    /// Switches to `slot`; false when [`Inventory::validate_switch`] refuses.
    ///
    /// The reload of the weapon that is left behind is cancelled by
    /// [`Reload::cancel`] and its rounds stay where they were, so switching
    /// mid-reload never creates ammo. The transition is
    /// [`SWITCH_DRAW_TICKS`] long and the trigger is blocked during it.
    #[must_use]
    pub fn request_switch(&mut self, slot: Slot) -> bool {
        if !self.validate_switch(slot) {
            return false;
        }
        if let Some(previous) = self.active {
            let _ = self.state_mut(previous).reload.cancel();
        }
        self.active = Some(slot);
        self.switch_ticks = SWITCH_DRAW_TICKS;
        true
    }

    /// Switches to the next (`forward`) or previous owned slot and skips the
    /// empty ones, wrapping around; the mouse wheel of the game uses it.
    ///
    /// False when no slot owns a weapon.
    #[must_use]
    pub fn cycle(&mut self, forward: bool) -> bool {
        if self.owned_count() == 0 {
            return false;
        }
        let start = self.active.map_or(0, Slot::index);
        for step in 1..=SLOT_COUNT {
            let index = if forward {
                (start + step) % SLOT_COUNT
            } else {
                (start + SLOT_COUNT - step) % SLOT_COUNT
            };
            if let Some(slot) = Slot::from_index(index) {
                if self.owns(slot) {
                    return self.request_switch(slot);
                }
            }
        }
        false
    }

    /// Advances the switch timer and the phase of the weapon in hand by one
    /// 64 Hz tick.
    ///
    /// Only the weapon in hand advances: the states of the other slots keep
    /// their ammo and stay frozen, and a reload of the weapon that was left
    /// behind is already cancelled.
    pub fn tick(&mut self) {
        self.switch_ticks = self.switch_ticks.saturating_sub(1);
        if let Some(slot) = self.active {
            self.state_mut(slot).reload.tick();
        }
    }

    /// Writes the weapon in hand and its ammo into the HUD state (`7b`).
    ///
    /// The HUD only reads the [`HudState`]; this is the single place that fills
    /// its weapon fields from the inventory, so the interface never holds a
    /// second copy of the weapon state. An empty hand clears the text and the
    /// two numbers, so the panel draws nothing rather than a stale weapon.
    pub fn write_hud(&self, hud: &mut HudState) {
        let Some(weapon) = self.active_weapon() else {
            // An empty hand draws no weapon and no ammo, never a stale row.
            hud.weapon = FixedStr::new();
            hud.ammo_mag = 0;
            hud.ammo_reserve = 0;
            return;
        };
        hud.weapon = FixedStr::from_text(weapon_data(weapon).name);
        hud.ammo_mag = self.magazine();
        hud.ammo_reserve = self.reserve();
    }

    /// State of `slot`; the index is always below [`SLOT_COUNT`].
    #[inline]
    const fn state(&self, slot: Slot) -> &SlotState {
        // The index is the discriminant of a `Slot`, which the assert above
        // ties to the array length, so the indexing cannot panic.
        &self.slots[slot.index()]
    }

    /// Mutable state of `slot`; the index is always below [`SLOT_COUNT`].
    #[inline]
    const fn state_mut(&mut self, slot: Slot) -> &mut SlotState {
        &mut self.slots[slot.index()]
    }
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_five_slots_follow_the_keys() {
        assert_eq!(Slot::COUNT, 5);
        assert_eq!(Slot::ALL.len(), SLOT_COUNT);
        assert_eq!(
            Slot::ALL.map(Slot::key),
            [1, 2, 3, 4, 5],
            "keys 1 to 5 select the slots"
        );
        assert_eq!(
            Slot::ALL.map(Slot::label),
            ["primary", "secondary", "knife", "grenades", "c4"]
        );
        for slot in Slot::ALL {
            assert_eq!(Slot::from_index(slot.index()), Some(slot));
        }
        assert_eq!(Slot::from_index(SLOT_COUNT), None);
        assert_eq!(Slot::from_index(usize::MAX), None);
    }

    #[test]
    fn a_slot_accepts_only_its_category() {
        assert!(Slot::Primary.accepts(WeaponId::Ak47));
        assert!(Slot::Primary.accepts(WeaponId::Awp));
        assert!(Slot::Primary.accepts(WeaponId::Mp9));
        assert!(Slot::Primary.accepts(WeaponId::Nova));
        assert!(!Slot::Primary.accepts(WeaponId::Glock));
        assert!(!Slot::Primary.accepts(WeaponId::Knife));
        assert!(Slot::Secondary.accepts(WeaponId::Glock));
        assert!(!Slot::Secondary.accepts(WeaponId::Ak47));
        assert!(Slot::Knife.accepts(WeaponId::Knife));
        assert!(!Slot::Knife.accepts(WeaponId::C4));
        assert!(Slot::C4.accepts(WeaponId::C4));
        assert!(!Slot::C4.accepts(WeaponId::Knife));
        // No weapon of `06` is a grenade: the slot stays empty until `9a`.
        for weapon in WeaponId::ALL {
            assert!(
                !Slot::Grenades.accepts(weapon),
                "{weapon:?} is not a grenade"
            );
        }
    }

    #[test]
    fn an_empty_inventory_equips_nothing() {
        let mut inventory = Inventory::new();
        assert_eq!(inventory.active_slot(), None);
        assert_eq!(inventory.active_weapon(), None);
        assert_eq!(inventory.owned_count(), 0);
        assert!(!inventory.can_fire());
        assert!(!inventory.consume_round());
        assert!(!inventory.start_reload());
        assert!(!inventory.cycle(true));
        assert!(!inventory.cycle(false));
        for slot in Slot::ALL {
            assert!(!inventory.request_switch(slot), "{slot:?} is empty");
            assert!(!inventory.validate_switch(slot));
        }
        assert_eq!((inventory.magazine(), inventory.reserve()), (0, 0));
        // An impossible equip is refused and leaves the slot empty.
        assert!(!inventory.equip(Slot::Secondary, WeaponId::Ak47));
        assert!(!inventory.equip(Slot::Grenades, WeaponId::Knife));
        assert_eq!(inventory.active_weapon(), None);
    }

    #[test]
    fn the_first_weapon_comes_to_hand_at_once() {
        let mut inventory = Inventory::new();
        assert!(inventory.equip(Slot::Secondary, WeaponId::Glock));
        assert_eq!(inventory.active_slot(), Some(Slot::Secondary));
        assert_eq!(inventory.switch_ticks(), 0);
        assert!(inventory.can_fire());
        // A weapon with a full magazine of its row of `06`.
        assert_eq!(inventory.magazine(), weapon_data(WeaponId::Glock).magazine);
        assert_eq!(inventory.reserve(), weapon_data(WeaponId::Glock).reserve);
        // Replacing a weapon gives the new one a full row.
        assert!(inventory.equip(Slot::Secondary, WeaponId::UspS));
        assert_eq!(inventory.active_weapon(), Some(WeaponId::UspS));
    }

    #[test]
    fn a_switch_spends_the_switch_and_the_draw() {
        let mut inventory = Inventory::new();
        assert!(inventory.equip(Slot::Primary, WeaponId::Ak47));
        assert!(inventory.equip(Slot::Secondary, WeaponId::Glock));
        assert_eq!(inventory.active_slot(), Some(Slot::Primary));
        assert!(inventory.request_switch(Slot::Secondary));
        assert_eq!(inventory.switch_ticks(), SWITCH_DRAW_TICKS);
        assert!(inventory.is_switching());
        assert!(!inventory.can_fire(), "no shot during the transition");
        for _ in 1..SWITCH_DRAW_TICKS {
            inventory.tick();
            assert!(!inventory.can_fire());
        }
        inventory.tick();
        assert_eq!(inventory.switch_ticks(), 0);
        assert_eq!(inventory.active_slot(), Some(Slot::Secondary));
        assert!(inventory.can_fire(), "the weapon fires once it is drawn");
        // The slot already in hand starts no switch.
        assert!(!inventory.request_switch(Slot::Secondary));
        assert_eq!(inventory.switch_ticks(), 0);
    }

    #[test]
    fn the_ammo_of_every_weapon_is_kept() {
        let mut inventory = Inventory::new();
        let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
        let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);

        for _ in 0..10 {
            assert!(inventory.consume_round());
        }
        assert_eq!(inventory.magazine(), 20);

        assert!(inventory.cycle(true));
        for _ in 0..SWITCH_DRAW_TICKS {
            inventory.tick();
        }
        assert_eq!(inventory.active_weapon(), Some(WeaponId::Glock));
        assert_eq!(inventory.magazine(), 20, "a fresh Glock is untouched");
        for _ in 0..5 {
            assert!(inventory.consume_round());
        }
        assert_eq!(inventory.magazine(), 15);

        assert!(inventory.request_switch(Slot::Primary));
        for _ in 0..SWITCH_DRAW_TICKS {
            inventory.tick();
        }
        assert_eq!(inventory.active_weapon(), Some(WeaponId::Ak47));
        assert_eq!(inventory.magazine(), 20, "the AK kept the rounds it had");
        assert_eq!(inventory.reserve(), 90);
        assert_eq!(inventory.magazine_in(Slot::Secondary), 15);
    }

    #[test]
    fn the_wheel_skips_the_empty_slots_and_wraps() {
        let mut inventory = Inventory::new();
        let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
        let _ = inventory.equip(Slot::Knife, WeaponId::Knife);
        assert_eq!(inventory.active_slot(), Some(Slot::Primary));
        // Forward skips the empty secondary.
        assert!(inventory.cycle(true));
        assert_eq!(inventory.active_slot(), Some(Slot::Knife));
        // Forward again wraps to the primary, past the empty C4.
        for _ in 0..SWITCH_DRAW_TICKS {
            inventory.tick();
        }
        assert!(inventory.cycle(true));
        assert_eq!(inventory.active_slot(), Some(Slot::Primary));
        // Backward from the primary wraps to the knife.
        for _ in 0..SWITCH_DRAW_TICKS {
            inventory.tick();
        }
        assert!(inventory.cycle(false));
        assert_eq!(inventory.active_slot(), Some(Slot::Knife));
    }

    #[test]
    fn a_switch_cancels_a_reload_without_creating_ammo() {
        let mut inventory = Inventory::new();
        let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
        let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
        for _ in 0..26 {
            assert!(inventory.consume_round());
        }
        assert_eq!(inventory.magazine(), 4);
        assert!(inventory.start_reload());
        // A switch away cancels the reload; the rounds stay where they were.
        assert!(inventory.request_switch(Slot::Secondary));
        for _ in 0..SWITCH_DRAW_TICKS {
            inventory.tick();
        }
        assert!(inventory.request_switch(Slot::Primary));
        for _ in 0..SWITCH_DRAW_TICKS {
            inventory.tick();
        }
        assert_eq!(inventory.magazine(), 4);
        assert_eq!(inventory.reserve(), 90);
        assert!(inventory.can_fire());
        // A full reload afterwards moves exactly the missing rounds.
        assert!(inventory.start_reload());
        for _ in 0..crate::weapons::reload::reload_ticks(WeaponId::Ak47) {
            inventory.tick();
        }
        assert_eq!(inventory.magazine(), 30);
        assert_eq!(inventory.reserve(), 64);
    }

    #[test]
    fn removing_the_weapon_in_hand_falls_back_or_empties_the_hand() {
        let mut inventory = Inventory::new();
        let _ = inventory.equip(Slot::Primary, WeaponId::Ak47);
        let _ = inventory.equip(Slot::Secondary, WeaponId::Glock);
        assert!(inventory.remove(Slot::Primary));
        assert_eq!(inventory.active_slot(), Some(Slot::Secondary));
        assert!(inventory.remove(Slot::Secondary));
        assert_eq!(inventory.active_slot(), None);
        assert!(!inventory.can_fire());
        assert!(
            !inventory.remove(Slot::Primary),
            "the slot is already empty"
        );
    }
}
