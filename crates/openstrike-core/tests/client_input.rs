// Copyright (c) 2026 OpenStrike Project
// client_input.rs is part of OpenStrike.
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

//! Client input of task `13c-1` (`multiplayer/03_INPUT_Y_EVENTOS.md` §2–3).

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::net::client_input::{
    ClientInput, ClientInputError, InputClock, LocalInput, INPUT_HISTORY_LEN,
};
use openstrike_core::net::protocol::{
    encode_pitch_x100, encode_yaw_x100, InputCmd, InputError, PacketType, CHANNEL_REALTIME,
    INPUT_CMD_LEN, INPUT_FLAG_CROUCH, INPUT_FLAG_FIRE, INPUT_FLAG_JUMP, INPUT_FLAG_RELOAD,
    INPUT_FLAG_RESERVED_MASK, INPUT_FLAG_USE, INPUT_FLAG_WALK, INPUT_PACKET_LEN, INPUT_RATE_HZ,
    PKT_INPUT,
};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 1_000;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 8;

/// One input period (33.334 ms) always crosses exactly one 30 Hz boundary.
const PERIOD_US: u64 = 33_334;

fn sample() -> LocalInput {
    LocalInput {
        wish_x: 0.6,
        wish_z: -0.8,
        yaw_degrees: 90.0,
        pitch_degrees: -15.0,
        flags: INPUT_FLAG_JUMP | INPUT_FLAG_FIRE,
    }
}

/// The packet is 18 B (1 + 17), the type byte is 0x02, it round-trips and
/// the stored copy equals what was sent.
#[test]
fn packet_is_eighteen_bytes_round_trips_and_matches_the_stored_copy() {
    assert_eq!(INPUT_CMD_LEN, 17);
    assert_eq!(INPUT_PACKET_LEN, 18);
    assert_eq!(INPUT_RATE_HZ, 30);
    assert_eq!(PacketType::Input.channel(), CHANNEL_REALTIME);
    assert_eq!(PacketType::Input.channel(), 1);
    assert!(PacketType::Input.is_realtime());

    let mut input = ClientInput::new();
    input.set_connected(true);
    let mut wire = [0xAA_u8; INPUT_PACKET_LEN];
    let sent = input
        .poll(PERIOD_US, sample(), &mut wire)
        .expect("valid sample")
        .expect("one command is due");

    assert_eq!(wire.len(), 18);
    assert_eq!(wire[0], PKT_INPUT);
    assert_eq!(wire[0], 0x02);
    assert_eq!(sent.tick, 0);
    assert_eq!(sent.wish_x, 0.6);
    assert_eq!(sent.wish_z, -0.8);
    assert_eq!(sent.yaw, 9000);
    assert_eq!(sent.pitch, -1500);
    assert_eq!(sent.flags, INPUT_FLAG_JUMP | INPUT_FLAG_FIRE);
    assert_eq!(InputCmd::decode_packet(&wire), Ok(sent));
    assert_eq!(InputCmd::decode(&wire[1..]), Ok(sent));
    assert_eq!(input.history_at(sent.tick), Some(sent));
    assert_eq!(input.last_sent(), Some(sent));
    assert_eq!(input.history_len(), 1);
    assert_eq!(input.sent_commands(), 1);
    // The stored command is byte-for-byte the packet that was encoded.
    let mut stored = [0_u8; INPUT_PACKET_LEN];
    sent.encode_packet_into(&mut stored).expect("encode");
    assert_eq!(stored, wire);
}

/// The 30 Hz accumulator sends 300 commands over 10 s of injected time,
/// independent of the 64 Hz tick and of the frame rate.
#[test]
fn thirty_hertz_over_ten_seconds_is_three_hundred_commands() {
    // 1 ms steps: exactly 10 000 frames.
    let mut input = ClientInput::new();
    input.set_connected(true);
    let mut wire = [0_u8; INPUT_PACKET_LEN];
    let mut sent = 0_u32;
    for step in 0..10_000_u32 {
        // The local 64 Hz tick advances independently (15625 µs).
        if step % 16 == 15 {
            input.advance_local_tick();
        }
        if input
            .poll(1_000, sample(), &mut wire)
            .expect("valid sample")
            .is_some()
        {
            sent += 1;
        }
    }
    assert_eq!(sent, 300);
    assert_eq!(input.sent_commands(), 300);
    assert_eq!(input.pending_sends(), 0);
    assert_eq!(input.poll(0, sample(), &mut wire), Ok(None));

    // Another frame rate: 16 ms frames for 10 s (625 frames, 10 s exactly).
    let mut other = ClientInput::new();
    other.set_connected(true);
    let mut other_sent = 0_u32;
    for step in 0..625_u32 {
        if step % 4 == 3 {
            other.advance_local_tick();
        }
        if other
            .poll(16_000, sample(), &mut wire)
            .expect("valid sample")
            .is_some()
        {
            other_sent += 1;
        }
    }
    // 625 × 16 ms = 10 s; with one poll per frame the outstanding sends are
    // drained afterwards.
    while other
        .poll(0, sample(), &mut wire)
        .expect("valid sample")
        .is_some()
    {}
    assert_eq!(other_sent, 300);
}

/// Nothing is sent or stored without an active connection, and a reconnect
/// does not burst the time spent disconnected.
#[test]
fn no_input_is_sent_without_a_connection() {
    let mut input = ClientInput::new();
    let mut wire = [0_u8; INPUT_PACKET_LEN];
    for _ in 0..1_000 {
        assert_eq!(input.poll(1_000, sample(), &mut wire), Ok(None));
    }
    assert_eq!(input.sent_commands(), 0);
    assert_eq!(input.pending_sends(), 0);
    assert_eq!(input.history_len(), 0);
    assert_eq!(input.last_sent(), None);
    assert_eq!(input.history_at(0), None);

    input.set_connected(true);
    // The disconnected time was not accumulated: 1 ms is not a period yet.
    assert_eq!(input.poll(1_000, sample(), &mut wire), Ok(None));
    assert!(input.poll(PERIOD_US, sample(), &mut wire).is_ok());

    // Disconnecting clears the clock and the pending sends.
    input.set_connected(false);
    assert!(!input.is_connected());
    assert_eq!(input.pending_sends(), 0);
    assert_eq!(input.poll(PERIOD_US, sample(), &mut wire), Ok(None));
    assert_eq!(input.sent_commands(), 1);
}

/// The local tick advances monotonically and wraps from `u32::MAX` to 0; the
/// history ring still finds entries on both sides of the wrap.
#[test]
fn local_tick_advances_and_wraps_with_u32() {
    let mut input = ClientInput::starting_at(u32::MAX - 1);
    assert_eq!(input.local_tick(), u32::MAX - 1);
    assert_eq!(input.advance_local_tick(), u32::MAX);
    assert_eq!(input.advance_local_tick(), 0);
    assert_eq!(input.advance_local_tick(), 1);

    let mut wrapping = ClientInput::starting_at(u32::MAX);
    wrapping.set_connected(true);
    let mut wire = [0_u8; INPUT_PACKET_LEN];
    let last = wrapping
        .poll(PERIOD_US, sample(), &mut wire)
        .expect("valid sample")
        .expect("first command");
    assert_eq!(last.tick, u32::MAX);
    assert_eq!(wrapping.advance_local_tick(), 0);
    let first = wrapping
        .poll(PERIOD_US, sample(), &mut wire)
        .expect("valid sample")
        .expect("second command");
    assert_eq!(first.tick, 0);
    assert_eq!(wrapping.history_at(u32::MAX), Some(last));
    assert_eq!(wrapping.history_at(0), Some(first));
    assert_eq!(wrapping.history_len(), 2);
}

/// The prediction ring holds the last 128 commands; older entries are
/// overwritten and no longer found.
#[test]
fn prediction_ring_keeps_the_last_128_commands() {
    assert_eq!(INPUT_HISTORY_LEN, 128);
    let mut input = ClientInput::starting_at(1_000);
    input.set_connected(true);
    let mut wire = [0_u8; INPUT_PACKET_LEN];
    for _ in 0..130_u32 {
        let _ = input
            .poll(PERIOD_US, sample(), &mut wire)
            .expect("valid sample")
            .expect("one send per period");
        input.advance_local_tick();
    }
    assert_eq!(input.sent_commands(), 130);
    assert_eq!(input.history_len(), INPUT_HISTORY_LEN);
    assert_eq!(input.history_at(1_000), None);
    assert_eq!(input.history_at(1_001), None);
    assert_eq!(input.history_at(1_002).map(|cmd| cmd.tick), Some(1_002));
    assert_eq!(input.history_at(1_129).map(|cmd| cmd.tick), Some(1_129));
    assert_eq!(input.history_at(1_130), None);
}

/// Invalid input is refused before anything is stored or counted as sent.
#[test]
fn invalid_input_is_not_sent_or_stored() {
    let mut input = ClientInput::new();
    input.set_connected(true);
    let mut wire = [0_u8; INPUT_PACKET_LEN];

    let mut nan = sample();
    nan.wish_x = f32::NAN;
    assert_eq!(
        input.poll(PERIOD_US, nan, &mut wire),
        Err(ClientInputError::Invalid(InputError::NonFinite))
    );

    let mut long = sample();
    long.wish_x = 0.8;
    long.wish_z = 0.8;
    assert_eq!(
        input.poll(0, long, &mut wire),
        Err(ClientInputError::Invalid(InputError::WishTooLong))
    );

    let mut reserved = sample();
    reserved.flags = INPUT_FLAG_RESERVED_MASK;
    assert_eq!(
        input.poll(0, reserved, &mut wire),
        Err(ClientInputError::Invalid(InputError::ReservedBits))
    );

    assert_eq!(input.sent_commands(), 0);
    assert_eq!(input.history_len(), 0);
    assert_eq!(input.last_sent(), None);
    // The pending send was not consumed by the failed attempts, so a valid
    // sample goes out without waiting another period.
    assert!(input
        .poll(0, sample(), &mut wire)
        .expect("valid sample")
        .is_some());
    assert_eq!(input.sent_commands(), 1);
    assert_eq!(input.pending_sends(), 0);
}

/// All six flag bits are accepted and the ordered flags survive the codec.
#[test]
fn every_valid_flag_bit_round_trips() {
    let mut input = ClientInput::new();
    input.set_connected(true);
    let mut wire = [0_u8; INPUT_PACKET_LEN];
    let mut flags_sample = sample();
    flags_sample.flags = INPUT_FLAG_JUMP
        | INPUT_FLAG_CROUCH
        | INPUT_FLAG_WALK
        | INPUT_FLAG_FIRE
        | INPUT_FLAG_RELOAD
        | INPUT_FLAG_USE;
    let sent = input
        .poll(PERIOD_US, flags_sample, &mut wire)
        .expect("valid sample")
        .expect("due");
    assert_eq!(sent.flags, 0x3F);
    assert_eq!(InputCmd::decode_packet(&wire), Ok(sent));
    assert_eq!(input.history_at(sent.tick), Some(sent));
}

/// Yaw and pitch follow the ×100 convention of `06`; yaw wraps into
/// [-180, 180), pitch clamps to `i16`, and non-finite angles become 0.
#[test]
fn angles_are_degrees_times_100_with_wrap_and_clamp() {
    assert_eq!(encode_yaw_x100(0.0), 0);
    assert_eq!(encode_yaw_x100(90.0), 9000);
    assert_eq!(encode_yaw_x100(-90.0), -9000);
    assert_eq!(encode_yaw_x100(180.0), -18_000);
    assert_eq!(encode_yaw_x100(270.0), -9000);
    assert_eq!(encode_yaw_x100(360.0), 0);
    assert_eq!(encode_yaw_x100(370.0), 1000);
    assert_eq!(encode_yaw_x100(-370.0), -1000);
    assert_eq!(encode_yaw_x100(f32::NAN), 0);
    assert_eq!(encode_yaw_x100(f32::INFINITY), 0);

    assert_eq!(encode_pitch_x100(0.0), 0);
    assert_eq!(encode_pitch_x100(12.34), 1234);
    assert_eq!(encode_pitch_x100(-89.0), -8900);
    assert_eq!(encode_pitch_x100(400.0), i16::MAX);
    assert_eq!(encode_pitch_x100(-400.0), i16::MIN);
    assert_eq!(encode_pitch_x100(f32::NEG_INFINITY), 0);
}

/// A long frame keeps the owed sends and drains them one per call.
#[test]
fn a_long_frame_drains_one_packet_per_poll() {
    let mut input = ClientInput::new();
    input.set_connected(true);
    let mut wire = [0_u8; INPUT_PACKET_LEN];
    let mut sent = 0_u32;
    assert!(input
        .poll(1_000_000, sample(), &mut wire)
        .expect("valid sample")
        .is_some());
    sent += 1;
    assert_eq!(input.pending_sends(), 29);
    while input
        .poll(0, sample(), &mut wire)
        .expect("valid sample")
        .is_some()
    {
        sent += 1;
    }
    assert_eq!(sent, 30);
    assert_eq!(input.pending_sends(), 0);
}

/// Building, encoding, storing and querying client input allocates nothing.
#[test]
fn client_input_poll_allocates_nothing() {
    let mut input = ClientInput::new();
    input.set_connected(true);
    let mut wire = [0_u8; INPUT_PACKET_LEN];
    let mut clock = InputClock::new();
    assert_no_alloc(|| {
        for step in 0..ALLOC_CYCLES {
            if step % 2 == 1 {
                input.advance_local_tick();
            }
            let _ = clock.advance_micros(1_000);
            let _ = input.poll(1_000, sample(), &mut wire);
            let _ = input.history_at(input.local_tick());
            let _ = input.last_sent();
            let _ = input.sent_commands();
            let _ = input.pending_sends();
        }
    });
    assert!(input.sent_commands() > 0);
    assert!(input.history_len() > 0);
}
