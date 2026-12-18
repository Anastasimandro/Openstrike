// Copyright (c) 2026 OpenStrike Project
// snapshot.rs is part of OpenStrike.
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

//! `PKT_SNAPSHOT` codec, history and 20 Hz schedule of task `13b-3`
//! (`multiplayer/04_SNAPSHOTS_PREDICCION.md`).

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::math::Vec3;
use openstrike_core::net::protocol::{
    PacketType, WireError, CHANNEL_REALTIME, PKT_SNAPSHOT, SNAPSHOT_FLAG_CROUCHED,
    SNAPSHOT_FLAG_ON_GROUND, SNAPSHOT_FLAG_RESERVED_MASK, SNAPSHOT_FLAG_SHOOTING,
    SNAPSHOT_FLAG_WALKING, SNAPSHOT_HEADER_LEN, SNAPSHOT_MAX_HP, SNAPSHOT_MAX_LEN,
    SNAPSHOT_MAX_PLAYERS, SNAPSHOT_PLAYER_LEN,
};
use openstrike_core::net::session::MAX_PLAYERS;
use openstrike_core::net::snapshot::{
    build_snapshot, HistoryEntry, PlayerState, Snapshot, SnapshotError, SnapshotHeader,
    SnapshotHistory, SnapshotPhase, SnapshotScheduler, SNAPSHOT_HISTORY_TICKS,
    SNAPSHOT_PERIOD_UNITS, SNAPSHOT_RATE_HZ, SNAPSHOT_TICK_UNITS,
};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 1_000;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 8;

fn state(slot: u8) -> PlayerState {
    PlayerState {
        id: slot,
        pos: Vec3::new(f32::from(slot) * 10.0, 1.5, -f32::from(slot)),
        vel: Vec3::new(1.0, 0.0, -2.0),
        yaw: 9000,
        pitch: -1500,
        hp: 100,
        flags: SNAPSHOT_FLAG_CROUCHED | SNAPSHOT_FLAG_WALKING,
    }
}

fn header(num_players: u8, server_tick: u32, last_input_tick: u32) -> SnapshotHeader {
    SnapshotHeader {
        num_players,
        round: 7,
        server_tick,
        phase: SnapshotPhase::Active,
        score_ct: 3,
        score_t: 2,
        last_input_tick,
    }
}

fn encode(snapshot: &Snapshot) -> ([u8; SNAPSHOT_MAX_LEN], usize) {
    let mut buffer = [0_u8; SNAPSHOT_MAX_LEN];
    let written = snapshot.encode_into(&mut buffer).expect("encode snapshot");
    (buffer, written)
}

/// Header is exactly 15 B with the 8 fields at the offsets of `multiplayer/04`
/// §2.
#[test]
fn header_is_exactly_15_bytes_with_eight_fields() {
    let h = SnapshotHeader {
        num_players: 5,
        round: 0x1234,
        server_tick: 0x0102_0304,
        phase: SnapshotPhase::Buy,
        score_ct: 9,
        score_t: 8,
        last_input_tick: 0x0A0B_0C0D,
    };
    let mut buffer = [0xAA_u8; SNAPSHOT_HEADER_LEN];
    let written = h.encode_into(&mut buffer).expect("encode header");
    assert_eq!(written, 15);
    assert_eq!(SnapshotHeader::WIRE_SIZE, 15);
    assert_eq!(SNAPSHOT_HEADER_LEN, 15);
    assert_eq!(buffer[0], PKT_SNAPSHOT);
    assert_eq!(buffer[1], 5);
    assert_eq!(&buffer[2..4], &[0x34, 0x12]);
    assert_eq!(&buffer[4..8], &[0x04, 0x03, 0x02, 0x01]);
    assert_eq!(buffer[8], SnapshotPhase::Buy.as_u8());
    assert_eq!(buffer[9], 9);
    assert_eq!(buffer[10], 8);
    assert_eq!(&buffer[11..15], &[0x0D, 0x0C, 0x0B, 0x0A]);
    assert_eq!(SnapshotHeader::decode(&buffer), Ok(h));

    let mut too_short = [0_u8; SNAPSHOT_HEADER_LEN - 1];
    assert_eq!(
        h.encode_into(&mut too_short),
        Err(SnapshotError::Wire(WireError::Truncated))
    );
    for len in 0..SNAPSHOT_HEADER_LEN {
        assert_eq!(
            SnapshotHeader::decode(&buffer[..len]),
            Err(SnapshotError::Wire(WireError::Truncated))
        );
    }
    let mut trailing = [0_u8; SNAPSHOT_HEADER_LEN + 1];
    trailing[..SNAPSHOT_HEADER_LEN].copy_from_slice(&buffer);
    assert_eq!(
        SnapshotHeader::decode(&trailing),
        Err(SnapshotError::Wire(WireError::TrailingBytes))
    );
}

/// Player state is exactly 31 B serialized with the documented offsets.
#[test]
fn player_state_is_31_bytes_with_the_documented_offsets() {
    let s = PlayerState {
        id: 4,
        pos: Vec3::new(1.0, 2.0, -3.0),
        vel: Vec3::new(0.5, -0.25, 4.0),
        yaw: 9000,
        pitch: -1500,
        hp: 77,
        flags: SNAPSHOT_FLAG_CROUCHED | SNAPSHOT_FLAG_ON_GROUND | SNAPSHOT_FLAG_SHOOTING,
    };
    assert_eq!(PlayerState::WIRE_SIZE, 31);
    assert_eq!(SNAPSHOT_PLAYER_LEN, 31);
    let mut buffer = [0xAA_u8; SNAPSHOT_PLAYER_LEN];
    let written = s.encode_into(&mut buffer).expect("encode state");
    assert_eq!(written, 31);
    // id 0, pos 1-12, vel 13-24, yaw 25-26, pitch 27-28, hp 29, flags 30.
    assert_eq!(buffer[0], 4);
    assert_eq!(&buffer[1..5], &1.0_f32.to_le_bytes());
    assert_eq!(&buffer[5..9], &2.0_f32.to_le_bytes());
    assert_eq!(&buffer[9..13], &(-3.0_f32).to_le_bytes());
    assert_eq!(&buffer[13..17], &0.5_f32.to_le_bytes());
    assert_eq!(&buffer[17..21], &(-0.25_f32).to_le_bytes());
    assert_eq!(&buffer[21..25], &4.0_f32.to_le_bytes());
    assert_eq!(&buffer[25..27], &9000_i16.to_le_bytes());
    assert_eq!(&buffer[27..29], &(-1500_i16).to_le_bytes());
    assert_eq!(buffer[29], 77);
    assert_eq!(
        buffer[30],
        SNAPSHOT_FLAG_CROUCHED | SNAPSHOT_FLAG_ON_GROUND | SNAPSHOT_FLAG_SHOOTING
    );
    assert_eq!(PlayerState::decode(&buffer), Ok(s));

    let mut short = [0_u8; SNAPSHOT_PLAYER_LEN - 1];
    assert_eq!(
        s.encode_into(&mut short),
        Err(SnapshotError::Wire(WireError::Truncated))
    );
    for len in 0..SNAPSHOT_PLAYER_LEN {
        assert_eq!(
            PlayerState::decode(&buffer[..len]),
            Err(SnapshotError::Wire(WireError::Truncated))
        );
    }
    let mut trailing = [0_u8; SNAPSHOT_PLAYER_LEN + 1];
    trailing[..SNAPSHOT_PLAYER_LEN].copy_from_slice(&buffer);
    assert_eq!(
        PlayerState::decode(&trailing),
        Err(SnapshotError::Wire(WireError::TrailingBytes))
    );
}

/// Payload = `15 + N * 31`; N = 0/1/5/10 -> 15/46/170/325 B. Channel 1 and
/// within the 1,200 B real-time budget.
#[test]
fn payload_sizes_follow_15_plus_n_times_31() {
    assert_eq!(SNAPSHOT_MAX_PLAYERS, MAX_PLAYERS);
    assert_eq!(SNAPSHOT_MAX_LEN, 325);
    assert_eq!(PacketType::Snapshot.channel(), CHANNEL_REALTIME);
    assert_eq!(CHANNEL_REALTIME, 1);
    assert_eq!(PacketType::Snapshot.channel(), 1);
    const {
        assert!(SNAPSHOT_MAX_LEN <= 1200, "real-time payload budget");
    }
    // There is no PKT_ACK_INPUT in the protocol; the feedback is this header.
    assert_eq!(PacketType::Snapshot.as_u8(), PKT_SNAPSHOT);

    let states: Vec<PlayerState> = (0..10_u8).map(state).collect();
    let history = SnapshotHistory::new();
    for (n, expected) in [(0_usize, 15_usize), (1, 46), (5, 170), (10, 325)] {
        let snapshot =
            build_snapshot(header(0, 640, 0), &states[..n], &history, 1).expect("build snapshot");
        assert_eq!(
            snapshot.header.num_players,
            u8::try_from(n).expect("count fits u8")
        );
        assert_eq!(snapshot.payload_len(), expected);
        assert_eq!(
            Snapshot::encoded_len(u8::try_from(n).expect("count fits u8")),
            expected
        );
        let (bytes, written) = encode(&snapshot);
        assert_eq!(written, expected);
        let decoded = Snapshot::decode(&bytes[..written]).expect("decode snapshot");
        assert_eq!(decoded, snapshot);
        assert_eq!(usize::from(decoded.header.num_players), n);
        for (index, expected_state) in states.iter().enumerate().take(n) {
            let player = decoded.player(index).expect("player in range");
            assert_eq!(player.id, u8::try_from(index).expect("slot fits u8"));
            assert_eq!(*player, *expected_state);
        }
        assert!(decoded.player(n).is_none());
    }
}

/// Golden bytes of one N = 1 snapshot (46 B): header then one 31 B state.
#[test]
fn golden_bytes_of_one_snapshot() {
    let snapshot = Snapshot {
        header: SnapshotHeader {
            num_players: 1,
            round: 7,
            server_tick: 0x0102_0304,
            phase: SnapshotPhase::Active,
            score_ct: 3,
            score_t: 2,
            last_input_tick: 0x0A0B_0C0D,
        },
        players: [
            PlayerState {
                id: 0,
                pos: Vec3::new(1.0, 2.0, -3.0),
                vel: Vec3::new(0.5, -0.25, 0.0),
                yaw: 9000,
                pitch: -1500,
                hp: 100,
                flags: 0x05,
            },
            PlayerState::ZERO,
            PlayerState::ZERO,
            PlayerState::ZERO,
            PlayerState::ZERO,
            PlayerState::ZERO,
            PlayerState::ZERO,
            PlayerState::ZERO,
            PlayerState::ZERO,
            PlayerState::ZERO,
        ],
    };
    let expected: [u8; 46] = [
        0x01, 0x01, 0x07, 0x00, 0x04, 0x03, 0x02, 0x01, 0x02, 0x03, 0x02, 0x0D, 0x0C, 0x0B, 0x0A,
        0x00, // id
        0x00, 0x00, 0x80, 0x3F, // pos.x = 1.0
        0x00, 0x00, 0x00, 0x40, // pos.y = 2.0
        0x00, 0x00, 0x40, 0xC0, // pos.z = -3.0
        0x00, 0x00, 0x00, 0x3F, // vel.x = 0.5
        0x00, 0x00, 0x80, 0xBE, // vel.y = -0.25
        0x00, 0x00, 0x00, 0x00, // vel.z = 0.0
        0x28, 0x23, // yaw 9000
        0x24, 0xFA, // pitch -1500
        0x64, // hp 100
        0x05, // flags
    ];
    let (buffer, written) = encode(&snapshot);
    assert_eq!(written, 46);
    assert_eq!(&buffer[..written], &expected);
    assert_eq!(Snapshot::decode(&expected), Ok(snapshot));
}

/// The recipient entry carries the authoritative state at `lastInputTick`;
/// the others carry their state at `server_tick`.
#[test]
fn recipient_gets_its_state_at_last_input_tick() {
    let mut history = SnapshotHistory::new();
    assert!(history.record(2, 100, Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 5.0, 6.0)));
    assert!(history.record(
        2,
        105,
        Vec3::new(7.0, 8.0, 9.0),
        Vec3::new(-1.0, -2.0, -3.0)
    ));
    assert!(history.record(2, 110, Vec3::new(99.0, 99.0, 99.0), Vec3::ZERO));

    let states = [state(0), state(1), state(2)];
    let h = header(0, 110, 105);
    let snapshot = build_snapshot(h, &states, &history, 2).expect("snapshot");

    let recipient = snapshot.player(2).expect("recipient entry");
    assert_eq!(recipient.id, 2);
    assert_eq!(recipient.pos, Vec3::new(7.0, 8.0, 9.0));
    assert_eq!(recipient.vel, Vec3::new(-1.0, -2.0, -3.0));
    // The rest of the recipient's fields stay those of the current state.
    assert_eq!(recipient.yaw, states[2].yaw);
    assert_eq!(recipient.pitch, states[2].pitch);
    assert_eq!(recipient.hp, states[2].hp);
    assert_eq!(recipient.flags, states[2].flags);
    // The others use their state at server_tick.
    assert_eq!(*snapshot.player(0).expect("slot 0"), states[0]);
    assert_eq!(*snapshot.player(1).expect("slot 1"), states[1]);
    assert_eq!(snapshot.header.server_tick, 110);
    assert_eq!(snapshot.header.last_input_tick, 105);

    // Missing history, tick 0 and a future tick all keep the current state.
    let missing = build_snapshot(header(0, 110, 106), &states, &history, 2).expect("snapshot");
    assert_eq!(missing.player(2).expect("slot 2").pos, states[2].pos);
    let no_input = build_snapshot(header(0, 110, 0), &states, &history, 2).expect("snapshot");
    assert_eq!(no_input.player(2).expect("slot 2").pos, states[2].pos);
    let future = build_snapshot(header(0, 100, 105), &states, &history, 2).expect("snapshot");
    assert_eq!(future.player(2).expect("slot 2").pos, states[2].pos);
    // Unknown recipient slot leaves every state untouched.
    let unknown = build_snapshot(header(0, 110, 105), &states, &history, 9).expect("snapshot");
    assert_eq!(unknown.player(2).expect("slot 2").pos, states[2].pos);
    // States supplied out of order are sorted by slot.
    let unordered = [state(3), state(0), state(2)];
    let sorted = build_snapshot(header(0, 110, 105), &unordered, &history, 2).expect("snapshot");
    assert_eq!(sorted.player(0).expect("first").id, 0);
    assert_eq!(sorted.player(1).expect("second").id, 2);
    assert_eq!(sorted.player(2).expect("third").id, 3);
    assert_eq!(
        sorted.player(1).expect("recipient").pos,
        Vec3::new(7.0, 8.0, 9.0)
    );
}

/// Unicast: two clients get different packets, each with its own
/// `lastInputTick` and its own historical state.
#[test]
fn each_client_receives_packet_with_its_own_last_input_tick() {
    let mut history = SnapshotHistory::new();
    assert!(history.record(1, 200, Vec3::new(11.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)));
    assert!(history.record(
        2,
        150,
        Vec3::new(-22.0, 0.0, 0.0),
        Vec3::new(-1.0, 0.0, 0.0)
    ));
    let states = [state(0), state(1), state(2)];
    let base = header(0, 210, 0);
    let packet_for = |slot: u8, last: u32| {
        let mut h = base;
        h.last_input_tick = last;
        let snapshot = build_snapshot(h, &states, &history, slot).expect("snapshot");
        let (bytes, written) = encode(&snapshot);
        (snapshot, bytes, written)
    };
    let (first, bytes_a, written_a) = packet_for(1, 200);
    let (second, bytes_b, written_b) = packet_for(2, 150);
    assert_eq!(written_a, written_b);
    assert_ne!(&bytes_a[..written_a], &bytes_b[..written_b]);
    assert_eq!(Snapshot::decode(&bytes_a[..written_a]), Ok(first));
    assert_eq!(Snapshot::decode(&bytes_b[..written_b]), Ok(second));

    let decoded_a = Snapshot::decode(&bytes_a[..written_a]).expect("decode A");
    assert_eq!(decoded_a.header.last_input_tick, 200);
    assert_eq!(
        decoded_a.player(1).expect("slot 1").pos,
        Vec3::new(11.0, 0.0, 0.0)
    );
    assert_eq!(decoded_a.player(2).expect("slot 2").pos, states[2].pos);

    let decoded_b = Snapshot::decode(&bytes_b[..written_b]).expect("decode B");
    assert_eq!(decoded_b.header.last_input_tick, 150);
    assert_eq!(
        decoded_b.player(2).expect("slot 2").pos,
        Vec3::new(-22.0, 0.0, 0.0)
    );
    assert_eq!(decoded_b.player(1).expect("slot 1").pos, states[1].pos);
}

/// Truncated, N > 10, duplicate/out-of-order/out-of-range id, NaN/Inf,
/// reserved flags, bad hp, unknown phase, wrong type and trailing bytes are
/// all discarded without a panic.
#[test]
fn malformed_snapshots_are_discarded() {
    let states = [state(0), state(1)];
    let history = SnapshotHistory::new();
    let snapshot = build_snapshot(header(0, 64, 0), &states, &history, 1).expect("snapshot");
    let (buffer, written) = encode(&snapshot);
    assert_eq!(written, 15 + 2 * 31);
    for len in 0..written {
        assert_eq!(
            Snapshot::decode(&buffer[..len]),
            Err(SnapshotError::Wire(WireError::Truncated)),
            "prefix of {len} bytes"
        );
    }

    // Wrong type byte.
    let mut wrong_type = buffer;
    wrong_type[0] = 0x02;
    assert_eq!(
        Snapshot::decode(&wrong_type[..written]),
        Err(SnapshotError::Wire(WireError::InvalidType))
    );

    // Trailing bytes.
    let mut longer = [0_u8; SNAPSHOT_MAX_LEN];
    longer[..written].copy_from_slice(&buffer[..written]);
    assert_eq!(
        Snapshot::decode(&longer[..=written]),
        Err(SnapshotError::Wire(WireError::TrailingBytes))
    );

    // num_jugadores > 10.
    let mut too_many = buffer;
    too_many[1] = 11;
    assert_eq!(
        Snapshot::decode(&too_many[..written]),
        Err(SnapshotError::TooManyPlayers)
    );
    let mut header_bytes = [0_u8; SNAPSHOT_HEADER_LEN];
    let mut too_many_header = header(11, 64, 0);
    too_many_header.num_players = 11;
    assert_eq!(
        too_many_header.encode_into(&mut header_bytes),
        Err(SnapshotError::TooManyPlayers)
    );
    assert_eq!(
        build_snapshot(header(0, 64, 0), &[state(0); 11], &history, 1).err(),
        Some(SnapshotError::TooManyPlayers)
    );

    // Duplicate id: copy state 0 over state 1.
    let mut duplicate = buffer;
    let first_state = duplicate[15..46].to_vec();
    duplicate[46..77].copy_from_slice(&first_state);
    assert_eq!(
        Snapshot::decode(&duplicate[..written]),
        Err(SnapshotError::DuplicateSlot)
    );

    // Out-of-order ids: state 3 then state 1.
    let mut out_of_order = buffer;
    out_of_order[15] = 3;
    out_of_order[46] = 1;
    assert_eq!(
        Snapshot::decode(&out_of_order[..written]),
        Err(SnapshotError::OutOfOrder)
    );

    // Slot out of range.
    let mut bad_slot = buffer;
    bad_slot[46] = 10;
    assert_eq!(
        Snapshot::decode(&bad_slot[..written]),
        Err(SnapshotError::SlotOutOfRange)
    );

    // NaN and Inf in position and velocity.
    for offset in [16_usize, 32, 20, 36] {
        let mut nan = buffer;
        nan[offset..offset + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(
            Snapshot::decode(&nan[..written]),
            Err(SnapshotError::NonFinite),
            "NaN at offset {offset}"
        );
        let mut inf = buffer;
        inf[offset..offset + 4].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert_eq!(
            Snapshot::decode(&inf[..written]),
            Err(SnapshotError::NonFinite),
            "Inf at offset {offset}"
        );
    }
    let mut bad_state = state(0);
    bad_state.pos.x = f32::NAN;
    let mut state_buffer = [0_u8; SNAPSHOT_PLAYER_LEN];
    assert_eq!(
        bad_state.encode_into(&mut state_buffer),
        Err(SnapshotError::NonFinite)
    );

    // Reserved flag bits, hp > 100 and unknown phase.
    let mut reserved = buffer;
    reserved[15 + 30] |= SNAPSHOT_FLAG_RESERVED_MASK;
    assert_eq!(
        Snapshot::decode(&reserved[..written]),
        Err(SnapshotError::ReservedBits)
    );
    let mut bad_hp = buffer;
    bad_hp[15 + 29] = SNAPSHOT_MAX_HP + 1;
    assert_eq!(
        Snapshot::decode(&bad_hp[..written]),
        Err(SnapshotError::InvalidHp)
    );
    let mut bad_phase = buffer;
    bad_phase[8] = 9;
    assert_eq!(
        Snapshot::decode(&bad_phase[..written]),
        Err(SnapshotError::UnknownPhase)
    );

    // Encode validates the same rules.
    let mut duplicate_states = snapshot;
    duplicate_states.players[1] = duplicate_states.players[0];
    duplicate_states.header.num_players = 2;
    let mut out = [0_u8; SNAPSHOT_MAX_LEN];
    assert_eq!(
        duplicate_states.encode_into(&mut out),
        Err(SnapshotError::DuplicateSlot)
    );
    let mut unordered_states = snapshot;
    unordered_states.players[0].id = 4;
    unordered_states.players[1].id = 1;
    assert_eq!(
        unordered_states.encode_into(&mut out),
        Err(SnapshotError::OutOfOrder)
    );
    let duplicate_input = build_snapshot(header(0, 64, 0), &[state(2), state(2)], &history, 1);
    assert_eq!(duplicate_input.err(), Some(SnapshotError::DuplicateSlot));
}

/// History keeps 128 ticks per slot and drops the oldest on overwrite.
#[test]
fn history_keeps_128_ticks_and_drops_the_oldest() {
    assert_eq!(SNAPSHOT_HISTORY_TICKS, 128);
    assert_eq!(HistoryEntry::SIZE, 28);
    assert_eq!(core::mem::size_of::<HistoryEntry>(), HistoryEntry::SIZE);
    assert_eq!(SnapshotHistory::BYTES, 10 * 128 * 28);
    assert_eq!(SnapshotHistory::BYTES, 35_840);

    let mut history = SnapshotHistory::new();
    for tick in 1..=200_u32 {
        let pos = Vec3::new(f32::from(u8::try_from(tick).unwrap_or(0)), 0.0, 0.0);
        assert!(history.record(3, tick, pos, Vec3::ZERO));
    }
    // Ticks 73..=200 are the 128 retained entries; tick 72 was overwritten.
    assert_eq!(history.lookup(3, 72), None);
    let oldest = history.lookup(3, 73).expect("oldest retained");
    assert_eq!(oldest.tick, 73);
    assert_eq!(oldest.pos.x, 73.0);
    let newest = history.lookup(3, 200).expect("newest");
    assert_eq!(newest.tick, 200);
    assert_eq!(newest.pos.x, 200.0);
    // A stale ring slot with another tick does not match.
    assert_eq!(history.lookup(3, 72 + 128), history.lookup(3, 200));
    assert_eq!(history.lookup(3, 7), None);
    // Other slots and invalid inputs are independent or refused.
    assert_eq!(history.lookup(4, 200), None);
    assert!(!history.record(10, 1, Vec3::ZERO, Vec3::ZERO));
    assert!(!history.record(3, 201, Vec3::new(f32::NAN, 0.0, 0.0), Vec3::ZERO));
    assert_eq!(history.lookup(3, 201), None);

    // u32 wrap: the ring index is the tick modulo 128.
    let mut wrap = SnapshotHistory::new();
    let tick = u32::MAX;
    assert!(wrap.record(1, tick, Vec3::new(5.0, 0.0, 0.0), Vec3::ZERO));
    assert!(wrap.record(1, 0, Vec3::new(6.0, 0.0, 0.0), Vec3::ZERO));
    assert!(wrap.record(1, 1, Vec3::new(7.0, 0.0, 0.0), Vec3::ZERO));
    assert_eq!(wrap.lookup(1, tick).map(|entry| entry.pos.x), Some(5.0));
    assert_eq!(wrap.lookup(1, 0).map(|entry| entry.pos.x), Some(6.0));
    assert_eq!(wrap.lookup(1, 1).map(|entry| entry.pos.x), Some(7.0));

    // Clearing a slot removes every entry of that slot only.
    assert!(wrap.record(2, 1, Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO));
    wrap.clear_slot(1);
    assert_eq!(wrap.lookup(1, 1), None);
    assert!(wrap.lookup(2, 1).is_some());
}

/// 20 Hz over the 64 Hz tick accumulator: 20 snapshots per second, no drift.
#[test]
fn scheduler_accumulates_twenty_hz_over_sixty_four_hz() {
    assert_eq!(SNAPSHOT_RATE_HZ, 20);
    assert_eq!(SNAPSHOT_TICK_UNITS, 5);
    assert_eq!(SNAPSHOT_PERIOD_UNITS, 16);
    let mut scheduler = SnapshotScheduler::new();
    let mut due_ticks = [0_u32; 200];
    let mut due_count = 0_usize;
    for tick in 1..=640_u32 {
        if scheduler.tick() {
            if let Some(slot) = due_ticks.get_mut(due_count) {
                *slot = tick;
            }
            due_count += 1;
        }
        assert!(scheduler.accumulator() < SNAPSHOT_PERIOD_UNITS);
    }
    // 640 ticks = 10 s at 64 Hz -> 200 snapshots at 20 Hz.
    assert_eq!(due_count, 200);
    let due = due_ticks.get(..due_count).unwrap_or(&[]);
    assert_eq!(due.first(), Some(&4));
    // The first 64 ticks contain exactly 20 snapshots and the spacing stays
    // within 3–4 ticks (64 / 20 = 3.2).
    let first_second = due.iter().filter(|&&tick| tick <= 64).count();
    assert_eq!(first_second, 20);
    for pair in due.windows(2) {
        let gap = pair[1] - pair[0];
        assert!((3..=4).contains(&gap), "gap {gap} out of range");
    }
}

/// Building, recording, looking up, encoding and decoding allocate nothing.
#[test]
fn snapshot_path_allocates_nothing() {
    let states: Vec<PlayerState> = (0..4_u8).map(state).collect();
    let mut history = SnapshotHistory::new();
    assert_no_alloc(|| {
        let mut buffer = [0_u8; SNAPSHOT_MAX_LEN];
        for step in 1..=ALLOC_CYCLES {
            let tick = step * 5;
            for slot in 0..4_u8 {
                let pos = Vec3::new(
                    f32::from(slot),
                    f32::from(u8::try_from(tick % 128).unwrap_or(0)),
                    0.0,
                );
                assert!(history.record(slot, tick, pos, Vec3::ZERO));
            }
            let _ = history.lookup(2, tick);
            let mut snapshot =
                build_snapshot(header(0, tick, tick), &states, &history, 2).expect("snapshot");
            snapshot.header.phase = SnapshotPhase::Active;
            let written = snapshot.encode_into(&mut buffer).expect("encode");
            let decoded = Snapshot::decode(&buffer[..written]).expect("decode");
            assert_eq!(decoded.header.num_players, 4);
        }
    });
}
