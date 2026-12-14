// Copyright (c) 2026 OpenStrike Project
// health.rs is part of OpenStrike.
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

//! Health, death and respawn of task `8e`: the HP and the armour of the
//! player, the death flag, the spawn of the map and the HUD fields.
//!
//! The damage numbers are the ones of `8b-2`, so every expected value here is
//! a hand figure of `sistemas/05_ARMAS_GRANADAS.md` §4 and of the rows of
//! `06_REFERENCIA_GAME.md`: a change of the rule turns these tests red.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::game::health::{
    fall_damage, Health, Team, ARMOUR_MAX, FALL_DAMAGE_SPAN, FALL_SAFE_SPEED, HEALTH_MAX,
    SPAWN_ARMOUR, SPAWN_HELMET,
};
use openstrike_core::hud_state::{HudState, HUD_FLASH_TICKS};
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::weapons::damage::{calculate, DamageResult, HitZone};
use openstrike_core::weapons::WeaponId;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Hits the allocation test applies.
#[cfg(not(miri))]
const HIT_CYCLES: usize = 1_000;

/// Hits of the allocation test, cut down for Miri.
#[cfg(miri)]
const HIT_CYCLES: usize = 8;

/// The spawn table of `M-4` that the respawn reads: two CT spawns and one T.
const SPAWN_JSON: &str = r#"{
    "nombre": "spawns",
    "spawns_ct": [{"pos": [0, 0, 0]}, {"pos": [64, 0, 0]}],
    "spawns_t": [{"pos": [-64, 0, 32]}]
}"#;

/// Loads the spawn table. The heap work of the loader happens here, outside
/// the measured region.
fn map() -> Box<Map> {
    Map::from_json_bytes(SPAWN_JSON.as_bytes()).expect("the spawn table must load")
}

/// An AK-47 body hit at point blank against an armour of `armour`.
fn ak_hit(armour: u8, helmet: bool) -> DamageResult {
    calculate(WeaponId::Ak47, HitZone::Body, 0.0, armour, helmet)
}

/// HP drops with the damage and the player dies exactly at 0.
#[test]
fn hp_drops_with_damage_and_zero_kills() {
    let mut health = Health::new();
    assert_eq!(health.hp(), HEALTH_MAX);
    // Dirty Harry style: three AK body hits of 36, 36 and 36.
    let hit = ak_hit(0, false);
    assert_eq!(hit.damage, 36);
    assert!(!health.apply_damage(&hit));
    assert_eq!(health.hp(), 64);
    assert!(!health.apply_damage(&hit));
    assert_eq!(health.hp(), 28);
    assert!(health.is_alive());
    // The third hit kills and reports the death once.
    assert!(health.apply_damage(&hit));
    assert_eq!(health.hp(), 0);
    assert!(health.is_dead());
    assert!(!health.apply_damage(&hit), "the death is reported once");
    assert_eq!(health.hp(), 0, "a corpse cannot lose more HP");
}

/// The armour absorbs through the rule of `8b-2` and is consumed.
#[test]
fn armour_absorbs_and_is_consumed() {
    // The number of `the armour reduces the damage and is spent` of `8b-2`:
    // an AK body hit against 100 armour is 25 HP, 11 absorbed and 6 armour.
    let hit = ak_hit(100, true);
    assert_eq!(hit.damage, 25);
    assert_eq!(hit.armour_used, 6);
    let mut health = Health::with_armour(100, true);
    assert!(!health.apply_damage(&hit));
    assert_eq!(health.hp(), 75);
    assert_eq!(health.armour(), 94);
    assert!(
        health.has_helmet(),
        "the helmet stays while there is armour"
    );
    // Without armour the same body hit takes the full 36.
    let mut bare = Health::new();
    assert!(!bare.apply_damage(&ak_hit(0, false)));
    assert_eq!(bare.hp(), 64);
    // An armour that cannot pay the hit breaks: AWP 115 body, armour 1.
    let awp = calculate(WeaponId::Awp, HitZone::Body, 0.0, 1, false);
    assert_eq!(awp.damage, 113, "more damage than a full bar");
    assert_eq!(awp.armour_used, 1);
    let mut weak = Health::with_armour(1, true);
    assert!(weak.apply_damage(&awp), "113 points kill a full bar");
    assert_eq!(weak.armour(), 0);
    assert!(!weak.has_helmet(), "the helmet leaves with the armour");
    assert_eq!(weak.hp(), 0, "the HP saturates at zero, never wraps");
}

/// A dead player does not move, shoot or buy, and the spectator API sees it.
#[test]
fn a_dead_player_does_not_move_shoot_or_buy() {
    let mut health = Health::with_armour(100, true);
    assert!(health.can_move());
    assert!(health.can_fire());
    assert!(health.can_buy());
    assert!(health.take_damage(u16::from(HEALTH_MAX)));
    assert!(health.is_dead());
    // The API of `15`: one call tells the spectator the player is out.
    assert!(!health.is_alive());
    assert!(!health.can_move(), "a corpse does not walk");
    assert!(!health.can_fire(), "a corpse does not shoot");
    assert!(!health.can_buy(), "a corpse does not buy");
}

/// Respawn puts the player on the spawn of the map and restores the rule
/// values.
#[test]
fn respawn_uses_the_spawn_of_the_team_and_restores_the_rule_values() {
    let map = map();
    let mut health = Health::with_armour(100, true);
    assert!(health.take_damage(u16::from(HEALTH_MAX)));
    assert_eq!(
        health.armour(),
        100,
        "damage does not touch armour by itself"
    );

    assert_eq!(
        health.respawn(&map, Team::Ct, 1),
        Some(Vec3::new(64.0, 0.0, 0.0)),
        "CT spawn 1 of the map"
    );
    assert!(health.is_alive());
    assert_eq!(health.hp(), HEALTH_MAX);
    assert_eq!(health.armour(), SPAWN_ARMOUR, "armour is bought by 10b");
    assert_eq!(health.has_helmet(), SPAWN_HELMET);

    // The T list and the first CT spawn.
    assert_eq!(
        health.respawn(&map, Team::T, 0),
        Some(Vec3::new(-64.0, 0.0, 32.0))
    );
    assert_eq!(
        health.respawn(&map, Team::Ct, 0),
        Some(Vec3::new(0.0, 0.0, 0.0))
    );
    // An index the map does not define leaves the player untouched: a missing
    // spawn must not teleport anybody to the origin.
    assert!(health.is_alive());
    assert_eq!(health.respawn(&map, Team::Ct, 2), None);
    assert_eq!(health.respawn(&map, Team::T, 1), None);
    assert_eq!(health.hp(), HEALTH_MAX);
    // An explicit kit restores the armour as well.
    assert_eq!(
        health.respawn_with(&map, Team::Ct, 1, 100, true),
        Some(Vec3::new(64.0, 0.0, 0.0))
    );
    assert_eq!(health.armour(), ARMOUR_MAX);
    assert!(health.has_helmet());
    // A map without T spawns reports none.
    let empty = Map::from_json_bytes(br#"{"nombre": "vacio"}"#).expect("an empty map loads");
    assert_eq!(empty.spawn_ct_count, 0);
    assert_eq!(Team::Ct.spawn_count(&empty), 0);
    assert_eq!(Team::Ct.spawn(&empty, 0), None);
    assert_eq!(Health::new().respawn(&empty, Team::Ct, 0), None);
}

/// The HUD reflects HP and armour, and a hit flashes the screen.
#[test]
fn the_hud_reflects_hp_and_armour() {
    let mut health = Health::with_armour(100, true);
    let mut hud = HudState::stub();
    health.write_hud(&mut hud);
    assert_eq!((hud.hp, hud.hp_max), (HEALTH_MAX, HEALTH_MAX));
    assert_eq!((hud.armour, hud.armour_max), (ARMOUR_MAX, ARMOUR_MAX));
    assert_eq!(hud.health_fraction(), 1.0);
    assert_eq!(hud.armour_fraction(), 1.0);
    assert!(!hud.flash.is_active());

    // A hit of the table moves both bars and starts the flash of `7b`.
    let hit = ak_hit(100, true);
    assert!(!health.apply_damage_with_hud(&hit, &mut hud));
    assert_eq!(hud.hp, 75);
    assert_eq!(hud.armour, 94);
    assert!(hud.flash.is_active());
    assert_eq!(hud.flash.ticks_left(), HUD_FLASH_TICKS);
    assert!(hud.health_fraction() < 1.0);
    assert_eq!(hud.flash.alpha(), 0.42);

    // The death empties the health bar.
    while health.is_alive() {
        let hit = ak_hit(0, false);
        let _ = health.apply_damage_with_hud(&hit, &mut hud);
    }
    assert_eq!(hud.hp, 0);
    assert_eq!(hud.health_fraction(), 0.0);
    // The HUD keeps the rest of its state: health writes four fields only.
    assert_eq!(hud.money, 800);
    assert_eq!(hud.weapon.as_str(), "AK-47");
}

/// A fall hurts only above the safe speed, grows to the full bar and ignores
/// armour.
#[test]
fn a_fall_hurts_only_above_the_safe_speed() {
    // A jump does not hurt.
    assert_eq!(fall_damage(0.0).damage, 0);
    assert_eq!(fall_damage(FALL_SAFE_SPEED).damage, 0);
    // Half the span is half the bar, the full span is all of it.
    let half_span = FALL_DAMAGE_SPAN / 2.0;
    assert_eq!(fall_damage(FALL_SAFE_SPEED + half_span).damage, 50);
    assert_eq!(fall_damage(FALL_SAFE_SPEED + FALL_DAMAGE_SPAN).damage, 100);
    // The fall is applied as raw damage: the armour does not pay for it.
    let mut health = Health::with_armour(100, true);
    let hit = fall_damage(FALL_SAFE_SPEED + FALL_DAMAGE_SPAN);
    assert!(health.apply_damage(&hit), "a full 100 points is a death");
    assert_eq!(health.hp(), 0, "a fall of 980 u/s kills a full bar");
    assert_eq!(health.armour(), 100, "armour never protects a fall");
    assert!(health.is_dead());
}

/// The whole health path allocates nothing: no heap in the 64 Hz loop.
#[test]
fn the_health_path_allocates_nothing() {
    let map = map();
    let mut hud = HudState::new();
    assert_no_alloc(|| {
        let mut health = Health::with_armour(100, true);
        for step in 0..HIT_CYCLES {
            let hit = ak_hit(health.armour(), health.has_helmet());
            let _ = health.apply_damage_with_hud(&hit, &mut hud);
            if !health.is_alive() {
                let _ = health.respawn_with(&map, Team::Ct, step % 2, 100, true);
            }
            hud.tick(250.0, step % 5 == 0);
        }
    });
}

/// The same hit twice gives the same state, and no value of the state can wrap.
#[test]
fn the_damage_path_is_deterministic_and_saturating() {
    let mut first = Health::with_armour(100, true);
    let mut second = Health::with_armour(100, true);
    for weapon in [WeaponId::Ak47, WeaponId::Awp, WeaponId::Glock] {
        let hit = calculate(weapon, HitZone::Body, 300.0, 100, true);
        assert_eq!(first.apply_damage(&hit), second.apply_damage(&hit));
    }
    assert_eq!(first, second);
    // A huge raw damage saturates at zero instead of wrapping.
    let mut health = Health::new();
    assert!(health.take_damage(u16::MAX));
    assert_eq!(health.hp(), 0);
    // Armour spending more than it has saturates at zero.
    let mut health = Health::with_armour(1, true);
    let hit = DamageResult {
        damage: 0,
        armour_used: u8::MAX,
        ..DamageResult::none(HitZone::Body)
    };
    assert!(!health.apply_damage(&hit));
    assert_eq!(health.armour(), 0);
}
