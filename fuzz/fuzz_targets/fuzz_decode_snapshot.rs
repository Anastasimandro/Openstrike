// Copyright (c) 2026 OpenStrike Project
// fuzz_decode_snapshot.rs is part of OpenStrike.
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

//! Fuzz target of the `PKT_SNAPSHOT` codec and history (task `13b-3`).
//!
//! Arbitrary bytes must always produce `Ok` or `Err`, never a panic, for the
//! header, the 31 B player state, the variable `PKT_SNAPSHOT` packet and the
//! history lookup path (`04_REFERENCIA_C99.md` §10).

#![no_main]

use libfuzzer_sys::fuzz_target;
use openstrike_core::net::protocol::SNAPSHOT_MAX_LEN;
use openstrike_core::net::snapshot::{PlayerState, Snapshot, SnapshotHeader, SnapshotHistory};

fuzz_target!(|data: &[u8]| {
    let _ = SnapshotHeader::decode(data);
    let _ = PlayerState::decode(data);
    let _ = Snapshot::decode(data);

    if let Ok(snapshot) = Snapshot::decode(data) {
        let mut out = [0_u8; SNAPSHOT_MAX_LEN];
        let _ = snapshot.encode_into(&mut out);

        let mut history = SnapshotHistory::new();
        for index in 0..usize::from(snapshot.header.num_players) {
            if let Some(state) = snapshot.player(index) {
                let _ = history.record(state.id, snapshot.header.server_tick, state.pos, state.vel);
                let _ = history.lookup(state.id, snapshot.header.last_input_tick);
            }
        }
    }
});
