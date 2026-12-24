// Copyright (c) 2026 OpenStrike Project
// session_glue.rs is part of OpenStrike.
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

//! Glue between the ENet handshake of `13a-2` and the host [`Session`] of
//! `13b-1`.
//!
//! [`HostSession`] assigns and releases the ENet handshake player slots 1–9;
//! [`SessionGlue`] mirrors every accepted remote player into the pure
//! [`Session`] of `openstrike-core` and every departure back out. The glue
//! adds no second slot table: after each non-blocking `service` call the
//! accepted remote players of the handshake are compared with the session,
//! so the joining player gets the slot, team and spawn of the session and a
//! leaving player releases both the slot and the entity. A pending handshake
//! still occupies only the transient ENet slot and never a player slot.
//!
//! Join and leave announcements are queued by the session as [`SessionEvent`]
//! values and drained by the host loop with [`SessionGlue::pop_event`]; the
//! reliable event packet of `13d-1` is the wire format that broadcasts them.
//! The session token never enters a player, an event or the log.

use core::fmt;
use std::net::SocketAddr;

use openstrike_core::map::Map;
use openstrike_core::net::protocol::Token;
use openstrike_core::net::session::{
    Session, SessionError, SessionEvent, SessionPlayer, REMOTE_PLAYER_SLOTS,
};

use crate::handshake::HostSession;
use crate::transport::{TransportError, DEFAULT_PORT};

/// Why the glue could not create or service the session.
#[derive(Debug)]
pub enum GlueError {
    /// The handshake or the transport failed.
    Transport(TransportError),
    /// The session refused a join (full, bad name or missing spawn).
    Session(SessionError),
}

impl fmt::Display for GlueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(err) => write!(f, "session glue transport error: {err}"),
            Self::Session(err) => write!(f, "session glue error: {err}"),
        }
    }
}

impl std::error::Error for GlueError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(err) => Some(err),
            Self::Session(err) => Some(err),
        }
    }
}

impl From<TransportError> for GlueError {
    fn from(err: TransportError) -> Self {
        Self::Transport(err)
    }
}

impl From<SessionError> for GlueError {
    fn from(err: SessionError) -> Self {
        Self::Session(err)
    }
}

/// Host handshake plus the pure session state of `13b-1`.
pub struct SessionGlue {
    host: HostSession,
    session: Session,
    joins_synced: u32,
    leaves_synced: u32,
}

impl SessionGlue {
    /// Creates the host on UDP [`DEFAULT_PORT`] (27015) with the host player
    /// in slot 0.
    ///
    /// # Errors
    ///
    /// Returns [`GlueError::Transport`] when the port cannot be bound,
    /// [`GlueError::Session`] when the host name is invalid or the map has no
    /// CT spawn, and [`GlueError::Session`] with a full or missing-spawn
    /// refusal on later joins.
    pub fn new(token: Token, map: &Map, host_name: &str) -> Result<Self, GlueError> {
        Self::on_port(token, DEFAULT_PORT, map, host_name)
    }

    /// Creates the host on a configurable UDP port.
    ///
    /// # Errors
    ///
    /// Same conditions as [`Self::new`].
    pub fn on_port(token: Token, port: u16, map: &Map, host_name: &str) -> Result<Self, GlueError> {
        let session = Session::new(map, host_name)?;
        let host = HostSession::on_port(token, port)?;
        Ok(Self {
            host,
            session,
            joins_synced: 0,
            leaves_synced: 0,
        })
    }

    /// Takes over an already-bound [`HostSession`] from the multiplayer menu
    /// and mirrors any player accepted before the hand-off.
    ///
    /// # Errors
    ///
    /// Returns [`GlueError::Session`] when the host player cannot be created
    /// (invalid name or missing spawn) or an existing join is refused.
    pub fn from_host(host: HostSession, map: &Map, host_name: &str) -> Result<Self, GlueError> {
        let session = Session::new(map, host_name)?;
        let mut glue = Self {
            host,
            session,
            joins_synced: 0,
            leaves_synced: 0,
        };
        glue.sync(map)?;
        Ok(glue)
    }

    /// Local address the host listens on.
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.host.local_addr()
    }

    /// Borrows the underlying handshake host (log, counters, timeouts).
    #[must_use]
    pub fn host(&self) -> &HostSession {
        &self.host
    }

    /// Mutably borrows the underlying handshake host.
    #[must_use]
    pub fn host_mut(&mut self) -> &mut HostSession {
        &mut self.host
    }

    /// The pure session state (slots, players, teams, spawns).
    #[must_use]
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Joins mirrored from the handshake into the session.
    #[must_use]
    pub const fn joins_synced(&self) -> u32 {
        self.joins_synced
    }

    /// Leaves mirrored from the handshake into the session.
    #[must_use]
    pub const fn leaves_synced(&self) -> u32 {
        self.leaves_synced
    }

    /// Next queued join/leave announcement, oldest first.
    pub fn pop_event(&mut self) -> Option<SessionEvent> {
        self.session.pop_event()
    }

    /// Services the handshake once without blocking and mirrors every accepted
    /// or departed remote player into the session.
    ///
    /// # Errors
    ///
    /// Returns [`GlueError::Transport`] when the socket fails and
    /// [`GlueError::Session`] when a join is refused (for example a map
    /// without a spawn for the new team).
    pub fn service(&mut self, map: &Map, now_ms: u64) -> Result<(), GlueError> {
        self.host.service(now_ms)?;
        self.sync(map)
    }

    /// Mirrors accepted/departed peers after the caller drained
    /// [`HostSession::poll_match`].
    ///
    /// # Errors
    ///
    /// Returns [`GlueError::Session`] when a join is refused.
    pub fn sync_match(&mut self, map: &Map) -> Result<(), GlueError> {
        self.sync(map)
    }

    /// Looks up a player by slot, id or peer in the mirrored session.
    #[must_use]
    pub fn player(&self, slot: u8) -> Option<&SessionPlayer> {
        self.session.player(slot)
    }

    fn sync(&mut self, map: &Map) -> Result<(), GlueError> {
        let mut joins = 0_u32;
        let mut leaves = 0_u32;
        for slot_index in 0..REMOTE_PLAYER_SLOTS {
            let Ok(slot) = u8::try_from(slot_index + 1) else {
                continue;
            };
            let accepted = self.host.remote_player(slot);
            match accepted {
                Some(remote) => {
                    if self.slot_matches(slot, remote.peer.0) {
                        continue;
                    }
                    if self.session.player(slot).is_some() && self.session.leave(slot).is_some() {
                        leaves = leaves.saturating_add(1);
                    }
                    let peer = u16::try_from(remote.peer.0).unwrap_or(u16::MAX);
                    self.session.join(map, peer, slot, remote.name.as_str())?;
                    joins = joins.saturating_add(1);
                }
                None => {
                    if self.session.player(slot).is_some() && self.session.leave(slot).is_some() {
                        leaves = leaves.saturating_add(1);
                    }
                }
            }
        }
        self.joins_synced = self.joins_synced.saturating_add(joins);
        self.leaves_synced = self.leaves_synced.saturating_add(leaves);
        Ok(())
    }

    /// `true` when the session already holds the player behind `peer_index`
    /// in `slot`.
    fn slot_matches(&self, slot: u8, peer_index: usize) -> bool {
        let Some(player) = self.session.player(slot) else {
            return false;
        };
        let Ok(peer) = u16::try_from(peer_index) else {
            return false;
        };
        player.peer() == Some(peer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use std::thread;
    use std::time::{Duration, Instant};

    use openstrike_core::game::Team;
    use openstrike_core::net::protocol::Token;
    use openstrike_core::net::session::SessionEventKind;

    use crate::handshake::{ClientSession, ClientState, HANDSHAKE_TIMEOUT_MS};
    use crate::transport::Transport;

    const TEST_TOKEN: &[u8; 16] = b"SESSION_TOKEN_13";
    const TEST_TIMEOUT: Duration = Duration::from_secs(3);
    const MAP_JSON: &str = include_str!("../../../assets/maps/sala_prueba.json");

    fn token() -> Token {
        Token::from_bytes(*TEST_TOKEN)
    }

    fn map() -> Box<Map> {
        Map::from_json_bytes(MAP_JSON.as_bytes()).expect("the test room must load")
    }

    fn now_ms(start: &Instant) -> u64 {
        u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn connect_addr(glue: &SessionGlue) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], glue.local_addr().port()))
    }

    fn wait_until<F: FnMut() -> bool>(timeout: Duration, mut condition: F) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if condition() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn pump(glue: &mut SessionGlue, map: &Map, client: &mut ClientSession, start: &Instant) {
        let now = now_ms(start);
        glue.service(map, now).expect("glue service");
        client.service(now).expect("client service");
    }

    fn join_client(
        glue: &mut SessionGlue,
        map: &Map,
        client: &mut ClientSession,
        start: &Instant,
    ) -> u8 {
        let done = wait_until(TEST_TIMEOUT, || {
            pump(glue, map, client, start);
            matches!(client.state(), ClientState::Accepted { .. })
        });
        assert!(
            done,
            "client must be accepted; host log: {:?}",
            glue.host().log()
        );
        // One more service pass lets the glue mirror the accepted player.
        pump(glue, map, client, start);
        match client.state() {
            ClientState::Accepted { slot, .. } => slot,
            other => panic!("expected Accepted, got {other:?}"),
        }
    }

    #[test]
    fn accepted_client_joins_the_session_with_team_and_spawn() {
        let map = map();
        let start = Instant::now();
        let mut glue = SessionGlue::on_port(token(), 0, &map, "Host").expect("glue");
        assert_eq!(glue.session().player_count(), 1);
        let host = glue.player(0).expect("host in slot 0");
        assert!(host.is_host());
        assert_eq!(host.peer(), None);
        assert_eq!(host.spawn(), map.spawn_ct(0));

        let mut client = ClientSession::connect(token(), "Ada", 1, connect_addr(&glue), 0)
            .expect("client connect");
        let slot = join_client(&mut glue, &map, &mut client, &start);
        assert_eq!(slot, 1);
        assert_eq!(glue.session().player_count(), 2);
        let player = *glue.player(slot).expect("slot 1 in session");
        assert_eq!(player.name().as_str(), "Ada");
        assert_eq!(player.team(), Team::T);
        assert_eq!(player.spawn(), map.spawn_t(0));
        assert_eq!(glue.joins_synced(), 1);

        let event = glue.pop_event().expect("joined announcement");
        assert_eq!(event.kind, SessionEventKind::Joined);
        assert_eq!(event.slot, 1);
        assert_eq!(event.name.as_str(), "Ada");
        assert_eq!(event.team, Team::T);
        assert_eq!(event.id, player.id());
    }

    #[test]
    fn pending_handshake_uses_only_the_transient_slot() {
        let map = map();
        let start = Instant::now();
        let mut glue = SessionGlue::on_port(token(), 0, &map, "Host").expect("glue");
        let mut raw = Transport::bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("raw bind");
        raw.connect(connect_addr(&glue)).expect("raw connect");
        let pending = wait_until(TEST_TIMEOUT, || {
            let now = now_ms(&start);
            glue.service(&map, now).expect("glue service");
            let _ = raw.service().expect("raw service");
            glue.host().pending_count() == 1
        });
        assert!(pending, "the host must see the pending handshake");
        assert_eq!(glue.session().player_count(), 1);
        assert_eq!(glue.session().remote_count(), 0);
        assert_eq!(glue.session().free_remote_slots(), 9);
        assert_eq!(glue.session().event_count(), 0);

        // The pending handshake expires without ever taking a player slot.
        glue.service(&map, now_ms(&start) + HANDSHAKE_TIMEOUT_MS + 1)
            .expect("timeout sweep");
        assert_eq!(glue.host().pending_count(), 0);
        assert_eq!(glue.session().player_count(), 1);
        assert_eq!(glue.session().event_count(), 0);
    }

    #[test]
    fn disconnect_leaves_the_session_and_frees_the_slot() {
        let map = map();
        let start = Instant::now();
        let mut glue = SessionGlue::on_port(token(), 0, &map, "Host").expect("glue");
        let mut first = ClientSession::connect(token(), "Ada", 2, connect_addr(&glue), 0)
            .expect("client connect");
        assert_eq!(join_client(&mut glue, &map, &mut first, &start), 2);
        while glue.pop_event().is_some() {}

        first.disconnect(now_ms(&start)).expect("disconnect");
        let released = wait_until(TEST_TIMEOUT, || {
            pump(&mut glue, &map, &mut first, &start);
            glue.player(2).is_none()
        });
        assert!(
            released,
            "the disconnect must release the session slot; log: {:?}",
            glue.host().log()
        );
        assert_eq!(glue.session().player_count(), 1);
        assert_eq!(glue.leaves_synced(), 1);
        let event = glue.pop_event().expect("left announcement");
        assert_eq!(event.kind, SessionEventKind::Left);
        assert_eq!(event.slot, 2);
        assert_eq!(event.name.as_str(), "Ada");

        // Another client can take the released slot.
        let mut second = ClientSession::connect(token(), "Bob", 2, connect_addr(&glue), 0)
            .expect("client connect");
        assert_eq!(join_client(&mut glue, &map, &mut second, &start), 2);
        assert_eq!(glue.player(2).expect("new player").name().as_str(), "Bob");
    }

    #[test]
    fn ten_real_players_are_the_limit_and_the_host_keeps_serving() {
        let map = map();
        let start = Instant::now();
        let mut glue = SessionGlue::on_port(token(), 0, &map, "Host").expect("glue");
        let mut clients: [Option<ClientSession>; 9] = std::array::from_fn(|_| None);
        for (index, client_slot) in clients.iter_mut().enumerate() {
            let name = format!("Player{}", index + 1);
            let requested = u8::try_from(index + 1).unwrap_or(1);
            let mut client =
                ClientSession::connect(token(), &name, requested, connect_addr(&glue), 0)
                    .expect("client connect");
            let slot = join_client(&mut glue, &map, &mut client, &start);
            assert_eq!(slot, requested);
            *client_slot = Some(client);
        }
        assert_eq!(glue.session().player_count(), 10);
        assert!(glue.session().is_full());
        assert_eq!(glue.session().free_remote_slots(), 0);

        let mut extra = ClientSession::connect(token(), "Extra", 1, connect_addr(&glue), 0)
            .expect("client connect");
        let rejected = wait_until(TEST_TIMEOUT, || {
            pump(&mut glue, &map, &mut extra, &start);
            matches!(extra.state(), ClientState::Rejected { .. })
        });
        assert!(rejected, "the 11th player must be rejected");
        assert_eq!(glue.session().player_count(), 10);
        assert_eq!(glue.host().counters().rejected_full, 1);
        // No player was ever assigned a slot above 9.
        for player in glue.session().players() {
            assert!(player.slot() < 10);
        }
        // The host still answers after the rejection.
        glue.service(&map, now_ms(&start)).expect("host alive");
        assert_eq!(glue.session().player_count(), 10);
    }
}
