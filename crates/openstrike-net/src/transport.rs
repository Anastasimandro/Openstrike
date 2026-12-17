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
//! creates one ENet host over a bound `UdpSocket` and returns any failure.
//! Dropping the `Transport` drops the `Host`, which destroys the ENet host and
//! releases the socket. No other module imports `rusty_enet`.

use std::fmt;
use std::io;
use std::net::{SocketAddr, UdpSocket};

use rusty_enet::error::HostNewError;
use rusty_enet::{Host, HostSettings};

/// Default ENet port of the game (see `multiplayer/02_TRANSPORTE_ENET.md` §2).
pub const DEFAULT_PORT: u16 = 27015;

/// ENet peers of the host: 9 remote players plus one transient slot.
pub const PEER_LIMIT: usize = 10;

/// ENet channels: channel 0 reliable, channel 1 unreliable sequenced.
pub const CHANNEL_LIMIT: usize = 2;

/// Why a [`Transport`] could not be created.
#[derive(Debug)]
pub enum TransportError {
    /// The UDP socket could not be bound or queried.
    Bind(io::Error),
    /// ENet rejected the host settings or could not initialise the socket.
    Host(HostNewError<UdpSocket>),
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportError::Bind(err) => write!(f, "failed to bind UDP socket: {err}"),
            TransportError::Host(err) => write!(f, "failed to create ENet host: {err}"),
        }
    }
}

impl std::error::Error for TransportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            TransportError::Bind(err) => Some(err),
            TransportError::Host(err) => Some(err),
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
