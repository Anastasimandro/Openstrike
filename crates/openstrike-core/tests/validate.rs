// Copyright (c) 2026 OpenStrike Project
// validate.rs is part of OpenStrike.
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

//! Host validation of discrete actions (`13d-2`,
//! `multiplayer/03_INPUT_Y_EVENTOS.md` §8).
//!
//! One test per row of the checks table of §8, plus the correction, logging,
//! rate-limit, no-ban, host-tick and no-allocation rules of §8, §11 and §12.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::game::bomb::{
    Bomb, BombInput, BombSite, DEFUSE_KIT_TICKS, DEFUSE_TICKS, PLANT_TICKS,
};
use openstrike_core::game::economy::{BuyItem, Equipment};
use openstrike_core::game::grenades::GrenadeKind;
use openstrike_core::game::health::Team;
use openstrike_core::game::rounds::RoundPhase;
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::net::events::{Event, EventPayload};
use openstrike_core::net::validate::{
    buy_item_from_id, buy_item_id, check_buy, check_defuse, check_fire, check_grenade, check_plant,
    check_radio, check_reload, check_switch, defuse_time_ticks, event_type_index,
    fire_interval_ticks, radio_message_valid, Correction, HostView, PlayerView, RejectReason,
    ValidationCounters, ValidationOutcome, Validator, BUY_EQUIPMENT_ID_BASE, BUY_ITEM_COUNT,
    BUY_MAX_QUANTITY, DEFUSE_RANGE, EVENT_RATE_WINDOW_TICKS, FIRE_JITTER_TICKS, FIRE_MODE_MAX,
    GRENADE_PER_ROUND_LIMIT, GRENADE_THROW_TICKS, RADIO_MESSAGE_COUNT, RADIO_RATE_WINDOW_TICKS,
    REASON_LOG_CAPACITY,
};
use openstrike_core::weapons::inventory::{Inventory, Slot, SWITCH_DRAW_TICKS};
use openstrike_core::weapons::reload::reload_ticks;
use openstrike_core::weapons::table::{weapon_data, WeaponId};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 50;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 2;

/// Minimal map with both bomb sites and both team buy zones.
const MAP_JSON: &str = r#"{
    "nombre": "validate",
    "spawns_ct": [{"pos": [0, 0, -200]}],
    "spawns_t": [{"pos": [0, 0, 200]}],
    "bomb_site_a": {"mins": [64, 0, -256], "maxs": [256, 192, -128]},
    "bomb_site_b": {"mins": [-256, 0, 128], "maxs": [-64, 192, 256]},
    "buy_zone_ct": {"mins": [-256, 0, -256], "maxs": [256, 192, -128]},
    "buy_zone_t": {"mins": [-256, 0, 128], "maxs": [256, 192, 256]}
}"#;

const SITE_A: Vec3 = Vec3::new(100.0, 0.0, -200.0);
const SITE_B: Vec3 = Vec3::new(-200.0, 0.0, 200.0);
const CT_BUY: Vec3 = Vec3::new(0.0, 0.0, -192.0);
const T_BUY: Vec3 = Vec3::new(0.0, 0.0, 192.0);
const OUTSIDE: Vec3 = Vec3::new(0.0, 0.0, 0.0);

fn map() -> Box<Map> {
    Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the validation map must load")
}

fn event(seq: u16, client_tick: u32, payload: EventPayload) -> Event {
    Event::new(seq, client_tick, payload)
}

fn weapon_item(weapon: WeaponId) -> u8 {
    buy_item_id(BuyItem::Weapon(weapon)).expect("weapon index fits the wire id")
}

fn rejected(reason: RejectReason, host_tick: u32) -> ValidationOutcome {
    ValidationOutcome::Rejected {
        reason,
        correction: Correction::NextSnapshot { host_tick },
    }
}

fn with_inventory(team: Team, inventory: Inventory) -> PlayerView {
    let mut player = PlayerView::new(team);
    player.inventory = inventory;
    player
}

fn shoot(inventory: &mut Inventory, rounds: u32) {
    for _ in 0..rounds {
        assert!(inventory.consume_round(), "the active weapon must fire");
    }
}

/// Fires whole magazines and reloads until the reserve of `weapon` is zero,
/// leaving a full magazine (the reserve is a multiple of the magazine for the
/// weapons used here).
fn drain_reserve(inventory: &mut Inventory, weapon: WeaponId) {
    let data = weapon_data(weapon);
    let mut reserve_left = data.reserve;
    while reserve_left > 0 {
        shoot(inventory, u32::from(data.magazine));
        assert!(inventory.start_reload(), "the reload must start");
        for _ in 0..reload_ticks(weapon) {
            inventory.tick();
        }
        reserve_left = reserve_left.saturating_sub(data.magazine);
    }
}

/// A bomb planted at bomb site A by a living Terrorist.
fn planted_bomb(map: &Map) -> Bomb {
    let mut bomb = Bomb::new();
    let input = BombInput {
        team: Team::T,
        alive: true,
        pos: SITE_A,
        holding_plant: true,
        holding_defuse: false,
        moving: false,
        has_kit: false,
    };
    for _ in 0..PLANT_TICKS {
        if bomb.tick(map, input).planted {
            break;
        }
    }
    assert!(bomb.is_planted(), "the helper must plant the C4");
    bomb
}

/// Fire row: active weapon, ammo, fire rate, alive state, phase.
#[test]
fn fire_checks_active_weapon_ammo_rate_alive_and_phase() {
    let map = map();
    let active = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let mut gunner = PlayerView::new(Team::T);
    assert!(gunner.inventory.equip(Slot::Secondary, WeaponId::Glock));
    let glock = weapon_item(WeaponId::Glock);
    assert_eq!(check_fire(&gunner, &active, glock, 0, 100, None), Ok(()));
    assert_eq!(
        check_fire(&gunner, &active, glock, FIRE_MODE_MAX, 100, None),
        Ok(())
    );

    // No weapon in hand.
    assert_eq!(
        check_fire(&PlayerView::new(Team::T), &active, glock, 0, 100, None),
        Err(RejectReason::NoActiveWeapon)
    );
    // Invalid and mismatched weapon ids.
    assert_eq!(
        check_fire(&gunner, &active, 255, 0, 100, None),
        Err(RejectReason::InvalidWeapon)
    );
    assert_eq!(
        check_fire(&gunner, &active, weapon_item(WeaponId::Ak47), 0, 100, None),
        Err(RejectReason::WeaponMismatch)
    );
    // Invalid fire mode.
    assert_eq!(
        check_fire(&gunner, &active, glock, FIRE_MODE_MAX + 1, 100, None),
        Err(RejectReason::InvalidFireMode)
    );
    // Dead state.
    let mut dead = gunner;
    dead.alive = false;
    assert_eq!(
        check_fire(&dead, &active, glock, 0, 100, None),
        Err(RejectReason::Dead)
    );
    // Freeze and Post close firing; Buy and Active allow it.
    for phase in [RoundPhase::Freeze, RoundPhase::Post] {
        let host = HostView::new(map.as_ref(), phase, 1, Bomb::new());
        assert_eq!(
            check_fire(&gunner, &host, glock, 0, 100, None),
            Err(RejectReason::PhaseClosed)
        );
    }
    let buy = HostView::new(map.as_ref(), RoundPhase::Buy, 1, Bomb::new());
    assert_eq!(check_fire(&gunner, &buy, glock, 0, 100, None), Ok(()));

    // Empty magazine: the VERIFIED Glock row has 20 rounds.
    let mut empty = PlayerView::new(Team::T);
    assert!(empty.inventory.equip(Slot::Secondary, WeaponId::Glock));
    shoot(
        &mut empty.inventory,
        u32::from(weapon_data(WeaponId::Glock).magazine),
    );
    assert_eq!(empty.inventory.magazine(), 0);
    assert_eq!(
        check_fire(&empty, &active, glock, 0, 100, None),
        Err(RejectReason::NoAmmo)
    );

    // Mid-switch state blocks the shot.
    let mut switching = Inventory::new();
    assert!(switching.equip(Slot::Primary, WeaponId::Ak47));
    assert!(switching.equip(Slot::Secondary, WeaponId::Glock));
    assert!(switching.request_switch(Slot::Secondary));
    let switching = with_inventory(Team::T, switching);
    assert_eq!(
        check_fire(&switching, &active, glock, 0, 100, None),
        Err(RejectReason::NotReady)
    );

    // The knife swings without ammo; the C4 is not a firearm.
    let mut knife = Inventory::new();
    assert!(knife.equip(Slot::Knife, WeaponId::Knife));
    let knife_player = with_inventory(Team::T, knife);
    assert_eq!(
        check_fire(
            &knife_player,
            &active,
            weapon_item(WeaponId::Knife),
            0,
            100,
            None
        ),
        Ok(())
    );
    let mut c4 = Inventory::new();
    assert!(c4.equip(Slot::C4, WeaponId::C4));
    let c4_player = with_inventory(Team::T, c4);
    assert_eq!(
        check_fire(&c4_player, &active, weapon_item(WeaponId::C4), 0, 100, None),
        Err(RejectReason::NoAmmo)
    );

    // Fire interval derived from the weapon table.
    let interval = fire_interval_ticks(WeaponId::Glock);
    assert!(interval > FIRE_JITTER_TICKS);
    // A shot may arrive early by the network slack, no more.
    let earliest = interval - FIRE_JITTER_TICKS;
    assert_eq!(
        check_fire(&gunner, &active, glock, 0, 100 + earliest - 1, Some(100)),
        Err(RejectReason::FireRateLimited)
    );
    assert_eq!(
        check_fire(&gunner, &active, glock, 0, 100 + earliest, Some(100)),
        Ok(())
    );
    // The host tick comparison wraps cleanly.
    let wrap_last = u32::MAX.wrapping_sub(earliest - 2);
    assert_eq!(
        check_fire(&gunner, &active, glock, 0, 0, Some(wrap_last)),
        Err(RejectReason::FireRateLimited)
    );
    let wrap_ok = u32::MAX.wrapping_sub(earliest - 1);
    assert_eq!(
        check_fire(&gunner, &active, glock, 0, 0, Some(wrap_ok)),
        Ok(())
    );
}

/// Reload row: weapon with magazine, reserve, not switching.
#[test]
fn reload_checks_weapon_magazine_reserve_and_switch_state() {
    // Empty hand.
    assert_eq!(
        check_reload(&PlayerView::new(Team::T)),
        Err(RejectReason::NoActiveWeapon)
    );
    // Knife and C4 have no magazine.
    let mut knife = Inventory::new();
    assert!(knife.equip(Slot::Knife, WeaponId::Knife));
    assert_eq!(
        check_reload(&with_inventory(Team::T, knife)),
        Err(RejectReason::NoMagazine)
    );
    let mut c4 = Inventory::new();
    assert!(c4.equip(Slot::C4, WeaponId::C4));
    assert_eq!(
        check_reload(&with_inventory(Team::T, c4)),
        Err(RejectReason::NoMagazine)
    );

    let mut player = PlayerView::new(Team::T);
    assert!(player.inventory.equip(Slot::Primary, WeaponId::Ak47));
    assert_eq!(check_reload(&player), Err(RejectReason::MagazineFull));

    shoot(&mut player.inventory, 5);
    assert_eq!(check_reload(&player), Ok(()));

    // Dead state.
    let mut dead = player;
    dead.alive = false;
    assert_eq!(check_reload(&dead), Err(RejectReason::Dead));

    // A switch in progress blocks the reload.
    let mut switching = player;
    assert!(switching.inventory.equip(Slot::Secondary, WeaponId::Glock));
    assert!(switching.inventory.request_switch(Slot::Secondary));
    assert_eq!(check_reload(&switching), Err(RejectReason::Switching));

    // A reload already in progress is busy, not ready.
    let mut reloading = player;
    assert!(reloading.inventory.start_reload());
    assert_eq!(check_reload(&reloading), Err(RejectReason::NotReady));

    // No reserve, with the magazine below capacity.
    let mut drained_inv = Inventory::new();
    assert!(drained_inv.equip(Slot::Primary, WeaponId::Ak47));
    drain_reserve(&mut drained_inv, WeaponId::Ak47);
    assert_eq!(drained_inv.reserve(), 0);
    assert_eq!(drained_inv.magazine(), weapon_data(WeaponId::Ak47).magazine);
    shoot(&mut drained_inv, 1);
    let drained = with_inventory(Team::T, drained_inv);
    assert_eq!(check_reload(&drained), Err(RejectReason::NoReserve));
}

/// Switch row: owned slot and no incompatible reload.
#[test]
fn switch_checks_owned_slot_and_reload_compatibility() {
    let mut player = PlayerView::new(Team::T);
    assert_eq!(
        check_switch(&player, Slot::Primary.index() as u8),
        Err(RejectReason::SlotNotOwned)
    );
    assert_eq!(check_switch(&player, 5), Err(RejectReason::InvalidSlot));
    assert_eq!(check_switch(&player, 255), Err(RejectReason::InvalidSlot));

    assert!(player.inventory.equip(Slot::Primary, WeaponId::Ak47));
    assert!(player.inventory.equip(Slot::Secondary, WeaponId::Glock));
    assert_eq!(
        check_switch(&player, Slot::Primary.index() as u8),
        Err(RejectReason::AlreadyActive)
    );
    assert_eq!(
        check_switch(&player, Slot::Secondary.index() as u8),
        Ok(Slot::Secondary)
    );

    let mut dead = player;
    dead.alive = false;
    assert_eq!(
        check_switch(&dead, Slot::Secondary.index() as u8),
        Err(RejectReason::Dead)
    );

    // Another switch while one is running is refused.
    let mut switching = player;
    assert!(switching.inventory.request_switch(Slot::Secondary));
    assert_eq!(
        check_switch(&switching, Slot::Primary.index() as u8),
        Err(RejectReason::SwitchInProgress)
    );

    // A reload in progress is compatible: 8c/8d cancel it on the switch
    // without creating ammo, so the switch is accepted.
    let mut reloading = player;
    shoot(&mut reloading.inventory, 5);
    assert!(reloading.inventory.start_reload());
    assert_eq!(
        check_switch(&reloading, Slot::Secondary.index() as u8),
        Ok(Slot::Secondary)
    );
    let before = (
        reloading.inventory.magazine(),
        reloading.inventory.reserve(),
    );
    let mut applied = reloading;
    assert!(applied.inventory.request_switch(Slot::Secondary));
    assert_eq!(applied.inventory.active_slot(), Some(Slot::Secondary));
    assert_eq!(applied.inventory.switch_ticks(), SWITCH_DRAW_TICKS);
    for _ in 0..SWITCH_DRAW_TICKS {
        applied.inventory.tick();
    }
    assert!(applied.inventory.can_fire());
    assert_eq!(
        applied.inventory.magazine(),
        weapon_data(WeaponId::Glock).magazine
    );
    assert!(applied.inventory.request_switch(Slot::Primary));
    for _ in 0..SWITCH_DRAW_TICKS {
        applied.inventory.tick();
    }
    assert_eq!(
        (applied.inventory.magazine(), applied.inventory.reserve()),
        before,
        "the cancelled reload moved no round"
    );
}

/// Grenade row: owned type, per-round limit, not throwing another.
#[test]
fn grenade_checks_owned_type_round_limit_and_throw_lock() {
    let map = map();
    let active = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let mut player = PlayerView::new(Team::T);
    let he = u8::try_from(GrenadeKind::He.index()).expect("HE index fits u8");
    let flash = u8::try_from(GrenadeKind::Flash.index()).expect("flash index fits u8");

    assert_eq!(
        check_grenade(&player, 255, 0, 0, None),
        Err(RejectReason::InvalidGrenadeType)
    );
    assert_eq!(
        check_grenade(
            &player,
            u8::try_from(GrenadeKind::COUNT).expect("count fits u8"),
            0,
            0,
            None
        ),
        Err(RejectReason::InvalidGrenadeType)
    );
    assert_eq!(
        check_grenade(&player, he, 0, 0, None),
        Err(RejectReason::GrenadeNotOwned)
    );

    player.grenades[GrenadeKind::He.index()] = 2;
    assert_eq!(check_grenade(&player, he, 0, 0, None), Ok(GrenadeKind::He));
    let mut dead = player;
    dead.alive = false;
    assert_eq!(
        check_grenade(&dead, he, 0, 0, None),
        Err(RejectReason::Dead)
    );
    assert_eq!(
        check_grenade(&player, he, 0, GRENADE_PER_ROUND_LIMIT, None),
        Err(RejectReason::GrenadeRoundLimit)
    );
    assert_eq!(
        check_grenade(&player, he, GRENADE_THROW_TICKS - 1, 0, Some(0)),
        Err(RejectReason::ThrowInProgress)
    );
    assert_eq!(
        check_grenade(&player, he, GRENADE_THROW_TICKS, 0, Some(0)),
        Ok(GrenadeKind::He)
    );

    let throw = EventPayload::Grenade {
        grenade_type: he,
        yaw: 0,
        pitch: 0,
    };
    let mut validator = Validator::new();
    assert_eq!(
        validator.validate_event(0, 1, &event(0, 0, throw), &active, &player),
        ValidationOutcome::Accepted
    );
    // Another throw while the previous one is in progress is rejected and
    // does not move the lock.
    assert_eq!(
        validator.validate_event(1, 1, &event(1, 0, throw), &active, &player),
        rejected(RejectReason::ThrowInProgress, 1)
    );
    let mut accepted = 1_u32;
    let mut tick = GRENADE_THROW_TICKS;
    while accepted < u32::from(GRENADE_PER_ROUND_LIMIT) {
        assert_eq!(
            validator.validate_event(tick, 1, &event(2, 0, throw), &active, &player),
            ValidationOutcome::Accepted
        );
        accepted += 1;
        tick += GRENADE_THROW_TICKS;
    }
    // The next throw in the same round exceeds the per-round limit.
    assert_eq!(
        validator.validate_event(tick, 1, &event(3, 0, throw), &active, &player),
        rejected(RejectReason::GrenadeRoundLimit, tick)
    );
    // A new round resets the per-round limit; the lock still needs its time.
    let next_round = HostView::new(map.as_ref(), RoundPhase::Active, 2, Bomb::new());
    assert_eq!(
        validator.validate_event(tick + 1, 1, &event(4, 0, throw), &next_round, &player),
        ValidationOutcome::Accepted
    );

    // An invalid grenade type is rejected, and a rejected throw does not
    // consume the lock or the per-round count.
    let mut fresh = Validator::new();
    assert_eq!(
        fresh.validate_event(
            20,
            1,
            &event(
                5,
                0,
                EventPayload::Grenade {
                    grenade_type: flash,
                    yaw: 0,
                    pitch: 0,
                }
            ),
            &active,
            &player
        ),
        rejected(RejectReason::GrenadeNotOwned, 20)
    );
    assert_eq!(
        fresh.validate_event(20, 1, &event(6, 0, throw), &active, &player),
        ValidationOutcome::Accepted
    );
}

/// Plant row: T team, bomb in inventory, zone A/B, active phase.
#[test]
fn plant_checks_team_c4_site_and_active_phase() {
    let map = map();
    let active = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let mut planter = PlayerView::new(Team::T);
    planter.pos = SITE_A;
    planter.has_c4 = true;

    assert_eq!(check_plant(&planter, &active), Ok(BombSite::A));
    planter.pos = SITE_B;
    assert_eq!(check_plant(&planter, &active), Ok(BombSite::B));
    planter.pos = OUTSIDE;
    assert_eq!(
        check_plant(&planter, &active),
        Err(RejectReason::OutsideBombSite)
    );
    planter.pos = SITE_A;

    let mut no_c4 = planter;
    no_c4.has_c4 = false;
    assert_eq!(check_plant(&no_c4, &active), Err(RejectReason::NoC4));

    let mut ct = planter;
    ct.team = Team::Ct;
    assert_eq!(check_plant(&ct, &active), Err(RejectReason::NotTerrorist));

    let mut dead = planter;
    dead.alive = false;
    assert_eq!(check_plant(&dead, &active), Err(RejectReason::Dead));

    for phase in [RoundPhase::Freeze, RoundPhase::Buy, RoundPhase::Post] {
        let host = HostView::new(map.as_ref(), phase, 1, Bomb::new());
        assert_eq!(check_plant(&planter, &host), Err(RejectReason::PhaseClosed));
    }

    let planted = planted_bomb(map.as_ref());
    let host_planted = HostView::new(map.as_ref(), RoundPhase::Active, 1, planted);
    assert_eq!(
        check_plant(&planter, &host_planted),
        Err(RejectReason::BombNotCarried)
    );

    let mut validator = Validator::new();
    let before = planter;
    assert_eq!(
        validator.validate_event(100, 2, &event(0, 0, EventPayload::Plant), &active, &planter),
        ValidationOutcome::Accepted
    );
    assert_eq!(planter, before);
}

/// Defuse row: CT team, near the bomb, kit for the short time.
#[test]
fn defuse_checks_team_range_and_kit_time() {
    let map = map();
    let bomb = planted_bomb(map.as_ref());
    let planted = HostView::new(map.as_ref(), RoundPhase::Active, 1, bomb);

    let mut ct = PlayerView::new(Team::Ct);
    ct.pos = SITE_A;
    assert_eq!(check_defuse(&ct, &planted, 1), Ok(DEFUSE_TICKS));
    assert_eq!(defuse_time_ticks(false), DEFUSE_TICKS);

    let mut kit = ct;
    kit.has_kit = true;
    assert_eq!(check_defuse(&kit, &planted, 1), Ok(DEFUSE_KIT_TICKS));
    assert_eq!(defuse_time_ticks(true), DEFUSE_KIT_TICKS);

    // 0 is release, 1 is start; any other flag is invalid.
    assert_eq!(check_defuse(&ct, &planted, 0), Ok(DEFUSE_TICKS));
    assert_eq!(
        check_defuse(&ct, &planted, 2),
        Err(RejectReason::InvalidDefuseFlag)
    );

    let mut terrorist = PlayerView::new(Team::T);
    terrorist.pos = SITE_A;
    assert_eq!(
        check_defuse(&terrorist, &planted, 1),
        Err(RejectReason::NotCounterTerrorist)
    );

    let mut dead = ct;
    dead.alive = false;
    assert_eq!(check_defuse(&dead, &planted, 1), Err(RejectReason::Dead));

    let carried = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    assert_eq!(
        check_defuse(&ct, &carried, 1),
        Err(RejectReason::BombNotPlanted)
    );

    // Exactly at the range is accepted; one unit farther is rejected.
    let mut edge = ct;
    edge.pos = Vec3::new(SITE_A.x + DEFUSE_RANGE, SITE_A.y, SITE_A.z);
    assert_eq!(check_defuse(&edge, &planted, 1), Ok(DEFUSE_TICKS));
    let mut far = ct;
    far.pos = Vec3::new(SITE_A.x + DEFUSE_RANGE + 1.0, SITE_A.y, SITE_A.z);
    assert_eq!(
        check_defuse(&far, &planted, 1),
        Err(RejectReason::TooFarFromBomb)
    );
    let mut nan = ct;
    nan.pos = Vec3::new(f32::NAN, 0.0, 0.0);
    assert_eq!(
        check_defuse(&nan, &planted, 1),
        Err(RejectReason::TooFarFromBomb)
    );

    let mut validator = Validator::new();
    let defuse = event(0, 0, EventPayload::Defuse { start: 1 });
    assert_eq!(
        validator.validate_event(500, 3, &defuse, &planted, &kit),
        ValidationOutcome::Accepted
    );
    assert_eq!(
        validator.validate_event(
            501,
            3,
            &event(1, 0, EventPayload::Defuse { start: 1 }),
            &planted,
            &terrorist
        ),
        rejected(RejectReason::NotCounterTerrorist, 501)
    );
}

/// Buy row: buy phase, buy zone, money, free slot.
#[test]
fn buy_checks_phase_zone_money_and_free_slot() {
    let map = map();
    let buy = HostView::new(map.as_ref(), RoundPhase::Buy, 1, Bomb::new());
    let mut ct = PlayerView::new(Team::Ct);
    ct.pos = CT_BUY;
    let usp = weapon_item(WeaponId::UspS);
    let ak = weapon_item(WeaponId::Ak47);

    assert_eq!(
        check_buy(&ct, &buy, usp, 1),
        Ok(BuyItem::Weapon(WeaponId::UspS))
    );
    let mut terrorist = PlayerView::new(Team::T);
    terrorist.pos = T_BUY;
    assert!(terrorist.economy.add(10_000) >= 2700);
    assert_eq!(
        check_buy(&terrorist, &buy, ak, 1),
        Ok(BuyItem::Weapon(WeaponId::Ak47))
    );

    // Outside the team buy zone.
    let mut outside = ct;
    outside.pos = OUTSIDE;
    assert_eq!(
        check_buy(&outside, &buy, usp, 1),
        Err(RejectReason::OutsideBuyZone)
    );
    let mut wrong_zone = ct;
    wrong_zone.pos = T_BUY;
    assert_eq!(
        check_buy(&wrong_zone, &buy, usp, 1),
        Err(RejectReason::OutsideBuyZone)
    );

    // Outside the buy phase or after the match is over.
    for phase in [RoundPhase::Freeze, RoundPhase::Active, RoundPhase::Post] {
        let host = HostView::new(map.as_ref(), phase, 1, Bomb::new());
        assert_eq!(
            check_buy(&ct, &host, usp, 1),
            Err(RejectReason::OutsideBuyPhase)
        );
    }
    let mut over = buy;
    over.match_over = true;
    assert_eq!(
        check_buy(&ct, &over, usp, 1),
        Err(RejectReason::OutsideBuyPhase)
    );

    // No money.
    let mut broke = ct;
    let balance = broke.economy.money();
    assert!(broke.economy.spend(balance));
    assert_eq!(broke.economy.money(), 0);
    assert_eq!(
        check_buy(&broke, &buy, usp, 1),
        Err(RejectReason::InsufficientFunds)
    );

    // Slot occupied, but the other slot and equipment stay free.
    let mut armed = ct;
    assert!(armed.inventory.equip(Slot::Secondary, WeaponId::Glock));
    assert!(!armed.inventory.owns(Slot::Primary));
    assert_eq!(
        check_buy(&armed, &buy, usp, 1),
        Err(RejectReason::SlotOccupied)
    );
    // The primary slot is free; the balance is raised to afford the rifle.
    assert!(armed.economy.add(10_000) >= 2700);
    assert_eq!(
        check_buy(&armed, &buy, ak, 1),
        Ok(BuyItem::Weapon(WeaponId::Ak47))
    );
    let armour = buy_item_id(BuyItem::Equipment(Equipment::Armour)).expect("armour id");
    assert_eq!(armour, BUY_EQUIPMENT_ID_BASE);
    assert_eq!(
        check_buy(&armed, &buy, armour, 1),
        Ok(BuyItem::Equipment(Equipment::Armour))
    );
    assert_eq!(
        check_buy(&ct, &buy, armour, 1),
        Ok(BuyItem::Equipment(Equipment::Armour))
    );

    // Equipment quantity 1..=4 with the total price fitting; weapons only 1.
    assert_eq!(BUY_MAX_QUANTITY, 4);
    assert_eq!(
        check_buy(&armed, &buy, armour, 0),
        Err(RejectReason::InvalidQuantity)
    );
    assert_eq!(
        check_buy(&armed, &buy, armour, BUY_MAX_QUANTITY + 1),
        Err(RejectReason::InvalidQuantity)
    );
    // Four vests cost 2600, beyond the starting 800 of `ct`.
    assert_eq!(
        check_buy(&ct, &buy, armour, BUY_MAX_QUANTITY),
        Err(RejectReason::InsufficientFunds)
    );
    assert_eq!(
        check_buy(&ct, &buy, usp, 2),
        Err(RejectReason::InvalidQuantity)
    );

    // Knife and C4 are not for sale; unknown ids are invalid.
    assert_eq!(
        check_buy(&ct, &buy, weapon_item(WeaponId::Knife), 1),
        Err(RejectReason::NoSlot)
    );
    assert_eq!(
        check_buy(&ct, &buy, weapon_item(WeaponId::C4), 1),
        Err(RejectReason::NoSlot)
    );
    assert_eq!(
        check_buy(&ct, &buy, BUY_ITEM_COUNT, 1),
        Err(RejectReason::InvalidItem)
    );
    assert_eq!(check_buy(&ct, &buy, 255, 1), Err(RejectReason::InvalidItem));

    // The validator accepts a valid purchase and leaves the balance untouched
    // for the host to apply.
    let mut validator = Validator::new();
    let before = ct;
    assert_eq!(
        validator.validate_event(
            10,
            4,
            &event(
                0,
                0,
                EventPayload::Buy {
                    item: usp,
                    quantity: 1,
                }
            ),
            &buy,
            &ct
        ),
        ValidationOutcome::Accepted
    );
    assert_eq!(ct, before);
}

/// Radio row: rate limit and valid message.
#[test]
fn radio_checks_valid_message_and_rate_limit() {
    for message in 0..RADIO_MESSAGE_COUNT {
        assert!(radio_message_valid(message));
        assert_eq!(check_radio(message), Ok(()));
    }
    assert!(!radio_message_valid(RADIO_MESSAGE_COUNT));
    assert_eq!(
        check_radio(RADIO_MESSAGE_COUNT),
        Err(RejectReason::InvalidRadioMessage)
    );
    assert_eq!(check_radio(255), Err(RejectReason::InvalidRadioMessage));
    assert_eq!(RADIO_RATE_WINDOW_TICKS, 2 * EVENT_RATE_WINDOW_TICKS);

    let map = map();
    let host = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let player = PlayerView::new(Team::T);
    let mut validator = Validator::new();
    let first = event(0, 0, EventPayload::Radio { message: 0 });
    let second = event(1, 0, EventPayload::Radio { message: 1 });
    assert_eq!(
        validator.validate_event(64, 1, &first, &host, &player),
        ValidationOutcome::Accepted
    );
    assert_eq!(
        validator.validate_event(65, 1, &second, &host, &player),
        rejected(RejectReason::RateLimited, 65)
    );
    let almost = 64 + RADIO_RATE_WINDOW_TICKS - 1;
    assert_eq!(
        validator.validate_event(almost, 1, &second, &host, &player),
        rejected(RejectReason::RateLimited, almost)
    );
    let again = 64 + RADIO_RATE_WINDOW_TICKS;
    assert_eq!(
        validator.validate_event(again, 1, &second, &host, &player),
        ValidationOutcome::Accepted
    );
    let counters = validator.counters(1).expect("slot 1");
    assert_eq!(counters.accepted, 2);
    assert_eq!(counters.rejected, 2);
    assert_eq!(counters.rate_limited, 2);
    assert_eq!(validator.reason_log().len(), 2);

    // The limit is per player and per event type.
    assert_eq!(
        validator.validate_event(again, 2, &first, &host, &player),
        ValidationOutcome::Accepted
    );
    let mut shooter = PlayerView::new(Team::T);
    assert!(shooter.inventory.equip(Slot::Secondary, WeaponId::Glock));
    assert_eq!(
        validator.validate_event(
            again + 1,
            1,
            &event(
                2,
                0,
                EventPayload::Fire {
                    weapon: weapon_item(WeaponId::Glock),
                    mode: 0,
                }
            ),
            &host,
            &shooter
        ),
        ValidationOutcome::Accepted
    );
}

/// A rejected action is not applied, gets a reliable correction and a logged
/// reason, and never causes an automatic ban.
#[test]
fn rejected_events_are_corrected_logged_and_never_partially_applied() {
    let map = map();
    let active = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let mut player = PlayerView::new(Team::T);
    assert!(player.inventory.equip(Slot::Primary, WeaponId::Ak47));
    drain_reserve(&mut player.inventory, WeaponId::Ak47);
    shoot(&mut player.inventory, 1);
    let before = player;

    let mut validator = Validator::new();
    let reload = event(0, 0, EventPayload::Reload);
    let outcome = validator.validate_event(200, 1, &reload, &active, &player);
    assert_eq!(outcome, rejected(RejectReason::NoReserve, 200));
    assert_eq!(
        outcome.correction(),
        Some(Correction::NextSnapshot { host_tick: 200 })
    );
    assert_eq!(outcome.reason(), Some(RejectReason::NoReserve));
    assert!(!outcome.is_accepted());
    assert_eq!(player, before, "a rejected reload changed the player state");

    let counters = validator.counters(1).expect("slot 1");
    assert_eq!(counters.accepted, 0);
    assert_eq!(counters.rejected, 1);
    assert_eq!(counters.rate_limited, 0);
    let log = validator.reason_log().entries();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].slot, 1);
    assert_eq!(log[0].event, 2);
    assert_eq!(log[0].reason, RejectReason::NoReserve);
    assert_eq!(log[0].host_tick, 200);

    // No automatic ban: a valid action right after is accepted.
    let fire = event(
        1,
        0,
        EventPayload::Fire {
            weapon: weapon_item(WeaponId::Ak47),
            mode: 0,
        },
    );
    assert_eq!(
        validator.validate_event(201, 1, &fire, &active, &player),
        ValidationOutcome::Accepted
    );
    assert_eq!(validator.counters(1).expect("slot 1").accepted, 1);

    // A rejected purchase leaves the balance and the inventory untouched.
    let buy = HostView::new(map.as_ref(), RoundPhase::Buy, 1, Bomb::new());
    let mut broke = PlayerView::new(Team::Ct);
    broke.pos = CT_BUY;
    let balance = broke.economy.money();
    assert!(broke.economy.spend(balance));
    let broke_before = broke;
    let buy_event = event(
        2,
        0,
        EventPayload::Buy {
            item: weapon_item(WeaponId::UspS),
            quantity: 1,
        },
    );
    assert_eq!(
        validator.validate_event(202, 2, &buy_event, &buy, &broke),
        rejected(RejectReason::InsufficientFunds, 202)
    );
    assert_eq!(broke, broke_before);

    // A rejected plant leaves the player and the bomb untouched.
    let mut planter = PlayerView::new(Team::T);
    planter.pos = OUTSIDE;
    planter.has_c4 = true;
    let planter_before = planter;
    let bomb_before = Bomb::new();
    let host = HostView::new(map.as_ref(), RoundPhase::Active, 1, bomb_before);
    let plant_event = event(3, 0, EventPayload::Plant);
    assert_eq!(
        validator.validate_event(203, 3, &plant_event, &host, &planter),
        rejected(RejectReason::OutsideBombSite, 203)
    );
    assert_eq!(planter, planter_before);
    assert_eq!(host.bomb.state(), bomb_before.state());
}

/// Risk §12: rejecting a shot does not block the following events.
#[test]
fn rejecting_a_shot_does_not_block_following_events() {
    let map = map();
    let active = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let freeze = HostView::new(map.as_ref(), RoundPhase::Freeze, 1, Bomb::new());
    let mut shooter = PlayerView::new(Team::T);
    assert!(shooter.inventory.equip(Slot::Secondary, WeaponId::Glock));
    let glock = weapon_item(WeaponId::Glock);
    let shot = event(
        0,
        0,
        EventPayload::Fire {
            weapon: glock,
            mode: 0,
        },
    );
    let mut validator = Validator::new();

    // A shot rejected in freeze does not arm the interval or spend ammo.
    assert_eq!(
        validator.validate_event(100, 1, &shot, &freeze, &shooter),
        rejected(RejectReason::PhaseClosed, 100)
    );
    let before = shooter;
    assert_eq!(
        validator.validate_event(100, 1, &shot, &active, &shooter),
        ValidationOutcome::Accepted
    );
    assert_eq!(shooter, before);

    // A too-fast shot is rejected and does not move the last accepted tick.
    assert_eq!(
        validator.validate_event(101, 1, &shot, &active, &shooter),
        rejected(RejectReason::FireRateLimited, 101)
    );
    let interval = fire_interval_ticks(WeaponId::Glock);
    assert_eq!(
        validator.validate_event(100 + interval, 1, &shot, &active, &shooter),
        ValidationOutcome::Accepted
    );
    // A different event type right after the rejected shot is accepted.
    assert_eq!(
        validator.validate_event(
            101,
            1,
            &event(
                1,
                0,
                EventPayload::Switch {
                    slot: Slot::Secondary.index() as u8,
                }
            ),
            &active,
            &with_inventory(Team::T, {
                let mut inv = Inventory::new();
                assert!(inv.equip(Slot::Primary, WeaponId::Ak47));
                assert!(inv.equip(Slot::Secondary, WeaponId::Glock));
                inv
            })
        ),
        ValidationOutcome::Accepted
    );

    // A shot rejected for an empty magazine does not block a reload.
    let mut empty = PlayerView::new(Team::T);
    assert!(empty.inventory.equip(Slot::Secondary, WeaponId::Glock));
    shoot(
        &mut empty.inventory,
        u32::from(weapon_data(WeaponId::Glock).magazine),
    );
    let mut empty_validator = Validator::new();
    assert_eq!(
        empty_validator.validate_event(10, 1, &shot, &active, &empty),
        rejected(RejectReason::NoAmmo, 10)
    );
    assert_eq!(
        empty_validator.validate_event(10, 1, &event(1, 0, EventPayload::Reload), &active, &empty),
        ValidationOutcome::Accepted
    );

    // A rejected grenade does not block a valid grenade or a switch.
    let mut nade = PlayerView::new(Team::T);
    nade.grenades[GrenadeKind::He.index()] = 1;
    assert!(nade.inventory.equip(Slot::Primary, WeaponId::Ak47));
    assert!(nade.inventory.equip(Slot::Knife, WeaponId::Knife));
    let mut nade_validator = Validator::new();
    assert_eq!(
        nade_validator.validate_event(
            20,
            1,
            &event(
                2,
                0,
                EventPayload::Grenade {
                    grenade_type: u8::try_from(GrenadeKind::Flash.index()).expect("flash"),
                    yaw: 0,
                    pitch: 0,
                }
            ),
            &active,
            &nade
        ),
        rejected(RejectReason::GrenadeNotOwned, 20)
    );
    assert_eq!(
        nade_validator.validate_event(
            20,
            1,
            &event(
                3,
                0,
                EventPayload::Grenade {
                    grenade_type: u8::try_from(GrenadeKind::He.index()).expect("HE"),
                    yaw: 0,
                    pitch: 0,
                }
            ),
            &active,
            &nade
        ),
        ValidationOutcome::Accepted
    );
    assert_eq!(
        nade_validator.validate_event(
            20,
            1,
            &event(
                4,
                0,
                EventPayload::Switch {
                    slot: Slot::Knife.index() as u8,
                }
            ),
            &active,
            &nade
        ),
        ValidationOutcome::Accepted
    );
}

/// Risk §12: the correction cannot reveal hidden information.
#[test]
fn correction_carries_only_the_host_tick_and_no_hidden_information() {
    let map = map();
    let planted = planted_bomb(map.as_ref());
    let host_planted = HostView::new(map.as_ref(), RoundPhase::Active, 1, planted);
    let host_carried = HostView::new(map.as_ref(), RoundPhase::Active, 2, Bomb::new());

    let mut far_ct = PlayerView::new(Team::Ct);
    far_ct.pos = Vec3::new(10_000.0, 0.0, 10_000.0);
    let mut t_without_c4 = PlayerView::new(Team::T);
    t_without_c4.pos = SITE_A;

    let mut validator = Validator::new();
    let defuse = event(0, 0, EventPayload::Defuse { start: 1 });
    let a = validator.validate_event(777, 1, &defuse, &host_planted, &far_ct);
    let b = validator.validate_event(777, 2, &defuse, &host_carried, &far_ct);
    let c = validator.validate_event(
        777,
        3,
        &event(1, 0, EventPayload::Plant),
        &host_carried,
        &t_without_c4,
    );
    let (ca, cb, cc) = match (a, b, c) {
        (
            ValidationOutcome::Rejected { correction: ca, .. },
            ValidationOutcome::Rejected { correction: cb, .. },
            ValidationOutcome::Rejected { correction: cc, .. },
        ) => (ca, cb, cc),
        _ => panic!("the three refused actions must carry a correction"),
    };
    assert_eq!(ca, Correction::NextSnapshot { host_tick: 777 });
    assert_eq!(ca, cb);
    assert_eq!(ca, cc);
    let Correction::NextSnapshot { host_tick } = ca;
    assert_eq!(host_tick, 777);

    // The rejection reason stays in the host-side log, not in the correction.
    assert_eq!(
        validator.reason_log().entries()[0].reason,
        RejectReason::TooFarFromBomb
    );
    assert_eq!(
        validator.reason_log().entries()[1].reason,
        RejectReason::BombNotPlanted
    );
    assert_eq!(
        validator.reason_log().entries()[2].reason,
        RejectReason::NoC4
    );
    let debug = std::format!("{ca:?}");
    assert_eq!(debug, "NextSnapshot { host_tick: 777 }");
    assert!(!debug.contains("10000"));
}

/// Risk §12: validation uses the host tick's state, not the client's.
#[test]
fn validation_reads_the_host_tick_state_and_ignores_the_client_tick() {
    let map = map();
    let active = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let freeze = HostView::new(map.as_ref(), RoundPhase::Freeze, 1, Bomb::new());
    let mut shooter = PlayerView::new(Team::T);
    assert!(shooter.inventory.equip(Slot::Secondary, WeaponId::Glock));
    let glock = weapon_item(WeaponId::Glock);
    let future = event(
        0,
        4_000_000_000,
        EventPayload::Fire {
            weapon: glock,
            mode: 0,
        },
    );
    let old = event(
        1,
        0,
        EventPayload::Fire {
            weapon: glock,
            mode: 0,
        },
    );
    let mut validator = Validator::new();

    assert_eq!(
        validator.validate_event(100, 1, &future, &active, &shooter),
        ValidationOutcome::Accepted
    );
    assert_eq!(
        validator.validate_event(101, 1, &old, &active, &shooter),
        rejected(RejectReason::FireRateLimited, 101)
    );

    // The same event fails once the host's magazine is empty.
    let interval = fire_interval_ticks(WeaponId::Glock);
    let mut empty = shooter;
    shoot(
        &mut empty.inventory,
        u32::from(weapon_data(WeaponId::Glock).magazine),
    );
    assert_eq!(
        validator.validate_event(100 + interval, 1, &old, &active, &empty),
        rejected(RejectReason::NoAmmo, 100 + interval)
    );

    // The host phase decides, whatever client tick the packet carries.
    let mut fresh = Validator::new();
    assert_eq!(
        fresh.validate_event(500, 1, &future, &freeze, &shooter),
        rejected(RejectReason::PhaseClosed, 500)
    );
}

/// The reason log is bounded and keeps the newest entries (no allocation).
#[test]
fn reason_log_is_bounded_and_keeps_one_reason_per_player_and_event() {
    let map = map();
    let host = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let player = PlayerView::new(Team::T);
    let mut validator = Validator::new();
    let invalid = event(
        0,
        0,
        EventPayload::Radio {
            message: RADIO_MESSAGE_COUNT,
        },
    );
    let total = REASON_LOG_CAPACITY + 16;
    for step in 0..total {
        let tick = u32::try_from(step).expect("step fits u32") * RADIO_RATE_WINDOW_TICKS;
        assert_eq!(
            validator.validate_event(tick, 9, &invalid, &host, &player),
            rejected(RejectReason::InvalidRadioMessage, tick)
        );
    }
    let log = validator.reason_log();
    assert_eq!(log.len(), REASON_LOG_CAPACITY);
    assert_eq!(log.dropped(), 16);
    assert_eq!(log.entries().len(), REASON_LOG_CAPACITY);
    let first = log.entries()[0];
    let last = log.entries()[REASON_LOG_CAPACITY - 1];
    assert_eq!(first.slot, 9);
    assert_eq!(first.event, 8);
    assert_eq!(first.reason, RejectReason::InvalidRadioMessage);
    assert_eq!(first.host_tick, 16 * RADIO_RATE_WINDOW_TICKS);
    assert_eq!(
        last.host_tick,
        u32::try_from(total - 1).expect("fits") * RADIO_RATE_WINDOW_TICKS
    );
    let counters = validator.counters(9).expect("slot 9");
    assert_eq!(counters.rejected, u32::try_from(total).expect("fits"));
    assert_eq!(counters.rate_limited, 0);

    // No automatic ban: after all those rejections a valid event is accepted.
    let valid = event(1, 0, EventPayload::Radio { message: 0 });
    let tick = 100_000;
    assert_eq!(
        validator.validate_event(tick, 9, &valid, &host, &player),
        ValidationOutcome::Accepted
    );
    assert_eq!(
        validator.validate_event(tick + RADIO_RATE_WINDOW_TICKS, 9, &valid, &host, &player),
        ValidationOutcome::Accepted
    );
}

/// Unknown player slots and event ids are refused without touching any player.
#[test]
fn unknown_slots_and_event_types_are_rejected_and_logged() {
    assert_eq!(event_type_index(0), None);
    assert_eq!(event_type_index(1), Some(0));
    assert_eq!(event_type_index(8), Some(7));
    assert_eq!(event_type_index(9), None);
    assert_eq!(event_type_index(255), None);

    let map = map();
    let host = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let player = PlayerView::new(Team::T);
    let mut validator = Validator::new();
    let radio = event(0, 0, EventPayload::Radio { message: 0 });
    for slot in [10_u8, 255_u8] {
        assert_eq!(
            validator.validate_event(50, slot, &radio, &host, &player),
            rejected(RejectReason::UnknownPlayer, 50)
        );
        assert_eq!(validator.counters(slot), None);
    }
    let log = validator.reason_log().entries();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].slot, 10);
    assert_eq!(log[0].event, 8);
    assert_eq!(log[0].reason, RejectReason::UnknownPlayer);
    assert_eq!(log[1].slot, 255);
    // Slot 9 is the last valid player slot.
    assert_eq!(
        validator.validate_event(50, 9, &radio, &host, &player),
        ValidationOutcome::Accepted
    );
}

/// Removing a player forgets their rate history, timers and counters.
#[test]
fn remove_player_clears_rate_history_timers_and_counters() {
    let map = map();
    let host = HostView::new(map.as_ref(), RoundPhase::Active, 1, Bomb::new());
    let player = PlayerView::new(Team::T);
    let mut validator = Validator::new();
    let radio = event(0, 0, EventPayload::Radio { message: 0 });
    assert_eq!(
        validator.validate_event(10, 4, &radio, &host, &player),
        ValidationOutcome::Accepted
    );
    assert_eq!(
        validator.validate_event(11, 4, &radio, &host, &player),
        rejected(RejectReason::RateLimited, 11)
    );
    assert_eq!(
        validator.validate_event(12, 4, &radio, &host, &player),
        rejected(RejectReason::RateLimited, 12)
    );
    assert_eq!(validator.reason_log().len(), 2);

    validator.remove_player(4);
    assert_eq!(validator.counters(4), Some(ValidationCounters::default()));
    assert_eq!(validator.counters(10), None);
    // The same tick is accepted again because the player's history is gone.
    assert_eq!(
        validator.validate_event(12, 4, &radio, &host, &player),
        ValidationOutcome::Accepted
    );
}

/// Wire ids and fire intervals follow the single weapon/equipment tables.
#[test]
fn wire_ids_and_fire_intervals_follow_the_single_tables() {
    assert_eq!(RADIO_MESSAGE_COUNT, 8);
    assert_eq!(FIRE_MODE_MAX, 1);
    assert_eq!(BUY_ITEM_COUNT, 42);
    assert_eq!(BUY_EQUIPMENT_ID_BASE, 33);
    // 64 Hz * 60 = 3840; ceil(3840 / rpm).
    assert_eq!(fire_interval_ticks(WeaponId::Glock), 10);
    assert_eq!(fire_interval_ticks(WeaponId::Ak47), 7);
    assert_eq!(fire_interval_ticks(WeaponId::Knife), 64);
    assert_eq!(fire_interval_ticks(WeaponId::C4), u32::MAX);

    for weapon in WeaponId::ALL {
        let id = weapon_item(weapon);
        assert!(id < BUY_EQUIPMENT_ID_BASE);
        assert_eq!(buy_item_from_id(id), Some(BuyItem::Weapon(weapon)));
    }
    for equipment in Equipment::ALL {
        let id = buy_item_id(BuyItem::Equipment(equipment)).expect("equipment id");
        assert!((BUY_EQUIPMENT_ID_BASE..BUY_ITEM_COUNT).contains(&id));
        assert_eq!(buy_item_from_id(id), Some(BuyItem::Equipment(equipment)));
    }
    assert_eq!(buy_item_from_id(BUY_ITEM_COUNT), None);
}

/// Validation, the reason log and the rate limiter allocate nothing.
#[test]
fn validation_allocates_nothing() {
    let map = map();
    let planted = planted_bomb(map.as_ref());
    let mut host = HostView::new(map.as_ref(), RoundPhase::Active, 1, planted);
    let mut player = PlayerView::new(Team::T);
    player.pos = Vec3::new(100.0, 0.0, -200.0);
    player.has_c4 = true;
    assert!(player.inventory.equip(Slot::Primary, WeaponId::Ak47));
    assert!(player.inventory.equip(Slot::Secondary, WeaponId::Glock));
    player.grenades[GrenadeKind::He.index()] = 4;
    let events = [
        event(
            0,
            0,
            EventPayload::Fire {
                weapon: weapon_item(WeaponId::Ak47),
                mode: 0,
            },
        ),
        event(1, 0, EventPayload::Reload),
        event(
            2,
            0,
            EventPayload::Switch {
                slot: Slot::Secondary.index() as u8,
            },
        ),
        event(
            3,
            0,
            EventPayload::Grenade {
                grenade_type: u8::try_from(GrenadeKind::He.index()).expect("HE"),
                yaw: 0,
                pitch: 0,
            },
        ),
        event(4, 0, EventPayload::Plant),
        event(5, 0, EventPayload::Defuse { start: 1 }),
        event(
            6,
            0,
            EventPayload::Buy {
                item: weapon_item(WeaponId::UspS),
                quantity: 1,
            },
        ),
        event(7, 0, EventPayload::Radio { message: 0 }),
        event(8, 0, EventPayload::Radio { message: 255 }),
        event(
            9,
            0,
            EventPayload::Fire {
                weapon: 255,
                mode: 2,
            },
        ),
    ];
    let mut validator = Validator::new();
    assert_no_alloc(|| {
        for step in 0..ALLOC_CYCLES {
            let tick = step * 256;
            host.phase = if step % 2 == 0 {
                RoundPhase::Active
            } else {
                RoundPhase::Buy
            };
            for (index, item) in events.iter().enumerate() {
                let slot = u8::try_from(index % 10).unwrap_or(0);
                let _ = validator.validate_event(tick, slot, item, &host, &player);
            }
            host.round = host.round.wrapping_add(1);
            validator.remove_player(0);
        }
    });
    assert!(!validator.reason_log().is_empty());
}
