// Copyright (c) 2026 OpenStrike Project
// handshake.rs is part of OpenStrike.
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

//! Host, peers and the `PKT_CONEXION` handshake (`13a-2`).
//!
//! [`HostSession`] owns the listening ENet host (peer limit 10, channel limit
//! 2, UDP 27015 by default) and a second client host for the local player; the
//! local client never connects to its own host over loopback. The 10 ENet
//! peers are 9 remote player slots plus one transient slot; a pending
//! handshake does not occupy a player slot until it is accepted.
//!
//! [`ClientSession`] connects a remote player, sends the 52 B `PKT_CONEXION`
//! request on channel 0 and records the host reply. Every `service` call is
//! non-blocking (ENet timeout 0) and takes the current time in milliseconds
//! from the caller, so the five-second connect/handshake timeouts and the
//! three-second orderly disconnect are driven without sleeping.
//!
//! The token is compared in constant time and never written to the internal
//! [`ConnectionLog`] (`D-19`).

use core::fmt::Write as _;
use std::fmt;
use std::net::SocketAddr;

use openstrike_core::fixed::FixedStr;
use openstrike_core::net::protocol::{
    ConnectionReply, ConnectionRequest, ConnectionStatus, PacketType, Token, CONNECTION_REPLY_SIZE,
    CONNECTION_REQUEST_SIZE, NAME_MAX_LEN, PROTOCOL_VERSION,
};

use crate::transport::{
    NetEvent, PeerId, Transport, TransportError, TransportEvent, CHANNEL_RELIABLE, DEFAULT_PORT,
    PEER_LIMIT,
};

/// Largest application packet copied by the match poll path (325 B snapshot).
pub const MATCH_PACKET_MAX: usize = 512;

/// One validated packet copied out of the transport receive buffer.
///
/// The copy is fixed size so the match loop can handle a packet while mutating
/// its own state (the transport buffer is borrowed by `poll`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchPacket {
    /// Sender peer.
    pub peer: PeerId,
    /// Validated packet type.
    pub kind: PacketType,
    /// ENet channel the packet arrived on.
    pub channel: u8,
    /// Payload length in bytes.
    pub len: usize,
    data: [u8; MATCH_PACKET_MAX],
}

impl MatchPacket {
    /// An empty packet placeholder.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            peer: PeerId(0),
            kind: PacketType::Event,
            channel: 0,
            len: 0,
            data: [0; MATCH_PACKET_MAX],
        }
    }

    /// Copies a validated payload into a new packet, or `None` if too large.
    #[must_use]
    pub fn copy(peer: PeerId, kind: PacketType, channel: u8, payload: &[u8]) -> Option<Self> {
        let len = payload.len();
        if len > MATCH_PACKET_MAX {
            return None;
        }
        let mut packet = Self::empty();
        packet.peer = peer;
        packet.kind = kind;
        packet.channel = channel;
        packet.len = len;
        let dst = packet.data.get_mut(..len)?;
        dst.copy_from_slice(payload);
        Some(packet)
    }

    /// The valid payload bytes, including the leading type byte.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        self.data.get(..self.len).unwrap_or(&[])
    }
}

/// Time a client waits for the connect event or the handshake reply.
pub const HANDSHAKE_TIMEOUT_MS: u64 = 5000;

/// Time a client waits for the ENet connect event.
pub const CONNECT_TIMEOUT_MS: u64 = 5000;

/// Time an orderly disconnect waits before the peer is reset.
pub const DISCONNECT_TIMEOUT_MS: u64 = 3000;

/// Player slot of the host itself (`05_CONEXION_NAT_RECONEXION.md` §1).
pub const HOST_SLOT: u8 = 0;

/// Remote player slots: 10 real players minus the host slot.
pub const REMOTE_PLAYER_SLOTS: usize = 9;

/// ENet peers reserved as transient slots: `PEER_LIMIT - 9` = 1.
pub const TRANSIENT_PEER_SLOTS: usize = PEER_LIMIT - REMOTE_PLAYER_SLOTS;

/// Longest line kept in a [`ConnectionLog`].
pub const LOG_LINE_MAX: usize = 96;

/// Number of lines kept in a [`ConnectionLog`].
pub const LOG_CAPACITY: usize = 32;

/// A fixed ring of log lines: no heap allocation, no token content.
#[derive(Clone, Debug)]
pub struct ConnectionLog {
    lines: [FixedStr<LOG_LINE_MAX>; LOG_CAPACITY],
    len: usize,
    head: usize,
}

impl ConnectionLog {
    /// Creates an empty log.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            lines: [FixedStr::new(); LOG_CAPACITY],
            len: 0,
            head: 0,
        }
    }

    /// Number of stored lines.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// `true` when no line is stored.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Removes every line.
    pub const fn clear(&mut self) {
        self.len = 0;
        self.head = 0;
    }

    /// Appends one line, overwriting the oldest when the ring is full.
    pub fn push(&mut self, line: &str) {
        let mut entry = FixedStr::<LOG_LINE_MAX>::new();
        let _ = entry.push_str(line);
        if self.len < LOG_CAPACITY {
            let index = (self.head + self.len) % LOG_CAPACITY;
            self.lines[index] = entry;
            self.len += 1;
        } else {
            self.lines[self.head] = entry;
            self.head = (self.head + 1) % LOG_CAPACITY;
        }
    }

    /// Line at `index`, counted from the oldest; `None` when out of range.
    #[must_use]
    pub fn line(&self, index: usize) -> Option<&str> {
        if index >= self.len {
            return None;
        }
        let slot = (self.head + index) % LOG_CAPACITY;
        self.lines.get(slot).map(FixedStr::as_str)
    }

    /// `true` when any stored line contains `needle`.
    #[must_use]
    pub fn contains(&self, needle: &str) -> bool {
        (0..self.len).any(|index| self.line(index).is_some_and(|line| line.contains(needle)))
    }
}

impl Default for ConnectionLog {
    fn default() -> Self {
        Self::new()
    }
}

/// Writes formatted text into a [`FixedStr`] without touching the heap.
struct FixedWriter<'a, const N: usize>(&'a mut FixedStr<N>);

impl<const N: usize> fmt::Write for FixedWriter<'_, N> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let _ = self.0.push_str(text);
        Ok(())
    }
}

/// Why a client session could not be created.
#[derive(Debug)]
pub enum HandshakeError {
    /// The socket, host or connect call failed.
    Transport(TransportError),
    /// The player name was empty, too long after validation or had control
    /// characters.
    InvalidName,
}

impl fmt::Display for HandshakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HandshakeError::Transport(err) => write!(f, "handshake transport error: {err}"),
            HandshakeError::InvalidName => f.write_str("invalid player name"),
        }
    }
}

impl std::error::Error for HandshakeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            HandshakeError::Transport(err) => Some(err),
            HandshakeError::InvalidName => None,
        }
    }
}

impl From<TransportError> for HandshakeError {
    fn from(err: TransportError) -> Self {
        HandshakeError::Transport(err)
    }
}

/// Counters of the host handshake (no per-tick data, only connection events).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HandshakeCounters {
    /// Handshakes accepted.
    pub accepted: u32,
    /// Requests rejected for an incompatible protocol version.
    pub rejected_version: u32,
    /// Requests rejected for a wrong token.
    pub rejected_token: u32,
    /// Requests rejected because all remote player slots were taken.
    pub rejected_full: u32,
    /// Requests rejected for an invalid name.
    pub rejected_name: u32,
    /// Pending handshakes that expired after five seconds.
    pub timed_out: u32,
    /// Packets discarded (wrong channel, size or packet type).
    pub discarded: u32,
    /// Disconnect events processed.
    pub disconnected: u32,
}

/// One accepted remote player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemotePlayer {
    /// ENet peer index of the player.
    pub peer: PeerId,
    /// Player slot, 1 through 9 (slot 0 is the host).
    pub slot: u8,
    /// Validated player name.
    pub name: FixedStr<NAME_MAX_LEN>,
}

/// Handshake phase of one ENet peer inside the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PeerPhase {
    /// Connected at the transport level, waiting for `PKT_CONEXION`.
    Pending,
    /// Accepted into a remote player slot.
    Accepted,
    /// Rejected; waiting for ENet to finish the disconnect.
    Rejected,
}

#[derive(Clone, Copy, Debug)]
struct PeerEntry {
    active: bool,
    phase: PeerPhase,
    slot: u8,
    deadline_ms: u64,
}

impl PeerEntry {
    const fn empty() -> Self {
        Self {
            active: false,
            phase: PeerPhase::Rejected,
            slot: 0,
            deadline_ms: 0,
        }
    }
}

/// The listening host of one session.
pub struct HostSession {
    server: Transport,
    client: Transport,
    token: Token,
    peers: [PeerEntry; PEER_LIMIT],
    players: [Option<RemotePlayer>; REMOTE_PLAYER_SLOTS],
    log: ConnectionLog,
    counters: HandshakeCounters,
}

impl HostSession {
    /// Creates the host on UDP [`DEFAULT_PORT`] (27015) with a local client
    /// host that is not connected to it.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Bind`] or [`TransportError::Host`] when the
    /// port cannot be bound or ENet rejects the host.
    pub fn new(token: Token) -> Result<Self, TransportError> {
        Self::on_port(token, DEFAULT_PORT)
    }

    /// Creates the host on a configurable UDP port.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Bind`] or [`TransportError::Host`] when the
    /// port cannot be bound or ENet rejects the host.
    pub fn on_port(token: Token, port: u16) -> Result<Self, TransportError> {
        let server = Transport::bind(SocketAddr::from(([0, 0, 0, 0], port)))?;
        // The client host of the local player exists but is never connected
        // to `server` (it does not connect to itself over loopback).
        let client = Transport::bind(SocketAddr::from(([0, 0, 0, 0], 0)))?;
        Ok(Self {
            server,
            client,
            token,
            peers: [PeerEntry::empty(); PEER_LIMIT],
            players: [None; REMOTE_PLAYER_SLOTS],
            log: ConnectionLog::new(),
            counters: HandshakeCounters::default(),
        })
    }

    /// Local address the host listens on.
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.server.local_addr()
    }

    /// Local address of the host's own client host.
    #[must_use]
    pub fn local_client_addr(&self) -> SocketAddr {
        self.client.local_addr()
    }

    /// Number of connected ENet peers in the host's local client (must stay 0
    /// until the local player joins another host).
    #[must_use]
    pub fn local_client_connected_peers(&mut self) -> usize {
        self.client.connected_peer_count()
    }

    /// Internal connection log (never contains the token).
    #[must_use]
    pub fn log(&self) -> &ConnectionLog {
        &self.log
    }

    /// Handshake counters.
    #[must_use]
    pub const fn counters(&self) -> HandshakeCounters {
        self.counters
    }

    /// Number of accepted remote players (the transient slot never counts).
    #[must_use]
    pub fn player_count(&self) -> usize {
        self.players.iter().filter(|slot| slot.is_some()).count()
    }

    /// Number of connected peers still in the handshake (transient state).
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.peers
            .iter()
            .filter(|entry| entry.active && entry.phase == PeerPhase::Pending)
            .count()
    }

    /// Accepted player in `slot` (1 through 9); `None` when free or the host
    /// slot 0 is requested.
    #[must_use]
    pub fn remote_player(&self, slot: u8) -> Option<RemotePlayer> {
        let index = usize::from(slot.checked_sub(1)?);
        self.players.get(index).copied().flatten()
    }

    /// Round-trip time of the player in `slot`, in milliseconds.
    pub fn round_trip_ms(&mut self, slot: u8) -> Option<u32> {
        let peer = self.remote_player(slot)?.peer;
        self.server.round_trip_ms(peer)
    }

    /// Services the host once without blocking and checks handshake timeouts.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Service`] when the socket reports an error.
    pub fn service(&mut self, now_ms: u64) -> Result<(), TransportError> {
        while let Some(event) = self.server.service()? {
            match event {
                TransportEvent::Connect { peer } => self.on_connect(peer, now_ms),
                TransportEvent::Disconnect { peer } => self.on_disconnect(peer),
                TransportEvent::Receive {
                    peer,
                    channel,
                    len,
                    payload,
                } => self.on_receive(peer, channel, len, &payload)?,
            }
        }
        self.expire_pending(now_ms);
        Ok(())
    }

    /// Services the host match path once without blocking: handshakes are
    /// processed by the existing state machine and validated `PKT_INPUT` /
    /// `PKT_EVENTO` packets from accepted peers are returned copied in a
    /// [`MatchPacket`].
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Service`] when the socket reports an error.
    pub fn poll_match(&mut self, now_ms: u64) -> Result<Option<MatchPacket>, TransportError> {
        enum Action {
            Connected(PeerId),
            Disconnected(PeerId),
            Received,
            MessageTooLarge,
            None,
        }
        loop {
            let mut packet = MatchPacket::empty();
            let action = match self.server.poll()? {
                Some(NetEvent::Connected { peer }) => Action::Connected(peer),
                Some(NetEvent::Disconnected { peer }) => Action::Disconnected(peer),
                Some(NetEvent::Receive {
                    peer,
                    kind,
                    channel,
                    payload,
                }) => match MatchPacket::copy(peer, kind, channel, payload) {
                    Some(copied) => {
                        packet = copied;
                        Action::Received
                    }
                    None => Action::MessageTooLarge,
                },
                None => Action::None,
            };
            match action {
                Action::None => {
                    self.expire_pending(now_ms);
                    return Ok(None);
                }
                Action::MessageTooLarge => {
                    self.counters.discarded = self.counters.discarded.saturating_add(1);
                }
                Action::Connected(peer) => self.on_connect(peer, now_ms),
                Action::Disconnected(peer) => self.on_disconnect(peer),
                Action::Received => {
                    let phase = self
                        .peers
                        .get(packet.peer.0)
                        .filter(|entry| entry.active)
                        .map(|entry| entry.phase);
                    match phase {
                        Some(PeerPhase::Pending) => {
                            self.on_receive(
                                packet.peer,
                                packet.channel,
                                packet.len,
                                packet.payload(),
                            )?;
                        }
                        Some(PeerPhase::Accepted)
                            if matches!(packet.kind, PacketType::Input | PacketType::Event) =>
                        {
                            return Ok(Some(packet));
                        }
                        _ => {
                            self.counters.discarded = self.counters.discarded.saturating_add(1);
                        }
                    }
                }
            }
        }
    }

    /// Queues a reliable channel-0 packet to an accepted peer.
    ///
    /// # Errors
    ///
    /// Forwards the validation and send errors of [`Transport::send_reliable`].
    pub fn send_reliable(
        &mut self,
        peer: PeerId,
        kind: PacketType,
        data: &[u8],
    ) -> Result<(), TransportError> {
        self.server.send_reliable(peer, kind, data)
    }

    /// Queues an unreliable sequenced channel-1 packet to an accepted peer.
    ///
    /// # Errors
    ///
    /// Forwards the validation and send errors of [`Transport::send_realtime`].
    pub fn send_realtime(
        &mut self,
        peer: PeerId,
        kind: PacketType,
        data: &[u8],
    ) -> Result<(), TransportError> {
        self.server.send_realtime(peer, kind, data)
    }

    /// Flushes every queued outgoing packet.
    pub fn flush(&mut self) {
        self.server.flush();
    }

    /// Transport counters when the `net-stats` feature is on.
    #[cfg(feature = "net-stats")]
    #[must_use]
    pub const fn stats(&self) -> crate::stats::NetStats {
        self.server.stats()
    }

    /// Closes the transport bytes/s window when `net-stats` is on.
    #[cfg(feature = "net-stats")]
    pub fn sample_stats(&mut self, now_ms: u64) {
        self.server.sample_stats(now_ms);
    }

    fn on_connect(&mut self, peer: PeerId, now_ms: u64) {
        if let Some(entry) = self.peers.get_mut(peer.0) {
            *entry = PeerEntry {
                active: true,
                phase: PeerPhase::Pending,
                slot: 0,
                deadline_ms: now_ms.saturating_add(HANDSHAKE_TIMEOUT_MS),
            };
        }
        self.log_peer(peer, "connected; handshake pending");
    }

    fn on_disconnect(&mut self, peer: PeerId) {
        let entry = self.peers.get(peer.0).copied();
        if let Some(entry) = entry {
            if entry.active {
                if entry.phase == PeerPhase::Accepted {
                    self.release_player_slot(entry.slot);
                    self.log_peer_slot(peer, entry.slot, "disconnected; slot released");
                } else {
                    self.log_peer(peer, "disconnected; transient slot freed");
                }
                self.counters.disconnected = self.counters.disconnected.saturating_add(1);
            }
        }
        if let Some(slot) = self.peers.get_mut(peer.0) {
            slot.active = false;
            slot.phase = PeerPhase::Rejected;
            slot.slot = 0;
        }
    }

    fn release_player_slot(&mut self, player_slot: u8) {
        let index = player_slot.saturating_sub(1);
        if let Some(slot) = self.players.get_mut(usize::from(index)) {
            *slot = None;
        }
    }

    fn on_receive(
        &mut self,
        peer: PeerId,
        channel: u8,
        len: usize,
        payload: &[u8],
    ) -> Result<(), TransportError> {
        let pending = self
            .peers
            .get(peer.0)
            .is_some_and(|entry| entry.active && entry.phase == PeerPhase::Pending);
        if !pending {
            self.counters.discarded = self.counters.discarded.saturating_add(1);
            return Ok(());
        }
        if channel != CHANNEL_RELIABLE || len != CONNECTION_REQUEST_SIZE {
            self.counters.discarded = self.counters.discarded.saturating_add(1);
            self.log_peer(peer, "packet discarded (channel or size)");
            return Ok(());
        }
        let Some(data) = payload.get(..len) else {
            self.counters.discarded = self.counters.discarded.saturating_add(1);
            return Ok(());
        };
        let request = match ConnectionRequest::decode(data) {
            Ok(request) => request,
            Err(openstrike_core::net::protocol::WireError::InvalidName) => {
                return self.reject(peer, ConnectionStatus::InvalidName);
            }
            Err(_) => {
                self.counters.discarded = self.counters.discarded.saturating_add(1);
                self.log_peer(peer, "malformed request discarded");
                return Ok(());
            }
        };
        if request.version != PROTOCOL_VERSION {
            return self.reject(peer, ConnectionStatus::VersionIncompatible);
        }
        // The token is checked before any player slot is assigned.
        if !request.token.constant_time_eq(self.token) {
            return self.reject(peer, ConnectionStatus::TokenInvalid);
        }
        let Some(slot) = self.assign_slot(request.requested_slot) else {
            return self.reject(peer, ConnectionStatus::HostFull);
        };
        if let Some(entry) = self.players.get_mut(usize::from(slot.saturating_sub(1))) {
            *entry = Some(RemotePlayer {
                peer,
                slot,
                name: request.name,
            });
        }
        if let Some(entry) = self.peers.get_mut(peer.0) {
            entry.phase = PeerPhase::Accepted;
            entry.slot = slot;
        }
        self.counters.accepted = self.counters.accepted.saturating_add(1);
        self.log_peer_slot(peer, slot, "accepted");
        self.send_reply(peer, ConnectionStatus::Accepted, slot)
    }

    fn assign_slot(&self, requested: u8) -> Option<u8> {
        let range = 1..=u8::try_from(REMOTE_PLAYER_SLOTS).unwrap_or(u8::MAX);
        if range.contains(&requested) && self.remote_player(requested).is_none() {
            return Some(requested);
        }
        range
            .into_iter()
            .find(|&slot| self.remote_player(slot).is_none())
    }

    fn reject(&mut self, peer: PeerId, status: ConnectionStatus) -> Result<(), TransportError> {
        if let Some(entry) = self.peers.get_mut(peer.0) {
            entry.phase = PeerPhase::Rejected;
            entry.slot = 0;
        }
        match status {
            ConnectionStatus::VersionIncompatible => {
                self.counters.rejected_version = self.counters.rejected_version.saturating_add(1);
            }
            ConnectionStatus::TokenInvalid => {
                self.counters.rejected_token = self.counters.rejected_token.saturating_add(1);
            }
            ConnectionStatus::HostFull => {
                self.counters.rejected_full = self.counters.rejected_full.saturating_add(1);
            }
            ConnectionStatus::InvalidName => {
                self.counters.rejected_name = self.counters.rejected_name.saturating_add(1);
            }
            ConnectionStatus::Accepted | ConnectionStatus::Timeout => {}
        }
        self.log_peer(peer, rejection_text(status));
        // Reply first, then request an orderly disconnect once it is sent.
        if self.send_reply(peer, status, 0).is_err() {
            self.counters.discarded = self.counters.discarded.saturating_add(1);
        }
        let _ = self.server.disconnect_later(peer);
        Ok(())
    }

    fn send_reply(
        &mut self,
        peer: PeerId,
        status: ConnectionStatus,
        assigned_slot: u8,
    ) -> Result<(), TransportError> {
        let reply = ConnectionReply::new(status, assigned_slot);
        let mut buffer = [0_u8; CONNECTION_REPLY_SIZE];
        let Ok(len) = reply.encode_into(&mut buffer) else {
            return Ok(());
        };
        self.server.send_reliable(
            peer,
            PacketType::Connection,
            buffer.get(..len).unwrap_or(&[]),
        )
    }

    fn expire_pending(&mut self, now_ms: u64) {
        for index in 0..PEER_LIMIT {
            let expired = self.peers.get(index).is_some_and(|entry| {
                entry.active && entry.phase == PeerPhase::Pending && entry.deadline_ms <= now_ms
            });
            if !expired {
                continue;
            }
            let peer = PeerId(index);
            let _ = self.server.disconnect_now(peer);
            if let Some(entry) = self.peers.get_mut(index) {
                entry.active = false;
                entry.phase = PeerPhase::Rejected;
                entry.slot = 0;
            }
            self.counters.timed_out = self.counters.timed_out.saturating_add(1);
            self.log_peer(peer, "handshake timeout; peer reset");
        }
    }

    fn log_peer(&mut self, peer: PeerId, action: &str) {
        let mut line = FixedStr::<LOG_LINE_MAX>::new();
        let _ = write!(FixedWriter(&mut line), "peer {} {action}", peer.0);
        self.log.push(line.as_str());
    }

    fn log_peer_slot(&mut self, peer: PeerId, slot: u8, action: &str) {
        let mut line = FixedStr::<LOG_LINE_MAX>::new();
        let _ = write!(
            FixedWriter(&mut line),
            "peer {} slot {slot} {action}",
            peer.0
        );
        self.log.push(line.as_str());
    }
}

/// State of one [`ClientSession`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientState {
    /// Created; connect not started.
    Idle,
    /// Waiting for the ENet connect event.
    Connecting {
        /// Time in milliseconds when the attempt expires.
        deadline_ms: u64,
    },
    /// Connected; waiting for the host reply.
    Handshaking {
        /// Time in milliseconds when the handshake expires.
        deadline_ms: u64,
    },
    /// Accepted in a player slot.
    Accepted {
        /// ENet peer index.
        peer: PeerId,
        /// Player slot assigned by the host.
        slot: u8,
    },
    /// The host rejected the request.
    Rejected {
        /// ENet peer index.
        peer: PeerId,
        /// Reason sent by the host.
        status: ConnectionStatus,
    },
    /// No connect event or no handshake reply within five seconds.
    TimedOut,
    /// Orderly disconnect completed or the peer was reset after three seconds.
    Disconnected,
}

/// One remote client of a session.
pub struct ClientSession {
    transport: Transport,
    request: ConnectionRequest,
    peer: Option<PeerId>,
    state: ClientState,
    disconnect_deadline_ms: Option<u64>,
    log: ConnectionLog,
    discarded: u32,
}

impl ClientSession {
    /// Binds an ephemeral UDP port and starts the ENet connection to
    /// `server_addr`.
    ///
    /// # Errors
    ///
    /// Returns [`HandshakeError::InvalidName`] when the name is empty or has
    /// control characters, and [`HandshakeError::Transport`] on a socket or
    /// ENet failure.
    pub fn connect(
        token: Token,
        name: &str,
        requested_slot: u8,
        server_addr: SocketAddr,
        now_ms: u64,
    ) -> Result<Self, HandshakeError> {
        let request = ConnectionRequest::new(PROTOCOL_VERSION, token, requested_slot, name)
            .map_err(|_| HandshakeError::InvalidName)?;
        let mut transport = Transport::bind(SocketAddr::from(([0, 0, 0, 0], 0)))?;
        let peer = transport.connect(server_addr)?;
        Ok(Self {
            transport,
            request,
            peer: Some(peer),
            state: ClientState::Connecting {
                deadline_ms: now_ms.saturating_add(CONNECT_TIMEOUT_MS),
            },
            disconnect_deadline_ms: None,
            log: ConnectionLog::new(),
            discarded: 0,
        })
    }

    /// Packets discarded by the match poll path (unexpected type or channel).
    #[must_use]
    pub const fn discarded(&self) -> u32 {
        self.discarded
    }

    /// Current handshake state.
    #[must_use]
    pub const fn state(&self) -> ClientState {
        self.state
    }

    /// Local UDP address of the client socket.
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.transport.local_addr()
    }

    /// Internal connection log (never contains the token).
    #[must_use]
    pub fn log(&self) -> &ConnectionLog {
        &self.log
    }

    /// Services the client once without blocking and checks its timeouts.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Service`] when the socket reports an error.
    pub fn service(&mut self, now_ms: u64) -> Result<(), TransportError> {
        while let Some(event) = self.transport.service()? {
            match event {
                TransportEvent::Connect { peer } => self.on_connect(peer, now_ms)?,
                TransportEvent::Disconnect { peer } => self.on_disconnect(peer),
                TransportEvent::Receive {
                    peer,
                    channel,
                    len,
                    payload,
                } => self.on_receive(peer, channel, len, &payload),
            }
        }
        self.check_timeouts(now_ms);
        Ok(())
    }

    /// Services the client once without blocking, runs the `PKT_CONEXION`
    /// handshake on the transport poll path and, once accepted, returns
    /// validated `PKT_SNAPSHOT` / `PKT_EVENTO` packets copied into a
    /// [`MatchPacket`]. Unexpected packets are discarded and counted.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Service`] when the socket reports an error.
    pub fn poll_match(&mut self, now_ms: u64) -> Result<Option<MatchPacket>, TransportError> {
        enum Action {
            Connected(PeerId),
            Disconnected(PeerId),
            Received,
            MessageTooLarge,
            None,
        }
        loop {
            let mut packet = MatchPacket::empty();
            let action = match self.transport.poll()? {
                Some(NetEvent::Connected { peer }) => Action::Connected(peer),
                Some(NetEvent::Disconnected { peer }) => Action::Disconnected(peer),
                Some(NetEvent::Receive {
                    peer,
                    kind,
                    channel,
                    payload,
                }) => match MatchPacket::copy(peer, kind, channel, payload) {
                    Some(copied) => {
                        packet = copied;
                        Action::Received
                    }
                    None => Action::MessageTooLarge,
                },
                None => Action::None,
            };
            let accepted = matches!(self.state, ClientState::Accepted { .. });
            match action {
                Action::None => {
                    self.check_timeouts(now_ms);
                    return Ok(None);
                }
                Action::MessageTooLarge => {
                    self.discarded = self.discarded.saturating_add(1);
                }
                Action::Connected(peer) => self.on_match_connect(peer, now_ms)?,
                Action::Disconnected(peer) => self.on_disconnect(peer),
                Action::Received => {
                    if accepted {
                        if matches!(packet.kind, PacketType::Snapshot | PacketType::Event) {
                            return Ok(Some(packet));
                        }
                        self.discarded = self.discarded.saturating_add(1);
                    } else {
                        self.on_match_handshake_packet(
                            packet.peer,
                            packet.channel,
                            packet.len,
                            packet.payload(),
                        );
                    }
                }
            }
        }
    }

    /// Queues a reliable channel-0 packet to the connected host.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::UnknownPeer`] before the handshake is
    /// accepted, or forwards the send errors of [`Transport::send_reliable`].
    pub fn send_reliable(&mut self, kind: PacketType, data: &[u8]) -> Result<(), TransportError> {
        let Some(peer) = self
            .peer
            .filter(|_| matches!(self.state, ClientState::Accepted { .. }))
        else {
            return Err(TransportError::UnknownPeer(PeerId(0)));
        };
        self.transport.send_reliable(peer, kind, data)
    }

    /// Queues an unreliable sequenced channel-1 packet to the connected host.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::UnknownPeer`] before the handshake is
    /// accepted, or forwards the send errors of [`Transport::send_realtime`].
    pub fn send_realtime(&mut self, kind: PacketType, data: &[u8]) -> Result<(), TransportError> {
        let Some(peer) = self
            .peer
            .filter(|_| matches!(self.state, ClientState::Accepted { .. }))
        else {
            return Err(TransportError::UnknownPeer(PeerId(0)));
        };
        self.transport.send_realtime(peer, kind, data)
    }

    /// Flushes every queued outgoing packet.
    pub fn flush(&mut self) {
        self.transport.flush();
    }

    /// Transport counters when the `net-stats` feature is on.
    #[cfg(feature = "net-stats")]
    #[must_use]
    pub const fn stats(&self) -> crate::stats::NetStats {
        self.transport.stats()
    }

    /// Closes the transport bytes/s window when `net-stats` is on.
    #[cfg(feature = "net-stats")]
    pub fn sample_stats(&mut self, now_ms: u64) {
        self.transport.sample_stats(now_ms);
    }

    fn on_match_connect(&mut self, peer: PeerId, now_ms: u64) -> Result<(), TransportError> {
        let expected =
            self.peer == Some(peer) && matches!(self.state, ClientState::Connecting { .. });
        if !expected {
            self.log.push("unexpected connect event");
            return Ok(());
        }
        let mut buffer = [0_u8; CONNECTION_REQUEST_SIZE];
        let Ok(len) = self.request.encode_into(&mut buffer) else {
            self.log.push("request encode failed");
            return Ok(());
        };
        if self
            .transport
            .send_reliable(
                peer,
                PacketType::Connection,
                buffer.get(..len).unwrap_or(&[]),
            )
            .is_err()
        {
            self.log.push("handshake send failed");
            return Ok(());
        }
        self.state = ClientState::Handshaking {
            deadline_ms: now_ms.saturating_add(HANDSHAKE_TIMEOUT_MS),
        };
        self.log.push("connected; handshake sent");
        Ok(())
    }

    fn on_match_handshake_packet(&mut self, peer: PeerId, channel: u8, len: usize, payload: &[u8]) {
        if self.peer != Some(peer) {
            self.discarded = self.discarded.saturating_add(1);
            return;
        }
        if channel != CHANNEL_RELIABLE || len != CONNECTION_REPLY_SIZE {
            self.discarded = self.discarded.saturating_add(1);
            self.log.push("reply discarded (channel or size)");
            return;
        }
        let reply = match ConnectionReply::decode(payload.get(..len).unwrap_or(&[])) {
            Ok(reply) => reply,
            Err(_) => {
                self.discarded = self.discarded.saturating_add(1);
                self.log.push("malformed reply discarded");
                return;
            }
        };
        if !matches!(self.state, ClientState::Handshaking { .. }) {
            self.discarded = self.discarded.saturating_add(1);
            self.log.push("unexpected reply discarded");
            return;
        }
        if reply.status.is_accepted() {
            self.state = ClientState::Accepted {
                peer,
                slot: reply.assigned_slot,
            };
            let mut line = FixedStr::<LOG_LINE_MAX>::new();
            let _ = write!(
                FixedWriter(&mut line),
                "accepted in slot {}",
                reply.assigned_slot
            );
            self.log.push(line.as_str());
        } else {
            self.state = ClientState::Rejected {
                peer,
                status: reply.status,
            };
            let mut line = FixedStr::<LOG_LINE_MAX>::new();
            let _ = write!(
                FixedWriter(&mut line),
                "rejected: {}",
                rejection_text(reply.status)
            );
            self.log.push(line.as_str());
        }
    }

    /// Requests an orderly disconnect; the peer is reset after three seconds
    /// if the event does not arrive.
    ///
    /// # Errors
    ///
    /// Returns a [`TransportError`] when the peer cannot be asked to leave.
    pub fn disconnect(&mut self, now_ms: u64) -> Result<(), TransportError> {
        let Some(peer) = self.peer else {
            return Ok(());
        };
        self.transport.disconnect(peer)?;
        self.disconnect_deadline_ms = Some(now_ms.saturating_add(DISCONNECT_TIMEOUT_MS));
        self.log.push("disconnect requested");
        Ok(())
    }

    fn on_connect(&mut self, peer: PeerId, now_ms: u64) -> Result<(), TransportError> {
        if self.peer != Some(peer) || !matches!(self.state, ClientState::Connecting { .. }) {
            self.log.push("unexpected connect event");
            return Ok(());
        }
        let mut buffer = [0_u8; CONNECTION_REQUEST_SIZE];
        let Ok(len) = self.request.encode_into(&mut buffer) else {
            self.log.push("request encode failed");
            return Ok(());
        };
        if let Err(err) = self.transport.send_reliable(
            peer,
            PacketType::Connection,
            buffer.get(..len).unwrap_or(&[]),
        ) {
            self.log.push("handshake send failed");
            return Err(err);
        }
        self.state = ClientState::Handshaking {
            deadline_ms: now_ms.saturating_add(HANDSHAKE_TIMEOUT_MS),
        };
        self.log.push("connected; handshake sent");
        Ok(())
    }

    fn on_receive(&mut self, peer: PeerId, channel: u8, len: usize, payload: &[u8]) {
        if self.peer != Some(peer) {
            return;
        }
        if channel != CHANNEL_RELIABLE || len != CONNECTION_REPLY_SIZE {
            self.log.push("reply discarded (channel or size)");
            return;
        }
        let Some(data) = payload.get(..len) else {
            self.log.push("reply discarded (short buffer)");
            return;
        };
        let Ok(reply) = ConnectionReply::decode(data) else {
            self.log.push("malformed reply discarded");
            return;
        };
        if !matches!(self.state, ClientState::Handshaking { .. }) {
            self.log.push("unexpected reply discarded");
            return;
        }
        if reply.status.is_accepted() {
            self.state = ClientState::Accepted {
                peer,
                slot: reply.assigned_slot,
            };
            let mut line = FixedStr::<LOG_LINE_MAX>::new();
            let _ = write!(
                FixedWriter(&mut line),
                "accepted in slot {}",
                reply.assigned_slot
            );
            self.log.push(line.as_str());
        } else {
            self.state = ClientState::Rejected {
                peer,
                status: reply.status,
            };
            let mut line = FixedStr::<LOG_LINE_MAX>::new();
            let _ = write!(
                FixedWriter(&mut line),
                "rejected: {}",
                rejection_text(reply.status)
            );
            self.log.push(line.as_str());
        }
    }

    fn on_disconnect(&mut self, peer: PeerId) {
        if self.peer != Some(peer) {
            return;
        }
        self.peer = None;
        self.disconnect_deadline_ms = None;
        match self.state {
            ClientState::Accepted { .. } => {
                self.state = ClientState::Disconnected;
                self.log.push("peer disconnected; resource released");
            }
            ClientState::Rejected { .. } => {
                self.log.push("peer disconnected after rejection");
            }
            ClientState::Connecting { .. } | ClientState::Handshaking { .. } => {
                self.state = ClientState::Disconnected;
                self.log.push("disconnected before handshake completed");
            }
            ClientState::Idle | ClientState::TimedOut | ClientState::Disconnected => {}
        }
    }

    fn check_timeouts(&mut self, now_ms: u64) {
        let Some(peer) = self.peer else {
            return;
        };
        match self.state {
            ClientState::Connecting { deadline_ms } if now_ms >= deadline_ms => {
                self.log.push("connect timeout; peer reset");
                let _ = self.transport.disconnect_now(peer);
                self.peer = None;
                self.state = ClientState::TimedOut;
                return;
            }
            ClientState::Handshaking { deadline_ms } if now_ms >= deadline_ms => {
                self.log.push("handshake timeout; peer reset");
                let _ = self.transport.disconnect_now(peer);
                self.peer = None;
                self.state = ClientState::TimedOut;
                return;
            }
            _ => {}
        }
        if let Some(deadline_ms) = self.disconnect_deadline_ms {
            if now_ms >= deadline_ms {
                let _ = self.transport.disconnect_now(peer);
                self.disconnect_deadline_ms = None;
                self.log.push("disconnect timeout; peer reset");
                if !matches!(self.state, ClientState::Rejected { .. }) {
                    self.state = ClientState::Disconnected;
                }
            }
        }
    }
}

/// Fixed English text of a rejection reason (no token, no session data).
const fn rejection_text(status: ConnectionStatus) -> &'static str {
    match status {
        ConnectionStatus::Accepted => "accepted",
        ConnectionStatus::VersionIncompatible => "rejected: version incompatible",
        ConnectionStatus::TokenInvalid => "rejected: token invalid",
        ConnectionStatus::HostFull => "rejected: host full",
        ConnectionStatus::InvalidName => "rejected: invalid name",
        ConnectionStatus::Timeout => "rejected: timeout",
    }
}
