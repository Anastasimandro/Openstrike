// Copyright (c) 2026 OpenStrike Project
// session.rs is part of OpenStrike.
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

//! Session state of task `13b-1`: slots 0–9, teams, spawns, join and leave
//! on the real test room (`assets/maps/sala_prueba.json`).
//!
//! The spawn coordinates come from the real asset, not from the card
//! (`12_TRAMPAS_CONOCIDAS.md` §3).

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::game::health::{Health, Team, HEALTH_MAX};
use openstrike_core::map::Map;
use openstrike_core::math::Vec3;
use openstrike_core::net::session::{
    Session, SessionError, SessionEventKind, HOST_SLOT, MAX_PLAYERS, REMOTE_PLAYER_SLOTS,
    SESSION_EVENT_CAPACITY,
};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// The real test room, embedded so the test needs no working directory.
const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

/// Join/leave cycles of the allocation test.
#[cfg(not(miri))]
const JOIN_CYCLES: u32 = 1_000;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(miri)]
const JOIN_CYCLES: u32 = 8;

/// CT and T spawns of `sala_prueba` (taken from the asset).
const CT_SPAWN_0: Vec3 = Vec3::new(-120.0, 0.0, -180.0);
const CT_SPAWN_1: Vec3 = Vec3::new(-60.0, 0.0, -180.0);
const T_SPAWN_0: Vec3 = Vec3::new(-120.0, 0.0, 180.0);

/// Loads the test room. The heap work of the loader happens outside the
/// measured regions.
fn map() -> Box<Map> {
    Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load")
}

/// The host occupies slot 0 with the initial state of `8e` and its team's
/// first spawn.
#[test]
fn host_occupies_slot_zero_with_its_team_spawn() {
    let map = map();
    assert_eq!(HOST_SLOT, 0);
    assert_eq!(MAX_PLAYERS, 10);
    assert_eq!(REMOTE_PLAYER_SLOTS, 9);

    let session = Session::new(&map, "Host").expect("session");
    let host = session.player(0).expect("slot 0 is the host");
    assert!(host.is_host());
    assert_eq!(host.slot(), 0);
    assert_eq!(host.id(), 1);
    assert_eq!(host.name().as_str(), "Host");
    assert_eq!(host.team(), Team::Ct);
    assert_eq!(host.peer(), None, "the host is not an ENet peer");
    assert!(host.is_connected());
    assert!(host.is_alive());
    assert_eq!(host.health(), Health::new());
    assert_eq!(host.health().hp(), HEALTH_MAX);
    assert_eq!(host.health().armour(), 0);
    assert_eq!(host.spawn(), CT_SPAWN_0);
    assert_eq!(host.spawn(), map.spawn_ct(0));
    assert_eq!(session.player_count(), 1);
    assert_eq!(session.remote_count(), 0);
    assert_eq!(session.free_remote_slots(), 9);
    assert_eq!(session.event_count(), 0, "the host join is not announced");
}

/// Each client gets a unique slot 1–9; the 10th remote client is refused.
#[test]
fn every_client_gets_a_unique_slot_and_ten_players_is_the_limit() {
    let map = map();
    let mut session = Session::new(&map, "Host").expect("session");
    let mut ids = [0_u32; REMOTE_PLAYER_SLOTS];
    for index in 0..REMOTE_PLAYER_SLOTS {
        let peer = u16::try_from(index + 1).unwrap_or(1);
        let name = format!("Player{}", index + 1);
        let player = session.join(&map, peer, 0, &name).expect("join");
        assert_eq!(player.slot(), u8::try_from(index + 1).unwrap_or(0));
        assert_eq!(player.peer(), Some(peer));
        ids[index] = player.id();
        assert_eq!(session.remote_count(), index + 1);
    }
    // Ids are unique and no slot is used twice.
    for (index, id) in ids.iter().enumerate() {
        assert!(!ids[..index].contains(id), "duplicate player id {id}");
        assert!(session.player_by_id(*id).is_some());
    }
    assert_eq!(session.remote_count(), 9);
    assert_eq!(session.player_count(), 10);
    assert_eq!(session.free_remote_slots(), 0);
    assert!(session.is_full());

    // The 11th real player is refused; the session stays intact.
    assert_eq!(
        session.join(&map, 99, 0, "Extra"),
        Err(SessionError::HostFull)
    );
    assert_eq!(session.player_count(), 10);
    assert_eq!(session.player(10), None);
}

/// A requested free slot is honoured; a taken or invalid request falls back
/// to the first free remote slot.
#[test]
fn requested_slot_is_honoured_otherwise_the_first_free_is_used() {
    let map = map();
    let mut session = Session::new(&map, "Host").expect("session");
    assert_eq!(session.join(&map, 1, 7, "Ada").expect("join").slot(), 7);
    // Slot 7 is taken: falls back to the first free remote slot.
    assert_eq!(session.join(&map, 2, 7, "Bob").expect("join").slot(), 1);
    // Slot 0 and slot 99 are not remote slots.
    assert_eq!(session.join(&map, 3, 0, "Cid").expect("join").slot(), 2);
    assert_eq!(session.join(&map, 4, 99, "Dan").expect("join").slot(), 3);
    // A free requested slot in the middle is still honoured.
    assert_eq!(session.join(&map, 5, 5, "Eve").expect("join").slot(), 5);
}

/// The spawn of a player matches its team and cycles through the team's
/// spawn list; the team of an existing player never changes.
#[test]
fn spawn_matches_the_team_and_teams_stay_stable() {
    let map = map();
    let mut session = Session::new(&map, "Host").expect("session");
    assert_eq!(map.spawn_ct(0), CT_SPAWN_0);
    assert_eq!(map.spawn_ct(1), CT_SPAWN_1);
    assert_eq!(map.spawn_t(0), T_SPAWN_0);

    // First remote player goes to T (CT has the host) and spawns on T spawn 0.
    let first = session.join(&map, 1, 0, "Ada").expect("join");
    assert_eq!(first.team(), Team::T);
    assert_eq!(first.spawn(), T_SPAWN_0);
    // Second goes to CT and takes CT spawn 1 (the host has CT spawn 0).
    let second = session.join(&map, 2, 0, "Bob").expect("join");
    assert_eq!(second.team(), Team::Ct);
    assert_eq!(second.spawn(), CT_SPAWN_1);

    // Fill the session: teams alternate and stay balanced at 5/5.
    for index in 2..9_u16 {
        let name = format!("P{index}");
        let player = session.join(&map, index + 10, 0, &name).expect("join");
        assert!(player.is_alive());
        assert_eq!(player.health(), Health::new());
    }
    assert_eq!(session.player_count(), 10);
    assert_eq!(session.team_count(Team::Ct), 5);
    assert_eq!(session.team_count(Team::T), 5);
    // The two original players kept their teams after all the joins.
    assert_eq!(session.player(1).expect("slot 1").team(), Team::T);
    assert_eq!(session.player(2).expect("slot 2").team(), Team::Ct);
    // Every player's spawn is a coordinate of its own team's spawn list.
    for player in session.players() {
        let on_team_spawn = (0..player.team().spawn_count(&map))
            .any(|index| player.team().spawn(&map, index) == Some(player.spawn()));
        assert!(
            on_team_spawn,
            "player in slot {} is not on a {} spawn",
            player.slot(),
            match player.team() {
                Team::Ct => "CT",
                Team::T => "T",
            }
        );
    }
    // A small spawn table wraps around when a team has more players than
    // spawn points (2 CT spawns, 5 CT players including the host).
    let small = Map::from_json_bytes(
        br#"{"nombre": "small", "spawns_ct": [{"pos": [0, 0, 0]}, {"pos": [64, 0, 0]}],
             "spawns_t": [{"pos": [-64, 0, 0]}, {"pos": [-128, 0, 0]}]}"#,
    )
    .expect("small map loads");
    let mut wrapping = Session::new(&small, "Host").expect("session");
    let mut spawns = [Vec3::ZERO; 4];
    for (index, spawn) in spawns.iter_mut().enumerate() {
        let peer = u16::try_from(index + 1).unwrap_or(1);
        *spawn = wrapping
            .join(&small, peer, 0, "Player")
            .expect("join")
            .spawn();
    }
    // CT joins are index 2 (spawn 0) and 3 (spawn 1): the third CT wraps to 0.
    assert_eq!(spawns[1], Vec3::new(64.0, 0.0, 0.0));
    assert_eq!(spawns[3], Vec3::ZERO);
    // T joins are index 0 and 1.
    assert_eq!(spawns[0], Vec3::new(-64.0, 0.0, 0.0));
    assert_eq!(spawns[2], Vec3::new(-128.0, 0.0, 0.0));
}

/// A leave releases the slot, cleans every query and queues the `Left`
/// announcement; the slot can be reused with a fresh id.
#[test]
fn leaving_releases_the_slot_notifies_and_cleans_up() {
    let map = map();
    let mut session = Session::new(&map, "Host").expect("session");
    let joined = session.join(&map, 5, 3, "Ada").expect("join");
    assert_eq!(
        session.pop_event().map(|event| event.kind),
        Some(SessionEventKind::Joined)
    );
    assert_eq!(session.event_count(), 0);

    let left = session.leave(3).expect("leave");
    assert_eq!(left.id(), joined.id());
    assert!(!left.is_connected());
    // The entity is gone from every query.
    assert_eq!(session.player(3), None);
    assert_eq!(session.player_by_id(joined.id()), None);
    assert_eq!(session.player_by_peer(5), None);
    assert_eq!(session.players().count(), 1);
    assert_eq!(session.free_remote_slots(), 9);
    // The announcement carries the slot, id, name and team.
    let event = session.pop_event().expect("left announcement");
    assert_eq!(event.kind, SessionEventKind::Left);
    assert_eq!(event.slot, 3);
    assert_eq!(event.id, joined.id());
    assert_eq!(event.name.as_str(), "Ada");
    assert_eq!(event.team, joined.team());
    assert_eq!(session.pop_event(), None);

    // The freed slot is reused with a new id.
    let next = session.join(&map, 6, 3, "Bob").expect("join");
    assert_eq!(next.slot(), 3);
    assert_ne!(next.id(), joined.id());
    assert_eq!(session.player_by_id(joined.id()), None);
    assert_eq!(
        session.player_by_id(next.id()).map(|player| player.slot()),
        Some(3)
    );
}

/// The host and empty slots cannot be left; duplicate peers and bad names are
/// refused without touching the session.
#[test]
fn invalid_join_and_leave_requests_change_nothing() {
    let map = map();
    let mut session = Session::new(&map, "Host").expect("session");
    assert_eq!(session.leave(0), None);
    assert_eq!(session.leave(1), None);
    assert_eq!(session.leave(200), None);

    assert_eq!(session.join(&map, 1, 1, ""), Err(SessionError::InvalidName));
    assert_eq!(
        session.join(&map, 1, 1, "A\nB"),
        Err(SessionError::InvalidName)
    );
    let _ = session.join(&map, 9, 4, "Ada").expect("join");
    assert_eq!(
        session.join(&map, 9, 5, "Bob"),
        Err(SessionError::DuplicatePeer)
    );
    assert_eq!(session.leave_peer(9).map(|player| player.slot()), Some(4));
    assert_eq!(session.player_count(), 1);
    assert_eq!(session.free_remote_slots(), 9);
}

/// The announcement queue is fixed, keeps its oldest entries and counts the
/// ones it had to drop.
#[test]
fn announcement_queue_is_bounded_and_counts_drops() {
    let map = map();
    let mut session = Session::new(&map, "Host").expect("session");
    // 8 join/leave cycles give exactly the 16 announcements of the queue.
    for cycle in 0..8_u16 {
        let peer = u16::try_from(100 + cycle).unwrap_or(0);
        let _ = session.join(&map, peer, 1, "Player").expect("join");
        let _ = session.leave(1).expect("leave");
    }
    assert_eq!(session.events_dropped(), 0);
    assert_eq!(session.event_count(), SESSION_EVENT_CAPACITY);
    // More announcements overflow the fixed queue and are counted.
    let _ = session.join(&map, 250, 9, "Extra").expect("join");
    let _ = session.leave(9).expect("leave");
    assert_eq!(session.events_dropped(), 2);
    assert_eq!(session.event_count(), SESSION_EVENT_CAPACITY);
    let mut popped = 0_usize;
    while session.pop_event().is_some() {
        popped += 1;
    }
    assert_eq!(popped, SESSION_EVENT_CAPACITY);
    assert_eq!(session.event_count(), 0);
    session.clear_events();
}

/// A map without a spawn for the chosen team refuses the join instead of
/// placing the player at the origin.
#[test]
fn missing_team_spawn_is_an_error_not_the_origin() {
    let ct_only = Map::from_json_bytes(br#"{"nombre": "ct", "spawns_ct": [{"pos": [0, 0, 0]}]}"#)
        .expect("map");
    let mut session = Session::new(&ct_only, "Host").expect("host");
    assert_eq!(
        session.join(&ct_only, 1, 1, "Ada"),
        Err(SessionError::NoSpawn)
    );
    assert_eq!(session.player_count(), 1);
    assert_eq!(session.event_count(), 0);

    let empty = Map::from_json_bytes(br#"{"nombre": "vacio"}"#).expect("map");
    assert_eq!(
        Session::new(&empty, "Host").err(),
        Some(SessionError::NoSpawn)
    );
    assert_eq!(
        Session::new(&empty, "").err(),
        Some(SessionError::InvalidName)
    );
}

/// Join, leave, events and every query allocate nothing.
#[test]
fn session_operations_allocate_nothing() {
    let map = map();
    let mut session = Session::new(&map, "Host").expect("session");
    let mut total_players = 0_usize;
    assert_no_alloc(|| {
        for step in 0..JOIN_CYCLES {
            let slot_index = 1 + (step % 9) as u8;
            let slot = u8::try_from(slot_index).unwrap_or(1);
            let peer = u16::try_from(step % 1000).unwrap_or(0);
            let Ok(player) = session.join(&map, peer, slot, "Player") else {
                continue;
            };
            total_players += session.player_count();
            let _ = player.is_alive();
            let _ = session.team_count(Team::Ct);
            let _ = session.player_by_id(player.id());
            let _ = session.player_by_peer(peer);
            let _ = session.free_remote_slots();
            let _ = session.pop_event();
            let _ = session.leave(slot);
            let _ = session.pop_event();
        }
    });
    assert!(total_players > 0, "the scenario must observe joins");
    assert_eq!(session.player_count(), 1);
    assert_eq!(session.players().count(), 1);
}
