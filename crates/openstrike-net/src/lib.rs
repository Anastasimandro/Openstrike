// Copyright (c) 2026 OpenStrike Project
// lib.rs is part of OpenStrike.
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

//! openstrike-net — ENet 1.3.18 transport for `OpenStrike`.
//!
//! This crate wraps the `rusty_enet` 0.4.0 crate (ENet 1.3.18 protocol).
//! It does not depend on SDL, so its tests run without a display.
//! `rusty_enet` is imported only by [`transport`].
//!
//! `transport` owns the single ENet host wrapper; [`handshake`] builds the
//! host, the remote peers and the `PKT_CONEXION` handshake on top of it.

#![forbid(unsafe_code)]

pub mod handshake;
pub mod match_loop;
pub mod session_glue;
#[cfg(feature = "net-stats")]
pub mod stats;
pub mod transport;

pub use handshake::{
    ClientSession, ClientState, ConnectionLog, HandshakeCounters, HandshakeError, HostSession,
    MatchPacket, RemotePlayer, CONNECT_TIMEOUT_MS, DISCONNECT_TIMEOUT_MS, HANDSHAKE_TIMEOUT_MS,
    HOST_SLOT, LOG_CAPACITY, LOG_LINE_MAX, MATCH_PACKET_MAX, REMOTE_PLAYER_SLOTS,
    TRANSIENT_PEER_SLOTS,
};
pub use match_loop::{
    cycle_target, default_client_spawn, input_cmd_from_local, starting_loadout, ClientMatch,
    HostMatch, MatchError, SENT_EVENT_SLOTS, TICK_US,
};
pub use openstrike_core::net::protocol::PacketType;
pub use session_glue::{GlueError, SessionGlue};
#[cfg(feature = "net-stats")]
pub use stats::{DiscardReason, NetStats, STATS_WINDOW_MS};
pub use transport::{
    NetEvent, PeerId, Transport, TransportError, TransportEvent, CHANNEL_LIMIT, CHANNEL_RELIABLE,
    CHANNEL_UNRELIABLE_SEQUENCED, DEFAULT_PORT, EVENT_PAYLOAD_MAX, PEER_LIMIT, PEER_TIMEOUT_MS,
    REALTIME_PAYLOAD_MAX, RELIABLE_MESSAGE_MAX,
};
