// Copyright (c) 2026 OpenStrike Project
// fuzz_decode_input.rs is part of OpenStrike.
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

//! Fuzz target of the `PKT_INPUT` codec and input queue (task `13b-2`).
//!
//! Arbitrary bytes must always produce `Ok` or `Err`, never a panic, for the
//! 18 B packet decoder, the 17 B command decoder and the queue path
//! (`04_REFERENCIA_C99.md` §10).

#![no_main]

use libfuzzer_sys::fuzz_target;
use openstrike_core::net::input_queue::InputQueues;
use openstrike_core::net::protocol::InputCmd;

fuzz_target!(|data: &[u8]| {
    let _ = InputCmd::decode(data);
    let _ = InputCmd::decode_packet(data);

    let mut queues = InputQueues::new();
    let _ = queues.receive_packet(1, data, 0);

    if let Ok(cmd) = InputCmd::decode_packet(data) {
        let _ = cmd.validate();
        let host_tick = cmd.tick;
        let _ = queues.receive_cmd(1, cmd, host_tick);
        let _ = queues.apply_tick(1, host_tick);
        let _ = queues.last_input_tick(1);
        let _ = queues.counters(1);
    }
});
