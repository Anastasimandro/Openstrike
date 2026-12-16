// Copyright (c) 2026 OpenStrike Project
// bomb.rs is part of OpenStrike.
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

//! C4 bomb of task `10c`: plant, timer, defuse, explosion, round victory and
//! the HUD fields. Ticks are injected: no real clock is used.

#![allow(clippy::float_cmp)]

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::game::bomb::{
    bomb_site_at, validate_plant, Bomb, BombError, BombEvents, BombInput, BombSite, BombState,
    BOMB_DAMAGE, BOMB_RADIUS, BOMB_TIMER_TICKS, DEFUSE_KEEPS_PROGRESS, DEFUSE_KIT_TICKS,
    DEFUSE_TICKS, PLANT_TICKS,
};
use openstrike_core::game::health::{Health, Team};
use openstrike_core::game::rounds::{RoundInput, RoundPhase, RoundResult, Rounds};
use openstrike_core::hud_state::HudState;
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Minimal map with both bomb sites.
const MAP_JSON: &str = r#"{
    "nombre": "bomb",
    "spawns_ct": [{"pos": [0, 0, -200]}],
    "spawns_t": [{"pos": [0, 0, 200]}],
    "bomb_site_a": {"mins": [64, 0, -256], "maxs": [256, 192, -128]},
    "bomb_site_b": {"mins": [-256, 0, 128], "maxs": [-64, 192, 256]}
}"#;

const SITE_A: Vec3 = Vec3::new(100.0, 0.0, -200.0);
const SITE_B: Vec3 = Vec3::new(-200.0, 0.0, 200.0);
const OUTSIDE: Vec3 = Vec3::new(0.0, 0.0, 0.0);

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 50;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 2;

fn map() -> Box<Map> {
    Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the bomb map must load")
}

fn t_input(pos: Vec3) -> BombInput {
    BombInput {
        team: Team::T,
        alive: true,
        pos,
        holding_plant: true,
        holding_defuse: false,
        moving: false,
        has_kit: false,
    }
}

fn ct_input(pos: Vec3, has_kit: bool) -> BombInput {
    BombInput {
        team: Team::Ct,
        alive: true,
        pos,
        holding_plant: false,
        holding_defuse: true,
        moving: false,
        has_kit,
    }
}

fn idle() -> BombInput {
    BombInput {
        team: Team::Ct,
        alive: true,
        pos: SITE_A,
        holding_plant: false,
        holding_defuse: false,
        moving: false,
        has_kit: false,
    }
}

/// Plants at `pos` and checks the planted event + state.
fn plant(bomb: &mut Bomb, map: &Map, pos: Vec3) {
    let mut planted = false;
    for _ in 0..PLANT_TICKS {
        let events = bomb.tick(map, t_input(pos));
        planted |= events.planted;
    }
    assert!(planted, "the plant must finish after {PLANT_TICKS} ticks");
    assert!(bomb.is_planted());
}

#[test]
fn the_values_match_section_06() {
    // `Rounds — System 10a/10c` of 06_REFERENCIA_GAME.md.
    assert_eq!(PLANT_TICKS, 3 * 64, "plant 3 s");
    assert_eq!(BOMB_TIMER_TICKS, 40 * 64, "TIEMPO_BOMBA_S 40");
    assert_eq!(DEFUSE_TICKS, 10 * 64, "DEFUSE_SIN_KIT_S 10");
    assert_eq!(DEFUSE_KIT_TICKS, 5 * 64, "DEFUSE_CON_KIT_S 5");
    // TUNING explosion values (`06` has no C4 row).
    assert_eq!(BOMB_RADIUS, 500.0);
    assert_eq!(BOMB_DAMAGE, 500);
    // `D-42` is exercised by `releasing_the_defuse_resets_the_progress`.
    let _ = DEFUSE_KEEPS_PROGRESS;
}

#[test]
fn only_t_plants_and_only_inside_a_or_b() {
    let map = map();
    assert_eq!(bomb_site_at(&map, SITE_A), Some(BombSite::A));
    assert_eq!(bomb_site_at(&map, SITE_B), Some(BombSite::B));
    assert_eq!(bomb_site_at(&map, OUTSIDE), None);

    assert_eq!(
        validate_plant(Team::Ct, true, &map, SITE_A),
        Err(BombError::NotTerrorist)
    );
    assert_eq!(
        validate_plant(Team::T, false, &map, SITE_A),
        Err(BombError::Dead)
    );
    assert_eq!(
        validate_plant(Team::T, true, &map, OUTSIDE),
        Err(BombError::OutsideBombSite)
    );
    assert_eq!(validate_plant(Team::T, true, &map, SITE_A), Ok(BombSite::A));
    assert_eq!(validate_plant(Team::T, true, &map, SITE_B), Ok(BombSite::B));

    let mut bomb = Bomb::new();
    // A CT holding the plant key never progresses.
    let mut ct = t_input(SITE_A);
    ct.team = Team::Ct;
    for _ in 0..PLANT_TICKS + 10 {
        assert!(!bomb.tick(&map, ct).planted);
    }
    assert_eq!(bomb.plant_progress_ticks(), 0);
    assert!(bomb.is_carried());

    // Outside both sites there is no progress either.
    for _ in 0..PLANT_TICKS {
        assert!(!bomb.tick(&map, t_input(OUTSIDE)).planted);
    }
    assert_eq!(bomb.plant_progress_ticks(), 0);

    // Site B also plants; the site is recorded.
    plant(&mut bomb, &map, SITE_B);
    assert_eq!(bomb.site(), Some(BombSite::B));
    assert_eq!(bomb.position(), SITE_B);
}

#[test]
fn planting_takes_three_seconds_and_release_or_move_interrupts_it() {
    let map = map();
    let mut bomb = Bomb::new();
    for _ in 0..PLANT_TICKS - 1 {
        let events = bomb.tick(&map, t_input(SITE_A));
        assert!(!events.planted);
        assert!(bomb.is_carried(), "not planted before the last tick");
    }
    let events = bomb.tick(&map, t_input(SITE_A));
    assert!(events.planted);
    assert!(bomb.is_planted());
    assert_eq!(bomb.ticks_left(), BOMB_TIMER_TICKS);
    assert_eq!(bomb.site(), Some(BombSite::A));

    // Release at 100 ticks: progress resets and a full 3 s is needed again.
    let mut released = Bomb::new();
    for _ in 0..100 {
        released.tick(&map, t_input(SITE_A));
    }
    assert_eq!(released.plant_progress_ticks(), 100);
    let mut release = t_input(SITE_A);
    release.holding_plant = false;
    released.tick(&map, release);
    assert_eq!(released.plant_progress_ticks(), 0);
    for _ in 0..PLANT_TICKS - 1 {
        released.tick(&map, t_input(SITE_A));
        assert!(released.is_carried());
    }
    assert!(released.tick(&map, t_input(SITE_A)).planted);

    // Moving also resets the plant.
    let mut moving = Bomb::new();
    for _ in 0..150 {
        moving.tick(&map, t_input(SITE_A));
    }
    let mut walk = t_input(SITE_A);
    walk.moving = true;
    moving.tick(&map, walk);
    assert_eq!(moving.plant_progress_ticks(), 0);
    assert!(moving.is_carried());

    // Leaving the site resets the plant too.
    let mut leaving = Bomb::new();
    for _ in 0..150 {
        leaving.tick(&map, t_input(SITE_A));
    }
    leaving.tick(&map, t_input(OUTSIDE));
    assert_eq!(leaving.plant_progress_ticks(), 0);
}

#[test]
fn the_bomb_explodes_at_forty_seconds() {
    let map = map();
    let mut bomb = Bomb::new();
    plant(&mut bomb, &map, SITE_A);
    for _ in 0..BOMB_TIMER_TICKS - 1 {
        let events = bomb.tick(&map, idle());
        assert!(!events.exploded);
        assert!(bomb.is_planted());
    }
    assert_eq!(bomb.ticks_left(), 1);
    let events = bomb.tick(&map, idle());
    assert!(events.exploded);
    assert!(bomb.is_exploded());
    assert_eq!(bomb.state(), BombState::Exploded);
    assert_eq!(bomb.ticks_left(), 0);
    // The explosion is reported once; the state stays exploded.
    let after = bomb.tick(&map, idle());
    assert_eq!(after, BombEvents::default());
}

#[test]
fn the_explosion_damages_in_a_radius_and_respects_armour() {
    let map = map();
    let mut bomb = Bomb::new();
    plant(&mut bomb, &map, SITE_A);
    assert_eq!(
        bomb.explosion_damage_to(SITE_A, 0).damage,
        0,
        "a planted C4 has not exploded yet"
    );
    for _ in 0..BOMB_TIMER_TICKS {
        bomb.tick(&map, idle());
    }
    assert!(bomb.is_exploded());

    // Centre: full damage, kills a healthy player.
    let centre = bomb.explosion_damage_to(SITE_A, 0);
    assert_eq!(centre.damage, BOMB_DAMAGE);
    let mut health = Health::new();
    assert!(health.apply_damage(&centre));
    assert_eq!(health.hp(), 0);

    // Half radius: linear fall-off.
    let halfway = bomb.explosion_damage_to(SITE_A.add(Vec3::new(BOMB_RADIUS / 2.0, 0.0, 0.0)), 0);
    assert_eq!(halfway.damage, BOMB_DAMAGE / 2);

    // At and beyond the radius: nothing.
    let edge = bomb.explosion_damage_to(SITE_A.add(Vec3::new(BOMB_RADIUS, 0.0, 0.0)), 0);
    assert_eq!(edge.damage, 0);
    let beyond = bomb.explosion_damage_to(SITE_A.add(Vec3::new(BOMB_RADIUS + 50.0, 0.0, 0.0)), 0);
    assert_eq!(beyond.damage, 0);

    // Armour absorbs part of the blast.
    let armoured =
        bomb.explosion_damage_to(SITE_A.add(Vec3::new(BOMB_RADIUS / 2.0, 0.0, 0.0)), 100);
    assert!(armoured.damage > 0);
    assert!(armoured.damage < halfway.damage);
    assert!(armoured.armour_used > 0);
}

#[test]
fn defuse_takes_ten_seconds_or_five_with_a_kit() {
    let map = map();
    // Without kit: 10 s, not one tick less.
    let mut bomb = Bomb::new();
    plant(&mut bomb, &map, SITE_A);
    for _ in 0..DEFUSE_TICKS - 1 {
        let events = bomb.tick(&map, ct_input(SITE_A, false));
        assert!(!events.defused);
        assert!(bomb.is_planted());
    }
    assert_eq!(bomb.defuse_progress_ticks(), DEFUSE_TICKS - 1);
    let events = bomb.tick(&map, ct_input(SITE_A, false));
    assert!(events.defused);
    assert!(bomb.is_defused());
    assert_eq!(bomb.state(), BombState::Defused);

    // With kit: 5 s.
    let mut kit = Bomb::new();
    plant(&mut kit, &map, SITE_A);
    for _ in 0..DEFUSE_KIT_TICKS - 1 {
        let events = kit.tick(&map, ct_input(SITE_A, true));
        assert!(!events.defused);
        assert!(kit.is_planted());
    }
    let events = kit.tick(&map, ct_input(SITE_A, true));
    assert!(events.defused);
    assert!(kit.is_defused());

    // A Terrorist holding the defuse key never defuses.
    let mut t_tries = Bomb::new();
    plant(&mut t_tries, &map, SITE_A);
    let mut t_defuse = ct_input(SITE_A, true);
    t_defuse.team = Team::T;
    for _ in 0..DEFUSE_KIT_TICKS {
        assert!(!t_tries.tick(&map, t_defuse).defused);
    }
    assert_eq!(t_tries.defuse_progress_ticks(), 0);
}

#[test]
fn releasing_the_defuse_resets_the_progress() {
    let map = map();
    let mut bomb = Bomb::new();
    plant(&mut bomb, &map, SITE_A);
    for _ in 0..DEFUSE_TICKS - 1 {
        bomb.tick(&map, ct_input(SITE_A, false));
    }
    assert_eq!(bomb.defuse_progress_ticks(), DEFUSE_TICKS - 1);
    // Release the key: the progress is lost (`D-42`).
    bomb.tick(&map, idle());
    assert_eq!(bomb.defuse_progress_ticks(), 0);
    assert!(!bomb.is_defusing());
    // A full 10 s is needed again.
    for _ in 0..DEFUSE_TICKS - 1 {
        let events = bomb.tick(&map, ct_input(SITE_A, false));
        assert!(!events.defused);
    }
    assert!(bomb.tick(&map, ct_input(SITE_A, false)).defused);

    // Moving also interrupts, and so does dying.
    let mut moving = Bomb::new();
    plant(&mut moving, &map, SITE_A);
    for _ in 0..100 {
        moving.tick(&map, ct_input(SITE_A, false));
    }
    let mut walk = ct_input(SITE_A, false);
    walk.moving = true;
    moving.tick(&map, walk);
    assert_eq!(moving.defuse_progress_ticks(), 0);

    let mut dead = Bomb::new();
    plant(&mut dead, &map, SITE_A);
    for _ in 0..100 {
        dead.tick(&map, ct_input(SITE_A, false));
    }
    let mut corpse = ct_input(SITE_A, false);
    corpse.alive = false;
    dead.tick(&map, corpse);
    assert_eq!(dead.defuse_progress_ticks(), 0);
}

#[test]
fn the_explosion_wins_over_a_defuse_on_the_same_tick() {
    let map = map();
    let mut bomb = Bomb::new();
    plant(&mut bomb, &map, SITE_A);
    // Leave 640 ticks on the timer, then spend 639 defusing: the last tick
    // finishes both the defuse and the timer, and the explosion must win.
    for _ in 0..BOMB_TIMER_TICKS - DEFUSE_TICKS {
        bomb.tick(&map, idle());
    }
    assert_eq!(bomb.ticks_left(), DEFUSE_TICKS);
    for _ in 0..DEFUSE_TICKS - 1 {
        bomb.tick(&map, ct_input(SITE_A, false));
    }
    assert_eq!(bomb.defuse_progress_ticks(), DEFUSE_TICKS - 1);
    assert_eq!(bomb.ticks_left(), 1);
    let events = bomb.tick(&map, ct_input(SITE_A, false));
    assert!(events.exploded);
    assert!(!events.defused);
    assert!(bomb.is_exploded());
}

#[test]
fn the_round_ends_with_the_bomb_result_and_the_reset_clears_it() {
    let map = map();
    // Explosion: T win the round.
    let mut rounds = Rounds::new();
    let mut bomb = Bomb::new();
    rounds.start(&mut bomb);
    while rounds.phase() != RoundPhase::Active {
        rounds.tick(RoundInput::alive(1, 1), &mut bomb);
    }
    plant(&mut bomb, &map, SITE_A);
    let mut ended = false;
    for _ in 0..BOMB_TIMER_TICKS {
        let events = bomb.tick(&map, idle());
        let input = events.apply(RoundInput::alive(1, 1));
        rounds.tick(input, &mut bomb);
        if events.exploded {
            ended = true;
            break;
        }
        assert_eq!(rounds.phase(), RoundPhase::Active);
    }
    assert!(ended, "the C4 must end a live round");
    assert_eq!(rounds.result(), Some(RoundResult::BombExploded));
    assert_eq!((rounds.ct_score(), rounds.t_score()), (0, 1));
    assert!(bomb.is_carried(), "the round reset clears the bomb");

    // Defuse: CT win the round.
    let mut rounds = Rounds::new();
    let mut bomb = Bomb::new();
    rounds.start(&mut bomb);
    while rounds.phase() != RoundPhase::Active {
        rounds.tick(RoundInput::alive(1, 1), &mut bomb);
    }
    plant(&mut bomb, &map, SITE_A);
    let mut defused = false;
    for _ in 0..DEFUSE_KIT_TICKS {
        let events = bomb.tick(&map, ct_input(SITE_A, true));
        let input = events.apply(RoundInput::alive(1, 1));
        rounds.tick(input, &mut bomb);
        if events.defused {
            defused = true;
            break;
        }
        assert_eq!(rounds.phase(), RoundPhase::Active);
    }
    assert!(defused, "the defuse must end a live round");
    assert_eq!(rounds.result(), Some(RoundResult::BombDefused));
    assert_eq!((rounds.ct_score(), rounds.t_score()), (1, 0));
    assert!(bomb.is_carried());
    assert_eq!(bomb.state(), BombState::Carried);
}

#[test]
fn the_hud_reads_the_planted_state_timer_and_progress() {
    let map = map();
    let mut bomb = Bomb::new();
    let mut hud = HudState::stub();
    hud.read_bomb(&bomb);
    assert!(!hud.bomb_active);
    assert_eq!(hud.bomb_ticks_left, 0);
    assert!(!hud.bomb_defusing);
    assert_eq!(hud.bomb_progress, 0.0);

    // Half the plant: progress is shown, the bomb is not planted yet.
    for _ in 0..PLANT_TICKS / 2 {
        bomb.tick(&map, t_input(SITE_A));
    }
    hud.read_bomb(&bomb);
    assert!(!hud.bomb_active);
    assert!((hud.bomb_progress - 0.5).abs() < 1e-6);

    // Planted: active with its 40 s timer.
    bomb.reset();
    plant(&mut bomb, &map, SITE_A);
    hud.read_bomb(&bomb);
    assert!(hud.bomb_active);
    assert_eq!(hud.bomb_ticks_left, BOMB_TIMER_TICKS);
    assert!(!hud.bomb_defusing);
    assert_eq!(hud.bomb_progress, 0.0);

    // Defusing: the flag and the defuse progress show up.
    for _ in 0..DEFUSE_KIT_TICKS / 2 {
        bomb.tick(&map, ct_input(SITE_A, true));
    }
    hud.read_bomb(&bomb);
    assert!(hud.bomb_active);
    assert!(hud.bomb_defusing);
    assert!(hud.bomb_ticks_left > 0);
    assert!((hud.bomb_progress - 0.5).abs() < 1e-6);
}

#[test]
fn the_bomb_tick_allocates_nothing() {
    let map = map();
    let mut bomb = Bomb::new();
    let mut hud = HudState::new();
    assert_no_alloc(|| {
        for turn in 0..ALLOC_CYCLES {
            bomb.reset();
            let mut planted = false;
            for _ in 0..PLANT_TICKS {
                planted |= bomb.tick(&map, t_input(SITE_A)).planted;
            }
            assert!(planted);
            hud.read_bomb(&bomb);
            if turn % 2 == 0 {
                for _ in 0..DEFUSE_KIT_TICKS {
                    let events = bomb.tick(&map, ct_input(SITE_A, true));
                    hud.read_bomb(&bomb);
                    if events.defused {
                        break;
                    }
                }
            } else {
                for _ in 0..BOMB_TIMER_TICKS {
                    let events = bomb.tick(&map, idle());
                    hud.read_bomb(&bomb);
                    if events.exploded {
                        break;
                    }
                }
            }
        }
    });
    // The damage helper is also allocation-free.
    assert_no_alloc(|| {
        let _ = bomb.explosion_damage_to(SITE_A, 0);
    });
}
