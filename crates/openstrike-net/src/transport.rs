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

use rusty_enet::error::{HostNewError, PeerSendError};
use rusty_enet::{Event, Host, HostSettings, Packet};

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
        }
    }
}

impl std::error::Error for TransportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            TransportError::Bind(err) | TransportError::Service(err) => Some(err),
            TransportError::Host(err) => Some(err),
            TransportError::Send(err) => Some(err),
            TransportError::UnknownPeer(_) | TransportError::NoPeers => None,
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
        Ok(Self { host, local_addr })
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

    /// Queues a reliable packet on channel 0.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::UnknownPeer`] or [`TransportError::Send`].
    pub fn send_reliable(&mut self, peer: PeerId, data: &[u8]) -> Result<(), TransportError> {
        let entry = self
            .host
            .get_peer_mut(rusty_enet::PeerID(peer.0))
            .ok_or(TransportError::UnknownPeer(peer))?;
        let packet = Packet::reliable(data);
        entry
            .send(CHANNEL_RELIABLE, &packet)
            .map_err(TransportError::Send)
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

    /// Services the host once without blocking (ENet timeout 0).
    ///
    /// `rusty_enet` 0.4.0 has no timeout parameter: `Host::service` polls the
    /// non-blocking socket and returns `Ok(None)` when there is nothing to do.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError::Service`] when the socket reports an error.
    pub fn service(&mut self) -> Result<Option<TransportEvent>, TransportError> {
        let event = self.host.service().map_err(TransportError::Service)?;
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
