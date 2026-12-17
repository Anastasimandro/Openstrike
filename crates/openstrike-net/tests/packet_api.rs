// Copyright (c) 2026 OpenStrike Project
// packet_api.rs is part of OpenStrike.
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

//! Loopback tests of the send/receive packet API (`13a-3`): channels, modes,
//! size limits, minimum lengths, reassembly, counters and allocations.
//! The counters need the default `net-stats` feature.

#![cfg(feature = "net-stats")]

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use std::net::SocketAddr;
use std::thread;
use std::time::{Duration, Instant};

use counting_alloc::{assert_no_alloc, measure_allocations, CountingAlloc};
use openstrike_core::net::protocol::{
    PacketType, Reader, WireError, Writer, PKT_EVENTO, PKT_INPUT, PKT_SNAPSHOT,
};
use openstrike_net::{
    NetEvent, PeerId, Transport, TransportError, REALTIME_PAYLOAD_MAX, RELIABLE_MESSAGE_MAX,
};
use rusty_enet::Packet;

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

const TEST_TIMEOUT: Duration = Duration::from_secs(3);

/// One connected transport pair on loopback.
struct Pair {
    server: Transport,
    client: Transport,
    server_peer: PeerId,
    client_peer: PeerId,
}

fn wait_until<F: FnMut() -> bool>(timeout: Duration, mut condition: F) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if condition() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn connected_pair() -> Pair {
    let mut server = Transport::bind("127.0.0.1:0".parse::<SocketAddr>().expect("address"))
        .expect("server bind");
    let addr = server.local_addr();
    let mut client = Transport::bind("127.0.0.1:0".parse::<SocketAddr>().expect("address"))
        .expect("client bind");
    let mut client_peer = client.connect(addr).expect("connect");
    let mut server_peer = None;
    let mut client_connected = false;
    let done = wait_until(TEST_TIMEOUT, || {
        server.flush();
        client.flush();
        if let Ok(Some(NetEvent::Connected { peer })) = server.poll() {
            server_peer = Some(peer);
        }
        if !client_connected {
            if let Ok(Some(NetEvent::Connected { peer })) = client.poll() {
                client_peer = peer;
                client_connected = true;
            }
        }
        server_peer.is_some() && client_connected
    });
    assert!(done, "loopback connect timed out");
    Pair {
        server,
        client,
        server_peer: server_peer.expect("server peer"),
        client_peer,
    }
}

/// Pumps both ends until `receiver` yields a receive event or the timeout ends.
fn receive_event<'a>(
    sender: &mut Transport,
    receiver: &'a mut Transport,
    timeout: Duration,
) -> Option<NetEvent<'a>> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        sender.flush();
        match receiver.poll().expect("receiver poll") {
            Some(event) => {
                if matches!(&event, NetEvent::Receive { .. }) {
                    return Some(event);
                }
            }
            None => thread::sleep(Duration::from_millis(1)),
        }
    }
    None
}

fn input_packet(len: usize) -> Vec<u8> {
    let mut data = vec![PKT_INPUT; len.max(1)];
    for (index, byte) in data.iter_mut().enumerate().skip(1) {
        *byte = u8::try_from(index % 251).unwrap_or(0);
    }
    data
}

fn event_packet(len: usize) -> Vec<u8> {
    let mut data = vec![PKT_EVENTO; len.max(1)];
    for (index, byte) in data.iter_mut().enumerate().skip(1) {
        *byte = u8::try_from((index * 7) % 251).unwrap_or(0);
    }
    data
}

#[test]
fn input_and_snapshot_use_channel_1_sequenced_and_events_channel_0_reliable() {
    let mut pair = connected_pair();
    let input = input_packet(18);
    pair.client
        .send_realtime(pair.client_peer, PacketType::Input, &input)
        .expect("input send");
    let received = receive_event(&mut pair.client, &mut pair.server, TEST_TIMEOUT)
        .expect("server receives input");
    match received {
        NetEvent::Receive {
            kind,
            channel,
            payload,
            ..
        } => {
            assert_eq!(kind, PacketType::Input);
            assert_eq!(channel, 1, "input uses channel 1");
            assert_eq!(payload, input.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }

    let snapshot = {
        let mut data = vec![PKT_SNAPSHOT; 15];
        data[1] = 1;
        data[2] = 5;
        data
    };
    pair.server
        .send_realtime(pair.server_peer, PacketType::Snapshot, &snapshot)
        .expect("snapshot send");
    let received = receive_event(&mut pair.server, &mut pair.client, TEST_TIMEOUT)
        .expect("client receives snapshot");
    match received {
        NetEvent::Receive {
            kind,
            channel,
            payload,
            ..
        } => {
            assert_eq!(kind, PacketType::Snapshot);
            assert_eq!(channel, 1);
            assert_eq!(payload, snapshot.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }

    let event = event_packet(8);
    pair.client
        .send_reliable(pair.client_peer, PacketType::Event, &event)
        .expect("event send");
    let received =
        receive_event(&mut pair.client, &mut pair.server, TEST_TIMEOUT).expect("event received");
    match received {
        NetEvent::Receive {
            kind,
            channel,
            payload,
            ..
        } => {
            assert_eq!(kind, PacketType::Event);
            assert_eq!(channel, 0, "events use channel 0");
            assert_eq!(payload, event.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }

    // The opposite channel and a mismatched type byte are rejected at the source.
    assert!(matches!(
        pair.client
            .send_realtime(pair.client_peer, PacketType::Event, &event),
        Err(TransportError::WrongChannel(PacketType::Event))
    ));
    assert!(matches!(
        pair.client
            .send_reliable(pair.client_peer, PacketType::Input, &input),
        Err(TransportError::WrongChannel(PacketType::Input))
    ));
    let mut wrong_first = event.clone();
    wrong_first[0] = PKT_INPUT;
    assert!(matches!(
        pair.client
            .send_reliable(pair.client_peer, PacketType::Event, &wrong_first),
        Err(TransportError::KindMismatch {
            declared: PacketType::Event,
            found: PKT_INPUT
        })
    ));
    let stats = pair.client.stats();
    assert_eq!(stats.discarded_type, 3);
    assert_eq!(stats.discarded_size, 0);
}

#[test]
fn realtime_payload_of_1201_bytes_is_rejected_and_1200_is_sent() {
    let mut pair = connected_pair();
    let too_big = input_packet(REALTIME_PAYLOAD_MAX + 1);
    match pair
        .client
        .send_realtime(pair.client_peer, PacketType::Input, &too_big)
    {
        Err(TransportError::TooLarge { len, max }) => {
            assert_eq!(len, 1201);
            assert_eq!(max, 1200);
        }
        other => panic!("expected TooLarge, got {other:?}"),
    }
    assert_eq!(pair.client.stats().discarded_size, 1);
    assert_eq!(pair.client.stats().packets_sent, 0);

    // Nothing of the rejected packet reaches the peer.
    for _ in 0..5 {
        pair.client.flush();
        assert!(pair.server.poll().expect("server poll").is_none());
        thread::sleep(Duration::from_millis(2));
    }

    let at_limit = input_packet(REALTIME_PAYLOAD_MAX);
    pair.client
        .send_realtime(pair.client_peer, PacketType::Input, &at_limit)
        .expect("1200 B real-time payload is accepted");
    let received = receive_event(&mut pair.client, &mut pair.server, TEST_TIMEOUT)
        .expect("peer receives the 1200 B payload");
    match received {
        NetEvent::Receive {
            payload, channel, ..
        } => {
            assert_eq!(payload.len(), 1200);
            assert_eq!(channel, 1);
            assert_eq!(payload, at_limit.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }
    assert_eq!(pair.client.stats().packets_sent, 1);
    assert_eq!(pair.client.stats().bytes_sent, 1200);
}

#[test]
fn reliable_message_of_8000_bytes_is_reassembled_and_over_64_kib_is_rejected() {
    let mut pair = connected_pair();
    assert_eq!(RELIABLE_MESSAGE_MAX, 65_536);

    let big = event_packet(8_000);
    pair.client
        .send_reliable(pair.client_peer, PacketType::Event, &big)
        .expect("8,000 B reliable message");
    let received = receive_event(&mut pair.client, &mut pair.server, TEST_TIMEOUT)
        .expect("server receives the reassembled message");
    match received {
        NetEvent::Receive {
            kind,
            channel,
            payload,
            ..
        } => {
            assert_eq!(kind, PacketType::Event);
            assert_eq!(channel, 0);
            assert_eq!(payload.len(), 8_000);
            assert_eq!(payload, big.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }
    assert_eq!(pair.client.stats().bytes_sent, 8_000);
    assert_eq!(pair.server.stats().bytes_received, 8_000);

    let too_big = event_packet(RELIABLE_MESSAGE_MAX + 1);
    match pair
        .client
        .send_reliable(pair.client_peer, PacketType::Event, &too_big)
    {
        Err(TransportError::TooLarge { len, max }) => {
            assert_eq!(len, 65_537);
            assert_eq!(max, 65_536);
        }
        other => panic!("expected TooLarge, got {other:?}"),
    }
    assert_eq!(pair.client.stats().discarded_size, 1);
    assert_eq!(pair.client.stats().packets_sent, 1);
}

#[test]
fn payload_shorter_than_the_type_minimum_is_rejected() {
    let mut pair = connected_pair();
    let short_input = input_packet(17);
    match pair
        .client
        .send_realtime(pair.client_peer, PacketType::Input, &short_input)
    {
        Err(TransportError::TooShort { kind, len, min }) => {
            assert_eq!(kind, PacketType::Input);
            assert_eq!(len, 17);
            assert_eq!(min, 18);
        }
        other => panic!("expected TooShort, got {other:?}"),
    }
    let short_event = event_packet(7);
    match pair
        .client
        .send_reliable(pair.client_peer, PacketType::Event, &short_event)
    {
        Err(TransportError::TooShort { kind, len, min }) => {
            assert_eq!(kind, PacketType::Event);
            assert_eq!(len, 7);
            assert_eq!(min, 8);
        }
        other => panic!("expected TooShort, got {other:?}"),
    }
    assert_eq!(pair.client.stats().discarded_size, 2);
    assert_eq!(pair.client.stats().packets_sent, 0);
}

#[test]
fn poll_discards_unknown_type_wrong_channel_and_short_packets() {
    let mut pair = connected_pair();

    // Bypass the validating API and inject malformed packets from a raw peer.
    {
        let unknown: &[u8] = &[0x99, 0x00, 0x00];
        let wrong_channel = event_packet(8);
        let short_packet = input_packet(10);
        let host = pair.client.host_mut();
        let peer = host
            .get_peer_mut(rusty_enet::PeerID(pair.client_peer.0))
            .expect("client peer");
        peer.send(1, &Packet::unreliable(unknown))
            .expect("raw unknown type");
        // Event type on the real-time channel 1.
        peer.send(1, &Packet::unreliable(wrong_channel.as_slice()))
            .expect("raw wrong channel");
        // Short input packet on channel 1.
        peer.send(1, &Packet::unreliable(short_packet.as_slice()))
            .expect("raw short packet");
    }
    let valid = event_packet(8);
    pair.client
        .send_reliable(pair.client_peer, PacketType::Event, &valid)
        .expect("valid packet after the malformed ones");
    let received = receive_event(&mut pair.client, &mut pair.server, TEST_TIMEOUT)
        .expect("the valid packet is still delivered");
    match received {
        NetEvent::Receive { kind, payload, .. } => {
            assert_eq!(kind, PacketType::Event);
            assert_eq!(payload, valid.as_slice());
        }
        other => panic!("expected Receive, got {other:?}"),
    }
    let stats = pair.server.stats();
    assert_eq!(stats.discarded_type, 2, "unknown type + wrong channel");
    assert_eq!(stats.discarded_size, 1, "short input packet");
    assert_eq!(stats.packets_received, 1);
}

#[test]
fn counters_report_packets_bytes_and_a_one_second_rate() {
    let mut pair = connected_pair();
    pair.client.sample_stats(0);
    let input = input_packet(18);
    let event = event_packet(8);
    for _ in 0..3 {
        pair.client
            .send_realtime(pair.client_peer, PacketType::Input, &input)
            .expect("input");
    }
    pair.client
        .send_reliable(pair.client_peer, PacketType::Event, &event)
        .expect("event");
    let received = wait_until(TEST_TIMEOUT, || {
        pair.client.flush();
        while pair.server.poll().expect("server poll").is_some() {}
        pair.server.stats().packets_received >= 4
    });
    assert!(received, "all four packets must arrive");

    let sent = pair.client.stats();
    assert_eq!(sent.packets_sent, 4);
    assert_eq!(sent.bytes_sent, 3 * 18 + 8);
    assert_eq!(sent.bytes_per_second_sent, 0);
    pair.client.sample_stats(999);
    assert_eq!(pair.client.stats().bytes_per_second_sent, 0);
    pair.client.sample_stats(1000);
    let sampled = pair.client.stats();
    assert_eq!(sampled.bytes_per_second_sent, 62);
    assert!(sampled.bytes_per_second_received <= 62);

    let served = pair.server.stats();
    assert_eq!(served.bytes_received, 62);
    assert_eq!(served.packets_received, 4);
}

#[test]
fn codec_and_rejected_sends_allocate_nothing() {
    let mut pair = connected_pair();
    let input = input_packet(REALTIME_PAYLOAD_MAX + 1);
    let event = event_packet(RELIABLE_MESSAGE_MAX + 1);
    let mut wrong = event_packet(8);
    wrong[0] = PKT_INPUT;
    let short = input_packet(17);

    assert_no_alloc(|| {
        // Wire codec round trip in fixed stack buffers.
        let mut buffer = [0_u8; 32];
        let mut writer = Writer::new(&mut buffer);
        writer.u8(PKT_INPUT).expect("u8");
        writer.u16(0x1234).expect("u16");
        writer.u32(0xDEAD_BEEF).expect("u32");
        writer.i16(-300).expect("i16");
        writer.f32(1.5).expect("f32");
        let written = writer.written();
        let mut reader = Reader::new(&buffer[..written]);
        assert_eq!(reader.u8(), Ok(PKT_INPUT));
        assert_eq!(reader.u16(), Ok(0x1234));
        assert_eq!(reader.u32(), Ok(0xDEAD_BEEF));
        assert_eq!(reader.i16(), Ok(-300));
        assert_eq!(reader.f32(), Ok(1.5));
        assert_eq!(reader.finish(), Ok(()));
        assert_eq!(PacketType::try_from(0x00_u8), Err(WireError::InvalidType));
        assert_eq!(PacketType::try_from(PKT_SNAPSHOT), Ok(PacketType::Snapshot));

        // Rejected sends never reach ENet and never allocate.
        assert!(matches!(
            pair.client
                .send_realtime(pair.client_peer, PacketType::Input, &input),
            Err(TransportError::TooLarge { .. })
        ));
        let reliable = pair
            .client
            .send_reliable(pair.client_peer, PacketType::Event, &event);
        assert!(
            matches!(reliable, Err(TransportError::TooLarge { .. })),
            "unexpected reliable result: {reliable:?}"
        );
        let short_result = pair
            .client
            .send_realtime(pair.client_peer, PacketType::Input, &short);
        assert!(
            matches!(short_result, Err(TransportError::TooShort { .. })),
            "unexpected short result: {short_result:?}"
        );
        let mismatch = pair
            .client
            .send_reliable(pair.client_peer, PacketType::Event, &wrong);
        assert!(
            matches!(mismatch, Err(TransportError::KindMismatch { .. })),
            "unexpected mismatch result: {mismatch:?}"
        );
        std::hint::black_box((
            pair.client.stats().discarded_size,
            pair.client.stats().discarded_type,
        ));
    });
    assert_eq!(pair.client.stats().discarded_size, 3);
    assert_eq!(pair.client.stats().discarded_type, 1);
}

#[test]
fn accepted_send_allocates_only_inside_rusty_enet() {
    let mut pair = connected_pair();
    let input = input_packet(18);
    // Warm up the peer queue so steady-state sends are comparable.
    for _ in 0..8 {
        pair.client
            .send_realtime(pair.client_peer, PacketType::Input, &input)
            .expect("warm-up send");
        pair.client.flush();
    }
    let baseline = measure_allocations(|| {
        let packet = Packet::unreliable(input.as_slice());
        std::hint::black_box(&packet);
    });
    let mut sends = [0_usize; 5];
    for count in &mut sends {
        *count = measure_allocations(|| {
            pair.client
                .send_realtime(pair.client_peer, PacketType::Input, &input)
                .expect("measured send");
        });
    }
    assert!(
        sends.iter().all(|&count| count == sends[0]),
        "steady-state sends must allocate the same: {sends:?} (crate packet alone: {baseline})"
    );
    // Documented crate exception (D-22, 02 §7): creating the packet copies the
    // payload and allocates the ENet packet, and ENet queues one send command.
    assert_eq!(
        sends[0],
        baseline + 1,
        "expected only the crate allocations (crate packet {baseline}, send {})",
        sends[0]
    );
}
