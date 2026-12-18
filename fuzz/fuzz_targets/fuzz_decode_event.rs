// Copyright (c) 2026 OpenStrike Project
// fuzz_decode_event.rs is part of OpenStrike.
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

//! Fuzz target of the `PKT_EVENTO` codec and deduplication window (task
//! `13d-1`).
//!
//! Arbitrary bytes must always produce `Ok` or `Err`, never a panic, for the
//! event packet decoder and the window path (`04_REFERENCIA_C99.md` §10).

#![no_main]

use libfuzzer_sys::fuzz_target;
use openstrike_core::net::events::{Event, EventWindows};

fuzz_target!(|data: &[u8]| {
    let _ = Event::decode(data);

    let mut windows = EventWindows::new();
    let _ = windows.receive_packet(1, data, 0);

    if let Ok(event) = Event::decode(data) {
        let mut out = [0_u8; Event::MAX_SIZE];
        let _ = event.encode_into(&mut out);
        let host_tick = event.client_tick;
        let _ = windows.receive_event(1, event, host_tick);
        let _ = windows.highest_seq(1);
        let _ = windows.counters(1);
    }
});
