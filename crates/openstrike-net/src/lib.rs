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

#![forbid(unsafe_code)]

pub mod transport;

pub use transport::{Transport, TransportError, CHANNEL_LIMIT, DEFAULT_PORT, PEER_LIMIT};
