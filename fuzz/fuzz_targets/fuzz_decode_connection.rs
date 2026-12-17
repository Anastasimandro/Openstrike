// Copyright (c) 2026 OpenStrike Project
// fuzz_decode_connection.rs is part of OpenStrike.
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

//! Fuzz target of the `PKT_CONEXION` codec (task `13a-2`).
//!
//! Arbitrary bytes must always produce `Ok` or `Err`, never a panic, for both
//! the 52 B request decoder and the 3 B reply decoder
//! (`04_REFERENCIA_C99.md` §10).

#![no_main]

use libfuzzer_sys::fuzz_target;
use openstrike_core::net::protocol::{ConnectionReply, ConnectionRequest};

fuzz_target!(|data: &[u8]| {
    let _ = ConnectionRequest::decode(data);
    let _ = ConnectionReply::decode(data);
});
