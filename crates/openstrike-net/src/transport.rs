// Copyright (c) 2026 OpenStrike Project
// transport.rs is part of OpenStrike.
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

//! `Transport` — the single wrapper around `rusty_enet` in this workspace.
//!
//! `rusty_enet` is a Rust port of ENet 1.3.18 with a safe API. This module
//! creates one ENet host over a bound `UdpSocket`, returns any failure and
//! exposes the small non-blocking surface the handshake needs: one event per
//! `service` call, reliable send, connect and disconnect. No other module
//! imports `rusty_enet`. Dropping the `Transport` drops the `Host`, which
//! destroys the ENet host and releases the socket.
//!
//! The ENet `duplicate peers` limit keeps its default
//! (`PROTOCOL_MAXIMUM_PEER_ID`, 4096) and is not changed in v1
//! (`multiplayer/02_TRANSPORTE_ENET.md` §2); `rusty_enet` 0.4.0 does not
//! expose a setter for it.

use std::fmt;
use std::io;
use std::net::{SocketAddr, UdpSocket};

use openstrike_core::net::protocol::PacketType;
use rusty_enet::error::{HostNewError, PeerSendError};
use rusty_enet::{Event, Host, HostSettings, Packet};

#[cfg(feature = "net-stats")]
use crate::stats::{DiscardReason, NetStats};

/// Default ENet port of the game (see `multiplayer/02_TRANSPORTE_ENET.md` §2).
pub const DEFAULT_PORT: u16 = 27015;

/// ENet peers of the host: 9 remote players plus one transient slot.
pub const PEER_LIMIT: usize = 10;

/// ENet channels: channel 0 reliable, channel 1 unreliable sequenced.
pub const CHANNEL_LIMIT: usize = 2;

/// Channel 0: reliable, ordered (handshake, events, rounds, chat).
pub const CHANNEL_RELIABLE: u8 = 0;

/// Channel 1: unreliable sequenced (`PKT_INPUT` and `PKT_SNAPSHOT`).
pub const CHANNEL_UNRELIABLE_SEQUENCED: u8 = 1;

/// Peer timeout configured explicitly in `13a-2`: 5,000 ms.
pub const PEER_TIMEOUT_MS: u32 = 5000;

/// Largest payload copied out of one ENet event into the fixed event buffer.
pub const EVENT_PAYLOAD_MAX: usize = 64;

/// Largest real-time payload (`PKT_INPUT` / `PKT_SNAPSHOT`), channel 1.
///
/// `multiplayer/02_TRANSPORTE_ENET.md` §6: the 1200 B budget is a safety
/// margin below the ENet MTU, not the MTU itself.
pub const REALTIME_PAYLOAD_MAX: usize = 1200;

/// Largest reassembled reliable message, channel 0 (64 KiB, provisional).
///
/// ENet fragments and reassembles larger messages transparently; the cap is
/// an application limit, confirmed by the `13a-3` 8,000 B reassembly test.
pub const RELIABLE_MESSAGE_MAX: usize = 64 * 1024;

/// ENet peer index inside one host (not a player slot).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(pub usize);

/// One event from the ENet host, copied into fixed storage (no heap).
#[derive(Debug)]
pub enum TransportEvent {
    /// A peer completed the transport-level ENet connect.
    Connect {
        /// Peer that connected.
        peer: PeerId,
    },
    /// A peer disconnected (orderly or by timeout/reset).
    Disconnect {
        /// Peer that disconnected.
        peer: PeerId,
    },
    /// A peer sent a packet. `len` is the full packet length; `payload` holds
    /// its first [`EVENT_PAYLOAD_MAX`] bytes.
    Receive {
        /// Sender peer.
        peer: PeerId,
        /// ENet channel the packet arrived on.
        channel: u8,
        /// Full length of the received packet in bytes.
        len: usize,
        /// First [`EVENT_PAYLOAD_MAX`] payload bytes (rest is zero).
        payload: [u8; EVENT_PAYLOAD_MAX],
    },
}

/// One event from [`Transport::poll`] with validated kind and payload.
#[derive(Debug)]
pub enum NetEvent<'a> {
    /// A peer completed the transport-level ENet connect.
    Connected {
        /// Peer that connected.
        peer: PeerId,
    },
    /// A peer disconnected (orderly or by timeout/reset).
    Disconnected {
        /// Peer that disconnected.
        peer: PeerId,
    },
    /// A validated packet. `payload` borrows the transport receive buffer and
    /// holds the full reassembled payload (up to [`RELIABLE_MESSAGE_MAX`]).
    Receive {
        /// Sender peer.
        peer: PeerId,
        /// Declared packet type (first payload byte).
        kind: PacketType,
        /// ENet channel the packet arrived on.
        channel: u8,
        /// Full payload, including the leading type byte.
        payload: &'a [u8],
    },
}

/// Why a [`Transport`] operation failed.
#[derive(Debug)]
pub enum TransportError {
    /// The UDP socket could not be bound or queried.
    Bind(io::Error),
    /// ENet rejected the host settings or could not initialise the socket.
    Host(HostNewError<UdpSocket>),
    /// The peer index does not belong to this host.
    UnknownPeer(PeerId),
    /// ENet refused to queue the packet.
    Send(PeerSendError),
    /// ENet has no free peer slot for a new connection.
    NoPeers,
    /// The non-blocking service call failed in the socket.
    Service(io::Error),
    /// The packet type does not belong to the called channel.
    WrongChannel(PacketType),
    /// The payload is shorter than the minimum length of its type.
    TooShort {
        /// Declared packet type.
        kind: PacketType,
        /// Payload length in bytes.
        len: usize,
        /// Minimum length of the type in bytes.
        min: usize,
    },
    /// The payload exceeds the limit of its channel.
    TooLarge {
        /// Payload length in bytes.
        len: usize,
        /// Maximum payload length in bytes.
        max: usize,
    },
    /// The leading type byte does not match the declared kind.
    KindMismatch {
        /// Kind passed by the caller.
        declared: PacketType,
        /// Type byte found in the payload.
        found: u8,
    },
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportError::Bind(err) => write!(f, "failed to bind UDP socket: {err}"),
            TransportError::Host(err) => write!(f, "failed to create ENet host: {err}"),
            TransportError::UnknownPeer(peer) => write!(f, "unknown ENet peer {}", peer.0),
            TransportError::Send(err) => write!(f, "failed to send packet: {err}"),
            TransportError::NoPeers => f.write_str("no free ENet peer slot"),
            TransportError::Service(err) => write!(f, "ENet service failed: {err}"),
            TransportError::WrongChannel(kind) => {
                write!(f, "packet type {kind:?} is not allowed on this channel")
            }
            TransportError::TooShort { kind, len, min } => {
                write!(f, "packet {kind:?} of {len} B is shorter than {min} B")
            }
            TransportError::TooLarge { len, max } => {
                write!(f, "payload of {len} B exceeds the {max} B limit")
            }
            TransportError::KindMismatch { declared, found } => {
                write!(
                    f,
                    "declared packet type {declared:?} does not match byte 0x{found:02X}"
                )
            }
        }
    }
}

impl std::error::Error for TransportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            TransportError::Bind(err) | TransportError::Service(err) => Some(err),
            TransportError::Host(err) => Some(err),
            TransportError::Send(err) => Some(err),
            TransportError::UnknownPeer(_)
            | TransportError::NoPeers
            | TransportError::WrongChannel(_)
            | TransportError::TooShort { .. }
            | TransportError::TooLarge { .. }
            | TransportError::KindMismatch { .. } => None,
        }
    }
}

/// One ENet host over a UDP socket.
///
/// Construction is done once by [`Transport::new`] or [`Transport::bind`].
/// The owned `Host` releases the ENet host and the socket on drop.
pub struct Transport {
    host: Host<UdpSocket>,
    local_addr: SocketAddr,
    recv_buf: Box<[u8]>,
    #[cfg(feature = "net-stats")]
    stats: NetStats,
}

impl Transport {
    /// Creates a transport bound to all interfaces on [`DEFAULT_PORT`].
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Bind`] when the port cannot be bound and
    /// [`TransportError::Host`] when ENet rejects the host settings.
    pub fn new() -> Result<Self, TransportError> {
        Self::bind(SocketAddr::from(([0, 0, 0, 0], DEFAULT_PORT)))
    }

    /// Creates a transport bound to the given socket address.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Bind`] when the address cannot be bound and
    /// [`TransportError::Host`] when ENet rejects the host settings.
    pub fn bind(addr: SocketAddr) -> Result<Self, TransportError> {
        let socket = UdpSocket::bind(addr).map_err(TransportError::Bind)?;
        let local_addr = socket.local_addr().map_err(TransportError::Bind)?;
        let settings = HostSettings {
            peer_limit: PEER_LIMIT,
            channel_limit: CHANNEL_LIMIT,
            ..HostSettings::default()
        };
        let host = Host::new(socket, settings).map_err(TransportError::Host)?;
        Ok(Self {
            host,
            local_addr,
            // Fixed receive buffer sized for one reassembled reliable message,
            // allocated once at bind time (never in the frame path).
            recv_buf: vec![0_u8; RELIABLE_MESSAGE_MAX].into_boxed_slice(),
            #[cfg(feature = "net-stats")]
            stats: NetStats::new(),
        })
    }

    /// Returns the bound local address (useful when binding port 0).
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Borrows the underlying ENet host (connection and packet API in later tasks).
    #[must_use]
    pub fn host(&self) -> &Host<UdpSocket> {
        &self.host
    }

    /// Mutably borrows the underlying ENet host.
    #[must_use]
    pub fn host_mut(&mut self) -> &mut Host<UdpSocket> {
        &mut self.host
    }

    /// Starts a connection with [`CHANNEL_LIMIT`] channels and configures the
    /// explicit 5,000 ms peer timeout.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::NoPeers`] when the host has no free peer slot.
    pub fn connect(&mut self, addr: SocketAddr) -> Result<PeerId, TransportError> {
        let peer = self
            .host
            .connect(addr, CHANNEL_LIMIT, 0)
            .map_err(|_| TransportError::NoPeers)?;
        let id = PeerId(peer.id().0);
        peer.set_timeout(0, PEER_TIMEOUT_MS, PEER_TIMEOUT_MS);
        Ok(id)
    }

    /// Sets the explicit 5,000 ms peer timeout on one peer.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::UnknownPeer`] when `peer` is not in this host.
    pub fn set_peer_timeout(&mut self, peer: PeerId) -> Result<(), TransportError> {
        let entry = self
            .host
            .get_peer_mut(rusty_enet::PeerID(peer.0))
            .ok_or(TransportError::UnknownPeer(peer))?;
        entry.set_timeout(0, PEER_TIMEOUT_MS, PEER_TIMEOUT_MS);
        Ok(())
    }

    /// Smoothed round-trip time of `peer` in milliseconds, as `ENet` measures
    /// it; `None` for an unknown peer.
    pub fn round_trip_ms(&mut self, peer: PeerId) -> Option<u32> {
        let entry = self.host.get_peer_mut(rusty_enet::PeerID(peer.0))?;
        u32::try_from(entry.round_trip_time().as_millis()).ok()
    }

    /// Queues a reliable packet of an event type on channel 0.
    ///
    /// The payload starts with the type byte and must match `kind`. A payload
    /// over [`RELIABLE_MESSAGE_MAX`] or shorter than the type minimum is
    /// rejected at the source and counted as a discard.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::WrongChannel`] when `kind` belongs to channel
    /// 1, [`TransportError::TooLarge`], [`TransportError::TooShort`],
    /// [`TransportError::KindMismatch`], [`TransportError::UnknownPeer`] or
    /// [`TransportError::Send`].
    pub fn send_reliable(
        &mut self,
        peer: PeerId,
        kind: PacketType,
        data: &[u8],
    ) -> Result<(), TransportError> {
        self.validate_outgoing(peer, kind, data, CHANNEL_RELIABLE, RELIABLE_MESSAGE_MAX)?;
        let outcome = {
            let entry = self
                .host
                .get_peer_mut(rusty_enet::PeerID(peer.0))
                .ok_or(TransportError::UnknownPeer(peer))?;
            let packet = Packet::reliable(data);
            entry
                .send(CHANNEL_RELIABLE, &packet)
                .map_err(TransportError::Send)
        };
        if outcome.is_ok() {
            self.record_sent(data.len());
        }
        outcome
    }

    /// Queues an unreliable sequenced packet of a real-time type on channel 1.
    ///
    /// `PKT_INPUT` and `PKT_SNAPSHOT` always use the sequenced flavour, never
    /// the unsequenced one (`multiplayer/02_TRANSPORTE_ENET.md` §3). A payload
    /// over [`REALTIME_PAYLOAD_MAX`] is rejected at the source and counted as
    /// a discard.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::WrongChannel`] when `kind` belongs to channel
    /// 0, [`TransportError::TooLarge`], [`TransportError::TooShort`],
    /// [`TransportError::KindMismatch`], [`TransportError::UnknownPeer`] or
    /// [`TransportError::Send`].
    pub fn send_realtime(
        &mut self,
        peer: PeerId,
        kind: PacketType,
        data: &[u8],
    ) -> Result<(), TransportError> {
        self.validate_outgoing(
            peer,
            kind,
            data,
            CHANNEL_UNRELIABLE_SEQUENCED,
            REALTIME_PAYLOAD_MAX,
        )?;
        let outcome = {
            let entry = self
                .host
                .get_peer_mut(rusty_enet::PeerID(peer.0))
                .ok_or(TransportError::UnknownPeer(peer))?;
            let packet = realtime_packet(data);
            entry
                .send(CHANNEL_UNRELIABLE_SEQUENCED, &packet)
                .map_err(TransportError::Send)
        };
        if outcome.is_ok() {
            self.record_sent(data.len());
        }
        outcome
    }

    fn validate_outgoing(
        &mut self,
        peer: PeerId,
        kind: PacketType,
        data: &[u8],
        channel: u8,
        max: usize,
    ) -> Result<(), TransportError> {
        if kind.channel() != channel {
            self.record_discard(DiscardKind::Type);
            return Err(TransportError::WrongChannel(kind));
        }
        if data.len() > max {
            self.record_discard(DiscardKind::Size);
            return Err(TransportError::TooLarge {
                len: data.len(),
                max,
            });
        }
        let min = kind.minimum_len();
        if data.len() < min {
            self.record_discard(DiscardKind::Size);
            return Err(TransportError::TooShort {
                kind,
                len: data.len(),
                min,
            });
        }
        match data.first() {
            Some(&found) if found == kind.as_u8() => {}
            Some(&found) => {
                self.record_discard(DiscardKind::Type);
                return Err(TransportError::KindMismatch {
                    declared: kind,
                    found,
                });
            }
            None => {
                self.record_discard(DiscardKind::Size);
                return Err(TransportError::TooShort { kind, len: 0, min });
            }
        }
        if self.host.get_peer_mut(rusty_enet::PeerID(peer.0)).is_none() {
            return Err(TransportError::UnknownPeer(peer));
        }
        Ok(())
    }

    /// Requests an orderly disconnect; ENet queues it after pending packets.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::UnknownPeer`] when `peer` is not in this host.
    pub fn disconnect_later(&mut self, peer: PeerId) -> Result<(), TransportError> {
        let entry = self
            .host
            .get_peer_mut(rusty_enet::PeerID(peer.0))
            .ok_or(TransportError::UnknownPeer(peer))?;
        entry.disconnect_later(0);
        Ok(())
    }

    /// Requests an orderly disconnect.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::UnknownPeer`] when `peer` is not in this host.
    pub fn disconnect(&mut self, peer: PeerId) -> Result<(), TransportError> {
        let entry = self
            .host
            .get_peer_mut(rusty_enet::PeerID(peer.0))
            .ok_or(TransportError::UnknownPeer(peer))?;
        entry.disconnect(0);
        Ok(())
    }

    /// Resets a peer immediately without waiting for the disconnect event.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::UnknownPeer`] when `peer` is not in this host.
    pub fn disconnect_now(&mut self, peer: PeerId) -> Result<(), TransportError> {
        let entry = self
            .host
            .get_peer_mut(rusty_enet::PeerID(peer.0))
            .ok_or(TransportError::UnknownPeer(peer))?;
        entry.disconnect_now(0);
        Ok(())
    }

    /// Polls the next validated event without blocking.
    ///
    /// Connect and disconnect events are returned directly. Each received
    /// packet is copied into the fixed receive buffer, checked for size, kind,
    /// channel and minimum length, and only then returned with its kind and
    /// payload. Invalid packets are counted as discards and skipped.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Service`] when the socket reports an error.
    pub fn poll(&mut self) -> Result<Option<NetEvent<'_>>, TransportError> {
        loop {
            let pending = {
                let event = match self.host.service() {
                    Ok(event) => event,
                    Err(err) if transient_socket_error(&err) => return Ok(None),
                    Err(err) => return Err(TransportError::Service(err)),
                };
                let Some(event) = event else {
                    return Ok(None);
                };
                match event {
                    Event::Connect { peer, .. } => {
                        peer.set_timeout(0, PEER_TIMEOUT_MS, PEER_TIMEOUT_MS);
                        PendingEvent::Connected(PeerId(peer.id().0))
                    }
                    Event::Disconnect { peer, .. } => {
                        PendingEvent::Disconnected(PeerId(peer.id().0))
                    }
                    Event::Receive {
                        peer,
                        channel_id,
                        packet,
                    } => {
                        let id = PeerId(peer.id().0);
                        let data = packet.data();
                        if data.len() > RELIABLE_MESSAGE_MAX {
                            PendingEvent::DiscardSize
                        } else {
                            match self.recv_buf.get_mut(..data.len()) {
                                Some(slot) => {
                                    slot.copy_from_slice(data);
                                    PendingEvent::Received {
                                        peer: id,
                                        channel: channel_id,
                                        len: data.len(),
                                    }
                                }
                                None => PendingEvent::DiscardSize,
                            }
                        }
                    }
                }
            };
            match pending {
                PendingEvent::Connected(peer) => return Ok(Some(NetEvent::Connected { peer })),
                PendingEvent::Disconnected(peer) => {
                    return Ok(Some(NetEvent::Disconnected { peer }));
                }
                PendingEvent::DiscardSize => {
                    self.record_discard(DiscardKind::Size);
                    continue;
                }
                PendingEvent::Received { peer, channel, len } => {
                    let first = self.recv_buf.first().copied().unwrap_or(0);
                    let Ok(kind) = PacketType::try_from(first) else {
                        self.record_discard(DiscardKind::Type);
                        continue;
                    };
                    if kind.channel() != channel {
                        self.record_discard(DiscardKind::Type);
                        continue;
                    }
                    if len < kind.minimum_len()
                        || (channel == CHANNEL_UNRELIABLE_SEQUENCED && len > REALTIME_PAYLOAD_MAX)
                    {
                        self.record_discard(DiscardKind::Size);
                        continue;
                    }
                    self.record_received(len);
                    let payload = self.recv_buf.get(..len).unwrap_or(&self.recv_buf[..0]);
                    return Ok(Some(NetEvent::Receive {
                        peer,
                        kind,
                        channel,
                        payload,
                    }));
                }
            }
        }
    }

    /// Returns a copy of the transport counters when the `net-stats` feature is on.
    #[cfg(feature = "net-stats")]
    #[must_use]
    pub const fn stats(&self) -> NetStats {
        self.stats
    }

    /// Closes the bytes/s window when at least one second passed (`net-stats`).
    #[cfg(feature = "net-stats")]
    pub fn sample_stats(&mut self, now_ms: u64) {
        self.stats.sample(now_ms);
    }

    fn record_sent(&mut self, len: usize) {
        #[cfg(feature = "net-stats")]
        self.stats.record_sent(len);
        #[cfg(not(feature = "net-stats"))]
        let _ = len;
    }

    fn record_received(&mut self, len: usize) {
        #[cfg(feature = "net-stats")]
        self.stats.record_received(len);
        #[cfg(not(feature = "net-stats"))]
        let _ = len;
    }

    #[cfg(feature = "net-stats")]
    fn record_discard(&mut self, reason: DiscardKind) {
        let reason = match reason {
            DiscardKind::Size => DiscardReason::Size,
            DiscardKind::Type => DiscardReason::Type,
        };
        self.stats.record_discard(reason);
    }

    #[cfg(not(feature = "net-stats"))]
    fn record_discard(&mut self, _reason: DiscardKind) {}

    /// Services the host once without blocking (ENet timeout 0).
    ///
    /// `rusty_enet` 0.4.0 has no timeout parameter: `Host::service` polls the
    /// non-blocking socket and returns `Ok(None)` when there is nothing to do.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Service`] when the socket reports an error.
    pub fn service(&mut self) -> Result<Option<TransportEvent>, TransportError> {
        let event = match self.host.service() {
            Ok(event) => event,
            Err(err) if transient_socket_error(&err) => return Ok(None),
            Err(err) => return Err(TransportError::Service(err)),
        };
        Ok(event.map(|event| match event {
            Event::Connect { peer, .. } => {
                peer.set_timeout(0, PEER_TIMEOUT_MS, PEER_TIMEOUT_MS);
                TransportEvent::Connect {
                    peer: PeerId(peer.id().0),
                }
            }
            Event::Disconnect { peer, .. } => TransportEvent::Disconnect {
                peer: PeerId(peer.id().0),
            },
            Event::Receive {
                peer,
                channel_id,
                packet,
            } => {
                let data = packet.data();
                let mut payload = [0_u8; EVENT_PAYLOAD_MAX];
                let copied = data.len().min(EVENT_PAYLOAD_MAX);
                if let (Some(dst), Some(src)) = (payload.get_mut(..copied), data.get(..copied)) {
                    dst.copy_from_slice(src);
                }
                TransportEvent::Receive {
                    peer: PeerId(peer.id().0),
                    channel: channel_id,
                    len: data.len(),
                    payload,
                }
            }
        }))
    }

    /// Flushes every queued outgoing packet.
    pub fn flush(&mut self) {
        self.host.flush();
    }

    /// Number of connected ENet peers.
    #[must_use]
    pub fn connected_peer_count(&mut self) -> usize {
        self.host.connected_peers().count()
    }
}

/// Internal discard reason of the transport validation (independent of the
/// optional `net-stats` module).
#[derive(Clone, Copy)]
enum DiscardKind {
    Size,
    Type,
}

/// Result of one ENet event inside [`Transport::poll`], copied out so the
/// host borrow ends before the receive buffer is read.
enum PendingEvent {
    Connected(PeerId),
    Disconnected(PeerId),
    Received {
        peer: PeerId,
        channel: u8,
        len: usize,
    },
    DiscardSize,
}

/// Builds the unreliable sequenced packet of channel 1.
///
/// Kept in one place so the unit test can prove the sequenced flavour.
fn realtime_packet(data: &[u8]) -> Packet {
    Packet::unreliable(data)
}

/// Whether a socket error is a peer reset that must not abort the host loop.
///
/// On Windows a peer that closes its UDP socket without waiting for the ENet
/// disconnect produces an ICMP port-unreachable that surfaces as
/// `WSAECONNRESET` (`ConnectionReset`) on the next receive. The host keeps
/// serving the other peers and lets ENet release the gone peer by timeout.
fn transient_socket_error(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionRefused
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::TimedOut
            | io::ErrorKind::Interrupted
            | io::ErrorKind::WouldBlock
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use openstrike_core::net::protocol::PKT_INPUT;

    #[test]
    fn constructs_and_drops_default_transport() {
        let transport = Transport::new().expect("default transport on port 27015");
        assert_eq!(transport.local_addr().port(), DEFAULT_PORT);
        assert_eq!(transport.host().peer_limit(), PEER_LIMIT);
        assert_eq!(transport.host().channel_limit(), CHANNEL_LIMIT);
        drop(transport);
    }

    #[test]
    fn bind_reports_error_and_drop_releases_socket() {
        let first = Transport::bind("127.0.0.1:0".parse().expect("valid address"))
            .expect("first bind on an ephemeral port");
        let addr = first.local_addr();

        let second = Transport::bind(addr);
        match second {
            Err(TransportError::Bind(err)) => {
                assert_eq!(err.kind(), io::ErrorKind::AddrInUse);
            }
            Err(other) => panic!("unexpected error kind: {other}"),
            Ok(_) => panic!("second bind of {addr} must fail while the first is alive"),
        }

        drop(first);

        let third = Transport::bind(addr).expect("port must be free after drop");
        assert_eq!(third.local_addr(), addr);
    }

    #[test]
    fn enet_version_is_1_3_18() {
        let version = rusty_enet::Version::current();
        assert_eq!((version.major, version.minor, version.patch), (1, 3, 18));
    }

    #[test]
    fn realtime_packet_is_unreliable_sequenced_never_unsequenced() {
        // `Packet::kind()` of rusty_enet 0.4.0 reports `Reliable` for every
        // packet (its flag mask is `| !ENET_PACKET_FLAG_SENT`), so the flag
        // value is read from the crate's `Debug` output instead: NO_ALLOCATE
        // (4) alone is the sequenced unreliable mode; UNSEQUENCED (2) would
        // make it 6 (finding in the `13a-3` result).
        let packet = realtime_packet(&[PKT_INPUT, 0, 0]);
        let debug = format!("{packet:?}");
        assert!(debug.contains("flags: 4"), "unexpected flags: {debug}");
        assert!(!debug.contains("flags: 6"));
        let raw: &[u8] = &[PKT_INPUT, 0, 0];
        let unsequenced = Packet::unreliable_unsequenced(raw);
        assert!(format!("{unsequenced:?}").contains("flags: 6"));
        assert_eq!(CHANNEL_UNRELIABLE_SEQUENCED, 1);
        assert_eq!(CHANNEL_RELIABLE, 0);
        assert_eq!(PacketType::Input.channel(), CHANNEL_UNRELIABLE_SEQUENCED);
        assert_eq!(PacketType::Snapshot.channel(), CHANNEL_UNRELIABLE_SEQUENCED);
        assert_eq!(PacketType::Event.channel(), CHANNEL_RELIABLE);
        assert_eq!(PacketType::Connection.channel(), CHANNEL_RELIABLE);
    }

    #[test]
    fn limits_match_the_transport_document() {
        assert_eq!(REALTIME_PAYLOAD_MAX, 1200);
        assert_eq!(RELIABLE_MESSAGE_MAX, 65_536);
        assert_eq!(PacketType::Snapshot.minimum_len(), 15);
        assert_eq!(PacketType::Input.minimum_len(), 18);
        assert_eq!(PacketType::Event.minimum_len(), 8);
        assert_eq!(PacketType::Connection.minimum_len(), 3);
    }

    #[test]
    fn transient_peer_reset_errors_do_not_abort_the_loop() {
        for kind in [
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::ConnectionRefused,
            io::ErrorKind::ConnectionAborted,
            io::ErrorKind::TimedOut,
            io::ErrorKind::Interrupted,
            io::ErrorKind::WouldBlock,
        ] {
            assert!(
                transient_socket_error(&io::Error::from(kind)),
                "{kind:?} from a departing peer must be tolerated"
            );
        }
        assert!(!transient_socket_error(&io::Error::from(
            io::ErrorKind::PermissionDenied
        )));
    }

    #[test]
    fn discards_are_counted_only_with_the_net_stats_feature() {
        let mut transport = Transport::bind("127.0.0.1:0".parse().expect("valid address"))
            .expect("bind on an ephemeral port");
        let peer = PeerId(0);
        let big = [PKT_INPUT; REALTIME_PAYLOAD_MAX + 1];
        assert!(matches!(
            transport.send_realtime(peer, PacketType::Input, &big),
            Err(TransportError::TooLarge { .. })
        ));
        #[cfg(feature = "net-stats")]
        {
            assert_eq!(transport.stats().discarded_size, 1);
            assert_eq!(transport.stats().discarded_type, 0);
        }
    }
}
