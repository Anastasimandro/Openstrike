// Copyright (c) 2026 OpenStrike Project
// input_queue.rs is part of OpenStrike.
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

//! Input queue and tick application of task `13b-2`
//! (`multiplayer/03_INPUT_Y_EVENTOS.md` §2–5).

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::net::input_queue::{
    InputQueues, InputReject, INPUT_QUEUE_CAPACITY, INPUT_RATE_MAX, INPUT_RATE_WINDOW_TICKS,
    INPUT_REPEAT_TICKS,
};
use openstrike_core::net::protocol::{
    InputCmd, InputError, WireError, INPUT_CMD_LEN, INPUT_FLAG_CROUCH, INPUT_FLAG_FIRE,
    INPUT_FLAG_JUMP, INPUT_FLAG_RELOAD, INPUT_FLAG_RESERVED_MASK, INPUT_FLAG_USE, INPUT_FLAG_WALK,
    INPUT_PACKET_LEN, PKT_INPUT,
};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 1_000;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 8;

fn command(tick: u32) -> InputCmd {
    InputCmd {
        tick,
        wish_x: 0.6,
        wish_z: -0.8,
        yaw: 9000,
        pitch: -1500,
        flags: INPUT_FLAG_JUMP | INPUT_FLAG_FIRE,
    }
}

fn packet(cmd: &InputCmd) -> [u8; INPUT_PACKET_LEN] {
    let mut buf = [0_u8; INPUT_PACKET_LEN];
    cmd.encode_packet_into(&mut buf).expect("encode packet");
    buf
}

/// 18 B packet = 1 B type + 17 B `InputCmd`, little-endian, exact offsets.
#[test]
fn packet_layout_is_exact_and_round_trips() {
    let cmd = InputCmd {
        tick: 0x0102_0304,
        wish_x: 0.5,
        wish_z: -0.25,
        yaw: -1234,
        pitch: 5678,
        flags: INPUT_FLAG_JUMP | INPUT_FLAG_RELOAD,
    };
    let mut payload = [0xAA_u8; INPUT_CMD_LEN];
    assert_eq!(cmd.encode_into(&mut payload), Ok(INPUT_CMD_LEN));
    assert_eq!(&payload[0..4], &[0x04, 0x03, 0x02, 0x01]);
    assert_eq!(payload[4..8], 0.5_f32.to_le_bytes());
    assert_eq!(payload[8..12], (-0.25_f32).to_le_bytes());
    assert_eq!(payload[12..14], (-1234_i16).to_le_bytes());
    assert_eq!(payload[14..16], 5678_i16.to_le_bytes());
    assert_eq!(payload[16], INPUT_FLAG_JUMP | INPUT_FLAG_RELOAD);
    assert_eq!(InputCmd::decode(&payload), Ok(cmd));

    let mut wire = [0xAA_u8; INPUT_PACKET_LEN];
    assert_eq!(cmd.encode_packet_into(&mut wire), Ok(INPUT_PACKET_LEN));
    assert_eq!(wire[0], PKT_INPUT);
    assert_eq!(&wire[1..], &payload[..]);
    assert_eq!(InputCmd::decode_packet(&wire), Ok(cmd));

    // Short buffers and extra bytes are refused on both forms.
    let mut short_payload = [0_u8; INPUT_CMD_LEN - 1];
    assert_eq!(
        cmd.encode_into(&mut short_payload),
        Err(WireError::Truncated)
    );
    let mut short_wire = [0_u8; INPUT_PACKET_LEN - 1];
    assert_eq!(
        cmd.encode_packet_into(&mut short_wire),
        Err(WireError::Truncated)
    );
    for len in 0..INPUT_CMD_LEN {
        assert_eq!(InputCmd::decode(&payload[..len]), Err(WireError::Truncated));
    }
    for len in 0..INPUT_PACKET_LEN {
        assert_eq!(
            InputCmd::decode_packet(&wire[..len]),
            Err(WireError::Truncated)
        );
    }
    let mut wrong_type = wire;
    wrong_type[0] = 0x01;
    assert_eq!(
        InputCmd::decode_packet(&wrong_type),
        Err(WireError::InvalidType)
    );
    let mut longer = [0_u8; INPUT_PACKET_LEN + 1];
    longer[..INPUT_PACKET_LEN].copy_from_slice(&wire);
    assert_eq!(
        InputCmd::decode_packet(&longer),
        Err(WireError::TrailingBytes)
    );
    let mut longer_payload = [0_u8; INPUT_CMD_LEN + 1];
    longer_payload[..INPUT_CMD_LEN].copy_from_slice(&payload);
    assert_eq!(
        InputCmd::decode(&longer_payload),
        Err(WireError::TrailingBytes)
    );
}

/// NaN, Inf, length > 1 and reserved flag bits are rejected; the boundary
/// values are accepted.
#[test]
fn validation_rejects_non_finite_long_wish_and_reserved_bits() {
    let base = command(10);
    assert_eq!(base.validate(), Ok(()));

    let mut nan = base;
    nan.wish_x = f32::NAN;
    assert_eq!(nan.validate(), Err(InputError::NonFinite));
    let mut inf = base;
    inf.wish_z = f32::INFINITY;
    assert_eq!(inf.validate(), Err(InputError::NonFinite));
    let mut neg_inf = base;
    neg_inf.wish_x = f32::NEG_INFINITY;
    assert_eq!(neg_inf.validate(), Err(InputError::NonFinite));

    let mut long = base;
    long.wish_x = 0.8;
    long.wish_z = 0.8;
    assert_eq!(long.validate(), Err(InputError::WishTooLong));
    let mut unit = base;
    unit.wish_x = 1.0;
    unit.wish_z = 0.0;
    assert_eq!(unit.validate(), Ok(()));
    let mut zero = base;
    zero.wish_x = 0.0;
    zero.wish_z = 0.0;
    assert_eq!(zero.validate(), Ok(()));

    for bit in [0x40_u8, 0x80_u8, 0xC0_u8] {
        let mut bad = base;
        bad.flags = bit;
        assert_eq!(bad.validate(), Err(InputError::ReservedBits));
    }
    let mut all_valid = base;
    all_valid.flags = INPUT_FLAG_JUMP
        | INPUT_FLAG_CROUCH
        | INPUT_FLAG_WALK
        | INPUT_FLAG_FIRE
        | INPUT_FLAG_RELOAD
        | INPUT_FLAG_USE;
    assert_eq!(all_valid.flags & INPUT_FLAG_RESERVED_MASK, 0);
    assert_eq!(all_valid.validate(), Ok(()));

    // The queue refuses an invalid command and counts it, storing nothing.
    let mut queues = InputQueues::new();
    assert_eq!(
        queues.receive_cmd(1, nan, 10),
        Err(InputReject::Invalid(InputError::NonFinite))
    );
    assert_eq!(queues.pending_len(1), Some(0));
    assert_eq!(queues.counters(1).expect("slot 1").invalid, 1);
}

/// A valid input is queued and applied on the next simulation tick in order.
#[test]
fn valid_input_is_applied_at_the_right_tick() {
    let mut queues = InputQueues::new();
    let first = command(64);
    let second = command(66);
    assert_eq!(queues.receive_packet(3, &packet(&first), 64), Ok(first));
    assert_eq!(queues.receive_packet(3, &packet(&second), 64), Ok(second));
    assert_eq!(queues.pending_len(3), Some(2));

    let applied = queues.apply_tick(3, 64);
    assert_eq!(applied.cmd, first);
    assert!(!applied.repeated);
    assert!(!applied.starved);
    assert_eq!(queues.last_input_tick(3), 64);

    let applied = queues.apply_tick(3, 65);
    assert_eq!(applied.cmd, second);
    assert!(!applied.repeated);
    assert!(!applied.starved);
    assert_eq!(queues.last_input_tick(3), 66);

    // Each slot has its own queue and last tick.
    assert_eq!(queues.pending_len(2), Some(0));
    assert_eq!(queues.last_input_tick(2), 0);

    // Another player's input is not applied to this slot.
    let other = command(64);
    assert_eq!(queues.receive_cmd(2, other, 64), Ok(()));
    let applied = queues.apply_tick(2, 64);
    assert_eq!(applied.cmd, other);
    assert_eq!(queues.last_input_tick(2), 64);
}

/// Duplicates, late inputs, ticks too far ahead and bad slots are discarded
/// and counted by reason; the u32 wrap uses a signed difference.
#[test]
fn duplicates_late_far_ahead_and_bad_slots_are_counted() {
    let mut queues = InputQueues::new();
    assert_eq!(queues.receive_cmd(1, command(100), 100), Ok(()));
    assert_eq!(
        queues.receive_cmd(1, command(100), 100),
        Err(InputReject::Duplicate)
    );
    assert_eq!(
        queues.receive_cmd(1, command(99), 100),
        Err(InputReject::Late)
    );
    // 100 + 128 = 228 is the last accepted tick ahead; 229 is out of window.
    assert_eq!(
        queues.receive_cmd(1, command(229), 100),
        Err(InputReject::FarAhead)
    );
    assert_eq!(queues.receive_cmd(1, command(228), 100), Ok(()));
    // Slots: host 0 and anything above 9 are refused.
    assert_eq!(
        queues.receive_cmd(0, command(101), 100),
        Err(InputReject::HostSlot)
    );
    assert_eq!(
        queues.receive_cmd(10, command(101), 100),
        Err(InputReject::UnknownPlayer)
    );
    assert_eq!(
        queues.receive_cmd(255, command(101), 100),
        Err(InputReject::UnknownPlayer)
    );
    assert_eq!(queues.host_slot_rejects(), 1);
    assert_eq!(queues.unknown_slot_rejects(), 2);
    let counters = queues.counters(1).expect("slot 1");
    assert_eq!(counters.duplicate, 1);
    assert_eq!(counters.late, 1);
    assert_eq!(counters.far_ahead, 1);
    assert_eq!(queues.pending_len(1), Some(2));

    // Wrap-around: host near u32::MAX, client tick just after the wrap.
    let mut wrapping = InputQueues::new();
    let host_tick = u32::MAX - 10;
    let after_wrap = 5_u32;
    assert_eq!(
        wrapping.receive_cmd(2, command(after_wrap), host_tick),
        Ok(())
    );
    assert_eq!(
        wrapping.receive_cmd(2, command(after_wrap), host_tick),
        Err(InputReject::Duplicate)
    );
    assert_eq!(
        wrapping.receive_cmd(2, command(4), host_tick),
        Err(InputReject::Late)
    );
    // after_wrap (5) is 16 ticks ahead of host_tick: +112 is exactly 128 ahead
    // and accepted, +113 is 129 ahead and refused.
    assert_eq!(
        wrapping.receive_cmd(2, command(after_wrap + 113), host_tick),
        Err(InputReject::FarAhead)
    );
    assert_eq!(
        wrapping.receive_cmd(2, command(after_wrap + 112), host_tick),
        Ok(())
    );
}

/// The queue holds 8 commands; the 9th is refused and counted.
#[test]
fn queue_is_bounded_at_eight_commands() {
    let mut queues = InputQueues::new();
    for offset in 0..INPUT_QUEUE_CAPACITY {
        let tick = 100 + u32::try_from(offset).unwrap_or(0);
        assert_eq!(queues.receive_cmd(4, command(tick), 100), Ok(()));
    }
    assert_eq!(queues.pending_len(4), Some(INPUT_QUEUE_CAPACITY));
    let overflow = 100 + u32::try_from(INPUT_QUEUE_CAPACITY).unwrap_or(0);
    assert_eq!(
        queues.receive_cmd(4, command(overflow), 100),
        Err(InputReject::QueueFull)
    );
    assert_eq!(queues.counters(4).expect("slot 4").queue_full, 1);
    assert_eq!(queues.pending_len(4), Some(INPUT_QUEUE_CAPACITY));
    // Draining returns the commands in tick order.
    for offset in 0..INPUT_QUEUE_CAPACITY {
        let tick = 100 + u32::try_from(offset).unwrap_or(0);
        let applied = queues.apply_tick(4, 100);
        assert_eq!(applied.cmd.tick, tick);
        assert!(!applied.repeated);
    }
    assert_eq!(queues.pending_len(4), Some(0));
}

/// At most 60 commands per 64-tick window per player; the window resets.
#[test]
fn rate_limit_allows_sixty_commands_per_second() {
    let mut queues = InputQueues::new();
    let host_tick = 1_000_u32;
    for offset in 0..INPUT_RATE_MAX {
        assert_eq!(
            queues.receive_cmd(5, command(host_tick + offset), host_tick),
            Ok(()),
            "command {offset} of the window"
        );
        // Drain so the 8-entry queue does not fill first.
        let _ = queues.apply_tick(5, host_tick);
    }
    assert_eq!(
        queues.receive_cmd(5, command(host_tick + INPUT_RATE_MAX), host_tick),
        Err(InputReject::RateLimited)
    );
    assert_eq!(queues.counters(5).expect("slot 5").rate_limited, 1);
    // A new window one second later accepts again.
    let next_host = host_tick + INPUT_RATE_WINDOW_TICKS;
    assert_eq!(
        queues.receive_cmd(5, command(next_host + 1), next_host),
        Ok(())
    );
}

/// The last input repeats for 4 ticks, then movement and buttons stop and
/// the starvation counter rises; a new input restarts the cycle.
#[test]
fn repeat_four_ticks_then_stop_and_count_starvation() {
    let mut queues = InputQueues::new();
    let input = InputCmd {
        tick: 64,
        wish_x: 1.0,
        wish_z: 0.0,
        yaw: 4500,
        pitch: -900,
        flags: INPUT_FLAG_JUMP | INPUT_FLAG_FIRE | INPUT_FLAG_USE,
    };
    assert_eq!(queues.receive_cmd(6, input, 64), Ok(()));
    let applied = queues.apply_tick(6, 64);
    assert_eq!(applied.cmd, input);
    assert!(!applied.repeated);

    for step in 1..=INPUT_REPEAT_TICKS {
        let applied = queues.apply_tick(6, 64 + step);
        assert!(applied.repeated, "tick {step} must repeat the last input");
        assert!(!applied.starved);
        assert_eq!(applied.cmd, input);
        assert_eq!(queues.last_input_tick(6), 64);
    }
    assert_eq!(queues.counters(6).expect("slot 6").starved, 0);

    // After the 4 repeats the movement and buttons are zero; orientation and
    // last tick stay readable, no edge is invented.
    let starved = queues.apply_tick(6, 69);
    assert!(starved.starved);
    assert!(!starved.repeated);
    assert_eq!(starved.cmd.wish_x, 0.0);
    assert_eq!(starved.cmd.wish_z, 0.0);
    assert_eq!(starved.cmd.flags, 0);
    assert_eq!(starved.cmd.yaw, 4500);
    assert_eq!(starved.cmd.pitch, -900);
    let starved_again = queues.apply_tick(6, 70);
    assert!(starved_again.starved);
    assert_eq!(queues.counters(6).expect("slot 6").starved, 2);

    // A new input is applied at once and restarts the repeat budget.
    let next = command(80);
    assert_eq!(queues.receive_cmd(6, next, 70), Ok(()));
    let applied = queues.apply_tick(6, 71);
    assert_eq!(applied.cmd, next);
    assert!(!applied.repeated);
    assert!(!applied.starved);
    assert_eq!(queues.last_input_tick(6), 80);
    for step in 1..=INPUT_REPEAT_TICKS {
        assert!(queues.apply_tick(6, 71 + step).repeated);
    }
    assert!(queues.apply_tick(6, 76).starved);
}

/// The host never waits for input: an empty slot returns neutral input at
/// once and does not count starvation before any input ever arrived.
#[test]
fn host_does_not_wait_for_input() {
    let mut queues = InputQueues::new();
    let applied = queues.apply_tick(7, 640);
    assert!(!applied.repeated);
    assert!(!applied.starved);
    assert_eq!(applied.cmd.tick, 640);
    assert_eq!(applied.cmd.wish_x, 0.0);
    assert_eq!(applied.cmd.wish_z, 0.0);
    assert_eq!(applied.cmd.flags, 0);
    assert_eq!(queues.counters(7).expect("slot 7").starved, 0);
    // Invalid slot also returns immediately with neutral input.
    let invalid = queues.apply_tick(200, 640);
    assert_eq!(invalid.cmd, InputCmd::zero(640));
    assert!(!invalid.starved);
    // 64 ticks simulate without any input arriving and never block.
    for tick in 640..704 {
        let applied = queues.apply_tick(7, tick);
        assert_eq!(applied.cmd.wish_x, 0.0);
        assert_eq!(applied.cmd.wish_z, 0.0);
    }
    assert_eq!(queues.counters(7).expect("slot 7").starved, 0);
}

/// Malformed packets and invalid commands are discarded and counted.
#[test]
fn malformed_packets_are_discarded_and_counted() {
    let mut queues = InputQueues::new();
    let good = packet(&command(10));
    assert_eq!(
        queues.receive_packet(1, &good[..17], 10),
        Err(InputReject::Malformed(WireError::Truncated))
    );
    let mut wrong_type = good;
    wrong_type[0] = 0x01;
    assert_eq!(
        queues.receive_packet(1, &wrong_type, 10),
        Err(InputReject::Malformed(WireError::InvalidType))
    );
    let mut nan = command(10);
    nan.wish_x = f32::NAN;
    let nan_packet = packet(&nan);
    assert_eq!(
        queues.receive_packet(1, &nan_packet, 10),
        Err(InputReject::Invalid(InputError::NonFinite))
    );
    let mut reserved = command(10);
    reserved.flags = 0x40;
    assert_eq!(
        queues.receive_cmd(1, reserved, 10),
        Err(InputReject::Invalid(InputError::ReservedBits))
    );
    let counters = queues.counters(1).expect("slot 1");
    assert_eq!(counters.malformed, 2);
    assert_eq!(counters.invalid, 2);
    assert_eq!(queues.pending_len(1), Some(0));
    assert_eq!(queues.last_input_tick(1), 0);
}

/// Removing a player clears its queue, repeat state and counters.
#[test]
fn remove_player_clears_the_slot() {
    let mut queues = InputQueues::new();
    assert_eq!(queues.receive_cmd(8, command(20), 20), Ok(()));
    let _ = queues.apply_tick(8, 20);
    let _ = queues.apply_tick(8, 25);
    queues.remove_player(8);
    assert_eq!(queues.pending_len(8), Some(0));
    assert_eq!(queues.last_input_tick(8), 0);
    assert_eq!(queues.counters(8), Some(Default::default()));
    let applied = queues.apply_tick(8, 26);
    assert!(!applied.repeated);
    assert!(!applied.starved);
    assert_eq!(applied.cmd, InputCmd::zero(26));
}

/// Receiving, validating and applying input allocates nothing on the heap.
#[test]
fn receive_and_apply_allocate_nothing() {
    let mut queues = InputQueues::new();
    let mut wire = [0_u8; INPUT_PACKET_LEN];
    assert_no_alloc(|| {
        for step in 0..ALLOC_CYCLES {
            let tick = 1 + step * 20;
            let cmd = command(tick);
            let _ = cmd.encode_packet_into(&mut wire);
            let _ = queues.receive_packet(1, &wire, tick);
            let _ = queues.receive_cmd(2, cmd, tick);
            let _ = queues.apply_tick(1, tick);
            let _ = queues.apply_tick(2, tick);
            let _ = queues.apply_tick(3, tick);
            let _ = queues.last_input_tick(1);
            let _ = queues.pending_len(2);
            let _ = queues.counters(1);
            if step % 5 == 0 {
                let _ = queues.apply_tick(1, tick + INPUT_REPEAT_TICKS + 1);
                queues.remove_player(2);
            }
        }
    });
    assert!(queues.last_input_tick(1) > 0);
}
