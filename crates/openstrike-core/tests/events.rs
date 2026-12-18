// Copyright (c) 2026 OpenStrike Project
// events.rs is part of OpenStrike.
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

//! Event protocol of task `13d-1` (`multiplayer/03_INPUT_Y_EVENTOS.md`
//! §6–7): `PKT_EVENTO` codec, sequence counter and deduplication window.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::net::events::{
    payload_len, Event, EventCounters, EventError, EventPayload, EventReject, EventSeq,
    EventWindows, EVENT_TICK_WINDOW, EVENT_WINDOW,
};
use openstrike_core::net::protocol::{
    PacketType, WireError, CHANNEL_EVENTS, EVENT_BUY, EVENT_BUY_LEN, EVENT_DEFUSE,
    EVENT_DEFUSE_LEN, EVENT_FIRE, EVENT_FIRE_LEN, EVENT_GRENADE, EVENT_GRENADE_LEN,
    EVENT_HEADER_LEN, EVENT_MAX_LEN, EVENT_PLANT, EVENT_PLANT_LEN, EVENT_RADIO, EVENT_RADIO_LEN,
    EVENT_RELOAD, EVENT_RELOAD_LEN, EVENT_SWITCH, EVENT_SWITCH_LEN, PKT_EVENTO,
};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Cycles of the allocation test, cut down for Miri.
#[cfg(not(miri))]
const ALLOC_CYCLES: u32 = 1_000;
#[cfg(miri)]
const ALLOC_CYCLES: u32 = 8;

fn all_payloads() -> [EventPayload; 8] {
    [
        EventPayload::Fire { weapon: 7, mode: 1 },
        EventPayload::Reload,
        EventPayload::Switch { slot: 3 },
        EventPayload::Grenade {
            grenade_type: 2,
            yaw: -9000,
            pitch: 4500,
        },
        EventPayload::Plant,
        EventPayload::Defuse { start: 1 },
        EventPayload::Buy {
            item: 12,
            quantity: 4,
        },
        EventPayload::Radio { message: 5 },
    ]
}

/// The 8 B header is exact and every event round-trips with its payload.
#[test]
fn header_is_eight_bytes_and_every_event_round_trips() {
    assert_eq!(EVENT_HEADER_LEN, 8);
    assert_eq!(Event::HEADER_SIZE, 8);
    assert_eq!(EVENT_MAX_LEN, 13);
    assert_eq!(PacketType::Event.as_u8(), PKT_EVENTO);
    assert_eq!(PacketType::Event.minimum_len(), EVENT_HEADER_LEN);

    let expected_ids = [
        EVENT_FIRE,
        EVENT_RELOAD,
        EVENT_SWITCH,
        EVENT_GRENADE,
        EVENT_PLANT,
        EVENT_DEFUSE,
        EVENT_BUY,
        EVENT_RADIO,
    ];
    let expected_lens = [
        EVENT_FIRE_LEN,
        EVENT_RELOAD_LEN,
        EVENT_SWITCH_LEN,
        EVENT_GRENADE_LEN,
        EVENT_PLANT_LEN,
        EVENT_DEFUSE_LEN,
        EVENT_BUY_LEN,
        EVENT_RADIO_LEN,
    ];
    assert_eq!(expected_ids, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(expected_lens, [2, 0, 1, 5, 0, 1, 2, 1]);

    for (index, payload) in all_payloads().into_iter().enumerate() {
        let id = expected_ids[index];
        let len = expected_lens[index];
        assert_eq!(payload.event_id(), id);
        assert_eq!(payload.wire_len(), len);
        assert_eq!(payload_len(id), Some(len));

        let event = Event::new(0x1234, 0x0102_0304, payload);
        assert_eq!(event.wire_len(), 8 + len);
        let mut buffer = [0xAA_u8; EVENT_MAX_LEN];
        let written = event.encode_into(&mut buffer).expect("encode");
        assert_eq!(written, 8 + len);
        // Header: tipo, seq (u16 LE), tick_cliente (u32 LE), evento.
        assert_eq!(buffer[0], PKT_EVENTO);
        assert_eq!(&buffer[1..3], &[0x34, 0x12]);
        assert_eq!(&buffer[3..7], &[0x04, 0x03, 0x02, 0x01]);
        assert_eq!(buffer[7], id);
        assert_eq!(Event::decode(&buffer[..written]), Ok(event));
    }
}

/// Golden bytes of every payload, field by field, little-endian.
#[test]
fn payload_bytes_are_exact() {
    let cases: [(EventPayload, &[u8]); 8] = [
        (
            EventPayload::Fire {
                weapon: 0x0A,
                mode: 0x02,
            },
            &[0x0A, 0x02],
        ),
        (EventPayload::Reload, &[]),
        (EventPayload::Switch { slot: 0x04 }, &[0x04]),
        (
            EventPayload::Grenade {
                grenade_type: 0x03,
                yaw: -1234,
                pitch: 5678,
            },
            &[0x03, 0x2E, 0xFB, 0x2E, 0x16],
        ),
        (EventPayload::Plant, &[]),
        (EventPayload::Defuse { start: 0x01 }, &[0x01]),
        (
            EventPayload::Buy {
                item: 0x11,
                quantity: 0x03,
            },
            &[0x11, 0x03],
        ),
        (EventPayload::Radio { message: 0x09 }, &[0x09]),
    ];
    for (payload, expected) in cases {
        let event = Event::new(0x0001, 0x0000_0040, payload);
        let mut buffer = [0_u8; EVENT_MAX_LEN];
        let written = event.encode_into(&mut buffer).expect("encode");
        assert_eq!(written, 8 + expected.len());
        assert_eq!(
            &buffer[0..8],
            &[0x07, 0x01, 0x00, 0x40, 0x00, 0x00, 0x00, payload.event_id()]
        );
        assert_eq!(&buffer[8..written], expected);
    }
}

/// Wrong payload length (short or extra), unknown event, wrong type and a
/// short header are refused with the documented error.
#[test]
fn malformed_packets_are_refused() {
    let event = Event::new(1, 10, EventPayload::Fire { weapon: 1, mode: 0 });
    let mut wire = [0_u8; EVENT_MAX_LEN];
    let written = event.encode_into(&mut wire).expect("encode");
    assert_eq!(written, 10);

    // Short payload: 8 B header + 1 B of the 2 B fire payload.
    assert_eq!(
        Event::decode(&wire[..9]),
        Err(EventError::WrongLength {
            event: EVENT_FIRE,
            expected: 2,
            actual: 1,
        })
    );
    // Extra bytes after the payload.
    let mut longer = [0_u8; EVENT_MAX_LEN];
    longer[..written].copy_from_slice(&wire[..written]);
    assert_eq!(
        Event::decode(&longer[..written + 1]),
        Err(EventError::WrongLength {
            event: EVENT_FIRE,
            expected: 2,
            actual: 3,
        })
    );
    // A reload with one payload byte is wrong too.
    let mut reload = [0_u8; 9];
    reload[..8].copy_from_slice(&[PKT_EVENTO, 0, 0, 0, 0, 0, 0, EVENT_RELOAD]);
    assert_eq!(
        Event::decode(&reload),
        Err(EventError::WrongLength {
            event: EVENT_RELOAD,
            expected: 0,
            actual: 1,
        })
    );
    // Unknown event byte: 0, 9 and 255.
    for unknown in [0_u8, 9, 255] {
        let mut packet = [0_u8; 8];
        packet[0] = PKT_EVENTO;
        packet[7] = unknown;
        assert_eq!(
            Event::decode(&packet),
            Err(EventError::UnknownEvent(unknown))
        );
    }
    // Wrong type byte.
    let mut wrong_type = wire;
    wrong_type[0] = 0x02;
    assert_eq!(
        Event::decode(&wrong_type[..written]),
        Err(EventError::Wire(WireError::InvalidType))
    );
    // Every prefix shorter than the 8 B header is truncated.
    for len in 0..8 {
        assert_eq!(
            Event::decode(&wire[..len]),
            Err(EventError::Wire(WireError::Truncated))
        );
    }
    // Encoding into a short buffer fails without writing past it.
    let mut short = [0_u8; 9];
    assert_eq!(
        event.encode_into(&mut short),
        Err(EventError::Wire(WireError::Truncated))
    );
}

/// Everything travels on reliable channel 0.
#[test]
fn events_use_reliable_channel_zero() {
    assert_eq!(CHANNEL_EVENTS, 0);
    assert_eq!(PacketType::Event.channel(), CHANNEL_EVENTS);
    assert!(!PacketType::Event.is_realtime());
    assert_eq!(PacketType::try_from(PKT_EVENTO), Ok(PacketType::Event));
    let event = Event::new(0, 0, EventPayload::Reload);
    assert_eq!(event.channel(), CHANNEL_EVENTS);
    assert_eq!(event.channel(), 0);
}

/// The sender counter starts at 0, rises by one per event and wraps.
#[test]
fn sequence_counter_is_per_player_from_zero() {
    let mut first = EventSeq::new();
    let mut second = EventSeq::new();
    assert_eq!(first.peek(), 0);
    assert_eq!(first.next_seq(), 0);
    assert_eq!(first.next_seq(), 1);
    assert_eq!(first.next_seq(), 2);
    // Another player has its own counter.
    assert_eq!(second.next_seq(), 0);
    assert_eq!(second.next_seq(), 1);
    // Wrap at u16::MAX.
    let mut wrapping = EventSeq::default();
    for _ in 0..=u16::MAX {
        let _ = wrapping.next_seq();
    }
    assert_eq!(wrapping.peek(), 0);
    assert_eq!(wrapping.next_seq(), 0);
    assert_eq!(wrapping.next_seq(), 1);
    // A new session restarts at 0.
    first.reset();
    assert_eq!(first.next_seq(), 0);
}

/// A duplicate inside the window is discarded; a new seq shifts the bitmap.
#[test]
fn duplicate_inside_the_window_is_discarded() {
    let mut windows = EventWindows::new();
    let event = |seq: u16| Event::new(seq, 100, EventPayload::Reload);
    for seq in 0..10_u16 {
        assert_eq!(windows.receive_event(1, event(seq), 100), Ok(()));
    }
    // Duplicate of the highest and of an older seq inside the window.
    assert_eq!(
        windows.receive_event(1, event(9), 100),
        Err(EventReject::Duplicate)
    );
    assert_eq!(
        windows.receive_event(1, event(0), 100),
        Err(EventReject::Duplicate)
    );
    assert_eq!(
        windows.receive_event(1, event(5), 100),
        Err(EventReject::Duplicate)
    );
    // A new seq is accepted and shifts the window.
    assert_eq!(windows.receive_event(1, event(10), 100), Ok(()));
    assert_eq!(
        windows.receive_event(1, event(0), 100),
        Err(EventReject::Duplicate)
    );
    let counters = windows.counters(1).expect("slot 1");
    assert_eq!(counters.accepted, 11);
    assert_eq!(counters.duplicate, 4);
    assert_eq!(counters.late, 0);
    assert_eq!(windows.highest_seq(1), Some(10));
}

/// A seq older than the 64-event window is discarded as late; the boundary
/// at exactly 64 behind is late, 63 behind is still a duplicate.
#[test]
fn old_sequence_outside_the_window_is_discarded() {
    assert_eq!(EVENT_WINDOW, 64);
    let mut windows = EventWindows::new();
    let event = |seq: u16| Event::new(seq, 100, EventPayload::Plant);
    for seq in 0..=63_u16 {
        assert_eq!(windows.receive_event(1, event(seq), 100), Ok(()));
    }
    // highest = 63: seq 0 is 63 behind, still inside the window.
    assert_eq!(
        windows.receive_event(1, event(0), 100),
        Err(EventReject::Duplicate)
    );
    // Accepting 64 pushes seq 0 out of the window.
    assert_eq!(windows.receive_event(1, event(64), 100), Ok(()));
    assert_eq!(
        windows.receive_event(1, event(0), 100),
        Err(EventReject::Late)
    );
    // seq 1 is 63 behind (inside the window) and was already seen.
    assert_eq!(
        windows.receive_event(1, event(1), 100),
        Err(EventReject::Duplicate)
    );
    // seq 2 is 62 behind and was already seen.
    assert_eq!(
        windows.receive_event(1, event(2), 100),
        Err(EventReject::Duplicate)
    );
    let counters = windows.counters(1).expect("slot 1");
    assert_eq!(counters.accepted, 65);
    assert_eq!(counters.duplicate, 3);
    assert_eq!(counters.late, 1);
}

/// A seq that jumps far ahead shifts the whole bitmap out: seqs older than
/// the window are late, unseen seqs still inside the window are accepted.
#[test]
fn a_large_jump_clears_the_bitmap() {
    let mut windows = EventWindows::new();
    let event = |seq: u16| Event::new(seq, 100, EventPayload::Reload);
    assert_eq!(windows.receive_event(1, event(0), 100), Ok(()));
    assert_eq!(windows.receive_event(1, event(100), 100), Ok(()));
    // 100 behind the new highest: outside the window.
    assert_eq!(
        windows.receive_event(1, event(0), 100),
        Err(EventReject::Late)
    );
    // 64 behind: outside the window.
    assert_eq!(
        windows.receive_event(1, event(36), 100),
        Err(EventReject::Late)
    );
    // 63 behind and unseen: accepted once, then a duplicate.
    assert_eq!(windows.receive_event(1, event(37), 100), Ok(()));
    assert_eq!(
        windows.receive_event(1, event(37), 100),
        Err(EventReject::Duplicate)
    );
    // 1 behind and unseen: accepted once.
    assert_eq!(windows.receive_event(1, event(99), 100), Ok(()));
    assert_eq!(
        windows.receive_event(1, event(100), 100),
        Err(EventReject::Duplicate)
    );
    assert_eq!(windows.receive_event(1, event(101), 100), Ok(()));
    assert_eq!(windows.highest_seq(1), Some(101));
    let counters = windows.counters(1).expect("slot 1");
    assert_eq!(counters.accepted, 5);
    assert_eq!(counters.duplicate, 2);
    assert_eq!(counters.late, 2);
}

/// The u16 seq wrap is handled with a signed difference.
#[test]
fn sequence_window_handles_the_u16_wrap() {
    let mut windows = EventWindows::new();
    let event = |seq: u16| Event::new(seq, 100, EventPayload::Reload);
    for seq in [65534_u16, 65535, 0, 1] {
        assert_eq!(windows.receive_event(1, event(seq), 100), Ok(()));
    }
    assert_eq!(windows.highest_seq(1), Some(1));
    assert_eq!(
        windows.receive_event(1, event(65535), 100),
        Err(EventReject::Duplicate)
    );
    assert_eq!(
        windows.receive_event(1, event(65534), 100),
        Err(EventReject::Duplicate)
    );
    // Advance 63 more events: highest = 64, seq 65535 is 65 behind -> late.
    for seq in 2..=64_u16 {
        assert_eq!(windows.receive_event(1, event(seq), 100), Ok(()));
    }
    assert_eq!(
        windows.receive_event(1, event(65535), 100),
        Err(EventReject::Late)
    );
    assert_eq!(
        windows.receive_event(1, event(0), 100),
        Err(EventReject::Late)
    );
}

/// tick_cliente outside the 128-tick window is discarded without replay.
#[test]
fn tick_outside_the_window_is_discarded_without_replay() {
    assert_eq!(EVENT_TICK_WINDOW, 128);
    let mut windows = EventWindows::new();
    let event = |seq: u16, tick: u32| Event::new(seq, tick, EventPayload::Defuse { start: 1 });
    let host_tick = 1_000_u32;
    // Exactly 128 ahead and 128 behind are accepted.
    assert_eq!(
        windows.receive_event(1, event(0, host_tick + 128), host_tick),
        Ok(())
    );
    assert_eq!(
        windows.receive_event(1, event(1, host_tick - 128), host_tick),
        Ok(())
    );
    // 129 ahead and 129 behind are discarded.
    assert_eq!(
        windows.receive_event(1, event(2, host_tick + 129), host_tick),
        Err(EventReject::TickOutOfWindow)
    );
    assert_eq!(
        windows.receive_event(1, event(2, host_tick - 129), host_tick),
        Err(EventReject::TickOutOfWindow)
    );
    // The discarded seq 2 did not move the window: it is accepted later with
    // a tick inside the window (no replay of the old tick).
    assert_eq!(
        windows.receive_event(1, event(2, host_tick), host_tick),
        Ok(())
    );
    assert_eq!(windows.highest_seq(1), Some(2));
    let counters = windows.counters(1).expect("slot 1");
    assert_eq!(counters.accepted, 3);
    assert_eq!(counters.tick_out_of_window, 2);

    // u32 wrap: host near u32::MAX, client tick just after the wrap.
    let mut wrapping = EventWindows::new();
    let host = u32::MAX - 10;
    assert_eq!(wrapping.receive_event(2, event(0, 5), host), Ok(()));
    assert_eq!(
        wrapping.receive_event(2, event(1, 5 + 113), host),
        Err(EventReject::TickOutOfWindow)
    );
    assert_eq!(wrapping.receive_event(2, event(1, 5 + 112), host), Ok(()));
}

/// Wrong length, unknown event, malformed bytes and bad slots are discarded
/// and counted by reason.
#[test]
fn malformed_packets_and_bad_slots_are_counted() {
    let mut windows = EventWindows::new();
    let good = Event::new(0, 50, EventPayload::Fire { weapon: 3, mode: 0 });
    let mut wire = [0_u8; EVENT_MAX_LEN];
    let written = good.encode_into(&mut wire).expect("encode");
    assert_eq!(windows.receive_packet(1, &wire[..written], 50), Ok(good));

    // Wrong length (short and extra).
    assert_eq!(
        windows.receive_packet(1, &wire[..written - 1], 50),
        Err(EventReject::Malformed(EventError::WrongLength {
            event: EVENT_FIRE,
            expected: 2,
            actual: 1,
        }))
    );
    let mut longer = [0_u8; EVENT_MAX_LEN];
    longer[..written].copy_from_slice(&wire[..written]);
    assert_eq!(
        windows.receive_packet(1, &longer[..written + 1], 50),
        Err(EventReject::Malformed(EventError::WrongLength {
            event: EVENT_FIRE,
            expected: 2,
            actual: 3,
        }))
    );
    // Unknown event.
    let mut unknown = [0_u8; 8];
    unknown[0] = PKT_EVENTO;
    unknown[7] = 9;
    assert_eq!(
        windows.receive_packet(1, &unknown, 50),
        Err(EventReject::Malformed(EventError::UnknownEvent(9)))
    );
    // Truncated header and wrong type.
    assert_eq!(
        windows.receive_packet(1, &wire[..7], 50),
        Err(EventReject::Malformed(EventError::Wire(
            WireError::Truncated
        )))
    );
    let mut wrong_type = wire;
    wrong_type[0] = 0x01;
    assert_eq!(
        windows.receive_packet(1, &wrong_type[..written], 50),
        Err(EventReject::Malformed(EventError::Wire(
            WireError::InvalidType
        )))
    );
    let counters = windows.counters(1).expect("slot 1");
    assert_eq!(counters.accepted, 1);
    assert_eq!(counters.wrong_length, 2);
    assert_eq!(counters.unknown_event, 1);
    assert_eq!(counters.malformed, 2);

    // Host slot 0 and slots above 9 are refused and counted globally.
    assert_eq!(
        windows.receive_packet(0, &wire[..written], 50),
        Err(EventReject::HostSlot)
    );
    assert_eq!(
        windows.receive_packet(10, &wire[..written], 50),
        Err(EventReject::UnknownPlayer)
    );
    assert_eq!(
        windows.receive_packet(255, &wire[..written], 50),
        Err(EventReject::UnknownPlayer)
    );
    assert_eq!(windows.host_slot_rejects(), 1);
    assert_eq!(windows.unknown_slot_rejects(), 2);
    assert_eq!(windows.counters(10), None);
}

/// Each slot has its own window; removing a player resets it for a new
/// session whose seq restarts at 0.
#[test]
fn slots_are_independent_and_remove_player_resets_the_window() {
    let mut windows = EventWindows::new();
    let event = |seq: u16| Event::new(seq, 100, EventPayload::Radio { message: 1 });
    assert_eq!(windows.receive_event(1, event(0), 100), Ok(()));
    assert_eq!(windows.receive_event(2, event(0), 100), Ok(()));
    assert_eq!(
        windows.receive_event(1, event(0), 100),
        Err(EventReject::Duplicate)
    );
    assert_eq!(windows.highest_seq(1), Some(0));
    assert_eq!(windows.highest_seq(2), Some(0));
    assert_eq!(windows.highest_seq(3), None);

    windows.remove_player(1);
    assert_eq!(windows.highest_seq(1), None);
    assert_eq!(windows.counters(1), Some(EventCounters::default()));
    // The new session restarts seq at 0 and is accepted again.
    assert_eq!(windows.receive_event(1, event(0), 100), Ok(()));
    assert_eq!(windows.highest_seq(1), Some(0));
    // Slot 2 was not touched.
    assert_eq!(
        windows.receive_event(2, event(0), 100),
        Err(EventReject::Duplicate)
    );
}

/// Encoding, decoding and the window path allocate nothing on the heap.
#[test]
fn events_allocate_nothing() {
    let mut windows = EventWindows::new();
    let mut buffer = [0_u8; EVENT_MAX_LEN];
    assert_no_alloc(|| {
        for step in 0..ALLOC_CYCLES {
            let seq = u16::try_from(step % 65_536).unwrap_or(0);
            let tick = 1 + step * 2;
            let event = Event::new(
                seq,
                tick,
                EventPayload::Grenade {
                    grenade_type: 1,
                    yaw: 9000,
                    pitch: -4500,
                },
            );
            let _ = event.encode_into(&mut buffer);
            let _ = Event::decode(&buffer[..event.wire_len()]);
            let _ = windows.receive_packet(1, &buffer[..event.wire_len()], tick);
            let _ = windows.receive_event(2, event, tick);
            let _ = windows.highest_seq(1);
            let _ = windows.counters(1);
            if step % 7 == 0 {
                windows.remove_player(2);
            }
        }
    });
    assert!(windows.counters(1).expect("slot 1").accepted > 0);
}
