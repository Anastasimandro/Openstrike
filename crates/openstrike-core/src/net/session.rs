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

//! Host session state: slots, players, teams, spawns, join and leave
//! (`13b-1`).
//!
//! [`Session`] is a pure, socket-free state machine that the host owns
//! (`multiplayer/01_ARQUITECTURA.md` §1): slot 0 is the host itself, slots
//! 1–9 are the remote players, so at most [`MAX_PLAYERS`] (10) real players
//! exist. The `ENet` transient slot is not modelled here and never occupies a
//! player slot.
//!
//! A peer is not a player: [`SessionPlayer::peer`] is an opaque `ENet` peer
//! index (`None` for the local host) while [`SessionPlayer::slot`] is the
//! stable player slot. Each join gets a fresh player id, a team that keeps
//! the sides balanced without changing the team of an existing player, and
//! the first free spawn point of that team in the map of `M-4`. A leave
//! releases the slot, removes the entity and queues a [`SessionEvent::Left`]
//! announcement; a join queues [`SessionEvent::Joined`]. The event queue is
//! fixed and never allocates.
//!
//! Initial state of a player uses `8e`: [`Health::new`] (full HP, no armour,
//! alive). The side swap and the respawns of a new round stay with `10a`;
//! nothing here changes a player's team after join.

// Whether an accessor is `const` is not part of the `13b-1` contract and the
// answer differs between nightlies, as in `fixed.rs` and `health.rs`.
#![allow(clippy::missing_const_for_fn)]

use core::fmt;

use crate::fixed::FixedStr;
use crate::fixed::FixedVec;
use crate::game::health::{Health, Team};
use crate::map::Map;
use crate::math::Vec3;
use crate::net::protocol::NAME_MAX_LEN;

/// Player slots of a session, host included (`multiplayer/01_ARQUITECTURA.md`
/// §2).
pub const MAX_PLAYERS: usize = 10;

/// Remote player slots: the 9 slots after the host's slot 0.
pub const REMOTE_PLAYER_SLOTS: usize = MAX_PLAYERS - 1;

/// Slot of the host itself.
pub const HOST_SLOT: u8 = 0;

/// Events kept in the announcement queue before new ones are counted as
/// dropped.
pub const SESSION_EVENT_CAPACITY: usize = 16;

/// Why a session refused a join or could not be created.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionError {
    /// All remote player slots (1–9) are occupied.
    HostFull,
    /// The name is empty or contains a control character.
    InvalidName,
    /// A player with the same `ENet` peer index is already connected.
    DuplicatePeer,
    /// The map defines no spawn point for the player's team.
    NoSpawn,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HostFull => f.write_str("session is full"),
            Self::InvalidName => f.write_str("invalid player name"),
            Self::DuplicatePeer => f.write_str("peer is already in the session"),
            Self::NoSpawn => f.write_str("the map has no spawn for this team"),
        }
    }
}

impl std::error::Error for SessionError {}

/// Kind of a session announcement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessionEventKind {
    /// A player joined the session.
    #[default]
    Joined,
    /// A player left the session.
    Left,
}

/// Announcement queued when a player joins or leaves.
///
/// The host loop drains the queue with [`Session::pop_event`] and tells every
/// player. The token never enters an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionEvent {
    /// Join or leave.
    pub kind: SessionEventKind,
    /// Player slot (1–9).
    pub slot: u8,
    /// Unique player id.
    pub id: u32,
    /// Validated player name.
    pub name: FixedStr<NAME_MAX_LEN>,
    /// Team of the player.
    pub team: Team,
}

/// One player of the session.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SessionPlayer {
    id: u32,
    name: FixedStr<NAME_MAX_LEN>,
    team: Team,
    peer: Option<u16>,
    connected: bool,
    alive: bool,
    slot: u8,
    spawn: Vec3,
    health: Health,
}

impl SessionPlayer {
    /// Unique player id, assigned on join and never reused.
    #[inline]
    #[must_use]
    pub const fn id(self) -> u32 {
        self.id
    }

    /// Validated player name, at most 31 bytes.
    #[inline]
    #[must_use]
    pub const fn name(self) -> FixedStr<NAME_MAX_LEN> {
        self.name
    }

    /// Team of the player; stable for the whole session (`10a` swaps sides).
    #[inline]
    #[must_use]
    pub const fn team(self) -> Team {
        self.team
    }

    /// `ENet` peer index behind the player; `None` for the local host.
    #[inline]
    #[must_use]
    pub const fn peer(self) -> Option<u16> {
        self.peer
    }

    /// `true` while the player is connected (the host is always connected).
    #[inline]
    #[must_use]
    pub const fn is_connected(self) -> bool {
        self.connected
    }

    /// `true` while the player is alive (`8e`).
    #[inline]
    #[must_use]
    pub const fn is_alive(self) -> bool {
        self.alive
    }

    /// Player slot, 0 for the host and 1–9 for remote players.
    #[inline]
    #[must_use]
    pub const fn slot(self) -> u8 {
        self.slot
    }

    /// `true` when this is the host's own player (slot 0).
    #[inline]
    #[must_use]
    pub const fn is_host(self) -> bool {
        self.slot == HOST_SLOT
    }

    /// Initial spawn position of the player's team in the map of `M-4`.
    #[inline]
    #[must_use]
    pub const fn spawn(self) -> Vec3 {
        self.spawn
    }

    /// Health state of `8e`; a fresh player has full HP and no armour.
    #[inline]
    #[must_use]
    pub const fn health(self) -> Health {
        self.health
    }
}

/// Host session state: the 10 player slots, the next player id and the fixed
/// announcement queue.
#[derive(Clone, Debug)]
pub struct Session {
    players: [Option<SessionPlayer>; MAX_PLAYERS],
    next_id: u32,
    events: FixedVec<SessionEvent, SESSION_EVENT_CAPACITY>,
    events_dropped: u32,
}

impl Session {
    /// Creates the session with the host in slot 0.
    ///
    /// The host takes team CT and the first CT spawn of `map`; its player id
    /// is 1. No announcement is queued for the host itself.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::InvalidName`] when `host_name` is empty or
    /// contains a control character, and [`SessionError::NoSpawn`] when the
    /// map defines no CT spawn.
    pub fn new(map: &Map, host_name: &str) -> Result<Self, SessionError> {
        validate_name(host_name)?;
        let spawn = spawn_for(map, Team::Ct, 0)?;
        let host = SessionPlayer {
            id: 1,
            name: FixedStr::from_text(host_name),
            team: Team::Ct,
            peer: None,
            connected: true,
            alive: Health::new().is_alive(),
            slot: HOST_SLOT,
            spawn,
            health: Health::new(),
        };
        let mut players = [None; MAX_PLAYERS];
        if let Some(first) = players.get_mut(usize::from(HOST_SLOT)) {
            *first = Some(host);
        }
        Ok(Self {
            players,
            next_id: 2,
            events: FixedVec::new(),
            events_dropped: 0,
        })
    }

    /// Adds a remote player in a free slot (requested slot first, else the
    /// first free one), spawns it on its team and queues [`SessionEvent::Joined`].
    ///
    /// Team selection balances the connected players and never changes the
    /// team of a player already in the session. The spawn index cycles through
    /// the team's spawn list so a full team shares its spawn points.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::InvalidName`], [`SessionError::DuplicatePeer`],
    /// [`SessionError::HostFull`] or [`SessionError::NoSpawn`]. On error the
    /// session is unchanged.
    pub fn join(
        &mut self,
        map: &Map,
        peer: u16,
        requested_slot: u8,
        name: &str,
    ) -> Result<SessionPlayer, SessionError> {
        validate_name(name)?;
        if self.player_by_peer(peer).is_some() {
            return Err(SessionError::DuplicatePeer);
        }
        let Some(slot) = self.assign_slot(requested_slot) else {
            return Err(SessionError::HostFull);
        };
        let team = self.balanced_team();
        let spawns = team.spawn_count(map);
        if spawns == 0 {
            return Err(SessionError::NoSpawn);
        }
        let spawn = spawn_for(map, team, self.team_count(team) % spawns)?;
        let player = SessionPlayer {
            id: self.next_id,
            name: FixedStr::from_text(name),
            team,
            peer: Some(peer),
            connected: true,
            alive: Health::new().is_alive(),
            slot,
            spawn,
            health: Health::new(),
        };
        self.next_id = self.next_id.saturating_add(1);
        if let Some(entry) = self.players.get_mut(usize::from(slot)) {
            *entry = Some(player);
        }
        self.push_event(SessionEvent {
            kind: SessionEventKind::Joined,
            slot,
            id: player.id,
            name: player.name,
            team: player.team,
        });
        Ok(player)
    }

    /// Removes the remote player in `slot` (1–9), frees the slot and queues
    /// [`SessionEvent::Left`].
    ///
    /// Returns the removed player with `connected` set to `false`, or `None`
    /// when the slot is empty or is the host slot 0 (the host leaving ends
    /// the session, outside this task).
    pub fn leave(&mut self, slot: u8) -> Option<SessionPlayer> {
        if slot == HOST_SLOT || usize::from(slot) >= MAX_PLAYERS {
            return None;
        }
        let mut player = self.players.get_mut(usize::from(slot))?.take()?;
        player.connected = false;
        self.push_event(SessionEvent {
            kind: SessionEventKind::Left,
            slot,
            id: player.id,
            name: player.name,
            team: player.team,
        });
        Some(player)
    }

    /// Removes the player behind `ENet` `peer` and releases its slot.
    ///
    /// The host has no peer and is never removed by this call.
    pub fn leave_peer(&mut self, peer: u16) -> Option<SessionPlayer> {
        let slot = self.player_by_peer(peer)?.slot();
        self.leave(slot)
    }

    /// Player in `slot` (0–9), or `None` when the slot is free or out of
    /// range.
    #[must_use]
    pub fn player(&self, slot: u8) -> Option<&SessionPlayer> {
        self.players.get(usize::from(slot))?.as_ref()
    }

    /// Player with unique id `id`, for snapshots and bots.
    #[must_use]
    pub fn player_by_id(&self, id: u32) -> Option<&SessionPlayer> {
        self.players.iter().flatten().find(|player| player.id == id)
    }

    /// Connected player behind `ENet` `peer`.
    #[must_use]
    pub fn player_by_peer(&self, peer: u16) -> Option<&SessionPlayer> {
        self.players
            .iter()
            .flatten()
            .find(|player| player.peer == Some(peer))
    }

    /// Every connected player, slot 0 first, then slots 1–9.
    pub fn players(&self) -> impl Iterator<Item = &SessionPlayer> {
        self.players.iter().flatten()
    }

    /// Number of connected real players, host included (`0..=10`).
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.players.iter().flatten().count()
    }

    /// Number of connected remote players (`0..=9`), never counting the host.
    #[must_use]
    pub fn remote_count(&self) -> usize {
        self.players
            .iter()
            .flatten()
            .filter(|player| !player.is_host())
            .count()
    }

    /// Number of free remote player slots (`0..=9`); the transient `ENet` slot
    /// is not counted.
    #[must_use]
    pub fn free_remote_slots(&self) -> usize {
        REMOTE_PLAYER_SLOTS - self.remote_count()
    }

    /// `true` when all 10 player slots are occupied.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.player_count() >= MAX_PLAYERS
    }

    /// Number of connected players of `team`.
    #[must_use]
    pub fn team_count(&self, team: Team) -> usize {
        self.players
            .iter()
            .flatten()
            .filter(|player| player.connected && player.team == team)
            .count()
    }

    /// Next queued announcement, oldest first, or `None` when the queue is
    /// empty.
    pub fn pop_event(&mut self) -> Option<SessionEvent> {
        let len = self.events.len();
        if len == 0 {
            return None;
        }
        let first = *self.events.get(0)?;
        // A fixed vector has no pop-front; copy the remaining `Copy` events
        // into a fresh fixed vector. The capacity is 16, so the cost is tiny
        // and allocates nothing.
        let mut kept = FixedVec::<SessionEvent, SESSION_EVENT_CAPACITY>::new();
        for index in 1..len {
            if let Some(event) = self.events.get(index).copied() {
                let _ = kept.push(event);
            }
        }
        self.events = kept;
        Some(first)
    }

    /// Number of queued announcements.
    #[must_use]
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// Announcements dropped because the queue was full.
    #[must_use]
    pub const fn events_dropped(&self) -> u32 {
        self.events_dropped
    }

    /// Clears every queued announcement.
    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    fn assign_slot(&self, requested: u8) -> Option<u8> {
        let range = 1..=u8::try_from(REMOTE_PLAYER_SLOTS).unwrap_or(u8::MAX);
        if range.contains(&requested) && self.player(requested).is_none() {
            return Some(requested);
        }
        range.into_iter().find(|&slot| self.player(slot).is_none())
    }

    fn balanced_team(&self) -> Team {
        if self.team_count(Team::Ct) <= self.team_count(Team::T) {
            Team::Ct
        } else {
            Team::T
        }
    }

    fn push_event(&mut self, event: SessionEvent) {
        if self.events.push(event).is_err() {
            self.events_dropped = self.events_dropped.saturating_add(1);
        }
    }
}

/// Checks a player name like `PKT_CONEXION`: non-empty, no control character.
fn validate_name(name: &str) -> Result<(), SessionError> {
    if name.is_empty() || name.chars().any(char::is_control) {
        return Err(SessionError::InvalidName);
    }
    Ok(())
}

/// Spawn `index` of `team`, or [`SessionError::NoSpawn`] when the map does not
/// define it.
fn spawn_for(map: &Map, team: Team, index: usize) -> Result<Vec3, SessionError> {
    team.spawn(map, index).ok_or(SessionError::NoSpawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP_JSON: &str = r#"{
        "nombre": "spawns",
        "spawns_ct": [{"pos": [0, 0, 0]}, {"pos": [64, 0, 0]}],
        "spawns_t": [{"pos": [-64, 0, 32]}]
    }"#;

    fn map() -> Box<Map> {
        Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the spawn table must load")
    }

    #[test]
    fn host_takes_slot_zero_and_the_first_ct_spawn() {
        let map = map();
        let session = Session::new(&map, "Host").expect("session");
        let host = session.player(0).expect("host in slot 0");
        assert!(host.is_host());
        assert_eq!(host.slot(), 0);
        assert_eq!(host.id(), 1);
        assert_eq!(host.name().as_str(), "Host");
        assert_eq!(host.team(), Team::Ct);
        assert_eq!(host.peer(), None);
        assert!(host.is_connected());
        assert!(host.is_alive());
        assert_eq!(host.spawn(), Vec3::ZERO);
        assert_eq!(host.health(), Health::new());
        assert_eq!(session.player_count(), 1);
        assert_eq!(session.event_count(), 0);
    }

    #[test]
    fn joins_balance_teams_and_cycle_the_spawns_of_that_team() {
        let map = map();
        let mut session = Session::new(&map, "Host").expect("session");
        let first = session.join(&map, 10, 0, "Ada").expect("join");
        assert_eq!(first.slot(), 1);
        assert_eq!(first.team(), Team::T);
        assert_eq!(first.spawn(), Vec3::new(-64.0, 0.0, 32.0));
        let second = session.join(&map, 11, 0, "Bob").expect("join");
        assert_eq!(second.slot(), 2);
        assert_eq!(second.team(), Team::Ct);
        // Second CT uses CT spawn 1, not the host's spawn 0.
        assert_eq!(second.spawn(), Vec3::new(64.0, 0.0, 0.0));
        // The third remote player goes to T (CT has 2 players now) and wraps
        // to T spawn 0 (only 1 T spawn).
        let third = session.join(&map, 12, 0, "Cid").expect("join");
        assert_eq!(third.team(), Team::T);
        assert_eq!(third.spawn(), Vec3::new(-64.0, 0.0, 32.0));
        // Existing teams did not change on the later joins.
        assert_eq!(session.player(1).expect("slot 1").team(), Team::T);
        assert_eq!(session.player(2).expect("slot 2").team(), Team::Ct);
        assert_eq!(session.team_count(Team::Ct), 2);
        assert_eq!(session.team_count(Team::T), 2);
    }

    #[test]
    fn requested_slot_is_honoured_then_a_free_slot_is_assigned() {
        let map = map();
        let mut session = Session::new(&map, "Host").expect("session");
        let requested = session.join(&map, 1, 4, "Ada").expect("join");
        assert_eq!(requested.slot(), 4);
        // The same request falls back to the first free remote slot.
        let fallback = session.join(&map, 2, 4, "Bob").expect("join");
        assert_eq!(fallback.slot(), 1);
        // Slot 0 is the host and is never assigned to a remote player.
        let host_request = session.join(&map, 3, 0, "Cid").expect("join");
        assert_eq!(host_request.slot(), 2);
        // Free slot 3 is preferred when 3 is requested.
        let free = session.join(&map, 4, 3, "Dan").expect("join");
        assert_eq!(free.slot(), 3);
    }

    #[test]
    fn duplicate_peer_and_invalid_names_are_refused() {
        let map = map();
        let mut session = Session::new(&map, "Host").expect("session");
        assert_eq!(
            Session::new(&map, "").err(),
            Some(SessionError::InvalidName),
            "an empty host name is refused"
        );
        assert_eq!(
            Session::new(&map, "Host\n").err(),
            Some(SessionError::InvalidName)
        );
        assert_eq!(session.join(&map, 7, 1, ""), Err(SessionError::InvalidName));
        assert_eq!(
            session.join(&map, 7, 1, "A\tB"),
            Err(SessionError::InvalidName)
        );
        assert_eq!(session.player_count(), 1);
        let _ = session.join(&map, 7, 1, "Ada").expect("join");
        assert_eq!(
            session.join(&map, 7, 2, "Bob"),
            Err(SessionError::DuplicatePeer)
        );
        assert_eq!(session.player_count(), 2);
    }

    #[test]
    fn leave_releases_the_slot_and_emits_the_announcements() {
        let map = map();
        let mut session = Session::new(&map, "Host").expect("session");
        let joined = session.join(&map, 5, 2, "Ada").expect("join");
        let event = session.pop_event().expect("joined event");
        assert_eq!(event.kind, SessionEventKind::Joined);
        assert_eq!(event.slot, 2);
        assert_eq!(event.id, joined.id());
        assert_eq!(event.name.as_str(), "Ada");
        assert_eq!(event.team, joined.team());
        assert_eq!(session.pop_event(), None);

        let left = session.leave(2).expect("leave");
        assert_eq!(left.id(), joined.id());
        assert!(!left.is_connected());
        assert_eq!(session.player(2), None);
        assert_eq!(session.player_by_id(joined.id()), None);
        assert_eq!(session.player_by_peer(5), None);
        assert_eq!(session.player_count(), 1);
        assert_eq!(session.free_remote_slots(), 9);
        let event = session.pop_event().expect("left event");
        assert_eq!(event.kind, SessionEventKind::Left);
        assert_eq!(event.slot, 2);
        assert_eq!(event.name.as_str(), "Ada");
        // The slot is reused with a new id; the old id never comes back.
        let again = session.join(&map, 6, 2, "Bob").expect("join");
        assert_eq!(again.slot(), 2);
        assert_ne!(again.id(), joined.id());
        assert_eq!(session.leave(2).map(SessionPlayer::id), Some(again.id()));
        assert_eq!(session.leave_peer(5), None);
    }

    #[test]
    fn host_cannot_leave_and_free_slots_report_a_clean_leave() {
        let map = map();
        let mut session = Session::new(&map, "Host").expect("session");
        assert_eq!(session.leave(0), None);
        assert_eq!(session.leave(1), None);
        assert_eq!(session.leave(200), None);
        assert!(session.player(0).is_some());
        assert_eq!(session.event_count(), 0);
    }

    #[test]
    fn event_queue_is_bounded_and_counts_drops() {
        let map = map();
        let mut session = Session::new(&map, "Host").expect("session");
        // 8 join/leave cycles give exactly the 16 announcements of the queue.
        for cycle in 0..8_u16 {
            let _ = session.join(&map, 20 + cycle, 1, "Player").expect("join");
            let _ = session.leave(1).expect("leave");
        }
        assert_eq!(session.events_dropped(), 0);
        assert_eq!(session.event_count(), SESSION_EVENT_CAPACITY);
        // Further announcements overflow the fixed queue and are counted.
        let _ = session.join(&map, 99, 9, "Extra").expect("join");
        let _ = session.leave(9).expect("leave");
        assert_eq!(session.events_dropped(), 2);
        assert_eq!(session.event_count(), SESSION_EVENT_CAPACITY);
        let mut popped = 0_usize;
        while session.pop_event().is_some() {
            popped += 1;
        }
        assert_eq!(popped, SESSION_EVENT_CAPACITY);
        assert_eq!(session.event_count(), 0);
    }

    #[test]
    fn queries_cover_slots_peers_ids_and_team_counts() {
        let map = map();
        let mut session = Session::new(&map, "Host").expect("session");
        let ada = session.join(&map, 3, 0, "Ada").expect("join");
        let bob = session.join(&map, 4, 0, "Bob").expect("join");
        assert_eq!(session.players().count(), 3);
        assert_eq!(session.player_by_id(ada.id()).copied(), Some(ada));
        assert_eq!(session.player_by_id(bob.id()).copied(), Some(bob));
        assert_eq!(session.player_by_id(999), None);
        assert_eq!(session.player_by_peer(4).copied(), Some(bob));
        assert_eq!(session.player_by_peer(0), None);
        assert_eq!(session.player(10), None);
        assert_eq!(session.player(255), None);
        assert_eq!(session.remote_count(), 2);
        assert_eq!(session.free_remote_slots(), 7);
        assert!(!session.is_full());
        assert_eq!(session.team_count(Team::Ct), 2);
        assert_eq!(session.team_count(Team::T), 1);
    }

    #[test]
    fn a_map_without_the_team_spawn_refuses_the_join() {
        let ct_only =
            Map::from_json_bytes(br#"{"nombre": "ct", "spawns_ct": [{"pos": [0, 0, 0]}]}"#)
                .expect("map");
        let mut session = Session::new(&ct_only, "Host").expect("host");
        // The next balanced team is T, which the map does not define.
        assert_eq!(
            session.join(&ct_only, 1, 1, "Ada"),
            Err(SessionError::NoSpawn)
        );
        assert_eq!(session.player_count(), 1);
        assert_eq!(
            Session::new(
                &Map::from_json_bytes(br#"{"nombre": "vacio"}"#).expect("map"),
                "Host"
            )
            .err(),
            Some(SessionError::NoSpawn)
        );
    }
}
